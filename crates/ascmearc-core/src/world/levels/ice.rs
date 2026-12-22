//! Ice on the levels (the model is [`crate::ice`]): bringing it up to the clock,
//! stepping onto it, breaking through and climbing out, an instant frost, and heat and blasts.
//!
//! **Stepping onto ice** ([`World::tread`], for the player and creatures alike): ice holds an
//! actor whose weight (its own and everything it carries) is no more than what it holds; above
//! that it gives way with a chance rising to certain at twice that (one draw of the gameplay
//! stream, made only between the two). Ice that held only by luck creaks under the player.
//! Ice never gives way under a `water-walker` (Water walking's bearer), however
//! thin, with no draw; a burst leaves the ice they stand on.
//! Wading into water with a skin of ice too thin to look like ice breaks the skin.
//!
//! **Breaking through**: the cell is open water again (the ice there is gone; it refreezes from
//! nothing), and what lay on the ice sinks to the bottom, where wading in fishes it out. An actor
//! that broke through from firm footing (not already in the water) plunges in: the water's
//! `plunge` hit points (never the last one: the cold does not kill yet), "The ice cracks beneath
//! you and you plunge into the freezing water!" (a creature the player sees: "The kobold falls
//! through the ice!"). From the water it only breaks the ice ahead of it.
//!
//! **Climbing out**: a step from open water onto ice that holds also costs `climb`
//! (`data/actions.toml`), a few turns of hauling oneself up.
//!
//! **Bursts** (the hooks for spell effects and explosions): [`World::frost`] freezes the water
//! in a burst at once ([`crate::ice::FROST`] for the dev action `freeze:x,y,r`); [`World::shock`]
//! melts (heat: a fireball) or shatters (a blast, below a thickness) the ice in a burst, and
//! whoever stood on it falls in. A burst reaches the cells within its radius in line of sight of
//! its centre.

use crate::action::{Event, SpellShape};
use crate::chunk::{CHUNK, Chunk};
use crate::content::StatUse;
use crate::content::required::FROST_BURST;
use crate::content::{ActionKind, Climate, Content, Here, RoomEffectId, TerrainId, Trait};
use crate::fov::compute_fov;
use crate::geom::Pos;
use crate::ice::{self, Ice, Shock};
use crate::lang::Msg;
use crate::light::LightCache;
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::temperature::{self, Temperature};
use crate::time::GameTime;
use crate::world::combat::fight::Harm;
use crate::world::items::stacks_arg;
use crate::world::{ActorId, ChunkRecord, LevelState, Spent, World, WorldState};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;

/// What stepping onto a cell did to the ice there ([`World::tread`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Footing {
    /// No ice to speak of: an ordinary step (wading through a skin of ice breaks it).
    Plain,
    /// The ice held: a step onto it, climbing out of the water if the actor stood in it.
    Held { climb: bool },
    /// The ice gave way: the actor is in the water there, plunged in from firm footing or
    /// breaking the ice ahead of it while wading.
    Broke { plunge: bool },
}

impl LevelState {
    /// The ice at `p`, if any: ground truth, **for developer tools only** (the player sees what
    /// it looks like: thin ice, ice, thick ice).
    pub fn ice_at(&self, p: Pos) -> Option<Ice> {
        self.ice.get(&p).copied()
    }

    /// When the ice was last brought up to date (dev dumps).
    pub fn ice_until(&self) -> GameTime {
        self.record.ice_until
    }

    /// Makes the ice at `p`, on `water`, `um` thick (none at all at 0), and shows it: the ice
    /// terrain its thickness reaches, else the water beneath.
    pub(crate) fn set_ice(
        &mut self,
        (content, lights): (&Content, &mut LightCache),
        p: Pos,
        water: TerrainId,
        um: u32,
    ) {
        let look = if um == 0 {
            self.ice.remove(&p);
            water
        } else {
            self.ice.insert(p, Ice { water, um });
            content.ice_look(um).unwrap_or(water)
        };
        self.set_terrain((content, lights), [(p, look)]);
    }

    /// The water at `p` if it is water that freezes, under ice or open.
    pub(crate) fn water_at(&self, content: &Content, p: Pos) -> Option<TerrainId> {
        match self.ice.get(&p) {
            Some(ice) => Some(ice.water),
            None => (self.terrain.get(p).copied()).filter(|t| content.terrain(*t).freeze.is_some()),
        }
    }

    /// Whether `p` is open water: water that freezes with no ice on it that looks like ice
    /// (wading there, a step onto ice is climbing out).
    pub(crate) fn is_open_water(&self, content: &Content, p: Pos) -> bool {
        (self.terrain.get(p)).is_some_and(|t| content.terrain(*t).freeze.is_some())
    }

    /// What the special rooms at `p` add to the level's temperature (a hot room's warmth, a cold
    /// room's chill).
    pub(crate) fn warmth_at(&self, content: &Content, p: Pos) -> Temperature {
        self.effects_at(content, p).warmth()
    }

    /// Every warmth the special rooms give somewhere on the level, in tenths of a degree: that of
    /// the effect `pervading` its place (outside every room) and each room's.
    fn warmths(&self, content: &Content, pervading: Option<RoomEffectId>) -> BTreeSet<i32> {
        let level = pervading.map(|id| content.room_effect(id));
        let outside = Here { room: None, level }.warmth().tenths();
        let rooms = self.rooms().iter().map(|r| {
            let room = Some(content.room_effect(r.effect));
            Here { room, level }.warmth().tenths()
        });
        std::iter::once(outside).chain(rooms).collect()
    }

    /// Whether some cell of the level is warmer or colder than the level (a hot or a cold room).
    pub(crate) fn has_warmth(&self, content: &Content) -> bool {
        (self.warmths(content, self.record.pervading).iter()).any(|&w| w != 0)
    }

    /// Brings the ice of a place up to `to`, tick by tick from where its record left it
    /// ([`crate::ice`]): `place` `None`, the level's own record and every cell of it (a dense
    /// level); `Some(c)`, chunk `c`'s record and its cells (`docs/design/continuous-world.md`
    /// §3.2). The air is the record's fixed temperature, else what `outdoors` gives for each
    /// tick's moment, and at each cell what its special room adds to it
    /// ([`LevelState::warmth_at`]). Cells that start alike (the same water, thickness, and
    /// warmth) stay alike, so it works through the groups there are (and each kind of open water
    /// at each warmth), not the cells.
    pub(crate) fn advance_ice(
        &mut self,
        (content, lights): (&Content, &mut LightCache),
        to: GameTime,
        place: Option<Chunk>,
        outdoors: impl Fn(GameTime) -> Temperature,
    ) {
        let record = match place {
            Some(c) => self.chunks.get_mut(&c),
            None => Some(&mut self.record),
        };
        let Some(record) = record else {
            return;
        };
        let ticks = ice::ticks(record.ice_until.seconds(), to.seconds());
        if ticks.is_empty() {
            return;
        }
        record.ice_until = ice::tick_floor(to);
        let (fixed, pervading) = (record.temperature, record.pervading);
        let within = |p: Pos| place.is_none_or(|c| Chunk::of(p) == c);
        let freeze = |water: TerrainId| content.terrain(water).freeze;
        // Groups by (water, thickness, warmth in tenths): open water of every kind that freezes
        // at every warmth there is, and each thickness there is on each water at its warmth;
        // each with its ice now and the last tick it formed from none.
        let warmths = self.warmths(content, pervading);
        let mut groups: BTreeMap<(TerrainId, u32, i32), (u32, Option<u64>)> = BTreeMap::new();
        for (i, t) in content.terrain_defs().iter().enumerate() {
            if t.freeze.is_some() {
                for &w in &warmths {
                    groups.insert((TerrainId(i as u16), 0, w), (0, None));
                }
            }
        }
        // A chunk's ice lies in its columns (cells are ordered by x, then y).
        let columns = match place {
            Some(c) => {
                let o = c.origin();
                let first = Pos::new(o.x, i32::MIN);
                (
                    Bound::Included(first),
                    Bound::Excluded(Pos::new(o.x + CHUNK, i32::MIN)),
                )
            }
            None => (Bound::Unbounded, Bound::Unbounded),
        };
        let iced: Vec<(Pos, Ice, i32)> = (self.ice.range(columns))
            .filter(|(p, _)| within(**p))
            .map(|(p, i)| (*p, *i, self.warmth_at(content, *p).tenths()))
            .collect();
        for &(_, ice, w) in &iced {
            groups
                .entry((ice.water, ice.um, w))
                .or_insert((ice.um, None));
        }
        let warmed = |t: Temperature, w: i32| Temperature::from_tenths(t.tenths() + w);
        // Underground the air keeps one temperature: nothing to do if no ice would change in it.
        if let Some(t) = fixed {
            let still = |&(water, um, w): &(TerrainId, u32, i32)| {
                freeze(water).is_none_or(|f| ice::tick(um, warmed(t, w), &f) == um)
            };
            if groups.keys().all(still) {
                return;
            }
        }
        for k in ticks {
            let moment = GameTime::from_seconds(ice::tick_moment(k));
            let t = fixed.unwrap_or_else(|| outdoors(moment));
            for (&(water, _, w), (um, formed)) in groups.iter_mut() {
                if let Some(f) = freeze(water) {
                    let was = *um;
                    *um = ice::tick(*um, warmed(t, w), &f);
                    if was == 0 && *um > 0 {
                        *formed = Some(k);
                    }
                }
            }
        }
        // Open water that froze: every cell of the place in focus (`world/turn/focus.rs`), at
        // that warmth, without ice when this began.
        let froze: BTreeSet<(TerrainId, i32)> = (groups.iter())
            .filter(|&(&(_, from, _), &(um, _))| from == 0 && um > 0)
            .map(|(&(water, _, w), _)| (water, w))
            .collect();
        let open: Vec<(Pos, TerrainId, i32)> = if froze.is_empty() {
            Vec::new()
        } else {
            // The place's own cells in focus: a dense level's every cell, or the one chunk's.
            let cells: Box<dyn Iterator<Item = (Pos, &TerrainId)>> = match place {
                None => Box::new(self.terrain_in_focus()),
                Some(c) => {
                    // The chunk's cells read row by row, its water that froze picked out first.
                    let mut froze_water = vec![false; content.terrain_defs().len()];
                    for &(water, _) in &froze {
                        froze_water[usize::from(water.0)] = true;
                    }
                    let (o, focus) = (c.origin(), self.focus());
                    let chunk = self.terrain.chunk(c).unwrap_or_default();
                    let mut water = Vec::new();
                    for (i, t) in chunk.iter().enumerate() {
                        if !froze_water[usize::from(t.0)] {
                            continue;
                        }
                        let i = i as i32;
                        let p = Pos::new(o.x + i % CHUNK, o.y + i / CHUNK);
                        if focus.contains(p) {
                            water.push((p, t));
                        }
                    }
                    Box::new(water.into_iter())
                }
            };
            cells
                .filter(|(p, t)| {
                    froze.iter().any(|(water, _)| water == *t) && !self.ice.contains_key(p)
                })
                .map(|(p, t)| (p, *t, self.warmth_at(content, p).tenths()))
                .filter(|(_, t, w)| froze.contains(&(*t, *w)))
                .collect()
        };
        // As `set_ice` would for each cell, in order, touching only what changed: the thickness
        // in place (read in the same order as `iced`), then the terrain where its look changed.
        let mut shown: Vec<(Pos, TerrainId, bool)> = Vec::new();
        let mut formed: Vec<(Pos, u64)> = Vec::new();
        // A chunk's terrain read from its own cells; neighbours mostly share a group.
        let chunk = place.and_then(|c| self.terrain.chunk(c));
        let mut last = None;
        let cells = (self.ice.range_mut(columns)).filter(|(p, _)| within(**p));
        for ((&p, cell), &(_, ice, w)) in cells.zip(&iced) {
            let group = (ice.water, ice.um, w);
            let (um, look, k) = match last {
                Some((g, shown)) if g == group => shown,
                _ => {
                    let (um, k) = groups[&group];
                    let look = content.ice_look(um).filter(|_| um > 0).unwrap_or(ice.water);
                    last = Some((group, (um, look, k)));
                    (um, look, k)
                }
            };
            cell.um = um;
            if let Some(k) = k.filter(|_| um > 0) {
                formed.push((p, k));
            }
            let now = match chunk {
                Some(cells) => cells.get(Chunk::split(p).1),
                None => self.terrain.get(p),
            };
            if um == 0 || now != Some(&look) {
                shown.push((p, look, um == 0));
            }
        }
        for &(p, _, melted) in &shown {
            if melted {
                self.ice.remove(&p);
            }
        }
        let shown = shown.into_iter().map(|(p, look, _)| (p, look));
        self.set_terrain((content, lights), shown);
        for (p, water, w) in open {
            let (um, k) = groups[&(water, 0, w)];
            self.set_ice((content, lights), p, water, um);
            formed.extend(k.map(|k| (p, k)));
        }
        for (p, k) in formed {
            self.ice_formed(p, k);
        }
    }
}

impl WorldState {
    /// The temperature at `p` on `level` at `time`: the place's there (the record at `p`,
    /// [`LevelState::record_at`]; [`WorldState::temperature_of`]) and what the special rooms
    /// there add (a hot room's warmth, a cold room's chill). The one place a cell's temperature
    /// is decided: every reader that wants the temperature at a place asks it.
    pub(crate) fn temperature_at(
        &self,
        level: &LevelState,
        content: &Content,
        time: GameTime,
        p: Pos,
    ) -> Temperature {
        let air = self.temperature_of(level.record_at(p), content, time);
        Temperature::from_tenths(air.tenths() + level.warmth_at(content, p).tenths())
    }

    /// The temperature in the place of `record` at `time`, outside any special room: fixed
    /// underground, else the weather's under the open sky (the dev override included while it
    /// lasts).
    pub(crate) fn temperature_of(
        &self,
        record: &ChunkRecord,
        content: &Content,
        time: GameTime,
    ) -> Temperature {
        record.temperature.unwrap_or_else(|| {
            let over = self.weather_over(content, &record.id);
            temperature::outdoors(self.seed, time, self.climate(content), over.as_ref())
        })
    }

    /// Brings the ice on the current level up to the clock: on a chunked level, each made
    /// chunk's by its own record.
    pub(crate) fn update_ice(&mut self, content: &Content, lights: &mut LightCache) {
        let Some(level) = self.levels.get(&self.current_level) else {
            return;
        };
        if !level.chunks.is_empty() {
            return self.update_chunk_ice(content, lights);
        }
        let over = self.weather_over(content, &self.current_level);
        let (seed, now) = ((self.seed, self.climate(content)), self.time);
        if let Some(level) = self.levels.get_mut(&self.current_level) {
            advance(level, (content, lights), now, seed, (None, over.as_ref()));
        }
    }

    /// [`WorldState::update_ice`] on a chunked level: each made chunk under its own record,
    /// in chunk order. A stored chunk keeps no cells or ice in the level (`stored.rs`), so
    /// bringing it up moves its record's clock alone, as [`LevelState::advance_ice`] would,
    /// without the weather that would ask (a long run stores thousands).
    #[cold]
    #[inline(never)]
    fn update_chunk_ice(&mut self, content: &Content, lights: &mut LightCache) {
        let level = &self.levels[&self.current_level];
        let (seed, now) = ((self.seed, self.climate(content)), self.time);
        // Most turns no chunk's ice has a tick due: nothing to bring up, no weather to ask.
        let due = |record: &ChunkRecord| {
            !ice::ticks(record.ice_until.seconds(), now.seconds()).is_empty()
        };
        let (mut places, mut stored) = (Vec::new(), Vec::new());
        for (&c, record) in level.chunks.iter().filter(|(_, record)| due(record)) {
            match level.terrain.is_loaded(c) {
                true => places.push((c, self.weather_over(content, &record.id))),
                false => stored.push(c),
            }
        }
        if let Some(level) = self.levels.get_mut(&self.current_level) {
            for (c, over) in places {
                advance(
                    level,
                    (content, lights),
                    now,
                    seed,
                    (Some(c), over.as_ref()),
                );
            }
            for c in stored {
                if let Some(record) = level.chunks.get_mut(&c) {
                    record.ice_until = ice::tick_floor(now);
                }
            }
        }
    }

    /// A level under the open sky seen for the first time has had [`ice::PRE_ROLL`] of weather:
    /// its water froze and thawed with it. So has one with a hot or a cold room (a cold room's
    /// pool is frozen when one first comes upon it).
    pub(crate) fn pre_roll_ice(&mut self, content: &Content, lights: &mut LightCache, id: &str) {
        let seed = (self.seed, self.climate(content));
        let (over, now) = (self.weather_over(content, id), self.time);
        let Some(level) = self.levels.get_mut(id) else {
            return;
        };
        pre_roll(level, (content, lights), (now, seed), over.as_ref());
    }
}

/// [`WorldState::pre_roll_ice`] on `level` at `now` in the run with `seed` and its climate.
fn pre_roll(
    level: &mut LevelState,
    (content, lights): (&Content, &mut LightCache),
    (now, seed): (GameTime, (u64, &Climate)),
    over: Option<&crate::weather::Override>,
) {
    if level.record.temperature.is_some() && !level.has_warmth(content) {
        return;
    }
    let since = now.seconds().saturating_sub(ice::PRE_ROLL.as_seconds());
    level.record.ice_until = ice::tick_floor(GameTime::from_seconds(since));
    advance(level, (content, lights), now, seed, (None, over));
}

/// Brings the ice of place `place` on `level` up to `to` ([`LevelState::advance_ice`]) at its
/// temperature: fixed underground, else the weather's in the run with `seed` and its climate
/// (with the override `over`).
fn advance(
    level: &mut LevelState,
    (content, lights): (&Content, &mut LightCache),
    to: GameTime,
    (seed, climate): (u64, &Climate),
    (place, over): (Option<Chunk>, Option<&crate::weather::Override>),
) {
    level.advance_ice((content, lights), to, place, |t| {
        temperature::outdoors(seed, t, climate, over)
    });
}

impl World {
    /// The temperature where the player stands now (a hot or a cold room's included): ground
    /// truth, for the rules and dev tools (the player feels it:
    /// [`crate::perception::PerceptionView`]).
    pub fn temperature(&self) -> Temperature {
        self.temperature_at(self.state.actors[&self.state.player].pos)
    }

    /// The temperature at `p` on the player's level now: ground truth, for the rules and dev
    /// tools ([`WorldState::temperature_at`]).
    pub fn temperature_at(&self, p: Pos) -> Temperature {
        let state = &self.state;
        state.temperature_at(state.current(), &self.content, state.time, p)
    }

    /// Brings the ice on the player's level up to the clock: as the clock moves, so the rules
    /// always meet the ice of the moment. On a chunked level each update brings every chunk's
    /// record to the clock's tick, and a chunk made or loaded since is at its own: none has a
    /// tick due until the clock reaches the next, so its thousands of records are not read on
    /// every turn of a long run. A world new or loaded reads them all first.
    pub(in crate::world) fn update_ice(&mut self) {
        let tick = self.state.time.seconds() / crate::ice::TICK;
        let level = &self.state.current_level;
        if !(self.ice_ticked.as_ref()).is_some_and(|(id, t)| *t == tick && id == level) {
            self.state.update_ice(&self.content, &mut self.lights);
            let chunked = self.state.current().terrain.dense().is_none();
            self.ice_ticked = chunked.then(|| (self.state.current_level.clone(), tick));
        }
        // The snow cover ticks with the ice (`snow.rs`), after it, so the marks of ice formed
        // under snow already as deep are dropped at once; and the leaves' year (`leaves.rs`).
        self.update_snow();
        self.update_leaves();
    }

    /// Actor `id` steps from `from` onto `to` on the player's level: decides whether ice there
    /// holds it (it may break through), before the step is priced and taken. See the module
    /// docs.
    pub(in crate::world) fn tread(&mut self, id: ActorId, from: Pos, to: Pos) -> Footing {
        // The weightless put nothing on the ice.
        if self.has_trait(id, Trait::Weightless) {
            return Footing::Plain;
        }
        let Some(ice) = self.state.current().ice_at(to) else {
            return Footing::Plain;
        };
        let content = self.content.clone();
        let level = self.state.current();
        let wading = level.is_open_water(&content, from);
        if content.terrain(level.terrain[to]).ice.is_none() {
            // A skin of ice, too thin to be more than the water beneath: wading breaks it.
            self.state.current_mut().ice.remove(&to);
            return Footing::Plain;
        }
        let actor = &self.state.actors[&id];
        // Water walking: the ice holds it, however thin, with no draw.
        if actor.is(Trait::WaterWalker) {
            return Footing::Held { climb: wading };
        }
        let mut weight = actor.weight(&content);
        // The player in their own body weighs what their body does (`crate::body`); in a form,
        // what its type does.
        if id == self.state.player
            && actor.rare().underneath.is_none()
            && let Some(character) = &self.state.character
        {
            weight.base = crate::body::of(&content, character, &actor.stats);
        }
        // Winter-born: the ice holds it as if it carried nothing.
        let load = if actor.talent_mods(&content).movement.light_on_ice {
            weight.base
        } else {
            weight.total()
        };
        let broke = match ice::gives_way(ice.um, load) {
            0 => false,
            100.. => true,
            chance => {
                let broke = draw!(self, "ice/tread/{}", self.state.actors.key(id)).chance(chance);
                if !broke && id == self.state.player {
                    self.say(msg::levels::ICE_CREAKS);
                }
                broke
            }
        };
        if !broke {
            return Footing::Held { climb: wading };
        }
        let sank = self.break_ice(to);
        if id == self.state.player {
            self.say(if wading {
                msg::levels::BREAK_THROUGH_ICE
            } else {
                msg::levels::PLUNGE
            });
            if !sank.is_empty() {
                let what = stacks_arg(&sank, self.lore());
                self.say(Msg::new(msg::levels::SINKS).role("what", what));
            }
        }
        Footing::Broke { plunge: !wading }
    }

    /// After a step from `from` to `at`: actor `id` plunged through the ice or climbed out onto
    /// it, and what a zone at either end does to it (`zone.rs`).
    pub(in crate::world) fn after_tread(
        &mut self,
        id: ActorId,
        (from, at): (Pos, Pos),
        footing: Footing,
        events: &mut Vec<Event>,
    ) {
        match footing {
            Footing::Broke { plunge: true } => {
                self.fall_in(id, at, events);
                if id == self.state.player {
                    self.train_stat(StatUse::Plunge);
                }
            }
            Footing::Held { climb: true } if id == self.state.player => {
                self.say(msg::levels::CLIMB_OUT_ONTO_ICE);
                self.train_stat(StatUse::Climb);
            }
            _ => {}
        }
        // The water quenches what it touches: never a flyer.
        if self.state.current().is_open_water(&self.content, at)
            && !self.has_trait(id, Trait::Airborne)
        {
            self.quench(id, events);
        }
        // A footprint in the snow there (`snow.rs`).
        self.tread_snow(id, at);
        self.zone_tread(id, (from, at), events);
        // A web there may catch it (`web.rs`), a fire burns it (`fire.rs`).
        self.web_tread(id, at, events);
        self.fire_tread(id, at, events);
        // Sindertread's trail: the cell stepped off is left burning (`firewalk.rs`).
        self.firewalk_trail(id, from, events);
    }

    /// The price of what `footing` adds to a step: climbing out of the water onto ice (less
    /// for Winter-born, by its talents' `climb_percent`).
    pub(in crate::world) fn tread_price(&self, id: ActorId, footing: Footing) -> i64 {
        match footing {
            Footing::Held { climb: true } => {
                let price = self.price_of(id, ActionKind::Climb);
                match self.state.actors[&id]
                    .talent_mods(&self.content)
                    .movement
                    .climb_percent
                {
                    0 => price,
                    percent => (price * i64::from((100 + percent).max(0)) / 100).max(1),
                }
            }
            _ => 0,
        }
    }

    /// Breaks the ice at `p` on the player's level: open water there again. Returns the pile
    /// that lay on it, which sank to the bottom (it stays in the cell's pile, under the water).
    fn break_ice(&mut self, p: Pos) -> Vec<Stack> {
        let content = self.content.clone();
        let level = self.state.current_mut();
        if let Some(water) = level.water_at(&content, p) {
            level.set_ice((&content, &mut self.lights), p, water, 0);
        }
        level.objects_at(p).to_vec()
    }

    /// Actor `id` plunged through the ice into the freezing water at `at`: it loses the water's
    /// `plunge` hit points, cold damage it resists like any (never the
    /// last hit point: the cold does not kill yet, [`Harm::Spared`]); none, and no draw, for a
    /// Swimmer. A creature's fall is said when the player perceives it ([`World::perceive`]);
    /// the player's where it happens. In deep water the player's light goes out, as on a dive
    /// (a burst's fall comes by no step, so [`World::dive_in`] never sees it).
    pub(super) fn fall_in(&mut self, id: ActorId, at: Pos, events: &mut Vec<Event>) {
        let water = self.state.current().water_at(&self.content, at);
        let proof = (self.state.actors.get(&id))
            .is_some_and(|a| a.talent_mods(&self.content).movement.plunge_proof);
        let freeze = water
            .and_then(|w| self.content.terrain(w).freeze)
            .filter(|_| !proof);
        // The plunge's dice, drawn only where the water freezes.
        let mut damage = match freeze {
            Some(f) => {
                let mut rng = draw!(self, "ice/plunge/{}", self.state.actors.key(id));
                f.plunge.roll(&mut rng).max(0)
            }
            None => 0,
        };
        if freeze.is_some() && id == self.state.player && self.keeps_afloat() {
            damage /= 2;
        }
        let kind = freeze.and_then(|f| f.kind);
        let taken = self.resisted(id, crate::damage::Damage::new(damage, kind));
        self.hurt(id, taken, Harm::Spared, events);
        self.quench(id, events);
        if id == self.state.player {
            self.douse_afloat();
        }
        events.push(Event::FellThroughIce { actor: id, at });
    }

    /// The Swim check of a player who plunged in, trained in it (no draw otherwise): Toughness and
    /// [`Effect::Swim`] against the `[plunge]` difficulty of
    /// `data/rules/tuning.toml`. Whether it was made; a mark either way.
    fn keeps_afloat(&mut self) -> bool {
        let content = self.content.clone();
        let me = self.state.player();
        if !me.skills.trains_effect(&content, Effect::Swim) {
            return false;
        }
        let modifier =
            me.check_modifier(&content, Stat::Toughness) + me.skill_effect(&content, Effect::Swim);
        let against = content.tuning().plunge.difficulty;
        let made = crate::check::check(&mut draw!(self, "ice/afloat/player"), modifier, against);
        if self.trains(Use::Swim) {
            self.train(Use::Swim);
        }
        if made {
            self.say(msg::levels::KEEP_YOUR_HEAD);
        }
        made
    }

    /// An instant frost (spell effects and frost traps): the water within
    /// `radius` of `center` in its line of sight freezes at once to at least `um` thick.
    /// Returns how many cells froze.
    pub(crate) fn frost(&mut self, center: Pos, radius: i32, um: u32) -> usize {
        let content = self.content.clone();
        let cells = self.burst(center, radius);
        let tick = self.state.time.seconds() / ice::TICK + 1;
        let level = self.state.current_mut();
        let mut froze = 0;
        for p in cells {
            let Some(water) = level.water_at(&content, p) else {
                continue;
            };
            let now = level.ice_at(p).map_or(0, |i| i.um);
            if um > now {
                level.set_ice((&content, &mut self.lights), p, water, um.min(ice::MAX));
                if now == 0 {
                    level.ice_formed(p, tick);
                }
                froze += 1;
            }
        }
        froze
    }

    /// An explosion on the ice (the hook for fireballs and blasts): `shock` breaks the ice it
    /// reaches within `radius` of `center` in its line of sight (heat all of it, a blast the
    /// ice thinner than its strength), and whoever stood on that ice falls in. Returns how many
    /// cells broke.
    pub(crate) fn shock(
        &mut self,
        center: Pos,
        radius: i32,
        shock: Shock,
        events: &mut Vec<Event>,
    ) -> usize {
        let content = self.content.clone();
        let mut broke = 0;
        for p in self.burst(center, radius) {
            // Heat melts the snow it reaches (`snow.rs`).
            if shock == Shock::Heat {
                self.mark_snow(p);
            }
            let level = self.state.current();
            let Some(ice) = level.ice_at(p) else {
                continue;
            };
            if !shock.breaks(ice.um) {
                continue;
            }
            // Only ice that looks like ice bears anyone: on a skin, one stands in the water.
            let bore = content.terrain(level.terrain[p]).ice.is_some();
            let standing = (self.state.actors.at_cell(&level.record.id, p)).find(|a| a.pos == p);
            // Water walking: the ice under its bearer holds through the burst.
            if bore && standing.is_some_and(|a| a.is(Trait::WaterWalker)) {
                continue;
            }
            let standing = standing.map(|a| a.id);
            self.break_ice(p);
            broke += 1;
            // A flyer stays where it was, over the water.
            if let (true, Some(id)) = (bore, standing)
                && !self.has_trait(id, Trait::Airborne)
            {
                if id == self.state.player {
                    self.say(msg::levels::PLUNGE);
                }
                self.fall_in(id, p, events);
            }
        }
        broke
    }

    /// What a frost burst of `radius` around `center` looks like (`frost_burst` in
    /// `data/effects.toml`), when content has it: a spell event over
    /// the cells it reaches, for presentation.
    pub(super) fn frost_look(&self, center: Pos, radius: i32, events: &mut Vec<Event>) {
        if self.content.effect(FROST_BURST).is_none() {
            return;
        }
        let level = self.state.current();
        let opaque = |p| level.is_opaque(&self.content, p);
        let cells = crate::world::magic::spell::burst_cells(center, radius, opaque);
        if !cells.is_empty() {
            events.push(Event::Spell {
                effect: FROST_BURST.to_string(),
                origin: center,
                shape: SpellShape::Burst { center, radius },
                cells,
                cast: None,
            });
        }
    }

    /// The cells a burst of `radius` around `center` reaches on the player's level: within the
    /// radius and in line of sight of the centre.
    pub(in crate::world) fn burst(&self, center: Pos, radius: i32) -> BTreeSet<Pos> {
        let level = self.state.current();
        let content = &self.content;
        let mut cells = BTreeSet::new();
        let opaque = |p| level.is_opaque(content, p);
        // A frozen chunk's ice is unchanged (`docs/design/continuous-world.md` §5.4).
        compute_fov(center, radius.max(0), opaque, |p| {
            if level.terrain.in_bounds(p) && level.in_focus(p) {
                cells.insert(p);
            }
        });
        cells
    }

    /// The dev action `freeze:x,y,r` ([`crate::action::Action::Freeze`]): a frost burst at `at`
    /// within `radius`, said and shown. Takes no time.
    pub(in crate::world) fn freeze_dev(
        &mut self,
        at: Pos,
        radius: i32,
        events: &mut Vec<Event>,
    ) -> Spent {
        if self.off_level_dev(at) {
            return Spent::Nothing;
        }
        let froze = self.frost(at, radius, crate::ice::FROST);
        self.say(
            Msg::new(msg::levels::FROST_DEV)
                .role("x", i64::from(at.x))
                .role("y", i64::from(at.y))
                .role("cells", i64::try_from(froze).unwrap_or(i64::MAX)),
        );
        self.frost_look(at, radius, events);
        Spent::NoTime
    }

    /// The dev action `thaw:x,y,r` ([`crate::action::Action::Thaw`]): a burst of heat at `at`
    /// within `radius`, said. Takes no time.
    pub(in crate::world) fn thaw_dev(
        &mut self,
        at: Pos,
        radius: i32,
        events: &mut Vec<Event>,
    ) -> Spent {
        if self.off_level_dev(at) {
            return Spent::Nothing;
        }
        self.say(
            Msg::new(msg::levels::THAW_DEV)
                .role("x", i64::from(at.x))
                .role("y", i64::from(at.y)),
        );
        self.shock(at, radius, crate::ice::Shock::Heat, events);
        Spent::NoTime
    }
}
