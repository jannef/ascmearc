//! Danger levels and creatures that keep coming: every level has a
//! danger that can always be computed ([`World::danger`]), and on a level whose data gives one
//! creatures of about that danger keep coming while the player is there.
//!
//! Each such level keeps a [`Spawner`] on its record (on a world, each chunk's record,
//! [`crate::world::LevelState::record_at`]): when the next attempt is due, its own random stream
//! (`spawn/<level id>`, apart from `gameplay` and every generation stream, so a fight rolls the
//! same with or without a spawn between two blows), and its walkable cells, which its cap is
//! counted by. At the end of every turn
//! ([`World::spawn_tick`], from `run_turn`) the attempts whose time has come on the **current**
//! level are made, several if a rest passed hours; levels the player is not on stay frozen (the
//! next attempt is put off to `every` after the player's arrival, `travel.rs`). On a world level
//! with focus each chunk in it with a spawner makes its own attempts, counts its own hostiles,
//! and draws its cells in itself, chunk by chunk in row order; chunks out of focus are frozen
//! (`docs/design/continuous-world.md` §6.1), and a chunk's next attempt is shifted by the time
//! it was frozen as it thaws (`world/turn/freeze.rs`), so it makes none it missed; a dense level
//! is one place. An attempt is
//! skipped while its place holds as many creatures hostile to the player as its cap (by the
//! record's count, never a scan of the terrain); else, with
//! its chance, it draws a type of the level's population by the danger, now and then a stray
//! of the generic creature list or one from deeper ([`crate::content::danger::draw`]: a unique
//! type once a run), a cell out of the player's view
//! by the perception rules and at least the `[spawn]` `away` of `data/rules/tuning.toml` from them
//! (walkable, free, no stairs, door, shop floor, sanctuary, or sealed room; up to [`TRIES`] draws,
//! else nothing comes), and a short route where one fits, else a post. The newcomer is an ordinary
//! creature from then on.
//!
//! Danger is hidden in the game; dev dumps and the wiki state it.

use crate::chunk::Chunk;
use crate::content::danger::{self, Spawning};
use crate::content::{Content, CreatureSpawn, Stance};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::perception::Perception;
use crate::rng::Rng;
use crate::time::{Duration, GameTime};
use crate::world::{ActorId, World, levels::travel};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How many cells an attempt tries before it gives up.
const TRIES: u32 = 32;

/// What comes to a level over time: when the next attempt is due, the level's own stream, and its
/// walkable cells. Kept on the level's record, or a chunk's (saved, hashed), only where a danger
/// rule is, so every other level's state is as it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spawner {
    /// When the next attempt is due.
    pub(crate) at: GameTime,
    /// The level's spawn stream, `spawn/<level id>`.
    pub(crate) rng: Rng,
    /// The creatures the cap does not count: those of its vaults' monster pools, a deliberate
    /// spike that leaves what comes to the rest of the floor as it was.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) outside: BTreeSet<ActorId>,
    /// The walkable cells of its place, what its cap is counted by
    /// ([`crate::content::danger::Spawning::cap_for`]): counted when the place is made and kept
    /// as its terrain changes ([`crate::world::LevelState::put_terrain`]), never scanned at an
    /// attempt (`docs/design/continuous-world.md` §8.2).
    pub(crate) walkable: u32,
}

impl Spawner {
    /// The spawner of level `id` made at `now`: its first attempt `every` from now; its place
    /// has `walkable` walkable cells ([`Spawner::count`]).
    pub(crate) fn new(seed: u64, id: &str, now: GameTime, every: Duration, walkable: u32) -> Self {
        Self {
            at: now + every,
            rng: Rng::spawn(seed, id),
            outside: BTreeSet::new(),
            walkable,
        }
    }

    /// The walkable cells among `cells`: a place's count, made once when it is made.
    pub(crate) fn count<'a>(
        content: &Content,
        cells: impl Iterator<Item = &'a crate::content::TerrainId>,
    ) -> u32 {
        let n = cells.filter(|t| content.terrain(**t).walkable).count();
        u32::try_from(n).unwrap_or(u32::MAX)
    }
}

impl World {
    /// The danger of level `id` now: its branch's or its own rule at
    /// its depth, with the player's level for a player-scaled area; 0 where nothing is given.
    /// Computed when asked, never stored.
    pub fn danger(&self, id: &str) -> u8 {
        (self.content.spawning(id))
            .map_or(0, |(rule, depth, _)| rule.at(depth, self.player_level()))
    }

    /// The danger at cell `p` of the current level: the danger of the place it is in
    /// ([`World::place_at`]).
    pub fn danger_at(&self, p: Pos) -> u8 {
        self.danger(self.place_at(p))
    }

    /// The id of the place cell `p` of the current level is in, the id of its record
    /// ([`crate::world::LevelState::record_at`]): a dense level's own, on a world the chunk's.
    /// Every rule that reads a danger asks it by this.
    pub fn place_at(&self, p: Pos) -> &str {
        &self.state.current().record_at(p).id
    }

    /// The current level's spawner the dumps and the dev action read: the player's cell's.
    fn spawn_place(&self) -> Pos {
        self.player_pos()
    }

    /// A cell of each place of the current level whose spawner ticks (the module docs): on a
    /// level with focus, each chunk made and loaded in it, in row order; else the player's cell.
    fn spawn_places(&self) -> Vec<Pos> {
        let level = self.state.current();
        let Some(focus) = level.focus_bound() else {
            return vec![self.spawn_place()];
        };
        let (lo, hi) = (Chunk::of(focus.min), Chunk::of(focus.max));
        (lo.y..=hi.y)
            .flat_map(|y| (lo.x..=hi.x).map(move |x| Chunk::new(x, y)))
            .filter(|c| level.chunks.contains_key(c) && level.terrain.is_loaded(*c))
            .map(Chunk::origin)
            .collect()
    }

    /// Dev: the danger of the current level, its creatures hostile to the player against its
    /// cap, and when the next attempt is due, for the dumps' headers; `None` on a level with no
    /// danger rule.
    pub fn spawn_status(&self) -> Option<(u32, u32, u32, GameTime)> {
        let record = self.state.current().record_at(self.spawn_place());
        let (_, _, spawning) = self.content.spawning(&record.id)?;
        let spawner = record.spawner.as_ref()?;
        let cap = spawning.cap_for(spawner.walkable);
        let danger = (self.content).floor_danger(&record.id, self.player_level());
        Some((danger, self.hostiles_here(), cap, spawner.at))
    }

    /// The creatures of the player's place hostile to them that its cap counts ([`World::hostiles_in`]).
    pub(in crate::world) fn hostiles_here(&self) -> u32 {
        self.hostiles_in(self.spawn_place())
    }

    /// The creatures hostile to the player in the place of cell `at` of the current level (its
    /// chunk on a world level, the level on a dense one) that its cap counts: each chunk counts
    /// its own (§6.1), and a vault's monster pool stands outside it ([`Spawner::outside`]).
    fn hostiles_in(&self, at: Pos) -> u32 {
        let (player, level) = (self.state.player, self.state.current());
        let ids = (self.state.actors).in_focus(&level.record.id, Some(level.place_area(at)));
        let here = (self.state.actors.of(&ids)).filter(|a| a.id != player);
        let spawner = (level.record_at(at).spawner).as_ref();
        let outside = |id: ActorId| spawner.is_some_and(|s| s.outside.contains(&id));
        let n = here
            .filter(|a| !outside(a.id) && a.rare().risen.is_none())
            .filter(|a| self.stance(player, a.id) == Stance::Hostile)
            .count();
        u32::try_from(n).unwrap_or(u32::MAX)
    }

    /// The end of a turn: every attempt due on the current level is made, place by place
    /// ([`World::spawn_places`]). Off the beaten track puts each next attempt off longer.
    pub(in crate::world) fn spawn_tick(&mut self) {
        for at in self.spawn_places() {
            self.spawn_tick_at(at);
        }
    }

    /// Every attempt due of the spawner of the place of cell `at`.
    fn spawn_tick_at(&mut self, at: Pos) {
        let Some((_, _, spawning)) = self.content.spawning(self.place_at(at)) else {
            return;
        };
        let every = self.spawn_every(spawning);
        while self.state.death.is_none() {
            let now = self.state.time;
            let record = self.state.current_mut().record_at_mut(at);
            let Some(spawner) = record.spawner.as_mut() else {
                return;
            };
            if spawner.at > now {
                return;
            }
            spawner.at += every;
            self.attempt_at(at, false);
        }
    }

    /// The time between attempts on a level for the player as they are (Off the beaten track: longer).
    fn spawn_every(&self, spawning: &Spawning) -> Duration {
        let slower = self
            .state
            .player()
            .talent_mods(&self.content)
            .delving
            .spawn_every_percent;
        let percent = u64::try_from(100 + slower.max(0)).unwrap_or(100);
        let every = spawning.every.as_seconds().saturating_mul(percent) / 100;
        Duration::seconds(every.max(1))
    }

    /// When the player arrives on dense level `id` at cell `to`: the next attempt of the place
    /// there is `every` from now, as if no time had passed there (floors the player is not on
    /// stay frozen). A world-sized level's chunks pause theirs as they freeze, and each goes on
    /// from where it was as it thaws (`world/turn/freeze.rs`): the one rule there.
    pub(in crate::world) fn arrive_spawner(&mut self, id: &str, to: Pos) {
        let Some(level) = self.state.levels.get(id).filter(|l| l.chunks.is_empty()) else {
            return;
        };
        let Some((_, _, spawning)) = self.content.spawning(&level.record_at(to).id) else {
            return;
        };
        let at = self.state.time + self.spawn_every(spawning);
        let level = self.state.levels.get_mut(id);
        if let Some(spawner) = level.and_then(|l| l.record_at_mut(to).spawner.as_mut()) {
            spawner.at = at;
        }
    }

    /// One attempt of the player's place ([`World::attempt_at`]).
    pub(in crate::world) fn attempt(&mut self, forced: bool) -> Option<ActorId> {
        self.attempt_at(self.spawn_place(), forced)
    }

    /// One attempt of the place of cell `at` of the current level; `forced` (the dev action)
    /// skips the cap and the chance. Returns the creature that came, if one did.
    fn attempt_at(&mut self, at: Pos, forced: bool) -> Option<ActorId> {
        let id = self.state.current_level.clone();
        let place = self.place_at(at).to_owned();
        let (_, _, spawning) = self.content.spawning(&place)?;
        let spawning = spawning.clone();
        let danger = self.danger(&place);
        if danger == 0 {
            return None;
        }
        let record = self.state.current().record_at(at);
        let walkable = record.spawner.as_ref()?.walkable;
        if !forced && self.hostiles_in(at) >= spawning.cap_for(walkable) {
            return None;
        }
        let mut spawner = self.state.current_mut().record_at_mut(at).spawner.take()?;
        let came = self.draw_spawn(&mut spawner.rng, (at, &place, &spawning), danger, forced);
        self.state.current_mut().record_at_mut(at).spawner = Some(spawner);
        let (creature, pos, route) = came?;
        let spawn = CreatureSpawn {
            creature,
            faction: None,
            alignment: None,
            npc: None,
            pos,
            route,
            carry: Vec::new(),
            equipment: Default::default(),
            rolls_gear: true,
            asleep: false,
            status: Vec::new(),
        };
        let actor = travel::make_creature(&mut self.state, &self.content, &id, &spawn);
        self.spawned += 1;
        Some(actor)
    }

    /// The draws of one attempt from the stream of place `place` (of cell `at`): the chance
    /// (unless `forced`), the type, the cell (in the place), and the route.
    fn draw_spawn(
        &mut self,
        rng: &mut Rng,
        (at, place, spawning): (Pos, &str, &Spawning),
        danger: u8,
        forced: bool,
    ) -> Option<(crate::content::CreatureId, Pos, Vec<crate::geom::Dir>)> {
        if !forced && !rng.chance(spawning.chance.into()) {
            return None;
        }
        let once = &self.state.progress.uniques;
        let odds = (self.content.draw_odds_at(place)).unwrap_or(spawning.odds);
        // Neutral animals weigh `odds.neutral` % (#1195).
        let own = self
            .content
            .draw_candidates(&spawning.population, once, &odds);
        let generic = self.content.draw_candidates(&spawning.generic, once, &odds);
        let creature = danger::draw(rng, &own, &generic, danger, &odds)?;
        let seen = Perception::compute(&self.state, &self.content, &mut self.lights);
        let level = self.state.current();
        let (content, player) = (&self.content, self.state.player().pos);
        let free = |p: Pos| {
            level.is_walkable(content, p)
                && self.state.actor_at(&level.record.id, p).is_none()
                && level.stairs_at(p).is_none()
                && !level.is_door(content, p)
                && !level.shops.iter().any(|s| s.contains(p))
                && !(level.room_at(p)).is_some_and(|r| {
                    // Nothing comes into a sealed room (a greater treasure room) either.
                    let effect = content.room_effect(r.effect);
                    effect.shunned || effect.sealed.is_some()
                })
        };
        // In the place's chunk: the whole of a dense level (`world/turn/focus.rs`).
        let area = level.place_area(at);
        let (lo, hi) = (area.min, area.max);
        let away = content.tuning().spawn.away;
        let mut cell = None;
        for _ in 0..TRIES {
            let p = Pos::new(rng.range(lo.x, hi.x), rng.range(lo.y, hi.y));
            if p.chebyshev(player) >= away && !seen.sees_actors_at(p) && free(p) {
                cell = Some(p);
                break;
            }
        }
        let pos = cell?;
        let len = rng.range(4, 10);
        let route = crate::mapgen::out_and_back(rng, pos, len, |p| level.is_walkable(content, p))
            .unwrap_or_default();
        Some((creature, pos, route))
    }

    /// The dev action `spawn` ([`crate::action::Action::Spawn`]): one attempt on the current
    /// level now, whatever its cap and chance. Takes no time.
    pub(in crate::world) fn spawn_dev(&mut self) -> crate::world::Spent {
        if self.danger_at(self.spawn_place()) == 0 {
            self.say(msg::creatures::NO_DANGER_DEV);
            return crate::world::Spent::Nothing;
        }
        match self.attempt(true) {
            Some(actor) => {
                let def = self.content.creature(self.state.actors[&actor].creature);
                let who = crate::world::combat::fight::creature(def);
                self.say(Msg::new(msg::creatures::COMES_DEV).role("who", who));
            }
            None => self.say(msg::creatures::NO_CELL_OUT_OF_SIGHT_DEV),
        }
        crate::world::Spent::NoTime
    }
}
