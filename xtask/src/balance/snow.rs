// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The snow probes (`docs/design/snow.md` §3, "The season it gives"): the snow on open ground
//! on a date of the winter and the spring, by the run's weather (seeds 1 to N), in cm. The pack is reckoned as
//! the game reckons it (`snow::tick` each ten-minute tick from bare ground at the season's
//! start under the climate's weather), so the table is the season the built-in climate gives.

use super::{Probe, Unit};
use ascmearc_core::content::Content;
use ascmearc_core::ice::{TICK, season_start, tick_moment};
use ascmearc_core::snow::{self, Pack};
use ascmearc_core::temperature::outdoors;
use ascmearc_core::time::GameTime;
use ascmearc_core::weather::snowfall;
use std::sync::Arc;

/// The dates of the season's table: (probe id, year, month, day). Year 1's autumn and year 2's
/// spring are one season.
const DATES: [(&str, u64, u32, u32); 8] = [
    ("snow_depth_darkening_15", 1, 11, 15),
    ("snow_depth_deepwinter_1", 1, 12, 1),
    ("snow_depth_frostmere_1", 2, 1, 1),
    ("snow_depth_thawmonth_15", 2, 2, 15),
    ("snow_depth_seedtide_1", 2, 3, 1),
    ("snow_depth_seedtide_15", 2, 3, 15),
    ("snow_depth_rainmoon_1", 2, 4, 1),
    ("snow_depth_greenleaf_1", 2, 5, 1),
];

pub(super) fn probes() -> Vec<Probe> {
    (DATES.into_iter())
        .map(|(id, year, month, day)| Probe {
            id: id.into(),
            unit: Unit::Value,
            sample: Box::new(move |c, seed| depth(c, seed, (year, month, day))),
        })
        .collect()
}

/// The pack's depth in cm at noon of the date in the run with `seed`.
fn depth(content: &Arc<Content>, seed: u64, (year, month, day): (u64, u32, u32)) -> Option<f64> {
    let climate = content.climate();
    let def = climate.snow()?;
    let at = GameTime::from_calendar(year, month, day, 12, 0)?;
    let k = at.seconds() / TICK;
    let start = season_start(at.seconds(), climate) / TICK;
    let mut pack = Pack::default();
    for j in start + 1..=k {
        let moment = GameTime::from_seconds(tick_moment(j));
        let fell = snowfall(seed, moment, climate, None).map_or(0, |w| snow::falls(w, def));
        if fell == 0 && pack.water == 0 {
            continue;
        }
        pack = snow::tick(pack, outdoors(seed, moment, climate, None), fell, def);
    }
    Some(f64::from(pack.depth()) / 10_000.0)
}
