//! The sheet's dabs: free glyphs smaller than a cell, set on the title scene's
//! loose lattice ([`Easel`](crate::render::title::Easel)) as the night is painted, each with its
//! own moment on the fire's front. Before the fire they are the paper's grain (fibres, foxing, the
//! creases of its folds); on the fire they are the charring ahead of the flames, the flames, the
//! char, and the ash.

use super::{Brushwork, Sheet, WARM, gradient, lin, pick, share};
use crate::looks::DeathScene;
use crate::render::free_glyph::FreeGlyph;
use crate::render::title::noise::{draw, draw3, folds, hash, smooth, unit};
use crate::render::title::{Mark, nth};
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

/// How far a flame's dab leaps above its place, and an ash flake drifts up, in its own heights.
const LEAP: f32 = 0.35;
const DRIFT: f32 = 0.4;

/// How far either side of a fold its crease lies, in cells across it.
const CREASE_WIDTH: f32 = 0.4;

/// One dab of the sheet: where it is, its cell, its own draws, size, and turn, when it
/// catches, and what of the paper's grain it shows before then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Dab {
    /// Its middle, in cells.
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
        let size = self.span;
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
                let q = at / easel.cell;
                let Some(cell) = self.index(q.floor().as_ivec2()) else {
                    continue;
                };
                let turn = (draw(h, 9) - 0.5) * 2.0 * brush.turn;
                dabs.push(Dab {
                    at: q,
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
                    let q = at / easel.cell;
                    let Some(cell) = self.index(q.floor().as_ivec2()) else {
                        continue;
                    };
                    dabs.push(Dab {
                        at: q,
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

    /// Every free glyph of the sheet at `t` into `out`, bottom to top: the paper's grain, and the
    /// fire's dabs (the flames flickering or not). A cell of the sheet is `texel` pixels, one of
    /// the glyphs' `cell`. Nothing is brighter than `most` (1 without bloom).
    pub fn marks(
        &self,
        scene: &DeathScene,
        (t, flicker): (f32, bool),
        most: f32,
        (texel, cell): (Vec2, Vec2),
        out: &mut Vec<FreeGlyph>,
    ) {
        let mut mark = |m: Mark| {
            let at = m.at * texel;
            out.push(Mark { at, ..m }.glyph(cell, most));
        };
        // The paper's grain, with the last of the picture's patches to turn to paper.
        let [from, to] = scene.paper;
        let turned = share([from + (to - from) * scene.patchy, to], t);
        for d in &self.dabs {
            let Some(grain) = d.grain else { continue };
            let alpha = grain.alpha * turned * self.unscorched(t - d.catches);
            if alpha > 0.0 {
                mark(Mark {
                    at: d.at,
                    ch: grain.ch,
                    rgb: self.paper[d.cell] * grain.shade,
                    alpha,
                    scale: d.scale,
                    turn: grain.turn,
                    behind: false,
                });
            }
        }
        // The fire: the dabs from those charring to those whose ash is gone.
        let (first, last) = (t - self.gone(scene), t + self.scorching);
        let from = self.dabs.partition_point(|d| d.catches <= first);
        let to = self.dabs.partition_point(|d| d.catches < last);
        let fire = self.dabs[from..to].iter();
        (fire.filter_map(|d| self.fire(scene, d, t, flicker))).for_each(mark);
    }

    /// The dab `d` on the fire at `t`, if it shows (one of the more flames only while
    /// it is a flame). Ahead of the front a mark of
    /// scorching, browner and denser as the flames near; on the front a flame leaping and
    /// flickering, hot to cooling; behind it char, a few of its marks still smouldering; then a
    /// flake of ash (only `ash_dabs` of them), fading and drifting up as the night comes
    /// through.
    pub(super) fn fire(&self, scene: &DeathScene, d: &Dab, t: f32, flicker: bool) -> Option<Mark> {
        let dab = |at, ch, rgb, alpha, scale, turn| Mark {
            at,
            ch,
            rgb,
            alpha,
            scale,
            turn,
            behind: false,
        };
        let since = t - d.catches;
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
            let rgb = self.scorch(scene, dark) * self.paper[d.cell]
                / lin(scene.parchment).max(Vec3::splat(1e-3))
                + lin(scene.heat) * WARM * front * front;
            let ch = nth(&scene.scorch_glyphs, k + (draw(h, 52) - 0.5) * 0.3);
            return Some(dab(d.at, ch, rgb, alpha, d.scale, d.turn));
        }
        if since < self.burning {
            let k = since / self.burning.max(1e-3);
            let beat = if flicker {
                (t * scene.flicker + draw(h, 53) * 4.0) as i32
            } else {
                0
            };
            let b = hash(self.seed ^ FLAME, IVec2::new(h as i32, beat));
            let ch = pick(&scene.flame_glyphs, b).unwrap_or('^');
            let rgb = gradient(&scene.flame, k) * (1.0 + scene.glow * BLAZE * (1.0 - k));
            let size = d.scale * (1.0 + 0.4 * (1.0 - k));
            let leap = size * LEAP * (0.3 + 0.7 * draw(b, 1));
            let sway = (draw(b, 2) - 0.5) * size * 0.3;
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
        let at = d.at - Vec2::new(0.0, size * DRIFT * k * draw(h, 58));
        Some(dab(at, ch, rgb, 1.0 - smooth(k), size, d.turn))
    }
}
