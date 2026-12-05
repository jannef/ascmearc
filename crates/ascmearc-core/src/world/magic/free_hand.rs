//! The free hand (the spell components design §8): a spell with a somatic component needs one
//! free hand at the moment it is cast.
//!
//! - **A free hand** is a hand slot that `signs` (`data/slots.toml`: the main, off, and third
//!   hands; not the tail) and is the actor's (a grown one only once a gift opens it), and that is
//!   empty or holds a thing whose object says `spell_hand` (a staff).
//! - So a two-handed weapon fills both hands (unless it is a staff), a weapon and a shield (a
//!   buckler too), two weapons, or two shields leave none, and one one-handed weapon leaves the
//!   off hand. The missile weapon and tool slots are no hands.
//! - **No free hand: the spell is refused**, no time and no mana ([`crate::ability::Unavailable::
//!   NoFreeHand`], asked in [`crate::ability::Ability::unavailable`] after a denying status), and
//!   a creature's AI never picks it (`creature_cast.rs`). A spoken-only spell needs no hand.
//!
//! Nothing is drawn and nothing is saved.

use crate::content::{Component, Content, SpellData};
use crate::world::{Actor, has_slot};

impl Actor {
    /// Whether it has a free hand: a signing hand of its own, empty or holding a `spell_hand`
    /// thing.
    pub fn has_free_hand(&self, content: &Content) -> bool {
        let mods = self.talent_mods(content);
        (content.slot_ids())
            .filter(|(slot, def)| def.signs && has_slot(content, None, &mods, *slot))
            .any(|(slot, _)| match self.equipment.get(slot) {
                None => true,
                Some(item) => (self.inventory.get(item))
                    .is_none_or(|stack| content.object(stack.object).spell_hand),
            })
    }

    /// Whether its hands keep it from casting `spell`: the spell has a gesture and it has no free
    /// hand.
    pub fn hands_full_for(&self, content: &Content, spell: &SpellData) -> bool {
        spell.components.contains(&Component::Somatic) && !self.has_free_hand(content)
    }
}
