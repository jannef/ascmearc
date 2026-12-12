//! The sun's and the moons' shade stored on the current level (`light/shade.rs`): a turn reads
//! it instead of marching it, and it follows the sky and the terrain. A debug assertion checks
//! every read against a fresh march, so these tests also check that it is right.

use super::sun_tests::{field, sky_world};
use crate::action::Rest;
use crate::light::MARCHES;
use crate::light::shade::FILLS;
use crate::time::Duration;
use crate::world::*;

/// How many shades were marched for a reader while `f` ran.
fn marches(f: impl FnOnce()) -> u32 {
    MARCHES.with(|n| n.set(0));
    f();
    MARCHES.with(std::cell::Cell::get)
}

/// An open field with a bush (2 tall) at (10, 3) and the player at (10, 7), outdoors at `time`
/// (30° N, an untilted world: the sun stands 60° high in the south at noon).
fn bush_field(time: &str) -> World {
    let map = field(21, 9, &[(10, 3, 'b'), (10, 7, '@')]);
    sky_world(&map, "outdoor", [1, 1, 1], time, "")
}

fn sunlit(w: &World, p: Pos) -> bool {
    let view = w.perception();
    (view.light_sources().iter())
        .filter(|s| matches!(s.emitter, crate::perception::Emitter::Sun(_)))
        .any(|s| s.contributions.iter().any(|(q, _)| *q == p))
}

#[test]
fn a_turn_in_the_sun_marches_no_shade() {
    let mut w = bush_field("08:00");
    assert!(w.perception().sun().is_some_and(|s| s.is_up()));
    assert_eq!(marches(|| drop(w.apply(&Action::Wait))), 0);
}

#[test]
fn the_shade_follows_the_sun_through_the_day_unmarched() {
    let mut w = bush_field("05:00");
    for _ in 0..90 {
        let marched = marches(|| drop(w.apply(&Action::SkipTime(Duration::minutes(10)))));
        assert_eq!(marched, 0, "at {:?}", w.state().time);
    }
}

#[test]
fn a_rest_across_the_sunset_marches_the_shade_only_as_the_player_looks() {
    // The low sun's march changes again and again; a rest's turns pass without perception.
    let mut w = bush_field("16:00");
    FILLS.with(|n| n.set(0));
    w.apply(&Action::Rest(Rest::For(Duration::hours(3))));
    assert!(
        !w.perception().sun().is_some_and(|s| s.is_up()),
        "rested past sunset"
    );
    let fills = FILLS.with(std::cell::Cell::get);
    assert!(fills <= 1, "the shade marched {fills} times");
}

#[test]
fn a_bush_planted_in_the_sun_shades_the_cell_behind_it() {
    let mut w = bush_field("12:00");
    // The noon sun stands in the south: a bush 2 tall shades the cell north of it.
    let (bush, behind) = (Pos::new(4, 5), Pos::new(4, 4));
    assert!(sunlit(&w, behind));
    let id = w.content().terrain_id("bush").expect("bush");
    w.set_terrain(bush, id);
    let marched = marches(|| drop(w.apply(&Action::Wait)));
    assert!(!sunlit(&w, behind), "the bush's shade");
    assert_eq!(marched, 0);
}
