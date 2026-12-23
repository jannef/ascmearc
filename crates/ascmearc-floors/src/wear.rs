//! The grown caves of [`crate::rock`] worn into a style, the weights of a net trained on drawings
//! of it: a small neural cellular automaton. For a few rounds every cell, in shuffled order, asks
//! one net whether to open, to close, or to stay. It sees how much floor lies in three rings round
//! it, a smooth noise, a noise of its own, and what it remembers of the rounds before; some also how
//! the floor runs.
//!
//! Whatever the net says, two locks keep what the floor promises:
//! - a cell closes only if the floor round it stays joined without it, so nothing is cut off (this
//!   is also how narrow ways come about: a cave closes down to the last cell that joins it);
//! - a cell opens only beside its own cave, and where no cave that is not linked with it touches.
//!
//! On a floor that is one way, two more keep every rock joined to the rock outside, so that no ring
//! closes: a cell opens only where the floor round it hangs together, and closes only beside rock.
//!
//! The stairs with the cells round them and the ground of hand-made rooms are not asked. All of it
//! is whole numbers, 12 bits after the point.

use crate::regions::NOBODY;
use crate::rock::Rock;
use crate::{CARDINALS, Dir, Grid, Pos};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const BITS: u32 = 12;
const ONE: i64 = 1 << BITS;
const ROUNDS: usize = 6;
/// How sure an answer must be to change a cell.
const SURE: i64 = ONE / 10;
/// The squares of the distances the rings reach to, each from the one before.
const RINGS: [i32; 3] = [2, 10, 27];
/// How far along its row and its column a directional net sees, each way.
const ALONG: i32 = 3;

/// A style: a net of one hidden layer.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Net {
    /// How uneven the rock is that its caves grow in, in percent: what it was trained on.
    pub rough: u32,
    /// The cells of its hidden layer.
    pub hidden: usize,
    /// What a cell remembers from round to round, each an answer and an input.
    pub memories: usize,
    /// Whether it sees the floor along its row and along its column apart.
    #[cfg_attr(feature = "serde", serde(default))]
    pub directional: bool,
    /// Whether it sees how far it is from the middle of its region's cave, across and down.
    #[cfg_attr(feature = "serde", serde(default))]
    pub placed: bool,
    /// In 4096ths, layer by layer and cell by cell, each cell's constant last.
    pub weights: Vec<i32>,
}

impl Net {
    /// The weights before the answers'.
    fn first(&self) -> usize {
        let inputs =
            6 + self.memories + 2 * (usize::from(self.directional) + usize::from(self.placed));
        (inputs + 1) * self.hidden
    }

    /// How many weights its shape needs.
    pub fn needs(&self) -> usize {
        self.first() + (self.hidden + 1) * (1 + self.memories)
    }

    /// Whether it has as many weights as its shape needs, and else what is wrong with it.
    pub fn check(&self) -> Result<(), String> {
        let want = self.needs();
        match self.weights.len() {
            _ if self.rough > 1000 => Err("`rough` is at most 1000".into()),
            n if n == want => Ok(()),
            n => Err(format!("{n} weights, not {want}")),
        }
    }
}

impl Rock<'_> {
    /// Wears each region into the style of its net; `smooth` is a noise from 0 to `most`.
    pub fn wear(&mut self, (smooth, most): (&Grid<i32>, i32), mut draw: impl FnMut(u32) -> u32) {
        let (w, h) = (self.cave.width(), self.cave.height());
        let rings: Vec<(Pos, usize)> = (-5..=5)
            .flat_map(|y| (-5..=5).map(move |x| Pos::new(x, y)))
            .filter(|p| *p != Pos::new(0, 0))
            .filter_map(|p| {
                let far = p.x * p.x + p.y * p.y;
                Some((p, RINGS.iter().position(|r| far <= *r)?))
            })
            .collect();
        let whole = [0, 1, 2].map(|k| rings.iter().filter(|r| r.1 == k).count() as i64);
        // The floor in each cell's rings, kept as cells change.
        let mut floor = Grid::new(w, h, [0_i64; 3]);
        let count = |floor: &mut Grid<[i64; 3]>, q: Pos, by: i64| {
            for (p, k) in &rings {
                if let Some(n) = floor.get_mut(Pos::new(q.x + p.x, q.y + p.y)) {
                    n[*k] += by;
                }
            }
        };
        for q in self.cells(|c| c != NOBODY) {
            count(&mut floor, q, 1);
        }
        let mut cells: Vec<Pos> = (2..h - 2)
            .flat_map(|y| (2..w - 2).map(move |x| Pos::new(x, y)))
            .filter(|q| !self.by_made(*q))
            .filter(|q| (self.caves[..self.stairs].iter()).all(|c| c.first.chebyshev(*q) > 1))
            .collect();
        let own = (0..w * h).map(|_| i64::from(draw(2 * ONE as u32 + 1)) - ONE);
        let own = Grid::from_vec(w, h, own.collect());
        let mut memory = Grid::new(w, h, Vec::new());
        let (mut seen, mut felt, mut said) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..ROUNDS {
            for i in (1..cells.len()).rev() {
                cells.swap(i, draw(i as u32 + 1) as usize);
            }
            for &q in &cells {
                let region = usize::from(self.owner[q]);
                let net = self.nets[region];
                let (first, second) = net.weights.split_at(net.first());
                memory[q].resize(net.memories, 0);
                let is = self.cave[q] != NOBODY;
                seen.clear();
                seen.push(if is { ONE } else { -ONE });
                seen.extend((0..3).map(|k| 2 * floor[q][k] * ONE / whole[k] - ONE));
                seen.push(2 * i64::from(smooth[q]) * ONE / i64::from(most) - ONE);
                seen.push(own[q]);
                seen.extend(&memory[q]);
                if net.directional {
                    seen.extend([(1, 0), (0, 1)].map(|(x, y)| self.along(q, (x, y))));
                }
                if net.placed {
                    let (middle, cells) = self.middle(region);
                    let side = (i64::from(cells) << (2 * BITS)).isqrt() / 2;
                    let off = |d: i32| i64::from(d.abs()) * ONE * ONE / side - ONE;
                    let off = [off(q.x - middle.x), off(q.y - middle.y)];
                    seen.extend(off.map(|v| v.clamp(-ONE, ONE)));
                }
                layer(first, &seen, &mut felt);
                felt.iter_mut().for_each(|v| *v = (*v).clamp(-ONE, ONE));
                layer(second, &felt, &mut said);
                for (m, new) in memory[q].iter_mut().zip(&said[1..]) {
                    *m = (*m / 2 + new).clamp(-ONE, ONE);
                }
                if said[0] >= SURE && !is {
                    let beside = CARDINALS.map(|d| self.cave[q.step(d)]);
                    if let Some(cave) = beside.into_iter().find(|c| *c != NOBODY)
                        && self.walled(usize::from(cave), q)
                        && self.is_loose(q)
                    {
                        self.cave[q] = cave;
                        count(&mut floor, q, 1);
                    }
                } else if said[0] <= -SURE && is && self.joined_without(q) && self.is_rim(q) {
                    self.cave[q] = NOBODY;
                    count(&mut floor, q, -1);
                }
            }
        }
    }

    /// How much floor lies near `q` along the way `(x, y)`, both ways: from minus one, none, to one.
    fn along(&self, q: Pos, (x, y): (i32, i32)) -> i64 {
        let open = |t: i32| {
            let cave = self.cave.get(Pos::new(q.x + t * x, q.y + t * y));
            cave.is_some_and(|c| *c != NOBODY)
        };
        let n = (-ALONG..=ALONG).filter(|t| *t != 0 && open(*t)).count();
        n as i64 * ONE / i64::from(ALONG) - ONE
    }

    /// Whether the floor beside `q` hangs together, four ways, through the cells round it alone.
    fn joined_without(&self, q: Pos) -> bool {
        let open = Dir::ALL.map(|d| self.cave[q.step(d)] != NOBODY);
        // Round the compass by eighths, the sides at the even ones: each side with rock between it
        // and the side before starts a piece of its own.
        let starts = |i: &usize| open[*i] && !(open[(i + 7) % 8] && open[(i + 6) % 8]);
        (0..8).step_by(2).filter(starts).count() == 1
    }
}

/// One layer of a net into `out`: for each of its cells the sum of `inputs` by its weights, the last
/// of them for a constant one.
fn layer(weights: &[i32], inputs: &[i64], out: &mut Vec<i64>) {
    out.clear();
    out.extend(weights.chunks_exact(inputs.len() + 1).map(|row| {
        let sum: i64 = (row.iter().zip(inputs.iter().chain([&ONE])))
            .map(|(w, v)| i64::from(*w) * v)
            .sum();
        sum >> BITS
    }));
}
