//! Resting: [`crate::action::Action::Rest`], its goal, and the turn-by-turn
//! loop of a long action ([`World::keep_at`]) that resting, eating, and digging share.
//! `world/mod.rs` has only the dispatch line.

use crate::action::{DiseaseNews, Event, MAX_REST, Rest};
use crate::content::{ActionKind, LevelKind, StatUse};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::light::Sun;
use crate::msg;
use crate::perception::VIEW_RADIUS;
use crate::sight::{self, LineOfSight};
use crate::time::GameTime;
use crate::world::levels::encounter::Watch;
use crate::world::turn::scratch::Long;
use crate::world::{ActorId, Spent, World};

/// The player's line of sight as a long action keeps it: for the terrain changes made so far
/// ([`World::reshaped`]) and where they stand.
pub(super) type Sightline = ((u64, Pos), LineOfSight);

impl World {
    /// How near, in steps (Chebyshev), a hostile creature in view must come to stop a long
    /// action ([`World::keep_at`]; `[long_action]` in `data/rules/tuning.toml`);
    /// one farther off may be seen and the action goes on.
    pub(in crate::world) fn stop_within(&self) -> i32 {
        self.content.tuning().long_action.stop_within
    }
}

/// A creature that stopped a long action by coming within [`World::stop_within`] in view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Came {
    pub id: ActorId,
    /// Whether the player saw it farther off before (it came close), or not (it came into view).
    pub seen: bool,
}

/// How a long action (a rest, digging; [`World::keep_at`]) ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Ended {
    /// There was nothing more to do.
    Done,
    /// This hostile creature came close in view.
    Came(Came),
    /// A message was logged that stops it.
    Said,
    /// The player died.
    Died,
}

/// A long action's watch between its stretches of turns ([`World::keep_at`]): kept by a run
/// presented step by step (`run.rs`) from one call to the next.
#[derive(Clone, Debug)]
pub(in crate::world) struct Keep {
    /// [`World::said`] as it began: a message logged since stops it.
    said: u64,
    /// [`World::working`] as it began, given back after each stretch.
    working: bool,
    /// The first turn of the last stretch: its messages are read with the end.
    last_stretch: u64,
    /// The creatures that would stop it seen close, and the hostiles seen, at the last look.
    in_view: Vec<ActorId>,
    seen: Vec<ActorId>,
    /// The creature that came close in view, if one did.
    came: Option<Came>,
    /// Whether something stirred the player (an attack, a shot or a spell near, a flash).
    stirred: bool,
    /// The turns passed so far.
    turns: u32,
    /// The player's line of sight, kept while they stay put and the terrain is unchanged.
    sightline: Option<Sightline>,
}

impl World {
    /// Rests until `until`: turn after turn of waiting ([`World::keep_at`]), the last cut short to
    /// end exactly at `until`, whatever the player's speed ([`World::price_until`]); then says
    /// how long the player rested. The player heals faster all the while.
    pub(in crate::world) fn rest(&mut self, until: GameTime, goal: Rest, events: &mut Vec<Event>) {
        self.action.long = Long::Rest;
        self.rest_until(until, goal, events);
        self.action.long = Long::None;
    }

    pub(in crate::world) fn rest_until(
        &mut self,
        until: GameTime,
        goal: Rest,
        events: &mut Vec<Event>,
    ) {
        let start = self.state.time;
        let wait = self.price_of(self.state.player, ActionKind::Wait);
        let ended = self.keep_at(
            events,
            |w| w.state.time < until,
            |w, _| {
                let price = wait.min(w.price_until(until));
                // Who comes upon a camp on the overworld (`encounter.rs`, #807).
                w.watch_roll(Watch::Rest, price);
                price
            },
        );
        let rested = self.state.time.since(start).spoken();
        let said = match (ended, goal) {
            (Ended::Died, _) => return,
            (Ended::Came(came), _) => Msg::new(msg::turn::STOP_RESTING_CAME)
                .role("came", self.came_msg(came))
                .role("time", rested),
            (Ended::Said, _) => Msg::new(msg::turn::STOP_RESTING).role("time", rested),
            (Ended::Done, Rest::For(_)) => Msg::new(msg::turn::RESTED_FOR).role("time", rested),
            (Ended::Done, Rest::Dawn) => Msg::new(msg::turn::REST_UNTIL_DAWN),
            (Ended::Done, Rest::Dusk) => Msg::new(msg::turn::REST_UNTIL_DUSK),
        };
        self.say(said);
    }

    /// What is said of a creature that stopped a long action ([`Came`]): "A kobold comes into
    /// view", or, seen farther off before, "The kobold comes close". A clause, said in a line
    /// as its `came` role.
    pub(in crate::world) fn came_msg(&self, came: Came) -> Msg {
        let creature = self.content.creature(self.state.actors[&came.id].creature);
        let id = match came.seen {
            true => msg::turn::COMES_CLOSE,
            false => msg::turn::COMES_INTO_VIEW,
        };
        Msg::new(id).role("who", crate::world::combat::fight::creature(creature))
    }

    /// Passes turn after turn of a long action (a rest, digging) through the normal pipeline
    /// while `more` says there is more to do: the player does `act` (which returns what it
    /// costs), the others act, perception. It stops after a turn in which a creature hostile to
    /// the player ([`World::disturbs_rest`]) came within [`World::stop_within`] in view (one not so
    /// the turn before; one farther off may be seen and the action goes on), in which something
    /// attacked the player or a shot or a spell came within [`World::stop_within`] of them
    /// ([`World::stirs`]), in which the player sees a spell's flash within [`World::stop_within`]
    /// (it lasts only until their next turn, `world/magic/flash.rs`), or in which a message was logged that stops a rest (an
    /// attack on the player, a hurt, hunger worsening), and when the player dies. Turns that end before any such
    /// creature could come within [`World::stop_within`] ([`World::out_of_view_for`]), in which the
    /// player heard nothing, in which nothing happened that perception would stop the action for
    /// ([`World::may_stop`]: a hostile in view farther off may shoot or cast meanwhile), in which
    /// the weather the player sees did not change, in
    /// which none of the player's diseases showed or went badly (news that stops a rest), in
    /// which no spell flashed (`world/magic/flash.rs`), and in which no trap went off (a teleport moves a creature farther than its steps) pass
    /// without perception, which cannot change the outcome; only the last turn's events are
    /// kept, and the player's status effects beginning and ending in the others, their
    /// resources ending, and their diseases' news (so they are said).
    pub(in crate::world) fn keep_at(
        &mut self,
        events: &mut Vec<Event>,
        more: impl Fn(&Self) -> bool,
        mut act: impl FnMut(&mut Self, &mut Vec<Event>) -> i64,
    ) -> Ended {
        let mut keep = self.keep_begin();
        while self.keeps_on(&keep, &more) {
            self.keep_stretch(&mut keep, events, &more, &mut act);
        }
        self.keep_end(keep)
    }

    /// A long action's watch as it begins ([`World::keep_at`]): who is in view, and what was said.
    pub(in crate::world) fn keep_begin(&mut self) -> Keep {
        Keep {
            said: self.counts.said,
            // What is noted meanwhile passes the message line by (#1789), but for the last
            // stretch's (from its first turn on): what came with the end is read with it.
            working: self.action.working,
            last_stretch: self.state.turn + 1,
            in_view: self.watched_in_view(),
            seen: self.hostiles_in_view(),
            came: None,
            stirred: false,
            turns: 0,
            sightline: None,
        }
    }

    /// Whether a long action goes on to another stretch ([`World::keep_at`]): `more` says there
    /// is more to do, and nothing stopped it.
    pub(in crate::world) fn keeps_on(&self, keep: &Keep, more: impl Fn(&Self) -> bool) -> bool {
        more(self)
            && keep.came.is_none()
            && !keep.stirred
            && self.counts.said == keep.said
            && self.state.death.is_none()
    }

    /// One stretch of a long action ([`World::keep_at`]): turns of `act` until one that must be
    /// perceived, then the perception, and what it saw that stops the action.
    pub(in crate::world) fn keep_stretch(
        &mut self,
        keep: &mut Keep,
        events: &mut Vec<Event>,
        more: impl Fn(&Self) -> bool,
        mut act: impl FnMut(&mut Self, &mut Vec<Event>) -> i64,
    ) {
        let said = keep.said;
        let alive = |w: &Self| w.state.death.is_none();
        self.action.working = true;
        // What was perceived was said.
        events.clear();
        keep.last_stretch = self.state.turn + 1;
        let unseen_until = self.state.time + self.out_of_view_for();
        let (sprung, spawned) = (self.counts.sprung, self.counts.spawned);
        let mut stood = self.player_pos();
        loop {
            events.retain(|e| {
                matches!(
                    e,
                    Event::Status { .. } | Event::ResourceEnded { .. } | Event::Disease { .. }
                )
            });
            // Each turn of it is an action of the player's: a flash goes out (`flash.rs`).
            self.take_flashes();
            let before = self.counts.said;
            let price = act(self, events);
            // A line the action says itself (a rest's encounter on the map, `watch_roll`) is
            // logged before the turn is counted: it is read with the end all the same (#3605).
            if self.counts.said != before {
                keep.last_stretch = keep.last_stretch.min(self.state.turn);
            }
            self.run_turn(price, events);
            keep.turns += 1;
            let done = !more(self) || self.counts.said != said || !alive(self);
            // Something heard may be news (or someone muttering): perception says. So does a
            // disease showing or going badly (news that stops a rest), and a trap going off
            // (a teleport moves someone farther than its steps).
            let heard = !self.state.player().heard.is_empty();
            let ill = events.iter().any(
                |e| matches!(e, Event::Disease { news, .. } if *news != DiseaseNews::Recovered),
            );
            let trapped = self.counts.sprung != sprung;
            // A step taken (a run's, `run.rs`) changes what is seen and what is near.
            let moved = self.player_pos() != std::mem::replace(&mut stood, self.player_pos());
            // A creature that came may walk into view sooner than the others could.
            let newcomer = self.counts.spawned != spawned;
            // A flash lasts only until the next turn: perception sees it now (`flash.rs`).
            let flashed = !self.state.current().flashes.is_empty();
            // Within the stretch, a hostile in view but not yet close may shoot or cast, or a
            // fight be seen near: what perception would stop the action for is looked at.
            let happened = events.iter().any(|e| self.may_stop(e));
            if done
                || heard
                || ill
                || trapped
                || moved
                || newcomer
                || happened
                || flashed
                || self.weather_turned()
            {
                break;
            }
            // Past the time a creature could have come close, the player looks, unless those
            // the player would see close are those they saw.
            if self.state.time > unseen_until
                && (self.watched_in_sight(&mut keep.sightline))
                    .is_none_or(|seen| seen != keep.in_view)
            {
                break;
            }
        }
        self.perceive(events);
        // A flash the player sees within [`World::stop_within`] stops it, as a spell there
        // does (one farther off is perceived, as a fight seen far off is, and it goes on).
        let (level, here) = (self.state.current(), self.player_pos());
        let saw_flash = (level.flashes.keys())
            .any(|&p| p.chebyshev(here) <= self.stop_within() && self.perception.is_visible(p));
        let stir = events.iter().find(|e| self.stirs(e));
        keep.stirred = saw_flash || stir.is_some();
        // What stirred the player is said when nothing else was: a stop always says why (#3605).
        let unsaid = match stir {
            _ if self.counts.said != keep.said => None,
            Some(Event::Missile { .. }) => Some(msg::turn::FLIES_PAST),
            Some(Event::Spell { .. }) => Some(msg::turn::MAGIC_FLARES),
            _ => saw_flash.then_some(msg::turn::MAGIC_FLARES),
        };
        if let Some(line) = unsaid {
            self.say(line);
        }
        let now_in_view = self.watched_in_view();
        keep.came = (now_in_view.iter().find(|a| !keep.in_view.contains(a))).map(|&id| Came {
            id,
            seen: keep.seen.contains(&id),
        });
        keep.in_view = now_in_view;
        keep.seen = self.hostiles_in_view();
        self.action.working = keep.working;
    }

    /// How a long action ended ([`World::keep_at`]), after its last stretch: its last stretch's
    /// messages are read with the end, and one seen through to its end trains Willpower.
    pub(in crate::world) fn keep_end(&mut self, keep: Keep) -> Ended {
        let ended = match keep.came {
            _ if self.state.death.is_some() => Ended::Died,
            Some(came) => Ended::Came(came),
            None if self.counts.said != keep.said || keep.stirred => Ended::Said,
            None => Ended::Done,
        };
        self.state.messages.settle(keep.last_stretch);
        // Seen through to its end, longer than a turn: it trains Willpower.
        // A run is no such effort (`run.rs`).
        if ended == Ended::Done && keep.turns > 1 && self.action.long != Long::Run {
            self.train_stat(StatUse::Endured);
        }
        ended
    }

    /// Whether a turn of a long action with `event` in it (as it happened, before perception
    /// cuts it to what was seen) must be perceived, as perception may stop the action for it:
    /// what [`World::stirs`] it, an attack or a death within [`World::stop_within`] of the player
    /// (`perceive_events` says others' farther off without stopping it), a wall blasted, a fall
    /// through ice, a drain, a trap's blow. Creatures moving, doors, and the rest (the player's
    /// own status effects, resources, and diseases are kept for the next perception) pass
    /// unseen.
    fn may_stop(&self, event: &Event) -> bool {
        let here = self.player_pos();
        let close = |p: Pos| p.chebyshev(here) <= self.stop_within();
        match event {
            Event::Attacked { from, to, .. } => self.stirs(event) || close(*from) || close(*to),
            Event::Died { at, .. } => close(*at),
            Event::Missile { .. } | Event::Spell { .. } => self.stirs(event),
            Event::TrapStruck { .. }
            | Event::WallBroken { .. }
            | Event::FellThroughIce { .. }
            | Event::Drained { .. } => true,
            _ => false,
        }
    }

    /// Whether a perceived `event` stops a long action whatever was said of it: an attack on the
    /// player (a blow, a shot, a throw, a spell, missed or resisted too), or a shot or a spell
    /// within [`World::stop_within`] of them.
    fn stirs(&self, event: &Event) -> bool {
        let player = self.state.player;
        let here = self.player_pos();
        let close = |p: &Pos| p.chebyshev(here) <= self.stop_within();
        match event {
            Event::Attacked { target, .. } | Event::TrapStruck { target, .. } => *target == player,
            Event::Missile { path, .. } => path.iter().any(close),
            Event::Spell { cells, .. } => cells.iter().any(close),
            _ => false,
        }
    }

    /// The creatures that disturb a rest ([`World::disturbs_rest`]) the player sees within
    /// [`World::stop_within`] now, in actor order: [`World::watched_in_view`] as a fresh perception
    /// would find it, worked out by the rules of sight ([`sight::sees`], the perception's own) for
    /// their cells alone. `None`
    /// where the perception sees by more than line of sight and light: on the overworld, with
    /// Blood scent, with light-blind eyes; and where smoke lies (a line of sight kept across
    /// turns would not know it).
    pub(super) fn watched_in_sight(
        &mut self,
        kept: &mut Option<Sightline>,
    ) -> Option<Vec<ActorId>> {
        let content = self.content.clone();
        let state = &self.state;
        let level = state.current();
        let player = state.player();
        if level.record.kind == LevelKind::Overworld
            || !player.talent_mods(&content).senses.scent.is_empty()
            || state.light_blind(&content, player).is_some()
            || (level.zones.iter()).any(|z| z.kind == crate::content::ZoneKind::Smoke)
        {
            return None;
        }
        let viewer = player.pos;
        let ids = state.in_focus(&level.record.id);
        let near: Vec<(ActorId, Pos)> = (state.actors.of(&ids))
            .filter(|a| a.pos.chebyshev(viewer) <= self.stop_within())
            .filter(|a| self.disturbs_rest(a))
            .map(|a| (a.id, a.pos))
            .collect();
        if near.is_empty() {
            return Some(Vec::new());
        }
        let key = (self.counts.reshaped, viewer);
        let los = match kept.take() {
            Some((k, los)) if k == key => los,
            _ => LineOfSight::compute(viewer, VIEW_RADIUS, |p| level.is_opaque(&content, p)),
        };
        let eye = state.eyes(&content);
        let World { state, lights, .. } = self;
        let seen = near
            .into_iter()
            .filter(|&(_, p)| sight::sees(state, &content, lights, &los, &eye, p));
        let seen = seen.map(|(id, _)| id).collect();
        *kept = Some((key, los));
        Some(seen)
    }

    /// When a rest toward `goal` ends: a rest for a while at most [`MAX_REST`] from now, one to
    /// dawn or dusk at the sun's crossing, even past that.
    pub(in crate::world) fn start_rest(&mut self, goal: Rest) -> Spent {
        if self.refused_afloat(msg::turn::CANNOT_REST_IN_DEEP_WATER) {
            return Spent::Nothing;
        }
        let now = self.state.time;
        // Sunrise and sunset are solved from the sun's path on demand; where the sun neither
        // rises nor sets (a polar day or night), the rest is the longest.
        let sky = self.content.sky();
        let crossing = match goal {
            Rest::For(duration) => Some(now + duration.min(MAX_REST)),
            Rest::Dawn => Sun::next_rise(now, sky),
            Rest::Dusk => Sun::next_set(now, sky),
        };
        let until = crossing.unwrap_or(now + MAX_REST);
        if until == now {
            self.say(msg::turn::DO_NOT_REST);
            return Spent::Nothing;
        }
        Spent::Rest(until, goal)
    }
}
