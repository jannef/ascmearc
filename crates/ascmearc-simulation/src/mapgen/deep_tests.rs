//! Deep water in caves: a `caves` floor whose draw (one in six) comes up has a pool,
//! others none (which floors never have one: `floors_tests.rs`).

use super::*;
use crate::test_support::{rig_seed, scene};
use std::sync::Arc;

/// Without the one vault whose river is deep water of its own (the Broken Bridge's): these tests
/// count the generators' pools.
fn content() -> Arc<Content> {
    scene("").without("vaults/broken_bridge.toml").content()
}

/// depths:3 (a caves floor) from the first run seed whose deep water draw (one in six) is
/// `nought` or not.
fn caves_floor(nought: bool) -> LevelTemplate {
    let seed = rig_seed("deep_water/depths:3", |r| (r.below(6) == 0) == nought);
    generate(&content(), ("showcase", seed), "depths:3", None).expect("generates")
}

fn deep_cells(level: &LevelTemplate) -> usize {
    let deep = content().terrain_id("deep_water").expect("deep water");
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
