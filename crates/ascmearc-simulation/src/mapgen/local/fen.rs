//! The fen: the swamp. Everything is read from the
//! wetness world field against the land's water level (`levels.wetness`, drawn towards the
//! neighbours' near each side, `fields.rs`), in bands the land's numbers give
//! (`generator = { kind = "fen", ... }` in `data/lands.toml`, [`Fen`]):
//!
//! - above the water level, shallow water, laid for good; far above it (`deep`), deep water,
//!   but only off the rim and where water lies all around, so dry ground never borders it and
//!   its shore is always waded to;
//! - just below the level (`shore`), the land's marsh with reeds (`reeds` per thousand, by a
//!   hash of the world cell); below that, plain marsh;
//! - from `hummock` below the level on, grass hummocks: trees where the canopy also rises above
//!   its level (`trees` per thousand, the woods every land reads, so a forest's edge carries on
//!   into the fen), and dead trees (`dead_trees` per thousand).
//!
//! These bands are field passes: they write the rim too, from the fields and hashes of world
//! cells alone (the rim rule, `land.rs`). Then, inside the rim:
//!
//! - **channels** ([`channels`]): the pools are joined, one network for each stretch of low
//!   ground (anything below the hummocks), each pool to the network by shallow water along the
//!   lowest path to it;
//! - **dry ways** (`reach::dry_way`): from every way port to the middle, a way that may wade but
//!   prefers dry ground, and never wades more than [`WADE`] cells in a row (a hummock of marsh
//!   is left in a longer stretch of water). So a side always has a mostly dry way to every
//!   other, and since it is the cheapest way over the land, it is never the straight one.
//!
//! No step draws from the square's stream: the fen is the same in every attempt, but for its
//! glade and ruins.

use super::super::connect::flood;
use super::fields::Fields;
use super::land::{Claim, Land};
use super::ports::{Port, PortKind};
use super::reach;
use crate::content::Fen;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The most cells of water in a row a dry way wades.
pub(super) const WADE: usize = 3;

/// Grows a fen with the numbers of `fen`, its dry ways leading in from the way `ports` (module
/// docs).
pub(super) fn grow(land: &mut Land, fields: &Fields, fen: &Fen, ports: &[Port]) {
    bands(land, fields, fen);
    deep(land, fields, fen);
    channels(land, fields, fen);
    let size = (land.width(), land.height());
    for port in ports.iter().filter(|p| p.kind == PortKind::Way) {
        reach::dry_way(land, &port.cells(size), WADE);
    }
}

/// The water, the shore's reeds, and the hummocks, by the wetness at each cell.
fn bands(land: &mut Land, fields: &Fields, fen: &Fen) {
    let (k, world) = (land.kit, land.world);
    let share = |n: u32| n as i32;
    for p in land.cells() {
        let wet = fields.wet(p);
        if wet > 0 {
            if land.field_may_block(p) && land.is_walkable(p) && !land.is_water(p) {
                land.set_by_field(p, k.shallow_water);
                land.set_claim(p, Claim::Fixed);
            }
            continue;
        }
        if !land.may_cover(p) || land.get(p) != Some(land.ground) {
            continue;
        }
        let may_block = land.field_may_block(p);
        if wet > -fen.shore {
            if world.hash("fen_reeds", p, 1000) < share(fen.reeds) {
                land.set_by_field(p, k.reeds);
            }
        } else if wet <= -fen.hummock {
            let t = if may_block
                && fields.depth(p) > 0
                && world.hash("fen_tree", p, 1000) < share(fen.trees)
            {
                k.tree
            } else if may_block && world.hash("fen_dead_tree", p, 1000) < share(fen.dead_trees) {
                k.dead_tree
            } else {
                k.grass
            };
            land.set_by_field(p, t);
        }
    }
}

/// Deep water far above the water level, off the rim, where water lies all around, and none that
/// cuts off an island ([`reach_islands`]).
fn deep(land: &mut Land, fields: &Fields, fen: &Fen) {
    let k = land.kit;
    let deep: Vec<Pos> = (land.cells())
        .filter(|p| {
            fields.wet(*p) > fen.deep
                && !land.on_edge(*p)
                && land.get(*p) == Some(k.shallow_water)
                && Dir::ALL.iter().all(|d| land.is_water(p.step(*d)))
        })
        .collect();
    for &p in &deep {
        land.set(p, k.deep_water);
    }
    reach_islands(land, &deep);
}

/// Leaves shallow, ring by ring from the island out, what of the `deep` water shuts walkable
/// ground off: from the middle, and where something else parts the square (a river), on each other
/// part from its first walkable rim cell.
pub(super) fn reach_islands(land: &mut Land, deep: &[Pos]) {
    let k = land.kit;
    let (w, h, middle) = (land.width(), land.height(), land.center());
    if deep.is_empty() {
        return;
    }
    let pools: BTreeSet<Pos> = deep.iter().copied().collect();
    let (mut starts, mut parts): (Vec<Pos>, Vec<Grid<bool>>) = Default::default();
    let rim = land.cells().filter(|p| land.on_edge(*p));
    for p in std::iter::once(middle).chain(rim) {
        if land.is_walkable(p) && !parts.iter().any(|part| part[p]) {
            starts.push(p);
            parts.push(flood(w, h, p, |q| {
                land.is_walkable(q) || pools.contains(&q)
            }));
        }
    }
    loop {
        let reached: Vec<Grid<bool>> = (starts.iter())
            .map(|&p| flood(w, h, p, |q| land.is_walkable(q)))
            .collect();
        let shut = |q: Pos| land.is_walkable(q) && !reached.iter().any(|r| r[q]);
        let cut: Vec<Pos> = (deep.iter().copied())
            .filter(|p| land.get(*p) == Some(k.deep_water))
            .filter(|p| {
                [Dir::N, Dir::E, Dir::S, Dir::W]
                    .iter()
                    .any(|d| shut(p.step(*d)))
            })
            .collect();
        if cut.is_empty() {
            return;
        }
        for p in cut {
            land.set(p, k.shallow_water);
        }
    }
}

/// Joins the pools by channels of shallow water, along the lowest paths between them: every cell
/// of low ground (below the hummocks, off the rim) is given the pool nearest it over the ground,
/// dearer the higher it lies; where two pools' grounds meet, the two paths through that meeting
/// join them; and of those joins, the cheapest that link every pool of a stretch of low ground
/// are dug (a spanning tree, cheapest first).
fn channels(land: &mut Land, fields: &Fields, fen: &Fen) {
    let (w, h) = (land.width(), land.height());
    let low = |p: Pos| land.in_bounds(p) && !land.on_edge(p) && fields.wet(p) > -fen.hummock;
    let pool = |p: Pos| low(p) && land.is_water(p);
    // Dearer the higher the ground lies: the lowest path.
    let cost = |p: Pos| {
        let open = land.is_water(p) || (land.may_block(p) && land.is_walkable(p));
        (low(p) && open).then(|| 1 + (-fields.wet(p)).max(0) as u32 / 8)
    };
    // The pools, each numbered by its first cell.
    let mut owner: Grid<Option<usize>> = Grid::new(w, h, None);
    let mut pools = 0;
    for first in land.cells() {
        if owner[first].is_some() || !pool(first) {
            continue;
        }
        owner[first] = Some(pools);
        let mut queue = vec![first];
        while let Some(p) = queue.pop() {
            for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                let q = p.step(d);
                if pool(q) && owner[q].is_none() {
                    owner[q] = Some(pools);
                    queue.push(q);
                }
            }
        }
        pools += 1;
    }
    if pools < 2 {
        return;
    }
    // The ground nearest each pool, and the way back to it.
    let mut dist = Grid::new(w, h, u32::MAX);
    let mut back: Grid<Option<Pos>> = Grid::new(w, h, None);
    let mut heap = BinaryHeap::new();
    for p in land.cells().filter(|p| owner[*p].is_some()) {
        dist[p] = 0;
        heap.push(Reverse((0, p.y, p.x)));
    }
    while let Some(Reverse((d, y, x))) = heap.pop() {
        let p = Pos::new(x, y);
        if d > dist[p] {
            continue;
        }
        for dir in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = p.step(dir);
            let Some(c) = (!pool(q)).then(|| cost(q)).flatten() else {
                continue;
            };
            if d + c < dist[q] {
                dist[q] = d + c;
                owner[q] = owner[p];
                back[q] = Some(p);
                heap.push(Reverse((d + c, q.y, q.x)));
            }
        }
    }
    // Where two pools' grounds meet: the cheapest meeting of each pair.
    let mut meets: BTreeMap<(usize, usize), (u32, Pos, Pos)> = BTreeMap::new();
    for p in land.cells() {
        let Some(a) = owner[p] else { continue };
        for q in [p.step(Dir::E), p.step(Dir::S)] {
            let Some(&Some(b)) = owner.get(q) else {
                continue;
            };
            if a == b {
                continue;
            }
            let weight = dist[p].saturating_add(dist[q]);
            let key = (a.min(b), a.max(b));
            let better = meets.get(&key).is_none_or(|(w, ..)| weight < *w);
            if better {
                meets.insert(key, (weight, p, q));
            }
        }
    }
    let mut joins: Vec<_> = meets
        .into_iter()
        .map(|(k, (w, p, q))| (w, k, p, q))
        .collect();
    joins.sort_unstable();
    let mut root: Vec<usize> = (0..pools).collect();
    let find = |root: &mut Vec<usize>, mut i: usize| {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    };
    for (_, (a, b), p, q) in joins {
        let (ra, rb) = (find(&mut root, a), find(&mut root, b));
        if ra == rb {
            continue;
        }
        root[ra] = rb;
        for start in [p, q] {
            let mut at = Some(start);
            while let Some(c) = at {
                if !land.is_water(c) {
                    land.set(c, land.kit.shallow_water);
                    land.set_claim(c, Claim::Fixed);
                }
                at = back[c];
            }
        }
    }
}
