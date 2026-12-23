//! The rock under the map (`docs/design/continuous-world.md` §10.1, §10.3, §10.7), on the
//! Ascmearc's levels below its surface: what digs into it, what does not, what is in it, and the
//! places that lie in it.

use super::surface::world_level;
use crate::action::Breach;
use crate::chunk::{CHUNK, Chunk};
use crate::content::{Mined, SURFACE, StairsDir, Turn};
use crate::geom::{Dir, Pos};
use crate::mapgen::{Lay, plan::Plan};
use crate::test_support::walk::{cell, go, go_and_settle, middle};
use crate::test_support::{
    CONTENT, all_of, gives, put_in, quiet, run, stand_at, times_said, trained,
};
use crate::time::Duration;
use crate::world::World;
use crate::world::turn::record::Residency;

/// The square of Grundlēas's entrance, and the one west of it.
const CLOSED: Chunk = Chunk::new(52, 52);
const BESIDE: Chunk = Chunk::new(51, 52);
/// The square of Fyrdelf's hidden entrance.
const FYRDELF: Chunk = Chunk::new(97, 21);

/// A run of the Ascmearc at depth `z`, in the middle of chunk `c`, its focus made.
fn under(c: Chunk, z: i32) -> World {
    let w = World::new(CONTENT.clone(), "ascmearc", Some(1)).expect("a run");
    let level = world_level(&CONTENT, ("ascmearc", z, w.state.time)).expect("a world");
    let mut w = put_in(w, level, middle(c));
    go(&mut w, c);
    w
}

fn id_at(w: &World, p: Pos) -> &str {
    let t = w.state.current().terrain.get(p).expect("loaded");
    &w.content.terrain(*t).id
}

/// Opens the rock at `p` and stands the player there.
fn open(w: &mut World, p: Pos) {
    let wall = w.content.terrain_id("wall").expect("wall");
    w.set_terrain(p, wall);
    w.break_wall(p, Breach::Dug, &mut Vec::new());
    stand_at(w, p);
}

/// The player trained in Mining, a pick-axe ready.
fn miner(w: &mut World) {
    trained(w, "mining", Some(1));
    let pick = gives(w, "pick_axe", 1);
    let letter = char::from(b'a' + u8::try_from(pick).expect("a letter"));
    run(w, &format!("equip:tool:{letter}"));
}

#[test]
fn nothing_breaks_the_rock_under_grundleas() {
    let mut w = under(BESIDE, 4);
    let face = cell(CLOSED, 0, 60);
    let at = face.step(Dir::W);
    open(&mut w, at);
    assert!(!w.state.current().breaks_at(&w.content, face), "no pick");
    let broken = w.blast(at, 3, u16::MAX, &mut Vec::new());
    assert!(broken.iter().all(|&p| Chunk::of(p) == BESIDE), "{broken:?}");
    // Nor did the rock opened beside it bare a face that breaks.
    let closed = w.content.terrain_id("adamant");
    let cells = w.state.current().terrain.chunk(CLOSED).expect("made");
    assert!(cells.iter().all(|&t| Some(t) == closed));
}

/// A miner digs east out of one rock chunk into the next, no wall at the line between them.
#[test]
fn a_tunnel_goes_on_from_one_rock_chunk_into_the_next() {
    let from = Chunk::new(50, 52);
    let mut w = under(from, 4);
    open(&mut w, cell(from, CHUNK - 2, 60));
    miner(&mut w);
    for _ in 0..3 {
        run(&mut w, "dig:E move:E");
    }
    assert_eq!(w.player_pos(), cell(BESIDE, 1, 60));
    assert_eq!(w.state.here().id.as_str(), "rock");
}

/// The rock under a square holds what its square's danger allows, and gives it to a miner.
#[test]
fn deep_rock_is_mined_at_the_danger_of_the_square_above() {
    let rules = CONTENT.mining();
    let lay = Lay::of_run(&CONTENT, "ascmearc", 1).expect("a lay");
    let mut veined = None;
    for x in 0..60 {
        let c = Chunk::new(x, 40);
        let square = crate::content::local_area_id(Pos::new(c.x, c.y));
        let table = rules.vein_table(CONTENT.floor_danger(&square, 1), None);
        let ores: Vec<_> = table.iter().map(|&(i, _)| rules.finds[i].what).collect();
        let id = CONTENT.world_square("ascmearc", (c, 4)).expect("rock");
        let made = lay.terrain(&CONTENT, ("ascmearc", 1), &id).expect("made");
        for (p, &t) in made.template().terrain.iter() {
            if let Some(metal) = rules.vein_of(t) {
                assert!(ores.contains(&Mined::Ore(metal)), "{metal:?} in {c:?}");
                veined = Some((c, p, t));
            }
        }
    }
    let (c, p, vein) = veined.expect("a vein in sixty chunks");
    let mut w = under(c, 4);
    let at = cell(c, p.x, p.y);
    assert_eq!(w.state.current().terrain.get(at), Some(&vein));
    open(&mut w, at.step(Dir::W));
    miner(&mut w);
    run(&mut w, "dig:E");
    assert_eq!(w.state.current().objects_at(at).len(), 1, "its ore");
}

/// Each depth a long stair passes keeps its cell as masonry nothing breaks: Ūtgang's three.
#[test]
fn a_long_stair_passes_the_rock_in_a_shaft() {
    let plan = Plan::of_run(&CONTENT, "ascmearc", 1).expect("a plan");
    let long: Vec<_> = (plan.stairs.iter()).filter(|s| s.z.1 - s.z.0 > 2).collect();
    assert_eq!(long.len(), 3);
    for stair in long {
        let mut w = under(Chunk::of(stair.cell), stair.z.0 + 2);
        assert_eq!(id_at(&w, stair.cell), "stairwell");
        open(&mut w, stair.cell.step(Dir::W));
        w.blast(w.player_pos(), 2, u16::MAX, &mut Vec::new());
        assert_eq!(id_at(&w, stair.cell), "stairwell");
    }
}

/// Rock and a floor in it are stored and come back, dug as they were, the same with a worker,
/// without one, and from a save.
#[test]
fn what_is_left_and_come_back_to_is_as_it_was() {
    for (c, z) in [(Chunk::new(50, 40), 4), (FYRDELF, 2)] {
        let round = |worker: bool| {
            let mut w = under(c, z);
            if !worker {
                w.drop_worker();
                w.drop_chunk_cache();
            }
            let dug = cell(c, 3, 3);
            open(&mut w, dug);
            let made = w.state.current().terrain.chunk(c).expect("made").to_vec();
            go_and_settle(&mut w, Chunk::new(c.x + 5, c.y));
            assert_eq!(w.state.current().residency(c), Residency::Stored);
            let saved = crate::save::encode(&w);
            let mut w = crate::save::decode(&saved, w.content.clone()).expect("loads");
            go_and_settle(&mut w, c);
            assert_eq!(id_at(&w, dug), "rubble");
            assert_eq!(w.state.current().terrain.chunk(c), Some(&made[..]));
            w
        };
        assert_eq!(round(true).state_hash(), round(false).state_hash());
    }
}

/// A miner tunnels out of the rock into a hidden dungeon's floor: they have come there, once, and
/// it is on their map. The edge of the floor's own map breaks like any wall.
#[test]
fn digging_into_a_floor_is_arriving_there() {
    let mut w = under(Chunk::new(FYRDELF.x - 1, FYRDELF.y), 2);
    let floor = w.content.world_of("ascmearc").expect("a world");
    let edge = floor.place("fyrdelf:1").expect("placed").cells;
    let edge = Pos::new(edge.x, edge.y + edge.h / 2);
    let line = Pos::new(FYRDELF.origin().x, edge.y);
    open(&mut w, line.step(Dir::W));
    miner(&mut w);
    let marked = |w: &World| {
        let known = w.state.revealed.contains("fyrdelf");
        (known, times_said(w, "You mark Fyrdelf on your map."))
    };
    assert_eq!(marked(&w), (false, 0));
    run(&mut w, "dig:E move:E");
    assert_eq!(w.player_pos(), line);
    assert_eq!(w.state.here().id.as_str(), "fyrdelf:1");
    assert!(w.state.quests.been_to(&w.content, "fyrdelf:1"));
    assert_eq!(marked(&w), (true, 1));
    run(&mut w, "move:W move:E");
    assert_eq!(marked(&w), (true, 1), "said once");
    open(&mut w, edge.step(Dir::W));
    run(&mut w, "dig:E move:E");
    assert_eq!(w.player_pos(), edge);
}

/// On the land above Lytelscræf, its depths in the run, nothing hostile about; its square.
fn above_the_cave() -> (World, Chunk) {
    let def = CONTENT.dungeon("lytelscraef").expect("the cave");
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let mut w = quiet("ascmearc");
    for d in 1..=def.depth {
        let z = world.place(&def.level_id(d)).expect("placed").z;
        let level = world_level(&CONTENT, ("ascmearc", z, w.state.time));
        w.state.insert_level(level.expect("a level"));
    }
    assert!(w.make_surface());
    let c = world.place(&def.level_id(1)).expect("placed").chunk();
    w.travel(SURFACE, Some(middle(c))).expect("on the land");
    (w, c)
}

/// The player takes the stairs of square `c` that go `dir`, and comes out on the same cell.
fn take(w: &mut World, c: Chunk, dir: StairsDir) {
    let stairs = &w.state.current().chunks[&c].stairs;
    let at = stairs.iter().find(|s| s.dir == dir).expect("stairs").pos;
    stand_at(w, at);
    let way = match dir {
        StairsDir::Down => "descend",
        StairsDir::Up => "ascend",
    };
    run(w, way);
    assert_eq!(w.player_pos(), at, "{}", w.state.here().id);
}

/// The way down Lytelscræf and back: every stair is taken on one cell, from the land above the cave
/// to its bottom and out again.
#[test]
fn a_walk_down_a_dungeon_and_back_keeps_its_place_at_each_stair() {
    let def = CONTENT.dungeon("lytelscraef").expect("the cave");
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let z = |d| world.place(&def.level_id(d)).expect("placed").z;
    let (mut w, c) = above_the_cave();
    for d in 1..=def.depth {
        take(&mut w, c, StairsDir::Down);
        assert_eq!(w.state.here().id.as_str(), def.level_id(d));
        assert_eq!(w.state.current_level, format!("world:{}", z(d)));
    }
    for d in (1..def.depth).rev() {
        take(&mut w, c, StairsDir::Up);
        assert_eq!(w.state.here().id.as_str(), def.level_id(d));
    }
    take(&mut w, c, StairsDir::Up);
    assert_eq!(w.state.current_level, SURFACE);
    let saved = crate::save::encode(&w);
    let loaded = crate::save::decode(&saved, w.content.clone()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// Come to under the ground, a floor's way out leads right above, onto land nothing has made yet.
#[test]
fn climbing_out_comes_out_right_above_on_land_never_seen() {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let first = world.place("lytelscraef:1").expect("placed");
    let c = first.chunk();
    let mut w = under(c, first.z);
    let land = w.state.levels.get(SURFACE);
    assert!(land.is_none_or(|l| !l.chunks.contains_key(&c)), "made");
    let stairs = &w.state.current().chunks[&c].stairs;
    let out = stairs.iter().find(|s| s.dir == StairsDir::Up);
    let out = out.expect("a way out").pos;
    stand_at(&mut w, out);
    run(&mut w, "ascend");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.player_pos(), out);
}

/// The dead lie in the graves of a crypt that is turned to fit its chunk.
#[test]
fn a_turned_crypts_graves_turn_with_it() {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let mut graves = 0;
    for level in CONTENT.levels() {
        let place = (world.place(&level.id)).filter(|p| p.turn != Turn::NONE);
        let Some((place, burial)) = place.zip(level.burial.as_ref()) else {
            continue;
        };
        let w = under(place.chunk(), place.z);
        let made = w.state.current();
        assert_eq!(w.state.here().id.as_str(), level.id);
        for &p in burial.epitaphs.keys() {
            let at = place.cell(p);
            assert_eq!(made.terrain.get(at), level.terrain.get(p), "{}", level.id);
            assert!(made.graves.contains_key(&at), "{} at {p}", level.id);
            graves += 1;
        }
    }
    assert!(graves > 0);
}

/// The Follower comes after the player from the land to a dungeon's floors in the world, down their
/// stairs and up them.
#[test]
fn the_follower_takes_the_stairs_between_the_depths_of_the_world() {
    let (mut w, c) = above_the_cave();
    let follower = w.content.creature_id("follower").expect("a type");
    w.sets_out(follower, Duration::minutes(1));
    for dir in [StairsDir::Down, StairsDir::Down, StairsDir::Up] {
        take(&mut w, c, dir);
        assert!(all_of(&w, "follower").is_empty(), "left behind");
        let arrived = w.player_pos();
        for _ in 0..200 {
            if w.state.away.is_empty() {
                break;
            }
            run(&mut w, "wait");
        }
        let came = all_of(&w, "follower");
        let f = &w.state.actors[came.first().expect("it came")];
        assert!(f.pos.chebyshev(arrived) <= 2, "{:?} by {arrived:?}", f.pos);
        assert_eq!(f.level, w.state.current_level.as_str());
    }
}
