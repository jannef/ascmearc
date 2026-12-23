//! The bargain Hole in the world (`MagicEffect::Hole`): no magic works for its holder or on them,
//! good or bad.
//!
//! - **None of their own**: they cast nothing and write no scroll ([`Actor::hole_refuses`], asked
//!   where a status's blocks are), and a scroll, a grimoire, a wand, or a rod is dead in their
//!   hands ([`World::dead_in_hand`]). What they wear and wield does what it is made to do and
//!   nothing by magic (`world/items/worn.rs`). Their potions are `MagicEffect::PotionsInert`.
//! - **None on them** ([`World::untouched`]): what strikes as a spell (a trap's blast and a
//!   breath too) does no harm and lays nothing, a spell's ground (`zone.rs`) neither burns nor
//!   trips them, no magic heals them (`magic_heal.rs`) or brings them back (`restore.rs`), and
//!   they are never teleported nor polymorphed. What lay on them as the bargain fell ends
//!   ([`World::shed_magic`]).
//! - **No magic, and so as ever**: a god's answer, a song, webs, a creature's touch and gaze, a
//!   curse's grip.

use crate::action::Event;
use crate::content::{ActionKind, Content, SpellPurpose, StatusId};
use crate::lang::Msg;
use crate::magic::Rarity;
use crate::msg;
use crate::object::Stack;
use crate::scroll_label::Lore;
use crate::world::allies::bond::is_buff;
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

    /// What it is told of `stack`, if that is a magic thing and dead in its hands.
    pub(crate) fn dead_to(&self, lore: Lore<'_>, stack: &Stack) -> Option<Msg> {
        let def = lore.content.object(stack.object);
        let magic = stack.rarity() != Rarity::Normal
            || !def.powers.is_empty()
            || def.read.is_some()
            || def.grimoire.is_some()
            || def.wand.is_some()
            || def.rod.is_some();
        (self.is_hole() && magic).then(|| {
            Msg::new(msg::magic::DEAD_IN_HAND).role("what", lore.title_phrase(&stack.single()))
        })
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
        me.dead_to(self.lore(), me.inventory.get(item)?)
    }

    /// The player, if they are a hole in the world, loses every status a buff, a hex, or a potion
    /// may have laid on them, a form's too.
    pub(in crate::world) fn shed_magic(&mut self, events: &mut Vec<Event>) {
        let (me, content) = (self.state.player(), &self.content);
        if !me.is_hole() {
            return;
        }
        let laid = |s: StatusId| {
            (content.spells().iter())
                .filter(|def| matches!(def.kind, SpellPurpose::Buff | SpellPurpose::Hex))
                .any(|def| def.effect.laid().is_some_and(|(laid, _)| laid == s))
        };
        let magic: Vec<_> = (me.effects.iter().map(|e| e.status))
            .filter(|&s| is_buff(content, s) || laid(s))
            .collect();
        self.end_statuses(self.state.player, &magic, events);
    }
}
