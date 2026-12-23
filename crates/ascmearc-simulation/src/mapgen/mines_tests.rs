//! The mines generator on Fyrdelf, the one branch that uses it: its parameters by
//! depth, a middle and a deep floor (the shallow one is `dungeons_tests.rs`'s first-level
//! snapshot), and on every floor of a few seeds: everything reached, the stairs clear of lava, the
//! hoard's lava its own (the lava rising with depth is the parameters' ramp); the site (`site.rs`) the same for every floor and
//! attempt, the named vaults in its plot, the stopes joined to the shaft, the `>` in a stope, every
//! vein on a lode, and the load refusing a named vault no plot holds.

use super::floors_tests::swept;
use super::site::{MineFloor, mine_floor};
use super::tests::describe;
use super::*;
use crate::test_support::{CONTENT, rig_level, scene, stamps};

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

fn site(content: &Content, seed: u64, depth: u32) -> MineFloor {
    let def = content.dungeon("fyrdelf").expect("Fyrdelf");
    let plan = def.plan(depth).expect("a floor");
    mine_floor(content, seed, def, (depth, (plan.width, plan.height))).expect("a site")
}

/// Every floor's `<` stands at its site's shaft, the same cell on every floor of a size and in the
/// same place relative to the whole on the others; the lodes lean only a cell or so a floor.
#[test]
fn the_shaft_and_the_lodes_are_the_branch_s() {
    for seed in 0..4 {
        let sites: Vec<MineFloor> = (1..=12).map(|d| site(&CONTENT, seed, d)).collect();
        for f in swept("fyrdelf").filter(|f| f.seed == seed) {
            let shaft = sites[f.depth as usize - 1].shaft;
            assert_eq!(f.level.player_start, Some(shaft), "{}", f.level.id);
        }
        // Floors 1 to 4 are 100x36 and 5 to 12 120x60.
        let shafts: Vec<Pos> = sites.iter().map(|s| s.shaft).collect();
        assert!(shafts[..4].iter().all(|p| *p == shafts[0]), "{shafts:?}");
        assert!(shafts[4..].iter().all(|p| *p == shafts[4]), "{shafts:?}");
        let (a, b) = (shafts[0], shafts[4]);
        assert!((a.x * 10 - b.x * 1000 / 120).abs() <= 25, "{a} {b}");
        assert!((a.y * 1000 / 36 - b.y * 1000 / 60).abs() <= 60, "{a} {b}");
        for pair in sites[4..].windows(2) {
            assert_eq!(pair[0].lodes.len(), pair[1].lodes.len());
            for (u, l) in pair[0].lodes.iter().zip(&pair[1].lodes) {
                let (u, l) = (u.line[0], l.line[0]);
                assert!(u.chebyshev(l) <= 1, "seed {seed}: {u} {l}");
            }
        }
    }
}

#[test]
fn another_seed_has_another_site() {
    let lines = |seed| -> Vec<Vec<Pos>> {
        let site = site(&CONTENT, seed, 7);
        site.lodes.into_iter().map(|l| l.line).collect()
    };
    assert_ne!(lines(1), lines(2));
}

/// The cabin, Alberich's delving, and the hoard, its lava as its file draws it, stand in their
/// floor's plot, and no lode crosses it.
#[test]
fn every_floor_s_named_vault_lies_in_the_plot() {
    let in_box = |(min, max): (Pos, Pos), p: Pos| {
        (min.x..=max.x).contains(&p.x) && (min.y..=max.y).contains(&p.y)
    };
    let mut named = 0;
    for f in swept("fyrdelf") {
        let site = site(&CONTENT, f.seed, f.depth);
        for name in &f.plan.vaults {
            let plot = site.plot.expect("a plot");
            let v = CONTENT.vault(name).expect("the vault");
            let (at, _) = stamps(&f.level, v)[0];
            let end = Pos::new(at.x + v.width() - 1, at.y + v.height() - 1);
            let held = in_box(plot, at) && in_box(plot, end);
            assert!(held, "{} seed {}: {name} at {at}", f.level.id, f.seed);
            let crosses = |l: &super::site::FloorLode| l.band.iter().any(|(p, _)| in_box(plot, *p));
            assert!(!site.lodes.iter().any(crosses), "{}", f.level.id);
            named += 1;
        }
    }
    assert!(named > 0);
}

/// Every floor has stopes, and its `>` stands in the workings of a lode: its band and the two
/// rings of rock broken away beside it. (That all is reached: `floors_tests.rs`.)
#[test]
fn the_way_down_is_in_a_stope() {
    for f in swept("fyrdelf").filter(|f| f.depth < f.def.depth) {
        let site = site(&CONTENT, f.seed, f.depth);
        let open = |p: &Pos| CONTENT.terrain(f.level.terrain[*p]).walkable;
        let worked = (site.lodes.iter()).any(|l| l.band.iter().any(|(p, _)| open(p)));
        assert!(worked, "{} seed {}", f.level.id, f.seed);
        let down = (f.level.stairs.iter())
            .find(|s| s.dir == StairsDir::Down)
            .expect("a way down");
        let by_a_lode = (site.lodes.iter())
            .any(|l| (l.line.iter()).any(|c| c.chebyshev(down.pos) <= l.half + 2));
        assert!(by_a_lode, "{} seed {}: {}", f.level.id, f.seed, down.pos);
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
        let site = site(&content, seed, depth);
        let lode: BTreeSet<Pos> = (site.lodes.iter())
            .flat_map(|l| l.band.iter().map(|(p, _)| *p))
            .collect();
        let off = veins(&floor).into_iter().find(|p| !lode.contains(p));
        assert_eq!(off, None, "{id}");
    }
}

const FYRDELF: &str = "campaigns/ascmearc/data/dungeons/fyrdelf.toml";

#[test]
fn a_named_vault_too_big_for_the_plot_is_refused() {
    let mines = "generator = { kind = \"mines\", ";
    let plot = "generator = { kind = \"mines\", plot = 20, ";
    let refusal = scene("").edit(FYRDELF, mines, plot).refusal();
    for part in ["fyrdelf", "foremans_cabin", "too big for the plot"] {
        assert!(refusal.contains(part), "{refusal}");
    }
}

/// Named vaults that each fit the plot but not side by side are refused at load too: the cabin
/// (11x5), the delving, and the hoard on Fyrdelf's first floor with a plot of 35 %.
#[test]
fn named_vaults_too_big_together_for_the_plot_are_refused() {
    let naming = |vaults: &str| {
        scene("")
            .edit(
                FYRDELF,
                "generator = { kind = \"mines\", ",
                "generator = { kind = \"mines\", plot = 35, ",
            )
            .edit(FYRDELF, "vaults = [\"foremans_cabin\"]", vaults)
    };
    let all = "vaults = [\"foremans_cabin\", \"alberichs_delving\", \"drakes_hoard\"]";
    assert!(naming(all).refusal().contains("too big together"));
    naming("vaults = [\"drakes_hoard\"]").content();
}
