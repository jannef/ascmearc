use super::*;
use crate::content::{Turn, Vault, local_area_id};
use crate::grid::Grid;
use crate::mapgen::shallows::laid;
use crate::rng::parse_seed;
use crate::test_support::{CONTENT, Memo, Scene, open_ground, scene, stamps, walked};
use ascmearc_floors::search;
use proptest::prelude::*;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::Arc;

/// The built-in content with cells of the Ascmearc's map drawn anew, each as its legend's sign.
pub(super) fn redrawn(cells: &[(Pos, char)]) -> Scene {
    let map = "campaigns/ascmearc/levels/ascmearc.toml";
    let text = include_str!("../../../../../assets/campaigns/ascmearc/levels/ascmearc.toml");
    let head = text.find("map = '''\n").expect("a map") + "map = '''\n".len();
    let mut rows: Vec<Vec<char>> = text[head..].lines().map(|l| l.chars().collect()).collect();
    for (p, sign) in cells {
        rows[p.y as usize][p.x as usize] = *sign;
    }
    let rows: Vec<String> = rows.into_iter().map(String::from_iter).collect();
    scene("").file(map, &format!("{}{}\n", &text[..head], rows.join("\n")))
}

fn area(seed: u64, x: i32, y: i32) -> LevelTemplate {
    crate::mapgen::generate(
        &CONTENT,
        ("showcase", seed),
        &local_area_id(Pos::new(x, y)),
        None,
    )
    .expect("generates")
}

/// [`area`], made once for every test that asks: squares many edges share.
fn kept_area(seed: u64, cell: Pos) -> Arc<LevelTemplate> {
    static MADE: Memo<(u64, Pos), LevelTemplate> = Memo::new();
    MADE.get((seed, cell), || area(seed, cell.x, cell.y))
}

/// The showcase's square at `(x, y)` as the world makes it (a river's square too).
fn world_square(seed: u64, x: i32, y: i32) -> LevelTemplate {
    let id = local_area_id(Pos::new(x, y));
    let fall = fall::Fall::of_world(&CONTENT, "showcase", seed).expect("an overworld");
    let made =
        crate::mapgen::square_terrain(&CONTENT, ("showcase", seed), &id, SIZE, (&fall, None, None));
    made.expect("generates").template().clone()
}

/// A square of `landscape` on `ground` at `world` with nothing in or beside it, so every level is
/// the land's own.
pub(super) fn bare(landscape: Landscape, ground: TerrainId, world: noise::World) -> Setting {
    Setting {
        landscape,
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
    }
}

/// Overworld cells with every landscape and every neighbor that shapes an area (see the map in
/// `assets/campaigns/showcase/levels/overworld.toml`).
const CELLS: [(&str, i32, i32); 13] = [
    ("plains", 42, 19),
    ("grassland", 40, 10),
    ("forest", 25, 20),
    ("forest by the plains", 30, 19),
    ("dense forest", 10, 20),
    ("hills", 20, 40),
    ("hills under the mountains", 24, 3),
    ("swamp", 60, 44),
    ("road west to east", 40, 23),
    ("road through the Thornwood", 10, 25),
    ("road to the bridge, river at a corner", 61, 21),
    ("plains by the river", 57, 12),
    ("plains by the lake", 65, 28),
];

/// The terrain id of `name`.
fn id(name: &str) -> TerrainId {
    CONTENT.terrain_id(name).expect("terrain")
}

/// A map with one character per terrain (several share a glyph in the game), the start as `@`,
/// and running water as the way it flows.
fn debug_map(level: &LevelTemplate) -> String {
    let chars: &[(&str, char)] = &[
        ("forest_floor", '.'),
        ("grass", ','),
        ("dry_grass", ':'),
        ("rocky_ground", '_'),
        ("marsh", '"'),
        ("tall_grass", ';'),
        ("flowers", '*'),
        ("buttercups", '+'),
        ("bluebells", '%'),
        ("bush", 'b'),
        ("tree", 'T'),
        ("pine", 'P'),
        ("spruce", 'S'),
        ("dead_tree", 'Y'),
        ("boulder", 'o'),
        ("crag", 'A'),
        ("standing_stone", 'O'),
        ("reeds", '|'),
        ("water", '~'),
        ("shallow_water", '≈'),
        ("knee_deep_water", '≈'),
        ("thigh_deep_water", '≈'),
        ("dirt_road", '='),
        ("bridge", 'H'),
        ("wall", '#'),
        ("flagstones", '-'),
        ("rubble", '\''),
        ("altar", '_'),
        ("plough", 'p'),
        ("stubble", 's'),
        ("crop", 'c'),
        ("fence", 'F'),
        ("drystone_wall", 'W'),
        ("gate_closed", 'G'),
        // Outdoor vaults' houses (`steading.rs`, ruins).
        ("timber_wall", 'X'),
        ("plank_floor", 'n'),
        ("door_closed", 'D'),
        ("door_open", 'd'),
        ("bed", 'B'),
        ("table", 'm'),
        ("stool", 'k'),
        ("barrel", 'r'),
    ];
    let mut out = String::new();
    for y in 0..level.terrain.height() {
        for x in 0..level.terrain.width() {
            let p = Pos::new(x, y);
            let def = CONTENT.terrain(level.terrain[p]);
            let c = if level.player_start == Some(p) {
                '@'
            } else if let Some(f) = level.flow.get(&p) {
                match f.dir {
                    Dir::N => '^',
                    Dir::S => 'v',
                    Dir::E => '>',
                    Dir::W => '<',
                    Dir::NE | Dir::SW => '/',
                    Dir::NW | Dir::SE => '\\',
                }
            } else {
                chars
                    .iter()
                    .find(|(id, _)| *id == def.id)
                    .map_or('?', |(_, c)| *c)
            };
            out.push(c);
        }
        out.push('\n');
    }
    out
}

/// Header (name, flow speeds) plus the map, for snapshots: the terrain, the start, and the
/// water's flow, never the creatures or lights put on it (those churn with the rosters;
/// creatures are checked instead, on walkable ground, one to a cell).
pub(super) fn describe(level: &LevelTemplate) -> String {
    let mut stood = BTreeSet::new();
    for c in &level.creatures {
        let def = CONTENT.terrain(level.terrain[c.pos]);
        assert!(def.walkable, "a creature on {} at {}", def.id, c.pos);
        assert!(stood.insert(c.pos), "two creatures at {}", c.pos);
    }
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let mut out = format!("{} ({}) {w}x{h}\n", level.name, level.id);
    let speeds: BTreeSet<u16> = level.flow.values().map(|f| f.speed).collect();
    let _ = writeln!(out, "flow speeds {speeds:?}");
    out + &debug_map(level)
}

#[test]
fn plains_snapshot() {
    insta::assert_snapshot!("plains_seed_1", describe(&area(1, 42, 19)));
}

#[test]
fn grassland_snapshot() {
    insta::assert_snapshot!("grassland_seed_1", describe(&area(1, 40, 10)));
}

#[test]
fn forest_snapshot() {
    insta::assert_snapshot!("forest_seed_1", describe(&area(1, 25, 20)));
}

#[test]
fn dense_forest_snapshot() {
    insta::assert_snapshot!("dense_forest_seed_1", describe(&area(1, 10, 20)));
}

#[test]
fn hills_snapshot() {
    let seed = parse_seed("ascmearc").expect("word seed");
    insta::assert_snapshot!("hills_seed_ascmearc", describe(&area(seed, 20, 40)));
}

#[test]
fn swamp_snapshot() {
    insta::assert_snapshot!("swamp_seed_7", describe(&area(7, 60, 44)));
}

/// The Wildlands' river's east square (59, 12): land with the river through it.
#[test]
fn river_snapshot() {
    insta::assert_snapshot!("river_seed_1", describe(&world_square(1, 59, 12)));
}

#[test]
fn road_snapshot() {
    insta::assert_snapshot!("road_seed_2", describe(&area(2, 40, 23)));
}

/// (cell, the creatures it may hold) on the showcase's overworld: forest, dense forest, hills,
/// swamp.
const WILD: [((i32, i32), &[&str]); 4] = [
    ((25, 20), &["deer", "boar"]),
    ((10, 20), &["deer", "lynx"]),
    ((20, 40), &["badger"]),
    ((60, 44), &[]),
];

/// An area's creatures are its land's deer and its beast (a fairy ring's sprite, ruins in any
/// land, aside).
#[test]
fn an_areas_creatures_are_its_lands_own() {
    for ((x, y), allowed) in WILD {
        for seed in 0..2 {
            for c in &area(seed, x, y).creatures {
                let id = CONTENT.creature(c.creature).id.as_str();
                assert!(
                    id == "sprite" || allowed.contains(&id),
                    "{id} in ({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn an_areas_beasts_graze_away_from_the_middle() {
    for ((x, y), _) in WILD {
        for seed in 0..2 {
            let level = area(seed, x, y);
            let start = level.player_start.expect("start");
            for c in level.creatures.iter() {
                let id = CONTENT.creature(c.creature).id.as_str();
                if id == "sprite" {
                    continue;
                }
                let (dx, dy) = (c.pos.x - start.x, 2 * (c.pos.y - start.y));
                assert!(dx * dx + dy * dy >= 20 * 20, "{id} too near the middle");
            }
        }
    }
}

/// Share of the cells (permille) with one of `terrain`.
fn share(level: &LevelTemplate, terrain: &[&str]) -> usize {
    let ids: Vec<TerrainId> = terrain.iter().map(|t| id(t)).collect();
    let n = level.terrain.cells().len();
    level
        .terrain
        .cells()
        .iter()
        .filter(|t| ids.contains(t))
        .count()
        * 1000
        / n
}

/// Everything a local area promises.
fn check(level: &LevelTemplate, cell: Pos) -> Result<(), TestCaseError> {
    let content = &**CONTENT;
    let terrain = &level.terrain;
    let (w, h) = SIZE;
    prop_assert_eq!((terrain.width(), terrain.height()), (w, h));
    prop_assert_eq!(level.kind, LevelKind::Outdoor);
    prop_assert!(level.stairs.is_empty());

    // The start is dry ground in the middle third, and the player reaches every walkable cell
    // from it.
    let start = level.player_start.expect("a start");
    let def = content.terrain(terrain[start]);
    prop_assert!(def.walkable && def.move_cost <= 100, "start on {}", def.id);
    prop_assert!((w / 3..2 * w / 3).contains(&start.x) && (h / 3..2 * h / 3).contains(&start.y));
    let reach = walked(level, start, |p| open_ground(level, p));
    for (p, t) in terrain.iter() {
        prop_assert!(
            !content.terrain(*t).walkable || reach[p],
            "{} unreachable in {}",
            p,
            level.id
        );
    }

    // Every way in (from a walkable cell beside it): an arrival on that side (or corner),
    // reachable, on the edge.
    let overworld = content.overworld_of("showcase").expect("an overworld");
    let walkable = |d: Dir| {
        (overworld.terrain.get(cell.step(d))).is_some_and(|t| content.terrain(*t).walkable)
    };
    for side in Dir::ALL.into_iter().filter(|d| walkable(*d)) {
        let p = arrival(terrain, content, side).expect("an arrival");
        prop_assert!(reach[p], "arrival {} from {}", p, side);
        let (dx, dy) = side.delta();
        let on = (dx == -1 && p.x == 0)
            || (dx == 1 && p.x == w - 1)
            || (dy == -1 && p.y == 0)
            || (dy == 1 && p.y == h - 1);
        prop_assert!(on, "arrival {} not on side {}", p, side);
    }

    // Running water, and only running water, flows; one speed per area (a river's).
    for (p, t) in terrain.iter() {
        prop_assert_eq!(
            content.terrain(*t).flows(),
            level.flow.contains_key(&p),
            "{}",
            p
        );
    }
    let speeds: BTreeSet<u16> = level.flow.values().map(|f| f.speed).collect();
    prop_assert!(speeds.len() <= 1, "{:?}", speeds);

    // Patrols loop over walkable terrain; nothing glows but ruins; objects from ruins lie on
    // walkable terrain.
    for spawn in &level.creatures {
        crate::content::validate_route(level, content, spawn).map_err(TestCaseError::fail)?;
    }
    for p in level.objects.keys() {
        prop_assert!(content.terrain(level.terrain[*p]).walkable, "{}", p);
    }
    prop_assert_eq!(level.ambient, crate::light::Light::DARK);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    #[test]
    fn every_kind_of_area_is_valid(seed: u64) {
        for (what, x, y) in CELLS {
            let a = area(seed, x, y);
            check(&a, Pos::new(x, y)).map_err(|e| TestCaseError::fail(format!("{what}: {e}")))?;
        }
    }

    /// The landscapes keep what every seed gives them: a road on roads, the river through its
    /// square running downstream, the lake's shore. How much of a square is trees, crags, or pools depends on
    /// where it lies in the world fields, with no bound that holds for every seed: the snapshots
    /// show them.
    #[test]
    fn landscapes_keep_their_fixed_features(seed: u64) {
        prop_assert!(share(&area(seed, 40, 23), &["dirt_road"]) > 0, "a road on roads");
        // The river runs through its two squares (its course on the line between them,
        // winding into either), downstream (south, as on the overworld), never back up; the land
        // beside it is dry.
        let (river, other) = (world_square(seed, 58, 12), world_square(seed, 59, 12));
        let flows: Vec<_> = river.flow.iter().chain(&other.flow).collect();
        prop_assert!(!flows.is_empty(), "running water");
        for (p, flow) in flows {
            prop_assert!(flow.dir.delta().1 >= 0, "{} runs {:?}", p, flow.dir);
        }
        prop_assert!(share(&area(seed, 57, 12), &["deep_water"]) == 0, "a dry bank");
        let east = river.terrain.width() - 1;
        // The lake's deep water reaches the east side, facing the lake's square.
        let lake = area(seed, 65, 28);
        prop_assert_eq!(lake.terrain[Pos::new(east, 20)], id("deep_water"));
    }
}

/// The same square whoever comes first, and with all that lies and grazes on it.
#[test]
fn the_same_seed_makes_the_same_area() {
    for (what, x, y) in CELLS {
        assert!(*kept_area(1, Pos::new(x, y)) == area(1, x, y), "{what}");
    }
}

/// The first area of [`CELLS`] (by seed, then cell) with an outdoor vault that `has` what is asked
/// stamped turned, the vault as it lies and where.
fn with_ruins(has: impl Fn(&Vault) -> bool) -> (LevelTemplate, Vault, Pos) {
    let outdoor: Vec<&Vault> = (CONTENT.vaults().iter())
        .filter(|v| v.is_outdoor() && has(v))
        .collect();
    (0..200)
        .flat_map(|seed| CELLS.iter().map(move |(_, x, y)| (seed, *x, *y)))
        .find_map(|(seed, x, y)| {
            let level = area(seed, x, y);
            let lies = (outdoor.iter()).find_map(|v| {
                let turned = stamps(&level, v)
                    .into_iter()
                    .find(|(_, t)| *t != Turn::NONE);
                turned.map(|(at, t)| (v.turned(t), at))
            });
            lies.map(|(vault, at)| (level, vault, at))
        })
        .expect("ruins on some area")
}

#[test]
fn ruins_are_outdoor_vaults_stamped_with_their_lights() {
    let (level, vault, at) = with_ruins(|v| !v.template.lights.is_empty());
    for (p, light) in &vault.template.lights {
        let shifted = Pos::new(at.x + p.x, at.y + p.y);
        assert_eq!(level.lights.get(&shifted), Some(light));
    }
}

#[test]
fn ruins_are_outdoor_vaults_stamped_with_their_objects() {
    let (level, vault, at) = with_ruins(|v| !v.template.objects.is_empty());
    for (p, pile) in &vault.template.objects {
        let shifted = Pos::new(at.x + p.x, at.y + p.y);
        assert_eq!(level.objects.get(&shifted), Some(pile));
    }
}

#[test]
fn arrivals_prefer_dry_ground_near_the_middle_of_the_side() {
    let level = area(1, 57, 12);
    let h = SIZE.1;
    let west = arrival(&level.terrain, &CONTENT, Dir::W).expect("west");
    assert_eq!(west.x, 0);
    assert!(CONTENT.terrain(level.terrain[west]).move_cost <= 100);
    assert!((west.y - h / 2).abs() < 6);
    let corner = arrival(&level.terrain, &CONTENT, Dir::NW).expect("north-west");
    assert!(corner.x + corner.y < 8, "{corner}");
}

#[test]
fn only_explorable_cells_have_areas() {
    let err = |id: &str| crate::mapgen::generate(&CONTENT, ("showcase", 1), id, None).unwrap_err();
    // Mountains, the river, and the Hall.
    for cell in ["local:0,0", "local:59,12", "local:46,23", "local:9,99"] {
        assert_eq!(err(cell), GenError::NotAGeneratedLevel(cell.into()));
    }
}

/// A lake has deep water inside and a wadeable shore: water lies between the deep and
/// the land, in this square and across its rim, as the band's world function lays it.
#[test]
fn lakes_have_deep_water_and_a_wadeable_shore() {
    let deep = id("deep_water");
    let shallow = [
        deep,
        id("water"),
        id("shallow_water"),
        id("thigh_deep_water"),
        id("running_water"),
        id("reeds"),
        id("bridge"),
        id("dirt_road"),
    ];
    for seed in 0..8 {
        let a = area(seed, 65, 28);
        let cells: Vec<Pos> = (a.terrain.iter())
            .filter(|(_, t)| **t == deep)
            .map(|(p, _)| p)
            .collect();
        assert!(cells.len() > 100, "seed {seed}: {}", cells.len());
        for p in &cells {
            // Shallow water, or a road's bridge, lies between it and the land.
            let inside = (Dir::ALL.iter()).filter(|d| a.terrain.in_bounds(p.step(**d)));
            let ringed = inside
                .clone()
                .all(|d| shallow.contains(&a.terrain[p.step(*d)]));
            let around: Vec<&str> = inside
                .map(|d| CONTENT.terrain(a.terrain[p.step(*d)]).id.as_str())
                .collect();
            assert!(ringed, "seed {seed}: {p:?} {around:?}");
        }
        // A pond and its streams stay wadeable (a fen's pools have deep water of their own,
        // `fen_tests.rs`; a river's band is deep in the middle, as its square is).
        let other = area(seed, 42, 19);
        assert!(!other.terrain.cells().contains(&deep), "seed {seed}");
    }
}

#[test]
fn a_retry_never_changes_the_rim() {
    let (w, h) = SIZE;
    let mut compared = 0;
    for seed in 0..4 {
        for (what, x, y) in CELLS {
            let id = local_area_id(Pos::new(x, y));
            let area = CONTENT.local_area("showcase", &id).expect("an area");
            let kit = Kit::resolve(&CONTENT).expect("kit");
            let setting = Setting::read(&CONTENT, &area, seed, SIZE);
            let def = CONTENT.lands().get(setting.landscape).expect("a land");
            let streams = fall::Fall::of(&CONTENT, area.overworld, seed).at(area.pos);
            let ports = ports::route(&CONTENT, &area, &setting, &streams);
            let attempt = |k| {
                let mut rng = crate::rng::Rng::map(seed, &id, k);
                let draws = (&mut courses(seed, &id), &mut rng);
                let course = (&ports[..], (streams.spring, streams.pond));
                let made = build(
                    CONTENT.view("showcase"),
                    kit,
                    (&setting, def, None),
                    course,
                    (draws, false),
                    ((None, None), None, None),
                );
                made.map(|(l, _, _)| l.terrain)
            };
            let Some(first) = attempt(0) else { continue };
            for k in 1..3 {
                let Some(other) = attempt(k) else { continue };
                for p in first.iter().map(|(p, _)| p) {
                    if p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1 {
                        assert_eq!(first[p], other[p], "{what}, seed {seed}, attempt {k}: {p}");
                    }
                }
                // Open country is grown from the world alone (`open.rs`): an attempt changes
                // only its glade, ponds, and ruins, which may leave the same land.
                if !matches!(def.kind, LandKind::Open(_)) {
                    assert_ne!(first, other, "{what}: another attempt, another inside");
                }
                compared += 1;
            }
        }
    }
    assert!(compared > 50, "{compared}");
}

/// What a port's rim cell must be in `level`: a road (or its bridge) for a road, the area's open
/// ground for a way, shallow water for a stream (or a band's water, where it runs into one, deep
/// in a lake's).
pub(super) fn port_cell_ok(level: &LevelTemplate, port: &Port, p: Pos) -> bool {
    let t = level.terrain[p];
    match port.kind {
        PortKind::Road => t == id("dirt_road") || t == id("bridge"),
        PortKind::Lane => t == id("dirt_road"),
        PortKind::Way => Some(t) == level.floor,
        PortKind::Stream => ["shallow_water", "water", "running_water", "deep_water"]
            .iter()
            .any(|water| id(water) == laid(t)),
    }
}

/// The edge test for ports: for the square of `cell` and
/// its neighbour on `side`, every port is on both facing rims at the same offset, kind, and
/// width, what its kind says on both, and under no band (no water) on either. Whether there was
/// an edge to test: both cells have a square.
fn ports_meet(seed: u64, cell: Pos, side: Dir) -> Result<bool, TestCaseError> {
    let other = cell.step(side);
    let (a, b) = (local_area_id(cell), local_area_id(other));
    if CONTENT.local_area("showcase", &a).is_none() || CONTENT.local_area("showcase", &b).is_none()
    {
        return Ok(false);
    }
    let at = ("showcase", seed);
    static ROUTED: Memo<(u64, Pos), Vec<Port>> = Memo::new();
    let mine = ROUTED.get((seed, cell), || ports(&CONTENT, at, &a));
    let mine: Vec<&Port> = mine.iter().filter(|p| p.side == side).collect();
    let theirs = ROUTED.get((seed, other), || ports(&CONTENT, at, &b));
    let theirs = (theirs.iter()).filter(|p| p.side == side.opposite());
    let theirs: Vec<&Port> = theirs.collect();
    let key = |ps: &[&Port]| {
        ps.iter()
            .map(|p| (p.kind, p.at, p.width))
            .collect::<Vec<_>>()
    };
    prop_assert_eq!(key(&mine), key(&theirs), "{} {} seed {}", cell, side, seed);
    // Two walkable cells always share a way.
    prop_assert!(
        mine.iter().any(|p| p.kind == PortKind::Way),
        "{} {}",
        cell,
        side
    );
    let (la, lb) = (kept_area(seed, cell), kept_area(seed, other));
    for (port, there) in mine.iter().zip(&theirs) {
        let (ca, cb) = (port.cells(SIZE), there.cells(SIZE));
        prop_assert_eq!(ca.len(), cb.len());
        for (p, q) in ca.into_iter().zip(cb) {
            prop_assert!(
                port_cell_ok(&la, port, p),
                "{} {}: {:?} at {}",
                cell,
                side,
                port,
                p
            );
            prop_assert!(
                port_cell_ok(&lb, there, q),
                "{} {}: {:?} at {}",
                other,
                side,
                there,
                q
            );
        }
    }
    Ok(true)
}

/// Between every two lands that lie side by side, along a road, and by the river and the lake, whose
/// bands lie over the ends of the edge.
#[test]
fn ports_meet_across_the_edges_of_every_land() {
    for (what, x, y, side) in [
        ("two swamps", 60, 44, Dir::E),
        ("two swamps", 60, 44, Dir::S),
        ("grassland and swamp", 42, 45, Dir::E),
        ("two plains", 42, 19, Dir::E),
        ("two grasslands", 40, 10, Dir::S),
        ("grassland and plains", 37, 19, Dir::E),
        ("two woods", 25, 20, Dir::E),
        ("two dense woods", 10, 20, Dir::S),
        ("a road", 40, 23, Dir::E),
        ("by the river", 57, 11, Dir::S),
        ("by the lake", 65, 27, Dir::S),
    ] {
        for seed in 0..2 {
            let met = ports_meet(seed, Pos::new(x, y), side);
            assert!(met.expect("they meet"), "{what}, seed {seed}: no edge");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Ports meet across every edge of random cells of the overworld, east and south.
    #[test]
    fn ports_meet_across_edges(seed: u64, x in 0..120i32, y in 0..60i32) {
        for side in [Dir::E, Dir::S] {
            ports_meet(seed, Pos::new(x, y), side)?;
        }
    }
}

#[test]
fn ports_keep_off_the_bands() {
    // Along the river (east of the plains at 57,12) its band covers the rims' ends near it: no
    // road or way port lies on water there (a stream's may: it runs into the band).
    let water = [id("water"), id("deep_water"), id("running_water")];
    for seed in 0..6 {
        for (x, y) in [(57, 12), (57, 11), (57, 13), (65, 28), (65, 27)] {
            let level = area(seed, x, y);
            let ports = ports(&CONTENT, ("showcase", seed), &local_area_id(Pos::new(x, y)));
            for port in ports.iter().filter(|p| p.kind != PortKind::Stream) {
                for p in port.cells(SIZE) {
                    assert!(
                        !water.contains(&level.terrain[p]),
                        "{x},{y} seed {seed}: {port:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn roads_cross_at_their_ports() {
    // The road west to east: a road port on both sides, the road's rim cells only there.
    for seed in 0..6 {
        let level = area(seed, 40, 23);
        let ports = ports(&CONTENT, ("showcase", seed), "local:40,23");
        let roads: Vec<&Port> = ports.iter().filter(|p| p.kind == PortKind::Road).collect();
        let sides: Vec<Dir> = roads.iter().map(|p| p.side).collect();
        assert_eq!(sides, [Dir::E, Dir::W], "seed {seed}");
        let (w, h) = SIZE;
        let rim = |p: &Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
        let on_rim: Vec<Pos> = (level.terrain.iter())
            .filter(|(p, t)| rim(p) && (**t == id("dirt_road") || **t == id("bridge")))
            .map(|(p, _)| p)
            .collect();
        let at_ports: Vec<Pos> = roads.iter().flat_map(|p| p.cells(SIZE)).collect();
        for p in &on_rim {
            assert!(at_ports.contains(p), "seed {seed}: road on the rim at {p}");
        }
        assert_eq!(on_rim.len(), at_ports.len(), "seed {seed}");
    }
}

/// The cells of `level` reached from `from` over the terrain `wet`, 4-connected.
fn flood_over(level: &LevelTemplate, from: &[Pos], wet: &[TerrainId]) -> Grid<bool> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let over = |p: Pos| wet.contains(&laid(level.terrain[p]));
    search::flood(w, h, from.iter().copied(), over)
}

/// The stream port of `ports` on side `side`.
fn stream_port(ports: &[Port], side: Dir) -> Port {
    *(ports.iter())
        .find(|p| p.kind == PortKind::Stream && p.side == side)
        .unwrap_or_else(|| panic!("a stream port on {side}: {ports:?}"))
}

/// A stream followed from its spring down, square by square: its port on each edge the same on
/// both sides (the edge test), and inside each square the water joined from where it comes in to
/// where it goes out; without a river or lake beside the square, joined over shallow water (and
/// a road's bridge over it) alone, or through the pond of a filled hollow it runs on out of, with
/// no running water anywhere: a stream is shallow along its whole length. It ends in the water, a
/// swamp, or a pond.
#[test]
fn streams_run_on_from_spring_to_water() {
    let overworld = CONTENT.overworld_of("showcase").expect("an overworld");
    let (shallow, bridge) = (id("shallow_water"), id("bridge"));
    let any_water = [
        shallow,
        bridge,
        id("water"),
        id("running_water"),
        id("deep_water"),
    ];
    let mut squares = 0;
    for seed in 0..3 {
        let fall = fall::Fall::of(&CONTENT, overworld, seed);
        let springs: Vec<Pos> = (overworld.terrain.iter())
            .map(|(p, _)| p)
            .filter(|p| CONTENT.local_area_at(overworld, *p).is_some() && fall.at(*p).spring)
            .collect();
        assert!(springs.len() > 5, "seed {seed}: {} springs", springs.len());
        for &spring in springs.iter().step_by(springs.len() / 3) {
            let (mut cell, mut came) = (spring, None::<Dir>);
            loop {
                let streams = fall.at(cell);
                let name = local_area_id(cell);
                let level = kept_area(seed, cell);
                let ports = ports(&CONTENT, ("showcase", seed), &name);
                squares += 1;
                let Some((down, _)) = streams.out else {
                    let land = CONTENT.local_area_at(overworld, cell).expect("an area");
                    assert!(streams.pond || land.landscape == Landscape::Swamp, "{cell}");
                    if streams.pond {
                        assert!(level.terrain.cells().contains(&id("water")), "{cell}");
                    }
                    break;
                };
                let out = stream_port(&ports, down).cells(SIZE);
                if let Some(side) = came {
                    let into = stream_port(&ports, side).cells(SIZE);
                    let joined = flood_over(&level, &into, &any_water);
                    assert!(out.iter().any(|p| joined[*p]), "seed {seed}: {cell}");
                    let setting = Setting::read(
                        &CONTENT,
                        &CONTENT.local_area_at(overworld, cell).expect("an area"),
                        seed,
                        SIZE,
                    );
                    if setting.course.is_empty() && setting.lakes.is_empty() {
                        // A square in a filled hollow has a pond the stream runs through: its
                        // still water joins the courses there.
                        let still = if streams.pond { id("water") } else { shallow };
                        let joined = flood_over(&level, &into, &[shallow, bridge, still]);
                        assert!(out.iter().all(|p| joined[*p]), "seed {seed}: {cell}");
                        let running = id("running_water");
                        assert!(!level.terrain.cells().contains(&running), "{cell}");
                    }
                }
                let next = cell.step(down);
                if CONTENT.local_area_at(overworld, next).is_none() {
                    // The water, or a mountain it runs into.
                    break;
                }
                ports_meet(seed, cell, down).expect("the stream's port meets");
                (cell, came) = (next, Some(down.opposite()));
            }
        }
    }
    assert!(squares > 15, "{squares} squares followed");
}

/// Water runs downhill: a stream that leaves a square never goes out on a side facing a
/// mountain or the volcano, the highest ground, in either campaign. Streams may come down out of
/// the mountains into a square; they never run back up into them.
#[test]
fn no_stream_leaves_a_square_towards_a_mountain() {
    let mut out = 0;
    for campaign in ["showcase", "ascmearc"] {
        let overworld = CONTENT.overworld_of(campaign).expect("an overworld");
        for seed in 0..4 {
            let fall = fall::Fall::of(&CONTENT, overworld, seed);
            for (cell, _) in overworld.terrain.iter() {
                let Some(area) = CONTENT.local_area_at(overworld, cell) else {
                    continue;
                };
                let streams = fall.at(cell);
                let Some((side, _)) = streams.out else {
                    continue;
                };
                let setting = Setting::read(&CONTENT, &area, seed, SIZE);
                let ports = ports::route(&CONTENT, &area, &setting, &streams);
                stream_port(&ports, side);
                out += 1;
                let next = CONTENT.terrain(overworld.terrain[cell.step(side)]);
                assert!(
                    !["mountains", "volcano"].contains(&next.id.as_str()),
                    "{campaign} seed {seed}: the stream of {cell} leaves {side} into {}",
                    next.id
                );
            }
        }
    }
    assert!(out > 200, "{out} streams leaving a square");
}

#[test]
fn another_campaigns_outdoor_vault_is_never_a_ruin() {
    let ruin = "name = \"Test ruin\"\nkind = \"outdoor\"\nmap = '''\n,,,\n,,,\n,,,\n'''\n\
                [legend]\n\",\" = \"rubble\"\n";
    let content = scene("")
        .file("campaigns/showcase/vaults/test_ruin.toml", ruin)
        .content();
    let ruins = |campaign| -> Vec<_> {
        ruins_of(content.view(campaign), Landscape::Plains)
            .into_iter()
            .map(|v| v.id())
            .collect()
    };
    assert!(ruins("showcase").contains(&"test_ruin"));
    assert!(!ruins("ascmearc").contains(&"test_ruin"));
}
