//! Loops that cut a detour (#2684, docs/design/level-generators.md §2.5): a wall is opened only
//! where two places are close through it and far apart on foot, so every loop shortens a real
//! walk, which is what fleeing and flanking need.
//!
//! Each round walks the floor from three landmarks: the `<`, the cell farthest from it, and the
//! cell farthest from both. For two cells `a`, `b` and a landmark `L`, `|d(L,a) − d(L,b)|` never
//! exceeds the true walk between them, so the largest of the three is a safe *least* walk. The
//! candidates are one rock cell, or up to `reach` in a row (a room's wall and the rock beyond it:
//! two), with walkable ground on both sides along a straight line, nothing stamped, no special
//! room; each scores its least walk less the walk
//! through the opening. The best candidate opens if it scores at least `min_detour` percent of
//! the floor's longest walk (ties to the first in row order), at least `gap` steps from the last
//! opening; then the floor is walked again, up to `most` times. What an opening is (a door, a
//! bored squeeze) is the kind's choice. The pass draws nothing of its own: the kind's `cut` may
//! draw from the floor's map stream, in the order the loops open.

use super::Canvas;
use super::connect::{farthest, longest, walks};
use crate::content::Loops;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;

/// An opened loop: its cells (one or more, in a row along `dir`), from the side it was entered
/// from to the other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Opening {
    pub cells: Vec<Pos>,
    pub dir: Dir,
}

impl Opening {
    /// The walkable cells either side: before the first cell and after the last.
    pub fn sides(&self) -> (Pos, Pos) {
        let last = *self.cells.last().expect("a cell");
        (self.cells[0].step(self.dir.opposite()), last.step(self.dir))
    }
}

/// Opens up to `p.most` loops on the floor walked from `from` (the `<`), each where `fits` allows
/// it, by `cut`; the openings in the order made.
pub(super) fn open(
    canvas: &mut Canvas,
    from: Pos,
    p: &Loops,
    fits: impl Fn(&Canvas, &Opening) -> bool,
    mut cut: impl FnMut(&mut Canvas, &Opening),
) -> Vec<Opening> {
    let mut opened: Vec<Opening> = Vec::new();
    for _ in 0..p.most {
        let Some(best) = best(canvas, from, p, opened.last(), &fits) else {
            break;
        };
        cut(canvas, &best);
        opened.push(best);
    }
    opened
}

/// The best opening on the floor as it is now, if one cuts detour enough.
fn best(
    canvas: &Canvas,
    from: Pos,
    p: &Loops,
    last: Option<&Opening>,
    fits: &impl Fn(&Canvas, &Opening) -> bool,
) -> Option<Opening> {
    let (w, h) = (canvas.width(), canvas.height());
    let passable = |q: Pos| canvas.is_passable(q);
    let first = walks(w, h, from, passable);
    let second = walks(w, h, *farthest(&first, (0, 1)).first()?, passable);
    let most = longest(&second)?;
    let both = (first.cells().iter().zip(second.cells())).map(|(a, b)| *a.min(b));
    let both = Grid::from_vec(w, h, both.collect());
    let third = walks(w, h, *farthest(&both, (0, 1)).first()?, passable);
    let landmarks = [&first, &second, &third];
    let near = last.map(|o| walks(w, h, o.cells[0], passable));
    let least = most * p.min_detour / 100;
    let mut best: Option<(u32, Opening)> = None;
    for cell in canvas.cells() {
        for dir in [Dir::E, Dir::S] {
            let mut cells = Vec::new();
            for len in 1..=p.reach {
                let next = cells.last().map_or(cell, |q: &Pos| q.step(dir));
                if !solid(canvas, next) {
                    break;
                }
                cells.push(next);
                let o = Opening {
                    cells: cells.clone(),
                    dir,
                };
                let (a, b) = o.sides();
                if !canvas.is_walkable(a)
                    || !canvas.is_walkable(b)
                    || first[a] == u32::MAX
                    || first[b] == u32::MAX
                {
                    continue;
                }
                if near.as_ref().is_some_and(|n| n[a].min(n[b]) < p.gap) {
                    continue;
                }
                let apart = (landmarks.iter()).map(|d| d[a].abs_diff(d[b])).max();
                let detour = apart.unwrap_or(0).saturating_sub(len + 1);
                if detour >= least.max(1)
                    && best.as_ref().is_none_or(|(s, _)| detour > *s)
                    && fits(canvas, &o)
                {
                    best = Some((detour, o));
                }
            }
        }
    }
    best.map(|(_, o)| o)
}

/// Rock a loop may open: inside the map's rim, not stamped, on no special room.
fn solid(canvas: &Canvas, q: Pos) -> bool {
    canvas.is_inner(q)
        && canvas.is_rock(q)
        && !canvas.is_stamped(q)
        && !canvas.rooms.iter().any(|r| r.contains(q))
}

#[cfg(test)]
#[path = "loops_tests.rs"]
pub(super) mod tests;
