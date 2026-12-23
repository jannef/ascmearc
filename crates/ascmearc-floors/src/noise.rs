//! Smooth integer value noise: random values on a coarse lattice, eased between lattice points, so
//! woods, meadows, and pools come in natural blobs rather than speckle.
//!
//! [`field`] draws its lattice values. A map that is one window on a larger world takes them from a
//! hash of the lattice point instead ([`Octave::of_rows`], [`sum`]): then two windows side by side
//! read one unbroken field.

use crate::{Grid, Pos};
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;

/// Noise values run from 0 to this.
pub const MAX: i32 = 1000;

/// Fixed-point one for the easing weights.
const ONE: i32 = 1024;

/// One octave: lattice values every `step` rows and `2 · step` columns (a cell is about twice as
/// tall as it is wide on screen, so blobs come out round), from `base` (the lattice point of the
/// map's top-left cell) on.
#[derive(Clone, Debug)]
pub struct Octave {
    step: i32,
    base: (i32, i32),
    cols: i32,
    values: Vec<i32>,
}

impl Octave {
    /// The octave of a map whose top-left cell lies at `origin`, each lattice value `value(x,
    /// y)` of the lattice point `(x, y)`, row by row.
    fn with(
        origin: Pos,
        size: (i32, i32),
        step: i32,
        mut value: impl FnMut(i32, i32) -> i32,
    ) -> Self {
        Self::of_rows(origin, size, step, |xs, ys| {
            let mut values = Vec::with_capacity(xs.len() * ys.len());
            for y in ys {
                values.extend(xs.clone().map(|x| value(x, y)));
            }
            values
        })
    }

    /// The octave of a map whose top-left cell lies at `origin`, its lattice values `values(xs,
    /// ys)`: the lattice points' columns `xs` and rows `ys`, the values row by row.
    pub fn of_rows(
        origin: Pos,
        (width, height): (i32, i32),
        step: i32,
        values: impl FnOnce(Range<i32>, Range<i32>) -> Vec<i32>,
    ) -> Self {
        let step = step.max(1);
        let (sx, sy) = (2 * step, step);
        let base = (origin.x.div_euclid(sx), origin.y.div_euclid(sy));
        let cols = (origin.x + width).div_euclid(sx) - base.0 + 2;
        let rows = (origin.y + height).div_euclid(sy) - base.1 + 2;
        let values = values(base.0..base.0 + cols, base.1..base.1 + rows);
        Self {
            step,
            base,
            cols,
            values,
        }
    }

    /// Adds `weight` times the octave's value at each cell of the `width`×`height` map whose
    /// top-left cell lies at `origin` (in the coordinates the lattice was made in) to `sums`, row
    /// by row. A cell's value is its two lattice rows, each eased across to its column, eased
    /// down between them: every lattice row is eased across once for every column (`across`),
    /// so a row of cells is one straight pass over two rows of `across`, the same lerps of the
    /// same four lattice values as one cell's alone.
    fn add(&self, sums: &mut [i32], origin: Pos, (width, height): (i32, i32), weight: i32) {
        let (sx, sy) = (2 * self.step, self.step);
        let w = width.max(0) as usize;
        let columns: Vec<(usize, i32)> = (0..width)
            .map(|x| {
                let x = origin.x + x;
                let gx = x.div_euclid(sx) - self.base.0;
                (gx as usize, ease(x.rem_euclid(sx), sx))
            })
            .collect();
        let mut across = Vec::with_capacity(self.values.len() / self.cols as usize * w);
        for lattice in self.values.chunks_exact(self.cols as usize) {
            across.extend((columns.iter()).map(|&(gx, ex)| lerp(lattice[gx], lattice[gx + 1], ex)));
        }
        for (y, row) in (0..height).zip(sums.chunks_exact_mut(w.max(1))) {
            let y = origin.y + y;
            let gy = (y.div_euclid(sy) - self.base.1) as usize;
            let ey = ease(y.rem_euclid(sy), sy);
            let (upper, lower) = (&across[gy * w..][..w], &across[(gy + 1) * w..][..w]);
            for ((sum, &top), &bottom) in row.iter_mut().zip(upper).zip(lower) {
                *sum += lerp(top, bottom, ey) * weight;
            }
        }
    }
}

/// Smoothstep of `t / span` in [`ONE`]ths.
fn ease(t: i32, span: i32) -> i32 {
    let t = t * ONE / span;
    t * t / ONE * (3 * ONE - 2 * t) / ONE
}

fn lerp(a: i32, b: i32, weight: i32) -> i32 {
    a + (b - a) * weight / ONE
}

/// A field of noise over a `width`×`height` map: octaves with lattice steps (rows) and weights,
/// summed and scaled back to 0..=[`MAX`]. `draw(n)` is uniform in `0..n`.
pub fn field(
    mut draw: impl FnMut(u32) -> u32,
    size: (i32, i32),
    octaves: &[(i32, i32)],
) -> Grid<i32> {
    let mut value = |_, _| draw(MAX as u32 + 1) as i32;
    let layers: Vec<(Octave, i32)> = octaves
        .iter()
        .map(|&(step, weight)| (Octave::with(Pos::new(0, 0), size, step, &mut value), weight))
        .collect();
    sum(&layers, Pos::new(0, 0), size)
}

/// The octaves, each with its weight, summed over the map whose top-left cell lies at
/// `origin`, and scaled back to 0..=[`MAX`].
pub fn sum(layers: &[(Octave, i32)], origin: Pos, (width, height): (i32, i32)) -> Grid<i32> {
    let total: i32 = layers.iter().map(|(_, w)| w).sum::<i32>().max(1);
    let mut sums = vec![0; (width * height) as usize];
    for (octave, weight) in layers {
        octave.add(&mut sums, origin, (width, height), *weight);
    }
    let cells = sums.into_iter().map(divide_by(total)).collect();
    Grid::from_vec(width, height, cells)
}

/// `t / total` for `0 ≤ t ≤ MAX · total`, `total ≥ 1` (a sum: lattice values 0..=[`MAX`], weights
/// never negative), by one reciprocal: with `m = ⌈2⁵⁴ / total⌉ = (2⁵⁴ + e) / total`, `0 ≤ e <
/// total`, `t m / 2⁵⁴ = t / total + t e / (total 2⁵⁴)`, and `t e < 1000 total² < 2⁵⁴` for any
/// `total` whose sums fit an `i32`, so the floor is `t / total`'s; `t m < 1000 · 2⁵⁴ + 1000 total`
/// fits a `u64`.
fn divide_by(total: i32) -> impl Fn(i32) -> i32 {
    let m = (1_u64 << 54).div_ceil(total as u64);
    move |t| ((t as u64 * m) >> 54) as i32
}

/// The values of a field in ascending order, to turn a share of the map into a threshold.
#[derive(Clone, Debug)]
pub struct Quantiles(Vec<i32>);

impl Quantiles {
    /// The values of `field`.
    pub fn of(field: &Grid<i32>) -> Self {
        let mut values = field.cells().to_vec();
        values.sort_unstable();
        Self(values)
    }

    /// The value that `share` permille of the field lies above (none for 0, all for 1000).
    pub fn cut(&self, share: i32) -> i32 {
        let n = self.0.len() as i32;
        if n == 0 || share <= 0 {
            return MAX + 1;
        }
        if share >= 1000 {
            return -1;
        }
        let i = (n - n * share / 1000).clamp(0, n - 1);
        self.0[i as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_chance::chance;

    #[test]
    fn noise_is_smooth_and_in_range() {
        let draw = chance(1);
        let f = field(draw, (80, 40), &[(6, 2), (2, 1)]);
        for (p, v) in f.iter() {
            assert!((0..=MAX).contains(v), "{p}: {v}");
            let right = Pos::new(p.x + 1, p.y);
            if let Some(r) = f.get(right) {
                assert!((v - r).abs() <= 300, "{p}: jump from {v} to {r}");
            }
        }
    }

    /// One octave's value at the cell `p`, worked out for that cell alone: the reading the sum
    /// by rows and columns must give, bit for bit.
    fn at(o: &Octave, p: Pos) -> i32 {
        let (sx, sy) = (2 * o.step, o.step);
        let (gx, gy) = (p.x.div_euclid(sx) - o.base.0, p.y.div_euclid(sy) - o.base.1);
        let (ex, ey) = (ease(p.x.rem_euclid(sx), sx), ease(p.y.rem_euclid(sy), sy));
        let v = |x: i32, y: i32| o.values[(y * o.cols + x) as usize];
        let top = lerp(v(gx, gy), v(gx + 1, gy), ex);
        let bottom = lerp(v(gx, gy + 1), v(gx + 1, gy + 1), ex);
        lerp(top, bottom, ey)
    }

    #[test]
    fn the_sum_by_rows_is_the_sum_cell_by_cell() {
        // Random maps anywhere in a world (negative coordinates too), sizes, and octaves, the
        // lattice values any function of the lattice point.
        let mut draw = chance(3);
        for _ in 0..200 {
            let mut range = |lo: i32, hi: i32| lo + draw((hi - lo + 1) as u32) as i32;
            let origin = Pos::new(range(-5000, 5000), range(-5000, 5000));
            let size = (range(1, 130), range(1, 70));
            let salt = range(1, 1000);
            let layers: Vec<(Octave, i32)> = (0..range(1, 3))
                .map(|_| {
                    let (step, weight) = (range(1, 30), range(1, 4));
                    let value =
                        |x: i32, y: i32| (x * 7919 + y * 104_729 + salt).rem_euclid(MAX + 1);
                    (Octave::with(origin, size, step, value), weight)
                })
                .collect();
            let total: i32 = layers.iter().map(|(_, w)| w).sum();
            for (p, v) in sum(&layers, origin, size).iter() {
                let world = Pos::new(origin.x + p.x, origin.y + p.y);
                let sum: i32 = layers.iter().map(|(o, w)| at(o, world) * w).sum();
                assert_eq!(*v, sum / total, "origin {origin}, cell {p}");
            }
        }
    }

    /// The reciprocal divides as `/` does: every sum for every weight total up to 64 (the fields'
    /// totals are under 10), and each quotient's first sum and the one before it for the largest
    /// totals whose sums fit an `i32`.
    #[test]
    fn the_reciprocal_divides_exactly() {
        for total in 1..=64 {
            let divide = divide_by(total);
            assert!((0..=MAX * total).all(|t| divide(t) == t / total), "{total}");
        }
        for total in i32::MAX / MAX - 64..=i32::MAX / MAX {
            let divide = divide_by(total);
            let mut sums = (1..=MAX).flat_map(|q| [q * total - 1, q * total]);
            assert!(sums.all(|t| divide(t) == t / total), "{total}");
        }
    }

    #[test]
    fn quantiles_cut_the_asked_share() {
        let draw = chance(2);
        let f = field(draw, (80, 40), &[(5, 1)]);
        let q = Quantiles::of(&f);
        for share in [100, 300, 700] {
            let cut = q.cut(share);
            let above = f.cells().iter().filter(|v| **v > cut).count() as i32;
            assert!(
                (above - 3200 * share / 1000).abs() <= 80,
                "{share}: {above}"
            );
        }
        assert!(f.cells().iter().all(|v| *v < q.cut(0)));
        assert!(f.cells().iter().all(|v| *v > q.cut(1000)));
    }
}
