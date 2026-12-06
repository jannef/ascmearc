//! The familiar spells (`familiar_spell.rs`): a cast brings a familiar, one of its tier alive
//! refuses it, a higher tier's sends a lower one away, the one remembered comes back, Old
//! craft's cut, and the spell's rung lifting the familiar's grade. A human witch in the showcase
//! (`caster_tests::world_with`, no miscasts).

use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{last, run};
use crate::world::magic::caster_tests::{learn, quiet, world_with};
use crate::world::*;
use std::sync::LazyLock;

static QUIET: LazyLock<Arc<Content>> = LazyLock::new(|| Arc::new(quiet()));

fn witch() -> World {
    world_with(QUIET.clone(), "witch")
}

/// The familiar is gone, as if it had died.
fn lose_familiar(w: &mut World) {
    let id = w.familiar().expect("a familiar");
    w.state.actors.remove(&id);
}

#[test]
fn casting_call_familiar_brings_a_familiar() {
    let mut w = witch();
    assert!(w.familiar().is_none(), "no beast at the run's start");
    let mana = w.state.player().mana;
    run(&mut w, "use:call_familiar");
    let id = w.familiar().expect("a familiar comes");
    let actor = &w.state.actors[&id];
    assert_eq!(actor.master(), Some(w.state.player));
    assert!(w.state.player().mana < mana, "paid in mana");
    let rules = w.content().familiars().expect("familiars.toml");
    let list = rules.tier(1).and_then(|t| t.list_of("human"));
    assert!(list.expect("a human's list").contains(&actor.creature));
}

#[test]
fn a_familiar_spell_is_refused_while_one_of_its_tier_lives() {
    let mut w = witch();
    run(&mut w, "use:call_familiar");
    let kept = w.familiar().expect("a familiar");
    let (time, mana) = (w.state.time, w.state.player().mana);
    run(&mut w, "use:call_familiar");
    assert_eq!(w.familiar(), Some(kept));
    assert_eq!(w.state.time, time, "no time");
    assert_eq!(w.state.player().mana, mana, "no mana");
    assert_eq!(last(&w), "Your familiar lives yet, and no other answers.");
}

#[test]
fn a_greater_familiar_replaces_a_lesser() {
    let mut w = witch();
    learn(&mut w, "call_greater_familiar");
    run(&mut w, "use:call_familiar");
    let lesser = w.familiar().expect("a familiar");
    run(&mut w, "use:call_greater_familiar");
    let greater = w.familiar().expect("a greater familiar");
    assert!(!w.state.actors.contains_key(&lesser), "the lesser departs");
    let rules = w.content().familiars().expect("familiars.toml");
    let list = rules.tier(2).and_then(|t| t.list_of("human"));
    let creature = w.state.actors[&greater].creature;
    assert!(list.expect("tier 2's list").contains(&creature));
}

#[test]
fn call_familiar_brings_back_the_remembered_one() {
    let mut w = witch();
    run(&mut w, "use:call_familiar");
    let first = w.familiar().expect("a familiar");
    let (kind, name) = {
        let actor = &w.state.actors[&first];
        (actor.creature, actor.familiar().expect("data").name.clone())
    };
    lose_familiar(&mut w);
    run(&mut w, "use:call_familiar");
    let again = w.familiar().expect("it comes back");
    assert_ne!(again, first);
    let actor = &w.state.actors[&again];
    assert_eq!(actor.creature, kind, "the same kind");
    assert_eq!(actor.familiar().expect("data").name, name, "the same name");
}

#[test]
fn old_craft_cuts_only_familiar_spells() {
    let w = witch();
    let content = w.content().clone();
    let with = w.state.player().clone();
    let mut without = with.clone();
    assert!(with.talents.has("old_craft"));
    without.talents.forget("old_craft");
    let cost = |a: &Actor, spell: &str| {
        let def = content.spell(content.spell_id(spell).expect(spell));
        a.spell_mods(&content, def).cost
    };
    assert!(cost(&with, "call_familiar") < cost(&without, "call_familiar"));
    assert_eq!(cost(&with, "evil_eye"), cost(&without, "evil_eye"));
}

/// A witch whose Presence is `presence`, every other score 14.
fn witch_of_presence(presence: u8) -> World {
    let mut w = witch();
    let mut stats = PerStat::splat(14);
    stats[Stat::Presence] = presence;
    w.player_mut().stats = Stats::new(stats, PerStat::splat(40));
    w
}

/// The grade of the familiar Call familiar brings a witch of `presence`, after `then` ran.
fn grade_called(presence: u8, then: &str) -> u8 {
    let mut w = witch_of_presence(presence);
    run(&mut w, "use:call_familiar");
    run(&mut w, then);
    let id = w.familiar().expect("a familiar");
    w.state.actors[&id].familiar().expect("data").grade
}

#[test]
fn a_higher_rung_familiar_has_a_higher_grade() {
    let (low, high) = (grade_called(10, "wait"), grade_called(30, "wait"));
    assert!(low < high, "Presence 30 reaches a higher rung than 10");
}

#[test]
fn a_familiars_lift_outlasts_its_masters_levels() {
    let (low, high) = (grade_called(10, "xp:200000"), grade_called(30, "xp:200000"));
    assert!(
        low < high,
        "grown by its master's level, it keeps its rung's lift"
    );
}
