//! How a god stands toward the player: the one place prayer asks a god's opinion
//! (`docs/dev/prayer.md` "Who answers"). [`World::standing`] says where the player stands with a
//! faith; a prayer is answered at `heard` or better (`Standing::answers`).
//!
//! The body of `standing` is piety's (`world/faith/piety.rs`, `docs/dev/piety.md`): the band of
//! the player's score with the faith (`data/piety.toml`), `heard` without the rules or for a
//! faith that notices nothing.

use crate::content::{FaithId, Standing};
use crate::world::World;

impl World {
    /// How `faith` stands toward the player now: the band of their piety with it.
    pub(in crate::world) fn standing(&self, faith: FaithId) -> Standing {
        super::piety::standing_of(&self.content, &self.state.progress.piety, faith)
    }
}
