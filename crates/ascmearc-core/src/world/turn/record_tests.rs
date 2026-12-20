//! The chunked level (`docs/design/continuous-world.md` §3.3, §13 S1a), on the world-sized
//! fixture ([`crate::test_support::chunked_world`]).

use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::test_support::{builtin, chunked_world, chunked_world_of, world};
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
    level.set_terrain(
        (&builtin(), &mut crate::light::LightCache::default()),
        [(p, wall)],
    );
    assert_eq!(level.terrain_at(p), Some(wall));
    assert_eq!(level.terrain.remembered(p), None, "nothing remembered yet");
}

#[test]
fn a_cell_outside_the_loaded_chunk_reads_as_unloaded() {
    let level = chunked_world(&[SQUARE]);
    let p = at(CHUNK, 7);
    assert!(level.terrain.in_bounds(p), "on the world");
    assert_eq!(level.terrain_at(p), None);
    assert_eq!(level.terrain.remembered(p), None);
    let (here, east) = (SQUARE, Chunk::of(p));
    assert_eq!(level.residency(here), Residency::Loaded);
    assert_eq!(level.residency(east), Residency::Unmade);
}

#[test]
fn a_chunked_world_level_reads_back_as_written() {
    let mut level = chunked_world(&[SQUARE]);
    let grass = builtin().terrain_id("grass").expect("grass");
    level.terrain.remember(at(3, 4), grass);
    let json = serde_json::to_string(&level).expect("writes");
    let back: crate::world::LevelState = serde_json::from_str(&json).expect("reads");
    assert_eq!(back, level);
}

#[test]
fn a_chunks_static_lights_read_back_as_written() {
    let mut level = chunked_world(&[SQUARE]);
    let light = builtin().light_id("altar_good").expect("a light");
    let record = level.chunks.get_mut(&SQUARE).expect("the chunk's record");
    record.statics.insert(at(3, 4), light);
    let json = serde_json::to_string(&level).expect("writes");
    let back: crate::world::LevelState = serde_json::from_str(&json).expect("reads");
    assert_eq!(back, level);
}

/// The square east of [`SQUARE`].
const EAST: Chunk = Chunk::new(15, 27);

#[test]
fn each_cell_reads_the_danger_of_its_own_chunk() {
    let (first, third) = ("lytelscraef:1", "lytelscraef:3");
    let mut w = world("ascmearc");
    let here = w.state.current_level.clone();
    let level = chunked_world_of(&[(SQUARE, first), (EAST, third)]);
    w.state.levels.insert(here, level);
    assert_ne!(w.danger(first), w.danger(third), "two dangers");
    assert_eq!(w.danger_at(at(CHUNK - 1, 7)), w.danger(first));
    assert_eq!(w.danger_at(at(CHUNK, 7)), w.danger(third));
}

#[test]
fn a_cell_of_a_chunk_not_made_reads_the_levels_own_record() {
    let level = chunked_world(&[SQUARE]);
    assert_eq!(level.record_at(at(3, 4)).id, "local:14,27");
    assert_eq!(level.record_at(at(CHUNK, 4)).id, "world:0");
}

#[test]
fn known_leavings_on_a_chunked_level_are_found_in_its_loaded_chunks_in_row_order() {
    use crate::content::{Laid, Leaving};
    let mut level = chunked_world(&[SQUARE, EAST]);
    let Some(Laid::Terrain(web)) = builtin().leaving(Leaving::Web) else {
        panic!("webs are terrain");
    };
    // Lower in the west chunk, higher in the east one: chunk order is not row order.
    let (low, high) = (
        at(10, 50),
        Pos::new(EAST.origin().x + 10, EAST.origin().y + 20),
    );
    for p in [low, high] {
        level.set_terrain(
            (&builtin(), &mut crate::light::LightCache::default()),
            [(p, web)],
        );
        level.terrain.remember(p, web);
    }
    let w = crate::test_support::on_chunked_world(level, at(60, 60));
    let known = w.perception().known_leavings();
    assert_eq!(known, vec![(high, Leaving::Web), (low, Leaving::Web)]);
}

/// A record is kept for every chunk made, thousands in a long run (#3299): its spawner and its
/// seals, set on no square of the surface, are boxed, and its id and name are interned, so a
/// record stays at 144 bytes or under (it was 656).
#[cfg(target_pointer_width = "64")]
#[test]
fn a_chunk_record_is_small() {
    let size = std::mem::size_of::<crate::world::ChunkRecord>();
    assert!(size <= 144, "a ChunkRecord is {size} B");
}

/// A record's boxed seals save as the `Seals` they stand for (#3299): none as an empty `Seals`,
/// read back as none, and a gate as itself.
#[test]
fn a_records_seals_save_as_seals() {
    use crate::content::{SealGate, Seals};
    use crate::geom::Dir;
    let mut record = chunked_world(&[SQUARE]).record.clone();
    record.seals = None;
    let bytes = postcard::to_stdvec(&record).expect("saves");
    let mut empty = record.clone();
    empty.seals = Some(Box::default());
    assert_eq!(postcard::to_stdvec(&empty).expect("saves"), bytes);
    let back: crate::world::ChunkRecord = postcard::from_bytes(&bytes).expect("loads");
    assert_eq!(back.seals, None);
    let gate = SealGate {
        mark: "sun".to_string(),
        inner: Dir::N,
    };
    record.seals_mut().gates.insert(Pos::new(3, 4), gate);
    let bytes = postcard::to_stdvec(&record).expect("saves");
    let plain = Seals {
        gates: record.seals().gates.clone(),
        stones: Default::default(),
    };
    let back: crate::world::ChunkRecord = postcard::from_bytes(&bytes).expect("loads");
    assert_eq!(back.seals(), &plain);
}
