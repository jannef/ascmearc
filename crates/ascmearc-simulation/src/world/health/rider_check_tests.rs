//! Rider checks (`status.rs` `World::rider`): a creature's rider's chance is whether the
//! blow carries it; then the target resists it with a check, its own or its status's
//! `rider_check` at the creature's level (filled in at load). A hold's is slipping the grab.

use crate::content::{Affliction, OnHit};
use crate::stats::Stat;
use crate::test_support::{CONTENT as BUILTIN, Noticed, beside, rig_check, scene, severity};
use crate::world::classes::class_active_tests::world;
use crate::world::*;

#[test]
fn every_creatures_status_rider_has_a_check() {
    // The campaign's uniques (Attorcoppe's poison and web, Grundwyrgen's grab) and the generated
    // animated types are creatures like any other: the loop must reach them.
    for id in ["attorcoppe", "grundwyrgen", "waelcyrge", "animated_rug"] {
        assert!(BUILTIN.creature_id(id).is_some(), "{id} is loaded");
    }
    let mut riders = 0;
    for c in BUILTIN.creature_defs() {
        let all = (c.attack.iter().chain(&c.more_attacks))
            .flat_map(|a| &a.on_hit)
            .chain(c.gaze.iter().flat_map(|g| &g.riders))
            .chain(c.breath.iter().flat_map(|b| &b.riders))
            .chain(c.throw.iter().flat_map(|t| &t.attack.on_hit));
        for hit in all {
            if let Affliction::Status { check, .. } | Affliction::Hold { check, .. } = hit.what {
                assert!(check.is_some(), "{}: a rider with no check", c.id);
                riders += 1;
            }
        }
    }
    assert!(riders > 150, "{riders}");
}

/// The first rider of the basilisk's bite, which names no check, and of its gaze, which does.
fn basilisks(content: &Content) -> (OnHit, OnHit) {
    let basilisk = content.creature(content.creature_id("basilisk").expect("basilisk"));
    let bite = basilisk.attack.as_ref().expect("an attack").on_hit[0];
    (bite, basilisk.gaze.as_ref().expect("a gaze").riders[0])
}

/// The check of a rider that lays a status.
fn check_of(hit: OnHit) -> Option<(Stat, i32)> {
    match hit.what {
        Affliction::Status { check, .. } | Affliction::Hold { check, .. } => check,
        _ => panic!("no status"),
    }
}

/// Sluggish's own check in place of the shipped one, of Willpower: 10 at level 0, and one more
/// every 4 levels.
#[test]
fn a_rider_with_no_check_of_its_own_takes_its_status_default_at_the_level() {
    let content =
        with_sluggish("rider_check = { check = \"willpower\", difficulty = 10, levels = 4 }");
    let level = i32::from(
        BUILTIN
            .creature(BUILTIN.creature_id("basilisk").expect("it"))
            .level,
    );
    let (bite, gaze) = basilisks(&content);
    assert_eq!(check_of(bite), Some((Stat::Willpower, 10 + level / 4)));
    assert_eq!(check_of(gaze), check_of(basilisks(&BUILTIN).1), "its own");
}

/// The built-in content, Sluggish's `rider_check` line replaced by `line`.
fn with_sluggish(line: &str) -> Arc<Content> {
    let edit = |text: &str| -> String {
        if !text.contains("id = \"sluggish\"") {
            return text.into();
        }
        let lines = text.lines().map(|l| match l.starts_with("rider_check") {
            true => format!("{line}\n"),
            false => format!("{l}\n"),
        });
        lines.collect()
    };
    scene("").rewrite("status", edit).content()
}

#[test]
fn a_rider_whose_status_has_no_rider_check_stays_unchecked() {
    assert_eq!(check_of(basilisks(&with_sluggish("")).0), None);
}

/// The rider of `creature`'s, sure to be carried, on a player whose check against it is rigged to be
/// `made` at its edge or failed by one: whether they suffer `status` of it.
fn suffered(creature: &str, rider: OnHit, status: &str, made: bool) -> bool {
    let mut w = world("berserker");
    let player = w.state.player;
    let foe = beside(&mut w, creature, Dir::E, 50, Noticed::ByPlayer);
    let (stat, difficulty) = check_of(rider).expect("a check");
    let modifier = w.state.player().check_modifier(w.content(), stat);
    rig_check(&mut w, "drain/resist/player", modifier, difficulty, made);
    let sure = OnHit {
        chance: 100,
        ..rider
    };
    w.rider(foe, player, sure, &mut Vec::new());
    severity(&w, player, status).is_some()
}

#[test]
fn a_rider_is_resisted_by_its_check() {
    let bite = basilisks(&BUILTIN).0;
    assert!(!suffered("basilisk", bite, "sluggish", true));
    assert!(suffered("basilisk", bite, "sluggish", false));
}

#[test]
fn a_grab_is_slipped_by_its_check() {
    let leech = BUILTIN.creature(BUILTIN.creature_id("giant_leech").expect("the leech"));
    let grab = |hit: &&OnHit| matches!(hit.what, Affliction::Hold { .. });
    let latch = *(leech.attack.as_ref().expect("an attack").on_hit.iter())
        .find(grab)
        .expect("it latches on");
    assert!(!suffered("giant_leech", latch, "latched", true));
    assert!(suffered("giant_leech", latch, "latched", false));
}
