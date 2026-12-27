//! The water: its own colour, the picture it mirrors (on its head, taller, broken sideways by
//! the ripples), a streak under every light held over it, and the glitter.

use super::easel::{lin, nth};
use super::land::Tint;
use super::noise::{draw, smooth, unit};
use super::paint::{Dab, Painter, Waver};
use glam::{Vec2, Vec3};

/// A light held over the water (a lit window, the moon): the water under it carries a streak
/// of it.
pub struct Glint {
    pub at: Vec2,
    pub rgb: Vec3,
    /// Its streak's width at the surface, in pixels.
    pub width: f32,
}

impl Painter<'_> {
    /// The water's own colour at the pixel `at` under its surface, and what it mirrors there
    /// of the picture `seen` over it; `None` above the surface.
    pub fn mirrored(&self, at: Vec2, h: u32, seen: impl Fn(Vec2) -> Tint) -> Option<Tint> {
        let (scene, easel) = (self.scene(), self.easel());
        let water = &scene.water;
        let depth = water.level - easel.up(at.y);
        if depth < 0.0 {
            return None;
        }
        let own = lin(water.far).lerp(lin(water.near), smooth(depth / water.level.max(1e-3)));
        // The picture stands on its head under the surface, taller, broken sideways by the
        // ripples, the more the nearer.
        let shift =
            (draw(h, 20) - 0.5) * 2.0 * water.ripple * (0.3 + depth / water.level.max(1e-3));
        let above = easel.place([0.0, water.level + depth / water.stretch]);
        let seen = seen(Vec2::new(at.x + shift * easel.span, above.y));
        Some(Tint {
            base: own + seen.base * water.mirror,
            warm: seen.warm * water.mirror,
        })
    }

    /// A dab of the water: `mirrored` and a streak of each of the `glints`.
    pub fn water(&self, dab: Dab, mirrored: Tint, glints: &[Glint], h: u32) -> Option<Dab> {
        let (scene, easel) = (self.scene(), self.easel());
        let water = &scene.water;
        if unit(h) > water.density {
            return None;
        }
        let surface = easel.place([0.0, water.level]).y;
        let depth = (dab.at.y - surface).max(0.0);
        let mut tint = mirrored;
        // A light's streak: straight down from it, widening and fading, in broken pieces.
        for glint in glints {
            let width = glint.width + depth * 0.1;
            let off = (dab.at.x - glint.at.x) / width;
            let length = (surface - glint.at.y).max(easel.pitch.y) * 4.0 + easel.span * 0.03;
            if off.abs() < 2.0 && depth < length {
                let piece = if draw(h, 21) < 0.55 { 1.0 } else { 0.15 };
                let fade = 1.0 - depth / length;
                tint.base += glint.rgb * (-off * off).exp() * fade * fade * piece * water.mirror;
            }
        }
        let bright = (tint.base + tint.warm).max_element();
        let tone = bright * 2.5 + (draw(h, 3) - 0.5) * 0.3;
        let [least, most] = water.period;
        Some(Dab {
            ch: nth(&water.glyphs, tone),
            tint: self.broken(tint, dab.at, h),
            turn: dab.turn * 0.25,
            waver: (Waver::Glitter, water.glitter * (0.3 + 0.7 * draw(h, 22))),
            rate: 1.0 / (least + (most - least) * draw(h, 23)),
            ..dab
        })
    }
}
