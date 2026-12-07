//! Level outlines (#3237; docs/design/generator-recipes.md §3): the shape a caves floor grows
//! inside, drawn once per floor from its own stream by the weights of [`Outline`]. Outside it is
//! plain rock. The shape is a mask on the [`super::Canvas`] that `Canvas::is_inner` also asks, in
//! the floor's box less its one-cell edge, integer only:
//!
//! - `box`: every inner cell, today's floor exactly (no mask);
//! - `round`: the ellipse that fills the box, `dx²·ry² + dy²·rx² ≤ rx²·ry²`, measured from the
//!   middle in half cells so an even side is exact;
//! - `ring`: the round less the ellipse round the same middle whose half-axes are `hole` percent
//!   of its own.

use crate::content::Outline;
use crate::geom::Pos;
use crate::grid::Grid;
use crate::rng::Rng;

/// The shape a floor grows inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Box,
    Round,
    Ring,
}

/// The shape of level `id`'s floor, drawn from its own stream `outline/<level id>`: the same on
/// every attempt, and no draw of the attempts' map streams moved.
pub(crate) fn draw(outline: &Outline, seed: u64, id: &str) -> Shape {
    let weights = [
        (Shape::Box, outline.boxed),
        (Shape::Round, outline.round),
        (Shape::Ring, outline.ring),
    ];
    let mut rng = Rng::stream(seed, &format!("outline/{id}"));
    // The loader refuses weights summing to nothing (`Outline::check`).
    rng.weighted(&weights, |(_, w)| *w)
        .map_or(Shape::Box, |(s, _)| *s)
}

/// The cells of a `w`×`h` floor inside `shape` (a ring's core `hole` percent of it); `None` for
/// `box`, whose every inner cell is inside.
pub(crate) fn mask(shape: Shape, hole: i32, (w, h): (i32, i32)) -> Option<Grid<bool>> {
    if shape == Shape::Box {
        return None;
    }
    // In half cells: the inner cells run 1 to w − 2, so the middle is at w − 1 and the
    // half-axes are w − 2 and h − 2.
    let (rx, ry) = (i128::from(w - 2), i128::from(h - 2));
    let core = match shape {
        Shape::Ring => i128::from(hole),
        _ => 0,
    };
    let mut cells = Grid::new(w, h, false);
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let dx = i128::from(2 * x - (w - 1));
            let dy = i128::from(2 * y - (h - 1));
            let round = dx * dx * ry * ry + dy * dy * rx * rx <= rx * rx * ry * ry;
            // The core's half-axes are rx·hole/100 and ry·hole/100: scaled by 100 throughout.
            let (cx, cy) = (rx * core, ry * core);
            let in_core = core > 0
                && (100 * dx) * (100 * dx) * cy * cy + (100 * dy) * (100 * dy) * cx * cx
                    <= cx * cx * cy * cy;
            cells.set(Pos::new(x, y), round && !in_core);
        }
    }
    Some(cells)
}
