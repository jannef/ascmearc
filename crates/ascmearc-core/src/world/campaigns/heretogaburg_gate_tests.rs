//! Heretogaburg's gate floor has two `<` (#2815): the way out, back onto the Ascmearc, and the
//! way on, up to the second floor. Stepping onto each says where it leads, and running to the
//! stairs up makes for the way on.

use crate::content::StairsDir;
use crate::test_support::{alone, builtin, last, run as act};
use crate::world::*;

/// Heretogaburg on the Ascmearc's overworld.
const CASTLE: Pos = Pos::new(113, 56);

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

/// A run on Heretogaburg's gate floor, entered from the Ascmearc, with the level-up its danger
/// brings taken; the way out and the way on.
fn gate() -> (World, Pos, Pos) {
    let mut w = World::new(builtin(), "ascmearc", None).expect("a run of the Ascmearc");
    put_player(&mut w, CASTLE);
    act(&mut w, "descend levelup:auto");
    assert_eq!(w.perception().level_id(), "heretogaburg:1");
    let up = |to: &str| {
        (w.state.current().record.stairs.iter())
            .find(|s| s.dir == StairsDir::Up && s.to.as_deref() == Some(to))
            .map(|s| s.pos)
    };
    let out = up("ascmearc").expect("the way out");
    let on = up("heretogaburg:2").expect("the way on");
    (w, out, on)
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
    put_player(w, beside.1);
    act(w, &format!("move:{}", beside.0.opposite()));
    assert_eq!(w.player_pos(), at);
}

#[test]
fn the_way_out_and_the_way_on_say_where_they_lead() {
    let (mut w, out, on) = gate();
    step_onto(&mut w, out);
    let said_out = last(&w);
    assert_eq!(said_out, "There is a way out here, to the Ascmearc.");
    step_onto(&mut w, on);
    let said_on = last(&w);
    assert_eq!(
        said_on,
        "There is a staircase up here, leading to Heretogaburg 2."
    );
}

#[test]
fn running_to_the_stairs_up_makes_for_the_way_on() {
    let (mut w, out, on) = gate();
    // The whole floor known, both ways up in it, no one on it and no door locked; the player at
    // the gate, on the way out.
    alone(&mut w);
    let level = w.state.current_mut();
    // Nor does anyone come to it during the run.
    level.record.spawner = None;
    level.locks.clear();
    for y in 0..level.terrain.height() {
        for x in 0..level.terrain.width() {
            let p = Pos::new(x, y);
            let t = level.terrain[p];
            level.terrain.remember(p, t);
        }
    }
    put_player(&mut w, out);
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

/// A tower's last floor's `<` climbs on to its hand-made top, a level of no branch: the way on,
/// not a way out (#2815's review).
#[test]
fn a_towers_stair_to_its_top_is_not_a_way_out() {
    let mut w = World::new(builtin(), "ascmearc", None).expect("a run of the Ascmearc");
    act(&mut w, "travel:drytorr_tower:2 levelup:auto");
    let up = (w.state.current().record.stairs.iter())
        .find(|s| s.dir == StairsDir::Up)
        .map(|s| s.pos)
        .expect("the stair up to the top");
    step_onto(&mut w, up);
    assert_eq!(
        last(&w),
        "There is a staircase up here, leading to the Top of Drȳtorr."
    );
}
