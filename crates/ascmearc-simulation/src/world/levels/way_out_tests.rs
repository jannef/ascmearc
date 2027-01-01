//! Climbing out through a hidden way reveals it: Ūtgang's top floor climbs out into its cave in the
//! hills beside Fyrdelf's mouth, right above, hidden until the player first comes there; then it is
//! marked on their map, named, and a way back in. Coming out any other way reveals nothing.

use crate::chunk::Chunk;
use crate::content::SURFACE;
use crate::dump::{self, Layer};
use crate::test_support::{
    CONTENT, act, alone, builtin, replays_and_saves, stand_and_look, times_said,
};
use crate::world::*;

fn locations(world: &World) -> String {
    dump::layer_rows(world, Layer::Locations).join("\n")
}

/// Ūtgang's way in on the Ascmearc.
fn way_in() -> Pos {
    let (at, hidden) = (CONTENT.hidden_location("ascmearc", "utgang")).expect("hidden");
    assert_eq!(hidden.to.as_deref(), Some("utgang:0"));
    at
}

/// How often the player was told that the way in is marked.
fn marked(w: &World) -> usize {
    times_said(w, "You mark Ūtgang on your map.")
}

#[test]
fn climbing_out_of_a_hidden_way_in_marks_it_on_the_map() {
    let at = way_in();
    let mut w = World::new(builtin(), "utgang", None).expect("a run");
    assert_eq!(w.state.here().id, "utgang:1");
    assert!(!w.state.revealed.contains("utgang"));
    let stair = w.player_pos();
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.player_pos(), stair, "out right above");
    assert_eq!(
        Chunk::of(stair),
        Chunk::new(at.x, at.y),
        "on the way in's square"
    );
    assert!(w.state.revealed.contains("utgang"));
    assert_eq!(marked(&w), 1);
    assert_eq!(w.state.here().id, "utgang:0");
    let mouth = w.own_landing(at).expect("found, its own landing");
    assert!(!w.perception.is_visible(mouth));
    assert_eq!(w.state.current().terrain.remembered(mouth), None, "unseen");
    alone(&mut w);
    stand_and_look(&mut w, mouth);
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, "ascmearc");
    let line = format!("({}, {}) Ūtgang", at.x, at.y);
    assert!(locations(&w).contains(&line), "{}", locations(&w));
}

#[test]
fn a_way_in_revealed_leads_back_in_and_is_marked_once() {
    let w = World::new(builtin(), "utgang", None).expect("a run");
    let (mut w, _) = replays_and_saves(w, "ascend descend");
    assert_eq!(w.state.here().id, "utgang:1");
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(marked(&w), 1, "said only the once");
}

#[test]
fn arriving_on_the_overworld_any_other_way_reveals_nothing() {
    let content = builtin();
    // Out of Fyrdelf, the square beside, by its own mouth.
    let mut w = World::new(content.clone(), "ascmearc", None).expect("a run");
    w.travel("fyrdelf:1", None).expect("down into Fyrdelf");
    alone(&mut w);
    act(&mut w, "ascend levelup:auto");
    assert_eq!(w.state.here().id, "fyrdelf:0");
    assert_eq!(w.state.current_level, SURFACE);
    to_the_map(&mut w);
    assert!(!w.state.revealed.contains("utgang"));
    assert!(!locations(&w).contains("Ūtgang"));
    // Out of Dēaþwīc, open to all.
    let mut w = World::new(content, "deathwic", None).expect("a run");
    act(&mut w, "ascend levelup:auto");
    assert_eq!(w.state.here().id, "deathwic:0");
    to_the_map(&mut w);
    assert!(w.state.revealed.is_empty());
}

/// Out of an entrance to the map, nobody about to refuse it.
fn to_the_map(w: &mut World) {
    alone(w);
    act(w, "ascend");
    assert_eq!(w.perception().level_id(), "ascmearc");
}
