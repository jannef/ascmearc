//! A run, or the player's wait of an hour, presented step by step: [`World::start`] takes the
//! first step (a cell of a run, `run.rs`, to a cell too, `run_to.rs`; five minutes of a wait,
//! `rest.rs`) and keeps the run under way; [`World::go_on`] takes each next
//! step, the last one ending the action as [`World::apply`] would; [`World::halt`] ends it
//! where it is (a key pressed while it runs). The steps are the run's own stretches of turns
//! (`World::keep_stretch`) in the same order, so a run taken to its end this way is the one
//! [`World::apply`] takes in one call: the same state, messages, and hash. Below, a run is
//! either. A halted run replays with its steps counted ([`World::apply_halted`], `replay.rs`'s
//! `Step::steps`).
//!
//! The run under way is not state: a save holds none, and nothing but these calls may act on a
//! world while one is ([`World::start`] takes it to its end first).

use super::rest::Waiting;
use super::run::Running;
use crate::action::{Action, Event, Outcome};
use crate::burden::Burden;
use crate::time::GameTime;
use crate::world::World;
use crate::world::magic::flash::Flashes;

/// What [`World::after_action`] compares with once the player's action is over: the turn and
/// the time as it began, the flashes it took (given back if no time passed), the burden and the
/// quests' progress after it.
#[derive(Clone, Debug)]
pub(in crate::world) struct After {
    pub turn: u64,
    pub time: GameTime,
    pub flashes: Option<Flashes>,
    pub burden: Burden,
    pub quests: Vec<(crate::content::QuestId, (u32, u32))>,
}

/// What is presented step by step.
#[derive(Clone, Debug)]
pub(in crate::world) enum Shown {
    Run(Running),
    Wait(Waiting),
}

/// A run under way between its steps, and what follows it.
#[derive(Clone, Debug)]
pub(in crate::world) struct Pending {
    pub run: Shown,
    pub after: After,
}

impl World {
    /// Whether a run is under way ([`World::start`]): [`World::go_on`] takes its next step.
    pub fn run_pending(&self) -> bool {
        self.action.pending.is_some()
    }

    /// The next step of the run under way, perceived: its outcome is that step's (its events),
    /// but for the run's last step, whose outcome is the whole action's as [`World::apply`]
    /// gives it. Nothing without a run under way.
    pub fn go_on(&mut self) -> Outcome {
        match self.action.pending.take() {
            Some(pending) => self.run_on(*pending, Vec::new(), false),
            None => Outcome::default(),
        }
    }

    /// Ends the run under way where it is, after the step it took last: nothing is said of a run,
    /// and of a wait how long it was. Nothing without a run under way.
    pub fn halt(&mut self) -> Outcome {
        let Some(pending) = self.action.pending.take() else {
            return Outcome::default();
        };
        let Pending { mut run, after } = *pending;
        match &mut run {
            Shown::Run(run) => run.keep.stirred = true,
            Shown::Wait(wait) => wait.keep.stirred = true,
        }
        self.end_steps(run);
        self.after_action(after, Vec::new())
    }

    /// Applies `action` as [`World::start`] does, then, for a run, takes `steps` of it in all
    /// (the first included) and halts it there if it is still under way: a run a key stopped,
    /// as a replay holds it.
    pub fn apply_halted(&mut self, action: &Action, steps: u32) -> Outcome {
        let mut outcome = self.start(action);
        for _ in 1..steps {
            if !self.run_pending() {
                break;
            }
            outcome = self.go_on();
        }
        match self.run_pending() {
            true => self.halt(),
            false => outcome,
        }
    }

    /// Takes the next step of `pending` (on its first, `first`, only if the run goes on at all,
    /// as a long action looks before its first stretch), then keeps it under way while it goes
    /// on, or ends it and the action.
    pub(in crate::world) fn run_on(
        &mut self,
        mut pending: Pending,
        mut events: Vec<Event>,
        first: bool,
    ) -> Outcome {
        if !first || self.goes_on(&pending.run) {
            match &mut pending.run {
                Shown::Run(run) => self.run_step(run, &mut events),
                Shown::Wait(wait) => self.wait_step(wait, &mut events),
            }
            if self.goes_on(&pending.run) {
                let outcome = Outcome {
                    took_turn: self.state.turn != pending.after.turn,
                    elapsed: self.state.time.since(pending.after.time),
                    events,
                    ..Outcome::default()
                };
                self.action.pending = Some(Box::new(pending));
                return outcome;
            }
        }
        let Pending { run, after } = pending;
        self.end_steps(run);
        self.after_action(after, events)
    }

    fn goes_on(&self, run: &Shown) -> bool {
        match run {
            Shown::Run(run) => self.run_goes_on(run),
            Shown::Wait(wait) => self.wait_goes_on(wait),
        }
    }

    fn end_steps(&mut self, run: Shown) {
        match run {
            Shown::Run(run) => self.end_run(run),
            Shown::Wait(wait) => self.end_wait(wait),
        }
    }
}
