//! Chunks: the 120 × 120 squares a world-sized level is cut into (`docs/design/continuous-world.md`
//! §3.1–§3.3). A cell (X, Y) is in chunk (X div 120, Y div 120); a chunked [`crate::level_grid::LevelGrid`]
//! keeps only the chunks loaded, and a level keeps a [`crate::world::ChunkRecord`] per chunk.

use crate::geom::Pos;
use serde::{Deserialize, Serialize};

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

    /// The chunk that holds `p`, and `p`'s index in that chunk's row-major cells.
    pub(crate) const fn split(p: Pos) -> (Self, usize) {
        let i = p.y.rem_euclid(CHUNK) * CHUNK + p.x.rem_euclid(CHUNK);
        (Self::of(p), i as usize)
    }
}

/// The chunks in focus on a chunked level: those whose actors act and are acted on (§5, §6.1;
/// `World::focus`). The anchor's 3 × 3 ([`Focus::around`]); O10a derives the anchor from where
/// the player stands, and until then a test gives it. A dense level has none: all of it is in
/// focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Focus {
    anchor: Chunk,
}

impl Focus {
    /// The 3 × 3 chunks centred on `anchor`.
    pub const fn around(anchor: Chunk) -> Self {
        Self { anchor }
    }

    /// Its chunks, in order (row, then column).
    pub fn chunks(&self) -> impl Iterator<Item = Chunk> + use<> {
        let Chunk { x, y } = self.anchor;
        (y - 1..=y + 1).flat_map(move |y| (x - 1..=x + 1).map(move |x| Chunk::new(x, y)))
    }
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
        assert_eq!(Chunk::of(Pos::new(-1, 0)), Chunk::new(-1, 0));
        assert_eq!(Chunk::new(3, 2).origin(), Pos::new(360, 240));
    }

    #[test]
    fn chunks_order_by_row_then_column() {
        assert!(Chunk::new(5, 0) < Chunk::new(0, 1));
        assert!(Chunk::new(0, 1) < Chunk::new(1, 1));
    }
}
