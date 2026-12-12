//! A chunk stored and loaded back is the chunk it was (`docs/design/continuous-world.md` §3.3,
//! §5.1, §13 O10b): on the `walk` dev scenario's surface, its anchor's chunk changed at random
//! (its terrain, what the player remembers, and its layers), stored against its generated
//! terrain or none, and loaded back against the same.

use crate::chunk::{CHUNK, CHUNK_CELLS, Chunk};
use crate::content::TerrainId;
use crate::geom::Pos;
use crate::time::GameTime;
use crate::world::LevelState;
use crate::world::turn::record::Residency;
use proptest::prelude::*;
use std::sync::OnceLock;

/// The walk's surface at its start, its anchor, and the terrain the anchor's square's
/// generator makes.
fn surface() -> &'static (LevelState, Chunk, Vec<TerrainId>) {
    static SURFACE: OnceLock<(LevelState, Chunk, Vec<TerrainId>)> = OnceLock::new();
    SURFACE.get_or_init(|| {
        let w = crate::test_support::world("walk");
        let level = w.state.current().clone();
        let c = level.anchor.expect("an anchor");
        let id = format!("local:{},{}", c.x, c.y);
        let at = (w.state.campaign.as_str(), w.state.seed);
        let made = crate::mapgen::square_terrain(&w.content, at, &id, (CHUNK, CHUNK));
        let base = made.expect("a square").template().terrain.cells().to_vec();
        (level, c, base)
    })
}

/// One change to a cell of the chunk, by its index in the chunk.
#[derive(Clone, Debug)]
enum Change {
    Terrain(u16),
    Remembered(u16),
    Forgotten,
    Dug(u32),
    Hollow,
    Burns(u64),
}

fn change() -> impl Strategy<Value = Change> {
    prop_oneof![
        (0u16..8).prop_map(Change::Terrain),
        (0u16..8).prop_map(Change::Remembered),
        Just(Change::Forgotten),
        any::<u32>().prop_map(Change::Dug),
        Just(Change::Hollow),
        any::<u64>().prop_map(Change::Burns),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn a_chunk_stored_and_loaded_back_is_the_chunk_it_was(
        changes in prop::collection::vec((0..CHUNK_CELLS, change()), 0..64),
        based in any::<bool>(),
    ) {
        let (level, c, base) = surface();
        let content = crate::test_support::builtin();
        let mut level = level.clone();
        let o = c.origin();
        for (i, change) in changes {
            let p = Pos::new(o.x + i as i32 % CHUNK, o.y + i as i32 / CHUNK);
            match change {
                Change::Terrain(t) => {
                    level.put_terrain(&content, p, TerrainId(t));
                }
                Change::Remembered(t) => {
                    level.terrain.remember(p, TerrainId(t));
                }
                Change::Forgotten => {
                    level.terrain.forget(p);
                }
                Change::Dug(work) => {
                    level.dug.insert(p, work);
                }
                Change::Hollow => {
                    level.hollows.insert(p);
                }
                Change::Burns(at) => {
                    level.burn_due.insert((GameTime::from_seconds(at), p));
                }
            }
        }
        let before = level.clone();
        let base = based.then_some(base.as_slice());
        prop_assert!(level.store(*c, base));
        prop_assert_eq!(level.residency(*c), Residency::Stored);
        prop_assert!(level.unstore(*c, base));
        prop_assert!(level == before);
    }
}
