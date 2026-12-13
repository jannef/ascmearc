//! The quick leave (#474): `<` off any stairs on the walk goes up to the map at the square under
//! the player, unless a hostile creature is seen, or unseen within 10 cells (Chebyshev); refused,
//! it takes no time and names nobody. The fixture is Cēaptūn's square of the walk (no stairs,
//! peaceful townsfolk) with a kobold placed where each case needs it; dungeons, an outdoor level
//! off the walk, and the overworld are left as they were.

use crate::action::parse_actions;
use crate::content::{LevelKind, SURFACE, Stance};
use crate::replay::Replay;
use crate::test_support::{builtin as content, last_text as last, stand_at};
use crate::world::magic::caster_tests::kobold_at;
use crate::world::*;

/// What the player is told when the quick leave is refused.
const QUICK_LEAVE_REFUSED: &str = "You cannot slip away with enemies about.";

/// The town's square on its map, where the dev scenario starts, and its cell on the overworld.
const SQUARE: Pos = Pos::new(46, 17);
const TOWN_CELL: Pos = Pos::new(18, 28);

/// How near an unseen hostile stops the quick leave.
fn reach(w: &World) -> i32 {
    w.content().tuning().quick_leave.reach
}

/// The Ascmearc's run come down from the map into Cēaptūn's square of the walk, the player
/// stood on the town's square.
fn town() -> World {
    let mut w = World::new(content(), "ascmearc", None).expect("the Ascmearc");
    stand_at(&mut w, TOWN_CELL);
    assert_eq!(act(&mut w, "descend"), [true]);
    let (_, origin) = crate::world::levels::surface::level_at(&w.state, &w.content, "ceaptun")
        .expect("the town on the walk");
    stand_at(&mut w, Pos::new(origin.x + SQUARE.x, origin.y + SQUARE.y));
    w.perceive(&mut Vec::new());
    w
}

fn act(world: &mut World, actions: &str) -> Vec<bool> {
    let actions = parse_actions(actions).expect("actions");
    actions.iter().map(|a| world.apply(a).took_turn).collect()
}

/// `<` is refused: no time passes, the player stays, and the line names nobody.
fn refused(w: &mut World) {
    let before = w.state.time;
    assert_eq!(act(w, "ascend"), [false]);
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.state.time, before, "no time");
    assert_eq!(last(w), QUICK_LEAVE_REFUSED);
}

/// `<` leaves the town for its overworld cell.
fn leaves(w: &mut World) {
    assert_eq!(act(w, "ascend"), [true]);
    assert_eq!(w.state.current_level, "ascmearc");
    assert_eq!(w.player_pos(), TOWN_CELL);
    assert_eq!(last(w), "You return to the Ascmearc.");
}

#[test]
fn the_town_is_left_at_once_when_no_enemy_is_about() {
    let mut w = town();
    // The townsfolk are about, peaceful: they do not stop it.
    let here = w.player_pos();
    let player = w.state.player;
    let near = (w.state.actors.values())
        .filter(|a| a.id != player && a.level == SURFACE)
        .filter(|a| a.pos.chebyshev(here) <= reach(&w))
        .map(|a| a.id)
        .collect::<Vec<_>>();
    assert!(!near.is_empty(), "someone near the square");
    assert!(near.iter().all(|&a| w.stance(player, a) != Stance::Hostile));
    let before = w.state.time;
    leaves(&mut w);
    assert!(w.state.time > before, "it takes the time of stairs");
}

#[test]
fn a_hostile_creature_in_sight_stops_it_however_far() {
    let mut w = town();
    let kobold = kobold_at(&mut w, (14, 0), 10);
    let at = w.state.actors[&kobold].pos;
    assert!(w.perception.sees_actors_at(at), "in sight on the square");
    assert!(at.chebyshev(w.player_pos()) > reach(&w));
    refused(&mut w);
    // Gone, the way is clear again.
    w.state.actors.remove(&kobold);
    leaves(&mut w);
}

#[test]
fn a_hidden_hostile_creature_within_ten_cells_stops_it_and_one_farther_does_not() {
    let mut w = town();
    // In the Gæsthūs behind its closed door, ten rows south of the square: unseen.
    let kobold = kobold_at(&mut w, (-6, 10), 10);
    let at = w.state.actors[&kobold].pos;
    assert!(!w.perception.sees_actors_at(at), "unseen indoors");
    assert_eq!(at.chebyshev(w.player_pos()), reach(&w));
    refused(&mut w);
    // One row farther, eleven away: it does not count.
    w.state.actors.get_mut(&kobold).expect("the kobold").pos = Pos::new(at.x, at.y + 1);
    w.perceive(&mut Vec::new());
    assert!(!w.perception.sees_actors_at(Pos::new(at.x, at.y + 1)));
    leaves(&mut w);
}

#[test]
fn stairs_under_the_player_are_taken_as_ever_and_other_levels_need_them() {
    // A dungeon level: `<` off the stairs is no way up.
    let mut w = World::new(content(), "showcase", None).expect("the showcase");
    let level = w.state.current_level.clone();
    assert_eq!(w.state.current().record.kind, LevelKind::Dungeon);
    assert_eq!(act(&mut w, "ascend"), [false]);
    assert_eq!(last(&w), "You see no way up here.");
    assert_eq!(w.state.current_level, level);
    // The showcase's courtyard is outdoors but no overworld cell leads into it: stairs only.
    let mut w = World::new(content(), "courtyard", None).expect("the courtyard");
    assert_eq!(w.state.current().record.kind, LevelKind::Outdoor);
    assert_eq!(act(&mut w, "ascend"), [false]);
    assert_eq!(last(&w), "You see no way up here.");
    // The overworld itself has nowhere further up.
    let mut w = World::new(content(), "ascmearc", None).expect("the Ascmearc");
    assert_eq!(act(&mut w, "ascend"), [false]);
    assert_eq!(last(&w), "You see no way up here.");
    // A local area a scenario starts in, off the walk: no way up either.
    let mut w = World::new(content(), "forest", None).expect("the forest");
    assert_eq!(act(&mut w, "ascend"), [false]);
    assert_eq!(last(&w), "You see no way up here.");
}

#[test]
fn a_quick_leave_replays_exactly() {
    let content = content();
    let mut w = World::new(content.clone(), "ascmearc", None).expect("the Ascmearc");
    let mut replay = Replay::new(&w);
    let actions = "move:E*6 descend ascend move:E descend ascend";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(w.state.current_level, "ascmearc");
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
