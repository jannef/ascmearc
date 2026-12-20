//! The game clock in the turn pipeline: how long actions take, resting,
//! skipping. What actions cost and how speed scales it: `cost_tests.rs`.

use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::replay::Replay;
use crate::test_support::{last_text as last_message, run};
use crate::world::*;

const TERRAIN: &str = r##"
[[terrain]]
id = "void"
form = "wall"
name = "rock"
glyph = " "
fg = "#000000"
walkable = false
transparent = false

[[terrain]]
id = "floor"
name = "floor"
glyph = "."
fg = "#808080"

[[terrain]]
id = "wall"
form = "wall"
name = "wall"
glyph = "#"
fg = "#a0a0a0"
walkable = false
transparent = false

[[terrain]]
id = "water"
name = "shallow water"
glyph = "~"
fg = "#4060c0"
move_cost = 200

[[terrain]]
id = "door_closed"
form = "wall"
name = "closed door"
glyph = "+"
fg = "#a06030"
walkable = false
transparent = false
opens_to = "door_open"

[[terrain]]
id = "door_open"
ground = "floor"
name = "open door"
glyph = "'"
fg = "#a06030"
closes_to = "door_closed"

[[terrain]]
id = "stairs_down"
ground = "floor"
name = "staircase down"
glyph = ">"
fg = "#ffffff"
stairs = "down"

[[terrain]]
id = "stairs_up"
ground = "floor"
name = "staircase up"
glyph = "<"
fg = "#ffffff"
stairs = "up"
"##;

const CREATURES: &str = r##"
[[creature]]
id = "player"
name = "you"
glyph = "@"
fg = "#ffffff"
weight = 70000
faction = "player"

[[creature]]
id = "rat"
name = "rat"
glyph = "r"
fg = "#806040"
weight = 4000
faction = "wildlife"

[[creature]]
id = "giant_rat"
name = "giant rat"
glyph = "r"
fg = "#806040"
weight = 4000
faction = "vermin"
"##;

/// Giant rats are hostile to the player (only a hostile stops a rest); rats
/// are neutral.
const FACTIONS: &str = r##"
[[faction]]
id = "player"
name = "you"

[[faction]]
id = "wildlife"
name = "wildlife"

[[faction]]
id = "vermin"
name = "vermin"
hostile = ["player"]
"##;

const LEGEND: &str = r##"
[legend]
" " = "void"
"." = "floor"
"#" = "wall"
"~" = "water"
"+" = "door_closed"
"'" = "door_open"
"##;

// A room with a pool, a door in its east wall, and stairs down to a cellar. Below the room, out
// of sight, a rat walks up a corridor into the room and back.
const CAMP: &str = r##"
name = "Camp"
map = '''
##########
#@.~...>.#
#........+
######.###
     #.#
     #.#
     #.#
     #.#
     #r#
     ###
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"r" = { terrain = "floor", creature = "rat", route = "N6 S6" }
">" = { terrain = "stairs_down", to = "cellar" }
"##;

const CELLAR: &str = r##"
name = "Cellar"
map = '''
#####
#<..#
#####
'''
[legend]
"<" = { terrain = "stairs_up", to = "camp" }
"##;

fn files() -> ContentFiles {
    let mut files = ContentFiles::default();
    files.replace_table("terrain", TERRAIN);
    files.insert("data/creatures.toml", CREATURES);
    files.replace_table("factions", FACTIONS);
    files.insert("data/legend.toml", LEGEND);
    files.insert("levels/camp.toml", CAMP);
    files.insert("levels/cellar.toml", CELLAR);
    // A hall far longer than the view range; a giant rat starts 94 cells from the player and
    // walks to 4 cells from them.
    let row = format!("#@{}r{}#", ".".repeat(93), ".".repeat(5));
    let wall = "#".repeat(row.len());
    files.insert(
        "levels/hall.toml",
        &format!(
            "name = \"Hall\"\nmap = '''\n{wall}\n{row}\n{wall}\n'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"r\" = {{ terrain = \"floor\", creature = \"giant_rat\", route = \"W90 E90\" }}\n"
        ),
    );
    files.insert(
        "scenarios/camp.toml",
        "name = \"Camp\"\nstart_level = \"camp\"\nstart_date = [1, 4, 12]\nstart_time = \"14:30\"\n",
    );
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\n",
    );
    files
}

fn content() -> Arc<Content> {
    Arc::new(Content::load(&files()).expect("test content is valid"))
}

fn world(scenario: &str) -> World {
    World::new(content(), scenario, None).expect("world")
}

/// A time on the camp scenario's start month (Rainmoon, year 1).
fn at(day: u32, hour: u32, minute: u32) -> GameTime {
    GameTime::from_calendar(1, 4, day, hour, minute).expect("valid date")
}

fn secs(s: u64) -> Duration {
    Duration::seconds(s)
}

/// Waits until a hostile creature comes close in view (what stops a rest); returns how many
/// turns that took.
fn waits_until_a_creature_shows(world: &mut World) -> u64 {
    while world.watched_in_view().is_empty() {
        world.apply(&Action::Wait);
        assert!(world.turn() < 1000, "no creature ever came into view");
    }
    world.turn()
}

#[test]
fn the_clock_starts_at_the_scenario_start() {
    assert_eq!(world("camp").time(), at(12, 14, 30));
    assert_eq!(world("hall").time().to_string(), "1444-11-11 08:00:00");
}

#[test]
fn actions_take_six_seconds_and_steps_the_terrain_move_cost() {
    let mut w = world("camp");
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
    let mut w = world("camp");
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
    let mut w = world("camp");
    run(&mut w, &format!("move:SE {}", "move:E ".repeat(6))); // (8, 2), west of the door
    let out = run(&mut w, "move:E close:E open:E");
    assert_eq!(w.player_pos(), Pos::new(8, 2), "bumping the door opens it");
    assert!(out.iter().all(|o| o.elapsed == secs(6)));

    let mut w = world("camp");
    run(&mut w, &"move:E ".repeat(6)); // onto the stairs at (7, 1)
    let out = run(&mut w, "descend wait move:E move:W ascend");
    assert!(out.iter().all(|o| o.elapsed == secs(6)));
    assert_eq!(w.state().current_level, "camp");
}

#[test]
fn resting_passes_turns_until_the_goal() {
    let mut w = world("camp");
    run(&mut w, &"move:E ".repeat(6));
    run(&mut w, "descend"); // The cellar: no creatures.
    let (turn, time) = (w.turn(), w.time());
    let rat = w.state().actors[&ActorId(1)].clone();

    let out = w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert!(out.took_turn);
    assert_eq!(out.elapsed, Duration::hours(1));
    assert_eq!(w.turn(), turn + 600, "one turn per six seconds");
    assert_eq!(last_message(&w), "You rest for 1 hour.");
    assert_eq!(
        w.state().actors[&ActorId(1)],
        rat,
        "other levels stand still"
    );

    // Dusk and dawn are the sun's setting and rising, solved from its path.
    let sky = w.content().sky().clone();
    let sunset = crate::light::Sun::next_set(w.time(), &sky).expect("the sun sets");
    let out = w.apply(&Action::Rest(Rest::Dusk));
    assert_eq!(w.time(), sunset);
    assert_eq!(out.elapsed, sunset.since(time + Duration::hours(1)));
    assert_eq!(last_message(&w), "You rest until dusk.");
    let sunrise = crate::light::Sun::next_rise(w.time(), &sky).expect("the sun rises");
    w.apply(&Action::Rest(Rest::Dawn));
    assert_eq!(w.time(), sunrise, "dawn is the next morning");
    assert_eq!(w.time().day(), 13);
    assert_eq!(last_message(&w), "You rest until dawn.");
    w.apply(&Action::Rest(Rest::Dawn));
    assert_eq!(w.time().day(), 14, "at dawn, the next dawn is a day away");
}

#[test]
fn resting_stops_on_the_turn_a_creature_comes_into_view() {
    // In the hall the rat is far enough away for turns to pass between perceptions; the rest
    // must still stop on the very turn it comes into view.
    assert_eq!(world("hall").out_of_view_for(), secs(6 * (94 - 6)));
    // The camp's rat is neutral: it never stops a rest.
    assert_eq!(world("camp").out_of_view_for(), Duration::seconds(u64::MAX));
    let mut camp = world("camp");
    let out = camp.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(out.elapsed, Duration::hours(1), "{}", last_message(&camp));
    let mut waited = world("hall");
    let turns = waits_until_a_creature_shows(&mut waited);
    assert!(turns > 1, "the rat starts out of view");

    let mut rested = world("hall");
    let out = rested.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(rested.turn(), turns);
    assert_eq!(out.elapsed, secs(6 * turns));
    assert_eq!(rested.state().actors, waited.state().actors);
    let rested_for = (rested.content).english_word(secs(6 * turns).spoken(), "bare");
    assert_eq!(
        last_message(&rested),
        format!("A giant rat comes into view; you stop resting after {rested_for}.")
    );
    // Resting on with the rat in view goes on until it leaves and comes back.
    let before = rested.turn();
    rested.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert!(rested.turn() > before + 1);
}

#[test]
fn skipping_time_moves_only_the_clock() {
    let mut w = world("camp");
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
    let mut a = world("camp");
    let mut replay = Replay::new(&a);
    for action in parse_actions(actions).expect("actions") {
        a.apply(&action);
        replay.push(&action, &a);
    }
    let played = replay.run(content()).expect("replay verifies");
    assert_eq!(played.time(), a.time());
    assert_eq!(played.state(), a.state());

    // The state hash covers the clock.
    let mut b = World::from_state(content(), a.state().clone()).expect("restores");
    assert_eq!(b.time(), a.time());
    let mut state = a.state().clone();
    state.time += secs(1);
    assert_ne!(state.hash(), a.state_hash());
    a.apply(&Action::Wait);
    b.apply(&Action::Wait);
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn move_costs_are_validated_and_levels_set_no_turn_length() {
    let with = |path: &str, from: &str, to: &str| {
        let mut files = files();
        let text = match path {
            "data/terrain.toml" => TERRAIN,
            _ => CELLAR,
        };
        files.insert(path, &text.replace(from, to));
        Content::load(&files)
    };
    // Six seconds is the one base: a level cannot have turns of its own any more.
    let err = with(
        "levels/cellar.toml",
        "name = \"Cellar\"",
        "name = \"Cellar\"\nturn_seconds = 10",
    )
    .unwrap_err();
    assert!(
        err.message.contains("unknown field `turn_seconds`"),
        "{}",
        err.message
    );
}

#[test]
fn rests_to_dawn_and_dusk_end_at_the_sun_from_any_start() {
    // From each start through the day, and a second either side of the crossing itself, a rest
    // nothing stops ends at the sun's next rising or setting and says so (#3605), on the
    // equator and under the built-in sky (#3706).
    let mut north = files();
    north.insert("data/sky.toml", &ContentFiles::builtin().table_text("sky"));
    for content in [content(), Arc::new(Content::load(&north).expect("valid"))] {
        let sky = content.sky().clone();
        for hours in [0, 2, 5, 7, 10, 12, 15, 17, 20, 23] {
            for (goal, said) in [
                (Rest::Dawn, "You rest until dawn."),
                (Rest::Dusk, "You rest until dusk."),
            ] {
                let crossing = |w: &World| match goal {
                    Rest::Dawn => crate::light::Sun::next_rise(w.time(), &sky),
                    _ => crate::light::Sun::next_set(w.time(), &sky),
                };
                for nudge in [None, Some(-1), Some(0)] {
                    let mut w = World::new(content.clone(), "camp", None).expect("world");
                    run(&mut w, &"move:E ".repeat(6));
                    run(&mut w, "descend"); // The cellar: no creatures.
                    w.apply(&Action::SkipTime(Duration::hours(hours)));
                    if let Some(nudge) = nudge {
                        let to = crossing(&w).expect("the sun crosses");
                        let wait = to.since(w.time()).as_seconds() as i64 + nudge;
                        w.apply(&Action::SkipTime(Duration::seconds(wait as u64)));
                    }
                    let want = crossing(&w).expect("the sun crosses");
                    w.apply(&Action::Rest(goal));
                    let start = (sky.latitude, hours, goal, nudge);
                    assert_eq!(w.time(), want, "{start:?}: {}", last_message(&w));
                    assert_eq!(last_message(&w), said, "{start:?}");
                }
            }
        }
    }
}
