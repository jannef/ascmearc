//! The chunk record (`docs/design/continuous-world.md` §3.2): what a level knows of itself as a
//! whole, kept per chunk in a world-sized level. A dense level (every level today) has one
//! record, its own ([`LevelState::record`]); a chunked one has its own too, and one for each chunk
//! made ([`LevelState::chunks`]). A rule that asks which place a cell is reads the record at it
//! ([`LevelState::record_at`]): danger and spawning; the effect over all of it, its floor, and
//! its name; the ambient light, the sky and the weather, the temperature and the ice, arrival
//! lines, and reach, kill, and escort quests (`docs/dev/overworld.md` "Chunks").
//!
//! A chunk is **unmade** (no record), **stored** (a record, its cells not loaded, kept in it:
//! `world/turn/stored.rs`), or **loaded** (its cells in the level's grids)
//! ([`LevelState::residency`]).

use super::level::LevelState;
use super::terrain::Terrain;
use crate::chunk::Chunk;
use crate::content::{Content, LevelKind, LightId, RoomEffectId, Seals, StairsLink, TerrainId};
use crate::geom::Pos;
use crate::ident::{Ident, Name};
use crate::lang::Arg;
use crate::light::{Area, Light, LightCache};
use crate::temperature::Temperature;
use crate::time::GameTime;
use crate::world::Spawner;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What is per level today and per chunk in a world (§3.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkRecord {
    /// The id of the level it holds (`lytelscraef:2`, `local:14,27`, `ceaptun`); a dense level's
    /// own id. A town's outskirts carry the town's: the
    /// place, not the map. Interned (`ident.rs`), as every record is kept for the run.
    pub(crate) id: Ident,
    /// Its name as the game says it, a line of data by its key or a phrase
    /// ([`crate::content::Content::said_level_name`]): the status bar, a save's summary, where
    /// the player died. Interned (`ident.rs`), as the id is.
    pub(crate) name: Name,
    pub(crate) kind: LevelKind,
    /// Whether another storey stands over all of it ([`Content::is_under_a_storey`]).
    pub(crate) roofed: bool,
    /// Light everywhere on it.
    pub(crate) ambient: Light,
    /// A chunk's static lights by cell (`light/cache.rs`): placed by the level's legend, else its
    /// terrain's own; counted when the chunk is made and kept as its terrain changes, so light
    /// reads them per chunk and never walks the level. Empty on a dense level's record: the light
    /// cache gathers a dense level's statics itself.
    #[serde(with = "super::level::by_pos")]
    pub(crate) statics: BTreeMap<Pos, LightId>,
    /// Its floor, the ground of every other feature and door on it; `None`: each feature's own
    /// default (`TerrainDef::ground`).
    pub(crate) floor: Option<TerrainId>,
    /// Its seal gates and seal-stones, by cell (`world/fixtures/seal.rs`): each gate's mark and
    /// inner side, each stone's mark and whether it was struck. Ground truth; the player sees a
    /// gate's and a stone's sign ([`crate::perception`]). Boxed, `None` where there are none (most
    /// places), and saved as the `Seals` it stands for, empty for `None`
    /// ([`ChunkRecord::seals`] reads it, [`ChunkRecord::seals_mut`] changes it).
    #[serde(with = "boxed_seals")]
    pub(crate) seals: Option<Box<Seals>>,
    /// Whether every teleport that starts or would end here fails (`world/fixtures/seal.rs`).
    pub(crate) no_teleport: bool,
    /// The item level of its loot, as it was made: a Pit's went by the player's level then
    /// ([`crate::content::Content::item_level`]).
    pub(crate) item_level: u8,
    /// How strongly its ground's colours vary, in hundredths (`LevelTemplate::ground_noise_pct`):
    /// presentation only, no rule reads it.
    pub(crate) ground_noise_pct: u16,
    /// The effect that covers all of it, if one does (a level file's `effect`, or a generated
    /// level's rare draw).
    pub(crate) pervading: Option<RoomEffectId>,
    /// The temperature here, underground: fixed. `None` under the open sky, where it follows
    /// the month, the time of day, and the weather ([`crate::temperature`]).
    pub(crate) temperature: Option<Temperature>,
    /// When its ice was last brought up to date: a tick of the clock ([`crate::ice::TICK`]).
    pub(crate) ice_until: GameTime,
    /// What comes to it over time (`world/creatures/spawn.rs`), with its walkable cells counted:
    /// only where a danger rule is. Boxed: no square of the surface has one, and it is most of a
    /// record's size.
    pub(crate) spawner: Option<Box<Spawner>>,
    pub(crate) stairs: Vec<StairsLink>,
    /// When it froze, while it is out of focus (§5.3); `None` while it runs, and always on a
    /// dense level.
    pub(crate) frozen_at: Option<GameTime>,
    /// Its cells and layers while it is stored (`world/turn/stored.rs`): made, its cells out of
    /// the level's grids. `None` while it is loaded, and always on a dense level.
    pub(crate) stored: Option<Box<super::stored::Stored>>,
}

/// A level's own record, closed to all but this file, so that a rule cannot ask the level where it
/// means the place: a rule asks [`LevelState::record_at`], or a question of the whole level by
/// its name ([`LevelState::kind`], [`LevelState::records`], ...).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OwnRecord(ChunkRecord);

/// No seals: what a record without its box reads.
static NO_SEALS: Seals = Seals {
    gates: BTreeMap::new(),
    stones: BTreeMap::new(),
};

impl ChunkRecord {
    /// Its seals, none where it has no box.
    pub(crate) fn seals(&self) -> &Seals {
        self.seals.as_deref().unwrap_or(&NO_SEALS)
    }

    /// Its seals to change, boxed if it had none.
    pub(crate) fn seals_mut(&mut self) -> &mut Seals {
        self.seals.get_or_insert_with(Box::default)
    }
}

/// `seals` boxed: `None` for none, made from a `Seals` and saved as one, so the bytes are what an
/// unboxed `Seals` wrote.
pub(crate) fn box_seals(seals: Seals) -> Option<Box<Seals>> {
    (!seals.is_empty()).then(|| Box::new(seals))
}

mod boxed_seals {
    use super::{NO_SEALS, Seals};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(super) fn serialize<S: Serializer>(
        seals: &Option<Box<Seals>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        seals.as_deref().unwrap_or(&NO_SEALS).serialize(s)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Box<Seals>>, D::Error> {
        Seals::deserialize(d).map(super::box_seals)
    }
}

/// Where a chunk of a level is (§3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Residency {
    /// Never made: its terrain is a pure function of the seed and its place.
    Unmade,
    /// Made, its cells not in memory.
    Stored,
    /// Its cells in the level's grids: in focus or frozen.
    Loaded,
}

impl LevelState {
    pub fn id(&self) -> &Ident {
        &self.record.0.id
    }

    pub fn name(&self) -> &Arg {
        &self.record.0.name
    }

    pub fn kind(&self) -> LevelKind {
        self.record.0.kind
    }

    /// How strongly its ground's colours vary, in hundredths: one look over the whole level.
    pub(crate) fn ground_noise_pct(&self) -> u16 {
        self.record.0.ground_noise_pct
    }

    /// The records of the whole level: its own, and on a world-sized one its chunks', the stored
    /// ones' too.
    pub(crate) fn records(&self) -> impl Iterator<Item = &ChunkRecord> {
        std::iter::once(&self.record.0).chain(self.chunks.values())
    }

    /// The record of the place `p` is in: a dense level's own; on a chunked level, the record of
    /// the chunk at `p` (`Chunk::of`), or the level's own where that chunk is not made. A dense
    /// level reads one field: the chunked work is out of line.
    #[inline]
    pub fn record_at(&self, p: Pos) -> &ChunkRecord {
        if self.chunks.is_empty() {
            &self.record.0
        } else {
            self.chunk_record_at(p)
        }
    }

    /// Whether a place of the level is `such`, of a chunked one's those loaded (`within` an area of
    /// whole chunks, if given): asked once before a question of each cell in sight or each actor
    /// in focus that is seldom so.
    pub(crate) fn any_place(
        &self,
        within: Option<Area>,
        such: impl Fn(&ChunkRecord) -> bool,
    ) -> bool {
        match self.chunks.is_empty() {
            true => such(&self.record.0),
            false => (self.terrain.loaded())
                .filter(|c| within.is_none_or(|a| a.contains(c.origin())))
                .filter_map(|c| self.chunks.get(&c))
                .any(such),
        }
    }

    /// [`LevelState::record_at`], to change.
    #[inline]
    pub(crate) fn record_at_mut(&mut self, p: Pos) -> &mut ChunkRecord {
        if self.chunks.is_empty() {
            &mut self.record.0
        } else {
            self.chunk_record_at_mut(p)
        }
    }

    #[cold]
    #[inline(never)]
    fn chunk_record_at(&self, p: Pos) -> &ChunkRecord {
        self.chunks.get(&Chunk::of(p)).unwrap_or(&self.record.0)
    }

    #[cold]
    #[inline(never)]
    fn chunk_record_at_mut(&mut self, p: Pos) -> &mut ChunkRecord {
        match self.chunks.get_mut(&Chunk::of(p)) {
            Some(record) => record,
            None => &mut self.record.0,
        }
    }

    /// Changes the terrain of `cells` with all its upkeep, the one write of terrain on a level
    /// made, any level: the walkable count ([`Spawner::walkable`]), the ground (`crate::ground`),
    /// what lies only on a door or a chest or in a wall, a statue's hold, and the light cached.
    /// A cell off the level or not loaded is left. Whether sight changed.
    pub(crate) fn set_terrain(
        &mut self,
        (content, lights): (&Content, &mut LightCache),
        cells: impl IntoIterator<Item = (Pos, TerrainId)>,
    ) -> bool {
        let mut sight = false;
        for (p, terrain) in cells {
            let Some(was) = self.terrain.change(p, terrain) else {
                continue;
            };
            let (old, new) = (content.terrain(was), content.terrain(terrain));
            let (chunks, record) = (&self.chunks, &self.record.0);
            let floor = || chunks.get(&Chunk::of(p)).unwrap_or(record).floor;
            let ground = (&mut self.ground, floor);
            crate::ground::keep(content, ground, p, (was, terrain));
            if old.walkable != new.walkable {
                self.recount(content, p, new.walkable);
            }
            if !new.is_closed_door() && !new.is_shut_chest() {
                self.locks.remove(&p);
            }
            if !new.is_closed_door() {
                self.wedged.remove(&p);
            }
            if old.is_door() && !new.is_door() {
                self.traps.remove(&p);
            }
            if old.is_shut_chest() && !new.is_shut_chest() {
                self.traps.remove(&p);
                self.trap_memory.remove(&p);
            }
            self.secrets.remove(&p);
            self.hollows.remove(&p);
            // A statue that is no more spills what it held, under what lies there (`statue.rs`).
            if new.statue.is_none()
                && let Some(statue) = self.statues.remove(&p)
            {
                let mut pile = statue.holds;
                crate::object::add_to_pile(&mut pile, self.objects_at(p), content);
                self.set_pile(p, pile);
            }
            // A mask depends only on what is opaque, a static light on the terrain's own.
            if old.transparent != new.transparent || old.light != new.light {
                sight |= old.transparent != new.transparent;
                lights.terrain_changed(self, content, p);
            }
        }
        sight
    }

    /// A cell at `p` became walkable or stopped being: its record's count follows, if it is one of
    /// those counted.
    fn recount(&mut self, content: &Content, p: Pos, walkable: bool) {
        let record = self.record_at(p);
        let place = (self.id().as_str(), record.id.as_str());
        if record.spawner.is_none() || !self.comes_to(content, place, p) {
            return;
        }
        if let Some(spawner) = self.record_at_mut(p).spawner.as_mut() {
            spawner.walkable = match walkable {
                true => spawner.walkable.saturating_add(1),
                false => spawner.walkable.saturating_sub(1),
            };
        }
    }

    /// Where chunk `c` of this level is: a dense level is not cut into chunks, so each of its
    /// chunks is unmade.
    pub fn residency(&self, c: Chunk) -> Residency {
        if self.terrain.is_loaded(c) {
            Residency::Loaded
        } else if self.chunks.contains_key(&c) {
            Residency::Stored
        } else {
            Residency::Unmade
        }
    }
}

impl LevelState {
    /// A level of `terrain` with `record` and no chunk made: everything on it empty.
    pub(crate) fn empty(record: ChunkRecord, terrain: Terrain) -> Self {
        Self {
            record: OwnRecord(record),
            chunks: BTreeMap::new(),
            anchor: None,
            terrain,
            ground: Default::default(),
            ground_memory: Default::default(),
            start: Default::default(),
            lights: Default::default(),
            altars: Default::default(),
            flow: Default::default(),
            objects: Default::default(),
            object_memory: Default::default(),
            fires: Default::default(),
            flashes: Default::default(),
            locks: Default::default(),
            wedged: Default::default(),
            chests: Default::default(),
            statues: Default::default(),
            graves: Default::default(),
            buried: Default::default(),
            secrets: Default::default(),
            hidden: Default::default(),
            places: Default::default(),
            hollows: Default::default(),
            blood: Default::default(),
            blood_memory: Default::default(),
            scorch: Default::default(),
            scorch_memory: Default::default(),
            dug: Default::default(),
            rooms: Default::default(),
            room_index: Default::default(),
            risings: Default::default(),
            zones: Default::default(),
            zone_memory: Default::default(),
            webs: Default::default(),
            burning: Default::default(),
            catching: Default::default(),
            burn_due: Default::default(),
            traps: Default::default(),
            trap_memory: Default::default(),
            ice: Default::default(),
            snow_marks: Default::default(),
            shops: Default::default(),
            below: Default::default(),
            storey: Default::default(),
            caves: Default::default(),
        }
    }

    /// Makes chunk `c` of a world-sized level and loads it: its `record`, its `terrain`
    /// (row-major), and nothing remembered of it.
    pub(crate) fn load_chunk(&mut self, c: Chunk, record: ChunkRecord, terrain: Vec<TerrainId>) {
        self.terrain.load_made(c, terrain);
        self.chunks.insert(c, record);
    }
}

#[cfg(test)]
impl LevelState {
    /// Unloads chunk `c` of a world-sized level: its record stays (stored).
    pub(crate) fn unload_chunk(&mut self, c: Chunk) {
        self.terrain.unload(c);
    }
}
