//! The title scene's land: the ridges' crests, what stands before what, and the colour of a
//! point of a ridge under the night and the lights. Pure functions of the scene and the easel.

use super::noise::{folds, smooth};
use super::{Easel, lin};
use ascmearc_core::content::{TitleLava as Lava, TitleLight, TitleRidge as Ridge, TitleScene};
use glam::{Vec2, Vec3};

const RIDGE: u64 = 0x1656_67b1_9e37_79f9;
const LAVA: u64 = 0x27d4_eb2f_1656_67c5;

/// How steep a crest must be for a slope's stroke, in spans up for a span across.
const STEEP: f32 = 0.22;

/// The colour of a point: what is always there, and what the breathing lights add (it swells
/// with them).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tint {
    pub base: Vec3,
    pub warm: Vec3,
}

/// A point of a ridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub tint: Tint,
    /// 0 dark to 1 bright: which glyph of the ramp.
    pub tone: f32,
    /// How far under the crest it lies, in spans, and the crest's climb there.
    pub depth: f32,
    pub slope: f32,
    /// The lava it is in: which of the ridge's, and its heat there (0 to 1).
    pub lava: Option<(usize, f32)>,
}

/// The land of a scene on an easel: every ridge's crest, a pixel column at a time.
pub struct Land<'a> {
    pub scene: &'a TitleScene,
    pub easel: Easel,
    /// For each ridge, the crest's height in spans at each pixel column of the window.
    crests: Vec<Vec<f32>>,
}

impl<'a> Land<'a> {
    pub fn new(scene: &'a TitleScene, easel: Easel) -> Self {
        let columns = easel.window.x.ceil().max(1.0) as usize + 1;
        let crests = (scene.ridges.iter().enumerate())
            .map(|(r, ridge)| {
                (0..columns)
                    .map(|x| crest(scene.seed, r, ridge, &easel, x as f32))
                    .collect()
            })
            .collect();
        Self {
            scene,
            easel,
            crests,
        }
    }

    /// Ridge `r`'s crest at pixel column `x`, in spans.
    pub fn crest(&self, r: usize, x: f32) -> f32 {
        let row = &self.crests[r];
        row[(x.max(0.0) as usize).min(row.len() - 1)]
    }

    fn slope(&self, r: usize, x: f32) -> f32 {
        let reach = (self.easel.pitch.x * 1.5).max(1.0);
        (self.crest(r, x + reach) - self.crest(r, x - reach)) * self.easel.span / (2.0 * reach)
    }

    /// The nearest ridge that covers the point `x` across (pixels) and `up` (spans).
    pub fn front(&self, x: f32, up: f32) -> Option<usize> {
        (0..self.crests.len())
            .rev()
            .find(|&r| up < self.crest(r, x))
    }

    /// The highest land at pixel column `x`, in spans (the water's level if that is higher).
    pub fn skyline(&self, x: f32) -> f32 {
        let water = self.scene.water.as_ref().map_or(0.0, |w| w.level);
        (0..self.crests.len())
            .map(|r| self.crest(r, x))
            .fold(water, f32::max)
    }

    /// The point of ridge `r` at `x` across (pixels) and `up` (spans).
    pub fn ground(&self, r: usize, x: f32, up: f32) -> Ground {
        let (scene, easel) = (self.scene, &self.easel);
        let ridge = &scene.ridges[r];
        let crest = self.crest(r, x);
        let depth = (crest - up).max(0.0);
        let slope = self.slope(r, x);
        let floor = scene.water.as_ref().map_or(0.0, |w| w.level);
        let body = smooth(depth / (crest - floor).max(0.02) * 1.3);
        let mut base = lin(ridge.color).lerp(lin(ridge.foot), body);
        let mut tone = 0.45 * (1.0 - body);
        if let (Some(rim), Some(moon)) = (ridge.rim, &scene.moon) {
            // The side turned to the moon takes its light, most at the crest.
            let toward = (x - easel.place(moon.at).x).signum();
            let facing = (0.55 + 1.6 * slope * toward).clamp(0.08, 1.0);
            let k = (-depth / ridge.rim_depth.max(1e-4)).exp() * facing;
            base = base.lerp(lin(rim), k);
            tone += 0.55 * k;
        }
        let at = Vec2::new(x, easel.window.y - up * easel.span);
        let mut tint = Tint {
            base,
            warm: Vec3::ZERO,
        };
        if ridge.lit > 0.0 {
            let lit = lights(scene, easel, at);
            tint.base += lit.base * ridge.lit;
            tint.warm += lit.warm * ridge.lit;
            tone += (lit.base + lit.warm).max_element() * ridge.lit * 2.0;
        }
        let lava = (ridge.lava.iter().enumerate())
            .filter_map(|(i, lava)| Some((i, heat(scene.seed, r, i, lava, self, x, up)?)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        Ground {
            tint,
            tone: tone.clamp(0.0, 1.0),
            depth,
            slope,
            lava,
        }
    }

    /// Whether the crest at this point is steep enough for a slope's stroke: +1 climbing to
    /// the right, -1 falling.
    pub fn steep(ground: &Ground) -> Option<bool> {
        (ground.slope.abs() > STEEP).then_some(ground.slope > 0.0)
    }
}

/// A ridge's crest at pixel column `x`, in spans: its height, folded by noise, sunk at its
/// ends, with its peaks on it.
fn crest(seed: u64, r: usize, ridge: &Ridge, easel: &Easel, x: f32) -> f32 {
    let across = x / easel.span;
    let seed = seed ^ RIDGE.wrapping_mul(r as u64 + 1);
    let n = folds(seed, Vec2::new(across / ridge.grain, 0.5), 4, None);
    let sharp = 1.0 - (2.0 * n - 1.0).abs() * 2.0;
    let n = (2.0 * n - 1.0) * (1.0 - ridge.sharp) + sharp * ridge.sharp;
    let mut h = ridge.height + ridge.rough * n;
    for peak in &ridge.peaks {
        let d = (across - peak.at * easel.window.x / easel.span).abs() / peak.width;
        if d >= 1.0 {
            continue;
        }
        // Hollow flanks, steeper to the top; the crater is a bite out of the top.
        let cone = |d: f32| peak.height * (1.0 - d).powf(1.7);
        let lip = (peak.crater / 2.0 / peak.width).min(1.0);
        h += if d < lip {
            cone(lip) - 0.45 * peak.crater * (1.0 - (d / lip) * (d / lip))
        } else {
            cone(d)
        };
    }
    let [from, to] = ridge
        .between
        .map(|share| share * easel.window.x / easel.span);
    let edge = (across - from).min(to - across);
    if edge < 0.0 {
        return -1.0;
    }
    if ridge.taper > 0.0 {
        h -= (1.0 - smooth(edge / ridge.taper)) * (h + 0.05);
    }
    h
}

/// How hot the point is with ridge `r`'s lava `i`: none outside the stream, 1 in its middle at
/// the crest, cooling down its length and to its banks.
fn heat(seed: u64, r: usize, i: usize, lava: &Lava, land: &Land, x: f32, up: f32) -> Option<f32> {
    let easel = &land.easel;
    let source = lava.at * easel.window.x;
    let run = land.crest(r, source) - up;
    if !(0.0..=lava.length).contains(&run) {
        return None;
    }
    let seed = seed ^ LAVA.wrapping_mul((r * 16 + i) as u64 + 1);
    let stray = folds(seed, Vec2::new(run / lava.length * 3.0, 0.5), 2, None) - 0.5;
    let along = run / lava.length;
    let middle =
        source / easel.span + lava.lean * run + lava.wander * 2.0 * stray * smooth(along * 4.0);
    let width = lava.width * (0.6 + 0.4 * (1.0 - along));
    let off = ((x / easel.span - middle) / (width / 2.0)).abs();
    (off < 1.0).then(|| (1.0 - along).powf(0.8) * (1.0 - off * off))
}

/// The colour of `lava` at `heat`: its first colour hottest, its last coolest, times its glow.
pub fn lava_color(lava: &Lava, heat: f32) -> Vec3 {
    let n = lava.colors.len();
    let t = (1.0 - heat).clamp(0.0, 1.0) * (n - 1) as f32;
    let i = (t.floor() as usize).min(n - 1);
    let j = (i + 1).min(n - 1);
    let color = lin(lava.colors[i]).lerp(lin(lava.colors[j]), t - i as f32);
    color * (1.0 + (lava.glow - 1.0) * heat)
}

/// How much of a light `reach` wide a point `d` from it takes: all of it at its middle, none at
/// its reach; most of it is lost near the light, and a long faint skirt goes on to the reach.
pub fn falloff(d: Vec2, reach: f32) -> f32 {
    let q = d.length_squared() / (reach * reach);
    let near = (1.0 - q).max(0.0);
    near * near / (1.0 + 10.0 * q)
}

/// One light's colour at its middle.
pub fn glare(light: &TitleLight) -> Vec3 {
    lin(light.color) * light.strength
}

/// What the scene's lights lay on the point `at` (pixels): the steady ones, and the ones that
/// breathe.
pub fn lights(scene: &TitleScene, easel: &Easel, at: Vec2) -> Tint {
    let mut tint = Tint::default();
    for light in &scene.lights {
        let lit = glare(light) * falloff(at - easel.place(light.at), light.reach * easel.span);
        if light.breathe.is_some() {
            tint.warm += lit;
        } else {
            tint.base += lit;
        }
    }
    tint
}
