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

use super::lighting::{LIT, OPAQUE};
use crate::frontend::{MAX_LIGHTS, PointLight};
use glam::{IVec2, UVec2, Vec2, Vec4};

/// The largest share of the sources' light a cell takes (the flag byte's 255, over 128).
const MAX_SHARE: f32 = 255.0 / 128.0;

/// A share as the light flags texture's blue byte holds it: 128 is 1. Decoded in `lighting.wgsl`.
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
    /// Per cell: the share byte ([`share_byte`]).
    pub share: Vec<u8>,
}

impl SourceLight {
    /// The sources' light at `p` (cells of the light grid) in cell `i` with flags `flags`, as
    /// `sources_at` in `lighting.wgsl` sums it: red, green, blue, and UV, before UV is tinted.
    pub fn sources_at(&self, i: usize, flags: u8, p: Vec2) -> Vec4 {
        if flags & (LIT | OPAQUE) != LIT {
            return Vec4::ZERO;
        }
        let reach = self.reach[i];
        let mut sum = Vec4::ZERO;
        for (bit, light) in self.lights.iter().enumerate() {
            if reach & (1 << bit) != 0 {
                let [r, g, b] = light.rgb;
                sum += Vec4::new(r, g, b, light.uv) * light.falloff(p.to_array());
            }
        }
        sum * (f32::from(self.share[i]) / 128.0)
    }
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
    /// green, blue, UV, the colours' factors applied): where the share a cell would take is
    /// beyond what its byte holds, or the falloff at its centre is nil, the cell takes their
    /// light as basic light does.
    pub fn finish(mut self) -> (SourceLight, Vec<Vec4>) {
        let n = self.reach.len();
        let mut share = vec![0u8; n];
        let mut back = vec![Vec4::ZERO; n];
        for i in 0..n {
            if self.reach[i] == 0 {
                continue;
            }
            let (drawn, falloff) = (self.drawn[i].element_sum(), self.falloff[i].element_sum());
            let ratio = drawn / falloff;
            if falloff > 1e-6 && ratio <= MAX_SHARE {
                share[i] = share_byte(ratio);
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

/// A light the [`Collector`] took: its bit, and the factor its colour carries.
pub struct Light {
    index: usize,
    factor: f32,
}
