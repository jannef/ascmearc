//! Lay on hands (`class_ability.rs`, the faith design §4, #3116): it spends all the mana held,
//! heals by it, and is refused without any.

use super::class_active_tests::world;
use crate::test_support::{last, plain_marks, rigged_stream, run};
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

/// The marks of the paladin's Spellcraft after laying on hands with 3 mana, its 25 % draw for a
/// spend of mana rigged to win (the training stream's second draw, after Willpower's 30 % for the
/// `cast` use).
#[test]
fn lay_on_hands_trains_as_mana_spent() {
    let mut w = hurt_with(3);
    plain_marks(&mut w);
    let spellcraft = w.content().skill_id("spellcraft").expect("spellcraft");
    let player = w.state.player;
    let mut edit = w.edit_actor(player).expect("player");
    let skills = &mut edit.skills;
    let trained: Vec<_> = (skills.iter())
        .map(|(s, t)| {
            (
                s,
                if s == spellcraft {
                    crate::skills::Trained { marks: 0, ..t }
                } else {
                    t
                },
            )
        })
        .collect();
    *skills = trained.into_iter().collect();
    drop(edit);
    w.state.training = rigged_stream("training", |r| {
        r.chance(30);
        r.chance(25)
    });
    run(&mut w, "use:lay_on_hands");
    let marks = w.state.player().skills.get(spellcraft).map(|t| t.marks);
    assert_eq!(marks, Some(1), "a spend of mana marks Spellcraft");
}

/// A paladin a hit point short of the maximum lays on hands with 3 mana: all but that point of
/// the healing becomes a shield for Lay on hands' own time.
#[test]
fn lay_on_hands_overheal_becomes_a_shield() {
    let mut w = world("paladin");
    let content = w.content.clone();
    let max = w.state.player().max_hp();
    w.player_mut().hp = max - 1;
    w.player_mut().mana = 3;
    let mods = w.state.player().talent_mods(&content);
    let hands = mods.faith.lay_on_hands.expect("a paladin lays on hands");
    let now = w.state.time;
    run(&mut w, "use:lay_on_hands");
    let shield = w.state.player().rare().shield.expect("a shield");
    let until = now + crate::time::Duration::seconds(u64::from(hands.shield_seconds));
    assert_eq!(
        (shield.hp, shield.until),
        (3 * i32::from(hands.heal_per_mana) - 1, until)
    );
}
