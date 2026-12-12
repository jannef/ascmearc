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

// Stages of rage (the stages design §2, §3.3, #3213): Raging begins at as many degrees as the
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
    me.inventory.push(stack);
    let item = me.inventory.len() - 1;
    let slot = content.slot_id("cloak").expect("slot");
    let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
    me.inventory.put_on(&taken, item, &crate::test_support::CONTENT);
}

#[test]
fn one_stage_rages_at_one_degree() {
    let mut w = world("berserker");
    crate::test_support::run(&mut w, "use:rage");
    assert_eq!(raging_degree(&w), 1);
}

#[test]
fn two_sources_rage_at_two_stages() {
    let w = world("berserker");
    let mut files = crate::content::ContentFiles::builtin();
    files.insert("data/talents/test_stage.toml", STAGE);
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::from_state(content, w.state().clone()).expect("restores");
    w.player_mut().rare_mut().talents.take("test_stage", None);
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
    let max = w.state.player().max_hp(w.content());
    w.player_mut().hp = max;
    let (player, now) = (w.state.player, w.state.time);
    assert!(!w.hurt(player, max - 1, Harm::Starving(now), &mut Vec::new()));
    assert_eq!(raging_degree(&w), 1);
}

// The fury unbidden (the stages design §4.2, #3215): Kinbane's `rage_unbidden` makes a smaller
// harm a big hit and the check against it harder.

/// A berserker who holds Kinbane (`fury_hearted`), and its fury unbidden.
fn kinbane() -> (World, crate::talent::RageUnbidden) {
    let mut w = world("berserker");
    w.player_mut().rare_mut().talents.take("fury_hearted", None);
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
    let max = w.state.player().max_hp(w.content());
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
    let rules = w.content().rage_rules().expect("the file ships").difficulty;
    // Failed by one against the harder check: made against the rules' own.
    rig_check(&mut w, &label, will, rules + unbidden.difficulty, false);
    let (by, damage) = (other(&w), big(&w));
    hurt(&mut w, damage, Harm::Actor(by));
    assert!(raging(&w));
}
