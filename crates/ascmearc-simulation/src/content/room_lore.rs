//! What a scriptorium carries (`docs/dev/world.md`): items of one class the generator
//! lays on its floor ([`RoomLoot`], `loot = { class = "scrolls", count = [2, 4] }`;
//! `mapgen/room_loot.rs`). Item classes come with the objects, loaded after the effects, so the
//! name is kept until `RoomEffects::resolve_loot` turns it into an id.

use super::table::Ref;
use super::{ItemClassDef, ItemClassId};
use serde::Deserialize;

/// `loot = { class = "scrolls", count = [2, 4] }` as data writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LootSpec {
    class: Ref<ItemClassDef>,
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
    /// The loot, if its numbers hold: a draw is made in the range, never empty.
    pub(super) fn resolve(&self) -> Result<RoomLoot, String> {
        match self.count[0] > self.count[1] {
            true => Err("loot.count is [least, most]".into()),
            false => Ok(RoomLoot {
                class: self.class.id(),
                count: self.count,
            }),
        }
    }
}
