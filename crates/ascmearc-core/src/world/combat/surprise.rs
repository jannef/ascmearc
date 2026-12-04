//! Surprise (`docs/dev/surprise.md`): who is unaware of whom, and the target of an attack that
//! found it unaware made aware of the attacker (the thief design, #2562: no initiative check, no
//! status).
//!
//! - [`World::unaware`] is the one definition. A creature is unaware of an actor when it does
//!   not see it now ([`World::sees_now`]: its sight does not reach it, or it has not noticed it,
//!   `notice.rs`), whatever it hunts; asleep or disguised, whatever it sees.
//!   The player is unaware of a creature their last perception did not see and they have not
//!   seen within `memory_turns` turns ([`crate::world::Mind::noticed`], set by [`World::mark_noticed`] in
//!   the turn pipeline, and by [`World::caught_by`] for an attacker that caught them unawares: its
//!   first attack is a sneak attack, the next ones are not). It draws nothing.
//! - [`World::caught_by`] is the one place an attack that found its target unaware makes it
//!   aware of the attacker (`fight.rs::resolve`, `cast.rs::spell_attack`): a creature hunts the
//!   attacker from then on, the player knows it is there. A multi-attack asks unaware once, before
//!   its first blow (`ambush.rs`), so every blow of it finds the target as the first did. It draws
//!   nothing; how the attack found its target is told in the attack's words ([`Caught`]).
//! - An attack on a target unaware of the attacker is rolled flat-footed ([`World::flat_footed`]),
//!   as is one on an actor under any status with `flat_footed` in data (Stunned, the ascetic's
//!   Stunning strike; read by the field, [`World::off_guard`], never the id), which also makes no
//!   free blow out of its turn (`free_blow.rs::free_blows_of`, `weapon_ability.rs::approached`).
//!
//! Without `data/surprise.toml` the player is never unaware (a creature's half still decides
//! sneak attacks, `ambush.rs`).

use crate::action::{Caught, Event};
use crate::combat::{Category, Target};
use crate::content::Content;
use crate::fov::radius2;
use crate::light::LightCache;
use crate::sight::{self, LineOfSight};
use crate::skills::Use;
use crate::world::creatures::unseen::invisible_to;
use crate::world::{ActorId, ActorKind, World, WorldState};

/// What counts nothing toward a flat-footed target's Defence: the categories that react.
pub(in crate::world) const FLAT_FOOTED: [Category; 2] = [Category::Dexterity, Category::Dodge];

/// Creature `id`'s half of [`World::unaware`], of actor `other`: asleep or disguised, whatever
/// it sees; else it does not see `other` now ([`sees_now`]), whatever it hunts. False for anyone
/// not a creature. A function of state (and the light masks), so the perception snapshot asks it
/// too (Stalker's eye, `SeenActor::unaware`).
pub(crate) fn creature_unaware(
    state: &WorldState,
    content: &Content,
    lights: &mut LightCache,
    id: ActorId,
    other: ActorId,
) -> bool {
    let Some(me) = state.actors.get(&id) else {
        return false;
    };
    if me.kind != ActorKind::Creature || !state.actors.contains_key(&other) {
        return false;
    }
    // Asleep, it has seen no one (`den.rs`); nor has a disguised mimic (`mimic.rs`).
    let asleep =
        !me.effects.is_empty() && me.effects.iter().any(|e| content.status(e.status).sleeps);
    if asleep || me.effects.hides(content) {
        return true;
    }
    !sees_now(state, content, lights, id, other)
}

/// Whether creature `id` sees actor `other` now ([`World::sees_now`]): its sight reaches it and
/// it knows it is there (`notice.rs::knows`: noticed, or not hostile).
fn sees_now(
    state: &WorldState,
    content: &Content,
    lights: &mut LightCache,
    id: ActorId,
    other: ActorId,
) -> bool {
    let (Some(me), Some(them)) = (state.actors.get(&id), state.actors.get(&other)) else {
        return false;
    };
    super::notice::knows(state, content, me, them)
        && sight_reaches(state, content, lights, id, other)
}

/// Whether creature `id`'s eyes see actor `other`'s cell now, by the rules of sight alone
/// ([`World::sight_reaches`]).
fn sight_reaches(
    state: &WorldState,
    content: &Content,
    lights: &mut LightCache,
    id: ActorId,
    other: ActorId,
) -> bool {
    let (Some(me), Some(them)) = (state.actors.get(&id), state.actors.get(&other)) else {
        return false;
    };
    // An invisible one its eyes miss (`unseen.rs`).
    if me.kind != ActorKind::Creature || invisible_to(content, me, them) {
        return false;
    }
    let at = them.pos;
    let def = content.creature(me.creature);
    let radius = sight::sight_radius(state, content, def.sight);
    let d2 = me.pos.dist2(at);
    if d2 > radius2(radius) {
        return false;
    }
    let level = state.current();
    let reach = LineOfSight::radius_for(d2).min(radius);
    let stops = level.sight_stops(content, me.pos, state.time);
    let los = LineOfSight::compute(me.pos, reach, stops);
    let eye = me.eyes(content, &content.vision_profiles()[def.vision]);
    sight::sees(state, content, lights, &los, &eye, at)
}

impl World {
    /// Whether actor `id` has not seen actor `other` (module docs): a creature by its own eyes
    /// and mind, the player by what they perceived and remember.
    pub(crate) fn unaware(&mut self, id: ActorId, other: ActorId) -> bool {
        if !self.state.actors.contains_key(&id) || !self.state.actors.contains_key(&other) {
            return false;
        }
        if id == self.state.player {
            return self.player_unaware(other);
        }
        let World {
            state,
            content,
            lights,
            ..
        } = self;
        creature_unaware(state, content, lights, id, other)
    }

    /// Whether the player has not seen creature `other`: their last perception did not see it,
    /// and they have not seen it within `memory_turns` turns. Never without the surprise rules.
    fn player_unaware(&self, other: ActorId) -> bool {
        let Some(rules) = self.content.surprise() else {
            return false;
        };
        let Some(them) = self.state.actors.get(&other) else {
            return false;
        };
        if them.kind != ActorKind::Creature
            || self.perception().actors().iter().any(|a| a.id == other)
        {
            return false;
        }
        (them.mind.noticed)
            .is_none_or(|turn| self.state.turn.saturating_sub(turn) > rules.memory_turns)
    }

    /// Whether creature `id` sees actor `other` now: its eyes see `other`'s cell by creature
    /// sight ([`crate::sight`]: within its sight radius, in its line of sight, light enough for
    /// its eyes) and it has noticed `other` or `other` is not hostile to it (`notice.rs`). Every
    /// rule that asks whether a creature sees someone asks this (the Transfixing stare, a war
    /// cry, ...). Never for the player.
    pub(in crate::world) fn sees_now(&mut self, id: ActorId, other: ActorId) -> bool {
        let World {
            state,
            content,
            lights,
            ..
        } = self;
        sees_now(state, content, lights, id, other)
    }

    /// Whether creature `id`'s eyes see actor `other`'s cell now by creature sight alone,
    /// noticed or not: what an attack in its view needs to be noticed (`notice.rs`).
    pub(in crate::world) fn sight_reaches(&mut self, id: ActorId, other: ActorId) -> bool {
        let World {
            state,
            content,
            lights,
            ..
        } = self;
        sight_reaches(state, content, lights, id, other)
    }

    /// The player has just perceived the world: every creature they see now is one they have
    /// noticed this turn. Called from `perceive` in the turn pipeline only, never when the
    /// snapshot is recomputed from a saved state.
    pub(in crate::world) fn mark_noticed(&mut self) {
        if self.content.surprise().is_none() {
            return;
        }
        let turn = self.state.turn;
        let player = self.state.player;
        let in_view = self.creatures_in_view();
        // Sighting a creature that has not noticed the player trains Spot, once per sighting.
        if self.trains(Use::Sight) {
            let mut first = false;
            for &id in &in_view {
                first |= self.player_unaware_before(id) && self.unaware(id, player);
            }
            if first {
                self.train(Use::Sight);
            }
        }
        for id in in_view {
            if let Some(actor) = self.state.actors.get_mut(&id) {
                actor.mind.noticed = Some(turn);
            }
        }
    }

    /// Whether the player had not noticed creature `other` before this turn's perception: not
    /// within `memory_turns` turns (what `noticed` keeps of [`World::player_unaware`]).
    fn player_unaware_before(&self, other: ActorId) -> bool {
        let Some(rules) = self.content.surprise() else {
            return false;
        };
        (self.state.actors.get(&other)).is_some_and(|them| {
            (them.mind.noticed)
                .is_none_or(|turn| self.state.turn.saturating_sub(turn) > rules.memory_turns)
        })
    }

    /// Whether actor `id` suffers a flat-footed status now (`flat_footed` in data: Stunned). The one read of the field: Defence ([`World::flat_footed`]), free blows
    /// (`free_blow.rs`, `weapon_ability.rs::approached`), and sneak attacks (`ambush.rs::sneaks`).
    pub(in crate::world) fn off_guard(&self, id: ActorId) -> bool {
        (self.state.actors.get(&id)).is_some_and(|a| a.effects.flat_footed(&self.content))
    }

    /// `struck`, actor `target`'s Defence against an attack, flat-footed (nothing of its
    /// Dexterity or Dodge) when it is `unaware` of the attacker (but planted, `plant.rs`) or
    /// suffers a flat-footed status (Stunned: [`World::off_guard`]).
    pub(in crate::world) fn flat_footed(
        &self,
        target: ActorId,
        unaware: bool,
        struck: Target,
    ) -> Target {
        // A planted shield is a wall all round (`plant.rs`): never caught unawares.
        let unaware = unaware && !self.stands_fast(target);
        let caught = (unaware && self.content.surprise().is_some()) || self.off_guard(target);
        if caught {
            struck.without(FLAT_FOOTED)
        } else {
            struck
        }
    }

    /// Actor `attacker`'s attack that rolls to hit, finding `target` `unaware` of it or not:
    /// if it was, `target` is aware of `attacker` from now on ([`World::aware_of`]); and how the
    /// attack found it, for its words when the attacker is the player ([`Caught`]): asleep;
    /// unaware; else flat-footed by a status (Stunned). Draws nothing.
    pub(in crate::world) fn caught_by(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        unaware: bool,
    ) -> Option<Caught> {
        let player = attacker == self.state.player;
        let asleep = player && self.asleep(target);
        if player {
            self.sleeper_struck = asleep.then_some(target);
        }
        if unaware {
            self.aware_of(target, attacker);
        }
        if !player {
            return None;
        }
        if asleep {
            Some(Caught::Asleep)
        } else if unaware {
            Some(Caught::Unaware)
        } else {
            (self.state.actors.get(&target))
                .and_then(|a| {
                    a.effects
                        .iter()
                        .find(|e| self.content.status(e.status).flat_footed)
                })
                .map(|e| Caught::OffGuard(e.status))
        }
    }

    /// Actor `target`, struck by actor `by`'s attack while unaware of it, is aware of it now
    /// (being struck reveals the attacker): the player has noticed `by` this turn, so its next
    /// attacks find them aware until the memory lapses ([`World::player_unaware`]); a creature
    /// hunts `by` from where it stands ([`crate::world::Mind::last_seen`]), leaving its routine
    /// as it does when it sees a hostile (`ai.rs`); it notices `by` by the attack itself
    /// (`notice.rs::attack_noticed`). Asleep or disguised, the blow itself wakes or reveals it
    /// (`den.rs`, `mimic.rs`).
    fn aware_of(&mut self, target: ActorId, by: ActorId) {
        let turn = self.state.turn;
        let Some(at) = self.state.actors.get(&by).map(|a| a.pos) else {
            return;
        };
        if target == self.state.player {
            if let Some(attacker) = self.state.actors.get_mut(&by) {
                attacker.mind.noticed = Some(turn);
            }
            return;
        }
        if let Some(me) = self.state.actors.get_mut(&target)
            && me.kind == ActorKind::Creature
        {
            let pos = me.pos;
            me.mind.last_seen = Some(at);
            me.mind.post.get_or_insert(pos);
        }
    }
}

/// Marks the attack of `by` on `target` among `made` (a spell's events, the first of them its
/// own) with how it found its target, `caught`.
pub(in crate::world) fn mark_caught(
    made: &mut [Event],
    (by, at): (ActorId, ActorId),
    caught: Option<Caught>,
) {
    let attack = made.iter_mut().find_map(|e| match e {
        Event::Attacked {
            attacker,
            target,
            caught,
            ..
        } if *attacker == by && *target == at => Some(caught),
        _ => None,
    });
    if let Some(mark) = attack {
        *mark = caught;
    }
}

/// What an attack that found a creature `caught` calls it, before its name: "sleeping",
/// "unsuspecting", "stunned" (by its status's `seen` word); nothing when the attack found it
/// aware ([`super::fight::End::caught`]).
pub(in crate::world) fn caught_word(
    content: &Content,
    caught: Option<Caught>,
) -> Option<crate::lang::Word> {
    match caught {
        None => None,
        Some(Caught::Asleep) => Some(crate::lang::Word::id("word:sleeping")),
        Some(Caught::Unaware) => Some(crate::lang::Word::id("word:unsuspecting")),
        Some(Caught::OffGuard(status)) => content.seen_word(status),
    }
}
