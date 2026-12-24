//! The cache of recently evicted chunks (`docs/design/continuous-world.md` §5.1, §8.4, §13
//! O10b; `world/levels/evict.rs`): **not state**, never saved or hashed. A stored chunk keeps
//! its terrain as its differences from the base, the terrain its square's generator makes
//! (`world/turn/stored.rs`), and the base is the one part of its loaded form that only
//! generating it again gives back. So the cache keeps the base of each chunk loaded (storing it
//! reads it) and of the [`ROOM`] most recently evicted, the least recently in the 5 × 5 first
//! out: a chunk that comes back soon is loaded without generating. A base is a pure function of
//! the seed and the place, so where it came from changes nothing (`evict_tests.rs`).

use crate::chunk::Chunk;
use crate::content::TerrainId;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// How many evicted chunks' bases are kept (§8.4).
const ROOM: usize = 32;

/// A chunk of a level: the level's id and the chunk.
type Key = (String, Chunk);

/// A chunk's base, row-major.
pub(in crate::world) type Base = Arc<[TerrainId]>;

/// The cache (module docs).
#[derive(Clone, Debug)]
pub(in crate::world) struct ChunkCache {
    /// How many evicted chunks' bases it keeps; with none, it keeps nothing at all.
    room: usize,
    /// The bases of the chunks loaded.
    loaded: BTreeMap<Key, Base>,
    /// The bases of the chunks evicted, the least recently in the 5 × 5 first.
    evicted: VecDeque<(Key, Base)>,
}

impl Default for ChunkCache {
    fn default() -> Self {
        Self::with_room(ROOM)
    }
}

impl ChunkCache {
    fn with_room(room: usize) -> Self {
        Self {
            room,
            loaded: BTreeMap::new(),
            evicted: VecDeque::new(),
        }
    }

    /// A cache that keeps nothing: every base is generated again (tests).
    #[cfg(test)]
    pub(in crate::world) fn none() -> Self {
        Self::with_room(0)
    }

    /// Chunk `c` of level `id` is loaded, its base `base`.
    pub(in crate::world) fn loaded(&mut self, (id, c): (&str, Chunk), base: Option<Base>) {
        if let Some(base) = base.filter(|_| self.room > 0) {
            self.loaded.insert((id.to_owned(), c), base);
        }
    }

    /// The base of loaded chunk `c` of level `id`, if it is kept.
    pub(in crate::world) fn of_loaded(&self, (id, c): (&str, Chunk)) -> Option<Base> {
        self.loaded.get(&(id.to_owned(), c)).cloned()
    }

    /// Chunk `c` of level `id` is evicted: its base is kept as the most recently evicted, and
    /// the least recently evicted beyond the room are dropped.
    pub(in crate::world) fn evicted(&mut self, (id, c): (&str, Chunk), base: Option<Base>) {
        let key = (id.to_owned(), c);
        self.loaded.remove(&key);
        if let Some(base) = base.filter(|_| self.room > 0) {
            self.evicted.push_back((key, base));
        }
        while self.evicted.len() > self.room {
            self.evicted.pop_front();
        }
    }

    /// Keeps `base`, chunk `c` of level `id`'s, made with another chunk's of the same place, where
    /// it is not kept already: the chunk is loaded, if `is_loaded`, or evicted.
    pub(in crate::world) fn beside(&mut self, (id, c): (&str, Chunk), base: Base, is_loaded: bool) {
        if is_loaded {
            if self.of_loaded((id, c)).is_none() {
                self.loaded((id, c), Some(base));
            }
        } else if !self.keeps_evicted((id, c)) {
            self.evicted((id, c), Some(base));
        }
    }

    /// Whether the base of evicted chunk `c` of level `id` is kept: if not, loading it back
    /// generates it again, so the worker makes it ahead (`surface.rs`, `World::ask_ahead`).
    pub(in crate::world) fn keeps_evicted(&self, (id, c): (&str, Chunk)) -> bool {
        (self.evicted.iter()).any(|(key, _)| key.0 == id && key.1 == c)
    }

    /// The base of evicted chunk `c` of level `id`, taken out, if it is kept.
    pub(in crate::world) fn take_evicted(&mut self, (id, c): (&str, Chunk)) -> Option<Base> {
        let at = (self.evicted.iter()).position(|(key, _)| key.0 == id && key.1 == c)?;
        self.evicted.remove(at).map(|(_, base)| base)
    }
}
