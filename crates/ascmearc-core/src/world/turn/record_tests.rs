//! The chunked level (`docs/design/continuous-world.md` §3.3, §13 S1a), on the world-sized
//! fixture ([`crate::test_support::chunked_world`]).

use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::test_support::{builtin, chunked_world};
use crate::world::Residency;

/// The square of the overworld map the fixture loads, deep inside the world.
const SQUARE: Chunk = Chunk::new(14, 27);

/// The cell `(x, y)` from the square's top-left.
fn at(x: i32, y: i32) -> Pos {
    let o = SQUARE.origin();
    Pos::new(o.x + x, o.y + y)
}

#[test]
fn a_loaded_chunk_of_the_world_reads_and_writes_its_cells() {
    let mut level = chunked_world(&[SQUARE]);
    let wall = builtin().terrain_id("wall").expect("wall");
    let p = at(CHUNK - 1, 7);
    assert_eq!(level.terrain_at(p), builtin().terrain_id("grass"));
    assert!(level.terrain.set(p, wall));
    assert_eq!(level.terrain_at(p), Some(wall));
    assert_eq!(level.memory.get(p), Some(&None), "nothing remembered yet");
}

#[test]
fn a_cell_outside_the_loaded_chunk_reads_as_unloaded() {
    let level = chunked_world(&[SQUARE]);
    let p = at(CHUNK, 7);
    assert!(level.terrain.in_bounds(p), "on the world");
    assert_eq!(level.terrain_at(p), None);
    assert_eq!(level.memory.get(p), None);
    let (here, east) = (SQUARE, Chunk::of(p));
    assert_eq!(level.residency(here), Residency::Loaded);
    assert_eq!(level.residency(east), Residency::Unmade);
}

#[test]
fn a_chunked_world_level_reads_back_as_written() {
    let mut level = chunked_world(&[SQUARE]);
    level.memory.set(at(3, 4), builtin().terrain_id("grass"));
    let json = serde_json::to_string(&level).expect("writes");
    let back: crate::world::LevelState = serde_json::from_str(&json).expect("reads");
    assert_eq!(back, level);
}
