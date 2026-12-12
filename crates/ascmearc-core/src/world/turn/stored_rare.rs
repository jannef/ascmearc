//! The layers a stored chunk almost never holds (#3298): one block behind a pointer in
//! [`Stored`](super::stored::Stored), made as the chunk is stored only when one of them holds
//! anything, so a chunk holding none keeps a null pointer. Each field is [`LevelState`]'s of the
//! same name, at the chunk's own cells, saved under the same name and rule; the common three
//! (piles, the ground under features, placed lights) stay in `Stored` itself. Measured on a
//! 3,848-chunk sweep (#3271's survey), the most any of these was held in was blood's 137 chunks.
//!
//! [`LevelState`]: super::level::LevelState

use super::level::{Fire, by_pos, piles};
use crate::blood::Stain;
use crate::chest::Chest;
use crate::content::{
    Altar, Flow, HiddenLocation, LightId, Place, Secret, TerrainId, Trap, TrapId, ZoneKind,
};
use crate::door::Lock;
use crate::geom::Pos;
use crate::ice::Ice;
use crate::lang::Arg;
use crate::object::Stack;
use crate::time::GameTime;
use crate::world::creatures::statue::Statue;
use crate::world::{Blaze, Web};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A stored chunk's rare layers (module docs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Rare {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) ground_memory: BTreeMap<Pos, TerrainId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) altars: BTreeMap<Pos, Altar>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) flow: BTreeMap<Pos, Flow>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "piles")]
    pub(super) object_memory: BTreeMap<Pos, Vec<Stack>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) fires: BTreeMap<Pos, Fire>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) flashes: BTreeMap<Pos, LightId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) locks: BTreeMap<Pos, Lock>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) wedged: BTreeMap<Pos, u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) chests: BTreeMap<Pos, Chest>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) statues: BTreeMap<Pos, Statue>,
    #[serde(
        default,
        skip_serializing_if = "super::hash::unhashed_map",
        with = "by_pos"
    )]
    pub(super) graves: BTreeMap<Pos, Arg>,
    #[serde(
        default,
        skip_serializing_if = "super::hash::unhashed_map",
        with = "by_pos"
    )]
    pub(super) buried: BTreeMap<Pos, TerrainId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) secrets: BTreeMap<Pos, Secret>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) hidden: BTreeMap<Pos, HiddenLocation>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) places: BTreeMap<Pos, Place>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) hollows: BTreeSet<Pos>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) blood: BTreeMap<Pos, Stain>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) blood_memory: BTreeMap<Pos, Stain>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) scorch: BTreeMap<Pos, Stain>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) scorch_memory: BTreeMap<Pos, Stain>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) dug: BTreeMap<Pos, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) zone_memory: BTreeMap<Pos, ZoneKind>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) webs: BTreeMap<Pos, Web>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) burning: BTreeMap<Pos, Blaze>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) catching: BTreeMap<Pos, GameTime>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) burn_due: BTreeSet<(GameTime, Pos)>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) traps: BTreeMap<Pos, Trap>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) trap_memory: BTreeMap<Pos, TrapId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "by_pos")]
    pub(super) ice: BTreeMap<Pos, Ice>,
}

impl Rare {
    /// The block to keep: `None` where every layer is empty, so no chunk holds an empty one.
    pub(super) fn kept(self) -> Option<Box<Self>> {
        (self != Self::default()).then(|| Box::new(self))
    }
}
