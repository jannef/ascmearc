//! What is never taken from the player (the owner's rule, #2672): nothing takes a quest's object
//! ([`World::quest_objects`]) from the player against their will, no matter what. Every way
//! something leaves the player's pack that they did not choose asks [`World::untakeable`] first
//! and passes such a stack over, as if it were not there: a creature's theft (`snatch.rs`: the
//! thief picks among the rest, or takes nothing), a tithe (`outcome.rs`: the most valuable of the
//! rest goes, or nothing), an outcome's lost coins (`outcome.rs`), food rotting away in the pack
//! (`rot.rs::rot_pack`: it stays, rotten) or on the floor where it was dropped
//! (`rot.rs::rot_away`: it stays there, rotten), and the food a beast is offered as it is tamed
//! (`tame.rs::first_food`: the next food, or none). So the victory, which quests' objects lead
//! to, stays reachable while the character lives (spec 01).
//!
//! **Nor is it parted with for good by the player's own hand** (#2708), so a slip of the keys
//! never loses a quest: the same check, with a line ([`World::keeps_for_quest`]: "You keep a
//! silver chalice for a quest.", no time).
//!
//! - **Selling** (`shop.rs::deal`, a drop or a sale in an open shop): such a stack is neither
//!   offered for nor sold, and the sale's preview leaves it out (`perception::Truth::sale`, by
//!   [`untakeable_in`]). A drop in an open shop never leaves the player's own things on its
//!   floor, so nothing of theirs becomes the shop's goods but by a sale.
//! - **Loosing and handing over** (`shop.rs::World::may_loose`, which all of these ask): a throw
//!   (a throwing weapon, a flask, a weapon's thrown active), a shot
//!   of ammunition (one or a volley), a collar fastened on a beast, a gift to an escort, and the
//!   item an enchanting, a salvage, a cut, a set, or a mending works on, and an enchanting's
//!   spent ingredients.
//! - **Using up** ([`World::keeps_for_quest`] alone, before any time is taken): a recipe's inputs
//!   (`craft_make.rs::start_making`: every recipe, brewing and fletching too), what a rig takes
//!   (`rig.rs::start_rig`), and the field forge's ingot (`field_forge.rs::start_field_forge`).
//!
//! A plain drop is no parting: it lies there to be picked up again (a drop in deep water is
//! refused for everything, `swim.rs`; what lies on lava stays there). Handing it in to its quest
//! is the quest's own business.
//!
//! Harm is not taking: item damage has its own protection, which covers these objects too
//! (`item_damage.rs`, [`World::item_protected`]). Nor is a weapon knocked from the hand or a
//! thing that falls at the player's feet: it lies there to be picked up again.

use crate::content::ObjectId;
use crate::lang::Msg;
use crate::msg;
use crate::object::Stack;
use crate::world::{ActorId, Quests, World};
use std::collections::BTreeSet;

/// [`World::untakeable`] while the quests stand as `quests` (perception asks it as the world
/// does).
pub(crate) fn untakeable_in(quests: &Quests, stack: &Stack) -> bool {
    quests.protected().contains(&stack.object)
}

/// The objects nothing takes from actor `id`'s pack while the quests stand as `quests` and
/// `player` is the player: a quest's for the player, none for a creature (what
/// [`World::untakeable`] asks of one stack, for a loop over time that changes a pack: `rot.rs`,
/// `status.rs`; a borrow apart from the actors').
pub(in crate::world) fn untakeable_from(
    quests: &Quests,
    player: ActorId,
    id: ActorId,
) -> &BTreeSet<ObjectId> {
    static NONE: BTreeSet<ObjectId> = BTreeSet::new();
    match id == player {
        true => quests.protected(),
        false => &NONE,
    }
}

impl World {
    /// Whether nothing may take `stack` from the player against their will, nor the player part
    /// with it (module docs): a quest's object. The one check every taking and parting makes:
    /// whatever else must never be taken joins it here.
    pub(in crate::world) fn untakeable(&self, stack: &Stack) -> bool {
        untakeable_in(&self.state.quests, stack)
    }

    /// Whether the player keeps inventory stack `item` rather than part with it (module docs);
    /// says so when they do.
    pub(in crate::world) fn keeps_for_quest(&mut self, item: usize) -> bool {
        let Some(stack) = self.state.player().inventory.get(item) else {
            return false;
        };
        if !self.untakeable(stack) {
            return false;
        }
        let what = self.lore().phrase(stack);
        self.say(Msg::new(msg::items::KEPT_FOR_QUEST).role("what", what));
        true
    }
}
