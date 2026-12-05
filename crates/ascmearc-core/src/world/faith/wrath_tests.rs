//! Divine wrath (`world/faith/wrath.rs`; the design `docs/design/prayer-streamlined.md` §2.5):
//! the fourth quick prayer answered at its usual price and then one roll of the god's wrath, its
//! tier by the strain after the prayer, its draw keyed by the run's count, and the same in a save
//! and a second run.

use super::pray::Strain;
use super::pray_tests::{devout, piety};
use crate::content::{OutcomeDef, OutcomeTier};
use crate::test_support::{CONTENT as BUILTIN, draws, peek, run, said};
use crate::world::magic::caster_tests::world_with;
use crate::world::*;

/// A human priest at a piety of 1000, hard to kill, hurt (something to pray for), with `strain` found.
fn tired_priest(strain: u16) -> World {
    let mut w = world_with(BUILTIN.clone(), "priest");
    w.player_mut().hp_base = 1000;
    devout(&mut w, 1000);
    hurt(&mut w);
    let at = w.state.time;
    w.state.progress.prayer = Some(Strain {
        value: strain,
        at,
        pace: None,
    });
    w
}

fn hurt(w: &mut World) {
    let max = w.state.player().max_hp(w.content());
    w.player_mut().hp = max / 2;
}

/// The rows of the wrath table in `tier`.
fn rows(w: &World, tier: OutcomeTier) -> Vec<OutcomeDef> {
    let table = w.content().divine_wrath().expect("the wrath table");
    (table.outcomes.iter())
        .filter(|o| o.tier == tier)
        .cloned()
        .collect()
}

/// The outcome of `tier` the next wrath roll of `w` draws (mirrored from its stream).
fn next_wrath(w: &World, tier: OutcomeTier) -> OutcomeDef {
    let rows = rows(w, tier);
    let n = w.state.progress.wrath;
    let mut mirror = peek(w, &format!("wrath/weary/{n}"));
    (mirror.weighted(&rows, |o| o.weight))
        .expect("a row")
        .clone()
}

/// Whether the log says a line of `outcome` (its message, or what it says when it found nothing).
fn befell(w: &World, outcome: &OutcomeDef) -> bool {
    let lines = said(w);
    (outcome.messages.iter().chain(&outcome.otherwise)).any(|m| lines.iter().any(|l| l == m))
}

/// A devout priest (piety 1000, hard to kill) after three quick prayers, hurt again, about to
/// pray a fourth time: the world, its piety then, and the wrath outcome that prayer's roll draws
/// (mirrored from its stream, in the tier of the strain it leaves).
fn before_the_fourth() -> (World, i32, OutcomeDef) {
    let mut w = world_with(BUILTIN.clone(), "priest");
    w.player_mut().hp_base = 1000;
    devout(&mut w, 1000);
    for _ in 0..3 {
        hurt(&mut w);
        run(&mut w, "pray");
    }
    assert_eq!(w.state.progress.wrath, 0, "three are free of wrath");
    let found = w.strain_now();
    assert!(found > 200, "{found}");
    let tier = BUILTIN.prayer().expect("rules").wrath.tier(found + 100);
    let outcome = next_wrath(&w, tier);
    hurt(&mut w);
    let before = piety(&w);
    (w, before, outcome)
}

#[test]
fn the_fourth_quick_prayer_is_answered_first() {
    let (mut w, _, outcome) = before_the_fourth();
    run(&mut w, "pray");
    let me = w.state.player();
    assert!(
        outcome.effect.smite.is_some() || me.hp == me.max_hp(w.content()),
        "answered first"
    );
}

#[test]
fn the_fourth_quick_prayer_costs_the_usual_price() {
    let (mut w, before, _) = before_the_fourth();
    let usual = (1000 - before) / 3;
    run(&mut w, "pray");
    assert_eq!(before - piety(&w), usual);
}

#[test]
fn the_fourth_quick_prayer_rolls_the_wrath_once() {
    let (mut w, _, _) = before_the_fourth();
    let rng = draws(&w);
    run(&mut w, "pray");
    assert_eq!(w.state.progress.wrath, 1, "one roll");
    assert!(draws(&w) > rng, "the roll draws");
}

#[test]
fn the_fourth_quick_prayer_says_it_asked_too_much() {
    let (mut w, _, _) = before_the_fourth();
    run(&mut w, "pray");
    assert!(said(&w).iter().any(|l| l == "You have asked too much."));
}

#[test]
fn the_wrath_of_the_fourth_is_the_outcome_its_tier_draws() {
    let (mut w, _, outcome) = before_the_fourth();
    run(&mut w, "pray");
    assert!(befell(&w, &outcome), "{}: {:?}", outcome.id, said(&w));
}

#[test]
fn the_strain_after_the_prayer_picks_the_tier() {
    // Found 300 → 400 after: minor; 301 → 401: moderate; 500 → 600: moderate; 501 → 601: great.
    for (found, tier) in [
        (300, OutcomeTier::Minor),
        (301, OutcomeTier::Moderate),
        (500, OutcomeTier::Moderate),
        (501, OutcomeTier::Great),
    ] {
        let mut w = tired_priest(found);
        let outcome = next_wrath(&w, tier);
        run(&mut w, "pray");
        assert_eq!(w.strain_now(), found + 100);
        assert_eq!(w.state.progress.wrath, 1);
        assert!(
            befell(&w, &outcome),
            "{found}: {} {:?}",
            outcome.id,
            said(&w)
        );
        for other in OutcomeTier::ALL.into_iter().filter(|&t| t != tier) {
            for row in rows(&w, other) {
                let only_there = !rows(&w, tier).iter().any(|o| o.messages == row.messages);
                assert!(!(only_there && befell(&w, &row)), "{found}: {}", row.id);
            }
        }
    }
}

#[test]
fn a_prayer_at_the_patience_brings_none_and_an_unheard_one_rolls_nothing() {
    // Found 200: not above the patience.
    let mut w = tired_priest(200);
    let rng = draws(&w);
    run(&mut w, "pray");
    assert_eq!((w.state.progress.wrath, draws(&w)), (0, rng));
    // Found 500 but unheard: no strain, no roll.
    let mut w = tired_priest(500);
    devout(&mut w, -1);
    let rng = draws(&w);
    run(&mut w, "pray");
    assert_eq!((w.state.progress.wrath, draws(&w)), (0, rng));
    assert_eq!(w.strain_now(), 500);
}

#[test]
fn the_rolls_are_counted_keyed_and_the_same_in_a_save_and_a_second_run() {
    let pray_on = |w: &mut World| {
        for _ in 0..6 {
            hurt(w);
            run(w, "pray");
        }
    };
    let mut w = tired_priest(300);
    let mut again = tired_priest(300);
    pray_on(&mut w);
    pray_on(&mut again);
    assert_eq!(w.state.progress.wrath, 6);
    assert_eq!(w.state_hash(), again.state_hash());
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, BUILTIN.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(loaded.state.progress.wrath, 6);
}
