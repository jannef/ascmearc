//! The still parts of a painting, made once for a window: the dabs of the lattice (the land,
//! the water, the sky) and the wash under them. The sky's own dabs are in `heavens.rs`, the
//! water's in `water.rs`, the features' in `features.rs`.

use super::easel::{Easel, lin, nth};
use super::land::{Land, Tint, falloff, lava_color};
use super::noise::{draw, draw3, hash, smooth, unit};
use super::{Painting, water::Glint};
use crate::looks::TitleScene;
use glam::{IVec2, Vec2, Vec3};

/// Salt of the lattice's dabs.
const DAB: u64 = 0x2545_f491_4f6c_dd1d;

/// How much darker the wash under the land's dabs is than the dabs.
const UNDER: f32 = 0.5;

/// What makes a dab's light come and go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waver {
    Still,
    /// A star's twinkle, a window's candle, lava: the `flicker` switch.
    Flicker,
    /// Water's glitter: the `glyph_animation` switch.
    Glitter,
}

/// One dab that stays where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    /// Its middle, in pixels.
    pub at: Vec2,
    pub ch: char,
    pub tint: Tint,
    pub alpha: f32,
    pub scale: f32,
    pub turn: f32,
    /// What makes its light come and go, and how much of it it loses at the low point of its
    /// beat; the beats a second, and where in its beat it is at time 0.
    pub waver: (Waver, f32),
    pub rate: f32,
    pub phase: f32,
    /// A cloud before it hides it (a star, the moon).
    pub veiled: bool,
}

/// A cell of the wash under the dabs: its still colour, what the breathing lights add, and
/// how open to the sky it is (1 open sky, where a cloud veils it and a flash lights it; 0
/// land or water; between the two just under a crest).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    pub tint: Tint,
    pub sky: f32,
}

/// Paints the still parts of a scene.
pub struct Painter<'a> {
    pub land: &'a Land<'a>,
}

impl Painter<'_> {
    pub fn scene(&self) -> &TitleScene {
        self.land.scene
    }

    pub fn easel(&self) -> &Easel {
        &self.land.easel
    }

    pub fn calm(&self, at: Vec2) -> f32 {
        Painting::calm(self.scene(), self.easel(), at)
    }

    /// The open sky's colour at the pixel `at`: the wash from the horizon up, and the air
    /// each light lights about it.
    pub fn air(&self, at: Vec2) -> Tint {
        let (scene, easel) = (self.scene(), self.easel());
        let sky = &scene.sky;
        let t = smooth(easel.up(at.y) / sky.height);
        let mut tint = Tint {
            base: lin(sky.horizon).lerp(lin(sky.zenith), t),
            warm: Vec3::ZERO,
        };
        for light in &scene.lights {
            let near = falloff(at - easel.place(light.at), light.reach * easel.span);
            let halo = lin(light.color) * light.halo * near;
            if light.breathe.is_some() {
                tint.warm += halo;
            } else {
                tint.base += halo;
            }
        }
        tint
    }

    /// What is seen at the pixel `at`, the water aside: the land's colour, or the open sky's.
    pub fn seen(&self, at: Vec2) -> Tint {
        let up = self.easel().up(at.y);
        match self.land.front(at.x, up) {
            Some(r) => {
                let ground = self.land.ground(r, at.x, up);
                match ground.lava {
                    Some((i, heat)) => Tint {
                        base: lava_color(&self.scene().ridges[r].lava[i], heat),
                        warm: Vec3::ZERO,
                    },
                    None => ground.tint,
                }
            }
            None => self.air(at),
        }
    }

    /// The land before the air at the pixel `at` as the wash has it, its dark `dim` times the
    /// dabs' colour, and how much of the open sky is left there. Each ridge sinks from the
    /// colour of what stands behind it, at its crest, into its own: a cell of the wash is
    /// coarser than a crest, which is the dabs' to draw, and a row of cells that lies along
    /// one has no step where the crest crosses it.
    fn far(&self, at: Vec2, dim: f32) -> (Tint, f32) {
        let easel = self.easel();
        let up = easel.up(at.y);
        let (mut tint, mut sky) = (self.air(at), 1.0);
        for r in (0..self.scene().ridges.len()).filter(|&r| up < self.land.crest(r, at.x)) {
            let ground = self.land.ground(r, at.x, up);
            let deep = smooth(ground.depth * easel.span / (easel.cell.y * 1.5));
            tint = Tint {
                base: tint.base.lerp(ground.tint.base * dim, deep),
                warm: tint.warm.lerp(ground.tint.warm * dim, deep),
            };
            sky *= 1.0 - deep;
        }
        (tint, sky)
    }

    /// The wash under the dabs at the pixel `at`.
    pub fn under(&self, at: Vec2) -> Under {
        let dim = |tint: Tint, by: f32| Tint {
            base: tint.base * by,
            warm: tint.warm * by,
        };
        if let Some(tint) = self.mirrored(at, 0, |at| self.far(at, 1.0).0) {
            // Mostly the water's own dark: the picture in it is the dabs' to draw.
            let water = lin(self.scene().water.far);
            let own = Tint {
                base: water.lerp(tint.base, UNDER),
                warm: tint.warm * UNDER,
            };
            return Under {
                tint: dim(own, UNDER * self.calm(at)),
                sky: 0.0,
            };
        }
        let (tint, sky) = self.far(at, UNDER);
        Under {
            tint: dim(tint, self.calm(at)),
            sky,
        }
    }

    /// A dab's own shift of `tint`, and the calm on it.
    pub fn broken(&self, tint: Tint, at: Vec2, h: u32) -> Tint {
        let hue = (Vec3::ONE + draw3(h, 4) * self.scene().brush.color) * self.calm(at);
        Tint {
            base: tint.base * hue,
            warm: tint.warm * hue,
        }
    }

    /// Every place of the lattice: a dab of the land, the water, a star, or the sky, or
    /// nothing.
    pub fn lattice(
        &self,
        glints: &[Glint],
        back: &mut Vec<Dab>,
        land: &mut Vec<Dab>,
        water: &mut Vec<Dab>,
    ) {
        let (scene, easel) = (self.scene(), self.easel());
        let brush = scene.brush;
        let size = easel.lattice();
        for j in 0..size.y {
            for i in 0..size.x {
                let h = hash(scene.seed ^ DAB, IVec2::new(i, j));
                let stray = (Vec2::new(draw(h, 1), draw(h, 2)) - 0.5) * 2.0 * brush.place;
                let at = (Vec2::new(i as f32, j as f32) - 0.5 + stray) * easel.pitch;
                let dab = Dab {
                    at,
                    ch: ' ',
                    tint: Tint::default(),
                    alpha: 1.0,
                    scale: easel.scale * (1.0 + (draw(h, 8) - 0.5) * 2.0 * brush.size),
                    turn: (draw(h, 9) - 0.5) * 2.0 * brush.turn,
                    waver: (Waver::Still, 0.0),
                    rate: 0.0,
                    phase: draw(h, 10),
                    veiled: false,
                };
                let up = easel.up(at.y);
                if let Some(tint) = self.mirrored(at, h, |at| self.seen(at)) {
                    water.extend(self.water(dab, tint, glints, h));
                } else if let Some(r) = self.land.front(at.x, up) {
                    land.extend(self.ground(dab, r, h));
                } else {
                    back.extend(self.heavens(dab, h));
                }
            }
        }
    }

    /// A dab of ridge `r`.
    fn ground(&self, dab: Dab, r: usize, h: u32) -> Option<Dab> {
        let (scene, easel) = (self.scene(), self.easel());
        let ridge = &scene.ridges[r];
        let ground = self.land.ground(r, dab.at.x, easel.up(dab.at.y));
        let pick = |glyphs: &str, tone: f32| nth(glyphs, tone + (draw(h, 3) - 0.5) * 0.3);
        if let Some((i, heat)) = ground.lava {
            let lava = &ridge.lava[i];
            let tint = Tint {
                base: lava_color(lava, heat),
                warm: Vec3::ZERO,
            };
            return Some(Dab {
                ch: pick(&lava.glyphs, heat),
                tint: self.broken(tint, dab.at, h),
                waver: (Waver::Flicker, lava.flicker * (0.4 + 0.6 * draw(h, 11))),
                rate: 0.25 + 0.5 * draw(h, 12),
                turn: dab.turn * 0.3,
                ..dab
            });
        }
        // The crest is drawn whole, so the land's edge is a line; the body thins out.
        let crest = ground.depth * easel.span < easel.pitch.y * 1.6;
        if !crest && unit(h) > ridge.density {
            return None;
        }
        let stroke = (crest && !ridge.slopes.is_empty())
            .then(|| Land::steep(&ground))
            .flatten();
        let (ch, turn) = match stroke {
            Some(climbs) => (
                ridge
                    .slopes
                    .chars()
                    .nth(usize::from(!climbs))
                    .unwrap_or(' '),
                0.0,
            ),
            None => (pick(&ridge.glyphs, ground.tone), dab.turn),
        };
        Some(Dab {
            ch,
            turn,
            tint: self.broken(ground.tint, dab.at, h),
            ..dab
        })
    }
}
