//! Heretogaburg's gate floor stands on the island's square of the surface: the causeway's road
//! leads to its gate, a step through that is a step, and what hunts the player comes out after
//! them. The one stair says where it leads.

use crate::content::{SURFACE, StairsDir};
use crate::test_support::{
    CONTENT, alone, last, level_of, noticed, quiet, run as act, stand_and_look, world,
};
use crate::world::test_actors::creature_at;
use crate::world::*;

/// The causeway's last square before Heretogaburg on the Ascmearc's overworld.
const CAUSEWAY: Pos = Pos::new(112, 55);
const FLOOR: &str = "heretogaburg:1";

/// A run come from the causeway down onto the castle's square, with the level-up its danger brings
/// taken and nobody about; the gate's cell.
fn on_the_island() -> (World, Pos) {
    come_to(quiet("ascmearc"))
}

/// [`on_the_island`] in the run `w`.
fn come_to(mut w: World) -> (World, Pos) {
    stand_and_look(&mut w, CAUSEWAY);
    act(&mut w, "move:SE descend levelup:auto");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.state.here().id, FLOOR);
    alone(&mut w);
    let campaign = CONTENT.world_of("ascmearc").expect("a world");
    let lies = campaign.place(FLOOR).expect("placed").cells;
    let level = w.state.current();
    let gate = (lies.y..lies.y + lies.h)
        .map(|y| Pos::new(lies.x + 1, y))
        .find(|p| CONTENT.terrain(level.terrain[*p]).is_closed_door());
    (w, gate.expect("a gate in the west wall"))
}

fn roofed(w: &World) -> bool {
    w.state.current().roofed_at(&w.content, w.player_pos())
}

#[test]
fn a_step_through_the_gate_is_a_step() {
    let (mut w, gate) = on_the_island();
    let on = |w: &World| {
        CONTENT
            .terrain(w.state.current().terrain[w.player_pos()])
            .id
            .clone()
    };
    assert_eq!(on(&w), "dirt_road", "come by the road");
    assert!(!roofed(&w));
    stand_and_look(&mut w, gate.step(Dir::W));
    assert_eq!(on(&w), "dirt_road", "it ends at the gate");
    act(&mut w, "open:E move:E");
    assert_eq!(w.player_pos(), gate);
    let saved = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&saved, w.content.clone()).expect("loads");
    for w in [&mut w, &mut loaded] {
        act(w, "move:E");
        assert_eq!(w.player_pos(), gate.step(Dir::E));
        assert_eq!((w.state.current_level.as_str(), roofed(w)), (SURFACE, true));
        act(w, "move:W move:W");
        assert_eq!(w.player_pos(), gate.step(Dir::W));
        assert_eq!(
            (w.state.current_level.as_str(), roofed(w)),
            (SURFACE, false)
        );
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn what_hunts_the_player_follows_them_out_of_the_gate() {
    let (mut w, gate) = come_to(world("ascmearc"));
    w.set_terrain(gate, CONTENT.terrain_id("door_open").expect("a door"));
    stand_and_look(&mut w, gate);
    let within = Pos::new(gate.x + 3, gate.y);
    let hunter = creature_at(&mut w, "draugr", within, Vec::new());
    noticed(&mut w);
    act(&mut w, "move:W*6 wait*3");
    let hunter = &w.state.actors[&hunter];
    assert!(hunter.pos.x < gate.x, "still at {}", hunter.pos);
}

/// What comes to the castle comes under its roof, never to the land round it, and its cap is
/// counted by that.
#[test]
fn what_comes_to_the_castle_comes_under_its_roof() {
    let (mut w, _) = on_the_island();
    let level = w.state.current();
    let here = level.place_area(w.player_pos());
    let under = (here.cells())
        .filter(|p| level.roofed_at(&w.content, *p) && level.is_walkable(&w.content, *p))
        .count();
    let spawner = w.state.here().spawner.as_ref().expect("a danger");
    assert_eq!(usize::try_from(spawner.walkable), Ok(under));
    // Nor does open ground laid outside the walls count, as the lake's ice in winter.
    let level = w.state.current();
    let shut = |p: &Pos| !CONTENT.terrain(level.terrain[*p]).walkable;
    let outside = here.cells().find(shut).expect("a tree or water outside");
    w.set_terrain(outside, CONTENT.terrain_id("grass").expect("grass"));
    let spawner = w.state.here().spawner.as_ref().expect("a danger");
    assert_eq!(usize::try_from(spawner.walkable), Ok(under));
    let came: Vec<ActorId> = (0..20).filter_map(|_| w.attempt(true)).collect();
    assert!(came.len() > 10, "{}", came.len());
    for id in came {
        let at = w.state.actors[&id].pos;
        assert!(w.state.current().roofed_at(&w.content, at), "at {at}");
    }
}

/// From the second floor its `>` comes back onto the gate floor's `<`.
#[test]
fn the_stair_down_from_above_comes_out_in_the_gate_floor() {
    let (mut w, _) = on_the_island();
    let on = the_way_on(&w);
    step_onto(&mut w, on);
    let said = last(&w);
    let leads = "There is a staircase up here, leading to Heretogaburg 2.";
    assert_eq!(said, leads);
    act(&mut w, "ascend");
    assert_eq!(w.state.here().id, "heretogaburg:2");
    act(&mut w, "descend");
    assert_eq!(
        (w.state.current_level.as_str(), w.player_pos()),
        (SURFACE, on)
    );
}

fn the_way_on(w: &World) -> Pos {
    let up = |s: &&crate::content::StairsLink| s.to.as_deref() == Some("heretogaburg:2");
    let level = level_of(w, FLOOR);
    level.stairs().find(up).expect("the way on").pos
}

/// Steps off `at` onto a floor cell beside it and back.
fn step_onto(w: &mut World, at: Pos) {
    let level = w.state.current();
    let beside = (Dir::ALL.iter())
        .map(|&d| (d, at.step(d)))
        .find(|&(_, p)| {
            level.stairs_at(p).is_none() && w.content.terrain(level.terrain[p]).walkable
        })
        .expect("floor beside the stairs");
    stand_and_look(w, beside.1);
    act(w, &format!("move:{}", beside.0.opposite()));
    assert_eq!(w.player_pos(), at);
}

/// Where a floor has two ways up, a run to `<` makes for the one that leads on, not the way out.
#[test]
fn running_to_the_stairs_up_makes_for_the_way_on() {
    let (mut w, gate) = on_the_island();
    let on = the_way_on(&w);
    let out = Pos::new(gate.x + 2, gate.y);
    let level = w.state.current_mut();
    level
        .record_at_mut(gate)
        .stairs
        .push(crate::content::StairsLink {
            pos: out,
            dir: StairsDir::Up,
            to: Some("ascmearc".into()),
            name: None,
        });
    level.record_at_mut(gate).spawner = None;
    level.locks.clear();
    level.traps.clear();
    let up = CONTENT.terrain_id("stairs_up").expect("a stair");
    w.set_terrain(out, up);
    let level = w.state.current_mut();
    for p in level.place_area(gate).cells() {
        let t = level.terrain[p];
        level.terrain.remember(p, t);
    }
    stand_and_look(&mut w, gate);
    // A run stops for what it sees on the way; each one goes on toward the same stairs.
    for _ in 0..50 {
        let from = w.player_pos();
        act(&mut w, "run:<");
        if w.player_pos() == from {
            break;
        }
    }
    assert_eq!(w.player_pos(), on, "{}", last(&w));
}

/// A tower's last floor's `<` climbs on to its hand-made top, a level of no branch: the way on, not
/// a way out.
#[test]
fn a_towers_stair_to_its_top_is_not_a_way_out() {
    let mut w = quiet("ascmearc");
    act(&mut w, "travel:drytorr_tower:2 levelup:auto");
    let up = (w.state.current().stairs())
        .find(|s| s.dir == StairsDir::Up)
        .map(|s| s.pos)
        .expect("the stair up to the top");
    step_onto(&mut w, up);
    assert_eq!(
        last(&w),
        "There is a staircase up here, leading to the Top of Drȳtorr."
    );
}
