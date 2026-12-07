//! Eviction (`docs/design/continuous-world.md` §3.3, §5.1, §8.4, §13 O10b): when a world-sized
//! level's anchor moves (`world/turn/anchor.rs`), every chunk loaded outside the 5 × 5 around it
//! is stored (`world/turn/stored.rs`), and every stored chunk inside it is loaded back, then and
//! there, not by the queue of squares to make (`surface.rs`): its cells and layers come from its
//! record, its terrain against its base, from the cache of recently evicted chunks
//! (`chunk_cache.rs`, not state) or generated again. Each in world-coordinate order; neither
//! draws from a random stream nor numbers anything, so a run with the cache and one without
//! hash the same (`evict_tests.rs`).

use super::chunk_cache::Base;
use crate::chunk::{CHUNK, Chunk};
use crate::content::SURFACE;
use crate::light::RING;
use crate::world::World;
use crate::world::turn::record::Residency;

impl World {
    /// Stores the chunks of world-sized level `id` loaded outside the 5 × 5 around its anchor,
    /// and loads back those stored inside it (module docs).
    pub(in crate::world) fn evict_around(&mut self, id: &str) {
        let Some(level) = self.state.levels.get(id) else {
            return;
        };
        let Some(a) = level.anchor else {
            return;
        };
        let near = |c: &Chunk| (c.x - a.x).abs() <= RING && (c.y - a.y).abs() <= RING;
        let leaving: Vec<Chunk> = level.terrain.loaded().filter(|c| !near(c)).collect();
        let rows = (a.y - RING..=a.y + RING).flat_map(|y| {
            let (from, to) = (Chunk::new(a.x - RING, y), Chunk::new(a.x + RING, y));
            level.chunks.range(from..=to).map(|(&c, _)| c)
        });
        let coming: Vec<Chunk> = rows
            .filter(|&c| level.residency(c) == Residency::Stored)
            .collect();
        for c in leaving {
            let base = (self.chunk_cache.of_loaded((id, c))).or_else(|| self.base(id, c));
            let level = self.state.levels.get_mut(id).expect("the level");
            if level.store(c, base.as_deref()) {
                self.chunk_cache.evicted((id, c), base);
            }
        }
        for c in coming {
            let base = (self.chunk_cache.take_evicted((id, c))).or_else(|| self.base(id, c));
            let level = self.state.levels.get_mut(id).expect("the level");
            if level.unstore(c, base.as_deref()) {
                self.chunk_cache.loaded((id, c), base);
            }
        }
    }

    /// Drops the cache, and keeps none from now on: every base is generated again (tests).
    #[cfg(test)]
    pub(crate) fn drop_chunk_cache(&mut self) {
        self.chunk_cache = super::chunk_cache::ChunkCache::none();
    }

    /// Chunk `c` of world-sized level `id`'s base: the terrain the generator makes of the
    /// surface's square it holds (`surface.rs`), row-major; `None` for a chunk that holds no
    /// square of the surface (all its terrain is stored).
    fn base(&self, id: &str, c: Chunk) -> Option<Base> {
        let record = self.state.levels.get(id)?.chunks.get(&c)?;
        let square = (self.content.surface_square(&self.state.campaign, c))
            .filter(|square| id == SURFACE && *square == record.id)?;
        let at = (self.state.campaign.as_str(), self.state.seed);
        let made = crate::mapgen::square_terrain(&self.content, at, &square, (CHUNK, CHUNK));
        Some(made.ok()?.template().terrain.cells().into())
    }
}
