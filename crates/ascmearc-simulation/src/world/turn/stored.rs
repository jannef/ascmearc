//! A chunk made, then evicted (`docs/design/continuous-world.md` §3.3, §5.1, §13 O10b): its
//! stored form, kept in its record ([`ChunkRecord::stored`](super::record::ChunkRecord::stored)) while its cells are out of the
//! level's grids. Every position-keyed layer's entries in the chunk are taken out by its columns
//! (cells are ordered by x, then y) and moved to the chunk's own cells; its terrain is kept as
//! the cells that differ from the terrain its square's generator makes (the base, a pure function
//! of the seed and the place), its memory as the runs of cells seen and not (`crate::seen`) and
//! the cells seen whose terrain changed since (`terrain.rs`). Loading it back ([`LevelState::unstore`]) puts each back where it was, so a
//! chunk stored and loaded against the same base is the chunk it was (`stored_tests.rs`). A level
//! made apart is stamped the same way (`stamp.rs`).
//!
//! It keeps its layers' entries and nothing around them: the three layers stored chunks
//! commonly hold (piles, the ground under features, placed lights) in it, and the others, which
//! almost every chunk leaves empty, in one block behind a pointer (`stored_rare.rs`), made only
//! where one of them holds anything.
//!
//! The level's lists (its special rooms, shops, spell zones, and risings) stay in the level:
//! they are few, kept in an order of their own, and no rule that reads them reads the cells of a
//! chunk not loaded (a rising there waits until it is loaded back, `world/fixtures/curse.rs`). A
//! stored chunk's actors stay in the one actor map (§7.1).

use super::level::{LevelState, by_pos};
use super::stamp::{moved, put, shifted};
use super::stored_rare::Rare;
use super::terrain::ChunkCells;
use crate::chunk::{CHUNK_CELLS, Chunk};
use crate::content::{LightId, TerrainId};
use crate::geom::Pos;
use crate::object::Stack;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A stored chunk (module docs). Its layers are [`LevelState`]'s of the same names, at the
/// chunk's own cells.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    /// Its cells whose terrain differs from the base, by index in its row-major cells.
    terrain: Vec<(u16, TerrainId)>,
    /// Its cells the player has seen, as run lengths, not seen first (`crate::seen::runs`).
    seen: Vec<u32>,
    /// Its cells seen whose terrain changed since, by index, each with the terrain remembered
    /// there (`terrain.rs`).
    outdated: Vec<(u16, TerrainId)>,
    #[serde(with = "by_pos")]
    objects: BTreeMap<Pos, Vec<Stack>>,
    #[serde(with = "by_pos")]
    ground: BTreeMap<Pos, TerrainId>,
    #[serde(with = "by_pos")]
    lights: BTreeMap<Pos, LightId>,
    /// Its other layers (`stored_rare.rs`): `None` while every one is empty.
    rare: Option<Box<Rare>>,
}

impl Stored {
    /// Swaps the terrain of its burial places between `cells` and `buried`, as it is stored and
    /// as it is loaded: stored, its cells are those it has with no graveyard, as the state hash
    /// sees them ([`LevelState::unburied`]), and `buried` keeps what the run's dead made of them.
    fn swap_buried(&mut self, cells: &mut [TerrainId]) {
        for (p, other) in self.rare.iter_mut().flat_map(|r| &mut r.buried) {
            std::mem::swap(&mut cells[Chunk::split(*p).1], other);
        }
    }

    /// The burial places the run's dead changed, at its own cells.
    pub(in crate::world) fn buried(&self) -> impl Iterator<Item = Pos> {
        (self.rare.iter()).flat_map(|r| r.buried.keys().copied())
    }
}

impl LevelState {
    /// The player no longer remembers anything of this level, its stored chunks too (Forgetful
    /// draught): the map, and what they last saw lying or done there.
    pub(crate) fn forget_all(&mut self) {
        self.terrain.forget_all();
        self.ground_memory.clear();
        self.object_memory.clear();
        self.blood_memory.clear();
        self.scorch_memory.clear();
        self.zone_memory.clear();
        self.trap_memory.clear();
        let stored = (self.chunks.values_mut()).filter_map(|r| r.stored.as_deref_mut());
        for chunk in stored {
            chunk.seen.clear();
            chunk.outdated.clear();
            if let Some(rare) = &mut chunk.rare {
                rare.forget();
            }
        }
    }

    /// Stores loaded chunk `c` of this world-sized level (module docs) against `base`, the
    /// terrain its generator makes (row-major; `None`: all its terrain kept). `false`, and
    /// nothing done, where `c` is not loaded or has no record.
    pub(crate) fn store(&mut self, c: Chunk, base: Option<&[TerrainId]>) -> bool {
        if !self.chunks.contains_key(&c) || !self.terrain.is_loaded(c) {
            return false;
        }
        let ChunkCells {
            mut cells,
            seen,
            outdated,
        } = self
            .terrain
            .store(c)
            .unwrap_or_else(|| unreachable!("loaded"));
        debug_assert!(base.is_none_or(|b| b.len() == CHUNK_CELLS));
        let mut stored = self.take_layers(c);
        stored.swap_buried(&mut cells);
        stored.terrain = (cells.into_iter().enumerate())
            .filter(|&(i, t)| base.is_none_or(|b| b[i] != t))
            .map(|(i, t)| (i as u16, t))
            .collect();
        stored.seen = seen;
        stored.outdated = outdated;
        if let Some(record) = self.chunks.get_mut(&c) {
            record.stored = Some(Box::new(stored));
        }
        true
    }

    /// Loads stored chunk `c` of this world-sized level back against `base`, the one it was
    /// stored against (module docs). `false`, and nothing done, where `c` is not stored.
    pub(crate) fn unstore(&mut self, c: Chunk, base: Option<&[TerrainId]>) -> bool {
        let Some(mut stored) = self.chunks.get_mut(&c).and_then(|r| r.stored.take()) else {
            return false;
        };
        let mut cells = base.map_or_else(|| vec![TerrainId(0); CHUNK_CELLS], <[_]>::to_vec);
        for (i, t) in std::mem::take(&mut stored.terrain) {
            cells[usize::from(i)] = t;
        }
        stored.swap_buried(&mut cells);
        let chunk = ChunkCells {
            cells,
            seen: std::mem::take(&mut stored.seen),
            outdated: std::mem::take(&mut stored.outdated),
        };
        self.terrain.unstore(c, chunk);
        self.put_layers(c.origin(), *stored);
        true
    }

    /// Takes every position-keyed layer's entries in chunk `c` out of this level, moved to the
    /// chunk's own cells, into a stored chunk whose cells are still to be filled in. One
    /// destructure names every field, so a layer added to [`LevelState`] does not compile until
    /// it is taken here.
    pub(super) fn take_layers(&mut self, c: Chunk) -> Stored {
        let LevelState {
            // The level's own; its grids are unloaded by `store`.
            record: _,
            chunks: _,
            anchor: _,
            terrain: _,
            start: _,
            below: _,
            storey: _,
            caves: _,
            // The level's lists stay in it (module docs); a stamp moves them (`stamp.rs`).
            rooms: _,
            room_index: _,
            risings: _,
            zones: _,
            shops: _,
            ground,
            ground_memory,
            lights,
            altars,
            flow,
            objects,
            object_memory,
            fires,
            flashes,
            locks,
            wedged,
            chests,
            statues,
            graves,
            buried,
            secrets,
            hidden,
            places,
            hollows,
            blood,
            blood_memory,
            scorch,
            scorch_memory,
            dug,
            zone_memory,
            webs,
            burning,
            catching,
            burn_due,
            traps,
            trap_memory,
            ice,
            snow_marks,
        } = self;
        let hollows = moved(
            hollows.extract_if(c.columns(), |p| Chunk::of(*p) == c),
            back(c),
        )
        .collect();
        let burn_due = (burn_due.extract_if(.., |(_, p)| Chunk::of(*p) == c))
            .map(|(t, p)| (t, shifted(p, back(c))))
            .collect();
        // A stored square keeps no snow marks: they are tossed, as its ice is let go
        // (`world/levels/snow.rs`).
        drop(take(snow_marks, c));
        let rare = Rare {
            ground_memory: take(ground_memory, c),
            altars: take(altars, c),
            flow: take(flow, c),
            object_memory: take(object_memory, c),
            fires: take(fires, c),
            flashes: take(flashes, c),
            locks: take(locks, c),
            wedged: take(wedged, c),
            chests: take(chests, c),
            statues: take(statues, c),
            graves: take(graves, c),
            buried: take(buried, c),
            secrets: take(secrets, c),
            hidden: take(hidden, c),
            places: take(places, c),
            hollows,
            blood: take(blood, c),
            blood_memory: take(blood_memory, c),
            scorch: take(scorch, c),
            scorch_memory: take(scorch_memory, c),
            dug: take(dug, c),
            zone_memory: take(zone_memory, c),
            webs: take(webs, c),
            burning: take(burning, c),
            catching: take(catching, c),
            burn_due,
            traps: take(traps, c),
            trap_memory: take(trap_memory, c),
            ice: take(ice, c),
        };
        Stored {
            objects: take(objects, c),
            ground: take(ground, c),
            lights: take(lights, c),
            rare: rare.kept(),
            ..Stored::default()
        }
    }

    /// Puts a stored chunk's layers (its cells apart, loaded by the caller) into this level,
    /// moved by `by` (its origin). The destructures name every field, so a layer added to
    /// [`Stored`] or [`Rare`] does not compile until it is put back here.
    pub(super) fn put_layers(&mut self, by: Pos, stored: Stored) {
        let Stored {
            terrain: _,
            seen: _,
            outdated: _,
            objects,
            ground,
            lights,
            rare,
        } = stored;
        put(&mut self.objects, objects, by);
        put(&mut self.ground, ground, by);
        put(&mut self.lights, lights, by);
        let Some(rare) = rare else {
            return;
        };
        let Rare {
            ground_memory,
            altars,
            flow,
            object_memory,
            fires,
            flashes,
            locks,
            wedged,
            chests,
            statues,
            graves,
            buried,
            secrets,
            hidden,
            places,
            hollows,
            blood,
            blood_memory,
            scorch,
            scorch_memory,
            dug,
            zone_memory,
            webs,
            burning,
            catching,
            burn_due,
            traps,
            trap_memory,
            ice,
        } = *rare;
        put(&mut self.ground_memory, ground_memory, by);
        put(&mut self.altars, altars, by);
        put(&mut self.flow, flow, by);
        put(&mut self.object_memory, object_memory, by);
        put(&mut self.fires, fires, by);
        put(&mut self.flashes, flashes, by);
        put(&mut self.locks, locks, by);
        put(&mut self.wedged, wedged, by);
        put(&mut self.chests, chests, by);
        put(&mut self.statues, statues, by);
        put(&mut self.graves, graves, by);
        put(&mut self.buried, buried, by);
        put(&mut self.secrets, secrets, by);
        put(&mut self.hidden, hidden, by);
        put(&mut self.places, places, by);
        self.hollows.extend(moved(hollows, by));
        put(&mut self.blood, blood, by);
        put(&mut self.blood_memory, blood_memory, by);
        put(&mut self.scorch, scorch, by);
        put(&mut self.scorch_memory, scorch_memory, by);
        put(&mut self.dug, dug, by);
        put(&mut self.zone_memory, zone_memory, by);
        put(&mut self.webs, webs, by);
        put(&mut self.burning, burning, by);
        put(&mut self.catching, catching, by);
        (self.burn_due).extend(burn_due.into_iter().map(|(t, p)| (t, shifted(p, by))));
        put(&mut self.traps, traps, by);
        put(&mut self.trap_memory, trap_memory, by);
        put(&mut self.ice, ice, by);
    }
}

/// The shift from a level's cells to chunk `c`'s own.
fn back(c: Chunk) -> Pos {
    let o = c.origin();
    Pos::new(-o.x, -o.y)
}

/// `layer`'s entries in chunk `c`, taken out and moved to the chunk's own cells.
fn take<V>(layer: &mut BTreeMap<Pos, V>, c: Chunk) -> BTreeMap<Pos, V> {
    (layer.extract_if(c.columns(), |p, _| Chunk::of(*p) == c))
        .map(|(p, v)| (shifted(p, back(c)), v))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stored chunk read back from a save holds room for its cells and no more: the
    /// decode reads a list with no length ahead of it, so a list kept as it grew keeps the room
    /// it grew to.
    #[test]
    fn a_stored_chunk_read_back_has_room_for_its_cells_only() {
        let w = crate::test_support::world("walk");
        let mut level = w.state.current().clone();
        let c = level.anchor.expect("an anchor");
        assert!(level.store(c, None), "the anchor's chunk is stored");
        let stored = level.chunks[&c].stored.as_deref().expect("stored");
        let bytes = postcard::to_allocvec(stored).expect("bytes");
        let read: Stored = postcard::from_bytes(&bytes).expect("read");
        assert!(!read.seen.is_empty(), "the player has seen some of it");
        assert_eq!(read.terrain.capacity(), read.terrain.len());
        assert_eq!(read.seen.capacity(), read.seen.len());
    }
}
