//! The outdoor generators' noise (`ascmearc_floors::noise`) over the whole world.
//!
//! A **world field** ([`World::field`]) takes its lattice values from a hash of the run seed, the
//! field's name, and the lattice point's world coordinates ([`crate::rng::lattice`]), never from
//! a square's stream: a cell `(x, y)` of the square of overworld cell `(cx, cy)` samples at `(cx ×
//! 120 + x, cy × 120 + y)` (`SIZE`), so two squares side by side read one unbroken field (a tree line or a
//! crag line runs across their edge by itself).

use crate::geom::Pos;
use crate::grid::Grid;
use crate::rng::Lattice;
use ascmearc_floors::noise::{Octave, sum};
use std::ops::Range;

pub(in crate::mapgen) use ascmearc_floors::noise::MAX;

/// Where a square lies in the world: the run seed and the world coordinates of its top-left
/// cell (the overworld cell `(cx, cy)`'s square starts at `(cx × 120, cy × 120)`, `SIZE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::mapgen) struct World {
    pub seed: u64,
    pub origin: Pos,
}

impl World {
    /// The world cell of the square's cell `p`.
    pub fn cell(self, p: Pos) -> (i32, i32) {
        (self.origin.x + p.x, self.origin.y + p.y)
    }

    /// A hash of the world cell of `p` for the rule `name`, from 0 to `n - 1`: a rim cell's tree,
    /// a tree's jitter, never a draw of the square's stream.
    pub fn hash(self, name: &str, p: Pos, n: u32) -> i32 {
        (crate::rng::lattice(self.seed, name, 0, self.cell(p)) % u64::from(n.max(1))) as i32
    }

    /// [`World::hash`] of every cell of a `width`×`height` square, row by row: the rule's name
    /// and each column hashed once for them all.
    pub fn hashes(self, name: &str, (width, height): (i32, i32), n: u32) -> Vec<i32> {
        let lattice = Lattice::new(self.seed, name, 0);
        let columns: Vec<Lattice> = (0..width)
            .map(|x| lattice.column(self.origin.x + x))
            .collect();
        let n = u64::from(n.max(1));
        (0..height)
            .flat_map(|y| (columns.iter()).map(move |c| (c.row(self.origin.y + y) % n) as i32))
            .collect()
    }

    /// The world field `name` over a `width`×`height` square: as
    /// [`ascmearc_floors::noise::field`], each octave's lattice values a hash of the seed, the
    /// name, the octave, and the lattice point.
    pub fn field(self, name: &str, width: i32, height: i32, octaves: &[(i32, i32)]) -> Grid<i32> {
        let layers: Vec<(Octave, i32)> = (octaves.iter().enumerate())
            .map(|(i, &(step, weight))| {
                let lattice = Lattice::new(self.seed, name, i as u32 + 1);
                // Each column's bytes hashed once (`Lattice::column`), its rows from there.
                let values = |xs: Range<i32>, ys: Range<i32>| {
                    let columns: Vec<Lattice> = xs.map(|x| lattice.column(x)).collect();
                    (ys.flat_map(|y| columns.iter().map(move |c| c.row(y))))
                        .map(|h| (h % (MAX as u64 + 1)) as i32)
                        .collect()
                };
                (
                    Octave::of_rows(self.origin, (width, height), step, values),
                    weight,
                )
            })
            .collect();
        sum(&layers, self.origin, (width, height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn world_fields_run_on_across_squares() {
        // Two squares side by side and one square spanning both read the same values.
        let world = |x| World {
            seed: 9,
            origin: Pos::new(x, 40),
        };
        let octaves = [(7, 3), (3, 1)];
        let west = world(80).field("canopy", 80, 40, &octaves);
        let east = world(160).field("canopy", 80, 40, &octaves);
        let both = world(80).field("canopy", 160, 40, &octaves);
        for y in 0..40 {
            for x in 0..80 {
                assert_eq!(west[Pos::new(x, y)], both[Pos::new(x, y)]);
                assert_eq!(east[Pos::new(x, y)], both[Pos::new(x + 80, y)]);
            }
            let jump = (west[Pos::new(79, y)] - east[Pos::new(0, y)]).abs();
            assert!(jump <= 300, "row {y}: {jump}");
        }
        // Another name is another field.
        assert_ne!(west, world(80).field("age", 80, 40, &octaves));
        assert!(west.cells().iter().all(|v| (0..=MAX).contains(v)));
    }

    #[test]
    fn world_fields_hash_each_lattice_point() {
        // Random squares anywhere in the world (negative coordinates too), sizes, seeds, and
        // octaves: hashing a column once for all its rows gives what hashing each point whole does.
        let mut rng = Rng::stream(3, "noise-sum");
        for _ in 0..200 {
            let seed = u64::from(rng.below(u32::MAX)) << 8 | u64::from(rng.below(256));
            let origin = Pos::new(rng.range(-5000, 5000), rng.range(-5000, 5000));
            let (width, height) = (rng.range(1, 130), rng.range(1, 70));
            let octaves: Vec<(i32, i32)> = (0..rng.range(1, 3))
                .map(|_| (rng.range(1, 30), rng.range(1, 4)))
                .collect();
            let name = ["bank", "canopy", "lake_width"][rng.index(3)];
            let field = World { seed, origin }.field(name, width, height, &octaves);
            let layers: Vec<(Octave, i32)> = (octaves.iter().enumerate())
                .map(|(i, &(step, weight))| {
                    let value = |x, y| {
                        let h = crate::rng::lattice(seed, name, i as u32 + 1, (x, y));
                        (h % (MAX as u64 + 1)) as i32
                    };
                    let values = |xs: Range<i32>, ys: Range<i32>| {
                        ys.flat_map(|y| xs.clone().map(move |x| value(x, y)))
                            .collect()
                    };
                    let size = (width, height);
                    (Octave::of_rows(origin, size, step, values), weight)
                })
                .collect();
            assert_eq!(
                field,
                sum(&layers, origin, (width, height)),
                "seed {seed}, origin {origin}"
            );
        }
    }
}
