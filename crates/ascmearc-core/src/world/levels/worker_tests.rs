//! The worker (`docs/design/continuous-world.md` §3.2, §8.3, §13 O10c): the surface's squares'
//! terrain made ahead on a thread of its own changes nothing a run holds, since a square's
//! contents are drawn when it is committed, from the run as it stands then; and the bases of
//! the squares a move of the anchor would store or load back, when the cache does not keep them.

use crate::chunk::Chunk;
use crate::geom::Pos;
use crate::test_support::{run, stand_at, world};
use crate::world::World;
use crate::world::turn::record::Residency;
use std::collections::BTreeMap;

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
    w.player_takes(id, None);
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
fn a_square_stored_or_coming_back_takes_its_base_from_the_worker() {
    // The cache keeps no base, as after loading a save: every one would be made in the action.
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
    let leaving = (w.state.current().terrain.loaded())
        .filter(|c| c.x > back.x + 2)
        .count();
    assert!(leaving > 0, "nothing loaded to store");
    let took = w.worker_took();
    stand_at(&mut w, middle(back));
    act(&mut w, "wait");
    assert_eq!(anchor(&w), back);
    assert!(stored_around(&w, back).is_empty());
    assert_eq!(w.worker_took() - took, coming.len() + leaving);
}

/// How many actions ahead of its commit the worker must have been asked for a square: the
/// anchor's move, past the edge of its square, makes or loads back up to 9 squares (a diagonal
/// one), committed one an action from the move on. Measured in release, a square takes the worker
/// about 9 ms against a walking turn of about 1 ms (a run, the bench's walk): about 80 actions
/// for a diagonal move's squares, and 79 is as early as a player in the middle of the anchor's
/// square can be asked from.
const LEAD: usize = 79;

/// Walks from the middle of the anchor's chunk one cell an action by `(dx, dy)`, past the
/// anchor's move into the next chunk and on until that move's ring is committed, the arrival's
/// ring committed first (it is asked for at the arrival: nothing could ask for it earlier).
/// Returns, for each square committed on the walk, how many actions before its commit the worker
/// was asked for it (and asked for it ever since).
fn leads_walking(dx: i32, dy: i32) -> Vec<(Chunk, usize)> {
    let mut w = walk(true);
    let a = anchor(&w);
    stand_at(&mut w, middle(a));
    for _ in 0..16 {
        act(&mut w, "wait");
    }
    let made = |w: &World| -> Vec<Chunk> { w.state.current().chunks.keys().copied().collect() };
    let key = |w: &World, c: Chunk| {
        let square = w.content.surface_square(&w.state.campaign, c);
        let square = square.expect("a square");
        (w.state.campaign.clone(), w.state.seed, square)
    };
    let start = middle(a);
    // Asked since the end of which action, by square.
    let mut since = BTreeMap::new();
    let mut leads = Vec::new();
    // To 21 cells past the edge (the anchor moves), then 9 more actions for its ring.
    for step in 1..=(60 + 21 + 9) {
        let before = made(&w);
        stand_at(&mut w, Pos::new(start.x + dx * step, start.y + dy * step));
        run(&mut w, "wait");
        for c in made(&w).into_iter().filter(|c| !before.contains(c)) {
            let asked = since.get(&key(&w, c)).copied();
            leads.push((c, asked.map_or(0, |at| step as usize - at)));
        }
        let asked = w.worker_asked();
        since.retain(|k, _| asked.contains(k));
        for k in asked {
            since.entry(k).or_insert(step as usize);
        }
    }
    assert_ne!(anchor(&w), a, "the anchor never moved");
    leads
}

#[test]
fn a_straight_walk_asks_for_each_square_well_ahead_of_its_commit() {
    let leads = leads_walking(1, 0);
    assert_eq!(leads.len(), 5, "the move's new ring: {leads:?}");
    let short: Vec<_> = leads.iter().filter(|(_, lead)| *lead < LEAD).collect();
    assert!(
        short.is_empty(),
        "asked fewer than {LEAD} actions ahead: {short:?}"
    );
}

#[test]
fn a_diagonal_walk_asks_for_each_square_well_ahead_of_its_commit() {
    let leads = leads_walking(1, 1);
    assert_eq!(leads.len(), 9, "the move's new ring: {leads:?}");
    let short: Vec<_> = leads.iter().filter(|(_, lead)| *lead < LEAD).collect();
    assert!(
        short.is_empty(),
        "asked fewer than {LEAD} actions ahead: {short:?}"
    );
}
