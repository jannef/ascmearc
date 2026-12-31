//! Magical healing: the one place hit points come back by magic. Every heal of hit
//! points by magic goes through [`World::heal_by_magic`]: the healing spells (Cure wounds, Mend,
//! Benison, Grave feast, a heal's rebound on a foe, a creature's heal, a spell's leech), a
//! paladin's Lay on hands, a healing potion, an altar's or a spring's healing, and Horn of
//! plenty. Besides the hit points, it ends every status whose `cured_by` names
//! [`MAGICAL_HEALING`] (Bleeding, at any degree), even when the heal gives back no hit point.
//! The Phoenix's rising cures the same way ([`World::cure_by_magic`], `stars.rs`), and a
//! priest's prayer for wounds ends Bleeding itself (`pray.rs`).
//!
//! Healing magic wounds the undead, as fire (`heal_harm.rs`), and one who is inside out
//! ([`World::healing_wounds`]): it takes the hit points it would have given, and cures nothing.
//!
//! What harm heals ([`World::absorbed`]: necrotic harm, the undead) is no healing magic: it gives
//! back hit points and no more.
//!
//! Mundane healing is not magic and stays as it was: the Heal skill's bandaging, resting and
//! natural healing, a creature's own regeneration, Vigour, and what
//! eating gives back.
//!
//! The player is told a status ended by its `end` line ("The bleeding stops."), as any cure
//! tells it; a creature the player sees, by the word its status shows by ("The goblin is no
//! longer bleeding.").

use crate::action::Event;
use crate::combat::Blow;
use crate::content::{StatusId, Trait};
use crate::damage::Damage;
use crate::lang::Msg;
use crate::msg;
use crate::status::MAGICAL_HEALING;
use crate::world::combat::fight::Harm;
use crate::world::{ActorId, World};

impl World {
    /// Actor `id` is healed by `by`'s magic (its own, or a place's: `id`): `back` hit points, never
    /// past its maximum nor fewer than it has, then [`World::cure_by_magic`]; nothing if no magic
    /// touches it. Returns the hit points it got back. What it does to one it wounds is said here,
    /// and is an attack of the player's.
    pub(in crate::world) fn heal_by_magic(
        &mut self,
        (by, id): (ActorId, ActorId),
        back: i32,
        events: &mut Vec<Event>,
    ) -> i32 {
        if self.untouched(id) {
            return 0;
        }
        if self.healing_wounds(id) {
            let (blow, of) = match self.has_trait(id, Trait::Undead) {
                true => {
                    let sears = Damage::new(back, self.content.damage_type_id("fire"));
                    let of = if by == id {
                        Harm::Healing
                    } else {
                        Harm::Actor(by)
                    };
                    let harm = self.taken_or_absorbed(id, sears, events);
                    (Blow::plain(harm, sears.kind), of)
                }
                false => (Blow::plain(back, None), Harm::Healing),
            };
            // One immune to fire takes nothing, and nothing is said.
            if blow.damage > 0 {
                if id == self.state.player {
                    self.say(msg::health::HEALING_WOUNDS_YOU);
                } else if let Some(who) = self.seen_phrase(&self.state.actors[&id]) {
                    self.say(Msg::new(msg::health::HEALING_SEARS).role("who", who));
                }
                self.hurt_by(id, &blow, of, events);
            }
            if by == self.state.player {
                self.provoke(id);
            }
            return 0;
        }
        let gained = self.healed(id, back);
        self.cure_by_magic(id, events);
        gained
    }

    /// Actor `id` gets `back` hit points back, never past its maximum nor fewer than it has.
    /// Returns those it got.
    fn healed(&mut self, id: ActorId, back: i32) -> i32 {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return 0;
        };
        let before = actor.hp;
        let max = actor.max_hp();
        actor.hp = actor.hp.saturating_add(back.max(0)).min(max).max(before);
        actor.hp - before
    }

    /// Harm that actor `id` absorbs gives it `back` hit points (`damage::Resistances::meets`),
    /// told after the harm if it closes any wound the player sees.
    pub(in crate::world) fn absorbed(&mut self, id: ActorId, back: i32, events: &mut Vec<Event>) {
        if self.healed(id, back) <= 0 {
            return;
        }
        let actor = &self.state.actors[&id];
        let line = match self.seen_phrase(actor) {
            _ if id == self.state.player => msg::health::WOUNDS_CLOSE_YOU.into(),
            Some(who) => Msg::new(msg::health::WOUNDS_CLOSE).role("who", who),
            None => return,
        };
        let at = actor.pos;
        events.push(Event::Told { line, at });
    }

    /// Whether healing by magic wounds actor `id` (the undead, and Inside out): who tells of a heal
    /// says nothing of closing wounds then, and [`World::heal_by_magic`] tells what it does.
    pub(in crate::world) fn healing_wounds(&self, id: ActorId) -> bool {
        (self.state.actors.get(&id)).is_some_and(|a| {
            a.is(Trait::Undead) || a.talent_mods(&self.content).vigour.mended_by.is_some()
        })
    }

    /// Every status of actor `id` that magical healing cures ends ([`MAGICAL_HEALING`]): the
    /// player told by its end line, a creature the player sees by the word it shows by.
    pub(in crate::world) fn cure_by_magic(&mut self, id: ActorId, events: &mut Vec<Event>) {
        let ended = self.cured_by_magic(id);
        if ended.is_empty() {
            return;
        }
        self.cure(id, MAGICAL_HEALING, events);
        self.say_rid_of(id, &ended);
    }

    /// Creature `id` is rid of `ended`: the player who sees it is told by the word each shows by.
    /// Whether they were.
    pub(super) fn say_rid_of(&mut self, id: ActorId, ended: &[StatusId]) -> bool {
        let Some(actor) = self.state.actors.get(&id) else {
            return false;
        };
        let seen = self.seen_phrase(actor);
        let Some(who) = seen.filter(|_| id != self.state.player) else {
            return false;
        };
        let words: Vec<_> = (ended.iter())
            .filter_map(|&s| self.content.seen_phrase(s))
            .collect();
        let told = !words.is_empty();
        for word in words {
            self.say(
                Msg::new(msg::health::NO_LONGER)
                    .role("who", who.clone())
                    .role("status", word),
            );
        }
        told
    }

    /// The statuses of actor `id` that magical healing would end: a heal that finds it whole
    /// still has these to cure.
    pub(in crate::world) fn cured_by_magic(&self, id: ActorId) -> Vec<StatusId> {
        self.cured_by(id, MAGICAL_HEALING)
    }

    /// The statuses of actor `id` that `means` would end.
    pub(in crate::world) fn cured_by(&self, id: ActorId, means: &str) -> Vec<StatusId> {
        let Some(actor) = self.state.actors.get(&id) else {
            return Vec::new();
        };
        (actor.effects.iter())
            .map(|e| e.status)
            .filter(|&s| (self.content.status(s).cured_by.iter()).any(|c| c == means))
            .collect()
    }
}
