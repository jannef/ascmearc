//! The bargain Hole in the world (`MagicEffect::Hole`): no magic works for its holder or on them,
//! good or bad.
//!
//! - **None of their own**: they cast nothing and write no scroll ([`Actor::hole_refuses`], asked
//!   where a status's blocks are), and a scroll, a grimoire, a wand, or a rod is dead in their
//!   hands ([`World::dead_in_hand`]). What they wear and wield does what it is made to do and
//!   nothing by magic (`world/items/worn.rs`). Their potions are `MagicEffect::PotionsInert`.
//! - **None on them** ([`World::untouched`]): what strikes as a spell (a trap's blast and a
//!   breath too) does no harm and lays nothing, a spell's ground (`zone.rs`) neither burns nor
//!   trips them, no magic heals them (`magic_heal.rs`), and they are never teleported.
//! - **No magic, and so as ever**: a god's answer, a song, webs, a creature's touch and gaze, a
//!   curse's grip.

use crate::content::{ActionKind, Content};
use crate::lang::Msg;
use crate::msg;
use crate::world::{Actor, ActorId, World};

impl Actor {
    /// Whether no magic works for it or on it (module docs).
    pub(crate) fn is_hole(&self) -> bool {
        self.rare().talents.summed().magic.hole
    }

    /// Whether an action of `kind` is magic of its own, which it has none of.
    pub(crate) fn hole_refuses(&self, content: &Content, kind: ActionKind) -> bool {
        self.talent_mods(content).magic.hole
            && matches!(kind, ActionKind::Cast | ActionKind::Scribe)
    }
}

impl World {
    /// Whether no magic touches actor `id` (module docs).
    pub(in crate::world) fn untouched(&self, id: ActorId) -> bool {
        self.state.actors.get(&id).is_some_and(Actor::is_hole)
    }

    /// What the player is told of inventory stack `item`, a magic thing they would use, if it is
    /// dead in their hands.
    pub(super) fn dead_in_hand(&self, item: usize) -> Option<Msg> {
        let me = self.state.player();
        let stack = me.inventory.get(item).filter(|_| me.is_hole())?;
        let what = self.lore().title_phrase(&stack.single());
        Some(Msg::new(msg::magic::DEAD_IN_HAND).role("what", what))
    }
}
