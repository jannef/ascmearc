//! Chunks evicted and loaded back (`docs/design/continuous-world.md` §3.3, §5.1, §8.4, §13
//! O10b): on the `walk` dev scenario's run, a made chunk the anchor's move leaves outside the
//! 5 × 5 is stored, one that comes back into it is loaded (at once in focus, one an action in the
//! ring), and where it came back from (the cache, or its record alone) changes nothing.

use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::test_support::walk::{anchor, cell, go, go_and_settle, middle, settle};
use crate::test_support::{run, stand_at, world};
use crate::world::World;
use crate::world::turn::focus::MARGIN;
use crate::world::turn::record::Residency;

/// The chunks made, each with where it is.
fn made(w: &World) -> Vec<(Chunk, Residency)> {
    let level = w.state.current();
    (level.chunks.keys())
        .map(|&c| (c, level.residency(c)))
        .collect()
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
fn a_stored_chunk_that_comes_back_is_loaded_at_once_in_focus_and_one_an_action_in_the_ring() {
    let mut w = walk(true);
    let a = anchor(&w);
    // One chunk back at a time, as a walk comes, then two at once, into focus.
    for (from, to) in [(3, 2), (4, 2)] {
        go_and_settle(&mut w, Chunk::new(a.x + from, a.y));
        let to = Chunk::new(a.x + to, a.y);
        let off = |c: Chunk| (c.x - to.x).abs().max((c.y - to.y).abs());
        let stored = |w: &World, ring: bool| -> Vec<Chunk> {
            (made(w).into_iter())
                .filter(|&(c, r)| r == Residency::Stored && off(c) <= 2 && (off(c) == 2) == ring)
                .map(|(c, _)| c)
                .collect()
        };
        assert_eq!(stored(&w, false).is_empty(), from == 3);
        let mut waiting = stored(&w, true);
        assert!(waiting.len() > 1);
        go(&mut w, to);
        while !waiting.is_empty() {
            waiting.remove(0);
            assert_eq!(stored(&w, false), []);
            assert_eq!(stored(&w, true), waiting);
            w.refocus();
        }
    }
}

/// Goes three chunks east and back twice (no time passing): the first trip makes what the
/// far 5 × 5 holds; the second only stores and loads what was made, so it ends in the state
/// the first ended in.
fn there_and_back_again(cache: bool) {
    let mut w = walk(cache);
    let (home, far) = (anchor(&w), Chunk::new(anchor(&w).x + 3, anchor(&w).y));
    go_and_settle(&mut w, far);
    go_and_settle(&mut w, home);
    let (once, residency) = (w.state_hash(), made(&w));
    go_and_settle(&mut w, far);
    let away = made(&w);
    assert!(
        away.iter()
            .any(|(c, r)| c.x < far.x - 2 && *r == Residency::Stored)
    );
    go_and_settle(&mut w, home);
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
            stand_at(w, middle(to));
            run(w, "wait*5");
            assert_eq!(anchor(w), to, "move {n}");
        }
        assert_eq!(with.state_hash(), without.state_hash(), "after move {n}");
    }
}

/// The run `w`, with the chunk cache and without it, stood by chunk `c` in `by`, then in `away`,
/// where `c` is stored, and back: its cells are as they were, and the cache changes nothing.
fn comes_back_alike(w: World, c: Chunk, by: Chunk, away: Chunk) {
    let mut without = w.clone();
    without.drop_chunk_cache();
    let mut runs = [w, without];
    for w in &mut runs {
        go(w, by);
        let cells = |w: &World| -> Vec<_> {
            let level = w.state.current();
            assert_eq!(level.residency(c), Residency::Loaded, "{c:?}");
            (0..CHUNK * CHUNK)
                .map(|i| level.terrain.get(cell(c, i % CHUNK, i / CHUNK)).copied())
                .collect()
        };
        let before = cells(w);
        go(w, away);
        run(w, "wait*5");
        assert_eq!(w.state.current().residency(c), Residency::Stored, "{c:?}");
        go(w, by);
        assert!(cells(w) == before, "{c:?} came back changed");
        run(w, "wait*5");
    }
    let [with, without] = &runs;
    assert_eq!(with.state_hash(), without.state_hash(), "{c:?}");
}

#[test]
fn a_square_of_every_kind_comes_back_alike_with_the_cache_or_without() {
    let at = |(x, y)| Chunk::new(x, y);
    for (square, by, away) in [
        // A bridge, a lake beside its shore, and a mountain beside the hills.
        ((62, 21), (62, 21), (66, 21)),
        ((56, 25), (55, 25), (59, 23)),
        ((52, 4), (52, 5), (52, 9)),
    ] {
        comes_back_alike(world("walk"), at(square), at(by), at(away));
    }
}

#[test]
fn a_placed_levels_squares_come_back_alike_with_the_cache_or_without() {
    // Cēaptūn's square, and its outskirts north of it.
    for c in [Chunk::new(18, 28), Chunk::new(18, 27)] {
        let mut w = world("ascmearc");
        stand_at(&mut w, Pos::new(c.x, c.y));
        run(&mut w, "descend");
        assert_eq!(Chunk::of(w.player_pos()), c);
        comes_back_alike(w, c, c, Chunk::new(c.x + 6, c.y));
    }
}

#[test]
fn a_run_saved_with_chunks_stored_goes_on_as_the_run_not_saved() {
    let mut w = walk(true);
    let home = anchor(&w);
    go_and_settle(&mut w, Chunk::new(home.x + 3, home.y));
    // On the way back, with stored squares of the ring waiting.
    go(&mut w, Chunk::new(home.x + 1, home.y));
    // A turn, so what the player sees there is remembered, as a load remembers it.
    run(&mut w, "wait");
    assert!(made(&w).iter().any(|(_, r)| *r == Residency::Stored));
    let bytes = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    go_and_settle(&mut w, home);
    go_and_settle(&mut loaded, home);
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
    });
    go_and_settle(&mut w, Chunk::new(home.x + 1, home.y));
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
    go_and_settle(&mut w, Chunk::new(home.x - 1, Chunk::of(at).y));
    run(&mut w, "wait");
    assert!(w.risings().is_empty());
    assert!(
        w.state.current().objects_at(at).is_empty(),
        "the corpse rose"
    );
}
