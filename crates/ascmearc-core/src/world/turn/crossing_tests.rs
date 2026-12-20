//! Creatures moving between chunks (`docs/design/continuous-world.md` §7, §13 O12): a chase
//! across a line, a step into a frozen chunk and the resumption, a follower across depths, and an
//! actor of a stored chunk through a save.
//!
//! The fixture is freezing's (`freeze_tests.rs`): a row of five grass chunks ((0, 1) to (4, 1)),
//! here anchored on (1, 1), so (3, 1) is a frozen chunk of the ring and (2, 1) is focus beside it.

use crate::chunk::{CHUNK, Chunk};
use crate::geom::{Dir, Pos};
use crate::test_support::{chunked_run_now, run, stand_at};
use crate::time::{Duration, GameTime};
use crate::world::{ActorId, AllySource, CompanionData, Shield, World};

/// The chunk of the ring a creature steps into.
const RING: Chunk = Chunk::new(3, 1);
/// The focus chunk beside it.
const EDGE: Chunk = Chunk::new(2, 1);
/// The fixture's anchor, two chunks west of [`RING`].
const ANCHOR: Chunk = Chunk::new(1, 1);
/// A day, a frozen chunk's time away.
const DAY: Duration = Duration::hours(24);

/// A cell of chunk `c`, `dx` and `dy` into it.
fn cell(c: Chunk, dx: i32, dy: i32) -> Pos {
    let o = c.origin();
    Pos::new(o.x + dx, o.y + dy)
}

/// The row of five, made now, no spawner anywhere; the player in the middle of `at`, its anchor.
fn row_at(at: Chunk) -> World {
    let ids: Vec<String> = (0..5).map(|x| format!("local:{x},1")).collect();
    let places: Vec<(Chunk, &str)> = (0..5)
        .map(|x| (Chunk::new(x, 1), ids[x as usize].as_str()))
        .collect();
    let mut w = chunked_run_now(&places, cell(at, 60, 60));
    let level = w.state.current_mut();
    level.anchor = Some(at);
    for record in level.chunks.values_mut() {
        record.spawner = None;
    }
    w
}

/// The row anchored on (2, 1), then moved on (1, 1) by the player's going there, so [`RING`]
/// froze as the anchor's move left it out of focus.
fn ring_frozen() -> World {
    let mut w = row_at(EDGE);
    stand_at(&mut w, cell(ANCHOR, 60, 60));
    w.refocus();
    assert_eq!(w.state.current().anchor, Some(ANCHOR));
    assert!(w.state.current().chunks[&RING].frozen_at.is_some());
    w
}

/// A creature of type `kind` at `p` on the current level, walking `route` (looping).
fn creature_at(w: &mut World, kind: &str, p: Pos, route: Vec<Dir>) -> ActorId {
    let spawn = crate::content::CreatureSpawn {
        creature: w.content().creature_id(kind).expect("the type"),
        faction: None,
        alignment: None,
        npc: None,
        pos: p,
        route,
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn)
}

/// The turns of waiting until a wolf at `wolf` hunting the player at `player` (where it last saw
/// them) stands beside them, on the row anchored on the player's chunk.
fn turns_to_reach(wolf: Pos, player: Pos) -> Option<usize> {
    let mut w = row_at(Chunk::of(player));
    stand_at(&mut w, player);
    // Made in one place for both (a place's danger makes the creature), then put at `wolf`.
    let id = creature_at(&mut w, "wolf", cell(EDGE, 60, 110), Vec::new());
    w.state.actors.set_pos(id, wolf);
    w.state
        .actors
        .get_mut(&id)
        .expect("the wolf")
        .mind
        .last_seen = Some(player);
    (0..20).find(|_| {
        let near = w.state.actors[&id].pos.chebyshev(w.player_pos()) <= 1;
        if !near {
            run(&mut w, "wait");
        }
        near
    })
}

/// §7.6's chase: a wolf at (119, 60) of one chunk, the player across the line in the next, keeps
/// its hunt over the line and reaches them on the turn it would inside one chunk. (S4a's step
/// across a line made this hold already; it guards the index's move, `actors.rs`.)
#[test]
fn a_wolf_hunting_across_a_chunk_line_reaches_the_player_on_the_turn_it_would_inside_one() {
    let across = turns_to_reach(cell(ANCHOR, CHUNK - 1, 60), cell(EDGE, 6, 60));
    let inside = turns_to_reach(cell(EDGE, 10, 60), cell(EDGE, 17, 60));
    assert!(across.is_some_and(|n| n > 0), "it comes: {across:?}");
    assert_eq!(across, inside);
}

/// §7.3, §7.6: a creature in focus whose route leads over the line into a frozen chunk of the
/// ring freezes as it steps in, at its own moment: it keeps its cell, energy, and route, and acts
/// no more there; when the chunk comes into focus a day later its moments move on by its own gap,
/// and it walks on in its first turn in focus.
#[test]
fn a_creature_stepping_into_a_frozen_chunk_freezes_there_and_resumes_as_it_was() {
    let mut w = ring_frozen();
    let route = vec![Dir::E, Dir::E, Dir::E, Dir::W, Dir::W, Dir::W];
    let rat = creature_at(&mut w, "rat", cell(EDGE, CHUNK - 1, 60), route.clone());
    let now = w.state.time;
    let rage = now + Duration::hours(30);
    let risen = now + Duration::hours(40);
    let shield = Shield {
        hp: 5,
        until: now + Duration::hours(26),
    };
    let a = w.state.actors.get_mut(&rat).expect("the rat");
    a.rare_mut().rage_sleeps = Some(rage);
    a.rare_mut().risen = Some(risen);
    a.rare_mut().shield = Some(shield);

    run(&mut w, "wait");
    let inside = cell(RING, 0, 60);
    let a = &w.state.actors[&rat];
    assert_eq!(a.pos, inside, "it stepped over the line");
    let froze: GameTime = a.frozen_at.expect("it froze as it stepped in");
    assert!(froze >= now && froze <= w.state.time, "{froze:?}");
    let (energy, mind) = (a.energy, a.mind);
    let patrol = a.patrol.clone().expect("its route");
    assert_eq!(
        (patrol.dirs().collect::<Vec<_>>(), patrol.step()),
        (route, 1)
    );

    // Frozen, it acts no more and nothing of it moves on.
    run(&mut w, "wait*3");
    let a = &w.state.actors[&rat];
    assert_eq!((a.pos, a.energy, a.mind), (inside, energy, mind));
    assert_eq!(a.patrol.as_ref().map(|p| p.step()), Some(1));
    assert_eq!(a.frozen_at, Some(froze));

    // A day later the player's going back brings the chunk into focus (the anchor's move).
    w.state.time += DAY;
    stand_at(&mut w, cell(EDGE, 60, 60));
    w.refocus();
    let gap = w.state.time.since(froze);
    let a = &w.state.actors[&rat];
    assert_eq!(a.frozen_at, None);
    assert_eq!((a.pos, a.energy, a.mind), (inside, energy, mind));
    assert_eq!(a.rare().rage_sleeps, Some(rage + gap));
    assert_eq!(a.rare().risen, Some(risen + gap));
    assert_eq!(a.rare().shield.map(|s| s.until), Some(shield.until + gap));

    run(&mut w, "wait");
    let a = &w.state.actors[&rat];
    assert_eq!(a.pos.y, inside.y);
    assert!(a.pos.x > inside.x, "it walked on east: {:?}", a.pos);
}

/// A step into a frozen chunk counts a freeze: the count is what lets the turn ask whether the
/// creature that acted froze, and only then (`schedule.rs`, #3363).
#[test]
fn a_step_into_a_frozen_chunk_counts_a_freeze() {
    let mut w = ring_frozen();
    let rat = creature_at(&mut w, "rat", cell(EDGE, CHUNK - 1, 60), Vec::new());
    let before = w.counts.freezes;
    w.move_actor(rat, cell(RING, 0, 60));
    assert!(w.state.actors[&rat].frozen_at.is_some());
    assert_eq!(w.counts.freezes, before + 1);
}

/// A step over a line between chunks in focus counts no freeze: a turn where nobody steps into
/// the frozen ring asks nobody whether they froze (`schedule.rs`, #3363).
#[test]
fn a_step_over_a_line_within_focus_counts_no_freeze() {
    let mut w = ring_frozen();
    let rat = creature_at(&mut w, "rat", cell(ANCHOR, CHUNK - 1, 60), Vec::new());
    let before = w.counts.freezes;
    w.move_actor(rat, cell(EDGE, 0, 60));
    assert_eq!(w.state.actors[&rat].frozen_at, None);
    assert_eq!(w.counts.freezes, before);
}

/// The level the showcase's run starts on, still in the fixture's run beside `world:0`.
fn start_level(w: &World) -> String {
    (w.state.levels.keys())
        .find(|id| id.as_str() != "world:0")
        .expect("the run's own level")
        .clone()
}

/// §7.4, §7.6: an ally beside the player goes with them to another level and is in focus there,
/// not frozen, though the level left froze behind them.
#[test]
fn an_ally_beside_the_player_goes_with_them_and_is_in_focus_there_unfrozen() {
    let mut w = row_at(ANCHOR);
    run(&mut w, "ally:wolf");
    let ally = w.allies_of(w.state.player)[0];
    let to = start_level(&w);
    run(&mut w, &format!("travel:{to}"));
    assert_eq!(w.state.current_level, to);
    let a = &w.state.actors[&ally];
    assert_eq!((a.level.as_str(), a.frozen_at), (to.as_str(), None));
    assert!(w.state.in_focus(&to).contains(&ally));
}

/// §7.4, §7.5: a companion left in a chunk that froze comes along wherever it stands; it arrives
/// thawed, its moments moved on by its own gap, never carrying the moment it froze.
#[test]
fn a_companion_left_in_a_frozen_chunk_arrives_thawed_by_its_gap() {
    let mut w = row_at(EDGE);
    let content = w.content.clone();
    run(&mut w, "ally:wolf");
    let id = w.allies_of(w.state.player)[0];
    let data = CompanionData {
        name: "Snel".into(),
        grade: 1,
        lift: 0,
        scent: None,
        quarry: None,
    };
    let now = w.state.time;
    let shield = Shield {
        hp: 5,
        until: now + Duration::hours(26),
    };
    let a = w.state.actors.get_mut(&id).expect("the wolf");
    a.edit(&content)
        .rare()
        .ally
        .as_mut()
        .expect("an ally")
        .source = AllySource::Companion(data);
    a.rare_mut().shield = Some(shield);
    w.state.actors.set_pos(id, cell(RING, 50, 60));
    // The player goes west: the anchor's move leaves the companion's chunk frozen.
    stand_at(&mut w, cell(ANCHOR, 60, 60));
    w.refocus();
    let froze = w.state.actors[&id]
        .frozen_at
        .expect("it froze with its chunk");
    w.state.time += DAY;
    let to = start_level(&w);
    run(&mut w, &format!("travel:{to}"));
    let a = &w.state.actors[&id];
    assert_eq!(a.level.as_str(), to.as_str(), "it came along");
    assert_eq!(a.frozen_at, None);
    let gap = w.state.time.since(froze);
    assert_eq!(a.rare().shield.map(|s| s.until), Some(shield.until + gap));
}

/// §7.1, §7.6: a creature of a stored chunk (a quest's quarry stands there as well as any) is in
/// the actor map after a save and a load, under its id, on its cell, and found in its chunk.
#[test]
fn a_creature_of_a_stored_chunk_keeps_its_id_through_a_save() {
    let mut w = row_at(EDGE);
    let far = Chunk::new(4, 1);
    let at = cell(far, 30, 30);
    let id = creature_at(&mut w, "wolf", at, Vec::new());
    // The player goes west: the anchor's move on (1, 1) stores (4, 1), outside its 5 × 5. A
    // turn, so what the player sees is remembered, as a load remembers it.
    stand_at(&mut w, cell(ANCHOR, 60, 60));
    run(&mut w, "wait");
    assert!(!w.state.current().terrain.is_loaded(far), "stored");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
    let a = &loaded.state.actors[&id];
    assert_eq!((a.id, a.pos, a.level.as_str()), (id, at, "world:0"));
    assert_eq!(a.creature, w.state.actors[&id].creature);
    let there: Vec<ActorId> = (loaded.state.actors.at_cell("world:0", at))
        .map(|a| a.id)
        .collect();
    assert!(there.contains(&id));
}
