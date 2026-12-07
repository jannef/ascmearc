//! The ice of a square of the world as it is made or loaded (#3269; the model is
//! [`crate::ice`]): a stored square keeps no ice (`evict.rs` lets it go as the square is stored,
//! its cells' terrain back to their water), so the player's holes and a spell's frost are gone
//! when they come back, and loading it gives each cell of its water the ice the weather alone
//! gives it then, a pure function of the run's seed and the time: so a square's ice is the same
//! whatever was loaded before it, and whenever it was made or stored.
//!
//! **One curve per temperature source**, not per cell: under the open sky, the ice of each kind
//! of water at each warmth a special room adds (the weather's override, a castle roof's, is part
//! of the source), reckoned from open water at the last warm spell ([`crate::ice::season_start`])
//! tick by tick to the moment asked; where the temperature is fixed, what that temperature held
//! forever leaves ([`crate::ice::settled`]). The curves are worked out once and kept up as the
//! clock moves ([`IceCurves`], `World`'s, **not state**: never saved or hashed, and a world
//! cloned or loaded without it gets the same ice).
//!
//! **What was in the water is on the ice**: a creature, an item, a corpse are where they were,
//! and what stands or lies on a cell of ice is on the ice; nothing is moved.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{Content, TerrainId};
use crate::geom::Pos;
use crate::ice::{self, Ice};
use crate::temperature::Temperature;
use crate::time::GameTime;
use crate::weather::Override;
use crate::world::{LevelState, World};

/// The ice of each kind of water that freezes under the open sky at one warmth (module docs),
/// as of one tick.
#[derive(Clone, Debug)]
struct Curve {
    /// The weather's override there, if any.
    over: Option<Override>,
    /// What the special rooms add to the air, in tenths of a degree.
    warmth: i32,
    /// The tick it is reckoned from, open water then.
    start: u64,
    /// The tick it is worked out to.
    tick: u64,
    /// Each water that freezes (by its terrain), its ice in µm as of `tick`.
    ice: Vec<(TerrainId, u32)>,
}

/// The curves worked out so far (module docs); not state.
#[derive(Clone, Debug, Default)]
pub(in crate::world) struct IceCurves {
    curves: Vec<Curve>,
}

impl IceCurves {
    /// The ice in µm at tick `k` on `water` under the open sky with the override `over`,
    /// warmed by `warmth` tenths of a degree, in the run with `seed`: reckoned from open water
    /// at the last warm spell, each tick at the temperature of its middle.
    fn outdoors(
        &mut self,
        content: &Content,
        seed: u64,
        (over, warmth): (Option<Override>, i32),
        water: TerrainId,
        k: u64,
    ) -> u32 {
        let start = ice::season_start(k * ice::TICK, content.climate()) / ice::TICK;
        let found = (self.curves.iter()).position(|c| c.over == over && c.warmth == warmth);
        let i = found.unwrap_or_else(|| {
            self.curves.push(Curve {
                over,
                warmth,
                start,
                tick: start,
                ice: Vec::new(),
            });
            self.curves.len() - 1
        });
        let curve = &mut self.curves[i];
        if curve.start != start || curve.tick > k || curve.ice.is_empty() {
            curve.start = start;
            curve.tick = start;
            curve.ice = (content.terrain_defs().iter().enumerate())
                .filter(|(_, t)| t.freeze.is_some())
                .map(|(i, _)| (TerrainId(i as u16), 0))
                .collect();
        }
        for j in curve.tick + 1..=k {
            let moment = GameTime::from_seconds(ice::tick_moment(j));
            let air = crate::temperature::outdoors(seed, moment, content.climate(), over.as_ref());
            let t = Temperature::from_tenths(air.tenths() + warmth);
            for (w, um) in &mut curve.ice {
                if let Some(f) = content.terrain(*w).freeze {
                    *um = ice::tick(*um, t, &f);
                }
            }
        }
        curve.tick = k;
        (curve.ice.iter())
            .find(|(w, _)| *w == water)
            .map_or(0, |&(_, um)| um)
    }
}

impl LevelState {
    /// The ice in loaded chunk `c`, by cell (cells are ordered by x, then y: its columns).
    pub(in crate::world) fn ice_in(&self, c: Chunk) -> Vec<(Pos, Ice)> {
        let o = c.origin();
        let columns = Pos::new(o.x, i32::MIN)..Pos::new(o.x + CHUNK, i32::MIN);
        let rows = o.y..o.y + CHUNK;
        (self.ice.range(columns))
            .filter(|(p, _)| rows.contains(&p.y))
            .map(|(p, i)| (*p, *i))
            .collect()
    }
}

impl World {
    /// Lets the ice of loaded chunk `c` of level `id` go as the chunk is stored (module docs):
    /// each cell of it shows its water again, and none of it is kept.
    pub(in crate::world) fn let_ice_go(&mut self, id: &str, c: Chunk) {
        let content = self.content.clone();
        let Some(level) = self.state.levels.get_mut(id) else {
            return;
        };
        for (p, ice) in level.ice_in(c) {
            level.set_ice(&content, p, ice.water, 0);
        }
    }

    /// Gives every cell of open water that freezes in loaded chunk `c` of level `id` the ice
    /// the weather alone gives it now, as the chunk is made or loaded (module docs), and brings
    /// its record's ice clock to now.
    pub(in crate::world) fn ice_as_weather_left_it(&mut self, id: &str, c: Chunk) {
        let content = self.content.clone();
        let (seed, now) = (self.state.seed, self.state.time);
        let k = now.seconds() / ice::TICK;
        let Some(level) = self.state.levels.get(id) else {
            return;
        };
        let Some(record) = level.chunks.get(&c) else {
            return;
        };
        let fixed = record.temperature;
        let over = self.state.weather_over(&content, &record.id);
        let o = c.origin();
        let cells = level.terrain.chunk(c).unwrap_or_default();
        let water: Vec<(Pos, TerrainId, i32)> = (cells.iter().enumerate())
            .filter(|(_, t)| content.terrain(**t).freeze.is_some())
            .map(|(i, t)| {
                let i = i as i32;
                let p = Pos::new(o.x + i % CHUNK, o.y + i / CHUNK);
                (p, *t, level.warmth_at(&content, p).tenths())
            })
            .filter(|(p, _, _)| !level.ice.contains_key(p))
            .collect();
        let mut iced = Vec::with_capacity(water.len());
        for (p, w, warmth) in water {
            let um = match (fixed, content.terrain(w).freeze) {
                (_, None) => 0,
                (Some(t), Some(f)) => {
                    ice::settled(Temperature::from_tenths(t.tenths() + warmth), &f)
                }
                (None, Some(_)) => (self.ice_curves).outdoors(&content, seed, (over, warmth), w, k),
            };
            if um > 0 {
                iced.push((p, w, um));
            }
        }
        let Some(level) = self.state.levels.get_mut(id) else {
            return;
        };
        for (p, w, um) in iced {
            level.set_ice(&content, p, w, um);
        }
        if let Some(record) = level.chunks.get_mut(&c) {
            record.ice_until = ice::tick_floor(now);
        }
    }
}
