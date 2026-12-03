//! What is never taken from the player (the owner's rule, #2672): nothing takes a quest's object
//! ([`World::quest_objects`]) from the player against their will, no matter what. Every way
//! something leaves the player's pack that they did not choose asks [`World::untakeable`] first
//! and passes such a stack over, as if it were not there: a creature's theft (`snatch.rs`: the
//! thief picks among the rest, or takes nothing), a tithe (`outcome.rs`: the most valuable of the
//! rest goes, or nothing), and an outcome's lost coins (`outcome.rs`). So the victory, which
//! quests' objects lead to, stays reachable while the character lives (spec 01).
//!
//! Harm is not taking: item damage has its own protection, which covers these objects too
//! (`item_damage.rs`, [`World::item_protected`]). Nor is a weapon knocked from the hand or a
//! thing that falls at the player's feet: it lies there to be picked up again.

use crate::object::Stack;
use crate::world::World;

impl World {
    /// Whether nothing may take `stack` from the player against their will (module docs): a
    /// quest's object. The one check every taking makes: whatever else must never be taken
    /// joins it here.
    pub(in crate::world) fn untakeable(&self, stack: &Stack) -> bool {
        self.quest_objects().contains(&stack.object)
    }
}
