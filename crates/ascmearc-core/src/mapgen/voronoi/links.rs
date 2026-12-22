//! Which rooms of a voronoi floor a corridor joins, and at which of their sides. The graph's nodes
//! are the sides of rooms, so two rooms that face each other are near and two that turn their
//! backs are far: a corridor costs its length and its bends, and more on a side that has one
//! already, so a room is walked through and not only into.
//!
//! 1. The ordinary rooms are joined first, each time by the cheapest corridor between two parts
//!    still apart, among rooms whose regions meet (or meet the same hand-made room: the way goes
//!    round it).
//! 2. Then each hand-made room hangs on the cheapest side of one of them. No way leads through one,
//!    as what stands in it (a lock, a secret door) may shut it.
//! 3. Then loops, each where it saves the longest way round for its length.

use super::regions::NOBODY;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::mapgen::CARDINALS;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

/// What a side costs for each corridor it has.
const CROWD: u32 = 7;
/// The least a corridor counts when the way round is held against it.
const LEAST: u32 = 4;

/// A side of a room: the room's index and one of [`CARDINALS`], with the cells before its doorways.
struct Side {
    room: usize,
    dir: Dir,
    fronts: Vec<Pos>,
    /// Whether its room has no other.
    only: bool,
    /// The corridors it has.
    corridors: u32,
}

/// A corridor that may be dug between two sides, by index, and its cost.
#[derive(Clone, Copy, Debug)]
struct Pair {
    ends: [usize; 2],
    cost: u32,
}

/// What the graph is made from: for each room the cells before its doorways, each with the way
/// out, and how many of the rooms, the first ones, are hand-made.
pub(super) struct Rooms<'a> {
    pub fronts: &'a [Vec<(Pos, Dir)>],
    pub boxes: usize,
}

/// The corridors, in the order they are dug, each as the two rooms and the sides it leaves them
/// by: `loops` of them, at most, beyond what joins all the rooms, each only where the way round is
/// `detour` percent of its cost.
pub(super) fn plan(
    rooms: &Rooms,
    owner: &Grid<u16>,
    bend: u32,
    (loops, detour): (usize, u32),
) -> Option<Vec<[(usize, Dir); 2]>> {
    let n = rooms.fronts.len();
    let mut graph = Graph {
        sides: sides(rooms.fronts),
        links: Vec::new(),
    };
    let pairs = pairs(&graph.sides, &neighbours(owner, rooms.boxes), bend);
    // The part of the floor each room is joined to.
    let mut part: Vec<usize> = (0..n).collect();
    for _ in rooms.boxes + 1..n {
        let apart = pairs.iter().filter(|p| {
            let [a, b] = graph.rooms(p);
            a >= rooms.boxes && b >= rooms.boxes && part[a] != part[b]
        });
        let next = *apart.min_by_key(|p| graph.price(p))?;
        let [a, b] = graph.rooms(&next).map(|r| part[r]);
        part.iter_mut().filter(|p| **p == b).for_each(|p| *p = a);
        graph.join(next);
    }
    for made in 0..rooms.boxes {
        let its = pairs.iter().filter(|p| {
            let [a, b] = graph.rooms(p);
            a == made && b >= rooms.boxes
        });
        let next = *its.min_by_key(|p| graph.price(p))?;
        graph.join(next);
    }
    for _ in 0..loops {
        let best = (graph.ways_round(&pairs).into_iter())
            // The longest way round for its price: `a / b > c / d` as `a × d > c × b`.
            .reduce(|a, b| {
                let (x, y) = (
                    u64::from(b.0) * u64::from(a.1),
                    u64::from(a.0) * u64::from(b.1),
                );
                if x > y { b } else { a }
            });
        match best {
            Some((round, price, pair)) if round * 100 >= price * detour => graph.join(pair),
            _ => break,
        }
    }
    let end = |i: usize| (graph.sides[i].room, graph.sides[i].dir);
    Some(graph.links.iter().map(|l| l.ends.map(end)).collect())
}

/// The rooms whose regions meet, lower index first; and as no way leads through a hand-made room,
/// every two that meet the same one.
fn neighbours(owner: &Grid<u16>, boxes: usize) -> BTreeSet<(usize, usize)> {
    let mut meet = BTreeSet::new();
    for (p, &a) in owner.iter() {
        for q in [p.step(Dir::E), p.step(Dir::S)] {
            let b = owner.get(q).copied().unwrap_or(NOBODY);
            if a != b && a != NOBODY && b != NOBODY {
                meet.insert((usize::from(a.min(b)), usize::from(a.max(b))));
            }
        }
    }
    for made in 0..boxes {
        let round: Vec<usize> = (meet.iter())
            .filter(|(a, b)| *a == made || *b == made)
            .map(|(a, b)| if *a == made { *b } else { *a })
            .collect();
        for (i, a) in round.iter().enumerate() {
            meet.extend(round[i + 1..].iter().map(|b| (*a.min(b), *a.max(b))));
        }
    }
    meet
}

/// Every side that has a doorway, room by room.
fn sides(fronts: &[Vec<(Pos, Dir)>]) -> Vec<Side> {
    let mut sides: Vec<Side> = Vec::new();
    for (room, fronts) in fronts.iter().enumerate() {
        let first = sides.len();
        for dir in CARDINALS {
            let mine = fronts.iter().filter(|(_, d)| *d == dir);
            let side = Side {
                room,
                dir,
                fronts: mine.map(|(p, _)| *p).collect(),
                only: false,
                corridors: 0,
            };
            if !side.fronts.is_empty() {
                sides.push(side);
            }
        }
        if let [only] = &mut sides[first..] {
            only.only = true;
        }
    }
    sides
}

/// Every corridor between two sides of rooms that `meet`, by the cheapest of their doorways.
fn pairs(sides: &[Side], meet: &BTreeSet<(usize, usize)>, bend: u32) -> Vec<Pair> {
    let of = |room: usize| (sides.iter().enumerate()).filter(move |(_, s)| s.room == room);
    let mut pairs = Vec::new();
    for &(a, b) in meet {
        for (i, from) in of(a) {
            for (j, to) in of(b) {
                let cost = (from.fronts.iter())
                    .flat_map(|p| to.fronts.iter().map(move |q| (*p, *q)))
                    .map(|(p, q)| length(p, q) + bend * bends((p, from.dir), (q, to.dir)))
                    .min();
                pairs.extend(cost.map(|cost| Pair { ends: [i, j], cost }));
            }
        }
    }
    pairs
}

fn length(p: Pos, q: Pos) -> u32 {
    p.x.abs_diff(q.x) + p.y.abs_diff(q.y)
}

/// The fewest bends between a doorway that leads `out` to `p` and one that leads `back` to `q`,
/// were there only rock.
fn bends((p, out): (Pos, Dir), (q, back): (Pos, Dir)) -> u32 {
    let ((ox, oy), (bx, by)) = (out.delta(), back.delta());
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let ahead = dx * ox + dy * oy >= 0;
    let facing = dx * bx + dy * by <= 0;
    if out == back {
        2
    } else if out == back.opposite() {
        match (ahead, dx * oy == 0 && dy * ox == 0) {
            (true, true) => 0,
            (true, false) => 2,
            (false, _) => 4,
        }
    } else if ahead && facing {
        1
    } else {
        3
    }
}

struct Graph {
    sides: Vec<Side>,
    links: Vec<Pair>,
}

impl Graph {
    fn rooms(&self, pair: &Pair) -> [usize; 2] {
        pair.ends.map(|i| self.sides[i].room)
    }

    fn join(&mut self, pair: Pair) {
        self.links.push(pair);
        for i in pair.ends {
            self.sides[i].corridors += 1;
        }
    }

    /// A corridor's cost with what its sides ask for the ones they have. A room's only side asks
    /// nothing: there is no other.
    fn price(&self, pair: &Pair) -> u32 {
        let sides = pair.ends.map(|i| &self.sides[i]);
        let crowd = sides.map(|s| if s.only { 0 } else { CROWD * s.corridors });
        pair.cost + crowd[0] + crowd[1]
    }

    /// For each of `pairs` whose rooms no corridor joins yet: the way round between its ends today,
    /// its price, and the pair.
    fn ways_round(&self, pairs: &[Pair]) -> Vec<(u32, u32, Pair)> {
        let joined: BTreeSet<[usize; 2]> = self.links.iter().map(|l| self.rooms(l)).collect();
        let steps = self.steps();
        let mut walks: Vec<Option<Vec<u32>>> = vec![None; self.sides.len()];
        let mut ways = Vec::new();
        for pair in pairs.iter().filter(|p| !joined.contains(&self.rooms(p))) {
            let [a, b] = pair.ends;
            let round = walks[a].get_or_insert_with(|| walk(&steps, a))[b];
            if round != u32::MAX {
                ways.push((round, self.price(pair).max(LEAST), *pair));
            }
        }
        ways
    }

    /// From each side, the sides one step away and how far: across its room, and along its
    /// corridors.
    fn steps(&self) -> Vec<Vec<(usize, u32)>> {
        let middle = |s: &Side| s.fronts[s.fronts.len() / 2];
        let mut steps: Vec<Vec<(usize, u32)>> = (self.sides.iter().enumerate())
            .map(|(i, side)| {
                (self.sides.iter().enumerate())
                    .filter(|(j, s)| s.room == side.room && *j != i)
                    .map(|(j, s)| (j, length(middle(side), middle(s))))
                    .collect()
            })
            .collect();
        for &Pair { ends: [a, b], cost } in &self.links {
            steps[a].push((b, cost));
            steps[b].push((a, cost));
        }
        steps
    }
}

/// How far every side is from side `start`, by `steps`.
fn walk(steps: &[Vec<(usize, u32)>], start: usize) -> Vec<u32> {
    let mut dist = vec![u32::MAX; steps.len()];
    dist[start] = 0;
    let mut heap = BinaryHeap::from([Reverse((0, start))]);
    while let Some(Reverse((d, at))) = heap.pop() {
        if d > dist[at] {
            continue;
        }
        for &(to, step) in &steps[at] {
            if d + step < dist[to] {
                dist[to] = d + step;
                heap.push(Reverse((d + step, to)));
            }
        }
    }
    dist
}
