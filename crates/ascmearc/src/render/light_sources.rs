//! The table's point lights (#2243, #2544): the snapshot's light sources as the GPU sums them
//! (`Light` and `LightParams` on the engine's seam; `compose_light.wgsl` per cell in basic
//! light and on walls, `lighting.wgsl`'s `sources_at` per pixel in dynamic light), in place of
//! their per-cell light.
//!
//! [`super::lighting::VisualLight::pack`] hands each point light of the snapshot to a
//! [`Collector`] while there is room (the light slots, `Content::light_slots`). The GPU then
//! draws its light from the light's position with the gameplay falloff, times its flicker now
//! and what the creatures in its way keep of it; the lights past the slots stay in the cells'
//! steady light.
//!
//! **Agreement with the game.** A light lights only cells that are lit and that it reaches in the
//! game (its bit in the cell's reach): a cell the game calls dark never looks lit. Each cell takes
//! the share of the lights' light that makes its centre what the game gives it: the perceived
//! contributions (a shadowed room's keep, the wall-face rule, the game's integer falloff) over
//! the falloff the shader computes. So with every light steady and no creature in the way the
//! light at every cell's centre is the perceived light, in both modes, and only varies between
//! them.
//!
//! **Creature shadows.** A noticed creature keeps [`KEEP`] of a light from what is right behind
//! it, easing back to all of it [`REACH`] cells away (`light_table.wgsl`'s `caster_keep`, along
//! the light's way); under the sky its shadow line is the one terrain shadows use, for a body
//! [`CREATURE_HEIGHT`] tall.

use crate::frontend::{MAX_LIGHTS, PointLight};
use glam::{UVec2, Vec2, Vec3};

/// Fraction of a light that reaches the cell right behind a creature.
pub const KEEP: f32 = 0.4;
/// How tall a creature stands for sun and moon shadows, in cells (terrain heights are in the same
/// unit).
pub const CREATURE_HEIGHT: u8 = 1;
/// Distance from the creature (cells, Euclidean) at which its shadow has faded out.
pub const REACH: f32 = 3.5;

/// The largest share of the lights' light a cell takes (a byte's 255, over 128).
const MAX_SHARE: f32 = 255.0 / 128.0;

/// Light below this (1 is fully lit) is none, for a cell's share.
const NONE: f32 = 1e-4;

/// A share as the reach texture holds it, a byte for each channel: 128 is 1. Decoded in
/// `lighting.wgsl` and `compose_light.wgsl`.
pub fn share_byte(share: f32) -> u8 {
    (share * 128.0).round().clamp(0.0, 255.0) as u8
}

/// What a [`Collector`] made: the lights, each cell's reach (bit `i` where light `i` reaches
/// it) and share (red, green, blue; the fourth byte is the caller's), and what of the lights'
/// light goes to the cells after all.
pub struct Collected {
    pub lights: Vec<PointLight>,
    pub reach: Vec<[u32; 3]>,
    pub share: Vec<[u8; 4]>,
    pub back: Vec<Vec3>,
}

/// Collects the point lights of one pack and what the game gives of them to each cell.
pub struct Collector {
    size: UVec2,
    slots: usize,
    lights: Vec<PointLight>,
    reach: Vec<[u32; 3]>,
    /// What the game gives of the collected lights to each cell (red, green, blue).
    drawn: Vec<Vec3>,
    /// What the shader draws of them at each cell's centre before the cell's share: their
    /// colours times their falloff there.
    falloff: Vec<Vec3>,
}

impl Collector {
    /// A collector for a grid of `size` cells with room for `slots` lights.
    pub fn new(size: UVec2, slots: usize) -> Self {
        let n = (size.x * size.y) as usize;
        Self {
            size,
            slots: slots.min(MAX_LIGHTS),
            lights: Vec::new(),
            reach: vec![[0; 3]; n],
            drawn: vec![Vec3::ZERO; n],
            falloff: vec![Vec3::ZERO; n],
        }
    }

    /// Takes a light (its place in cells of the grid) and gives its number, or `None` when
    /// there is no more room: the cells take its light steady.
    pub fn light(&mut self, light: PointLight) -> Option<usize> {
        if self.lights.len() >= self.slots {
            return None;
        }
        self.lights.push(light);
        Some(self.lights.len() - 1)
    }

    /// Takes light `light`'s light on cell `i`: `drawn` is what the game gives the cell of it.
    pub fn cell(&mut self, light: usize, i: usize, drawn: Vec3) {
        let centre = self.centre(i);
        let point = &self.lights[light];
        self.reach[i][light / 32] |= 1 << (light % 32);
        self.drawn[i] += drawn;
        self.falloff[i] += Vec3::from(point.rgb) * point.falloff(centre.to_array());
    }

    /// The centre of cell `i`, in cells of the grid.
    fn centre(&self, i: usize) -> Vec2 {
        let i = i as u32;
        Vec2::new((i % self.size.x) as f32, (i / self.size.x) as f32) + 0.5
    }

    /// The lights with each cell's reach and share. A cell's share of a channel is what the
    /// game gives it over the falloff at its centre (1 where both are none); where it is beyond
    /// what its byte holds, or there is light where the falloff has none, the cell takes the
    /// lights' light steady after all (`back`) and none of them reaches it.
    pub fn finish(mut self) -> Collected {
        let n = self.reach.len();
        let mut share = vec![[0u8; 4]; n];
        let mut back = vec![Vec3::ZERO; n];
        for i in 0..n {
            if self.reach[i] == [0; 3] {
                continue;
            }
            let (drawn, falloff) = (self.drawn[i].to_array(), self.falloff[i].to_array());
            let ratios = [0, 1, 2].map(|c| match (drawn[c] > NONE, falloff[c] > NONE) {
                (_, true) => Some(drawn[c] / falloff[c]).filter(|r| *r <= MAX_SHARE),
                (false, false) => Some(1.0),
                (true, false) => None,
            });
            if let [Some(r), Some(g), Some(b)] = ratios {
                share[i] = [share_byte(r), share_byte(g), share_byte(b), 0];
                continue;
            }
            back[i] = self.drawn[i];
            self.reach[i] = [0; 3];
        }
        Collected {
            lights: self.lights,
            reach: self.reach,
            share,
            back,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white(at: [f32; 2], level: f32) -> PointLight {
        PointLight {
            at,
            reach2: 12.0,
            rgb: [level; 3],
            ..PointLight::default()
        }
    }

    /// The lights take the slots there are, and never more than the reach has bits for.
    #[test]
    fn a_collector_takes_lights_while_there_is_room() {
        let mut points = Collector::new(UVec2::new(2, 1), 2);
        assert_eq!(points.light(white([0.5, 0.5], 1.0)), Some(0));
        assert_eq!(points.light(white([1.5, 0.5], 1.0)), Some(1));
        assert_eq!(points.light(white([1.5, 0.5], 1.0)), None);
        let mut most = Collector::new(UVec2::new(1, 1), 1000);
        let taken = (0..200).filter_map(|_| most.light(white([0.5, 0.5], 1.0)));
        assert_eq!(taken.count(), MAX_LIGHTS);
        most.cell(MAX_LIGHTS - 1, 0, Vec3::ONE);
        assert_eq!(most.finish().reach[0], [0, 0, 1 << 31]);
    }

    /// A cell's share is what the game gives it of its lights over what their falloff gives
    /// at its centre, per channel: the shader's sum times it is the game's light.
    #[test]
    fn a_cells_share_makes_its_centre_the_games_light() {
        let mut points = Collector::new(UVec2::new(3, 1), 8);
        let a = points.light(white([0.5, 0.5], 1.0)).unwrap();
        let b = points.light(white([2.5, 0.5], 0.5)).unwrap();
        // Both reach the middle cell, where the game gives a little less than the falloff
        // (its integer light, a room's keep): three quarters of it in red, all in the rest.
        let falloff = (1.0 + 0.5) * (12.0 - 1.0) / 12.0;
        points.cell(a, 1, Vec3::new(0.5, 1.0, 1.0) * (11.0 / 12.0));
        points.cell(b, 1, Vec3::new(1.0, 0.5, 0.5) * (11.0 / 12.0) * 0.5);
        let made = points.finish();
        assert_eq!(made.reach, [[0; 3], [0b11, 0, 0], [0; 3]]);
        let given = Vec3::new(1.0, 1.25, 1.25) * (11.0 / 12.0);
        let share = (given / falloff).to_array().map(share_byte);
        assert_eq!(made.share[1][..3], share);
        assert_eq!(made.back, [Vec3::ZERO; 3]);
        assert_eq!(made.lights.len(), 2);
    }

    /// Where the game gives a cell more than its share's byte holds over the falloff, or light
    /// where the falloff has none, the cell takes the lights' light steady and no light reaches
    /// it.
    #[test]
    fn a_share_past_its_byte_goes_back_to_the_cell() {
        let mut points = Collector::new(UVec2::new(8, 1), 8);
        let a = points.light(white([0.5, 0.5], 1.0)).unwrap();
        // Three times the falloff at the second cell; some light past the light's reach.
        let much = Vec3::splat(3.0 * 11.0 / 12.0);
        points.cell(a, 1, much);
        points.cell(a, 7, Vec3::splat(0.2));
        let made = points.finish();
        assert_eq!((made.reach[1], made.reach[7]), ([0; 3], [0; 3]));
        assert_eq!((made.back[1], made.back[7]), (much, Vec3::splat(0.2)));
    }

    /// The shader's creature shadows are the client's numbers (`LightParams::shadows`): a
    /// creature never blacks a light out.
    #[test]
    fn a_creatures_shadow_is_soft_and_short() {
        assert!((0.3..=0.5).contains(&KEEP), "a creature does not black out");
        assert!(REACH > 1.0 && CREATURE_HEIGHT == 1);
    }
}
