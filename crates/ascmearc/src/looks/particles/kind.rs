//! A particle kind (docs/design/particles.md §3.1): how one sort of particle is born, moves, and
//! looks, as a fixed vocabulary of numbers. [`KindSpec`] is the kind as written; [`ParticleKind`]
//! is what everything else sees: every shape read, every number in its range, and the fade
//! shorthand already turned into the one alpha curve.

use super::ParticleKindId;
use super::mask::{MaskNames, MaskSet};
use super::shape;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::Ref;
use serde::Deserialize;
use toml::Value;

/// The most glyphs, colour stops, and alpha points a kind has: the kind row's layout fixes them.
pub const GLYPHS: usize = 8;
pub const COLORS: usize = 4;
pub const ALPHA_POINTS: usize = 4;

/// The most particles a follow-up (`then`) kind's burst has.
pub const THEN_COUNT: u32 = 4;

/// How a particle takes its glyph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GlyphPick {
    /// One glyph for each particle.
    #[default]
    Random,
    /// The glyphs in turn over its life.
    Life,
}

/// How a particle's glyph leans.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lean {
    #[default]
    None,
    /// Sheared so an upright stroke lies along the kind's `velocity`: one slant for the kind.
    Shear,
    /// Turned so the glyph's right side points the way that particle is moving.
    Turn,
}

/// Where a particle is drawn against the creatures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParticleLayer {
    Under,
    /// Over the creatures and the missiles, under a spell effect's own glyphs.
    Over,
}

/// One point of the alpha curve: opacity `a` at the moment `t` of the life, both 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlphaPoint {
    pub t: f32,
    pub a: f32,
}

/// A kind, checked. Units are cells (x in cell widths, y in cell heights, y down) and seconds
/// of visual time; a range is `[min, max]`, equal ends where one number was written.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleKind {
    pub id: String,
    /// Continuous: particles a second (on a field, a second for each cell). 0 on a burst.
    pub rate: f32,
    /// How much of its time slot a continuous birth may wander, 0 to 1.
    pub jitter: f32,
    /// A burst: particles at once. 0 on a continuous kind.
    pub count: u32,
    /// A burst: the seconds its births are spread over.
    pub stagger: f32,
    /// Seconds a particle lives.
    pub life: [f32; 2],
    /// Where it is born, from the source's cell.
    pub offset: [f32; 2],
    /// A random offset in a box, ± per axis.
    pub area: [f32; 2],
    /// Instead of `area`: born at this distance from `offset`, any direction, in cell heights.
    pub ring: Option<[f32; 2]>,
    /// Whether the particles in the air move with their source when it moves.
    pub follow: bool,
    /// Cells a second at birth.
    pub velocity: [f32; 2],
    /// Random variation of the velocity, ± per axis.
    pub velocity_jitter: [f32; 2],
    /// Speed away from `offset` along the line to where it was born.
    pub radial: [f32; 2],
    /// Cells a second², down.
    pub gravity: f32,
    /// How fast it loses speed, per second.
    pub drag: f32,
    /// A slow drift to and fro, in cells.
    pub wander: [f32; 2],
    /// The drift's cycles a second.
    pub wander_rate: f32,
    /// Turns a second round `offset`.
    pub orbit: f32,
    /// One to eight glyphs.
    pub glyphs: String,
    pub pick: GlyphPick,
    /// One to four colour stops over the life, evenly spaced.
    pub colors: Vec<Rgb>,
    /// Each particle up to this share brighter or darker, fixed for its life.
    pub shade: f32,
    /// The opacity over the life: the curve as written, or the one `fade_in`, `fade_out`, and
    /// `opacity` stand for. Always four points, `t` never falling; a shorter curve repeats its
    /// last point, which is what holding its value means.
    pub alpha: [AlphaPoint; ALPHA_POINTS],
    /// Glyph size against a cell, at birth and at death.
    pub scale: [f32; 2],
    pub lean: Lean,
    /// How much it glows, 0 to 1.
    pub glow: f32,
    /// Whether the world's light shades it (ignored with `glow`).
    pub lit: bool,
    /// Drawn only while its middle is over a cell with all of these.
    pub over: MaskSet,
    /// Also cut off pixel by pixel at such a cell's edge.
    pub clip: bool,
    /// Its layer; `None` is its placement's trigger's.
    pub layer: Option<ParticleLayer>,
    /// The kind born where and when each particle of this one dies.
    pub then: Option<ParticleKindId>,
}

impl ParticleKind {
    /// Whether it is a burst (`count`), not continuous (`rate`).
    pub fn is_burst(&self) -> bool {
        self.count > 0
    }

    /// The time slots of one emitter that can hold a live particle: `rate × life` + 1, or a
    /// burst's `count`.
    pub fn slots(&self) -> u64 {
        self.slots_over(self.life[1])
    }

    /// The time slots whose particles, or their follow-ups, could be alive over `seconds`.
    pub(super) fn slots_over(&self, seconds: f32) -> u64 {
        if self.is_burst() {
            u64::from(self.count)
        } else {
            (f64::from(self.rate) * f64::from(seconds)).ceil() as u64 + 1
        }
    }
}

/// A kind as written in `[[particle]]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct KindSpec {
    pub(super) id: String,
    #[serde(default)]
    rate: f32,
    jitter: Option<f32>,
    #[serde(default)]
    count: u32,
    #[serde(default)]
    stagger: f32,
    life: Value,
    offset: Option<Value>,
    area: Option<Value>,
    ring: Option<Value>,
    follow: Option<bool>,
    velocity: Option<Value>,
    velocity_jitter: Option<Value>,
    radial: Option<Value>,
    #[serde(default)]
    gravity: f32,
    #[serde(default)]
    drag: f32,
    wander: Option<Value>,
    wander_rate: Option<f32>,
    #[serde(default)]
    orbit: f32,
    glyphs: String,
    #[serde(default)]
    pick: GlyphPick,
    colors: Vec<Rgb>,
    #[serde(default)]
    shade: f32,
    fade_in: Option<f32>,
    fade_out: Option<f32>,
    opacity: Option<f32>,
    alpha: Option<Vec<AlphaPoint>>,
    scale: Option<Value>,
    #[serde(default)]
    lean: Lean,
    #[serde(default)]
    glow: f32,
    lit: Option<bool>,
    over: Option<Vec<String>>,
    #[serde(default)]
    clip: bool,
    layer: Option<ParticleLayer>,
    pub(super) then: Option<Ref<ParticleKind>>,
}

/// `value`, which must be a number from `min` to `max`. No value is ever clamped at draw time,
/// so one out of its range is refused here.
fn within(field: &str, value: f32, min: f32, max: f32) -> Result<f32, String> {
    if !value.is_finite() {
        return Err(format!("`{field}` is {value}: it must be a finite number"));
    }
    if value < min || value > max {
        return Err(format!("`{field}` is {value}: it goes from {min} to {max}"));
    }
    Ok(value)
}

fn both(field: &str, pair: [f32; 2], min: f32, max: f32) -> Result<[f32; 2], String> {
    Ok([
        within(field, pair[0], min, max)?,
        within(field, pair[1], min, max)?,
    ])
}

/// The alpha curve `fade_in`, `fade_out`, and `opacity` stand for: appear, hold, fade. An end
/// with no fade stays at `opacity`.
fn fade_curve(fade_in: f32, fade_out: f32, opacity: f32) -> [AlphaPoint; ALPHA_POINTS] {
    let end = |fade: f32| if fade > 0.0 { 0.0 } else { opacity };
    let hold = (1.0 - fade_out).max(fade_in);
    [
        AlphaPoint {
            t: 0.0,
            a: end(fade_in),
        },
        AlphaPoint {
            t: fade_in,
            a: opacity,
        },
        AlphaPoint {
            t: hold,
            a: opacity,
        },
        AlphaPoint {
            t: 1.0,
            a: end(fade_out),
        },
    ]
}

/// The curve written as `alpha`: two to four points, `t` rising.
fn written_curve(points: &[AlphaPoint]) -> Result<[AlphaPoint; ALPHA_POINTS], String> {
    if !(2..=ALPHA_POINTS).contains(&points.len()) {
        return Err(format!(
            "`alpha` has {} points: 2 to {ALPHA_POINTS}",
            points.len()
        ));
    }
    for p in points {
        within("alpha`'s `t", p.t, 0.0, 1.0)?;
        within("alpha`'s `a", p.a, 0.0, 1.0)?;
    }
    if let Some(pair) = points.windows(2).find(|pair| pair[1].t <= pair[0].t) {
        return Err(format!(
            "`alpha`: each point's `t` is after the one before, and {} is not after {}",
            pair[1].t, pair[0].t
        ));
    }
    let last = points[points.len() - 1];
    Ok(std::array::from_fn(|i| {
        points.get(i).copied().unwrap_or(last)
    }))
}

impl KindSpec {
    /// The kind, checked by itself (its `then` and the limits are the table's to check), or what
    /// is wrong with it.
    pub(super) fn resolve(self, masks: &MaskNames) -> Result<ParticleKind, String> {
        if !self.rate.is_finite() || self.rate < 0.0 {
            return Err(format!("`rate` is {}: it is 0 or more", self.rate));
        }
        match (self.rate > 0.0, self.count > 0) {
            (true, true) => {
                return Err(
                    "`rate` and `count`: a kind is continuous or a burst, never both".into(),
                );
            }
            (false, false) => {
                return Err("a kind needs a `rate` (continuous) or a `count` (a burst)".into());
            }
            _ => {}
        }
        let stagger = within("stagger", self.stagger, 0.0, 2.0)?;
        if stagger > 0.0 && self.count == 0 {
            return Err("`stagger` spreads a burst's births: this kind has a `rate`".into());
        }
        let life = both("life", shape::range("life", &self.life)?, 0.02, 30.0)?;
        let area = both("area", shape::xy("area", self.area.as_ref())?, 0.0, 8.0)?;
        let ring = match &self.ring {
            Some(_) if self.area.is_some() => {
                return Err("`ring` is instead of `area`: write one of them".into());
            }
            Some(ring) => Some(both("ring", shape::range("ring", ring)?, 0.0, 8.0)?),
            None => None,
        };
        let radial = match &self.radial {
            Some(radial) => both("radial", shape::range("radial", radial)?, -64.0, 64.0)?,
            None => [0.0, 0.0],
        };
        let orbit = within("orbit", self.orbit, -4.0, 4.0)?;
        // Both turn or stretch the arm from `offset` to where the particle was born.
        let arm = ring.is_some() || area != [0.0, 0.0];
        for (field, set) in [("radial", radial != [0.0, 0.0]), ("orbit", orbit != 0.0)] {
            if set && !arm {
                return Err(format!(
                    "`{field}` needs a `ring` or a non-zero `area`: it moves the particle \
                     about `offset`, from where in them it was born"
                ));
            }
        }
        let glyphs = self.glyphs.chars().count();
        if !(1..=GLYPHS).contains(&glyphs) {
            return Err(format!("`glyphs` has {glyphs} glyphs: 1 to {GLYPHS}"));
        }
        if !(1..=COLORS).contains(&self.colors.len()) {
            return Err(format!(
                "`colors` has {} colours: 1 to {COLORS}",
                self.colors.len()
            ));
        }
        let alpha = match &self.alpha {
            Some(_)
                if self.fade_in.is_some() || self.fade_out.is_some() || self.opacity.is_some() =>
            {
                return Err(
                    "`alpha` is the whole curve: not with `fade_in`, `fade_out`, or `opacity`"
                        .into(),
                );
            }
            Some(points) => written_curve(points)?,
            None => {
                let fade_in = within("fade_in", self.fade_in.unwrap_or(0.1), 0.0, 1.0)?;
                let fade_out = within("fade_out", self.fade_out.unwrap_or(0.5), 0.0, 1.0)?;
                let opacity = within("opacity", self.opacity.unwrap_or(1.0), 0.0, 1.0)?;
                if fade_in + fade_out > 1.0 + 1e-6 {
                    return Err(format!(
                        "`fade_in` + `fade_out` is {}: at most 1",
                        fade_in + fade_out
                    ));
                }
                fade_curve(fade_in, fade_out, opacity)
            }
        };
        let over = match &self.over {
            // Every mask is set only on cells in sight, so any mask keeps a particle off the
            // unseen; none would draw it everywhere.
            Some(names) if names.is_empty() => {
                return Err("`over` is empty: name at least one mask (`[\"seen\"]` \
                            for every cell in sight)"
                    .into());
            }
            Some(names) => masks.set("over", names)?,
            None => MaskSet::SEEN,
        };
        Ok(ParticleKind {
            rate: self.rate,
            jitter: within("jitter", self.jitter.unwrap_or(1.0), 0.0, 1.0)?,
            count: self.count,
            stagger,
            life,
            offset: both(
                "offset",
                shape::xy("offset", self.offset.as_ref())?,
                -8.0,
                8.0,
            )?,
            area,
            ring,
            follow: self.follow.unwrap_or(true),
            velocity: both(
                "velocity",
                shape::xy("velocity", self.velocity.as_ref())?,
                -64.0,
                64.0,
            )?,
            velocity_jitter: both(
                "velocity_jitter",
                shape::xy("velocity_jitter", self.velocity_jitter.as_ref())?,
                0.0,
                64.0,
            )?,
            radial,
            gravity: within("gravity", self.gravity, -64.0, 64.0)?,
            drag: within("drag", self.drag, 0.0, 32.0)?,
            wander: both(
                "wander",
                shape::xy("wander", self.wander.as_ref())?,
                0.0,
                4.0,
            )?,
            wander_rate: within("wander_rate", self.wander_rate.unwrap_or(0.35), 0.0, 8.0)?,
            orbit,
            glyphs: self.glyphs,
            pick: self.pick,
            colors: self.colors,
            shade: within("shade", self.shade, 0.0, 0.5)?,
            alpha,
            scale: both("scale", shape::scale(self.scale.as_ref())?, 0.1, 4.0)?,
            lean: self.lean,
            glow: within("glow", self.glow, 0.0, 1.0)?,
            lit: self.lit.unwrap_or(true),
            over,
            clip: self.clip,
            layer: self.layer,
            then: None,
            id: self.id,
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The least a kind needs: a continuous one.
    pub(in crate::looks::particles) const BASE: &str =
        "id = \"k\"\nglyphs = \"·\"\ncolors = [\"#ffffff\"]\nlife = 1.0\n";

    fn parse(text: &str) -> Result<ParticleKind, String> {
        let spec: KindSpec = toml::from_str(text).map_err(|e| e.message().to_string())?;
        spec.resolve(&MaskNames(vec!["grass".into()]))
    }

    fn kind(extra: &str) -> ParticleKind {
        parse(&format!("{BASE}{extra}")).unwrap_or_else(|e| panic!("{extra}: {e}"))
    }

    fn refused(extra: &str) -> String {
        parse(&format!("{BASE}{extra}")).expect_err(extra)
    }

    #[test]
    fn the_defaults_draw_nothing_special() {
        let k = kind("rate = 2\n");
        assert_eq!((k.rate, k.count, k.jitter, k.stagger), (2.0, 0, 1.0, 0.0));
        assert_eq!(k.life, [1.0, 1.0], "`life = n` is exactly n");
        assert_eq!((k.offset, k.area, k.ring), ([0.0; 2], [0.0; 2], None));
        assert_eq!((k.velocity, k.velocity_jitter), ([0.0; 2], [0.0; 2]));
        assert_eq!(
            (k.radial, k.gravity, k.drag, k.orbit),
            ([0.0; 2], 0.0, 0.0, 0.0)
        );
        assert_eq!((k.wander, k.wander_rate), ([0.0; 2], 0.35));
        assert_eq!(
            (k.pick, k.lean, k.shade, k.glow),
            (GlyphPick::Random, Lean::None, 0.0, 0.0)
        );
        assert_eq!(
            (k.scale, k.lit, k.follow, k.clip),
            ([1.0, 1.0], true, true, false)
        );
        assert_eq!((k.over, k.layer, k.then), (MaskSet::SEEN, None, None));
        assert!(!k.is_burst());
        assert_eq!(k.slots(), 3, "rate × life, and one");
        assert_eq!(kind("count = 5\n").slots(), 5);
    }

    #[test]
    fn every_field_is_read() {
        let k = kind(
            "count = 3\nstagger = 0.1\noffset = [0.2, -0.4]\n\
             ring = [0.8, 1.1]\nfollow = false\nvelocity = [0.1, -1]\n\
             velocity_jitter = [0.25, 0.3]\nradial = -6.5\ngravity = 0.4\ndrag = 2\n\
             wander = [0.3, 0.15]\nwander_rate = 0.2\norbit = 0.5\npick = \"life\"\n\
             shade = 0.15\nscale = { from = 0.4, to = 0.7 }\nlean = \"turn\"\nglow = 0.6\n\
             lit = false\nover = [\"sky\", \"grass\"]\nclip = true\nlayer = \"over\"\n\
             jitter = 0.3\n",
        );
        assert_eq!((k.count, k.stagger), (3, 0.1));
        let ranged = parse(&BASE.replace("1.0", "[0.35, 0.5]\nrate = 1")).unwrap();
        assert_eq!(ranged.life, [0.35, 0.5]);
        assert_eq!(
            (k.offset, k.ring, k.follow),
            ([0.2, -0.4], Some([0.8, 1.1]), false)
        );
        assert_eq!((k.velocity, k.velocity_jitter), ([0.1, -1.0], [0.25, 0.3]));
        assert_eq!((k.radial, k.gravity, k.drag), ([-6.5, -6.5], 0.4, 2.0));
        assert_eq!((k.wander, k.wander_rate, k.orbit), ([0.3, 0.15], 0.2, 0.5));
        assert_eq!(
            (k.pick, k.shade, k.scale),
            (GlyphPick::Life, 0.15, [0.4, 0.7])
        );
        assert_eq!(
            (k.lean, k.glow, k.lit, k.clip),
            (Lean::Turn, 0.6, false, true)
        );
        assert_eq!(k.over, MaskSet::SKY.union(MaskSet::content(0)));
        assert_eq!((k.layer, k.jitter), (Some(ParticleLayer::Over), 0.3));
    }

    #[test]
    fn the_fade_shorthand_becomes_the_alpha_curve() {
        let points = |k: &ParticleKind| k.alpha.map(|p| (p.t, p.a));
        // The defaults: a tenth appearing, the last half fading, fully opaque between.
        let k = kind("rate = 1\n");
        assert_eq!(points(&k), [(0.0, 0.0), (0.1, 1.0), (0.5, 1.0), (1.0, 0.0)]);
        let k = kind("rate = 1\nfade_in = 0.2\nfade_out = 0.25\nopacity = 0.4\n");
        assert_eq!(
            points(&k),
            [(0.0, 0.0), (0.2, 0.4), (0.75, 0.4), (1.0, 0.0)]
        );
        // A fade of 0 leaves that end at the opacity.
        let k = kind("rate = 1\nfade_in = 0\nfade_out = 0\nopacity = 0.5\n");
        assert_eq!(points(&k), [(0.0, 0.5), (0.0, 0.5), (1.0, 0.5), (1.0, 0.5)]);
        // The two may meet, never overlap.
        let k = kind("rate = 1\nfade_in = 0.4\nfade_out = 0.6\n");
        assert_eq!(k.alpha[1].t, k.alpha[2].t);
        assert_eq!(
            refused("rate = 1\nfade_in = 0.5\nfade_out = 0.75\n"),
            "`fade_in` + `fade_out` is 1.25: at most 1"
        );
    }

    #[test]
    fn a_written_curve_is_kept_and_checked() {
        let k =
            kind("rate = 1\nalpha = [{ t = 0, a = 1 }, { t = 0.5, a = 0.2 }, { t = 1, a = 0 }]\n");
        let points = k.alpha.map(|p| (p.t, p.a));
        assert_eq!(
            points,
            [(0.0, 1.0), (0.5, 0.2), (1.0, 0.0), (1.0, 0.0)],
            "a shorter curve holds its last point"
        );
        for (extra, why) in [
            (
                "alpha = [{ t = 0, a = 1 }]\n",
                "`alpha` has 1 points: 2 to 4",
            ),
            (
                "alpha = [{ t = 0, a = 1 }, { t = 0.2, a = 1 }, { t = 0.4, a = 1 }, \
                 { t = 0.6, a = 1 }, { t = 1, a = 0 }]\n",
                "`alpha` has 5 points: 2 to 4",
            ),
            (
                "alpha = [{ t = 0.5, a = 1 }, { t = 0.5, a = 0 }]\n",
                "`alpha`: each point's `t` is after the one before, and 0.5 is not after 0.5",
            ),
            (
                "alpha = [{ t = 0, a = 1 }, { t = 1.5, a = 0 }]\n",
                "`alpha`'s `t` is 1.5: it goes from 0 to 1",
            ),
            (
                "alpha = [{ t = 0, a = 2 }, { t = 1, a = 0 }]\n",
                "`alpha`'s `a` is 2: it goes from 0 to 1",
            ),
        ] {
            assert_eq!(refused(&format!("rate = 1\n{extra}")), why);
        }
        let curve = "alpha = [{ t = 0, a = 1 }, { t = 1, a = 0 }]\n";
        for short in ["fade_in = 0.1\n", "fade_out = 0.5\n", "opacity = 1\n"] {
            assert_eq!(
                refused(&format!("rate = 1\n{curve}{short}")),
                "`alpha` is the whole curve: not with `fade_in`, `fade_out`, or `opacity`"
            );
        }
    }

    #[test]
    fn a_kind_is_continuous_or_a_burst() {
        assert_eq!(
            refused("rate = 1\ncount = 2\n"),
            "`rate` and `count`: a kind is continuous or a burst, never both"
        );
        assert_eq!(
            refused(""),
            "a kind needs a `rate` (continuous) or a `count` (a burst)"
        );
        assert_eq!(refused("rate = -1\n"), "`rate` is -1: it is 0 or more");
        assert_eq!(refused("rate = inf\n"), "`rate` is inf: it is 0 or more");
        assert_eq!(
            refused("rate = 1\nstagger = 0.1\n"),
            "`stagger` spreads a burst's births: this kind has a `rate`"
        );
        assert!(refused("count = -2\n").contains("invalid value"));
    }

    #[test]
    fn every_number_is_finite_and_in_its_range() {
        for (extra, why) in [
            ("jitter = 1.5\n", "`jitter` is 1.5: it goes from 0 to 1"),
            ("jitter = -0.1\n", "`jitter` is -0.1: it goes from 0 to 1"),
            (
                "gravity = nan\n",
                "`gravity` is NaN: it must be a finite number",
            ),
            ("gravity = 65\n", "`gravity` is 65: it goes from -64 to 64"),
            ("drag = 33\n", "`drag` is 33: it goes from 0 to 32"),
            ("drag = -1\n", "`drag` is -1: it goes from 0 to 32"),
            ("offset = [0, 9]\n", "`offset` is 9: it goes from -8 to 8"),
            ("area = [-0.1, 0]\n", "`area` is -0.1: it goes from 0 to 8"),
            ("area = [9, 0]\n", "`area` is 9: it goes from 0 to 8"),
            ("ring = 9\n", "`ring` is 9: it goes from 0 to 8"),
            (
                "velocity = [-65, 0]\n",
                "`velocity` is -65: it goes from -64 to 64",
            ),
            (
                "velocity_jitter = [0, -1]\n",
                "`velocity_jitter` is -1: it goes from 0 to 64",
            ),
            (
                "ring = 1\nradial = [-70, 0]\n",
                "`radial` is -70: it goes from -64 to 64",
            ),
            ("wander = [5, 0]\n", "`wander` is 5: it goes from 0 to 4"),
            (
                "wander_rate = 9\n",
                "`wander_rate` is 9: it goes from 0 to 8",
            ),
            (
                "ring = 1\norbit = 4.5\n",
                "`orbit` is 4.5: it goes from -4 to 4",
            ),
            (
                "ring = 1\norbit = -4.5\n",
                "`orbit` is -4.5: it goes from -4 to 4",
            ),
            ("shade = 0.6\n", "`shade` is 0.6: it goes from 0 to 0.5"),
            ("shade = -0.1\n", "`shade` is -0.1: it goes from 0 to 0.5"),
            ("fade_in = 1.5\n", "`fade_in` is 1.5: it goes from 0 to 1"),
            ("fade_out = -1\n", "`fade_out` is -1: it goes from 0 to 1"),
            ("opacity = 1.1\n", "`opacity` is 1.1: it goes from 0 to 1"),
            ("scale = 0.05\n", "`scale` is 0.05: it goes from 0.1 to 4"),
            (
                "scale = { from = 1, to = 5 }\n",
                "`scale` is 5: it goes from 0.1 to 4",
            ),
            ("glow = 1.5\n", "`glow` is 1.5: it goes from 0 to 1"),
        ] {
            assert_eq!(refused(&format!("rate = 1\n{extra}")), why);
        }
        assert_eq!(
            refused("count = 2\nstagger = 2.5\n"),
            "`stagger` is 2.5: it goes from 0 to 2"
        );
        let life = |life: &str| parse(&BASE.replace("life = 1.0", life)).map(|k| k.life);
        assert_eq!(
            life("life = 0.01\nrate = 1").unwrap_err(),
            "`life` is 0.01: it goes from 0.02 to 30"
        );
        assert_eq!(
            life("life = [1, 31]\nrate = 1").unwrap_err(),
            "`life` is 31: it goes from 0.02 to 30"
        );
        assert_eq!(
            life("life = [0.5, 0.3]\nrate = 1").unwrap_err(),
            "`life = [0.5, 0.3]`: a range is `[min, max]`, and 0.5 is above 0.3"
        );
        assert_eq!(life("rate = 1").unwrap_err(), "missing field `life`");
    }

    #[test]
    fn a_pair_only_where_it_has_a_meaning() {
        assert_eq!(
            refused("rate = 1\nscale = [0.4, 0.7]\n"),
            "`scale = [0.4, 0.7]`: `scale` takes no range; write `{ from = 0.4, to = 0.7 }` to \
             change it over the life"
        );
        assert_eq!(
            refused("rate = 1\nvelocity = 2\n"),
            "`velocity` is `[x, y]`, not one number: write `velocity = [2, 2]`"
        );
        assert_eq!(
            refused("rate = 1\nring = [1.1, 0.8]\n"),
            "`ring = [1.1, 0.8]`: a range is `[min, max]`, and 1.1 is above 0.8"
        );
        assert_eq!(
            refused("rate = 1\nring = 1\nradial = [3, 1]\n"),
            "`radial = [3, 1]`: a range is `[min, max]`, and 3 is above 1"
        );
        // A plain number field takes no pair at all.
        assert!(refused("rate = 1\ngravity = [1, 2]\n").contains("invalid type"));
        assert!(refused("rate = 1\nspeed = 1\n").contains("unknown field `speed`"));
    }

    #[test]
    fn a_ring_is_instead_of_an_area_and_the_arm_needs_one_of_them() {
        assert_eq!(
            refused("rate = 1\nring = 1\narea = [0.5, 0.5]\n"),
            "`ring` is instead of `area`: write one of them"
        );
        let needs = |field: &str| {
            format!(
                "`{field}` needs a `ring` or a non-zero `area`: it moves the particle about \
                 `offset`, from where in them it was born"
            )
        };
        assert_eq!(refused("rate = 1\nradial = 2\n"), needs("radial"));
        assert_eq!(refused("rate = 1\norbit = 0.5\n"), needs("orbit"));
        assert_eq!(
            refused("rate = 1\narea = [0, 0]\norbit = 0.5\n"),
            needs("orbit")
        );
        kind("rate = 1\narea = [0.2, 0]\norbit = 0.5\nradial = [1, 2]\n");
        kind("rate = 1\nring = 0\norbit = -0.5\nradial = -1\n");
    }

    #[test]
    fn glyphs_colours_and_masks_are_counted_and_known() {
        let glyphs = |g: &str| parse(&BASE.replace("\"·\"", g).replace("life", "rate = 1\nlife"));
        assert_eq!(glyphs("\"\"").unwrap_err(), "`glyphs` has 0 glyphs: 1 to 8");
        assert_eq!(
            glyphs("\"123456789\"").unwrap_err(),
            "`glyphs` has 9 glyphs: 1 to 8"
        );
        assert!(
            glyphs("\"'`·░∙◦│°\"").is_ok(),
            "eight glyphs, not eight bytes"
        );
        let colors = |c: &str| {
            parse(
                &BASE
                    .replace("[\"#ffffff\"]", c)
                    .replace("life", "rate = 1\nlife"),
            )
        };
        assert_eq!(colors("[]").unwrap_err(), "`colors` has 0 colours: 1 to 4");
        let five = "[\"#111111\", \"#222222\", \"#333333\", \"#444444\", \"#555555\"]";
        assert_eq!(colors(five).unwrap_err(), "`colors` has 5 colours: 1 to 4");
        assert_eq!(
            refused("rate = 1\nover = [\"fog\"]\n"),
            "`over`: no mask `fog`"
        );
        assert_eq!(
            refused("rate = 1\nover = [\"marked\"]\n"),
            "`over`: the mask `marked` is set by the game, not written in data"
        );
        assert_eq!(
            refused("rate = 1\nover = []\n"),
            "`over` is empty: name at least one mask (`[\"seen\"]` for every cell in sight)"
        );
        assert!(refused("rate = 1\nlean = \"spin\"\n").contains("unknown variant `spin`"));
        assert!(refused("rate = 1\npick = \"first\"\n").contains("unknown variant `first`"));
        assert!(refused("rate = 1\nlayer = \"top\"\n").contains("unknown variant `top`"));
    }
}
