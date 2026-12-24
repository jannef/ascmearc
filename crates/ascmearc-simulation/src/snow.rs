//! Snow: how the snow cover under the open sky grows while it snows, settles, and melts
//! (the numbers are `[snow]` in `data/weather.toml`, [`SnowDef`]).
//!
//! **When it snows**: while it rains or pours and the open air is at or below `snow_below`, the
//! rain falls as snow ([`crate::weather::snows`]). Nothing else changes: everything rain does,
//! snow does.
//!
//! **The pack**: one snow cover for the whole open sky, since the weather and the open air's
//! temperature are the same everywhere under it. It is two numbers, its water (µm) and its
//! density, reckoned tick by tick (the ice's [`crate::ice::TICK`], each at the temperature of its
//! middle) from bare ground at the last warm spell ([`crate::ice::season_start`]), like the ice
//! curves (`world/levels/ice_curve.rs`, which keep it: a cache, never state). Each tick:
//! - snow falling adds `light` or `heavy` water an hour, mixed in at the `fresh` density;
//! - the pack settles toward `settled`, `settle` percent of the gap an hour;
//! - above 0 °C it melts `melt` µm of water per degree a day, keeping its density.
//!
//! Its depth is its water over its density. A cell holds the pack's depth times its terrain's
//! `snow` percent, under the open sky only (`world/levels/snow.rs`), unless a [`Mark`] makes its
//! snow its own. Integer math only, so it is the same on every platform.

use crate::content::{Content, Form, SnowDef};
use crate::geom::Pos;
use crate::temperature::Temperature;
use crate::time::GameTime;
use crate::weather::Weather;

/// The densities are kept in thousandths of a kg/m³, so slow settling is not lost to rounding.
const MILLI: u64 = 1000;
/// Ticks an hour.
pub const TICKS_PER_HOUR: u64 = 3600 / crate::ice::TICK;
/// Ticks a day.
const TICKS_PER_DAY: u64 = 24 * TICKS_PER_HOUR;

/// The snow cover: its water and its density.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pack {
    /// Its water, in µm.
    pub water: u32,
    /// Its density, in thousandths of a kg/m³ (0 while there is no snow).
    pub density: u32,
}

impl Pack {
    /// Its depth in µm.
    pub fn depth(&self) -> u32 {
        depth(self.water, self.density)
    }

    /// Its depth in whole mm, rounded down.
    pub fn mm(&self) -> u32 {
        self.depth() / 1000
    }
}

/// How deep `water` µm of snow lies at `density` (thousandths of a kg/m³), in µm: water is
/// 1000 kg/m³.
pub fn depth(water: u32, density: u32) -> u32 {
    if water == 0 || density == 0 {
        return 0;
    }
    let um = u64::from(water) * 1000 * MILLI / u64::from(density);
    u32::try_from(um).unwrap_or(u32::MAX)
}

/// The water that falls as snow in one tick of `weather`, in µm: `light` an hour in rain,
/// `heavy` in heavy rain, none otherwise.
pub fn falls(weather: Weather, def: &SnowDef) -> u32 {
    let hour = match weather {
        Weather::Rain => def.light,
        Weather::HeavyRain => def.heavy,
        Weather::Clear | Weather::Overcast => 0,
    };
    (u64::from(hour) / TICKS_PER_HOUR) as u32
}

/// The pack after one tick at temperature `t`, with `fell` µm of water falling on it as snow
/// (module docs).
pub fn tick(pack: Pack, t: Temperature, fell: u32, def: &SnowDef) -> Pack {
    let fresh = u64::from(def.fresh) * MILLI;
    let settled = u64::from(def.settled) * MILLI;
    let (mut water, mut density) = (u64::from(pack.water), u64::from(pack.density));
    // Fresh snow mixes in by depth: the water of both over their depths together.
    if fell > 0 {
        let old = u64::from(depth(pack.water, pack.density));
        let new = u64::from(fell) * 1000 * MILLI / fresh;
        water += u64::from(fell);
        density = water * 1000 * MILLI / (old + new).max(1);
    }
    // It settles toward `settled`: `settle` percent of the gap an hour.
    if water > 0 && density < settled {
        density += (settled - density) * u64::from(def.settle) / (100 * TICKS_PER_HOUR);
    }
    // Above 0 °C it melts by the degree-day, keeping its density.
    let tenths = t.tenths();
    if tenths > 0 {
        let melt = u64::from(def.melt) * u64::from(tenths.unsigned_abs()) / (10 * TICKS_PER_DAY);
        water = water.saturating_sub(melt);
    }
    if water == 0 {
        return Pack::default();
    }
    Pack {
        water: u32::try_from(water).unwrap_or(u32::MAX),
        density: u32::try_from(density).unwrap_or(u32::MAX),
    }
}

/// A cell's own snow (`LevelState::snow_marks`): since `since` it holds the snow fallen since
/// over `water` µm of what lay before, at `density` or the pack's if denser. A step keeps all the
/// water and packs it ([`Cover::trodden`]); fire, heat, digging, and new ice keep none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Mark {
    pub since: GameTime,
    /// In µm of open ground's snow, before the cell's share.
    pub water: u32,
    /// In thousandths of a kg/m³.
    pub density: u32,
}

impl Mark {
    /// The snow cleared at `since`: only what falls after lies.
    pub fn cleared(since: GameTime) -> Mark {
        Mark {
            since,
            water: 0,
            density: 0,
        }
    }
}

/// The snow cover of the moment as the ice curves keep it (`world/levels/ice_curve.rs`): the
/// pack, and the running tally of the water fallen as snow this season (melt never takes from
/// it) with its value at the start of each hour of the season, so how much has fallen since a
/// moment is known (a footprint's, a stain's).
#[derive(Clone, Copy, Debug)]
pub struct Cover<'a> {
    pub pack: Pack,
    /// When the season began, in seconds ([`crate::ice::season_start`]).
    pub(crate) start: u64,
    /// The water fallen as snow since then, in µm.
    pub(crate) total: u64,
    /// The tally at the start of each hour of the season, in µm.
    pub(crate) hours: &'a [u32],
    /// The tick the cover is as of.
    pub(crate) tick: u64,
    /// The water melted in each of the last [`MELT_TICKS`] ticks, in µm, tick `k`'s at
    /// `k % MELT_TICKS`.
    pub(crate) melted: &'a [u32],
}

/// How many ticks back the melt is known: as long as the ground stays damp.
pub const MELT_TICKS: u64 = crate::weather::DAMP_LASTS / crate::ice::TICK + 1;

impl Cover<'_> {
    /// No snow at all.
    pub const NONE: Cover<'static> = Cover {
        pack: Pack {
            water: 0,
            density: 0,
        },
        start: 0,
        total: 0,
        hours: &[],
        tick: 0,
        melted: &[],
    };

    /// The water melting at `time`, within the last [`MELT_TICKS`], in µm an hour.
    pub fn melting(&self, time: GameTime) -> u32 {
        // Tick `k` stands for the ten minutes before it; the one under way melts as the last.
        let k = (time.seconds() / crate::ice::TICK + 1).min(self.tick);
        let um = self.melted.get((k % MELT_TICKS) as usize);
        um.map_or(0, |um| um * TICKS_PER_HOUR as u32)
    }

    /// The water fallen as snow since `time`, in µm: the tally now less the tally at the start
    /// of `time`'s hour (all of this season's for a moment before it began).
    pub fn fallen_since(&self, time: GameTime) -> u64 {
        let t = time.seconds();
        if t <= self.start {
            return self.total;
        }
        let tick = crate::ice::TICK;
        let hour = ((t / tick) - self.start / tick) / TICKS_PER_HOUR;
        let then = usize::try_from(hour)
            .ok()
            .and_then(|h| self.hours.get(h))
            .map_or(self.total, |&h| u64::from(h));
        self.total.saturating_sub(then)
    }

    /// The water and the depth of open ground's snow with `mark`, in µm: the snow fallen since
    /// it at the pack's density, never more than the pack (melt shrinks both), over the mark's
    /// water, never more than the rest of the pack; the pack without a mark.
    pub fn lying(&self, mark: Option<&Mark>) -> (u32, u32) {
        let Some(m) = mark else {
            return (self.pack.water, self.pack.depth());
        };
        let fresh = u32::try_from(self.fallen_since(m.since))
            .unwrap_or(u32::MAX)
            .min(self.pack.water);
        let old = m.water.min(self.pack.water - fresh);
        let deep = depth(fresh, self.pack.density) + depth(old, m.density.max(self.pack.density));
        (fresh + old, deep)
    }

    /// How far the snow lying as `mark` makes it is packed, from the pack's density (0) to
    /// `packed` (255): what shows a trail.
    pub fn packed_share(&self, mark: Option<&Mark>, def: &SnowDef) -> u8 {
        let (water, deep) = self.lying(mark);
        let (pack, packed) = (u64::from(self.pack.density), u64::from(def.packed) * MILLI);
        if deep == 0 || packed <= pack {
            return 0;
        }
        let density = u64::from(water) * 1000 * MILLI / u64::from(deep);
        (density.saturating_sub(pack).min(packed - pack) * 255 / (packed - pack)) as u8
    }

    /// The mark a step at `now` leaves on snow lying as `mark` makes it: its water, its density
    /// `tread` percent of the way to `packed`, so its depth falls with each step and never
    /// reaches zero. This hour's snow stays out of the mark, loose on top: it counts as fallen
    /// since ([`Cover::fallen_since`] counts by the hour). Only on a cell with snow.
    pub fn trodden(&self, mark: Option<&Mark>, now: GameTime, def: &SnowDef) -> Mark {
        let (water, deep) = self.lying(mark);
        let loose = u32::try_from(self.fallen_since(now)).map_or(water, |w| w.min(water));
        let water = water - loose;
        let deep = deep.saturating_sub(depth(loose, self.pack.density));
        let packed = u64::from(def.packed) * MILLI;
        let mut density = u64::from(water) * 1000 * MILLI / u64::from(deep.max(1));
        if density < packed {
            density += (packed - density) * u64::from(def.tread) / 100;
        }
        Mark {
            since: now,
            water,
            density: u32::try_from(density).unwrap_or(u32::MAX),
        }
    }
}

/// The share of the open ground's snow `p` on `level` holds with terrain `t` over `ground` there
/// (its cell's, as the caller knows it), in percent: the `snow` of what it stands
/// [`crate::ground::over`], under the open sky (sky-exposed, not [`crate::ground::roofed`]), none
/// elsewhere.
pub(crate) fn share(
    level: &crate::world::LevelState,
    content: &Content,
    p: Pos,
    (t, ground): (crate::content::TerrainId, Option<crate::content::TerrainId>),
) -> u32 {
    if crate::ground::roofed(content, (level, p), t, || ground)
        || !level.record_at(p).kind.is_sky_exposed()
    {
        return 0;
    }
    let def = content.terrain(t);
    // What lies flat keeps its own share of its ground's snow (none on acid).
    let kept = if def.form == Form::Lies {
        def.snow
    } else {
        100
    };
    let under = content.terrain(crate::ground::over(content, t, ground));
    u32::from(under.snow) * u32::from(kept) / 100
}

/// The snow at `p` on `level` under `cover`, in µm: the cell's [`share`] of open ground's snow
/// with its mark ([`Cover::lying`]).
pub(crate) fn on_cell(
    level: &crate::world::LevelState,
    content: &Content,
    cover: &Cover<'_>,
    p: Pos,
) -> u32 {
    if cover.pack.water == 0 {
        return 0;
    }
    let Some(&t) = level.terrain.get(p) else {
        return 0;
    };
    let share = u64::from(share(level, content, p, (t, level.ground_at(content, p))));
    let (_, lying) = cover.lying(level.snow_marks.get(&p));
    (u64::from(lying) * share / 100) as u32
}

/// Whether blood spilled at `spilled` on `p` is buried: the cell
/// holds snow, and the snow fallen on it since, as it fell (at the `fresh` density), is deeper
/// than `buries`. Fallen snow only grows, so a buried stain stays buried this season.
pub(crate) fn buries(
    level: &crate::world::LevelState,
    content: &Content,
    cover: &Cover<'_>,
    p: Pos,
    spilled: GameTime,
) -> bool {
    let (Some(def), Some(&t)) = (content.climate().snow(), level.terrain.get(p)) else {
        return false;
    };
    let share = u64::from(share(level, content, p, (t, level.ground_at(content, p))));
    let fallen = cover.fallen_since(spilled);
    // As it fell: its water over the fresh density, in µm, on this cell's share.
    let deep = fallen * 1000 / u64::from(def.fresh.max(1)) * share / 100;
    share > 0 && deep > u64::from(def.buries) * 10_000
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def() -> SnowDef {
        SnowDef {
            snow_below: 1,
            light: 150,
            heavy: 600,
            fresh: 100,
            settled: 350,
            settle: 1,
            packed: 450,
            tread: 40,
            melt: 3000,
            buries: 3,
            color: crate::color::Rgb::new(232, 238, 244),
            shade: crate::color::Rgb::new(208, 216, 230),
            band: Vec::new(),
        }
    }

    const FRESH: u32 = 100_000;
    const COLD: Temperature = Temperature::degrees(-5);

    #[test]
    fn snow_falls_at_the_fresh_density() {
        let d = def();
        assert_eq!(falls(Weather::Rain, &d), 25);
        assert_eq!(falls(Weather::HeavyRain, &d), 100);
        assert_eq!(falls(Weather::Overcast, &d), 0);
        let pack = tick(Pack::default(), COLD, 100, &d);
        // 100 µm of water at 100 kg/m³ is 1 mm of snow; it settles from the first tick.
        assert_eq!(pack.water, 100);
        let settled = FRESH + (350_000 - FRESH) / 600;
        assert_eq!(pack.density, settled);
        assert_eq!(pack.depth(), depth(100, settled));
    }

    #[test]
    fn fresh_snow_mixes_in_by_depth() {
        let d = def();
        // 10 mm of water at 300 kg/m³ (33.3 mm) and 1 mm of water fresh (10 mm): 11 mm of
        // water in 43.3 mm of snow.
        let old = Pack {
            water: 10_000,
            density: 300_000,
        };
        let pack = tick(old, COLD, 1000, &d);
        let mixed = (11_000u64 * 1_000_000 / (33_333 + 10_000)) as u32;
        assert_eq!(pack.water, 11_000);
        assert_eq!(pack.density, mixed + (350_000 - mixed) / 600);
    }

    #[test]
    fn the_pack_settles_toward_settled() {
        let d = def();
        let mut pack = Pack {
            water: 10_000,
            density: FRESH,
        };
        for _ in 0..TICKS_PER_DAY * 3 {
            pack = tick(pack, COLD, 0, &d);
        }
        // Halfway in about three days (1 % of the gap an hour).
        let half = (FRESH + 350_000) / 2;
        assert!(pack.density.abs_diff(half) < 10_000, "{}", pack.density);
        assert!(pack.density < 350_000 && pack.water == 10_000);
    }

    #[test]
    fn it_melts_by_the_degree_day_and_keeps_its_density() {
        let d = def();
        let pack = Pack {
            water: 10_000,
            density: 350_000,
        };
        // 3 mm of water per °C a day: at 2.4 °C a tick takes 3000 × 24 / 1440 = 50 µm.
        let after = tick(pack, Temperature::from_tenths(24), 0, &d);
        assert_eq!(
            after,
            Pack {
                water: 9_950,
                ..pack
            }
        );
        // At 0 °C nothing melts; all of it gone leaves no density behind.
        assert_eq!(tick(pack, Temperature::ZERO, 0, &d), pack);
        let thin = Pack {
            water: 10,
            density: 350_000,
        };
        assert_eq!(tick(thin, Temperature::degrees(5), 0, &d), Pack::default());
    }

    #[test]
    fn a_step_packs_the_snow_keeping_its_water() {
        let d = def();
        let cover = Cover {
            pack: Pack {
                water: 10_000,
                density: FRESH,
            },
            ..Cover::NONE
        };
        let now = GameTime::from_seconds(1);
        let once = cover.trodden(None, now, &d);
        let packed = 450_000;
        let density = FRESH + (packed - FRESH) * 40 / 100;
        assert_eq!((once.water, once.density), (10_000, density));
        assert_eq!(cover.lying(Some(&once)), (10_000, depth(10_000, density)));
        let twice = cover.trodden(Some(&once), now, &d);
        assert!(
            density < twice.density && twice.density < packed,
            "{}",
            twice.density
        );
        // Cleared snow holds only what has fallen since, none here.
        assert_eq!(cover.lying(Some(&Mark::cleared(now))), (0, 0));
        // How far it is packed from the pack's density toward `packed`.
        let share = |mark: Option<&Mark>| cover.packed_share(mark, &d);
        assert_eq!(share(None), 0, "as it fell");
        assert_eq!(share(Some(&once)), (140 * 255 / 350) as u8);
        assert_eq!(
            share(Some(&Mark {
                density: packed,
                ..once
            })),
            255
        );
        assert_eq!(share(Some(&Mark::cleared(now))), 0, "none lies");
    }

    #[test]
    fn a_step_while_it_snows_adds_no_water_and_never_loosens_the_snow() {
        let d = def();
        // 0.6 mm of water has fallen in this hour, 0.4 mm in the one before.
        let cover = Cover {
            pack: Pack {
                water: 5000,
                density: 200_000,
            },
            start: 0,
            total: 1000,
            hours: &[0, 400],
            ..Cover::NONE
        };
        let now = GameTime::from_seconds(3600 + 1800);
        let firm = Mark {
            since: GameTime::from_seconds(60),
            water: 4000,
            density: 440_000,
        };
        for (mark, water) in [(Mark::cleared(now), 600), (firm, 5000)] {
            let (mut mark, mut deep) = (mark, cover.lying(Some(&mark)).1);
            for _ in 0..5 {
                mark = cover.trodden(Some(&mark), now, &d);
                let lying = cover.lying(Some(&mark));
                assert_eq!(lying.0, water);
                assert!(lying.1 <= deep, "{} after {deep}", lying.1);
                deep = lying.1;
            }
        }
    }
}
