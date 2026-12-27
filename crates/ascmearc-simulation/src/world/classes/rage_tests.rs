//! Involuntary rage (`World::rage_provoked`, the rage design §4): harm by another that
//! takes at least 1/`big_share` of a raging kind's maximum hit points calls for a Willpower
//! check against `difficulty` (`data/rules/rage.toml`); failed, the rage begins, free.

use super::class_active_tests::{hall, in_hall, world_in};
use crate::stats::Stat;
use crate::test_support::{Noticed, beside, draws, rig_check, rig_trial, run, texts, times_said};
use crate::world::combat::fight::Harm;
use crate::world::*;

/// One of `class` with a kobold beside them.
fn world(class: &str) -> World {
    let mut w = in_hall(class);
    beside(&mut w, "kobold", Dir::E, 50, Noticed::ByPlayer);
    w
}

/// Someone on the level who is not the player: the one whose harm it is.
fn other(w: &World) -> ActorId {
    let player = w.state.player;
    *(w.state.actors.keys())
        .find(|&&id| id != player)
        .expect("the kobold")
}

/// The least harm that is a big hit to the player: 1/`big_share` of their maximum, rounded up.
fn big(w: &World) -> i32 {
    let share = w.content().rage_rules().big_share;
    let max = w.state.player().max_hp();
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
    let difficulty = w.content().rage_rules().difficulty;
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
fn a_creature_that_can_rage_does_too() {
    let mut w = in_hall("warrior");
    let id = beside(&mut w, "orc+berserker", Dir::E, 50, Noticed::ByPlayer);
    let (them, content) = (&w.state.actors[&id], w.content().clone());
    let rules = content.rage_rules();
    let will = them.check_modifier(&content, Stat::Willpower);
    let (label, damage) = (format!("rage/provoked/{}", them.key), them.max_hp() / 2);
    w.state.actors.get_mut(&id).expect("it").hp = damage + 1;
    rig_check(&mut w, &label, will, rules.difficulty, false);
    let player = w.state.player;
    w.hurt(id, damage, Harm::Actor(player), &mut Vec::new());
    let raging = content.status_id("raging").expect("raging");
    assert!(w.state.actors[&id].effects.has(raging));
}

/// It is told after the blow that set it loose.
#[test]
fn a_creature_s_unwilled_rage_is_told_after_the_blow() {
    let mut w = in_hall("warrior");
    let id = beside(&mut w, "orc+berserker", Dir::E, 24, Noticed::Each);
    // Not its turn for a while: it does not choose to rage.
    w.state.actors.get_mut(&id).expect("it").energy = -100_000;
    let raging = w.content().status_id("raging").expect("raging");
    rig_trial(
        &mut w,
        |w| run(w, "move:E"),
        |w, _| (w.state.actors.get(&id)).is_some_and(|a| a.effects.has(raging)),
    );
    run(&mut w, "move:E");
    let line = "The orc berserker flies into a rage!";
    assert_eq!(times_said(&w, line), 1);
    let said = texts(&w);
    let at = said.iter().position(|t| t == line).expect("told");
    assert!(said[at - 1].starts_with("You "), "{said:?}");
}

#[test]
fn a_big_hit_made_check_keeps_calm() {
    let mut w = berserker(true);
    let (by, damage) = (other(&w), big(&w));
    hurt(&mut w, damage, Harm::Actor(by));
    w.say_news();
    assert!(!raging(&w));
    assert!(times_said(&w, "Your blood rises, but you master it.") > 0);
}

#[test]
fn the_mastered_line_waits_for_the_blows_own() {
    let mut w = berserker(true);
    let (by, damage) = (other(&w), big(&w));
    hurt(&mut w, damage, Harm::Actor(by));
    assert!(times_said(&w, "Your blood rises, but you master it.") == 0);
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

// Stages of rage (the stages design §2, §3.3): Raging begins at as many degrees as the
// rager has stages, one a `rage` effect held and one a worn Wakes power of the same pool.

/// The degree of the player's Raging, 0 when calm.
fn raging_degree(w: &World) -> u16 {
    let raging = w.content().status_id("raging").expect("raging");
    w.state
        .player()
        .effects
        .get(raging)
        .map_or(0, |e| e.severity)
}

/// A talent besides Rage that gives a stage of the rage, in content of its own.
const STAGE: &str = "[[talent]]\nid = \"test_stage\"\nname = \"Test stage\"\ntree = \"vigour\"\n\
    description = \"A stage.\"\neffects = [{ kind = \"rage\", resource = \"rage\", stages = 1 }]\n\
    systems = [\"status\"]\n";

/// Wears Beornhama, identified, in the cloak slot.
fn wear_beornhama(w: &mut World) {
    let content = w.content().clone();
    let mut stack = content
        .unique("beornhama")
        .expect("the cloak")
        .stack
        .clone();
    stack.identify();
    let me = w.player_mut();
    me.edit(&content).inventory.push(stack, &content);
    let item = me.inventory.len() - 1;
    let slot = content.slot_id("cloak").expect("slot");
    let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
    me.edit(&content).inventory.put_on(&taken, item, &content);
}

#[test]
fn one_stage_rages_at_one_degree() {
    let mut w = world("berserker");
    crate::test_support::run(&mut w, "use:rage");
    assert_eq!(raging_degree(&w), 1);
}

#[test]
fn two_sources_rage_at_two_stages() {
    let staged = hall().file("data/talents/test_stage.toml", STAGE);
    let mut w = world_in(&staged, "berserker");
    w.player_takes("test_stage", None);
    crate::test_support::run(&mut w, "use:rage");
    assert_eq!(raging_degree(&w), 2);
}

#[test]
fn beornhama_adds_a_stage_to_ones_own_rage() {
    let mut w = world("berserker");
    wear_beornhama(&mut w);
    crate::test_support::run(&mut w, "use:rage");
    assert_eq!(raging_degree(&w), 2);
}

#[test]
fn a_lent_rage_is_one_stage() {
    let mut w = world("warrior");
    wear_beornhama(&mut w);
    // At full health with the cloak's hit points, then down to a point: the bear wakes and
    // lends its rage (`wakes.rs`).
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    let (player, now) = (w.state.player, w.state.time);
    assert!(!w.hurt(player, max - 1, Harm::Starving(now), &mut Vec::new()));
    assert_eq!(raging_degree(&w), 1);
}

// The fury unbidden (the stages design §4.2): Kinbane's `rage_unbidden` makes a smaller
// harm a big hit and the check against it harder.

/// A berserker who holds Kinbane (`fury_hearted`), and its fury unbidden.
fn kinbane() -> (World, crate::talent::RageUnbidden) {
    let mut w = world("berserker");
    w.player_takes("fury_hearted", None);
    let unbidden = (w
        .state
        .player()
        .talent_mods(w.content())
        .martial
        .rage_unbidden)
        .expect("Kinbane brings the fury unbidden");
    (w, unbidden)
}

#[test]
fn a_fifth_is_a_big_hit_for_the_unbidden() {
    let (mut w, unbidden) = kinbane();
    let max = w.state.player().max_hp();
    let share = unbidden.big_share;
    let damage = (max + share - 1) / share;
    assert!(damage < big(&w), "less than the rules' big hit");
    let (by, before) = (other(&w), draws(&w));
    hurt(&mut w, damage, Harm::Actor(by));
    assert_ne!(draws(&w), before, "the check is drawn");
}

#[test]
fn the_unbidden_check_is_against_twenty() {
    let (mut w, unbidden) = kinbane();
    let player = w.state.player();
    let will = player.check_modifier(w.content(), Stat::Willpower);
    let label = format!("rage/provoked/{}", player.key);
    let rules = w.content().rage_rules().difficulty;
    // Failed by one against the harder check: made against the rules' own.
    rig_check(&mut w, &label, will, rules + unbidden.difficulty, false);
    let (by, damage) = (other(&w), big(&w));
    hurt(&mut w, damage, Harm::Actor(by));
    assert!(raging(&w));
}
