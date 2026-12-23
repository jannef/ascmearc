//! Searches over the cells of a grid, each given its size and a closure that says which cells may be
//! entered: flood fills, walks, and the cheapest path. All of them are deterministic: ties go to
//! the first found.

use crate::{CARDINALS, Dir, Grid, Pos};
use alloc::collections::{BinaryHeap, VecDeque};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

/// Cells 4-connected to one of `from` through cells where `passable` holds (those of `from`
/// included that are passable). Stricter than what one who also steps diagonally needs: right for
/// what must be reached, wrong for what must not be ([`reach`]).
pub fn flood(
    width: i32,
    height: i32,
    from: impl IntoIterator<Item = Pos>,
    passable: impl Fn(Pos) -> bool,
) -> Grid<bool> {
    let mut seen = Grid::new(width, height, false);
    spread(&mut seen, from, passable, &CARDINALS);
    seen
}

/// [`flood`], 8-connected: a diagonal between two walls is a way too. What a check that something
/// must *not* be reached floods with.
pub fn reach(
    width: i32,
    height: i32,
    from: impl IntoIterator<Item = Pos>,
    passable: impl Fn(Pos) -> bool,
) -> Grid<bool> {
    let mut seen = Grid::new(width, height, false);
    spread(&mut seen, from, passable, &Dir::ALL);
    seen
}

/// Adds to `seen` the cells joined to `from` by steps of `dirs` through cells not in it yet where
/// `passable` holds. Returns those it added, nearest first.
pub fn spread(
    seen: &mut Grid<bool>,
    from: impl IntoIterator<Item = Pos>,
    passable: impl Fn(Pos) -> bool,
    dirs: &[Dir],
) -> Vec<Pos> {
    let mut found = Vec::new();
    let mut enter = |p: Pos, found: &mut Vec<Pos>| {
        if let Some(seen @ false) = seen.get_mut(p)
            && passable(p)
        {
            *seen = true;
            found.push(p);
        }
    };
    for p in from {
        enter(p, &mut found);
    }
    let mut next = 0;
    while let Some(&p) = found.get(next) {
        next += 1;
        for &dir in dirs {
            enter(p.step(dir), &mut found);
        }
    }
    found
}

/// The pieces the cells where `inside` holds fall into, joined by steps of `dirs`: in the order of
/// their first cells row by row, each piece's cells nearest its first one first.
pub fn pieces(
    width: i32,
    height: i32,
    inside: impl Fn(Pos) -> bool,
    dirs: &[Dir],
) -> Vec<Vec<Pos>> {
    let mut seen = Grid::new(width, height, false);
    (0..height)
        .flat_map(|y| (0..width).map(move |x| Pos::new(x, y)))
        .map(|p| spread(&mut seen, [p], &inside, dirs))
        .filter(|cells| !cells.is_empty())
        .collect()
}

/// Breadth-first step counts from the nearest of `from` over passable cells (4-connected);
/// `u32::MAX` where unreachable.
pub fn distances(
    width: i32,
    height: i32,
    from: impl IntoIterator<Item = Pos>,
    passable: impl Fn(Pos) -> bool,
) -> Grid<u32> {
    breadth_first(width, height, from, passable, &CARDINALS)
}

/// Walking steps from the nearest of `from` over passable cells, eight ways: a diagonal is
/// one step (so on open floor it is the Chebyshev distance, round walls more); `u32::MAX` where
/// unreachable.
pub fn walks(
    width: i32,
    height: i32,
    from: impl IntoIterator<Item = Pos>,
    passable: impl Fn(Pos) -> bool,
) -> Grid<u32> {
    breadth_first(width, height, from, passable, &Dir::ALL)
}

fn breadth_first(
    width: i32,
    height: i32,
    from: impl IntoIterator<Item = Pos>,
    passable: impl Fn(Pos) -> bool,
    dirs: &[Dir],
) -> Grid<u32> {
    let mut dist = Grid::new(width, height, u32::MAX);
    let mut queue = VecDeque::new();
    for p in from {
        if dist.get(p) == Some(&u32::MAX) && passable(p) {
            dist[p] = 0;
            queue.push_back(p);
        }
    }
    while let Some(p) = queue.pop_front() {
        let d = dist[p];
        for &dir in dirs {
            let q = p.step(dir);
            if dist.get(q) == Some(&u32::MAX) && passable(q) {
                dist[q] = d + 1;
                queue.push_back(q);
            }
        }
    }
    dist
}

/// The longest walk in `dist` (from [`walks`] or [`distances`]), or `None` when nothing is reached.
pub fn longest(dist: &Grid<u32>) -> Option<u32> {
    (dist.cells().iter())
        .filter(|d| **d != u32::MAX)
        .max()
        .copied()
}

/// The cells `from` to `to` steps away in `dist` (from [`walks`] or [`distances`]), inclusive, in row order,
/// so a draw among them is deterministic. Unreached cells are never in it.
pub fn band(dist: &Grid<u32>, from: u32, to: u32) -> Vec<Pos> {
    (dist.iter())
        .filter(|(_, d)| **d != u32::MAX && (from..=to).contains(*d))
        .map(|(p, _)| p)
        .collect()
}

/// The cells in the farthest `share` (a fraction, `(numerator, denominator)`) of the longest walk
/// in `dist`, in row order: with `(1, 3)`, those at least two thirds of it away. `(0, 1)` gives
/// the cells the longest walk ends on. Empty when nothing is reached.
pub fn farthest(dist: &Grid<u32>, (num, den): (u32, u32)) -> Vec<Pos> {
    let Some(most) = longest(dist) else {
        return Vec::new();
    };
    band(dist, most - most * num / den, most)
}

/// The longest walk ([`walks`]) of a floor, as two walks find it: from the cell farthest from `from` (the first
/// in row order), the farthest it reaches. Exact where the ways form no loop, never more than the
/// true longest; 0 when `from` is not passable.
pub fn longest_walk(width: i32, height: i32, from: Pos, passable: impl Fn(Pos) -> bool) -> u32 {
    let Some(&end) = farthest(&walks(width, height, [from], &passable), (0, 1)).first() else {
        return 0;
    };
    longest(&walks(width, height, [end], &passable)).unwrap_or(0)
}

/// The cheapest 4-connected path from one of `starts` (each with an initial cost) to a cell where
/// `is_goal` holds, as cells from start to goal inclusive. `cost(p)` is the price of entering `p`
/// (`None` where digging is forbidden; starts must be enterable too) and every change of direction
/// adds `turn`, so paths run straight with few bends. Ties break by insertion order, so the result
/// is deterministic.
pub fn cheapest_path(
    width: i32,
    height: i32,
    starts: &[(Pos, u32)],
    cost: impl Fn(Pos) -> Option<u32>,
    is_goal: impl Fn(Pos) -> bool,
    turn: u32,
) -> Option<Vec<Pos>> {
    cheapest_path_out(width, height, (starts, None), cost, is_goal, turn)
}

/// [`cheapest_path`], leaving every start the way `out`: to leave it any other way is a bend.
pub fn cheapest_path_out(
    width: i32,
    height: i32,
    (starts, out): (&[(Pos, u32)], Option<Dir>),
    cost: impl Fn(Pos) -> Option<u32>,
    is_goal: impl Fn(Pos) -> bool,
    turn: u32,
) -> Option<Vec<Pos>> {
    let first = CARDINALS.iter().position(|d| Some(*d) == out).unwrap_or(4);
    // State: cell × the direction we entered it by (4 = a start, no direction yet).
    const DIRS: usize = 5;
    let cells = (width.max(0) * height.max(0)) as usize;
    let index = |p: Pos| (p.y * width + p.x) as usize;
    let pos_of = |cell: usize| Pos::new(cell as i32 % width, cell as i32 / width);
    let in_bounds = |p: Pos| p.x >= 0 && p.y >= 0 && p.x < width && p.y < height;
    let mut best = vec![u32::MAX; cells * DIRS];
    let mut parent = vec![usize::MAX; cells * DIRS];
    let mut heap = BinaryHeap::new();
    let mut seq: u64 = 0;
    for &(p, initial) in starts {
        if !in_bounds(p) || cost(p).is_none() {
            continue;
        }
        let s = index(p) * DIRS + first;
        if initial < best[s] {
            best[s] = initial;
            heap.push(Reverse((initial, seq, s)));
            seq += 1;
        }
    }
    while let Some(Reverse((c, _, s))) = heap.pop() {
        if c > best[s] {
            continue;
        }
        let (cell, from_dir) = (s / DIRS, s % DIRS);
        let p = pos_of(cell);
        if is_goal(p) {
            let mut path = vec![p];
            let mut at = s;
            while parent[at] != usize::MAX {
                at = parent[at];
                path.push(pos_of(at / DIRS));
            }
            path.reverse();
            return Some(path);
        }
        for (d, dir) in CARDINALS.iter().enumerate() {
            let q = p.step(*dir);
            if !in_bounds(q) {
                continue;
            }
            let Some(step) = cost(q) else { continue };
            let bend = if from_dir != 4 && from_dir != d {
                turn
            } else {
                0
            };
            let next = c.saturating_add(step).saturating_add(bend);
            let t = index(q) * DIRS + d;
            if next < best[t] {
                best[t] = next;
                parent[t] = s;
                heap.push(Reverse((next, seq, t)));
                seq += 1;
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cheapest_path_prefers_straight_lines_and_respects_walls() {
        // A wall at x = 5 except a gap at y = 8.
        let cost = |p: Pos| (p.x != 5 || p.y == 8).then_some(1);
        let path = cheapest_path(
            10,
            10,
            &[(Pos::new(1, 1), 0)],
            cost,
            |p| p == Pos::new(8, 1),
            3,
        )
        .expect("a path through the gap");
        assert_eq!(path.first(), Some(&Pos::new(1, 1)));
        assert_eq!(path.last(), Some(&Pos::new(8, 1)));
        assert!(path.contains(&Pos::new(5, 8)));
        for pair in path.windows(2) {
            assert_eq!(pair[0].dist2(pair[1]), 1, "4-connected steps");
        }
        let blocked = |p: Pos| (p.x != 5).then_some(1);
        assert!(cheapest_path(10, 10, &[(Pos::new(1, 1), 0)], blocked, |p| p.x == 8, 3).is_none());
    }

    /// A start that leaves a way pays for a bend out of it, as for any other.
    #[test]
    fn a_path_leaves_its_start_the_way_out() {
        let second = |out| {
            let starts = [(Pos::new(1, 1), 0)];
            let goal = |p| p == Pos::new(4, 3);
            let path = cheapest_path_out(6, 6, (&starts, Some(out)), |_| Some(1), goal, 5);
            path.expect("open ground")[1]
        };
        assert_eq!(second(Dir::E), Pos::new(2, 1));
        assert_eq!(second(Dir::S), Pos::new(1, 2));
    }

    #[test]
    fn flood_and_distances_agree() {
        let passable = |p: Pos| p.y != 2;
        let seen = flood(4, 4, [Pos::new(0, 0)], passable);
        let dist = distances(4, 4, [Pos::new(0, 0)], passable);
        for (p, s) in seen.iter() {
            assert_eq!(*s, dist[p] != u32::MAX, "{p}");
        }
        assert_eq!(dist[Pos::new(3, 1)], 4);
        assert!(!seen[Pos::new(0, 3)]);
    }

    #[test]
    fn steps_count_from_the_nearest_start() {
        let ends = [Pos::new(0, 0), Pos::new(4, 0)];
        assert_eq!(distances(5, 1, ends, |_| true).cells(), [0, 1, 2, 1, 0]);
    }

    #[test]
    fn pieces_come_by_their_first_cells() {
        let dark = |p: Pos| (p.x + p.y) % 2 == 0;
        let squares = [(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)].map(|(x, y)| vec![Pos::new(x, y)]);
        assert_eq!(pieces(3, 3, dark, &CARDINALS), squares);
        let whole = pieces(3, 3, dark, &Dir::ALL);
        assert_eq!((whole.len(), whole[0].len()), (1, 5));
    }

    #[test]
    fn walks_go_eight_ways_round_walls() {
        // Open floor: a diagonal is one step, as a creature moves.
        let open = walks(9, 9, [Pos::new(4, 4)], |_| true);
        assert_eq!(open[Pos::new(0, 0)], 4);
        assert_eq!(open[Pos::new(8, 1)], 4);
        // A wall across x = 2 but its bottom cell: the walk goes round it.
        let wall = walks(5, 5, [Pos::new(0, 0)], |p| p.x != 2 || p.y == 4);
        assert_eq!(wall[Pos::new(4, 0)], 8);
        assert_eq!(
            distances(5, 5, [Pos::new(0, 0)], |p| p.x != 2 || p.y == 4)[Pos::new(4, 0)],
            12
        );
    }

    #[test]
    fn band_and_farthest_take_cells_in_row_order() {
        // A corridor 4 cells long, a wall at its end.
        let dist = distances(5, 1, [Pos::new(0, 0)], |p| p.x != 4);
        assert_eq!(longest(&dist), Some(3));
        assert_eq!(band(&dist, 1, 2), vec![Pos::new(1, 0), Pos::new(2, 0)]);
        // The farthest third of a walk of 3 steps: 2 steps and more.
        assert_eq!(
            farthest(&dist, (1, 3)),
            vec![Pos::new(2, 0), Pos::new(3, 0)]
        );
        assert_eq!(farthest(&dist, (0, 1)), vec![Pos::new(3, 0)]);
        let none = distances(2, 1, [Pos::new(0, 0)], |_| false);
        assert_eq!(longest(&none), None);
        assert!(farthest(&none, (1, 3)).is_empty());
    }

    #[test]
    fn the_longest_walk_is_found_from_anywhere() {
        // An L: 5 cells along the top, 4 down the right; from its corner the longest walk is
        // still end to end, 6 steps with the diagonal round the corner.
        let l = |p: Pos| p.y == 0 || p.x == 4;
        assert_eq!(longest_walk(5, 4, Pos::new(4, 0), l), 6);
        assert_eq!(longest_walk(5, 4, Pos::new(1, 1), l), 0);
    }
}
