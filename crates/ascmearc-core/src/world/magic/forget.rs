//! A miscast's lost value and forgetting (the miscasts design
//! §5.1): what the `value_loss` and `forget` kinds of `data/miscasts/` do to the caster.
//!
//! - **Value loss**: the spell cast's value falls by `points`, never below 10, its marks kept
//!   (`spell_value.rs`); a spell at value 10 (a class's never trained among them) loses nothing
//!   more. Training wins the value back (a deepening, casting's marks and rolls).
//! - **Forgetting**: the spell cast is forgotten
//!   ([`Actor::forget_spell`](crate::world::Actor::forget_spell)), a class's spell as much as a
//!   learned one; `spells = N` forgets `N − 1` more known spells, each drawn at random among those
//!   left in menu order ([`Actor::known_spells`](crate::world::Actor::known_spells)); `all` forgets
//!   every spell known. A forgotten spell is learned again only from its grimoire, as the first
//!   time, experience and all (no guard: the owner).
//! - **A creature's** do nothing: its spells are its type's list, never in
//!   [`Actor::spells`](crate::world::Actor::spells).
//! - **The words**: the entry's own line says how it felt; the player is then told what was
//!   lost by name ("You know Fireball less well than you did.", "You have forgotten Fireball and
//!   Haste."), nothing more when nothing was.
//!
//! Determinism: one gameplay draw for each further spell forgotten, none otherwise.

use super::spell_value::LEARNED;
use crate::content::SpellId;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::rng::draw;
use crate::world::{ActorId, World};

impl World {
    /// `caster`'s value in `spell` falls by `points`, never below 10 (module docs).
    pub(super) fn miscast_value_loss(&mut self, caster: ActorId, spell: SpellId, points: u8) {
        let content = self.content.clone();
        let Some(me) = self.state.actors.get_mut(&caster) else {
            return;
        };
        let Some(known) = me
            .spell_value(&content, spell)
            .filter(|t| t.value > LEARNED)
        else {
            return;
        };
        let value = known.value.saturating_sub(points).max(LEARNED);
        me.set_spell(spell, crate::skills::Trained { value, ..known });
        if caster == self.state.player {
            match content.spell_of(spell) {
                Some(def) => self.say(
                    Msg::new(msg::magic::KNOW_LESS_WELL).role("spell", content.spell_phrase(def)),
                ),
                None => self.say(msg::magic::KNOW_THE_SPELL_LESS_WELL),
            }
        }
    }

    /// `caster` forgets `spell`, and `spells − 1` more drawn at random, or every spell it knows
    /// when `spells` is `None` (module docs).
    pub(super) fn miscast_forget(&mut self, caster: ActorId, spell: SpellId, spells: Option<u8>) {
        let content = self.content.clone();
        let Some(me) = self.state.actors.get(&caster) else {
            return;
        };
        if !me.knows_spell(&content, spell) {
            return;
        }
        let mut left: Vec<SpellId> = (me.known_spells(&content).into_iter())
            .filter(|&s| s != spell)
            .collect();
        let mut gone = vec![spell];
        match spells {
            None => gone.append(&mut left),
            Some(n) => {
                for _ in 1..n {
                    if left.is_empty() {
                        break;
                    }
                    let i = draw!(self, "forget/{}", self.state.actors.key(caster))
                        .below(left.len() as u32) as usize;
                    gone.push(left.remove(i));
                }
            }
        }
        if let Some(me) = self.state.actors.get_mut(&caster) {
            for &s in &gone {
                me.forget_spell(&content, s);
            }
        }
        if caster == self.state.player {
            // Each said with its capital: an item of its own (`magic.spell_listed`).
            let names: Vec<Arg> = (gone.iter())
                .filter_map(|&s| content.spell_of(s))
                .map(|d| Msg::new(msg::magic::SPELL_LISTED).role("spell", content.spell_phrase(d)))
                .map(Arg::from)
                .collect();
            self.say(Msg::new(msg::magic::FORGOTTEN).role("spells", Arg::List(names)));
        }
    }
}
