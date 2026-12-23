//! Branching growth (`growth.rs`): a draw for every cell added, passages one wide.

use super::growth::{self, Branching};
use super::*;

/// A grid of `w`×`h` grown from cells of its middle row by `cells` cells, and the draws it took.
fn grown(w: i32, h: i32, seeds: i32, cells: usize, seed: u64) -> (Grid<bool>, usize) {
    let mut open = Grid::new(w, h, false);
    for i in 1..=seeds {
        open.set(Pos::new(i * w / (seeds + 1), h / 2), true);
    }
    let inner = |p: Pos| p.x > 0 && p.y > 0 && p.x < w - 1 && p.y < h - 1;
    let mut rng = crate::rng::Rng::stream(seed, "growth_tests");
    let mut draws = 0;
    let added = growth::grow(&mut open, inner, cells, Branching { tip: 6 }, |n| {
        draws += 1;
        rng.below(n)
    });
    assert_eq!(added, cells, "room to grow");
    (open, draws)
}

#[test]
fn a_draw_for_every_cell_added() {
    for seed in 0..8 {
        let (open, draws) = grown(80, 40, 3, 700, seed);
        let cells = open.cells().iter().filter(|o| **o).count();
        assert_eq!((draws, cells), (700, 703), "seed {seed}");
    }
}

#[test]
fn passages_stay_one_wide_and_inside() {
    let (open, _) = grown(80, 40, 4, 700, 3);
    for (p, o) in open.iter() {
        let edge = p.x == 0 || p.y == 0 || p.x == 79 || p.y == 39;
        assert!(!(*o && edge), "{p} on the edge");
        let square = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .all(|(dx, dy)| open.get(Pos::new(p.x + dx, p.y + dy)) == Some(&true));
        assert!(!square, "a 2×2 square at {p}");
    }
}

#[test]
fn a_cave_with_no_frontier_stops() {
    // A seed in a 3×3 pocket: at most 7 of its 9 cells hold no 2×2 square, and then it stops.
    let mut open = Grid::new(5, 5, false);
    open.set(Pos::new(2, 2), true);
    let pocket = |p: Pos| (1..=3).contains(&p.x) && (1..=3).contains(&p.y);
    let added = growth::grow(&mut open, pocket, 50, Branching { tip: 6 }, |n| n - 1);
    assert!(added <= 6, "{added}");
}
