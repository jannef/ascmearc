//! The quick leave: `<` off any stairs on the walk goes up to the map at the square under
//! the player, unless a hostile creature is seen, or unseen within 10 steps by a way; refused,
//! it takes no time and names nobody. The fixture is the walk's start, on open grass; dungeons, an
//! outdoor level off the walk, and the overworld are left as they were.

use crate::content::{LevelKind, SURFACE, Stance};
use crate::test_support::walk::{anchor, walk};
use crate::test_support::{
    Noticed, act, beside, builtin as content, kobold_at, last_text as last, replays_and_saves,
};
use crate::world::*;

/// What the player is told when the quick leave is refused.
const QUICK_LEAVE_REFUSED: &str = "You cannot slip away with enemies about.";

/// How near an unseen hostile stops the quick leave.
fn reach(w: &World) -> i32 {
    w.content().tuning().quick_leave.reach
}

/// The walk at its start, the player on a field of grass, and the square's cell on the map.
fn field() -> (World, Pos) {
    let mut w = walk();
    let (here, c) = (w.player_pos(), anchor(&w));
    let grass = w.content.terrain_id("grass").expect("grass");
    let field = (-2..=2).flat_map(|dy| (-2..=16).map(move |dx| (dx, dy)));
    let field: Vec<Pos> = field
        .map(|(x, y)| Pos::new(here.x + x, here.y + y))
        .collect();
    w.set_terrain_on(SURFACE, field.into_iter().map(|p| (p, grass)));
    w.perceive(&mut Vec::new());
    (w, Pos::new(c.x, c.y))
}

/// `<` is refused: no time passes, the player stays, and the line names nobody.
fn refused(w: &mut World) {
    let before = w.state.time;
    assert!(!act(w, "ascend").took_turn);
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.state.time, before, "no time");
    assert_eq!(last(w), QUICK_LEAVE_REFUSED);
}

/// `<` leaves the walk for its square's cell `up` on the map.
fn leaves(w: &mut World, up: Pos) {
    assert!(act(w, "ascend").took_turn);
    assert_eq!(w.state.current().kind(), LevelKind::Overworld);
    assert_eq!(w.player_pos(), up);
    assert_eq!(last(w), "You return to the Wildlands.");
}

#[test]
fn the_walk_is_left_at_once_when_no_enemy_is_about() {
    let (mut w, up) = field();
    // Someone peaceful beside the player does not stop it.
    let hermit = beside(&mut w, "hermit", Dir::E, 10, Noticed::Each);
    assert_ne!(w.stance(w.state.player, hermit), Stance::Hostile);
    let before = w.state.time;
    leaves(&mut w, up);
    assert!(w.state.time > before, "it takes the time of stairs");
}

#[test]
fn a_hostile_creature_in_sight_stops_it_however_far() {
    let (mut w, up) = field();
    let kobold = kobold_at(&mut w, (14, 0), 10);
    w.perceive(&mut Vec::new());
    let at = w.state.actors[&kobold].pos;
    assert!(w.perception.sees_actors_at(at), "in sight on the grass");
    assert!(at.chebyshev(w.player_pos()) > reach(&w));
    refused(&mut w);
    // Gone, the way is clear again.
    w.state.actors.remove(&kobold);
    leaves(&mut w, up);
}

#[test]
fn a_hidden_hostile_creature_within_reach_by_a_way_stops_it_and_no_other_does() {
    let (mut w, up) = field();
    let (here, reach) = (w.player_pos(), reach(&w));
    // In a cell two long, its door shut or none: unseen.
    let wall = w.content.terrain_id("wall").expect("walls");
    let walls = (-1..=1).flat_map(|dy| (reach - 1..=reach + 2).map(move |dx| (dx, dy)));
    let walls: Vec<Pos> = (walls.filter(|&(x, y)| y != 0 || x == reach - 1 || x == reach + 2))
        .map(|(x, y)| Pos::new(here.x + x, here.y + y))
        .collect();
    w.set_terrain_on(SURFACE, walls.into_iter().map(|p| (p, wall)));
    let door = w.content.terrain_id("door_closed").expect("a door");
    let rows = [
        (reach, Some(door), true),
        (reach + 1, Some(door), false),
        (reach, None, false),
    ];
    for (away, door, stops) in rows {
        let mut w = w.clone();
        let at = Pos::new(here.x + reach - 1, here.y);
        w.set_terrain_on(SURFACE, door.map(|door| (at, door)));
        let kobold = kobold_at(&mut w, (away, 0), 10);
        w.perceive(&mut Vec::new());
        let at = w.state.actors[&kobold].pos;
        assert_eq!(at.chebyshev(here), away);
        assert!(!w.perception.sees_actors_at(at), "unseen at {away}");
        if stops {
            refused(&mut w);
        } else {
            leaves(&mut w, up);
        }
    }
}

#[test]
fn stairs_under_the_player_are_taken_as_ever_and_other_levels_need_them() {
    // A dungeon level: `<` off the stairs is no way up.
    let mut w = World::new(content(), "showcase", None).expect("the showcase");
    let level = w.state.current_level.clone();
    assert_eq!(w.state.current().kind(), LevelKind::Dungeon);
    assert!(!act(&mut w, "ascend").took_turn);
    assert_eq!(last(&w), "You see no way up here.");
    assert_eq!(w.state.current_level, level);
    // The showcase's courtyard is outdoors but no overworld cell leads into it: stairs only.
    let mut w = World::new(content(), "courtyard", None).expect("the courtyard");
    assert_eq!(w.state.current().kind(), LevelKind::Outdoor);
    assert!(!act(&mut w, "ascend").took_turn);
    assert_eq!(last(&w), "You see no way up here.");
    // The overworld itself has nowhere further up.
    let mut w = World::new(content(), "ascmearc", None).expect("the Ascmearc");
    assert!(!act(&mut w, "ascend").took_turn);
    assert_eq!(last(&w), "You see no way up here.");
    // A local area a scenario starts in, off the walk: no way up either.
    let mut w = World::new(content(), "forest", None).expect("the forest");
    assert!(!act(&mut w, "ascend").took_turn);
    assert_eq!(last(&w), "You see no way up here.");
}

#[test]
fn a_quick_leave_replays_exactly() {
    let w = World::new(content(), "ascmearc", None).expect("the Ascmearc");
    let (w, _) = replays_and_saves(w, "move:S*6 descend ascend move:E descend ascend");
    assert_eq!(w.state.current_level, "ascmearc");
}
