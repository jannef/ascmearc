//! How fire on the ground is drawn, finer than a cell (`assets/data/fire_look.toml`, #2463):
//! the display clock that plays each turn's fire a little behind the game, and the times and
//! amounts of the burn mask's map mode. No colours: they are the burning terrains' and the
//! fire damage type's char.
//!
//! The client reads it (`crates/ascmearc/src/ui/fire_burn.rs`, docs/dev/rendering.md "Fire
//! transitions"). Without the file a cell's fire changes whole at the turn's end. Presentation
//! only: no rule reads it, so it is not in the content fingerprint.
//!
//! Load-time checks: every number finite and at least 0; `catch_up`, `grain`, `settle`, and
//! `cooling` above 0; `edge`, `body`, and `flame` at most 1; `replay` at most `jump`; each soot
//! share above 0 and at most 1; `dabs` at most 32 and `dab_size` at most 2; `dab_glyphs` 1 to 16
//! glyphs, none of them a blank.

use super::ContentError;
use serde::Deserialize;

/// The numbers of `data/fire_look.toml`; times in game seconds unless named otherwise.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireLook {
    /// Real seconds the shown fire takes to catch up with a turn's.
    pub catch_up: f32,
    /// A turn longer than this (a rest, a level entered) is not played whole: the shown fire
    /// jumps to `replay` before the game's time and plays only that.
    pub jump: f32,
    pub replay: f32,
    /// How long before a pixel catches it scorches.
    pub scorch: f32,
    /// The most a pixel's moments are put off by the noise, either way.
    pub fray: f32,
    /// The noise's pieces, in cells.
    pub grain: f32,
    /// How far, in cells, the fire's edge wanders either side of the line between a burning
    /// cell and one beside it that is not burning (or only sooted), a noise deciding where. At
    /// most 1.
    pub edge: f32,
    /// A cell beside the fire outside it counts as catching (and burning out) this long after
    /// its neighbour: a lone burning cell catches all over within it.
    pub fill: f32,
    /// Between two burning cells that burn out far apart, the most a place's burn-out is read
    /// later than its own cell's, and the most before its own burn-out a cell is released
    /// (shows what the fire leaves).
    pub apart: f32,
    /// How long the paint takes to fade as the burning cell shows, and to come back as it
    /// burns out.
    pub settle: f32,
    /// How long the front's heat lasts behind it.
    pub flare: f32,
    /// How strongly the flames' dabs show where a place has caught (#2604: the flames are
    /// glyphs, not painted): their opacity at the full (0 to 1).
    pub flame: f32,
    /// How much of the paint and the flames stays over a cell while it burns all over, its
    /// burning look showing through the rest (0 to 1).
    pub body: f32,
    /// The flames' dabs (#2604): how many to a burning cell (on average), their size against a
    /// cell, their glyphs, and how many times a second each changes its glyph.
    pub dabs: f32,
    pub dab_size: f32,
    pub dab_glyphs: String,
    pub dab_flicker: f32,
    /// How long a burnt-out cell's embers glow.
    pub cooling: f32,
    /// How much of the burning terrain's colour the front, and then the embers, give off.
    pub warmth: f32,
    pub embers: f32,
    /// How far toward the fire's light char a cell beside the fire that does not burn goes:
    /// a floor, and a wall's face.
    pub soot: f32,
    pub soot_wall: f32,
}

/// Parses and checks `data/fire_look.toml`.
pub(super) fn parse(path: &str, text: &str) -> Result<FireLook, ContentError> {
    let err = |m: String| ContentError::new(path, m);
    let f: FireLook = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    let numbers = [
        ("catch_up", f.catch_up),
        ("jump", f.jump),
        ("replay", f.replay),
        ("scorch", f.scorch),
        ("fray", f.fray),
        ("grain", f.grain),
        ("edge", f.edge),
        ("fill", f.fill),
        ("apart", f.apart),
        ("settle", f.settle),
        ("flare", f.flare),
        ("flame", f.flame),
        ("body", f.body),
        ("cooling", f.cooling),
        ("warmth", f.warmth),
        ("embers", f.embers),
        ("soot", f.soot),
        ("soot_wall", f.soot_wall),
        ("dabs", f.dabs),
        ("dab_size", f.dab_size),
        ("dab_flicker", f.dab_flicker),
    ];
    for (key, v) in numbers {
        if !(v.is_finite() && v >= 0.0) {
            return Err(err(format!("`{key}` is a number of at least 0")));
        }
    }
    for (key, v) in [
        ("catch_up", f.catch_up),
        ("grain", f.grain),
        ("settle", f.settle),
        ("cooling", f.cooling),
    ] {
        if v <= 0.0 {
            return Err(err(format!("`{key}` is above 0")));
        }
    }
    if f.edge > 1.0 {
        return Err(err("`edge` is at most 1 (a cell)".into()));
    }
    for (key, v) in [("body", f.body), ("flame", f.flame)] {
        if v > 1.0 {
            return Err(err(format!("`{key}` is a share, at most 1")));
        }
    }
    if f.dabs > 32.0 || f.dab_size > 2.0 {
        return Err(err("`dabs` is at most 32 and `dab_size` at most 2".into()));
    }
    let n = f.dab_glyphs.chars().count();
    if n == 0 || n > 16 || f.dab_glyphs.chars().any(char::is_whitespace) {
        return Err(err(
            "`dab_glyphs` is 1 to 16 glyphs, none of them a blank".into()
        ));
    }
    if f.replay > f.jump {
        return Err(err("`replay` is at most `jump`".into()));
    }
    for (key, v) in [("soot", f.soot), ("soot_wall", f.soot_wall)] {
        if !(v > 0.0 && v <= 1.0) {
            return Err(err(format!("`{key}` is a share above 0, at most 1")));
        }
    }
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::builtin as content;

    const LOOK: &str = "catch_up = 0.5\njump = 30\nreplay = 6\nscorch = 6\nfray = 1.5\n\
        grain = 0.3\nedge = 0.3\nfill = 3\napart = 10\nsettle = 2\nflare = 2\nflame = 0.5\nbody = 0.5\ncooling = 6\nwarmth = 1\nembers = 0.5\n\
        soot = 0.3\nsoot_wall = 0.2\ndabs = 4\ndab_size = 0.5\ndab_glyphs = \"^*\"\ndab_flicker = 9\n";

    #[test]
    fn reads_every_number() {
        let look = parse("fire_look.toml", LOOK).expect("parses");
        assert_eq!((look.catch_up, look.jump, look.replay), (0.5, 30.0, 6.0));
        assert_eq!((look.soot, look.soot_wall), (0.3, 0.2));
    }

    #[test]
    fn refuses_bad_numbers() {
        for bad in [
            LOOK.replace("catch_up = 0.5", "catch_up = 0"),
            LOOK.replace("grain = 0.3", "grain = -1"),
            LOOK.replace("soot = 0.3", "soot = 1.5"),
            LOOK.replace("soot_wall = 0.2", "soot_wall = 0"),
            LOOK.replace("replay = 6", "replay = 60"),
            LOOK.replace("fray = 1.5", "fray = nan"),
            LOOK.replace("edge = 0.3", "edge = 1.5"),
            LOOK.replace("body = 0.5", "body = 2"),
            LOOK.replace("flame = 0.5", "flame = 1.5"),
            LOOK.replace("dabs = 4", "dabs = 40"),
            LOOK.replace("dab_glyphs = \"^*\"", "dab_glyphs = \"\""),
            LOOK.replace("dab_glyphs = \"^*\"", "dab_glyphs = \"^ *\""),
            LOOK.replace("flare = 2\n", ""),
            format!("{LOOK}sparks = 1\n"),
        ] {
            assert!(parse("fire_look.toml", &bad).is_err(), "{bad}");
        }
    }

    /// The shipped file loads with the built-in content.
    #[test]
    fn the_shipped_file_loads() {
        let look = content().fire_look().cloned().expect("the shipped file");
        assert!(look.replay <= look.jump && look.catch_up > 0.0, "{look:?}");
    }
}
