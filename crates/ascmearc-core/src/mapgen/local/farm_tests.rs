//! Fields (`farm.rs`, `lanes.rs`, docs/design/level-generators.md §6.5): farmland squares of the
//! Ascmearc round Cēaptūn and Holtwīc, read against the block grid the test reads itself.

use super::farm::Blocks;
use super::kit::Kit;
use super::land::Land;
use super::noise::World;
use super::tests::describe;
use super::*;
use crate::content::{FieldBlocks, local_area_id};
use crate::grid::Grid;
use crate::test_support::CONTENT;

/// Farmland cells of the Ascmearc, each with its neighbour to the east and to the south farmland
/// too.
const FIELDS: [(i32, i32); 3] = [(15, 24), (19, 29), (13, 18)];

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
/// across both is the same block on both sides: the facing rim cells of one block hold the same
/// use, or the same boundary.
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
                    if bp != bq {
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

/// A lane crosses every edge between two farmland cells, and between farmland and a road or a
/// location (a town), and no other edge; both squares of an edge put it in the same place.
#[test]
fn lanes_cross_between_farmland_and_to_roads_and_towns() {
    let overworld = CONTENT.overworld_of("ascmearc").expect("the overworld");
    let def = |p: Pos| overworld.terrain.get(p).map(|t| CONTENT.terrain(*t));
    let farmland = |p: Pos| def(p).is_some_and(|d| d.landscape == Some(Landscape::Farmland));
    let led = |p: Pos| {
        def(p).is_some_and(|d| {
            d.stairs.is_some() || matches!(d.landscape, Some(Landscape::Farmland | Landscape::Road))
        })
    };
    let lanes = |p: Pos, side: Dir| {
        ports(&CONTENT, ("ascmearc", 1), &local_area_id(p))
            .into_iter()
            .filter(|port| port.side == side && port.kind == PortKind::Lane)
            .map(|port| (port.at, port.width))
            .collect::<Vec<_>>()
    };
    let mut crossed = 0;
    for (cell, _) in overworld.terrain.iter() {
        if !farmland(cell) {
            continue;
        }
        for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let other = cell.step(side);
            let mine = lanes(cell, side);
            assert_eq!(mine.len(), usize::from(led(other)), "{cell} {side:?}");
            if CONTENT.local_area_at(overworld, other).is_some() {
                assert_eq!(mine, lanes(other, side.opposite()), "{cell} {side:?}");
            }
            crossed += mine.len();
        }
    }
    assert!(crossed > 0, "lanes cross");
}

/// The join goes through a gate, never through the fence beside it: a closed gate is a way.
#[test]
fn the_join_goes_through_a_gate() {
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let world = World {
        seed: 1,
        origin: Pos::new(0, 0),
    };
    let mut land = Land::new(&CONTENT, kit, world, kit.grass, SIZE);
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
    let farm = ruins_of(&CONTENT, Landscape::Farmland);
    assert!(!farm.is_empty(), "farmland has vaults of its own");
    assert!(farm.iter().all(|v| v.lands.contains(&Landscape::Farmland)));
    let plains = ruins_of(&CONTENT, Landscape::Plains);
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
