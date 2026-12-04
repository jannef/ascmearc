//! Altars (`data/altars.toml`, the faiths' `altar_weight`, the dungeons' `altars` and
//! `altar_faith`): how often a generated altar is of each kind, by place, and of each faith; and
//! the road of heresy at the other side's altar (`piety.toml`'s `heresy`, `prayer.toml`'s
//! `heresy_strain` and `[wrath]`).

use super::util::{Term, link, percent_of};
use ascmearc_core::content::{
    Altar, AltarKindId, AltarWeights, Content, FaithId, OutcomeTier, table_total,
};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("altar-places.md", altar_places),
    ("altar-faiths.md", altar_faiths),
    ("heresy-road.md", heresy_road),
];

/// The kinds in the tables' column order: hallowed, unhallowed, crude, old.
const COLUMNS: [AltarKindId; 4] = [
    AltarKindId::Good,
    AltarKindId::Evil,
    AltarKindId::Crude,
    AltarKindId::Old,
];

/// The share of `table` that is `wanted`, as a percent.
fn share(table: &[(Altar, u32)], wanted: impl Fn(&Altar) -> bool) -> String {
    let part: u32 = (table.iter())
        .filter(|(a, _)| wanted(a))
        .map(|(_, w)| w)
        .sum();
    percent_of(part, table_total(table).max(1))
}

/// A row's shares of the four kinds.
fn shares(table: &[(Altar, u32)]) -> String {
    (COLUMNS.iter())
        .map(|&k| share(table, |a| a.kind() == k))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// The runs of floors of each dungeon whose altars are not drawn as everywhere else: the
/// dungeon's name and the floors (empty for the whole dungeon), with the table they draw by.
fn own_places(content: &Content) -> Vec<(String, Vec<(Altar, u32)>)> {
    let defaults = content.altars().weights;
    let mut out = Vec::new();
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
        let whole = runs.len() == 1;
        for (from, to, weights, faith) in runs {
            if weights == defaults && faith.is_none() {
                continue;
            }
            let floors = match (whole, from == to) {
                (true, _) => String::new(),
                (false, true) => format!(", floor {from}"),
                (false, false) => format!(", floors {from}–{to}"),
            };
            out.push((
                format!("{}{floors}", d.name),
                content.altar_table(&weights, faith),
            ));
        }
    }
    out
}

/// How often a generated altar is hallowed, unhallowed, crude, or old: everywhere by default,
/// then each run of floors of a dungeon that sets its own.
pub(super) fn altar_places(content: &Content) -> String {
    let defaults = content.altar_table(&content.altars().weights, None);
    let mut out = String::from(
        "| Place | Hallowed | Unhallowed | Crude | Old |\n|---|:---:|:---:|:---:|:---:|\n",
    );
    let _ = writeln!(out, "| Anywhere else | {} |", shares(&defaults));
    for (place, table) in own_places(content) {
        let _ = writeln!(out, "| {place} | {} |", shares(&table));
    }
    out
}

/// How often a generated altar is each faith's: anywhere else, and the places that draw it at
/// another share but never (the places where its kind is never drawn are `altar_places`'s).
pub(super) fn altar_faiths(content: &Content) -> String {
    let defaults = content.altar_table(&content.altars().weights, None);
    let places = own_places(content);
    let mut out = String::from(
        "| Faith | Anywhere else | In the dungeons that draw their own |\n|---|:---:|---|\n",
    );
    let mut row = |name: String, wanted: &dyn Fn(&Altar) -> bool| {
        let here = share(&defaults, wanted);
        let other: Vec<String> = (places.iter())
            .map(|(place, table)| (place, share(table, wanted)))
            .filter(|(_, s)| *s != here && *s != "0%")
            .map(|(place, s)| format!("{place}: {s}"))
            .collect();
        let other = if other.is_empty() {
            "—".to_string()
        } else {
            other.join("; ")
        };
        let _ = writeln!(out, "| {name} | {here} | {other} |");
    };
    for (id, def) in content.faiths().list() {
        let name = ascmearc_core::text::capitalized(&def.name);
        row(link(Term::Faith, &def.id, &name), &|a: &Altar| {
            a.faith == Some(id)
        });
    }
    row("An old altar, no faith's".into(), &|a: &Altar| {
        a.kind() == AltarKindId::Old
    });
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
    let (hit, most) = (piety.heresy.max(1), piety.most);
    let mut out = String::from(
        "| Your score with your god | Heretic prayers to be taken in | The wrath of each, prayed in a row |\n|---|:---:|---|\n",
    );
    // Each prayer's tier, in order; a run of three or more of one tier is said once with its
    // count ("great × 3"), so the long rows stay readable.
    let wrath = |n: i32| {
        let mut runs: Vec<(&str, usize)> = Vec::new();
        for k in 1..=n {
            let strain = u16::try_from(k)
                .unwrap_or(u16::MAX)
                .saturating_mul(prayer.heresy_strain);
            let name = tier(prayer.wrath.tier(strain));
            match runs.last_mut() {
                Some((last, count)) if *last == name => *count += 1,
                _ => runs.push((name, 1)),
            }
        }
        (runs.into_iter())
            .map(|(name, count)| match count {
                1 => name.to_string(),
                2 => format!("{name}, {name}"),
                _ => format!("{name} \u{d7} {count}"),
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let _ = writeln!(out, "| 0 or below | 1 | {} |", wrath(1));
    let mut n = 1;
    while (n - 1) * hit < most {
        let (from, to) = ((n - 1) * hit + 1, (n * hit).min(most));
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
            table.contains("| 901 to 1200 | 4 | minor, minor, moderate, great |"),
            "{table}"
        );
        // The last row ends at the top of the play range, a long run said with its count.
        assert!(
            table.contains("| 4801 to 5000 | 17 | minor, minor, moderate, great \u{d7} 14 |"),
            "{table}"
        );
    }

    #[test]
    fn every_faith_has_its_share_of_the_altars() {
        let content = ascmearc_assets::content().expect("content loads");
        let places = altar_places(&content);
        assert!(
            places.contains("| Anywhere else | 38.5% | 46.2% | 15.4% | 0% |"),
            "{places}"
        );
        assert!(
            places.contains("| Cealdhlāw | 0% | 0% | 0% | 100% |"),
            "{places}"
        );
        let faiths = altar_faiths(&content);
        assert_eq!(faiths.matches("| 7.7% |").count(), 13, "{faiths}");
        assert!(faiths.contains("Fennmynster, floors 1–4: 100%"), "{faiths}");
    }
}
