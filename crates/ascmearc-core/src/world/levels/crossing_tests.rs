//! Crossings on the `walk` dev scenario's surface (`docs/design/continuous-world.md` §9.2, §13
//! O15): the Wildlands' bridge squares are made, stored, and loaded back as land squares are,
//! the same with the chunk cache or without.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{LevelKind, TerrainId};
use crate::geom::Pos;
use crate::test_support::{run, stand_at, world};
use crate::world::World;
use crate::world::turn::record::Residency;

/// The bridge's two squares, and the road square west of them.
const BRIDGE: Chunk = Chunk::new(62, 21);
const BRIDGE_EAST: Chunk = Chunk::new(63, 21);
const ROAD: Chunk = Chunk::new(61, 21);

/// The player stood in the middle of chunk `c` of the walk and the anchor's rule applied.
fn go(w: &mut World, c: Chunk) {
    let o = c.origin();
    stand_at(w, Pos::new(o.x + CHUNK / 2, o.y + CHUNK / 2));
    w.refocus();
    assert_eq!(w.state.current().anchor, Some(c));
}

#[test]
fn a_bridge_square_in_focus_is_made_as_its_generator_makes_it_under_the_surfaces_record() {
    let mut w = world("walk");
    go(&mut w, ROAD);
    let level = w.state.current();
    assert_eq!(level.residency(BRIDGE), Residency::Loaded);
    let id = crate::content::local_area_id(Pos::new(BRIDGE.x, BRIDGE.y));
    let at = (w.state.campaign.as_str(), w.state.seed);
    let made = crate::mapgen::square_terrain(&w.content, at, &id, (CHUNK, CHUNK), fall(&w));
    let made = made.expect("a bridge square").template().terrain.clone();
    let o = BRIDGE.origin();
    for (p, t) in made.iter() {
        let cell = Pos::new(o.x + p.x, o.y + p.y);
        let ice = level.ice.get(&cell).map(|ice| ice.water);
        // A plant in its phase of the year stands for the plant in leaf (`leaves.rs`).
        let own = |t: TerrainId| w.content.terrain(t).leaves.as_ref().map_or(t, |y| y.own);
        let shown = level.terrain.get(cell).copied().map(own);
        assert_eq!(ice.or(shown), Some(*t), "{p:?}");
    }
    let record = level.record_at(Pos::new(o.x + 1, o.y + 1));
    assert_eq!(
        (record.id.as_str(), record.kind),
        (id.as_str(), LevelKind::Outdoor)
    );
}

#[test]
fn bridge_squares_are_made_stored_and_loaded_back_alike_with_the_cache_or_without() {
    let mut with = world("walk");
    let mut without = world("walk");
    without.drop_chunk_cache();
    use Residency::{Loaded, Stored};
    // Ten anchor moves: onto the bridge, past it so it is stored, back, and again.
    let steps = [
        ((62, 21), Loaded),
        ((63, 21), Loaded),
        ((62, 22), Loaded),
        ((66, 21), Stored),
        ((63, 20), Loaded),
        ((59, 21), Stored),
        ((62, 21), Loaded),
        ((66, 24), Stored),
        ((63, 22), Loaded),
        ((68, 21), Stored),
    ];
    for (n, ((x, y), made)) in steps.into_iter().enumerate() {
        for w in [&mut with, &mut without] {
            go(w, Chunk::new(x, y));
            run(w, "wait*5");
            let level = w.state.current();
            for c in [BRIDGE, BRIDGE_EAST] {
                assert_eq!(level.residency(c), made, "{c:?} after move {n}");
            }
        }
        assert_eq!(with.state_hash(), without.state_hash(), "after move {n}");
    }
}

/// The run's fall, what its squares are made with.
fn fall(w: &World) -> &crate::mapgen::Fall {
    w.fall.as_deref().expect("the run's fall")
}
