//! Spell reflection (the combat progression design §4.3, §4.4, §5):
//! Sword and Board's capstone turns a spell its holder's shield blocked back at the
//! caster.
//!
//! - **Trigger**: a spell that rolls an attack against Defence (an `attack` or `touch`
//!   resolution: a ray, a bolt, a touch; a scroll's or a wand's too) whose miss the roll put down
//!   to the target's Shield ([`crate::combat::Defence::why_missed`], as a blocked blow's) raises
//!   [`Trigger::SpellBlocked`] for the target, with what it holds (`cast.rs::cast_single`, the
//!   one place a spell's attack roll is made). A miss by Parry or Dexterity, a fumble, and every
//!   spell with no attack roll (bursts, cones, lines, hexes asking a check) raise nothing.
//! - **Effect**: [`PowerDoes::ReflectSpell`] in [`World::trigger`], the one place triggered
//!   abilities fire, only marks the reflector ([`World::count_reflection`]) while its `per_turn` cap
//!   allows; the cast code then casts the spell again ([`World::turn_back`]): from the reflector's
//!   cell back along the way it came (cells it flew through empty) at its caster, with the
//!   caster's dice, to-hit, and riders, rolling its own attack against the caster's
//!   Defence. No mana is spent again, and the reflector pays nothing (no time, no stamina).
//! - **Caps**: `per_turn` reflections a turn of the reflector's, counted here and cleared as its
//!   action is spent ([`World::reflections_spent`], from `spend_actions`); and the reflected
//!   flight is the mark: it never raises the trigger, so it is never reflected again (two
//!   shield-bearing casters cannot bat a bolt back and forth).
//!
//! Creatures' spells are still intents (`ai.rs`), so today only the player's spells are blocked
//! and turned back, by a creature with the rank; the code takes any caster and reflector.
//! Nothing here is saved. Determinism: deciding draws nothing; the reflected spell's attack roll
//! and dice are drawn as the caster's cast draws them, after the blocked roll.
//!
//! [`Trigger::SpellBlocked`]: crate::content::Trigger::SpellBlocked
//! [`PowerDoes::ReflectSpell`]: crate::content::PowerDoes::ReflectSpell

use super::blow::Made;
use super::fight::creature;
use super::powers::{Moments, Situation};
use crate::action::{AttackKind, Event, SpellShape};
use crate::combat::{Blow, Category};
use crate::content::{Shape, SpellData, Trigger};
use crate::dice::Roll;
use crate::geom::Pos;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::world::{ActorId, AttackSkills, World};

/// The reflections' transient state (never saved).
#[derive(Clone, Debug, Default)]
pub(in crate::world) struct Reflections {
    /// Reflections made in the turn of each actor's under way, by actor.
    made: Vec<(ActorId, u8)>,
    /// The actor whose ability has just chosen to turn the blocked spell back.
    turning: Option<ActorId>,
}

/// A single-target spell as its caster cast it: what a reflection casts again.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) struct Shot<'s> {
    pub(in crate::world) def: &'s SpellData,
    /// Its effect's id (drawn along its way), or empty.
    pub(in crate::world) effect: &'s str,
    pub(in crate::world) dice: Roll,
    /// The caster's roll hook: a die showing this or less is drawn once more.
    pub(in crate::world) reroll: u32,
    /// The caster's to-hit with it.
    pub(in crate::world) to_hit: i32,
    /// The natural roll from which it threatens a critical: the caster's
    /// [`crate::world::Actor::spell_threat`] for its own cast, else [`crate::combat::DEFAULT_THREAT`].
    pub(in crate::world) threat: u8,
    /// The spell attack skill and caster style it is cast with (the caster's own cast of a
    /// spell that rolls to hit; none for a scroll, a wand, or a reflected flight).
    pub(in crate::world) skills: AttackSkills,
    /// The percent of its rolled harm it does: 100, a fork's less (`world/magic/fork.rs`).
    pub(in crate::world) share: u8,
}

/// A spell turned back: by whom, at whom, the way back, and the spell.
#[derive(Clone, Debug)]
pub(in crate::world) struct Turned<'s> {
    pub(in crate::world) reflector: ActorId,
    pub(super) caster: ActorId,
    path: Vec<Pos>,
    pub(super) shot: Shot<'s>,
}

impl World {
    /// [`crate::content::PowerDoes::ReflectSpell`] fired for `by`: it turns the spell back if
    /// it has made fewer than `per_turn` reflections this turn of its own.
    pub(super) fn count_reflection(&mut self, by: ActorId, per_turn: u8) {
        let made = &mut self.reflection.made;
        let count = match made.iter_mut().find(|(a, _)| *a == by) {
            Some((_, count)) => count,
            None => {
                made.push((by, 0));
                &mut made.last_mut().expect("just pushed").1
            }
        };
        if *count < per_turn {
            *count += 1;
            self.reflection.turning = Some(by);
        }
    }

    /// Actor `id`'s action is taken: its count of reflections starts again.
    pub(super) fn reflections_spent(&mut self, id: ActorId) {
        self.reflection.made.retain(|(a, _)| *a != id);
    }

    /// `caster`'s spell `shot`, flown along `path` from `here` (a touch: the cell touched),
    /// missed `reflector` by its Shield: [`Trigger::SpellBlocked`] fires for it, and if its
    /// ability turns the spell back, what to cast back. No draw.
    pub(in crate::world) fn spell_blocked<'s>(
        &mut self,
        (reflector, caster): (ActorId, ActorId),
        (path, here): (&[Pos], Pos),
        shot: Shot<'s>,
        events: &mut Vec<Event>,
    ) -> Option<Turned<'s>> {
        // A power that answers with a spell may have that one blocked in turn.
        let outer = self.reflection.turning.take();
        let fired = Situation {
            owner: reflector,
            moment: Moments::on(Trigger::SpellBlocked),
            other: caster,
            made: Made::handless(AttackKind::Spell, self.held_skills(reflector)),
            power: None,
            blow: Some(Blow::missed(Some(Category::Shield))),
        };
        self.trigger(fired, events);
        let turning = std::mem::replace(&mut self.reflection.turning, outer);
        turning.filter(|&r| r == reflector)?;
        let back = (path.iter().rev().skip(1).copied()).chain([here]).collect();
        Some(Turned {
            reflector,
            caster,
            path: back,
            shot,
        })
    }

    /// Casts `turned` back at its caster from the reflector's cell, said first ("Your shield
    /// turns the bolt back at the shaman."), its effect drawn along the way back; its own attack
    /// roll against the caster's Defence, as the caster cast it. The reflected flight never
    /// raises the trigger: it is never reflected again.
    pub(in crate::world) fn turn_back(
        &mut self,
        turned: &Turned<'_>,
        made: &mut Vec<Event>,
        answers: &mut Vec<Event>,
    ) {
        let Turned {
            reflector,
            caster,
            ref path,
            shot,
        } = *turned;
        let (Some(from), true) = (
            self.state.actors.get(&reflector).map(|a| a.pos),
            self.state.actors.contains_key(&caster),
        ) else {
            return;
        };
        if self.state.death.is_some() {
            return;
        }
        let bolt = self.content.spell_noun_phrase(shot.def);
        self.say_reflection(reflector, caster, bolt);
        let flies = shot.def.shape != Shape::Touch;
        // The way back flashes as the way there did (`world/magic/flash.rs`).
        self.flash(shot.def.damage_type, from, path);
        if flies && !shot.effect.is_empty() && !path.is_empty() {
            made.push(Event::Spell {
                effect: shot.effect.to_string(),
                origin: from,
                shape: SpellShape::Bolt { path: path.clone() },
                cells: path.clone(),
                cast: None,
            });
        }
        // Cast as the caster cast it, but practised by no one: no marks, and no weapon ability of
        // its skills.
        let shot = Shot {
            skills: AttackSkills::default(),
            ..shot
        };
        self.spell_attack(reflector, caster, (from, flies), shot, made, answers);
    }

    /// Says a spell turned back, as the player sees it: "Your shield turns the bolt back at the
    /// shaman.", "The champion's shield turns your bolt back at you."
    fn say_reflection(&mut self, reflector: ActorId, caster: ActorId, bolt: Phrase) {
        let player = self.state.player;
        let content = self.content.clone();
        let seen = |w: &World, id: ActorId| {
            (w.state.actors.get(&id))
                .filter(|a| w.perception.sees_actors_at(a.pos))
                .map(|a| creature(content.creature(a.creature)))
        };
        // Turned back at its caster: by name if the player sees them.
        let at = |w: &World, who: Phrase, bolt: Phrase| {
            let line = match seen(w, caster) {
                Some(them) => Msg::new(msg::combat::REFLECTED).role("target", them),
                None => Msg::new(msg::combat::REFLECTED_AT_CASTER),
            };
            line.role("who", who).role("weapon", bolt)
        };
        let line = if reflector == player {
            at(self, self.you(), bolt)
        } else {
            let yours = bolt.clone().owned_by(self.you());
            match (seen(self, reflector), caster == player) {
                (Some(whose), true) => Msg::new(msg::combat::REFLECTED)
                    .role("who", whose)
                    .role("weapon", yours)
                    .role("target", self.you()),
                (None, true) => Msg::new(msg::combat::REFLECTED_AT_YOU).role("weapon", yours),
                (Some(whose), false) => at(self, whose, bolt),
                (None, false) => return,
            }
        };
        self.say(line);
    }
}

#[cfg(test)]
#[path = "reflect_tests.rs"]
mod tests;
