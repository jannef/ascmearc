//! Which special room holds each cell of a level: derived from the level's rooms, kept beside
//! them by the methods that add and remove one (`LevelState::add_room`, `remove_room`), rebuilt
//! when a level is made or read back, never saved or hashed. The light pass asks it of every lit
//! cell for every source (`LevelState::room_at`), where a scan of the rooms was a few percent of
//! a turn.

use crate::chunk::{CHUNK_CELLS, Chunk};
use crate::content::SpecialRoom;
use crate::geom::Pos;
use crate::grid::Grid;
use crate::level_grid::LevelGrid;

/// Each cell's room, by its place in the level's list plus one (0: none), in a grid the level's
/// shape: dense on a dense level, and on a world's only the chunks a room lies in. Empty (`None`)
/// while the level has no room.
#[derive(Clone, Default)]
pub(crate) struct RoomIndex(Option<LevelGrid<u16>>);

/// Derived from the rooms, which are compared and printed themselves.
impl PartialEq for RoomIndex {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for RoomIndex {}

impl std::fmt::Debug for RoomIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RoomIndex")
    }
}

impl RoomIndex {
    /// The index of `rooms` on a level shaped as `shape` (its terrain).
    pub(crate) fn of<T>(shape: &LevelGrid<T>, rooms: &[SpecialRoom]) -> Self {
        let mut index = Self::default();
        for (i, room) in rooms.iter().enumerate() {
            index.add(shape, i, room);
        }
        index
    }

    /// Marks `room`, the level's `i`th, on its cells not already another's (the first room in
    /// the list holds a cell, as a scan of the list finds it).
    pub(crate) fn add<T>(&mut self, shape: &LevelGrid<T>, i: usize, room: &SpecialRoom) {
        let mark = u16::try_from(i + 1).expect("fewer than 65535 rooms on a level");
        let grid = self.0.get_or_insert_with(|| match shape.dense() {
            Some(_) => LevelGrid::from(Grid::new(shape.width(), shape.height(), 0)),
            None => LevelGrid::chunked(shape.width(), shape.height()),
        });
        for p in room.cells() {
            if !grid.in_bounds(p) {
                continue;
            }
            if grid.dense().is_none() && !grid.is_loaded(Chunk::of(p)) {
                grid.load(Chunk::of(p), vec![0; CHUNK_CELLS]);
            }
            if let Some(cell) = grid.get_mut(p).filter(|c| **c == 0) {
                *cell = mark;
            }
        }
    }

    /// The place in the list of the room holding `p`, if one does.
    #[inline]
    pub(crate) fn at(&self, p: Pos) -> Option<usize> {
        let mark = *self.0.as_ref()?.get(p)?;
        (mark != 0).then(|| usize::from(mark) - 1)
    }

    /// Whether it marks every cell of `shape` as the index of `rooms` made afresh would (debug
    /// builds check it before each action, `World::check_derived`).
    #[cfg(any(debug_assertions, test))]
    pub(crate) fn matches<T>(&self, shape: &LevelGrid<T>, rooms: &[SpecialRoom]) -> bool {
        let fresh = Self::of(shape, rooms);
        let marks = |index: &Self| {
            (index.0.iter())
                .flat_map(|g| g.iter().filter(|(_, m)| **m != 0).map(|(p, m)| (p, *m)))
                .collect::<Vec<_>>()
        };
        marks(self) == marks(&fresh)
    }
}
