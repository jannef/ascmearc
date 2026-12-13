//! What is derived of an actor (`actor_derived.rs`): each number is stored, and every change to
//! what it is made from, through [`Actor::edit`], makes it again.

use crate::content::CreatureId;
use crate::skills::Effect;
use crate::stats::Stat;
use crate::test_support;
use crate::world::{Actor, World};
use std::sync::Arc;

fn world() -> World {
    test_support::world("showcase")
}

/// The player's stored numbers are the ones made afresh from their inputs.
fn fresh(w: &World) -> bool {
    w.state.player().derived_afresh(&w.content)
}

fn player(w: &World) -> &Actor {
    w.state.player()
}

#[test]
fn a_gift_of_toughness_raises_the_stored_maximum_hit_points() {
    let mut w = world();
    let before = player(&w).max_hp();
    w.edit_player().stats.gift(Stat::Toughness, 6);
    assert!(fresh(&w));
    assert!(player(&w).max_hp() > before);
}

#[test]
fn a_deeper_base_raises_the_stored_maximum_mana() {
    let mut w = world();
    let before = player(&w).max_mana();
    w.edit_player().mana_base += 50;
    assert!(fresh(&w));
    assert!(player(&w).max_mana() > before);
}

#[test]
fn a_status_that_lowers_a_score_lowers_the_stored_stats() {
    let mut w = world();
    let content = Arc::clone(&w.content);
    let (status, def) = (content.status_ids())
        .find(|(_, d)| d.penalty_at(1).is_some_and(|p| p[Stat::Strength] < 0))
        .expect("a status that lowers Strength");
    let before = player(&w).effective_stats().score(Stat::Strength);
    w.edit_player().effects.add(status, def, 1, None);
    assert!(fresh(&w));
    assert!(player(&w).effective_stats().score(Stat::Strength) < before);
}

#[test]
fn a_skill_that_quickens_moves_the_stored_speed() {
    let mut w = world();
    let content = Arc::clone(&w.content);
    let (id, _) = (content.skill_ids())
        .find(|(_, def)| def.benefits.iter().any(|b| b.effect == Effect::Speed))
        .expect("a skill that quickens");
    let before = player(&w).speed();
    w.edit_player().skills.add(id, 200);
    assert!(fresh(&w));
    assert_ne!(player(&w).speed(), before);
}

#[test]
fn a_change_of_body_moves_the_stored_speed() {
    let mut w = world();
    let content = Arc::clone(&w.content);
    let own = content.creature(player(&w).creature).speed;
    let other = (0..content.creature_defs().len())
        .map(|i| CreatureId(u16::try_from(i).expect("a creature id")))
        .find(|&id| content.creature(id).speed != own)
        .expect("a body of another speed");
    w.edit_player().creature = other;
    assert!(fresh(&w));
    assert_ne!(player(&w).speed(), own);
}

#[test]
fn stat_damage_lowers_the_stored_stats() {
    let mut w = world();
    let score = player(&w).stats.score(Stat::Dexterity);
    let before = player(&w).effective_stats().score(Stat::Dexterity);
    w.edit_player()
        .rare()
        .damage
        .take(Stat::Dexterity, 2, score);
    assert!(fresh(&w));
    assert!(player(&w).effective_stats().score(Stat::Dexterity) < before);
}

#[test]
fn a_loaded_world_makes_every_actors_numbers() {
    let w = world();
    let back = World::from_state(Arc::clone(&w.content), (*w.state).clone()).expect("it loads");
    let stale = (back.state.actors.values()).find(|a| !a.derived_afresh(&back.content));
    assert_eq!(stale.map(|a| a.id), None);
}
