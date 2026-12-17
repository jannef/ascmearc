//! What a square of the world holds besides its land (docs/design/continuous-world.md §9.3,
//! §9.4; docs/design/ceaptun-chunks.md §3.1, §3.2; [`crate::content::Placed`]), stamped as the
//! square is made on the surface (`world/levels/surface.rs`), never in a local area of the map:
//!
//! - **a location's entrance** in the middle of its square, laid for good after the roads, which
//!   end at it; a hidden location's is the land's plain ground there until revealed;
//! - **a hand-made level**, centred: while the land is made, the level's map is a block laid for
//!   good, its outermost ring as the map has it and the rest `void`, so the land grows round it,
//!   joins every pocket to its ring, and is checked as any square (the level is whole and joined
//!   in itself); the map is laid in full once the land is made ([`paste`]), and its layers by the
//!   world as it commits the square ([`embed`]). Its streams run round it to a meeting place
//!   outside it. Its roads (§3.2): a road port on a side with one of the map's **road ends** lies
//!   in line with it (`ports.rs`, [`aligned`]: both squares of the edge compute it) and runs
//!   straight in; a road on a side with none, and a diagonal one, runs from its stub (or the
//!   cell inside the corner) round the level to the nearest road end, two cells wide; a **track
//!   end** is joined, one cell wide, to the nearest way or lane port. Each path is the cheapest
//!   way round what is laid ([`cheapest_path`]), never `road::lay`'s straight lines, so a road
//!   keeps to the margin of land the level leaves ([`MARGIN`]).
//!
//! Its watercourse (`content::Watercourse`, #3602), running water off two edges of its map, is fed
//! and carried on by its square's streams: their ports lie in line with the watercourse's ends
//! (`ports.rs`, [`aligned`]), and each runs straight in to its end (`water.rs`).
//!
//! A level is stamped only in a square it fits with [`MARGIN`] cells of land on every side.

use super::super::connect::cheapest_path;
use super::Setting;
use super::land::{Claim, Land};
use super::ports::{Port, PortKind};
use super::road::{pave, stubs};
use crate::chunk::Chunk;
use crate::content::{Content, LevelTemplate, MARGIN, Placed, TerrainId, centred};
use crate::geom::{Dir, Pos};
use std::collections::BTreeMap;

/// What a square of the world stamps, for the size it is made.
#[derive(Clone, Copy, Debug)]
pub(super) enum Stamp<'a> {
    /// A hand-made level with its top-left cell at `at`.
    Level { map: &'a LevelTemplate, at: Pos },
    /// A location's entrance in the middle: its terrain, or (hidden) `None`: the plain ground.
    Entrance(Option<TerrainId>),
}

impl<'a> Stamp<'a> {
    /// What `placed` stamps in a `size` square whose overworld cell is `cell` (a location's
    /// terrain); `None` for a level that does not fit with its margin.
    pub(super) fn of(placed: Placed<'a>, cell: TerrainId, size: (i32, i32)) -> Option<Self> {
        match placed {
            Placed::Level(_, map) => fits(map, size).then(|| Stamp::Level {
                map,
                at: centred(size, dims(map)),
            }),
            Placed::Entrance(_) => Some(Stamp::Entrance(Some(cell))),
            Placed::Hidden(_) => Some(Stamp::Entrance(None)),
        }
    }
}

fn dims(map: &LevelTemplate) -> (i32, i32) {
    (map.terrain.width(), map.terrain.height())
}

/// Whether `map` fits a `size` square with [`MARGIN`] cells of land on every side.
fn fits(map: &LevelTemplate, size: (i32, i32)) -> bool {
    let (w, h) = dims(map);
    w + 2 * MARGIN <= size.0 && h + 2 * MARGIN <= size.1
}

fn add(a: Pos, b: Pos) -> Pos {
    Pos::new(a.x + b.x, a.y + b.y)
}

/// How far along side `side` cell `p` lies: its column on a north or south side, else its row.
fn along(side: Dir, p: Pos) -> i32 {
    match side {
        Dir::N | Dir::S => p.x,
        _ => p.y,
    }
}

/// A run of `dirt_road` on a side of a placed map (docs/design/ceaptun-chunks.md §3.2): its
/// side, its first cell (the map's), and its width (two, a road end; one, a track end).
#[derive(Clone, Copy, Debug)]
struct End {
    side: Dir,
    at: Pos,
    width: i32,
}

/// The road and track ends of `map`, side by side in the order N, E, S, W, each side's from its
/// west or north end (the load check keeps every run to one or two cells).
fn ends(map: &LevelTemplate, road: TerrainId) -> Vec<End> {
    let (w, h) = dims(map);
    let sides = [
        (Dir::N, Pos::new(0, 0), (1, 0), w),
        (Dir::E, Pos::new(w - 1, 0), (0, 1), h),
        (Dir::S, Pos::new(0, h - 1), (1, 0), w),
        (Dir::W, Pos::new(0, 0), (0, 1), h),
    ];
    let mut found = Vec::new();
    for (side, from, (dx, dy), len) in sides {
        let mut k = 0;
        while k < len {
            let cell = |k: i32| Pos::new(from.x + dx * k, from.y + dy * k);
            if map.terrain.get(cell(k)) != Some(&road) {
                k += 1;
                continue;
            }
            let start = k;
            while k < len && map.terrain.get(cell(k)) == Some(&road) {
                k += 1;
            }
            found.push(End {
                side,
                at: cell(start),
                width: (k - start).min(2),
            });
        }
    }
    found
}

/// Where on side `side` of the `size` square of overworld cell `pos` of campaign `campaign` its
/// port of `kind` lies, if a placed level's end decides it: a road's by a road end, a stream's by
/// an end of the watercourse ([`Content::watercourse`]); the square's own level's end on that side,
/// else the one of the level across the edge on the facing side. Both squares of the edge compute
/// it alike from the world's data and the map.
pub(super) fn aligned(
    content: &Content,
    (campaign, pos): (&str, Pos),
    (side, kind): (Dir, PortKind),
    size: (i32, i32),
) -> Option<i32> {
    let end_on = |cell: Pos, side: Dir| {
        let Some(Placed::Level(id, map)) = content.placed_at(campaign, Chunk::new(cell.x, cell.y))
        else {
            return None;
        };
        if !fits(map, size) {
            return None;
        }
        let end = match kind {
            PortKind::Road => {
                let road = content.terrain_id("dirt_road")?;
                (ends(map, road).into_iter())
                    .find(|e| e.side == side && e.width == 2)
                    .map(|e| e.at)
            }
            PortKind::Stream => {
                let watercourse = content.watercourse(id, map).ok()??;
                ([watercourse.into, watercourse.out].into_iter())
                    .find_map(|(s, at)| (s == side).then_some(at))
            }
            PortKind::Lane | PortKind::Way => None,
        }?;
        Some(along(side, add(centred(size, dims(map)), end)))
    };
    end_on(pos, side).or_else(|| end_on(pos.step(side), side.opposite()))
}

/// The cells of the map at `at`, as a test.
fn block_holds((at, (w, h)): (Pos, (i32, i32)), p: Pos) -> bool {
    (at.x..at.x + w).contains(&p.x) && (at.y..at.y + h).contains(&p.y)
}

/// Lays the level `map` at `at` as a block (module docs): its ring as the map has it, the rest
/// `void`, all laid for good.
pub(super) fn block(land: &mut Land, map: &LevelTemplate, at: Pos) {
    let (w, h) = dims(map);
    for (p, &t) in map.terrain.iter() {
        let ring = p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
        let q = add(at, p);
        land.set(q, if ring { t } else { land.kit.void });
        land.set_claim(q, Claim::Fixed);
    }
}

/// The cells just outside end `e` of the map at `at`.
fn outside(e: &End, at: Pos) -> Vec<Pos> {
    let (dx, dy) = match e.side {
        Dir::N | Dir::S => (1, 0),
        _ => (0, 1),
    };
    (0..e.width)
        .map(|k| add(at, Pos::new(e.at.x + dx * k, e.at.y + dy * k)).step(e.side))
        .collect()
}

/// The one of `cells` nearest `to` (row order breaks ties).
fn nearest(cells: impl IntoIterator<Item = Pos>, to: Pos) -> Option<Pos> {
    (cells.into_iter()).min_by_key(|p| ((p.x - to.x).abs() + (p.y - to.y).abs(), p.y, p.x))
}

/// Lays the roads of a square holding the level `map` at `at` (module docs), its road `ports`
/// and its diagonal roads (`setting.roads`). Returns where the land's lanes end: outside the
/// map's first road end, else its first track end.
pub(super) fn roads(
    land: &mut Land,
    (map, at): (&LevelTemplate, Pos),
    setting: &Setting,
    ports: &[Port],
) -> Option<Pos> {
    let block = (at, dims(map));
    let ends = ends(map, land.kit.road);
    let road_ends: Vec<End> = ends.iter().copied().filter(|e| e.width == 2).collect();
    let goals: Vec<Pos> = road_ends.iter().map(|e| outside(e, at)[0]).collect();
    let road_ports: Vec<Port> = (ports.iter().copied())
        .filter(|p| p.kind == PortKind::Road)
        .collect();
    // Each road port's stub, then the cells inside the corners the diagonal roads come by.
    let starts = stubs(land, &setting.roads, ports);
    for (i, &from) in starts.iter().enumerate() {
        let port = road_ports.get(i);
        let in_line = port.is_some_and(|port| {
            (road_ends.iter())
                .any(|e| e.side == port.side && along(e.side, add(at, e.at)) == port.at)
        });
        match port {
            Some(port) if in_line => straight(land, port, block),
            _ => {
                if let Some(goal) = nearest(goals.iter().copied(), from) {
                    track(land, (from, goal), block, 2);
                }
            }
        }
    }
    let size = (land.width(), land.height());
    let ways: Vec<Pos> = (ports.iter())
        .filter(|p| matches!(p.kind, PortKind::Way | PortKind::Lane))
        .map(|p| p.cells(size)[0].step(p.side.opposite()))
        .collect();
    for e in ends.iter().filter(|e| e.width == 1) {
        let from = outside(e, at)[0];
        if let Some(goal) = nearest(ways.iter().copied(), from) {
            track(land, (from, goal), block, 1);
        }
    }
    (road_ends.first().or(ends.first())).map(|e| outside(e, at)[0])
}

/// A road from road port `port` straight in to the map in line with it.
fn straight(land: &mut Land, port: &Port, block: (Pos, (i32, i32))) {
    let size = (land.width(), land.height());
    let (ix, iy) = port.side.opposite().delta();
    for rim in port.cells(size) {
        let mut q = rim;
        while land.in_bounds(q) && !block_holds(block, q) {
            pave(land, q, q == rim);
            q = Pos::new(q.x + ix, q.y + iy);
        }
    }
}

/// A road `width` cells wide (one or two) from `from` to `to` by the cheapest way round what is
/// laid and the map (`block`), bridging water; never on the rim.
fn track(land: &mut Land, (from, to): (Pos, Pos), block: (Pos, (i32, i32)), width: i32) {
    let (w, h) = (land.width(), land.height());
    let path = {
        let cost = |p: Pos| {
            if land.on_edge(p) || block_holds(block, p) {
                return None;
            }
            if land.is_water(p) {
                return Some(8);
            }
            match land.is_laid(p) {
                true => land.is_walkable(p).then_some(1),
                false => Some(3),
            }
        };
        cheapest_path(w, h, &[(from, 0)], cost, |p| p == to, 2)
    };
    let Some(path) = path else {
        return;
    };
    let road = |land: &Land, p: Pos| {
        land.get(p)
            .is_some_and(|t| t == land.kit.road || t == land.kit.bridge)
    };
    for (i, &p) in path.iter().enumerate() {
        let mut cells = vec![p];
        if width == 2 {
            // The second cell beside the first, across the way it runs.
            let next = path
                .get(i + 1)
                .or(i.checked_sub(1).and_then(|j| path.get(j)));
            let across = next.map_or((0, 1), |q| match q.x == p.x {
                true => (1, 0),
                false => (0, 1),
            });
            cells.push(Pos::new(p.x + across.0, p.y + across.1));
        }
        for q in cells {
            if !block_holds(block, q) && !road(land, q) {
                pave(land, q, false);
            }
        }
    }
}

/// Lays a location's entrance in the middle of the square (module docs): `terrain`, or (hidden)
/// the plain ground, laid for good with open ground round it. Returns its cell.
pub(super) fn entrance(land: &mut Land, terrain: Option<TerrainId>) -> Pos {
    let c = land.center();
    land.set(c, terrain.unwrap_or(land.ground));
    land.set_claim(c, Claim::Fixed);
    for d in Dir::ALL {
        land.claim_at_least(c.step(d), Claim::Clear);
    }
    c
}

/// Lays the whole of the level `map` at `at` into `template`, the land made round it: every
/// cell, the ground under its features (its legend's, else its floor), and its arrival.
pub(super) fn paste(content: &Content, template: &mut LevelTemplate, map: &LevelTemplate, at: Pos) {
    let floor = template.floor;
    for (p, &t) in map.terrain.iter() {
        let q = add(at, p);
        template.terrain[q] = t;
        let named = map.ground.get(&p).copied().or(map.floor);
        crate::ground::stamp(content, (&mut template.ground, floor), q, t, named);
    }
    if let Some(start) = map.player_start {
        template.player_start = Some(add(at, start));
    }
}

/// `layer`'s entries moved by `by`.
fn moved<T: Clone>(layer: &BTreeMap<Pos, T>, by: Pos) -> impl Iterator<Item = (Pos, T)> + '_ {
    layer.iter().map(move |(&p, v)| (add(by, p), v.clone()))
}

/// The square `land`, made with the hand-made level `map` laid at `at` ([`paste`]), with the
/// rest of the level in it (docs/design/continuous-world.md §9.4): its people, things, lights,
/// rooms, shops, stairs, seals, and named places moved to their cells in the square, and the
/// level's own facts (its id, name, arrival, light, kind, item level, danger), so the square is
/// the level as the world commits it (`world/levels/surface.rs`). One destructure names every
/// field of the level, so a field added to [`LevelTemplate`] does not compile until it is placed
/// here.
pub fn embed(land: LevelTemplate, map: &LevelTemplate, at: Pos) -> LevelTemplate {
    let LevelTemplate {
        id,
        name,
        arrival,
        ambient,
        kind,
        // The land's, the level's laid in it by `paste`.
        terrain: _,
        ground: _,
        floor: _,
        player_start: _,
        creatures,
        stairs,
        lights,
        altars,
        flow,
        objects,
        traps,
        locks,
        chests,
        statues,
        secrets,
        hidden,
        places,
        regions,
        rooms,
        // The overworld's alone.
        folk: _,
        pervading,
        shops,
        // On the world no edge is left by.
        item_level,
        // Empty on a hand-made level.
        loot: _,
        monsters: _,
        outside_cap,
        temperature,
        ice,
        spawning,
        // Read from the content by the level's id, in the map's cells (`graves.rs`).
        burial: _,
        // A placed level is on the surface, never above another.
        below: _,
        storey: _,
        seals,
        no_teleport,
    } = map;
    let by = at;
    let mut square = land;
    let mut spawns: Vec<_> = (creatures.iter())
        .map(|c| crate::content::CreatureSpawn {
            pos: add(by, c.pos),
            ..c.clone()
        })
        .collect();
    spawns.append(&mut square.creatures);
    square.creatures = spawns;
    let mut links: Vec<_> = (stairs.iter())
        .map(|s| crate::content::StairsLink {
            pos: add(by, s.pos),
            ..s.clone()
        })
        .collect();
    links.append(&mut square.stairs);
    square.stairs = links;
    square.lights.extend(moved(lights, by));
    square.altars.extend(moved(altars, by));
    square.flow.extend(moved(flow, by));
    square.objects.extend(moved(objects, by));
    square.traps.extend(moved(traps, by));
    square.locks.extend(moved(locks, by));
    square.chests.extend(moved(chests, by));
    square.statues.extend(moved(statues, by));
    square.secrets.extend(moved(secrets, by));
    square.hidden.extend(moved(hidden, by));
    square.places.extend(moved(places, by));
    let mut named: Vec<_> = (regions.iter())
        .map(|r| crate::content::Region {
            min: add(by, r.min),
            max: add(by, r.max),
            ..r.clone()
        })
        .collect();
    named.append(&mut square.regions);
    square.regions = named;
    square.rooms.extend(rooms.iter().map(|room| {
        let mut room = room.clone();
        room.shift(by);
        room
    }));
    square
        .shops
        .extend(shops.iter().map(|s| crate::content::ShopPlan {
            min: add(by, s.min),
            max: add(by, s.max),
            post: add(by, s.post),
            ..s.clone()
        }));
    square
        .outside_cap
        .extend(outside_cap.iter().map(|&p| add(by, p)));
    square.ice.extend(moved(ice, by));
    square.seals.gates.extend(moved(&seals.gates, by));
    square.seals.stones.extend(moved(&seals.stones, by));
    LevelTemplate {
        id: id.clone(),
        name: name.clone(),
        arrival: arrival.clone(),
        ambient: *ambient,
        kind: *kind,
        item_level: *item_level,
        pervading: *pervading,
        temperature: *temperature,
        spawning: spawning.clone(),
        no_teleport: *no_teleport,
        ..square
    }
}
