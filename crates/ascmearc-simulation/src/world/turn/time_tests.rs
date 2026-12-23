//! The game clock in the turn pipeline: how long actions take, resting,
//! skipping. What actions cost and how speed scales it: `cost_tests.rs`.

use crate::test_support::{
    Scene, last_text as last_message, replays_and_saves, run, scene, stand_at,
};
use crate::world::*;

/// A pool to wade through.
const TERRAIN: &str = r##"
[[terrain]]
id = "time_water"
form = "ground"
name = "shallow water"
glyph = "~"
fg = "#4060c0"
move_cost = 200
"##;

/// Giant rats are hostile to the player (only a hostile stops a rest); rats
/// are neutral.
const CREATURES: &str = r##"
[[creature]]
id = "time_rat"
name = "rat"
glyph = "r"
fg = "#806040"
weight = 4000
faction = "wildlife"

[[creature]]
id = "time_giant_rat"
name = "giant rat"
glyph = "r"
fg = "#806040"
weight = 4000
faction = "vermin"
"##;

/// A room with a pool, a door in its east wall, and stairs down to a cellar. Below the room, out
/// of sight, a rat walks up a corridor into the room and back.
fn camp() -> Scene {
    scene(
        "
##########
#@.~...>.#
#........+
######.###
     #.#
     #.#
     #.#
     #.#
     #r#
     ###",
    )
    .legend('~', "terrain = \"time_water\"")
    .legend('r', "creature = \"time_rat\", route = \"N6 S6\"")
    .legend('>', "terrain = \"stairs_down\", to = \"time_cellar\"")
}

fn cellar() -> Scene {
    scene("#####\n#<..#\n#####").legend('<', "terrain = \"stairs_up\", to = \"time_camp\"")
}

/// The levels above as scenarios `time_camp` and `time_hall` on the fixture definitions.
fn grounds() -> Scene {
    // A hall far longer than the view range; a giant rat starts 94 cells from the player and
    // walks to 4 cells from them.
    let row = format!("#@{}r{}#", ".".repeat(93), ".".repeat(5));
    let wall = "#".repeat(row.len());
    let hall = scene(&format!("{wall}\n{row}\n{wall}"))
        .legend('r', "creature = \"time_giant_rat\", route = \"W90 E90\"");
    (scene("").file("data/terrain/zz-time.toml", TERRAIN))
        .file("data/creatures/time.toml", CREATURES)
        .also("time_camp", camp())
        .also("time_cellar", cellar())
        .also("time_hall", hall)
        .file(
            "scenarios/time_camp.toml",
            "name = \"Camp\"\nstart_level = \"time_camp\"\nstart_date = [1, 4, 12]\n\
             start_time = \"14:30\"\n",
        )
        .file(
            "scenarios/time_hall.toml",
            "name = \"Hall\"\nstart_level = \"time_hall\"\n",
        )
        .without_noticing()
        .without_stat_training()
        .without_hunger()
}

/// The start of scenario `time_<name>` of [`grounds`].
fn world_at(name: &str) -> World {
    grounds().world_of(&format!("time_{name}"))
}

/// A time on the camp scenario's start month (Rainmoon, year 1).
fn at(day: u32, hour: u32, minute: u32) -> GameTime {
    GameTime::from_calendar(1, 4, day, hour, minute).expect("valid date")
}

fn secs(s: u64) -> Duration {
    Duration::seconds(s)
}

#[test]
fn the_clock_starts_at_the_scenario_start() {
    assert_eq!(world_at("camp").time(), at(12, 14, 30));
    assert_eq!(world_at("hall").time().to_string(), "1444-11-11 08:00:00");
}

#[test]
fn actions_take_six_seconds_and_steps_the_terrain_move_cost() {
    let mut w = world_at("camp");
    let out = run(&mut w, "move:E move:E move:E wait");
    let elapsed: Vec<_> = out.iter().map(|o| o.elapsed).collect();
    // Floor, shallow water (twice as long), floor, a wait.
    assert_eq!(elapsed, [secs(6), secs(12), secs(6), secs(6)]);
    assert!(out.iter().all(|o| o.took_turn));
    assert_eq!(w.turn(), 4, "a turn is one turn however long it takes");
    assert_eq!(w.time(), at(12, 14, 30) + secs(30));
}

#[test]
fn refused_and_free_actions_take_no_time() {
    let mut w = world_at("camp");
    for out in run(
        &mut w,
        "move:N open:W close:W ascend use_tool vision:normal",
    ) {
        assert!(!out.took_turn);
        assert_eq!(out.elapsed, Duration::ZERO);
    }
    assert_eq!((w.turn(), w.time()), (0, at(12, 14, 30)));
}

#[test]
fn doors_and_stairs_take_a_normal_action_on_any_level() {
    let mut w = world_at("camp");
    run(&mut w, &format!("move:SE {}", "move:E ".repeat(6))); // (8, 2), west of the door
    let out = run(&mut w, "move:E close:E open:E");
    assert_eq!(w.player_pos(), Pos::new(8, 2), "bumping the door opens it");
    assert!(out.iter().all(|o| o.elapsed == secs(6)));

    let mut w = world_at("camp");
    run(&mut w, &"move:E ".repeat(6)); // onto the stairs at (7, 1)
    let out = run(&mut w, "descend wait move:E move:W ascend");
    assert!(out.iter().all(|o| o.elapsed == secs(6)));
    assert_eq!(w.state().current_level, "time_camp");
}

/// The camp of `grounds`, the player down in its cellar, where no creature is.
fn cellar_at_camp(grounds: &Scene) -> World {
    let mut w = grounds.world_of("time_camp");
    stand_at(&mut w, Pos::new(7, 1));
    run(&mut w, "descend");
    assert_eq!(w.state().current_level, "time_cellar");
    w
}

#[test]
fn resting_passes_turns_until_the_goal() {
    let mut w = cellar_at_camp(&grounds());
    let turn = w.turn();
    let rat = w.state().actors[&ActorId(1)].clone();
    let out = w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert!(out.took_turn);
    assert_eq!(out.elapsed, Duration::hours(1));
    assert_eq!(w.turn(), turn + 600, "one turn per six seconds");
    assert_eq!(last_message(&w), "You rest for 1 hour.");
    let still = &w.state().actors[&ActorId(1)];
    assert_eq!(*still, rat, "other levels stand still");
}

#[test]
fn a_rest_is_sure_of_no_one_coming_for_as_long_as_the_nearest_hostile_needs() {
    // The hall's rat has 94 cells to come to within 6; the camp's is neutral, and never stops a
    // rest.
    let hall = world_at("hall");
    assert_eq!(hall.out_of_view_for(), secs(6 * (94 - 6)));
    assert_eq!(world_at("camp").out_of_view_for(), secs(u64::MAX));
}

#[test]
fn a_rest_stopped_says_who_came_into_view_and_after_how_long() {
    // On which turn: `cost_tests.rs`.
    let mut w = world_at("hall");
    let out = w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert!(out.elapsed < Duration::hours(1) && w.turn() > 1);
    let rested = (w.content).english_word(out.elapsed.spoken(), "bare");
    let said = format!("A giant rat comes into view; you stop resting after {rested}.");
    assert_eq!(last_message(&w), said);
    // Resting on with the rat in view goes on until it leaves and comes back.
    let before = w.turn();
    w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert!(w.turn() > before + 1);
}

#[test]
fn skipping_time_moves_only_the_clock() {
    let mut w = world_at("camp");
    let before = w.state().clone();
    let out = w.apply(&Action::SkipTime(Duration::hours(1)));
    assert!(!out.took_turn);
    assert_eq!(out.elapsed, Duration::hours(1));
    assert_eq!(w.time(), at(12, 15, 30));
    assert_eq!(w.turn(), 0);
    assert_eq!(w.state().actors, before.actors, "nobody acts");
    assert_eq!(last_message(&w), "Time skips ahead 1 hour (dev).");
}

#[test]
fn time_is_part_of_the_state_and_replays_reproduce_it() {
    let actions = "move:E move:E rest:1h skip:2h move:E rest:dawn wait";
    let (w, _) = replays_and_saves(world_at("camp"), actions);
    // The state hash covers the clock.
    let mut state = w.state().clone();
    state.time += secs(1);
    assert_ne!(state.hash(), w.state_hash());
}

#[test]
fn rests_to_dawn_and_dusk_end_at_the_sun_from_any_start() {
    // From a start in the day and one in the night, a second before the crossing, and on it
    // (then the next is a day away), a rest nothing stops ends at the sun's next rising or
    // setting and says so, on the equator of an untilted world and under the built-in sky.
    let equator = grounds().edit(
        "sky",
        "latitude = 60.17\ntilt = 23.44",
        "latitude = 0.0\ntilt = 0.0",
    );
    for grounds in [equator, grounds()] {
        let start = cellar_at_camp(&grounds);
        let sky = start.content().sky().clone();
        for (goal, said) in [
            (Rest::Dawn, "You rest until dawn."),
            (Rest::Dusk, "You rest until dusk."),
        ] {
            let crossing = |t: GameTime| match goal {
                Rest::Dawn => crate::light::Sun::next_rise(t, &sky).expect("it rises"),
                _ => crate::light::Sun::next_set(t, &sky).expect("it sets"),
            };
            let next = crossing(start.time()).since(start.time()).as_seconds();
            for skip in [0, 12 * 3600, next - 1, next] {
                let mut w = start.clone();
                w.apply(&Action::SkipTime(secs(skip)));
                let want = crossing(w.time());
                assert!(want > w.time());
                w.apply(&Action::Rest(goal));
                let from = (sky.latitude, goal, skip);
                assert_eq!(w.time(), want, "{from:?}: {}", last_message(&w));
                assert_eq!(last_message(&w), said, "{from:?}");
            }
        }
    }
}
