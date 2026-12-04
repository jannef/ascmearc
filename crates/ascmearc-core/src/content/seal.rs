//! Seals (`assets/data/seals.toml`; docs/design/level-generators.md §5.2): lock-and-key where
//! walls cannot be broken. A **seal gate** (`seal_gate`, shut; `seal_gate_open`) is a grille the
//! player sees through and no one kicks, picks, knocks open, or digs; a **seal-stone**
//! (`seal_stone`) is struck by walking into it, for good, and opens every gate of its **mark** on
//! the level. The marks are this file's rows: an id, the sign's name (a lexicon word,
//! `seal_mark:<id>`) and colour, and a scope (`level`, placed by the planner; `run`, placed by
//! content and kept for the run: `seal_run.rs`, #2693).
//!
//! The rules are `world/fixtures/seal.rs`; a level keeps its gates and stones as [`Seals`]
//! (`LevelTemplate::seals`, `LevelState::seals`). The file is optional: without it no level has a
//! seal. With it, the three terrains must exist: the gates solid and see-through, the open gate
//! walkable, the stone solid, none of them a door or with a `hardness`.

use super::{Content, ContentError, RulesFile, TerrainId};
use crate::color::Rgb;
use crate::geom::{Dir, Pos};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The shut gate's terrain.
pub const GATE: &str = "seal_gate";
/// The open gate's terrain.
pub const GATE_OPEN: &str = "seal_gate_open";
/// The stone's terrain.
pub const STONE: &str = "seal_stone";

/// Where a mark's stone and gates are, and where its strike is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SealScope {
    /// On one level: the strike is kept in the level's [`Seals`].
    Level,
    /// Anywhere in the world (#2693): placed by content (`seal_run.rs`), the strike kept in
    /// `WorldState::seals_struck`.
    Run,
}

/// One mark of `data/seals.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealMark {
    pub id: String,
    /// The sign's name, as written ("hand"): the lexicon word `seal_mark:<id>`.
    pub name: String,
    /// The colour its gates and stones are drawn in.
    pub fg: Rgb,
    pub scope: SealScope,
}

/// `data/seals.toml`, resolved: the marks in file order and the three terrains.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealRules {
    pub marks: Vec<SealMark>,
    pub gate: TerrainId,
    pub gate_open: TerrainId,
    pub stone: TerrainId,
}

impl SealRules {
    /// The mark `id`.
    pub fn mark(&self, id: &str) -> Option<&SealMark> {
        self.marks.iter().find(|m| m.id == id)
    }

    /// Whether `terrain` is one of the three seal terrains.
    pub fn holds(&self, terrain: TerrainId) -> bool {
        [self.gate, self.gate_open, self.stone].contains(&terrain)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    mark: Vec<MarkSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkSpec {
    id: String,
    name: String,
    fg: Rgb,
    scope: SealScope,
}

impl RulesFile for SealRules {
    const PATH: &'static str = "data/seals.toml";

    fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(path, m);
        let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let mut marks: Vec<SealMark> = Vec::new();
        for spec in file.mark {
            if spec.id.is_empty() || spec.id.contains([':', ' ']) {
                return Err(err(format!(
                    "mark `{}`: an id without `:` or spaces",
                    spec.id
                )));
            }
            if marks.iter().any(|m| m.id == spec.id) {
                return Err(err(format!("mark `{}` is given twice", spec.id)));
            }
            if spec.name.trim().is_empty() {
                return Err(err(format!("mark `{}` needs a `name`", spec.id)));
            }
            marks.push(SealMark {
                id: spec.id,
                name: spec.name,
                fg: spec.fg,
                scope: spec.scope,
            });
        }
        let terrain = |id: &str, walkable: bool| {
            let t = (content.terrain_id(id))
                .ok_or_else(|| err(format!("seals need the terrain `{id}`")))?;
            let def = content.terrain(t);
            let door = def.opens_to.is_some() || def.closes_to.is_some();
            if def.walkable != walkable || door || def.breaks.is_some() {
                let how = if walkable { "walkable" } else { "solid" };
                return Err(err(format!(
                    "terrain `{id}` is {how}, no door, and has no `hardness`"
                )));
            }
            Ok(t)
        };
        let rules = SealRules {
            marks,
            gate: terrain(GATE, false)?,
            gate_open: terrain(GATE_OPEN, true)?,
            stone: terrain(STONE, false)?,
        };
        if !content.terrain(rules.gate).transparent {
            return Err(err(format!("terrain `{GATE}` is a grille: `transparent`")));
        }
        Ok(rules)
    }
}

/// A level's seals: its gates and its stones, by cell. The planner (#2692) places those of the
/// level, vault files and hand-made levels those of the run (`seal_run.rs`, #2693). Saved, left
/// out when empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seals {
    /// Every gate, shut or open, with its mark and its inner side.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub gates: BTreeMap<Pos, SealGate>,
    /// Every stone, with its mark and whether it has been struck.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub stones: BTreeMap<Pos, SealStone>,
}

impl Seals {
    pub fn is_empty(&self) -> bool {
        self.gates.is_empty() && self.stones.is_empty()
    }

    /// The mark of the gate or stone at `p`, if one is there.
    pub fn mark_at(&self, p: Pos) -> Option<&str> {
        (self.gates.get(&p).map(|g| g.mark.as_str()))
            .or_else(|| self.stones.get(&p).map(|s| s.mark.as_str()))
    }
}

/// A seal gate: its mark, and the side it opens from to anyone, away from the level's `<`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealGate {
    pub mark: String,
    /// The way from the gate to its inner side.
    pub inner: Dir,
}

impl SealGate {
    /// Whether a bump from `from` into the gate at `at` comes from its inner side: `from` lies
    /// across the gate's line on the `inner` side (a diagonal bump from that side counts).
    pub fn from_inside(&self, at: Pos, from: Pos) -> bool {
        let (dx, dy) = self.inner.delta();
        (from.x - at.x) * dx + (from.y - at.y) * dy > 0
    }
}

/// A seal-stone: its mark, and whether it has been struck (for good).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealStone {
    pub mark: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub struck: bool,
}

/// Serde adapter: maps by position as a list of `[{x, y}, value]` pairs (JSON keys are strings).
mod by_pos {
    use super::{BTreeMap, Deserialize, Pos, Serialize};
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer, V: Serialize>(
        map: &BTreeMap<Pos, V>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(map.iter())
    }

    pub fn deserialize<'de, D: Deserializer<'de>, V: Deserialize<'de>>(
        d: D,
    ) -> Result<BTreeMap<Pos, V>, D::Error> {
        let pairs: Vec<(Pos, V)> = Vec::deserialize(d)?;
        Ok(pairs.into_iter().collect())
    }
}
