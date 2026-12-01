//! The title scene (`assets/data/title.toml`): the painting behind the main menu, a night
//! skyline seen from the side and painted in small glyphs.
//!
//! The client paints it for whatever size its window is (`crates/ascmearc/src/render/title/`,
//! docs/dev/rendering.md "The title scene"): a sky with stars, a moon, and layers of drifting
//! cloud and `[[flash]]`es in them; `[[ridge]]`s of land one before another, with peaks, lava, and hand-drawn
//! `[[feature]]`s standing on them; water that mirrors it all; `[[light]]`s; and particle kinds
//! on a `[[field]]` or at an `[[emitter]]`. Without the file there is no scene: the menu stands
//! on black. Presentation only: no rule reads it, so it is not in the content fingerprint.
//!
//! Measures: a place across is a share of the window's width; a height is measured up from the
//! window's bottom in **spans** (the window's width, or `canvas.widest` window heights if that
//! is less), and so is every size. The skyline keeps its shape at the bottom of any window and
//! the sky takes the rest.
//!
//! Load-time checks: every particle kind exists and is a continuous one (a `rate`), a feature
//! stands on a ridge there is, glyph lists are not empty, and every number is in its range.
//! Nothing is clamped when it is drawn.

use super::{Content, ContentError, ParticleKindId};
use crate::color::Rgb;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// The scene behind the main menu.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleScene {
    /// What every noise and every dab's own chance is drawn from.
    pub seed: u64,
    pub canvas: Canvas,
    pub brush: Brush,
    pub calm: Option<Calm>,
    pub sky: Sky,
    pub stars: Option<Stars>,
    pub moon: Option<Moon>,
    pub lights: Vec<TitleLight>,
    /// Back to front.
    pub clouds: Vec<CloudLayer>,
    pub flashes: Vec<Flash>,
    /// Back to front.
    pub ridges: Vec<Ridge>,
    pub features: Vec<Feature>,
    pub water: Option<Water>,
    pub fields: Vec<Field>,
    pub emitters: Vec<Emitter>,
}

impl TitleScene {
    /// Every glyph the scene is painted with (the particle kinds bring their own).
    pub fn glyphs(&self) -> BTreeSet<char> {
        let mut all = String::new();
        all.push_str(&self.sky.glyphs);
        all.extend(self.stars.iter().map(|s| s.glyphs.as_str()));
        all.extend(self.moon.iter().map(|m| m.glyphs.as_str()));
        all.extend(self.clouds.iter().map(|c| c.glyphs.as_str()));
        for ridge in &self.ridges {
            all.push_str(&ridge.glyphs);
            all.push_str(&ridge.slopes);
            all.extend(ridge.lava.iter().map(|l| l.glyphs.as_str()));
        }
        for feature in &self.features {
            all.extend(feature.rows.iter().flatten());
        }
        all.extend(self.water.iter().map(|w| w.glyphs.as_str()));
        all.chars().filter(|c| *c != ' ').collect()
    }
}

/// The dabs: how many, how large, how closely set.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    /// About how many dabs lie across the window (40 to 600).
    pub columns: f32,
    /// A dab's size against a cell of the UI, least and most: the window's width over
    /// `columns`, kept within these (0.1 to 2).
    pub scale: [f32; 2],
    /// From one dab to the next, across and down, in dab cells (0.3 to 2): under 1 they
    /// overlap, as brush marks do.
    pub pitch: [f32; 2],
    /// The span is the window's width, at most this many window heights (0.5 to 4).
    pub widest: f32,
}

/// How unlike its neighbours each dab is: the broken colour and loose hand of the painting.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brush {
    /// How far a dab strays from its place, in pitches (0 to 1).
    pub place: f32,
    /// How far its colour strays, each of red, green, and blue by its own share (0 to 0.6).
    pub color: f32,
    /// How far its size strays, a share (0 to 0.6).
    pub size: f32,
    /// How far it is turned, in radians either way (0 to 1.6).
    pub turn: f32,
}

/// The dimming behind the menu's window.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calm {
    /// The share of the light kept at the window's middle (0 to 1).
    pub keep: f32,
    /// Columns and rows of the UI from the middle at which nothing is dimmed any more.
    pub reach: [f32; 2],
}

/// The night sky: a wash from the horizon's colour up to the zenith's, and thin dabs over it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sky {
    pub zenith: Rgb,
    pub horizon: Rgb,
    /// The height at which the sky is all zenith, in spans (0.05 to 4).
    pub height: f32,
    /// The dabs in the open sky, their colour against the wash's (a share brighter, 0 to 4),
    /// and the share of the places that have one (0 to 1).
    pub glyphs: String,
    pub lift: f32,
    pub density: f32,
    /// The dabs are strokes laid along slow eddies: how far an eddy turns them, in radians
    /// either way (0 to 3.2), and an eddy's size, in spans (0.01 to 4).
    pub swirl: f32,
    pub eddy: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stars {
    /// The share of the sky's places that hold a star (0 to 0.2).
    pub density: f32,
    /// Faint to bright.
    pub glyphs: String,
    /// 1 to 8.
    pub colors: Vec<Rgb>,
    /// How bright the brightest is: over 1 it blooms (0.1 to 4).
    pub glow: f32,
    /// How much of its light a star loses at the low point of its twinkle (0 to 1), and the
    /// seconds of one twinkle, least and most (0.2 to 60).
    pub twinkle: f32,
    pub period: [f32; 2],
    /// Stars fade out below this height, in spans: the haze over the land (0 to 4).
    pub above: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moon {
    /// Across (a share of the width) and up (spans).
    pub at: [f32; 2],
    /// In spans (0.002 to 0.5).
    pub radius: f32,
    /// How much of the disc is dark, from the left: 0 full, 1 new (0 to 0.95).
    pub phase: f32,
    pub color: Rgb,
    /// Over 1 it blooms (0.1 to 4).
    pub glow: f32,
    /// Its rim to its middle.
    pub glyphs: String,
}

/// A light: the moon's, a fire's. It colours the clouds on the side turned to it, the land,
/// and the air about it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TitleLight {
    /// Across (a share of the width) and up (spans).
    pub at: [f32; 2],
    pub color: Rgb,
    /// Its light at its middle, in the colour's own measure (above 0, at most 8).
    pub strength: f32,
    /// How far it reaches, in spans (above 0, at most 4).
    pub reach: f32,
    /// How much of its colour it lays on the wash under the dabs at its middle (0 to 1): the
    /// air it lights.
    #[serde(default)]
    pub halo: f32,
    /// A slow swell of its strength: none when left out, and with the `flicker` effect off.
    pub breathe: Option<Breathe>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Breathe {
    /// Seconds a swell (1 to 120).
    pub period: f32,
    /// The share of the strength it adds and takes (0 to 0.5).
    pub amount: f32,
}

/// A layer of cloud: noise with a threshold, drifting on its own wind.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudLayer {
    /// The band it lies in, bottom and top, in spans.
    pub height: [f32; 2],
    /// A cloud's length and thickness, in spans (0.01 to 4).
    pub size: [f32; 2],
    /// The share of the band that is cloud (0 to 1), and how soft its edges are (0.01 to 1).
    pub cover: f32,
    pub soft: f32,
    /// Its drift, spans a second, positive to the right (-0.5 to 0.5; still with the `motion`
    /// effect off).
    pub wind: f32,
    /// Its body under the night, and its dark heart.
    pub color: Rgb,
    pub shade: Rgb,
    /// Thin to thick: short strokes laid along the cloud's edge.
    pub glyphs: String,
    /// How much the lights colour it (0 to 4).
    pub lit: f32,
    /// How much of its colour it lays on the wash under the dabs (0 to 1).
    #[serde(default)]
    pub veil: f32,
    /// The share of the places that have a dab where the cloud is thickest (0 to 1).
    pub density: f32,
}

/// A light that comes now and then and is gone: sheet lightning far off in the clouds, a
/// flare of the fire mountain. It lights the clouds and the air about it; one strong enough
/// blooms, and the eye adapts to it (the rest of the picture dims for a moment).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flash {
    /// Where it comes: across, least and most (shares of the width), and up, least and most
    /// (spans).
    pub across: [f32; 2],
    pub up: [f32; 2],
    /// Seconds from one to the next, least and most (1 to 600).
    pub every: [f32; 2],
    /// How long one lasts (0.05 to 8).
    pub seconds: f32,
    /// How many strokes it has: 1 swells and dies away, 2 flutters as lightning does.
    pub strokes: u32,
    pub color: Rgb,
    /// At most 16.
    pub strength: f32,
    /// In spans (0.01 to 2).
    pub reach: f32,
}

/// A line of land: everything under its crest is its, until a nearer ridge covers it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ridge {
    /// Its crest's height, in spans (0 to 4), and how far noise lifts and sinks it (0 to 1).
    pub height: f32,
    pub rough: f32,
    /// The length of its folds, in spans (0.005 to 4).
    pub grain: f32,
    /// 0 rounded downs, 1 sharp peaks.
    #[serde(default)]
    pub sharp: f32,
    /// Where across it stands (shares of the width; it may pass the edges), sinking to nothing
    /// over `taper` spans at each end.
    #[serde(default = "whole")]
    pub between: [f32; 2],
    #[serde(default)]
    pub taper: f32,
    /// Its colour at the crest and at its foot.
    pub color: Rgb,
    pub foot: Rgb,
    /// The crest's own colour under the moon (snow, a lit edge), and how far down it goes, in
    /// spans.
    pub rim: Option<Rgb>,
    #[serde(default)]
    pub rim_depth: f32,
    /// Its body's dabs, light to heavy.
    pub glyphs: String,
    /// Two strokes for its crest: the first where the land climbs to the right, the second
    /// where it falls. Empty: the body's dabs.
    #[serde(default)]
    pub slopes: String,
    /// The share of the places that have a dab (0 to 1).
    pub density: f32,
    /// How much the lights colour it (0 to 4).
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

/// A mountain on a ridge: a cone with hollow flanks, with a crater if it has one.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peak {
    /// Across, a share of the width.
    pub at: f32,
    /// How far it stands over the ridge, and its foot's half width, in spans.
    pub height: f32,
    pub width: f32,
    /// The crater's width, in spans (0 none).
    #[serde(default)]
    pub crater: f32,
}

/// A stream of lava down a ridge's face.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lava {
    /// Where it leaves the crest, a share of the width.
    pub at: f32,
    /// How far down it runs, how wide it is, and how far it wanders, in spans; and how far it
    /// is carried sideways for each span it falls.
    pub length: f32,
    pub width: f32,
    #[serde(default)]
    pub wander: f32,
    #[serde(default)]
    pub lean: f32,
    /// Hot (at the crest) to cooling (at its end); 1 to 4.
    pub colors: Vec<Rgb>,
    /// Over 1 it blooms (0.1 to 8).
    pub glow: f32,
    pub glyphs: String,
    /// How much its light wavers (0 to 1; still with the `flicker` effect off).
    #[serde(default)]
    pub flicker: f32,
}

/// A hand-drawn thing standing on a ridge: each character of its rows is one dab.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    /// Across, a share of the width: its middle.
    pub at: f32,
    /// The ridge it stands on, and how far it is sunk into it, in dab rows.
    pub ridge: usize,
    pub sink: f32,
    /// Rows of equal width; a space is nothing.
    pub rows: Vec<Vec<char>>,
    pub color: Rgb,
    /// How much the lights colour it (0 to 4).
    pub lit: f32,
    /// The characters drawn another way.
    pub inks: BTreeMap<char, Ink>,
}

/// How one character of a feature is drawn: a lit window, a lantern.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ink {
    pub color: Rgb,
    /// Over 1 it blooms (0 to 8; default 1).
    #[serde(default = "one")]
    pub glow: f32,
    /// How much its light wavers (0 to 1), each dab on its own beat.
    #[serde(default)]
    pub flicker: f32,
    /// The share of these that are dark: a house asleep (0 to 1).
    #[serde(default)]
    pub dark: f32,
}

fn one() -> f32 {
    1.0
}

/// Water from the window's bottom up to a level, mirroring what stands over it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    /// Its surface's height, in spans (0 to 2).
    pub level: f32,
    /// Its own colour, far (at the shore) and near (at the window's bottom).
    pub far: Rgb,
    pub near: Rgb,
    /// How much of what it mirrors it shows (0 to 1), and how much taller the mirrored picture
    /// is than the thing (0.2 to 4).
    pub mirror: f32,
    pub stretch: f32,
    /// How far ripples break the picture sideways, in spans (0 to 0.2).
    pub ripple: f32,
    /// Its strokes, calm to bright.
    pub glyphs: String,
    /// The share of the places that have a dab (0 to 1).
    pub density: f32,
    /// How much a dab's light comes and goes (0 to 1; still with the `glyph_animation` effect
    /// off), and the seconds of one glitter, least and most.
    pub glitter: f32,
    pub period: [f32; 2],
}

/// A particle kind emitted on every cell of the UI's grid over the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub kind: ParticleKindId,
    /// The share of the cells that emit (above 0, at most 1).
    pub density: f32,
    /// Only between these heights, in spans.
    pub height: [f32; 2],
}

/// A particle kind emitted at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emitter {
    pub kind: ParticleKindId,
    /// Across (a share of the width) and up (spans).
    pub at: [f32; 2],
    /// How many emitters of it stand there, each on its own beat (1 to 16).
    pub copies: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    seed: u64,
    canvas: Canvas,
    brush: Brush,
    calm: Option<Calm>,
    sky: Sky,
    stars: Option<Stars>,
    moon: Option<Moon>,
    #[serde(default)]
    light: Vec<TitleLight>,
    #[serde(default)]
    cloud: Vec<CloudLayer>,
    #[serde(default)]
    flash: Vec<Flash>,
    #[serde(default)]
    ridge: Vec<Ridge>,
    #[serde(default)]
    feature: Vec<FeatureRow>,
    water: Option<Water>,
    #[serde(default)]
    field: Vec<FieldRow>,
    #[serde(default)]
    emitter: Vec<EmitterRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeatureRow {
    at: f32,
    ridge: usize,
    #[serde(default)]
    sink: f32,
    rows: Vec<String>,
    color: Rgb,
    #[serde(default)]
    lit: f32,
    #[serde(default)]
    ink: BTreeMap<char, Ink>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldRow {
    kind: String,
    density: Option<f32>,
    height: Option<[f32; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmitterRow {
    kind: String,
    at: [f32; 2],
    copies: Option<u32>,
}

/// Checks numbers and glyph lists, naming what is wrong.
struct Check<'a> {
    path: &'a str,
}

impl Check<'_> {
    fn err(&self, message: String) -> ContentError {
        ContentError::new(self.path, message)
    }

    fn within(&self, what: &str, v: f32, min: f32, max: f32) -> Result<(), ContentError> {
        if v.is_finite() && (min..=max).contains(&v) {
            Ok(())
        } else {
            Err(self.err(format!("{what} is {v}: it must be {min} to {max}")))
        }
    }

    /// A least and a most, each within `min` to `max`.
    fn range(&self, what: &str, r: [f32; 2], min: f32, max: f32) -> Result<(), ContentError> {
        self.within(what, r[0], min, max)?;
        self.within(what, r[1], r[0], max)
    }

    /// A place: across within a little of the window, up within the sky.
    fn place(&self, what: &str, at: [f32; 2]) -> Result<(), ContentError> {
        self.within(what, at[0], -0.5, 1.5)?;
        self.within(what, at[1], -1.0, 4.0)
    }

    fn glyphs(&self, what: &str, glyphs: &str, max: usize) -> Result<(), ContentError> {
        let n = glyphs.chars().count();
        if n == 0 || n > max || glyphs.chars().any(char::is_whitespace) {
            return Err(self.err(format!("{what} is 1 to {max} glyphs, none of them a blank")));
        }
        Ok(())
    }
}

/// Parses and checks `data/title.toml` against the loaded particle kinds.
pub(super) fn parse(path: &str, text: &str, content: &Content) -> Result<TitleScene, ContentError> {
    let c = Check { path };
    let file: File = toml::from_str(text).map_err(|e| c.err(e.to_string()))?;
    // A kind placed here runs for as long as the menu stands.
    let kind = |name: &str| {
        let id = (content.particles().kind_id(name))
            .ok_or_else(|| c.err(format!("unknown particle kind `{name}`")))?;
        if content.particles().kind(id).rate <= 0.0 {
            return Err(c.err(format!(
                "particle kind `{name}` is a burst: the scene takes a kind with a `rate`"
            )));
        }
        Ok(id)
    };

    let canvas = file.canvas;
    c.within("canvas.columns", canvas.columns, 40.0, 600.0)?;
    c.range("canvas.scale", canvas.scale, 0.1, 2.0)?;
    c.within("canvas.pitch", canvas.pitch[0], 0.3, 2.0)?;
    c.within("canvas.pitch", canvas.pitch[1], 0.3, 2.0)?;
    c.within("canvas.widest", canvas.widest, 0.5, 4.0)?;
    let brush = file.brush;
    c.within("brush.place", brush.place, 0.0, 1.0)?;
    c.within("brush.color", brush.color, 0.0, 0.6)?;
    c.within("brush.size", brush.size, 0.0, 0.6)?;
    c.within("brush.turn", brush.turn, 0.0, 1.6)?;
    if let Some(calm) = file.calm {
        c.within("calm.keep", calm.keep, 0.0, 1.0)?;
        c.within("calm.reach", calm.reach[0], 1.0, 400.0)?;
        c.within("calm.reach", calm.reach[1], 1.0, 400.0)?;
    }
    let sky = &file.sky;
    c.within("sky.height", sky.height, 0.05, 4.0)?;
    c.glyphs("sky.glyphs", &sky.glyphs, 16)?;
    c.within("sky.lift", sky.lift, 0.0, 4.0)?;
    c.within("sky.density", sky.density, 0.0, 1.0)?;
    c.within("sky.swirl", sky.swirl, 0.0, 3.2)?;
    c.within("sky.eddy", sky.eddy, 0.01, 4.0)?;
    if let Some(stars) = &file.stars {
        c.within("stars.density", stars.density, 0.0, 0.2)?;
        c.glyphs("stars.glyphs", &stars.glyphs, 16)?;
        if stars.colors.is_empty() || stars.colors.len() > 8 {
            return Err(c.err("stars.colors is 1 to 8 colours".to_string()));
        }
        c.within("stars.glow", stars.glow, 0.1, 4.0)?;
        c.within("stars.twinkle", stars.twinkle, 0.0, 1.0)?;
        c.range("stars.period", stars.period, 0.2, 60.0)?;
        c.within("stars.above", stars.above, 0.0, 4.0)?;
    }
    if let Some(moon) = &file.moon {
        c.place("moon.at", moon.at)?;
        c.within("moon.radius", moon.radius, 0.002, 0.5)?;
        c.within("moon.phase", moon.phase, 0.0, 0.95)?;
        c.within("moon.glow", moon.glow, 0.1, 4.0)?;
        c.glyphs("moon.glyphs", &moon.glyphs, 16)?;
    }
    for light in &file.light {
        c.place("light.at", light.at)?;
        c.within("light.strength", light.strength, 0.001, 8.0)?;
        c.within("light.reach", light.reach, 0.001, 4.0)?;
        c.within("light.halo", light.halo, 0.0, 1.0)?;
        if let Some(breathe) = light.breathe {
            c.within("light.breathe.period", breathe.period, 1.0, 120.0)?;
            c.within("light.breathe.amount", breathe.amount, 0.0, 0.5)?;
        }
    }
    for cloud in &file.cloud {
        c.range("cloud.height", cloud.height, -1.0, 4.0)?;
        c.within("cloud.size", cloud.size[0], 0.01, 4.0)?;
        c.within("cloud.size", cloud.size[1], 0.01, 4.0)?;
        c.within("cloud.cover", cloud.cover, 0.0, 1.0)?;
        c.within("cloud.soft", cloud.soft, 0.01, 1.0)?;
        c.within("cloud.wind", cloud.wind, -0.5, 0.5)?;
        c.glyphs("cloud.glyphs", &cloud.glyphs, 16)?;
        c.within("cloud.lit", cloud.lit, 0.0, 4.0)?;
        c.within("cloud.veil", cloud.veil, 0.0, 1.0)?;
        c.within("cloud.density", cloud.density, 0.0, 1.0)?;
    }
    for flash in &file.flash {
        c.range("flash.across", flash.across, -0.5, 1.5)?;
        c.range("flash.up", flash.up, -1.0, 4.0)?;
        c.range("flash.every", flash.every, 1.0, 600.0)?;
        c.within("flash.seconds", flash.seconds, 0.05, 8.0)?;
        if !(1..=2).contains(&flash.strokes) {
            return Err(c.err(format!(
                "flash.strokes is {}: it must be 1 or 2",
                flash.strokes
            )));
        }
        c.within("flash.strength", flash.strength, 0.1, 16.0)?;
        c.within("flash.reach", flash.reach, 0.01, 2.0)?;
    }
    for ridge in &file.ridge {
        c.within("ridge.height", ridge.height, 0.0, 4.0)?;
        c.within("ridge.rough", ridge.rough, 0.0, 1.0)?;
        c.within("ridge.grain", ridge.grain, 0.005, 4.0)?;
        c.within("ridge.sharp", ridge.sharp, 0.0, 1.0)?;
        c.range("ridge.between", ridge.between, -1.0, 2.0)?;
        c.within("ridge.taper", ridge.taper, 0.0, 4.0)?;
        c.within("ridge.rim_depth", ridge.rim_depth, 0.0, 1.0)?;
        c.glyphs("ridge.glyphs", &ridge.glyphs, 16)?;
        if !ridge.slopes.is_empty() {
            c.glyphs("ridge.slopes", &ridge.slopes, 2)?;
            if ridge.slopes.chars().count() != 2 {
                return Err(c.err("ridge.slopes is two glyphs, or left out".to_string()));
            }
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
            if lava.colors.is_empty() || lava.colors.len() > 4 {
                return Err(c.err("ridge.lava.colors is 1 to 4 colours".to_string()));
            }
            c.within("ridge.lava.glow", lava.glow, 0.1, 8.0)?;
            c.glyphs("ridge.lava.glyphs", &lava.glyphs, 16)?;
            c.within("ridge.lava.flicker", lava.flicker, 0.0, 1.0)?;
        }
    }

    let mut features = Vec::new();
    for row in file.feature {
        c.within("feature.at", row.at, -0.5, 1.5)?;
        if row.ridge >= file.ridge.len() {
            return Err(c.err(format!(
                "feature.ridge is {}: there are {} `[[ridge]]`s",
                row.ridge,
                file.ridge.len()
            )));
        }
        c.within("feature.sink", row.sink, -64.0, 64.0)?;
        c.within("feature.lit", row.lit, 0.0, 4.0)?;
        let rows: Vec<Vec<char>> = row.rows.iter().map(|r| r.chars().collect()).collect();
        let width = rows.first().map_or(0, Vec::len);
        if width == 0 || width > 200 || rows.len() > 64 {
            return Err(c.err("a feature has 1 to 64 rows of 1 to 200 characters".to_string()));
        }
        if let Some(odd) = row.rows.iter().find(|r| r.chars().count() != width) {
            return Err(c.err(format!(
                "a feature's rows differ in width: `{odd}` is not {width} wide"
            )));
        }
        for (ch, ink) in &row.ink {
            if !rows.iter().flatten().any(|c| c == ch) {
                return Err(c.err(format!("a feature's rows have no `{ch}` to ink")));
            }
            c.within("feature.ink.glow", ink.glow, 0.0, 8.0)?;
            c.within("feature.ink.flicker", ink.flicker, 0.0, 1.0)?;
            c.within("feature.ink.dark", ink.dark, 0.0, 1.0)?;
        }
        features.push(Feature {
            at: row.at,
            ridge: row.ridge,
            sink: row.sink,
            rows,
            color: row.color,
            lit: row.lit,
            inks: row.ink,
        });
    }

    if let Some(water) = &file.water {
        c.within("water.level", water.level, 0.0, 2.0)?;
        c.within("water.mirror", water.mirror, 0.0, 1.0)?;
        c.within("water.stretch", water.stretch, 0.2, 4.0)?;
        c.within("water.ripple", water.ripple, 0.0, 0.2)?;
        c.glyphs("water.glyphs", &water.glyphs, 16)?;
        c.within("water.density", water.density, 0.0, 1.0)?;
        c.within("water.glitter", water.glitter, 0.0, 1.0)?;
        c.range("water.period", water.period, 0.2, 60.0)?;
    }

    let mut fields = Vec::new();
    for row in &file.field {
        let density = row.density.unwrap_or(1.0);
        c.within("field.density", density, 0.001, 1.0)?;
        let height = row.height.unwrap_or([-1.0, 4.0]);
        c.range("field.height", height, -1.0, 4.0)?;
        fields.push(Field {
            kind: kind(&row.kind)?,
            density,
            height,
        });
    }
    let mut emitters = Vec::new();
    for row in &file.emitter {
        c.place("emitter.at", row.at)?;
        let copies = row.copies.unwrap_or(1);
        if !(1..=16).contains(&copies) {
            return Err(c.err(format!("emitter.copies is {copies}: it must be 1 to 16")));
        }
        emitters.push(Emitter {
            kind: kind(&row.kind)?,
            at: row.at,
            copies,
        });
    }

    Ok(TitleScene {
        seed: file.seed,
        canvas,
        brush,
        calm: file.calm,
        sky: file.sky,
        stars: file.stars,
        moon: file.moon,
        lights: file.light,
        clouds: file.cloud,
        flashes: file.flash,
        ridges: file.ridge,
        features,
        water: file.water,
        fields,
        emitters,
    })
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
        assert!(scene.moon.is_some() && scene.stars.is_some());
        assert!(!scene.clouds.is_empty() && !scene.ridges.is_empty());
        assert!(!scene.features.is_empty() && !scene.lights.is_empty());
        assert!(scene.fields.len() + scene.emitters.len() > 0);
        // Its glyphs are in the content's, so the atlas has them.
        assert!(scene.glyphs().is_subset(&content.glyphs()));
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
        ];
        for (text, why) in cases {
            let err = load_with(&text).unwrap_err();
            assert!(err.message.contains(why), "{why}: {}", err.message);
        }
    }

    #[test]
    fn the_scene_is_not_in_the_fingerprint() {
        let a = Content::builtin().unwrap().fingerprint_for("showcase");
        let text = shipped().replace("seed = ", "seed = 1");
        assert_ne!(text, shipped());
        assert_eq!(a, load_with(&text).unwrap().fingerprint_for("showcase"));
    }
}
