//! Which rooms of a floor a corridor joins, and at which of their sides. The graph's nodes
//! are the sides of rooms, so two rooms that face each other are near and two that turn their
//! backs are far: a corridor costs its length and its bends, and more on a side that has one
//! already, so a room is walked through and not only into.
//!
//! 1. The ordinary rooms are joined first, each time by the cheapest corridor between two parts
//!    still apart, among rooms whose regions meet (or meet the same hand-made room: the way goes
//!    round it).
//! 2. Then each hand-made room hangs on the cheapest side of one of them, and each other side of it
//!    with a doorway on the cheapest it faces, so no corridor turns back round it to reach that
//!    door. No room is reached only through one, as what stands in it (a lock, a secret door) may
//!    shut it. The `>`'s room of a floor with seals hangs by one side: every other room is then
//!    before the gates, with room for their stones.

use crate::regions::NOBODY;
use crate::{CARDINALS, Dir, Grid, Pos};
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

/// What a side costs for each corridor it has.
const CROWD: u32 = 7;
/// What a corridor costs that must turn back round one of its rooms: more than any that need not,
/// so only a hand-made room with no entrance on the right side has one.
const AWAY: u32 = 60;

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
/// out, how many of the rooms, the first ones, are hand-made, and an ordinary one that no
/// other is reached through either.
#[derive(Clone, Copy, Debug)]
pub struct Rooms<'a> {
    pub fronts: &'a [Vec<(Pos, Dir)>],
    pub boxes: usize,
    pub last: Option<usize>,
}

impl Rooms<'_> {
    /// The rooms no other is reached through.
    fn hung(&self) -> impl Iterator<Item = usize> {
        (0..self.boxes).chain(self.last)
    }

    fn is_hung(&self, room: usize) -> bool {
        self.hung().any(|r| r == room)
    }
}

/// The corridors that join all the rooms, in the order they are dug, each as the two rooms and the
/// sides it leaves them by.
pub fn plan(rooms: &Rooms, owner: &Grid<u16>, bend: u32) -> Option<Vec<[(usize, Dir); 2]>> {
    let n = rooms.fronts.len();
    let mut graph = Graph {
        sides: sides(rooms.fronts),
        links: Vec::new(),
    };
    let pairs = pairs(&graph.sides, &neighbours(owner, rooms), bend);
    // The part of the floor each room is joined to.
    let mut part: Vec<usize> = (0..n).collect();
    for _ in rooms.hung().count() + 1..n {
        let apart = pairs.iter().filter(|p| {
            let [a, b] = graph.rooms(p);
            !rooms.is_hung(a) && !rooms.is_hung(b) && part[a] != part[b]
        });
        let next = *apart.min_by_key(|p| graph.price(p))?;
        let [a, b] = graph.rooms(&next).map(|r| part[r]);
        part.iter_mut().filter(|p| **p == b).for_each(|p| *p = a);
        graph.join(next);
    }
    for hung in rooms.hung() {
        let its: Vec<Pair> = (pairs.iter().copied())
            .filter(|p| {
                let ends = graph.rooms(p);
                ends.contains(&hung) && ends.iter().filter(|r| rooms.is_hung(**r)).count() == 1
            })
            .collect();
        let first = *its.iter().min_by_key(|p| graph.price(p))?;
        graph.join(first);
        for side in (0..graph.sides.len()).filter(|_| hung < rooms.boxes) {
            if graph.sides[side].room == hung && !first.ends.contains(&side) {
                let faced = |p: &&Pair| p.ends.contains(&side) && p.cost < AWAY;
                let next = its.iter().filter(faced).min_by_key(|p| graph.price(p));
                if let Some(next) = next.copied() {
                    graph.join(next);
                }
            }
        }
    }
    let end = |i: usize| (graph.sides[i].room, graph.sides[i].dir);
    Some(graph.links.iter().map(|l| l.ends.map(end)).collect())
}

/// The rooms whose regions meet, lower index first; and every two that meet the same one of
/// [`Rooms::hung`].
fn neighbours(owner: &Grid<u16>, rooms: &Rooms) -> BTreeSet<(usize, usize)> {
    let mut meet = BTreeSet::new();
    for (p, &a) in owner.iter() {
        for q in [p.step(Dir::E), p.step(Dir::S)] {
            let b = owner.get(q).copied().unwrap_or(NOBODY);
            if a != b && a != NOBODY && b != NOBODY {
                meet.insert((usize::from(a.min(b)), usize::from(a.max(b))));
            }
        }
    }
    for hung in rooms.hung() {
        let round: Vec<usize> = (meet.iter())
            .filter(|(a, b)| *a == hung || *b == hung)
            .map(|(a, b)| if *a == hung { *b } else { *a })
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
                    .map(|(p, q)| way((p, from.dir), (q, to.dir), bend))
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

/// The price of the way between a doorway that leads `out` to `p` and one that leads `back` to
/// `q`, were there only rock: its length and its bends.
fn way((p, out): (Pos, Dir), (q, back): (Pos, Dir), bend: u32) -> u32 {
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let ahead = |(x, y): (i32, i32)| dx * x + dy * y >= 0;
    let (ox, oy) = out.delta();
    let bends = match out == back.opposite() {
        true if dx * oy == 0 && dy * ox == 0 => 0,
        true => 2,
        false => 1,
    };
    let round = match out != back && ahead(out.delta()) && ahead(back.opposite().delta()) {
        true => 0,
        false => AWAY,
    };
    length(p, q) + bend * bends + round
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// A hall between two rooms, a door at each end: each door leads to the room it faces.
    #[test]
    fn each_door_of_a_hall_has_its_own_corridor() {
        let (hall, west, east) = (0, 1, 2);
        let front = |x: i32, out: Dir| (Pos::new(x, 5), out);
        let fronts = [
            vec![front(9, Dir::W), front(21, Dir::E)],
            vec![front(5, Dir::E)],
            vec![front(25, Dir::W)],
        ];
        let mut owner = Grid::new(31, 11, 0);
        for (p, _) in Grid::new(31, 11, ()).iter() {
            owner[p] = [west, hall, east][p.x as usize / 11] as u16;
        }
        let rooms = Rooms {
            fronts: &fronts,
            boxes: 1,
            last: None,
        };
        let links = plan(&rooms, &owner, 3).expect("joined");
        for ends in [
            [(hall, Dir::W), (west, Dir::E)],
            [(hall, Dir::E), (east, Dir::W)],
        ] {
            assert!(links.contains(&ends), "{ends:?} in {links:?}");
        }
    }
}
