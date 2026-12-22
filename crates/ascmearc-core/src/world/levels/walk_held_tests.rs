//! The surface held while the player is on the map (`walk_map.rs`): `<` leaves the walk
//! loaded and frozen, `>` straight back down finds it as it was with the player on the cell they
//! left from, and the first step on the map stores it whole.
//!
//! The walk starts on the road at the map's `@`, (48, 23).

use crate::action::parse_actions;
use crate::chunk::{CHUNK, Chunk};
use crate::content::SURFACE;
use crate::geom::Pos;
use crate::test_support::world;
use crate::world::World;
use crate::world::magic::caster_tests::kobold_at;
use crate::world::turn::record::Residency;

/// The walk at its start, its ring made (as `walk_map_tests.rs`'s).
fn walk() -> World {
    let mut w = world("walk");
    let mut count = usize::MAX;
    while w.state.current().chunks.len() != count {
        count = w.state.current().chunks.len();
        w.refocus();
    }
    w
}

/// Applies `actions`, each whether it took a turn.
fn act(w: &mut World, actions: &str) -> Vec<bool> {
    let actions = parse_actions(actions).expect("actions");
    actions.iter().map(|a| w.apply(a).took_turn).collect()
}

/// The walk with the player put on a walkable cell off the middle of their square (the start
/// is its middle), where no arrival would put them.
fn walk_off_the_middle() -> World {
    let mut w = walk();
    let here = w.player_pos();
    let level = w.state.current();
    let off = (-7..=7)
        .flat_map(|dy| (-7..=7).map(move |dx| Pos::new(here.x + dx, here.y + dy)))
        .filter(|p| p.chebyshev(here) == 7)
        .find(|p| {
            (level.terrain_at(*p)).is_some_and(|t| w.content.terrain(t).walkable)
                && w.state.actor_at(SURFACE, *p).is_none()
        })
        .expect("a walkable cell");
    assert_eq!(act(&mut w, &format!("goto:{},{}", off.x, off.y)), [false]);
    assert_eq!(w.player_pos(), off);
    w
}

/// The transient things of the walk set up around the player: a kobold out of sight in
/// focus, a burning cell, and a footprint in the snow, each where it is.
fn transients(w: &mut World) -> (crate::world::ActorId, Pos, Pos) {
    let here = w.player_pos();
    // A kobold out of sight and reach (the quick leave is refused with one about), in focus.
    let kobold = kobold_at(w, (0, CHUNK), 10);
    w.perceive(&mut Vec::new());
    let at = w.state.actors[&kobold].pos;
    assert!(
        !w.perception.sees_actors_at(at),
        "the kobold is out of sight"
    );
    // The nearest cell that burns, 20 cells away or more, set alight.
    let level = w.state.current();
    let burns = |p: &Pos| {
        (level.terrain_at(*p)).is_some_and(|t| w.content.terrain(t).burn.is_some())
            && p.chebyshev(here) >= 20
    };
    let fire = (20..60)
        .flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))))
        .map(|(dx, dy)| Pos::new(here.x + dx, here.y + dy))
        .find(burns)
        .expect("a cell that burns");
    let kind = w.content.damage_type_id("fire");
    w.ignite(kind, &[fire]);
    assert!(w.state.current().is_burning(fire));
    // A footprint beside the player.
    let print = Pos::new(here.x + 1, here.y);
    let now = w.state.time;
    (w.state.current_mut().snow_marks).insert(print, crate::snow::Mark::cleared(now));
    (kobold, fire, print)
}

#[test]
fn up_and_straight_down_puts_the_player_on_the_cell_they_left_from() {
    let mut w = walk_off_the_middle();
    let here = w.player_pos();
    assert_eq!(act(&mut w, "ascend descend"), [true; 2]);
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.player_pos(), here);
}

#[test]
fn up_and_straight_down_finds_a_creature_a_fire_and_a_footprint_as_they_were() {
    let mut w = walk_off_the_middle();
    let (kobold, fire, print) = transients(&mut w);
    let at = w.state.actors[&kobold].pos;
    assert_eq!(act(&mut w, "ascend descend"), [true; 2]);
    assert_eq!(
        w.state.actors[&kobold].pos, at,
        "the kobold stands where it stood"
    );
    assert!(w.state.current().is_burning(fire), "the fire burns on");
    let marks = &w.state.current().snow_marks;
    assert!(marks.contains_key(&print), "the footprint is there");
}

#[test]
fn while_on_the_map_the_surface_stays_loaded_and_frozen_until_a_step() {
    let mut w = walk();
    let loaded = w.state.levels[SURFACE].terrain.loaded().count();
    assert_eq!(act(&mut w, "ascend"), [true]);
    let level = &w.state.levels[SURFACE];
    assert_eq!(level.terrain.loaded().count(), loaded);
    for c in level.terrain.loaded() {
        assert!(level.chunks[&c].frozen_at.is_some(), "{c:?} frozen");
    }
    assert_eq!(act(&mut w, "move:E"), [true]);
    let level = &w.state.levels[SURFACE];
    assert_eq!(level.terrain.loaded().count(), 0);
}

#[test]
fn a_map_step_away_and_back_stores_the_surface_and_loads_it_back() {
    let mut w = walk_off_the_middle();
    let (kobold, fire, _) = transients(&mut w);
    let at = w.state.actors[&kobold].pos;
    let c = Chunk::of(fire);
    assert_eq!(act(&mut w, "ascend move:E"), [true; 2]);
    assert_eq!(w.state.levels[SURFACE].residency(c), Residency::Stored);
    assert_eq!(act(&mut w, "move:W descend"), [true; 2]);
    assert_eq!(w.state.levels[SURFACE].residency(c), Residency::Loaded);
    assert_eq!(
        w.state.actors[&kobold].pos, at,
        "the kobold stands where it stood"
    );
    assert!(w.state.current().is_burning(fire), "the fire burns on");
}

#[test]
fn a_save_on_the_map_with_the_surface_held_loads_the_same_and_comes_down_the_same() {
    let mut w = walk_off_the_middle();
    transients(&mut w);
    assert_eq!(act(&mut w, "ascend"), [true]);
    let content = w.content.clone();
    let mut back = crate::save::decode(&crate::save::encode(&w), content).expect("decodes");
    assert_eq!(back.state_hash(), w.state_hash());
    assert_eq!(act(&mut w, "descend"), [true]);
    assert_eq!(act(&mut back, "descend"), [true]);
    assert_eq!(back.state_hash(), w.state_hash());
}
