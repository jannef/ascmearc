//! The player's terrain memory as a bit per cell seen and the cells changed since
//! (`memory.rs`, #3269 POC): terrain that changes out of sight is still remembered as it was.

use crate::action::{Breach, parse_actions};
use crate::content::{Content, ContentFiles, TerrainId};
use crate::geom::Pos;
use crate::perception::CellView;
use crate::world::*;
use std::sync::Arc;

// A lit corridor the player stands in; behind its south wall, out of sight, a room with a
// closed door (+) and a wall (W) in it.
const MAP: &str = "
##########
#@.......#
##########
#..+..W..#
##########
";
const DOOR: Pos = Pos { x: 3, y: 3 };
const WALL: Pos = Pos { x: 6, y: 3 };

fn world() -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/rooms.toml",
        &format!(
            "name = \"Rooms\"\nambient = [255, 255, 255, 0]\nmap = '''{MAP}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"W\" = \"wall\"\n"
        ),
    );
    files.insert(
        "scenarios/rooms.toml",
        "name = \"Rooms\"\nstart_level = \"rooms\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    World::new(content, "rooms", None).expect("world")
}

fn terrain(w: &World, id: &str) -> TerrainId {
    w.content().terrain_id(id).expect(id)
}

/// The player remembers `p` as it is (as if seen before), out of sight now.
fn remembered_as_it_is(w: &mut World, p: Pos) -> TerrainId {
    assert!(!w.perception().is_visible(p), "out of sight");
    let level = w.state.current_mut();
    let now = level.terrain[p];
    level.remember(p, now);
    now
}

fn wait(w: &mut World) {
    for action in parse_actions("wait").expect("parses") {
        w.apply(&action);
    }
}

#[test]
fn a_door_opened_out_of_sight_is_remembered_shut() {
    let mut w = world();
    let shut = remembered_as_it_is(&mut w, DOOR);
    assert_eq!(shut, terrain(&w, "door_closed"));
    let player = w.state.player;
    w.swing_open(player, DOOR, &mut Vec::new());
    wait(&mut w);
    assert_eq!(w.state.current().terrain[DOOR], terrain(&w, "door_open"));
    assert_eq!(w.perception().cell(DOOR), CellView::Remembered(shut));
}

#[test]
fn a_wall_dug_out_of_sight_is_remembered_standing() {
    let mut w = world();
    let wall = remembered_as_it_is(&mut w, WALL);
    w.break_wall(WALL, Breach::Blast, &mut Vec::new());
    wait(&mut w);
    assert_ne!(w.state.current().terrain[WALL], wall, "the wall is gone");
    assert_eq!(w.perception().cell(WALL), CellView::Remembered(wall));
}
