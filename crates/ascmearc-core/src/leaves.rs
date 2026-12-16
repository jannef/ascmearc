//! Leaves: the year of the deciduous trees and bushes (#3543; the numbers are `[leaves]` in
//! `data/weather.toml`, [`LeavesDef`]). Pines and the other evergreens keep theirs.
//!
//! **The phases**: bare, buds, mouse-ear (the first leaves, a haze of bright yellow-green),
//! fresh green, summer green, ruska (the autumn's yellow, orange, and red), thinning, and bare
//! again ([`Phase`]). Each is a terrain of its own (`[terrain.seasons]` on the plant in leaf,
//! [`crate::content::Seasons`]): its glyph, whether sight passes it, its shadow, and its name
//! are that terrain's; its colour moves through the phase.
//!
//! **Driven by the weather**, under the open sky, by two sums reckoned hour by hour (each at the
//! temperature of its middle, the weather's) from the last midwinter ([`year_start`]), like the
//! snow cover (`world/levels/ice_curve.rs` keeps them: a cache, never state):
//! - the **warm sum**: the degrees above `warm_above` an hour; it brings the buds, the
//!   mouse-ear, the fresh leaves, and summer's green as it passes each threshold;
//! - the **cold sum**: from the first day after midsummer shorter than `ruska_day` minutes of
//!   sun ([`autumn_from`]), the degrees below `cool_below` an hour; it turns the leaves, thins
//!   them, and brings them down.
//!
//! **Ten prototypes**: every plant follows one of [`PROTOTYPES`] delay classes, from early to
//! late, picked by a hash of its place and the run ([`prototype`]); a prototype's thresholds are
//! stretched or shrunk by up to `spread` percent, so the woods turn in a wave. The leaves are
//! worked out once a game hour for the ten prototypes alone ([`Leafing`]): each one's phase and
//! its progress through it ([`Leaf`]), never per plant or per turn. The phase decides the
//! terrain, so sight, the glyph, and the shadow switch at a threshold; the progress decides the
//! colour, lerped from the phase's colours toward the next phase's
//! ([`crate::content::Seasons::colour`]), so the ruska fades in from green through yellow,
//! orange, and red to brown. Integer math (the sun's day length aside, rounded to the second by
//! [`crate::light::Sun`]), so it is the same on every platform.

use crate::content::{Climate, Content, LeavesDef, SkyDef};
use crate::geom::Pos;
use crate::light::Sun;
use crate::temperature::{self, Temperature};
use crate::time::{DAY, GameTime, HOUR, MINUTE, YEAR};
use std::ops::RangeInclusive;

/// A phase of the leaves' year, in the order a year brings them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Phase {
    #[default]
    Bare,
    Buds,
    MouseEar,
    Fresh,
    Summer,
    Ruska,
    Thinning,
}

impl Phase {
    pub const ALL: [Phase; 7] = [
        Phase::Bare,
        Phase::Buds,
        Phase::MouseEar,
        Phase::Fresh,
        Phase::Summer,
        Phase::Ruska,
        Phase::Thinning,
    ];

    /// Its name in data (`[terrain.seasons]`).
    pub const fn id(self) -> &'static str {
        match self {
            Phase::Bare => "bare",
            Phase::Buds => "buds",
            Phase::MouseEar => "mouse_ear",
            Phase::Fresh => "fresh",
            Phase::Summer => "summer",
            Phase::Ruska => "ruska",
            Phase::Thinning => "thinning",
        }
    }
}

/// How many delay classes (prototypes) the plants follow, from the earliest to the latest.
pub const PROTOTYPES: usize = 10;

/// Where a prototype stands in the year: its phase, and how far through it, in thousandths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Leaf {
    pub phase: Phase,
    /// 0 as the phase begins, toward 1000 as the next one comes.
    pub progress: u16,
}

/// Each prototype's [`Leaf`], earliest first: worked out once a game hour.
pub type Leafing = [Leaf; PROTOTYPES];

/// The phases alone of a [`Leafing`]: what the terrain shows, which changes only at a threshold.
pub fn phases(leafing: &Leafing) -> [Phase; PROTOTYPES] {
    leafing.map(|l| l.phase)
}

/// What the player perceives of the leaves on a level under the open sky: the run's salt for
/// the prototypes ([`salt`]; not the seed) and each prototype's [`Leaf`] this hour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub salt: u32,
    pub leafing: Leafing,
}

impl Seen {
    /// The [`Leaf`] of the plant at `p`.
    pub fn at(&self, p: Pos) -> Leaf {
        self.leafing[prototype(p, self.salt)]
    }
}

/// The two sums, in tenths of a degree times hours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sums {
    /// The spring's warmth since midwinter.
    pub warm: u32,
    /// The autumn's cold since it began.
    pub cold: u32,
}

/// A place's hash, mixed with `salt`.
pub(crate) fn mix(p: Pos, salt: u32) -> u32 {
    let h = (p.x as u32).wrapping_mul(0x9e37_79b1) ^ (p.y as u32).wrapping_mul(0x85eb_ca77) ^ salt;
    let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 13)
}

/// The run's salt for the prototypes: a hash of its seed, so the snapshot can carry it without
/// the seed.
pub fn salt(seed: u64) -> u32 {
    let h = (seed ^ (seed >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let h = (h ^ (h >> 32)) as u32;
    h ^ 0x6c65_6166
}

/// The prototype of the plant at `p` in the run with `salt` ([`salt`]): `0` (earliest) to
/// [`PROTOTYPES`] − 1.
pub fn prototype(p: Pos, salt: u32) -> usize {
    mix(p, salt) as usize % PROTOTYPES
}

/// The moment at or before `time` (seconds since the epoch) from which the sums are reckoned:
/// noon of midwinter, half a year after `sky`'s midsummer; the epoch before the first.
pub fn year_start(time: u64, sky: &SkyDef) -> u64 {
    let midwinter = (u64::from(sky.midsummer) * DAY + YEAR / 2) % YEAR + DAY / 2;
    let this_year = time / YEAR * YEAR + midwinter;
    if this_year <= time {
        this_year
    } else {
        this_year.saturating_sub(YEAR)
    }
}

/// When the autumn of the year from `start` ([`year_start`]) begins: the start of the first day
/// after midsummer whose sun is up less than `def.ruska_day` minutes; never where none is.
pub fn autumn_from(start: u64, sky: &SkyDef, def: &LeavesDef) -> u64 {
    let midsummer = start + YEAR / 2 - DAY / 2;
    (0..YEAR / 2 / DAY)
        .map(|d| midsummer + d * DAY)
        .find(|&day| {
            let rise = Sun::next_rise(GameTime::from_seconds(day), sky);
            let set = rise.and_then(|r| Sun::next_set(r, sky).map(|s| s.since(r)));
            set.is_some_and(|up| up.as_seconds() < u64::from(def.ruska_day) * MINUTE)
        })
        .unwrap_or(u64::MAX)
}

/// The sums after an hour at temperature `t`, `autumn` or not (module docs).
pub fn step(sums: Sums, t: Temperature, autumn: bool, def: &LeavesDef) -> Sums {
    let above = |base: i8, t: i32| (t - i32::from(base) * 10).max(0) as u32;
    Sums {
        warm: sums.warm + above(def.warm_above, t.tenths()),
        cold: match autumn {
            true => sums.cold + above(-def.cool_below, -t.tenths()),
            false => sums.cold,
        },
    }
}

/// The sums after the hours `hours` (each ending at `hour · HOUR`) in the run with `seed` and
/// `climate` (the run's, its campaign's weather overrides included), the autumn from `autumn`
/// ([`autumn_from`]).
pub fn advance(
    sums: Sums,
    hours: RangeInclusive<u64>,
    seed: u64,
    climate: &Climate,
    autumn: u64,
) -> Sums {
    let Some(def) = climate.leaves() else {
        return sums;
    };
    hours.fold(sums, |sums, h| {
        let moment = GameTime::from_seconds(h * HOUR - HOUR / 2);
        let t = temperature::outdoors(seed, moment, climate, None);
        step(sums, t, moment.seconds() >= autumn, def)
    })
}

/// Where prototype `proto` stands under `sums` (module docs): its phase by the thresholds,
/// stretched by its lateness, and its progress through it, by the sum that leads to the next.
/// Bare after the autumn holds no progress; bare in the winter moves toward the buds.
pub fn leaf(sums: Sums, def: &LeavesDef, proto: usize) -> Leaf {
    let spread = i64::from(def.spread);
    let stretch = 100 - spread + 2 * spread * proto as i64 / (PROTOTYPES as i64 - 1);
    // Degree-days in tenths of a degree times hours, stretched by the prototype's lateness.
    let at = |dd: u16| (i64::from(dd) * 240 * stretch / 100) as u32;
    let (warm, cold) = (sums.warm, sums.cold);
    let through = |sum: u32, from: u32, to: u32| {
        let span = u64::from(to.saturating_sub(from).max(1));
        (u64::from(sum.saturating_sub(from)) * 1000 / span).min(999) as u16
    };
    let (phase, progress) = if cold >= at(def.bare) {
        (Phase::Bare, 0)
    } else if cold >= at(def.thinning) {
        (
            Phase::Thinning,
            through(cold, at(def.thinning), at(def.bare)),
        )
    } else if cold >= at(def.ruska) {
        (Phase::Ruska, through(cold, at(def.ruska), at(def.thinning)))
    } else if warm >= at(def.summer) {
        (Phase::Summer, through(cold, 0, at(def.ruska)))
    } else if warm >= at(def.fresh) {
        (Phase::Fresh, through(warm, at(def.fresh), at(def.summer)))
    } else if warm >= at(def.mouse_ear) {
        (
            Phase::MouseEar,
            through(warm, at(def.mouse_ear), at(def.fresh)),
        )
    } else if warm >= at(def.buds) {
        (Phase::Buds, through(warm, at(def.buds), at(def.mouse_ear)))
    } else {
        (Phase::Bare, through(warm, 0, at(def.buds)))
    };
    Leaf { phase, progress }
}

/// The phase of prototype `proto` under `sums`.
pub fn phase(sums: Sums, def: &LeavesDef, proto: usize) -> Phase {
    leaf(sums, def, proto).phase
}

/// Every prototype's [`Leaf`] under `sums`.
pub fn leafing(sums: Sums, def: &LeavesDef) -> Leafing {
    std::array::from_fn(|proto| leaf(sums, def, proto))
}

/// The sums at `time` in the run with `seed` under the shared climate (no campaign's
/// overrides), reckoned from the year's start.
pub fn sums_at(seed: u64, time: GameTime, content: &Content) -> Sums {
    let Some(def) = content.climate().leaves() else {
        return Sums::default();
    };
    let start = year_start(time.seconds(), content.sky());
    let autumn = autumn_from(start, content.sky(), def);
    advance(
        Sums::default(),
        start / HOUR + 1..=time.seconds() / HOUR,
        seed,
        content.climate(),
        autumn,
    )
}

/// The year of prototype `proto` in the run with `seed`, from the midwinter at or before
/// `from`: each phase after the first, bare, with the day it begins (the first noon it holds),
/// in the order they come. A phase the year never reaches is left out.
pub fn year(seed: u64, from: GameTime, content: &Content, proto: usize) -> Vec<(Phase, GameTime)> {
    let Some(def) = content.climate().leaves() else {
        return Vec::new();
    };
    let start = year_start(from.seconds(), content.sky());
    let autumn = autumn_from(start, content.sky(), def);
    let (mut sums, mut was, mut days) = (Sums::default(), Phase::Bare, Vec::new());
    for d in 0..YEAR / DAY {
        let noon = start + d * DAY;
        let from = (noon / HOUR).saturating_sub(23).max(start / HOUR + 1);
        sums = advance(sums, from..=noon / HOUR, seed, content.climate(), autumn);
        let now = phase(sums, def, proto);
        if now != was {
            days.push((now, GameTime::from_seconds(noon)));
            was = now;
        }
    }
    days
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No prototype strays from the sums.
    fn flat() -> LeavesDef {
        LeavesDef {
            warm_above: 5,
            buds: 10,
            mouse_ear: 20,
            fresh: 40,
            summer: 80,
            ruska_day: 780,
            cool_below: 10,
            ruska: 5,
            thinning: 20,
            bare: 40,
            spread: 0,
        }
    }

    /// The sums after `hours` hours at `t`, autumn or not.
    fn held(sums: Sums, t: i32, hours: u32, autumn: bool) -> Sums {
        (0..hours).fold(sums, |s, _| {
            step(s, Temperature::degrees(t), autumn, &flat())
        })
    }

    #[test]
    fn a_spring_of_warmth_brings_the_leaves_out_phase_by_phase() {
        let d = flat();
        // 10 °C is 5 degrees above `warm_above`: a degree-day every 4.8 hours.
        let mut sums = held(Sums::default(), 3, 24 * 30, false);
        assert_eq!(sums, Sums::default(), "nothing counts below 5 °C");
        assert_eq!(phase(sums, &d, 0), Phase::Bare);
        let mut seen = Vec::new();
        for _ in 0..24 * 20 {
            sums = held(sums, 10, 1, false);
            let now = phase(sums, &d, 0);
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        assert_eq!(
            seen,
            [
                Phase::Bare,
                Phase::Buds,
                Phase::MouseEar,
                Phase::Fresh,
                Phase::Summer
            ]
        );
        // The buds at 10 degree-days: 2 days of 5 degrees above.
        let buds = held(Sums::default(), 10, 48, false);
        assert_eq!(phase(buds, &d, 0), Phase::Buds);
        let almost = held(Sums::default(), 10, 47, false);
        assert_eq!(phase(almost, &d, 0), Phase::Bare);
    }

    #[test]
    fn the_autumns_cold_turns_thins_and_drops_them() {
        let d = flat();
        let summer = held(Sums::default(), 15, 24 * 30, false);
        assert_eq!(phase(summer, &d, 0), Phase::Summer);
        // Cold before the autumn begins counts for nothing.
        let early = held(summer, 2, 24 * 10, false);
        assert_eq!(phase(early, &d, 0), Phase::Summer);
        // 5 °C is 5 degrees below `cool_below`: 5 degree-days a day.
        let ruska = held(summer, 5, 24, true);
        assert_eq!(phase(ruska, &d, 0), Phase::Ruska);
        let thinning = held(summer, 5, 24 * 4, true);
        assert_eq!(phase(thinning, &d, 0), Phase::Thinning);
        let bare = held(summer, 5, 24 * 8, true);
        assert_eq!(phase(bare, &d, 0), Phase::Bare);
    }

    #[test]
    fn a_leaf_s_progress_runs_through_its_phase() {
        let d = flat();
        let warm = |dd: u32| Sums {
            warm: dd * 240,
            cold: 0,
        };
        // Buds from 10 to 20 degree-days: 0 at 10, half at 15.
        assert_eq!(
            leaf(warm(10), &d, 0),
            Leaf {
                phase: Phase::Buds,
                progress: 0
            }
        );
        assert_eq!(leaf(warm(15), &d, 0).progress, 500);
        // The winter's bare moves toward the buds; the autumn's holds still.
        assert_eq!(leaf(warm(5), &d, 0).progress, 500);
        let fallen = Sums {
            warm: 300 * 240,
            cold: 60 * 240,
        };
        assert_eq!(
            leaf(fallen, &d, 0),
            Leaf {
                phase: Phase::Bare,
                progress: 0
            }
        );
        // The ruska from 5 to 20 degree-days of cold: a third through at 10.
        let ruska = Sums {
            warm: 300 * 240,
            cold: 10 * 240,
        };
        assert_eq!(leaf(ruska, &d, 0).progress, 333);
    }

    #[test]
    fn the_late_prototypes_reach_each_threshold_after_the_early_ones() {
        let d = LeavesDef {
            spread: 18,
            ..flat()
        };
        // The earliest needs 18 % less, the latest 18 % more, the rest between, evenly.
        let buds = |dd: u32| Sums {
            warm: dd * 24,
            cold: 0,
        };
        assert_eq!(phase(buds(82), &d, 0), Phase::Buds);
        assert_eq!(phase(buds(81), &d, 0), Phase::Bare);
        assert_eq!(phase(buds(118), &d, PROTOTYPES - 1), Phase::Buds);
        assert_eq!(phase(buds(117), &d, PROTOTYPES - 1), Phase::Bare);
        let all = leafing(buds(100), &d);
        assert!(all.windows(2).all(|w| w[0].phase >= w[1].phase), "{all:?}");
    }

    #[test]
    fn a_plant_s_prototype_is_its_place_and_the_run_s() {
        let (a, b) = (salt(1), salt(2));
        let p = Pos::new(1234, -56);
        assert_eq!(prototype(p, a), prototype(Pos::new(1234, -56), a));
        // Over a square of the world every prototype has about a tenth of the plants.
        let mut counts = [0usize; PROTOTYPES];
        for x in 0..100 {
            for y in 0..100 {
                counts[prototype(Pos::new(x, y), a)] += 1;
            }
        }
        assert!(
            counts.iter().all(|&n| (900..1100).contains(&n)),
            "{counts:?}"
        );
        // Another run deals them out anew.
        let moved = (0..100)
            .filter(|&x| prototype(Pos::new(x, 3), a) != prototype(Pos::new(x, 3), b))
            .count();
        assert!(moved > 50, "{moved}");
    }

    #[test]
    fn a_plant_s_colour_moves_through_its_phase_to_the_next_one_s() {
        use crate::color::Rgb;
        use crate::content::{Seasons, TerrainId};
        let grey = Rgb::new(100, 100, 100);
        let green = Rgb::new(0, 200, 0);
        let (yellow, orange, red) = (
            Rgb::new(240, 200, 0),
            Rgb::new(240, 120, 0),
            Rgb::new(240, 40, 0),
        );
        let brown = Rgb::new(120, 80, 40);
        let one = |c: Rgb| vec![c];
        let year = Seasons {
            own: TerrainId(0),
            phases: [TerrainId(0); 7],
            stops: [
                one(grey),
                one(grey),
                one(green),
                one(green),
                one(green),
                vec![yellow, orange, red],
                one(brown),
            ],
        };
        let at = |phase, progress| year.colour(Leaf { phase, progress });
        // Each phase begins at its first colour.
        assert_eq!(at(Phase::Ruska, 0), yellow);
        assert_eq!(at(Phase::Thinning, 0), brown);
        // The ruska's three colours and the half-bare brown split it in thirds: a third in, orange.
        assert_eq!(at(Phase::Ruska, 334), orange);
        // Summer, half through (the first cold), halfway to the ruska's yellow.
        assert_eq!(at(Phase::Summer, 500), Rgb::new(120, 200, 0));
        // The half-bare brown, at its end, all but the bare grey; the year goes round.
        let end = at(Phase::Thinning, 999);
        let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
        assert!(
            near(end.r, 100) && near(end.g, 100) && near(end.b, 100),
            "{end:?}"
        );
    }

    #[test]
    fn the_year_starts_at_midwinter_noon() {
        let sky = SkyDef {
            midsummer: 170,
            ..SkyDef::default()
        };
        let midwinter = 350 * DAY + DAY / 2;
        assert_eq!(year_start(YEAR + midwinter, &sky), YEAR + midwinter);
        assert_eq!(year_start(YEAR + midwinter - 1, &sky), midwinter);
        assert_eq!(year_start(5 * DAY, &sky), 0);
    }
}
