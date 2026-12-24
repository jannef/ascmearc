//! Floors over several chunks (`docs/design/continuous-world.md` §3.4), on a dungeon given to the
//! test world: a floor of one chunk, one of three in a row, on down from the last of them, and one
//! of two by two.

use super::surface::world_level;
use crate::action::Breach;
use crate::chunk::{CHUNK, Chunk, chunks_of};
use crate::content::{Content, Placement, SealGate, SealStone, StairsDir};
use crate::geom::{Dir, Pos};
use crate::mapgen::{Shape, contents, terrain};
use crate::test_support::walk::{cell, go, go_and_settle, middle, settle};
use crate::test_support::{put_in, run, scene, stand_at};
use crate::world::World;
use crate::world::turn::record::Residency;
use ascmearc_floors::search::cheapest_path;
use std::sync::Arc;

const HALLS: &str = r#"
[[dungeon]]
id = "long_halls"
name = "The Long Halls"
depth = 4

[dungeon.level]
generator = { kind = "voronoi" }
size = [80, 60]
danger = 3
population = ["rat", "kobold"]
loot = [2, 4]
room_effects = { chance = 0 }
shops = { chance = 0 }

[[dungeon.levels]]
from = 2
size = [340, 60]

[[dungeon.levels]]
from = 3
chunk = [2, 0]

[[dungeon.levels]]
from = 4
chunk = [2, 0]
size = [220, 200]
"#;

/// The floors over several chunks.
const LARGE: [u32; 2] = [2, 4];

fn content() -> Arc<Content> {
    let home = "campaigns/showcase";
    scene("")
        .file(&format!("{home}/data/world.toml"), "")
        .file(&format!("{home}/data/dungeons/long_halls.toml"), HALLS)
        .edit(
            &format!("{home}/levels/overworld.toml"),
            "to = \"vast\"",
            "to = \"long_halls:1\"",
        )
        .without_shared_vaults()
        .content()
}

fn place(n: u32) -> Placement {
    let content = content();
    let world = content.world_of("showcase").expect("a world");
    *world.place(&format!("long_halls:{n}")).expect("placed")
}

fn chunks(n: u32) -> Vec<Chunk> {
    chunks_of(place(n).cells).collect()
}

/// `w` at floor `n`'s depth, in the middle of chunk `c`, its focus made.
fn down(w: World, n: u32, c: Chunk) -> World {
    let level = world_level(&w.content, ("showcase", place(n).z, w.state.time)).expect("a world");
    let mut w = put_in(w, level, middle(c));
    go(&mut w, c);
    w
}

fn halls(n: u32, c: Chunk) -> World {
    let w = World::new(content(), "walk", Some(1)).expect("a run");
    down(w, n, c)
}

/// Whichever of its chunks is needed first, from beside it or from the ring, the floor is the one
/// floor, its things and creatures drawn once, each chunk as full as a floor of its own.
#[test]
fn a_large_floor_is_the_same_whichever_chunk_is_asked_for_first() {
    for n in LARGE {
        let all = chunks(n);
        let far = Chunk::new(all[0].x - 2, all[0].y);
        let floors: Vec<_> = (all.iter().chain([&far]))
            .map(|&c| {
                let mut w = halls(n, c);
                settle(&mut w);
                let made = |c: &Chunk| w.state.current().chunks.contains_key(c);
                assert!(all.iter().all(made), "floor {n} from {c:?}");
                go_and_settle(&mut w, all[1]);
                let level = w.state.current();
                let parts = all.iter().map(|c| {
                    let mut record = level.chunks[c].clone();
                    record.frozen_at = None;
                    (record, level.terrain.chunk(*c).expect("loaded").to_vec())
                });
                let parts: Vec<_> = parts.collect();
                let folk = (w.state.actors.values()).filter(|a| a.id != w.state.player);
                let folk: Vec<_> = (folk.filter(|a| a.level == *level.id()))
                    .map(|a| (a.id, a.pos, a.creature, a.equipment().clone()))
                    .collect();
                (parts, folk, level.objects.clone())
            })
            .collect();
        let (parts, folk, things) = &floors[0];
        assert!(!things.is_empty());
        for (c, other) in all.iter().zip(&floors[1..]) {
            assert!(*other == floors[0], "floor {n}, after {c:?}");
        }
        let content = content();
        let (_, _, spawning) = content
            .spawning(&format!("long_halls:{n}"))
            .expect("a rule");
        let caps = parts.iter().map(|(record, _)| {
            let spawner = record.spawner.as_ref().expect("a spawner");
            spawning.cap_for(spawner.walkable)
        });
        assert_eq!(folk.len(), caps.sum::<u32>() as usize, "floor {n}");
    }
}

/// The floor lies over the lines between its chunks as it is made alone, and is walked from stair
/// to stair with one arrival.
#[test]
fn a_large_floor_has_no_seam() {
    let content = content();
    for n in LARGE {
        let (all, lies) = (chunks(n), place(n).cells);
        let id = format!("long_halls:{n}");
        let from = content.way_into(&id);
        let alone = terrain(&content, ("showcase", 1), &id, from, Shape::default());
        let run = World::new(content.clone(), "walk", Some(1)).expect("a run");
        let alone = run.as_now(&id, |visit| contents(&content, alone.expect("made"), visit));
        let mut w = halls(n, all[1]);
        settle(&mut w);
        for (p, t) in alone.terrain.iter() {
            let at = Pos::new(lies.x + p.x, lies.y + p.y);
            assert_eq!(w.state.current().terrain.get(at), Some(t), "{id} at {p}");
        }
        // From end to end: the open cells furthest apart by their columns.
        let ways = alone.ways(&content);
        let open = || (alone.terrain.iter()).filter(|(p, _)| ways.unlocked(*p));
        let west = open().min_by_key(|(p, _)| p.x).expect("a way").0;
        let east = open().max_by_key(|(p, _)| p.x).expect("a way").0;
        let cost = |p: Pos| ways.unlocked(p).then_some(1);
        let path = cheapest_path(lies.w, lies.h, &[(west, 0)], cost, |p| p == east, 0);
        let path = path.expect("joined");
        let on_world = |p: Pos| Pos::new(lies.x + p.x, lies.y + p.y);
        // Come to from the rock beside it.
        stand_at(&mut w, cell(all[0], -1, CHUNK / 2));
        w.refocus();
        let me = w.state.player;
        let mut stood = std::collections::BTreeSet::new();
        // Each change of place is an arrival (`World::cross_place`).
        let (mut was, mut arrivals) = (w.state.here().id, 0);
        assert_ne!(was.as_str(), id);
        for p in path.into_iter().map(on_world) {
            w.move_actor(me, p);
            w.refocus();
            let here = w.state.here().id;
            arrivals += u32::from(here != was);
            was = here;
            stood.insert(Chunk::of(p));
        }
        assert!(stood.len() > 1, "{id}: over a line");
        assert_eq!((was.as_str(), arrivals), (id.as_str(), 1));
    }
}

/// Each stair of the halls stands on one cell of both floors, on the record of its chunk.
#[test]
fn a_large_floors_stairs_are_the_floors_beside_it() {
    let stairs = |n: u32, dir: StairsDir| -> Vec<Pos> {
        let mut w = halls(n, chunks(n)[0]);
        settle(&mut w);
        let level = w.state.current();
        let mine = chunks(n).into_iter().map(|c| (c, &level.chunks[&c]));
        mine.flat_map(|(c, record)| record.stairs.iter().map(move |s| (c, s)))
            .inspect(|(c, s)| assert_eq!(Chunk::of(s.pos), *c))
            .filter(|(_, s)| s.dir == dir)
            .map(|(_, s)| s.pos)
            .collect()
    };
    for n in 1..4 {
        let (down, up) = (stairs(n, StairsDir::Down), stairs(n + 1, StairsDir::Up));
        assert_eq!(down.len(), 1, "floor {n}");
        assert_eq!(down, up, "floor {n}");
    }
}

/// Dug into in every chunk, left a chunk at a time with a save at each, and come back to the same
/// way, a large floor is as it was, the same with a worker and a cache and without.
#[test]
fn a_large_floor_left_a_chunk_at_a_time_comes_back_as_it_was() {
    for n in LARGE {
        let all = chunks(n);
        let round = |worker: bool| {
            let mut w = halls(n, all[0]);
            let bare = |w: &mut World| {
                if !worker {
                    w.drop_worker();
                    w.drop_chunk_cache();
                }
            };
            bare(&mut w);
            settle(&mut w);
            let wall = w.content.terrain_id("wall").expect("wall");
            for &c in &all {
                go_and_settle(&mut w, c);
                let dug = cell(c, 60, 3);
                w.set_terrain(dug, wall);
                w.break_wall(dug, Breach::Dug, &mut Vec::new());
            }
            let cells = |w: &World| -> Vec<_> {
                let level = w.state.current();
                (all.iter()
                    .map(|c| level.terrain.chunk(*c).map(<[_]>::to_vec)))
                .collect()
            };
            go_and_settle(&mut w, all[1]);
            let made = cells(&w);
            assert!(made.iter().all(Option::is_some));
            let mut stored = Vec::new();
            let away = (0..6).chain((0..5).rev());
            for dx in away {
                let saved = crate::save::encode(&w);
                w = crate::save::decode(&saved, w.content.clone()).expect("loads");
                bare(&mut w);
                go_and_settle(&mut w, Chunk::new(all[1].x + dx, all[1].y));
                let level = w.state.current();
                let gone = |c: &&Chunk| level.residency(**c) == Residency::Stored;
                stored.push(all.iter().filter(gone).count());
            }
            assert!(stored.contains(&1) || n == 4, "a chunk alone: {stored:?}");
            assert!(stored.contains(&all.len()), "all of it: {stored:?}");
            assert_eq!(cells(&w), made, "floor {n}");
            w
        };
        assert_eq!(round(true).state_hash(), round(false).state_hash());
    }
}

/// While the player is on a floor, the worker makes the one its stairs lead to; the arrival takes
/// it, and the run is the one that made it there and then.
#[test]
fn the_floor_below_is_made_ahead() {
    let [first, wide] = [chunks(1)[0], chunks(2)[0]];
    let run = |worker: bool| {
        let mut w = halls(1, first);
        if !worker {
            w.drop_worker();
        }
        settle(&mut w);
        w.worker_finish();
        let ahead = w.worker_asked().iter().any(|key| key.2 == "long_halls:2");
        assert_eq!(ahead, worker);
        let took = w.worker_took();
        let level = world_level(&w.content, ("showcase", place(2).z, w.state.time));
        let level = level.expect("a world");
        let id = level.id().to_string();
        let mut w = put_in(w, level, middle(wide));
        // The arrival alone: the action after it may take a chunk of the ring too.
        w.anchor_arrival(&id, middle(wide));
        assert_eq!(w.worker_took(), took + usize::from(worker), "the floor");
        go(&mut w, wide);
        w
    };
    assert_eq!(run(true).state_hash(), run(false).state_hash());
}

/// A stone struck at one end of a long floor opens its gate at the other as it comes into focus.
#[test]
fn a_gate_at_the_far_end_opens_as_it_comes_into_focus() {
    let all = chunks(2);
    let mut w = halls(2, all[0]);
    let (stone, gate) = (cell(all[0], 60, 3), cell(all[2], 60, 3));
    let [stone_t, gate_t] = ["seal_stone", "seal_gate"].map(|t| w.content.terrain_id(t));
    let id = w.state.current_level.clone();
    let (stone_t, gate_t) = (stone_t.expect("a stone"), gate_t.expect("a gate"));
    go(&mut w, all[1]);
    w.set_terrain_on(&id, [(stone, stone_t), (gate, gate_t)]);
    let mark = || "hand".to_owned();
    let level = w.state.current_mut();
    let seal = SealStone {
        mark: mark(),
        struck: false,
    };
    level
        .record_at_mut(stone)
        .seals_mut()
        .stones
        .insert(stone, seal);
    let seal = SealGate {
        mark: mark(),
        inner: Dir::E,
    };
    level
        .record_at_mut(gate)
        .seals_mut()
        .gates
        .insert(gate, seal);
    go(&mut w, all[0]);
    stand_at(&mut w, stone.step(Dir::W));
    run(&mut w, "move:E");
    let is =
        |w: &World, id| w.state.current().terrain.get(gate).copied() == w.content.terrain_id(id);
    assert!(is(&w, "seal_gate"), "out of focus, as it was");
    go(&mut w, all[1]);
    assert!(is(&w, "seal_gate_open"));
}
