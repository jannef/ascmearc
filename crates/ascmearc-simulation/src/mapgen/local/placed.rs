//! What a square of the world holds besides its land (docs/design/continuous-world.md §9.3,
//! §9.4; [`crate::content::Placed`]), stamped as the
//! square is made on the surface (`world/levels/surface.rs`), never in a local area of the map:
//!
//! - **a location's entrance**, over the `<` of the floor under it (`mapgen/plan.rs`), or in the
//!   middle of its square with none there, laid for good after the roads, which end at it; a
//!   hidden location's is the land's plain ground there until revealed;
//! - **a branch's floor**, a castle's gate (`mapgen/castle/gate.rs`), laid as a hand-made level is,
//!   the road to its gate, and the land up to its walls;
//! - **a hand-made level**, centred: while the land is made, the level's map is a block laid for
//!   good, its outermost ring as the map has it and the rest `void`, so the land grows round it,
//!   joins every pocket to its ring, and is checked as any square (the level is whole and joined
//!   in itself); the map is laid in full once the land is made ([`paste`]), and its layers by the
//!   world as it commits the square ([`embed`]). Its streams run round it to a meeting place
//!   outside it. Its roads (§3.2): a road port on a side with one of the map's **road ends** lies
//!   in line with it (`ports.rs`, [`aligned`]: both squares of the edge compute it, the west or
//!   north one's level first) and runs straight in; a road out of line with one, on a side with
//!   none, or on a diagonal runs from its stub (or the
//!   cell inside the corner) round the level to the nearest road end, two cells wide; a **track
//!   end** is joined, one cell wide, to the nearest way or lane port. Each path is the cheapest
//!   way round what is laid ([`cheapest_path`]), never `road::lay`'s straight lines, so a road
//!   keeps to the margin of land the level leaves ([`MARGIN`]).
//!
//! - **a branch's entrance** (`mapgen/mouth.rs`), a floor whose rock the land carries on round it
//!   ([`crag`]), its roads ending before the mouth; one drawn by hand as a hand-made level.
//!
//! A level is stamped only in a square it fits with [`MARGIN`] cells of land on every side.

use super::Setting;
use super::land::{Claim, Land};
use super::noise::MAX;
use super::ports::{Port, PortKind, length};
use super::road::{pave, stubs};
use crate::chunk::Chunk;
use crate::content::{Content, Fill, LevelTemplate, MARGIN, Placed, TerrainId, centred};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::mapgen::CARDINALS;
use crate::mapgen::mouth::BAY;
use ascmearc_floors::Rect;
use ascmearc_floors::search::{cheapest_path, pieces};
use std::collections::BTreeMap;

/// What a square of the world stamps, for the size it is made.
#[derive(Clone, Copy, Debug)]
pub(super) enum Stamp<'a> {
    /// A hand-made level or a branch's floor with its top-left cell at `at`.
    Level { map: &'a LevelTemplate, at: Pos },
    /// A location's entrance: its cell and terrain, or (hidden) `None`: the plain ground.
    Entrance(Pos, Option<TerrainId>),
}

impl<'a> Stamp<'a> {
    /// What `placed` stamps in a `size` square whose overworld cell is `cell` (a location's
    /// terrain), its entrance at `way_in` or in the middle, its branch's floor `floor`; `None` for
    /// a level that does not fit with its margin.
    pub(super) fn of(
        placed: Placed<'a>,
        cell: TerrainId,
        size: (i32, i32),
        (_, way_in, floor): super::OnWorld<'a>,
    ) -> Option<Self> {
        let at = way_in.unwrap_or(Pos::new(size.0 / 2, size.1 / 2));
        let level = |map: &'a LevelTemplate| {
            fits(map, size).then(|| Stamp::Level {
                map,
                at: centred(size, dims(map)),
            })
        };
        match placed {
            Placed::Level(_, map) => level(map),
            Placed::Floor(_) => floor.and_then(level),
            Placed::Entrance(_) => Some(Stamp::Entrance(at, Some(cell))),
            Placed::Hidden(_) => Some(Stamp::Entrance(at, None)),
        }
    }
}

fn dims(map: &LevelTemplate) -> (i32, i32) {
    (map.terrain.width(), map.terrain.height())
}

/// Whether `map` fits a `size` square with [`MARGIN`] cells of land on every side.
pub(super) fn fits(map: &LevelTemplate, size: (i32, i32)) -> bool {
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

/// A run of `dirt_road` on a side of a placed map: its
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
/// road port lies, if a placed level's road end decides it: the west or north square's level's
/// road end at the edge, else the other's. Both squares of the edge compute it alike from the
/// world's data and the map.
pub(super) fn aligned(
    content: &Content,
    (campaign, pos): (&str, Pos),
    side: Dir,
    size: (i32, i32),
) -> Option<i32> {
    let road = content.terrain_id("dirt_road")?;
    let end_on = |cell: Pos, side: Dir| {
        let map = match content.placed_at(campaign, Chunk::new(cell.x, cell.y))? {
            Placed::Level(_, map) => map,
            Placed::Floor(id) => content.drawn(id)?,
            _ => return None,
        };
        if !fits(map, size) {
            return None;
        }
        let at = centred(size, dims(map));
        (ends(map, road).into_iter())
            .find(|e| e.side == side && e.width == 2)
            .map(|e| along(side, add(at, e.at)))
    };
    let mut squares = [(pos, side), (pos.step(side), side.opposite())];
    if matches!(side, Dir::W | Dir::N) {
        squares.reverse();
    }
    squares
        .into_iter()
        .find_map(|(cell, side)| end_on(cell, side))
}

/// Whether cell `p` is one of the map at `at`: not the open air round a castle's walls.
fn block_holds(content: &Content, (map, at): (&LevelTemplate, Pos), p: Pos) -> bool {
    let own = map.terrain.get(Pos::new(p.x - at.x, p.y - at.y));
    own.is_some_and(|t| Some(*t) != content.air())
}

/// Lays the level `map` at `at` as a block (module docs): its ring as the map has it, the rest
/// `void`, all laid for good.
pub(super) fn block(land: &mut Land, map: &LevelTemplate, at: Pos) {
    let (w, h) = dims(map);
    for (p, &t) in map.terrain.iter() {
        let ring = p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
        let q = add(at, p);
        if !block_holds(land.content, (map, at), q) {
            continue;
        }
        land.set(q, if ring { t } else { land.kit.void });
        land.set_claim(q, Claim::Rock);
    }
}

/// How far the rock of a branch's entrance reaches out round its floor, at most.
pub const CRAG: i32 = 7;

/// Its noise's octaves: lattice steps (rows) and weights.
const CRAG_NOISE: &[(i32, i32)] = &[(4, 2), (2, 1)];

/// How strongly it is drawn apart from its middle, so that the rock's edge goes far in and out.
const CONTRAST: i32 = 3;

/// How many cells a side of the bay before the mouth leans out for each row, on average, at most.
const LEAN: u32 = 3;

/// The top-left cell and size of all that stands on the land for the map at `at`: the map, or the
/// rock round a branch's entrance ([`crag`]), over the rim itself where a mountain stands beside
/// the square, but not on the side of its mouth.
pub(super) fn stands(land: &Land, (map, at): (&LevelTemplate, Pos)) -> (Pos, (i32, i32)) {
    let (w, h) = dims(map);
    let Some(mouth) = mouth(land, map) else {
        return (at, (w, h));
    };
    let square = Chunk::of(land.world.origin);
    let square = Pos::new(square.x, square.y);
    let backed = |side: Dir| {
        side != mouth.side
            && (land.content.overworld_of(land.campaign))
                .and_then(|m| land.content.fill_at(m, square.step(side)))
                == Some(Fill::Rock)
    };
    let to = |side: Dir, near: i32, rim: i32| if backed(side) { rim } else { near };
    let min = Pos::new(to(Dir::W, at.x - CRAG, 0), to(Dir::N, at.y - CRAG, 0));
    let max = Pos::new(
        to(Dir::E, at.x + w + CRAG, land.width()),
        to(Dir::S, at.y + h + CRAG, land.height()),
    );
    (min, (max.x - min.x, max.y - min.y))
}

/// The end of the road at the mouth of `map`, if it is a branch's entrance in the rock
/// (`mapgen/mouth.rs`).
fn mouth(land: &Land, map: &LevelTemplate) -> Option<End> {
    (land.content.is_mouth(&map.id)).then(|| ends(map, land.kit.road).into_iter().next())?
}

/// How far `p` lies in from the edges of the rock round a floor of `floor`'s cells, those at the
/// rim left out, where the rock fills `boxed` of a `size` square ([`stands`]): on a mountain's side
/// it leaves the square's `ports`, each with the land from it to its corner, so they are joined
/// round the rock.
fn depth(p: Pos, (floor, boxed, size): (Rect, Rect, (i32, i32)), ports: &[Port]) -> i32 {
    let near = floor.grown(CRAG);
    // How far `p` lies in from side `side` of `of`.
    let from = |of: Rect, side: Dir| match side {
        Dir::N => p.y - of.y,
        Dir::S => of.y + of.h - 1 - p.y,
        Dir::W => p.x - of.x,
        _ => of.x + of.w - 1 - p.x,
    };
    let square = Rect::new(0, 0, size.0, size.1);
    let to_rim = |side: Dir| from(boxed, side) == from(square, side);
    let open = [Dir::N, Dir::E, Dir::S, Dir::W].into_iter();
    let open = open
        .filter(|side| !to_rim(*side))
        .map(|side| from(boxed, side));
    let ports = ports.iter().filter(|port| to_rim(port.side)).map(|port| {
        let o = along(port.side, p);
        let beside = match 2 * port.at < length(size, port.side) {
            true => o - (port.at + port.width + 1),
            false => port.at - 2 - o,
        };
        beside.max(from(near, port.side))
    });
    open.chain(ports).min().unwrap_or(CRAG)
}

/// Raises the rock round the branch's entrance `map` at `at`, ragged by a world field, within
/// `(min, size)` ([`stands`]) and off the square's `ports` ([`depth`]), and keeps the land open
/// before its mouth. Nothing round any other map. A pure function of the world, as the rim must
/// be (`land.rs`).
pub(super) fn crag(
    land: &mut Land,
    (map, at): (&LevelTemplate, Pos),
    (min, (w, h)): (Pos, (i32, i32)),
    ports: &[Port],
) {
    let Some(mouth) = mouth(land, map) else {
        return;
    };
    let (width, height) = (land.width(), land.height());
    let ragged = land.world.field("crag", width, height, CRAG_NOISE);
    let own = |p: Pos| block_holds(land.content, (map, at), p);
    let cut = |p: Pos| {
        let v = (ragged[p] - MAX / 2) * CONTRAST + MAX / 2;
        v.clamp(0, MAX) * (CRAG - 1) / (MAX + 1)
    };
    let (lo, hi) = (add(at, mouth.at), dims(map));
    // The bay before the mouth: each side leans out by a draw of its own, by uneven steps, now and
    // then a step back in.
    let side = |sign: i32| {
        let draw = |out: i32, n: u32| {
            let q = Pos::new(lo.x + sign * (out + 1), lo.y);
            land.world.hash("bay", q, n)
        };
        let lean = draw(CRAG + 1, LEAN + 1) as u32;
        let step = |wide: &mut i32, out: i32| {
            *wide = (*wide + draw(out, 2 * lean + 3) - 1).max(0);
            Some(*wide)
        };
        (1..=CRAG).scan(0, step).collect::<Vec<i32>>()
    };
    let sides = [side(-1), side(1)];
    let wide = |i: usize, out: i32| match out {
        0 => 0,
        out => *sides[i].get(out as usize - 1).unwrap_or(&0),
    };
    let bay = |p: Pos| {
        let out = match mouth.side {
            Dir::N => at.y - p.y,
            Dir::S => p.y - (at.y + hi.1 - 1),
            Dir::W => at.x - p.x,
            _ => p.x - (at.x + hi.0 - 1),
        };
        let off = along(mouth.side, p) - along(mouth.side, lo);
        out >= 0 && (-BAY - wide(0, out)..=BAY + 1 + wide(1, out)).contains(&off)
    };
    let boxed = Rect::new(min.x, min.y, w, h);
    let lies = (Rect::new(at.x, at.y, hi.0, hi.1), boxed, (width, height));
    let (open, rock): (Vec<Pos>, Vec<Pos>) =
        (boxed.cells()).filter(|&p| !own(p)).partition(|&p| bay(p));
    for p in open {
        land.keep_clear(p);
    }
    let mut raised = Grid::new(width, height, false);
    for p in rock.into_iter().filter(|&p| depth(p, lies, ports) > cut(p)) {
        raised[p] = true;
    }
    // No hollow in it, shut off from the land before the mouth.
    let front = lo.step(mouth.side);
    for cells in pieces(width, height, |p| !raised[p] && !own(p), &CARDINALS) {
        if !cells.contains(&front) {
            cells.into_iter().for_each(|p| raised[p] = true);
        }
    }
    let rock: Vec<Pos> = land.cells().filter(|p| raised[*p]).collect();
    for &p in &rock {
        land.set(p, land.kit.void);
        land.set_claim(p, Claim::Rock);
    }
    let bare = |p: Pos| land.get(p).is_some_and(|t| t != land.kit.void);
    let faces: Vec<Pos> = (rock.into_iter())
        .filter(|p| {
            Dir::ALL
                .iter()
                .any(|d| !own(p.step(*d)) && bare(p.step(*d)))
        })
        .collect();
    for p in faces {
        land.set(p, land.kit.wall);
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
    let block = (map, at);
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
fn straight(land: &mut Land, port: &Port, block: (&LevelTemplate, Pos)) {
    let size = (land.width(), land.height());
    let (ix, iy) = port.side.opposite().delta();
    for rim in port.cells(size) {
        let mut q = rim;
        while land.in_bounds(q) && !block_holds(land.content, block, q) {
            pave(land, q, q == rim);
            q = Pos::new(q.x + ix, q.y + iy);
        }
    }
}

/// A road `width` cells wide (one or two) from `from` to `to` by the cheapest way round what is
/// laid and the map (`block`), bridging water; never on the rim, nor in the
/// rock round it.
fn track(land: &mut Land, (from, to): (Pos, Pos), block: (&LevelTemplate, Pos), width: i32) {
    let (w, h) = (land.width(), land.height());
    let path = {
        let cost = |p: Pos| {
            if land.on_edge(p) || block_holds(land.content, block, p) {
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
            // On the other side, where the rock round an entrance stands on that one.
            let rock =
                |q: Pos| land.claim(q) == Claim::Rock && !block_holds(land.content, block, q);
            let beside = [1, -1].map(|k| Pos::new(p.x + k * across.0, p.y + k * across.1));
            cells.extend((beside.into_iter()).find(|q| !rock(*q)));
        }
        for q in cells {
            if !road(land, q) {
                pave(land, q, false);
            }
        }
    }
}

/// Lays a location's entrance at `c` (module docs): `terrain`, or (hidden) the plain ground, laid
/// for good with open dry ground round it.
pub(super) fn entrance(land: &mut Land, c: Pos, terrain: Option<TerrainId>) {
    land.set(c, terrain.unwrap_or(land.ground));
    land.set_claim(c, Claim::Fixed);
    for d in Dir::ALL {
        let q = c.step(d);
        // The pond of a stream, laid before it, may reach here.
        if land.is_water(q) {
            land.set(q, land.ground);
        }
        land.keep_clear(q);
    }
}

/// Lays the whole of the level `map` at `at` into `template`, the land made round it: every
/// cell, the ground under its features (its legend's, else its floor), and its arrival.
pub(in crate::mapgen) fn paste(
    content: &Content,
    template: &mut LevelTemplate,
    map: &LevelTemplate,
    at: Pos,
) {
    let floor = template.floor;
    for (p, &t) in map.terrain.iter() {
        // The open air round a castle's walls is the land's.
        if Some(t) == content.air() {
            continue;
        }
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

/// The square `land`, made with the hand-made level `map` laid at `at` ([`paste`]), or the rock
/// or the air round a place under or above the map, with the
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
        // The world's level above the map has both (`world/levels/surface.rs`).
        below: _,
        storey: _,
        ground_noise_pct: _,
        // Read from the content by the level's id (`content/music.rs`).
        music: _,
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
