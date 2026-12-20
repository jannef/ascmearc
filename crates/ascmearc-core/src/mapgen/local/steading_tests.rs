//! The steading (`steading.rs`, #2640): the Ascmearc's four lone
//! farms, each a location leading into its own square.

use super::tests::{describe, port_cell_ok};
use super::*;
use crate::content::{ContentFiles, local_area_id};
use crate::grid::Grid;
use crate::test_support::CONTENT;

/// The Ascmearc's steadings: Hwætestede, Æppelstede, Berewīc, Ēastede.
const STEADINGS: [(i32, i32); 4] = [(12, 19), (30, 36), (52, 29), (46, 44)];

/// The terrain id of `name`.
fn id(name: &str) -> TerrainId {
    CONTENT.terrain_id(name).expect(name)
}

/// How far apart farmland's block lines lie.
fn farm_block() -> (i32, i32) {
    match CONTENT.lands().get(Landscape::Farmland).map(|d| d.kind) {
        Some(crate::content::LandKind::Fields(f)) => f.block,
        _ => panic!("farmland grows as fields"),
    }
}

/// The square of the Ascmearc's cell `cell` for `seed`.
fn square(seed: u64, cell: (i32, i32)) -> LevelTemplate {
    let id = local_area_id(Pos::new(cell.0, cell.1));
    crate::mapgen::generate(&CONTENT, ("ascmearc", seed), &id, None).expect("generates")
}

#[test]
fn steading_snapshot() {
    insta::assert_snapshot!("steading_seed_1", describe(&square(1, STEADINGS[1])));
}

/// Each steading is a location whose stairs lead into its own square, which the local pipeline
/// makes: the area sweep (`ascmearc-cli sweep`, every cell with a local area) takes it in.
#[test]
fn a_steading_leads_into_its_own_square() {
    let overworld = CONTENT.overworld_of("ascmearc").expect("the overworld");
    for (x, y) in STEADINGS {
        let at = Pos::new(x, y);
        let stairs = (overworld.stairs.iter().find(|s| s.pos == at)).expect("a location");
        assert_eq!(stairs.to.as_deref(), Some(local_area_id(at).as_str()));
        assert!(CONTENT.local_area("ascmearc", &local_area_id(at)).is_some());
    }
}

/// A steading's location names no level of its own: it leads into its square.
#[test]
fn a_steading_with_a_to_is_refused() {
    let mut files = ContentFiles::builtin();
    let path = "campaigns/ascmearc/levels/ascmearc.toml";
    let text = include_str!("../../../../../assets/campaigns/ascmearc/levels/ascmearc.toml")
        .replacen(
            "name = \"Hwætestede\",",
            "name = \"Hwætestede\", to = \"ceaptun\",",
            1,
        );
    files.insert(path, &text);
    let err = Content::load(&files).expect_err("refused").message;
    assert!(err.contains("leads into its own square"), "{err}");
}

/// The cells of the house: the steading's vaults' walls (timber).
fn walls(level: &LevelTemplate) -> Vec<Pos> {
    (level.terrain.iter())
        .filter(|(_, t)| **t == id("timber_wall"))
        .map(|(p, _)| p)
        .collect()
}

/// The house stands off the rim, near water: a stream, a river, a lake, or the pond dug for it.
#[test]
fn the_house_stands_off_the_rim_near_water() {
    for seed in 1..=3 {
        for cell in STEADINGS {
            let level = square(seed, cell);
            let t = &level.terrain;
            let (w, h) = (t.width(), t.height());
            let walls = walls(&level);
            assert!(!walls.is_empty(), "seed {seed} {cell:?}: buildings");
            for p in &walls {
                let rim = p.x.min(p.y).min(w - 1 - p.x).min(h - 1 - p.y);
                assert!(
                    rim >= 5,
                    "seed {seed} {cell:?}: a wall at {p}, {rim} off the rim"
                );
            }
            let yard = level.player_start.expect("the yard");
            let water = ["water", "shallow_water", "running_water", "deep_water"].map(id);
            let near = (t.iter())
                .filter(|(_, t)| water.contains(&crate::mapgen::shallows::laid(**t)))
                .map(|(p, _)| p.chebyshev(yard))
                .min();
            assert!(
                near.is_some_and(|d| d <= 30),
                "seed {seed} {cell:?}: water {near:?} from the yard"
            );
        }
    }
}

/// The square's start is the yard, and the road (or a track) runs from it to a port.
#[test]
fn the_start_is_the_yard_on_a_track() {
    for cell in STEADINGS {
        let level = square(1, cell);
        let yard = level.player_start.expect("a start");
        assert_eq!(level.terrain[yard], id("dirt_road"), "{cell:?}");
        let t = &level.terrain;
        let (w, h) = (t.width(), t.height());
        let road = |p: Pos| {
            t.get(p)
                .is_some_and(|t| [id("dirt_road"), id("bridge")].contains(t))
        };
        let mut reached = Grid::new(w, h, false);
        let mut queue = vec![yard];
        reached[yard] = true;
        while let Some(c) = queue.pop() {
            for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                let q = c.step(d);
                if t.in_bounds(q) && !reached[q] && road(q) {
                    reached[q] = true;
                    queue.push(q);
                }
            }
        }
        // A road port's rim cells are road; a way's the ground, so the track ends beside them.
        let ports = ports(
            &CONTENT,
            ("ascmearc", 1),
            &local_area_id(Pos::new(cell.0, cell.1)),
        );
        let joined = ports.iter().any(|port| {
            port.cells((w, h)).into_iter().any(|p| {
                let inward = port.side.opposite();
                reached[p] || reached.get(p.step(inward)).copied().unwrap_or(false)
            })
        });
        assert!(joined, "{cell:?}: the yard's track reaches no port");
    }
}

/// Every fenced plot (garden, orchard, field) has its gate, and every plot's gate opens on the land
/// the yard reaches without going through a gate (a farmland field's gate, on the block grid's
/// lines, may open on a field whose gate does, as `farm_tests.rs` checks): from the yard, walking
/// and opening gates, every walkable cell is reached.
#[test]
fn every_field_is_gated_and_joined() {
    for seed in 1..=3 {
        for cell in STEADINGS {
            let level = square(seed, cell);
            let t = &level.terrain;
            let (w, h) = (t.width(), t.height());
            let gate = |p: Pos| t.get(p) == Some(&id("gate_closed"));
            let walkable = |p: Pos| t.get(p).is_some_and(|t| CONTENT.terrain(*t).walkable);
            // A gate, or the house's door: whoever comes opens it.
            let door = |p: Pos| {
                t.get(p)
                    .is_some_and(|t| CONTENT.terrain(*t).is_closed_door())
            };
            let flood = |through_doors: bool| {
                let start = level.player_start.expect("a start");
                let mut reached = Grid::new(w, h, false);
                let mut queue = vec![start];
                reached[start] = true;
                while let Some(c) = queue.pop() {
                    for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                        let q = c.step(d);
                        let way = walkable(q) || through_doors && door(q);
                        if t.in_bounds(q) && !reached[q] && way {
                            reached[q] = true;
                            queue.push(q);
                        }
                    }
                }
                reached
            };
            let outside = flood(false);
            let gates: Vec<Pos> = t.iter().filter(|(p, _)| gate(*p)).map(|(p, _)| p).collect();
            // The garden, the orchard, and two fields at least.
            assert!(
                gates.len() >= 4,
                "seed {seed} {cell:?}: {} gates",
                gates.len()
            );
            let blocks = super::farm::Blocks::new(seed, farm_block());
            let on_line = |g: Pos| blocks.at((cell.0 * w + g.x, cell.1 * h + g.y)).1;
            for &g in gates.iter().filter(|g| !on_line(**g)) {
                let opens = [Dir::N, Dir::E, Dir::S, Dir::W]
                    .iter()
                    .any(|d| outside.get(g.step(*d)).copied().unwrap_or(false));
                assert!(
                    opens,
                    "seed {seed} {cell:?}: the gate at {g} opens on nothing"
                );
            }
            let all = flood(true);
            for (p, _) in t.iter().filter(|(p, _)| walkable(*p)) {
                assert!(all[p], "seed {seed} {cell:?}: {p} is not reached");
            }
        }
    }
}

/// The edge test round a steading's square: on each of its four sides, its ports and its
/// neighbour's meet at the same offset, kind, and width, and both rims hold what the port says.
#[test]
fn ports_meet_round_a_steading() {
    for seed in 1..=3 {
        for (x, y) in STEADINGS {
            let cell = Pos::new(x, y);
            let level = square(seed, (x, y));
            for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
                let other = cell.step(side);
                let at = ("ascmearc", seed);
                let key = |ps: Vec<Port>, s: Dir| {
                    (ps.into_iter()).filter(|p| p.side == s).collect::<Vec<_>>()
                };
                let mine = key(ports(&CONTENT, at, &local_area_id(cell)), side);
                let theirs = key(ports(&CONTENT, at, &local_area_id(other)), side.opposite());
                let shape = |ps: &[Port]| {
                    ps.iter()
                        .map(|p| (p.kind, p.at, p.width))
                        .collect::<Vec<_>>()
                };
                assert_eq!(shape(&mine), shape(&theirs), "seed {seed} {cell} {side:?}");
                let neighbour = square(seed, (other.x, other.y));
                for (port, there) in mine.iter().zip(&theirs) {
                    for p in port.cells(SIZE) {
                        assert!(
                            port_cell_ok(&level, port, p),
                            "seed {seed} {cell}: {port:?}"
                        );
                    }
                    for q in there.cells(SIZE) {
                        assert!(
                            port_cell_ok(&neighbour, there, q),
                            "seed {seed} {other}: {there:?}"
                        );
                    }
                }
            }
        }
    }
}

/// A steading's intact farmhouse (`ruin = false`) is never stamped as ruins; the burnt one is.
#[test]
fn the_farmhouse_is_no_ruin() {
    for land in [Landscape::Plains, Landscape::Forest, Landscape::Farmland] {
        let ruins = ruins_of(CONTENT.view("showcase"), land);
        assert!(ruins.iter().all(|v| v.id() != "farmhouse"), "{land:?}");
    }
    let plains = ruins_of(CONTENT.view("showcase"), Landscape::Plains);
    assert!(plains.iter().any(|v| v.id() == "burnt_steading"));
}

/// `steading` is an outdoor vault's; `ruin = false` only a steading's part's.
#[test]
fn a_steadings_part_is_an_outdoor_vault() {
    let refused = |path: &str, text: &str, says: &str| {
        let mut files = ContentFiles::builtin();
        files.insert(path, text);
        let err = Content::load(&files).expect_err(says).message;
        assert!(err.contains(says), "{says}: {err}");
    };
    let map = "map = '''\n...\n.#.\n...\n'''\n";
    refused(
        "vaults/cellar.toml",
        "name = \"Cellar\"\nsteading = \"house\"\nmap = '''\n###\n#.#\n#+#\n'''\n",
        "`steading`: only an outdoor vault",
    );
    refused(
        "vaults/shed.toml",
        &format!("name = \"Shed\"\nkind = \"outdoor\"\nruin = false\n{map}"),
        "`ruin = false`: only a steading's part",
    );
    refused(
        "levels/croft.toml",
        "name = \"Croft\"\nsteading = \"house\"\nmap = '''\n###\n#.#\n###\n'''\n",
        "only a vault is part of a steading",
    );
}

/// The household the Ascmearc's legend gives the steading at `cell` (#3391).
fn folk_of(cell: (i32, i32)) -> &'static [crate::content::Folk] {
    let overworld = CONTENT.overworld_of("ascmearc").expect("the overworld");
    (overworld.folk.get(&Pos::new(cell.0, cell.1))).map_or(&[], |f| f.as_slice())
}

/// Each steading's folk stand at home when its square is made: one of each, on the ground of the
/// part of the farm they keep to (a building's floor, the yard's track, the garden's beds, the
/// orchard's grass), near the yard.
#[test]
fn each_steadings_folk_stand_at_home() {
    use crate::content::FarmPart;
    for seed in 1..=3 {
        for cell in STEADINGS {
            let folk = folk_of(cell);
            assert!(!folk.is_empty(), "{cell:?}: a household");
            let level = square(seed, cell);
            let yard = level.player_start.expect("the yard");
            let mut placed: Vec<&CreatureSpawn> = level.creatures.iter().collect();
            for f in folk {
                let i = (placed.iter())
                    .position(|c| c.creature == f.creature && c.npc == f.npc)
                    .unwrap_or_else(|| panic!("seed {seed} {cell:?}: {:?} is placed", f.npc));
                let c = placed.remove(i);
                let on = CONTENT.terrain(level.terrain[c.pos]).id.as_str();
                let grounds: &[&str] = match f.at {
                    FarmPart::House => &["plank_floor"],
                    FarmPart::Outbuilding => &["plank_floor", "dirt_road"],
                    FarmPart::Yard => &["dirt_road"],
                    FarmPart::Garden => &["crop", "plough"],
                    FarmPart::Orchard => &["grass"],
                };
                assert!(
                    grounds.contains(&on),
                    "seed {seed} {cell:?}: {:?} ({:?}) on {on} at {}",
                    f.npc,
                    f.at,
                    c.pos
                );
                assert!(c.route.is_empty(), "they stay at home");
                assert!(c.pos != yard && c.pos.chebyshev(yard) <= 20, "{}", c.pos);
            }
        }
    }
}

/// A steading's folk are placed alike every time its square is made.
#[test]
fn a_steadings_folk_are_placed_alike_every_time() {
    let folk = |level: LevelTemplate| -> Vec<(Option<String>, Pos)> {
        (level.creatures.into_iter())
            .filter(|c| c.route.is_empty())
            .map(|c| (c.npc, c.pos))
            .collect()
    };
    for cell in STEADINGS {
        assert_eq!(folk(square(5, cell)), folk(square(5, cell)), "{cell:?}");
    }
}

/// `folk` belongs on a steading's cell only, names known creatures, and npcs that speak.
#[test]
fn folk_off_a_steading_or_unknown_are_refused() {
    let refused = |from: &str, to: &str, says: &str| {
        let mut files = ContentFiles::builtin();
        let path = "campaigns/ascmearc/levels/ascmearc.toml";
        let text = include_str!("../../../../../assets/campaigns/ascmearc/levels/ascmearc.toml")
            .replacen(from, to, 1);
        files.insert(path, &text);
        let err = Content::load(&files).expect_err(says).message;
        assert!(err.contains(says), "{says}: {err}");
    };
    refused(
        "name = \"Cēaptūn\", to = \"ceaptun\" }",
        "name = \"Cēaptūn\", to = \"ceaptun\", folk = [{ creature = \"cottar\", at = \"yard\" }] }",
        "`folk` only on a steading's cell",
    );
    refused(
        "npc = \"eadwine\"",
        "npc = \"nobody_at_all\"",
        "npc `nobody_at_all` has no dialogue",
    );
    refused(
        "creature = \"hound\", at = \"yard\" },\n] }\n\"A\"",
        "creature = \"no_such_beast\", at = \"yard\" },\n] }\n\"A\"",
        "unknown creature `no_such_beast`",
    );
}
