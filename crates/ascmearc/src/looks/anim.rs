//! How glyphs move (`data/looks/anim.toml`), by the terrain or the creature.

use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::{
    Content, ContentError, CreatureDef, CreatureId, Ref, TerrainDef, TerrainId,
};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The glyphs that move.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Anims {
    terrain: BTreeMap<TerrainId, GlyphAnim>,
    creature: BTreeMap<CreatureId, GlyphAnim>,
}

impl Anims {
    pub fn terrain(&self, id: TerrainId) -> Option<&GlyphAnim> {
        self.terrain.get(&id)
    }

    pub fn creature(&self, id: CreatureId) -> Option<&GlyphAnim> {
        self.creature.get(&id)
    }

    /// Every glyph they may show besides the things' own.
    pub fn glyphs(&self) -> impl Iterator<Item = char> {
        (self.terrain.values().chain(self.creature.values())).flat_map(GlyphAnim::extra_glyphs)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    terrain: BTreeMap<Ref<TerrainDef>, GlyphAnim>,
    #[serde(default)]
    creature: BTreeMap<Ref<CreatureDef>, GlyphAnim>,
}

/// Parses and checks `data/looks/anim.toml`: only what `flows` has a `flow`.
pub(super) fn parse(path: &str, text: &str, content: &Content) -> Result<Anims, ContentError> {
    let err = |m: String| ContentError::new(path, m);
    let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    let check = |kind: &str, id: &str, anim: &GlyphAnim, flows: bool| {
        if anim.is_flow() && !flows {
            return Err(err(format!(
                "{kind} `{id}`: only terrain that `flows` has a `flow`"
            )));
        }
        (anim.check()).map_err(|m| err(format!("{kind} `{id}`: {m}")))
    };
    let mut anims = Anims::default();
    for (id, anim) in file.terrain {
        let def = content.terrain(id.id());
        check("terrain", &def.id, &anim, def.flows())?;
        anims.terrain.insert(id.id(), anim);
    }
    for (id, anim) in file.creature {
        check("creature", &content.creature(id.id()).id, &anim, false)?;
        anims.creature.insert(id.id(), anim);
    }
    Ok(anims)
}

/// How a glyph animates.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum GlyphAnim {
    /// Gentle bob inside the cell (mostly vertical, a little sway); phase travels across
    /// neighboring cells so ripples move through pools. Still water.
    Wave {
        #[serde(default = "default_speed")]
        speed: f32,
        #[serde(default = "default_amount")]
        amount: f32,
        /// Strength (0 to 1) of occasional glints: brief brightenings of the glyph in the color
        /// of the light on the cell, so none in the dark. 0 (the default): no glints.
        #[serde(default)]
        glint: f32,
    },
    /// Running water: the glyph moves downstream along the cell's flow direction (set per cell by
    /// the level, see [`ascmearc_simulation::content::Flow`]), leaving the cell on one side and coming back in
    /// on the other, so a stream of it reads as one moving surface. `speed` is in cell widths per
    /// second (on each axis the flow moves along), times the cell's flow speed. `glint` as for
    /// `wave`.
    Flow {
        #[serde(default = "default_speed")]
        speed: f32,
        #[serde(default)]
        glint: f32,
    },
    /// Heartbeat-style "lub-dub" scale pulse.
    Pulse {
        #[serde(default = "default_bpm")]
        bpm: f32,
        #[serde(default = "default_amount")]
        amount: f32,
    },
    /// Foreground color oscillates toward `color`.
    Shimmer {
        color: Rgb,
        #[serde(default = "default_speed")]
        speed: f32,
    },
    /// Cycles through glyph frames, e.g. `"~≈"`.
    Cycle {
        frames: String,
        #[serde(default = "default_fps")]
        fps: f32,
    },
}

fn default_speed() -> f32 {
    1.0
}

fn default_amount() -> f32 {
    0.15
}

fn default_bpm() -> f32 {
    60.0
}

fn default_fps() -> f32 {
    1.0
}

impl GlyphAnim {
    /// Whether this is running water's animation, which follows each cell's
    /// [`ascmearc_simulation::content::Flow`].
    pub fn is_flow(&self) -> bool {
        matches!(self, GlyphAnim::Flow { .. })
    }

    /// Checks the values a content file gave.
    pub fn check(&self) -> Result<(), String> {
        let (values, glint) = match self {
            GlyphAnim::Wave {
                speed,
                amount,
                glint,
            } => ([*speed, *amount], *glint),
            GlyphAnim::Flow { speed, glint } => ([*speed, 0.0], *glint),
            GlyphAnim::Pulse { bpm, amount } => ([*bpm, *amount], 0.0),
            GlyphAnim::Shimmer { speed, .. } => ([*speed, 0.0], 0.0),
            GlyphAnim::Cycle { fps, .. } => ([*fps, 0.0], 0.0),
        };
        if values
            .iter()
            .chain([&glint])
            .any(|v| !v.is_finite() || *v < 0.0)
        {
            return Err("animation values must be finite and not negative".into());
        }
        Ok(())
    }

    /// Every glyph this animation may display besides the base glyph.
    pub fn extra_glyphs(&self) -> impl Iterator<Item = char> + '_ {
        let frames = match self {
            GlyphAnim::Cycle { frames, .. } => frames.as_str(),
            _ => "",
        };
        frames.chars()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::CONTENT;

    #[test]
    fn bad_animations_are_refused() {
        for (text, says) in [
            ("[terrain]\nponds = { kind = \"wave\" }", "at line 2"),
            (
                "[terrain]\nponds = { kind = \"wave\" }",
                "unknown terrain `ponds`",
            ),
            (
                "[creature]\nratt = { kind = \"wave\" }",
                "unknown creature `ratt`",
            ),
            (
                "[terrain]\nwater = { kind = \"wave\", glint = -1 }",
                "finite and not negative",
            ),
            (
                "[terrain]\nriver = { kind = \"flow\", speed = -1 }",
                "finite and not negative",
            ),
            (
                "[terrain]\nwater = { kind = \"flow\" }",
                "terrain `water`: only terrain that `flows` has a `flow`",
            ),
            (
                "[creature]\nrat = { kind = \"flow\" }",
                "creature `rat`: only terrain that `flows` has a `flow`",
            ),
        ] {
            let read = CONTENT.naming(|| parse("anim.toml", text, &CONTENT));
            let said = read.expect_err(text).message;
            assert!(said.contains(says), "{says}: {said}");
        }
    }
}
