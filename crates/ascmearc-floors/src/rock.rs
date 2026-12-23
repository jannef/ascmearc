//! Caves in rock, grown towards each other in the regions of [`crate::regions`] and joined.
//!
//! 1. The regions push each other until each holds its cave with a cell of rock round it
//!    ([`Rock::new`]).
//! 2. The graph ([`Rock::link`]): the cheapest tree over the caves, regions that meet first,
//!    and some loops.
//! 3. Every cave gets its first cell, then all grow at once through rock of uneven hardness,
//!    drawn towards the caves they are linked with ([`Rock::grow`]). Those may merge;
//!    between any other two a wall is left.
//! 4. A link whose caves have not met is dug through the softest rock ([`Rock::join`]).
//! 5. So is a way from every entrance of a hand-made room ([`Rock::open`]).
//! 6. The caves are worn into a style ([`Rock::wear`], [`crate::wear`]).
//!
//! ```
//! use ascmearc_floors::regions::{NOBODY, anywhere};
//! use ascmearc_floors::{Pos, noise, rock::Rock, search, wear::Net};
//!
//! let mut state = 3_u64;
//! let mut draw = |n: u32| {
//!     state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
//!     (((state >> 32) * u64::from(n)) >> 32) as u32
//! };
//! // A net of zeros never changes a cell: the caves stay as they grew.
//! let plain = Net {
//!     rough: 100,
//!     hidden: 1,
//!     memories: 0,
//!     directional: false,
//!     placed: false,
//!     weights: vec![0; 9],
//! };
//! assert!(plain.check().is_ok());
//!
//! // Two stairs with a cave of 80 cells each, and eight more caves of 60.
//! let size = (80, 30);
//! let stairs = [(Pos::new(8, 8), 80), (Pos::new(70, 20), 80)];
//! let points = (0..8).map(|_| (anywhere(&mut draw, size), 60)).collect();
//! let uneven = noise::field(&mut draw, size, &[(4, 1)]);
//! let asked = (&stairs[..], &[][..], points);
//! let mut rock = Rock::new(asked, (&uneven, noise::MAX), (&[(1, &plain)], &mut draw)).unwrap();
//! rock.link(50, &mut draw);
//! rock.grow(60);
//! rock.join().expect("every link dug");
//! rock.wear((&uneven, noise::MAX), &mut draw);
//!
//! let open = |p: Pos| rock.cave[p] != NOBODY;
//! let reached = search::flood(size.0, size.1, [stairs[0].0], open);
//! assert!(rock.cells(|cave| cave != NOBODY).all(|p| reached[p]), "one cave system");
//! ```

use crate::regions::{Floor, NOBODY, distance, reach};
use crate::search::{cheapest_path, pieces};
use crate::wear::Net;
use crate::{CARDINALS, Dir, Grid, Pos, Rect};
use alloc::collections::{BTreeSet, BinaryHeap};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

/// The least cells a cave asks for: the ground round a stair always holds them.
pub const LEAST: i32 = 12;
/// Steps along the links two caves are apart at least for a loop to join them.
const LOOP: u32 = 4;
/// What a cell of the softest rock costs, and what one beside a hand-made room, or beside a cave
/// the way is not for, costs more.
const SOFT: u32 = 25;
const FOREIGN: u32 = 2500;

/// The cells whose eight neighbours are all of their region, in row order.
fn within(owner: &Grid<u16>) -> impl Iterator<Item = Pos> + '_ {
    (owner.iter()).filter_map(|(q, o)| {
        let whole = *o != NOBODY && Dir::ALL.iter().all(|d| owner.get(q.step(*d)) == Some(o));
        whole.then_some(q)
    })
}

/// Which of the `regions` are too long for one room: far wider than high, or higher than wide (a cell
/// is about twice as high as it is wide).
fn long(owner: &Grid<u16>, regions: usize) -> Vec<bool> {
    let mut ends = vec![(Pos::new(i32::MAX, i32::MAX), Pos::new(0, 0)); regions];
    for (q, o) in owner.iter().filter(|(_, o)| **o != NOBODY) {
        let (a, b) = &mut ends[usize::from(*o)];
        *a = Pos::new(a.x.min(q.x), a.y.min(q.y));
        *b = Pos::new(b.x.max(q.x), b.y.max(q.y));
    }
    let long = |(a, b): (Pos, Pos)| {
        let (w, h) = (b.x - a.x + 1, b.y - a.y + 1);
        w > 3 * h || h > w
    };
    ends.into_iter().map(long).collect()
}

/// A cave before it grows.
#[derive(Clone, Debug)]
pub struct Cave {
    /// The cell it grows from.
    pub first: Pos,
    /// The cells it grows to.
    cells: i32,
    /// The caves it is linked with.
    pub links: Vec<usize>,
}

/// The rock and the caves in it, the first of them round the stairs.
#[derive(Clone, Debug)]
pub struct Rock<'a> {
    hard: Grid<u32>,
    /// The cave each cell is of, or [`NOBODY`].
    pub cave: Grid<u16>,
    /// Whose region each cell is: a hand-made room's index, then a cave's after the `boxes`.
    pub(crate) owner: Grid<u16>,
    /// The style of each region.
    pub(crate) nets: Vec<&'a Net>,
    /// The hand-made rooms as they stand.
    pub boxes: Vec<Rect>,
    pub caves: Vec<Cave>,
    /// How many of the caves, the first ones, lie round a stair.
    pub(crate) stairs: usize,
    /// The links between caves, by index.
    pub links: Vec<(usize, usize)>,
    /// Whether no floor may ring round rock.
    one_way: bool,
}

/// What caves are asked for: the stairs, each with the cells of its cave, the hand-made rooms where
/// they first stand, and points ([`crate::regions::anywhere`]) with the cells of theirs.
type Asked<'a> = (&'a [(Pos, i32)], &'a [Rect], Vec<((i32, i32), i32)>);

impl<'a> Rock<'a> {
    /// Step 1, on a floor of the size of `blobs`, a smooth noise from 0 to `most` that makes the
    /// rock soft and hard, with a grain that is drawn. Every region draws its style from `nets`, by
    /// weight, and its rock is as uneven as that asks. `None` if a cave has no region left, which
    /// the settling never leaves, or there is no style.
    pub fn new(
        (stairs, boxes, points): Asked,
        (blobs, most): (&Grid<i32>, i32),
        (nets, mut draw): (&[(u32, &'a Net)], impl FnMut(u32) -> u32),
    ) -> Option<Self> {
        let size = (blobs.width(), blobs.height());
        let points = points.into_iter().map(|(at, n)| (at, reach(n), n));
        let mut floor = Floor::new(size, (stairs, boxes, points.collect()));
        let owner = floor.settle(
            |floor, owner| {
                let mut cells = vec![0; floor.sites.len()];
                let caves = within(owner).map(|q| usize::from(owner[q]));
                for i in caves.filter_map(|o| o.checked_sub(boxes.len())) {
                    cells[i] += 1;
                }
                (floor.sites.iter().zip(cells))
                    .map(|(s, n)| (n >= s.wish, n > s.wish * 5 / 4))
                    .collect()
            },
            |s| {
                let keep = s.wish > LEAST || s.stair.is_some();
                s.wish = (s.wish * 9 / 10).max(LEAST);
                keep
            },
        );
        let caves = (floor.sites.iter().enumerate()).map(|(i, s)| {
            let own = || within(&owner).filter(|q| usize::from(owner[*q]) == boxes.len() + i);
            let first = (s.stair).or_else(|| own().min_by_key(|q| distance(*q, s.cell())))?;
            Some(Cave {
                first,
                cells: s.wish,
                links: Vec::new(),
            })
        });
        let caves = caves.collect::<Option<Vec<Cave>>>()?;
        // A net that looks to the middle cuts a bare shaft into a long region: it gets none where
        // another may take it.
        let round: Vec<_> = nets.iter().filter(|n| !n.1.placed).copied().collect();
        let mut style = |long: bool| {
            let nets = if long && !round.is_empty() {
                &round
            } else {
                nets
            };
            let mut at = draw(nets.iter().map(|n| n.0).sum());
            let mut nets = nets.iter();
            let one = nets.find(|(weight, _)| {
                let here = at < *weight;
                at = at.saturating_sub(*weight);
                here
            });
            one.map(|n| n.1)
        };
        let nets = (long(&owner, boxes.len() + caves.len()).into_iter()).map(&mut style);
        let nets = nets.collect::<Option<Vec<&Net>>>()?;
        let hard = |(n, o): (&i32, &u16)| {
            let n = (n * 1000 / most) as u32;
            let rough = nets.get(usize::from(*o)).map_or(0, |n| n.rough);
            SOFT + (n * n * 22 / 100_000 + draw(51)) * rough / 100
        };
        let hard = blobs.cells().iter().zip(owner.cells()).map(hard).collect();
        Some(Self {
            hard: Grid::from_vec(size.0, size.1, hard),
            cave: Grid::new(size.0, size.1, NOBODY),
            owner,
            nets,
            boxes: (0..boxes.len()).map(|i| floor.box_at(i)).collect(),
            caves,
            stairs: stairs.len(),
            links: Vec::new(),
            one_way: false,
        })
    }

    /// Keeps of a floor linked without loops the ways from its first stair to the others and the caves
    /// one link off them, and from here on closes no ring.
    pub fn one_way(&mut self) {
        self.one_way = true;
        let far = |a, b| self.steps(a, b);
        let between = |i, to| far(0, i).zip(far(i, to)).map(|(a, b)| a + b) == far(0, to);
        let on: Vec<bool> = (0..self.caves.len())
            .map(|i| self.stairs < 2 || (1..self.stairs).any(|to| between(i, to)))
            .collect();
        self.links.retain(|(a, b)| on[*a] || on[*b]);
        for (i, c) in self.caves.iter_mut().enumerate() {
            c.links.retain(|l| on[i] || on[*l]);
            if c.links.is_empty() {
                c.cells = 0;
            }
        }
    }

    /// Step 2: links every cave with every other, by the shortest links as chance bends them, and
    /// closes a loop with `loops` percent wherever two regions meet whose caves are far apart by
    /// the links. The caves of two stairs are linked with each other last.
    pub fn link(&mut self, loops: u32, mut draw: impl FnMut(u32) -> u32) {
        let mut meet = BTreeSet::new();
        for (q, a) in self.owner.iter() {
            for b in [Dir::E, Dir::S].map(|d| self.owner.get(q.step(d)).copied()) {
                let b = b.unwrap_or(NOBODY);
                meet.insert((*a.min(&b), *a.max(&b)));
            }
        }
        let mut pairs = Vec::new();
        for b in 0..self.caves.len() {
            for a in 0..b {
                let far = distance(self.caves[a].first, self.caves[b].first);
                let id = |i: usize| (self.boxes.len() + i) as u16;
                let last = (b < self.stairs, !meet.contains(&(id(a), id(b))));
                pairs.push((last, far * (70 + draw(81) as i32), a, b));
            }
        }
        pairs.sort_unstable();
        for &(_, _, a, b) in &pairs {
            if self.steps(a, b).is_none() {
                self.add_link(a, b);
            }
        }
        for &(last, _, a, b) in &pairs {
            let far = self.steps(a, b).is_some_and(|n| n >= LOOP);
            if last == (false, false) && far && draw(100) < loops {
                self.add_link(a, b);
            }
        }
    }

    fn add_link(&mut self, a: usize, b: usize) {
        self.caves[a].links.push(b);
        self.caves[b].links.push(a);
        self.links.push((a, b));
    }

    /// Links to follow from cave `a` to cave `b`.
    fn steps(&self, a: usize, b: usize) -> Option<u32> {
        let mut seen = BTreeSet::from([a]);
        let mut edge = vec![a];
        for n in 0.. {
            if edge.contains(&b) {
                return Some(n);
            }
            edge = (edge.iter().flat_map(|c| &self.caves[*c].links).copied())
                .filter(|c| seen.insert(*c))
                .collect();
            if edge.is_empty() {
                break;
            }
        }
        None
    }

    /// Whether a cell of cave `a` may lie at `q` beside what is there: no wall to a cave it is not
    /// linked with is broken.
    pub(crate) fn walled(&self, a: usize, q: Pos) -> bool {
        Dir::ALL.iter().all(|d| match self.cave.get(q.step(*d)) {
            None | Some(&NOBODY) => true,
            Some(&c) => usize::from(c) == a || self.caves[a].links.contains(&usize::from(c)),
        })
    }

    /// Whether opening `q` closes no ring, on a floor that may have none: all the floor round it
    /// hangs together, as a king walks.
    pub(crate) fn is_loose(&self, q: Pos) -> bool {
        !self.one_way || self.groups(q).count() < 2
    }

    /// Whether closing `q` starts no pillar, on a floor that may have none: rock lies beside it.
    pub(crate) fn is_rim(&self, q: Pos) -> bool {
        !self.one_way || CARDINALS.iter().any(|d| self.cave[q.step(*d)] == NOBODY)
    }

    /// A cell of each group of floor round `q` that hangs together there, as a king walks.
    fn groups(&self, q: Pos) -> impl Iterator<Item = Pos> {
        let open = Dir::ALL.map(|d| self.cave.get(q.step(d)).is_some_and(|c| *c != NOBODY));
        // Round the compass by eighths, the sides at the even ones, a side touching the next one.
        let starts = move |i: &usize| {
            let before = open[(i + 7) % 8] || i.is_multiple_of(2) && open[(i + 6) % 8];
            open[*i] && !before
        };
        (0..8).filter(starts).map(move |i| q.step(Dir::ALL[i]))
    }

    /// Step 3. `pull`: how much softer (percent) the rock is straight towards a linked cave.
    pub fn grow(&mut self, pull: u32) {
        let mut heap = BinaryHeap::new();
        for (i, c) in self.caves.iter().enumerate() {
            heap.push(Reverse((0, c.first, i)));
        }
        let mut left: Vec<i32> = self.caves.iter().map(|c| c.cells).collect();
        while let Some(Reverse((t, q, i))) = heap.pop() {
            let region = usize::from(self.owner[q]).checked_sub(self.boxes.len());
            let foreign = region != Some(i);
            if self.cave[q] != NOBODY
                || left[i] == 0
                || foreign && region.is_some_and(|r| !self.caves[i].links.contains(&r))
                || !self.walled(i, q)
                || !self.is_loose(q)
                || self.by_made(q)
            {
                continue;
            }
            self.cave[q] = i as u16;
            left[i] -= 1;
            let c = &self.caves[i];
            for n in CARDINALS.map(|d| q.step(d)) {
                if self.is_inner(n) && self.cave[n] == NOBODY {
                    let along = (c.links.iter())
                        .map(|l| straight(c.first, n, self.caves[*l].first))
                        .max();
                    let hard = self.hard[n] * (10_000 - pull * along.unwrap_or(0)) / 100;
                    let hard = if foreign { hard * 3 / 2 } else { hard };
                    heap.push(Reverse((t + hard + 1, n, i)));
                }
            }
        }
    }

    /// The middle of what a region holds, and the cells asked for there.
    pub(crate) fn middle(&self, region: usize) -> (Pos, i32) {
        match region.checked_sub(self.boxes.len()) {
            Some(cave) => (self.caves[cave].first, self.caves[cave].cells.max(20)),
            None => (self.boxes[region].middle(), 20),
        }
    }

    /// The cells whose cave, or [`NOBODY`], is one `of` holds for.
    pub fn cells(&self, of: impl Fn(u16) -> bool) -> impl Iterator<Item = Pos> {
        self.cave
            .iter()
            .filter(move |(_, c)| of(**c))
            .map(|(q, _)| q)
    }

    /// Whether the caves `a` and `b` open into each other.
    fn met(&self, a: usize, b: usize) -> bool {
        let is = |q: Pos, i: usize| self.cave.get(q).is_some_and(|c| usize::from(*c) == i);
        self.cells(|c| usize::from(c) == a)
            .any(|q| CARDINALS.iter().any(|d| is(q.step(*d), b)))
    }

    /// Step 4: digs a way for every link whose caves have not met.
    pub fn join(&mut self) -> Option<()> {
        for (a, b) in self.links.clone() {
            if self.one_way {
                while self.join_pieces(self.caves[a].first, self.caves[b].first)? {}
            } else if !self.met(a, b) {
                let starts: Vec<Pos> = self.cells(|c| usize::from(c) == a).collect();
                let ours = |c: u16| [a, b].contains(&usize::from(c));
                self.dig(&starts, ours, |c| usize::from(c) == b)?;
            }
        }
        Some(())
    }

    /// Step 5: digs a way from `front`, the cell before an entrance of a hand-made room, to the
    /// nearest cave.
    pub fn open(&mut self, front: Pos) -> Option<()> {
        if self.one_way {
            let way = self.lone_way(&self.pieces(), &[front], [NOBODY, 0]);
            return self.lay(&way?);
        }
        self.dig(&[front], |_| true, |c| c != NOBODY)
    }

    /// Joins the piece of floor `a` is of with the one `b` is of, or, if others lie between them, with
    /// one of those, by a way that touches no other piece and none twice, so that no ring closes.
    /// Whether the two were apart.
    fn join_pieces(&mut self, a: Pos, b: Pos) -> Option<bool> {
        let pieces = self.pieces();
        let (from, to) = (pieces[a], pieces[b]);
        if from == to {
            return Some(false);
        }
        let last = *pieces.cells().iter().filter(|p| **p != NOBODY).max()?;
        let starts: Vec<Pos> = self
            .cells(|c| c != NOBODY)
            .filter(|q| pieces[*q] == from)
            .collect();
        let mut goals = core::iter::once(to).chain((0..=last).filter(|p| ![from, to].contains(p)));
        let way = goals.find_map(|to| self.lone_way(&pieces, &starts, [from, to]))?;
        self.lay(&way)?;
        Some(true)
    }

    /// The pieces of floor that hang together four ways, each cell with its piece's number.
    fn pieces(&self) -> Grid<u16> {
        let (w, h) = (self.cave.width(), self.cave.height());
        let mut numbers = Grid::new(w, h, NOBODY);
        let floor = pieces(w, h, |q| self.cave[q] != NOBODY, &CARDINALS);
        for (cells, i) in floor.into_iter().zip(0..) {
            for q in cells {
                numbers[q] = i;
            }
        }
        numbers
    }

    /// The cheapest way from `starts` to the second of the pieces `ends`, beside no other piece and
    /// nowhere beside two groups of one.
    fn lone_way(&self, pieces: &Grid<u16>, starts: &[Pos], ends: [u16; 2]) -> Option<Vec<Pos>> {
        let shut = |q: Pos| {
            let groups: Vec<u16> = self.groups(q).map(|g| pieces[g]).collect();
            let twice = (1..groups.len()).any(|i| groups[..i].contains(&groups[i]));
            let other = (Dir::ALL.iter().map(|d| pieces[q.step(*d)]))
                .any(|p| p != NOBODY && !ends.contains(&p));
            twice || other
        };
        let cost = |q: Pos| {
            let floor = self.cave.get(q).is_some_and(|c| *c != NOBODY);
            let made = self.boxes.iter().any(|b| b.contains(q));
            (self.is_inner(q) && !made && (floor || !shut(q)))
                .then(|| self.hard[q] + if self.by_made(q) { FOREIGN } else { 0 })
        };
        let starts: Vec<(Pos, u32)> = starts.iter().map(|q| (*q, 0)).collect();
        let (w, h) = (self.cave.width(), self.cave.height());
        cheapest_path(w, h, &starts, cost, |q| pieces[q] == ends[1], SOFT)
    }

    /// Digs a way from `starts` through the softest rock to a cave that is a `goal`, keeping off the
    /// caves that are not `ours` and the hand-made rooms where it can.
    fn dig(
        &mut self,
        starts: &[Pos],
        ours: impl Fn(u16) -> bool,
        goal: impl Fn(u16) -> bool,
    ) -> Option<()> {
        let foreign = |q: Pos| {
            let beside = Dir::ALL.map(|d| self.cave.get(q.step(d)).copied().unwrap_or(NOBODY));
            self.by_made(q) || beside.into_iter().any(|c| c != NOBODY && !ours(c))
        };
        let cost = |q: Pos| {
            let shut = !self.is_inner(q) || self.boxes.iter().any(|b| b.contains(q));
            (!shut).then(|| self.hard[q] + if foreign(q) { FOREIGN } else { 0 })
        };
        let starts: Vec<(Pos, u32)> = starts.iter().map(|q| (*q, 0)).collect();
        let (w, h) = (self.cave.width(), self.cave.height());
        let way = cheapest_path(w, h, &starts, cost, |q| goal(self.cave[q]), SOFT)?;
        self.lay(&way)
    }

    /// Opens the cells of a way, for the cave it ends in.
    fn lay(&mut self, way: &[Pos]) -> Option<()> {
        // No cave there: a failure for the retry, never a way dug over and over (`join`).
        let cave = Some(self.cave[*way.last()?]).filter(|c| *c != NOBODY)?;
        for &q in way {
            if self.cave[q] == NOBODY {
                self.cave[q] = cave;
            }
        }
        Some(())
    }

    fn is_inner(&self, q: Pos) -> bool {
        let (w, h) = (self.cave.width(), self.cave.height());
        q.x > 0 && q.y > 0 && q.x < w - 1 && q.y < h - 1
    }

    /// Whether `q` is of a hand-made room or beside one.
    pub(crate) fn by_made(&self, q: Pos) -> bool {
        self.boxes.iter().any(|b| b.grown(1).contains(q))
    }
}

/// How nearly `q` lies straight from `a` towards `b`: 100 on the line, falling fast beside it (the
/// sixth power of the cosine), 0 from the side on.
fn straight(a: Pos, q: Pos, b: Pos) -> u32 {
    let (dx, dy) = (i64::from(q.x - a.x), i64::from(q.y - a.y));
    let (bx, by) = (i64::from(b.x - a.x), i64::from(b.y - a.y));
    let dot = (dx * bx + dy * by).max(0);
    let lengths = (dx * dx + dy * dy) * (bx * bx + by * by);
    // The square of the cosine, in percent.
    let square = dot * dot * 100 / lengths.max(1);
    (square * square * square / 10_000) as u32
}
