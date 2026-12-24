//! The walk's surface for tests (`docs/design/continuous-world.md`): the `walk` dev scenario
//! settled, the player and its anchor taken to a square, and a square's cells.

use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::test_support::{run, stand_at, world};
use crate::world::World;

/// The cell of chunk `c`, `dx` and `dy` into it.
pub(crate) fn cell(c: Chunk, dx: i32, dy: i32) -> Pos {
    let o = c.origin();
    Pos::new(o.x + dx, o.y + dy)
}

/// The middle of chunk `c`.
pub(crate) fn middle(c: Chunk) -> Pos {
    cell(c, CHUNK / 2, CHUNK / 2)
}

/// Where the way in of hidden location `id`, not yet revealed, lies on the player's level.
pub(crate) fn hidden_at(w: &World, id: &str) -> Pos {
    let hidden = &w.state().current().hidden;
    *(hidden.iter().find(|(_, h)| h.id == id))
        .expect("hidden here")
        .0
}

/// The anchor of the player's level.
pub(crate) fn anchor(w: &World) -> Chunk {
    w.state().current().anchor.expect("an anchor")
}

/// The anchor's rule applied until its ring is loaded, no time passing.
pub(crate) fn settle(w: &mut World) {
    for _ in 0..100 {
        let count = |w: &World| w.state().current().terrain.loaded().count();
        let before = count(w);
        w.refocus();
        if count(w) == before {
            return;
        }
    }
    panic!("the ring never settles");
}

/// The walk settled around its start.
pub(crate) fn walk() -> World {
    let mut w = world("walk");
    settle(&mut w);
    w
}

/// The player stood in the middle of chunk `c` and the anchor's rule applied once: the anchor
/// moves there and its focus is made; its ring is not. No time passes.
pub(crate) fn go(w: &mut World, c: Chunk) {
    stand_at(w, middle(c));
    w.refocus();
    assert_eq!(anchor(w), c);
}

/// [`go`], and the ring made ([`settle`]).
pub(crate) fn go_and_settle(w: &mut World, c: Chunk) {
    go(w, c);
    settle(w);
}

/// Applies `actions`, each whether it took a turn.
pub(crate) fn turns(w: &mut World, actions: &str) -> Vec<bool> {
    (run(w, actions).iter()).map(|o| o.took_turn).collect()
}
