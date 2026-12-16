// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! `cargo xtask balance [--seeds N] [--only TEXT] [--strict]`: the balance probes
//! (docs/dev/balance.md). Each probe is a named scenario run once per seed (seeds 1 to N, 200
//! unless given), measured as one number (a percent, or turns), and compared with its expected
//! range in `ranges.toml` beside this file. A report, not a gate: it exits 0 whatever it
//! measures, unless `--strict` is given and a probe is outside its range. Never run by
//! `cargo test` or CI: statistics over random draws are not tests (`ops/agents/rules.md`, "What a
//! test is").

mod chase;
mod classes;
mod decipher;
mod fight;
mod fixtures;
mod folk;
mod growth;
mod hunger;
mod items;
mod leaves;
mod loot;
mod noise;
mod rig;
mod school;
mod skills;
mod snow;
mod sound;
mod special_rooms;
mod stealth;
mod study;
mod swim;
mod tables;
mod woods;

use ascmearc_core::content::Content;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The expected ranges, by probe id.
const RANGES: &str = include_str!("ranges.toml");

/// One seed's run of a probe: its sample, or `None` when the run does not count.
pub(super) type Sample = Box<dyn Fn(&Arc<Content>, u64) -> Option<f64>>;

/// A probe: what one seed's run gives (`None`: the run does not count, as a fight still going at
/// its end), averaged over the seeds.
pub(super) struct Probe {
    pub id: String,
    pub unit: Unit,
    pub sample: Sample,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Unit {
    /// Samples of 0 or 1, shown as a percent.
    Percent,
    /// Samples counted in turns, shown as their mean.
    Turns,
    /// Samples in decibels, shown as their mean.
    Decibels,
    /// Samples of a value (a skill's, a ladder step), shown as their mean.
    Value,
}

/// A probe's expected range, and where it comes from (a design target or a measured band).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    range: [f64; 2],
    #[allow(dead_code)] // read by people: the range's reason
    from: String,
}

/// Every probe, in the order the table lists them.
fn all() -> Vec<Probe> {
    let mut all = stealth::probes();
    all.extend(fight::probes());
    all.extend(chase::probes());
    all.extend(swim::probes());
    all.extend(hunger::probes());
    all.extend(decipher::probes());
    all.extend(special_rooms::probes());
    all.extend(fixtures::probes());
    all.extend(study::probes());
    all.extend(school::probes());
    all.extend(folk::probes());
    all.extend(loot::probes());
    all.extend(tables::probes());
    all.extend(items::probes());
    all.extend(skills::probes());
    all.extend(classes::probes());
    all.extend(growth::probes());
    all.extend(noise::probes());
    all.extend(snow::probes());
    all.extend(woods::probes());
    all.extend(leaves::probes());
    all
}

fn ranges() -> Result<BTreeMap<String, Expected>, String> {
    toml::from_str(RANGES).map_err(|e| format!("balance/ranges.toml: {e}"))
}

pub fn run(args: &[String]) -> Result<(), String> {
    let (mut seeds, mut only, mut strict) = (200_u64, None, false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--strict" => strict = true,
            "--seeds" => {
                seeds = (args.next().and_then(|n| n.parse().ok()))
                    .filter(|&n| n > 0)
                    .ok_or("--seeds needs a count of 1 or more")?;
            }
            "--only" => only = Some(args.next().ok_or("--only needs text a probe id holds")?),
            other => return Err(format!("balance: unknown argument `{other}`")),
        }
    }
    let ranges = ranges()?;
    let probes: Vec<Probe> = (all().into_iter())
        .filter(|p| only.is_none_or(|o| p.id.contains(o.as_str())))
        .collect();
    let content = rig::content()?;
    let width = probes.iter().map(|p| p.id.len()).max().unwrap_or(5);
    println!(
        "{:width$} | {:>4} | {:>8} | {:>13} | flag",
        "probe", "n", "measured", "range"
    );
    println!("{:-<width$}-|------|----------|---------------|-----", "");
    let mut outside = 0;
    for probe in &probes {
        let expected = ranges
            .get(&probe.id)
            .ok_or_else(|| format!("probe `{}` has no range in balance/ranges.toml", probe.id))?;
        let samples: Vec<f64> = (1..=seeds)
            .filter_map(|s| (probe.sample)(&content, s))
            .collect();
        let measured = mean(&samples).map(|m| match probe.unit {
            Unit::Percent => 100.0 * m,
            Unit::Turns | Unit::Decibels | Unit::Value => m,
        });
        let flag = flag(measured, expected.range);
        outside += usize::from(!flag.is_empty());
        let [lo, hi] = expected.range;
        let shown = measured.map_or("-".into(), |m| match probe.unit {
            Unit::Decibels => format!("{m:.2}"),
            _ => format!("{m:.1}"),
        });
        let unit = match probe.unit {
            Unit::Percent => " %",
            Unit::Turns => " t",
            Unit::Decibels => "dB",
            Unit::Value => "  ",
        };
        println!(
            "{:width$} | {:>4} | {:>6}{unit} | {:>5} – {:<5} | {flag}",
            probe.id,
            samples.len(),
            shown,
            lo,
            hi
        );
    }
    verdict(outside, strict)
}

fn mean(samples: &[f64]) -> Option<f64> {
    (!samples.is_empty()).then(|| samples.iter().sum::<f64>() / samples.len() as f64)
}

/// `LOW` or `HIGH` when `measured` is outside `range` (ends included in it), `NONE` when no run
/// counted, else empty.
fn flag(measured: Option<f64>, [lo, hi]: [f64; 2]) -> &'static str {
    match measured {
        None => "NONE",
        Some(m) if m < lo => "LOW",
        Some(m) if m > hi => "HIGH",
        Some(_) => "",
    }
}

/// The command's result: always fine, unless `strict` and a probe was outside its range.
fn verdict(outside: usize, strict: bool) -> Result<(), String> {
    if strict && outside > 0 {
        Err(format!("{outside} probe(s) outside their range (--strict)"))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_probe_has_one_range_and_every_range_a_probe() {
        let ranges = ranges().expect("ranges.toml parses");
        let ids: Vec<String> = all().into_iter().map(|p| p.id).collect();
        let mut unique = ids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), ids.len(), "two probes share an id");
        assert_eq!(unique, ranges.keys().cloned().collect::<Vec<_>>());
    }

    #[test]
    fn every_range_runs_low_to_high() {
        for (id, e) in ranges().expect("ranges.toml parses") {
            assert!(e.range[0] <= e.range[1], "{id}: {:?}", e.range);
        }
    }

    #[test]
    fn a_measure_outside_its_range_is_flagged_and_its_ends_are_inside() {
        let range = [10.0, 20.0];
        assert_eq!(flag(Some(9.9), range), "LOW");
        assert_eq!(flag(Some(20.1), range), "HIGH");
        assert_eq!(flag(Some(10.0), range), "");
        assert_eq!(flag(Some(20.0), range), "");
        assert_eq!(flag(None, range), "NONE");
    }

    #[test]
    fn only_strict_fails_and_only_on_a_flag() {
        assert!(verdict(3, false).is_ok());
        assert!(verdict(0, true).is_ok());
        assert!(verdict(1, true).is_err());
    }
}
