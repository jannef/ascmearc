//! Fields (`farm.rs`, `lanes.rs`): farmland squares of the
//! Ascmearc round Cēaptūn and Holtwīc, read against the block grid the test reads itself.

use super::farm::Blocks;
use super::kit::Kit;
use super::land::Land;
use super::noise::World;
use super::tests::describe;
use super::*;
use crate::content::{FieldBlocks, local_area_id};
use crate::grid::Grid;
use crate::test_support::{CONTENT, Memo};

/// Farmland cells of the Ascmearc, each with its neighbour to the east and to the south farmland
/// too.
const FIELDS: [(i32, i32); 3] = [(15, 24), (20, 29), (13, 18)];

/// The terrain id of `name`.
fn id(name: &str) -> TerrainId {
    CONTENT.terrain_id(name).expect(name)
}

/// The square of the Ascmearc's cell `cell` for `seed`.
fn square(seed: u64, cell: (i32, i32)) -> LevelTemplate {
    let id = local_area_id(Pos::new(cell.0, cell.1));
    crate::mapgen::generate(&CONTENT, ("ascmearc", seed), &id, None).expect("generates")
}

/// The farmland's numbers.
fn farm() -> FieldBlocks {
    let def = CONTENT.lands().get(Landscape::Farmland).expect("farmland");
    let LandKind::Fields(f) = def.kind else {
        panic!("farmland grows as fields");
    };
    f
}

/// The world's block grid for `seed`.
fn blocks(seed: u64) -> Blocks {
    Blocks::new(seed, farm().block)
}

/// Which cells of the Ascmearc's square `cell` are farmland for `seed`: a border gives some of
/// them another land (`borders.rs`).
fn farmland(seed: u64, cell: (i32, i32)) -> Grid<bool> {
    let map = CONTENT.overworld_of("ascmearc").expect("the map");
    let around = super::borders::Around::of(&CONTENT, map, Pos::new(cell.0, cell.1));
    let origin = Pos::new(cell.0 * SIZE.0, cell.1 * SIZE.1);
    let lands = super::borders::lands(&CONTENT, &around, World { seed, origin }, SIZE, SIZE);
    let farmland = |m: &Option<super::borders::Made>| {
        matches!(m, Some(super::borders::Made::Land(Landscape::Farmland, _)))
    };
    Grid::from_vec(SIZE.0, SIZE.1, lands.cells().iter().map(farmland).collect())
}

/// The world cell of cell `p` of the square of `cell`.
fn world(cell: (i32, i32), p: Pos) -> (i32, i32) {
    (cell.0 * SIZE.0 + p.x, cell.1 * SIZE.1 + p.y)
}

#[test]
fn farmland_snapshot() {
    insta::assert_snapshot!("farmland_seed_1", describe(&square(1, FIELDS[0])));
}

/// What a block makes of a cell, read from its terrain: a ground of its own, or the boundary on
/// its lines; `None` for anything else (a course, a pool).
fn class(t: TerrainId) -> Option<&'static str> {
    [
        // Strips of one arable block: a row beside the edge may be another strip.
        ("plough", "arable"),
        ("stubble", "arable"),
        ("crop", "arable"),
        ("grass", "pasture or orchard"),
        ("tree", "pasture or orchard"),
        ("tall_grass", "fallow"),
        ("flowers", "fallow"),
        ("fence", "fence"),
        ("drystone_wall", "wall"),
        ("bush", "hedge"),
    ]
    .into_iter()
    .find(|(name, _)| id(name) == t)
    .map(|(_, c)| c)
}

/// The edge test: across the edge between two farmland squares, east and south, a block that lies
/// across both is the same block on both sides: the facing rim cells of one block, both farmland
/// (a border may give either another land), hold the same use, or the same boundary.
#[test]
fn a_block_across_two_squares_is_the_same_on_both_sides() {
    let (w, h) = SIZE;
    let (mut across, mut lines) = (0, 0);
    for seed in 1..=3 {
        let blocks = blocks(seed);
        for cell in FIELDS {
            for side in [Dir::E, Dir::S] {
                let (dx, dy) = side.delta();
                let other = (cell.0 + dx, cell.1 + dy);
                let (a, b) = (square(seed, cell), square(seed, other));
                let (fa, fb) = (farmland(seed, cell), farmland(seed, other));
                let facing: Vec<(Pos, Pos)> = match side {
                    Dir::E => (0..h)
                        .map(|y| (Pos::new(w - 1, y), Pos::new(0, y)))
                        .collect(),
                    _ => (0..w)
                        .map(|x| (Pos::new(x, h - 1), Pos::new(x, 0)))
                        .collect(),
                };
                for (p, q) in facing {
                    let (bp, bq) = (blocks.at(world(cell, p)), blocks.at(world(other, q)));
                    // The same block, on farmland on both sides.
                    if bp != bq || !fa[p] || !fb[q] {
                        continue;
                    }
                    let (ca, cb) = (class(a.terrain[p]), class(b.terrain[q]));
                    if ca.is_none() || cb.is_none() {
                        continue;
                    }
                    assert_eq!(ca, cb, "seed {seed} {cell:?} {side:?}: {p} and {q}");
                    across += 1;
                    lines +=
                        usize::from(bp.1 && ["fence", "wall", "hedge"].contains(&ca.unwrap_or("")));
                }
            }
        }
    }
    assert!(across > 0, "blocks lie across the edges");
    assert!(lines > 0, "a block's line runs on across an edge");
}

/// Every gate opens on a lane, or on a block whose gate does: from the lanes (and the roads), the
/// ways through the blocks, never over a field line's hedge, fence, or wall but through a gate,
/// reach every gate.
#[test]
fn every_gate_opens_on_a_lane() {
    let mut gates = 0;
    for seed in 1..=3 {
        let blocks = blocks(seed);
        for cell in FIELDS {
            let level = square(seed, cell);
            let t = &level.terrain;
            let (w, h) = (t.width(), t.height());
            let gate = |p: Pos| t.get(p) == Some(&id("gate_closed"));
            // A field line's boundary (a hedge, a fence, a wall); a lane, a stream, or the
            // middle's open ground over a line is a way.
            let bound = |p: Pos| {
                blocks.on_line(world(cell, p))
                    && t.get(p)
                        .is_some_and(|t| ["bush", "fence", "drystone_wall"].map(id).contains(t))
            };
            let way = |p: Pos| {
                gate(p) || t.get(p).is_some_and(|t| CONTENT.terrain(*t).walkable) && !bound(p)
            };
            let mut reached = Grid::new(w, h, false);
            let mut queue: Vec<Pos> = (t.iter())
                .filter(|(_, t)| **t == id("dirt_road"))
                .map(|(p, _)| p)
                .collect();
            assert!(!queue.is_empty(), "seed {seed} {cell:?} has lanes");
            for p in &queue {
                reached[*p] = true;
            }
            while let Some(c) = queue.pop() {
                for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                    let q = c.step(d);
                    if t.in_bounds(q) && !reached[q] && way(q) {
                        reached[q] = true;
                        queue.push(q);
                    }
                }
            }
            for (p, _) in t.iter().filter(|(p, _)| gate(*p)) {
                assert!(
                    reached[p],
                    "seed {seed} {cell:?}: the gate at {p} leads nowhere"
                );
                gates += 1;
            }
        }
    }
    assert!(gates > 0, "the squares have gates");
}

/// The lanes between the Ascmearc's squares, for each seed: one from every farmland cell that a
/// road or a location reaches through farmland, to a neighbour, and none from anywhere else; each
/// farmland cell's lanes lead on, cell by cell, to a road or a location; and both squares of an
/// edge put its lane in the same place.
#[test]
fn every_farmland_square_has_one_lane_on_towards_a_road_or_town() {
    let overworld = CONTENT.overworld_of("ascmearc").expect("the overworld");
    let def = |p: Pos| overworld.terrain.get(p).map(|t| CONTENT.terrain(*t));
    let farmland = |p: Pos| def(p).is_some_and(|d| d.landscape == Some(Landscape::Farmland));
    let root =
        |p: Pos| def(p).is_some_and(|d| d.stairs.is_some() || d.landscape == Some(Landscape::Road));
    let sides = [Dir::N, Dir::E, Dir::S, Dir::W];
    // The farmland cells a road or a location reaches through farmland.
    let mut led: Vec<Pos> = Vec::new();
    let mut queue: Vec<Pos> = (overworld.terrain.iter())
        .map(|(p, _)| p)
        .filter(|p| root(*p))
        .collect();
    while let Some(p) = queue.pop() {
        for q in sides.map(|d| p.step(d)) {
            if farmland(q) && !root(q) && !led.contains(&q) {
                led.push(q);
                queue.push(q);
            }
        }
    }
    assert!(!led.is_empty(), "farmland lies by the roads");
    for seed in 1..=3 {
        let routed = Memo::new();
        let lanes = |p: Pos, side: Dir| {
            let all = routed.get(p, || ports(&CONTENT, ("ascmearc", seed), &local_area_id(p)));
            all.iter()
                .filter(|port| port.side == side && port.kind == PortKind::Lane)
                .map(|port| (port.at, port.width))
                .collect::<Vec<_>>()
        };
        // Every edge a lane crosses, each once, from a farmland cell (the smaller first).
        let mut edges: Vec<(Pos, Pos)> = Vec::new();
        for (cell, _) in overworld.terrain.iter() {
            if !farmland(cell) {
                continue;
            }
            for side in sides {
                let other = cell.step(side);
                let mine = lanes(cell, side);
                assert!(mine.len() <= 1, "seed {seed} {cell} {side:?}: {mine:?}");
                if CONTENT.local_area_at(overworld, other).is_some() {
                    let theirs = lanes(other, side.opposite());
                    assert_eq!(mine, theirs, "seed {seed} {cell} {side:?}");
                }
                if !mine.is_empty() {
                    let edge = (cell.min(other), cell.max(other));
                    if !edges.contains(&edge) {
                        edges.push(edge);
                    }
                }
            }
        }
        // As many lanes as led cells: one each, a tree.
        assert_eq!(edges.len(), led.len(), "seed {seed}: {edges:?}");
        // From every led cell, the lanes lead to a road or a location.
        for &from in &led {
            let mut seen = vec![from];
            let mut queue = vec![from];
            let mut found = false;
            while let Some(p) = queue.pop() {
                found |= root(p);
                for &(a, b) in &edges {
                    let next = if a == p {
                        b
                    } else if b == p {
                        a
                    } else {
                        continue;
                    };
                    if !seen.contains(&next) {
                        seen.push(next);
                        queue.push(next);
                    }
                }
            }
            assert!(found, "seed {seed}: the lanes from {from} lead nowhere");
        }
    }
}

/// The join goes through a gate, never through the fence beside it: a closed gate is a way.
#[test]
fn the_join_goes_through_a_gate() {
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let world = World {
        seed: 1,
        origin: Pos::new(0, 0),
    };
    let mut land = Land::new(CONTENT.view("showcase"), kit, world, kit.grass, SIZE);
    // A fenced pen of 9 × 5 cells, its gate in its west side.
    let pen = |p: Pos| (30..=40).contains(&p.x) && (10..=16).contains(&p.y);
    let rim = |p: Pos| pen(p) && !(31..=39).contains(&p.x) || pen(p) && !(11..=15).contains(&p.y);
    for p in land.cells().filter(|p| rim(*p)) {
        land.set(p, kit.fence);
    }
    land.set(Pos::new(30, 13), kit.gate);
    let before = land.terrain.clone();
    reach::join(&mut land, Pos::new(5, 5), false).expect("joined");
    assert!(land.terrain == before, "the join cut the pen open");
}

/// Farmland stamps only the outdoor vaults that name it (its barns and byres), and the other lands
/// only those that name no land.
#[test]
fn farmland_stamps_its_own_vaults_and_no_other_land_does() {
    let farm = ruins_of(CONTENT.view("showcase"), Landscape::Farmland);
    assert!(!farm.is_empty(), "farmland has vaults of its own");
    assert!(farm.iter().all(|v| v.lands.contains(&Landscape::Farmland)));
    let plains = ruins_of(CONTENT.view("showcase"), Landscape::Plains);
    assert!(!plains.is_empty() && plains.iter().all(|v| v.lands.is_empty()));
}

/// A vault's `lands` are lands, on an outdoor vault only.
#[test]
fn a_vault_keeps_only_to_lands_and_only_outdoors() {
    use crate::content::ContentFiles;
    let refused = |path: &str, text: &str, says: &str| {
        let mut files = ContentFiles::builtin();
        files.insert(path, text);
        let err = Content::load(&files).expect_err(says).message;
        assert!(err.contains(says), "{says}: {err}");
    };
    let map = "map = '''\n...\n.#.\n...\n'''\n";
    refused(
        "vaults/shed.toml",
        &format!("name = \"Shed\"\nkind = \"outdoor\"\nlands = [\"road\"]\n{map}"),
        "`lands`: `road` is not a land",
    );
    refused(
        "vaults/cellar.toml",
        "name = \"Cellar\"\nlands = [\"farmland\"]\nmap = '''\n###\n#.#\n#+#\n'''\n",
        "`lands`: only an outdoor vault keeps to lands",
    );
    refused(
        "levels/croft.toml",
        "name = \"Croft\"\nlands = [\"farmland\"]\nmap = '''\n###\n#.#\n###\n'''\n",
        "`lands`: only a vault keeps to lands",
    );
}

/// A lane keeps to the field lines: on bare ground under the world's block grid, a lane from each
/// of a run of ports on every side to the middle enters no more cells inside blocks (off a line
/// and not beside one) than the fewest any way from its stub to the middle must.
#[test]
fn a_lane_enters_as_few_cells_inside_the_blocks_as_it_must() {
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let world = World {
        seed: 1,
        origin: Pos::new(0, 0),
    };
    let blocks = blocks(1);
    let (w, h) = SIZE;
    let line = |p: Pos| blocks.on_line((p.x, p.y));
    let inside = |p: Pos| {
        !line(p)
            && [Dir::N, Dir::E, Dir::S, Dir::W]
                .iter()
                .all(|d| !line(p.step(*d)))
    };
    let to = Pos::new(w / 2, h / 2);
    let mut lanes = 0;
    for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
        let len = ports::length(SIZE, side);
        for at in (4..len - 4).step_by(3) {
            let mut land = Land::new(CONTENT.view("showcase"), kit, world, kit.grass, SIZE);
            let port = Port {
                side,
                kind: PortKind::Lane,
                at,
                width: 1,
            };
            lanes::lay(&mut land, &[port], Some(blocks), to);
            let (ix, iy) = side.opposite().delta();
            let rim = port.cells(SIZE)[0];
            let stub: Vec<Pos> = (0..=2)
                .map(|k| Pos::new(rim.x + ix * k, rim.y + iy * k))
                .collect();
            let start = stub[2];
            let laid = (land.cells())
                .filter(|p| land.get(*p) == Some(kit.road) && !stub.contains(p))
                .filter(|p| inside(*p))
                .count();
            // The fewest cells inside blocks on any way from the stub's end to the middle, off
            // the rim (a 0–1 search: a cell inside costs one).
            let mut fewest = Grid::new(w, h, u32::MAX);
            let mut deque = std::collections::VecDeque::from([(start, 0)]);
            fewest[start] = 0;
            while let Some((p, n)) = deque.pop_front() {
                if n > fewest[p] {
                    continue;
                }
                for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                    let q = p.step(d);
                    if !land.in_bounds(q) || land.on_edge(q) {
                        continue;
                    }
                    let m = n + u32::from(inside(q));
                    if m < fewest[q] {
                        fewest[q] = m;
                        if m == n {
                            deque.push_front((q, m));
                        } else {
                            deque.push_back((q, m));
                        }
                    }
                }
            }
            assert_eq!(
                laid as u32, fewest[to],
                "{side:?} port at {at}: the lane goes inside blocks where it need not"
            );
            lanes += 1;
        }
    }
    assert!(lanes > 0);
}

/// Every farmland square of the Ascmearc and every steading beside farmland, as the world's square
/// (`mapgen::square_terrain`), for each seed: from its roads and lanes,
/// through the gates and doors and never over a field line's hedge, fence, or wall (on the
/// square's farmland, `borders.rs`), every walkable farmland cell off the rim is reached (a band of
/// another land is joined as its land is, `reach.rs`; a rim cell may be a sliver of a block that
/// opens on the next square): every block keeps a gate on a way to the road, and the steading's
/// yard, roads, and lanes are one.
#[test]
fn every_block_of_every_farmland_square_is_reached_from_the_lanes() {
    let overworld = CONTENT.overworld_of("ascmearc").expect("the overworld");
    let def = |p: Pos| overworld.terrain.get(p).map(|t| CONTENT.terrain(*t));
    let cells: Vec<(Pos, bool)> = (overworld.terrain.iter())
        .filter_map(|(p, _)| {
            let d = def(p)?;
            let fields = d.landscape == Some(Landscape::Farmland);
            let farmland =
                |q: Pos| def(q).is_some_and(|d| d.landscape == Some(Landscape::Farmland));
            let steading = d.id.as_str() == "steading"
                && [Dir::N, Dir::E, Dir::S, Dir::W]
                    .iter()
                    .any(|s| farmland(p.step(*s)));
            (fields || steading).then_some((p, fields))
        })
        .collect();
    assert!(cells.iter().any(|(_, f)| *f) && cells.iter().any(|(_, f)| !*f));
    let bounds = ["bush", "fence", "drystone_wall"].map(id);
    let road = id("dirt_road");
    for seed in 1..=3 {
        let blocks = blocks(seed);
        let fall = super::fall::Fall::of_world(&CONTENT, "ascmearc", seed).expect("an overworld");
        for &(cell, fields) in &cells {
            let local = local_area_id(cell);
            let t =
                &crate::mapgen::square_terrain(&CONTENT, ("ascmearc", seed), &local, SIZE, &fall)
                    .expect("a square")
                    .template()
                    .terrain
                    .clone();
            let (w, h) = (t.width(), t.height());
            let at = |p: Pos| (cell.x * w + p.x, cell.y * h + p.y);
            let farmland_cells = farmland(seed, (cell.x, cell.y));
            let farmland = |p: Pos| farmland_cells.get(p).copied().unwrap_or(false);
            let rim = |p: Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
            // A field line's boundary, on the square's farmland.
            let bound = |p: Pos| {
                fields
                    && farmland(p)
                    && blocks.on_line(at(p))
                    && t.get(p).is_some_and(|t| bounds.contains(t))
            };
            let way = |p: Pos| {
                t.get(p).is_some_and(|x| {
                    let def = CONTENT.terrain(*x);
                    def.is_closed_door() || def.walkable && !bound(p)
                })
            };
            let mut reached = Grid::new(w, h, false);
            let mut queue: Vec<Pos> = (t.iter())
                .filter(|(_, x)| **x == road)
                .map(|(p, _)| p)
                .collect();
            assert!(
                !queue.is_empty(),
                "seed {seed} {cell} ({w} × {h}) has a lane"
            );
            for p in &queue {
                reached[*p] = true;
            }
            while let Some(c) = queue.pop() {
                for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                    let q = c.step(d);
                    if t.in_bounds(q) && !reached[q] && way(q) {
                        reached[q] = true;
                        queue.push(q);
                    }
                }
            }
            for (p, _) in t.iter() {
                // What lies round a cell cut off, by row, for the message.
                let round = || {
                    (-2..=2)
                        .map(|dy| {
                            (-2..=2)
                                .map(|dx| {
                                    let q = Pos::new(p.x + dx, p.y + dy);
                                    let name = t.get(q).map(|x| CONTENT.terrain(*x).id.as_str());
                                    format!(
                                        "{}{}",
                                        name.unwrap_or("-"),
                                        if bound(q) { "|" } else { "" }
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                assert!(
                    reached[p] || !way(p) || rim(p) || !farmland(p),
                    "seed {seed} {cell} ({w} × {h}): {p} is cut off from the lanes\n{}",
                    round()
                );
            }
        }
    }
}
