//! Deep water in caves (#1020): a `caves` floor whose draw (one in six) comes up has a pool,
//! others none (generation validates that the stairs are reached on foot); none on a rooms floor (a minster's floors drown on their own: `minster_tests.rs`).

use super::*;
use crate::content::ContentFiles;
use crate::test_support::rig_seed;
use std::sync::LazyLock;

/// The built-in content without the one vault whose river is deep water of its own (the Broken
/// Bridge's): these tests count the generators' pools.
static CONTENT: LazyLock<Content> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("vaults/broken_bridge.toml");
    Content::load(&files).expect("builtin content")
});

fn caves_levels() -> Vec<(String, String)> {
    (CONTENT.dungeons())
        .flat_map(|def| {
            let campaign = def.campaign.clone().unwrap_or_else(|| "showcase".into());
            (1..=def.depth).filter_map(move |depth| {
                let plan = def.plan(depth)?;
                // A portal branch's floors are a Pit's: the first's stand for them all.
                let id = match def.portal {
                    Some(_) => def.pit_level_id(1, depth),
                    None => def.level_id(depth),
                };
                (plan.generator.kind() == GeneratorKind::Caves).then(|| (campaign.clone(), id))
            })
        })
        .collect()
}

/// depths:3 (a caves floor) from the first run seed whose deep water draw (one in six) is
/// `nought` or not.
fn caves_floor(nought: bool) -> LevelTemplate {
    let seed = rig_seed("deep_water/depths:3", |r| (r.below(6) == 0) == nought);
    generate(&CONTENT, ("showcase", seed), "depths:3", None).expect("generates")
}

fn deep_cells(level: &LevelTemplate) -> usize {
    let deep = CONTENT.terrain_id("deep_water").expect("deep water");
    level.terrain.cells().iter().filter(|t| **t == deep).count()
}

#[test]
fn a_caves_floor_whose_draw_comes_up_has_a_deep_pool_inside_its_blob() {
    // A blob of 40 to 70 cells, whose middle alone is deep.
    let n = deep_cells(&caves_floor(true));
    assert!((1..70).contains(&n), "{n}");
}

#[test]
fn a_caves_floor_whose_draw_does_not_come_up_has_none() {
    assert_eq!(deep_cells(&caves_floor(false)), 0);
}

#[test]
fn rooms_floors_have_none() {
    let deep = CONTENT.terrain_id("deep_water").expect("deep water");
    let caves = caves_levels();
    for def in CONTENT.dungeons() {
        let campaign = def.campaign.clone().unwrap_or_else(|| "showcase".into());
        for depth in 1..=def.depth {
            let id = match def.portal {
                Some(_) => def.pit_level_id(1, depth),
                None => def.level_id(depth),
            };
            let minster = def
                .plan(depth)
                .is_some_and(|p| p.generator.kind() == GeneratorKind::Minster);
            if minster || caves.iter().any(|(_, c)| *c == id) {
                continue;
            }
            for seed in 0..10 {
                let level = generate(&CONTENT, (&campaign, seed), &id, None).expect("generates");
                assert!(!level.terrain.cells().contains(&deep), "{id} seed {seed}");
            }
        }
    }
}
