//! Every level of every branch generates for every seed: a player must never meet an
//! error generating a floor. Before the fix the caves floors that name a vault (Fyrdelf's
//! bottom, the drake's hoard; Wulfeshol's and Wyrtholm's fourth) failed for a few seeds in a
//! hundred: no rock was left big enough to hold the vault on any of the 16 attempts.

use super::*;
use crate::test_support::{CONTENT, run, scene, stamps};
use crate::world::World;

/// The levels of every branch (`bottom`: only each branch's last), each with the campaign whose
/// run reaches it.
fn levels(bottom: bool) -> Vec<(String, String)> {
    (CONTENT.dungeons())
        .flat_map(|def| {
            let campaign = def.campaign.clone().unwrap_or_else(|| "showcase".into());
            let first = if bottom { def.depth } else { 1 };
            // An endless branch's floors with a row of their own (Grundlēas's fifth) too.
            let pinned = if bottom {
                Vec::new()
            } else {
                def.pinned_floors()
            };
            // A portal branch's floors are a Pit's: the first's stand for them all.
            (first..=def.depth)
                .chain(pinned)
                .map(move |depth| match def.portal {
                    Some(_) => (campaign.clone(), def.pit_level_id(1, depth)),
                    None => (campaign.clone(), def.level_id(depth)),
                })
        })
        .collect()
}

/// The levels among `levels` that fail to generate for one of `seeds`, or fall back to the last
/// attempt's plain cave, with the seed and why.
fn failures(levels: &[(String, String)], seeds: std::ops::Range<u64>) -> Vec<String> {
    let mut failed = Vec::new();
    for (campaign, id) in levels {
        for seed in seeds.clone() {
            let (made, effort) = generate_measured(&CONTENT, (campaign, seed), id, Finder::NONE);
            match made {
                Err(e) => failed.push(format!("{id} seed {seed}: {e}")),
                Ok(_) if effort.fell_back() => {
                    failed.push(format!("{id} seed {seed}: a plain cave"));
                }
                Ok(_) => {}
            }
        }
    }
    failed
}

/// Floors whose every attempt with their own generator once failed, made by it now: Fyrdelf's
/// bottom (no rock was left for the drake's hoard; caves now make room for it), and its
/// fourth (the lodes drawn before one covered all of it, so no haulage had a lode to reach;
/// the site now counts a lode's cells as the floor does).
#[test]
fn floors_that_failed_every_attempt_generate() {
    let made = |id: &str, seed| {
        let (level, effort) = generate_measured(&CONTENT, ("ascmearc", seed), id, Finder::NONE);
        assert!(!effort.fell_back(), "{id}: {effort:?}");
        level.expect("generates")
    };
    let level = made("fyrdelf:12", 0);
    let drake = CONTENT.creature_id("fire_drake").expect("the drake");
    assert!(level.creatures.iter().any(|c| c.creature == drake));
    made("fyrdelf:4", 1437);
}

/// A floor its own generator can never make is made by the last attempt: a mines station
/// wider than the floor leaves no site to draw. The action that makes it says so.
#[test]
fn a_floor_no_attempt_can_make_is_made_by_the_last() {
    let content = scene("")
        .edit("generators", "station = [7, 5]", "station = [999, 5]")
        .content();
    let (level, effort) =
        generate_measured(&content, ("ascmearc", 1), "fyrdelf:4", Default::default());
    assert!(level.is_ok());
    assert!(effort.fell_back());
    let mut world = World::new(content, "arena", Some(1)).expect("world");
    let told = run(&mut world, "travel:fyrdelf:4 wait").into_iter();
    let told: Vec<_> = told.map(|outcome| outcome.fallbacks).collect();
    assert_eq!(told, [vec![("fyrdelf:4".to_string(), 1)], vec![]]);
}

/// The last attempt makes every floor of every branch, forced here as no play reaches it: valid,
/// with its stairs where they were given, every vault it names, and its lair's way down.
#[test]
fn the_last_attempt_makes_every_floor() {
    for (campaign, id) in levels(false) {
        for seed in 0..4 {
            let effort = &mut Effort {
                attempts: MAX_ATTEMPTS,
                ..Effort::default()
            };
            let visit = &Visit::default();
            let made = generate_counting(&CONTENT, (&campaign, seed), &id, None, (visit, effort));
            let level = made.unwrap_or_else(|e| panic!("{id} seed {seed}: {e}"));
            assert!(effort.fell_back());
            assert!(connect::validate(&level, &CONTENT).is_ok(), "{id} {seed}");
            let (def, depth, plan) = floor_plan(&CONTENT, seed, &id).expect("a floor");
            let boss = def.boss_at(depth);
            let hidden = boss.is_some() && def.leads_down(depth);
            assert!(!hidden || !level.hidden.is_empty(), "{id} {seed}");
            let on = (def.leads_down(depth) && !hidden) || def.tower.is_some();
            let ways = 1 + usize::from(on) + CONTENT.ways_up_from(&id).len();
            assert_eq!(level.stairs.len(), ways, "{id} {seed}");
            if let Some(given) = stairs::of_floor(&CONTENT, seed, &id) {
                assert_eq!(level.player_start, given.up.first().copied(), "{id} {seed}");
            }
            let named = boss.map_or(plan.vaults.as_slice(), |b| std::slice::from_ref(&b.vault));
            for v in named.iter().filter_map(|v| CONTENT.vault(v)) {
                assert!(!stamps(&level, v).is_empty(), "{id} {seed}: no {}", v.id());
            }
        }
    }
}

/// Every caves floor of the built-in content, the endless branches' to depth 30, is made by its
/// own generator, at the first attempt.
#[test]
fn every_caves_floor_is_made_at_once() {
    let mut made = 0;
    for def in CONTENT.dungeons() {
        let depths = if def.endless.is_some() { 30 } else { def.depth };
        for depth in 1..=depths {
            let pit = if def.portal.is_some() { "@1" } else { "" };
            let id = format!("{}{pit}:{depth}", def.id);
            for seed in 1..=3 {
                let plan = floor_plan(&CONTENT, seed, &id).expect("a floor").2;
                if plan.generator.kind() != GeneratorKind::Caves {
                    continue;
                }
                let at = ("ascmearc", seed);
                let (level, effort) = generate_measured(&CONTENT, at, &id, Finder::NONE);
                assert!(level.is_ok(), "{id} seed {seed}: {level:?}");
                assert_eq!(effort.attempts, 1, "{id} seed {seed}");
                made += 1;
            }
        }
    }
    assert!(made > 0);
}

// The default run sweeps a few dozen seeds; the long sweeps below are `#[ignore]`d and run weekly
// (the `Ignored tests` workflow) and by hand.

#[test]
fn every_bottom_floor_generates_for_dozens_of_seeds() {
    let failed = failures(&levels(true), 0..60);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn every_floor_generates_for_a_score_of_seeds() {
    let failed = failures(&levels(false), 0..20);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn every_bottom_floor_generates_for_hundreds_of_seeds() {
    let failed = failures(&levels(true), 60..300);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn every_floor_generates_for_many_seeds() {
    let failed = failures(&levels(false), 20..100);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Every local area of every campaign's overworld (about 5,000), each with its campaign.
fn local_areas() -> Vec<(String, String)> {
    let mut all = Vec::new();
    for campaign in CONTENT.campaigns() {
        let Some(map) = CONTENT.overworld_of(&campaign.id) else {
            continue;
        };
        for y in 0..map.terrain.height() {
            for x in 0..map.terrain.width() {
                let id = crate::content::local_area_id(crate::geom::Pos { x, y });
                if CONTENT.local_area(&campaign.id, &id).is_some() {
                    all.push((campaign.id.clone(), id));
                }
            }
        }
    }
    all
}

/// The sweep over every local area: each generates, which
/// its validation makes a way out (a walkable rim cell joined to every arrival).
#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn every_local_area_generates_with_a_way_out() {
    let areas = local_areas();
    assert!(areas.len() > 1000, "{}", areas.len());
    let failed = failures(&areas, 1..4);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
