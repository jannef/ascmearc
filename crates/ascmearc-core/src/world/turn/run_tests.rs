//! Running (#1325, `run.rs`): in the open to the wall, along a corridor through its bends to a
//! room, stopping at an intersection and at a side door, and for whatever stops a rest (a hostile
//! coming within [`World::stop_within`] in view; never one farther off).

use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::replay::Replay;
use crate::test_support::last_text as last;
use crate::world::*;

/// The built-in content with `map`, lit: the player at `@`, a kobold at `k`, fences
/// (transparent, not walkable, never named as a statue is) at `F`.
fn world(map: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_run.toml",
        &format!(
            "name = \"Test\"\nambient = [200, 200, 200, 0]\nmap = '''\n{map}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"kobold\" }}\n\
             \"F\" = \"fence\"\n"
        ),
    );
    files.insert(
        "scenarios/test_run.toml",
        "name = \"T\"\nstart_level = \"test_run\"\nhp = 400\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_run", Some(1)).expect("world")
}

fn run(w: &mut World, dir: Dir) -> Outcome {
    w.apply(&Action::Run(dir))
}

#[test]
fn in_the_open_a_run_holds_its_direction_to_the_wall() {
    let mut w = world(
        "\
##########
#........#
#@.......#
#........#
##########
",
    );
    let said = w.messages().len();
    let outcome = run(&mut w, Dir::E);
    assert_eq!(w.player_pos(), Pos::new(8, 2), "beside the east wall");
    assert!(outcome.took_turn);
    assert_eq!(w.messages().len(), said, "nothing to say");
    // Against the wall, a run is a plain step: the wall is in the way, and no time passes.
    let turn = w.state.turn;
    run(&mut w, Dir::E);
    assert_eq!(w.state.turn, turn);
    assert_eq!(last(&w), "The stone wall blocks your way.");
}

#[test]
fn a_diagonal_run_in_the_open_stops_at_the_wall_too() {
    let mut w = world(
        "\
##########
#@.......#
#........#
#........#
##########
",
    );
    run(&mut w, Dir::SE);
    assert_eq!(w.player_pos(), Pos::new(3, 3));
}

/// A corridor out of the player's cell east, bending south, east, south again, a stretch two
/// cells wide at a diagonal step, then into a room.
const BENDS: &str = "\
##############
#@...#########
####.#########
####....######
#######.######
#######.######
####.......###
####.......###
##############
";

#[test]
fn along_a_corridor_a_run_follows_its_bends_to_the_room() {
    let mut w = world(BENDS);
    run(&mut w, Dir::E);
    assert_eq!(
        w.player_pos(),
        Pos::new(7, 5),
        "the corridor's last cell, the room opening before it"
    );
}

#[test]
fn a_run_stops_where_a_corridor_branches() {
    // A branch north off the corridor.
    let mut w = world(
        "\
#########
###.#####
#@......#
#########
",
    );
    run(&mut w, Dir::E);
    assert_eq!(w.player_pos(), Pos::new(3, 2), "at the junction");
    // A T: the corridor meets one across it, at its mouth.
    let mut w = world(
        "\
#########
######.##
#@.....##
######.##
#########
",
    );
    run(&mut w, Dir::E);
    assert_eq!(w.player_pos(), Pos::new(5, 2), "at the T's mouth");
}

#[test]
fn a_closed_side_door_is_a_way_on_and_stops_a_run() {
    let mut w = world(
        "\
#########
####+####
#@......#
#########
",
    );
    run(&mut w, Dir::E);
    assert_eq!(w.player_pos(), Pos::new(4, 2), "beside the door");
    // With no door there, the run goes on to the corridor's end.
    let mut w = world(
        "\
#########
#########
#@......#
#########
",
    );
    run(&mut w, Dir::E);
    assert_eq!(w.player_pos(), Pos::new(7, 2));
}

#[test]
fn a_closed_door_ahead_ends_a_run_and_is_not_opened() {
    let mut w = world(
        "\
#########
#@...+..#
#########
",
    );
    run(&mut w, Dir::E);
    assert_eq!(w.player_pos(), Pos::new(4, 1));
    let door = w.content.terrain_id("door_closed").expect("a door");
    assert_eq!(w.state.current().terrain[Pos::new(5, 1)], door);
}

#[test]
fn a_hostile_coming_close_stops_a_run_as_it_stops_a_rest() {
    // The kobold is seen from the start, penned behind a fence; the run comes to it.
    let mut w = world(
        "\
####################
#@.................#
#FFFFFFFFFFFFFFFFFF#
#.............k....#
####################
",
    );
    run(&mut w, Dir::E);
    let kobold = (w.state.actors.values())
        .find(|a| a.id != w.state.player)
        .expect("the kobold");
    assert!(kobold.pos.chebyshev(w.player_pos()) <= w.stop_within());
    assert!(w.player_pos().x < 18, "stopped short of the wall");
    assert_eq!(last(&w), "The kobold comes close; you stop running.");
}

#[test]
fn a_hostile_farther_off_in_view_does_not_stop_a_run() {
    // Fences keep the kobold more than five cells off wherever it goes; the player sees it.
    let mut w = world(
        "\
################
#@...F.....F..k#
#....F.....F...#
################
",
    );
    let said = w.messages().len();
    run(&mut w, Dir::E);
    assert_eq!(w.player_pos(), Pos::new(4, 1), "to the fence");
    assert_eq!(w.messages().len(), said);
}

#[test]
fn a_run_records_and_replays() {
    let mut w = world(BENDS);
    let mut replay = Replay::new(&w);
    for action in parse_actions("run:E run:N").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(w.player_pos(), Pos::new(1, 1), "back along the corridor");
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

/// A ring of corridor with no way off it: the run goes round once and stops where it comes back
/// to a cell it has run over (#2674), never on for ever.
#[test]
fn a_run_round_a_ring_stops_where_it_began() {
    let mut w = world(
        "\
#######
#@....#
#.###.#
#.###.#
#.....#
#######
",
    );
    let turn = w.state.turn;
    run(&mut w, Dir::E);
    assert_eq!(
        w.player_pos(),
        Pos::new(1, 1),
        "round once, back at the start"
    );
    assert_eq!(w.state.turn - turn, 14, "the ring's fourteen steps");
}

/// A run taken a step a call (#3603, `stepwise.rs`) moves the player one cell a step, in order,
/// and ends as the run [`World::apply`] takes in one call: the same cell, messages, and state.
#[test]
fn a_run_taken_step_by_step_is_the_run_apply_takes() {
    let mut whole = world(BENDS);
    run(&mut whole, Dir::E);
    let mut w = world(BENDS);
    let mut cells = vec![w.player_pos()];
    w.start(&Action::Run(Dir::E));
    cells.push(w.player_pos());
    while w.run_pending() {
        w.go_on();
        cells.push(w.player_pos());
    }
    assert!(cells.len() > 3, "{cells:?}");
    assert!(
        cells.windows(2).all(|p| p[0].chebyshev(p[1]) == 1),
        "a cell a step: {cells:?}"
    );
    assert_eq!(w.player_pos(), whole.player_pos());
    assert_eq!(w.messages(), whole.messages());
    assert_eq!(w.state_hash(), whole.state_hash());
}

/// A run halted after its second step (a key pressed, #3603) ends there, and is the run
/// [`World::apply_halted`] takes for two steps, as a replay holds it.
#[test]
fn a_halted_run_ends_after_the_step_it_took() {
    let mut w = world(BENDS);
    w.start(&Action::Run(Dir::E));
    w.go_on();
    w.halt();
    assert!(!w.run_pending());
    assert_eq!(w.player_pos(), Pos::new(3, 1), "two steps east");
    let mut replayed = world(BENDS);
    replayed.apply_halted(&Action::Run(Dir::E), 2);
    assert_eq!(replayed.state_hash(), w.state_hash());
}

/// A halted run is recorded with its steps, and its replay verifies.
#[test]
fn a_halted_run_records_and_replays() {
    let mut w = world(BENDS);
    let mut replay = Replay::new(&w);
    w.start(&Action::Run(Dir::E));
    w.halt();
    replay.push_halted(&Action::Run(Dir::E), Some(1), &w);
    let json = replay.to_json();
    assert!(json.contains("\"steps\": 1"), "{json}");
    let verified = Replay::from_json(&json)
        .expect("json")
        .run(w.content.clone())
        .expect("the replay verifies");
    assert_eq!(verified.player_pos(), Pos::new(2, 1));
}
