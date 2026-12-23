//! The halflings' Second breakfast (`data/talents/second_breakfast.toml`): given at creation,
//! Bloated never slows them, they hold twice the nutrition before overeating (the states' bands
//! as they are), and digesting while Bloated trains their stats, the same however the time is
//! cut, and in a replay.

use crate::action::Meal;
use crate::character::CharacterSpec;
use crate::hunger::Hunger;
use crate::stats::{PerStat, Stat};
use crate::test_support::{
    Scene, nutrition, replays_and_saves, run, scene, set_nutrition, times_said,
};
use crate::world::*;

/// A pantry, rations underfoot and nothing else about.
fn pantry() -> Scene {
    scene("#######\n#@....#\n#######")
        .level("ambient = [200, 200, 200, 0]")
        .legend('@', "objects = [\"ration*9\"]")
}

fn as_character(content: &Arc<Content>, spec: &str) -> World {
    let spec: CharacterSpec = spec.parse().expect("a character");
    World::with_character(content.clone(), "scene", None, Some(&spec)).expect("world")
}

const HALFLING: &str = "halfling,thief";
const HUMAN: &str = "human,thief";

fn hunger(w: &World) -> Hunger {
    w.perception().own_hunger().expect("the player hungers")
}

fn marks(w: &World) -> PerStat<i32> {
    w.state.player().rare().stat_marks
}

fn total(w: &World) -> i32 {
    Stat::ALL.iter().map(|&s| marks(w)[s]).sum()
}

/// `seconds` of time pass for the player alone, at once.
fn pass(w: &mut World, seconds: u64) {
    let (player, start) = (w.state.player, w.state.time);
    w.pass_time(std::iter::once(player), start, seconds, &mut Vec::new());
}

#[test]
fn halflings_are_given_second_breakfast_and_others_are_not() {
    let content = pantry().content();
    assert!(
        as_character(&content, HALFLING)
            .state
            .player()
            .rare()
            .talents
            .has("second_breakfast")
    );
    assert!(
        !as_character(&content, HUMAN)
            .state
            .player()
            .rare()
            .talents
            .has("second_breakfast")
    );
}

#[test]
fn bloated_never_slows_a_halfling() {
    let content = pantry().content();
    // Four waits Bloated against four Satiated: the same for a halfling, ×1.25 for a human.
    let waits = |spec: &str, n: i32| {
        let mut w = as_character(&content, spec);
        set_nutrition(&mut w, n);
        let outs = run(&mut w, "wait*4");
        outs.iter().map(|o| o.elapsed.as_seconds()).sum::<u64>()
    };
    assert_eq!(waits(HALFLING, 6000), waits(HALFLING, 5000));
    assert!(waits(HUMAN, 6000) > waits(HUMAN, 5000));
}

/// A ration (1500) eaten by a `spec` at `fed`, overeating sure to come back up or never: whether
/// it did, and the nutrition after.
fn ate_at(spec: &str, fed: i32, vomits: bool) -> (bool, i32) {
    let vomit = if vomits { "vomit = 100" } else { "vomit = 0" };
    let content = pantry().edit("hunger", "vomit = 50", vomit).content();
    let mut w = as_character(&content, spec);
    set_nutrition(&mut w, fed);
    w.apply(&Action::Eat(Meal::Floor(0)));
    (times_said(&w, "You vomit!") > 0, nutrition(&w))
}

/// Up to 13 000, twice the data's 6500: a halfling eats on where a human vomits.
#[test]
fn a_halfling_holds_twice_as_much() {
    assert!(ate_at(HUMAN, 6000, true).0);
    assert_eq!(ate_at(HALFLING, 6000, true), (false, 7500));
    assert_eq!(ate_at(HALFLING, 11_500, true), (false, 13_000));
    assert!(ate_at(HALFLING, 11_501, true).0);
}

#[test]
fn what_does_not_fit_a_halfling_is_lost_at_the_doubled_most() {
    assert_eq!(ate_at(HALFLING, 12_000, false), (false, 13_000));
}

/// The bands are everyone's.
#[test]
fn a_halfling_is_bloated_and_satiated_where_anyone_is() {
    let mut w = as_character(&pantry().content(), HALFLING);
    let states = w.content().hunger().states;
    for (n, state) in [
        (13_000, Hunger::Bloated),
        (states.bloated, Hunger::Bloated),
        (states.bloated - 1, Hunger::Satiated),
        (states.satiated, Hunger::Satiated),
        (states.satiated - 1, Hunger::NotHungry),
    ] {
        set_nutrition(&mut w, n);
        assert_eq!(hunger(&w), state, "{n}");
    }
}

/// Eight hours Bloated burn at this halfling's pace: its body's, doubled by Second breakfast
/// (less 15 % for the Wood year's Evergreen), a point a minute at 100.
#[test]
fn a_bloated_halfling_digests_eight_hours_at_its_pace() {
    let content = pantry().content();
    let mut w = as_character(&content, HALFLING);
    set_nutrition(&mut w, 13_000);
    let percent = w.state.player().talent_mods(&content).hunger.hunger_percent;
    assert_eq!(
        w.hunger_percent(),
        crate::test_support::pace_with(&w, percent)
    );
    pass(&mut w, 8 * 3600);
    let burned = 8 * 3600 * u64::from(w.hunger_percent()) / 6000;
    assert_eq!(nutrition(&w), 13_000 - burned as i32);
}

/// `spec` with `nutrition_at` after eight hours: the marks gained by each stat (a halfling's
/// count once: no `marks_percent`), and the nutrition left.
fn eight_hours_sure(spec: &str, nutrition_at: i32) -> (PerStat<i32>, i32) {
    // Every `bloated` rule's chance sure, so each use is a mark to each stat.
    let sure = pantry().edit(
        "stats",
        "on = \"bloated\"\nchance = 5",
        "on = \"bloated\"\nchance = 100",
    );
    let mut w = as_character(&sure.content(), spec);
    set_nutrition(&mut w, nutrition_at);
    let before = marks(&w);
    pass(&mut w, 8 * 3600);
    let mut gained = marks(&w);
    for stat in Stat::ALL {
        gained[stat] -= before[stat];
    }
    (gained, nutrition(&w))
}

/// Every multiple of ten points passed on the way down is one `bloated` use.
#[test]
fn every_ten_points_a_bloated_halfling_digests_is_a_use() {
    let (gained, left) = eight_hours_sure(HALFLING, 13_000);
    let uses = 13_000 / 10 - left / 10;
    assert!(uses > 0, "{left}");
    for stat in Stat::ALL {
        assert_eq!(gained[stat], uses, "{stat:?}");
    }
}

#[test]
fn a_halfling_not_bloated_trains_nothing_by_it() {
    let (gained, _) = eight_hours_sure(HALFLING, 5000);
    assert_eq!(gained, PerStat::splat(0));
}

#[test]
fn a_bloated_human_trains_nothing_by_it() {
    let (gained, _) = eight_hours_sure(HUMAN, 13_000);
    assert_eq!(gained, PerStat::splat(0));
}

#[test]
fn bloated_training_does_not_depend_on_how_time_is_cut() {
    let content = pantry().content();
    let fed = || {
        let mut w = as_character(&content, HALFLING);
        set_nutrition(&mut w, 13_000);
        w
    };
    let (mut at_once, mut cut) = (fed(), fed());
    let (player, start) = (at_once.state.player, at_once.state.time);
    let seconds = 3 * 3600;
    at_once.pass_time(std::iter::once(player), start, seconds, &mut Vec::new());
    for s in 0..seconds / 8 {
        cut.pass_time(
            std::iter::once(player),
            start + Duration::seconds(s * 8),
            8,
            &mut Vec::new(),
        );
    }
    assert!(total(&at_once) > total(&fed()));
    assert_eq!(
        cut.state.player().rare().satiation,
        at_once.state.player().rare().satiation
    );
    assert_eq!(marks(&cut), marks(&at_once));
}

#[test]
fn a_halfling_eating_and_resting_bloated_replays() {
    let w = pantry().character(HALFLING).world();
    let actions = "eat:floor:a eat:floor:a eat:floor:a eat:floor:a eat:floor:a rest:6h wait";
    let (w, _) = replays_and_saves(w, actions);
    assert_eq!(hunger(&w), Hunger::Bloated);
}
