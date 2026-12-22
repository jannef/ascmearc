//! The resource talents: Battle trance's higher start
//! and slower decay of rage, and Inner calm's larger and quicker stamina.
//! Each reads the one hook it names: `Actor::resource_start`, `Actor::resource_max`,
//! `World::resource_rate`, and `World::gain_resource`.

use super::talent::Due;
use crate::content::ResourceId;
use crate::test_support::{CONTENT, Scene, run, scene};
use crate::world::*;

/// A pitch-dark corridor: the player at its west end, a giant rat beside them.
fn den() -> Scene {
    let den = scene("#######\n#@r...#\n#######").level("ambient = [0, 0, 0, 0]");
    den.legend('r', "creature = \"rat\"")
        .start("stats = { strength = 40, dexterity = 40 }")
}

fn world(seed: u64) -> World {
    den().seed(seed).world()
}

fn id(name: &str) -> ResourceId {
    CONTENT.resource_id(name).expect("a resource")
}

fn held(w: &World, name: &str) -> Option<u16> {
    (w.state.player().rare().resources.get(id(name))).map(|p| p.value)
}

/// The player takes talent `id`, without a level to pick it at.
fn give(w: &mut World, talent: &str) {
    assert!(CONTENT.talents().id(talent).is_some(), "{talent}");
    w.player_takes(talent, None);
}

/// A twin of `w` without its talents.
fn plain(w: &World) -> World {
    let mut twin = World::from_state(w.content.clone(), w.state().clone()).expect("restores");
    twin.edit_player().rare().talents = Default::default();
    twin
}

#[test]
fn battle_trance_starts_the_rage_higher_and_slows_its_decay() {
    let mut w = world(1);
    give(&mut w, "battle_trance");
    let mut twin = plain(&w);
    run(&mut w, "resource:rage");
    run(&mut twin, "resource:rage");
    assert_eq!(held(&twin, "rage"), Some(12));
    assert_eq!(held(&w, "rage"), Some(18), "six higher");
    assert_eq!(w.state.player().resource_max(&CONTENT, id("rage"), 1), 20);
    // A third slower: 6 points in ten base turns, where the plain rage loses 10.
    run(&mut w, "wait*10");
    run(&mut twin, "wait*10");
    assert_eq!(held(&twin, "rage"), Some(2));
    assert_eq!(held(&w, "rage"), Some(12));
}

#[test]
fn inner_calm_holds_more_stamina() {
    let mut w = world(1);
    give(&mut w, "inner_calm");
    let twin = plain(&w);
    let max = |w: &World| (w.state.player()).resource_max(&CONTENT, id("stamina"), 1);
    assert!(max(&w) > max(&twin), "{} > {}", max(&w), max(&twin));
}

#[test]
fn inner_calm_brings_stamina_back_faster() {
    let mut w = world(1);
    give(&mut w, "inner_calm");
    let twin = plain(&w);
    let player = w.state.player;
    let rate = |w: &World| w.resource_rate(player, id("stamina"));
    assert!(rate(&w) > rate(&twin), "{} > {}", rate(&w), rate(&twin));
}

#[test]
fn the_resource_talents_need_their_class_and_level() {
    let pick = |spec: &str, level: u8, talent: &str| {
        let mut w = den().character(spec).seed(1).world();
        let step = (w.content().experience().threshold(level) / 200).max(1);
        while w.player_level() < level {
            w.grant_xp(step);
        }
        w.state.progress.due.clear();
        w.state.progress.due.push(Due {
            level,
            talents: 1,
            rolls: 0,
            bonus: 0,
            free: 0,
        });
        run(&mut w, &format!("talent:{talent}"));
        w.state.player().rare().talents.holds(talent, None)
    };
    assert!(pick("human,berserker", 6, "battle_trance"));
    assert!(!pick("human,berserker", 5, "battle_trance"), "too early");
    assert!(!pick("human,warrior", 6, "battle_trance"), "without Rage");
    assert!(pick("human,ascetic", 18, "inner_calm"));
    assert!(!pick("human,ranger", 18, "inner_calm"));
}
