//! The actor index by (level, chunk) and what reads it over focus
//! (`docs/design/continuous-world.md` §7.1, §6.1, §13 S4a), on the world-sized fixture
//! ([`crate::test_support::chunked_run`]).

use crate::chunk::{CHUNK, Chunk};
use crate::content::CreatureSpawn;
use crate::geom::{Dir, Pos};
use crate::test_support::chunked_run;
use crate::world::{ActorId, World};

/// A rat at `p` on the current level.
pub(crate) fn rat_at(w: &mut World, p: Pos) -> ActorId {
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

/// The fixture's level with its anchor at `anchor`: focus is the 3 × 3 around it.
pub(crate) fn anchor_at(w: &mut World, anchor: Chunk) {
    w.state.current_mut().anchor = Some(anchor);
}

/// The ids on the fixture's level whose chunk is in the 3 × 3 around `anchor`.
fn in_focus_around(w: &mut World, anchor: Chunk) -> Vec<ActorId> {
    anchor_at(w, anchor);
    let focus = w.state.current().focus_bound();
    let ids = w.state.actors.in_focus("world:0", focus);
    ids.iter().copied().collect()
}

#[test]
fn a_step_across_a_chunk_line_indexes_the_actor_in_the_new_chunk_at_once() {
    let mut w = chunked_run(&[Chunk::new(0, 0), Chunk::new(1, 0)], Pos::new(10, 10));
    let rat = rat_at(&mut w, Pos::new(CHUNK - 1, 60));
    // The 3 × 3 around (2, 0) holds chunk (1, 0), not (0, 0).
    assert!(!in_focus_around(&mut w, Chunk::new(2, 0)).contains(&rat));
    let stepped = w.creature_steps(rat, Dir::E, &mut Vec::new());
    assert!(matches!(
        stepped,
        crate::world::creatures::ai::Stepped::Moved(_)
    ));
    assert_eq!(w.state.actors[&rat].pos, Pos::new(CHUNK, 60));
    assert!(in_focus_around(&mut w, Chunk::new(2, 0)).contains(&rat));
    assert!(w.state.actors.indexed());
}

#[test]
fn only_the_player_and_the_creatures_in_focus_take_turns_by_ascending_id() {
    let loaded = [Chunk::new(0, 0), Chunk::new(1, 1), Chunk::new(3, 0)];
    let mut w = chunked_run(&loaded, Pos::new(10, 10));
    let near = rat_at(&mut w, Pos::new(CHUNK + 5, CHUNK + 5));
    let far = rat_at(&mut w, Pos::new(3 * CHUNK + 5, 5));
    let first = rat_at(&mut w, Pos::new(20, 20));
    assert!(near < far && far < first);
    anchor_at(&mut w, Chunk::new(0, 0));
    let order: Vec<ActorId> = w.turn_order().iter().map(|s| s.id).collect();
    assert_eq!(order, [w.state.player, near, first]);
}

#[test]
fn a_creature_outside_focus_does_not_block_a_shot() {
    let loaded = [Chunk::new(1, 0), Chunk::new(2, 0)];
    let mut w = chunked_run(&loaded, Pos::new(CHUNK + 10, 10));
    let (from, to) = (Pos::new(2 * CHUNK - 10, 60), Pos::new(2 * CHUNK + 10, 60));
    let shooter = rat_at(&mut w, from);
    let target = rat_at(&mut w, to);
    rat_at(&mut w, Pos::new(2 * CHUNK, 60));
    anchor_at(&mut w, Chunk::new(0, 0));
    assert!(w.clear_shot(from, to, shooter, target));
}

#[test]
fn a_chunked_level_put_in_the_run_is_keyed_by_chunk_at_once() {
    let (here, east) = (Chunk::new(0, 0), Chunk::new(1, 0));
    let mut w = crate::test_support::world("showcase");
    w.state
        .insert_level(crate::test_support::chunked_world(&[here, east]));
    let spawn = CreatureSpawn {
        creature: w.content().creature_id("rat").expect("a rat"),
        faction: None,
        alignment: None,
        npc: None,
        pos: Pos::new(CHUNK + 5, 5),
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let content = w.content.clone();
    let rat =
        crate::world::levels::travel::make_creature(&mut w.state, &content, "world:0", &spawn);
    let only_here = crate::light::Area {
        min: here.origin(),
        max: Pos::new(CHUNK - 1, CHUNK - 1),
    };
    let ids = w.state.actors.in_focus("world:0", Some(only_here));
    assert!(!ids.contains(&rat));
}

#[test]
fn a_look_round_reads_the_focus_chunks_within_reach_and_everyone_in_focus_there() {
    let loaded = [Chunk::new(0, 0), Chunk::new(1, 0), Chunk::new(2, 0)];
    let mut w = chunked_run(&loaded, Pos::new(10, 10));
    let (from, reach) = (Pos::new(CHUNK - 3, 60), 10);
    // Across the chunk line, within reach; and in focus, but chunks beyond it.
    let near = rat_at(&mut w, Pos::new(CHUNK + 5, 60));
    let far = rat_at(&mut w, Pos::new(2 * CHUNK + 60, 60));
    anchor_at(&mut w, Chunk::new(1, 0));
    let ids = w.state.in_focus_near("world:0", from, reach);
    let read = |id| w.state.actors.of_near(&ids).any(|a| a.id == id);
    assert_eq!((read(near), read(far)), (true, false));
}

/// Who is in focus on the fixture's level, if it is the kept set (`WorldState::keep_focus`).
fn kept(w: &World) -> Option<Vec<ActorId>> {
    match w.state.in_focus("world:0") {
        std::borrow::Cow::Borrowed(ids) => Some(ids.iter().copied().collect()),
        std::borrow::Cow::Owned(_) => None,
    }
}

/// Focus kept as a turn begins is the one set every reader borrows, never built per reader
/// (#3267), and it follows each actor that crosses its edge or leaves the run.
#[test]
fn focus_kept_is_borrowed_and_follows_each_move_in_and_out() {
    let loaded = [Chunk::new(0, 0), Chunk::new(1, 0), Chunk::new(2, 0)];
    let mut w = chunked_run(&loaded, Pos::new(10, 10));
    // Focus is chunks -1 to 1 across: (2, 0) is outside it.
    anchor_at(&mut w, Chunk::new(0, 0));
    w.state.keep_focus("world:0");
    let (inside, outside) = (Pos::new(2 * CHUNK - 1, 60), Pos::new(2 * CHUNK, 60));
    let rat = rat_at(&mut w, inside);
    assert!(kept(&w).expect("kept").contains(&rat));
    w.state.actors.set_pos(rat, outside);
    assert!(!kept(&w).expect("kept").contains(&rat));
    w.state.actors.set_pos(rat, inside);
    assert!(kept(&w).expect("kept").contains(&rat));
    w.state.actors.remove(&rat);
    assert!(!kept(&w).expect("kept").contains(&rat));
    assert!(w.state.actors.indexed());
}

/// A focus moved since it was kept is never read from the kept set: its readers get the ids
/// under the focus they ask for.
#[test]
fn a_focus_moved_since_it_was_kept_is_read_afresh() {
    let loaded = [Chunk::new(0, 0), Chunk::new(1, 0), Chunk::new(2, 0)];
    let mut w = chunked_run(&loaded, Pos::new(10, 10));
    let far = rat_at(&mut w, Pos::new(2 * CHUNK + 5, 60));
    anchor_at(&mut w, Chunk::new(0, 0));
    w.state.keep_focus("world:0");
    assert!(!kept(&w).expect("kept").contains(&far));
    anchor_at(&mut w, Chunk::new(1, 0));
    assert_eq!(kept(&w), None);
    assert!(w.state.in_focus("world:0").contains(&far));
}

/// Who is loaded on the fixture's level, if it is the kept set (`WorldState::keep_focus`).
fn kept_loaded(w: &World) -> Option<Vec<ActorId>> {
    match w.state.loaded("world:0") {
        std::borrow::Cow::Borrowed(ids) => Some(ids.iter().copied().collect()),
        std::borrow::Cow::Owned(_) => None,
    }
}

/// The ids on the fixture's level whose cell is in a loaded chunk, from the actors themselves.
fn loaded_scanned(w: &World) -> Vec<ActorId> {
    let level = w.state.levels.get("world:0").expect("the level");
    (w.state.actors.values())
        .filter(|a| a.level == "world:0" && level.terrain.is_loaded(Chunk::of(a.pos)))
        .map(|a| a.id)
        .collect()
}

/// Who is loaded, kept as a turn begins, is the one set every reader borrows, never built per
/// reader (#3382), and it follows each actor that steps out of a loaded chunk or back, leaves
/// the run, or comes into it.
#[test]
fn loaded_kept_is_borrowed_and_follows_each_move_in_and_out() {
    let loaded = [Chunk::new(0, 0), Chunk::new(1, 0)];
    let mut w = chunked_run(&loaded, Pos::new(10, 10));
    anchor_at(&mut w, Chunk::new(0, 0));
    w.state.keep_focus("world:0");
    let (inside, outside) = (Pos::new(2 * CHUNK - 1, 60), Pos::new(2 * CHUNK, 60));
    let rat = rat_at(&mut w, inside);
    assert_eq!(kept_loaded(&w), Some(loaded_scanned(&w)));
    assert!(loaded_scanned(&w).contains(&rat));
    w.state.actors.set_pos(rat, outside);
    assert_eq!(kept_loaded(&w), Some(loaded_scanned(&w)));
    assert!(!loaded_scanned(&w).contains(&rat));
    w.state.actors.set_pos(rat, inside);
    assert_eq!(kept_loaded(&w), Some(loaded_scanned(&w)));
    let gone = w.state.actors.remove(&rat).expect("the rat");
    assert_eq!(kept_loaded(&w), Some(loaded_scanned(&w)));
    w.state.actors.insert(rat, gone);
    assert_eq!(kept_loaded(&w), Some(loaded_scanned(&w)));
    assert!(loaded_scanned(&w).contains(&rat));
    w.state.actors.retain(|id, _| *id != rat);
    assert_eq!(kept_loaded(&w), Some(loaded_scanned(&w)));
    assert!(w.state.actors.indexed());
}

/// A chunk stored or loaded since who is loaded was kept is never read from the kept set: its
/// readers get the ids of the chunks loaded now, and the next turn's keeping borrows again.
#[test]
fn a_chunk_stored_since_loaded_was_kept_is_read_afresh() {
    let loaded = [Chunk::new(0, 0), Chunk::new(1, 0)];
    let mut w = chunked_run(&loaded, Pos::new(10, 10));
    anchor_at(&mut w, Chunk::new(0, 0));
    let east = rat_at(&mut w, Pos::new(CHUNK + 5, 60));
    w.state.keep_focus("world:0");
    assert!(kept_loaded(&w).expect("kept").contains(&east));
    w.state.current_mut().unload_chunk(Chunk::new(1, 0));
    assert_eq!(kept_loaded(&w), None);
    assert!(!w.state.loaded("world:0").contains(&east));
    w.state.keep_focus("world:0");
    assert_eq!(kept_loaded(&w), Some(loaded_scanned(&w)));
}

/// Who stands beside `p` among `actors`, in their order: what the free-blow checks keep (#3396).
fn beside<'a>(actors: impl Iterator<Item = &'a crate::world::Actor>, p: Pos) -> Vec<ActorId> {
    (actors.filter(|a| a.pos.chebyshev(p) == 1))
        .map(|a| a.id)
        .collect()
}

/// The free-blow checks read only the chunks that reach the mover's cell (#3396): they find
/// exactly the actors beside it that a walk over everyone in focus finds, in the same order,
/// across a chunk's line too.
#[test]
fn the_actors_beside_a_cell_read_near_it_are_those_the_whole_focus_has() {
    let loaded = [Chunk::new(0, 0), Chunk::new(1, 0), Chunk::new(2, 0)];
    let mut w = chunked_run(&loaded, Pos::new(10, 10));
    // Made out of position order, either side of the line between chunks 0 and 1.
    let cells = [(1, 0), (-1, 1), (0, -1), (-1, -1), (1, 1), (-1, 0), (3, 0)];
    let line = Pos::new(CHUNK, 60);
    for (dx, dy) in cells {
        rat_at(&mut w, Pos::new(line.x + dx, line.y + dy));
    }
    anchor_at(&mut w, Chunk::new(1, 0));
    let everyone = w.state.in_focus("world:0");
    for mover in [line, Pos::new(CHUNK - 1, 60), Pos::new(CHUNK + 2, 60)] {
        let near = w.state.in_focus_near("world:0", mover, 1);
        let found = beside(w.state.actors.of_near(&near), mover);
        assert_eq!(
            found,
            beside(w.state.actors.of(&everyone), mover),
            "beside {mover}"
        );
        assert!(!found.is_empty(), "someone beside {mover}");
    }
}
