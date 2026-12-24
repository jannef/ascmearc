//! Who keeps a shop (the trait `shopkeeper`) keeps pace with the player: its own level follows the
//! highest level the player has reached (`data/shops.toml` `[keeper.growth]`), as it is made and
//! at every level-up wherever it stands, never lowered. So one met long ago, or of a town left long
//! ago, is as strong as one met now, whatever turns it hostile and whenever. What those levels add
//! is the same table's, read by a companion's growth hooks (`world/allies/companion.rs`).

use crate::content::{Content, Trait};
use crate::world::{Actor, World, WorldState};

/// Shopkeeper `actor` rises as the player's highest `level` asks. Nothing for anyone else.
pub(in crate::world) fn keep_pace(actor: &mut Actor, content: &Content, level: u8) {
    if actor.is(Trait::Shopkeeper) {
        let own = content.creature(actor.true_type()).level;
        let level = content.shops().keeper.growth.grade(level, own);
        actor.rise_to(content, level);
    }
}

impl WorldState {
    /// The highest level the player has reached.
    pub(in crate::world) fn highest_level(&self) -> u8 {
        self.player().own_level.max(self.progress.peak)
    }
}

impl World {
    /// The player's level changed: every shopkeeper of every level keeps pace.
    pub(in crate::world) fn pace_keepers(&mut self) {
        let level = self.state.highest_level();
        for actor in self.state.actors.values_mut() {
            keep_pace(actor, &self.content, level);
        }
    }
}
