//! Eviction (`docs/design/continuous-world.md` §3.3, §5.1, §8.4, §13 O10b): when a world-sized
//! level's anchor moves (`world/turn/anchor.rs`), every chunk loaded outside the 5 × 5 around it
//! is stored (`world/turn/stored.rs`), and every stored chunk of its focus is loaded back, then and
//! there; one of the ring waits in the queue of squares to make (`surface.rs`), so no action makes
//! the bases of a whole side again. Loaded ([`World::load_stored`]), its cells and layers come from
//! its record, its terrain against its base, from the cache of recently evicted chunks
//! (`chunk_cache.rs`, not state), else made ahead by the worker (`worker.rs`), else generated
//! again; then what the run holds for it is put there ([`World::catch_up_with_the_run`]). Each in
//! world-coordinate order; neither
//! draws from a random stream nor numbers anything, so a run with the cache and one without
//! hash the same (`evict_tests.rs`). As the player leaves the level, every chunk still loaded
//! is stored ([`World::store_left`]; the surface held once they go on from over it,
//! `walk_map.rs`), and an arrival loads back those around it.

use super::chunk_cache::Base;
use crate::chunk::Chunk;
use crate::content::{Placed, ROCK, parse_rock, world_depth};
use crate::light::RING;
use crate::world::turn::anchor::focus_of;
use crate::world::turn::record::Residency;
use crate::world::{LevelState, World};

impl World {
    /// Stores the chunks of world-sized level `id` loaded outside the 5 × 5 around its anchor,
    /// and loads back those stored in its focus (module docs).
    pub(in crate::world) fn evict_around(&mut self, id: &str) {
        let Some(level) = self.state.levels.get(id) else {
            return;
        };
        let Some(a) = level.anchor else {
            return;
        };
        let near = |c: &Chunk| (c.x - a.x).abs() <= RING && (c.y - a.y).abs() <= RING;
        let leaving: Vec<Chunk> = level.terrain.loaded().filter(|c| !near(c)).collect();
        for c in leaving {
            self.store_chunk(id, c);
        }
        for c in focus_of(a) {
            self.load_stored(id, c);
        }
    }

    /// Loads chunk `c` of world-sized level `id` back, if it is stored (module docs). Whether it
    /// was.
    pub(super) fn load_stored(&mut self, id: &str, c: Chunk) -> bool {
        let stored = |l: &LevelState| l.residency(c) == Residency::Stored;
        if !self.state.levels.get(id).is_some_and(stored) {
            return false;
        }
        let base = (self.chunk_cache.take_evicted((id, c))).or_else(|| self.base(id, c));
        let level = self.state.levels.get_mut(id).expect("the level");
        level.unstore(c, base.as_deref());
        self.chunk_cache.loaded((id, c), base);
        self.ice_as_weather_left_it(id, c);
        self.leaves_as_the_year_has_them(id, c);
        self.catch_up_with_the_run(id, c);
        true
    }

    /// What the run holds for chunk `c` of level `id`, made or loaded: the locations revealed
    /// while it was not (`reveal.rs`), and the quest objects lost meanwhile (`forgotten.rs`).
    pub(super) fn catch_up_with_the_run(&mut self, id: &str, c: Chunk) {
        let (state, content) = (&mut self.state, &self.content);
        super::reveal::apply_revealed(state, content, &mut self.lights, id);
        let Some(place) = state.levels[id].chunks.get(&c).map(|r| r.id) else {
            return;
        };
        super::forgotten::place_lost(state, content, &place);
    }

    /// Stores every chunk of world-sized level `id` still loaded, in world-coordinate order: the
    /// player has left it (§5.2's z rule, §9.1), its focus frozen as they went
    /// ([`World::freeze_focus`]), its ring frozen already. Its anchor stays, read by nothing
    /// until an arrival moves it (`anchor.rs`), which loads back the stored chunks around it.
    /// Nothing on a dense level.
    pub(in crate::world) fn store_left(&mut self, id: &str) {
        let Some(level) = self.state.levels.get(id).filter(|l| l.anchor.is_some()) else {
            return;
        };
        let loaded: Vec<Chunk> = level.terrain.loaded().collect();
        for c in loaded {
            self.freeze_chunk(id, c);
            self.store_chunk(id, c);
        }
    }

    /// Stores loaded chunk `c` of world-sized level `id`, its base kept in the cache as the most
    /// recently evicted.
    pub(super) fn store_chunk(&mut self, id: &str, c: Chunk) {
        // A stored chunk keeps no ice: it gets the weather's as it is loaded (`ice_curve.rs`).
        self.let_ice_go(id, c);
        // Nor any change of its plants' through the year (`leaves.rs`).
        self.let_leaves_go(id, c);
        let base = (self.chunk_cache.of_loaded((id, c))).or_else(|| self.base(id, c));
        let level = self.state.levels.get_mut(id).expect("the level");
        if level.store(c, base.as_deref()) {
            self.chunk_cache.evicted((id, c), base);
        }
    }

    /// Drops the cache, and keeps none from now on: every base is generated again (tests).
    #[cfg(test)]
    pub(crate) fn drop_chunk_cache(&mut self) {
        self.chunk_cache = super::chunk_cache::ChunkCache::none();
    }

    /// Chunk `c` of world-sized level `id`'s base: the terrain the generator makes of the
    /// square it holds (`surface.rs`: land, a fill, rock, or a place in it), row-major, taken from the
    /// worker if it made it ahead (`worker.rs`), else made now; `None` for a chunk that holds no
    /// such square (all its terrain is stored). The other chunks of a place over several are made
    /// with it, and the cache keeps theirs.
    fn base(&mut self, id: &str, c: Chunk) -> Option<Base> {
        let record = self.state.levels.get(id)?.chunks.get(&c)?;
        // A hand-made level's or a branch's floor's chunk goes by its id, a town's outskirts by the
        // town's (`surface.rs`).
        let z = world_depth(id)?;
        let level = match self.content.placed_at(&self.state.campaign, c) {
            Some(Placed::Level(level, _) | Placed::Floor(level)) => Some(level),
            _ => (self.content.world_of(&self.state.campaign))
                .and_then(|w| w.outskirts(c))
                .map(|(town, _)| town),
        };
        // A rock chunk's record is `rock`, whatever its key.
        let holds = |square: &str| match parse_rock(square) {
            Some(_) => record.id == ROCK,
            None => record.id == square || level == Some(record.id.as_str()),
        };
        let square = (self.content.world_square(&self.state.campaign, (c, z)))
            .filter(|square| holds(square))?;
        let key = (self.state.campaign.clone(), self.state.seed, square);
        let made = match self.worker.take(&key) {
            Some(made) => made,
            None => {
                let at = (key.0.as_str(), key.1);
                (self.lay.as_deref()?.terrain(&self.content, at, &key.2)).ok()?
            }
        };
        let corner = self.corner(&key.2, c);
        let mut base = None;
        for (k, cells) in made.chunks() {
            let at = Chunk::new(corner.x + k.x, corner.y + k.y);
            if at == c {
                base = Some(cells);
            } else if let Some(level) = self.state.levels.get(id) {
                let is_loaded = level.residency(at) == Residency::Loaded;
                self.chunk_cache.beside((id, at), cells, is_loaded);
            }
        }
        base
    }
}
