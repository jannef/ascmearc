//! Daylight and moonlight indoors (#3483): the sky's light comes into a roofed room through an
//! open door, less at each step in, and stops where its reach ends, at night, and at a shut door.

use super::light_tests::check_invariants;
use super::sun_tests::sky_world;
use crate::geom::{Dir, Pos};
use crate::world::{Action, World};

/// A roofed room (`=`) with its door (`'`, open) straight south of the player (`P`).
const HUT: &str = "\
...............
.#############.
.#===========#.
.#====P======#.
.#####'#######.
...............
";

/// The sky's light keeps half at each step and goes two steps in.
const INDOORS: &str = "[indoors]\nkeep = 50\nreach = 2\n";

/// [`HUT`] on an outdoor level, or its twin underground where no sky reaches, at `time`, the
/// player's lantern lit (radius 3: the cells they see by it).
fn hut(kind: &str, time: &str) -> World {
    let mut w = sky_world(HUT, kind, [1, 1, 1], time, INDOORS);
    w.apply(&Action::UseTool);
    w
}

/// The base light (no lantern) on `p` outdoors and on the twin underground.
fn base_here_and_underground(outside: &World, cellar: &World, p: Pos) -> (bool, bool) {
    let (view, dark) = (outside.perception(), cellar.perception());
    let base = view.base_light(p).expect("seen by the lantern");
    (
        base == dark.base_light(p).expect("seen by the lantern"),
        base.is_dark(),
    )
}

#[test]
fn daylight_through_an_open_door_lights_the_room_near_it_and_not_deep_inside() {
    let (day, cellar) = (hut("outdoor", "12:00"), hut("dungeon", "12:00"));
    // One step in from the doorway: the sky's light.
    let (same, dark) = base_here_and_underground(&day, &cellar, Pos::new(6, 3));
    assert!(!same && !dark, "the sky's light beside the door");
    // Three steps in, past its reach: as dark as underground.
    let (same, _) = base_here_and_underground(&day, &cellar, Pos::new(9, 2));
    assert!(same, "no sky deep inside");
    check_invariants(&day).expect("light invariants");
}

#[test]
fn the_light_through_a_door_goes_with_the_sky_at_night() {
    let (night, cellar) = (hut("outdoor", "00:00"), hut("dungeon", "00:00"));
    let (same, _) = base_here_and_underground(&night, &cellar, Pos::new(6, 3));
    assert!(same, "no sky indoors at night");
    check_invariants(&night).expect("light invariants");
}

#[test]
fn a_door_shut_cuts_the_daylight() {
    let (mut day, cellar) = (hut("outdoor", "12:00"), hut("dungeon", "12:00"));
    day.apply(&Action::Close(Dir::S));
    let (same, _) = base_here_and_underground(&day, &cellar, Pos::new(6, 3));
    assert!(same, "no sky behind a shut door");
    check_invariants(&day).expect("light invariants");
}
