//! Spell effects (`assets/data/effects.toml`): what a fireball, a
//! lightning bolt, and later other spells look like.
//!
//! **Presentation only**, like particles: the core loads and checks the file so all content
//! lives in one place, but no rule reads it. The renderer draws each perceived
//! [`crate::Event::Spell`] with its effect; the dev action `effect:ID@X,Y` reads `shape` and
//! `radius` to make such an event for captures. Without the file there are no effects to show.

use super::particles::Host;
use super::{ContentError, Particles, Placement};
use crate::color::Rgb;
use serde::Deserialize;

/// Most the renderer lets an effect dim the rest of the view: never all the way to black.
pub const MAX_DARKEN: f32 = 0.9;
/// The glyph a burst's body is drawn with behind its glyphs ([`EffectDef::fill`]).
pub const FILL_GLYPH: char = '█';

/// How an effect is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EffectShape {
    /// A ball over the cells around a center (a fireball): [`crate::SpellShape::Burst`].
    Burst,
    /// A line along a path (a lightning bolt): [`crate::SpellShape::Bolt`].
    Bolt,
}

/// The light an effect gives while it burns: a point light at a burst's center, or along a
/// bolt's path every other cell. Visual only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectLight {
    /// At full strength, `[r, g, b]`: 255 = fully lit, more = overbright (as in
    /// `data/lights.toml`).
    pub color: [u16; 3],
    /// Reach in cells; it falls off like gameplay light.
    pub radius: i32,
}

/// The trace a bright bolt leaves in the eye (`fx-eye-candy` 4.10): when it is gone, a faint dark
/// line lies where its last shape was, still, and fades. Visual only.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Afterimage {
    /// The line's color.
    pub color: Rgb,
    /// How opaque the line is at first, 0 to 1.
    pub opacity: f32,
    /// How long it takes to fade, from the end of the bolt.
    pub seconds: f32,
}

/// How much everything but the effect's own light dims while it peaks, and for how long.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Darken {
    /// The share of the other light taken away at the deepest (the renderer stops at
    /// [`MAX_DARKEN`]).
    pub amount: f32,
    /// From the start of the impact until the view is back to normal.
    pub seconds: f32,
}

/// The embers a fire effect leaves (`fx-eye-candy` 4.7): when its flames are gone, the cells it
/// was seen burning keep a dull glow in their glyphs and a faint light on the floor, cooling to
/// nothing cell by cell. Visual only.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Afterglow {
    /// The glow's color at its hottest.
    pub color: Rgb,
    /// About how long a cell takes to cool, from the start of the linger (each cell a little
    /// sooner or later).
    pub seconds: f32,
    /// The light the embers give at their hottest, `[r, g, b]` as [`EffectLight::color`], over
    /// a burst's radius (along a bolt every other cell, one cell): none when left out.
    #[serde(default)]
    pub light: Option<[u16; 3]>,
}

/// The screen shake when the effect lands near the player.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shake {
    /// The largest offset, in logical pixels, when it lands on the player's cell.
    pub pixels: f32,
    /// It shakes when it lands within this many cells of the player, less the farther.
    pub radius: i32,
    /// How long the shake takes to die down.
    pub seconds: f32,
}

/// A blast's pressure passing outward (`fx-eye-candy` 4.17): a thin ring of wavering air from a
/// burst's center to a few cells past its edge, pushing the picture outward a pixel or two.
/// Visual only.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ripple {
    /// The largest push, in logical pixels, as it sets out; it fades to none as it goes.
    pub pixels: f32,
    /// How many cells past the burst's edge it reaches.
    pub reach: f32,
    /// Half the ring's width, in cells.
    pub width: f32,
    /// How long it takes from the center to its reach, from the start of the impact.
    pub seconds: f32,
}

/// One spell effect.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectDef {
    pub id: String,
    pub shape: EffectShape,
    /// Bursts: the radius of the dev action's burst (traps and spells give their own).
    #[serde(default = "one")]
    pub radius: i32,
    /// Cells per second: a burst's projectile flying from its origin to its center, a bolt
    /// drawing out along its path.
    pub speed: f32,
    /// Bursts: seconds it takes to grow to its full size, at the start of the impact.
    #[serde(default)]
    pub grow: f32,
    /// Seconds at full strength.
    pub impact: f32,
    /// Seconds fading out after the impact.
    pub linger: f32,
    /// How many times it flashes during the impact (a bolt); 0 burns steadily (a burst).
    #[serde(default)]
    pub flashes: u32,
    /// Seconds each glyph shape lasts before another is picked.
    pub flicker: f32,
    /// Bursts: glyphs by heat, hottest first. Bolts: the line glyph its strokes are drawn with
    /// (turned along each), then the one of its forks (the same if left out).
    pub glyphs: String,
    /// Bursts: the glyph that flies from the origin to the center (when they differ).
    #[serde(default)]
    pub projectile: Option<char>,
    /// Colors, hottest (brightest) first: a burst's core and a flash at its brightest, then
    /// outward and as it cools.
    pub colors: Vec<Rgb>,
    /// How much its hottest glyphs glow (bloom), 0 to 1.
    #[serde(default)]
    pub glow: f32,
    /// Bursts: how opaque the glowing body behind each cell's glyph is at its hottest, 0 (none)
    /// to 1: a solid block a shade cooler than the glyph, thinning out toward the edge.
    #[serde(default)]
    pub fill: f32,
    /// Bolts: the chance, per cell and flash, of a short fork off the line, 0 to 1.
    #[serde(default)]
    pub branches: f32,
    /// Bolts: the glyph of a ray's head (an icicle's point). With one the bolt is a **ray**: a
    /// straight line, not a jagged one, whose head flies along it at `speed`, the line behind it
    /// fading over `tail` seconds; it strikes once at the end.
    #[serde(default)]
    pub head: Option<char>,
    /// Bolts: seconds each stretch of the line takes to fade after the bolt's front (a ray's head)
    /// has passed it. A jagged bolt with one does not flash its whole line at the impact: its
    /// trail fades behind its front as a ray's does (Magic missile's).
    #[serde(default)]
    pub tail: f32,
    /// Jagged bolts (no `head` or `tail`): the dark trace its last shape leaves.
    #[serde(default)]
    pub afterimage: Option<Afterimage>,
    #[serde(default)]
    pub light: Option<EffectLight>,
    #[serde(default)]
    pub darken: Option<Darken>,
    #[serde(default)]
    pub shake: Option<Shake>,
    /// Bursts: the pressure ring of a blast.
    #[serde(default)]
    pub ripple: Option<Ripple>,
    #[serde(default)]
    pub afterglow: Option<Afterglow>,
    /// `flight` (from a burst's projectile), `impact`, and `linger` particle placements
    /// (`data/particles/`).
    #[serde(default)]
    pub particles: Vec<Placement>,
}

fn one() -> i32 {
    1
}

impl EffectDef {
    /// Every glyph it may draw itself (its body's fill is the full block, `█`); its particles'
    /// glyphs are their kinds'.
    pub fn glyphs(&self) -> impl Iterator<Item = char> + '_ {
        (self.glyphs.chars())
            .chain((self.fill > 0.0).then_some(FILL_GLYPH))
            .chain(self.projectile)
            .chain(self.head)
    }

    /// Checks that it is well formed, returning what is wrong: an id action text can name,
    /// times that are numbers, a projectile that arrives, colors and glyphs to draw with, and no
    /// field its shape would ignore.
    fn check(&self) -> Result<(), String> {
        let bad_id = |c: char| matches!(c, ':' | '@' | '>') || c.is_whitespace();
        if self.id.is_empty() || self.id.contains(bad_id) {
            return Err("an effect id is a word without `:`, `@`, `>`, or spaces".into());
        }
        let times = [
            self.afterimage.map_or(0.0, |a| a.seconds),
            self.impact,
            self.linger,
            self.flicker,
            self.grow,
            self.tail,
            self.darken.map_or(0.0, |d| d.seconds),
            self.shake.map_or(0.0, |s| s.seconds),
            self.ripple.map_or(0.0, |r| r.seconds),
            self.afterglow.map_or(0.0, |a| a.seconds),
        ];
        if times.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err("times are seconds, 0 or more".into());
        }
        if !(self.speed.is_finite() && self.speed > 0.0) {
            return Err("`speed` must be above 0 cells a second".into());
        }
        if (self.afterimage).is_some_and(|a| !(0.0..=1.0).contains(&a.opacity)) {
            return Err("an afterimage's `opacity` is 0 to 1".into());
        }
        if self.colors.is_empty() {
            return Err("an effect needs at least one color".into());
        }
        if let Some(r) = self.ripple {
            let sizes = [r.pixels, r.reach, r.width];
            if sizes.iter().any(|v| !v.is_finite() || *v < 0.0) || r.width == 0.0 {
                return Err(
                    "a ripple's `pixels` and `reach` are 0 or more, `width` above 0".into(),
                );
            }
            if r.seconds == 0.0 || self.shape == EffectShape::Bolt {
                return Err("a `ripple` is a burst's, and takes `seconds` above 0".into());
            }
        }
        let glyphs = self.glyphs.chars().count();
        match self.shape {
            EffectShape::Burst => {
                if glyphs == 0 {
                    return Err("a burst needs at least one glyph".into());
                }
                if self.head.is_some() || self.tail > 0.0 || self.afterimage.is_some() {
                    return Err("a burst has no `head`, `tail`, or `afterimage`".into());
                }
            }
            EffectShape::Bolt => {
                if !(1..=2).contains(&glyphs) {
                    return Err("a bolt has one or two glyphs: its line, then its forks".into());
                }
                if self.projectile.is_some() || self.fill > 0.0 {
                    return Err("a bolt has no `projectile` or `fill`".into());
                }
                if self.head.is_some() && self.branches > 0.0 {
                    return Err("a ray (a bolt with a `head`) is straight: no `branches`".into());
                }
                if self.afterimage.is_some() && (self.head.is_some() || self.tail > 0.0) {
                    return Err("an `afterimage` is a jagged bolt's: no `head` or `tail`".into());
                }
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EffectFile {
    #[serde(default)]
    effect: Vec<EffectDef>,
}

/// Parses and checks `data/effects.toml`: the effects in file order, ids unique, their
/// particle placements resolved against the particle table.
pub(super) fn parse(
    file: &str,
    text: &str,
    particles: &Particles,
) -> Result<Vec<EffectDef>, ContentError> {
    let err = |m: String| ContentError::new(file, m);
    let mut parsed: EffectFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    for i in 0..parsed.effect.len() {
        let effect = &mut parsed.effect[i];
        let id = effect.id.clone();
        (effect.check()).map_err(|m| err(format!("effect `{id}`: {m}")))?;
        let host = Host::Effect {
            projectile: effect.projectile.is_some(),
        };
        for placement in &mut effect.particles {
            (particles.place(placement, host))
                .map_err(|m| err(format!("effect `{id}`: particles: {m}")))?;
        }
        if parsed.effect[..i].iter().any(|e| e.id == id) {
            return Err(err(format!("effect `{id}` is defined twice")));
        }
    }
    Ok(parsed.effect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ParticleTrigger;

    const BALL: &str = r##"
[[effect]]
id = "ball"
shape = "burst"
radius = 2
speed = 20
grow = 0.1
impact = 0.2
linger = 0.4
flicker = 0.05
glyphs = "▓▒░"
projectile = "*"
colors = ["#ffffff", "#ff8000"]
light = { color = [800, 400, 100], radius = 6 }
darken = { amount = 0.6, seconds = 0.3 }
shake = { pixels = 4, radius = 6, seconds = 0.25 }

[[effect.particles]]
kind = "ember"
on = "impact"
"##;

    const EMBER: &str = "[[particle]]\nid = \"ember\"\nglyphs = \"'\"\n\
                         colors = [\"#ffc040\"]\ncount = 2\nlife = 0.5\n";

    /// Embers a ball may leave (`afterglow`), a line of it.
    const EMBERS: &str = "afterglow = { color = \"#a02808\", seconds = 2.0, light = [90, 24, 6] }";

    fn parse(file: &str, text: &str) -> Result<Vec<EffectDef>, ContentError> {
        super::parse(
            file,
            text,
            &crate::content::particles::tests::table(EMBER).unwrap(),
        )
    }

    const BOLT: &str = r##"
[[effect]]
id = "bolt"
shape = "bolt"
speed = 200
impact = 0.3
linger = 0.2
flashes = 3
flicker = 0.04
glyphs = "━─"
colors = ["#ffffff", "#80a0ff"]
branches = 0.3
"##;

    /// A ball's pressure ring (`ripple`), a line of it.
    const RIPPLE: &str = "ripple = { pixels = 1.5, reach = 3, width = 0.5, seconds = 0.25 }";

    /// The trace a bolt may leave (`afterimage`), a line of it.
    const TRACE: &str = "afterimage = { color = \"#2a1040\", opacity = 0.1, seconds = 0.35 }";

    #[test]
    fn parses_bursts_and_bolts_with_defaults() {
        let effects = parse("effects", &format!("{BALL}{BOLT}")).expect("valid");
        let (ball, bolt) = (&effects[0], &effects[1]);
        assert_eq!((ball.shape, ball.radius), (EffectShape::Burst, 2));
        assert_eq!(ball.light.map(|l| l.color), Some([800, 400, 100]));
        assert_eq!(ball.particles[0].on, ParticleTrigger::Impact);
        assert_eq!(ball.particles[0].name, "ember");
        assert_eq!(ball.glyphs().collect::<String>(), "▓▒░*");
        assert_eq!(
            (bolt.shape, bolt.radius, bolt.grow),
            (EffectShape::Bolt, 1, 0.0)
        );
        assert_eq!((bolt.light, bolt.darken, bolt.shake), (None, None, None));
        assert_eq!(ball.afterglow, None);
        assert!(parse("effects", "").expect("no effects").is_empty());
        assert_eq!(bolt.afterimage, None);
        let traced = parse("effects", &format!("{BOLT}{TRACE}\n")).expect("a traced bolt");
        let trace = traced[0].afterimage.expect("an afterimage");
        assert_eq!((trace.opacity, trace.seconds), (0.1, 0.35));
        let embers = BALL.replace("shake =", &format!("{EMBERS}\nshake ="));
        let embers = parse("effects", &embers).expect("a ball that leaves embers");
        let afterglow = embers[0].afterglow.expect("embers");
        assert_eq!(
            (afterglow.seconds, afterglow.light),
            (2.0, Some([90, 24, 6]))
        );
        let rippled = BALL.replace("shake =", &format!("{RIPPLE}\nshake ="));
        let ripple = parse("effects", &rippled).expect("a rippling ball")[0].ripple;
        assert_eq!(ripple.map(|r| (r.reach, r.seconds)), Some((3.0, 0.25)));
        assert_eq!(ball.ripple, None);
        // A jagged bolt may have a fading trail too, not only a ray.
        let trail = parse("effects", &format!("{BOLT}tail = 0.3\n")).expect("a trailing bolt");
        assert_eq!((trail[0].head, trail[0].tail), (None, 0.3));
    }

    #[test]
    fn rejects_bad_effects() {
        for (bad, why) in [
            (format!("{BALL}{BALL}"), "twice"),
            (BALL.replace("\"ball\"", "\"fire ball\""), "effect id"),
            (BALL.replace("\"ball\"", "\"ball@2\""), "effect id"),
            (BALL.replace("speed = 20", "speed = 0"), "speed"),
            (BALL.replace("linger = 0.4", "linger = -1"), "seconds"),
            (BALL.replace("seconds = 0.25", "seconds = nan"), "seconds"),
            (
                format!("{BOLT}{}\n", TRACE.replace("0.35", "-1")),
                "seconds",
            ),
            (
                format!("{BOLT}{}\n", TRACE.replace("0.1", "1.5")),
                "opacity",
            ),
            (format!("{BOLT}{TRACE}\ntail = 0.2\n"), "jagged bolt's"),
            (
                BALL.replace("shake =", &format!("{TRACE}\nshake =")),
                "`afterimage`",
            ),
            (
                BALL.replace("shake =", &format!("{EMBERS}\nshake ="))
                    .replace("2.0", "-2"),
                "seconds",
            ),
            (
                BALL.replace("shake =", &format!("{RIPPLE}\nshake ="))
                    .replace("width = 0.5", "width = 0"),
                "`width` above 0",
            ),
            (
                BALL.replace("shake =", &format!("{RIPPLE}\nshake ="))
                    .replace("seconds = 0.25 }\nshake", "seconds = 0 }\nshake"),
                "a burst's",
            ),
            (format!("{BOLT}{RIPPLE}\n"), "a burst's"),
            (BALL.replace("glyphs = \"▓▒░\"", "glyphs = \"\""), "glyph"),
            (
                BALL.replace("colors = [\"#ffffff\", \"#ff8000\"]", "colors = []"),
                "color",
            ),
            (
                BALL.replace("on = \"impact\"", "on = \"step\""),
                "particles",
            ),
            (
                BALL.replace("projectile = \"*\"\n", "")
                    .replace("\"impact\"", "\"flight\""),
                "`flight` ones with a `projectile`",
            ),
            (
                BALL.replace("\"ember\"", "\"spark\""),
                "effect `ball`: particles: no particle kind `spark`",
            ),
            (
                BALL.replace("\"impact\"", "\"flight\""),
                "`flight` needs a continuous kind (`rate`), and this kind is a burst (`count`)",
            ),
            (BOLT.replace("━─", "━─│"), "one or two glyphs"),
            (BOLT.replace("\"━─\"", "\"\""), "one or two glyphs"),
            (format!("{BOLT}projectile = \"*\"\n"), "projectile"),
            (format!("{BOLT}sparkle = 1\n"), "unknown field"),
            (format!("{BOLT}head = \"▶\"\n"), "straight"),
            (
                BALL.replace("projectile = \"*\"\n", "projectile = \"*\"\nhead = \"▶\"\n"),
                "head",
            ),
        ] {
            let e = parse("effects", &bad).expect_err(why);
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }

    #[test]
    fn the_builtin_effects_are_a_fireball_and_a_lightning_bolt() {
        let content = super::super::Content::builtin().expect("builtin content");
        let fireball = content.effect("fireball").expect("a fireball");
        assert_eq!(fireball.shape, EffectShape::Burst);
        assert!(fireball.darken.is_some() && fireball.shake.is_some() && fireball.light.is_some());
        let bolt = content.effect("lightning_bolt").expect("a lightning bolt");
        assert_eq!(bolt.shape, EffectShape::Bolt);
        assert!(
            (2..=3).contains(&bolt.flashes),
            "it flickers two or three times"
        );
        // Their glyphs are in the atlas.
        let glyphs = content.glyphs();
        assert!(
            fireball
                .glyphs()
                .chain(bolt.glyphs())
                .all(|c| glyphs.contains(&c))
        );
    }
}
