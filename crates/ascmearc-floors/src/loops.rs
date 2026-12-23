//! Loops that cut a detour: a wall is opened only where two places are close through it and far
//! apart on foot, so every loop shortens a real walk, which is what fleeing and flanking need.
//!
//! [`best`] walks the floor from three landmarks: the start, the cell farthest from it, and the
//! cell farthest from both. For two cells `a`, `b` and a landmark `L`, `|d(L,a) − d(L,b)|` never
//! exceeds the true walk between them, so the largest of the three is a safe *least* walk. The
//! candidates are one cell of rock, or up to `reach` in a row, with ground on both sides along a
//! straight line; each scores its least walk less the walk through the opening. The best one is
//! given if it scores at least `min_detour` percent of the floor's longest walk (ties to the first
//! in row order), at least `gap` steps from the last opening. The caller opens it, as a door or a
//! plain gap, and asks again on the floor as it then is, up to `most` times. Nothing is drawn.

use crate::search::{farthest, longest, walks};
use crate::{Dir, Grid, Pos, Rect};
use alloc::vec::Vec;

/// How many loops a floor gets, and what each must save.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Loops {
    /// The most loops a floor opens (the caller counts them).
    pub most: u32,
    /// A loop opens only where it cuts at least this percent of the floor's longest walk from a
    /// walk between its two sides.
    pub min_detour: u32,
    /// Steps on foot at least from the loop opened before.
    pub gap: u32,
    /// The most rock cells in a row an opening crosses (room walls included).
    pub reach: u32,
}

/// An opened loop: its cells (one or more, in a row along `dir`), from the side it was entered
/// from to the other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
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

/// The best opening `fits` allows on the floor of `w` by `h` as it is now, walked from `from`, if one
/// cuts detour enough; `last` is the one opened before. Of a cell, `passable` says whether a walk
/// goes through it, `side` whether an opening may start or end beside it, and `solid` whether it is
/// rock an opening may cross.
pub fn best(
    (w, h): (i32, i32),
    from: Pos,
    (p, last): (&Loops, Option<&Opening>),
    (passable, side, solid): (
        impl Fn(Pos) -> bool,
        impl Fn(Pos) -> bool,
        impl Fn(Pos) -> bool,
    ),
    fits: impl Fn(&Opening) -> bool,
) -> Option<Opening> {
    let first = walks(w, h, [from], &passable);
    let second = walks(w, h, [*farthest(&first, (0, 1)).first()?], &passable);
    let most = longest(&second)?;
    let both = (first.cells().iter().zip(second.cells())).map(|(a, b)| *a.min(b));
    let both = Grid::from_vec(w, h, both.collect());
    let third = walks(w, h, [*farthest(&both, (0, 1)).first()?], &passable);
    let landmarks = [&first, &second, &third];
    let near = last.map(|o| walks(w, h, [o.cells[0]], &passable));
    let least = most * p.min_detour / 100;
    let mut best: Option<(u32, Opening)> = None;
    for cell in Rect::new(0, 0, w, h).cells() {
        for dir in [Dir::E, Dir::S] {
            let a = cell.step(dir.opposite());
            if !side(a) || first[a] == u32::MAX {
                continue;
            }
            let mut last = cell;
            for len in 1..=p.reach {
                if !solid(last) {
                    break;
                }
                let b = last.step(dir);
                last = b;
                if !side(b)
                    || first[b] == u32::MAX
                    || near.as_ref().is_some_and(|n| n[a].min(n[b]) < p.gap)
                {
                    continue;
                }
                let apart = (landmarks.iter()).map(|d| d[a].abs_diff(d[b])).max();
                let detour = apart.unwrap_or(0).saturating_sub(len + 1);
                if detour < least.max(1) || best.as_ref().is_some_and(|(s, _)| detour <= *s) {
                    continue;
                }
                let row = core::iter::successors(Some(cell), |q| Some(q.step(dir)));
                let cells = row.take(len as usize).collect();
                let o = Opening { cells, dir };
                if fits(&o) {
                    best = Some((detour, o));
                }
            }
        }
    }
    best.map(|(_, o)| o)
}
