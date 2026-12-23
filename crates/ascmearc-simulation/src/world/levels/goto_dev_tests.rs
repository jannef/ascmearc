//! The dev `goto:X,Y` (`goto_dev.rs`): the player put on a cell of their level at once, and its
//! refusals.

use crate::geom::Pos;
use crate::test_support::{last, run, world};
use crate::world::World;

/// The first free floor cell of the player's level (in row order) at least four cells from the
/// player: somewhere a step would not reach.
fn far_free_cell(w: &World) -> Pos {
    let (s, c) = (w.state(), w.content());
    let level = s.current();
    let me = s.player().pos;
    (0..level.height())
        .flat_map(|y| (0..level.width()).map(move |x| Pos::new(x, y)))
        .find(|&p| {
            p.chebyshev(me) >= 4
                && level.is_walkable(c, p)
                && !s.actors.on_level(&s.current_level).any(|a| a.pos == p)
        })
        .expect("a free cell")
}

#[test]
fn goto_puts_the_player_on_the_cell() {
    let mut w = world("showcase");
    let to = far_free_cell(&w);
    run(&mut w, &format!("goto:{},{}", to.x, to.y));
    assert_eq!(w.player_pos(), to, "{}", last(&w));
}

#[test]
fn goto_takes_no_time() {
    let mut w = world("showcase");
    let (to, time) = (far_free_cell(&w), w.state().time);
    let outcome = run(&mut w, &format!("goto:{},{}", to.x, to.y));
    assert!(!outcome[0].took_turn);
    assert_eq!(w.state().time, time);
}

#[test]
fn the_player_sees_from_the_cell_gone_to() {
    let mut w = world("showcase");
    let to = far_free_cell(&w);
    run(&mut w, &format!("goto:{},{}", to.x, to.y));
    assert_eq!(w.perception().viewer(), to);
}

#[test]
fn goto_refuses_a_cell_off_the_level() {
    let mut w = world("showcase");
    let (me, width) = (w.player_pos(), w.state().current().width());
    run(&mut w, &format!("goto:{width},0"));
    assert_eq!(w.player_pos(), me);
    assert!(last(&w).contains("(dev)"), "{}", last(&w));
}

#[test]
fn goto_refuses_a_wall() {
    let mut w = world("showcase");
    let me = w.player_pos();
    // The hub's corner is wall.
    assert!(!(w.state().current()).is_walkable(w.content(), Pos::new(0, 0)));
    run(&mut w, "goto:0,0");
    assert_eq!(w.player_pos(), me);
    assert!(last(&w).contains("(dev)"), "{}", last(&w));
}

#[test]
fn goto_refuses_a_cell_someone_stands_on() {
    let mut w = world("arena");
    let to = far_free_cell(&w);
    run(&mut w, &format!("summon:kobold@{},{}", to.x, to.y));
    let me = w.player_pos();
    run(&mut w, &format!("goto:{},{}", to.x, to.y));
    assert_eq!(w.player_pos(), me);
    assert!(last(&w).contains("(dev)"), "{}", last(&w));
}
