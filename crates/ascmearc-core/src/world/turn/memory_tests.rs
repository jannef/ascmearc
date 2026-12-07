//! The player's memory of terrain (`world/turn/terrain.rs`, #3269): a cell seen and changed out
//! of sight since is remembered as it was seen, until it is seen again; and what is remembered
//! goes through a save as it was.

use crate::action::Breach;
use crate::content::{Content, ContentFiles, TerrainId};
use crate::geom::Pos;
use crate::perception::CellView;
use crate::test_support::{run, stand_at};
use crate::world::*;

// A lit corridor the player stands in; behind its south wall, out of sight, a room with a
// closed door (+), a wall (W), and tall grass (g) in it, and a secret door (S) in its far wall.
const MAP: &str = "
##########
#@.......#
##########
#..+..W.g#
####S#####
";
const DOOR: Pos = Pos { x: 3, y: 3 };
const WALL: Pos = Pos { x: 6, y: 3 };
const GRASS: Pos = Pos { x: 8, y: 3 };
const SECRET: Pos = Pos { x: 4, y: 4 };
/// In the room, in sight of the door.
const IN_THE_ROOM: Pos = Pos { x: 1, y: 3 };
const IN_THE_CORRIDOR: Pos = Pos { x: 1, y: 1 };

fn world() -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/rooms.toml",
        &format!(
            "name = \"Rooms\"\nambient = [255, 255, 255, 0]\nmap = '''{MAP}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"W\" = \"wall\"\n\
             \"g\" = \"tall_grass\"\n\"S\" = {{ terrain = \"door_closed\", secret = true }}\n"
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

fn now(w: &World, p: Pos) -> TerrainId {
    w.state.current().terrain[p]
}

/// The player remembers `p` as it is (as if seen before), out of sight now.
fn remembered_as_it_is(w: &mut World, p: Pos) -> TerrainId {
    assert!(!w.perception().is_visible(p), "out of sight");
    let was = now(w, p);
    w.state.current_mut().terrain.remember(p, was);
    was
}

#[test]
fn a_door_opened_out_of_sight_is_remembered_shut() {
    let mut w = world();
    let shut = remembered_as_it_is(&mut w, DOOR);
    let player = w.state.player;
    w.swing_open(player, DOOR, &mut Vec::new());
    run(&mut w, "wait");
    assert_eq!(now(&w, DOOR), terrain(&w, "door_open"));
    assert_eq!(w.perception().cell(DOOR), CellView::Remembered(shut));
}

#[test]
fn a_wall_dug_out_of_sight_is_remembered_standing() {
    let mut w = world();
    let wall = remembered_as_it_is(&mut w, WALL);
    w.break_wall(WALL, Breach::Blast, &mut Vec::new());
    run(&mut w, "wait");
    assert_ne!(now(&w, WALL), wall, "the wall is gone");
    assert_eq!(w.perception().cell(WALL), CellView::Remembered(wall));
}

#[test]
fn grass_burning_out_of_sight_is_remembered_unburnt() {
    let mut w = world();
    let grass = remembered_as_it_is(&mut w, GRASS);
    let fire = w.content().damage_type_id("fire");
    w.ignite(fire, &[GRASS]);
    run(&mut w, "wait");
    assert_ne!(now(&w, GRASS), grass, "it burns");
    assert_eq!(w.perception().cell(GRASS), CellView::Remembered(grass));
}

/// Only the player finds a secret door today (`search.rs`, which remembers it at once); a door
/// found any other way becomes its door through `World::set_terrain`, as here.
#[test]
fn a_secret_door_found_by_someone_else_is_remembered_as_its_wall() {
    let mut w = world();
    let wall = remembered_as_it_is(&mut w, SECRET);
    let door = w
        .state
        .current()
        .secret_at(SECRET)
        .expect("a secret door")
        .door;
    w.set_terrain(SECRET, door);
    run(&mut w, "wait");
    assert_eq!(now(&w, SECRET), door);
    assert_eq!(w.perception().cell(SECRET), CellView::Remembered(wall));
}

#[test]
fn a_cell_seen_again_is_remembered_as_it_is_now() {
    let mut w = world();
    remembered_as_it_is(&mut w, DOOR);
    let player = w.state.player;
    w.swing_open(player, DOOR, &mut Vec::new());
    stand_at(&mut w, IN_THE_ROOM);
    run(&mut w, "wait");
    assert!(w.perception().is_visible(DOOR), "seen again");
    stand_at(&mut w, IN_THE_CORRIDOR);
    run(&mut w, "wait");
    let open = terrain(&w, "door_open");
    assert_eq!(w.perception().cell(DOOR), CellView::Remembered(open));
}

/// The player walled in where they stand, so that nothing else is in sight.
fn walled_in(w: &mut World) {
    let content = w.content().clone();
    let (wall, me) = (terrain(w, "wall"), w.player_pos());
    for dir in crate::geom::Dir::ALL {
        w.state
            .current_mut()
            .put_terrain(&content, me.step(dir), wall);
    }
    run(w, "wait");
}

/// The dead laid in a grave are decoration (`graves.rs`): a place the player remembers is
/// remembered with its grave, as a level made with the grave would be.
#[test]
fn a_grave_dug_out_of_sight_is_remembered_dug() {
    let mut w = crate::test_support::world("mausoleum");
    let burial = (w
        .content()
        .level("mausoleum")
        .and_then(|l| l.burial.clone()))
    .expect("burial");
    let plot = burial.places[0];
    walled_in(&mut w);
    remembered_as_it_is(&mut w, plot);
    let dead = Fallen {
        name: "Osk".into(),
        race: "halfling".into(),
        death: "Killed by a kobold".into(),
        ..Fallen::default()
    };
    w.set_graveyard(vec![dead], Vec::new());
    let grave = terrain(&w, "gravestone");
    assert_eq!(now(&w, plot), grave);
    assert_eq!(w.perception().cell(plot), CellView::Remembered(grave));
}

#[test]
fn a_save_reloaded_has_the_same_state_hash() {
    let mut w = world();
    remembered_as_it_is(&mut w, DOOR);
    let player = w.state.player;
    w.swing_open(player, DOOR, &mut Vec::new());
    run(&mut w, "wait");
    let back = crate::save::decode(&crate::save::encode(&w), w.content().clone()).expect("loads");
    assert_eq!(back.state_hash(), w.state_hash());
}

#[test]
fn a_save_reloaded_remembers_a_door_opened_out_of_sight_shut() {
    let mut w = world();
    let shut = remembered_as_it_is(&mut w, DOOR);
    let player = w.state.player;
    w.swing_open(player, DOOR, &mut Vec::new());
    run(&mut w, "wait");
    let back = crate::save::decode(&crate::save::encode(&w), w.content().clone()).expect("loads");
    assert_eq!(back.perception().cell(DOOR), CellView::Remembered(shut));
}

/// The compile-time guarantee (#3269): a level's terrain is a [`Terrain`](super::terrain::Terrain)
/// whose fields are private to `terrain.rs`, so code anywhere else reads the cells and changes
/// them only through its methods, each of which keeps the memory right. A `compile_fail` doctest
/// cannot state this: a doctest is another crate, which sees no `pub(crate)` item either, so it
/// would pass with the fields `pub(crate)` too. This reads the type's own source instead.
#[test]
fn no_field_of_a_level_s_terrain_is_public() {
    let source = include_str!("terrain.rs");
    let body = (source.split("pub struct Terrain {").nth(1))
        .and_then(|rest| rest.split("\n}").next())
        .expect("the type");
    let public: Vec<_> = (body.lines().map(str::trim_start))
        .filter(|line| line.starts_with("pub"))
        .collect();
    assert!(public.is_empty(), "{public:?}");
}
