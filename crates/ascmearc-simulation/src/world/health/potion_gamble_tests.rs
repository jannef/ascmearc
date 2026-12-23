//! The gambles (the potions wave 2 design §4.3): a `gamble` draught draws one
//! outcome of its `data/outcomes/` table, as a healing spring's drink does; the draught of
//! chance, troll's blood, and the brewer's blunder; the outcome effects they brought (a list of
//! statuses, `drain_stat`); the loader's checks.

use super::potion_tests::{drink_loads, drinks_refused, odd_potion};
use crate::content::OutcomeKind;
use crate::stats::Stat;
use crate::test_support::{Scene, replays_and_saves, rig, run, said, scene, severity};
use crate::world::*;

/// A lit hall, the player at `@` carrying `pack`.
fn hall(pack: &str) -> Scene {
    scene("##########\n#@.......#\n#........#\n#........#\n##########")
        .start(&format!("carry = {pack}"))
        .seed(7)
}

fn world(pack: &str) -> World {
    hall(pack).world()
}

/// A fixture gamble, `odd`, drawing from the table `odd` (`table`'s text).
fn fixture(table: &str) -> World {
    let potion = odd_potion("kind = \"gamble\"\noutcomes = \"odd\"");
    hall("[\"odd\", \"odd\", \"odd\", \"potion_of_restoration\"]")
        .file("data/objects/odd.toml", &potion)
        .file("data/outcomes/odd.toml", table)
        .world()
}

#[test]
fn trolls_blood_lends_renewing_and_poisons_at_once() {
    let mut w = world("[\"trolls_blood\"]");
    let out = run(&mut w, "eat:a");
    assert!(out[0].took_turn);
    assert_eq!(severity(&w, w.state.player, "renewing"), Some(3));
    assert_eq!(severity(&w, w.state.player, "poisoned"), Some(2));
    let lines = said(&w);
    assert!(
        lines.iter().any(|m| m == "It is a vial of troll's blood."),
        "{lines:?}"
    );
    assert!(
        (lines.iter())
            .any(|m| m == "Your flesh begins to knit, but the blood sits ill in your stomach."),
        "{lines:?}"
    );
    // The outcome's line tells it, not the statuses' own start lines.
    assert!(!lines.iter().any(|m| m == "You feel sick."), "{lines:?}");
    assert_eq!(w.state.player().rare().stat_marks[Stat::Toughness], 15);
    assert!(w.state.player().inventory.is_empty());
}

#[test]
fn a_draught_of_chance_falls_as_its_draw_does() {
    let falls = |kind: OutcomeKind| {
        let mut w = world("[\"draught_of_chance\"]");
        let table = w
            .content
            .outcomes()
            .get("draught_of_chance")
            .expect("table");
        let kinds: Vec<_> = OutcomeKind::ALL.into_iter().zip(table.kinds).collect();
        let lines: Vec<_> = table.of(kind).flat_map(|o| o.messages.clone()).collect();
        rig(&mut w, "outcome/kind/player", |r| {
            r.weighted(&kinds, |&(_, weight)| weight).map(|k| k.0) == Some(kind)
        });
        run(&mut w, "eat:a");
        assert!(w.state.player().inventory.is_empty(), "{kind:?}: drunk");
        let said = said(&w);
        assert!(lines.iter().any(|m| said.contains(m)), "{kind:?}: {said:?}");
    };
    [OutcomeKind::Boon, OutcomeKind::Nothing, OutcomeKind::Bane]
        .into_iter()
        .for_each(falls);
}

#[test]
fn gambles_replay_and_are_saved() {
    let w = world("[\"draught_of_chance*3\", \"trolls_blood\"]");
    let (w, _) = replays_and_saves(w, "eat:a eat:a eat:a eat:a");
    assert!(w.state.player().inventory.is_empty(), "all drunk");
}

#[test]
fn a_drain_stat_outcome_drains_for_good_and_restoration_gives_it_back() {
    let mut w = fixture(
        "kinds = { bane = 1 }\nexhaust = 0\n\n[[outcome]]\nkind = \"bane\"\ntier = \"minor\"\n\
         id = \"sapped\"\nweight = 1\neffect = { drain_stat = { stat = \"strength\", points = 1 } }\n\
         message = \"Sapped.\"\notherwise = \"Spared.\"\n",
    );
    let before = w.state.player().stats.score(Stat::Strength);
    run(&mut w, "eat:a");
    let me = w.state.player();
    assert_eq!(me.stats.score(Stat::Strength), before - 1);
    assert_eq!(me.rare().drained[Stat::Strength], 1);
    assert_eq!(said(&w).last().map(String::as_str), Some("Sapped."));
    // The potion of restoration (the last stack) gives it back.
    let letter = crate::action::position_text(w.state.player().inventory.len() - 1);
    run(&mut w, &format!("eat:{letter}"));
    assert_eq!(w.state.player().stats.score(Stat::Strength), before);
    assert_eq!(w.state.player().rare().drained[Stat::Strength], 0);
    // At the drain's floor nothing is lost, and the `otherwise` line is said instead.
    w.edit_player().stats.drain(Stat::Strength, 30, 0);
    let floor = w.state.player().stats.score(Stat::Strength);
    run(&mut w, "eat:a");
    assert_eq!(w.state.player().stats.score(Stat::Strength), floor);
    assert_eq!(said(&w).last().map(String::as_str), Some("Spared."));
    assert!(!said(&w).iter().rev().take(1).any(|m| m == "Sapped."));
}

#[test]
fn a_gamble_names_a_table_that_exists_and_nothing_else_names_one() {
    let gamble = "kind = \"gamble\"\noutcomes = ";
    drink_loads(&format!("{gamble}\"spring\""));
    drinks_refused(&[
        ("kind = \"gamble\"", "names its `outcomes`"),
        (
            &format!("{gamble}\"nonesuch\""),
            "no outcome table `nonesuch`",
        ),
        (
            &format!("{gamble}\"spring\"\nstatus = \"poisoned\""),
            "has no `status`",
        ),
        (
            "kind = \"restore\"\noutcomes = \"spring\"",
            "has no `outcomes`",
        ),
    ]);
}
