//! The client on the seamless surface (the continuous world's S6b; docs/dev/overworld.md
//! "The client over a chunked level"): a run of the `walk` scenario, its cells reached with
//! `goto:`, and the client's whole frame (`Client::frame`: the layout, the camera, the map's
//! presentation, the UI) run over it.
//!
//! The Hall's square, (46, 23) of the Wildlands' map, is made `void` here ([`CONTENT`]), a
//! terrain the walk makes no square of (no land, water, rock, crossing, or location), so it stays
//! unmade on the surface (solid, and unknown to the player) while the land squares around it are
//! made; every square of the game's maps is made since O15. [`CORNER`] is the cell beside
//! the corner where it meets three made squares.

use super::look;
use super::target::{Aim, AimKind};
use crate::cli::Args;
use crate::client::Client;
use crate::frontend::{ButtonState, InputEvent, Key, KeyCode, KeyInput};
use crate::game::Game;
use crate::input::InputMode;
use ascmearc_simulation::action::parse_actions;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::dump::{Layer, layer_rows};
use ascmearc_simulation::perception::CellView;
use ascmearc_simulation::{Action, Dir, Pos, World};
use clap::Parser;
use std::sync::{Arc, LazyLock};

/// The built-in content with the Hall's cell of the Wildlands `void`, whose square stays unmade
/// (the module docs), loaded once for every test here and the map's snapshot of the corner
/// (`screen_snapshots/play.rs`).
pub(super) static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ascmearc_assets::files();
    let path = "campaigns/showcase/levels/overworld.toml";
    let hall = r#""H" = { terrain = "hall", to = "hub" }"#;
    let text = include_str!("../../../../assets/campaigns/showcase/levels/overworld.toml");
    assert!(text.contains(hall), "the Hall's legend");
    let text = text.replace(hall, r#""H" = "void""#);
    files.insert(path, &text);
    Arc::new(Content::load(&files).expect("content"))
});

/// The cell of square (47, 23) at its south-west corner: the Hall's square west of it (unmade),
/// (46, 24) south-west, (47, 24) south. `goto:` there and a wait moves the anchor to (47, 23),
/// whose focus makes (46, 24).
const CORNER: Pos = Pos::new(5640, 2879);

/// A client of the `walk` run after `actions` (the command line's `flags` added), its first frame
/// drawn on a 960 × 540 surface.
fn walk(actions: &str, flags: &[&str]) -> Client {
    let content = CONTENT.clone();
    let world = World::new(content.clone(), "walk", None).expect("the walk starts");
    let mut game = Game::from_world(world, "walk".into());
    for action in parse_actions(actions).expect("actions") {
        game.apply(&action);
    }
    let argv = ["ascmearc", "--capture", "shot.png"].iter().chain(flags);
    let args = Args::parse_from(argv);
    let mut client = Client::for_test(&args, content, Some(game));
    client.open_startup_screens();
    let resized = InputEvent::Resized {
        size: [960, 540],
        scale: 1.0,
    };
    client.frame(&[resized], 0.0);
    client
}

/// The first map row of the view dump: the corners of focus, the 3 × 3 chunks around the anchor.
fn window(client: &Client) -> String {
    let world = &client.run().expect("a run").world;
    layer_rows(world, Layer::View).remove(0)
}

/// A press of `key`: a named key, or a character.
fn press(key: &str) -> KeyInput {
    let (key_code, logical_key) = match key {
        "Left" => (KeyCode::ArrowLeft, Key::ArrowLeft),
        ch => (KeyCode::Unidentified, Key::Character(ch.into())),
    };
    let text = match &logical_key {
        Key::Character(ch) => Some(ch.clone()),
        _ => None,
    };
    KeyInput {
        key_code,
        logical_key,
        state: ButtonState::Pressed,
        text,
        repeat: false,
    }
}

/// Presses `keys`, a frame each.
fn type_keys(client: &mut Client, keys: &[&str]) {
    for key in keys {
        client.key(press(key));
        client.frame(&[], 0.0);
    }
}

/// The map grid shows what perception shows: every cell of it empty where the player's view of
/// its level cell is unknown (an unmade chunk's cells among them), drawn where it is seen or
/// remembered.
fn assert_grid_shows_perception(client: &Client) {
    let grid = client.map_grid();
    let view = client.run().expect("a run").world.perception();
    let cols = grid.console.cols() as i32;
    for (i, cell) in grid.console.cells().iter().enumerate() {
        let (x, y) = (i as i32 % cols, i as i32 / cols);
        let p = Pos::new(grid.level_origin.x + x, grid.level_origin.y + y);
        let unknown = matches!(view.cell(p), CellView::Unknown);
        assert_eq!(cell.is_none(), unknown, "{p:?}: {:?}", view.cell(p));
    }
}

/// The step that moves the anchor (21 cells out of its square, docs/dev/overworld.md "The
/// anchor follows the player") is a step to the camera: it eases one cell from where it was,
/// never jumps, and the map grid shows what perception shows on both sides of the move.
#[test]
fn the_camera_eases_one_cell_on_the_step_that_moves_the_anchor() {
    // 20 cells west of the start's square, (48, 23): within the anchor's reach.
    let mut client = walk("goto:5740,2800 wait", &[]);
    assert_eq!(window(&client), "window (5640, 2640) to (5999, 2999)");
    assert_grid_shows_perception(&client);
    let before = client.map_grid().level_origin;

    let run = client.run_mut().expect("a run");
    run.apply(&Action::Move(Dir::W));
    assert_eq!(window(&client), "window (5520, 2640) to (5879, 2999)");
    client.frame(&[], 0.0);
    assert_eq!(
        client.map_grid().level_origin,
        before,
        "eased from where it was"
    );
    assert_grid_shows_perception(&client);
    client.frame(&[], 1.0);
    let after = client.map_grid().level_origin;
    assert_eq!(after - before, glam::IVec2::new(-1, 0), "one cell west");
    assert_grid_shows_perception(&client);
}

/// The look cursor moved onto a cell of the unmade square describes it as any unknown cell,
/// and the frame draws it without a panic.
#[test]
fn the_look_cursor_on_an_unmade_chunk_describes_it_as_unknown() {
    let mut client = walk("goto:5640,2879 wait", &[]);
    type_keys(&mut client, &["l", "Left"]);
    let west = Pos::new(CORNER.x - 1, CORNER.y);
    assert_eq!(*client.mode(), InputMode::Look(west));
    let view = client.run().expect("a run").world.perception();
    assert!(matches!(view.cell(west), CellView::Unknown));
    // A cell never seen in a made square (a forest's, out of sight to the north) says the same.
    let unseen = Pos::new(5660, 2770);
    assert!(matches!(view.cell(unseen), CellView::Unknown));
    let said = look::describe(&view, west, true);
    assert_eq!(said, look::describe(&view, unseen, true));
    let ui = super::screen_snapshots::text(client.console());
    assert!(ui.contains(&said), "{said:?} on the console:\n{ui}");
}

/// The look cursor on a cell of a stored chunk (`--look`): the walk's start, remembered, then
/// stored as the anchor moved two squares west of it (to (45, 22), past the Hall's), describes
/// it as unknown, as the unmade square's cells are, and the frame draws it without a panic.
#[test]
fn the_look_cursor_on_a_stored_chunk_describes_it_as_unknown() {
    let start = "5820,2820";
    let at = Pos::new(5820, 2820);
    let remembered = walk("goto:5640,2879 wait", &[]);
    let view = remembered.run().expect("a run").world.perception();
    assert!(matches!(view.cell(at), CellView::Remembered(_)));

    let actions = "goto:5640,2879 wait goto:5560,2700 wait goto:5440,2700 wait";
    let client = walk(actions, &["--look", start]);
    assert_eq!(window(&client), "window (5280, 2520) to (5639, 2879)");
    assert_eq!(*client.mode(), InputMode::Look(at));
    let view = client.run().expect("a run").world.perception();
    assert!(matches!(view.cell(at), CellView::Unknown));
    let unmade = Pos::new(CORNER.x - 1, CORNER.y);
    let said = look::describe(&view, at, true);
    assert_eq!(said, look::describe(&view, unmade, true));
}

/// The aim cursor moved onto cells of the unmade square stays on the world, a cell a step,
/// and its line of fire passes the cells the player has never seen, as on any level.
#[test]
fn the_aim_cursor_on_an_unmade_chunk_stays_on_the_world() {
    let mut client = walk("goto:5640,2879 wait", &["--fire"]);
    type_keys(&mut client, &["Left", "Left", "Left"]);
    let at = Pos::new(CORNER.x - 3, CORNER.y);
    let aim = Aim {
        kind: AimKind::Fire,
        at,
    };
    assert_eq!(*client.mode(), InputMode::Aim(aim));
    let view = client.run().expect("a run").world.perception();
    let line = aim.line(&view);
    assert_ne!(line.refusal, Some(crate::ui::target::Refusal::Blocked));
    let between = [
        Pos::new(CORNER.x - 1, CORNER.y),
        Pos::new(CORNER.x - 2, CORNER.y),
    ];
    assert_eq!(line.cells, between);
}
