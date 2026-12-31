//! The map and the walk (`docs/design/continuous-world.md` §9.1, §9.5, §13 O17a): on the `walk`
//! dev scenario's run, `<` on the surface goes up to the map at the square under the player, the
//! surface frozen, and stored whole once they step on the map, and `>` on the map comes down into the
//! walk as an arrival, on the side they came from.
//!
//! The walk starts on the road at the map's `@`, (48, 23): the road runs on east two squares, and
//! the Hall (a location) is two squares west.

use crate::action::parse_actions;
use crate::chunk::{CHUNK, Chunk};
use crate::content::{Placed, SURFACE};
use crate::geom::{Dir, Pos};
use crate::replay::Replay;
use crate::test_support::walk::{cell, turns, walk};
use crate::test_support::{alone, kobold_at, last_text, placed_cell, quiet, stand_at, world};
use crate::world::World;
use crate::world::test_actors::of_level;
use crate::world::turn::record::Residency;

/// The walk's start, a square of the map.
const START: Chunk = Chunk::new(48, 23);

fn anchor(w: &World) -> Chunk {
    w.state.levels[SURFACE].anchor.expect("an anchor")
}

/// The surface's chunks made, each with where it is.
fn made(w: &World) -> Vec<(Chunk, Residency)> {
    let level = &w.state.levels[SURFACE];
    (level.chunks.keys())
        .map(|&c| (c, level.residency(c)))
        .collect()
}

/// The campaign's map, the level `<` goes up to.
fn map_id(w: &World) -> String {
    let campaign = w.state.campaign.clone();
    (w.content.overworld_of(&campaign).expect("a map").id).clone()
}

#[test]
fn after_up_and_three_map_steps_down_makes_focus_at_once_and_the_chunks_left_stay_frozen() {
    let mut w = walk();
    // A spawner put in a square that comes back into focus, its next attempt far off, so the
    // turn of the arrival never reaches it: its moment shows the shift.
    let back = Chunk::new(START.x + 1, START.y);
    let later = w.state.time + crate::time::Duration::hours(24);
    let spawner = crate::world::Spawner::new(1, "test", later, crate::time::Duration::hours(0), 0);
    let record = w
        .state
        .current_mut()
        .chunks
        .get_mut(&back)
        .expect("the square east");
    record.spawner = Some(Box::new(spawner));
    let before = made(&w);
    let up = w.state.time;
    assert_eq!(turns(&mut w, "ascend"), [true]);
    assert_eq!(w.state.current_level, map_id(&w));
    assert_eq!(w.player_pos(), Pos::new(START.x, START.y));
    // Three steps on the map: east, east, west, onto the square east of the start. The first
    // stores every chunk made, frozen at the moment the player went up (`walk_held_tests.rs`).
    assert_eq!(turns(&mut w, "move:E"), [true]);
    for (c, _) in &before {
        let level = &w.state.levels[SURFACE];
        assert_eq!(level.residency(*c), Residency::Stored, "{c:?}");
        assert_eq!(level.chunks[c].frozen_at, Some(up), "{c:?}");
    }
    assert_eq!(turns(&mut w, "move:E move:W"), [true; 2]);
    assert_eq!(w.player_pos(), Pos::new(back.x, back.y));
    let down = w.state.time;
    assert_eq!(turns(&mut w, "descend"), [true]);
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(anchor(&w), back);
    assert_eq!(Chunk::of(w.player_pos()), back);
    let level = &w.state.levels[SURFACE];
    // Focus is made or loaded back, and thawed, at once.
    let focus =
        (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| Chunk::new(back.x + dx, back.y + dy)));
    for c in focus {
        if level.residency(c) == Residency::Unmade {
            assert!(w.content.surface_square(&w.state.campaign, c).is_none());
            continue;
        }
        assert_eq!(level.residency(c), Residency::Loaded, "{c:?}");
        assert_eq!(level.chunks[&c].frozen_at, None, "{c:?}");
    }
    // The column of the old 5 × 5 the new one leaves out stays stored, frozen as it was.
    for (c, _) in before.iter().filter(|(c, _)| c.x == START.x - 2) {
        assert_eq!(level.residency(*c), Residency::Stored, "{c:?}");
        assert_eq!(level.chunks[c].frozen_at, Some(up), "{c:?}");
    }
    // The square brought back moved on by the time the three steps took.
    let at = level.chunks[&back]
        .spawner
        .as_ref()
        .expect("its spawner")
        .at;
    assert_eq!(at, later + down.since(up));
}

#[test]
fn up_on_the_walk_with_an_enemy_about_is_refused_and_spends_nothing() {
    let mut w = walk();
    kobold_at(&mut w, (3, 0), 10);
    w.perceive(&mut Vec::new());
    let (before, here) = (w.state.time, w.player_pos());
    assert_eq!(turns(&mut w, "ascend"), [false]);
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.player_pos(), here);
    assert_eq!(w.state.time, before, "no time");
    assert_eq!(last_text(&w), "You cannot slip away with enemies about.");
    assert_eq!(w.state.levels[SURFACE].terrain.loaded().count(), 25);
}

#[test]
fn down_on_a_square_walked_onto_from_the_east_arrives_on_its_east_side() {
    let mut w = walk();
    assert_eq!(
        turns(&mut w, "ascend move:E move:E move:W descend"),
        [true; 5]
    );
    let into = Chunk::new(START.x + 1, START.y);
    assert_eq!(Chunk::of(w.player_pos()), into);
    let east = into.origin().x + CHUNK - 1;
    // On the rim, or beside it if someone stood there.
    assert!(
        east - w.player_pos().x <= 1,
        "{:?} on the east side",
        w.player_pos()
    );
}

/// Whether the player stands in the centre of the settlement on the map's cell `at`: a hand-made
/// level's player start; in a steading's yard, trodden earth two cells all round.
fn in_the_centre(w: &World, at: Pos) -> bool {
    let (c, here) = (Chunk::new(at.x, at.y), w.player_pos());
    if let Some(Placed::Level(id, level)) = w.content.placed_at(&w.state.campaign, c) {
        return here == placed_cell(w, id, level.player_start.expect("a start"));
    }
    let earth = w.content.terrain_id("dirt_road").expect("trodden earth");
    let yard = |p: Pos| w.state.current().terrain.get(p) == Some(&earth);
    Chunk::of(here) == c
        && (-2..=2).all(|dy| (-2..=2).all(|dx| yard(Pos::new(here.x + dx, here.y + dy))))
}

#[test]
fn down_on_a_settlement_arrives_in_its_centre_whatever_the_side_and_the_cell_left() {
    let start = quiet("ascmearc");
    let map = &start
        .content
        .overworld_of("ascmearc")
        .expect("a map")
        .terrain;
    let settled = |t| start.content.terrain(t).settlement;
    let settlements: Vec<Pos> = (map.iter())
        .filter_map(|(p, &t)| settled(t).then_some(p))
        .collect();
    assert!(!settlements.is_empty());
    for at in settlements {
        let mut w = start.clone();
        stand_at(&mut w, at);
        for came in Dir::ALL {
            // As walked onto from the next cell, the land left behind.
            w.let_walk_go();
            w.state.last_step = Some(came);
            assert_eq!(turns(&mut w, "descend"), [true]);
            assert_eq!(w.state.current_level, SURFACE, "{at:?}");
            assert!(
                in_the_centre(&w, at),
                "{at:?} {came:?}: {:?}",
                w.player_pos()
            );
            alone(&mut w);
            assert_eq!(turns(&mut w, "ascend"), [true]);
        }
        // Up from the edge of its square and straight back down.
        assert_eq!(turns(&mut w, "descend"), [true]);
        let edge = w.walk_landing(Chunk::new(at.x, at.y), Some(Dir::N));
        stand_at(&mut w, edge);
        assert!(!in_the_centre(&w, at), "{at:?}: the premise");
        assert_eq!(turns(&mut w, "ascend descend"), [true; 2]);
        assert!(in_the_centre(&w, at), "{at:?}: {:?}", w.player_pos());
    }
}

#[test]
fn while_on_the_map_no_chunk_of_the_surface_is_loaded() {
    let mut w = walk();
    assert_eq!(turns(&mut w, "ascend move:E move:E"), [true; 3]);
    let level = &w.state.levels[SURFACE];
    assert_eq!(level.terrain.loaded().count(), 0);
    assert!(!made(&w).is_empty());
}

/// The actions that put the player in the middle of chunk `c` (`goto:` a walkable cell nearest
/// it) and wait there while the ring is made.
fn goto(w: &World, c: Chunk) -> String {
    let level = w.state.current();
    let p = (0..60)
        .flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))))
        .map(|(dx, dy)| cell(c, 60 + dx, 60 + dy))
        .find(|&p| {
            (level.terrain.get(p)).is_some_and(|t| w.content.terrain(*t).walkable)
                && !(w.state.actors.at_cell(level.id(), p)).any(|a| a.pos == p)
        })
        .expect("a walkable cell");
    format!("goto:{},{} wait*5", p.x, p.y)
}

/// From the walk's start: `<`, three map steps, `>`, then ten anchor moves (east and back,
/// south and back), each part's cells read as it comes; recorded as a replay.
fn up_down_and_ten_moves() -> (World, Replay) {
    let mut w = world("walk");
    let mut replay = Replay::new(&w);
    let mut parts = vec!["ascend move:E move:E move:W descend wait".to_owned()];
    let home = Chunk::new(START.x + 1, START.y);
    let moves = [
        (1, 0),
        (2, 0),
        (3, 0),
        (2, 0),
        (1, 0),
        (1, 1),
        (1, 2),
        (1, 3),
        (1, 1),
        (0, 0),
    ];
    for n in 0..=moves.len() {
        for action in &parse_actions(&parts[n]).expect("actions") {
            w.apply(action);
            replay.push(action, &w);
        }
        if let Some((dx, dy)) = moves.get(n) {
            parts.push(goto(&w, Chunk::new(home.x + dx, home.y + dy)));
        }
    }
    assert_eq!(anchor(&w), home);
    (w, replay)
}

#[test]
fn a_replay_over_up_three_map_steps_down_and_ten_anchor_moves_verifies() {
    let (w, replay) = up_down_and_ten_moves();
    let replayed = replay
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(replayed.state_hash(), w.state_hash());
}

#[test]
fn a_shop_of_the_surface_restocks_nothing_while_the_player_is_on_the_map() {
    // A run of the Ascmearc come down into its town's square: its shops stand in the anchor's.
    let mut w = world("ascmearc");
    let (_, at) = super::walk_live_tests::map_place(&w, "Cēaptūn");
    let ceaptun = Chunk::new(at.x, at.y);
    stand_at(&mut w, at);
    assert_eq!(turns(&mut w, "descend"), [true]);
    let town = |w: &World| -> Vec<u8> {
        (w.state.levels[SURFACE].shops.iter())
            .filter(|s| Chunk::of(s.min) == ceaptun)
            .map(|s| s.stocked)
            .collect()
    };
    let before = town(&w);
    assert!(!before.is_empty(), "Cēaptūn's shops");
    assert_eq!(turns(&mut w, "ascend"), [true]);
    // The player's level raised on the map (with no skill rolls to spend), and every shop's
    // goods caught up as a level gained does.
    of_level(&mut w, 5);
    w.restock_shops();
    assert_eq!(town(&w), before);
    // Down on the road east of the town, its square in focus again: they catch up.
    assert_eq!(turns(&mut w, "move:E descend"), [true; 2]);
    let level = w.player_level();
    assert!(town(&w).iter().all(|&s| s == level), "{:?}", town(&w));
}
