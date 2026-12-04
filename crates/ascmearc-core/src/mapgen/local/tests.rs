use super::*;
use crate::content::{Turn, Vault, local_area_id};
use crate::grid::Grid;
use crate::rng::parse_seed;
use crate::test_support::CONTENT;
use proptest::prelude::*;
use std::collections::{BTreeSet, VecDeque};
use std::fmt::Write as _;

fn area(seed: u64, x: i32, y: i32) -> LevelTemplate {
    generate(
        &CONTENT,
        ("showcase", seed),
        &local_area_id(Pos::new(x, y)),
        (&Default::default(), &mut Default::default()),
    )
    .expect("generates")
}

/// Overworld cells with every landscape and every neighbor that shapes an area (see the map in
/// `assets/campaigns/showcase/levels/overworld.toml`).
const CELLS: [(&str, i32, i32); 12] = [
    ("plains", 42, 19),
    ("grassland", 40, 10),
    ("forest", 25, 20),
    ("forest by the plains", 30, 19),
    ("dense forest", 10, 20),
    ("hills", 20, 40),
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
        ("dead_tree", 'Y'),
        ("boulder", 'o'),
        ("crag", 'A'),
        ("standing_stone", 'O'),
        ("reeds", '|'),
        ("water", '~'),
        ("dirt_road", '='),
        ("bridge", 'H'),
        ("wall", '#'),
        ("flagstones", '-'),
        ("rubble", '\''),
        ("altar", '_'),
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

/// Header (name, exit, flow speeds) plus the map, for snapshots: the terrain, the start, and the
/// water's flow, never the creatures or lights put on it (#1526: those churn with the rosters;
/// creatures are checked instead, on walkable ground, one to a cell).
fn describe(level: &LevelTemplate) -> String {
    let mut stood = BTreeSet::new();
    for c in &level.creatures {
        let def = CONTENT.terrain(level.terrain[c.pos]);
        assert!(def.walkable, "a creature on {} at {}", def.id, c.pos);
        assert!(stood.insert(c.pos), "two creatures at {}", c.pos);
    }
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let mut out = format!("{} ({}) {w}x{h}\n", level.name, level.id);
    if let Some(exit) = &level.exit {
        let _ = writeln!(out, "edges -> {} at {}", exit.to, exit.pos);
    }
    let speeds: BTreeSet<u16> = level.flow.values().map(|f| f.speed).collect();
    let _ = writeln!(out, "flow speeds {speeds:?}");
    out + &debug_map(level)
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

#[test]
fn riverbank_snapshot() {
    insta::assert_snapshot!("riverbank_seed_1", describe(&area(1, 57, 12)));
}

#[test]
fn road_snapshot() {
    insta::assert_snapshot!("road_seed_2", describe(&area(2, 40, 23)));
}

#[test]
fn each_land_has_its_own_wild_beast() {
    // (cell, the creatures it may hold, the beast it must hold in some seed).
    let lands = [
        ((25, 20), ["deer", "boar"].as_slice(), "boar"),
        ((10, 20), ["deer", "lynx"].as_slice(), "lynx"),
        ((20, 40), ["badger"].as_slice(), "badger"),
        ((60, 44), [].as_slice(), ""),
    ];
    for ((x, y), allowed, beast) in lands {
        let mut seen = false;
        for seed in 0..24 {
            let level = area(seed, x, y);
            let start = level.player_start.expect("start");
            for c in &level.creatures {
                let id = CONTENT.creature(c.creature).id.as_str();
                if id == "sprite" {
                    continue; // a fairy ring's (ruins), in any land
                }
                assert!(allowed.contains(&id), "{id} in ({x}, {y}) seed {seed}");
                let (dx, dy) = (c.pos.x - start.x, 2 * (c.pos.y - start.y));
                assert!(dx * dx + dy * dy >= 20 * 20, "{id} too near the middle");
                seen |= id == beast;
            }
        }
        assert!(beast.is_empty() || seen, "no {beast} in ({x}, {y})");
    }
}

/// Cells the player can walk to from `from` (8-way moves).
fn player_reach(level: &LevelTemplate, from: Pos) -> Grid<bool> {
    let terrain = &level.terrain;
    let walkable = |p: Pos| terrain.get(p).is_some_and(|t| CONTENT.terrain(*t).walkable);
    let mut seen = Grid::new(terrain.width(), terrain.height(), false);
    seen[from] = true;
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        for dir in Dir::ALL {
            let q = p.step(dir);
            if walkable(q) && !seen[q] {
                seen[q] = true;
                queue.push_back(q);
            }
        }
    }
    seen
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
    let exit = level.exit.as_ref().expect("an edge exit");
    prop_assert_eq!((exit.to.as_str(), exit.pos), ("overworld", cell));

    // The start is dry ground in the middle third, and the player reaches every walkable cell
    // from it.
    let start = level.player_start.expect("a start");
    let def = content.terrain(terrain[start]);
    prop_assert!(def.walkable && def.move_cost <= 100, "start on {}", def.id);
    prop_assert!((w / 3..2 * w / 3).contains(&start.x) && (h / 3..2 * h / 3).contains(&start.y));
    let reach = player_reach(level, start);
    for (p, t) in terrain.iter() {
        prop_assert!(
            !content.terrain(*t).walkable || reach[p],
            "{} unreachable in {}",
            p,
            level.id
        );
    }

    // Every way in: an arrival on that side (or corner), reachable, on the edge.
    for side in Dir::ALL {
        let p = arrival(terrain, content, side).expect("an arrival");
        prop_assert!(reach[p], "arrival {} from {}", p, side);
        let (dx, dy) = side.delta();
        let on = (dx == -1 && p.x == 0)
            || (dx == 1 && p.x == w - 1)
            || (dy == -1 && p.y == 0)
            || (dy == 1 && p.y == h - 1);
        prop_assert!(on, "arrival {} not on side {}", p, side);
    }

    // Running water, and only running water, flows; one speed per area (a river or a brook).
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
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn every_kind_of_area_is_valid_and_deterministic(seed: u64) {
        for (what, x, y) in CELLS {
            let a = area(seed, x, y);
            check(&a, Pos::new(x, y)).map_err(|e| TestCaseError::fail(format!("{what}: {e}")))?;
            prop_assert_eq!(&a, &area(seed, x, y), "{}: same seed, same area", what);
        }
    }

    /// The landscapes look like themselves: woods where the overworld has forest, water by
    /// rivers, lakes, and in swamps, a road on roads.
    #[test]
    fn landscapes_look_like_themselves(seed: u64) {
        let trees = ["tree", "pine"];
        let plains = area(seed, 42, 19);
        let forest = area(seed, 25, 20);
        let dense = area(seed, 10, 20);
        prop_assert!(share(&plains, &trees) < 80);
        // Each square is a different place of the world fields, so a forest square may be more
        // open than a dense forest's; on average it is not (`dense_forests_are_denser`).
        prop_assert!((200..650).contains(&share(&forest, &trees)), "{}", share(&forest, &trees));
        prop_assert!(share(&dense, &trees) > 300, "{}", share(&dense, &trees));
        prop_assert!(share(&area(seed, 20, 40), &["crag"]) > 20);
        prop_assert!(share(&area(seed, 60, 44), &["water"]) > 100);
        prop_assert!(share(&area(seed, 40, 23), &["dirt_road"]) > 30);
        let road = area(seed, 10, 25);
        prop_assert!(share(&road, &trees) > 150, "a road through the woods");
        // The river runs along the east side, south as on the overworld.
        let bank = area(seed, 57, 12);
        let east = bank.terrain.width() - 1;
        for y in 0..bank.terrain.height() {
            let flow = bank.flow.get(&Pos::new(east, y));
            prop_assert_eq!(flow.map(|f| f.dir), Some(Dir::S), "{}", y);
        }
        let lake = area(seed, 65, 28);
        prop_assert_eq!(lake.terrain[Pos::new(east, 20)], id("water"));
    }
}

#[test]
fn dense_forests_are_denser() {
    let trees = ["tree", "pine"];
    let (mut forest, mut dense) = (0, 0);
    for seed in 0..16 {
        forest += share(&area(seed, 25, 20), &trees);
        dense += share(&area(seed, 10, 20), &trees);
    }
    assert!(dense > forest * 5 / 4, "dense {dense}, forest {forest}");
}

#[test]
fn roads_lead_to_the_neighboring_roads() {
    for seed in 0..8 {
        // West to east beside the Hall: the road meets both sides, not the top or bottom.
        let a = area(seed, 40, 23);
        let road = id("dirt_road");
        let on = |p: Pos| a.terrain[p] == road || a.terrain[p] == id("bridge");
        let (w, h) = SIZE;
        assert!((0..h).any(|y| on(Pos::new(0, y))), "seed {seed}: west");
        assert!((0..h).any(|y| on(Pos::new(w - 1, y))), "seed {seed}: east");
        assert!(!(0..w).any(|x| on(Pos::new(x, 0)) || on(Pos::new(x, h - 1))));
    }
}

#[test]
fn neighboring_areas_blend_their_woods() {
    // A forest cell with plains to the east is more open on that side than on the other.
    let trees = |level: &LevelTemplate, xs: std::ops::Range<i32>| {
        let ids = [id("tree"), id("pine")];
        xs.flat_map(|x| (0..SIZE.1).map(move |y| Pos::new(x, y)))
            .filter(|p| ids.contains(&level.terrain[*p]))
            .count()
    };
    let (mut west, mut east) = (0, 0);
    for seed in 0..32 {
        let a = area(seed, 30, 19);
        west += trees(&a, 0..14);
        east += trees(&a, 66..80);
    }
    assert!(west > east * 3 / 2, "west {west}, east {east}");
}

/// Positions where `vault`'s terrain (all but its open ground) appears verbatim in `level`.
fn stamped_at(level: &LevelTemplate, vault: &Vault) -> Vec<Pos> {
    let void = id("void");
    let v = &vault.template.terrain;
    let fits = |at: Pos| {
        v.iter().all(|(p, t)| {
            *t == void || level.terrain.get(Pos::new(at.x + p.x, at.y + p.y)) == Some(t)
        })
    };
    (0..level.terrain.height())
        .flat_map(|y| (0..level.terrain.width()).map(move |x| Pos::new(x, y)))
        .filter(|at| fits(*at))
        .collect()
}

#[test]
fn ruins_are_outdoor_vaults_stamped_some_way_round() {
    let outdoor: Vec<&Vault> = CONTENT.vaults().iter().filter(|v| v.is_outdoor()).collect();
    assert!(outdoor.len() >= 2);
    let mut seen = vec![BTreeSet::new(); outdoor.len()];
    for seed in 0..40 {
        for (_, x, y) in CELLS {
            let level = area(seed, x, y);
            for (i, vault) in outdoor.iter().enumerate() {
                for (way, turn) in Turn::ALL.into_iter().enumerate() {
                    let turned = vault.turned(turn);
                    for at in stamped_at(&level, &turned) {
                        seen[i].insert(way);
                        for (p, light) in &turned.template.lights {
                            let shifted = Pos::new(at.x + p.x, at.y + p.y);
                            assert_eq!(level.lights.get(&shifted), Some(light));
                        }
                        for (p, pile) in &turned.template.objects {
                            let shifted = Pos::new(at.x + p.x, at.y + p.y);
                            assert_eq!(level.objects.get(&shifted), Some(pile));
                        }
                    }
                }
            }
        }
    }
    for (vault, ways) in outdoor.iter().zip(&seen) {
        assert!(!ways.is_empty(), "vault `{}` never placed", vault.id());
    }
    assert!(
        seen.iter().any(|ways| ways.len() > 1),
        "ruins lie more than one way: {seen:?}"
    );
}

#[test]
fn arrivals_prefer_dry_ground_near_the_middle_of_the_side() {
    let level = area(1, 57, 12);
    let (w, h) = SIZE;
    // The east side is all river: wading in there is the only way, as near the middle as can be.
    let east = arrival(&level.terrain, &CONTENT, Dir::E).expect("east");
    assert_eq!(east, Pos::new(w - 1, h / 2));
    let west = arrival(&level.terrain, &CONTENT, Dir::W).expect("west");
    assert_eq!(west.x, 0);
    assert!(CONTENT.terrain(level.terrain[west]).move_cost <= 100);
    assert!((west.y - h / 2).abs() < 6);
    let corner = arrival(&level.terrain, &CONTENT, Dir::NW).expect("north-west");
    assert!(corner.x + corner.y < 8, "{corner}");
}

#[test]
fn only_explorable_cells_have_areas() {
    let err = |id: &str| {
        generate(
            &CONTENT,
            ("showcase", 1),
            id,
            (&Default::default(), &mut Default::default()),
        )
        .unwrap_err()
    };
    // Mountains, the river, and the Hall.
    for cell in ["local:0,0", "local:59,12", "local:46,23", "local:9,99"] {
        assert_eq!(err(cell), GenError::NotAGeneratedLevel(cell.into()));
    }
}

/// Prints areas while tuning the generators: `ASCMEARC_AREAS="25,20 30,9" cargo test -p
/// ascmearc-core --lib print_areas -- --ignored --nocapture` (seed from `ASCMEARC_SEED`, a number
/// or a word; default 1).
#[test]
#[ignore = "a tuning aid, not a check"]
fn print_areas() {
    let seed = std::env::var("ASCMEARC_SEED")
        .ok()
        .and_then(|s| parse_seed(&s).ok())
        .unwrap_or(1);
    let list = std::env::var("ASCMEARC_AREAS").unwrap_or_else(|_| "25,20".into());
    for cell in list.split_whitespace() {
        let (x, y) = cell.split_once(',').expect("x,y");
        let level = area(seed, x.parse().expect("x"), y.parse().expect("y"));
        println!("{}", describe(&level));
    }
}

/// A lake has deep water inside and a wadeable shore (#1020): deep cells never lie on the map's
/// edge, and only lakes have them.
#[test]
fn lakes_have_deep_water_and_a_wadeable_shore() {
    let deep = id("deep_water");
    let shallow = [
        deep,
        id("water"),
        id("reeds"),
        id("bridge"),
        id("dirt_road"),
    ];
    let (w, h) = SIZE;
    for seed in 0..8 {
        let a = area(seed, 65, 28);
        let cells: Vec<Pos> = (a.terrain.iter())
            .filter(|(_, t)| **t == deep)
            .map(|(p, _)| p)
            .collect();
        assert!(cells.len() > 100, "seed {seed}: {}", cells.len());
        for p in &cells {
            assert!(
                p.x > 0 && p.y > 0 && p.x < w - 1 && p.y < h - 1,
                "seed {seed}: {p:?}"
            );
            // Shallow water, or a road's bridge, lies between it and the land.
            let ringed = Dir::ALL
                .iter()
                .all(|d| shallow.contains(&a.terrain[p.step(*d)]));
            let around: Vec<&str> = (Dir::ALL.iter())
                .map(|d| CONTENT.terrain(a.terrain[p.step(*d)]).id.as_str())
                .collect();
            assert!(ringed, "seed {seed}: {p:?} {around:?}");
        }
        // Ponds, rivers, and brooks stay wadeable.
        for (x, y) in [(42, 19), (57, 12), (60, 44)] {
            let other = area(seed, x, y);
            assert!(
                !other.terrain.cells().contains(&deep),
                "seed {seed}: {x},{y}"
            );
        }
    }
}

/// The class of a terrain for the edge test (docs/design/level-generators.md §9): 0 open ground,
/// 1 wood (trees, bushes), 2 rock (crags, boulders, stones), 3 water.
fn class(t: TerrainId) -> u8 {
    match CONTENT.terrain(t).id.as_str() {
        "tree" | "pine" | "dead_tree" | "bush" => 1,
        "crag" | "boulder" | "standing_stone" => 2,
        "water" | "deep_water" | "running_water" => 3,
        _ => 0,
    }
}

/// How many of the cells of `a` and `b` (two lines of cells side by side) differ in class.
fn differ(level_a: &LevelTemplate, a: &[Pos], level_b: &LevelTemplate, b: &[Pos]) -> usize {
    (a.iter().zip(b))
        .filter(|(p, q)| class(level_a.terrain[**p]) != class(level_b.terrain[**q]))
        .count()
}

/// Column `x` (or row `y`, `across` false) of a local area.
fn line(across: bool, i: i32) -> Vec<Pos> {
    let (w, h) = SIZE;
    if across {
        (0..h).map(|y| Pos::new(i, y)).collect()
    } else {
        (0..w).map(|x| Pos::new(x, i)).collect()
    }
}

/// Two neighboring overworld cells, the second east or south of the first.
type Pair = ((i32, i32), (i32, i32));

/// For `pairs` of neighboring cells (the second east or south of the first) over `seeds`: the
/// permille of facing rim cells whose class differs, and of cells of neighboring lines inside
/// either square (the lines parallel to the edge, the three next to each rim).
fn edge_and_inside(pairs: &[Pair], seeds: std::ops::Range<u64>) -> (usize, usize) {
    let (w, h) = SIZE;
    let (mut edge, mut edge_cells, mut inside, mut inside_cells) = (0, 0, 0, 0);
    for seed in seeds {
        for &((ax, ay), (bx, by)) in pairs {
            let (a, b) = (area(seed, ax, ay), area(seed, bx, by));
            let across = bx != ax;
            let last = if across { w - 1 } else { h - 1 };
            let rim = line(across, last);
            edge += differ(&a, &rim, &b, &line(across, 0));
            edge_cells += rim.len();
            // The lines next to the rims, inside: the same lands at the same levels, the glade
            // and the deep inside far away.
            let near = |i: i32| i < 4 || i >= last - 4;
            for level in [&a, &b] {
                for i in (1..last - 1).filter(|i| near(*i)) {
                    let (l, m) = (line(across, i), line(across, i + 1));
                    inside += differ(level, &l, level, &m);
                    inside_cells += l.len();
                }
            }
        }
    }
    (edge * 1000 / edge_cells, inside * 1000 / inside_cells)
}

#[test]
fn facing_rims_of_one_land_differ_no_more_than_rows_inside() {
    // Forest, dense forest, hills, swamp, grassland, plains: east and south neighbors.
    let pairs = [
        ((25, 20), (26, 20)),
        ((25, 20), (25, 21)),
        ((10, 20), (11, 20)),
        ((20, 40), (21, 40)),
        ((60, 44), (60, 45)),
        ((40, 10), (41, 10)),
        ((42, 19), (43, 19)),
    ];
    let (edge, inside) = edge_and_inside(&pairs, 0..6);
    // Measured at parity (152‰ against 155‰ here; 169‰ against 168‰ over seeds 6 to 30), so
    // a little room keeps a tuning change from flipping it; rims made apart differ by about
    // 400‰.
    assert!(
        edge <= inside * ONE_LAND / 100,
        "facing rims {edge}‰, rows inside {inside}‰"
    );
}

#[test]
fn facing_rims_of_two_lands_carry_on() {
    // Forest by grassland, dense forest by forest, hills by grassland: the levels meet halfway,
    // so the classes carry on, a little less closely than inside one land.
    let pairs = [
        ((31, 20), (32, 20)),
        ((20, 20), (21, 20)),
        ((33, 44), (34, 44)),
    ];
    let (edge, inside) = edge_and_inside(&pairs, 0..6);
    assert!(
        edge <= inside * BORDER / 100,
        "facing rims {edge}‰, rows inside {inside}‰"
    );
}

/// How much more the facing rims of one land may differ than the lines next to them inside, in
/// percent.
const ONE_LAND: usize = 110;

/// How much more the facing rims of two lands may differ than the lines next to them inside, in
/// percent: measured at 101 (147‰ against 145‰; one land, 152‰ against 155‰), so a border
/// carries the classes on nearly as well as one land does.
const BORDER: usize = 115;

#[test]
fn a_retry_never_changes_the_rim() {
    let (w, h) = SIZE;
    let mut compared = 0;
    for seed in 0..4 {
        for (what, x, y) in CELLS {
            let id = local_area_id(Pos::new(x, y));
            let area = CONTENT.local_area("showcase", &id).expect("an area");
            let kit = Kit::resolve(&CONTENT).expect("kit");
            let setting = Setting::read(&CONTENT, &area, seed);
            let def = CONTENT.lands().get(setting.landscape).expect("a land");
            let attempt = |k| {
                let mut rng = crate::rng::Rng::map(seed, &id, k);
                let streams = (&mut courses(seed, &id), &mut rng);
                build(&CONTENT, kit, (&setting, def, None), streams).map(|(l, _)| l.terrain)
            };
            let Some(first) = attempt(0) else { continue };
            for k in 1..3 {
                let Some(other) = attempt(k) else { continue };
                for p in first.iter().map(|(p, _)| p) {
                    if p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1 {
                        assert_eq!(first[p], other[p], "{what}, seed {seed}, attempt {k}: {p}");
                    }
                }
                assert_ne!(first, other, "{what}: another attempt, another inside");
                compared += 1;
            }
        }
    }
    assert!(compared > 50, "{compared}");
}
