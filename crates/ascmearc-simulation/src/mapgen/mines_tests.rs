//! The mines generator on Fyrdelf, the one branch that uses it: its parameters by
//! depth, a middle and a deep floor (the shallow one is `dungeons_tests.rs`'s first-level
//! snapshot), and on every floor of a few seeds: everything reached, the stairs clear of lava, the
//! hoard's lava its own (the lava rising with depth is the parameters' ramp); each stair on one cell
//! of its two floors, the lodes (`site.rs`) the same on every floor, stopes, and every vein on a
//! lode.

use super::floors_tests::{Made, swept};
use super::site::{FloorLode, mine_lodes};
use super::tests::describe;
use super::*;
use crate::test_support::{CONTENT, rig_level, scene};

fn level(seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("fyrdelf:{depth}");
    generate(&CONTENT, ("ascmearc", seed), &id, Some("ascmearc")).expect("generates")
}

#[test]
fn middle_floor_snapshot() {
    insta::assert_snapshot!("mines_fyrdelf_seed_1_depth_6", describe(&level(1, 6)));
}

#[test]
fn bottom_floor_snapshot() {
    insta::assert_snapshot!("mines_fyrdelf_seed_1_depth_12", describe(&level(1, 12)));
}

#[test]
fn every_floor_s_stairs_are_clear_of_lava() {
    let lava = CONTENT.terrain_id("lava");
    let mut found = 0;
    for floor in swept("fyrdelf").map(|f| &f.level) {
        for (p, _) in floor.terrain.iter().filter(|(_, t)| Some(**t) == lava) {
            found += 1;
            let near = floor.stairs.iter().any(|s| s.pos.chebyshev(p) <= 2);
            assert!(!near, "{}: lava at {p}", floor.id);
        }
    }
    assert!(found > 0);
}

/// The duergar traders keep their stores in the worked chambers of the top floors.
#[test]
fn stores_stand_in_worked_chambers() {
    let (_, floor) = rig_level(
        &CONTENT,
        ("ascmearc", "fyrdelf:1"),
        Some("ascmearc"),
        |_, l| !l.shops.is_empty(),
    );
    for shop in &floor.shops {
        // A chamber: a box of plain floor, walled all round but for its one way in.
        let ways_in = (shop.min.x - 1..=shop.max.x + 1)
            .flat_map(|x| (shop.min.y - 1..=shop.max.y + 1).map(move |y| Pos::new(x, y)))
            .filter(|p| {
                let rim =
                    p.x < shop.min.x || p.x > shop.max.x || p.y < shop.min.y || p.y > shop.max.y;
                let def = CONTENT.terrain(floor.terrain[*p]);
                rim && (def.walkable || def.is_closed_door())
            })
            .count();
        assert_eq!(ways_in, 1);
    }
}

fn lodes(seed: u64, depth: u32) -> Vec<FloorLode> {
    let def = CONTENT.dungeon("fyrdelf").expect("Fyrdelf");
    let plan = def.plan(depth).expect("a floor");
    mine_lodes(seed, def, (depth, (plan.width, plan.height))).expect("a site")
}

/// Whichever of two floors is made first, the stair between them stands on one cell of both.
#[test]
fn two_floors_share_the_stair_between_them() {
    let floors: Vec<_> = swept("fyrdelf").collect();
    let mut shared = 0;
    for above in &floors {
        let next = |f: &&&Made| (f.seed, f.depth) == (above.seed, above.depth + 1);
        if let Some(below) = floors.iter().find(next) {
            let (id, seed) = (&above.level.id, above.seed);
            let (down, up) = (above.stair(StairsDir::Down), below.stair(StairsDir::Up));
            let on_grid = |f: &Made, p: Option<Pos>| {
                let p = p.expect("its stair");
                let def = CONTENT.dungeon("fyrdelf").expect("the mine");
                let lies = def.plan(f.depth).expect("a floor").lies();
                Pos::new(lies.x + p.x, lies.y + p.y)
            };
            let (down, up) = (on_grid(above, down), on_grid(below, up));
            assert_eq!(down, up, "{id} seed {seed}");
            shared += 1;
        }
    }
    assert!(shared > 0);
}

/// The lodes are the branch's: they lean only a cell or so a floor.
#[test]
fn the_lodes_are_the_branch_s() {
    for seed in 0..4 {
        // Floors 5 to 12 are of one size.
        let floors: Vec<_> = (5..=12).map(|d| lodes(seed, d)).collect();
        for pair in floors.windows(2) {
            assert_eq!(pair[0].len(), pair[1].len());
            for (u, l) in pair[0].iter().zip(&pair[1]) {
                let (u, l) = (u.line[0], l.line[0]);
                assert!(u.chebyshev(l) <= 1, "seed {seed}: {u} {l}");
            }
        }
    }
}

#[test]
fn another_seed_has_another_site() {
    let lines = |seed| -> Vec<Vec<Pos>> { lodes(seed, 7).into_iter().map(|l| l.line).collect() };
    assert_ne!(lines(1), lines(2));
}

/// Every floor has stopes: open ground along a lode.
#[test]
fn every_floor_has_a_stope() {
    for f in swept("fyrdelf") {
        let open = |p: &Pos| CONTENT.terrain(f.level.terrain[*p]).walkable;
        let worked = (lodes(f.seed, f.depth).iter()).any(|l| l.band.iter().any(|(p, _)| open(p)));
        assert!(worked, "{} seed {}", f.level.id, f.seed);
    }
}

/// With veins on every floor, every vein cell of a mines floor lies on one of its lodes (without
/// hidden caves, whose veins lie in their own walls and lead to them: `vein.rs`).
#[test]
fn every_vein_lies_on_a_lode() {
    let content = scene("")
        .edit(
            "mining",
            "[veins]\nchance = 20\n",
            "[veins]\nchance = 100\n",
        )
        .edit(
            FYRDELF,
            "hidden_caves = { chance = 35,",
            "hidden_caves = { chance = 0,",
        )
        .content();
    let rules = content.mining();
    let veins = |l: &LevelTemplate| -> Vec<Pos> {
        (l.terrain.iter())
            .filter(|(_, t)| rules.vein_of(**t).is_some())
            .map(|(p, _)| p)
            .collect()
    };
    for depth in [1, 4, 6, 9, 12] {
        let id = format!("fyrdelf:{depth}");
        let (seed, floor) = rig_level(&content, ("ascmearc", &id), None, |_, l| {
            !veins(l).is_empty()
        });
        let lode: BTreeSet<Pos> = (lodes(seed, depth).iter())
            .flat_map(|l| l.band.iter().map(|(p, _)| *p))
            .collect();
        let off = veins(&floor).into_iter().find(|p| !lode.contains(p));
        assert_eq!(off, None, "{id}");
    }
}

const FYRDELF: &str = "campaigns/ascmearc/data/dungeons/fyrdelf.toml";
