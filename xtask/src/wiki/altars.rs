//! Altars (`data/altars.toml`, the dungeons' `altars` and `altar_faith`): how often a generated
//! altar is of each kind, by place; and the road of heresy at the other side's altar (`piety.toml`'s
//! `heresy`, `prayer.toml`'s `heresy_strain` and `[wrath]`).

use super::util::percent;
use ascmearc_core::alignment::Alignment;
use ascmearc_core::content::{AltarWeights, Content, FaithId, OutcomeTier};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("altar-places.md", altar_places),
    ("heresy-road.md", heresy_road),
];

/// A row's shares of the three kinds, hallowed, old, unhallowed.
fn shares(w: &AltarWeights) -> String {
    let total = f64::from(w.total().max(1));
    (Alignment::ALL.iter())
        .map(|&s| percent(f64::from(w.of(s)) * 100.0 / total))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// How often a generated altar is hallowed, old, or unhallowed: everywhere by default, then each
/// run of floors of a dungeon that sets its own, with the church its altars are named for.
pub(super) fn altar_places(content: &Content) -> String {
    let defaults = content.altars().weights;
    let mut out =
        String::from("| Place | Hallowed | Old | Unhallowed |\n|---|:---:|:---:|:---:|\n");
    let _ = writeln!(out, "| Anywhere else | {} |", shares(&defaults));
    let mut branches: Vec<_> = content.dungeons().collect();
    branches.sort_by(|a, b| a.name.cmp(&b.name));
    for d in branches {
        // Runs of floors with the same weights and church.
        let mut runs: Vec<(u32, u32, AltarWeights, Option<FaithId>)> = Vec::new();
        for depth in 1..=d.depth {
            let Some(plan) = d.plan(depth) else { continue };
            let key = (plan.altars, plan.altar_faith);
            match runs.last_mut() {
                Some(run) if (run.2, run.3) == key && run.1 + 1 == depth => run.1 = depth,
                _ => runs.push((depth, depth, key.0, key.1)),
            }
        }
        let own =
            |run: &&(u32, u32, AltarWeights, Option<FaithId>)| run.2 != defaults || run.3.is_some();
        let whole = runs.len() == 1;
        for (from, to, weights, faith) in runs.iter().filter(own) {
            let floors = match (whole, from == to) {
                (true, _) => String::new(),
                (false, true) => format!(", floor {from}"),
                (false, false) => format!(", floors {from}–{to}"),
            };
            let named = faith.map_or(String::new(), |f| format!(" ({}'s)", content.faith(f).name));
            let _ = writeln!(out, "| {}{floors}{named} | {} |", d.name, shares(weights));
        }
    }
    out
}

/// A wrath tier in words.
fn tier(tier: OutcomeTier) -> &'static str {
    match tier {
        OutcomeTier::Minor => "minor",
        OutcomeTier::Moderate => "moderate",
        OutcomeTier::Great => "great",
    }
}

/// How many heretic prayers it takes to leave a god, by the score with it, and the wrath of
/// each when they are prayed one after another (the strain rising by `heresy_strain` each time,
/// from none).
pub(super) fn heresy_road(content: &Content) -> String {
    let (Some(piety), Some(prayer)) = (content.piety(), content.prayer()) else {
        return String::new();
    };
    let (hit, normal) = (piety.heresy.max(1), piety.normal);
    let mut out = String::from(
        "| Your score with your god | Heretic prayers to be taken in | The wrath of each, prayed in a row |\n|---|:---:|---|\n",
    );
    let wrath = |n: i32| {
        (1..=n)
            .map(|k| {
                let strain = u16::try_from(k)
                    .unwrap_or(u16::MAX)
                    .saturating_mul(prayer.heresy_strain);
                tier(prayer.wrath.tier(strain))
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let _ = writeln!(out, "| 0 or below | 1 | {} |", wrath(1));
    let mut n = 1;
    while (n - 1) * hit < normal {
        let (from, to) = ((n - 1) * hit + 1, (n * hit).min(normal));
        let _ = writeln!(out, "| {from} to {to} | {n} | {} |", wrath(n));
        n += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_road_of_heresy_follows_the_data() {
        let content = ascmearc_assets::content().expect("content loads");
        let table = heresy_road(&content);
        assert!(table.contains("| 0 or below | 1 | minor |"), "{table}");
        assert!(table.contains("| 1 to 300 | 1 | minor |"), "{table}");
        assert!(
            table.contains("| 601 to 900 | 3 | minor, minor, moderate |"),
            "{table}"
        );
        assert!(
            table.contains("| 901 to 1000 | 4 | minor, minor, moderate, great |"),
            "{table}"
        );
    }
}
