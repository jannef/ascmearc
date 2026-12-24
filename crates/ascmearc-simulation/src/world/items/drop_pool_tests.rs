//! The drop pool in play: what a creature drops, and the run's memory of what it found.

use crate::magic::drop_pool::member;
use crate::magic::drop_pool_tests::SURE;
use crate::test_support::{pool_found, rig_trial, scene, world};
use crate::world::{Actor, ActorKind, World};
use std::collections::BTreeSet;

/// What a level made lays of the pool is found from then on, and nothing else is.
#[test]
fn a_levels_uniques_of_the_pool_are_found_once_it_is_made() {
    let mut w = world("showcase");
    let content = w.content.clone();
    let before = w.state.uniques_dropped.clone();
    w.visit("quarry", None).expect("the quarry");
    let laid: BTreeSet<String> = (w.state.levels["quarry"].objects.values())
        .flatten()
        .filter_map(|s| member(&content, s).map(str::to_string))
        .collect();
    assert!(laid.difference(&before).next().is_some(), "it lays some");
    assert_eq!(w.state.uniques_dropped, &before | &laid);
}

/// A creature of the first type that `is`, that drops loot, its every drop a find.
fn dropper(w: &World, is: impl Fn(&crate::content::CreatureDef) -> bool) -> Actor {
    let content = &w.content;
    let i = (content.creature_defs().iter())
        .position(|d| d.loot > 0 && is(d))
        .expect("such a creature");
    let mut a = (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .expect("a creature")
        .clone();
    let mut edit = a.edit(content);
    edit.creature = crate::content::CreatureId(i as u16);
    edit.own_level = content.creature(edit.creature).level;
    drop(edit);
    a
}

/// What `a` drops that is of the pool.
fn unique_dropped(w: &World, a: &Actor) -> Option<String> {
    (w.loot_of(a).iter()).find_map(|s| member(&w.content, s).map(str::to_string))
}

#[test]
fn a_creatures_rare_drop_is_a_unique_of_the_pool_until_the_run_has_found_them_all() {
    let mut w = World::new(SURE.clone(), "showcase", None).expect("world");
    let a = dropper(&w, |d| d.level >= 15);
    rig_trial(
        &mut w,
        |w| unique_dropped(w, &a),
        |_, dropped| dropped.is_some(),
    );
    let dropped = unique_dropped(&w, &a).expect("rigged");
    w.state.uniques_dropped.insert(dropped.clone());
    assert_ne!(unique_dropped(&w, &a), Some(dropped), "found once");
    w.state.uniques_dropped = pool_found(&w.content);
    assert_eq!(unique_dropped(&w, &a), None);
}

#[test]
fn a_struck_creature_drops_gear_of_its_own_culture() {
    let content = scene("")
        .edit(
            "factions",
            "gear = { bone = 15, copper = 10, flint = 15 }",
            "gear = { flint = 100 }",
        )
        .content();
    let flint = content.material_id("flint");
    let mut w = World::new(content.clone(), "showcase", None).expect("world");
    let kobolds = content.factions().id("kobolds");
    let a = dropper(&w, |d| d.faction == kobolds);
    rig_trial(
        &mut w,
        |w| w.loot_of(&a),
        |_, dropped| (dropped.iter()).any(|s| Some(s.parts(&content)[0].material) == flint),
    );
    let mut struck = a.clone();
    struck.turn_on_player(&content, content.factions().struck().expect("struck"));
    assert_eq!(w.loot_of(&struck), w.loot_of(&a));
}
