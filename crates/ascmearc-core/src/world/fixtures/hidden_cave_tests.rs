//! Hidden caves in play (`mapgen/hidden_cave.rs`, #2688): on a generated floor, searching beside
//! the breach finds the hollow wall, and a pick-axe opens it into the cave.

use crate::geom::Dir;
use crate::test_support::run;
use crate::world::*;

/// In play, on a generated floor: searching beside the breach finds the hollow wall, and a
/// pick-axe opens it into the cave.
#[test]
fn searching_finds_the_hollow_wall_and_digging_opens_it() {
    let content = std::sync::Arc::new(crate::mapgen::hidden_cave_fixture(100, 0));
    let mut w = (0..16)
        .map(|seed| World::new(content.clone(), "test_hollow", Some(seed)).expect("world"))
        .find(|w| {
            (w.state.current().rooms.iter()).any(|r| content.room_effect(r.effect).cave.is_some())
        })
        .expect("a floor with a hidden cave");
    let room = (w.state.current().rooms.iter())
        .find(|r| content.room_effect(r.effect).cave.is_some())
        .expect("a cave")
        .clone();
    let breach = room.breach.expect("a breach");
    let (dir, mouth) = ([Dir::N, Dir::E, Dir::S, Dir::W].iter())
        .map(|d| (*d, breach.step(d.opposite())))
        .find(|(_, r)| !room.contains(*r) && w.state.current().is_walkable(&content, *r))
        .expect("the reached side");
    // Nothing gets in the way of the test.
    let player = w.player_id();
    w.state.actors.retain(|id, _| *id == player);
    w.player_mut().pos = mouth;
    for _ in 0..20 {
        if w.state.current().hollows.contains(&breach) {
            break;
        }
        run(&mut w, "search:100");
    }
    assert!(w.state.current().hollows.contains(&breach), "never found");
    assert!(w.perception().hollow(breach));
    w.learn_mining();
    let pick = content.object_id("pick_axe").expect("a pick-axe");
    let me = w.player_mut();
    me.inventory.push(crate::object::Stack::new(pick, 1));
    let item = me.inventory.len() - 1;
    run(&mut w, &format!("equip:tool:{item} dig:{dir:?}"));
    assert!(
        w.state.current().is_walkable(&content, breach),
        "the wall gave way"
    );
    assert!(!w.state.current().breach_at(&content, breach));
    run(&mut w, &format!("move:{dir:?} move:{dir:?}"));
    let level = w.state.current();
    assert!(
        level
            .rooms
            .iter()
            .any(|r| r.breach == Some(breach) && r.entered)
    );
}
