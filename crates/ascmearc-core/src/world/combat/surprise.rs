//! Surprise (`docs/dev/surprise.md`): who is unaware of
//! whom, the initiative check, and the Surprised status, both ways round.
//!
//! - [`World::unaware`] is the one definition. A creature is unaware of an actor when it does
//!   not see it now ([`World::sees_now`]: its sight does not reach it, or it has not noticed it,
//!   `notice.rs`), whatever it hunts; asleep or disguised, whatever it sees.
//!   The player is unaware of a creature their last perception did not see and they have not
//!   seen within `memory_turns` turns ([`crate::world::Mind::noticed`], set by [`World::mark_noticed`] in
//!   the turn pipeline, and by [`World::startle`] for an attacker that caught them unawares: its
//!   first blow surprises, the next ones do not). It draws nothing.
//! - [`World::startle`] is the one place anyone is surprised: by an attack that finds its target
//!   unaware (`fight.rs::resolve`, `cast.rs::spell_attack`), or by a hidden trap springing under
//!   its victim (`trap.rs::step_onto_trap`). A sleeper or a disguised mimic is Surprised with no
//!   check; anyone else makes the initiative check (two gameplay draws) and suffers Surprised if
//!   it fails.
//! - Surprised (and unaware, for the surprising attack itself) is flat-footed
//!   ([`World::flat_footed`]), as is any status with `flat_footed` in data (Stunned, the
//!   ascetic's Stunning strike; read by the field, [`World::off_guard`], never the id); it
//!   makes no free blow out of its turn
//!   (`free_blow.rs::free_blows_of`, `weapon_ability.rs::approached`); its next action is priced
//!   by [`World::status_cost`].
//!
//! Without `data/surprise.toml` nobody is surprised: no check, no status, no strip, and the
//! player is never unaware (a creature's half still decides the ambush dice, `ambush.rs`).

use crate::action::{Caught, Event};
use crate::check;
use crate::combat::{Category, Target};
use crate::content::{Content, StatusId};
use crate::fov::radius2;
use crate::light::LightCache;
use crate::rng::draw;
use crate::sight::{self, LineOfSight};
use crate::skills::{Effect, Use};
use crate::stats::Stat;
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

    /// The Surprised status, if surprise is in the game.
    fn surprise_status(&self) -> Option<StatusId> {
        self.content.surprise().map(|r| r.status)
    }

    /// Whether actor `id` is Surprised now.
    pub(super) fn surprised(&self, id: ActorId) -> bool {
        let Some(status) = self.surprise_status() else {
            return false;
        };
        (self.state.actors.get(&id)).is_some_and(|a| a.effects.has(status))
    }

    /// Whether actor `id` suffers a flat-footed status now (`flat_footed` in data: Surprised,
    /// Stunned). The one read of the field: Defence ([`World::flat_footed`]), free blows
    /// (`free_blow.rs`, `weapon_ability.rs::approached`), and sneak dice (`ambush.rs::sneaks`).
    pub(in crate::world) fn off_guard(&self, id: ActorId) -> bool {
        (self.state.actors.get(&id)).is_some_and(|a| a.effects.flat_footed(&self.content))
    }

    /// `struck`, actor `target`'s Defence against an attack, flat-footed (nothing of its
    /// Dexterity or Dodge) when it is `unaware` of the attacker (but planted, `plant.rs`) or
    /// suffers a flat-footed status (Surprised, Stunned: [`World::off_guard`]).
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

    /// Actor `target` is caught unawares, by actor `by`'s attack or (`None`) a hidden trap
    /// springing under it: a sleeper or a disguised mimic is Surprised with no check; anyone
    /// else makes the initiative check (two gameplay draws: its Dexterity modifier, its checks'
    /// talent bonus, and Wary's against the rules' difficulty) and is Surprised if it fails.
    /// The player is told what came of it (after the fact, never the roll). A check made
    /// against an attacker beside it may be answered with Hair trigger's blow at once
    /// (`free_blow.rs`); returns whether `by` still stands to make its attack (true for a trap).
    pub(in crate::world) fn startle(
        &mut self,
        target: ActorId,
        by: Option<ActorId>,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(rules) = self.content.surprise() else {
            return true;
        };
        let (status, difficulty) = (rules.status, rules.difficulty);
        let Some(me) = self.state.actors.get(&target) else {
            return true;
        };
        if self.state.death.is_some() {
            return true;
        }
        let content = &self.content;
        let (pos, them) = (
            me.pos,
            super::fight::creature(content.creature(me.creature)),
        );
        let helpless =
            me.kind == ActorKind::Creature && (self.asleep(target) || self.disguised(target));
        let talents = me.talent_mods(content);
        let modifier = me.check_modifier(content, Stat::Dexterity)
            + talents.stealth.initiative_bonus
            + me.skill_effect(content, Effect::Initiative);
        let difficulty = difficulty + by.map_or(0, |by| self.craft(by));
        let made = !helpless
            && check::check(
                &mut draw!(
                    self,
                    "surprise/initiative/{}/{}",
                    me.key,
                    self.state.actors.key(target)
                ),
                modifier,
                difficulty,
            );
        if !made {
            self.afflict(target, status, 1, by, events);
            // Flat-footed, what unique boots gathered is lost (`gather.rs`).
            self.lose_gathering(target);
        }
        let player = self.state.player;
        // A check made, whatever came of it, marks the player's Initiative (training stream).
        if target == player && !helpless && self.trains(Use::Surprise) {
            self.train(Use::Surprise);
        }
        // Struck once, the player knows the attacker is there, seen or not: its next blows find
        // them aware until the memory lapses (`player_unaware`).
        if target == player
            && let Some(attacker) = by.and_then(|a| self.state.actors.get_mut(&a))
        {
            attacker.mind.noticed = Some(self.state.turn);
        }
        if target == player && made {
            self.train_stat(crate::content::StatUse::KeptWits);
            let text = crate::msg::combat::KEEP_WITS;
            // A trap's own line is said with the turn's reports: this one after it.
            match by {
                Some(_) => self.say(text),
                None => self.news.push(text.into()),
            }
        } else if by == Some(player) && made && self.perception.sees_actors_at(pos) {
            // Failed, it is told in the attack's own words ([`World::caught_by`]).
            self.say(crate::lang::Msg::new(crate::msg::combat::WHIRLS).role("who", them));
        }
        // Hair trigger: one blow per surprise, after the check's word.
        match by {
            Some(attacker) if made => self.hair_trigger(target, attacker, events),
            _ => true,
        }
    }

    /// Actor `attacker`'s attack that rolls to hit, finding `target` `unaware` of it or not:
    /// the initiative check if it was ([`World::startle`]), and how the attack found it, for
    /// its words when the attacker is the player ([`Caught`]): asleep; unaware and Surprised by
    /// it now (the check failed, or a disguised mimic); else already flat-footed (Surprised,
    /// Stunned). A check made is said by itself ("The kobold whirls to face you."), so is not
    /// told again. `None` when Hair trigger's blow cut the attacker down.
    pub(in crate::world) fn caught_by(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        unaware: bool,
        events: &mut Vec<Event>,
    ) -> Option<Option<Caught>> {
        let player = attacker == self.state.player;
        let asleep = player && self.asleep(target);
        if player {
            self.sleeper_struck = asleep.then_some(target);
        }
        let before = player && self.surprised(target);
        // A creature that had noticed the attacker and lost sight of it makes no initiative
        // check: the blow is unaware all the same (`notice.rs`, the design's §7.2). A sleeper
        // and a disguised mimic are Surprised as ever.
        let startles = unaware
            && (!self.has_noticed(target, attacker)
                || self.asleep(target)
                || self.disguised(target));
        if startles && !self.startle(target, Some(attacker), events) {
            return None;
        }
        if !player {
            return Some(None);
        }
        let caught = if asleep {
            Some(Caught::Asleep)
        } else if unaware && !before && self.surprised(target) {
            Some(Caught::Unaware)
        } else {
            (self.state.actors.get(&target))
                .and_then(|a| {
                    a.effects
                        .iter()
                        .find(|e| self.content.status(e.status).flat_footed)
                })
                .map(|e| Caught::OffGuard(e.status))
        };
        Some(caught)
    }

    /// Actor `id`'s craft at catching others unawares: what it adds to the difficulty of their
    /// initiative check, its Sneak attack skill's `surprise` and its talents' (the thief's
    /// Sneak attack).
    fn craft(&self, id: ActorId) -> i32 {
        (self.state.actors.get(&id)).map_or(0, |a| {
            a.skill_effect(&self.content, Effect::Surprise)
                + a.talent_mods(&self.content).stealth.surprise_difficulty
        })
    }

    /// The `cost` percent status `status` puts on actor `id`'s actions: its data's, but
    /// Surprised's extra eased by the actor's Initiative skill and talents (Cool head), and
    /// Staggered's by its Balance ([`Effect::SteadyEase`]), together at most all of it.
    pub(in crate::world) fn status_cost(&self, id: ActorId, status: StatusId) -> u32 {
        let cost = self.content.status(status).cost;
        if cost <= 100 {
            return cost;
        }
        let Some(actor) = self.state.actors.get(&id) else {
            return cost;
        };
        let ease = if self.surprise_status() == Some(status) {
            actor.talent_mods(&self.content).stealth.surprise_ease
                + actor.skill_effect(&self.content, Effect::SurpriseEase)
        } else if self.content.ids().staggered == Some(status) {
            actor.skill_effect(&self.content, Effect::SteadyEase)
        } else {
            return cost;
        };
        let ease = u32::try_from(ease.clamp(0, 100)).unwrap_or(0);
        100 + (cost - 100) * (100 - ease) / 100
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
