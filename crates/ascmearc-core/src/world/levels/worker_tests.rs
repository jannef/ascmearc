//! The worker (`docs/design/continuous-world.md` §3.2, §8.3, §13 O10c): the surface's squares'
//! terrain made ahead on a thread of its own changes nothing a run holds, since a square's
//! contents are drawn when it is committed, from the run as it stands then; and the bases of
//! the stored squares a move of the anchor would load back, when the cache no longer keeps them.

use crate::chunk::Chunk;
use crate::geom::Pos;
use crate::test_support::{run, stand_at, world};
use crate::world::World;
use crate::world::turn::record::Residency;

fn anchor(w: &World) -> Chunk {
    w.state.current().anchor.expect("an anchor")
}

/// The middle of chunk `c`.
fn middle(c: Chunk) -> Pos {
    let o = c.origin();
    Pos::new(o.x + 60, o.y + 60)
}

/// The walk with the worker, or without it.
fn walk(worker: bool) -> World {
    let mut w = world("walk");
    if !worker {
        w.drop_worker();
    }
    w
}

/// Gives the player talent `id`, as a level's pick would.
fn grant(w: &mut World, id: &str) {
    let me = w.player_mut();
    let mut talents: Vec<crate::talent::Taken> = me.rare().talents.iter().cloned().collect();
    talents.push(crate::talent::Taken {
        id: id.into(),
        choice: None,
    });
    me.rare_mut().talents =
        serde_json::from_value(serde_json::to_value(&talents).expect("json")).expect("talents");
}

/// An action, after the worker has made all it was asked to (so the commits take its terrain).
fn act(w: &mut World, action: &str) {
    w.worker_finish();
    run(w, action);
}

/// Ten anchor moves: east and back, south and back, five actions in each place. After the
/// first move's first action, with squares of the ring still queued, the player's finds change
/// (they take Treasure hunter): the squares committed after it read another `Visit` than when
/// their terrain was asked for, and their ruins' loot is drawn for it.
fn ten_moves(w: &mut World) -> Vec<u64> {
    let a = anchor(w);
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
    let mut hashes = Vec::new();
    for (n, (dx, dy)) in steps.into_iter().enumerate() {
        let to = Chunk::new(a.x + dx, a.y + dy);
        stand_at(w, middle(to));
        act(w, "wait");
        assert_eq!(anchor(w), to, "move {n}");
        if n == 0 {
            grant(w, "treasure_hunter");
        }
        for _ in 0..4 {
            act(w, "wait");
        }
        hashes.push(w.state_hash());
    }
    hashes
}

#[test]
fn a_run_with_the_worker_and_one_without_hash_the_same_while_its_finds_change_mid_queue() {
    let (mut with, mut without) = (walk(true), walk(false));
    assert_eq!(ten_moves(&mut with), ten_moves(&mut without));
    assert!(
        with.worker_took() > 0,
        "no square took the worker's terrain"
    );
    assert_eq!(without.worker_took(), 0);
}

/// The chunks of the 5 × 5 around chunk `a` that are stored.
fn stored_around(w: &World, a: Chunk) -> Vec<Chunk> {
    let level = w.state.current();
    (a.y - 2..=a.y + 2)
        .flat_map(|y| (a.x - 2..=a.x + 2).map(move |x| Chunk::new(x, y)))
        .filter(|&c| level.residency(c) == Residency::Stored)
        .collect()
}

#[test]
fn a_stored_square_coming_back_takes_its_base_from_the_worker() {
    // The cache keeps no base: every stored square's would be made again in the action.
    let mut w = walk(true);
    w.drop_chunk_cache();
    let a = anchor(&w);
    // Every square of the 5 × 5 made at the start, then at three squares east.
    let east = Chunk::new(a.x + 3, a.y);
    for at in [a, east] {
        stand_at(&mut w, middle(at));
        for _ in 0..20 {
            act(&mut w, "wait");
        }
    }
    assert_eq!(anchor(&w), east);
    // Ten cells back into the chunk west of the anchor's: within its margin, so the anchor
    // stays, and the worker is asked for what its move there would load back.
    let back = Chunk::new(east.x - 1, east.y);
    stand_at(&mut w, Pos::new(east.origin().x - 10, east.origin().y + 60));
    act(&mut w, "wait");
    assert_eq!(anchor(&w), east);
    let coming = stored_around(&w, back);
    assert!(!coming.is_empty(), "nothing stored to come back");
    let took = w.worker_took();
    stand_at(&mut w, middle(back));
    act(&mut w, "wait");
    assert_eq!(anchor(&w), back);
    assert!(stored_around(&w, back).is_empty());
    assert_eq!(w.worker_took() - took, coming.len());
}
