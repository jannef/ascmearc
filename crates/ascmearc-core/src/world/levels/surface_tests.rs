//! The surface made around the anchor (`docs/design/continuous-world.md` §5.1, §8.3, §13 O10a,
//! O10b): the `walk` dev scenario's run on `world:0`, its focus made on arrival and as the
//! anchor moves, its ring queued and made one square an action, and nothing made while the
//! player keeps to the anchor's margin.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{SURFACE, StairsDir, TerrainId};
use crate::geom::{Dir, Pos};
use crate::test_support::{stand_at, world};
use crate::world::World;
use crate::world::turn::focus::MARGIN;
use crate::world::turn::record::Residency;

fn walk() -> World {
    world("walk")
}

/// The walk once its queue is empty: the whole 5 × 5 around its anchor made, one square an
/// action (no time passes).
fn settled() -> World {
    let mut w = walk();
    while !queue(&w).is_empty() {
        w.refocus();
    }
    w
}

/// The squares waiting to be made: the unmade land squares of the ring around the anchor.
fn queue(w: &World) -> Vec<Chunk> {
    let a = anchor(w);
    (five(a).filter(|c| focus(a).all(|f| f != *c)))
        .filter(|&c| land(w, c) && w.state.current().residency(c) == Residency::Unmade)
        .collect()
}

/// The chunks in focus around `a`: it and its eight neighbours, in world-coordinate order.
fn focus(a: Chunk) -> impl Iterator<Item = Chunk> {
    (a.y - 1..=a.y + 1).flat_map(move |y| (a.x - 1..=a.x + 1).map(move |x| Chunk::new(x, y)))
}

fn anchor(w: &World) -> Chunk {
    w.state.current().anchor.expect("an anchor")
}

/// The 5 × 5 around `a`, in world-coordinate order.
fn five(a: Chunk) -> impl Iterator<Item = Chunk> {
    (a.y - 2..=a.y + 2).flat_map(move |y| (a.x - 2..=a.x + 2).map(move |x| Chunk::new(x, y)))
}

/// Whether chunk `c` of the run's surface is a land square the walk makes.
fn land(w: &World, c: Chunk) -> bool {
    w.content.surface_square(&w.state.campaign, c).is_some()
}

fn made(w: &World) -> Vec<Chunk> {
    w.state.current().chunks.keys().copied().collect()
}

/// A cell of chunk `c`, `dx` and `dy` into it (either may run past its edge).
fn cell(c: Chunk, dx: i32, dy: i32) -> Pos {
    let o = c.origin();
    Pos::new(o.x + dx, o.y + dy)
}

#[test]
fn the_walk_starts_anchored_with_its_focus_made_and_its_ring_waiting() {
    let w = walk();
    assert_eq!(w.state.current_level, SURFACE);
    let a = anchor(&w);
    assert_eq!(a, Chunk::of(w.player_pos()));
    let near: Vec<Chunk> = focus(a).filter(|c| land(&w, *c)).collect();
    let ring: Vec<Chunk> = (five(a))
        .filter(|c| land(&w, *c) && focus(a).all(|f| f != *c))
        .collect();
    assert!(!ring.is_empty());
    assert_eq!(made(&w), near);
    assert!(w.state.current().terrain.loaded().eq(near.iter().copied()));
}

#[test]
fn settled_the_walk_has_every_land_square_of_its_5x5_made() {
    let w = settled();
    let land: Vec<Chunk> = five(anchor(&w)).filter(|c| land(&w, *c)).collect();
    assert_eq!(made(&w), land);
}

#[test]
fn a_locations_square_in_the_5x5_is_made() {
    let w = settled();
    let a = anchor(&w);
    let map = (w.content.overworld_of(&w.state.campaign)).expect("an overworld");
    let location = (map.stairs.iter())
        .filter(|s| s.dir == StairsDir::Down)
        .map(|s| Chunk::new(s.pos.x, s.pos.y))
        .find(|c| five(a).any(|f| f == *c))
        .expect("a location in the 5 × 5");
    assert_eq!(w.state.current().residency(location), Residency::Loaded);
}

#[test]
fn a_made_square_holds_its_generated_terrain_and_creatures_at_its_chunks_origin() {
    let w = walk();
    let c = anchor(&w);
    let id = format!("local:{},{}", c.x, c.y);
    let at = (w.state.campaign.as_str(), w.state.seed);
    let terrain = crate::mapgen::square_terrain(&w.content, at, &id, (CHUNK, CHUNK), fall(&w));
    let square =
        crate::mapgen::contents(&w.content, terrain.expect("a square"), &Default::default());
    let o = c.origin();
    let level = w.state.current();
    for (p, t) in square.terrain.iter() {
        let q = Pos::new(o.x + p.x, o.y + p.y);
        // Its water may have frozen with the weather before it was made, as a level's does.
        let under = level.ice.get(&q).map(|ice| ice.water);
        // A plant in its phase of the year stands for the plant in leaf (`leaves.rs`).
        let own = |t: TerrainId| w.content.terrain(t).leaves.as_ref().map_or(t, |y| y.own);
        let shown = level.terrain.get(q).copied().map(own);
        assert_eq!(under.or(shown), Some(*t), "at {p:?}");
    }
    let mut placed: Vec<(Pos, _)> = (square.creatures.iter())
        .map(|s| (Pos::new(o.x + s.pos.x, o.y + s.pos.y), s.creature))
        .collect();
    let mut there: Vec<(Pos, _)> = (w.state.actors.values())
        .filter(|a| a.id != w.state.player && a.level == SURFACE && Chunk::of(a.pos) == c)
        .map(|a| (a.pos, a.creature))
        .collect();
    placed.sort();
    there.sort();
    assert_eq!(there, placed);
}

#[test]
fn an_anchor_move_east_makes_the_new_east_columns_land_squares_one_an_action_in_order() {
    let mut w = settled();
    let a = anchor(&w);
    let before = made(&w);
    stand_at(&mut w, cell(a, CHUNK + MARGIN, 60));
    let column: Vec<Chunk> = (a.y - 2..=a.y + 2)
        .map(|y| Chunk::new(a.x + 3, y))
        .filter(|c| land(&w, *c))
        .collect();
    assert!(column.len() > 1);
    for n in 1..=column.len() + 1 {
        w.refocus();
        assert_eq!(anchor(&w), Chunk::new(a.x + 1, a.y));
        let new: Vec<Chunk> = (made(&w).into_iter())
            .filter(|c| !before.contains(c))
            .collect();
        assert_eq!(new, column[..n.min(column.len())], "after {n} actions");
    }
}

/// The walk, its queue full, with the player stood two chunks east of its anchor and the
/// anchor's rule applied: the anchor jumps there (only a test moves a player that far at once).
fn jumped() -> (World, Chunk) {
    let mut w = walk();
    let a = anchor(&w);
    stand_at(&mut w, cell(a, 2 * CHUNK + 60, 60));
    w.refocus();
    assert_eq!(anchor(&w), Chunk::new(a.x + 2, a.y));
    (w, a)
}

#[test]
fn a_queued_square_that_leaves_the_5x5_is_never_made_while_it_is_out() {
    let w = walk();
    let a = anchor(&w);
    let left: Vec<Chunk> = (queue(&w).into_iter()).filter(|c| c.x < a.x).collect();
    assert!(!left.is_empty());
    let (mut w, _) = jumped();
    for _ in 0..30 {
        w.refocus();
    }
    for c in left {
        assert_eq!(w.state.current().residency(c), Residency::Unmade, "{c:?}");
    }
}

#[test]
fn a_land_square_that_enters_focus_unmade_is_made_at_once() {
    let (w, a) = jumped();
    let near: Vec<Chunk> = (focus(Chunk::new(a.x + 2, a.y)))
        .filter(|c| land(&w, *c))
        .collect();
    assert!(near.iter().any(|c| c.x == a.x + 3));
    for c in near {
        assert_eq!(w.state.current().residency(c), Residency::Loaded, "{c:?}");
    }
}

#[test]
fn a_run_saved_with_squares_waiting_goes_on_as_the_run_not_saved() {
    let mut w = walk();
    assert!(!queue(&w).is_empty());
    let bytes = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    for _ in 0..3 {
        w.refocus();
        loaded.refocus();
    }
    assert_eq!(made(&loaded), made(&w));
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// Stands the player on each of `path` in turn, the anchor's rule applied after each (no time
/// passes), ending where they began: the state is as it was, so nothing was made, loaded, or
/// drawn, and the anchor never moved.
fn changes_nothing_along(w: &mut World, path: impl Iterator<Item = Pos>) {
    let (home, before) = (w.player_pos(), w.state_hash());
    for p in path {
        stand_at(w, p);
        w.refocus();
    }
    stand_at(w, home);
    assert_eq!(w.state_hash(), before);
}

#[test]
fn stepping_back_and_forth_across_an_edge_makes_and_changes_nothing() {
    let mut w = settled();
    let west = cell(anchor(&w), CHUNK - 1, 60);
    stand_at(&mut w, west);
    let east = west.step(Dir::E);
    changes_nothing_along(&mut w, (0..100).flat_map(|_| [east, west]));
}

#[test]
fn circling_a_four_chunk_corner_makes_and_changes_nothing() {
    let mut w = settled();
    let corner = cell(anchor(&w), CHUNK, CHUNK);
    let (lo, hi) = (-MARGIN, MARGIN - 1);
    let side = |from: Pos, dir: Dir| {
        (0..hi - lo).scan(from, move |p, _| {
            *p = p.step(dir);
            Some(*p)
        })
    };
    let start = Pos::new(corner.x + lo, corner.y + lo);
    stand_at(&mut w, start);
    let lap = |_| {
        let ne = Pos::new(corner.x + hi, start.y);
        let se = Pos::new(corner.x + hi, corner.y + hi);
        let sw = Pos::new(start.x, corner.y + hi);
        (side(start, Dir::E))
            .chain(side(ne, Dir::S))
            .chain(side(se, Dir::W))
            .chain(side(sw, Dir::N))
    };
    changes_nothing_along(&mut w, (0..100).flat_map(lap));
}

/// The run's fall, what its squares are made with.
fn fall(w: &World) -> &crate::mapgen::Fall {
    w.fall.as_deref().expect("the run's fall")
}

#[test]
fn a_run_on_the_surface_has_the_fall_of_its_campaign_and_seed_made_and_loaded() {
    // Made once as the world is made or loaded, never saved (#3415).
    let w = walk();
    let fresh = crate::mapgen::Fall::of_world(&w.content, &w.state.campaign, w.state.seed);
    assert!(fresh.is_some());
    assert_eq!(w.fall.as_deref(), fresh.as_ref());
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert_eq!(loaded.fall.as_deref(), fresh.as_ref());
}
