//! Crossings on the `walk` dev scenario's surface (`docs/design/continuous-world.md` §9.2, §13
//! O15): the Wildlands' bridge squares are made as land squares are (stored and loaded back:
//! `evict_tests.rs`).

use crate::chunk::{CHUNK, Chunk};
use crate::content::{LevelKind, TerrainId};
use crate::geom::Pos;
use crate::test_support::walk::go;
use crate::test_support::world;
use crate::world::World;
use crate::world::turn::record::Residency;

/// A bridge's square, and the road square west of it.
const BRIDGE: Chunk = Chunk::new(62, 21);
const ROAD: Chunk = Chunk::new(61, 21);

#[test]
fn a_bridge_square_in_focus_is_made_as_its_generator_makes_it_under_the_surfaces_record() {
    let mut w = world("walk");
    go(&mut w, ROAD);
    let level = w.state.current();
    assert_eq!(level.residency(BRIDGE), Residency::Loaded);
    let id = crate::content::local_area_id(Pos::new(BRIDGE.x, BRIDGE.y));
    let at = (w.state.campaign.as_str(), w.state.seed);
    let made =
        crate::mapgen::square_terrain(&w.content, at, &id, (CHUNK, CHUNK), (fall(&w), None, None));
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

/// The run's fall, what its squares are made with.
fn fall(w: &World) -> &crate::mapgen::Fall {
    &w.lay.as_deref().expect("the run's lay").fall
}
