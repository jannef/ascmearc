//! Running to the stairs (#1801): [`crate::action::Action::RunToStairs`], the run prefix then
//! `<` or `>`. The player walks to the nearest stairs going that way that they know of, by the
//! shortest walk over the level as they know it (the perception: what they see and remember,
//! never ground truth), and stops on them without taking them. A dungeon's way out is the last
//! choice: up, the run makes for the way on where the player knows a walk to one, as on a
//! climbing castle's gate floor (#2815), and to the way out only where they know none.
//!
//! The walk is found over the cells in focus only ([`PerceptionView::focus`]): the whole of a
//! dense level, the 3 × 3 chunks around the anchor on a chunked one, so its search never holds
//! more than focus however large the level (`docs/design/continuous-world.md` §6.1).
//!
//! A run ([`World::keep_running`], `run.rs`), so it stops for whatever a run stops for; each step
//! is the first of a cheapest walk found again from the perception after the last one
//! ([`toward_stairs`], [`cost`]): a creature seen in the way is walked round, and stairs come
//! into view nearer are made for instead. The walk may go through a closed door the player
//! knows of, which the run opens as a bump does and goes on (a locked one stops it, as a bump
//! says), and over a known trap only when there is no other way: the run never steps onto a
//! known trap itself, it stops beside it ("A trap lies in the way.") and leaves the step to
//! the player.

use super::run::terrain_at;
use crate::action::Event;
use crate::content::StairsDir;
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg, Phrase};
use crate::light::Area;
use crate::msg;
use crate::perception::PerceptionView;
use crate::world::{Spent, World};
use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// What is said when the next step of the walk is onto a known trap.
const TRAP_IN_THE_WAY: MessageId = msg::turn::TRAP_IN_THE_WAY;

/// Whether the player knows `p` as stairs going `way`.
fn stairs(view: &PerceptionView, p: Pos, way: StairsDir) -> bool {
    terrain_at(view, p).is_some_and(|t| view.content().terrain(t).stairs == Some(way))
}

/// What stepping onto `p` costs the walk, as the player knows the cell; `None` when the walk
/// cannot go there (unknown, a wall, deep water, a shut chest, a creature seen there). Ground
/// costs a step; a closed door two (opened, then stepped through); a known trap more than any
/// walk over the level without one (`trap`), so a walk crosses one only when it must.
fn cost(view: &PerceptionView, p: Pos, trap: u64) -> Option<u64> {
    let def = view.content().terrain(terrain_at(view, p)?);
    if def.swim || def.is_shut_chest() || view.actor_at(p).is_some() {
        return None;
    }
    let step = match (def.walkable, def.is_closed_door()) {
        (true, _) => 1,
        (false, true) => 2,
        (false, false) => return None,
    };
    Some(step + view.trap(p).map_or(0, |_| trap))
}

/// The first step of the cheapest walk ([`cost`]) within `focus` from `at` to the nearest
/// stairs going `way` the player knows of there, the way on before the way out (see the module);
/// `None` when there is none to walk to (or `at` is on such stairs). The step may be onto a
/// closed door (to open) or a known trap (not to be taken by a run).
pub(crate) fn toward_stairs(
    view: &PerceptionView,
    at: Pos,
    focus: Area,
    way: StairsDir,
) -> Option<Dir> {
    toward(view, at, focus, |p| {
        stairs(view, p, way) && !view.way_out(p)
    })
    .or_else(|| toward(view, at, focus, |p| stairs(view, p, way)))
}

/// The first step of the cheapest walk ([`cost`]) within `focus` from `at` to the nearest cell
/// that is `goal`; `None` when there is none to walk to (or `at` is one). A search in cost
/// order, ties in the order the cells were reached, the directions in their order: the same
/// perception always gives the same step (with every cost one, a breadth-first search). What it
/// holds is a focus's worth of cells.
fn toward(view: &PerceptionView, at: Pos, focus: Area, goal: impl Fn(Pos) -> bool) -> Option<Dir> {
    let (min, width) = (focus.min, focus.width());
    let index = |p: Pos| ((p.y - min.y) * width + (p.x - min.x)) as usize;
    let inside = |p: Pos| focus.contains(p);
    if !inside(at) || goal(at) {
        return None;
    }
    let cells = focus.len();
    // More than any walk without a trap: every cell a closed door.
    let trap = 2 * cells as u64 + 1;
    // Each cell's cheapest cost found, with the first step of that walk.
    let mut best: Vec<Option<(u64, Dir)>> = vec![None; cells];
    let mut done = vec![false; cells];
    // Cells to look from, cheapest first, then first reached.
    let mut queue: BinaryHeap<Reverse<(u64, u64, i32, i32)>> = BinaryHeap::new();
    let mut reached = 0u64;
    let mut reach = |queue: &mut BinaryHeap<_>,
                     best: &mut [Option<(u64, Dir)>],
                     p: Pos,
                     total: u64,
                     step: Dir| {
        if best[index(p)].is_none_or(|(known, _)| total < known) {
            best[index(p)] = Some((total, step));
            queue.push(Reverse((total, reached, p.x, p.y)));
            reached += 1;
        }
    };
    done[index(at)] = true;
    for d in Dir::ALL {
        let p = at.step(d);
        if inside(p)
            && let Some(c) = cost(view, p, trap)
        {
            reach(&mut queue, &mut best, p, c, d);
        }
    }
    while let Some(Reverse((total, _, x, y))) = queue.pop() {
        let p = Pos::new(x, y);
        if done[index(p)] {
            continue;
        }
        done[index(p)] = true;
        let (_, step) = best[index(p)]?;
        if goal(p) {
            return Some(step);
        }
        for d in Dir::ALL {
            let q = p.step(d);
            if inside(q)
                && !done[index(q)]
                && let Some(c) = cost(view, q, trap)
            {
                reach(&mut queue, &mut best, q, total + c, step);
            }
        }
    }
    None
}

/// What is said when the player knows of no stairs going `way` (`known` false), or of no walk
/// to any they know of.
fn none_known(way: StairsDir, known: bool) -> MessageId {
    match (way, known) {
        (StairsDir::Up, true) => msg::turn::NO_PATH_UP,
        (StairsDir::Up, false) => msg::turn::NO_WAY_UP,
        (StairsDir::Down, true) => msg::turn::NO_PATH_DOWN,
        (StairsDir::Down, false) => msg::turn::NO_WAY_DOWN,
    }
}

impl World {
    /// The player's run to the nearest stairs going `way` they know of (the way on first):
    /// refused, taking no time, with a plain message when they stand on such stairs and know of
    /// no better ones to walk to, know of none in focus, know of no walk to any, or the
    /// walk's next step is onto a known trap.
    pub(in crate::world) fn start_running_to_stairs(&mut self, way: StairsDir) -> Spent {
        let view = self.perception();
        let at = self.player_pos();
        let focus = view.focus();
        let toward = toward_stairs(&view, at, focus, way);
        // On the way out with a way on to walk to, the run goes there.
        if toward.is_none()
            && stairs(&view, at, way)
            && let Some(here) = terrain_at(&view, at)
        {
            let what = Phrase::id(format!("terrain:{}", view.content().terrain(here).id));
            self.say(Msg::new(msg::turn::ON_STAIRS_ALREADY).role("what", what));
            return Spent::Nothing;
        }
        if let Some(step) = toward {
            // The walk goes on over a known trap: the player takes that step, not the run.
            if view.trap(at.step(step)).is_some() {
                self.say(TRAP_IN_THE_WAY);
                return Spent::Nothing;
            }
            return Spent::RunToStairs(way);
        }
        let known = focus.cells().any(|p| stairs(&view, p, way));
        self.say(none_known(way, known));
        Spent::Nothing
    }

    /// Runs to the nearest stairs going `way` (see the module), step after step through
    /// [`World::keep_running`], until the player stands on them, or beside a known trap the
    /// walk goes over, which it says when nothing else stopped it.
    pub(in crate::world) fn run_to_stairs(&mut self, way: StairsDir, events: &mut Vec<Event>) {
        let trapped = Cell::new(false);
        let said = self.said;
        self.keep_running(events, None, |view, at, _, _| {
            let step = toward_stairs(view, at, view.focus(), way)?;
            let onto_trap = view.trap(at.step(step)).is_some();
            trapped.set(onto_trap);
            (!onto_trap).then_some(step)
        });
        if trapped.get() && self.said == said {
            self.say(TRAP_IN_THE_WAY);
        }
    }
}
