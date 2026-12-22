//! The sheet's dabs: free glyphs smaller than a cell, set on the title scene's
//! loose lattice ([`Easel`](crate::render::title::Easel)) as the night is painted, each with its own moment on the fire's
//! front. Before the fire they are the paper's grain (fibres, foxing, the creases of its folds),
//! with the ink bled into the paper about the map's glyphs; on the fire they are the charring
//! ahead of the flames, the flames, the char, and the ash, so the burn reads finer than the
//! cells.

use super::{Brushwork, Moment, Sheet, gradient, lin, nth, pick};
use crate::render::color::LinearRgba;
use crate::render::free_glyph::FreeGlyph;
use crate::render::title::noise::{draw, draw3, folds, hash, smooth, unit};
use ascmearc_core::content::DeathScene;
use glam::{IVec2, Vec2, Vec3};
use std::f32::consts::PI;

/// Salts that keep the noises apart.
const DAB: u64 = 0x2f0e_1c3a_0000_000a;
const FOX: u64 = 0x2f0e_1c3a_0000_000b;
const CREASE: u64 = 0x2f0e_1c3a_0000_000e;
const FLAME: u64 = 0x2f0e_1c3a_0000_0006;
const MORE: u64 = 0x2f0e_1c3a_0000_000f;

/// How much brighter than its colour a flame's dab is at its hottest (over 1 it blooms), per
/// unit of the scene's `glow`.
const BLAZE: f32 = 1.5;

/// How much of `heat` a charring dab takes at the very front.
const WARM: f32 = 0.5;

/// How far a flame's dab leaps above its place, and an ash flake drifts up, in its own heights.
const LEAP: f32 = 0.35;
const DRIFT: f32 = 0.4;

/// A bled glyph's size against its cell: the ink spread into the paper about it.
const BLEED: f32 = 1.12;

/// How far either side of a fold its crease lies, in cells across it.
const CREASE_WIDTH: f32 = 0.4;

/// One dab of the sheet: where it is, its cell, its own draws, size, and turn, when it
/// catches, and what of the paper's grain it shows before then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Dab {
    /// Its middle, in pixels.
    pub(super) at: Vec2,
    pub(super) cell: usize,
    pub(super) h: u32,
    pub(super) scale: f32,
    pub(super) turn: f32,
    pub(super) catches: f32,
    pub(super) grain: Option<Grain>,
    /// Shown only as a flame: one of the more flames' dabs past one to a lattice point
    /// (`flame_dabs`).
    pub(super) flame_only: bool,
}

/// A mark of the paper's grain: a fibre, a spot of foxing, a crease. Its colour is the paper's
/// under it times `shade`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Grain {
    ch: char,
    shade: Vec3,
    alpha: f32,
    turn: f32,
}

impl Sheet {
    /// The folds across the sheet: whether each runs down (else across), and where, in cells.
    fn folds(&self, scene: &DeathScene) -> Vec<(bool, f32)> {
        let n = scene.creases as i32;
        let (down, across) = ((n + 1) / 2, n / 2);
        let size = self.size.as_vec2();
        let place = |k: i32, of: i32, along: f32, salt: i32| {
            let jitter = (unit(hash(self.seed ^ CREASE, IVec2::new(k, salt))) - 0.5) * 0.06;
            along * ((k + 1) as f32 / (of + 1) as f32 + jitter)
        };
        (0..down)
            .map(|k| (true, place(k, down, size.x, 0)))
            .chain((0..across).map(|k| (false, place(k, across, size.y, 1))))
            .collect()
    }

    /// Sets the dabs on the sheet, on the title's lattice: each with its moment on the fire's
    /// front and its mark of the paper's grain, if any.
    pub(super) fn lay(&mut self, scene: &DeathScene, work: Brushwork) {
        let (easel, brush) = (work.easel, work.brush);
        let folds_ = self.folds(scene);
        // No dab catches after the last cell: the scene's last moment is that cell's end, and
        // a dab still on the fire then would stay there.
        let last = self.catches.iter().fold(scene.burn, |a, &b| a.max(b));
        let lattice = easel.lattice();
        let mut dabs = Vec::new();
        for j in 0..lattice.y {
            for i in 0..lattice.x {
                let h = hash(self.seed ^ DAB, IVec2::new(i, j));
                let stray = (Vec2::new(draw(h, 1), draw(h, 2)) - 0.5) * 2.0 * brush.place;
                let at = (Vec2::new(i as f32, j as f32) - 0.5 + stray) * easel.pitch;
                let q = (at - self.origin) / self.cell;
                let Some(cell) = self.index(q.floor().as_ivec2()) else {
                    continue;
                };
                let turn = (draw(h, 9) - 0.5) * 2.0 * brush.turn;
                dabs.push(Dab {
                    at,
                    cell,
                    h,
                    scale: easel.scale * (1.0 + (draw(h, 8) - 0.5) * 2.0 * brush.size),
                    turn,
                    catches: self.front.catches(q).min(last),
                    grain: self.grain(scene, q, h, &folds_),
                    flame_only: false,
                });
                // The more flames, each anywhere about the lattice point, its own moment.
                let more = scene.flame_dabs - 1.0;
                let n = more.floor() as u32 + u32::from(draw(h, 10) < more - more.floor());
                for k in 0..n {
                    // `k` in the high bits: `MORE ^ k` would be the other salts (CREASE, FOX, DAB).
                    let h = hash(self.seed ^ MORE ^ (u64::from(k) << 32), IVec2::new(i, j));
                    let stray = Vec2::new(draw(h, 1), draw(h, 2)) - 0.5;
                    let at = (Vec2::new(i as f32, j as f32) - 0.5 + stray) * easel.pitch;
                    let q = (at - self.origin) / self.cell;
                    let Some(cell) = self.index(q.floor().as_ivec2()) else {
                        continue;
                    };
                    dabs.push(Dab {
                        at,
                        cell,
                        h,
                        scale: easel.scale * (1.0 + (draw(h, 8) - 0.5) * 2.0 * brush.size),
                        turn: (draw(h, 9) - 0.5) * 2.0 * brush.turn,
                        catches: self.front.catches(q).min(last),
                        grain: None,
                        flame_only: true,
                    });
                }
            }
        }
        dabs.sort_by(|a, b| a.catches.total_cmp(&b.catches));
        self.dabs = dabs;
    }

    /// The mark of the paper's grain the dab with hash `h` at the place `q` makes, if any: on a
    /// fold a crease, its dark side and its light; where the foxing noise is high (more of it
    /// towards the rim) a spot; else, now and then, a fibre turned any way.
    fn grain(&self, scene: &DeathScene, q: Vec2, h: u32, folds_: &[(bool, f32)]) -> Option<Grain> {
        for &(down, at) in folds_ {
            let (off, along) = if down {
                (q.x - at, q.y)
            } else {
                (q.y - at, q.x)
            };
            // The fold wanders a little along its length.
            let off = off + (folds(self.seed ^ CREASE, Vec2::splat(along * 0.15), 2, None) - 0.5);
            if off.abs() < CREASE_WIDTH && draw(h, 30) < 0.9 {
                let side = if off < 0.0 { 0.62 } else { 1.15 };
                return Some(Grain {
                    ch: nth(&scene.crease_glyphs, if down { 1.0 } else { 0.0 }),
                    shade: Vec3::splat(side),
                    alpha: scene.crease * (1.0 - 0.5 * off.abs() / CREASE_WIDTH),
                    turn: (draw(h, 31) - 0.5) * 0.1,
                });
            }
        }
        let rim = self.rim(scene, q);
        let fox = folds(self.seed ^ FOX, q * Vec2::new(0.8, 1.6), 2, None) + rim * 0.4;
        if fox > 1.0 - 0.45 * scene.foxing && draw(h, 32) < 0.6 {
            let stain = lin(scene.stain) / lin(scene.parchment).max(Vec3::splat(1e-3));
            return Some(Grain {
                ch: nth(&scene.fox_glyphs, draw(h, 33)),
                shade: stain * (0.75 + 0.2 * draw(h, 34)),
                alpha: 0.45 + 0.4 * draw(h, 35),
                turn: 0.0,
            });
        }
        (draw(h, 36) < scene.fibre).then(|| {
            let dark = draw(h, 37) < 0.6;
            Grain {
                ch: nth(&scene.fibre_glyphs, draw(h, 38)),
                shade: Vec3::splat(if dark { 0.78 } else { 1.1 }) + draw3(h, 39) * 0.04,
                alpha: 0.3 + 0.3 * draw(h, 42),
                turn: (draw(h, 43) - 0.5) * PI,
            }
        })
    }

    /// How much of what is drawn on the paper `since` seconds after the place caught (less
    /// than 0: not yet) is still to be seen: all of it until the charring comes, then less as
    /// the paper darkens, none once it burns.
    pub(super) fn unscorched(&self, since: f32) -> f32 {
        if since >= 0.0 {
            0.0
        } else if since > -self.scorching {
            -since / self.scorching
        } else {
            1.0
        }
    }

    /// Every free glyph of the sheet at moment `m` into `out`, bottom to top: the ink bled
    /// into the paper about the map's glyphs, the paper's grain, the creatures, and the fire's
    /// dabs. Nothing is brighter than `most` (1 without bloom).
    pub fn marks(&self, scene: &DeathScene, m: Moment, most: f32, out: &mut Vec<FreeGlyph>) {
        let glyph = |at, ch, rgb, alpha| self.mark(at, ch, rgb, alpha, most);
        // The ink bled into the paper: each inked cell's glyph again, a little larger, faint.
        if scene.bleed > 0.0 {
            for (i, cell) in self.cells.iter().enumerate() {
                let (strength, since) = (self.ink[i], m.t - self.catches[i]);
                if cell.ch == ' ' || strength <= 0.0 || since >= 0.0 {
                    continue;
                }
                let p = self.papered(scene, i, m.t);
                let alpha = scene.bleed * strength * p * self.unscorched(since);
                if alpha <= 0.0 {
                    continue;
                }
                let c = IVec2::new(i as i32 % self.size.x, i as i32 / self.size.x) + self.at;
                let middle = self.origin + (c.as_vec2() + 0.5) * self.cell;
                out.push(FreeGlyph {
                    scale: BLEED,
                    ..glyph(middle, cell.ch, self.paper[i].0 * self.tone[i], alpha)
                });
            }
        }
        // The paper's grain, as much of it as the cell under it has turned.
        for d in &self.dabs {
            let Some(grain) = d.grain else { continue };
            let since = m.t - d.catches;
            let p = self.papered(scene, d.cell, m.t);
            let alpha = grain.alpha * p * self.unscorched(since);
            if alpha <= 0.0 {
                continue;
            }
            let paper = self.paper[d.cell].1 * self.tone[d.cell];
            out.push(FreeGlyph {
                scale: d.scale,
                turn: grain.turn,
                ..glyph(d.at, grain.ch, paper * grain.shade, alpha)
            });
        }
        out.extend(self.glyphs(scene, m));
        // The fire: the dabs from those charring to those whose ash is gone.
        let (first, last) = (m.t - self.gone(scene), m.t + self.scorching);
        let from = self.dabs.partition_point(|d| d.catches <= first);
        let to = self.dabs.partition_point(|d| d.catches < last);
        out.extend((self.dabs[from..to].iter()).filter_map(|d| self.fire(scene, d, m, most)));
    }

    /// A glyph with its middle at `at`, its colour `rgb` (linear, no brighter than `most`).
    fn mark(&self, at: Vec2, ch: char, rgb: Vec3, alpha: f32, most: f32) -> FreeGlyph {
        let rgb = rgb.max(Vec3::ZERO).min(Vec3::splat(most));
        let color = LinearRgba::new(rgb.x, rgb.y, rgb.z, alpha);
        FreeGlyph::upright(at - self.cell / 2.0, ch, color)
    }

    /// The dab `d` on the fire at moment `m`, if it shows (one of the more flames only while
    /// it is a flame). Ahead of the front a mark of
    /// scorching, browner and denser as the flames near; on the front a flame leaping and
    /// flickering, hot to cooling; behind it char, a few of its marks still smouldering; then a
    /// flake of ash (only `ash_dabs` of them), fading and drifting up as the night comes
    /// through.
    pub(super) fn fire(
        &self,
        scene: &DeathScene,
        d: &Dab,
        m: Moment,
        most: f32,
    ) -> Option<FreeGlyph> {
        let dab = |at, ch, rgb, alpha, scale, turn| FreeGlyph {
            scale,
            turn,
            ..self.mark(at, ch, rgb, alpha, most)
        };
        let since = m.t - d.catches;
        let h = d.h;
        if d.flame_only && !(0.0..self.burning).contains(&since) {
            return None;
        }
        if since < 0.0 {
            let k = 1.0 + since / self.scorching.max(1e-3);
            // Each dab comes in at its own share of the band: few at its leading edge.
            let gate = draw(h, 50) * 0.7;
            if k <= gate {
                return None;
            }
            let alpha = smooth((k - gate) / 0.3);
            let dark = (k + 0.25 * draw(h, 51)).min(1.0);
            let front = ((k - 0.8) / 0.2).max(0.0);
            let rgb = self.scorch(scene, dark) * self.tone[d.cell]
                + lin(scene.heat) * WARM * front * front;
            let ch = nth(&scene.scorch_glyphs, k + (draw(h, 52) - 0.5) * 0.3);
            return Some(dab(d.at, ch, rgb, alpha, d.scale, d.turn));
        }
        if since < self.burning {
            let k = since / self.burning.max(1e-3);
            let beat = if m.flicker {
                (m.t * scene.flicker + draw(h, 53) * 4.0) as i32
            } else {
                0
            };
            let b = hash(self.seed ^ FLAME, IVec2::new(h as i32, beat));
            let ch = pick(&scene.flame_glyphs, b).unwrap_or('^');
            let rgb = gradient(&scene.flame, k) * (1.0 + scene.glow * BLAZE * (1.0 - k));
            let size = d.scale * (1.0 + 0.4 * (1.0 - k));
            let leap = self.cell.y * size * LEAP * (0.3 + 0.7 * draw(b, 1));
            let sway = (draw(b, 2) - 0.5) * self.cell.x * size * 0.3;
            let at = d.at + Vec2::new(sway, -leap);
            let turn = (draw(b, 3) - 0.5) * 0.5;
            return Some(dab(at, ch, rgb, 1.0, size, turn));
        }
        let char = lin(scene.char);
        if since < self.burning + self.charring {
            let k = (since - self.burning) / self.charring.max(1e-3);
            let ch = nth(&scene.char_glyphs, draw(h, 54));
            let mut rgb = char;
            if draw(h, 55) < scene.smoulder {
                let ember = gradient(&scene.flame, 0.5 + 0.5 * k);
                rgb += ember * (1.0 - k) * (1.0 + scene.glow * BLAZE * 0.5);
            }
            return Some(dab(d.at, ch, rgb, 1.0, d.scale, d.turn));
        }
        if draw(h, 56) >= scene.ash_dabs {
            return None;
        }
        let k = (since - self.burning - self.charring) / scene.ash.max(1e-3);
        let ch = pick(&scene.ash_glyphs, h).unwrap_or('.');
        let rgb = lin(scene.ash_color) * (0.75 + 0.4 * draw(h, 57));
        let size = d.scale * (1.0 - 0.3 * k);
        let at = d.at - Vec2::new(0.0, self.cell.y * size * DRIFT * k * draw(h, 58));
        Some(dab(at, ch, rgb, 1.0 - smooth(k), size, d.turn))
    }
}
