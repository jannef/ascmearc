//! The surface, `world:0` (`docs/design/continuous-world.md` §5.1, §8.3, §13 O10a and "Going
//! live"): a world-sized level the size of its campaign's overworld map, a chunk to each square.
//! Only the `walk` dev scenario plays it yet; the campaign keeps today's overworld until the walk
//! goes live (O17b).
//!
//! **Loading**: on arrival and each time the anchor moves (`world/turn/anchor.rs`), every unmade
//! land square of the anchor's focus (its 3 × 3) is made at once ([`World::load_around`]). Those
//! of the frozen ring around it (the 16 around focus) wait: right after each player action, the
//! first of them still unmade, in world-coordinate order, is made ([`World::commit_queued`]),
//! frozen from then on, as all of the ring is (`world/turn/freeze.rs`), so
//! an action makes one square at the most but on an arrival (`docs/design/continuous-world.md`
//! §8.3: the player is 159 actions from reading a square of the ring, and a move leaves 9 of
//! them unmade at the most). The queue is the state as it stands, the anchor and the chunks
//! made: a square that leaves the 5 × 5 before its turn is no longer queued (made when it comes
//! back), and a save goes on as the run would. Natively, a worker thread makes the queued
//! squares' terrain ahead, and those a move of the anchor would queue next, so the action that
//! commits a square only draws its contents (`worker.rs`, [`World::ask_ahead`]); and the bases
//! of the stored squares that move would load back, when the cache no longer keeps them. A
//! square of the map's own ([`Content::surface_square`]: its land, a lake's or a river's fill, a
//! mountain's rock chunk, §9.2) is made at 120 × 120 by the square generator
//! ([`crate::mapgen::square_terrain`]), its contents drawn as it is committed, from the run as it
//! stands ([`World::as_now`], the [`crate::mapgen::Visit`]), its actors numbered from the next
//! id, and the whole stamped at its chunk's origin (`world/turn/stamp.rs`) under its own record
//! (its static lights and its spawner's walkable cells counted; a fill or rock named as the map
//! names its square, the rock's record underground). Crossings, location squares, and the
//! stamped levels stay unmade (solid, §6.2) until O15 and O16, and are never queued. A made
//! square the anchor leaves outside the 5 × 5 is stored, and loaded back when it comes into it
//! again (`evict.rs`).

use super::travel::{made_level, make_creatures};
use crate::chunk::{CHUNK, Chunk};
use crate::content::{Content, LevelKind, SURFACE};
use crate::geom::Pos;
use crate::ident::{Ident, Name};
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
        id: Ident::new(SURFACE),
        name: Name::new(
            (content.said_level_name(campaign, &map.id))
                .unwrap_or_else(|| Phrase::literal(&map.name).into()),
        ),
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
        self.ask_ahead(SURFACE, at);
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

    /// Asks the worker (`worker.rs`) for the terrain of the squares the next actions on
    /// world-sized level `id` commit, the player in chunk `p`: the queue, first first, then
    /// those a move of the anchor to `p` would make or load back (the player is 21 actions from
    /// that move at the least): the unmade ones, and the stored ones whose base the cache no
    /// longer keeps (`evict.rs`), in world-coordinate order. Asked again only when the anchor,
    /// `p`, or the chunks made change (the cache changes only as the anchor moves).
    pub(in crate::world) fn ask_ahead(&mut self, id: &str, p: Chunk) {
        let Some(level) = self.state.levels.get(id) else {
            return;
        };
        let Some(a) = level.anchor else {
            return;
        };
        if !self.worker.moved((id, a, p, level.chunks.len())) {
            return;
        }
        let mut wanted = self.unmade_squares(id, false);
        if p != a {
            let near = |c: Chunk| (c.x - a.x).abs() <= RING && (c.y - a.y).abs() <= RING;
            let cache = &self.chunk_cache;
            wanted.extend(self.squares_in(id, p, |c, made| {
                !near(c)
                    && match made {
                        Residency::Unmade => true,
                        Residency::Stored => !cache.keeps_evicted((id, c)),
                        Residency::Loaded => false,
                    }
            }));
        }
        let (campaign, seed) = (&self.state.campaign, self.state.seed);
        let keys = (wanted.into_iter())
            .filter_map(|c| self.content.surface_square(campaign, c))
            .map(|square| (campaign.clone(), seed, square))
            .collect();
        self.worker.ask(&self.content, keys);
    }

    /// The unmade land squares around world-sized level `id`'s anchor, in world-coordinate order:
    /// of its focus, or of the ring around it.
    fn unmade_squares(&self, id: &str, focus: bool) -> Vec<Chunk> {
        let Some(a) = self.state.levels.get(id).and_then(|level| level.anchor) else {
            return Vec::new();
        };
        let in_focus = |c: Chunk| (c.x - a.x).abs() <= 1 && (c.y - a.y).abs() <= 1;
        self.unmade_in(id, a, |c| in_focus(c) == focus)
    }

    /// The unmade land squares of world-sized level `id` in the 5 × 5 around chunk `a` that
    /// `keep` keeps, in world-coordinate order.
    fn unmade_in(&self, id: &str, a: Chunk, keep: impl Fn(Chunk) -> bool) -> Vec<Chunk> {
        self.squares_in(id, a, |c, made| made == Residency::Unmade && keep(c))
    }

    /// The land squares of world-sized level `id` in the 5 × 5 around chunk `a` that `keep`
    /// keeps, given where each is, in world-coordinate order.
    fn squares_in(
        &self,
        id: &str,
        a: Chunk,
        keep: impl Fn(Chunk, Residency) -> bool,
    ) -> Vec<Chunk> {
        let Some(level) = self.state.levels.get(id) else {
            return Vec::new();
        };
        let (wide, high) = (level.width() / CHUNK, level.height() / CHUNK);
        (a.y - RING..=a.y + RING)
            .flat_map(|y| (a.x - RING..=a.x + RING).map(move |x| Chunk::new(x, y)))
            .filter(|c| (0..wide).contains(&c.x) && (0..high).contains(&c.y))
            .filter(|&c| keep(c, level.residency(c)))
            .filter(|&c| {
                (self.content)
                    .surface_square(&self.state.campaign, c)
                    .is_some()
            })
            .collect()
    }

    /// Makes the square chunk `c` of the surface holds, if it holds one the walk makes, and stamps
    /// it into world-sized level `on` (module docs). Returns its start, moved to the chunk (a fill
    /// or rock has none).
    fn make_square(&mut self, on: &str, c: Chunk) -> Option<Pos> {
        let content = self.content.clone();
        let id = content.surface_square(&self.state.campaign, c)?;
        let at = (self.state.campaign.as_str(), self.state.seed);
        // Made ahead by the worker, or now (`worker.rs`): the same terrain either way.
        let key = (at.0.to_owned(), at.1, id.clone());
        let terrain = match self.worker.take(&key) {
            Some(made) => made,
            None => crate::mapgen::square_terrain(&content, at, &id, (CHUNK, CHUNK)).ok()?,
        };
        // Its base, kept while it is loaded: what storing it reads (`evict.rs`).
        let base = (on == SURFACE).then(|| terrain.template().terrain.cells().into());
        let template = self.as_now(&id, |visit| {
            crate::mapgen::contents(&content, terrain, visit)
        });
        let state = &mut self.state;
        let part = made_level(state, &content, &template);
        let by = c.origin();
        let mut record = part.record.clone();
        // A fill or rock is no local area: it goes by its map square's name.
        if content.local_area(&state.campaign, &id).is_none()
            && let Some(name) = content.square_name(&state.campaign, c)
        {
            record.name = Name::new(name);
        }
        let statics = crate::light::statics_of(&part, &content);
        record.statics = statics
            .into_iter()
            .map(|(p, l)| (shifted(p, by), l))
            .collect();
        state.levels.get_mut(on)?.stamp(c, part, record);
        make_creatures(state, &content, (on, &template), by);
        self.chunk_cache.loaded((on, c), base);
        // Its water as the weather left it (`ice_curve.rs`).
        self.ice_as_weather_left_it(on, c);
        // A square of the ring is out of focus: frozen from the moment it is made
        // (`world/turn/freeze.rs`).
        let anchor = self.state.levels.get(on).and_then(|l| l.anchor);
        if anchor.is_some_and(|a| (c.x - a.x).abs() > 1 || (c.y - a.y).abs() > 1) {
            self.freeze_chunk(on, c);
        }
        template.player_start.map(|p| shifted(p, by))
    }
}
