//! Elixirs (`world/health/elixir.rs`): drunk through the Consume action (`eat:`),
//! the stat +1 for good and its potential +1d2, the hit points and mana that follow, the marks
//! of the `elixir` use, Quick study of the body, and where elixirs come from.

use super::potion_tests::{drink_loads, drinks_refused};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{run, said, scene};
use crate::world::*;

/// The six elixirs, by id, with the stat each raises.
const ELIXIRS: &[(&str, Stat)] = &[
    ("elixir_of_might", Stat::Strength),
    ("elixir_of_grace", Stat::Dexterity),
    ("elixir_of_vigour", Stat::Toughness),
    ("elixir_of_wit", Stat::Intelligence),
    ("elixir_of_will", Stat::Willpower),
    ("elixir_of_presence", Stat::Presence),
];

/// A lit hall with the player carrying `pack` (a scenario's `carry`), every stat 11 with a
/// potential of `potential`.
fn world_with(pack: &str, potential: u8) -> World {
    let mut w = scene("######\n#@...#\n######")
        .start(&format!("carry = {pack}"))
        .seed(7)
        .world();
    w.edit_player().stats = Stats::new(PerStat::splat(11), PerStat::splat(potential));
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    w
}

fn world(pack: &str) -> World {
    world_with(pack, 11)
}

fn stat(w: &World, stat: Stat) -> (u8, u8) {
    let stats = &w.state.player().stats;
    (stats.score(stat), stats.potential(stat))
}

/// The elixir of might drunk with its potential's roll (`elixir/player`, its 1d2) rigged to
/// `rolled`: the world after, and the time before.
fn drunk(rolled: i32) -> (World, GameTime) {
    drunk_at(11, rolled)
}

/// [`drunk`] by one whose every potential is `potential`.
fn drunk_at(potential: u8, rolled: i32) -> (World, GameTime) {
    let mut w = world_with("[\"elixir_of_might\"]", potential);
    crate::test_support::rig(&mut w, "elixir/player", |r| {
        crate::dice::Dice::of(1, 2).roll(r) == rolled
    });
    let before = w.state.time;
    run(&mut w, "eat:a");
    (w, before)
}

#[test]
fn an_elixir_takes_a_turn_and_is_used_up() {
    let (w, before) = drunk(1);
    assert!(w.state.time > before, "a turn passed");
    assert!(w.state.player().inventory.is_empty());
}

#[test]
fn an_elixir_raises_its_stat_by_one() {
    let (w, _) = drunk(1);
    assert_eq!(stat(&w, Stat::Strength).0, 12);
}

#[test]
fn an_elixir_rolled_one_raises_the_potential_by_one() {
    let (w, _) = drunk(1);
    assert_eq!(stat(&w, Stat::Strength).1, 13);
    assert!(said(&w).iter().any(|m| m == "You feel stronger."));
}

#[test]
fn an_elixir_rolled_two_raises_the_potential_by_two_and_says_so() {
    let (w, _) = drunk(2);
    assert_eq!(stat(&w, Stat::Strength).1, 14);
    let widened = "You feel stronger, and that you could be stronger yet.";
    assert!(said(&w).iter().any(|m| m == widened), "{:?}", said(&w));
}

#[test]
fn an_elixir_leaves_the_other_stats() {
    let (w, _) = drunk(2);
    assert_eq!(stat(&w, Stat::Dexterity), (11, 11));
}

/// Room above the score: the score rises within it, and the roll alone widens the potential. (At
/// its potential, the score lifts it first: the elixirs above, 11 of 11.)
#[test]
fn a_potential_above_the_score_is_widened_by_the_roll_alone() {
    let (w, _) = drunk_at(15, 1);
    assert_eq!(stat(&w, Stat::Strength), (12, 16));
}

#[test]
fn hit_points_follow_a_toughness_elixir_and_mana_an_intelligence_one() {
    let mut w = world("[\"elixir_of_vigour\", \"elixir_of_wit\"]");
    let (hp, max) = (w.state.player().hp, w.state.player().max_hp());
    run(&mut w, "eat:a");
    let grown = w.state.player().max_hp() - max;
    assert!(grown > 0, "Toughness 11 to 12 raises the modifier");
    assert_eq!(
        w.state.player().hp,
        hp + grown,
        "the new hit points come at once"
    );
    let mana = w.state.player().max_mana();
    run(&mut w, "eat:a");
    assert!(w.state.player().max_mana() > mana);
}

#[test]
fn an_elixir_gives_sixty_marks() {
    let mut w = world("[\"elixir_of_grace\"]");
    run(&mut w, "eat:a");
    assert_eq!(w.state.player().rare().stat_marks[Stat::Dexterity], 60);
    assert_eq!(w.state.player().rare().stat_marks[Stat::Strength], 0);
}

#[test]
fn every_elixir_raises_its_own_stat_and_says_so_in_words() {
    for &(id, raised) in ELIXIRS {
        let mut w = world(&format!("[\"{id}\"]"));
        run(&mut w, "eat:a");
        for s in Stat::ALL {
            let want = if s == raised { 12 } else { 11 };
            assert_eq!(stat(&w, s).0, want, "{id}: {s:?}");
        }
        let feel = format!(
            "You feel {}",
            w.content.english_word(raised.comparative(), "bare")
        );
        assert!(said(&w).iter().any(|m| m.starts_with(&feel)), "{id}");
    }
}

#[test]
fn an_unknown_elixir_is_a_gold_potion_and_a_known_one_says_what_it_does_in_words() {
    let mut w = world("[\"elixir_of_might*2\"]");
    let describe = |w: &World| -> Vec<String> {
        let stack = &w.state.player().inventory[0];
        (crate::magic::describe::appraised(stack, w.lore(), Default::default()))
            .into_iter()
            .map(|l| l.english(w.content()))
            .collect()
    };
    let stack = w.state.player().inventory[0].clone();
    assert!(w.lore().describe(&stack).ends_with("gold potions"));
    assert!(
        describe(&w)
            .iter()
            .any(|l| l == "You do not know what this potion does.")
    );
    run(&mut w, "eat:a");
    assert!(said(&w).iter().any(|m| m == "It is an elixir of might."));
    let lines = describe(&w);
    assert!(
        lines.iter().any(|l| l == "Makes you stronger for good"),
        "{lines:?}"
    );
    assert!(!lines.join(" ").contains("1d2"), "never the dice");
}

#[test]
fn an_elixir_at_the_top_of_the_scores_says_no_different() {
    let mut w = world("[\"elixir_of_might\"]");
    let top = *crate::stats::SCORES.end();
    w.edit_player().stats = Stats::new(PerStat::splat(top), PerStat::splat(top));
    run(&mut w, "eat:a");
    assert_eq!(stat(&w, Stat::Strength), (top, top));
    assert!(said(&w).iter().any(|m| m == "You feel no different."));
}

#[test]
fn an_old_altar_may_leave_an_elixir() {
    let w = world("[]");
    let table = w.content.outcomes().get("dead_altar").expect("table");
    let elixir = (table.outcomes.iter())
        .find(|o| o.id == "elixir")
        .expect("the elixir outcome");
    let named = format!("{:?}", elixir.effect);
    for &(id, _) in ELIXIRS {
        let object = w.content.object_id(id).expect("elixir");
        assert!(named.contains(&format!("{object:?}")), "{id}: {named}");
    }
}

#[test]
fn content_refuses_an_elixir_without_a_stat_or_with_another_kinds_fields() {
    let might = "kind = \"elixir\"\nstat = \"strength\"";
    drink_loads(&format!("{might}\npotential = \"1d2\""));
    // Points and potential are the author's: a roll below 0 lifts nothing.
    drink_loads(&format!("{might}\npotential = \"1d2-3\"\npoints = 9"));
    let luck = "kind = \"elixir\"\nstat = \"luck\"\npotential = \"1d2\"";
    drinks_refused(&[
        ("kind = \"elixir\"\npotential = \"1d2\"", "names its `stat`"),
        (luck, "no stat `luck`"),
        (might, "needs `potential`"),
        (
            &format!("{might}\npotential = \"1d2\"\ndice = \"1d4\""),
            "has no `dice`",
        ),
        (
            "kind = \"mana\"\ndice = \"1d4\"\nstat = \"strength\"",
            "has no `stat`",
        ),
    ]);
}
