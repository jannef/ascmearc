//! A steading's folk (#3391; docs/dev/overworld.md "The steading"): the household an overworld
//! legend gives a steading's cell, `folk = [{ creature = "cottar", npc = "eadwine", at = "house"
//! }, { creature = "hound", at = "yard" }]`, placed in the steading's square when it is made
//! (`mapgen/local/steading.rs::settle`). Each is a creature type, the unique character it is (an
//! npc id with a dialogue, as a legend's `npc`), and the part of the farm it keeps to. The load
//! checks: only on a steading's cell (a location whose square is its own: stairs and a `local`
//! ground), a known creature type, an npc that speaks.

use super::creature::CreatureId;
use super::terrain::TerrainDef;
use super::{Content, Speaker};
use serde::Deserialize;

/// The part of a steading a person keeps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FarmPart {
    /// Inside the farmhouse.
    House,
    /// Inside an outbuilding (the yard where there is none).
    Outbuilding,
    /// The yard between them.
    Yard,
    /// The fenced garden beside the house.
    Garden,
    /// The fenced orchard beside the house.
    Orchard,
}

/// One of a steading's household, as its legend writes it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FolkSpec {
    creature: String,
    npc: Option<String>,
    at: FarmPart,
}

/// One of a steading's household: who, and where at the farm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folk {
    pub creature: CreatureId,
    /// The unique character it is (an npc id with a dialogue), if any.
    pub npc: Option<String>,
    pub at: FarmPart,
}

/// The household `specs` a legend gives a cell of `terrain`, checked.
pub(super) fn parse(
    content: &Content,
    terrain: &TerrainDef,
    specs: &[FolkSpec],
) -> Result<Vec<Folk>, String> {
    if terrain.stairs.is_none() || terrain.local.is_none() {
        return Err(format!(
            "`folk` only on a steading's cell, not on terrain `{}`",
            terrain.id
        ));
    }
    let speaks = |npc: &str| {
        (content.dialogues().iter()).any(|d| d.speaker == Speaker::Npc(npc.to_string()))
    };
    (specs.iter())
        .map(|s| {
            let creature = (content.creature_id(&s.creature))
                .ok_or_else(|| format!("`folk` names unknown creature `{}`", s.creature))?;
            if let Some(npc) = &s.npc
                && !speaks(npc)
            {
                return Err(format!("`folk` npc `{npc}` has no dialogue"));
            }
            Ok(Folk {
                creature,
                npc: s.npc.clone(),
                at: s.at,
            })
        })
        .collect()
}
