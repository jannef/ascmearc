//! Arriving opposite where you left (docs/design/level-generators.md §7.3): walk off an outdoor
//! area by one of its four straight sides, step the same way on the overworld, and `>` there
//! arrives on the opposite side of the next area at the same place along it.
//!
//! Leaving by an edge (`travel.rs::leave_by_edge`) records the side and the offset along it as
//! `WorldState::edge_exit`, after the level change's clear. The next action keeps it only if it
//! is one step on the overworld that same way ([`World::step_keeps_edge_exit`]); `>` in the cell
//! stepped into then reads it ([`arrival_across`]); any other action, a second step, or
//! any other level change drops it. `overworld_step` is left as it was: the encounters read it.

use crate::action::Action;
use crate::content::Content;
use crate::geom::{Dir, Pos};
use crate::mapgen::local::arrival_opposite;
use crate::world::{LevelState, Spent, World};

/// The side (N, E, S, or W) of a `width`×`height` level that a step onto `to`, off the map,
/// walks off, and how far along it (from its west or north end); none for a step off a corner.
pub(super) fn side_left((width, height): (i32, i32), to: Pos) -> Option<(Dir, i32)> {
    let out_x = to.x < 0 || to.x >= width;
    let out_y = to.y < 0 || to.y >= height;
    match (out_x, out_y) {
        (true, false) => Some((if to.x < 0 { Dir::W } else { Dir::E }, to.y)),
        (false, true) => Some((if to.y < 0 { Dir::N } else { Dir::S }, to.x)),
        _ => None,
    }
}

impl World {
    /// A step `dir` was taken (on the overworld if `overworld`): the edge exit stays only if it
    /// is the first step since the player left an area by that side.
    pub(super) fn step_keeps_edge_exit(&mut self, dir: Dir, overworld: bool) {
        let first = self.state.overworld_step.is_none();
        let left = self.state.edge_exit.take();
        self.state.edge_exit = left.filter(|(side, _)| overworld && first && *side == dir);
    }

    /// Any action but a step or `>` that did something drops the edge exit.
    pub(in crate::world) fn drop_edge_exit_after(&mut self, action: &Action, spent: &Spent) {
        let kept = matches!(action, Action::Move(_) | Action::Run(_) | Action::Descend);
        if !kept && !matches!(spent, Spent::Nothing) {
            self.state.edge_exit = None;
        }
    }
}

/// Where `>` arrives in `level`, just entered by stepping `step` onto its cell, for a player who
/// left an area by `exit` (the edge exit taken from the state): when the step went that same
/// way, the opposite side at the same offset, or the nearest walkable rim cell there joined to
/// the inside; else none (the usual arrival).
pub(super) fn arrival_across(
    content: &Content,
    level: &LevelState,
    exit: Option<(Dir, i32)>,
    step: Option<Dir>,
) -> Option<Pos> {
    let (side, offset) = exit?;
    if step != Some(side) {
        return None;
    }
    arrival_opposite(
        level.terrain.dense()?,
        content,
        (side.opposite(), offset),
        level.start,
    )
}
