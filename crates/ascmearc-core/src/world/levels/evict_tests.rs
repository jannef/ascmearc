//! Chunks evicted and loaded back (`docs/design/continuous-world.md` §3.3, §5.1, §8.4, §13
//! O10b): on the `walk` dev scenario's run, a made chunk the anchor's move leaves outside the
//! 5 × 5 is stored, one that comes back into it is loaded at once, and where it came back from
//! (the cache, or its record alone) changes nothing.

use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::test_support::{run, stand_at, world};
use crate::world::World;
use crate::world::turn::focus::MARGIN;
use crate::world::turn::record::Residency;

fn anchor(w: &World) -> Chunk {
    w.state.current().anchor.expect("an anchor")
}

/// A cell of chunk `c`, `dx` and `dy` into it.
fn cell(c: Chunk, dx: i32, dy: i32) -> Pos {
    let o = c.origin();
    Pos::new(o.x + dx, o.y + dy)
}

/// The chunks made, each with where it is.
fn made(w: &World) -> Vec<(Chunk, Residency)> {
    let level = w.state.current();
    (level.chunks.keys())
        .map(|&c| (c, level.residency(c)))
        .collect()
}

/// Its anchor's rule applied until its ring is made, no time passing.
fn settle(w: &mut World) {
    let mut count = usize::MAX;
    while w.state.current().chunks.len() != count {
        count = w.state.current().chunks.len();
        w.refocus();
    }
}

/// The walk settled around its start, with the cache of evicted chunks or without it.
fn walk(cache: bool) -> World {
    let mut w = world("walk");
    if !cache {
        w.drop_chunk_cache();
    }
    settle(&mut w);
    w
}

/// The player stood in the middle of chunk `c` and the anchor's rule applied: the anchor
/// moves there (no time passes), then its ring is made.
fn go(w: &mut World, c: Chunk) {
    stand_at(w, cell(c, 60, 60));
    w.refocus();
    assert_eq!(anchor(w), c);
    settle(w);
}

#[test]
fn a_made_chunk_the_anchors_move_leaves_outside_the_5x5_is_stored() {
    let mut w = walk(true);
    let a = anchor(&w);
    let west: Vec<Chunk> = (made(&w).into_iter())
        .filter(|(c, _)| c.x == a.x - 2)
        .map(|(c, _)| c)
        .collect();
    assert!(!west.is_empty());
    stand_at(&mut w, cell(a, CHUNK + MARGIN, 60));
    w.refocus();
    assert_eq!(anchor(&w), Chunk::new(a.x + 1, a.y));
    for c in west {
        assert_eq!(w.state.current().residency(c), Residency::Stored, "{c:?}");
    }
}

#[test]
fn a_stored_chunk_that_comes_back_into_the_5x5_is_loaded_at_once() {
    let mut w = walk(true);
    let a = anchor(&w);
    go(&mut w, Chunk::new(a.x + 3, a.y));
    let stored: Vec<Chunk> = (made(&w).into_iter())
        .filter(|(_, r)| *r == Residency::Stored)
        .map(|(c, _)| c)
        .collect();
    assert!(!stored.is_empty());
    stand_at(&mut w, cell(a, 60, 60));
    w.refocus();
    for c in stored {
        assert_eq!(w.state.current().residency(c), Residency::Loaded, "{c:?}");
    }
}

#[test]
fn a_stored_chunks_ice_clock_keeps_up_with_the_run_while_it_is_stored() {
    // Its cells and ice are out of the level: bringing the ice up moves its clock alone, as a
    // loaded chunk's moves with its ice.
    let mut w = walk(true);
    let a = anchor(&w);
    go(&mut w, Chunk::new(a.x + 3, a.y));
    let (stored, loaded) = (Chunk::new(a.x, a.y), Chunk::new(a.x + 3, a.y));
    assert_eq!(w.state.current().residency(stored), Residency::Stored);
    w.state.time += crate::time::Duration::hours(5);
    let content = w.content.clone();
    w.state.update_ice(&content, &mut w.lights);
    let clock = |c: Chunk| w.state.current().chunks[&c].ice_until;
    assert_eq!(clock(stored), crate::ice::tick_floor(w.state.time));
    assert_eq!(clock(stored), clock(loaded));
}

/// Goes three chunks east and back twice (no time passing): the first trip makes what the
/// far 5 × 5 holds; the second only stores and loads what was made, so it ends in the state
/// the first ended in.
fn there_and_back_again(cache: bool) {
    let mut w = walk(cache);
    let (home, far) = (anchor(&w), Chunk::new(anchor(&w).x + 3, anchor(&w).y));
    go(&mut w, far);
    go(&mut w, home);
    let (once, residency) = (w.state_hash(), made(&w));
    go(&mut w, far);
    let away = made(&w);
    assert!(
        away.iter()
            .any(|(c, r)| c.x < far.x - 2 && *r == Residency::Stored)
    );
    go(&mut w, home);
    assert_eq!(made(&w), residency);
    assert_eq!(w.state_hash(), once);
}

#[test]
fn leaving_and_returning_restores_every_chunk_exactly_from_the_cache() {
    there_and_back_again(true);
}

#[test]
fn leaving_and_returning_restores_every_chunk_exactly_from_its_record() {
    there_and_back_again(false);
}

#[test]
fn the_caches_presence_changes_no_state_hash() {
    let (mut with, mut without) = (walk(true), walk(false));
    let a = anchor(&with);
    // Ten anchor moves, east and back, south and back, a time spent in each place.
    let steps = [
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
    for (n, (dx, dy)) in steps.into_iter().enumerate() {
        let to = Chunk::new(a.x + dx, a.y + dy);
        for w in [&mut with, &mut without] {
            stand_at(w, cell(to, 60, 60));
            run(w, "wait*5");
            assert_eq!(anchor(w), to, "move {n}");
        }
        assert_eq!(with.state_hash(), without.state_hash(), "after move {n}");
    }
}

#[test]
fn a_run_saved_with_chunks_stored_goes_on_as_the_run_not_saved() {
    let mut w = walk(true);
    let home = anchor(&w);
    go(&mut w, Chunk::new(home.x + 3, home.y));
    // A turn, so what the player sees there is remembered, as a load remembers it.
    run(&mut w, "wait");
    assert!(made(&w).iter().any(|(_, r)| *r == Residency::Stored));
    let bytes = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    go(&mut w, home);
    go(&mut loaded, home);
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// The walk settled, a rat's corpse and its rising due by its chunk's clock at a cell of a made
/// chunk two west of the anchor (in the ring, frozen), then the anchor moved a chunk east, so
/// that chunk is stored, and five turns waited there.
fn rising_stored() -> (World, Chunk, Pos) {
    let mut w = walk(true);
    let home = anchor(&w);
    let west = (made(&w).into_iter())
        .map(|(c, _)| c)
        .find(|c| c.x == home.x - 2)
        .expect("a made chunk two west");
    let at = cell(west, 60, 60);
    let rat = w.content().creature_id("rat").expect("rat");
    let corpse = w.content().corpse_of(rat).expect("a corpse");
    let now = w.state.time;
    let level = w.state.current_mut();
    // The ring is frozen (`world/turn/freeze.rs`): its clock stands at the moment it froze.
    let frozen = level.chunks[&west].frozen_at.expect("the ring is frozen");
    level.set_pile(at, vec![crate::object::Stack::corpse(corpse, now)]);
    level.risings.push(crate::world::Rising {
        at: frozen,
        pos: at,
        from: rat,
        into: rat,
    });
    go(&mut w, Chunk::new(home.x + 1, home.y));
    assert_eq!(
        w.state.current().residency(Chunk::of(at)),
        Residency::Stored
    );
    run(&mut w, "wait*5");
    (w, home, at)
}

#[test]
fn a_rising_due_on_a_stored_chunk_waits_for_it() {
    let (w, _, _) = rising_stored();
    assert_eq!(w.risings().len(), 1);
}

#[test]
fn a_rising_that_waited_rises_once_its_chunk_is_in_focus_again() {
    // Two west of home, in the ring when the anchor is home: one west, on its row, brings it
    // into focus.
    let (mut w, home, at) = rising_stored();
    go(&mut w, Chunk::new(home.x - 1, Chunk::of(at).y));
    run(&mut w, "wait");
    assert!(w.risings().is_empty());
    assert!(
        w.state.current().objects_at(at).is_empty(),
        "the corpse rose"
    );
}
