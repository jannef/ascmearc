//! Dynamic light's point sources (#2243; the `lighting` setting, `settings::Lighting`): the
//! lights the shader sums per pixel (`Light::Sources`, `lighting.wgsl`'s `sources_at`) in place
//! of their per-cell light.
//!
//! [`super::lighting::VisualLight::composite_with`] composites as basic light does, but hands
//! each point light (a snapshot source with a position but a spell's flash, a moving light, a
//! spell effect's light) to a [`Collector`] while there is room ([`MAX_LIGHTS`]). Its light on
//! the open cells it reaches is then drawn per pixel, from the light's position with the
//! gameplay falloff, instead of being added to the cell's light; on walls (flat, as in basic
//! light) and for the lights past the cap it is added as before.
//!
//! **Agreement with the game.** A light lights only cells that are lit and that it reaches in the
//! game (its bit in the cell's reach): a cell the game calls dark never looks lit. Each cell takes
//! the share of the sources' light that makes its centre what basic light draws there: what basic
//! light would add (creature shadows, a shadowed room's keep, light easing in, the game's integer
//! falloff) over the falloff the shader computes. So the light is the same at every open cell's
//! centre in both modes, and only varies between them.
//!
//! The lights' colours carry what scales all of their light alike: the flicker's hue and
//! intensity (the intensity folded in, not a gain after shading as in basic light), the spell
//! effects' darkening (but for their own light), and slow eyes.

use super::lighting::OPAQUE;
use crate::frontend::{MAX_LIGHTS, PointLight};
use glam::{IVec2, UVec2, Vec2, Vec4};

/// The largest share of the sources' light a cell takes (a byte's 255, over 128).
const MAX_SHARE: f32 = 255.0 / 128.0;

/// Light below this (1 is fully lit) is none, for a cell's share.
const NONE: f32 = 1e-4;

/// A share as the reach texture holds it, a byte for each channel: 128 is 1. Decoded in
/// `lighting.wgsl`.
pub fn share_byte(share: f32) -> u8 {
    (share * 128.0).round().clamp(0.0, 255.0) as u8
}

/// Dynamic light's point sources, as composited: the lights (positions in cells of the light
/// grid), and each cell's reach and share.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceLight {
    pub lights: Vec<PointLight>,
    /// Per cell of the grid, row-major: bit `i` where light `i` reaches the cell.
    pub reach: Vec<u32>,
    /// Per cell: the share of each channel (red, green, blue, UV; [`share_byte`]).
    pub share: Vec<[u8; 4]>,
}

impl SourceLight {
    /// The sources' light at `p` (cells of the light grid) that cell `i`'s reach and share give,
    /// red, green, blue, and UV, but a light's whose way to `p` a cell that `blocks` stops
    /// ([`shadowed`]): `lighting.wgsl`'s `sources_at` weighs these over the cells about `p` as
    /// the grid's light is weighed ([`super::lighting::VisualLight::sample`]).
    pub fn of_cell(&self, i: usize, p: Vec2, blocks: impl Fn(IVec2) -> bool + Copy) -> Vec4 {
        let reach = self.reach[i];
        let mut sum = Vec4::ZERO;
        for (bit, light) in self.lights.iter().enumerate() {
            if reach & (1 << bit) != 0 && !shadowed(Vec2::from(light.at), p, blocks) {
                let [r, g, b] = light.rgb;
                sum += Vec4::new(r, g, b, light.uv) * light.falloff(p.to_array());
            }
        }
        sum * Vec4::from_array(self.share[i].map(f32::from)) / 128.0
    }
}

/// The most cells a shadow's walk crosses (`MAX_STEPS` in `lighting.wgsl`): more than any light's
/// reach.
pub const MAX_STEPS: i32 = 64;

/// Whether the way from a light at `from` to `to` (cells of the light grid) is stopped by a cell
/// that `blocks`, past the light's own cell and before `to`'s: the cells the segment crosses, in
/// order (a grid walk). A light in a wall (a sconce) shines from its face: the walls the way
/// leaves first stop nothing. Where it passes exactly through a corner, the cells beside it stop
/// nothing: light passes between two walls that touch at a corner only (the cells it reaches
/// are the game's to say, by their reach). Mirrored in `lighting.wgsl`.
pub fn shadowed(from: Vec2, to: Vec2, blocks: impl Fn(IVec2) -> bool) -> bool {
    let d = to - from;
    let mut cell = from.floor().as_ivec2();
    let end = to.floor().as_ivec2();
    let step = IVec2::new(d.x.signum() as i32, d.y.signum() as i32);
    let next = |axis: usize| -> f32 {
        let (f, d) = (from[axis], d[axis]);
        if d == 0.0 {
            f32::INFINITY
        } else {
            let edge = if d > 0.0 { f.floor() + 1.0 } else { f.floor() };
            (edge - f) / d
        }
    };
    let delta = Vec2::new(1.0 / d.x.abs(), 1.0 / d.y.abs());
    let mut t = Vec2::new(next(0), next(1));
    let mut leaving = blocks(cell);
    for _ in 0..MAX_STEPS {
        if cell == end {
            return false;
        }
        if (t.x - t.y).abs() < 1e-5 {
            // Through a corner, to the cell across it.
            cell += step;
            t += delta;
        } else if t.x < t.y {
            cell.x += step.x;
            t.x += delta.x;
        } else {
            cell.y += step.y;
            t.y += delta.y;
        }
        if cell == end {
            return false;
        }
        if !blocks(cell) {
            leaving = false;
        } else if !leaving {
            return true;
        }
    }
    false
}

/// Collects the point lights of one composite (dynamic light) and what basic light would have
/// drawn of them on each cell.
pub struct Collector {
    /// Level position of the light grid's first cell.
    origin: IVec2,
    size: UVec2,
    lights: Vec<PointLight>,
    reach: Vec<u32>,
    /// What basic light draws of the collected lights on each cell (red, green, blue, UV), with
    /// the factors their colours carry.
    drawn: Vec<Vec4>,
    /// What the shader draws of them at each cell's centre before the cell's share: their
    /// colours times their falloff there.
    falloff: Vec<Vec4>,
}

impl Collector {
    /// A collector for the `size` cells from level position `origin` on.
    pub fn new(origin: IVec2, size: UVec2) -> Self {
        let n = (size.x * size.y) as usize;
        Self {
            origin,
            size,
            lights: Vec::new(),
            reach: vec![0; n],
            drawn: vec![Vec4::ZERO; n],
            falloff: vec![Vec4::ZERO; n],
        }
    }

    /// Takes a light at level position `at` (fractional: cell `p` spans `p` to `p + 1`) of
    /// colour `color` (red, green, blue, UV) and falloff `reach2` (`R²`, cells squared; squared
    /// when `soft`), drawn times `factor`. `None` when there is no more room: basic light's
    /// cells take it.
    pub fn light(
        &mut self,
        at: Vec2,
        reach2: f32,
        soft: bool,
        color: Vec4,
        factor: f32,
    ) -> Option<Light> {
        if self.lights.len() >= MAX_LIGHTS {
            return None;
        }
        let at = at - self.origin.as_vec2();
        let color = color * factor;
        self.lights.push(PointLight {
            at: at.to_array(),
            reach2,
            soft,
            rgb: color.truncate().to_array(),
            uv: color.w,
        });
        Some(Light {
            index: self.lights.len() - 1,
            factor,
        })
    }

    /// Takes `light`'s light on cell `i` with flags `flags`, `draw` what basic light would draw
    /// there (before the light's factor): true when it is drawn per pixel, false on a wall,
    /// whose light stays the cell's (the caller adds it there).
    pub fn cell(&mut self, light: &Light, i: usize, flags: u8, draw: Vec4) -> bool {
        if flags & OPAQUE != 0 {
            return false;
        }
        let centre = self.centre(i);
        let point = &self.lights[light.index];
        let [r, g, b] = point.rgb;
        let falloff = point.falloff(centre.to_array());
        self.reach[i] |= 1 << light.index;
        self.drawn[i] += draw * light.factor;
        self.falloff[i] += Vec4::new(r, g, b, point.uv) * falloff;
        true
    }

    /// The centre of cell `i`, in cells of the light grid.
    fn centre(&self, i: usize) -> Vec2 {
        let i = i as u32;
        Vec2::new((i % self.size.x) as f32, (i / self.size.x) as f32) + 0.5
    }

    /// Scales what basic light draws of the snapshot's lights on cell `i` (light easing in).
    pub fn scale(&mut self, i: usize, share: Vec4) {
        self.drawn[i] *= share;
    }

    /// The point sources, and what of their light goes to the cells after all, by cell (red,
    /// green, blue, UV, the colours' factors applied). A cell's share of a channel is what basic
    /// light draws of it at the centre over the falloff there (1 where both are none); where it
    /// is beyond what its byte holds, or there is light where the falloff has none, the cell
    /// takes their light as basic light does.
    pub fn finish(mut self) -> (SourceLight, Vec<Vec4>) {
        let n = self.reach.len();
        let mut share = vec![[0u8; 4]; n];
        let mut back = vec![Vec4::ZERO; n];
        for i in 0..n {
            if self.reach[i] == 0 {
                continue;
            }
            let (drawn, falloff) = (self.drawn[i].to_array(), self.falloff[i].to_array());
            let ratios = [0, 1, 2, 3].map(|c| match (drawn[c] > NONE, falloff[c] > NONE) {
                (_, true) => Some(drawn[c] / falloff[c]).filter(|r| *r <= MAX_SHARE),
                (false, false) => Some(1.0),
                (true, false) => None,
            });
            if let [Some(r), Some(g), Some(b), Some(uv)] = ratios {
                share[i] = [r, g, b, uv].map(share_byte);
                continue;
            }
            back[i] = self.drawn[i];
            self.reach[i] = 0;
        }
        let lights = SourceLight {
            lights: self.lights,
            reach: self.reach,
            share,
        };
        (lights, back)
    }
}

#[cfg(test)]
#[path = "light_sources_tests.rs"]
mod tests;

/// A light the [`Collector`] took: its bit, and the factor its colour carries.
pub struct Light {
    index: usize,
    factor: f32,
}
