//! Chunks: the [`CHUNK`] × [`CHUNK`] squares a world-sized level is cut into
//! (`docs/design/continuous-world.md` §3.1–§3.3). A cell (X, Y) is in chunk (X div [`CHUNK`],
//! Y div [`CHUNK`]); a chunked [`crate::level_grid::LevelGrid`] keeps only
//! the chunks loaded, and a level keeps a [`crate::world::ChunkRecord`] per chunk.

use crate::geom::Pos;
use ascmearc_floors::Rect;
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// A chunk's side in cells: one square of the overworld map, and the widest level fits it.
pub const CHUNK: i32 = 120;

/// The cells in one chunk.
pub(crate) const CHUNK_CELLS: usize = (CHUNK * CHUNK) as usize;

/// A chunk's place, in chunks. Ordered by row, then column (`y` is declared first): the
/// world-coordinate order every iteration across chunks follows (§6.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Chunk {
    pub y: i32,
    pub x: i32,
}

impl Chunk {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { y, x }
    }

    /// The chunk that holds cell `p`.
    pub const fn of(p: Pos) -> Self {
        Self::new(p.x.div_euclid(CHUNK), p.y.div_euclid(CHUNK))
    }

    /// Its top-left cell.
    pub const fn origin(self) -> Pos {
        Pos::new(self.x * CHUNK, self.y * CHUNK)
    }

    /// The cells it covers.
    pub(crate) fn cells(self) -> Rect {
        let o = self.origin();
        Rect::new(o.x, o.y, CHUNK, CHUNK)
    }

    /// The chunk that holds `p`, and `p`'s index in that chunk's row-major cells.
    pub(crate) const fn split(p: Pos) -> (Self, usize) {
        let i = p.y.rem_euclid(CHUNK) * CHUNK + p.x.rem_euclid(CHUNK);
        (Self::of(p), i as usize)
    }

    /// The cell at index `i` of its row-major cells: [`Chunk::split`] undone.
    pub(crate) const fn cell(self, i: usize) -> Pos {
        let (o, i) = (self.origin(), i as i32);
        Pos::new(o.x + i % CHUNK, o.y + i / CHUNK)
    }

    /// The range of a map by cell that holds its cells, and others of its columns (cells are
    /// ordered by x, then y).
    pub(crate) const fn columns(self) -> Range<Pos> {
        let o = self.origin();
        Pos::new(o.x, i32::MIN)..Pos::new(o.x + CHUNK, i32::MIN)
    }
}

/// The chunks `cells` reach into, in order.
pub(crate) fn chunks_of(cells: Rect) -> impl Iterator<Item = Chunk> {
    let first = Chunk::of(Pos::new(cells.x, cells.y));
    let last = Chunk::of(Pos::new(cells.x + cells.w - 1, cells.y + cells.h - 1));
    (first.y..=last.y).flat_map(move |y| (first.x..=last.x).map(move |x| Chunk::new(x, y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_splits_into_its_chunk_and_its_place_in_it() {
        assert_eq!(Chunk::split(Pos::new(0, 0)), (Chunk::new(0, 0), 0));
        assert_eq!(Chunk::split(Pos::new(121, 240)), (Chunk::new(1, 2), 1));
        assert_eq!(
            Chunk::split(Pos::new(119, 119)),
            (Chunk::new(0, 0), CHUNK_CELLS - 1)
        );
        assert_eq!(Chunk::new(1, 2).cell(1), Pos::new(121, 240));
        assert_eq!(Chunk::of(Pos::new(-1, 0)), Chunk::new(-1, 0));
        assert_eq!(Chunk::new(3, 2).origin(), Pos::new(360, 240));
    }

    #[test]
    fn chunks_order_by_row_then_column() {
        assert!(Chunk::new(5, 0) < Chunk::new(0, 1));
        assert!(Chunk::new(0, 1) < Chunk::new(1, 1));
    }
}
