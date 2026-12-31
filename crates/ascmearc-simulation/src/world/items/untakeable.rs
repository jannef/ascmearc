//! What is never taken from the player: nothing takes a quest's object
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
//! **Nor is it parted with for good by the player's own hand**, so a slip of the keys
//! never loses a quest: the same check, with a line ([`World::may_use_up`]: "You keep a
//! silver chalice for a quest.", no time).
//!
//! - **Selling** (`barter.rs::deal`): the barter never lists it (`perception::Barter::own`, by
//!   [`untakeable_in`]).
//! - **Loosing and handing over** ([`World::may_use_up`]): a throw
//!   (a throwing weapon, a flask, a weapon's thrown active), a shot
//!   of ammunition (one or a volley), a collar fastened on a beast, a gift to an escort, and the
//!   item an enchanting, a salvage, a cut, a set, a mending, a tempering, or a whittling works
//!   on, and an enchanting's spent ingredients.
//! - **Using up** (the same, before any time is taken): a recipe's inputs
//!   (`craft_make.rs::plan_making`: every recipe, brewing and fletching too), what a rig takes
//!   (`rig.rs::plan_rig`), and the field forge's ingot (`field_forge.rs::plan_field_forge`).
//! - **Changing** ([`World::not_for_quest`]): the item a scroll works on, which stays the player's
//!   and may be worn, wielded, or wed to them (`magic/rework.rs`).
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

    /// Whether the player may part with inventory stack `item`, or keeps it for a quest (module
    /// docs).
    pub(in crate::world) fn may_use_up(&self, item: usize) -> Result<(), Msg> {
        let Some(stack) = self.state.player().inventory.get(item) else {
            return Ok(());
        };
        self.not_for_quest(stack)?;
        // Wed to it, they part with it no more than with a cursed thing worn (`curse.rs`).
        if self.wed_to(item) {
            let what = self.lore().title_phrase(stack).owned_by(self.you());
            return Err(Msg::new(msg::items::WILL_NOT_COME_OFF).role("what", what));
        }
        Ok(())
    }

    /// Whether the player may have `stack` changed, worn or wielded as it may be, or keeps it for
    /// a quest.
    pub(in crate::world) fn not_for_quest(&self, stack: &Stack) -> Result<(), Msg> {
        if self.untakeable(stack) {
            let what = self.lore().phrase(stack);
            return Err(Msg::new(msg::items::KEPT_FOR_QUEST).role("what", what));
        }
        Ok(())
    }
}
