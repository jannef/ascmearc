//! Hidden caves in play (`mapgen/hidden_cave.rs`, #2688): on a generated floor, searching beside
//! the breach finds the hollow wall, and a pick-axe opens it into the cave.

use crate::geom::Dir;
use crate::test_support::run;
use crate::world::*;

/// The first floor (by seed) of the hidden caves' fixture with a hidden cave, the player alone on
/// it, put beside the cave's breach: the world, the breach, and the way from the player to it.
fn at_the_breach() -> (World, Pos, Dir) {
    let content = std::sync::Arc::new(crate::mapgen::hidden_cave_fixture(100, 0));
    let cave = |w: &World| {
        (w.state.current().rooms().iter())
            .find(|r| content.room_effect(r.effect).cave.is_some())
            .cloned()
    };
    let mut w = (0..16)
        .map(|seed| World::new(content.clone(), "test_hollow", Some(seed)).expect("world"))
        .find(|w| cave(w).is_some())
        .expect("a floor with a hidden cave");
    let room = cave(&w).expect("a cave");
    let breach = room.breach.expect("a breach");
    let (dir, mouth) = ([Dir::N, Dir::E, Dir::S, Dir::W].iter())
        .map(|d| (*d, breach.step(d.opposite())))
        .find(|(_, r)| !room.contains(*r) && w.state.current().is_walkable(&content, *r))
        .expect("the reached side");
    // Nothing gets in the way of the test.
    let player = w.player_id();
    w.state.actors.retain(|id, _| *id == player);
    w.player_mut().pos = mouth;
    (w, breach, dir)
}

/// [`at_the_breach`], searching one turn under a run seed rigged so that it finds the breach.
fn found() -> (World, Pos, Dir) {
    let (mut w, breach, dir) = at_the_breach();
    crate::test_support::rig_trial(
        &mut w,
        |w| drop(run(w, "search:1")),
        |w, ()| w.state.current().hollows.contains(&breach),
    );
    run(&mut w, "search:1");
    (w, breach, dir)
}

/// [`found`], the breach dug through with a pick-axe.
fn dug() -> (World, Pos, Dir) {
    let content = crate::test_support::builtin();
    let (mut w, breach, dir) = found();
    w.learn_mining();
    let pick = w.content().object_id("pick_axe").expect("a pick-axe");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(pick, 1), &content);
    let item = me.inventory.len() - 1;
    run(&mut w, &format!("equip:tool:{item} dig:{dir:?}"));
    (w, breach, dir)
}

#[test]
fn searching_beside_the_breach_may_find_the_hollow_wall() {
    let (w, breach, _) = found();
    assert!(w.state.current().hollows.contains(&breach));
}

#[test]
fn the_hollow_wall_found_is_seen_as_hollow() {
    let (w, breach, _) = found();
    assert!(w.perception().hollow(breach));
}

#[test]
fn a_pick_axe_digs_through_the_breach() {
    let (w, breach, _) = dug();
    assert!(w.state.current().is_walkable(w.content(), breach));
}

#[test]
fn a_breach_dug_through_is_no_breach() {
    let (w, breach, _) = dug();
    assert!(!w.state.current().breach_at(w.content(), breach));
}

#[test]
fn through_the_breach_dug_the_player_enters_the_cave() {
    let (mut w, breach, dir) = dug();
    run(&mut w, &format!("move:{dir:?} move:{dir:?}"));
    let level = w.state.current();
    assert!(
        level
            .rooms()
            .iter()
            .any(|r| r.breach == Some(breach) && r.entered)
    );
}

#[test]
fn a_floor_with_a_hidden_cave_tells_of_it_on_arrival() {
    let (w, _, _) = at_the_breach();
    let effects = w.content().room_effects();
    let cave = effects.get(effects.id("hidden_cave").expect("the hidden cave"));
    let line = cave.arrive.as_deref().expect("its arrival line");
    assert!(crate::test_support::said_text(&w, line));
}
