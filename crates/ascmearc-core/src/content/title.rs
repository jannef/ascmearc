//! The title scene (`assets/data/title.toml`, whose header has every field): the painting behind
//! the main menu, a night skyline seen from the side and painted in small glyphs by the client
//! (`crates/ascmearc/src/render/title/`, docs/dev/rendering.md "The title scene"). Without the
//! file there is no scene: the menu stands on black. Presentation only: no rule reads it, so it
//! is not in the content fingerprint.
//!
//! Measures: a place across is a share of the window's width; a height is measured up from the
//! window's bottom in **spans** (the window's width, or `canvas.widest` window heights if that
//! is less), and so is every size.
//!
//! Load-time checks: every particle kind exists and is a continuous one (a `rate`), a feature
//! stands on a ridge there is, glyph lists are not empty, and every number is in its range
//! (the ranges are here, in [`check`]). Nothing is clamped when it is drawn.

use super::death_scene::{self, DeathScene};
use super::{Content, ContentError, GraphicsQuality, ParticleKindId};
use crate::color::Rgb;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// The scene behind the main menu.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TitleScene {
    /// What every noise and every dab's own chance is drawn from.
    pub seed: u64,
    /// How often the scene is made again and drawn, by the graphics quality.
    pub pace: Pace,
    pub canvas: Canvas,
    pub brush: Brush,
    pub calm: Calm,
    /// The menu's window as frosted glass over the painting; without it the window is opaque.
    #[serde(default)]
    pub frost: Option<Frost>,
    pub sky: Sky,
    pub stars: Stars,
    pub moon: Moon,
    #[serde(default, rename = "light")]
    pub lights: Vec<TitleLight>,
    /// Back to front.
    #[serde(default, rename = "cloud")]
    pub clouds: Vec<CloudLayer>,
    #[serde(default, rename = "flash")]
    pub flashes: Vec<Flash>,
    /// Back to front.
    #[serde(default, rename = "ridge")]
    pub ridges: Vec<Ridge>,
    #[serde(default, rename = "feature")]
    pub features: Vec<Feature>,
    pub water: Water,
    #[serde(default, rename = "field")]
    pub fields: Vec<Field>,
    #[serde(default, rename = "emitter")]
    pub emitters: Vec<Emitter>,
    /// The world behind the death screen turning to a paper map and burning away into this
    /// night (`death_scene.rs`); without it the death screen stands over the run as it ended.
    #[serde(default)]
    pub death: Option<DeathScene>,
}

impl TitleScene {
    /// Every glyph the scene is painted with (the particle kinds bring their own).
    pub fn glyphs(&self) -> BTreeSet<char> {
        let mut all = String::new();
        for glyphs in [&self.sky.glyphs, &self.stars.glyphs, &self.moon.glyphs] {
            all.push_str(glyphs);
        }
        all.extend(self.clouds.iter().map(|c| c.glyphs.as_str()));
        for ridge in &self.ridges {
            all.push_str(&ridge.glyphs);
            all.push_str(&ridge.slopes);
            all.extend(ridge.lava.iter().map(|l| l.glyphs.as_str()));
        }
        all.extend(
            self.features
                .iter()
                .flat_map(|f| f.rows.iter().map(String::as_str)),
        );
        all.push_str(&self.water.glyphs);
        if let Some(death) = &self.death {
            for glyphs in [
                &death.fibre_glyphs,
                &death.fox_glyphs,
                &death.crease_glyphs,
                &death.scorch_glyphs,
                &death.flame_glyphs,
                &death.char_glyphs,
                &death.ash_glyphs,
            ] {
                all.push_str(glyphs);
            }
        }
        all.chars().filter(|c| *c != ' ').collect()
    }
}

/// How often the scene is made again and drawn, times a second of visual time: the wash (and
/// the particles' emitters) while anything moves, the window's frames while nothing moves at
/// all (`still`), and per graphics quality the dabs and the frames.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pace {
    pub wash: f32,
    pub still: f32,
    low: Rate,
    medium: Rate,
    max: Rate,
}

impl Pace {
    /// The dabs' and the frames' rates at `quality`.
    pub fn at(&self, quality: GraphicsQuality) -> Rate {
        match quality {
            GraphicsQuality::Low => self.low,
            GraphicsQuality::Medium => self.medium,
            GraphicsQuality::Max => self.max,
        }
    }
}

/// One graphics quality's pace: how often the dabs are painted again while they move (a whole
/// number of times a wash), and at least how often a window draws the scene while nothing else
/// on the screen moves (the client rounds it up to a whole number of frames a dab moment).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rate {
    pub dabs: f32,
    pub frames: f32,
}

/// The dabs: how many across, how large against a cell of the UI, how closely set, and the
/// widest span in window heights.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    pub columns: f32,
    pub scale: [f32; 2],
    pub pitch: [f32; 2],
    pub widest: f32,
}

/// How unlike its neighbours each dab is: how far it strays from its place (in pitches), its
/// colour (each channel by its own share), its size (a share), and its turn (radians).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brush {
    pub place: f32,
    pub color: f32,
    pub size: f32,
    pub turn: f32,
}

/// The dimming behind the menu's window: the share of the light kept at its middle, and the
/// UI columns and rows from it at which nothing is dimmed any more.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calm {
    pub keep: f32,
    pub reach: [f32; 2],
}

/// The menu's window as frosted glass: the painting under it blurred by `sigma` (in cell
/// heights) and `tint` laid over the blur, `opacity` of it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frost {
    pub sigma: f32,
    pub tint: Rgb,
    pub opacity: f32,
}

/// The night sky: a wash from the horizon's colour up to the zenith's (all zenith at
/// `height`), and thin strokes over it, `lift` brighter, on `density` of the places, laid
/// along eddies `eddy` spans large that turn them up to `swirl` radians.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sky {
    pub zenith: Rgb,
    pub horizon: Rgb,
    pub height: f32,
    pub glyphs: String,
    pub lift: f32,
    pub density: f32,
    pub swirl: f32,
    pub eddy: f32,
}

/// The stars, faint glyphs to bright: on `density` of the sky's places, fading out under
/// `above`; the brightest `glow`; each losing up to `twinkle` of its light every `period`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stars {
    pub density: f32,
    pub glyphs: String,
    pub colors: Vec<Rgb>,
    pub glow: f32,
    pub twinkle: f32,
    pub period: [f32; 2],
    pub above: f32,
}

/// The moon: its place, its radius in spans, how much of the disc is dark from the left, and
/// its glyphs from the rim to the middle.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moon {
    pub at: [f32; 2],
    pub radius: f32,
    pub phase: f32,
    pub color: Rgb,
    pub glow: f32,
    pub glyphs: String,
}

/// A light: the moon's, a fire's. It colours the clouds on the side turned to it, the land,
/// the particles, and the air about it (`halo`, on the wash).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TitleLight {
    pub at: [f32; 2],
    pub color: Rgb,
    pub strength: f32,
    pub reach: f32,
    #[serde(default)]
    pub halo: f32,
    /// A slow swell of its strength: none when left out, and with the `flicker` effect off.
    pub breathe: Option<Breathe>,
}

/// `amount` of a light's strength, added and taken every `period` seconds.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Breathe {
    pub period: f32,
    pub amount: f32,
}

/// A layer of cloud: noise with a threshold in a band of heights, drifting on its own wind.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudLayer {
    pub height: [f32; 2],
    /// A cloud's length and thickness, in spans.
    pub size: [f32; 2],
    pub cover: f32,
    pub soft: f32,
    /// Spans a second, positive to the right (still with the `motion` effect off).
    pub wind: f32,
    pub color: Rgb,
    pub shade: Rgb,
    pub glyphs: String,
    pub lit: f32,
    #[serde(default)]
    pub veil: f32,
    pub density: f32,
}

/// A light that comes now and then and is gone: sheet lightning far off, a flare of the fire
/// mountain. One `strokes` swells and dies away; two flutter.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flash {
    pub across: [f32; 2],
    pub up: [f32; 2],
    pub every: [f32; 2],
    pub seconds: f32,
    pub strokes: u32,
    pub color: Rgb,
    pub strength: f32,
    pub reach: f32,
}

/// A line of land: everything under its crest is its, until a nearer ridge covers it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ridge {
    pub height: f32,
    pub rough: f32,
    pub grain: f32,
    #[serde(default)]
    pub sharp: f32,
    /// Where across it stands, sinking to nothing over `taper` spans at each end.
    #[serde(default = "whole")]
    pub between: [f32; 2],
    #[serde(default)]
    pub taper: f32,
    pub color: Rgb,
    pub foot: Rgb,
    /// The crest's own colour on the side turned to the moon, `rim_depth` spans down.
    pub rim: Option<Rgb>,
    #[serde(default)]
    pub rim_depth: f32,
    pub glyphs: String,
    /// Two strokes for a steep crest, climbing to the right and falling; empty: the body's.
    #[serde(default)]
    pub slopes: String,
    pub density: f32,
    #[serde(default)]
    pub lit: f32,
    #[serde(default, rename = "peak")]
    pub peaks: Vec<Peak>,
    #[serde(default)]
    pub lava: Vec<Lava>,
}

fn whole() -> [f32; 2] {
    [-1.0, 2.0]
}

/// A mountain on a ridge: a cone with hollow flanks, and a crater `crater` spans wide.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peak {
    pub at: f32,
    pub height: f32,
    pub width: f32,
    #[serde(default)]
    pub crater: f32,
}

/// A stream of lava down a ridge's face, from where it leaves the crest; its colours hot to
/// cooling, its glyphs cool to hot.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lava {
    pub at: f32,
    pub length: f32,
    pub width: f32,
    #[serde(default)]
    pub wander: f32,
    #[serde(default)]
    pub lean: f32,
    pub colors: Vec<Rgb>,
    pub glow: f32,
    pub glyphs: String,
    #[serde(default)]
    pub flicker: f32,
}

/// A hand-drawn thing standing on ridge `ridge`, sunk `sink` dab rows into it: each character
/// of its rows (of equal width; a space is nothing) is one dab.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub at: f32,
    pub ridge: usize,
    #[serde(default)]
    pub sink: f32,
    pub rows: Vec<String>,
    pub color: Rgb,
    #[serde(default)]
    pub lit: f32,
    /// The characters drawn another way.
    #[serde(default, rename = "ink")]
    pub inks: BTreeMap<char, Ink>,
}

/// How one character of a feature is drawn: a lit window. `dark` is the share of them drawn
/// as the rest (a house asleep).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ink {
    pub color: Rgb,
    #[serde(default = "one")]
    pub glow: f32,
    #[serde(default)]
    pub flicker: f32,
    #[serde(default)]
    pub dark: f32,
}

fn one() -> f32 {
    1.0
}

/// Water from the window's bottom up to `level`, mirroring what stands over it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    pub level: f32,
    pub far: Rgb,
    pub near: Rgb,
    pub mirror: f32,
    pub stretch: f32,
    pub ripple: f32,
    pub glyphs: String,
    pub density: f32,
    pub glitter: f32,
    pub period: [f32; 2],
}

/// A particle kind emitted on every cell of the UI's grid, on `density` of its time slots.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    #[serde(rename = "kind")]
    pub name: String,
    #[serde(skip)]
    pub kind: ParticleKindId,
    #[serde(default = "one")]
    pub density: f32,
}

/// A particle kind emitted at a place.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Emitter {
    #[serde(rename = "kind")]
    pub name: String,
    #[serde(skip)]
    pub kind: ParticleKindId,
    pub at: [f32; 2],
}

/// Checks numbers and glyph lists, naming what is wrong.
pub(super) struct Check<'a> {
    path: &'a str,
}

impl Check<'_> {
    pub(super) fn err(&self, message: String) -> ContentError {
        ContentError::new(self.path, message)
    }

    pub(super) fn within(
        &self,
        what: &str,
        v: f32,
        min: f32,
        max: f32,
    ) -> Result<(), ContentError> {
        if v.is_finite() && (min..=max).contains(&v) {
            Ok(())
        } else {
            Err(self.err(format!("{what} is {v}: it must be {min} to {max}")))
        }
    }

    /// Each of `values` within `min` to `max`.
    fn all(&self, what: &str, values: [f32; 2], min: f32, max: f32) -> Result<(), ContentError> {
        values
            .iter()
            .try_for_each(|&v| self.within(what, v, min, max))
    }

    /// A least and a most, each within `min` to `max`.
    pub(super) fn range(
        &self,
        what: &str,
        r: [f32; 2],
        min: f32,
        max: f32,
    ) -> Result<(), ContentError> {
        self.within(what, r[0], min, max)?;
        self.within(what, r[1], r[0], max)
    }

    /// A place: across within a little of the window, up within the sky.
    fn place(&self, what: &str, at: [f32; 2]) -> Result<(), ContentError> {
        self.within(what, at[0], -0.5, 1.5)?;
        self.within(what, at[1], -1.0, 4.0)
    }

    pub(super) fn glyphs(&self, what: &str, glyphs: &str, max: usize) -> Result<(), ContentError> {
        let n = glyphs.chars().count();
        if n == 0 || n > max || glyphs.chars().any(char::is_whitespace) {
            return Err(self.err(format!("{what} is 1 to {max} glyphs, none of them a blank")));
        }
        Ok(())
    }

    /// 1 to `max` colours.
    pub(super) fn colors(
        &self,
        what: &str,
        colors: &[Rgb],
        max: usize,
    ) -> Result<(), ContentError> {
        if colors.is_empty() || colors.len() > max {
            return Err(self.err(format!("{what} is 1 to {max} colours")));
        }
        Ok(())
    }

    /// The particle kind named `name`, which runs for as long as the menu stands: one with a
    /// `rate`.
    pub(super) fn kind(
        &self,
        content: &Content,
        name: &str,
    ) -> Result<ParticleKindId, ContentError> {
        let particles = content.particles();
        let id = (particles.kind_id(name))
            .ok_or_else(|| self.err(format!("unknown particle kind `{name}`")))?;
        if particles.kind(id).rate <= 0.0 {
            return Err(self.err(format!(
                "particle kind `{name}` is a burst: the scene takes a kind with a `rate`"
            )));
        }
        Ok(id)
    }
}

/// Parses and checks `data/title.toml` against the loaded particle kinds.
pub(super) fn parse(path: &str, text: &str, content: &Content) -> Result<TitleScene, ContentError> {
    let c = Check { path };
    let mut scene: TitleScene = toml::from_str(text).map_err(|e| c.err(e.to_string()))?;
    check(&c, &scene)?;
    for field in &mut scene.fields {
        c.within("field.density", field.density, 0.001, 1.0)?;
        field.kind = c.kind(content, &field.name)?;
    }
    for emitter in &mut scene.emitters {
        c.place("emitter.at", emitter.at)?;
        emitter.kind = c.kind(content, &emitter.name)?;
    }
    if let Some(death) = &mut scene.death {
        death_scene::check(&c, death, content)?;
    }
    Ok(scene)
}

/// Every number in its range, every glyph list and feature as it must be.
fn check(c: &Check, scene: &TitleScene) -> Result<(), ContentError> {
    let pace = scene.pace;
    c.within("pace.wash", pace.wash, 1.0, 60.0)?;
    c.within("pace.still", pace.still, 1.0, 240.0)?;
    for quality in GraphicsQuality::ALL {
        let (name, rate) = (quality.name(), pace.at(quality));
        c.within(&format!("pace.{name}.dabs"), rate.dabs, pace.wash, 240.0)?;
        if (rate.dabs / pace.wash).fract() != 0.0 {
            return Err(c.err(format!(
                "pace.{name}.dabs is {}: it must be a whole number of times `pace.wash`",
                rate.dabs
            )));
        }
        c.within(&format!("pace.{name}.frames"), rate.frames, 20.0, 240.0)?;
    }
    let canvas = scene.canvas;
    c.within("canvas.columns", canvas.columns, 40.0, 600.0)?;
    c.range("canvas.scale", canvas.scale, 0.1, 2.0)?;
    c.all("canvas.pitch", canvas.pitch, 0.3, 2.0)?;
    c.within("canvas.widest", canvas.widest, 0.5, 4.0)?;
    let brush = scene.brush;
    c.within("brush.place", brush.place, 0.0, 1.0)?;
    c.within("brush.color", brush.color, 0.0, 0.6)?;
    c.within("brush.size", brush.size, 0.0, 0.6)?;
    c.within("brush.turn", brush.turn, 0.0, 1.6)?;
    c.within("calm.keep", scene.calm.keep, 0.0, 1.0)?;
    c.all("calm.reach", scene.calm.reach, 1.0, 400.0)?;
    if let Some(frost) = scene.frost {
        c.within("frost.sigma", frost.sigma, 0.0, 2.0)?;
        c.within("frost.opacity", frost.opacity, 0.0, 1.0)?;
    }
    let sky = &scene.sky;
    c.within("sky.height", sky.height, 0.05, 4.0)?;
    c.glyphs("sky.glyphs", &sky.glyphs, 16)?;
    c.within("sky.lift", sky.lift, 0.0, 4.0)?;
    c.within("sky.density", sky.density, 0.0, 1.0)?;
    c.within("sky.swirl", sky.swirl, 0.0, 3.2)?;
    c.within("sky.eddy", sky.eddy, 0.01, 4.0)?;
    let stars = &scene.stars;
    c.within("stars.density", stars.density, 0.0, 0.2)?;
    c.glyphs("stars.glyphs", &stars.glyphs, 16)?;
    c.colors("stars.colors", &stars.colors, 8)?;
    c.within("stars.glow", stars.glow, 0.1, 4.0)?;
    c.within("stars.twinkle", stars.twinkle, 0.0, 1.0)?;
    c.range("stars.period", stars.period, 0.2, 60.0)?;
    c.within("stars.above", stars.above, 0.0, 4.0)?;
    let moon = &scene.moon;
    c.place("moon.at", moon.at)?;
    c.within("moon.radius", moon.radius, 0.002, 0.5)?;
    c.within("moon.phase", moon.phase, 0.0, 0.95)?;
    c.within("moon.glow", moon.glow, 0.1, 4.0)?;
    c.glyphs("moon.glyphs", &moon.glyphs, 16)?;
    for light in &scene.lights {
        c.place("light.at", light.at)?;
        c.within("light.strength", light.strength, 0.001, 8.0)?;
        c.within("light.reach", light.reach, 0.001, 4.0)?;
        c.within("light.halo", light.halo, 0.0, 1.0)?;
        if let Some(breathe) = light.breathe {
            c.within("light.breathe.period", breathe.period, 1.0, 120.0)?;
            c.within("light.breathe.amount", breathe.amount, 0.0, 0.5)?;
        }
    }
    for cloud in &scene.clouds {
        c.range("cloud.height", cloud.height, -1.0, 4.0)?;
        c.all("cloud.size", cloud.size, 0.01, 4.0)?;
        c.within("cloud.cover", cloud.cover, 0.0, 1.0)?;
        c.within("cloud.soft", cloud.soft, 0.01, 1.0)?;
        c.within("cloud.wind", cloud.wind, -0.5, 0.5)?;
        c.glyphs("cloud.glyphs", &cloud.glyphs, 16)?;
        c.within("cloud.lit", cloud.lit, 0.0, 4.0)?;
        c.within("cloud.veil", cloud.veil, 0.0, 1.0)?;
        c.within("cloud.density", cloud.density, 0.0, 1.0)?;
    }
    for flash in &scene.flashes {
        c.range("flash.across", flash.across, -0.5, 1.5)?;
        c.range("flash.up", flash.up, -1.0, 4.0)?;
        c.range("flash.every", flash.every, 1.0, 600.0)?;
        c.within("flash.seconds", flash.seconds, 0.05, 8.0)?;
        c.within("flash.strokes", flash.strokes as f32, 1.0, 2.0)?;
        c.within("flash.strength", flash.strength, 0.1, 16.0)?;
        c.within("flash.reach", flash.reach, 0.01, 2.0)?;
    }
    for ridge in &scene.ridges {
        c.within("ridge.height", ridge.height, 0.0, 4.0)?;
        c.within("ridge.rough", ridge.rough, 0.0, 1.0)?;
        c.within("ridge.grain", ridge.grain, 0.005, 4.0)?;
        c.within("ridge.sharp", ridge.sharp, 0.0, 1.0)?;
        c.range("ridge.between", ridge.between, -1.0, 2.0)?;
        c.within("ridge.taper", ridge.taper, 0.0, 4.0)?;
        c.within("ridge.rim_depth", ridge.rim_depth, 0.0, 1.0)?;
        c.glyphs("ridge.glyphs", &ridge.glyphs, 16)?;
        if !ridge.slopes.is_empty() && ridge.slopes.chars().count() != 2 {
            return Err(c.err("ridge.slopes is two glyphs, or left out".to_string()));
        }
        c.within("ridge.density", ridge.density, 0.0, 1.0)?;
        c.within("ridge.lit", ridge.lit, 0.0, 4.0)?;
        for peak in &ridge.peaks {
            c.within("ridge.peak.at", peak.at, -0.5, 1.5)?;
            c.within("ridge.peak.height", peak.height, 0.0, 4.0)?;
            c.within("ridge.peak.width", peak.width, 0.005, 4.0)?;
            c.within("ridge.peak.crater", peak.crater, 0.0, peak.width)?;
        }
        for lava in &ridge.lava {
            c.within("ridge.lava.at", lava.at, -0.5, 1.5)?;
            c.within("ridge.lava.length", lava.length, 0.001, 2.0)?;
            c.within("ridge.lava.width", lava.width, 0.0005, 0.5)?;
            c.within("ridge.lava.wander", lava.wander, 0.0, 0.5)?;
            c.within("ridge.lava.lean", lava.lean, -4.0, 4.0)?;
            c.colors("ridge.lava.colors", &lava.colors, 4)?;
            c.within("ridge.lava.glow", lava.glow, 0.1, 8.0)?;
            c.glyphs("ridge.lava.glyphs", &lava.glyphs, 16)?;
            c.within("ridge.lava.flicker", lava.flicker, 0.0, 1.0)?;
        }
    }
    for feature in &scene.features {
        c.within("feature.at", feature.at, -0.5, 1.5)?;
        if feature.ridge >= scene.ridges.len() {
            return Err(c.err(format!(
                "feature.ridge is {}: there are {} `[[ridge]]`s",
                feature.ridge,
                scene.ridges.len()
            )));
        }
        c.within("feature.sink", feature.sink, -64.0, 64.0)?;
        c.within("feature.lit", feature.lit, 0.0, 4.0)?;
        let width = feature.rows.first().map_or(0, |r| r.chars().count());
        if width == 0 || width > 200 || feature.rows.len() > 64 {
            return Err(c.err("a feature has 1 to 64 rows of 1 to 200 characters".to_string()));
        }
        if let Some(odd) = feature.rows.iter().find(|r| r.chars().count() != width) {
            return Err(c.err(format!(
                "a feature's rows differ in width: `{odd}` is not {width} wide"
            )));
        }
        for (ch, ink) in &feature.inks {
            if !feature.rows.iter().any(|r| r.contains(*ch)) {
                return Err(c.err(format!("a feature's rows have no `{ch}` to ink")));
            }
            c.within("feature.ink.glow", ink.glow, 0.0, 8.0)?;
            c.within("feature.ink.flicker", ink.flicker, 0.0, 1.0)?;
            c.within("feature.ink.dark", ink.dark, 0.0, 1.0)?;
        }
    }
    let water = &scene.water;
    c.within("water.level", water.level, 0.0, 2.0)?;
    c.within("water.mirror", water.mirror, 0.0, 1.0)?;
    c.within("water.stretch", water.stretch, 0.2, 4.0)?;
    c.within("water.ripple", water.ripple, 0.0, 0.2)?;
    c.glyphs("water.glyphs", &water.glyphs, 16)?;
    c.within("water.density", water.density, 0.0, 1.0)?;
    c.within("water.glitter", water.glitter, 0.0, 1.0)?;
    c.range("water.period", water.period, 0.2, 60.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;

    const PATH: &str = "data/title.toml";

    fn load_with(text: &str) -> Result<Content, ContentError> {
        let mut files = ContentFiles::builtin();
        files.insert(PATH, text);
        Content::load(&files)
    }

    fn shipped() -> String {
        ContentFiles::builtin().get(PATH).unwrap().to_string()
    }

    #[test]
    fn the_shipped_scene_loads_with_its_sky_its_land_and_its_particles() {
        let content = Content::builtin().unwrap();
        let scene = content.title().expect("the scene");
        assert!(!scene.clouds.is_empty() && !scene.ridges.is_empty());
        assert!(!scene.features.is_empty() && !scene.lights.is_empty());
        assert!(scene.fields.len() + scene.emitters.len() > 0);
        // Its glyphs are in the content's, so the atlas has them.
        assert!(scene.glyphs().is_subset(&content.glyphs()));
        assert!(scene.frost.is_some());
        let death = scene.death.as_ref().expect("the death scene");
        assert_eq!(content.particles().kind(death.embers).id, "death_embers");
        assert_eq!(content.particles().kind(death.ash_flakes).id, "death_ash");
    }

    #[test]
    fn without_the_file_there_is_no_scene() {
        let mut files = ContentFiles::builtin();
        files.remove(PATH);
        assert!(Content::load(&files).unwrap().title().is_none());
    }

    #[test]
    fn bad_files_are_refused() {
        let shipped = shipped();
        let cases = [
            (
                shipped.replace("kind = \"title_ash\"", "kind = \"title_ashes\""),
                "unknown particle kind `title_ashes`",
            ),
            (
                shipped.replace("kind = \"title_ash\"", "kind = \"door_dust\""),
                "is a burst",
            ),
            (
                format!(
                    "{shipped}\n[[light]]\nat = [0.5, 9.5]\ncolor = \"#ffffff\"\nstrength = 1.0\nreach = 0.2\n"
                ),
                "light.at is 9.5",
            ),
            (
                format!(
                    "{shipped}\n[[feature]]\nat = 0.5\nridge = 0\ncolor = \"#101010\"\nrows = [\"ab\", \"a\"]\n"
                ),
                "rows differ in width",
            ),
            (
                format!(
                    "{shipped}\n[[feature]]\nat = 0.5\nridge = 99\ncolor = \"#101010\"\nrows = [\"ab\"]\n"
                ),
                "feature.ridge is 99",
            ),
            (
                format!(
                    "{shipped}\n[[feature]]\nat = 0.5\nridge = 0\ncolor = \"#101010\"\nrows = [\"ab\"]\nink = {{ c = {{ color = \"#ffffff\" }} }}\n"
                ),
                "no `c` to ink",
            ),
            (
                shipped.replace("columns = ", "columns = 9"),
                "canvas.columns is 9",
            ),
            (
                shipped.replace("frames = 60", "frames = 9"),
                "pace.max.frames is 9",
            ),
            (
                shipped.replace("dabs = 40", "dabs = 45"),
                "pace.medium.dabs is 45: it must be a whole number",
            ),
            (shipped.replace("[water]", "[waters]"), "waters"),
            (
                shipped.replace("opacity = ", "opacity = 9"),
                "frost.opacity is 9",
            ),
            (
                shipped.replace("embers = \"death_embers\"", "embers = \"door_dust\""),
                "is a burst",
            ),
            (
                shipped.replace("flame_band = ", "flame_band = 9"),
                "death.flame_band is 9",
            ),
            (shipped.replace("burn = ", "burn = 9"), "death.burn is 9"),
            (
                shipped.replace("ash_flakes = \"death_ash\"", "ash_flakes = \"nothing\""),
                "unknown particle kind `nothing`",
            ),
        ];
        for (text, why) in cases {
            let err = load_with(&text).unwrap_err();
            assert!(err.message.contains(why), "{why}: {}", err.message);
        }
    }

    #[test]
    fn without_a_death_table_there_is_no_death_scene() {
        let shipped = shipped();
        let cut = &shipped[..shipped.find("\n[death]").expect("a [death] table")];
        let content = load_with(cut).unwrap();
        assert!(content.title().unwrap().death.is_none());
    }

    #[test]
    fn the_scene_is_not_in_the_fingerprint() {
        let a = Content::builtin().unwrap().fingerprint_for("showcase");
        let text = shipped().replace("seed = ", "seed = 1");
        assert_ne!(text, shipped());
        assert_eq!(a, load_with(&text).unwrap().fingerprint_for("showcase"));
    }
}
