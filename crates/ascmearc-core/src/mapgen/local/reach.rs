//! Getting around a local area: game trails, joining every walkable pocket to the rest (small
//! ones are grown over instead), and the checks every area must pass.
//!
//! The rim is the world's (`land.rs`, the rim rule): nothing here clears a rim cell. The ways out
//! are the walkable cells the rim already has: the way ports (`ports.rs`, which keep a way out on
//! the sides §7.5 of docs/design/level-generators.md names) and whatever the fields leave open,
//! each joined to the inside by a way cleared inside.

use super::super::connect::{cheapest_path, flood};
use super::land::{Claim, Land};
use super::ports::{Port, PortKind};
use super::water::{course, line4, point_on};
use crate::content::{Content, LevelTemplate, validate_route};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;
use std::collections::BTreeMap;

/// Whether `p` is a way: walkable, or a closed door (a field's gate, `farm.rs`), which whoever
/// comes opens. The join and the checks count ways, as `connect::validate` does in a dungeon.
fn is_way(land: &Land, p: Pos) -> bool {
    land.is_walkable(p)
        || land
            .get(p)
            .is_some_and(|t| land.content.terrain(t).is_closed_door())
}

/// Pockets this small are grown over rather than joined to the rest.
const SMALL_POCKET: usize = 12;

/// How dear a dry way finds a ford through deep water ([`clear`] lays shallow water there).
const FORD: u32 = 20;

/// How hard it is to clear a way through `p` (`None`: never, e.g. ruins). Walkable cells cost 1.
fn clearing_cost(land: &Land, p: Pos) -> Option<u32> {
    if is_way(land, p) {
        return Some(1);
    }
    if land.is_laid(p) {
        return None;
    }
    let t = land.get(p)?;
    let k = land.kit;
    Some(if t == k.crag || t == k.standing_stone {
        14
    } else if t == k.boulder {
        8
    } else if t == k.pine || t == k.spruce {
        7
    } else {
        5
    })
}

/// Clears `path` down to the area's ground where it is blocked, and fords deep water with
/// shallow water (so no dry ground ever borders the deep).
fn clear(land: &mut Land, path: &[Pos]) {
    for &p in path {
        if land.get(p) == Some(land.kit.deep_water) {
            land.set(p, land.kit.shallow_water);
        } else if !is_way(land, p) {
            land.set(p, land.ground);
        }
    }
}

/// How dear a dry way finds a cell of water to wade ([`dry_way`]), against 1 for dry ground.
const WADING: u32 = 6;
/// How dear a dry way finds an obstacle it clears (a tree, a bush).
const CLEARING: u32 = 4;

/// A way from the rim cells `from` (a way port's) to the middle that may wade but prefers dry
/// ground (the fen, docs/design/level-generators.md §6.4): the cheapest path where a cell of
/// water costs [`WADING`] and an obstacle [`CLEARING`], cleared down to the ground, deep water
/// forded. Where it would wade more than `wade` cells in a row, a cell is left dry (the area's
/// ground, any deep water beside it made shallow), so a side always has a mostly dry way in.
/// It never changes the rim.
pub(super) fn dry_way(land: &mut Land, from: &[Pos], wade: usize) {
    let (w, h) = (land.width(), land.height());
    let k = land.kit;
    let starts: Vec<(Pos, u32)> = from.iter().map(|p| (*p, 0)).collect();
    let cost = |p: Pos| {
        if land.on_edge(p) {
            return from.contains(&p).then_some(1);
        }
        let t = land.get(p)?;
        if t == k.deep_water {
            Some(FORD)
        } else if land.is_walkable(p) {
            Some(if land.is_water(p) { WADING } else { 1 })
        } else if land.is_laid(p) {
            None
        } else {
            Some(CLEARING)
        }
    };
    let middle = land.center();
    let Some(path) = cheapest_path(w, h, &starts, cost, |p| p == middle, 1) else {
        return;
    };
    clear(land, &path);
    let mut run = 0;
    for p in path {
        if !land.is_water(p) || land.on_edge(p) {
            run = 0;
            continue;
        }
        run += 1;
        if run > wade {
            land.set(p, land.ground);
            land.set_claim(p, Claim::Clear);
            for d in Dir::ALL {
                if land.get(p.step(d)) == Some(k.deep_water) {
                    land.set(p.step(d), k.shallow_water);
                }
            }
            run = 0;
        }
    }
}

/// A game trail from `from` out to side `side`, one cell wide and winding, cleared of trees and
/// thickets down to the ground (water, roads, and ruins are laid for good: it crosses them).
pub(super) fn trail(land: &mut Land, rng: &mut Rng, from: Pos, side: Dir) {
    let target = point_on(land, rng, side, 10);
    let points = course(rng, from, target, 3, 8);
    for pair in points.windows(2) {
        for p in line4(pair[0], pair[1]) {
            if land.in_bounds(p) && !land.is_laid(p) && !land.is_dry_footing(p) {
                land.set(p, land.ground);
            }
        }
    }
}

/// The walkable cell nearest the middle, on dry footing if any (rows count double).
pub(super) fn start(land: &Land) -> Option<Pos> {
    let c = land.center();
    land.cells()
        .filter(|p| land.is_walkable(*p) && !land.is_water(*p) && !land.on_edge(*p))
        .min_by_key(|p| {
            let (dx, dy) = (p.x - c.x, 2 * (p.y - c.y));
            (!land.is_dry_footing(*p), dx * dx + dy * dy, p.y, p.x)
        })
}

/// How hard the last attempt finds it to clear a way through `p` ([`join`]): as
/// [`clearing_cost`], and through what is laid inside (water, ruins) too, dearly; never through
/// the rim.
fn forced_cost(land: &Land, p: Pos) -> Option<u32> {
    match clearing_cost(land, p) {
        None if !land.on_edge(p) => Some(30),
        cost => cost,
    }
}

/// The walkable cells 4-connected to each other but not to `main`, pocket by pocket in the order
/// of their first cell, each pocket's cells row by row.
fn pockets(land: &Land, main: &Grid<bool>) -> Vec<Vec<Pos>> {
    let (w, h) = (land.width(), land.height());
    let mut seen = Grid::new(w, h, false);
    let mut pockets = Vec::new();
    for p in land.cells() {
        if seen[p] || main[p] || !is_way(land, p) {
            continue;
        }
        let mut cells = vec![p];
        seen[p] = true;
        let mut i = 0;
        while let Some(&c) = cells.get(i) {
            i += 1;
            for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                let q = c.step(d);
                if land.in_bounds(q) && !seen[q] && is_way(land, q) {
                    seen[q] = true;
                    cells.push(q);
                }
            }
        }
        cells.sort_by_key(|c| (c.y, c.x));
        pockets.push(cells);
    }
    pockets
}

/// Adds to `main` every walkable cell 4-connected to `from`'s cells that it lacks.
fn grow(land: &Land, main: &mut Grid<bool>, from: &[Pos]) {
    let mut queue: Vec<Pos> = from.iter().copied().filter(|p| is_way(land, *p)).collect();
    for p in &queue {
        main[*p] = true;
    }
    while let Some(c) = queue.pop() {
        for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = c.step(d);
            if land.in_bounds(q) && !main[q] && is_way(land, q) {
                main[q] = true;
                queue.push(q);
            }
        }
    }
}

/// Makes every walkable cell reachable from `start` (4-connected, stricter than the player's
/// 8-way steps, through ways: walkable cells and closed gates, [`is_way`]): small pockets are
/// grown over with what surrounds them, larger ones and any on the rim get a way cleared to the
/// rest. Fails if a pocket cannot be joined.
///
/// The pockets are found once and taken in the order of their first cell: no two touch, so
/// growing one over leaves the others as they were, and a way cleared from one joins it, and any
/// it passes, to the rest.
///
/// The `last` attempt's join cannot fail (docs/design/continuous-world.md §8.6): it clears a way
/// through what is laid inside (water, ruins) when nothing else leads there, and a pocket that
/// still has none (a lone walkable corner, the only rim cell with no cell inside beside it) is
/// grown over, the corner too.
#[cfg(test)]
pub(super) fn join(land: &mut Land, start: Pos, last: bool) -> Option<()> {
    join_banks(land, (start, &[]), last)
}

/// [`join`], the cells reachable from each of `banks` as well as from `start`: the banks a
/// river's band parts the square into ([`banks`]), each joined in itself, none to another.
pub(super) fn join_banks(land: &mut Land, (start, banks): (Pos, &[Pos]), last: bool) -> Option<()> {
    let (w, h) = (land.width(), land.height());
    let mut rounds = if last {
        usize::MAX
    } else {
        land.per_cells(200) as usize
    };
    let mut main = flood(w, h, start, |p| is_way(land, p));
    grow(land, &mut main, banks);
    for cells in pockets(land, &main) {
        // Joined to the rest by a way cleared from an earlier pocket.
        if main[cells[0]] {
            continue;
        }
        if rounds == 0 {
            break;
        }
        rounds -= 1;
        let fixed = cells.iter().any(|p| land.is_laid(*p));
        if cells.len() <= SMALL_POCKET && !fixed {
            let filler = surrounding(land, &cells);
            for p in cells {
                land.set(p, filler);
            }
            continue;
        }
        let starts: Vec<(Pos, u32)> = cells.iter().map(|p| (*p, 0)).collect();
        let cost = |p| match last {
            true => forced_cost(land, p),
            false => clearing_cost(land, p),
        };
        match cheapest_path(w, h, &starts, cost, |p| main[p], 2) {
            Some(path) => {
                clear(land, &path);
                grow(land, &mut main, &path);
            }
            None if last => {
                let filler = surrounding(land, &cells);
                for p in cells {
                    land.overgrow(p, filler);
                }
            }
            None => return None,
        }
    }
    Some(())
}

/// The banks a river's band parts the square into (#3433), but the one `start` lies on: for each
/// piece of the square the band's deep water (`divide`) leaves (4-connected) that has a walkable
/// rim cell, its first one, row by row. The river is crossed by a bridge or a ford, or swum: a
/// bank need not be joined to the other, only in itself, and it keeps its own ways out on the
/// rim (`ports.rs`'s dry runs). A piece with no walkable rim cell (an islet) has none: the join
/// reaches it from the rest.
pub(super) fn banks(land: &Land, divide: &Grid<bool>, start: Pos) -> Vec<Pos> {
    let size = (land.width(), land.height());
    banks_in(size, divide, |p| is_way(land, p), start)
}

/// The banks of a made `level` (the start its own), the river's deep water read again from
/// the square's `setting` as the generator lays it (`water::sides`), before any road fords it.
#[cfg(test)]
pub(super) fn banks_of(
    level: &LevelTemplate,
    content: &Content,
    (setting, kit): (&super::Setting, super::Kit),
) -> Vec<Pos> {
    let mut land = Land::new(content, kit, setting.world, setting.ground, setting.size);
    let divide = super::water::sides(&mut land, setting);
    let terrain = &level.terrain;
    let size = (terrain.width(), terrain.height());
    let def = |p: Pos| terrain.get(p).map(|t| content.terrain(*t));
    let way = |p: Pos| def(p).is_some_and(|d| d.walkable || d.is_closed_door());
    let start = level
        .player_start
        .unwrap_or(Pos::new(size.0 / 2, size.1 / 2));
    banks_in(size, &divide, way, start)
}

/// [`banks`] over a `(w, h)` square whose ways `way` says.
fn banks_in(
    (w, h): (i32, i32),
    divide: &Grid<bool>,
    way: impl Fn(Pos) -> bool,
    start: Pos,
) -> Vec<Pos> {
    if !divide.cells().contains(&true) {
        return Vec::new();
    }
    let mut piece: Grid<Option<usize>> = Grid::new(w, h, None);
    let mut count = 0;
    let cells = || (0..h).flat_map(move |y| (0..w).map(move |x| Pos::new(x, y)));
    let on_edge = |p: Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
    for p in cells() {
        if divide[p] || piece[p].is_some() {
            continue;
        }
        let reached = flood(w, h, p, |q| !divide[q]);
        for (q, r) in reached.iter() {
            if *r {
                piece[q] = Some(count);
            }
        }
        count += 1;
    }
    let mut firsts: Vec<Option<Pos>> = vec![None; count];
    for p in cells() {
        if let Some(i) = piece[p]
            && firsts[i].is_none()
            && on_edge(p)
            && way(p)
        {
            firsts[i] = Some(p);
        }
    }
    let home = piece[start];
    (firsts.into_iter().enumerate())
        .filter(|(i, _)| Some(*i) != home)
        .filter_map(|(_, p)| p)
        .collect()
}

/// Closes a corner whose two rim neighbours are blocked, which nothing could join (a field
/// pass: it depends on the rim alone, so every attempt closes the same).
pub(super) fn close_corners(land: &mut Land) {
    let (w, h) = (land.width(), land.height());
    for p in [
        Pos::new(0, 0),
        Pos::new(w - 1, 0),
        Pos::new(0, h - 1),
        Pos::new(w - 1, h - 1),
    ] {
        let beside = [
            Pos::new(if p.x == 0 { 1 } else { w - 2 }, p.y),
            Pos::new(p.x, if p.y == 0 { 1 } else { h - 2 }),
        ];
        let shut = |q: &Pos| !land.is_walkable(*q);
        if land.is_walkable(p)
            && land.claim(p) == Claim::Rim
            && beside.iter().all(shut)
            && let Some(t) = land.get(beside[0])
        {
            land.set_by_field(p, t);
        }
    }
}

/// The most common obstacle bordering `pocket` (the area's leafy tree if none).
fn surrounding(land: &Land, cells: &[Pos]) -> crate::content::TerrainId {
    let mut counts: BTreeMap<crate::content::TerrainId, usize> = BTreeMap::new();
    for p in cells {
        for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = p.step(d);
            // A pocket's own cells are walkable: only what borders it counts.
            if let Some(t) = land.get(q)
                && !land.is_walkable(q)
            {
                *counts.entry(t).or_default() += 1;
            }
        }
    }
    counts
        .into_iter()
        .max_by_key(|(t, n)| (*n, std::cmp::Reverse(*t)))
        .map_or(land.kit.tree, |(t, _)| t)
}

/// Why a generated local area is not acceptable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Invalid {
    NoStart,
    Unreachable(Pos),
    /// No walkable cell on the rim: no way out.
    NoWayOut,
    BadFlow(Pos),
    BadPatrol(String),
    /// A port's rim cell is not what its port says.
    BadPort(Pos),
    /// A port's rim cell is not joined to the inside.
    PortCutOff(Pos),
}

/// The last attempt's check (docs/design/continuous-world.md §8.6 "O8's terms"): only what a
/// seamless world needs, the start walkable and every walkable cell reachable from it
/// (4-connected, through walkable cells and closed doors); the rim is the world's by the rim rule (`land.rs`).
pub(super) fn validate_joined(
    level: &LevelTemplate,
    content: &Content,
    banks: &[Pos],
) -> Result<(), Invalid> {
    let terrain = &level.terrain;
    let (w, h) = (terrain.width(), terrain.height());
    let walkable = |p: Pos| terrain.get(p).is_some_and(|t| content.terrain(*t).walkable);
    let way = |p: Pos| {
        terrain.get(p).is_some_and(|t| {
            let def = content.terrain(*t);
            def.walkable || def.is_closed_door()
        })
    };
    let start = level
        .player_start
        .filter(|p| walkable(*p))
        .ok_or(Invalid::NoStart)?;
    let reached = flood_banks(w, h, (start, banks), way);
    match terrain.iter().find(|(p, _)| walkable(*p) && !reached[*p]) {
        Some((p, _)) => Err(Invalid::Unreachable(p)),
        None => Ok(()),
    }
}

/// Checks a generated local area: the start is walkable; every walkable cell is reachable from it
/// (4-connected, through walkable cells and closed doors, a field's gates), so a walkable rim cell, which there must be, is joined to every arrival (§7.5:
/// a way out); every port's rim cells are what the port says (road or `kit`'s bridge for a road,
/// a crossing's own surface over the river, `crossing.rs`; the area's open ground for a way, shallow water for a stream, or a band's water where it runs
/// into one, deep where it runs into a lake) and joined to the inside, but for deep water; running
/// water and only running water has a flow; and patrols stay on walkable terrain and loop.
pub(super) fn validate(
    level: &LevelTemplate,
    content: &Content,
    kit: super::Kit,
    (ports, banks): (&[Port], &[Pos]),
) -> Result<(), Invalid> {
    let terrain = &level.terrain;
    let (w, h) = (terrain.width(), terrain.height());
    let walkable = |p: Pos| terrain.get(p).is_some_and(|t| content.terrain(*t).walkable);
    let way = |p: Pos| {
        terrain.get(p).is_some_and(|t| {
            let def = content.terrain(*t);
            def.walkable || def.is_closed_door()
        })
    };
    let start = level
        .player_start
        .filter(|p| walkable(*p))
        .ok_or(Invalid::NoStart)?;
    let reached = flood_banks(w, h, (start, banks), way);
    if let Some((p, _)) = terrain.iter().find(|(p, _)| walkable(*p) && !reached[*p]) {
        return Err(Invalid::Unreachable(p));
    }
    let on_rim = |p: Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
    if !terrain.iter().any(|(p, _)| on_rim(p) && walkable(p)) {
        return Err(Invalid::NoWayOut);
    }
    let kit = Some(kit);
    let road = kit.map(|k| [k.road, k.bridge]);
    let stream = kit.map(|k| [k.shallow_water, k.water, k.running_water, k.deep_water]);
    let deep = |t: Option<crate::content::TerrainId>| t.is_some() && t == kit.map(|k| k.deep_water);
    for port in ports {
        for p in port.cells((w, h)) {
            let t = terrain.get(p).copied();
            let right = match port.kind {
                PortKind::Road => t.is_some_and(|t| road.is_some_and(|r| r.contains(&t))),
                PortKind::Lane => t.is_some() && t == kit.map(|k| k.road),
                PortKind::Way => t.is_some() && t == level.floor,
                PortKind::Stream => t.is_some_and(|t| stream.is_some_and(|s| s.contains(&t))),
            };
            if !right {
                return Err(Invalid::BadPort(p));
            }
            // A stream running out into a lake's deep water (the band's, laid as the lake
            // across lies) is the lake's, not a way: nobody wades it.
            if !reached[p] && !deep(t) {
                return Err(Invalid::PortCutOff(p));
            }
        }
    }
    for (p, t) in terrain.iter() {
        if content.terrain(*t).flows() != level.flow.contains_key(&p) {
            return Err(Invalid::BadFlow(p));
        }
    }
    for spawn in &level.creatures {
        validate_route(level, content, spawn).map_err(Invalid::BadPatrol)?;
    }
    Ok(())
}

/// The cells 4-connected through `way` to `start` or to any of `banks` ([`banks`]).
fn flood_banks(
    w: i32,
    h: i32,
    (start, banks): (Pos, &[Pos]),
    way: impl Fn(Pos) -> bool,
) -> Grid<bool> {
    let mut reached = flood(w, h, start, &way);
    for bank in banks {
        if !reached[*bank] {
            for (p, r) in flood(w, h, *bank, &way).iter() {
                if *r {
                    reached[p] = true;
                }
            }
        }
    }
    reached
}

/// Where a player walking in from side `side` (any of the 8 directions; a corner allows either
/// of its sides) arrives: a walkable edge cell near the middle of that side (or the corner):
/// on the road if one leaves the area there (it comes from a road on the overworld), else on
/// dry footing if there is any, trading a few steps along the side for open ground around it
/// (rather than a thicket).
pub fn arrival(
    terrain: &Grid<crate::content::TerrainId>,
    content: &Content,
    side: Dir,
) -> Option<Pos> {
    let road = super::Kit::resolve(content)
        .ok()
        .map(|k| [k.road, k.bridge]);
    let on_road = |t: &crate::content::TerrainId| road.is_some_and(|r| r.contains(t));
    let (w, h) = (terrain.width(), terrain.height());
    let (dx, dy) = side.delta();
    let target = Pos::new(
        match dx {
            -1 => 0,
            1 => w - 1,
            _ => w / 2,
        },
        match dy {
            -1 => 0,
            1 => h - 1,
            _ => h / 2,
        },
    );
    let on = |p: Pos| {
        (dx == -1 && p.x == 0)
            || (dx == 1 && p.x == w - 1)
            || (dy == -1 && p.y == 0)
            || (dy == 1 && p.y == h - 1)
    };
    let walkable = |p: Pos| terrain.get(p).is_some_and(|t| content.terrain(*t).walkable);
    // Blocked cells (or none: off the map) within 3 columns and 2 rows.
    let closed = |p: Pos| {
        (-2..=2)
            .flat_map(|dy| (-3..=3).map(move |dx| Pos::new(p.x + dx, p.y + dy)))
            .filter(|q| !walkable(*q))
            .count() as i32
    };
    terrain
        .iter()
        .filter(|(p, _)| on(*p) && walkable(*p))
        .min_by_key(|(p, t)| {
            let wet = content.terrain(**t).move_cost > 100;
            let (ex, ey) = (p.x - target.x, 2 * (p.y - target.y));
            (
                !on_road(t),
                wet,
                ex * ex + ey * ey + 40 * closed(*p),
                p.y,
                p.x,
            )
        })
        .map(|(p, _)| p)
}
