//! The mines generator (#1836, #2689) on Fyrdelf, the one branch that uses it: its parameters by
//! depth, a middle and a deep floor (the shallow one is `fyrdelf_tests.rs`'s first-level
//! snapshot), and over many seeds: everything reached, the stairs clear of lava, the hoard's lava
//! its own, and the lava rising with depth; the site (`site.rs`) the same for every floor and
//! attempt, the named vaults in its plot, the stopes joined to the shaft, the `>` in a stope, every
//! vein on a lode, and the load refusing a named vault no plot holds.

use super::connect::flood;
use super::site::{MineFloor, mine_floor};
use super::tests::describe;
use super::*;
use crate::content::{ContentFiles, MinesParams};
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

/// The share of a level's walkable cells and lava that is lava, in thousandths.
fn lava_share(level: &LevelTemplate) -> usize {
    let lava = CONTENT.terrain_id("lava").expect("lava");
    let cells = level.terrain.cells();
    let molten = cells.iter().filter(|t| **t == lava).count();
    let walkable = (cells.iter())
        .filter(|t| CONTENT.terrain(**t).walkable)
        .count();
    molten * 1000 / (molten + walkable)
}

#[test]
fn every_floor_is_whole_with_its_stairs_clear_of_lava_and_more_lava_deeper() {
    let lava = CONTENT.terrain_id("lava").expect("lava");
    let mut shares = [0; 12];
    for seed in 1..=6 {
        for depth in 1..=12u32 {
            let floor = level(seed, depth);
            let (w, h) = (floor.terrain.width(), floor.terrain.height());
            // A secret door is a way too; a sealed room is reached by digging only.
            let open = |p: Pos| {
                floor.secrets.contains_key(&p)
                    || floor.terrain.get(p).is_some_and(|t| {
                        let def = CONTENT.terrain(*t);
                        def.walkable || def.is_closed_door()
                    })
            };
            let sealed = |p: Pos| {
                (floor.rooms.iter())
                    .any(|r| CONTENT.room_effect(r.effect).sealed.is_some() && r.contains(p))
            };
            let up = floor.player_start.expect("an arrival");
            let reached = flood(w, h, up, open);
            for (p, _) in floor.terrain.iter() {
                let whole = !open(p) || reached[p] || sealed(p);
                assert!(whole, "seed {seed} depth {depth}: {p:?} cut off");
            }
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
            shares[depth as usize - 1] += lava_share(&floor);
            if depth == 12 {
                hoard_lava_is_its_own(&floor);
            }
        }
    }
    // More the deeper, three floors at a time. The first three lay none of their own: what lava
    // they have is a random vault's.
    let thirds: Vec<usize> = shares.chunks(3).map(|c| c.iter().sum()).collect();
    assert!(thirds.windows(2).all(|w| w[0] < w[1]), "{shares:?}");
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
    let mut shops = 0;
    for seed in 1..=8 {
        for depth in 1..=4 {
            let floor = level(seed, depth);
            for shop in &floor.shops {
                shops += 1;
                // A chamber: a box of plain floor, walled all round but for its one way in.
                let ways_in = (shop.min.x - 1..=shop.max.x + 1)
                    .flat_map(|x| (shop.min.y - 1..=shop.max.y + 1).map(move |y| Pos::new(x, y)))
                    .filter(|p| {
                        let rim = p.x < shop.min.x
                            || p.x > shop.max.x
                            || p.y < shop.min.y
                            || p.y > shop.max.y;
                        rim && CONTENT.terrain(floor.terrain[*p]).walkable
                            || rim && CONTENT.terrain(floor.terrain[*p]).is_closed_door()
                    })
                    .count();
                assert_eq!(ways_in, 1, "seed {seed} depth {depth}");
            }
        }
    }
    assert!(shops >= 16, "{shops}");
}

/// Fyrdelf's site as floor `depth` sees it.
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
    let mut veins = 0;
    for seed in 1..=4 {
        for depth in [1, 4, 6, 9, 12] {
            let id = format!("fyrdelf:{depth}");
            let floor =
                generate(&content, ("ascmearc", seed), &id, Some("ascmearc")).expect("made");
            let site = site(&content, seed, depth);
            let mut lode = Grid::new(floor.terrain.width(), floor.terrain.height(), false);
            for l in &site.lodes {
                for (p, _) in &l.band {
                    lode[*p] = true;
                }
            }
            for (p, t) in floor.terrain.iter() {
                if rules.vein_of(*t).is_some() {
                    veins += 1;
                    assert!(lode[p], "seed {seed} depth {depth}: a vein at {p:?}");
                }
            }
        }
    }
    assert!(veins > 50, "{veins}");
}

/// A named vault no mines plot can hold is refused at load, naming the vault and the branch.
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
