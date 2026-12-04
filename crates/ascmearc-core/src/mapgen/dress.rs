//! A special room's dressing (`docs/dev/special-rooms.md`): an
//! armoury's weapon racks, a workshop's benches. Pieces of a terrain that is seen through but
//! not walked, stood along the room's walls when the room is made, from the level's map stream
//! (only for an effect with `dressing`, so other levels draw as before). A castle room's
//! furniture (`castle/roles.rs`) is stood the same way.
//!
//! A piece stands on plain floor nothing else holds (no stamp, light, creature or patrol, trap,
//! or object) with a wall (any cell that is not walkable) beside it, never beside a door or a
//! way out of the room (a cave chamber's floor running on), and never where it would cut the
//! room's walkable cells apart; the cells are drawn among those
//! left, one after another, until the room has its [`Dressing::pieces`] or none is left. Each
//! piece stands through the placement step (`place.rs`), which nudges one that would cut a way
//! to the nearest such cell that cuts none.

use super::Canvas;
use crate::content::Dressing;
use crate::geom::{Dir, Pos};
use crate::rng::Rng;
use std::collections::BTreeSet;

/// Stands `dressing` along the walls of the room of `cells` (a special room made already, or a
/// castle room).
pub(super) fn dress(canvas: &mut Canvas, rng: &mut Rng, cells: &[Pos], dressing: Dressing) {
    let mut walkable: Vec<Pos> = (cells.iter().copied())
        .filter(|&p| canvas.is_walkable(p))
        .collect();
    let mut free = spots(canvas, cells);
    let mut left = dressing.pieces(walkable.len());
    while left > 0 && !free.is_empty() {
        let at = free.swap_remove(rng.index(free.len()));
        if !super::special::joined(&walkable, at) {
            continue;
        }
        let fits = |q: Pos| free.contains(&q) && super::special::joined(&walkable, q);
        let Some(at) = super::place::blocking(&*canvas, at, fits) else {
            continue;
        };
        free.retain(|&q| q != at);
        canvas.set(at, dressing.terrain);
        walkable.retain(|&p| p != at);
        left -= 1;
    }
}

/// The cells of the room of `cells` a piece may stand on, before the joining check. None: the
/// room cannot be dressed (a cave chamber in the open, no wall beside any of its floor), and
/// `special::make` leaves such a room plain rather than make a bare armoury.
pub(super) fn spots(canvas: &Canvas, cells: &[Pos]) -> Vec<Pos> {
    let room: BTreeSet<Pos> = cells.iter().copied().collect();
    let content = canvas.content;
    let walked: Vec<Pos> = (canvas.creatures.iter())
        .flat_map(|c| {
            let mut p = c.pos;
            std::iter::once(p).chain(c.route.iter().map(move |d| {
                p = p.step(*d);
                p
            }))
        })
        .collect();
    let around = |p: Pos, dirs: &[Dir], what: &dyn Fn(Pos) -> bool| {
        (dirs.iter()).any(|&d| {
            let q = p.step(d);
            canvas.terrain.in_bounds(q) && what(q)
        })
    };
    let door = |q: Pos| content.terrain(canvas.get(q)).is_door();
    let wall = |q: Pos| !canvas.is_walkable(q);
    // A way out of the room (a cave chamber's floor runs on past its edge).
    let out = |q: Pos| canvas.is_walkable(q) && !room.contains(&q);
    (cells.iter().copied())
        .filter(|&p| canvas.is_free_floor(p) && !walked.contains(&p))
        .filter(|p| !canvas.traps.contains_key(p) && !canvas.objects.contains_key(p))
        .filter(|&p| around(p, &super::CARDINALS, &wall))
        .filter(|&p| !around(p, &Dir::ALL, &door) && !around(p, &Dir::ALL, &out))
        .collect()
}
