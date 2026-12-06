//! The surface made around the anchor (`docs/design/continuous-world.md` §5.1, §8.3, §13 O10a):
//! the `walk` dev scenario's run on `world:0`, its 5 × 5 made on arrival and as the anchor moves,
//! and nothing made while the player keeps to the anchor's margin.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{SURFACE, StairsDir};
use crate::geom::{Dir, Pos};
use crate::test_support::{stand_at, world};
use crate::world::World;
use crate::world::turn::focus::MARGIN;
use crate::world::turn::record::Residency;

fn walk() -> World {
    world("walk")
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
fn the_walk_starts_anchored_on_the_surface_with_every_land_square_of_the_5x5_made() {
    let w = walk();
    assert_eq!(w.state.current_level, SURFACE);
    let a = anchor(&w);
    assert_eq!(a, Chunk::of(w.player_pos()));
    let land: Vec<Chunk> = five(a).filter(|c| land(&w, *c)).collect();
    assert_eq!(made(&w), land);
    assert!(w.state.current().terrain.loaded().eq(land.iter().copied()));
}

#[test]
fn a_locations_square_in_the_5x5_stays_unmade() {
    let w = walk();
    let a = anchor(&w);
    let map = (w.content.overworld_of(&w.state.campaign)).expect("an overworld");
    let location = (map.stairs.iter())
        .filter(|s| s.dir == StairsDir::Down)
        .map(|s| Chunk::new(s.pos.x, s.pos.y))
        .find(|c| five(a).any(|f| f == *c))
        .expect("a location in the 5 × 5");
    assert_eq!(w.state.current().residency(location), Residency::Unmade);
}

#[test]
fn a_made_square_holds_its_generated_terrain_and_creatures_at_its_chunks_origin() {
    let w = walk();
    let c = anchor(&w);
    let id = format!("local:{},{}", c.x, c.y);
    let at = (w.state.campaign.as_str(), w.state.seed);
    let terrain = crate::mapgen::square_terrain(&w.content, at, &id, (CHUNK, CHUNK));
    let square =
        crate::mapgen::contents(&w.content, terrain.expect("a square"), &Default::default());
    let o = c.origin();
    let level = w.state.current();
    for (p, t) in square.terrain.iter() {
        let q = Pos::new(o.x + p.x, o.y + p.y);
        // Its water may have frozen with the weather before it was made, as a level's does.
        let under = level.ice.get(&q).map(|ice| &ice.water);
        assert_eq!(under.or(level.terrain.get(q)), Some(t), "at {p:?}");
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
fn an_anchor_move_east_makes_the_land_squares_of_the_new_east_column_and_only_those() {
    let mut w = walk();
    let a = anchor(&w);
    let before = made(&w);
    stand_at(&mut w, cell(a, CHUNK + MARGIN, 60));
    w.refocus();
    assert_eq!(anchor(&w), Chunk::new(a.x + 1, a.y));
    let new: Vec<Chunk> = (made(&w).into_iter())
        .filter(|c| !before.contains(c))
        .collect();
    let column: Vec<Chunk> = (a.y - 2..=a.y + 2)
        .map(|y| Chunk::new(a.x + 3, y))
        .filter(|c| land(&w, *c))
        .collect();
    assert!(!column.is_empty());
    assert_eq!(new, column);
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
    let mut w = walk();
    let west = cell(anchor(&w), CHUNK - 1, 60);
    stand_at(&mut w, west);
    let east = west.step(Dir::E);
    changes_nothing_along(&mut w, (0..100).flat_map(|_| [east, west]));
}

#[test]
fn circling_a_four_chunk_corner_makes_and_changes_nothing() {
    let mut w = walk();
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
