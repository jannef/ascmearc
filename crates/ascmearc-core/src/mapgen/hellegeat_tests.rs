//! Hellegeat, the shared portal branch (#1296): a Pit's floors are
//! `hellegeat@S:N`, a pure function of the run seed and that id; their stairs lead only within
//! their own Pit; two Pits differ; the branch's own ids without a Pit name nothing; its folk are
//! fiends.

use super::*;
use crate::test_support::CONTENT;

fn floor(pit: u32, depth: u32) -> String {
    format!("hellegeat@{pit}:{depth}")
}

/// Floor `depth` of Pit `pit` in a run of `seed`, entered from `from` (the mouth's level).
fn level(seed: u64, pit: u32, depth: u32, from: Option<&str>) -> LevelTemplate {
    generate(&CONTENT, ("ascmearc", seed), &floor(pit, depth), from).expect("generates")
}

fn link(level: &LevelTemplate, dir: StairsDir) -> Option<Option<&str>> {
    (level.stairs.iter())
        .find(|s| s.dir == dir)
        .map(|s| s.to.as_deref())
}

#[test]
fn a_pit_is_shared_and_only_its_instances_are_levels() {
    let def = CONTENT.dungeon("hellegeat").expect("Hellegeat");
    assert!(def.campaign.is_none(), "shared across campaigns");
    assert!(def.portal.is_some() && def.endless.is_none() && def.below.is_none());
    assert_eq!(def.depth, 5);
    for id in ["hellegeat@7:1", "hellegeat@4294967295:5"] {
        assert!(CONTENT.is_portal_floor(id), "{id}");
        assert!(CONTENT.is_endless_floor(id), "{id}: forgotten when left");
        // Every campaign's runs may open one.
        assert!(CONTENT.has_level("ascmearc", id), "{id}");
    }
    let (_, depth) = CONTENT
        .branch_level("hellegeat@7:3")
        .expect("a Pit's floor");
    assert_eq!(depth, 3);
    assert_eq!(
        CONTENT.level_display_name("hellegeat@7:3").as_deref(),
        Some("Hellegeat 3")
    );
    // No Pit, Pit 0, a Pit spelt two ways, a floor past the last, or a Pit of another branch.
    for id in [
        "hellegeat:1",
        "hellegeat@0:1",
        "hellegeat@07:1",
        "hellegeat@:1",
        "hellegeat@x:1",
        "hellegeat@7:6",
        "hellegeat@4294967296:1",
        "grundleas@7:1",
        "cealdhlaw@7:1",
    ] {
        assert!(CONTENT.branch_level(id).is_none(), "{id}");
        assert!(!CONTENT.is_portal_floor(id), "{id}");
    }
    assert!(!CONTENT.is_portal_floor("grundleas:3"));
    assert!(CONTENT.is_endless_floor("grundleas:3"));
}

#[test]
fn a_pits_floors_lead_only_within_it() {
    let first = level(1, 7, 1, Some("ceaptun"));
    assert_eq!(link(&first, StairsDir::Up), Some(Some("ceaptun")));
    assert_eq!(link(&first, StairsDir::Down), Some(Some("hellegeat@7:2")));
    let third = level(1, 7, 3, None);
    assert_eq!(link(&third, StairsDir::Up), Some(Some("hellegeat@7:2")));
    assert_eq!(link(&third, StairsDir::Down), Some(Some("hellegeat@7:4")));
    // The last floor leads nowhere deeper.
    let last = level(1, 7, 5, None);
    assert_eq!(link(&last, StairsDir::Up), Some(Some("hellegeat@7:4")));
    assert_eq!(link(&last, StairsDir::Down), None);
}

#[test]
fn a_pits_floor_is_the_same_each_time_and_differs_from_every_other() {
    let a = level(11, 7, 2, None);
    assert_eq!(
        a.terrain,
        level(11, 7, 2, None).terrain,
        "made again the same"
    );
    assert_eq!(a.stairs, level(11, 7, 2, None).stairs);
    assert_ne!(a.terrain, level(11, 8, 2, None).terrain, "another Pit");
    assert_ne!(a.terrain, level(11, 7, 3, None).terrain, "another floor");
    assert_ne!(a.terrain, level(12, 7, 2, None).terrain, "another run");
}
