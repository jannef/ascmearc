//! Coarse turns while the player rests (`stride.rs`): an idle creature away
//! from a resting player strides at its own pace, a busy one goes slower, one near the player
//! acts turn by turn, and outside a rest nothing changes; the rest's look at who came into view
//! sees what a perception would.

use crate::test_support::{replays_and_saves, run, scene};
use crate::world::*;

// At normal speed, so a creature takes a step a turn, and sight 10.
const CREATURES: &str = r##"
[[creature]]
id = "stride_rat"
name = "giant rat"
glyph = "r"
fg = "#806040"
weight = 1000
base_hp = 500
faction = "vermin"
"##;

/// A hall the player is walled off from, too far away to hear: the rat at (40, 1) walks 30
/// cells east and back (`far`). Nearby: the same with the rat five cells from the player on a
/// short round, within its sight all along.
fn hall(scenario: &str) -> World {
    let (rat, route) = if scenario == "far" {
        (40, "E30 W30")
    } else {
        (6, "E2 W2")
    };
    let row = format!("#@#{}r{}#", ".".repeat(rat - 3), ".".repeat(86 - rat));
    let wall = "#".repeat(row.len());
    let rat = format!("creature = \"stride_rat\", route = \"{route}\"");
    (scene(&format!("{wall}\n{row}\n{wall}")).legend('r', &rat))
        .file("data/creatures/stride.toml", CREATURES)
        .without_hunger()
        .without_stat_training()
        .world()
}

const RAT: ActorId = ActorId(1);

fn rat(world: &World) -> &Actor {
    &world.state.actors[&RAT]
}

#[test]
fn an_idle_creature_away_from_a_resting_player_strides_at_its_own_pace() {
    // A minute's rest: its first action is a whole stride, 20 steps, and it waits them out.
    let mut rested = hall("far");
    rested.rest_until(
        rested.time() + crate::time::Duration::minutes(1),
        &mut Vec::new(),
    );
    let mut waited = hall("far");
    run(&mut waited, "wait*10");
    assert_eq!((rested.turn(), waited.turn()), (10, 10));
    assert_eq!(rat(&rested).pos, Pos::new(60, 1), "a stride at once");
    assert_eq!(
        rat(&waited).pos,
        Pos::new(50, 1),
        "outside a rest, a step a turn"
    );
    // Ten minutes: five strides are a hundred steps, as a hundred turns are.
    let mut rested = hall("far");
    rested.rest_until(
        rested.time() + crate::time::Duration::minutes(10),
        &mut Vec::new(),
    );
    let mut waited = hall("far");
    run(&mut waited, "wait*100");
    assert_eq!(rested.state().actors[&RAT], waited.state().actors[&RAT]);
}

#[test]
fn a_busy_creature_away_from_a_resting_player_goes_slower() {
    // Off to look into a noise far east of it: off its routine, it steps as usual, at twenty
    // times the price.
    let busy = |w: &mut World| {
        let rat = w.state.actors.get_mut(&RAT).expect("the rat");
        rat.mind.noise = Some(Pos::new(85, 1));
        rat.mind.post = Some(rat.pos);
    };
    let mut rested = hall("far");
    busy(&mut rested);
    rested.rest_until(
        rested.time() + crate::time::Duration::minutes(1),
        &mut Vec::new(),
    );
    let mut waited = hall("far");
    busy(&mut waited);
    run(&mut waited, "wait*10");
    assert_eq!(rat(&rested).pos, Pos::new(41, 1));
    assert_eq!(rat(&waited).pos, Pos::new(50, 1));
}

#[test]
fn near_the_player_a_rest_goes_turn_by_turn() {
    // Within its sight of the player (who is walled off), the rat takes every turn as if the
    // player waited.
    let mut rested = hall("near");
    rested.apply_halted(&Action::Rest, 2);
    let turns = rested.turn();
    let mut waited = hall("near");
    run(&mut waited, &format!("wait*{turns}"));
    assert_eq!(rested.state().actors, waited.state().actors);
}

#[test]
fn one_on_its_way_to_the_player_comes_at_its_own_pace() {
    // Its post beside the player, on the other side of the wall.
    let coming = || {
        let mut w = hall("far");
        w.state.actors.get_mut(&RAT).expect("the rat").mind.post = Some(Pos::new(3, 1));
        w
    };
    let mut rested = coming();
    rested.rest_until(
        rested.time() + crate::time::Duration::minutes(1),
        &mut Vec::new(),
    );
    let mut waited = coming();
    run(&mut waited, "wait*10");
    assert_eq!(rat(&waited).pos, Pos::new(30, 1));
    assert_eq!(rat(&rested).pos, rat(&waited).pos);
}

#[test]
fn whoever_took_coarse_turns_is_ready_to_act_once_the_rest_stops() {
    // A sleeper and an ally beside the player pay for a stride's waits at once.
    let mut w = scene("#####\n#@r.#\n#...#\n#####")
        .legend('r', "creature = \"stride_rat\"")
        .file("data/creatures/stride.toml", CREATURES)
        .world();
    let asleep = w.content.status_id("asleep").expect("asleep");
    w.afflict(RAT, asleep, 1, None, &mut Vec::new());
    run(&mut w, "ally:wolf");
    w.rest_until(w.time() + Duration::seconds(6), &mut Vec::new());
    let owed: Vec<i64> = (w.state.actors.values())
        .filter(|a| a.id != w.state.player)
        .map(|a| -a.energy - w.price_of(a.id, crate::content::ActionKind::Wait))
        .collect();
    assert_eq!(owed.len(), 2);
    assert!(owed.iter().all(|&o| o <= 0), "beyond a wait: {owed:?}");
}

#[test]
fn coarse_turns_replay() {
    replays_and_saves(hall("far"), "rest wait rest");
}

/// The rest's look at who is in view ([`World::watched_in_sight`]) finds whom a perception
/// finds, turn after turn, with the line of sight it keeps, of a rat pacing in and out of view:
/// behind a wall in the light, and past the one lit spot of a dark hall.
#[test]
fn a_rest_sees_whom_a_perception_sees() {
    let walled = "#########\n#..@....#\n###.#####\n#.....r.#\n#########";
    let dark = "#########\n#@......#\n#..L....#\n#.....r.#\n#########";
    for (map, ambient) in [(walled, 255), (dark, 0)] {
        let mut w = scene(map)
            .level(&format!("ambient = [{ambient}, {ambient}, {ambient}, 0]"))
            .legend('r', "creature = \"stride_rat\", route = \"W5 E5\"")
            .legend('L', "light = \"lantern_hooded\"")
            .file("data/creatures/stride.toml", CREATURES)
            .without_noticing()
            .world();
        let (mut kept, mut watched) = (None, 0);
        for turn in 0..40 {
            run(&mut w, "wait");
            let seen = w.watched_in_sight(&mut kept);
            assert_eq!(seen, Some(w.watched_in_view()), "{map}\nturn {turn}");
            watched += usize::from(!w.watched_in_view().is_empty());
        }
        assert!((1..40).contains(&watched), "in and out: {watched}\n{map}");
    }
}
