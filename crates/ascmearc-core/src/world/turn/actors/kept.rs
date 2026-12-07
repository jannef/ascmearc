//! The ids in focus on each chunked level, kept (#3267): [`Actors::in_focus`](super::Actors)
//! would otherwise build a new set from the chunk index on every call, and each creature's action
//! asks it several times. A level's set is made for one span of chunks
//! ([`Actors::keep_focus`](super::Actors::keep_focus), as each turn begins) and kept in step with
//! the chunk index by the same methods that change it; a reader is handed it only when it asks
//! for that same span, so a focus moved since is never read stale, only built as before.
//!
//! Derived like the rest of the index: never saved or hashed, and no part of the actors'
//! equality (two runs with the same actors are equal whatever each has kept).

use super::ByChunk;
use crate::chunk::Chunk;
use crate::world::ActorId;
use std::collections::{BTreeMap, BTreeSet};

/// The ids on the chunks from `lo` to `hi` (rows and columns, inclusive) of one level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Kept {
    pub(super) lo: Chunk,
    pub(super) hi: Chunk,
    pub(super) ids: BTreeSet<ActorId>,
}

impl Kept {
    /// The ids of `chunks` from `lo` to `hi`.
    pub(super) fn of(chunks: &ByChunk, lo: Chunk, hi: Chunk) -> Self {
        let all = (lo.y..=hi.y).flat_map(|y| (lo.x..=hi.x).map(move |x| Chunk::new(x, y)));
        let ids = all
            .filter_map(|c| chunks.get(&c))
            .flatten()
            .copied()
            .collect();
        Self { lo, hi, ids }
    }

    /// Whether chunk `c` is among those kept.
    fn covers(&self, c: Chunk) -> bool {
        (self.lo.x..=self.hi.x).contains(&c.x) && (self.lo.y..=self.hi.y).contains(&c.y)
    }
}

/// The kept set of each chunked level that has one, by the level's id.
#[derive(Clone, Debug, Default)]
pub(super) struct KeptFocus(pub(super) BTreeMap<String, Kept>);

/// A cache: equal whatever is kept (module docs).
impl PartialEq for KeptFocus {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for KeptFocus {}

impl KeptFocus {
    /// Actor `id` is now in chunk `c` of level `level`.
    pub(super) fn enter(&mut self, level: &str, c: Chunk, id: ActorId) {
        if let Some(kept) = self.0.get_mut(level).filter(|k| k.covers(c)) {
            kept.ids.insert(id);
        }
    }

    /// Actor `id` is no longer in chunk `c` of level `level`.
    pub(super) fn leave(&mut self, level: &str, c: Chunk, id: ActorId) {
        if let Some(kept) = self.0.get_mut(level).filter(|k| k.covers(c)) {
            kept.ids.remove(&id);
        }
    }
}
