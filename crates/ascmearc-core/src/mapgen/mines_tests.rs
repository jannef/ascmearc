//! The mines generator (#1836, #2689) on Fyrdelf, the one branch that uses it: its parameters by
//! depth, a middle and a deep floor (the shallow one is `fyrdelf_tests.rs`'s first-level
//! snapshot), and on every floor of a few seeds: everything reached, the stairs clear of lava, the
//! hoard's lava its own (the lava rising with depth is the parameters' ramp); the site (`site.rs`) the same for every floor and
//! attempt, the named vaults in its plot, the stopes joined to the shaft, the `>` in a stope, every
//! vein on a lode, and the load refusing a named vault no plot holds.

use super::connect::flood;
use super::site::{MineFloor, mine_floor};
use super::tests::describe;
use super::*;
use crate::content::{ContentFiles, MinesParams};
use crate::test_support::rig_level;
use std::sync::LazyLock;

static CONTENT: LazyLock<Content> =
    LazyLock::new(|| Content::load(&crate::content::ContentFiles::builtin()).expect("content"));

fn level(seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("fyrdelf:{depth}");
    generate(&CONTENT, ("ascmearc", seed), &id, Some("ascmearc")).expect("generates")
}

#[test]
fn fyrdelf_opens_up_and_grows_lava_from_top_to_bottom() {
    let def = CONTENT.dungeon("fyrdelf").expect("Fyrdelf");
    for depth in 1..=def.depth {
        let plan = def.plan(depth).expect("a floor");
        assert_eq!(plan.generator.kind(), GeneratorKind::Mines, "depth {depth}");
    }
    // The ramps of data/generators.toml over its twelve floors (`content/generator.rs`).
    let params = |depth| match &def.plan(depth).expect("a floor").generator {
        Generator::Mines(p) => p.clone(),
        g => panic!("{g:?}"),
    };
    assert_eq!((params(1).openness, params(1).lava), (0, 0));
    assert_eq!(
        (params(def.depth).openness, params(def.depth).lava),
        (100, 100)
    );
    let all: Vec<MinesParams> = (1..=def.depth).map(params).collect();
    for pair in all.windows(2) {
        assert!(pair[0].openness < pair[1].openness, "{all:?}");
        assert!(pair[0].lava <= pair[1].lava, "{all:?}");
    }
    // None at the top; it comes from the middle floors on.
    assert!(all[..3].iter().all(|p| p.lava < 5), "{all:?}");
    assert!(all[5].lava >= 15, "{all:?}");
}

#[test]
fn middle_floor_snapshot() {
    insta::assert_snapshot!("mines_fyrdelf_seed_1_depth_6", describe(&level(1, 6)));
}

#[test]
fn bottom_floor_snapshot() {
    insta::assert_snapshot!("mines_fyrdelf_seed_1_depth_12", describe(&level(1, 12)));
}

/// Every floor of Fyrdelf for a few seeds (an invariant checked on each).
static FLOORS: LazyLock<Vec<(u64, u32, LevelTemplate)>> = LazyLock::new(|| {
    (1..=3)
        .flat_map(|seed| (1..=12).map(move |depth| (seed, depth, level(seed, depth))))
        .collect()
});

/// Whether `p` of `floor` is a way: walkable, a closed door, or a secret door.
fn open(floor: &LevelTemplate, p: Pos) -> bool {
    floor.secrets.contains_key(&p)
        || floor.terrain.get(p).is_some_and(|t| {
            let def = CONTENT.terrain(*t);
            def.walkable || def.is_closed_door()
        })
}

/// The cells of `floor` reached from its arrival.
fn reached(floor: &LevelTemplate) -> Grid<bool> {
    let (w, h) = (floor.terrain.width(), floor.terrain.height());
    let up = floor.player_start.expect("an arrival");
    flood(w, h, up, |p| open(floor, p))
}

#[test]
fn every_floor_is_whole() {
    for (seed, depth, floor) in FLOORS.iter() {
        // A sealed room is reached by digging only.
        let sealed = |p: Pos| {
            (floor.rooms.iter())
                .any(|r| CONTENT.room_effect(r.effect).sealed.is_some() && r.contains(p))
        };
        let reached = reached(floor);
        for (p, _) in floor.terrain.iter() {
            let whole = !open(floor, p) || reached[p] || sealed(p);
            assert!(whole, "seed {seed} depth {depth}: {p:?} cut off");
        }
    }
}

#[test]
fn every_floor_s_stairs_are_reached_and_clear_of_lava() {
    let lava = CONTENT.terrain_id("lava").expect("lava");
    for (seed, depth, floor) in FLOORS.iter() {
        let reached = reached(floor);
        for stairs in &floor.stairs {
            assert!(reached[stairs.pos], "seed {seed} depth {depth}");
            let near = (floor.terrain.iter())
                .filter(|(_, t)| **t == lava)
                .map(|(p, _)| p.chebyshev(stairs.pos))
                .min();
            assert!(
                near.is_none_or(|d| d > 2),
                "seed {seed} depth {depth}: {near:?}"
            );
        }
    }
}

#[test]
fn the_bottom_floor_s_hoard_lava_is_its_own() {
    for (_, _, floor) in FLOORS.iter().filter(|(_, depth, _)| *depth == 12) {
        hoard_lava_is_its_own(floor);
    }
}

/// Within the drake's hoard, lava lies only where the vault has it.
fn hoard_lava_is_its_own(floor: &LevelTemplate) {
    let lava = CONTENT.terrain_id("lava").expect("lava");
    let v = (CONTENT.vaults().iter())
        .find(|v| v.id() == "drakes_hoard")
        .expect("the hoard");
    let drake = CONTENT.creature_id("fire_drake").expect("the drake");
    let at = (floor.creatures.iter())
        .find(|c| c.creature == drake)
        .expect("the drake")
        .pos;
    let own = (v.template.creatures.iter())
        .find(|c| c.creature == drake)
        .expect("the drake in the vault")
        .pos;
    let corner = Pos::new(at.x - own.x, at.y - own.y);
    for (p, t) in v.template.terrain.iter() {
        let there = floor.terrain[Pos::new(corner.x + p.x, corner.y + p.y)];
        assert_eq!(*t == lava, there == lava, "the hoard at {p:?}");
    }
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
    for seed in 1..=6 {
        let floors: Vec<(LevelTemplate, MineFloor)> = (1..=12)
            .map(|d| (level(seed, d), site(&CONTENT, seed, d)))
            .collect();
        for (d, (floor, site)) in floors.iter().enumerate() {
            assert_eq!(
                floor.player_start,
                Some(site.shaft),
                "seed {seed} depth {}",
                d + 1
            );
        }
        // Floors 1 to 4 are 100x36 and 5 to 12 120x60.
        let shafts: Vec<Pos> = floors.iter().map(|(_, s)| s.shaft).collect();
        assert!(shafts[..4].iter().all(|p| *p == shafts[0]), "{shafts:?}");
        assert!(shafts[4..].iter().all(|p| *p == shafts[4]), "{shafts:?}");
        let (a, b) = (shafts[0], shafts[4]);
        assert!(
            (a.x * 1000 / 100 - b.x * 1000 / 120).abs() <= 25,
            "{a:?} {b:?}"
        );
        assert!(
            (a.y * 1000 / 36 - b.y * 1000 / 60).abs() <= 60,
            "{a:?} {b:?}"
        );
        for pair in floors[4..].windows(2) {
            let (upper, lower) = (&pair[0].1, &pair[1].1);
            assert_eq!(upper.lodes.len(), lower.lodes.len());
            for (u, l) in upper.lodes.iter().zip(&lower.lodes) {
                let (u, l) = (u.line[0], l.line[0]);
                assert!(u.chebyshev(l) <= 1, "seed {seed}: {u:?} {l:?}");
            }
        }
    }
}

/// The site is a function of the seed and the branch alone: drawn again, for any floor, it is the
/// same, and it differs between seeds.
#[test]
fn the_site_is_the_same_for_every_floor_and_attempt() {
    let first = |seed| site(&CONTENT, seed, 7);
    let lines =
        |s: &MineFloor| -> Vec<Vec<Pos>> { s.lodes.iter().map(|l| l.line.clone()).collect() };
    for seed in 1..=4 {
        let (a, b) = (first(seed), first(seed));
        assert_eq!((a.shaft, a.station, a.plot), (b.shaft, b.station, b.plot));
        assert_eq!(lines(&a), lines(&b));
    }
    assert_ne!(lines(&first(1)), lines(&first(2)));
    // A floor made again (its later attempts draw the same site) is the same floor.
    assert_eq!(describe(&level(3, 9)), describe(&level(3, 9)));
}

/// The cabin, Alberich's delving, and the hoard stand in their floor's plot, and no lode crosses
/// it.
#[test]
fn every_floor_s_named_vault_lies_in_the_plot() {
    let in_box = |(min, max): (Pos, Pos), p: Pos| {
        (min.x..=max.x).contains(&p.x) && (min.y..=max.y).contains(&p.y)
    };
    for seed in 1..=6 {
        for depth in [1, 3, 5, 12] {
            let floor = level(seed, depth);
            let site = site(&CONTENT, seed, depth);
            let plot = site.plot.expect("a plot");
            let name = match depth {
                5 => "alberichs_delving",
                12 => "drakes_hoard",
                _ => "foremans_cabin",
            };
            let v = (CONTENT.vaults().iter())
                .find(|v| v.id() == name)
                .expect("the vault");
            let (w, h) = (v.width(), v.height());
            // The vault's own walls lie where its file draws them: find its corner.
            let corner = (floor.terrain.iter()).map(|(p, _)| p).find(|at| {
                (v.template.terrain.iter())
                    .all(|(q, t)| floor.terrain.get(Pos::new(at.x + q.x, at.y + q.y)) == Some(t))
            });
            let at = corner.unwrap_or_else(|| panic!("seed {seed} depth {depth}: no {name}"));
            assert!(
                in_box(plot, at) && in_box(plot, Pos::new(at.x + w - 1, at.y + h - 1)),
                "seed {seed} depth {depth}: {at:?} not in {plot:?}"
            );
            for lode in &site.lodes {
                assert!(lode.band.iter().all(|(p, _)| !in_box(plot, *p)));
            }
        }
    }
}

/// Every stope is joined to the shaft: the lodes' worked cells are all reached from the `<`; and
/// the `>` stands in the workings of a lode, at a lode or beside one.
#[test]
fn every_stope_is_joined_to_the_shaft_and_the_way_down_is_in_one() {
    for seed in 1..=6 {
        for depth in 1..=11 {
            let floor = level(seed, depth);
            let site = site(&CONTENT, seed, depth);
            let (w, h) = (floor.terrain.width(), floor.terrain.height());
            let open = |p: Pos| {
                floor.secrets.contains_key(&p)
                    || floor.terrain.get(p).is_some_and(|t| {
                        let def = CONTENT.terrain(*t);
                        def.walkable || def.is_closed_door()
                    })
            };
            let reached = flood(w, h, site.shaft, open);
            // A hidden cave may lie across a lode: it is entered by digging, not a stope.
            let sealed = |p: Pos| {
                (floor.rooms.iter())
                    .any(|r| CONTENT.room_effect(r.effect).sealed.is_some() && r.contains(p))
            };
            let mut worked = 0;
            for lode in &site.lodes {
                for (p, _) in &lode.band {
                    if CONTENT.terrain(floor.terrain[*p]).walkable && !sealed(*p) {
                        worked += 1;
                        assert!(reached[*p], "seed {seed} depth {depth}: {p:?}");
                    }
                }
            }
            assert!(worked > 0, "seed {seed} depth {depth}");
            let down = (floor.stairs.iter())
                .find(|s| s.dir == StairsDir::Down)
                .expect("a way down")
                .pos;
            // A stope is the lode's band and the two rings of rock broken away beside it.
            let by_a_lode =
                (site.lodes.iter()).any(|l| l.line.iter().any(|c| c.chebyshev(down) <= l.half + 2));
            assert!(by_a_lode, "seed {seed} depth {depth}: {down:?}");
        }
    }
}

/// With veins on every floor, every vein cell of a mines floor lies on one of its lodes (without
/// hidden caves, whose veins lie in their own walls and lead to them: `vein.rs`).
#[test]
fn every_vein_lies_on_a_lode() {
    let mut files = ContentFiles::builtin();
    let mining = include_str!("../../../../assets/data/mining.toml")
        .replace("[veins]\nchance = 20\n", "[veins]\nchance = 100\n");
    files.insert("data/mining.toml", &mining);
    let path = "campaigns/ascmearc/data/dungeons/fyrdelf.toml";
    let fyrdelf = include_str!("../../../../assets/campaigns/ascmearc/data/dungeons/fyrdelf.toml");
    let no_caves = fyrdelf.replace(
        "hidden_caves = { chance = 35,",
        "hidden_caves = { chance = 0,",
    );
    assert_ne!(no_caves, fyrdelf);
    files.insert(path, &no_caves);
    let content = Content::load(&files).expect("content");
    let rules = content.mining().expect("mining rules");
    for depth in [1, 4, 6, 9, 12] {
        let id = format!("fyrdelf:{depth}");
        let (seed, floor) = rig_level(&content, ("ascmearc", &id), Some("ascmearc"), |_, l| {
            l.terrain
                .cells()
                .iter()
                .any(|t| rules.vein_of(*t).is_some())
        });
        let site = site(&content, seed, depth);
        let mut lode = Grid::new(floor.terrain.width(), floor.terrain.height(), false);
        for l in &site.lodes {
            for (p, _) in &l.band {
                lode[*p] = true;
            }
        }
        for (p, t) in floor.terrain.iter() {
            if rules.vein_of(*t).is_some() {
                assert!(lode[p], "{id}: a vein at {p:?}");
            }
        }
    }
}

#[test]
fn a_named_vault_too_big_for_the_plot_is_refused() {
    let path = "campaigns/ascmearc/data/dungeons/fyrdelf.toml";
    let mut files = ContentFiles::builtin();
    let text = include_str!("../../../../assets/campaigns/ascmearc/data/dungeons/fyrdelf.toml")
        .replace(
            "generator = { kind = \"mines\", ",
            "generator = { kind = \"mines\", plot = 20, ",
        );
    files.insert(path, &text);
    let err = Content::load(&files).expect_err("refused").message;
    assert!(
        err.contains("fyrdelf") && err.contains("foremans_cabin"),
        "{err}"
    );
    assert!(err.contains("too big for the plot"), "{err}");
}

/// Named vaults that each fit the plot but not side by side are refused at load too: the cabin
/// (11x5), the delving, and the hoard on Fyrdelf's first floor with a plot of 35 %.
#[test]
fn named_vaults_too_big_together_for_the_plot_are_refused() {
    let path = "campaigns/ascmearc/data/dungeons/fyrdelf.toml";
    let mut files = ContentFiles::builtin();
    let text = include_str!("../../../../assets/campaigns/ascmearc/data/dungeons/fyrdelf.toml")
        .replace(
            "generator = { kind = \"mines\", ",
            "generator = { kind = \"mines\", plot = 35, ",
        )
        .replace(
            "vaults = [\"foremans_cabin\"]",
            "vaults = [\"foremans_cabin\", \"alberichs_delving\", \"drakes_hoard\"]",
        );
    files.insert(path, &text);
    let err = Content::load(&files).expect_err("refused").message;
    assert!(
        err.contains("fyrdelf") && err.contains("too big together"),
        "{err}"
    );
    // Each alone fits a plot of 35 %.
    let alone = text.replace(
        "vaults = [\"foremans_cabin\", \"alberichs_delving\", \"drakes_hoard\"]",
        "vaults = [\"drakes_hoard\"]",
    );
    files.insert(path, &alone);
    Content::load(&files).expect("one fits");
}
