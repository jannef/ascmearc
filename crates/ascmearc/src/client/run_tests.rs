//! A run through the whole client, and a wait: it takes a step a frame (a wait by the clock),
//! each shown, and a key pressed while it runs stops it after the step it took, and does nothing
//! else. The mouse on the map, which starts such runs, is tested here too.

use super::Client;
use crate::cli::Args;
use crate::frontend::{ButtonState, InputEvent, Key, KeyCode, KeyInput, PointerButton};
use crate::game::Game;
use crate::input::{Ask, InputMode};
use crate::render::grid::point;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::time::Duration;
use ascmearc_simulation::{Action, Dir, Pos, World};
use clap::Parser;
use std::sync::Arc;

/// A client in a lit hall with nothing in it, the player at its east end (10, 2): a run west
/// holds its way to the west wall, nine steps.
fn client() -> Client {
    hall("############\n#..........#\n#.........@#\n#..........#\n############")
}

/// A client in a lit hall drawn as `map`, `g` a goblin.
fn hall(map: &str) -> Client {
    let mut files = ascmearc_assets::files();
    files.insert(
        "levels/run_hall.toml",
        &format!(
            "name = \"Hall\"\nambient = [200, 200, 200, 0]\nmap = '''\n{map}\n'''\n[legend]\n\
             \"g\" = {{ terrain = \"floor\", creature = \"goblin\" }}\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n"
        ),
    );
    files.insert(
        "scenarios/run_hall.toml",
        "name = \"Hall\"\nstart_level = \"run_hall\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    let world = World::new(content.clone(), "run_hall", None).expect("world");
    let args = Args::parse_from(["ascmearc", "--capture", "shot.png"]);
    Client::for_test(
        &args,
        content,
        Some(Game::from_world(world, "run-1".into())),
    )
}

fn press(key_code: KeyCode, text: &str) -> InputEvent {
    InputEvent::Key(KeyInput {
        key_code,
        logical_key: match text {
            "" => Key::Unidentified,
            text => Key::Character(text.into()),
        },
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
    })
}

/// `.` then Left: the run west.
fn run_west() -> [InputEvent; 2] {
    [press(KeyCode::Period, "."), press(KeyCode::ArrowLeft, "")]
}

fn at(client: &Client) -> Pos {
    client.run.as_ref().expect("a run").world.player_pos()
}

fn running(client: &Client) -> bool {
    client.run.as_ref().expect("a run").world.run_pending()
}

#[test]
fn a_run_takes_a_step_a_frame_in_order() {
    let mut client = client();
    client.frame(&run_west(), 0.0);
    let mut xs = vec![at(&client).x];
    while running(&client) {
        client.frame(&[], 1.0 / 60.0);
        xs.push(at(&client).x);
    }
    assert_eq!(
        xs,
        [9, 8, 7, 6, 5, 4, 3, 2, 1],
        "a cell a frame, to the wall"
    );
}

#[test]
fn a_key_stops_a_run_after_its_step_and_does_nothing_else() {
    let mut client = client();
    client.frame(&run_west(), 0.0);
    assert_eq!(at(&client), Pos::new(9, 2), "the first step");
    let turn = client.run.as_ref().expect("a run").world.turn();
    // Up would be a step north: here it only stops the run.
    client.frame(&[press(KeyCode::ArrowUp, "")], 1.0 / 60.0);
    assert!(!running(&client));
    assert_eq!(at(&client), Pos::new(9, 2), "no step west, nor north");
    assert_eq!(client.run.as_ref().expect("a run").world.turn(), turn);
    client.frame(&[], 1.0 / 60.0);
    assert_eq!(at(&client), Pos::new(9, 2), "stopped for good");
}

/// `.` then `w`: an hour's wait, each five minutes held by the clock until a key stops it.
#[test]
fn a_wait_shows_each_five_minutes_by_the_clock_and_a_key_stops_it() {
    let mut client = client();
    let time = |client: &Client| client.run.as_ref().expect("a run").world.time();
    let start = time(&client);
    client.frame(
        &[press(KeyCode::Period, "."), press(KeyCode::KeyW, "w")],
        0.0,
    );
    client.frame(&[], 0.04);
    assert_eq!(time(&client), start + Duration::minutes(5), "held");
    client.frame(&[], 0.02);
    assert!(running(&client));
    assert_eq!(time(&client), start + Duration::minutes(10), "the second");
    client.frame(&[press(KeyCode::ArrowLeft, "")], 1.0 / 60.0);
    client.frame(&[], 1.0 / 60.0);
    assert!(!running(&client));
    assert_eq!(time(&client), start + Duration::minutes(10), "stopped");
    assert_eq!(at(&client), Pos::new(10, 2), "the key did nothing else");
}

/// The hour takes as long however many frames a second there are: its first five minutes are
/// shown at once, the other eleven after 0.05 s each.
#[test]
fn an_hours_wait_is_as_long_at_any_frame_rate() {
    for rate in [30.0, 60.0, 144.0_f32] {
        let mut client = client();
        client.frame(
            &[press(KeyCode::Period, "."), press(KeyCode::KeyW, "w")],
            0.0,
        );
        let mut frames = 0.0;
        while running(&client) {
            client.frame(&[], 1.0 / rate);
            frames += 1.0;
        }
        let seconds = frames / rate;
        assert!((0.54..0.6).contains(&seconds), "{seconds} s at {rate}");
    }
}

/// The world a save takes with a run under way (the web's save as the page is hidden,
/// `Saving::on_page_hidden`): the run halted where it was, on a copy, while the run goes on.
#[test]
fn a_save_takes_a_run_under_way_halted_on_a_copy() {
    let mut client = client();
    client.frame(&run_west(), 0.0);
    client.frame(&[], 1.0 / 60.0);
    let game = client.run.as_ref().expect("a run");
    let settled = game.settled_world();
    assert!(!settled.run_pending(), "the action is over in the save");
    assert_eq!(settled.player_pos(), Pos::new(8, 2), "where the run was");
    assert!(game.world.run_pending(), "the run goes on");
}

const CLICK: InputEvent = InputEvent::PointerPressed(PointerButton::Primary);

/// The pointer comes to the middle of the level's cell `p` as the map is drawn now.
fn to(client: &Client, p: Pos) -> InputEvent {
    let grid = &client.map.grid;
    InputEvent::PointerMoved((grid.to_screen(point(p)) + grid.cell / 2.0).to_array())
}

/// `client` with its window open and the pointer in its corner.
fn in_window(mut client: Client) -> Client {
    let (size, scale) = ([640, 360], 1.0);
    let resized = InputEvent::Resized { size, scale };
    client.frame(&[resized, InputEvent::PointerMoved([0.0, 0.0])], 0.0);
    client
}

/// A click walks to the cell pointed at. The pointer lies still while the map scrolls under it:
/// it points at nothing new, and the next click goes to what is under it by then. A click on
/// the way, on the map or off it, only stops the walk, and so does one that comes too late.
#[test]
fn a_click_walks_and_the_pointer_lies_still_while_the_map_scrolls() {
    let row = ".".repeat(99);
    let wall = "#".repeat(201);
    let map = format!("{wall}\n#{row}@{row}#\n{wall}");
    let mut client = in_window(hall(&map));
    let (start, there) = (Pos::new(100, 1), Pos::new(110, 1));
    let over = to(&client, there);
    client.frame(&[over], 0.0);
    assert_eq!(*client.mode, InputMode::Point(there));
    let console = &client.console;
    let cells = (0..console.rows()).flat_map(|y| (0..console.cols()).map(move |x| (x, y)));
    let shown: String = cells
        .filter_map(|(x, y)| Some(console.get(x as i32, y as i32)?.ch))
        .collect();
    assert!(shown.contains("floor"), "what look mode says:\n{shown}");
    assert_eq!(at(&client), start);

    let walk = |client: &mut Client| {
        client.frame(&[CLICK], 0.0);
        while running(client) {
            client.frame(&[], 1.0 / 60.0);
            assert_eq!(*client.mode, InputMode::Normal);
        }
        at(client)
    };
    assert_eq!(walk(&mut client), there);
    client.frame(&[CLICK], 0.1);
    assert_eq!(at(&client), there, "it came too late to stop the walk");
    client.frame(&[], 1.0);
    assert_eq!(walk(&mut client), Pos::new(120, 1), "as far again");
    client.frame(&[], 1.0);

    client.frame(&[CLICK], 0.0);
    assert!(running(&client));
    client.frame(&[InputEvent::PointerMoved([20.0, 0.0]), CLICK], 0.0);
    assert!(!running(&client));
    assert_eq!(at(&client), Pos::new(121, 1));
    client.frame(&[], 0.0);
    assert_eq!(at(&client), Pos::new(121, 1), "the click was no walk");
}

/// Pointing takes no time and is over with a key, on a bar, and out of the window.
#[test]
fn pointing_ends_with_a_key_and_off_the_map() {
    let there = Pos::new(4, 1);
    let bar = InputEvent::PointerMoved([20.0, 0.0]);
    for end in [press(KeyCode::ArrowDown, ""), bar, InputEvent::PointerLeft] {
        let mut client = in_window(client());
        let turn = |client: &Client| client.run.as_ref().expect("a run").world.turn();
        let began = turn(&client);
        let over = to(&client, there);
        client.frame(&[over], 0.0);
        assert_eq!(
            (*client.mode, turn(&client)),
            (InputMode::Point(there), began)
        );
        client.frame(std::slice::from_ref(&end), 0.0);
        assert_eq!(*client.mode, InputMode::Normal, "{end:?}");
        client.frame(&[], 0.0);
        assert_eq!(*client.mode, InputMode::Normal, "{end:?}: lying still");
    }
}

/// What a click asks of the run in each mode: a step beside the player, a walk further off, and
/// nothing on a foe out of reach.
#[test]
fn a_click_steps_beside_the_player_and_walks_to_no_foe() {
    let map = "############\n#..........#\n#g.......@.#\n#..........#\n############";
    let (foe, far, beside) = (Pos::new(1, 2), Pos::new(6, 3), Pos::new(10, 1));
    let kick = InputMode::Way(Ask::Kick);
    for (mode, p, asked) in [
        (InputMode::Normal, beside, Some(Action::Move(Dir::NE))),
        (InputMode::Normal, far, Some(Action::RunTo(far))),
        (InputMode::Normal, foe, None),
        (InputMode::Normal, Pos::new(9, 2), None),
        (InputMode::Look(foe), far, Some(Action::RunTo(far))),
        (InputMode::Go(None), beside, Some(Action::Move(Dir::NE))),
        (kick, beside, Some(Action::Kick(Dir::NE))),
        (kick, far, None),
    ] {
        let mut client = in_window(hall(map));
        *client.mode = mode;
        let over = to(&client, p);
        client.frame(&[over, CLICK], 0.0);
        let actions: Vec<_> = client.actions.read().map(|a| a.0.clone()).collect();
        assert_eq!(actions, Vec::from_iter(asked), "{mode:?} at {p:?}");
    }
}
