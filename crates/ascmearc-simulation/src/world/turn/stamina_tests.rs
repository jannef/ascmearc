//! The stamina pool (the combat progression design §4.5): every
//! character holds it from creation (`everyone`), creatures never; its maximum grows
//! with Toughness, never the level (`max_from`, read in `Actor::resource_max`), it comes back a
//! point every two base turns, resting too, and Deep lungs, Steady breathing, and Second breath
//! change it through the existing resource hooks.

use crate::character::CharacterSpec;
use crate::content::ResourceId;
use crate::stats::{PerStat, Stat, Stats, modifier};
use crate::test_support::run;
use crate::world::classes::class_active_tests::world;
use crate::world::*;

fn stamina(w: &World) -> ResourceId {
    w.content().resource_id("stamina").expect("stamina")
}

fn held(w: &World) -> Option<u16> {
    (w.state.player().rare().resources.get(stamina(w))).map(|p| p.value)
}

fn max(w: &World) -> u16 {
    let level = w.player_level();
    (w.state.player()).resource_max(w.content(), stamina(w), level)
}

fn set(w: &mut World, value: u16) {
    let id = stamina(w);
    w.player_mut().rare_mut().resources.set(id, value);
}

/// The player takes talent `id` (one rank more), without a level to pick it at.
fn give(w: &mut World, talent: &str) {
    assert!(w.content().talents().id(talent).is_some(), "{talent}");
    w.player_takes(talent, None);
}

/// Every score `score` (potentials 40).
fn scores(w: &mut World, score: u8) {
    w.edit_player().stats = Stats::new(PerStat::splat(score), PerStat::splat(40));
}

#[test]
fn a_new_character_holds_it_full() {
    // A wizard (no talent of theirs grants or spends stamina), with their kit and creation
    // picks, which raise this one's Toughness.
    let content = world("wizard").content.clone();
    let spec: CharacterSpec = "human,wizard".parse().expect("a character");
    let w = World::start_run(content, "showcase", None, Some(&spec), None, true).expect("world");
    let shown = (w.perception().own_resources().into_iter()).find(|r| r.resource == stamina(&w));
    assert_eq!(
        shown.map(|r| r.value),
        Some(max(&w)),
        "as the player is shown it"
    );
}

#[test]
fn a_berserker_holds_rage_and_stamina_at_once() {
    let mut w = world("berserker");
    run(&mut w, "use:rage");
    let rage = w.content().resource_id("rage").expect("rage");
    assert!(
        w.state.player().rare().resources.get(rage).is_some(),
        "raging"
    );
    assert!(held(&w).is_some(), "and still holding stamina");
}

/// The maximum at character `level` (the actor as it stands, the level given).
fn max_at(w: &World, level: u8) -> u16 {
    (w.state.player()).resource_max(w.content(), stamina(w), level)
}

#[test]
fn the_maximum_does_not_grow_with_the_level() {
    // "stamina does not rise per level, only per stats".
    let mut w = world("warrior");
    scores(&mut w, 14);
    assert_eq!(
        max_at(&w, 30),
        max_at(&w, 1),
        "Toughness 14 at levels 1 and 30"
    );
}

#[test]
fn raising_toughness_raises_the_maximum() {
    let mut w = world("warrior");
    scores(&mut w, 14);
    let before = max(&w);
    scores(&mut w, 18);
    let more = modifier(18) - modifier(14);
    assert_eq!(i32::from(max(&w)), i32::from(before) + more);
}

#[test]
fn toughness_damage_lowers_the_maximum() {
    // As it lowers hit points.
    let mut w = world("warrior");
    scores(&mut w, 14);
    let full = max(&w);
    w.edit_player().rare().damage.take(Stat::Toughness, 6, 10);
    assert!(max(&w) < full);
}

#[test]
fn the_maximum_never_falls_below_its_least() {
    let mut w = world("warrior");
    scores(&mut w, 1);
    let least = (w.content().resource(stamina(&w)).max_from).map(|from| from.least);
    assert_eq!(Some(max(&w)), least);
}

#[test]
fn it_is_granted_full_and_comes_back_a_point_every_two_base_turns_resting_too() {
    let mut w = world("warrior");
    let id = stamina(&w);
    let level = w.player_level();
    let start = (w.state.player()).resource_start(w.content(), id, level);
    assert_eq!(start, max(&w), "it starts full");
    set(&mut w, 0);
    run(&mut w, "wait*2");
    assert_eq!(held(&w), Some(1));
    run(&mut w, "wait*4");
    assert_eq!(held(&w), Some(3));
    set(&mut w, 0);
    w.rest_until(
        w.time() + crate::time::Duration::minutes(1),
        &mut Vec::new(),
    );
    assert_eq!(held(&w), Some(5), "a rest brings it back too");
    w.rest_until(
        w.time() + crate::time::Duration::minutes(10),
        &mut Vec::new(),
    );
    assert_eq!(held(&w), Some(max(&w)), "up to its maximum and no further");
}

#[test]
fn deep_lungs_raises_the_maximum() {
    let mut w = world("warrior");
    let before = max(&w);
    give(&mut w, "deep_lungs");
    assert!(max(&w) > before);
}

#[test]
fn steady_breathing_brings_it_back_half_again_as_fast() {
    let mut w = world("warrior");
    let mut twin = World::from_state(w.content.clone(), w.state().clone()).expect("restores");
    give(&mut w, "steady_breathing");
    set(&mut w, 0);
    set(&mut twin, 0);
    run(&mut w, "wait*4");
    run(&mut twin, "wait*4");
    assert_eq!(held(&twin), Some(2));
    assert_eq!(held(&w), Some(3));
}

#[test]
fn creatures_never_hold_it() {
    let mut w = world("warrior");
    run(&mut w, "wait*10");
    let player = w.state.player;
    for (id, actor) in &w.state.actors {
        if *id != player {
            assert!(actor.rare().resources.is_empty(), "{id:?} holds a pool");
        }
    }
}
