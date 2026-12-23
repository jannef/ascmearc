// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The leaves' probes: the day of the year each phase of the leaves begins for a tree of middling
//! lateness (the two middle prototypes'), in the second year of the run's weather (seeds 1 to N),
//! reckoned as the game reckons it ([`ascmearc_simulation::leaves::year`]). Day 0 is Frostmere 1;
//! the table in `ranges.toml` says each range's date.

use super::{Probe, Unit};
use ascmearc_simulation::content::Content;
use ascmearc_simulation::geom::Pos;
use ascmearc_simulation::leaves::{PROTOTYPES, Phase, prototype, salt, year};
use ascmearc_simulation::time::{DAY, GameTime, YEAR};
use std::sync::Arc;

/// The phases a year brings after midwinter's bare, with their probe ids.
const PHASES: [(&str, Phase); 7] = [
    ("leaves_buds_day", Phase::Buds),
    ("leaves_mouse_ear_day", Phase::MouseEar),
    ("leaves_fresh_day", Phase::Fresh),
    ("leaves_summer_day", Phase::Summer),
    ("leaves_ruska_day", Phase::Ruska),
    ("leaves_thinning_day", Phase::Thinning),
    ("leaves_bare_day", Phase::Bare),
];

pub(super) fn probes() -> Vec<Probe> {
    (PHASES.into_iter())
        .map(|(id, phase)| Probe {
            id: id.into(),
            unit: Unit::Value,
            sample: Box::new(move |c, seed| {
                day(c, seed, phase, &[PROTOTYPES / 2 - 1, PROTOTYPES / 2])
            }),
        })
        .chain(std::iter::once(Probe {
            id: "leaves_bare_day_latest".into(),
            unit: Unit::Value,
            sample: Box::new(|c, seed| day(c, seed, Phase::Bare, &[PROTOTYPES - 1])),
        }))
        .chain(std::iter::once(Probe {
            id: "leaves_least_prototype".into(),
            unit: Unit::Percent,
            sample: Box::new(|_, seed| least(seed)),
        }))
        .collect()
}

/// The day of the second year on which `phase` begins in the run with `seed` (the autumn's bare,
/// not the winter's), for a tree of middling lateness: the mean of the two middle prototypes'
/// (or of `protos`).
fn day(content: &Arc<Content>, seed: u64, phase: Phase, protos: &[usize]) -> Option<f64> {
    let summer = GameTime::from_calendar(2, 6, 1, 0, 0)?;
    let mut sum = 0.0;
    for &proto in protos {
        let days = year(seed, summer, content, proto);
        let (_, at) = days.iter().rev().find(|(p, _)| *p == phase)?;
        sum += ((at.seconds() % YEAR) / DAY) as f64;
    }
    Some(sum / protos.len() as f64)
}

/// The share of the plants on a square of the world, 100 cells a side, that the prototype with
/// the fewest of them has in the run with `seed` (all even: a tenth).
fn least(seed: u64) -> Option<f64> {
    let salt = salt(seed);
    let mut counts = [0u32; PROTOTYPES];
    for i in 0..10_000 {
        counts[prototype(Pos::new(i % 100, i / 100), salt)] += 1;
    }
    counts.into_iter().min().map(|n| f64::from(n) / 10_000.0)
}
