//! A level made apart, stamped into its chunk of a world-sized level
//! (`docs/design/continuous-world.md` §3.2, §13 O10a): every layer of the made level shifted to
//! the chunk's origin, in one destructure that names every field, so a layer added to
//! [`LevelState`] does not compile until it is shifted here. The made level's actors are made
//! onto the world by its maker (`world/levels/surface.rs`), shifted the same way. A stored
//! chunk's layers are put back the same way as it is loaded (`stored.rs`, the stamp in reverse).

use super::level::LevelState;
use super::record::ChunkRecord;
use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use std::collections::{BTreeMap, BTreeSet};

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
    pub(crate) fn stamp(&mut self, c: Chunk, part: LevelState, mut record: ChunkRecord) {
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
        self.put_layers(by, part);
    }

    /// Puts every layer of `part` (the position-keyed ones, and the lists) into this level,
    /// moved by `by`: a level made apart as it is stamped. One destructure names every field, so a layer added to
    /// [`LevelState`] does not compile until it is shifted here.
    fn put_layers(&mut self, by: Pos, part: LevelState) {
        let LevelState {
            // Its record is the chunk's; a made level has no chunks, no anchor, nothing
            // remembered, and on the surface no start, edge, or level below. Its grids are
            // loaded by the caller.
            record: _,
            chunks: _,
            anchor: _,
            start: _,
            exit: _,
            below: _,
            storey: _,
            terrain: _,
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
            rooms,
            room_index: _,
            risings,
            zones,
            zone_memory,
            webs,
            burning,
            catching,
            burn_due,
            traps,
            trap_memory,
            ice,
            // A level made apart has no footprints yet.
            snow_marks: _,
            shops,
        } = part;
        put(&mut self.ground, ground, by);
        put(&mut self.ground_memory, ground_memory, by);
        put(&mut self.lights, lights, by);
        put(&mut self.altars, altars, by);
        put(&mut self.flow, flow, by);
        put(&mut self.objects, objects, by);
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
        for mut room in rooms {
            room.shift(by);
            self.add_room(room);
        }
        self.risings.extend(risings.into_iter().map(|mut rising| {
            rising.pos = shifted(rising.pos, by);
            rising
        }));
        self.zones.extend(zones.into_iter().map(|mut zone| {
            zone.cells = moved(zone.cells, by).collect::<BTreeSet<Pos>>();
            zone
        }));
        put(&mut self.zone_memory, zone_memory, by);
        put(&mut self.webs, webs, by);
        put(&mut self.burning, burning, by);
        put(&mut self.catching, catching, by);
        (self.burn_due).extend(burn_due.into_iter().map(|(t, p)| (t, shifted(p, by))));
        put(&mut self.traps, traps, by);
        put(&mut self.trap_memory, trap_memory, by);
        put(&mut self.ice, ice, by);
        self.shops.extend(shops.into_iter().map(|mut shop| {
            shop.min = shifted(shop.min, by);
            shop.max = shifted(shop.max, by);
            shop.post = shifted(shop.post, by);
            shop.exits = moved(shop.exits, by).collect();
            shop
        }));
    }
}
