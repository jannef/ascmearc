//! Smoking a pipe (`health/pipe.rs`; docs/dev/character.md "Hunger and burden"): the use-tool command on a
//! pipe in the Tool slot; refused with no time for anyone but a halfling and on a belly short of
//! Bloated; an hour's rest that draws the belly down to just above Hungry and gives stat marks;
//! stopped early, the share of it; and the same each time.

use crate::hunger::Hunger;
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::{
    Scene, last_text as last, nutrition, object, outfit, refuses, replays_and_saves, run, scene,
    set_nutrition,
};
use crate::world::*;

/// A quiet room.
fn den() -> Scene {
    scene("#######\n#@....#\n#######").level("ambient = [200, 200, 200, 0]")
}

/// A giant rat comes into view up the passage, close, within a few turns.
fn burrow() -> Scene {
    scene(
        "
#########
#@......#
#####.###
#####.###
#####1###
#########",
    )
    .level("ambient = [200, 200, 200, 0]")
    .legend('1', "creature = \"rat\", route = \"N3 S3\"")
}

/// A `race` thief in `place` with a pipe in the Tool slot, fed to `nutrition`.
fn smoker(place: Scene, race: &str, nutrition: i32) -> World {
    let mut w = place.character(&format!("{race},thief")).seed(5).world();
    let (me, pipe) = (w.state.player, object(&w, "pipe"));
    outfit(&mut w, me, [Stack::one(pipe)]);
    set_nutrition(&mut w, nutrition);
    w
}

fn marks(w: &World) -> i32 {
    Stat::ALL
        .iter()
        .map(|&s| w.state.player().rare().stat_marks[s])
        .sum()
}

/// What a smoke leaves: 360 above Not hungry's least (1440).
const LEAVES: i32 = 1440 + 360;

#[test]
fn a_pipe_wants_a_full_belly_and_a_halfling() {
    // Satiated, not Bloated: refused, no time.
    let mut w = smoker(den(), "halfling", 5000);
    refuses(&mut w, "use_tool", "A pipe wants a full belly first.");
    // Bloated, but a human: refused, no time.
    let mut w = smoker(den(), "human", 6000);
    let coughs = "You cough and splutter: a pipe is a halfling's pleasure.";
    refuses(&mut w, "use_tool", coughs);
    // A lantern in the slot is lit as ever.
    let mut w = smoker(den(), "halfling", 6000);
    let (me, lantern) = (w.state.player, object(&w, "lantern"));
    outfit(&mut w, me, [Stack::one(lantern)]);
    run(&mut w, "use_tool");
    assert_eq!(last(&w), "You light your lantern.");
}

#[test]
fn an_hour_smoked_takes_the_hour_and_says_so() {
    let mut w = smoker(den(), "halfling", 6000);
    let start = w.state.time;
    run(&mut w, "use_tool");
    assert_eq!(w.state.time.since(start).as_seconds(), 3600);
    assert_eq!(
        last(&w),
        "You smoke your pipe to the last of it, and feel wonderfully at ease."
    );
}

#[test]
fn an_hour_smoked_draws_the_belly_down_to_just_above_hungry() {
    let mut w = smoker(den(), "halfling", 6000);
    assert_eq!(w.perception().own_hunger(), Some(Hunger::Bloated));
    run(&mut w, "use_tool");
    assert_eq!(nutrition(&w), LEAVES);
    assert_eq!(w.perception().own_hunger(), Some(Hunger::NotHungry));
}

/// A halfling's fullest belly (Second breakfast's 13000, less a hundred) comes down to the same.
#[test]
fn a_fuller_belly_comes_down_to_the_same() {
    let mut w = smoker(den(), "halfling", 12_900);
    run(&mut w, "use_tool");
    assert_eq!(nutrition(&w), LEAVES);
}

/// Every draw a mark (the chance sure): a belly 6900 points fuller makes 69 draws more, the
/// hour's own burn the same for both.
#[test]
fn a_smoke_draws_once_for_every_hundred_points_it_takes() {
    let sure = den().edit("rules/pipe", "chance = 25", "chance = 100");
    let marks_from = |fed: i32| {
        let mut w = smoker(sure.clone(), "halfling", fed);
        let before = marks(&w);
        run(&mut w, "use_tool");
        marks(&w) - before
    };
    assert_eq!(marks_from(12_900) - marks_from(6000), 69);
}

/// Not Bloated now: no second pipe.
#[test]
fn a_smoked_belly_wants_filling_before_the_next_pipe() {
    let mut w = smoker(den(), "halfling", 6000);
    run(&mut w, "use_tool use_tool");
    assert_eq!(last(&w), "A pipe wants a full belly first.");
}

#[test]
fn a_smoke_stopped_early_takes_its_share() {
    let mut w = smoker(burrow(), "halfling", 6000);
    let start = w.state.time;
    run(&mut w, "use_tool");
    let smoked = w.state.time.since(start).as_seconds();
    assert!(smoked < 3600, "the rat stops it: {smoked}");
    assert!(
        last(&w).contains("you put out your pipe after"),
        "{}",
        last(&w)
    );
    let left = nutrition(&w);
    assert!(left > LEAVES && left < 6000, "{left}");
}

#[test]
fn a_smoke_replays_and_is_saved() {
    let w = den()
        .character("halfling,thief")
        .start("carry = [\"pipe\"]")
        .edit("hunger", "start = 3600", "start = 6000")
        .world();
    let (smoked, _) = replays_and_saves(w, "equip:tool:a use_tool wait");
    assert!(
        nutrition(&smoked) < 5500,
        "smoked: {:?}",
        smoked.messages().last()
    );
}
