//! What a scriptorium carries (`docs/dev/special-rooms.md`): items of one class the generator
//! lays on its floor ([`RoomLoot`], `loot = { class = "scrolls", count = [2, 4] }`;
//! `mapgen/room_loot.rs`). Item classes come with the objects, loaded after the effects, so the
//! name is kept until `RoomEffects::resolve_loot` turns it into an id.

use super::ItemClassId;
use serde::Deserialize;

/// `loot = { class = "scrolls", count = [2, 4] }` as data writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LootSpec {
    class: String,
    count: [u8; 2],
}

/// The items the generator lays on such a room's floor: between `count[0]` and `count[1]` of
/// them, each a base item of `class` that is loot at the floor's item level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomLoot {
    pub class: ItemClassId,
    pub count: [u8; 2],
}

impl LootSpec {
    /// The fault in these numbers, if any: a draw is made in the range, never empty.
    pub(super) fn check(&self) -> Result<(), String> {
        match self.count[0] > self.count[1] {
            true => Err("loot.count is [least, most]".into()),
            false => Ok(()),
        }
    }

    /// The loot with its class resolved by `class`.
    pub(super) fn resolve(
        &self,
        class: impl Fn(&str) -> Option<ItemClassId>,
    ) -> Result<RoomLoot, String> {
        let name = &self.class;
        Ok(RoomLoot {
            class: class(name).ok_or_else(|| format!("loot: unknown item class `{name}`"))?,
            count: self.count,
        })
    }
}
