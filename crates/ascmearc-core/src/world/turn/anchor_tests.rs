//! The anchor follows the player (`docs/design/continuous-world.md` §5.2, §13 O10a), on the
//! world-sized fixture made at the run's moment ([`crate::test_support::chunked_run_now`]): it
//! moves when the player stands more than H cells outside its square, before any creature acts,
//! and a frozen chunk it brings into focus goes on where it froze (`freeze.rs`).

use super::focus::MARGIN;
use crate::chunk::{CHUNK, Chunk};
use crate::content::CreatureSpawn;
use crate::geom::{Dir, Pos};
use crate::test_support::{chunked_run_now, run, stand_at};
use crate::world::{ActorId, World};

/// The anchor of the tests, and the row of chunks it stands in: (0, 1) to (4, 1), each made and
/// loaded.
const ANCHOR: Chunk = Chunk::new(1, 1);
const ROW: [Chunk; 5] = [
    Chunk::new(0, 1),
    Chunk::new(1, 1),
    Chunk::new(2, 1),
    Chunk::new(3, 1),
    Chunk::new(4, 1),
];

/// A cell of chunk `c`, `dx` and `dy` into it (either may run past its edge).
fn cell(c: Chunk, dx: i32, dy: i32) -> Pos {
    let o = c.origin();
    Pos::new(o.x + dx, o.y + dy)
}

/// The fixture's row, each chunk a square of the overworld, `place` for the one in `with`; the
/// player on `at`, the anchor on [`ANCHOR`].
fn row_with(with: Chunk, place: &str, at: Pos) -> World {
    let ids: Vec<String> = ROW
        .iter()
        .map(|c| format!("local:{},{}", c.x, c.y))
        .collect();
    let places: Vec<(Chunk, &str)> = (ROW.iter().zip(&ids))
        .map(|(&c, id)| (c, if c == with { place } else { id.as_str() }))
        .collect();
    let mut w = chunked_run_now(&places, at);
    w.state.current_mut().anchor = Some(ANCHOR);
    w
}

/// [`row_with`] with every chunk its own square.
fn row(at: Pos) -> World {
    row_with(ANCHOR, "local:1,1", at)
}

fn anchor(w: &World) -> Option<Chunk> {
    w.state.current().anchor
}

/// A rat at `p` on the current level.
fn rat_at(w: &mut World, p: Pos) -> ActorId {
    let spawn = CreatureSpawn {
        creature: w.content().creature_id("rat").expect("a rat"),
        faction: None,
        alignment: None,
        npc: None,
        pos: p,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn)
}

#[test]
fn the_anchor_moves_to_the_players_chunk_when_they_stand_more_than_h_outside_it() {
    // H cells east of the anchor's square, then one more.
    let mut w = row(cell(ANCHOR, CHUNK - 1 + MARGIN - 1, 60));
    run(&mut w, "move:E");
    assert_eq!(anchor(&w), Some(ANCHOR), "H cells outside");
    run(&mut w, "move:E");
    assert_eq!(anchor(&w), Some(Chunk::new(2, 1)), "H + 1 cells outside");
}

#[test]
fn a_world_level_with_no_anchor_is_anchored_at_the_players_chunk_by_their_action() {
    let at = cell(Chunk::new(3, 1), 60, 60);
    let mut w = row(at);
    w.state.current_mut().anchor = None;
    run(&mut w, "wait");
    assert_eq!(anchor(&w), Some(Chunk::of(at)));
}

#[test]
fn a_creature_the_anchors_move_brings_into_focus_is_in_that_turn() {
    let mut w = row(cell(ANCHOR, CHUNK - 1 + MARGIN, 60));
    // In chunk (3, 1): outside the anchor's 3 × 3, inside its neighbour's. Far from able to act,
    // so whether it was in the turn shows in the energy it gained.
    let rat = rat_at(&mut w, cell(Chunk::new(3, 1), 60, 60));
    let low = -1_000_000;
    (w.state.actors.get_mut(&rat).expect("the rat")).energy = low;
    run(&mut w, "move:E");
    assert!(w.state.actors[&rat].energy > low);
}

#[test]
fn a_frozen_chunk_coming_into_focus_resumes_its_spawners_wait_where_it_froze() {
    // Chunk (3, 1) is a floor of Lytelscræf's, with a spawner, its next attempt 30 seconds off
    // as it froze; a day passes before the anchor's move brings it into focus.
    let comes = Chunk::new(3, 1);
    let mut w = row_with(comes, "lytelscraef:1", cell(ANCHOR, CHUNK - 1 + MARGIN, 60));
    let wait = crate::time::Duration::seconds(30);
    let at = w.state.time + wait;
    let record = (w.state.current_mut().chunks.get_mut(&comes)).expect("a made chunk");
    record.spawner.as_mut().expect("a spawner").at = at;
    w.freeze_chunk("world:0", comes);
    w.state.time += crate::time::Duration::hours(24);
    let thaw = w.state.time;
    run(&mut w, "move:E");
    let record = &w.state.current().chunks[&comes];
    assert_eq!(record.spawner.as_ref().expect("a spawner").at, thaw + wait);
}

/// Stands the player on each of `path` in turn, the anchor's rule applied after each (no time
/// passes), and checks the anchor and the chunks made and loaded never change. The fixture's
/// anchor is set by hand, so the land squares of its ring wait to be made, one an action
/// (`world/levels/surface.rs`): they are made first, where the player stands.
fn holds_along(w: &mut World, path: impl Iterator<Item = Pos>) {
    let mut made = usize::MAX;
    while w.state.current().chunks.len() != made {
        made = w.state.current().chunks.len();
        w.refocus();
    }
    let level = w.state.current();
    let made: Vec<Chunk> = level.chunks.keys().copied().collect();
    let loaded: Vec<Chunk> = level.terrain.loaded().collect();
    for p in path {
        stand_at(w, p);
        w.refocus();
        let level = w.state.current();
        assert_eq!(level.anchor, Some(ANCHOR), "at {p:?}");
        assert!(level.chunks.keys().copied().eq(made.iter().copied()));
        assert!(level.terrain.loaded().eq(loaded.iter().copied()));
    }
}

#[test]
fn stepping_back_and_forth_across_an_edge_never_moves_the_anchor() {
    let west = cell(ANCHOR, CHUNK - 1, 60);
    let mut w = row(west);
    let east = west.step(Dir::E);
    holds_along(&mut w, (0..100).flat_map(|_| [east, west]));
}

#[test]
fn circling_a_four_chunk_corner_never_moves_the_anchor() {
    // The point where the anchor, (2, 1), (1, 2), and (2, 2) meet; the loop reaches H cells past
    // the anchor's square on both axes at its far corner.
    let corner = cell(ANCHOR, CHUNK, CHUNK);
    let (lo, hi) = (-MARGIN, MARGIN - 1);
    let side = |from: Pos, dir: Dir| {
        (0..hi - lo).scan(from, move |p, _| {
            *p = p.step(dir);
            Some(*p)
        })
    };
    let start = Pos::new(corner.x + lo, corner.y + lo);
    let mut w = row(start);
    let lap = |_| {
        let ne = Pos::new(corner.x + hi, start.y);
        let se = Pos::new(corner.x + hi, corner.y + hi);
        let sw = Pos::new(start.x, corner.y + hi);
        (side(start, Dir::E))
            .chain(side(ne, Dir::S))
            .chain(side(se, Dir::W))
            .chain(side(sw, Dir::N))
    };
    holds_along(&mut w, (0..100).flat_map(lap));
}

#[test]
fn arriving_on_a_world_level_anchors_it_at_the_arrivals_chunk() {
    // The run on the showcase's hub; the world level left with its anchor three chunks east.
    let mut w = crate::test_support::world("showcase");
    let places: Vec<(Chunk, String)> = (ROW.iter())
        .map(|c| (*c, format!("local:{},{}", c.x, c.y)))
        .collect();
    let places: Vec<(Chunk, &str)> = places.iter().map(|(c, id)| (*c, id.as_str())).collect();
    let mut level = crate::test_support::chunked_world_made(&places, w.state.time);
    level.anchor = Some(Chunk::new(4, 1));
    w.state.insert_level(level);
    w.travel("world:0", Some(cell(ANCHOR, 60, 60)))
        .expect("the travel");
    assert_eq!(anchor(&w), Some(Chunk::of(w.player_pos())));
}
