//! Lay on hands (`class_ability.rs`, the faith design §4, #3116): it spends all the mana held,
//! heals by it, and is refused without any.

use super::class_active_tests::world;
use crate::test_support::{last, run};
use crate::world::*;

/// A paladin at 1 hit point holding `mana`.
fn hurt_with(mana: i32) -> World {
    let mut w = world("paladin");
    w.player_mut().hp = 1;
    w.player_mut().mana = mana;
    w
}

/// The hit points a paladin at 1 gets back laying on hands with `mana` held.
fn healed(mana: i32) -> i32 {
    let mut w = hurt_with(mana);
    run(&mut w, "use:lay_on_hands");
    w.state.player().hp - 1
}

#[test]
fn lay_on_hands_spends_all_the_mana_held() {
    let mut w = hurt_with(3);
    run(&mut w, "use:lay_on_hands");
    assert_eq!(w.state.player().mana, 0);
}

#[test]
fn lay_on_hands_heals_more_for_more_mana() {
    let one = healed(1);
    assert!(one > 0, "a point heals");
    assert_eq!(healed(3), 3 * one, "by the mana spent");
}

#[test]
fn lay_on_hands_is_refused_without_mana() {
    let mut w = hurt_with(0);
    let turn = w.state.turn;
    run(&mut w, "use:lay_on_hands");
    assert_eq!(last(&w), "You have too little mana.");
    assert_eq!(
        (w.state.turn, w.state.player().hp),
        (turn, 1),
        "no time, no healing"
    );
}
