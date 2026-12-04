//! Branching growth (#2687; docs/design/level-generators.md §3.5): open ground grown one cell at
//! a time from a few seeds, each new cell drawn from the frontier (the closed cells beside the
//! open ones, 4-adjacent) by weight, read from the open cells within two steps of it (its 5×5
//! block): two at most, the cell straight ahead of a branch's tip, weighs [`Branching::tip`];
//! three or four, a turn or a fork at a tip, weighs 1; more, a cell beside a passage or near
//! another branch, weighs nothing, as does any cell with more than two open cells among its eight
//! neighbours (so never the fourth of a 2×2 square). Every passage stays one wide, branches keep
//! rock between them and fork at their tips: thin, forking, coral-like caves with many dead ends.
//!
//! Every draw adds exactly one cell (a seed is drawn among the closed cells, a growth cell by
//! weight over the frontier): no rejection loop, so a cave of `n` cells costs `n` draws. The
//! weights sit in a Fenwick tree over the cells in row order, so a draw and the update after it
//! cost a logarithm of the area. Integers only; ties cannot arise.
//!
//! The caves' `growth = "branching"` uses it (`caves.rs`); it works on a grid of its own so a
//! smaller pocket can grow with it too.

use crate::geom::{Dir, Pos};
use crate::grid::Grid;

/// How a branching growth weighs its frontier.
#[derive(Clone, Copy, Debug)]
pub(super) struct Branching {
    /// The weight of the cell straight ahead of a branch's tip; a turn or a fork weighs 1.
    pub tip: u32,
}

/// Opens `count` seeds among the cells `can_open` accepts and `open` does not yet hold, each one
/// draw (`draw(n)` is uniform in `0..n`) over those cells in row order. Returns how many it
/// opened: fewer only when the cells run out.
pub(super) fn seed(
    open: &mut Grid<bool>,
    can_open: impl Fn(Pos) -> bool,
    count: usize,
    mut draw: impl FnMut(u32) -> u32,
) -> usize {
    let mut free: Vec<Pos> = open
        .iter()
        .filter(|(p, o)| !**o && can_open(*p))
        .map(|(p, _)| p)
        .collect();
    let mut opened = 0;
    while opened < count && !free.is_empty() {
        let p = free.remove(draw(free.len() as u32) as usize);
        open.set(p, true);
        opened += 1;
    }
    opened
}

/// Grows `open` by up to `cells` cells among those `can_open` accepts, one draw each. Returns
/// how many it added: fewer only when the frontier weighs nothing.
pub(super) fn grow(
    open: &mut Grid<bool>,
    can_open: impl Fn(Pos) -> bool,
    cells: usize,
    how: Branching,
    mut draw: impl FnMut(u32) -> u32,
) -> usize {
    let (w, h) = (open.width(), open.height());
    let index = |p: Pos| (p.y * w + p.x) as usize;
    let weight = |open: &Grid<bool>, p: Pos| -> u32 {
        if open.get(p) != Some(&false) || !can_open(p) {
            return 0;
        }
        let is_open = |q: Pos| open.get(q) == Some(&true);
        if !super::CARDINALS.iter().any(|d| is_open(p.step(*d))) {
            return 0;
        }
        // Two open cells among the eight about it at most: never the fourth cell of a 2×2
        // square, so a passage stays one wide.
        if Dir::ALL.iter().filter(|d| is_open(p.step(**d))).count() > 2 {
            return 0;
        }
        // The open cells within two steps: a tip running on sees its last two, a cell beside it
        // three, and one near another branch more, so branches keep their rock between them.
        let near = (-2..=2)
            .flat_map(|dy| (-2..=2).map(move |dx| Pos::new(p.x + dx, p.y + dy)))
            .filter(|q| is_open(*q))
            .count();
        match near {
            0..=2 => how.tip,
            3 | 4 => 1,
            _ => 0,
        }
    };
    let mut weights: Vec<u32> = open.iter().map(|(p, _)| weight(open, p)).collect();
    let mut tree = Fenwick::new(&weights);
    let mut added = 0;
    while added < cells {
        let total = tree.total();
        if total == 0 {
            break;
        }
        let i = tree.find(draw(total));
        let p = Pos::new(i as i32 % w, i as i32 / w);
        open.set(p, true);
        added += 1;
        // A weight reads the cells within two steps, so those are the ones that change.
        let around = (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| Pos::new(p.x + dx, p.y + dy)));
        for q in around {
            if q.x < 0 || q.y < 0 || q.x >= w || q.y >= h {
                continue;
            }
            let new = weight(open, q);
            let old = &mut weights[index(q)];
            if new != *old {
                tree.add(index(q), i64::from(new) - i64::from(*old));
                *old = new;
            }
        }
    }
    added
}

/// Sums of weights over prefixes of the cells, for a weighted draw in a logarithm of the count.
struct Fenwick {
    tree: Vec<u32>,
}

impl Fenwick {
    fn new(weights: &[u32]) -> Self {
        let mut tree = vec![0; weights.len() + 1];
        for (i, w) in weights.iter().enumerate() {
            let j = i + 1;
            tree[j] += w;
            let up = j + j.isolate_lowest_one();
            if up < tree.len() {
                tree[up] += tree[j];
            }
        }
        Self { tree }
    }

    fn add(&mut self, i: usize, delta: i64) {
        let mut j = i + 1;
        while j < self.tree.len() {
            self.tree[j] = (i64::from(self.tree[j]) + delta) as u32;
            j += j.isolate_lowest_one();
        }
    }

    fn total(&self) -> u32 {
        let mut j = self.tree.len() - 1;
        let mut sum = 0;
        while j > 0 {
            sum += self.tree[j];
            j -= j.isolate_lowest_one();
        }
        sum
    }

    /// The index whose weight `target` falls in (`target` below the total).
    fn find(&self, mut target: u32) -> usize {
        let mut pos = 0;
        let mut step = (self.tree.len() - 1).next_power_of_two();
        while step > 0 {
            let next = pos + step;
            if next < self.tree.len() && self.tree[next] <= target {
                target -= self.tree[next];
                pos = next;
            }
            step /= 2;
        }
        pos
    }
}
