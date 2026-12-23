//! The shield (`shield.rs`, the faith design §5): temporary hit points that damage takes
//! first, one per actor, replaced only by a larger one, gone after its time, and saved.

use super::shield::Shield;
use crate::test_support::world;
use crate::time::Duration;
use crate::world::combat::fight::Harm;
use crate::world::*;

/// The showcase with a shield of `hp` on the player for a minute.
fn shielded(hp: i32) -> World {
    let mut w = world("showcase");
    let (player, until) = (w.state.player, w.state.time + Duration::seconds(60));
    w.grant_shield(player, hp, until);
    w
}

/// The player's shield now.
fn shield(w: &World) -> Option<Shield> {
    w.state.player().shield_at(w.state.time)
}

#[test]
fn a_shield_takes_damage_before_hit_points() {
    let mut w = shielded(5);
    let (player, hp) = (w.state.player, w.state.player().hp);
    w.hurt(player, 8, Harm::Barbs(w.state.player), &mut Vec::new());
    assert_eq!(
        (w.state.player().hp, shield(&w)),
        (hp - 3, None),
        "the shield's 5 first, then 3 of the hit points"
    );
}

#[test]
fn a_smaller_shield_does_not_replace_a_larger() {
    let mut w = shielded(5);
    let player = w.state.player;
    let held = shield(&w);
    w.grant_shield(player, 3, w.state.time + Duration::seconds(600));
    assert_eq!(shield(&w), held);
}

#[test]
fn a_shield_is_gone_after_its_time() {
    let mut w = shielded(5);
    w.state.time += Duration::seconds(60);
    assert_eq!(shield(&w), None);
}

#[test]
fn a_shield_is_kept_in_the_save() {
    let w = shielded(5);
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content.clone()).expect("loads");
    assert!(shield(&loaded).is_some());
    assert_eq!(shield(&loaded), shield(&w));
}

#[test]
fn a_shield_never_saves_its_bearer_from_turning_to_stone() {
    let mut w = shielded(1);
    let player = w.state.player;
    let stiffening = w.content().status_id("stiffening").expect("stiffening");
    let max = w.content().status(stiffening).max;
    w.afflict(player, stiffening, max, None, &mut Vec::new());
    assert_eq!(w.death().map(|d| d.of), Some(Some(stiffening)));
}
