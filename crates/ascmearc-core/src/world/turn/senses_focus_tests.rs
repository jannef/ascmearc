//! The senses and the spawner over focus (`docs/design/continuous-world.md` §6.1, §5.4, §13 S4b):
//! on the world-sized fixture ([`crate::test_support::chunked_run`]) a frozen listener does not
//! hear, each chunk in focus keeps its own spawner and cap, and the senses read no actor of a
//! stored chunk.

use crate::chunk::{CHUNK, Chunk};
use crate::content::CreatureSpawn;
use crate::geom::Pos;
use crate::noise::{self, Noise, SoundKind};
use crate::perception::Perception;
use crate::test_support::{chunked_run, chunked_run_of};
use crate::world::turn::actors::watch;
use crate::world::{ActorId, ChunkRecord, World};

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

/// A cell of chunk `c`, `dx` and `dy` into it.
fn cell(c: Chunk, dx: i32, dy: i32) -> Pos {
    let o = c.origin();
    Pos::new(o.x + dx, o.y + dy)
}

#[test]
fn a_listener_outside_focus_does_not_hear() {
    let loaded = [0, 1, 2, 3].map(|x| Chunk::new(x, 0));
    let mut w = chunked_run(&loaded, cell(Chunk::new(1, 0), 60, 60));
    let frozen = rat_at(&mut w, cell(Chunk::new(3, 0), 2, 60));
    // Focus is chunks 0 to 2 of the row: the rat stands just across its edge.
    w.state.current_mut().anchor = Some(Chunk::new(1, 0));
    let made = Noise {
        kind: SoundKind::Fighting,
        at: cell(Chunk::new(2, 0), CHUNK - 3, 60),
        loudness: 100,
        maker: None,
    };
    let reached = noise::hearers(&w.state, &w.content, made);
    assert!(reached.iter().all(|r| r.id != frozen), "{reached:?}");
}

/// Two chunks side by side, each of a place with a spawner (a floor of Lytelscræf's), the
/// player in the eastern one, the anchor on it.
const WEST: Chunk = Chunk::new(0, 0);
const EAST: Chunk = Chunk::new(1, 0);

fn two_spawners() -> World {
    let place = "lytelscraef:1";
    let mut w = chunked_run_of(&[(WEST, place), (EAST, place)], cell(EAST, 60, 60));
    w.state.current_mut().anchor = Some(EAST);
    w
}

fn record(w: &mut World, c: Chunk) -> &mut ChunkRecord {
    (w.state.current_mut().chunks.get_mut(&c)).expect("a made chunk")
}

#[test]
fn hostiles_in_another_focus_chunk_do_not_count_against_this_ones_cap() {
    let mut w = two_spawners();
    let walkable = record(&mut w, WEST)
        .spawner
        .as_ref()
        .expect("a spawner")
        .walkable;
    let (_, _, spawning) = w.content.spawning("lytelscraef:1").expect("a danger");
    let cap = i32::try_from(spawning.cap_for(walkable)).expect("a small cap");
    for i in 0..cap {
        rat_at(&mut w, cell(WEST, 10 + i, 10));
    }
    assert_eq!(w.hostiles_here(), 0);
}

#[test]
fn each_chunk_in_focus_makes_its_own_spawners_attempt() {
    let mut w = two_spawners();
    let due = w.state.time;
    for c in [WEST, EAST] {
        record(&mut w, c).spawner.as_mut().expect("a spawner").at = due;
    }
    w.spawn_tick();
    for c in [WEST, EAST] {
        let at = record(&mut w, c).spawner.as_ref().expect("a spawner").at;
        assert!(at > due, "chunk {c:?} made no attempt");
    }
}

/// The fixture with the player in chunk (1, 0) and a rat beside them, and `n` rats in a chunk
/// made and stored (not loaded) far off; returns the stored rats.
fn crowd_in_a_stored_chunk(n: u32) -> (World, Vec<ActorId>) {
    let here = Chunk::new(1, 0);
    let mut w = chunked_run(&[Chunk::new(0, 0), here], cell(here, 60, 60));
    w.state.current_mut().anchor = Some(here);
    let near = rat_at(&mut w, cell(here, 62, 60));
    let stored = Chunk::new(8, 8);
    let record = w.state.current().record.clone();
    w.state.current_mut().chunks.insert(stored, record);
    let rat = w.state.actors[&near].clone();
    let mut crowd = Vec::new();
    for i in 0..n {
        let id = ActorId(w.state.next_actor_id);
        w.state.next_actor_id += 1;
        let mut one = rat.clone();
        let (dx, dy) = (
            i32::try_from(i % 100).unwrap_or(0),
            i32::try_from(i / 100).unwrap_or(0),
        );
        (one.id, one.pos, one.key) = (id, cell(stored, dx, dy), format!("crowd/{i}"));
        w.state.actors.insert(id, one);
        crowd.push(id);
    }
    (w, crowd)
}

#[test]
fn the_senses_read_no_actor_of_a_stored_chunk() {
    let (mut w, crowd) = crowd_in_a_stored_chunk(10_000);
    let near = w.state.player().pos;
    let near_rat = (w.state.actors.values()).find(|a| a.pos == Pos::new(near.x + 2, near.y));
    let rat = near_rat.map(|a| a.id).expect("the rat beside the player");
    let player = w.state.player;
    let ((), handed) = watch(|| {
        let mut lights = std::mem::take(&mut w.lights);
        let _ = Perception::compute(&w.state, &w.content, &mut lights);
        w.lights = lights;
        let made = Noise {
            kind: SoundKind::Fighting,
            at: near,
            loudness: 100,
            maker: Some(player),
        };
        let _ = noise::hearers(&w.state, &w.content, made);
        w.attack_noticed(player, rat);
        let _ = w.hostiles_here();
    });
    assert!(handed.contains(&rat), "the readers ran");
    assert!(!crowd.iter().any(|id| handed.contains(id)));
}
