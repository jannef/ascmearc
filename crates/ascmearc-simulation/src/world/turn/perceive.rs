//! Perception, the turn's last phase: recomputing what the player perceives, what of
//! the turn's events they saw (and the messages for them), the news they heard, and the weather
//! they see change. `world/mod.rs` has only the call from the turn pipeline.

use crate::ability::Ability;
use crate::action::{AttackKind, Breach, DiseaseNews, Event, MissileEnd, Stumble};
use crate::content::{ClassActive, CreatureId, TrapEffect, data_line};
use crate::geom::Pos;
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::noise;
use crate::perception::{Perception, VIEW_RADIUS};
use crate::sight::LineOfSight;
use crate::skills::Use;
use crate::weather::{self, Weather};
use crate::world::turn::phrase::something;
use crate::world::turn::scratch::Long;
use crate::world::{
    ActorId, ActorKind, World, combat::fight, combat::hurl, enter_room, magic::spell,
};

impl World {
    /// The weather now, which the player would see, and whether it snows: in a place under the
    /// open sky ([`crate::world::WorldState::here`]).
    pub(super) fn weather_now(&self) -> Option<(Weather, bool)> {
        let (state, here) = (&self.state, self.state.here());
        here.kind.is_sky_exposed().then(|| {
            let over = state.weather_over(&self.content, &here.id);
            let (seed, now, climate) = (state.seed, state.time, state.climate(&self.content));
            (
                weather::weather_at(seed, now, climate, over.as_ref()),
                weather::snows(seed, now, climate, over.as_ref()),
            )
        })
    }

    /// The weather the player saw at the last perception, and whether it snowed.
    fn weather_seen(&self) -> Option<(Weather, bool)> {
        (self.perception.weather()).map(|w| (w, self.perception.snows()))
    }

    /// Whether the weather the player would see differs from what they saw at the last
    /// perception (so a rest perceives the change and says so).
    pub(super) fn weather_turned(&self) -> bool {
        self.weather_now() != self.weather_seen()
    }

    /// Creatures (not the player) the player sees.
    pub(in crate::world) fn creatures_in_view(&self) -> Vec<ActorId> {
        self.perception()
            .actors()
            .iter()
            .filter(|a| a.kind == ActorKind::Creature && self.state.actors.contains_key(&a.id))
            .map(|a| a.id)
            .collect()
    }

    /// Creatures the player sees whose coming close stops a rest ([`World::disturbs_rest`]),
    /// wherever they are in view.
    pub(super) fn hostiles_in_view(&self) -> Vec<ActorId> {
        let mut seen = self.creatures_in_view();
        seen.retain(|id| self.disturbs_rest(&self.state.actors[id]));
        seen
    }

    /// Those of [`World::hostiles_in_view`] within [`World::stop_within`] of the player: whose
    /// coming there stops a rest.
    pub(super) fn watched_in_view(&self) -> Vec<ActorId> {
        let here = self.player_pos();
        let mut seen = self.hostiles_in_view();
        seen.retain(|id| self.state.actors[id].pos.chebyshev(here) <= self.stop_within());
        seen
    }

    /// Brings the level the player is on up to the clock, before it is looked at: the ice of the
    /// moment (after a skip or on arrival, under the weather it had), a dev weather past its
    /// time, fires burnt out, and food rotted away.
    fn catch_up(&mut self) {
        self.update_ice();
        let now = self.state.time;
        let set = &mut self.state.weather_override;
        if let Some(over) = set.take_if(|o| o.until <= now) {
            self.state.past_weather = Some(over);
        }
        self.burn_out();
        self.rot_away();
    }

    /// Phase 4: brings the level up to the clock ([`World::catch_up`]), then recomputes
    /// perception with the player's look (which rolls whom and what they notice), updates memory,
    /// tells the player about a special room they are in for the first time and the feature of
    /// the ground they arrived on, says what news they heard (which trains their hearing) and how
    /// the weather changed, reports the attacks they perceived, and drops events they did not see.
    pub(in crate::world) fn perceive(&mut self, events: &mut Vec<Event>) {
        self.catch_up();
        let now = self.state.time;
        let before = self.weather_seen();
        let then = std::mem::replace(&mut self.perceived_at, now);
        let dazzled = self.perception.dazzled();
        let averted = self.perception.averted();
        let draught = self.perception.draught();
        // One unseen that has fallen since is in no snapshot any more: it stays unseen.
        let fallen = (self.action.fallen.iter()).map(|a| a.id);
        (self.struck_unnoticed).extend(fallen.filter(|&id| self.perception.conceals(id)));
        self.keep_seasons(Some(then));
        self.look_round();
        // No foe in view: the fight is over for the player.
        if !self.state.player().mind.is_empty() && self.hostiles_in_view().is_empty() {
            self.player_mut().forget_fight();
        }
        // An unseen shadow come near (`unseen.rs`).
        if !draught && self.perception.draught() {
            self.say(msg::creatures::COLD_DRAUGHT);
        }
        self.glare_news(dazzled);
        self.avert_news(averted);
        self.learn_traps(events);
        self.chest_wise_look();
        self.perception.remember_in(&mut self.state, &self.content);
        self.find_mouths();
        self.glimpse_rooms();
        if let Some(text) = enter_room(&mut self.state, &self.content) {
            self.say(text);
        }
        self.announce_feature();
        self.hear();
        self.say_mutters();
        if let (Some(from), Some(to)) = (before, self.weather_seen())
            && let Some((line, stops_rest)) = weather_line(from, to)
        {
            self.tell(line, stops_rest);
        }
        self.birthday_news(then);
        events.extend(self.action.death.take());
        let (reports, strikers) = self.perceive_events(events);
        self.struck_unnoticed.clear();
        for (text, stops_rest) in reports {
            self.tell(text, stops_rest);
        }
        // What kills earned the player meanwhile (a creature their wound bled to death), and a
        // weapon skill a blocked blow raised (`fight.rs`).
        self.say_news();
        // A dread thing seen for the first time (`first_sight.rs`).
        self.first_sight();
        self.party_shouts();
        let me = self.state.player;
        if (events.iter()).any(|e| matches!(e, Event::Died { actor, .. } if *actor == me)) {
            // What killed the player is known only if they saw its kind strike them.
            if let Some(death) = &mut self.state.death {
                death.by = death.by.filter(|by| strikers.contains(by));
            }
            let you = fight::End::You(self.you());
            self.say(fight::death_message(&you, msg::combat::VERB_DIES));
        }
    }

    /// Says `text` if it stops a rest, else notes it.
    fn tell(&mut self, text: impl Into<Msg>, stops_rest: bool) {
        if stops_rest {
            self.say(text);
        } else {
            self.note(text);
        }
    }

    /// The snapshot of the moment, as [`Perception::compute`] makes it with the snow cover.
    pub(in crate::world) fn computed_perception(&mut self) -> Perception {
        let cover = self.ice_curves.cover().unwrap_or(crate::snow::Cover::NONE);
        let leaves = self.seen_leaves();
        Perception::compute(&self.state, &self.content, &mut self.lights, &cover, leaves)
    }

    /// Computes the snapshot with the player's look (`notice.rs`, [`World::player_looks`]): the
    /// look is at whom the snapshot's eyes reach, and the snapshot leaves out whom the player has
    /// not noticed, so when the look changed whom they have noticed, what depends on the actors
    /// is made again ([`Perception::see_actors_again`]); the cells, light, and the rest stand.
    /// The lapsed go from the set first, so the snapshot never shows one forgotten this turn.
    pub(in crate::world) fn look_round(&mut self) {
        let player = self.state.player;
        crate::world::combat::notice::forget(&mut self.state, &self.content, player);
        let cover = self.ice_curves.cover().unwrap_or(crate::snow::Cover::NONE);
        let leaves = self.seen_leaves();
        let (perception, found) =
            Perception::look(&self.state, &self.content, &mut self.lights, &cover, leaves);
        *self.perception = perception;
        if self.player_looks() {
            (self.perception).see_actors_again(
                &self.state,
                &self.content,
                &mut self.lights,
                &found,
            );
        }
    }

    /// The perception made again from the state as it stands, nothing else perceived: for a
    /// test that put the player somewhere by hand (`test_support::on_chunked_world`).
    #[cfg(test)]
    pub(crate) fn look_again(&mut self) {
        *self.perception = self.computed_perception();
    }

    /// A long action's `end`, done after its last turn was perceived (a prayer answered and its
    /// altar spent, a fungus picked bare, a meal eaten off the floor, an outcome's blast): then perceived, so the snapshot
    /// shows what it changed at once, not a turn later. Only the end's own events are
    /// perceived and added to `events`: the last turn's were perceived and said with it.
    pub(in crate::world) fn end_seen(
        &mut self,
        events: &mut Vec<Event>,
        end: impl FnOnce(&mut Self, &mut Vec<Event>),
    ) {
        let mut ended = Vec::new();
        end(self, &mut ended);
        self.perceive(&mut ended);
        events.append(&mut ended);
    }

    /// Keeps the events the player perceived (dropping the rest) and returns the messages for
    /// the attacks, traps, deaths, status effects, diseases, and walls giving way among them,
    /// each with whether it stops a rest. A creature's attack is said if the player saw the
    /// attacker or the target, or is the target, and kept for presentation if they saw both (the
    /// player's own attacks were said, and only seen ones recorded, when made); a death,
    /// whatever its cause, is said and kept if the player sees where it happened ("The giant rat
    /// bleeds to death."), and only kept if it was said with the blow
    /// ([`ActionState::told`](crate::world::turn::scratch::ActionState::told)). The player's own
    /// is said by [`World::perceive`], last. Returns, too, the types of those the player saw
    /// strike them.
    /// An attack on the player stops a rest; others' attacks and deaths only within
    /// [`World::stop_within`] of them. The player's own status effects are said as
    /// they begin (stopping a rest) and end (not stopping one); their diseases as they show and
    /// worsen (stopping a rest) and leave (not stopping one). A trap going off is said and kept if
    /// the player set it off, saw its cell, or saw any of its blast; what it did to someone if they
    /// are the player or the player saw them (each stopping a rest). A wall that gave way is kept
    /// if the player sees its cell, and one blasted open is said ("The wall collapses!"; digging
    /// says its own).
    pub(in crate::world) fn perceive_events(
        &self,
        events: &mut Vec<Event>,
    ) -> (Vec<(Msg, bool)>, Vec<CreatureId>) {
        use fight::{End, Guard, Words, attack_message, death_message};
        let player = self.state.player;
        let content = self.content.clone();
        let mut reports: Vec<(Msg, bool)> = Vec::new();
        // The types of those the player saw strike them.
        let mut strikers: Vec<CreatureId> = Vec::new();
        let mut collapsed = 0;
        let perception = &self.perception;
        // Others' fights and deaths stop a rest only within close reach of the player (`rest.rs`):
        // farther off they are told and the rest goes on.
        let here = self.player_pos();
        let close = |p: Pos| p.chebyshev(here) <= self.stop_within();
        let end = |id: ActorId, seen: bool| self.end_of(id, seen);
        // A missile is seen where it flies over cells the player sees: its path is cut to the
        // stretch from the first of them to the last, and where it was loosed is known only if
        // the player saw it leave. A burning one is light itself: it is seen wherever it flies
        // in the player's line of sight, in the dark too.
        let mut los: Option<LineOfSight> = None;
        let line_of_sight = |los: &mut Option<LineOfSight>| {
            if los.is_none() {
                let level = self.state.current();
                let viewer = self.state.player().pos;
                let stops = level.sight_stops(&content, viewer, self.state.time);
                // No flash reaches the blind but beside them.
                let blind = self.state.player().is_blind();
                let radius = if blind { 1 } else { VIEW_RADIUS };
                *los = Some(LineOfSight::compute(viewer, radius, stops));
            }
        };
        for event in events.iter_mut() {
            // A spell effect is light itself too (`spell.rs`).
            if let Event::Spell { origin, cast, .. } = event {
                // Who cast it is known only to one who sees them cast it.
                let unnoticed = &self.struck_unnoticed;
                let seen = |c: &crate::action::SpellCast| {
                    c.by == player
                        || (perception.shows(c.by)
                            && perception.sees_actors_at(*origin)
                            && !unnoticed.contains(&c.by))
                };
                if cast.as_ref().is_some_and(|c| !seen(c)) {
                    *cast = None;
                }
                line_of_sight(&mut los);
                let los = los.as_ref().expect("computed");
                spell::perceive_spell(event, |p| perception.is_visible(p) || los.contains(p));
                continue;
            }
            if let Event::Missile {
                object,
                from,
                path,
                end,
            } = event
            {
                let burning = content.object(*object).burning.is_some();
                if burning {
                    line_of_sight(&mut los);
                }
                let in_sight = |p: Pos| burning && los.as_ref().is_some_and(|l| l.contains(p));
                let seen = |p: &Pos| perception.is_visible(*p) || in_sight(*p);
                let (Some(first), Some(last)) =
                    (path.iter().position(seen), path.iter().rposition(seen))
                else {
                    path.clear();
                    continue;
                };
                if last + 1 < path.len() {
                    *end = MissileEnd::Unseen;
                }
                path.truncate(last + 1);
                path.drain(..first);
                if first > 0 || from.is_some_and(|f| !perception.sees_actors_at(f)) {
                    *from = None;
                }
            }
        }
        // Whether the player perceived each trap that went off, in order: they set it off, see
        // its cell, or see any of its blast (a spell before the next trap).
        let mut sprung_seen = Vec::new();
        for (i, event) in events.iter().enumerate() {
            if let Event::TrapSprung { at, victim, .. } = *event {
                let blast = (events[i + 1..].iter())
                    .take_while(|e| !matches!(e, Event::TrapSprung { .. }))
                    .any(|e| matches!(e, Event::Spell { cells, .. } if !cells.is_empty()));
                sprung_seen.push(victim == player || perception.sees_actors_at(at) || blast);
            }
        }
        let mut sprung_seen = sprung_seen.into_iter();
        events.retain(|e| match *e {
            // One unseen (`unseen.rs`) moves unseen wherever it went from.
            Event::ActorMoved { actor, from, to } => {
                actor == player
                    || (!perception.conceals(actor)
                        && (perception.sees_actors_at(from) || perception.sees_actors_at(to)))
            }
            Event::DoorOpened { pos }
            | Event::DoorClosed { pos }
            | Event::DoorKicked { pos }
            | Event::DoorBroken { pos, .. }
            | Event::ChestBroken { pos } => perception.is_visible(pos),
            Event::WallBroken { pos, cause } => {
                let seen = perception.is_visible(pos);
                if seen && cause == Breach::Blast && !self.is_broken_case(pos) {
                    collapsed += 1;
                }
                seen
            }
            Event::LevelChanged { .. }
            | Event::Talked(_)
            | Event::Barter { .. }
            | Event::Identified { .. }
            | Event::AsksItem { .. }
            | Event::VoiceThrown { .. }
            | Event::Ordered { .. } => true,
            Event::ActionEnds => true,
            // An ally departed where the player sees.
            Event::Departed { at, .. } => perception.sees_actors_at(at),
            Event::Missile { ref path, .. } => !path.is_empty(),
            Event::Spell { ref cells, .. } => !cells.is_empty(),
            Event::Attacked {
                attacker,
                target,
                kind,
                from,
                to,
                strike,
                with,
                damage,
                natural,
                ..
            } => {
                let sees_attacker = self.sees_doer(attacker, from);
                let sees_target = self.sees_doer(target, to);
                let creature = (self.actor_or_fallen(attacker)).map(|a| a.creature);
                if target == player {
                    strikers.extend(creature.filter(|_| sees_attacker));
                }
                if attacker == player {
                    return true;
                }
                // A spell's blow with a roll (one turned back, `reflect.rs`) was said as cast.
                let said = kind == AttackKind::Spell && strike.is_some();
                let stops = target == player || close(from) || close(to);
                if let Some(me) = self.actor_or_fallen(attacker).filter(|_| !said) {
                    let guard = Guard::of(self.actor_or_fallen(target), &content);
                    let (a, t) = (end(attacker, sees_attacker), end(target, sees_target));
                    // A creature's throw is said by what flies (`hurl.rs`).
                    if let Some(throw) = hurl::thrown_by(&content, me, kind, with) {
                        let by = (me.creature, throw);
                        let said =
                            hurl::throw_messages(&content, by, (&a, &t), strike, damage, &guard);
                        reports.extend(said.into_iter().map(|text| (text, stops)));
                    } else {
                        // A natural attack after the first is said by its own words (`claws`).
                        let def = content.creature(me.creature);
                        let n = natural.map(usize::from);
                        let words = match n.filter(|&n| def.natural_attacks().nth(n).is_some()) {
                            Some(n) => Words::natural(def, n, &content),
                            None => Words::of(me, kind, with, damage, &content),
                        };
                        let said = attack_message(&a, &t, &words, kind, strike, &guard);
                        reports.extend(said.map(|text| (text, stops)));
                    }
                }
                sees_attacker && sees_target
            }
            Event::Used { by, at, ability } => {
                let who = (self.actor_or_fallen(by)).and_then(|a| self.seen_phrase_at(a, at));
                let seen = who.is_some();
                reports.extend(who.map(|who| {
                    let line = match ability {
                        Ability::Class(ClassActive::Charge) => msg::creatures::CHARGES.into(),
                        Ability::Class(ClassActive::Rage) => msg::creatures::FLIES_INTO_RAGE.into(),
                        Ability::Class(ClassActive::WarCry) => msg::creatures::ROARS_FURY.into(),
                        Ability::Intimidate => msg::creatures::UTTERS_THREAT.into(),
                        Ability::Vigour => msg::creatures::GETS_SECOND_WIND.into(),
                        Ability::Weapon(_, id) => Msg::new(msg::creatures::USES_TECHNIQUE)
                            .role("ability", content.weapon_ability_phrase(id)),
                        _ => Msg::new(msg::creatures::USES_TECHNIQUE)
                            .role("ability", content.ability_phrase(ability)),
                    };
                    (line.role("who", who), close(at))
                }));
                seen
            }
            Event::Driven { actor, from: at } | Event::Slammed { actor, at } => {
                let seen = self.sees_doer(actor, at);
                if seen {
                    let who = end(actor, true);
                    let line = match e {
                        Event::Driven { .. } => fight::driven_message(&who),
                        _ => fight::slammed_message(&who),
                    };
                    reports.push((line, close(at)));
                }
                seen
            }
            Event::Told { ref line, at } => {
                reports.push((line.clone(), close(at)));
                true
            }
            Event::Warded { status } => {
                let ward = self.state.player().ward(&content, status);
                reports.extend(ward.map(|key| (data_line::said(key), true)));
                true
            }
            Event::Stumbled { actor, at, over } => {
                let who = (self.actor_or_fallen(actor)).and_then(|a| self.seen_phrase_at(a, at));
                let bumped = over == Stumble::Into(player);
                let seen = who.is_some() || bumped;
                if seen {
                    let line = match over {
                        Stumble::Into(_) if bumped => Msg::new(msg::creatures::BUMPS_INTO_YOU),
                        Stumble::Into(_) => Msg::new(msg::creatures::BUMPS_INTO_SOMETHING),
                        Stumble::Web => match content.seen_phrase(content.webs().status) {
                            Some(seen) => Msg::new(msg::levels::WEB_CAUGHT).role("seen", seen),
                            None => Msg::new(msg::levels::WEB_CAUGHT_PLAIN),
                        },
                        Stumble::Slick => Msg::new(msg::magic::SLIPS),
                    };
                    let line = line.role("who", who.unwrap_or_else(something));
                    reports.push((line, bumped || close(at)));
                }
                seen
            }
            Event::FellThroughIce { actor, at } => {
                // The player's own fall was said as it happened.
                if actor == player {
                    return true;
                }
                let seen = self.sees_doer(actor, at);
                if let Some(me) = self.actor_or_fallen(actor).filter(|_| seen) {
                    let who = fight::creature(content.creature(me.creature));
                    reports.push((
                        Msg::new(msg::turn::FALLS_THROUGH_ICE).role("who", who),
                        true,
                    ));
                }
                seen
            }
            // Out of a tower's window: named as the player knows its kind (`shoot.rs`).
            Event::FellBelow { object, at } => {
                let seen = perception.is_visible(at);
                if seen {
                    let what = self.lore().title_phrase(&crate::object::Stack::one(object));
                    reports.push((Msg::new(msg::turn::FALLS_BELOW).role("what", what), false));
                }
                seen
            }
            Event::Status {
                actor,
                status,
                began,
            } => {
                let def = content.status(status);
                let key = match began {
                    true => def.start.as_ref().map(|_| data_line::status_start(def)),
                    false => def.end.as_ref().map(|_| data_line::status_end(def)),
                };
                if let Some(key) = key.filter(|_| actor == player) {
                    reports.push((data_line::said(key), began));
                }
                actor == player
            }
            Event::ResourceEnded { actor, resource } => {
                let def = content.resource(resource);
                let key = def
                    .ended
                    .as_ref()
                    .map(|_| data_line::resource_ended(&def.id));
                if let Some(key) = key.filter(|_| actor == player) {
                    reports.push((data_line::said(key), false));
                }
                actor == player
            }
            Event::Disease {
                actor,
                disease,
                news,
            } => {
                let def = content.disease(disease);
                let (key, stops) = match news {
                    DiseaseNews::Onset => (Some(data_line::disease_onset(&def.id)), true),
                    DiseaseNews::Worse(n) => (data_line::disease_symptom(def, n), true),
                    DiseaseNews::Recovered => (Some(data_line::disease_recovered(&def.id)), false),
                };
                if let Some(key) = key.filter(|_| actor == player) {
                    reports.push((data_line::said(key), stops));
                }
                actor == player
            }
            Event::Drained { actor, stat } => {
                if actor == player {
                    reports.push((crate::world::health::drain::drained_message(stat), true));
                }
                actor == player
            }
            Event::Died { actor, at, of } => {
                if actor == player || self.action.told.contains(&actor) {
                    return true;
                }
                let seen = perception.sees_actors_at(at);
                if let (true, Some(dead)) = (seen, self.actor_or_fallen(actor)) {
                    let def = content.creature(dead.creature);
                    // One unseen till it fell: the death shows, not whose it is.
                    let known = self.sees_doer(actor, at);
                    let said = match of.map(|status| content.status(status)) {
                        None => death_message(&end(actor, known), def.dies_arg()),
                        Some(status) => {
                            let dies = match status.dies {
                                Some(_) => crate::lang::Arg::said(
                                    crate::content::data_word::status_dies(&status.id),
                                ),
                                None => crate::lang::Arg::from(crate::msg::combat::VERB_DIES),
                            };
                            Msg::new(msg::turn::DIES_OF_STATUS)
                                .role(
                                    "who",
                                    if known {
                                        fight::creature(def)
                                    } else {
                                        something()
                                    },
                                )
                                .role("dies", dies)
                        }
                    };
                    reports.push((said, close(at)));
                }
                seen
            }
            Event::TrapSprung { trap, at, victim } => {
                let seen = sprung_seen.next().unwrap_or(false);
                if seen {
                    let def = content.trap(trap);
                    let message = def
                        .message
                        .as_ref()
                        .map(|_| data_line::trap_message(&def.id));
                    reports.extend(message.map(|key| (data_line::said(key), true)));
                    let creature = (self.actor_or_fallen(victim))
                        .map(|a| fight::creature(content.creature(a.creature)));
                    let creature = creature.filter(|_| self.sees_doer(victim, at));
                    let said = match (&def.effect, victim == player, creature) {
                        (TrapEffect::Pit { .. }, true, _) => {
                            Some(Msg::new(msg::turn::FALL_INTO_PIT).role("who", self.you()))
                        }
                        (TrapEffect::Pit { .. }, false, Some(who)) => {
                            Some(Msg::new(msg::turn::FALL_INTO_PIT).role("who", who))
                        }
                        _ => None,
                    };
                    reports.extend(said.map(|said| (said, true)));
                }
                seen
            }
            Event::TrapStruck {
                trap,
                target,
                to,
                strike,
            } => {
                let seen = self.sees_doer(target, to);
                let def = content.trap(trap);
                // A fall is said with the trap ("You fall into a pit.").
                if seen && !matches!(def.effect, TrapEffect::Pit { .. }) {
                    let noun = content.trap_noun_phrase(trap);
                    let verbs = (
                        content.trap_verb(trap, false),
                        content.trap_verb(trap, true),
                    );
                    let words = Words::said(noun.clone(), verbs, &content);
                    let guard = Guard::of(self.actor_or_fallen(target), &content);
                    let said = attack_message(
                        &End::Trap(noun),
                        &end(target, true),
                        &words,
                        AttackKind::Melee,
                        Some(strike),
                        &guard,
                    );
                    reports.extend(said.map(|text| (text, true)));
                }
                seen
            }
        });
        // An action's end stands only after something kept of it.
        let mut told = false;
        events.retain(|e| match e {
            Event::ActionEnds => std::mem::take(&mut told),
            _ => {
                told = true;
                true
            }
        });
        match collapsed {
            0 => {}
            1 => reports.push((msg::turn::WALL_COLLAPSES.into(), true)),
            _ => reports.push((msg::turn::WALLS_COLLAPSE.into(), true)),
        }
        (reports, strikers)
    }

    /// A message for each sound the player perceives that is news ([`noise::news`]): a patrol
    /// heard turn after turn is said once, not every turn. Messages stop a rest, but a calm sound's
    /// ([`noise::SoundKind::calm`]: footsteps, a door) is a note that does not. A voice is said
    /// with its words, if any ([`World::say_mutters`]).
    pub(in crate::world) fn hear(&mut self) {
        let turn = self.state.turn;
        let news = noise::news(
            &mut self.state.recent_sounds,
            self.perception.sounds(),
            turn,
        );
        let viewer = self.player_pos();
        let mut said: Vec<Msg> = Vec::new();
        // Listening at a door, everything heard is told, news or not, and so is a silence.
        let listening = self.state.listening.is_some();
        let told = if listening {
            self.perception.sounds().to_vec()
        } else {
            news.clone()
        };
        if listening && told.is_empty() {
            self.say(msg::turn::HEAR_NOTHING_BEYOND_DOOR);
        }
        for sound in told.iter().filter(|s| s.kind != noise::SoundKind::Voice) {
            let text = sound.message(viewer);
            if !said.contains(&text) {
                self.tell(text.clone(), !sound.kind.calm());
                said.push(text);
            }
        }
        // Hearing something new trains listening.
        if !news.is_empty() && self.trains(Use::Hear) {
            self.train(Use::Hear);
        }
        // A sound heard that is no news, at rest or waiting, trains it a little.
        if self.perception.sounds().len() > news.len()
            && matches!(self.action.long, Long::Rest | Long::Search)
            && self.trains(Use::Overhear)
        {
            self.train(Use::Overhear);
        }
    }
}

/// The line for a change of the weather the player sees under the open sky (never on arriving
/// there: the status bar shows it), each a weather and whether it snows, and whether it stops a
/// rest: rain or snow starting or growing heavier (turning to the other's heavy kind too) does;
/// clouds gathering or parting, and rain or snow easing, stopping, or turning to the other no
/// heavier, do not.
pub(super) fn weather_line(
    (from, snowed): (Weather, bool),
    (to, snows): (Weather, bool),
) -> Option<(MessageId, bool)> {
    use Weather::{Clear, HeavyRain, Overcast, Rain};
    let line = match (from, to) {
        (Clear, Overcast) => msg::turn::CLOUDS_GATHER,
        (Overcast, Clear) => msg::turn::SKY_CLEARS,
        (Rain | HeavyRain, Rain | HeavyRain) if snows && !snowed => msg::turn::RAIN_TURNS_TO_SNOW,
        (Rain | HeavyRain, Rain | HeavyRain) if snowed && !snows => msg::turn::SNOW_TURNS_TO_RAIN,
        (Clear | Overcast, Rain | HeavyRain) if snows => msg::turn::STARTS_TO_SNOW,
        (Clear | Overcast, Rain) => msg::turn::STARTS_TO_RAIN,
        (Clear | Overcast, HeavyRain) => msg::turn::STARTS_TO_POUR,
        (Rain, HeavyRain) if snows => msg::turn::SNOW_GROWS_HEAVY,
        (Rain, HeavyRain) => msg::turn::RAIN_GROWS_HEAVY,
        (HeavyRain, Rain) if snows => msg::turn::SNOW_EASES,
        (HeavyRain, Rain) => msg::turn::RAIN_EASES,
        (Rain | HeavyRain, Overcast) if snowed => msg::turn::SNOW_STOPS,
        (Rain | HeavyRain, Overcast) => msg::turn::RAIN_STOPS,
        (Rain | HeavyRain, Clear) if snowed => msg::turn::SNOW_STOPS_SKY_CLEARS,
        (Rain | HeavyRain, Clear) => msg::turn::RAIN_STOPS_SKY_CLEARS,
        _ => return None,
    };
    Some((line, to.is_rain() && to > from))
}
