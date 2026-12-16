//! Item damage (#1168): one damaged state, whatever does it. Acid and rust
//! from a creature's `corrodes` (`corrode.rs`), heat from one whose kind is fire, and a failed
//! attempt at the anvil or with the knife (`temper.rs`) all go through [`World::harm_item`]:
//!
//! - **Protected**: [`World::item_protected`] (#1170), read by every source of item damage,
//!   floor ruin (`ruin.rs`) too, first: a unique item, an item of the `proof` affix ("of
//!   Proof"), and every object a quest asks to be brought or delivered
//!   ([`World::quest_objects`]) are never harmed, by anything. A quest's reward is not
//!   protected unless another quest asks for it.
//! - **Proof**: an item whose main part's material is `proof` (adamantium; [`proof`]) is never
//!   damaged either: it withstands every harm, a failed attempt too, drawing nothing; a spell's
//!   ruin spares it (`ruin.rs`), and creatures' gear of it is never found damaged
//!   (`gear_condition.rs`). Unlike a protected item it may still be salvaged or set with a gem.
//! - **Withstood**: [`World::withstands`], the one check every source makes, first: protected
//!   or proof, it withstands everything, drawing nothing. Else the item's
//!   main part's material withstands the [`ItemHarm`] by its `resists` chance in percent
//!   (`data/materials/`): 0 never, 100 always, neither drawing; else one gameplay draw. A failed
//!   attempt ([`ItemHarm::Work`]) is never withstood by the material. Withstood, nothing changes.
//! - **Damaged**: else an undamaged item is damaged, the smith's state ([`Worked`]: its
//!   improvements gone and a point worse, its word the harm's, "rusted"), and a successful
//!   Temper or Whittle repairs it, whatever damaged it.
//! - **Destroyed**: an item damaged already is destroyed, as a second failed temper destroys it.
//!
//! What is said is the source's.

use crate::content::{Content, ItemHarm, ObjectId};
use crate::magic::Worked;
use crate::magic::worked::{proof, protected};
use crate::object::Stack;
use crate::rng::draw;
use crate::world::World;
use std::collections::BTreeSet;

/// What came of harm reaching an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Harmed {
    /// It withstood it: nothing changed.
    Withstood,
    /// It is damaged now.
    Damaged,
    /// It was damaged already and is gone.
    Destroyed,
}

impl World {
    /// Whether the player's item at pack position `at` withstands `harm` (module docs): the
    /// one check every source of item damage makes.
    pub(super) fn withstands(&mut self, at: usize, harm: ItemHarm) -> bool {
        let content = &self.content;
        let stack = &self.state.player().inventory[at];
        if self.item_protected(stack) || proof(content, stack) {
            return true;
        }
        let main = stack.parts(content).first().map(|p| p.material);
        let chance = main.map_or(0, |m| content.material(m).resists().of(harm));
        match chance {
            0 => false,
            100.. => true,
            chance => draw!(self, "item_damage/withstands/player").chance(u32::from(chance)),
        }
    }

    /// `harm` reaches the player's item at pack position `at`, one item: withstood, damaged, or
    /// destroyed (module docs). Its state so far is the stack's (a craft's attempt counted).
    pub(in crate::world) fn harm_item(&mut self, at: usize, harm: ItemHarm) -> Harmed {
        if self.withstands(at, harm) {
            return Harmed::Withstood;
        }
        let content = self.content.clone();
        let stack = &self.state.player().inventory[at];
        let mut worked = stack.worked().cloned().unwrap_or_else(Worked::default);
        if worked.damaged {
            self.player_mut()
                .edit(&content)
                .inventory
                .remove_one(at, &content);
            self.keep_hp_within_max(self.state.player);
            return Harmed::Destroyed;
        }
        worked.damage(harm);
        (self.player_mut().edit(&content).inventory).change(at, &content, |s| s.set_worked(worked));
        Harmed::Damaged
    }

    /// Whether `stack` is protected from all item damage (module docs): what every source,
    /// floor ruin too, reads.
    pub(in crate::world) fn item_protected(&self, stack: &Stack) -> bool {
        protected(&self.content, self.quest_objects(), stack)
    }

    /// The objects protected for the quests' sake: what a quest asks to be brought or
    /// delivered, a fixed quest's until it is done for good (before it is given too: the
    /// chalice lies in its barrow first), a rolled quest's drawn object while it is active, and
    /// the object of every unique marked `quest = true`, always (the ducal ring, #2715). A
    /// quest's reward is among them only when another quest asks for it. Stored with the
    /// quests, which keep it as their records change (`Quests::protected`, #3401).
    pub(in crate::world) fn quest_objects(&self) -> &BTreeSet<ObjectId> {
        self.state.quests.protected()
    }
}

/// [`World::quest_objects`] of `quests`, worked out afresh: what `Quests` stores
/// (`Quests::rebuild`) and the debug check after every action compares with.
pub(crate) fn quest_objects(
    content: &Content,
    quests: &crate::world::Quests,
) -> BTreeSet<ObjectId> {
    let done = |id: &str| quests.record(id).is_some_and(|r| r.completed > 0);
    // Only the run's campaign's quests and the shared ones: another campaign's, held in the same
    // content (the test world's, in a build with it), never protect anything. A run outside
    // every campaign (a test's own scenario) has none to keep to.
    let ours = |def: &&crate::content::QuestDef| {
        quests.campaign.is_empty() || (def.campaign.as_deref()).is_none_or(|c| c == quests.campaign)
    };
    (content.quests().iter())
        .filter(ours)
        .filter_map(|def| match def.is_rolled() {
            false if done(&def.id) && !def.repeatable => None,
            false => def.hand_in(),
            true if quests.is_active(def) => quests.given(content, def).hand_in(),
            true => None,
        })
        .map(|(object, _)| object)
        .chain(content.quest_unique_objects())
        .collect()
}

/// Whether the player knows `stack` to be protected from item damage while the quests stand as
/// `quests` (the item description's make lines, which read perception, not the world):
/// [`protected`] once its magic is identified; before, a quest's object or a unique (its rarity
/// shows, #1975), so an unknown Proof is not given away.
pub(crate) fn protected_in(
    content: &Content,
    quests: &crate::world::Quests,
    stack: &Stack,
) -> bool {
    let quest = quests.protected();
    match stack.is_identified() {
        true => protected(content, quest, stack),
        false => stack.is_unique() || quest.contains(&stack.object),
    }
}
