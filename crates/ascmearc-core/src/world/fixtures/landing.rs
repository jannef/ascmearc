//! Where a random landing may come down (#2644): only on a cell one can walk to from where the
//! level is entered ([`arrival`]: its `<`, else its arrival point, else its first staircase), so
//! no teleport, blink, or fall ever leaves anyone walled in, inside a sealed room (a greater
//! treasure room before its breach is broken) or anywhere else cut off. The game never
//! softlocks the win.
//!
//! [`on_foot`] is the one flood both rules share, 8-way like a step, from the arrival through
//! the cells a caller lets it pass:
//!
//! - a **teleport** ([`World::teleport`]: a trap, a potion of blinking, a mishap, a warp, a rod)
//!   and the **Blink** spell pass walkable cells and every door, closed or locked or not yet
//!   found, as a generated level's check does (`mapgen/connect.rs`): a locked door kicks open
//!   and a secret one is searched for, from either side ([`World::foot_reach`]);
//! - a **fall** through a collapsing floor passes walkable cells and unlocked doors only
//!   (`collapse.rs`), so it never lands inside a vault behind a locked or secret door.
//!
//! The same flood keeps an arrival off the far side of a wall: when the cells about the stairs are
//! taken, the player, an ally, a companion, or a familiar is set down on the nearest free cell one
//! could walk to from there (`travel.rs::free_cell_within`), never inside a sealed room beside
//! them.
//!
//! Each flood keeps to the level's margin (`world/turn/focus.rs`): the whole of a dense level, a
//! world's anchor widened by H, so a landing never moves the anchor and never reads the world.
//!
//! It is flooded afresh at each landing: teleports are rare, and the level changes between them
//! (a breach broken, a door found). Nothing here draws.

use crate::content::{Content, StairsDir};
use crate::geom::{Dir, Pos};
use crate::grid::Window;
use crate::light::Area;
use crate::world::{LevelState, World};

/// Where `level` is entered: its first `<`, else its arrival point, else its first staircase.
pub(super) fn arrival(level: &LevelState) -> Option<Pos> {
    let up = level.record.stairs.iter().find(|s| s.dir == StairsDir::Up);
    up.map(|s| s.pos)
        .or(level.start)
        .or_else(|| level.record.stairs.first().map(|s| s.pos))
}

/// The cells of `level` reached from `from` (always included) in 8-way steps through the cells
/// where `passable` holds, within `bound` (`world/turn/focus.rs`: the whole of a dense level).
pub(super) fn on_foot(
    level: &LevelState,
    from: Pos,
    bound: Area,
    passable: impl Fn(Pos) -> bool,
) -> Window<bool> {
    let mut seen = level.marks(bound);
    if !bound.contains(from) {
        return seen;
    }
    seen[from] = true;
    let mut next = vec![from];
    while let Some(p) = next.pop() {
        for dir in Dir::ALL {
            let q = p.step(dir);
            if bound.contains(q) && !seen[q] && passable(q) {
                seen[q] = true;
                next.push(q);
            }
        }
    }
    seen
}

/// Whether a teleport's flood passes `p` of `level`: walkable, or a door (closed, locked, or
/// still secret).
fn teleport_passes(level: &LevelState, content: &Content, p: Pos) -> bool {
    level.is_walkable(content, p) || level.is_door(content, p) || level.secrets.contains_key(&p)
}

/// The cells of `level` one walks to from `from` as a teleport's flood passes them (walkable
/// cells and every door), within the level's margin ([`LevelState::margin`]: the whole of a
/// dense level): where an arrival's free cell may be (`travel.rs::free_cell_within`).
pub(in crate::world) fn walk_from(
    level: &LevelState,
    content: &Content,
    from: Pos,
) -> Window<bool> {
    on_foot(level, from, level.margin(), |p| {
        teleport_passes(level, content, p)
    })
}

impl World {
    /// The cells of the current level a teleport or a blink may land on for how they lie (module
    /// docs): reached on foot from the level's [`arrival`] (a local area's and the overworld's is
    /// their `start`). A level with none, and a world (whose way in is anywhere), floods from
    /// `fallback`, where the one moved stands. Only within the level's margin
    /// ([`LevelState::margin`], `world/turn/focus.rs`): the whole of a dense level.
    pub(in crate::world) fn foot_reach(&self, fallback: Pos) -> Window<bool> {
        let level = self.state.current();
        let from = match level.anchor {
            Some(_) => fallback,
            None => arrival(level).unwrap_or(fallback),
        };
        walk_from(level, &self.content, from)
    }
}
