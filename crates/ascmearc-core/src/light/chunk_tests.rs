//! Light's sources on a world-sized level (`docs/design/continuous-world.md` §6.1, §13 S1c), on
//! the chunked fixture ([`crate::test_support::chunked_world`]).

use super::LightCache;
use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::test_support::{builtin, chunked_world, world};
use crate::world::WorldState;

/// The chunk the light is asked about.
const HERE: Chunk = Chunk::new(14, 27);
/// Its eastern neighbour, which holds the lamp.
const EAST: Chunk = Chunk::new(15, 27);
/// A chunk beyond the ring around `HERE` (the 5 × 5 of chunks centred on it).
const BEYOND: Chunk = Chunk::new(17, 27);

/// A run whose current level is the fixture with `chunks` made and loaded, and a brazier on
/// `lamp`, counted onto its chunk's record as a change of terrain counts it.
fn lit(chunks: &[Chunk], lamp: Pos) -> (WorldState, LightCache) {
    let content = builtin();
    let mut state = world("showcase").state().clone();
    let mut level = chunked_world(chunks);
    let brazier = content.terrain_id("brazier").expect("brazier");
    assert!(level.put_terrain(&content, lamp, brazier));
    let mut lights = LightCache::default();
    lights.terrain_changed(&mut level, &content, lamp);
    state.current_level = level.record.id.to_string();
    state.levels.insert(level.record.id.to_string(), level);
    (state, lights)
}

/// The cell `dy` rows down the first column of `c`.
fn west_edge(c: Chunk, dy: i32) -> Pos {
    Pos::new(c.origin().x, c.origin().y + dy)
}

/// Whether the light at `center`, out to `reach`, gathers a source on `lamp`.
fn gathers(
    lights: &mut LightCache,
    state: &WorldState,
    center: Pos,
    reach: i32,
    lamp: Pos,
) -> bool {
    let near = lights.near(state, &builtin(), center, reach);
    near.iter().any(|(source, _)| source.pos == lamp)
}

fn unload(state: &mut WorldState, c: Chunk) {
    let id = state.current_level.clone();
    state
        .levels
        .get_mut(&id)
        .expect("the level")
        .unload_chunk(c);
}

#[test]
fn a_lamp_in_an_unloaded_chunk_is_never_gathered() {
    let lamp = west_edge(EAST, 5);
    let (mut state, mut lights) = lit(&[HERE, EAST], lamp);
    let beside = Pos::new(lamp.x - 1, lamp.y);
    assert!(
        gathers(&mut lights, &state, beside, 0, lamp),
        "while loaded"
    );
    unload(&mut state, EAST);
    assert!(!gathers(&mut lights, &state, beside, 0, lamp));
}

#[test]
fn a_lamp_beyond_the_ring_is_never_gathered() {
    let lamp = west_edge(BEYOND, 5);
    let (state, mut lights) = lit(&[HERE, BEYOND], lamp);
    // Asked far enough out to reach it, from the middle of `HERE`.
    let center = Pos::new(HERE.origin().x + CHUNK / 2, lamp.y);
    let reach = lamp.x - center.x;
    assert!(!gathers(&mut lights, &state, center, reach, lamp));
    let inside = Pos::new(lamp.x - CHUNK, lamp.y);
    assert!(
        gathers(&mut lights, &state, inside, reach, lamp),
        "from a chunk whose ring holds it"
    );
}

#[test]
fn unloading_a_chunk_drops_its_masks() {
    let lamp = west_edge(EAST, 5);
    let (mut state, mut lights) = lit(&[HERE, EAST], lamp);
    let beside = Pos::new(lamp.x - 1, lamp.y);
    let _ = lights.near(&state, &builtin(), beside, 0);
    assert_eq!(lights.cached_masks("world:0"), 1);
    unload(&mut state, EAST);
    let _ = lights.near(&state, &builtin(), beside, 0);
    assert_eq!(lights.cached_masks("world:0"), 0);
}

#[test]
fn a_chunks_record_keeps_its_static_lights_as_its_terrain_changes() {
    let lamp = west_edge(EAST, 5);
    let (mut state, mut lights) = lit(&[EAST], lamp);
    let level = state.levels.get_mut("world:0").expect("the level");
    let light = builtin().terrain(level.terrain[lamp]).light;
    assert_eq!(level.chunks[&EAST].statics.get(&lamp).copied(), light);
    let grass = builtin().terrain_id("grass").expect("grass");
    level.put_terrain(&builtin(), lamp, grass);
    lights.terrain_changed(level, &builtin(), lamp);
    assert!(level.chunks[&EAST].statics.is_empty());
}

#[test]
fn with_an_anchor_light_gathers_from_its_ring_alone() {
    // The lamp's chunk is beyond the ring around the anchor, `HERE`, though within the ring
    // around the cell asked about, just west of it.
    let lamp = west_edge(BEYOND, 5);
    let between = [Chunk::new(15, 27), Chunk::new(16, 27)];
    let (mut state, mut lights) = lit(&[HERE, between[0], between[1], BEYOND], lamp);
    (state.levels.get_mut("world:0").expect("the level")).anchor = Some(HERE);
    let beside = Pos::new(lamp.x - 1, lamp.y);
    assert!(!gathers(&mut lights, &state, beside, 0, lamp));
}
