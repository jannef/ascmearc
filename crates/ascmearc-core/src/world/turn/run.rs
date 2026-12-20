//! Running (#1325): [`crate::action::Action::Run`], step after step in a
//! direction until something worth stopping for. A long action of [`World::keep_at`]'s
//! stretches, one a step ([`World::run_step`]; `stepwise.rs` presents them one by one), so it
//! stops for whatever a rest stops for (a hostile coming within [`World::stop_within`] in view,
//! an attack, a shot or a spell near, a message said, death); the step is its `act`, and whether
//! there is a next step, and which, is its `more`.
//!
//! The next step is a pure function of the level as the player knows it (the perception: what
//! they see and remember, never ground truth), worked out in core turn by turn after each step's
//! perception, so a run is one recorded action and replays exactly:
//! - **In the open** (the first step does not land in a corridor) the run holds its direction
//!   until the next cell cannot be stepped onto ([`steppable`]).
//! - **Along a corridor** (the first step lands in one, [`way_on`]) it follows the corridor
//!   through its bends, and stops where there is more than one way on (an intersection; a closed
//!   door counts as a way, so a side door stops it), none (a dead end), or a wide one (the
//!   corridor opens into a room).
//! - **Round a ring** (a corridor that closes on itself with no way off it known) the run stops
//!   where it comes back to a cell it has already run over (#2674): every run ends.
//!
//! `world/mod.rs` has only the dispatch lines.

use super::rest::{Ended, Keep};
use super::scratch::Long;
use crate::action::Event;
use crate::burden::Burden;
use crate::content::StairsDir;
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::perception::{CellView, PerceptionView};
use crate::skills::Use;
use crate::world::{Spent, World};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

/// How the run goes on: holding its direction, or following a corridor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Mode {
    Open,
    Corridor,
}

/// Whether the player knows `p` as open space for finding the ways on: ground they can walk, or
/// a closed door (a way on, though the run does not open it).
fn open(view: &PerceptionView, p: Pos) -> bool {
    terrain_at(view, p).is_some_and(|t| {
        let def = view.content().terrain(t);
        def.walkable || def.is_closed_door()
    })
}

/// The terrain the player knows at `p`: inside the level, seen or remembered.
pub(crate) fn terrain_at(view: &PerceptionView, p: Pos) -> Option<crate::content::TerrainId> {
    if p.x < 0 || p.y < 0 || p.x >= view.width() || p.y >= view.height() {
        return None;
    }
    match view.cell(p) {
        CellView::Visible(t) | CellView::Remembered(t) => Some(t),
        CellView::Unknown => None,
    }
}

/// Whether a run may step onto `p` as the player knows it: walkable ground (not deep water, a
/// closed door, or a shut chest), no creature seen there, and no trap known there.
pub(crate) fn steppable(view: &PerceptionView, p: Pos) -> bool {
    let Some(t) = terrain_at(view, p) else {
        return false;
    };
    let def = view.content().terrain(t);
    def.walkable
        && !def.swim
        && !def.is_closed_door()
        && !def.is_shut_chest()
        && view.actor_at(p).is_none()
        && view.trap(p).is_none()
}

/// The ways on from `at` for one who came from `from`: the open cells around `at` ([`open`]) in
/// groups of neighbours (consecutive around the ring, so each group is one way), less the group
/// that holds `from` (the way back). Each way's directions in ring order, clockwise from north.
pub(crate) fn ways_on(view: &PerceptionView, at: Pos, from: Pos) -> Vec<Vec<Dir>> {
    let ring = Dir::ALL.map(|d| open(view, at.step(d)));
    // Start the walk round the ring just after a closed cell, so no group is cut in two.
    let Some(start) = (0..8).find(|&i| !ring[i]) else {
        // Open all round: one group, which holds the way back.
        return Vec::new();
    };
    let mut ways: Vec<Vec<Dir>> = Vec::new();
    let mut current: Vec<Dir> = Vec::new();
    for k in 1..=8 {
        let i = (start + k) % 8;
        if ring[i] {
            current.push(Dir::ALL[i]);
        } else if !current.is_empty() {
            ways.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        ways.push(current);
    }
    ways.retain(|way| !way.iter().any(|&d| at.step(d) == from));
    ways
}

/// The one way on along a corridor from `at`, come from `from` ([`ways_on`]): exactly one way,
/// at most two cells wide (a corridor's bend or a diagonal stretch; wider is a room). `None` at
/// an intersection, a dead end, or a room.
pub(crate) fn way_on(view: &PerceptionView, at: Pos, from: Pos) -> Option<Vec<Dir>> {
    let mut ways = ways_on(view, at, from);
    match (ways.len(), ways.first().map(Vec::len)) {
        (1, Some(1 | 2)) => ways.pop(),
        _ => None,
    }
}

/// The next step along a corridor from `at`, come from `from` heading `heading`: the cell of the
/// one way on ([`way_on`]) that can be stepped onto, the one nearest the heading first (an
/// orthogonal step on a tie). `None` where the corridor gives no such step.
fn corridor_step(view: &PerceptionView, at: Pos, from: Pos, heading: Dir) -> Option<Dir> {
    let way = way_on(view, at, from)?;
    let turn = |d: Dir| {
        let (a, b) = (index(d), index(heading));
        let diff = (a + 8 - b) % 8;
        let diagonal = matches!(d, Dir::NE | Dir::SE | Dir::SW | Dir::NW);
        (diff.min(8 - diff), diagonal)
    };
    let mut way = way;
    way.sort_by_key(|&d| turn(d));
    way.into_iter().find(|&d| steppable(view, at.step(d)))
}

fn index(d: Dir) -> usize {
    Dir::ALL.iter().position(|&x| x == d).unwrap_or(0)
}

/// Where a run goes.
#[derive(Clone, Debug)]
pub(in crate::world) enum Toward {
    /// In a direction (see the module): in the open or along a corridor, as its first step
    /// found.
    Way(Dir, Cell<Option<Mode>>),
    /// To the nearest stairs going this way (`run_stairs.rs`): whether its next step is onto a
    /// known trap, and [`World::said`] as it began.
    Stairs(StairsDir, Cell<bool>, u64),
}

/// A run under way between its steps (`World::start`, `World::go_on`): its watch, as a long
/// action's ([`Keep`]), and its steps.
#[derive(Clone, Debug)]
pub(in crate::world) struct Running {
    keep: Keep,
    steps: Steps,
}

/// A run's steps: where it goes, the first step if it is known already, the steps taken,
/// whether it is stuck, the next step, the cells run over (a step back onto one ends the run,
/// round a ring), where the player stood before their last step, and the way it went.
#[derive(Clone, Debug)]
struct Steps {
    toward: Toward,
    first: Option<Dir>,
    steps: Cell<u32>,
    stuck: Cell<bool>,
    next: Cell<Option<Dir>>,
    visited: RefCell<BTreeSet<Pos>>,
    from: Cell<Pos>,
    heading: Cell<Dir>,
}

impl Steps {
    /// The step after `at`, come from `from` heading `heading`, by the perception: along the
    /// way (see the module) or toward the stairs (`run_stairs.rs`).
    fn next_step(&self, view: &PerceptionView, at: Pos) -> Option<Dir> {
        let (from, heading) = (self.from.get(), self.heading.get());
        match &self.toward {
            Toward::Way(dir, mode) => {
                let mode = match mode.get() {
                    Some(mode) => mode,
                    None => {
                        let found = match way_on(view, at, from) {
                            Some(_) => Mode::Corridor,
                            None => Mode::Open,
                        };
                        mode.set(Some(found));
                        found
                    }
                };
                match mode {
                    Mode::Open => Some(*dir).filter(|&d| steppable(view, at.step(d))),
                    Mode::Corridor => corridor_step(view, at, from, heading),
                }
            }
            Toward::Stairs(way, trapped, _) => {
                super::run_stairs::stairs_step(view, at, *way, trapped)
            }
        }
    }

    /// Whether there is a next step, and which ([`World::keep_at`]'s `more`): the first if it
    /// is known, then the one [`Steps::next_step`] gives from the perception at the player's
    /// cell.
    fn more(&self, w: &World) -> bool {
        if self.stuck.get() {
            return false;
        }
        let view = w.perception();
        let at = w.player_pos();
        if self.steps.get() == 0
            && let Some(dir) = self.first
        {
            self.next.set(Some(dir));
            return true;
        }
        // Within a stretch of turns the perception is the one before the last step: it is
        // looked at again once that step is perceived (`keep_at`).
        if view.viewer() != at {
            return true;
        }
        let step = self.next_step(&view, at);
        self.next.set(step);
        step.is_some()
    }

    /// The step ([`World::keep_at`]'s `act`). A step onto a closed door opens it, and the run
    /// goes on (only a run to the stairs is given one).
    fn act(&self, w: &mut World, events: &mut Vec<Event>) -> i64 {
        let player = w.state.player;
        let Some(dir) = self.next.get() else {
            self.stuck.set(true);
            return 0;
        };
        let load = w.load_of(player);
        let (burden, slowed) = (load.burden(), load.penalty() != Burden::Unburdened);
        // A closed door in the way (a run to the stairs goes through one): the step opens it as
        // a bump does, and the run goes on through it; its line passes by as the steps do,
        // unless more was said (a trap on it went off).
        let door = (w.state.current()).is_closed_door(&w.content, w.player_pos().step(dir));
        let (said, sprung) = (w.counts.said, w.counts.sprung);
        self.from.set(w.player_pos());
        self.heading.set(dir);
        match w.player_moves(dir, events) {
            Spent::Turn(price) if door => {
                if w.counts.sprung == sprung && w.counts.said == said + 1 {
                    w.counts.said = said;
                }
                price
            }
            Spent::Turn(price) => {
                self.steps.set(self.steps.get() + 1);
                w.ran_a_step(burden, slowed);
                if !self.visited.borrow_mut().insert(w.player_pos()) {
                    self.stuck.set(true);
                }
                price
            }
            // Refused after all (a load too heavy there, someone who will not make way): what
            // refused it was said, and the run is over.
            _ => {
                self.stuck.set(true);
                0
            }
        }
    }
}

impl World {
    /// The player's run in `dir`: refused for what refuses a step (a status, a hold) by the
    /// dispatch; a first step that cannot be a run's ([`steppable`]: a wall, a door, a creature,
    /// a known trap, deep water, the unknown) is a plain step that way instead (it opens the
    /// door, strikes the creature, or says what is in the way).
    pub(in crate::world) fn start_running(&mut self, dir: Dir, events: &mut Vec<Event>) -> Spent {
        let to = self.player_pos().step(dir);
        if !steppable(&self.perception(), to) {
            return self.player_moves(dir, events);
        }
        Spent::Run(dir)
    }

    /// A run in `dir` (see the module) or to the stairs (`run_stairs.rs`) as it begins: its
    /// steps follow one by one ([`World::run_step`]) while it goes on ([`World::run_goes_on`]),
    /// then it ends ([`World::end_run`]).
    pub(in crate::world) fn begin_run(&mut self, toward: Toward) -> Running {
        let first = match toward {
            Toward::Way(dir, _) => Some(dir),
            Toward::Stairs(..) => None,
        };
        let at = self.player_pos();
        Running {
            keep: self.keep_begin(),
            steps: Steps {
                toward,
                first,
                steps: Cell::new(0),
                stuck: Cell::new(false),
                next: Cell::new(None),
                visited: RefCell::new(BTreeSet::from([at])),
                from: Cell::new(at),
                heading: Cell::new(first.unwrap_or(Dir::N)),
            },
        }
    }

    /// Whether `run` takes another step: there is one to take, and nothing stopped it.
    pub(in crate::world) fn run_goes_on(&self, run: &Running) -> bool {
        self.keeps_on(&run.keep, |w| run.steps.more(w))
    }

    /// The next step of `run` through [`World::keep_stretch`], perceived.
    pub(in crate::world) fn run_step(&mut self, run: &mut Running, events: &mut Vec<Event>) {
        self.action.long = Long::Run;
        let Running { keep, steps } = run;
        self.keep_stretch(keep, events, |w| steps.more(w), |w, e| steps.act(w, e));
        self.action.long = Long::None;
    }

    /// The end of `run`. Ended by a creature coming close, it says so ("A kobold comes into
    /// view; you stop running."); ended by a message, that message says why; ended where the way
    /// gives out, nothing more is said, but for a run to the stairs stopped beside a known trap
    /// in its way ("A trap lies in the way.").
    pub(in crate::world) fn end_run(&mut self, run: Running) {
        self.action.long = Long::Run;
        let ended = self.keep_end(run.keep);
        self.action.long = Long::None;
        if let Ended::Came(came) = ended {
            let came = self.came_msg(came);
            self.say(Msg::new(crate::msg::turn::STOP_RUNNING_CAME).role("came", came));
        }
        if let Toward::Stairs(_, trapped, said) = &run.steps.toward
            && trapped.get()
            && self.counts.said == *said
        {
            self.say(super::run_stairs::TRAP_IN_THE_WAY);
        }
    }

    /// What a step of a run trains, as a step taken alone does (`World::apply`): balance under a
    /// load that slows the player, Dexterity's loss while Overloaded, a hungry step.
    fn ran_a_step(&mut self, burden: Burden, slowed: bool) {
        if slowed && self.trains(Use::Burdened) {
            self.train(Use::Burdened);
        }
        if burden == Burden::Overloaded {
            self.stat_deed(crate::content::StatDeed::Overloaded);
        }
        self.train_hungry_step();
    }
}
