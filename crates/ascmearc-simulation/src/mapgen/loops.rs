//! Loops that cut a detour, found by the floor generators' own rule (`ascmearc_floors::loops`). What
//! an opening is (a door, a bored squeeze) is the kind's choice. The pass draws nothing of its own:
//! the kind's `cut` may draw from the floor's map stream, in the order the loops open.

use super::Canvas;
use crate::geom::Pos;
use ascmearc_floors::loops::{Loops, Opening, best};

/// Opens up to `p.most` loops on the floor walked from `from` (the `<`), each where `fits` allows
/// it, by `cut`; the openings in the order made.
pub(super) fn open(
    canvas: &mut Canvas,
    from: Pos,
    p: &Loops,
    fits: impl Fn(&Canvas, &Opening) -> bool,
    mut cut: impl FnMut(&mut Canvas, &Opening),
) -> Vec<Opening> {
    let mut opened: Vec<Opening> = Vec::new();
    for _ in 0..p.most {
        let ground = (
            |q| canvas.is_passable(q),
            |q| canvas.is_walkable(q),
            |q| solid(canvas, q),
        );
        let size = (canvas.width(), canvas.height());
        let fits = |o: &Opening| fits(canvas, o);
        let Some(best) = best(size, from, (p, opened.last()), ground, fits) else {
            break;
        };
        cut(canvas, &best);
        opened.push(best);
    }
    opened
}

/// Rock a loop may open: inside the map's rim, not stamped, on no special room.
fn solid(canvas: &Canvas, q: Pos) -> bool {
    canvas.is_inner(q)
        && canvas.is_rock(q)
        && !canvas.is_stamped(q)
        && !canvas.rooms.iter().any(|r| r.contains(q))
}

#[cfg(test)]
#[path = "loops_tests.rs"]
pub(super) mod tests;
