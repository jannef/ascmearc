//! Knock, the Transmutation spell (`world/fixtures/knock.rs`): anyone who has learned it
//! casts it at the lock beside them, and the lock springs open; nothing opens of itself. Where
//! nothing locked stands it is refused, with no time and no mana. No miscasts here
//! (`Scene::without_miscasts`).

use crate::ability::{Ability, Unavailable};
use crate::beside::Target;
use crate::test_support::{Scene, last_text, run, scene};
use crate::world::magic::caster_tests::learn;
use crate::world::*;

/// A lit room, a human with no class: a locked door north of the player (`D`, 2,0), a locked
/// coffer north-east (`L`, 3,1), open floor east.
fn room() -> Scene {
    scene("##D#####\n#..L...#\n#.@....#\n########")
        .legend('D', "terrain = \"door_closed\", locked = true")
        .legend(
            'L',
            "terrain = \"chest\", locked = true, objects = [\"bread\"]",
        )
}

const DOOR: Pos = Pos::new(2, 0);
const CHEST: Pos = Pos::new(3, 1);

fn world() -> World {
    room()
        .start("hp = 500\nmana = 40")
        .without_miscasts()
        .seed(3)
        .world()
}

fn cast_at(w: &mut World, at: Pos) {
    run(w, &format!("use:knock:{},{}", at.x, at.y));
}

#[test]
fn a_learned_knock_unlocks_a_door() {
    let mut w = world();
    learn(&mut w, "knock");
    // One step north: the door beside the player.
    run(&mut w, "move:N");
    cast_at(&mut w, DOOR);
    assert!(!w.state.current().locks.contains_key(&DOOR));
}

#[test]
fn knock_springs_a_chest_lock_and_opens_nothing() {
    let mut w = world();
    learn(&mut w, "knock");
    cast_at(&mut w, CHEST);
    assert_eq!(last_text(&w), "The lock springs open with a click.");
    assert!(!w.state.current().locks.contains_key(&CHEST));
    let shut = w.content().terrain(w.state.current().terrain[CHEST]);
    assert!(shut.is_shut_chest(), "still shut");
}

#[test]
fn knock_is_refused_with_no_time_or_mana_where_nothing_is_locked() {
    let mut w = world();
    learn(&mut w, "knock");
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    cast_at(&mut w, Pos::new(3, 2));
    assert_eq!(last_text(&w), "There is no lock there to spring.");
    assert_eq!((w.state.turn, w.state.player().mana), (turn, mana));
}

#[test]
fn knock_reaches_only_the_cell_beside_the_caster() {
    let mut w = world();
    learn(&mut w, "knock");
    cast_at(&mut w, DOOR);
    assert!(w.state.current().locks.contains_key(&DOOR));
}

#[test]
fn the_menu_greys_knock_with_no_lock_beside_the_caster() {
    let mut w = world();
    learn(&mut w, "knock");
    // Three steps east: no door or chest beside the player.
    run(&mut w, "move:E*3");
    w.perceive(&mut Vec::new());
    let knock = Ability::Spell(w.content().spell_id("knock").expect("Knock"));
    let row = (w.perception().abilities().into_iter()).find(|a| a.ability == knock);
    assert_eq!(
        row.map(|a| a.unavailable),
        Some(Some(Unavailable::NoTarget(Target::Lock)))
    );
}
