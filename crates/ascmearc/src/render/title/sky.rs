//! The title scene's clouds and the flashes in them. A layer of cloud is noise with a threshold,
//! painted once as dabs in the cloud's own space; the wind then carries the dabs across the
//! window whole, so a cloud drifts as one painted mass and nothing in it boils. The noise
//! repeats across after a window and a little more, and so do the dabs.

use super::easel::{Easel, lin};
use super::noise::{draw, draw3, folds, hash, keys, smooth, unit};
use crate::frontend::TitleCloud;
use ascmearc_core::content::{CloudLayer, TitleFlash as Flash, TitleScene};
use glam::{IVec2, Vec2, Vec3};

const CLOUD: u64 = 0x1656_67b1_9e37_79f9;
const DAB: u64 = 0x9e37_79b9_7f4a_7c15;
const STRIKE: u64 = 0xc2b2_ae3d_27d4_eb4f;
const BEND: u64 = 0x2545_f491_4f6c_dd1d;

/// The octaves of a cloud's noise where it is painted, and where it only veils what is behind.
const FINE: u32 = 4;
const COARSE: u32 = 2;

/// How far the noise is spread about its middle before the threshold.
const SPREAD: f32 = 2.6;

/// A cloud layer on an easel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    seed: u64,
    /// The noise's wavelengths, in pixels, and how many of them across it repeats after.
    wave: Vec2,
    wrap: i32,
    /// The band's top and bottom, in pixels down the window.
    band: [f32; 2],
    /// The noise over which there is cloud, and how soft the edge is.
    threshold: f32,
    soft: f32,
    /// Pixels a second.
    wind: f32,
}

impl Layer {
    pub fn new(seed: u64, index: usize, cloud: &CloudLayer, easel: &Easel) -> Self {
        let wave = Vec2::from(cloud.size) * easel.span;
        Self {
            seed: seed ^ CLOUD.wrapping_mul(index as u64 + 1),
            wave,
            wrap: (easel.window.x / wave.x).ceil() as i32 + 1,
            band: [
                easel.window.y - cloud.height[1] * easel.span,
                easel.window.y - cloud.height[0] * easel.span,
            ],
            threshold: 1.0 - cloud.cover,
            soft: cloud.soft,
            wind: cloud.wind * easel.span,
        }
    }

    /// The width after which the layer repeats, in pixels.
    pub fn period(&self) -> f32 {
        self.wrap as f32 * self.wave.x
    }

    /// How thick the cloud is at a point of its own space (pixels), 0 to 1.
    fn cover(&self, p: Vec2, octaves: u32) -> f32 {
        let [top, bottom] = self.band;
        let t = (bottom - p.y) / (bottom - top).max(1.0);
        if !(0.0..=1.0).contains(&t) {
            return 0.0;
        }
        let edge = smooth(t.min(1.0 - t) / 0.35);
        // The noise keeps near its middle: spread it, so `cover` is about the share clouded.
        // Value noise is flat along its lattice's lines, and a threshold shows them: the
        // rows are bent by a slow noise across, so no cloud has a ruled edge.
        let q = p / self.wave;
        let bend = folds(
            self.seed ^ BEND,
            Vec2::new(q.x * 2.0, 0.5),
            2,
            Some(self.wrap * 2),
        );
        let q = Vec2::new(q.x, q.y + (bend - 0.5) * 1.6);
        let f = folds(self.seed, q, octaves, Some(self.wrap));
        let f = 0.5 + (f - 0.5) * SPREAD;
        smooth((f + (edge - 1.0) * 0.5 - self.threshold) / self.soft)
    }

    /// Where a point of the cloud's space is on the window at `time`, across, in pixels: within
    /// a period that begins a little left of the window.
    pub fn across(&self, home: f32, time: f32) -> f32 {
        let lead = (self.period() - self.window()) / 2.0;
        (home + self.wind * time).rem_euclid(self.period()) - lead
    }

    fn window(&self) -> f32 {
        (self.wrap - 1) as f32 * self.wave.x
    }

    /// How thick the cloud is over the window's point `at` at `time`, coarsely: what it hides
    /// of a star behind it, what it lays on the wash.
    pub fn veil(&self, at: Vec2, time: f32) -> f32 {
        let lead = (self.period() - self.window()) / 2.0;
        let home = at.x + lead - self.wind * time;
        self.cover(Vec2::new(home, at.y), COARSE)
    }

    /// The layer as the compose pass veils the wash with it, as [`Layer::veil`] does
    /// (`compose_light.wgsl::title_veil`, which knows its two octaves).
    pub fn wash(&self, cloud: &CloudLayer) -> TitleCloud {
        const { assert!(COARSE == 2) };
        let ([a, b], [c, d]) = (keys(self.seed), keys(self.seed ^ BEND));
        TitleCloud {
            keys: [a, b, c, d],
            band: self.band,
            wave: self.wave.to_array(),
            wrap: self.wrap as u32,
            threshold: self.threshold,
            soft: self.soft,
            wind: self.wind,
            rgb: lin(cloud.color).to_array(),
            veil: cloud.veil,
        }
    }
}

/// One dab of a cloud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puff {
    pub layer: usize,
    /// Its place in the cloud's space, in pixels.
    pub home: Vec2,
    pub ch: char,
    /// How thick the cloud is there, 0 to 1.
    pub cover: f32,
    /// The way the cloud thickens there: a light from the other side lights this dab.
    pub inward: Vec2,
    /// Its own colour shift, about 1.
    pub hue: Vec3,
    pub alpha: f32,
    pub scale: f32,
    pub turn: f32,
}

/// Paints every cloud layer's dabs, back to front.
pub fn paint(scene: &TitleScene, easel: &Easel, layers: &[Layer], out: &mut Vec<Puff>) {
    let brush = scene.brush;
    for (index, (cloud, layer)) in scene.clouds.iter().zip(layers).enumerate() {
        let glyphs: Vec<char> = cloud.glyphs.chars().collect();
        let seed = layer.seed ^ DAB;
        let pitch = easel.pitch;
        let columns = (layer.period() / pitch.x).floor() as i32;
        // The dabs' own pitch across, so that they repeat with the noise.
        let step = layer.period() / columns.max(1) as f32;
        let first = (layer.band[0] / pitch.y).floor() as i32;
        let last = (layer.band[1] / pitch.y).ceil() as i32;
        for j in first..=last {
            for i in 0..columns {
                let h = hash(seed, IVec2::new(i, j));
                let stray = Vec2::new(draw(h, 1), draw(h, 2)) - 0.5;
                let home = (Vec2::new(i as f32, j as f32) + 0.5 + stray * 2.0 * brush.place)
                    * Vec2::new(step, pitch.y);
                let cover = layer.cover(home, FINE);
                // Tone is how many dabs there are: all of them in a cloud's heart, few at
                // its edge.
                if cover < 0.03 || unit(h) > cloud.density * (0.2 + 0.8 * cover) {
                    continue;
                }
                let reach = pitch * 1.5;
                let dx = layer.cover(home + Vec2::new(reach.x, 0.0), FINE)
                    - layer.cover(home - Vec2::new(reach.x, 0.0), FINE);
                let dy = layer.cover(home + Vec2::new(0.0, reach.y), FINE)
                    - layer.cover(home - Vec2::new(0.0, reach.y), FINE);
                let inward = Vec2::new(dx, dy);
                // A short stroke laid along the cloud's edge, flatter than the edge runs.
                let along = if inward.length() > 0.02 {
                    let lie = Vec2::new(-inward.y, inward.x * 0.5);
                    (lie.y / lie.x.abs().max(1e-3)).atan() * lie.x.signum() * 0.6
                } else {
                    0.0
                };
                let tone = (cover + (draw(h, 3) - 0.5) * 0.35).clamp(0.0, 0.999);
                out.push(Puff {
                    layer: index,
                    home,
                    ch: glyphs[(tone * glyphs.len() as f32) as usize],
                    cover,
                    inward: inward.clamp_length_max(1.0),
                    hue: Vec3::ONE + draw3(h, 4) * brush.color,
                    alpha: (cover * 1.8).min(1.0) * (0.7 + 0.3 * draw(h, 7)),
                    scale: easel.scale * (1.0 + (draw(h, 8) - 0.5) * 2.0 * brush.size),
                    turn: along + (draw(h, 9) - 0.5) * 2.0 * brush.turn,
                });
            }
        }
    }
}

/// A light on the clouds at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// Its place and its reach, in pixels.
    pub at: Vec2,
    pub reach: f32,
    /// Its colour at its middle.
    pub color: Vec3,
    /// A flash inside the cloud: it lights all within its reach, not only what is near it.
    pub flash: bool,
}

impl Lamp {
    /// How much of it a point `d` away takes.
    pub fn near(&self, d: Vec2) -> f32 {
        if self.flash {
            let near = (1.0 - d.length_squared() / (self.reach * self.reach)).max(0.0);
            near * near
        } else {
            super::land::falloff(d, self.reach)
        }
    }
}

/// A cloud dab's colour at the window's point `at`: its body, darker at its heart, and each
/// light on the side turned to it, shining through where the cloud is thin. `lights` are each
/// light this moment.
pub fn lit(cloud: &CloudLayer, puff: &Puff, at: Vec2, lamps: &[Lamp]) -> Vec3 {
    let heart = puff.cover * puff.cover;
    let mut rgb = lin(cloud.color).lerp(lin(cloud.shade), heart * 0.85);
    for lamp in lamps {
        let d = lamp.at - at;
        let near = lamp.near(d);
        if near <= 0.0 {
            continue;
        }
        let facing = (0.45 - 2.2 * puff.inward.dot(d.normalize_or_zero())).clamp(0.0, 1.4);
        let through = (1.0 - puff.cover) * 0.5;
        rgb += lamp.color * near * (facing + through) * cloud.lit;
    }
    rgb * puff.hue
}

/// Flash `index` of the scene at `time`, if it is on: where (pixels) and how strong (0 to 1).
/// One stroke swells and dies away; two flutter, the second weaker, as sheet lightning does.
pub fn flash(
    seed: u64,
    index: usize,
    flash: &Flash,
    easel: &Easel,
    time: f32,
) -> Option<(Vec2, f32)> {
    let [least, most] = flash.every;
    let beat = (least + most) / 2.0;
    let slot = (time / beat).floor() as i32;
    let seed = seed ^ STRIKE.wrapping_mul(index as u64 + 1);
    (slot - 1..=slot).find_map(|slot| {
        let h = hash(seed, IVec2::new(slot, 0));
        // Never in the first moment the menu stands: a slot's flash is in its later half.
        let at = (slot as f32 + 0.5) * beat + draw(h, 1) * (most - least) / 2.0;
        let t = (time - at) / flash.seconds;
        if !(0.0..1.0).contains(&t) {
            return None;
        }
        let stroke = |from: f32, to: f32, rise: f32| {
            let u = (t - from) / (to - from);
            if (0.0..1.0).contains(&u) {
                (u * rise).min(1.0) * (1.0 - u) * (1.0 - u)
            } else {
                0.0
            }
        };
        let strength = if flash.strokes > 1 {
            stroke(0.0, 0.4, 12.0).max(0.7 * stroke(0.3, 1.0, 12.0))
        } else {
            stroke(0.0, 1.0, 5.0)
        };
        let across = flash.across[0] + (flash.across[1] - flash.across[0]) * draw(h, 2);
        let up = flash.up[0] + (flash.up[1] - flash.up[0]) * draw(h, 3);
        Some((easel.place([across, up]), strength))
    })
}
