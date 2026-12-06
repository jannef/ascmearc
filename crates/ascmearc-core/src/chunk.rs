//! Chunks: the 120 × 120 squares a world-sized level is cut into (`docs/design/continuous-world.md`
//! §3.1–§3.3). A cell (X, Y) is in chunk (X div 120, Y div 120); a chunked [`crate::level_grid::LevelGrid`]
//! keeps only the chunks loaded, and a level keeps a [`crate::world::ChunkRecord`] per chunk.

use crate::geom::{Area, Pos};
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

    /// The focus around this chunk as the anchor (`docs/design/continuous-world.md` §5.1): it and
    /// its 8 neighbours, 3 × 3 chunks, clipped to a `width × height` level.
    pub(crate) fn focus(self, width: i32, height: i32) -> Area {
        let min = Chunk::new(self.x - 1, self.y - 1).origin();
        let max = Chunk::new(self.x + 2, self.y + 2).origin();
        Area {
            min: Pos::new(min.x.max(0), min.y.max(0)),
            max: Pos::new((max.x - 1).min(width - 1), (max.y - 1).min(height - 1)),
        }
    }

    /// The chunk that holds `p`, and `p`'s index in that chunk's row-major cells.
    pub(crate) const fn split(p: Pos) -> (Self, usize) {
        let i = p.y.rem_euclid(CHUNK) * CHUNK + p.x.rem_euclid(CHUNK);
        (Self::of(p), i as usize)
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

    #[test]
    fn focus_is_the_three_by_three_around_the_anchor_clipped_to_the_level() {
        let inside = Chunk::new(4, 2).focus(10 * CHUNK, 5 * CHUNK);
        assert_eq!(inside.min, Chunk::new(3, 1).origin());
        assert_eq!((inside.width(), inside.height()), (3 * CHUNK, 3 * CHUNK));
        let corner = Chunk::new(0, 0).focus(10 * CHUNK, 5 * CHUNK);
        assert_eq!(corner.min, Pos::new(0, 0));
        assert_eq!((corner.width(), corner.height()), (2 * CHUNK, 2 * CHUNK));
    }
}
