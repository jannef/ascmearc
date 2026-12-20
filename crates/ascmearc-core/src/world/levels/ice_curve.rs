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
//!
//! **The snow cover** ([`crate::snow`]) is one more curve, of the open sky with no override and
//! no warmth: the pack, reckoned from bare ground at the same warm spell and kept up as the
//! clock moves ([`IceCurves::snow_to`]), with its running tally of snow fallen and that tally at
//! each hour of the season ([`crate::snow::Cover`]). Not state either.
//!
//! **The leaves' sums** ([`crate::leaves`]) are one more, of the open sky under the run's climate
//! (its spans included) and no dev or spell override: the warm and cold sums from the last midwinter, hour by hour, kept up as the clock moves
//! ([`IceCurves::leaves_to`]). Not state either.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{Climate, Content, SkyDef, TerrainId};
use crate::geom::Pos;
use crate::ice::{self, Ice};
use crate::leaves::{self, Sums};
use crate::snow::{self, Cover, Pack};
use crate::temperature::Temperature;
use crate::time::{GameTime, HOUR};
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
    /// Each water that freezes (by its terrain), its ice in µm as of `tick` and the last tick it
    /// formed from none.
    ice: Vec<(TerrainId, u32, u64)>,
}

/// The snow cover under the open sky (module docs), as of one tick.
#[derive(Clone, Debug, Default)]
struct SnowCurve {
    /// The tick it is reckoned from, bare ground then.
    start: u64,
    /// The tick it is worked out to.
    tick: u64,
    pack: Pack,
    /// The water fallen as snow since `start`, in µm.
    total: u64,
    /// `total` at the start of each hour since `start` (each [`crate::snow::TICKS_PER_HOUR`]
    /// ticks), as far as `tick`.
    hours: Vec<u32>,
}

/// The leaves' sums under the open sky ([`crate::leaves`]), as of one hour.
#[derive(Clone, Copy, Debug)]
struct LeafCurve {
    /// The hour they are reckoned from: noon of midwinter ([`crate::leaves::year_start`]).
    start: u64,
    /// When that year's autumn begins, in seconds ([`crate::leaves::autumn_from`]).
    autumn: u64,
    /// The hour they are worked out to.
    hour: u64,
    sums: Sums,
}

/// The curves worked out so far (module docs); not state.
#[derive(Clone, Debug, Default)]
pub(in crate::world) struct IceCurves {
    curves: Vec<Curve>,
    /// The snow cover, once asked for (a climate with snow).
    snow: Option<SnowCurve>,
    /// The leaves' sums, once asked for (a climate with `[leaves]`).
    leaves: Option<LeafCurve>,
}

impl IceCurves {
    /// The ice in µm at tick `k` on `water` under the open sky with the override `over`,
    /// warmed by `warmth` tenths of a degree, in the run with `seed` and its climate: reckoned
    /// from open water at the last warm spell, each tick at the temperature of its middle; and
    /// the last tick it formed from none.
    fn outdoors(
        &mut self,
        content: &Content,
        (seed, climate): (u64, &Climate),
        (over, warmth): (Option<Override>, i32),
        water: TerrainId,
        k: u64,
    ) -> (u32, Option<u64>) {
        let start = ice::season_start(k * ice::TICK, climate) / ice::TICK;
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
                .map(|(i, _)| (TerrainId(i as u16), 0, 0))
                .collect();
        }
        for j in curve.tick + 1..=k {
            let moment = GameTime::from_seconds(ice::tick_moment(j));
            let air = crate::temperature::outdoors(seed, moment, climate, over.as_ref());
            let t = Temperature::from_tenths(air.tenths() + warmth);
            for (w, um, formed) in &mut curve.ice {
                if let Some(f) = content.terrain(*w).freeze {
                    let was = *um;
                    *um = ice::tick(*um, t, &f);
                    if was == 0 && *um > 0 {
                        *formed = j;
                    }
                }
            }
        }
        curve.tick = k;
        (curve.ice.iter())
            .find(|(w, ..)| *w == water)
            .map_or((0, None), |&(_, um, formed)| (um, Some(formed)))
    }
}

impl IceCurves {
    /// Brings the snow cover up to tick `k` in the run with `seed` and `climate`, the run's
    /// (module docs): from bare ground at the season's start, tick by tick, each at the
    /// temperature of its middle under the climate's own weather (its spans included); worked
    /// out again from the start if `k` is in another season or before the tick it is at.
    /// Nothing without snow in the climate.
    pub(in crate::world) fn snow_to(&mut self, climate: &Climate, seed: u64, k: u64) {
        let Some(def) = climate.snow() else {
            return;
        };
        let start = ice::season_start(k * ice::TICK, climate) / ice::TICK;
        let curve = self.snow.get_or_insert_with(SnowCurve::default);
        if curve.start != start || curve.tick > k || curve.hours.is_empty() {
            *curve = SnowCurve {
                start,
                tick: start,
                ..SnowCurve::default()
            };
            curve.hours.push(0);
        }
        for j in curve.tick + 1..=k {
            // The tally at the start of each hour, as its first tick begins.
            if (j - start - 1).is_multiple_of(snow::TICKS_PER_HOUR) && j > start + 1 {
                curve
                    .hours
                    .push(u32::try_from(curve.total).unwrap_or(u32::MAX));
            }
            let moment = GameTime::from_seconds(ice::tick_moment(j));
            let fell = (crate::weather::snowfall(seed, moment, climate, None))
                .map_or(0, |w| snow::falls(w, def));
            // Bare ground and nothing falling: nothing to reckon, the air need not be asked.
            if fell == 0 && curve.pack.water == 0 {
                continue;
            }
            let air = crate::temperature::outdoors(seed, moment, climate, None);
            curve.pack = snow::tick(curve.pack, air, fell, def);
            curve.total += u64::from(fell);
        }
        curve.tick = k;
    }

    /// The snow cover as of the tick it was last brought to ([`IceCurves::snow_to`]); none
    /// before it is first asked for.
    pub(crate) fn cover(&self) -> Option<Cover<'_>> {
        self.snow.as_ref().map(|s| Cover {
            pack: s.pack,
            start: s.start * ice::TICK,
            total: s.total,
            hours: &s.hours,
        })
    }

    /// The tick the snow cover is worked out to, if it has been.
    pub(in crate::world) fn snow_tick(&self) -> Option<u64> {
        self.snow.as_ref().map(|s| s.tick)
    }

    /// Tests: the snow cover laid by hand as of tick `k`, `pack` deep, none fallen this season,
    /// so a test sets a depth without the weather that would make it. Kept until the clock
    /// reaches the next tick.
    #[cfg(test)]
    pub(in crate::world) fn lay_snow(&mut self, k: u64, pack: Pack) {
        self.snow = Some(SnowCurve {
            start: k,
            tick: k,
            pack,
            total: 0,
            hours: Vec::new(),
        });
    }
}

impl IceCurves {
    /// The leaves' sums at hour `h` (it ends at `h · HOUR`) in the run with `seed` and
    /// `climate`, the run's: from the year's start, hour by hour under the climate's own
    /// weather (its spans included); worked out again from the start if `h` is in another year
    /// or before the hour they are at. `None` without `[leaves]` in the climate.
    pub(in crate::world) fn leaves_to(
        &mut self,
        (climate, sky): (&Climate, &SkyDef),
        seed: u64,
        h: u64,
    ) -> Option<Sums> {
        let def = climate.leaves()?;
        let start = leaves::year_start(h * HOUR, sky);
        let curve = match self.leaves {
            Some(c) if c.start == start / HOUR && c.hour <= h => c,
            _ => LeafCurve {
                start: start / HOUR,
                autumn: leaves::autumn_from(start, sky, def),
                hour: start / HOUR,
                sums: Sums::default(),
            },
        };
        let sums = leaves::advance(curve.sums, curve.hour + 1..=h, seed, climate, curve.autumn);
        self.leaves = Some(LeafCurve {
            hour: h,
            sums,
            ..curve
        });
        Some(sums)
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
            level.set_ice((&content, &mut self.lights), p, ice.water, 0);
        }
    }

    /// Gives every cell of open water that freezes in loaded chunk `c` of level `id` the ice
    /// the weather alone gives it now, as the chunk is made or loaded (module docs), and brings
    /// its record's ice clock to now.
    pub(in crate::world) fn ice_as_weather_left_it(&mut self, id: &str, c: Chunk) {
        let content = self.content.clone();
        let (seed, now) = (self.state.seed, self.state.time);
        let climate = self.state.climate(&content);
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
        // With no special room on the level every cell has the level's own warmth.
        let flat = (level.rooms().is_empty()).then(|| level.warmth_at(&content, o).tenths());
        let cells = level.terrain.chunk(c).unwrap_or_default();
        let water: Vec<(Pos, TerrainId, i32)> = (cells.iter().enumerate())
            .filter(|(_, t)| content.terrain(**t).freeze.is_some())
            .map(|(i, t)| {
                let i = i as i32;
                let p = Pos::new(o.x + i % CHUNK, o.y + i / CHUNK);
                let warmth = flat.unwrap_or_else(|| level.warmth_at(&content, p).tenths());
                (p, *t, warmth)
            })
            .filter(|(p, _, _)| !level.ice.contains_key(p))
            .collect();
        // Each water at each warmth gets the same ice: worked out once for the chunk, by
        // (water, warmth), not again for each cell (#3416).
        // With the tick it formed, under the open sky (where the temperature is fixed, forever).
        let mut known: Vec<((TerrainId, i32), _)> = Vec::new();
        let mut iced = Vec::with_capacity(water.len());
        for (p, w, warmth) in water {
            let (um, formed) = match known.iter().find(|(key, _)| *key == (w, warmth)) {
                Some(&(_, ice)) => ice,
                None => {
                    let ice = match (fixed, content.terrain(w).freeze) {
                        (_, None) => (0, None),
                        (Some(t), Some(f)) => (
                            ice::settled(Temperature::from_tenths(t.tenths() + warmth), &f),
                            None,
                        ),
                        (None, Some(_)) => (self.ice_curves).outdoors(
                            &content,
                            (seed, climate),
                            (over, warmth),
                            w,
                            k,
                        ),
                    };
                    known.push(((w, warmth), ice));
                    ice
                }
            };
            if um > 0 {
                iced.push((p, w, um, formed));
            }
        }
        super::snow::bring_cover(&mut self.ice_curves, &self.state, &content);
        let cover = self.ice_curves.cover().unwrap_or(Cover::NONE);
        let Some(level) = self.state.levels.get_mut(id) else {
            return;
        };
        for (p, w, um, formed) in iced {
            level.set_ice((&content, &mut self.lights), p, w, um);
            if let Some(k) = formed {
                level.ice_formed(p, k);
            }
        }
        // A mark the snow has filled already says nothing: dropped now, as the clock would.
        level.drop_filled_marks(&cover);
        if let Some(record) = level.chunks.get_mut(&c) {
            record.ice_until = ice::tick_floor(now);
        }
    }
}
