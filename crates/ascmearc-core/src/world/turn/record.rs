//! The chunk record (`docs/design/continuous-world.md` §3.2): what a level knows of itself as a
//! whole, kept per chunk in a world-sized level. A dense level (every level today) has one
//! record, its own ([`LevelState::record`]); a chunked one has its own too, and one for each chunk
//! made ([`LevelState::chunks`]). A rule that asks which place a cell is reads the record at it
//! ([`LevelState::record_at`]): danger and spawning (S2); the ambient light, the sky and the
//! weather, the temperature and the ice, arrival lines, and reach and kill quests (S3, §13;
//! `docs/dev/overworld.md` "Chunks").
//!
//! A chunk is **unmade** (no record), **stored** (a record, its cells not loaded, kept in it:
//! `world/turn/stored.rs`), or **loaded** (its cells in the level's grids)
//! ([`LevelState::residency`]).

use super::level::LevelState;
use crate::chunk::Chunk;
use crate::content::{Content, LevelKind, LightId, RoomEffectId, Seals, StairsLink, TerrainId};
use crate::geom::Pos;
use crate::lang::Arg;
use crate::light::Light;
use crate::temperature::Temperature;
use crate::time::GameTime;
use crate::world::Spawner;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What is per level today and per chunk in a world (§3.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkRecord {
    /// The id of the level it holds (`lytelscraef:2`, `local:14,27`, `ceaptun`); a dense level's
    /// own id.
    pub(crate) id: String,
    /// Its name as the game says it, a line of data by its key or a phrase
    /// ([`crate::content::Content::said_level_name`]): the status bar, a save's summary, where
    /// the player died.
    pub(crate) name: Arg,
    pub(crate) kind: LevelKind,
    /// Light everywhere on it.
    pub(crate) ambient: Light,
    /// A chunk's static lights by cell (`light/cache.rs`): placed by the level's legend, else its
    /// terrain's own; counted when the chunk is made and kept as its terrain changes, so light
    /// reads them per chunk and never walks the level. Empty on a dense level's record: the light
    /// cache gathers a dense level's statics itself.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        with = "super::level::by_pos"
    )]
    pub(crate) statics: BTreeMap<Pos, LightId>,
    /// Its floor, the ground of every other feature and door on it; `None`: each feature's own
    /// default (`TerrainDef::ground`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) floor: Option<TerrainId>,
    /// Its seal gates and seal-stones, by cell (`world/fixtures/seal.rs`): each gate's mark and
    /// inner side, each stone's mark and whether it was struck. Ground truth; the player sees a
    /// gate's and a stone's sign ([`crate::perception`]).
    #[serde(default, skip_serializing_if = "Seals::is_empty")]
    pub(crate) seals: Seals,
    /// Whether every teleport that starts or would end here fails (`world/fixtures/seal.rs`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) no_teleport: bool,
    /// The effect that covers all of it, if one does (a level file's `effect`, or a generated
    /// level's rare draw).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pervading: Option<RoomEffectId>,
    /// The temperature here, underground: fixed. `None` under the open sky, where it follows
    /// the month, the time of day, and the weather ([`crate::temperature`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) temperature: Option<Temperature>,
    /// When its ice was last brought up to date: a tick of the clock ([`crate::ice::TICK`]).
    pub(crate) ice_until: GameTime,
    /// What comes to it over time (`world/creatures/spawn.rs`), with its walkable cells counted:
    /// only where a danger rule is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) spawner: Option<Spawner>,
    pub(crate) stairs: Vec<StairsLink>,
    /// When it froze, while it is out of focus (§5.3); `None` while it runs, and always on a
    /// dense level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) frozen_at: Option<GameTime>,
    /// Its cells and layers while it is stored (`world/turn/stored.rs`): made, its cells out of
    /// the level's grids. `None` while it is loaded, and always on a dense level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stored: Option<Box<super::stored::Stored>>,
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
    /// The record of the place `p` is in: a dense level's own; on a chunked level, the record of
    /// the chunk at `p` (`Chunk::of`), or the level's own where that chunk is not made. A dense
    /// level reads one field: the chunked work is out of line.
    #[inline]
    pub fn record_at(&self, p: Pos) -> &ChunkRecord {
        if self.chunks.is_empty() {
            &self.record
        } else {
            self.chunk_record_at(p)
        }
    }

    /// [`LevelState::record_at`], to change.
    #[inline]
    pub(crate) fn record_at_mut(&mut self, p: Pos) -> &mut ChunkRecord {
        if self.chunks.is_empty() {
            &mut self.record
        } else {
            self.chunk_record_at_mut(p)
        }
    }

    #[cold]
    #[inline(never)]
    fn chunk_record_at(&self, p: Pos) -> &ChunkRecord {
        self.chunks.get(&Chunk::of(p)).unwrap_or(&self.record)
    }

    #[cold]
    #[inline(never)]
    fn chunk_record_at_mut(&mut self, p: Pos) -> &mut ChunkRecord {
        match self.chunks.get_mut(&Chunk::of(p)) {
            Some(record) => record,
            None => &mut self.record,
        }
    }

    /// Puts `terrain` at `p`, keeping the walkable-cell count of the record there
    /// ([`Spawner::walkable`]) as it was counted; `false` (and nothing done) where `p` is off the
    /// level or its chunk is not loaded. Every change of terrain after a level is made comes here
    /// or through [`crate::world::World::set_terrain`], which does: a cell the player has seen
    /// keeps what they remembered there first (`memory.rs`, the one rule).
    pub(crate) fn put_terrain(&mut self, content: &Content, p: Pos, terrain: TerrainId) -> bool {
        let Some(&was) = self.terrain.get(p) else {
            return false;
        };
        self.outdate(p, was, terrain);
        self.terrain.set(p, terrain);
        let walkable = content.terrain(terrain).walkable;
        if content.terrain(was).walkable != walkable {
            self.recount(p, walkable);
        }
        true
    }

    /// A cell at `p` became walkable or stopped being: its record's count follows.
    fn recount(&mut self, p: Pos, walkable: bool) {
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
    /// A world-sized level of `width × height` cells (whole chunks) with its own `record` and
    /// no chunk made: everything on it empty.
    pub(crate) fn world(record: ChunkRecord, width: i32, height: i32) -> Self {
        Self {
            record,
            chunks: BTreeMap::new(),
            anchor: None,
            terrain: crate::level_grid::LevelGrid::chunked(width, height),
            seen: crate::seen::Seen::chunked(width, height),
            outdated: Default::default(),
            ground: Default::default(),
            ground_memory: Default::default(),
            start: Default::default(),
            exit: Default::default(),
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
            shops: Default::default(),
            below: Default::default(),
            storey: Default::default(),
        }
    }

    /// Makes chunk `c` of a world-sized level and loads it: its `record`, its `terrain`
    /// (row-major), and nothing remembered of it.
    pub(crate) fn load_chunk(&mut self, c: Chunk, record: ChunkRecord, terrain: Vec<TerrainId>) {
        self.terrain.load(c, terrain);
        (self.seen).load(c, vec![0; crate::seen::CHUNK_WORDS]);
        self.chunks.insert(c, record);
    }
}

#[cfg(test)]
impl LevelState {
    /// Unloads chunk `c` of a world-sized level: its record stays (stored).
    pub(crate) fn unload_chunk(&mut self, c: Chunk) {
        self.terrain.unload(c);
        self.seen.unload(c);
    }
}
