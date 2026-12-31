//! A level made apart, stamped into its chunk of a world-sized level, or its chunks
//! (`docs/design/continuous-world.md` §3.2, §3.4, §13 O10a). The made level is whole chunks from
//! (0, 0) on, so its layers move as a stored chunk's do: taken out of it, and put into the world at
//! the chunk's origin (`stored.rs`). Its lists (rooms, risings, zones, shops), which a stored chunk
//! leaves in its level, are moved here. The made level's actors are made onto the world by its
//! maker (`world/levels/surface.rs`), shifted the same way.

use super::level::{Cave, LevelState};
use super::record::ChunkRecord;
use crate::chunk::{CHUNK, Chunk, chunks_of};
use crate::content::{Content, StairsLink};
use crate::geom::Pos;
use crate::light::Area;
use crate::world::Spawner;
use ascmearc_floors::Rect;
use std::collections::BTreeMap;

/// Cell `p` of a level made apart, moved by `by` (a chunk's origin).
pub(crate) fn shifted(p: Pos, by: Pos) -> Pos {
    Pos::new(p.x + by.x, p.y + by.y)
}

/// `layer`'s entries moved by `by` into `into`.
pub(super) fn put<T>(into: &mut BTreeMap<Pos, T>, layer: BTreeMap<Pos, T>, by: Pos) {
    into.extend(layer.into_iter().map(|(p, v)| (shifted(p, by), v)));
}

/// `cells` moved by `by`.
pub(crate) fn moved(cells: impl IntoIterator<Item = Pos>, by: Pos) -> impl Iterator<Item = Pos> {
    cells.into_iter().map(move |p| shifted(p, by))
}

impl LevelState {
    /// Stamps `part`, a level of whole chunks made apart (a square of the surface, a dungeon's
    /// floor), into this world-sized level, its top-left chunk at `c`, and loads its chunks: their
    /// terrain, every layer of them, and `record`, its stairs and seals moved to the origin of `c`,
    /// each chunk's with what stands in it and a spawner of its own. Nothing of it is remembered
    /// yet: what the player remembers of a world is the world's.
    pub(crate) fn stamp(
        &mut self,
        content: &Content,
        c: Chunk,
        mut part: LevelState,
        mut record: ChunkRecord,
    ) {
        let (w, h) = (part.terrain.width(), part.terrain.height());
        debug_assert_eq!((w % CHUNK, h % CHUNK), (0, 0));
        let by = c.origin();
        for link in &mut record.stairs {
            link.pos = shifted(link.pos, by);
        }
        if let Some(seals) = record.seals.as_deref_mut() {
            let gates = std::mem::take(&mut seals.gates);
            seals.gates = (gates.into_iter())
                .map(|(p, g)| (shifted(p, by), g))
                .collect();
            let stones = std::mem::take(&mut seals.stones);
            seals.stones = (stones.into_iter())
                .map(|(p, s)| (shifted(p, by), s))
                .collect();
        }
        for k in chunks_of(Rect::new(0, 0, w, h)) {
            let at = Chunk::new(c.x + k.x, c.y + k.y);
            let cells: Vec<_> = (k.cells().cells())
                .filter_map(|p| part.terrain.get(p).copied())
                .collect();
            let mut own = record.of_chunk(at);
            if let Some(spawner) = own.spawner.as_deref_mut() {
                // The first goes on with the place's stream.
                if at != c {
                    let place = record.spawner.as_deref_mut();
                    spawner.rng = place.map_or(spawner.rng.clone(), |s| s.rng.fork().items());
                }
                let place = (self.id().as_str(), own.id.as_str());
                let within = k.cells().cells().zip(&cells);
                let within = within.filter(|(p, _)| part.comes_to(content, place, *p));
                spawner.walkable = Spawner::count(content, within.map(|(_, t)| t));
            }
            self.load_chunk(at, own, cells);
            let layers = part.take_layers(k);
            self.put_layers(at.origin(), layers);
        }
        for mut room in part.rooms {
            room.shift(by);
            self.add_room(room);
        }
        self.caves.extend((part.caves.into_iter()).map(|cave| Cave {
            area: Area {
                min: shifted(cave.area.min, by),
                max: shifted(cave.area.max, by),
            },
            landing: shifted(cave.landing, by),
            temperature: cave.temperature,
        }));
        self.risings
            .extend(part.risings.into_iter().map(|mut rising| {
                rising.pos = shifted(rising.pos, by);
                rising
            }));
        self.zones.extend(part.zones.into_iter().map(|mut zone| {
            zone.cells = moved(zone.cells, by).collect();
            zone
        }));
        self.shops.extend(part.shops.into_iter().map(|mut shop| {
            shop.min = shifted(shop.min, by);
            shop.max = shifted(shop.max, by);
            shop.post = shifted(shop.post, by);
            shop
        }));
    }
}

impl ChunkRecord {
    /// This record of a place, with what of it stands in chunk `c` alone.
    fn of_chunk(&self, c: Chunk) -> Self {
        let here = |p: &Pos| Chunk::of(*p) == c;
        let mut own = self.clone();
        own.stairs.retain(|s: &StairsLink| here(&s.pos));
        own.statics.retain(|p, _| here(p));
        if let Some(seals) = own.seals.as_deref_mut() {
            seals.gates.retain(|p, _| here(p));
            seals.stones.retain(|p, _| here(p));
        }
        own
    }
}
