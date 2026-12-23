//! Divine wrath (`world/faith/wrath.rs`):
//! the fourth quick prayer answered at its usual price and then one roll of the god's wrath, its
//! tier by the strain after the prayer, its draw keyed by the run's count, which a save keeps.

use super::test_chapel::{befell, devout, healed, hurt, next_wrath, piety, strained};
use crate::content::{OutcomeDef, OutcomeTier};
use crate::test_support::{
    CONTENT as BUILTIN, draws, replays_and_saves, rig, run, said, scene, showcase_caster,
};
use crate::world::*;

/// A human priest at a piety of 1000, hard to kill, hurt (something to pray for), with `strain` found.
fn tired_priest(strain: u16) -> World {
    let mut w = showcase_caster(BUILTIN.clone(), "priest");
    w.edit_player().hp_base = 1000;
    devout(&mut w, 1000);
    hurt(&mut w);
    strained(&mut w, strain);
    w
}

/// The rows of the wrath table in `tier`.
fn rows(w: &World, tier: OutcomeTier) -> Vec<OutcomeDef> {
    let table = w.content().divine_wrath().expect("the wrath table");
    (table.outcomes.iter())
        .filter(|o| o.tier == tier)
        .cloned()
        .collect()
}

/// A devout priest (piety 1000, hard to kill) after three quick prayers, hurt again, about to
/// pray a fourth time: the world, its piety then, and the wrath outcome that prayer's roll draws
/// (mirrored from its stream, in the tier of the strain it leaves).
fn before_the_fourth() -> (World, i32, OutcomeDef) {
    let mut w = showcase_caster(BUILTIN.clone(), "priest");
    w.edit_player().hp_base = 1000;
    devout(&mut w, 1000);
    for _ in 0..3 {
        hurt(&mut w);
        run(&mut w, "pray");
    }
    assert_eq!(w.state.progress.wrath, 0, "three are free of wrath");
    let found = w.strain_now();
    assert!(found > BUILTIN.prayer().patience, "{found}");
    let tier = BUILTIN.prayer().wrath.tier(found + BUILTIN.prayer().strain);
    // An outcome that smites would hide whether the prayer was answered.
    let rows = rows(&w, tier);
    rig(&mut w, "wrath/weary/0", |r| {
        (r.weighted(&rows, |o| o.weight)).is_some_and(|o| o.effect.smite.is_none())
    });
    let outcome = next_wrath(&w, "weary", tier);
    hurt(&mut w);
    let before = piety(&w);
    (w, before, outcome)
}

#[test]
fn the_fourth_quick_prayer_is_answered() {
    let (mut w, _, _) = before_the_fourth();
    run(&mut w, "pray");
    assert!(healed(&w));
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
    let (tiers, strain) = (BUILTIN.prayer().wrath, BUILTIN.prayer().strain);
    for (after, tier) in [
        (tiers.moderate - 1, OutcomeTier::Minor),
        (tiers.moderate, OutcomeTier::Moderate),
        (tiers.great - 1, OutcomeTier::Moderate),
        (tiers.great, OutcomeTier::Great),
    ] {
        let found = after - strain;
        let mut w = tired_priest(found);
        let outcome = next_wrath(&w, "weary", tier);
        run(&mut w, "pray");
        assert_eq!(w.strain_now(), after);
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
    // Not above the patience.
    let mut w = tired_priest(BUILTIN.prayer().patience);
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
fn the_wraths_count_replays_and_saves() {
    let hall = scene("#####\n#.@.#\n#####").start("hp = 1000");
    let prayers = "profess:mynster piety:5000 ".to_string() + &"afflict:poisoned pray ".repeat(6);
    let (_, w) = replays_and_saves(hall.world(), &prayers);
    assert_eq!(w.state.progress.wrath, 3, "three are free of wrath");
}
