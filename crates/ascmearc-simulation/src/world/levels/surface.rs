//! The surface, `world:0` (`docs/design/continuous-world.md` §5.1, §8.3, §13 O10a and "Going
//! live"): a world-sized level the size of its campaign's overworld map, a chunk to each square.
//! Every run of a campaign with a map comes down onto it from the map (`walk_map.rs`, O17b); a
//! scenario may start on it (`start_level = "world:0"`, the `walk` dev scenario).
//!
//! **Loading**: on arrival and each time the anchor moves (`world/turn/anchor.rs`), every unmade
//! land square of the anchor's focus (its 3 × 3) is made at once ([`World::load_around`]). Those
//! of the frozen ring around it (the 16 around focus) wait: right after each player action, the
//! first of them not loaded, in world-coordinate order, is made, or loaded back if it is stored
//! (`evict.rs`), whether or not the cache keeps its base ([`World::commit_queued`]). All of the
//! ring is frozen (`world/turn/freeze.rs`). So an action makes one square at the most but on an
//! arrival (`docs/design/continuous-world.md` §8.3: the player is 159 actions from reading a
//! square of the ring, and a move leaves 9 of them waiting at the most). The queue is the state as it stands, the anchor and the chunks
//! loaded: a square that leaves the 5 × 5 before its turn is no longer queued (made when it comes
//! back), and a save goes on as the run would. Natively, a worker thread makes the queued
//! squares' terrain ahead, and those a move of the anchor the player is heading for would queue
//! next, so the action that commits a square only draws its contents (`worker.rs`,
//! [`World::ask_ahead`]); and the bases of the squares that move would store or load back, when
//! the cache does not keep them. A
//! square of the map's own ([`Content::surface_square`]: its land, a lake's or a river's fill, a
//! mountain's rock chunk, §9.2) is made at 120 × 120 by the square generator
//! ([`crate::mapgen::square_terrain`], its streams read from the run's drainage, made once as
//! the world is made or loaded, `World::lay`), its contents drawn as it is committed, from the run as it
//! stands ([`World::as_now`], the [`crate::mapgen::Visit`]), its actors numbered from the next
//! id, and the whole stamped at its chunk's origin (`world/turn/stamp.rs`) under its own record
//! (its static lights and its spawner's walkable cells counted; a fill or rock named as the map
//! names its square, the rock's record underground). A location's square holds its entrance, over
//! the first floor's `<`, a hidden one's revealed as the square is made if it was before; a
//! hand-made level's square is the level, stamped centred with the land round it, under the level's own
//! record, its burial and statues laid and its servant and what a forgotten floor dropped placed as
//! a level's are when it is made, an escort waiting there as it comes into focus (§9.3, §9.4,
//! the design's O16; `mapgen/local/placed.rs`, [`level_at`]); its land alone while the level is one of its
//! own in the run (a dev scenario that starts on it). A town's outskirts (its houses in the squares
//! beside its own) are made as land with the houses sited
//! in them, under the town's id and name. A crossing is the river with the road across it,
//! the pass rock with a way cut through it (§9.2, O15), each named as the map names its square.
//! A made square the anchor leaves outside the 5 × 5 is
//! stored, and queued to be loaded back when it comes into it again (`evict.rs`).
//!
//! **The depths**, `world:2` and down ([`world_level`]), load the same way
//! ([`Content::world_square`]). A chunk no place owns is rock, its record `rock` as a mountain's is.
//! One a dungeon's floor or a hand-made level owns is that place, under its own record, with rock
//! round it in its chunk; its walls break to the map's edge and on into the rock. **The storeys**
//! of a tower, `world:-2` and up, are the same with open air for rock, and the air shows the land
//! under it, held while the player stands above it ([`World::hold_land`]). A floor over
//! several chunks (§3.4) is made whole, all of them in the action that needs the first
//! ([`World::make_square`]), each under a record of its own; the worker makes the floors the stairs
//! in focus lead to while the player is still on this one ([`World::ask_ahead`]).

use super::chunk_cache::Base;
use super::travel::{made_place, make_creatures};
use super::worker::Key;
use crate::chunk::{CHUNK, Chunk, chunks_of};
use crate::content::{
    AIR, Content, HiddenLocation, LevelKind, Placed, Placement, ROCK, SURFACE, world_depth,
};
use crate::geom::Pos;
use crate::ident::{Ident, Name};
use crate::lang::Phrase;
use crate::light::{Light, RING};
use crate::time::GameTime;
use crate::world::turn::anchor::focus_of;
use crate::world::turn::record::Residency;
use crate::world::turn::stamp::shifted;
use crate::world::{ChunkRecord, LevelState, Terrain, World, WorldError, WorldState};
use std::collections::BTreeMap;

/// What the open rock is called, or above the map the open air.
fn open_name(z: i32) -> Phrase {
    let terrain = if z < 0 { "air" } else { "void" };
    Phrase::id(format!("terrain:{terrain}"))
}

/// The level of campaign `campaign`'s world at depth `z` (0 its surface) at `now`, nothing of it
/// made: as large as its overworld map in chunks, under a record of its own, the surface's named as
/// the map is (its chunks' records name their squares). `None` for a campaign with no overworld.
pub(in crate::world) fn world_level(
    content: &Content,
    (campaign, z, now): (&str, i32, GameTime),
) -> Option<LevelState> {
    let map = content.overworld_of(campaign)?;
    let (kind, name, ground_noise_pct) = match z {
        0 => (
            LevelKind::Outdoor,
            (content.said_level_name(campaign, &map.id))
                .unwrap_or_else(|| Phrase::literal(&map.name).into()),
            map.ground_noise_pct,
        ),
        ..0 => (LevelKind::Outdoor, open_name(z).into(), 100),
        _ => (LevelKind::Dungeon, open_name(z).into(), 100),
    };
    let record = ChunkRecord {
        id: Ident::new(&format!("world:{z}")),
        name: Name::new(name),
        kind,
        roofed: false,
        ambient: Light::DARK,
        statics: BTreeMap::new(),
        floor: None,
        seals: Default::default(),
        no_teleport: false,
        item_level: 1,
        ground_noise_pct,
        pervading: None,
        temperature: None,
        ice_until: crate::ice::tick_floor(now),
        spawner: None,
        stairs: Vec::new(),
        frozen_at: None,
        stored: None,
    };
    let (width, height) = (map.terrain.width() * CHUNK, map.terrain.height() * CHUNK);
    let mut level = LevelState::empty(record, Terrain::world(width, height));
    if z < 0 {
        // Its air shows the land below.
        level.below = Some(Ident::new(SURFACE));
        level.storey = u8::try_from(-z / 2).unwrap_or(u8::MAX);
    }
    Some(level)
}

/// Where place `id` lies in the run, made: the level that holds it, and how it lies there. A
/// level of its own is itself; one stamped in its chunks is on the world's level at the
/// depth the plan gives it (`content/plan.rs`). **The one way from a place's id to its level**
/// (`docs/design/continuous-world.md` §10.1): `state.levels[id]` finds only a level of its own.
/// Cell `p` of the place's map is [`Placement::cell`] there, however many chunks the place covers:
/// they are all made together, so its first tells for them all.
pub(in crate::world) fn level_at(
    state: &WorldState,
    content: &Content,
    id: &str,
) -> Option<(String, Placement)> {
    if let Some(level) = state.levels.get(id) {
        let own = Placement::alone((level.width(), level.height()));
        return Some((id.to_owned(), own));
    }
    let place = *content.world_of(&state.campaign)?.place(id)?;
    let on = format!("world:{}", place.z);
    let made = state.levels.get(&on)?.chunks.get(&place.chunk())?;
    (made.id == id).then_some((on, place))
}

impl World {
    /// The run's start `id` in the world, on the current level: a place under the map, at its own
    /// start; or the surface, at the scenario's `start_place`, the first of its cells in the
    /// square that lays it (§9.6) or that square's start, else in the square of its map's player
    /// start, at that square's start; anchored there, the 5 × 5 around it made. Refused when there
    /// is no such cell.
    pub(in crate::world) fn arrive_in_world(
        &mut self,
        id: &str,
        place: Option<&str>,
    ) -> Result<(), WorldError> {
        let campaign = self.state.campaign.clone();
        let level = self.state.current_level.clone();
        let refused = || WorldError::NoPlayerStart(id.to_owned());
        let under = self.content.world_of(&campaign).and_then(|w| w.place(id));
        let under = under.map(|p| p.chunk());
        let at = match place {
            Some(name) => self.content.walk_place(&campaign, name),
            None if under.is_some() => under,
            None => (self.content.overworld_of(&campaign))
                .and_then(|map| map.player_start)
                .map(|p| Chunk::new(p.x, p.y)),
        };
        let at = at.ok_or_else(refused)?;
        self.state.current_mut().anchor = Some(at);
        // The player is not placed yet: asked from the middle, the ring alone.
        let o = at.origin();
        self.ask_ahead(&level, Pos::new(o.x + CHUNK / 2, o.y + CHUNK / 2));
        let starts = self.load_around(&level);
        let named = (self.state.current().places.iter())
            .find(|(p, named)| Chunk::of(**p) == at && Some(named.name.as_str()) == place)
            .map(|(p, _)| *p);
        let cell = named.or_else(|| starts.get(&at).copied());
        let cell = cell.ok_or_else(refused)?;
        let me = self.state.player;
        self.state.actors.set_pos(me, cell);
        if world_depth(&level).is_some_and(|z| z < 0) {
            self.hold_land(cell);
        }
        // What they see there, remembered, as a run's start is (`World::assemble`).
        let seen = self.computed_perception();
        seen.remember_in(&mut self.state, &self.content);
        *self.perception = seen;
        Ok(())
    }

    /// Makes every unmade land square of world-sized level `id`'s focus, in world-coordinate
    /// order (module docs). Returns where each square made puts a player who arrives in it (its
    /// generator's start), by chunk. The escorts waiting in the focus are made then
    /// (`escort_waits.rs`).
    pub(in crate::world) fn load_around(&mut self, id: &str) -> BTreeMap<Chunk, Pos> {
        let mut starts = BTreeMap::new();
        for c in self.squares_waiting(id, true) {
            if let Some(start) = self.make_square(id, c) {
                starts.insert(c, start);
            }
        }
        let content = self.content.clone();
        crate::world::people::escort_waits::place_waiting(&mut self.state, &content);
        starts
    }

    /// Makes the first land square of world-sized level `id`'s ring that is not loaded, or loads it
    /// back, if it has one: one square an action (module docs).
    pub(in crate::world) fn commit_queued(&mut self, id: &str) {
        if let Some(&c) = self.squares_waiting(id, false).first()
            && !self.load_stored(id, c)
        {
            self.make_square(id, c);
        }
    }

    /// Asks the worker (`worker.rs`) for the terrain of the squares the next actions on
    /// world-sized level `id` commit, the player at cell `at`: the queue, first first, then those
    /// each move of the anchor the player is heading for would make or load back ([`moves_near`]:
    /// across each edge of the anchor's square they are within [`ASK`] cells of): the loaded ones
    /// it would store whose base the cache lacks, as after loading a save (`evict.rs`), then the
    /// unmade ones, and the stored ones whose base the cache no longer keeps, each in
    /// world-coordinate order, none twice. Asked again only when the anchor, those moves, or
    /// the chunks made change (the cache changes only as the anchor moves). What is asked for is
    /// all the worker makes: a new ask replaces the last, so a player turning back and forth
    /// never piles up work. Last come the places at other depths that the stairs in focus lead to;
    /// one the player has come to since is kept for its focus, made next.
    pub(in crate::world) fn ask_ahead(&mut self, id: &str, at: Pos) {
        let Some(level) = self.state.levels.get(id) else {
            return;
        };
        let Some(a) = level.anchor else {
            return;
        };
        let moves = moves_near(a, at);
        if !self.worker.moved((id, a, &moves, level.chunks.len())) {
            return;
        }
        let near = |a: Chunk, c: Chunk| (c.x - a.x).abs() <= RING && (c.y - a.y).abs() <= RING;
        let cache = &self.chunk_cache;
        let mut wanted = self.squares_waiting(id, false);
        wanted.retain(|&c| !cache.keeps_evicted((id, c)));
        for &to in &moves {
            let leaving = self.squares_in(id, a, |c, made| {
                !near(to, c) && made == Residency::Loaded && cache.of_loaded((id, c)).is_none()
            });
            let coming = self.squares_in(id, to, |c, made| {
                !near(a, c) && made != Residency::Loaded && !cache.keeps_evicted((id, c))
            });
            for c in leaving.into_iter().chain(coming) {
                if !wanted.contains(&c) {
                    wanted.push(c);
                }
            }
        }
        let (Some(lay), Some(z)) = (&self.lay, world_depth(id)) else {
            return;
        };
        let (campaign, seed) = (&self.state.campaign, self.state.seed);
        let key = |square: String| (campaign.clone(), seed, square);
        let of_chunk = |c: Chunk| Some(key(self.content.world_square(campaign, (c, z))?));
        let focus = self.squares_waiting(id, true).into_iter();
        let made = (focus.filter_map(of_chunk)).filter(|key| self.worker.has(key));
        let next = self.floors_next((level, z)).into_iter().map(key);
        let mut keys: Vec<Key> = Vec::new();
        // A place over several chunks once.
        for key in made
            .chain(wanted.into_iter().filter_map(of_chunk))
            .chain(next)
        {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        self.worker.ask((&self.content, lay), keys);
    }

    /// The places under or above the map, at other depths, that the stairs in focus on `level`, at
    /// depth `z`, lead to and that an arrival would generate.
    fn floors_next(&self, (level, z): (&LevelState, i32)) -> Vec<String> {
        let world = self.content.world_of(&self.state.campaign);
        let (Some(world), Some(a)) = (world, level.anchor) else {
            return Vec::new();
        };
        let unkept = |place: &Placement| {
            let on = format!("world:{}", place.z);
            let there = self.state.levels.get(&on);
            place.z != 0
                && place.z != z
                && chunks_of(place.cells).any(|c| {
                    match there.map_or(Residency::Unmade, |l| l.residency(c)) {
                        Residency::Unmade => true,
                        Residency::Stored => !self.chunk_cache.keeps_evicted((&on, c)),
                        Residency::Loaded => false,
                    }
                })
        };
        (focus_of(a).filter_map(|c| level.chunks.get(&c)))
            .flat_map(|record| &record.stairs)
            .filter_map(|link| link.to.as_deref())
            .filter(|to| world.place(to).is_some_and(unkept))
            .map(str::to_owned)
            .collect()
    }

    /// The top-left chunk of what chunk `c` holds, by its key `id` ([`Content::world_square`]).
    pub(super) fn corner(&self, id: &str, c: Chunk) -> Chunk {
        let world = self.content.world_of(&self.state.campaign);
        (world.and_then(|w| w.place(id))).map_or(c, Placement::chunk)
    }

    /// The land squares around world-sized level `id`'s anchor that are not loaded, in
    /// world-coordinate order: of its focus, or of the ring around it.
    fn squares_waiting(&self, id: &str, focus: bool) -> Vec<Chunk> {
        let Some(a) = self.state.levels.get(id).and_then(|level| level.anchor) else {
            return Vec::new();
        };
        let in_focus = |c: Chunk| (c.x - a.x).abs() <= 1 && (c.y - a.y).abs() <= 1;
        self.squares_in(id, a, |c, made| {
            made != Residency::Loaded && in_focus(c) == focus
        })
    }

    /// The land squares of world-sized level `id` in the 5 × 5 around chunk `a` that `keep`
    /// keeps, given where each is, in world-coordinate order.
    fn squares_in(
        &self,
        id: &str,
        a: Chunk,
        keep: impl Fn(Chunk, Residency) -> bool,
    ) -> Vec<Chunk> {
        let (Some(level), Some(z)) = (self.state.levels.get(id), world_depth(id)) else {
            return Vec::new();
        };
        let (wide, high) = (level.width() / CHUNK, level.height() / CHUNK);
        (a.y - RING..=a.y + RING)
            .flat_map(|y| (a.x - RING..=a.x + RING).map(move |x| Chunk::new(x, y)))
            .filter(|c| (0..wide).contains(&c.x) && (0..high).contains(&c.y))
            .filter(|&c| keep(c, level.residency(c)))
            .filter(|&c| {
                (self.content)
                    .world_square(&self.state.campaign, (c, z))
                    .is_some()
            })
            .collect()
    }

    /// Makes the square chunk `c` of world-sized level `on` holds, if it holds one the walk makes,
    /// and stamps it there (module docs): a place over several chunks in all of them, the same
    /// whichever is `c`, those outside the 5 × 5 stored at once. Returns its start, moved to the
    /// chunk (a fill or rock has none); `None` too where it is made already, with another chunk.
    fn make_square(&mut self, on: &str, c: Chunk) -> Option<Pos> {
        if self.state.levels.get(on)?.residency(c) != Residency::Unmade {
            return None;
        }
        let content = self.content.clone();
        let z = world_depth(on)?;
        let id = content.world_square(&self.state.campaign, (c, z))?;
        let at = (self.state.campaign.as_str(), self.state.seed);
        // Made ahead by the worker, or now (`worker.rs`): the same terrain either way.
        let key = (at.0.to_owned(), at.1, id.clone());
        let lay = self.lay.clone()?;
        // The run's fall is the one its campaign and seed make (debug builds; `World::lay`).
        debug_assert!(
            crate::mapgen::Fall::of_world(&content, at.0, at.1).as_ref() == Some(&lay.fall),
            "the run's fall is stale"
        );
        let terrain = match self.worker.take(&key) {
            Some(made) => made,
            None => lay.terrain(&content, at, &id).ok()?,
        };
        let corner = self.corner(&id, c);
        // Each chunk's base, kept while it is loaded: what storing it reads (`evict.rs`).
        let bases: Vec<(Chunk, Base)> = (terrain.chunks())
            .map(|(k, base)| (Chunk::new(corner.x + k.x, corner.y + k.y), base))
            .collect();
        self.action.fallbacks.extend(terrain.fallback());
        let mut template = self.as_now(&id, |visit| {
            crate::mapgen::contents(&content, terrain, visit)
        });
        // A hand-made level's square is the level, the land made round it (`placed.rs`); its land
        // alone while the level is one of its own in the run, its people there (module docs).
        let holds = (z == 0)
            .then(|| content.placed_at(&self.state.campaign, c))
            .flatten();
        let level = match holds {
            Some(Placed::Level(level, map)) if !self.state.levels.contains_key(level) => {
                Some((level, map))
            }
            _ => None,
        };
        // How the place it holds, if any, lies in it.
        let floor = match holds {
            Some(Placed::Floor(floor)) => Some(floor),
            _ => None,
        };
        // A hidden entrance keeps its location where `>` comes down until it is found
        // (`reveal.rs`): it looks as it is, and its square goes by the land's name.
        let map = content.overworld_of(at.0);
        let hidden = map.and_then(|map| map.hidden.get(&Pos::new(c.x, c.y)));
        if let Some(hidden) = hidden.filter(|_| floor.is_some())
            && let Some(mouth) = template.player_start
        {
            let looks = template.terrain[mouth];
            let kept = HiddenLocation {
                terrain: looks,
                ..hidden.clone()
            };
            template.hidden.insert(mouth, kept);
        }
        let place = level.map(|(level, _)| level).or(floor).unwrap_or(&id);
        let lies = (content.world_of(at.0))
            .and_then(|w| w.place(place))
            .map_or_else(|| Placement::alone((CHUNK, CHUNK)), Placement::in_chunk);
        let template = match level {
            Some((_, map)) => {
                let corner = Pos::new(lies.cells.x, lies.cells.y);
                crate::mapgen::local::embed(template, map, corner)
            }
            None => template,
        };
        let state = &mut self.state;
        let mut part = made_place(state, &content, &template, &lies);
        // A hand-made level's named places are the square's own, in its cells there.
        part.places = template.places.clone();
        let by = corner.origin();
        let mut record = part.record_at(Pos::new(0, 0)).clone();
        // A fill, rock, crossing, or the pass is no local area, nor a location's square: each goes
        // by its map square's name, an entrance by its location's if it has one. A place under the
        // map goes by its own.
        let named = match holds {
            Some(Placed::Entrance(link)) => link.name.clone(),
            _ if z != 0 => Some(open_name(z).into()),
            _ => None,
        };
        if !template.hidden.is_empty() && floor.is_some() {
            let land = content.said_level_name(&state.campaign, &id);
            record.name = land.map_or(record.name, Name::new);
        }
        if level.is_none()
            && floor.is_none()
            && (z == 0 || record.id == ROCK || record.id == AIR)
            && content.local_area(&state.campaign, &id).is_none()
            && let Some(name) = named.or_else(|| content.square_name(&state.campaign, c))
        {
            record.name = Name::new(name);
        }
        // A town's outskirts are the town's place: its record's id and name, so a step between
        // them is no arrival, and its item level.
        let world = content.world_of(&state.campaign).filter(|_| z == 0);
        if let Some((town, _)) = world.and_then(|w| w.outskirts(c))
            && let Some(level) = content.level(town)
        {
            record.id = Ident::new(town);
            record.item_level = level.item_level;
            record.name = Name::new(
                (content.said_level_name(&state.campaign, town))
                    .unwrap_or_else(|| Phrase::literal(&level.name).into()),
            );
        }
        let statics = crate::light::statics_of(&part, &content);
        record.statics = statics
            .into_iter()
            .map(|(p, l)| (shifted(p, by), l))
            .collect();
        (state.levels.get_mut(on)?).stamp(&content, corner, part, record);
        make_creatures(state, &content, (on, &template), by);
        if let Some((level, ..)) = level {
            // Its servant as a level's is when it is made; its escort comes in focus
            // ([`World::load_around`]).
            crate::world::classes::stipend::place_servant(state, &content, level);
        }
        let anchor = self.state.levels.get(on).and_then(|l| l.anchor);
        for (c, base) in bases {
            // The locations revealed and the quest objects lost before it was made.
            self.catch_up_with_the_run(on, c);
            self.chunk_cache.loaded((on, c), Some(base));
            // Its water as the weather left it (`ice_curve.rs`).
            self.ice_as_weather_left_it(on, c);
            // Its plants as the year has them (`leaves.rs`).
            self.leaves_as_the_year_has_them(on, c);
            // A square of the ring is out of focus: frozen from the moment it is made
            // (`world/turn/freeze.rs`).
            let off = anchor.map_or(0, |a| (c.x - a.x).abs().max((c.y - a.y).abs()));
            if off > 1 {
                self.freeze_chunk(on, c);
            }
            if off > RING {
                self.store_chunk(on, c);
            }
        }
        template.player_start.map(|p| shifted(p, by))
    }
}

/// How near the edge of the anchor's square, in cells, the player is when the worker is asked for
/// what the anchor's move across it would make ([`World::ask_ahead`]): the move comes when they
/// stand more than `MARGIN` cells past the edge (`world/turn/focus.rs`), so a straight walk
/// asks ASK + MARGIN = 79 actions before it. A move makes up to 9 squares (a diagonal one),
/// committed one an action from the move on; measured on the worker in release, a square takes
/// about 9 ms (6 to 18), against a walking turn of about 1 ms, so that covers a diagonal move's
/// squares at the median. The largest under half a chunk, so a player in the middle of
/// the square asks for no move.
const ASK: i32 = 59;

/// The moves of anchor `a` the player at cell `p` may be heading for: across each edge of its
/// square they are within [`ASK`] cells of (or past), the nearer first, then the corner between
/// two (a diagonal move, whose ring holds a square neither of the others does).
fn moves_near(a: Chunk, p: Pos) -> Vec<Chunk> {
    let o = a.origin();
    // The side the player is near on an axis (-1, 0, or 1), and how far inside that edge.
    let side = |v: i32, lo: i32| {
        let (low, high) = (v - lo, lo + CHUNK - 1 - v);
        if high < ASK && high <= low {
            (1, high)
        } else if low < ASK {
            (-1, low)
        } else {
            (0, 0)
        }
    };
    let ((sx, dx), (sy, dy)) = (side(p.x, o.x), side(p.y, o.y));
    let (across_x, across_y) = (Chunk::new(a.x + sx, a.y), Chunk::new(a.x, a.y + sy));
    match (sx, sy) {
        (0, 0) => Vec::new(),
        (_, 0) => vec![across_x],
        (0, _) => vec![across_y],
        _ if dx <= dy => vec![across_x, across_y, Chunk::new(a.x + sx, a.y + sy)],
        _ => vec![across_y, across_x, Chunk::new(a.x + sx, a.y + sy)],
    }
}
