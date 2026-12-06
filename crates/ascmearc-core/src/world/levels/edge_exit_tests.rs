//! Arriving opposite where you left (`edge_exit.rs`): leave an area by its east side, step east
//! on the overworld, and `>` arrives on the next area's west side at the same place; any other
//! action drops it; it survives a save. The fixture is a small overworld of two forest cells
//! between the road and a meadow, mountains all round.

use crate::content::{ContentFiles, local_area_id};
use crate::mapgen::local::{Port, PortKind, SIZE, ports};
use crate::world::*;

/// A road start `@` with two forest cells and two plains east of it.
fn content() -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    // Journeys without weather or hunger: this is about travel.
    files.remove("data/weather.toml");
    files.remove("data/hunger.toml");
    files.insert(
        "campaigns/showcase/levels/overworld.toml",
        "name = \"Test Wilds\"\nkind = \"overworld\"\nmap = '''\nMMMMMMMM\nM@ff..HM\nMMMMMMMM\n'''\n\
         [legend]\n\".\" = \"plains\"\n\"f\" = \"forest\"\n\"M\" = \"mountains\"\n\
         \"@\" = { terrain = \"road\", spawn = \"player\" }\n\
         \"H\" = { terrain = \"hall\", to = \"hub\" }\n",
    );
    files.insert(
        "campaigns/showcase/scenarios/forest.toml",
        "name = \"Forest\"\nstart_level = \"overworld\"\n",
    );
    Arc::new(Content::load(&files).expect("test content loads"))
}

/// The first forest cell, east of the start.
const WEST: Pos = Pos::new(2, 1);

fn world() -> World {
    World::new(content(), "world", None).expect("world")
}

/// The way port on side `side` of the area of overworld cell `cell`.
fn way(world: &World, cell: Pos, side: Dir) -> Port {
    let at = (world.state.campaign.as_str(), world.state.seed);
    (ports(&world.content, at, &local_area_id(cell)).into_iter())
        .find(|p| p.side == side && p.kind == PortKind::Way)
        .expect("a way between two forest cells")
}

/// Puts the player on `pos` of their level.
fn put(world: &mut World, pos: Pos) {
    let level = world.state.current_level.clone();
    assert!(world.state.actor_at(&level, pos).is_none(), "{pos} is free");
    let player = world.state.player;
    world.state.actors.get_mut(&player).expect("the player").pos = pos;
    world.perceive(&mut Vec::new());
}

fn act(world: &mut World, action: Action) {
    assert!(world.apply(&action).took_turn, "{action:?}");
}

/// From the start: into the west forest's area, onto its east rim at `offset`, and off it.
fn leave_east_at(world: &mut World, offset: i32) {
    act(world, Action::Move(Dir::E));
    assert_eq!(world.player_pos(), WEST);
    act(world, Action::Descend);
    assert_eq!(world.state.current_level, local_area_id(WEST));
    put(world, Pos::new(SIZE.0 - 1, offset));
    act(world, Action::Move(Dir::E));
    assert_eq!(world.state.current_level, "overworld");
    assert_eq!(world.player_pos(), WEST);
}

#[test]
fn leaving_east_then_stepping_east_arrives_opposite() {
    let mut w = world();
    let port = way(&w, WEST, Dir::E);
    // The square across computes the same port.
    let east = WEST.step(Dir::E);
    let theirs = way(&w, east, Dir::W);
    assert_eq!((theirs.at, theirs.kind), (port.at, port.kind));
    leave_east_at(&mut w, port.at + 1);
    assert_eq!(w.state.edge_exit, Some((Dir::E, port.at + 1)));
    act(&mut w, Action::Move(Dir::E));
    assert_eq!(w.player_pos(), east);
    assert_eq!(
        w.state.edge_exit,
        Some((Dir::E, port.at + 1)),
        "kept by the step"
    );
    act(&mut w, Action::Descend);
    assert_eq!(w.state.current_level, local_area_id(east));
    assert_eq!(
        w.player_pos(),
        Pos::new(0, port.at + 1),
        "opposite the way out"
    );
    assert_eq!(w.state.edge_exit, None, "used");
}

#[test]
fn any_other_action_drops_the_edge_exit() {
    let east = WEST.step(Dir::E);
    let offset = way(&world(), WEST, Dir::E).at;
    // A wait on the cell left to.
    let mut w = world();
    leave_east_at(&mut w, offset);
    act(&mut w, Action::Wait);
    assert_eq!(w.state.edge_exit, None);
    act(&mut w, Action::Move(Dir::E));
    act(&mut w, Action::Descend);
    let usual = crate::mapgen::local::arrival(
        w.state.current().terrain.dense().expect("dense"),
        &w.content,
        Dir::W,
    );
    assert_eq!(Some(w.player_pos()), usual, "the usual arrival");
    // A step another way.
    let mut w = world();
    leave_east_at(&mut w, offset);
    act(&mut w, Action::Move(Dir::W));
    assert_eq!(w.state.edge_exit, None);
    // A second step.
    let mut w = world();
    leave_east_at(&mut w, offset);
    act(&mut w, Action::Move(Dir::E));
    assert!(w.state.edge_exit.is_some());
    act(&mut w, Action::Move(Dir::E));
    assert_eq!(w.player_pos(), east.step(Dir::E));
    assert_eq!(w.state.edge_exit, None);
    // `>` straight back into the area left: its middle, and the exit gone.
    let mut w = world();
    leave_east_at(&mut w, offset);
    act(&mut w, Action::Descend);
    assert_eq!(w.state.current().start, Some(w.player_pos()));
    assert_eq!(w.state.edge_exit, None);
}

#[test]
fn the_edge_exit_survives_a_save() {
    let offset = way(&world(), WEST, Dir::E).at;
    let mut a = world();
    leave_east_at(&mut a, offset);
    let saved = |w: &World| serde_json::to_value(w.state()).expect("serializes");
    assert!(saved(&a).get("edge_exit").is_some(), "saved");
    let mut b = crate::save::decode(&crate::save::encode(&a), a.content.clone()).expect("decodes");
    assert_eq!(b.state.edge_exit, Some((Dir::E, offset)));
    assert_eq!(a.state(), b.state());
    for action in [Action::Move(Dir::E), Action::Descend] {
        act(&mut a, action.clone());
        act(&mut b, action);
    }
    assert_eq!(a.state(), b.state());
    assert_eq!(b.player_pos(), Pos::new(0, offset));
    // Left out of a save when empty.
    assert!(saved(&b).get("edge_exit").is_none());
}
