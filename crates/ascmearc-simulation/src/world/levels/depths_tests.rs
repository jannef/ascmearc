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
    CONTENT, all_of, gives, noticed, put_in, quiet, run, stairs_of, stand_at, times_said, trained,
};
use crate::time::Duration;
use crate::world::World;
use crate::world::turn::record::Residency;
use std::collections::BTreeSet;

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

/// Takes the stairs `dir` of the place the player is in, which come out on the cell they went by.
fn take(w: &mut World, dir: StairsDir) {
    let (level, here) = (w.state.current(), w.state.here());
    let at = (level.stairs())
        .find(|s| s.dir == dir && level.record_at(s.pos).id == here.id)
        .expect("stairs")
        .pos;
    stand_at(w, at);
    let (way, back) = match dir {
        StairsDir::Down => ("descend", StairsDir::Up),
        StairsDir::Up => ("ascend", StairsDir::Down),
    };
    // The levels an arrival's XP gave are taken first.
    run(w, &format!("levelup:auto {way}"));
    assert_eq!(w.player_pos(), at, "{}", w.state.here().id);
    let under = w.state.current().stairs_at(at).expect("the same stair");
    assert_eq!(under.dir, back);
}

/// On the land above Lytelscræf, nothing hostile about.
fn above_the_cave() -> World {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let cave = world.place("lytelscraef:1").expect("placed");
    let mut w = quiet("ascmearc");
    assert!(w.make_surface());
    w.travel(SURFACE, Some(middle(cave.chunk())))
        .expect("on the land");
    w
}

/// The way down Lytelscræf and back: every stair is taken on one cell, from the land above the
/// cave to its bottom and out again, saved and loaded at the bottom.
#[test]
fn a_walk_down_a_dungeon_and_back_keeps_its_place_at_each_stair() {
    let def = CONTENT.dungeon("lytelscraef").expect("the cave");
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let place = |d| *world.place(&def.level_id(d)).expect("placed");
    let mut w = above_the_cave();
    for d in 1..=def.depth {
        take(&mut w, StairsDir::Down);
        assert_eq!(w.state.here().id.as_str(), def.level_id(d));
        assert_eq!(w.state.current_level, format!("world:{}", place(d).z));
        assert!(
            !w.state.levels.contains_key(&def.level_id(d)),
            "no level of its own"
        );
    }
    let saved = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&saved, w.content.clone()).expect("loads");
    for w in [&mut w, &mut loaded] {
        for d in (1..def.depth).rev() {
            take(w, StairsDir::Up);
            assert_eq!(w.state.here().id.as_str(), def.level_id(d));
        }
        take(w, StairsDir::Up);
        assert_eq!(w.state.current_level, SURFACE);
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// While the player is on the land, the worker makes the first floor its stairs lead down to, and
/// no tower's storey, a level of its own.
#[test]
fn the_first_floor_is_made_ahead_from_the_land() {
    let mut w = above_the_cave();
    let asked = |w: &World, place: &str| w.worker_asked().iter().any(|key| key.2 == place);
    run(&mut w, "wait");
    assert!(asked(&w, "lytelscraef:1"));
    let c = (CONTENT.world_of("ascmearc")).and_then(|d| d.chunk_of("drytorr"));
    let at = middle(c.expect("the tower's clearing"));
    w.travel(SURFACE, Some(at)).expect("at the tower");
    run(&mut w, "wait");
    let up = stairs_of(&w, "drytorr").into_iter().find_map(|s| s.to);
    let up = up.expect("the tower's stairs");
    let world = CONTENT.world_of("ascmearc").expect("a world");
    assert!(world.place(&up).expect("placed").z < 0);
    assert!(!asked(&w, &up), "{up}");
}

/// From the drake's floor the tunnel leads into Ūtgang, which is marked as it is come to, and up
/// out of it: the way to the tunnel walked, its middle stepped over, each stair on one cell.
#[test]
fn the_tunnel_from_the_drakes_floor_leads_out_by_utgang() {
    let mut w = quiet("ascmearc");
    w.travel("fyrdelf:11", None).expect("the deep workings");
    take(&mut w, StairsDir::Down);
    assert_eq!(w.state.here().id, "fyrdelf:12");
    let lay = w.lay.clone().expect("the run's lay");
    let passage = (lay.plan.passages.iter()).find(|p| p.places.1 == "fyrdelf:12");
    let (into, from) = passage.expect("the tunnel").cells;
    let grid = &w.state.current().terrain;
    let open = |p: Pos| (grid.get(p)).is_some_and(|t| w.content.terrain(*t).is_way());
    let (mut seen, mut queue) = (BTreeSet::from([w.player_pos()]), vec![w.player_pos()]);
    while let Some(p) = queue.pop() {
        queue.extend(
            Dir::ALL
                .map(|d| p.step(d))
                .into_iter()
                .filter(|q| open(*q) && seen.insert(*q)),
        );
    }
    assert!(seen.contains(&from) && seen.contains(&into), "walked to");
    stand_at(&mut w, from);
    let over = Dir::ALL.into_iter().find(|d| from.step(*d) == into);
    run(
        &mut w,
        &format!("levelup:auto move:{}", over.expect("beside it")),
    );
    assert_eq!(w.player_pos(), into);
    assert_eq!(w.state.here().id, "utgang:3");
    assert_eq!(times_said(&w, "You mark Ūtgang on your map."), 1);
    for to in ["utgang:2", "utgang:1"] {
        take(&mut w, StairsDir::Up);
        assert_eq!(w.state.here().id, to);
    }
    take(&mut w, StairsDir::Up);
    assert_eq!(w.state.current_level, SURFACE);
}

/// What hunts the player comes down a stair of the world behind them, and stands beside them.
#[test]
fn a_foe_beside_the_stair_comes_down_it_too() {
    let mut w = quiet("lytelscraef");
    let stairs = stairs_of(&w, "lytelscraef:1");
    let down = stairs.iter().find(|s| s.dir == StairsDir::Down);
    stand_at(&mut w, down.expect("a way down").pos);
    let here = w.state.current_level.clone();
    let beside = w.free_cell_within(&here, w.player_pos(), 1, |_| true);
    let beside = beside.expect("room beside the player");
    run(&mut w, &format!("summon:kobold@{},{}", beside.x, beside.y));
    let foe = w.state.actor_at(&here, beside).expect("the kobold").id;
    noticed(&mut w);
    run(&mut w, "descend");
    let foe = &w.state.actors[&foe];
    assert_eq!(w.state.here().id, "lytelscraef:2");
    assert_eq!(foe.level, w.state.current_level);
    assert_eq!(foe.pos.chebyshev(w.player_pos()), 1);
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
    let mut w = above_the_cave();
    let follower = w.content.creature_id("follower").expect("a type");
    w.sets_out(follower, Duration::minutes(1));
    for dir in [StairsDir::Down, StairsDir::Down, StairsDir::Up] {
        take(&mut w, dir);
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
