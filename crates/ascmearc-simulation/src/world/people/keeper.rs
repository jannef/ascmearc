//! Who keeps a shop (the trait `shopkeeper`) keeps pace with the player: each has a pace of its
//! own ([`RareInputs::pace`](crate::world::turn::actor_derived::RareInputs::pace)), the highest
//! level the player has reached, set as it is made and raised at every level-up wherever it
//! stands, never lowered. So one met long ago, or of a town left long ago, is as strong as one met
//! now, whatever turns it hostile and whenever. What the pace adds is `data/shops.toml`
//! `[keeper.growth]`, read by a companion's growth hooks (`world/allies/companion.rs`).

use crate::content::{Content, Factor, Trait};
use crate::world::{Actor, World, WorldState};

/// Shopkeeper `actor` is raised to the player's highest level, its hit points rising with their
/// maximum. Nothing for anyone else.
pub(in crate::world) fn keep_pace(actor: &mut Actor, content: &Content, level: u8) {
    if !actor.is(Trait::Shopkeeper) || level <= actor.rare().pace {
        return;
    }
    let before = actor.max_hp();
    actor.edit(content).rare().pace = level;
    actor.hp += actor.max_hp() - before;
}

impl WorldState {
    /// The highest level the player has reached.
    pub(in crate::world) fn highest_level(&self, content: &Content) -> u8 {
        let factor = Factor::of(content, self.character.as_ref());
        let now = content.experience().level_for(self.experience, factor);
        now.max(self.progress.peak)
    }
}

impl World {
    /// The player's level changed: every shopkeeper of every level keeps pace.
    pub(in crate::world) fn pace_keepers(&mut self) {
        let level = self.state.highest_level(&self.content);
        for actor in self.state.actors.values_mut() {
            keep_pace(actor, &self.content, level);
        }
    }
}
