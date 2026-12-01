//! The hand-drawn features: each character of a feature's rows is one dab, on a lattice of
//! its own, its bottom row on its ridge. Its inked characters are lights (a lit window), and
//! the water under each carries a streak of it.

use super::easel::lin;
use super::land::{Tint, lights};
use super::noise::{draw, hash};
use super::paint::{Dab, Painter, Waver};
use super::water::Glint;
use glam::{IVec2, Vec2, Vec3};

/// Salt of the features' dabs.
const FEATURE: u64 = 0x9fb2_1c65_1e98_df25;

impl Painter<'_> {
    /// The features' dabs into `out`, their lights into `glints`.
    pub fn features(&self, out: &mut Vec<Dab>, glints: &mut Vec<Glint>) {
        let (scene, easel) = (self.scene(), self.easel());
        for (f, feature) in scene.features.iter().enumerate() {
            let middle = feature.at * easel.window.x;
            let foot = easel.place([0.0, self.land.crest(feature.ridge, middle)]).y
                + feature.sink * easel.pitch.y;
            let width = feature.rows[0].chars().count() as f32;
            let rows = feature.rows.len() as f32;
            for (r, row) in feature.rows.iter().enumerate() {
                for (c, ch) in row.chars().enumerate() {
                    if ch == ' ' {
                        continue;
                    }
                    let cell = Vec2::new(c as f32 + 0.5 - width / 2.0, r as f32 + 0.5 - rows);
                    let at = Vec2::new(middle, foot) + cell * easel.pitch;
                    let h = hash(
                        scene.seed ^ FEATURE.wrapping_mul(f as u64 + 1),
                        IVec2::new(c as i32, r as i32),
                    );
                    let lit = lights(scene, easel, at);
                    let mut dab = Dab {
                        at,
                        ch,
                        tint: Tint {
                            base: lin(feature.color) + lit.base * feature.lit,
                            warm: lit.warm * feature.lit,
                        },
                        alpha: 1.0,
                        scale: easel.scale,
                        turn: 0.0,
                        waver: (Waver::Still, 0.0),
                        rate: 0.0,
                        phase: draw(h, 10),
                        veiled: false,
                    };
                    match feature.inks.get(&ch) {
                        Some(ink) if draw(h, 24) >= ink.dark => {
                            let rgb = lin(ink.color) * ink.glow * (0.7 + 0.3 * draw(h, 25));
                            dab.tint = Tint {
                                base: rgb * self.calm(at),
                                warm: Vec3::ZERO,
                            };
                            dab.waver = (Waver::Flicker, ink.flicker * (0.3 + 0.7 * draw(h, 11)));
                            dab.rate = 0.3 + 1.2 * draw(h, 12);
                            glints.push(Glint {
                                at,
                                rgb,
                                width: easel.pitch.x * 1.2,
                            });
                        }
                        _ => dab.tint = self.broken(dab.tint, at, h),
                    }
                    out.push(dab);
                }
            }
        }
    }
}
