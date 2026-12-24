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
        let made = crate::mapgen::square_terrain(
            &w.content,
            at,
            &id,
            (CHUNK, CHUNK),
            (fall(&w), None, None),
        );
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
        let content = crate::test_support::builtin();
        let (level, c, base) = surface();
        let mut level = level.clone();
        let o = c.origin();
        for (i, change) in changes {
            let p = Pos::new(o.x + i as i32 % CHUNK, o.y + i as i32 / CHUNK);
            match change {
                Change::Terrain(t) => {
                    level.set_terrain((&content, &mut crate::light::LightCache::default()), [(p, TerrainId(t))]);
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

/// A stored chunk keeps its cells and its layers' entries, not a whole level of its size around
/// them: no copy of its record, no empty grids, and the layers almost every chunk leaves
/// empty behind one pointer. Its three common layers (piles, the ground under features, placed
/// lights) and the pointer are 80 bytes of it.
#[test]
fn a_stored_chunk_keeps_no_level_shell() {
    let cells = 3 * std::mem::size_of::<Vec<u32>>();
    let common = 3 * std::mem::size_of::<std::collections::BTreeMap<Pos, u32>>();
    let pointer = std::mem::size_of::<Box<u8>>();
    assert!(
        std::mem::size_of::<super::stored::Stored>() <= cells + common + pointer,
        "{} bytes",
        std::mem::size_of::<super::stored::Stored>()
    );
}

/// The walk settled around its start, its anchor's ring made.
fn walk() -> crate::world::World {
    let mut w = crate::test_support::world("walk");
    settle(&mut w);
    w
}

/// Its anchor's rule applied until its ring is made, no time passing.
fn settle(w: &mut crate::world::World) {
    let mut count = usize::MAX;
    while w.state.current().chunks.len() != count {
        count = w.state.current().chunks.len();
        w.refocus();
    }
}

/// The player stood in the middle of chunk `c`, the anchor moved there and its ring made.
fn go(w: &mut crate::world::World, c: Chunk) {
    let o = c.origin();
    crate::test_support::stand_at(w, Pos::new(o.x + 60, o.y + 60));
    settle(w);
    assert_eq!(w.state.current().anchor, Some(c));
}

/// A save written and read back.
fn saved_and_loaded(w: &crate::world::World) -> crate::world::World {
    crate::save::decode(&crate::save::encode(w), w.content.clone()).expect("loads")
}

/// The design's O13b test (`docs/design/continuous-world.md` §7.6, §13): a quest's target, a
/// unique creature, left in a chunk that is then stored, is in the actor map after a save and a
/// load, under its id, where it stood.
#[test]
fn a_quest_target_in_a_stored_chunk_survives_save_and_load_with_its_id() {
    let mut w = walk();
    let home = w.state.current().anchor.expect("an anchor");
    let at = w.player_pos().step(crate::geom::Dir::E);
    crate::test_support::run(&mut w, &format!("summon:ordgar@{},{}", at.x, at.y));
    let target = (w.state.actors.values())
        .find(|a| a.id != w.state.player && w.content.creature(a.creature).id == "ordgar")
        .map(|a| (a.id, a.pos))
        .expect("summoned");
    let home_of_target = Chunk::of(target.1);
    go(&mut w, Chunk::new(home.x + 3, home.y));
    assert_eq!(
        w.state.current().residency(home_of_target),
        Residency::Stored
    );
    let loaded = saved_and_loaded(&w);
    assert_eq!(
        loaded.state.current().residency(home_of_target),
        Residency::Stored
    );
    let actor = loaded
        .state
        .actors
        .get(&target.0)
        .expect("in the actor map");
    assert_eq!(loaded.content.creature(actor.creature).id, "ordgar");
    assert_eq!(actor.pos, target.1);
}

/// A stored chunk holding a common layer (a pile) and a rare one (a wall dug into) is the same
/// after a save and a load, and loads back into the level as it was stored.
#[test]
fn a_stored_chunk_with_common_and_rare_layers_survives_save_and_load() {
    let mut w = walk();
    let home = w.state.current().anchor.expect("an anchor");
    let o = home.origin();
    let (pile, dug) = (Pos::new(o.x + 3, o.y + 4), Pos::new(o.x + 5, o.y + 6));
    let content = w.content.clone();
    let level = w.state.current_mut();
    let object = content.object_id("dagger").expect("a dagger");
    level
        .objects
        .insert(pile, vec![crate::object::Stack::new(object, 1)]);
    level.dug.insert(dug, 7);
    let before = level.clone();
    go(&mut w, Chunk::new(home.x + 3, home.y));
    assert_eq!(w.state.current().residency(home), Residency::Stored);
    assert!(!w.state.current().objects.contains_key(&pile));
    let mut loaded = saved_and_loaded(&w);
    assert_eq!(loaded.state.current().chunks, w.state.current().chunks);
    go(&mut loaded, home);
    let level = loaded.state.current();
    assert_eq!(level.objects.get(&pile), before.objects.get(&pile));
    assert_eq!(level.dug.get(&dug), Some(&7));
}

/// A run that holds, besides its own, the world-sized level `id`: one chunk of it loaded, one
/// stored.
fn with_world(id: &str) -> crate::world::World {
    let [loaded, stored] = [Chunk::new(3, 4), Chunk::new(9, 4)];
    let mut level = crate::test_support::chunked_world(&[loaded, stored]);
    level.record_at_mut(Pos::new(0, 0)).id = id.into();
    let mut w = crate::test_support::world("showcase");
    let wall = w.content.terrain_id("wall").expect("a wall");
    let o = stored.origin();
    level.set_terrain(
        (&w.content, &mut crate::light::LightCache::default()),
        [(Pos::new(o.x + 5, o.y + 6), wall)],
    );
    assert!(level.store(stored, None));
    w.state.insert_level(level);
    w
}

#[test]
fn a_chunk_at_every_kind_of_depth_comes_back_the_same_from_a_save() {
    for id in ["world:-2", "world:0", "world:2"] {
        let w = with_world(id);
        let back = saved_and_loaded(&w);
        assert_eq!(back.state.levels[id], w.state.levels[id], "{id}");
        assert_eq!(back.state_hash(), w.state_hash(), "{id}");
    }
}

/// Nothing is made in the rock between two floors (§10.1), and a world-sized level lies at a depth.
#[test]
fn a_save_of_a_world_at_no_depth_is_refused() {
    for id in ["world:1", "world:-1", "world:02", "world:", "elsewhere"] {
        let w = with_world(id);
        let saved = crate::save::encode(&w);
        let refused = crate::save::decode(&saved, w.content.clone()).map(|_| ());
        let e = refused.expect_err(id).to_string();
        assert!(e.contains(&format!("world level `{id}`")), "{e}");
    }
}

/// The run's fall, what its squares are made with.
fn fall(w: &crate::world::World) -> &crate::mapgen::Fall {
    &w.lay.as_deref().expect("the run's lay").fall
}
