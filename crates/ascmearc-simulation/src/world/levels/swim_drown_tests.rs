//! Deep water's paper and its swimming creatures (`world/levels/swim.rs`).

use crate::content::Trait;
use crate::test_support::{actor_at, carried, gives, run, scene, stand_and_look, times_said_part};
use crate::world::creatures::ai::Route;
use crate::world::*;

/// A pond between the player, on its east shore, and a creature on its west, and paper that a turn
/// in deep water always ruins.
fn world(creature: &str) -> (World, ActorId) {
    let w = scene(
        "
#########
#.......#
#.~~~~~.#
#c~~~~~@#
#.~~~~~.#
#.......#
#########
",
    )
    .legend('~', "terrain = \"deep_water\"")
    .legend('c', &format!("creature = \"{creature}\""))
    .in_campaign("showcase")
    .start("hp = 60000")
    .edit(
        "rules/swim",
        "paper = { made = 2, failed = 20 }",
        "paper = { made = 100, failed = 100 }",
    )
    .world();
    let them = actor_at(&w, 1, 3);
    (w, them)
}

fn water(w: &World, p: Pos) -> bool {
    w.content().terrain(w.state.current().terrain[p]).swim
}

/// The player alone, in the water or ashore, with 3 scrolls, a book, 2 rocks, and the letter a
/// quest asks for.
fn laden(afloat: bool) -> World {
    let (mut w, kobold) = world("kobold");
    w.state.actors.remove(&kobold);
    for (id, count) in [
        ("scroll_of_identify", 3),
        ("book", 1),
        ("rock", 2),
        ("sealed_letter", 1),
    ] {
        gives(&mut w, id, count);
    }
    if afloat {
        stand_and_look(&mut w, Pos::new(4, 3));
    }
    w
}

#[test]
fn a_turn_in_deep_water_ruins_one_of_each_stack_of_paper() {
    let mut w = laden(true);
    run(&mut w, "wait");
    assert_eq!(carried(&w, "scroll_of_identify"), 2);
    assert_eq!(carried(&w, "book"), 0);
    assert_eq!(carried(&w, "rock"), 2, "stone is no paper");
    assert_eq!(times_said_part(&w, "is soaked through and ruined."), 2);
}

#[test]
fn the_water_never_ruins_a_quests_object() {
    let mut w = laden(true);
    let letter = w.content().object_id("sealed_letter").expect("letter");
    assert!(w.quest_objects().contains(&letter), "a quest asks for it");
    run(&mut w, "wait");
    assert_eq!(carried(&w, "sealed_letter"), 1);
}

#[test]
fn on_dry_land_no_paper_is_ruined() {
    let mut w = laden(false);
    run(&mut w, "wait");
    assert_eq!(carried(&w, "scroll_of_identify"), 3);
}

#[test]
fn one_that_cannot_swim_goes_around_the_pond_and_a_swimmer_goes_through() {
    for (creature, swims) in [("kobold", false), ("crocodile", true)] {
        let (w, id) = world(creature);
        assert_eq!(w.has_trait(id, Trait::Aquatic), swims);
        let ways: &[Dir] = if swims { &[Dir::E] } else { &[Dir::N, Dir::S] };
        let route = w.route_to_shore(id, w.player_pos(), 1);
        assert!(
            ways.iter().any(|&d| route == Route::Step(d)),
            "{creature}: {route:?}"
        );
    }
}

#[test]
fn a_swimmer_chases_through_the_water() {
    let (mut w, crocodile) = world("crocodile");
    crate::test_support::noticed(&mut w);
    run(&mut w, "wait*2");
    assert!(water(&w, w.state.actors[&crocodile].pos));
}

#[test]
fn deep_water_is_open_to_a_swimmer_alone_at_a_plain_steps_price() {
    let (w, crocodile) = world("crocodile");
    let terrain = |id: &str| w.content().terrain(w.content().terrain_id(id).expect(id));
    let deep = terrain("deep_water");
    assert!(w.open_to(crocodile, deep));
    let floor = w.step_price(crocodile, terrain("floor"), false);
    assert_eq!(w.step_price(crocodile, deep, false), floor);
    let (w, kobold) = world("kobold");
    assert!(!w.open_to(kobold, deep));
}
