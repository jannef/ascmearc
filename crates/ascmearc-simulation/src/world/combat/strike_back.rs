//! What strikes back at whoever lands a melee blow: the statuses that `retaliates` (Fire cloak),
//! then Barbed hide's barbs. Asked of the one struck, if it lives.

use super::fight::{Harm, Words};
use super::powers::{CombatPower, Moments, Situation, Ways};
use crate::action::Event;
use crate::combat::Strike;
use crate::content::{Content, StatusId};
use crate::damage::{Damage, Rider};
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::world::magic::cast::harmed_by;
use crate::world::{Actor, World};

/// A status that strikes back, a spell of its bearer's in all but the casting: said by the damage
/// type's words ("The fire burns the kobold."), resisted, crediting the bearer with a kill, and
/// the type's rule on the striker if it was harmed. A draw for the dice, and the rule's own.
#[derive(Debug)]
pub(super) struct Retaliation(Rider, StatusId);

impl Retaliation {
    /// `actor`'s, in status order.
    pub(super) fn all_of(actor: &Actor, content: &Content) -> impl Iterator<Item = Self> {
        (actor.effects.iter())
            .filter_map(|e| Some(Self(content.status(e.status).retaliates?, e.status)))
    }
}

impl CombatPower for Retaliation {
    fn when(&self) -> Moments {
        Moments::WOUND_TAKEN
    }

    fn how(&self) -> Ways {
        Ways::MELEE
    }

    fn act(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>) {
        let &Self(rider, status) = self;
        let (me, attacker) = (on.owner, on.other);
        let actors = &world.state.actors;
        if attacker == me || !actors.contains_key(&attacker) || !actors.contains_key(&me) {
            return;
        }
        let from = actors[&me].pos;
        let label = (actors.key(me), actors.key(attacker));
        let mut rng = draw!(world, "gifts/retaliate/{}/{}", label.0, label.1);
        let damage = Damage::new(rider.dice.roll(&mut rng), Some(rider.kind));
        let hit = Strike::Hit { critical: false };
        // Said after the blow's own line.
        world.told_after(|w| {
            let mut made = Vec::new();
            w.spell_strikes(me, attacker, (from, false), (damage, hit), true, &mut made);
            let harmed = harmed_by(me, &made).contains(&attacker);
            // Fire burns ("The fire burns you."); a physical kind strikes by the status's name (an
            // innate Barbed hide: "The barbed hide stabs you.").
            let content = w.content.clone();
            let noun = match content.damage_type(rider.kind).physical {
                true => content.status_phrase(status),
                false => content.damage_type_phrase(rider.kind),
            };
            w.say_spell(Words::of_kind(noun, rider.kind, &content), made, events);
            if harmed {
                w.spell_type_lands(me, Some(rider.kind), &[attacker], events);
            }
        });
    }
}

/// Barbed hide's barbs, by their damage. Not a blow: no roll, no noise, and if it kills, no one
/// earns anything.
#[derive(Debug)]
pub(super) struct Barbs(i32);

impl Barbs {
    pub(super) fn of(actor: &Actor, content: &Content) -> Option<Self> {
        let barbs = actor.talent_mods(content).defence.barbs;
        (barbs > 0).then_some(Self(barbs))
    }
}

impl CombatPower for Barbs {
    fn when(&self) -> Moments {
        Moments::WOUND_TAKEN
    }

    fn how(&self) -> Ways {
        Ways::MELEE
    }

    fn act(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>) {
        let Some(attacker) = world.state.actors.get(&on.other) else {
            return;
        };
        if on.owner == on.other {
            return;
        }
        if on.owner == world.state.player && world.perception.sees_actors_at(attacker.pos) {
            let who = world.called_phrase(attacker);
            world.say(Msg::new(msg::character::CUT_BY_BARBS).role("who", who));
        }
        world.hurt(on.other, self.0, Harm::Barbs(on.owner), events);
    }
}
