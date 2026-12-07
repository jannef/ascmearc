//! The surface, `world:0` (`docs/design/continuous-world.md` §5.1, §8.3, §13 O10a and "Going
//! live"): a world-sized level the size of its campaign's overworld map, a chunk to each square.
//! Only the `walk` dev scenario plays it yet; the campaign keeps today's overworld until the walk
//! goes live (O17b).
//!
//! **Loading**: on arrival and each time the anchor moves (`world/turn/anchor.rs`), every unmade
//! land square of the anchor's focus (its 3 × 3) is made at once ([`World::load_around`]). Those
//! of the frozen ring around it (the 16 around focus) wait: right after each player action, the
//! first of them still unmade, in world-coordinate order, is made ([`World::commit_queued`]), so
//! an action makes one square at the most but on an arrival (`docs/design/continuous-world.md`
//! §8.3: the player is 159 actions from reading a square of the ring, and a move leaves 9 of
//! them unmade at the most). The queue is the state as it stands, the anchor and the chunks
//! made: a square that leaves the 5 × 5 before its turn is no longer queued (made when it comes
//! back), and a save goes on as the run would. A
//! land square ([`Content::surface_square`]) is made at 120 × 120 by the square
//! generator ([`crate::mapgen::square_terrain`]), its contents drawn as it is committed, from the
//! run as it stands ([`World::as_now`], the [`crate::mapgen::Visit`]), its actors numbered from
//! the next id, and the whole stamped at its chunk's origin (`world/turn/stamp.rs`) under its own
//! record (its static lights and its spawner's walkable cells counted). Water, rock, location
//! squares, and the stamped levels stay unmade (solid, §6.2) until O14 and O16, and are never
//! queued. A made square the anchor leaves outside the 5 × 5 is stored, and loaded back when it
//! comes into it again (`evict.rs`).

use super::travel::{made_level, make_creatures};
use crate::chunk::{CHUNK, Chunk};
use crate::content::{Content, LevelKind, SURFACE};
use crate::geom::Pos;
use crate::lang::Phrase;
use crate::light::{Light, RING};
use crate::time::GameTime;
use crate::world::turn::record::Residency;
use crate::world::turn::stamp::shifted;
use crate::world::{ChunkRecord, LevelState, World, WorldError};
use std::collections::BTreeMap;

/// The surface of campaign `campaign` at `now`, nothing of it made: as large as its overworld
/// map in chunks, under a record of its own named as the map is (its chunks' records name their
/// squares). `None` for a campaign with no overworld.
pub(in crate::world) fn surface(
    content: &Content,
    (campaign, now): (&str, GameTime),
) -> Option<LevelState> {
    let map = content.overworld_of(campaign)?;
    let record = ChunkRecord {
        id: SURFACE.to_owned(),
        name: (content.said_level_name(campaign, &map.id))
            .unwrap_or_else(|| Phrase::literal(&map.name).into()),
        kind: LevelKind::Outdoor,
        ambient: Light::DARK,
        statics: BTreeMap::new(),
        floor: None,
        seals: Default::default(),
        no_teleport: false,
        pervading: None,
        temperature: None,
        ice_until: crate::ice::tick_floor(now),
        spawner: None,
        stairs: Vec::new(),
        frozen_at: None,
        stored: None,
    };
    let (width, height) = (map.terrain.width() * CHUNK, map.terrain.height() * CHUNK);
    Some(LevelState::world(record, width, height))
}

impl World {
    /// The run's start on the surface, the current level: anchored at the square of its map's
    /// player start, the 5 × 5 around it made, and the player on that square's start. Refused
    /// when that square is no land the walk makes.
    pub(in crate::world) fn arrive_on_surface(&mut self) -> Result<(), WorldError> {
        let campaign = self.state.campaign.clone();
        let start = (self.content.overworld_of(&campaign)).and_then(|map| map.player_start);
        let Some(at) = start.map(|p| Chunk::new(p.x, p.y)) else {
            return Err(WorldError::NoPlayerStart(SURFACE.to_owned()));
        };
        self.state.current_mut().anchor = Some(at);
        let starts = self.load_around(SURFACE);
        let Some(&cell) = starts.get(&at) else {
            return Err(WorldError::NoPlayerStart(SURFACE.to_owned()));
        };
        let me = self.state.player;
        self.state.actors.set_pos(me, cell);
        // What they see there, remembered, as a run's start is (`World::assemble`).
        let seen =
            crate::perception::Perception::compute(&self.state, &self.content, &mut self.lights);
        seen.remember_in(&mut self.state, &self.content);
        *self.perception = seen;
        Ok(())
    }

    /// Makes every unmade land square of world-sized level `id`'s focus, in world-coordinate
    /// order (module docs). Returns where each square made puts a player who arrives in it (its
    /// generator's start), by chunk.
    pub(in crate::world) fn load_around(&mut self, id: &str) -> BTreeMap<Chunk, Pos> {
        let mut starts = BTreeMap::new();
        for c in self.unmade_squares(id, true) {
            if let Some(start) = self.make_square(id, c) {
                starts.insert(c, start);
            }
        }
        starts
    }

    /// Makes the first unmade land square of world-sized level `id`'s ring, if it has one: one
    /// square an action (module docs).
    pub(in crate::world) fn commit_queued(&mut self, id: &str) {
        if let Some(&c) = self.unmade_squares(id, false).first() {
            self.make_square(id, c);
        }
    }

    /// The unmade land squares around world-sized level `id`'s anchor, in world-coordinate order:
    /// of its focus, or of the ring around it.
    fn unmade_squares(&self, id: &str, focus: bool) -> Vec<Chunk> {
        let Some(level) = self.state.levels.get(id) else {
            return Vec::new();
        };
        let Some(a) = level.anchor else {
            return Vec::new();
        };
        let (wide, high) = (level.width() / CHUNK, level.height() / CHUNK);
        (a.y - RING..=a.y + RING)
            .flat_map(|y| (a.x - RING..=a.x + RING).map(move |x| Chunk::new(x, y)))
            .filter(|c| ((c.x - a.x).abs() <= 1 && (c.y - a.y).abs() <= 1) == focus)
            .filter(|c| (0..wide).contains(&c.x) && (0..high).contains(&c.y))
            .filter(|&c| level.residency(c) == Residency::Unmade)
            .filter(|&c| {
                (self.content)
                    .surface_square(&self.state.campaign, c)
                    .is_some()
            })
            .collect()
    }

    /// Makes the land square chunk `c` of the surface holds, if it holds one, and stamps it into
    /// world-sized level `on` (module docs). Returns its start, moved to the chunk.
    fn make_square(&mut self, on: &str, c: Chunk) -> Option<Pos> {
        let content = self.content.clone();
        let id = content.surface_square(&self.state.campaign, c)?;
        let at = (self.state.campaign.as_str(), self.state.seed);
        let terrain = crate::mapgen::square_terrain(&content, at, &id, (CHUNK, CHUNK)).ok()?;
        // Its base, kept while it is loaded: what storing it reads (`evict.rs`).
        let base = (on == SURFACE).then(|| terrain.template().terrain.cells().into());
        let template = self.as_now(&id, |visit| {
            crate::mapgen::contents(&content, terrain, visit)
        });
        let state = &mut self.state;
        let mut part = made_level(state, &content, &template);
        state.pre_roll_made(&content, &mut part);
        let by = c.origin();
        let mut record = part.record.clone();
        let statics = crate::light::statics_of(&part, &content);
        record.statics = statics
            .into_iter()
            .map(|(p, l)| (shifted(p, by), l))
            .collect();
        state.levels.get_mut(on)?.stamp(c, part, record);
        make_creatures(state, &content, (on, &template), by);
        self.chunk_cache.loaded((on, c), base);
        template.player_start.map(|p| shifted(p, by))
    }
}
