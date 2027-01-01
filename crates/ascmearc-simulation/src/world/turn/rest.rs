//! Resting: [`crate::action::Action::Rest`], the player's wait of an hour, and the turn-by-turn
//! loop of a long action ([`World::keep_at`]) that resting, eating, and digging share.
//! `world/mod.rs` has only the dispatch line; `stepwise.rs` presents the wait in steps.

use crate::action::Event;
use crate::content::{ActionKind, LevelKind, StatUse};
use crate::geom::Pos;
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::perception::VIEW_RADIUS;
use crate::sight::{self, LineOfSight};
use crate::time::{Duration, GameTime};
use crate::world::turn::scratch::Long;
use crate::world::{ActorId, Spent, World};

/// The player's line of sight as a long action keeps it: for the changes of sight made so far
/// ([`Counts::reshaped`](crate::world::turn::scratch::Counts::reshaped)) and where they stand.
pub(super) type Sightline = ((u64, Pos), LineOfSight);

impl World {
    /// How near, in steps (Chebyshev), a hostile creature in view must come to stop a long
    /// action ([`World::keep_at`]; `[long_action]` in `data/rules/tuning.toml`);
    /// one farther off may be seen and the action goes on.
    pub(in crate::world) fn stop_within(&self) -> i32 {
        self.content.tuning().long_action.stop_within
    }
}

/// How long the player waits ([`crate::action::Action::Rest`]).
const WAIT: Duration = Duration::hours(1);
/// How much of it one step shows (`stepwise.rs`).
const WAIT_STEP: Duration = Duration::minutes(5);

/// A wait under way between its steps (`stepwise.rs`).
#[derive(Clone, Debug)]
pub(in crate::world) struct Waiting {
    pub keep: Keep,
    start: GameTime,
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

/// A long action's watch between its stretches of turns ([`World::keep_at`]): kept by a run or a
/// wait presented step by step (`stepwise.rs`) from one call to the next.
#[derive(Clone, Debug)]
pub(in crate::world) struct Keep {
    /// [`World::said`] as it began: a message logged since stops it.
    said: u64,
    /// [`ActionState::working`](crate::world::turn::scratch::ActionState::working) as it began,
    /// given back after each stretch.
    working: bool,
    /// The first turn of the last stretch: its messages are read with the end.
    last_stretch: u64,
    /// The creatures that would stop it seen close, and the hostiles seen, at the last look.
    in_view: Vec<ActorId>,
    pub seen: Vec<ActorId>,
    /// The creature that came close in view, if one did.
    pub came: Option<Came>,
    /// Whether something stirred the player (an attack, a shot or a spell near, a flash), or a
    /// key they pressed halted it ([`World::halt`]).
    pub stirred: bool,
    /// The turns passed so far.
    turns: u32,
    /// The player's line of sight, kept while they stay put and the terrain is unchanged.
    sightline: Option<Sightline>,
}

impl World {
    /// The player's wait of an hour as it begins: its steps follow ([`World::wait_step`]) while
    /// it goes on ([`World::wait_goes_on`]), then it ends ([`World::end_wait`]).
    pub(in crate::world) fn begin_wait(&mut self) -> Waiting {
        Waiting {
            keep: self.keep_begin(),
            start: self.state.time,
        }
    }

    /// Whether `wait` takes another step: its hour is not over, and nothing stopped it.
    pub(in crate::world) fn wait_goes_on(&self, wait: &Waiting) -> bool {
        self.keeps_on(&wait.keep, |w| w.state.time < wait.start + WAIT)
    }

    /// The next step of `wait`: up to the next [`WAIT_STEP`] since its start, or to what stops it.
    pub(in crate::world) fn wait_step(&mut self, wait: &mut Waiting, events: &mut Vec<Event>) {
        let step = WAIT_STEP.as_seconds();
        let shown = self.state.time.since(wait.start).as_seconds() / step + 1;
        let mark = wait.start + Duration::seconds(shown * step);
        self.rest_on(&mut wait.keep, mark, wait.start + WAIT, events);
    }

    /// The end of `wait`: says how long the player waited, and what broke it off.
    pub(in crate::world) fn end_wait(&mut self, wait: Waiting) {
        let ended = self.end_rest(wait.keep);
        let said = match ended {
            Ended::Died => return,
            Ended::Came(came) => {
                Msg::new(msg::turn::STOP_RESTING_CAME).role("came", self.came_msg(came))
            }
            Ended::Said => Msg::new(msg::turn::STOP_RESTING),
            Ended::Done => Msg::new(msg::turn::RESTED_FOR),
        };
        let waited = self.state.time.since(wait.start);
        self.say(said.role("time", waited.spoken()));
    }

    /// Rests until `until` in one go (a smoke).
    pub(in crate::world) fn rest_until(
        &mut self,
        until: GameTime,
        events: &mut Vec<Event>,
    ) -> Ended {
        let mut keep = self.keep_begin();
        self.rest_on(&mut keep, until, until, events);
        self.end_rest(keep)
    }

    /// What a wait and a smoke share: turn after turn of waiting ([`World::keep_stretch`]) until
    /// `mark`, the rest's last turn cut short to end exactly at `until`, whatever the player's
    /// speed ([`World::price_until`]). The player heals faster all the while.
    fn rest_on(
        &mut self,
        keep: &mut Keep,
        mark: GameTime,
        until: GameTime,
        events: &mut Vec<Event>,
    ) {
        let wait = self.price_of(self.state.player, ActionKind::Wait);
        let more = |w: &Self| w.state.time < mark;
        self.action.long = Long::Rest;
        while self.keeps_on(keep, more) {
            self.keep_stretch(keep, events, more, |w, _| wait.min(w.price_until(until)));
        }
        self.action.long = Long::None;
    }

    /// How a rest ended ([`World::keep_end`]). A creature that paid ahead for its turn
    /// ([`World::pays_ahead`]) owes no more than one action, so none stands idle; one that
    /// strode owes the steps it took.
    fn end_rest(&mut self, keep: Keep) -> Ended {
        let ended = self.keep_end(keep);
        for (id, price) in std::mem::take(&mut self.action.ahead) {
            if let Some(actor) = self.state.actors.get_mut(&id) {
                actor.energy = actor.energy.max(-price);
            }
        }
        ended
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
    /// creature could come within [`World::stop_within`] ([`World::out_of_view_for`]), in which
    /// nothing the player could perceive changed or happened ([`World::stamp`]: a hostile in view
    /// farther off may shoot or cast meanwhile), and the weather the player sees did not turn, pass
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
        self.action.mutters_logged = 0;
        Keep {
            said: self.counts.said,
            // What is noted meanwhile passes the message line by, but for the last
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

    /// Moves whenever something the player could perceive changed: a raise of `perceivable`
    /// where the change happens, or a creature made anywhere (`make_creature` is the one place
    /// that numbers them).
    pub(in crate::world) fn stamp(&self) -> u64 {
        self.counts.perceivable + u64::from(self.state.next_actor_id)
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
        let stamp = self.stamp();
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
            // A line the action says itself (a step's of a run) is logged before the turn is
            // counted: it is read with the end all the same.
            if self.counts.said != before {
                keep.last_stretch = keep.last_stretch.min(self.state.turn);
            }
            self.run_turn(price, events);
            keep.turns += 1;
            // Within the stretch, a hostile in view but not yet close may shoot or cast, or a
            // fight be seen near: what perception would stop the action for is looked at.
            if !more(self)
                || self.counts.said != said
                || !alive(self)
                || self.stamp() != stamp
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
        // What stirred the player is said when nothing else was: a stop always says why.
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

    /// Raises the stamp ([`World::stamp`]) for a turn that kept `events` (as they happened,
    /// before perception cuts them to what was seen) of which one may stop a long action once
    /// perceived: what [`World::stirs`] it, an attack, its knockback, a weapon active, or a death within [`World::stop_within`] of
    /// the player (`perceive_events` says others' farther off without stopping it), a wall
    /// blasted, a fall through ice, a drain, a trap's blow. Creatures moving, doors, and the rest
    /// (the player's own status effects, resources, and diseases are kept for the next
    /// perception) pass unseen.
    pub(in crate::world) fn stamp_kept(&mut self, events: &[Event]) {
        let here = self.player_pos();
        let close = |p: Pos| p.chebyshev(here) <= self.stop_within();
        let stops = |event: &Event| match event {
            Event::Attacked { from, to, .. } => self.stirs(event) || close(*from) || close(*to),
            Event::Died { at, .. }
            | Event::Used { at, .. }
            | Event::Driven { from: at, .. }
            | Event::Slammed { at, .. }
            | Event::Stumbled { at, .. }
            | Event::Told { at, .. } => close(*at),
            Event::Missile { .. } | Event::Spell { .. } => self.stirs(event),
            Event::TrapStruck { .. }
            | Event::WallBroken { .. }
            | Event::FellThroughIce { .. }
            | Event::Warded { .. }
            | Event::Drained { .. } => true,
            _ => false,
        };
        self.counts.perceivable += u64::from(events.iter().any(stops));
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
    /// Blood scent or Hound's blood, blind (Blind prophet), with light-blind eyes; and where smoke lies (a line of sight kept across
    /// turns would not know it).
    pub(super) fn watched_in_sight(
        &mut self,
        kept: &mut Option<Sightline>,
    ) -> Option<Vec<ActorId>> {
        let content = self.content.clone();
        let state = &self.state;
        let level = state.current();
        let player = state.player();
        let senses = &player.talent_mods(&content).senses;
        if level.kind() == LevelKind::Overworld
            || !senses.scent.is_empty()
            || senses.living
            || player.is_blind()
            || player.light_blind(&content).is_some()
            || (level.zones.iter()).any(|z| z.kind == crate::content::ZoneKind::Smoke)
        {
            return None;
        }
        let viewer = player.pos;
        let ids = state.in_focus(level.id());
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

    /// The player's wait of an hour: refused in deep water.
    pub(in crate::world) fn start_waiting(&self) -> Result<Spent, MessageId> {
        match self.swimming() {
            true => Err(msg::turn::CANNOT_REST_IN_DEEP_WATER),
            false => Ok(Spent::Rest),
        }
    }
}
