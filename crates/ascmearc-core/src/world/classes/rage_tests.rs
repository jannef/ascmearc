//! Involuntary rage (#2998; `World::rage_provoked`, the rage design §4): harm by another that
//! takes at least 1/`big_share` of a raging kind's maximum hit points calls for a Willpower
//! check against `difficulty` (`data/rules/rage.toml`); failed, the rage begins, free.

use super::class_active_tests::world;
use crate::stats::Stat;
use crate::test_support::{draws, rig_check, said_text};
use crate::world::combat::fight::Harm;
use crate::world::*;

/// Someone on the level who is not the player: the one whose harm it is.
fn other(w: &World) -> ActorId {
    let player = w.state.player;
    *(w.state.actors.keys())
        .find(|&&id| id != player)
        .expect("a creature in the showcase")
}

/// The least harm that is a big hit to the player: 1/`big_share` of their maximum, rounded up.
fn big(w: &World) -> i32 {
    let share = w.content().rage_rules().expect("the file ships").big_share;
    let max = w.state.player().max_hp(w.content());
    (max + share - 1) / share
}

/// The player loses `damage` hit points (what Immune to pain eases is added back) to `harm`.
fn hurt(w: &mut World, damage: i32, harm: Harm) {
    let player = w.state.player;
    let pain = w.state.player().talent_mods(w.content()).defence.pain;
    w.hurt(player, damage + pain, harm, &mut Vec::new());
}

/// Whether the player rages.
fn raging(w: &World) -> bool {
    let raging = w.content().status_id("raging").expect("raging");
    w.state.player().effects.has(raging)
}

/// A berserker whose next check against flying into a rage is rigged to be `made`.
fn berserker(made: bool) -> World {
    let mut w = world("berserker");
    let player = w.state.player();
    let will = player.check_modifier(w.content(), Stat::Willpower);
    let label = format!("rage/provoked/{}", player.key);
    let difficulty = w.content().rage_rules().expect("the file ships").difficulty;
    rig_check(&mut w, &label, will, difficulty, made);
    w
}

#[test]
fn a_big_hit_failed_check_rages() {
    let mut w = berserker(false);
    let (by, damage) = (other(&w), big(&w));
    hurt(&mut w, damage, Harm::Actor(by));
    assert!(raging(&w));
}

#[test]
fn a_big_hit_made_check_keeps_calm() {
    let mut w = berserker(true);
    let (by, damage) = (other(&w), big(&w));
    hurt(&mut w, damage, Harm::Actor(by));
    w.say_news();
    assert!(!raging(&w));
    assert!(said_text(&w, "Your blood rises, but you master it."));
}

#[test]
fn the_mastered_line_waits_for_the_blows_own() {
    let mut w = berserker(true);
    let (by, damage) = (other(&w), big(&w));
    hurt(&mut w, damage, Harm::Actor(by));
    assert!(!said_text(&w, "Your blood rises, but you master it."));
}

#[test]
fn a_lesser_hit_draws_nothing() {
    let mut w = world("berserker");
    let (by, damage) = (other(&w), big(&w) - 1);
    let before = draws(&w);
    hurt(&mut w, damage, Harm::Actor(by));
    assert_eq!(draws(&w), before);
}

#[test]
fn exhausted_draws_nothing() {
    let mut w = world("berserker");
    let (player, exhausted) = (w.state.player, w.content().status_id("exhausted"));
    w.afflict(
        player,
        exhausted.expect("exhausted"),
        1,
        None,
        &mut Vec::new(),
    );
    let (by, damage) = (other(&w), big(&w));
    let before = draws(&w);
    hurt(&mut w, damage, Harm::Actor(by));
    assert_eq!(draws(&w), before);
}

#[test]
fn without_rage_draws_nothing() {
    let mut w = world("warrior");
    let (by, damage) = (other(&w), big(&w));
    let before = draws(&w);
    hurt(&mut w, damage, Harm::Actor(by));
    assert_eq!(draws(&w), before);
}

#[test]
fn harm_not_by_another_draws_nothing() {
    let mut w = world("berserker");
    let (player, damage) = (w.state.player, big(&w));
    let before = draws(&w);
    hurt(&mut w, damage, Harm::Actor(player));
    assert_eq!(draws(&w), before);
}
