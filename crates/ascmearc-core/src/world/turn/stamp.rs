//! A level made apart, stamped into its chunk of a world-sized level
//! (`docs/design/continuous-world.md` §3.2, §13 O10a). The made level is one chunk at (0, 0), so
//! its layers move as a stored chunk's do: taken out of it, and put into the world at the
//! chunk's origin (`stored.rs`). Its lists (rooms, risings, zones, shops), which a stored chunk
//! leaves in its level, are moved here. The made level's actors are made onto the world by its
//! maker (`world/levels/surface.rs`), shifted the same way.

use super::level::LevelState;
use super::record::ChunkRecord;
use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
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
pub(super) fn moved(cells: impl IntoIterator<Item = Pos>, by: Pos) -> impl Iterator<Item = Pos> {
    cells.into_iter().map(move |p| shifted(p, by))
}

impl LevelState {
    /// Stamps `part`, a level of [`CHUNK`] × [`CHUNK`] cells made apart (a square of the
    /// surface), into chunk `c` of this world-sized level under `record`, and loads the chunk:
    /// its terrain, every layer of it, and the record's stairs and seals, moved to the chunk's
    /// origin. Nothing of it is remembered yet: what the player remembers of a world is the
    /// world's.
    pub(crate) fn stamp(&mut self, c: Chunk, mut part: LevelState, mut record: ChunkRecord) {
        debug_assert_eq!(
            (part.terrain.width(), part.terrain.height()),
            (CHUNK, CHUNK)
        );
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
        let cells = part.terrain.iter().map(|(_, t)| *t).collect();
        self.load_chunk(c, record, cells);
        let layers = part.take_layers(Chunk::new(0, 0));
        self.put_layers(by, layers);
        for mut room in part.rooms {
            room.shift(by);
            self.add_room(room);
        }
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
            shop.exits = moved(shop.exits, by).collect();
            shop
        }));
    }
}
