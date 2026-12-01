//! The sky's still dabs: the stars, the sky's own thin strokes along slow eddies and in rings
//! about the moon, and the moon's face.

use super::easel::{lin, nth};
use super::land::Tint;
use super::noise::{draw, folds, hash, smooth, unit};
use super::paint::{Dab, Painter, Waver};
use glam::{IVec2, Vec2, Vec3};

/// Salt of the moon's face and the sky's eddies.
const FACE: u64 = 0xd6e8_feb8_6659_fd93;

/// How far from the moon's rim the sky's strokes still ring it, in its radii.
const RINGS: f32 = 5.0;

impl Painter<'_> {
    /// A dab of the sky: a star, or one of the sky's own thin marks; none over the moon.
    pub fn heavens(&self, dab: Dab, h: u32) -> Option<Dab> {
        let (scene, easel) = (self.scene(), self.easel());
        let up = easel.up(dab.at.y);
        let (d, ring) = self.moonward(dab.at);
        if d < 1.0 {
            return None;
        }
        let stars = &scene.stars;
        let haze = smooth(up / stars.above.max(1e-3));
        if unit(h) < stars.density * haze {
            let bright = draw(h, 13).powi(3);
            let color = stars.colors
                [(draw(h, 14) * stars.colors.len() as f32) as usize % stars.colors.len()];
            let [least, most] = stars.period;
            let tint = Tint {
                base: lin(color) * (0.2 + bright * (stars.glow - 0.2)) * haze,
                warm: Vec3::ZERO,
            };
            return Some(Dab {
                ch: nth(&stars.glyphs, bright),
                tint: self.broken(tint, dab.at, h),
                scale: easel.scale * (0.8 + 0.5 * bright),
                turn: 0.0,
                waver: (Waver::Flicker, stars.twinkle * (0.3 + 0.7 * draw(h, 15))),
                rate: 1.0 / (least + (most - least) * draw(h, 16)),
                veiled: true,
                ..dab
            });
        }
        let sky = &scene.sky;
        if draw(h, 17) >= sky.density {
            return None;
        }
        let air = self.air(dab.at);
        let lift = 1.0 + sky.lift * (0.4 + 0.6 * draw(h, 19));
        let tint = Tint {
            base: air.base * lift,
            warm: air.warm * lift,
        };
        // A stroke along the sky's slow eddies, and about the moon in rings.
        let eddy = folds(scene.seed ^ FACE, dab.at / (sky.eddy * easel.span), 2, None);
        let mut turn = (eddy - 0.5) * 2.0 * sky.swirl;
        turn += (ring - turn) * smooth(1.0 - (d - 1.0) / RINGS);
        Some(Dab {
            ch: nth(&sky.glyphs, draw(h, 18)),
            tint: self.broken(tint, dab.at, h),
            turn: turn + dab.turn,
            ..dab
        })
    }

    /// How far the pixel `at` is from the moon's middle, in its radii, and the turn of a
    /// stroke that lies along a ring about it there.
    fn moonward(&self, at: Vec2) -> (f32, f32) {
        let moon = &self.scene().moon;
        let d = at - self.easel().place(moon.at);
        let ring = (-d.x / d.y.abs().max(1e-3)).atan() * d.y.signum();
        (d.length() / (moon.radius * self.easel().span), ring)
    }

    /// The moon: its lit part, in dabs set closer than the lattice's.
    pub fn moon(&self, out: &mut Vec<Dab>) {
        let (scene, easel) = (self.scene(), self.easel());
        let moon = &scene.moon;
        let radius = moon.radius * easel.span;
        let middle = easel.place(moon.at);
        let pitch = easel.pitch * 0.6;
        let reach = (Vec2::splat(radius) / pitch).ceil().as_ivec2();
        let shadow = middle - Vec2::new(2.0 * radius * (1.0 - moon.phase), 0.0);
        for j in -reach.y..=reach.y {
            for i in -reach.x..=reach.x {
                let h = hash(scene.seed ^ FACE, IVec2::new(i, j));
                let stray = (Vec2::new(draw(h, 1), draw(h, 2)) - 0.5) * 0.6;
                let at = middle + (Vec2::new(i as f32, j as f32) + stray) * pitch;
                let d = (at - middle).length() / radius;
                let up = easel.up(at.y);
                if d >= 1.0
                    || (at - shadow).length() < radius
                    || self.land.front(at.x, up).is_some()
                {
                    continue;
                }
                // Its seas: a slow noise over its face.
                let face = folds(scene.seed ^ FACE, (at - middle) / radius * 1.7, 2, None);
                let tint = Tint {
                    base: lin(moon.color) * moon.glow * (0.55 + 0.75 * face),
                    warm: Vec3::ZERO,
                };
                out.push(Dab {
                    at,
                    ch: nth(&moon.glyphs, 1.0 - d),
                    tint: self.broken(tint, at, h),
                    alpha: 1.0,
                    scale: easel.scale,
                    turn: 0.0,
                    waver: (Waver::Still, 0.0),
                    rate: 0.0,
                    phase: 0.0,
                    veiled: true,
                });
            }
        }
    }
}
