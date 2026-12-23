//! The fen (`fen.rs`): what it puts where, read against the
//! wetness field the test reads itself on bare squares of swamp with no neighbours (so every
//! level is the land's own), and the promises a whole swamp square keeps.

use super::fields::Fields;
use super::kit::Kit;
use super::land::Land;
use super::noise::World;
use super::ports::PortKind;
use super::{SIZE, Setting, fen, reach};
use crate::content::{Fen, LandKind, Landscape, LevelTemplate, TerrainId, local_area_id};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::test_support::CONTENT;
use ascmearc_floors::search::flood;
use std::collections::VecDeque;

/// Swamp squares of the showcase's overworld, by seed and cell.
const SQUARES: [(u64, (i32, i32)); 6] = [
    (1, (60, 44)),
    (2, (61, 44)),
    (3, (50, 42)),
    (4, (70, 46)),
    (5, (45, 47)),
    (7, (66, 47)),
];

fn id(name: &str) -> TerrainId {
    CONTENT.terrain_id(name).expect(name)
}

/// The swamp's fen numbers.
fn levels() -> Fen {
    let def = CONTENT.lands().get(Landscape::Swamp).expect("the swamp");
    let LandKind::Fen(fen) = def.kind else {
        panic!("the swamp is a fen: {:?}", def.kind);
    };
    fen
}

/// A bare square of swamp at overworld cell `(cx, cy)` (no courses, no glade, no neighbours)
/// grown as a fen, and its world fields.
fn grown(seed: u64, (cx, cy): (i32, i32)) -> (Land<'static>, Fields) {
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let ground = id("marsh");
    let world = World {
        seed,
        origin: Pos::new(cx * SIZE.0, cy * SIZE.1),
    };
    let setting = Setting {
        landscape: Landscape::Swamp,
        ground,
        roads: Vec::new(),
        course: Vec::new(),
        river: false,
        rivers: *CONTENT.lands().rivers(),
        lakes: Vec::new(),
        around: Default::default(),
        neighbors: Vec::new(),
        crossings: Vec::new(),
        world,
        size: SIZE,
        crossing: None,
    };
    let mut land = Land::new(CONTENT.view("showcase"), kit, world, ground, SIZE);
    let fields = Fields::new(&land, &setting);
    fen::grow(&mut land, &fields, &levels(), &[]);
    (land, fields)
}

/// The whole local area of swamp at `cell` for `seed`, as the game makes it.
fn area(seed: u64, (x, y): (i32, i32)) -> LevelTemplate {
    let id = local_area_id(Pos::new(x, y));
    let made = crate::mapgen::generate(&CONTENT, ("showcase", seed), &id, None);
    made.expect("generates")
}

/// Water a player wades through (or, deep, swims).
fn wet(t: TerrainId) -> bool {
    ["water", "running_water", "deep_water"]
        .into_iter()
        .chain(crate::mapgen::shallows::DEPTHS)
        .any(|w| t == id(w))
}

/// Each cell lies in the band of the wetness its terrain says: water above the water level (deep
/// only far above it), the shore's marsh and reeds just below it, marsh below that, and grass,
/// trees, and dead trees on the hummocks; a channel's water may cross the shore and the marsh.
#[test]
fn the_fen_follows_the_wetness() {
    let fen = levels();
    let (water, deep) = ([id("shallow_water")], id("deep_water"));
    let (marsh, reeds, grass) = (id("marsh"), id("reeds"), id("grass"));
    let (tree, dead) = (id("tree"), id("dead_tree"));
    for (seed, cell) in SQUARES {
        let (land, fields) = grown(seed, cell);
        for p in land.cells() {
            let t = land.get(p).expect("on the land");
            let d = fields.wet(p);
            let channel = water.contains(&t);
            let ok = if d > fen.deep {
                channel || t == deep
            } else if d > 0 {
                channel
            } else if d > -fen.shore {
                channel || t == marsh || t == reeds
            } else if d > -fen.hummock {
                channel || t == marsh
            } else {
                [grass, tree, dead].contains(&t)
            };
            let name = &CONTENT.terrain(t).id;
            assert!(
                ok,
                "seed {seed} {cell:?}: {name} at {p}, {d} from the level"
            );
        }
    }
}

/// Deep water never lies on the rim and never beside dry ground: still water lies all around it,
/// so its shore is always waded to. The squares have some.
#[test]
fn deep_water_lies_off_the_rim_with_water_all_around() {
    let deep = id("deep_water");
    let (w, h) = SIZE;
    let mut found = 0;
    for (seed, cell) in SQUARES {
        let level = area(seed, cell);
        for (p, t) in level.terrain.iter() {
            if *t != deep {
                continue;
            }
            found += 1;
            let rim = p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
            assert!(!rim, "seed {seed} {cell:?}: deep water on the rim at {p}");
            for d in Dir::ALL {
                let q = level.terrain[p.step(d)];
                let name = &CONTENT.terrain(q).id;
                assert!(
                    wet(q),
                    "seed {seed} {cell:?}: {name} beside deep water at {p}"
                );
            }
        }
    }
    assert!(found > 0, "the squares have deep water");
}

/// The pools are joined by channels wherever low ground joins them: any two pools in one stretch
/// of ground below the hummocks (off the rim, where the channels keep) are one water.
#[test]
fn pools_are_joined_along_the_low_ground() {
    let fen = levels();
    let (w, h) = SIZE;
    let mut pools = 0;
    for (seed, cell) in SQUARES {
        let (land, fields) = grown(seed, cell);
        let inside = |p: Pos| p.x > 0 && p.y > 0 && p.x < w - 1 && p.y < h - 1;
        let low = |p: Pos| inside(p) && fields.wet(p) > -fen.hummock;
        let water = |p: Pos| inside(p) && land.get(p).is_some_and(wet);
        let lows = components(w, h, low);
        let waters = components(w, h, water);
        // The water of each stretch of low ground, and the one it must all be.
        let mut one: Vec<Option<usize>> = vec![None; lows.count];
        for p in land.cells().filter(|p| water(*p)) {
            let (stretch, pool) = (lows.of[p].expect("water is low"), waters.of[p]);
            let first = *one[stretch].get_or_insert(pool.expect("water"));
            assert_eq!(
                Some(first),
                pool,
                "seed {seed} {cell:?}: the pool at {p} is not joined to its stretch's"
            );
        }
        pools += waters.count;
    }
    assert!(pools > 0, "the squares have pools");
}

/// The 4-connected components of the cells where `inside` holds.
struct Components {
    of: Grid<Option<usize>>,
    count: usize,
}

fn components(w: i32, h: i32, inside: impl Fn(Pos) -> bool) -> Components {
    let mut of = Grid::new(w, h, None);
    let mut count = 0;
    for y in 0..h {
        for x in 0..w {
            let start = Pos::new(x, y);
            if of[start].is_some() || !inside(start) {
                continue;
            }
            of[start] = Some(count);
            let mut queue = VecDeque::from([start]);
            while let Some(p) = queue.pop_front() {
                for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                    let q = p.step(d);
                    if of.get(q).is_some_and(|c| c.is_none()) && inside(q) {
                        of[q] = Some(count);
                        queue.push_back(q);
                    }
                }
            }
            count += 1;
        }
    }
    Components { of, count }
}

/// From every way port of a swamp square to every other, there is a way on which no more than
/// [`fen::WADE`] cells of water in a row are waded (4-connected, deep water never: it is swum).
#[test]
fn a_mostly_dry_way_joins_every_way_port() {
    let mut crossings = 0;
    for (seed, cell) in SQUARES {
        let level = area(seed, cell);
        let terrain = &level.terrain;
        let (w, h) = (terrain.width(), terrain.height());
        let id = local_area_id(Pos::new(cell.0, cell.1));
        let ports = super::ports(&CONTENT, ("showcase", seed), &id);
        let ways: Vec<Pos> = (ports.iter())
            .filter(|p| p.kind == PortKind::Way)
            .map(|p| p.cells((w, h))[0])
            .collect();
        let walkable = |p: Pos| terrain.get(p).is_some_and(|t| CONTENT.terrain(*t).walkable);
        for (i, from) in ways.iter().enumerate() {
            // Reached with this many cells of water waded in a row, at most `WADE`.
            let mut reached = vec![Grid::new(w, h, false); fen::WADE + 1];
            let mut queue = VecDeque::from([(*from, 0)]);
            reached[0][*from] = true;
            while let Some((p, run)) = queue.pop_front() {
                for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                    let q = p.step(d);
                    if !walkable(q) {
                        continue;
                    }
                    let run = if wet(terrain[q]) { run + 1 } else { 0 };
                    if run <= fen::WADE && !reached[run][q] {
                        reached[run][q] = true;
                        queue.push_back((q, run));
                    }
                }
            }
            for to in &ways[i + 1..] {
                let joined = reached.iter().any(|r| r[*to]);
                assert!(
                    joined,
                    "seed {seed} {cell:?}: no dry way from {from} to {to}"
                );
                crossings += 1;
            }
        }
    }
    assert!(crossings > 0, "the squares have ways to cross between");
}

/// A dry way from a side to the middle across water too wide to step over keeps to the cheapest
/// way, wading no more than [`fen::WADE`] cells in a row: a cell of the marsh is left dry in a
/// longer stretch.
#[test]
fn a_dry_way_leaves_ground_in_a_long_wade() {
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let marsh = id("marsh");
    let world = World {
        seed: 1,
        origin: Pos::new(0, 0),
    };
    let mut land = Land::new(CONTENT.view("showcase"), kit, world, marsh, SIZE);
    // Water from wall to wall, twenty columns wide, between the west side and the middle.
    for p in land.cells().filter(|p| (10..30).contains(&p.x)) {
        land.set(p, kit.shallow_water);
    }
    let port = [Pos::new(0, 19), Pos::new(0, 20)];
    reach::dry_way(&mut land, &port, fen::WADE);
    // Walking in from the port, the longest wade on the best way to the middle.
    let (w, h) = SIZE;
    let mut reached = vec![Grid::new(w, h, false); fen::WADE + 1];
    let mut queue = VecDeque::from([(port[0], 0)]);
    reached[0][port[0]] = true;
    while let Some((p, run)) = queue.pop_front() {
        for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = p.step(d);
            if !land.is_walkable(q) {
                continue;
            }
            let run = if land.is_water(q) { run + 1 } else { 0 };
            if run <= fen::WADE && !reached[run][q] {
                reached[run][q] = true;
                queue.push_back((q, run));
            }
        }
    }
    let middle = land.center();
    assert!(reached.iter().any(|r| r[middle]), "no dry way to {middle}");
}

/// A river of deep water parts a square of marsh. On either bank a pool with nothing in it stays
/// deep, and one with an islet leaves a way in to it.
#[test]
fn a_rivers_far_bank_keeps_its_pools() {
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let world = World {
        seed: 0,
        origin: Pos::new(0, 0),
    };
    let ground = id("marsh");
    let mut land = Land::new(CONTENT.view("showcase"), kit, world, ground, SIZE);
    let deep = id("deep_water");
    let pool =
        |x: i32, y: i32| (0..5).flat_map(move |dy| (0..5).map(move |dx| Pos::new(x + dx, y + dy)));
    for y in 0..SIZE.1 {
        land.set(Pos::new(30, y), deep);
    }
    let whole: Vec<Pos> = pool(5, 5).chain(pool(60, 5)).collect();
    let islets = [Pos::new(7, 22), Pos::new(62, 22)];
    let ringed = pool(5, 20)
        .chain(pool(60, 20))
        .filter(|p| !islets.contains(p));
    let pools: Vec<Pos> = whole.iter().copied().chain(ringed).collect();
    for &p in &pools {
        land.set(p, deep);
    }
    fen::reach_islands(&mut land, &pools);
    let shallow = (whole.iter())
        .filter(|p| land.get(**p) != Some(deep))
        .count();
    assert_eq!(shallow, 0, "of the empty pools");
    for (islet, bank) in islets.into_iter().zip([Pos::new(1, 1), Pos::new(78, 1)]) {
        let reached = flood(SIZE.0, SIZE.1, [bank], |p| land.is_walkable(p));
        assert!(reached[islet], "{islet} from {bank}");
    }
}
