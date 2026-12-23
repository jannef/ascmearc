//! A generated floor's item level is its danger, not its depth.

use super::MAX_ITEM_LEVEL;
use crate::test_support::{CONTENT, scene};

#[test]
fn a_branch_floor_rolls_loot_at_its_danger_never_at_its_depth() {
    let branch = "[[dungeon]]\nid = \"ct\"\ndepth = 2\n[dungeon.level]\n\
                  generator = { kind = \"voronoi\" }\nsize = [80, 21]\npopulation = [\"rat\"]\n\
                  danger = { base = 9, per_depth = 3 }\n";
    let content = scene("").file("data/dungeons/zz_ct.toml", branch).content();
    assert_eq!(content.item_level("ct:1", 0), 9);
    assert_eq!(content.item_level("ct:2", 0), 12);
}

#[test]
fn an_endless_floor_rises_to_the_top_item_level() {
    // Grundlēas's danger is its depth, without end; the item level stops at its top.
    assert_eq!(CONTENT.item_level("grundleas:7", 0), 7);
    assert_eq!(CONTENT.item_level("grundleas:500", 0), MAX_ITEM_LEVEL);
}
