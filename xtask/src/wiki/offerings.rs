//! Offerings (`data/piety.toml` `[sacrifice]`, `offerings`, and `offences`, each faith's own
//! rows): what an offering on an altar buys, what each god takes and at what share of its worth,
//! and what offends each. The game says none of it; the wiki states every number.

use ascmearc_core::content::offering::{ANY, Rows};
use ascmearc_core::content::{Content, Offerings, OutcomeTier};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("offences.md", offences),
    ("offerings.md", offerings),
    ("offerings-rates.md", offerings_rates),
];

/// What each god takes, its side's rows and its own merged, a row per share of the worth: the
/// things named by their class (or object), lower-case.
pub(super) fn offerings(content: &Content) -> String {
    let Some(rules) = content.piety().filter(|p| p.sacrifice.is_some()) else {
        return "No god takes an offering.\n".into();
    };
    let mut out = String::from("| God | Takes | Counts for |\n|---|---|:---:|\n");
    for (id, def) in content.faiths().list() {
        let Some(table) = rules.table(id) else {
            continue;
        };
        let god = ascmearc_core::text::capitalized(&def.name);
        for (worth, things) in by_worth(content, &table.offerings).into_iter().rev() {
            let _ = writeln!(out, "| {god} | {} | {worth} % |", things.join(", "));
        }
    }
    out
}

/// The things `offerings` takes, grouped by the percent of their worth they count for, each
/// group in the order of [`things`].
fn by_worth(content: &Content, offerings: &Offerings) -> BTreeMap<u16, Vec<String>> {
    let mut out: BTreeMap<u16, Vec<String>> = BTreeMap::new();
    for (name, worth) in things(content, offerings) {
        out.entry(worth).or_default().push(name);
    }
    out
}

/// Each row of `rows` with the thing it names, lower-case: the classes' first, then the
/// objects', the corpses', and the living's.
fn things<V: Copy>(content: &Content, rows: &Rows<V>) -> Vec<(String, V)> {
    let classes =
        (rows.classes.iter()).map(|(&c, &v)| (content.item_class(c).name.to_lowercase(), v));
    let objects = (rows.objects.iter()).map(|(&o, &v)| (content.object(o).name.clone(), v));
    let corpses = (rows.corpses.iter()).map(|(t, &v)| (corpse(t), v));
    let alive = (rows.living.iter()).map(|(t, &v)| (living(t), v));
    classes.chain(objects).chain(corpses).chain(alive).collect()
}

/// A corpse row's thing: "any corpse", "a spider's corpse".
fn corpse(tag: &str) -> String {
    match tag {
        ANY => "any corpse".into(),
        tag => format!("a {}'s corpse", tag.replace('-', " ")),
    }
}

/// A living row's thing: "any living creature", "a living spider".
fn living(tag: &str) -> String {
    match tag {
        ANY => "any living creature".into(),
        tag => format!("a living {}", tag.replace('-', " ")),
    }
}

/// What offends each god, its side's rows and its own merged: a row per offence, with the strain
/// it adds and the least wrath it brings.
pub(super) fn offences(content: &Content) -> String {
    let Some(rules) = content.piety().filter(|p| p.sacrifice.is_some()) else {
        return "No god takes an offering.\n".into();
    };
    let mut out =
        String::from("| God | Offended by | Strain | Wrath at least |\n|---|---|:---:|:---:|\n");
    for (id, def) in content.faiths().list() {
        let Some(table) = rules.table(id) else {
            continue;
        };
        let god = ascmearc_core::text::capitalized(&def.name);
        for (thing, offence) in things(content, &table.offences) {
            let least = match offence.least {
                OutcomeTier::Minor => "minor",
                OutcomeTier::Moderate => "moderate",
                OutcomeTier::Great => "great",
            };
            let strain = offence.strain;
            let _ = writeln!(out, "| {god} | {thing} | {strain} | {least} |");
        }
    }
    out
}

/// What an offering buys: the gold to a point of piety, each other coin's rate, the strain it
/// eases, and from where it is taken gladly.
pub(super) fn offerings_rates(content: &Content) -> String {
    let Some(rules) = content.piety().and_then(|p| p.sacrifice.as_ref()) else {
        return "No god takes an offering.\n".into();
    };
    let mut out = String::from("| An offering | Amount |\n|---|:---:|\n");
    let _ = writeln!(
        out,
        "| Worth in gold for each point of piety | {} |",
        rules.gold
    );
    let _ = writeln!(
        out,
        "| A corpse's worth in gold, for each level of its creature | {} |",
        rules.corpse
    );
    let _ = writeln!(
        out,
        "| A living creature's worth in gold, for each level | {} |",
        rules.living
    );
    for (&coin, &per) in &rules.coins {
        let name = &content.object(coin).plural;
        let _ = writeln!(out, "| {} worth one gold coin | {per} |", capital(name));
    }
    let _ = writeln!(
        out,
        "| Strain eased, for each point of piety | {} |",
        f64::from(rules.ease) / 100.0
    );
    let _ = writeln!(
        out,
        "| Piety from which the offering is taken gladly | {} |",
        rules.great
    );
    out
}

fn capital(s: &str) -> String {
    ascmearc_core::text::capitalized(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_is_made_from_the_data() {
        let content = ascmearc_assets::content().expect("content");
        let gods = offerings(&content);
        assert!(
            gods.contains("| The Mynster | light sources, potions, coins | 100 % |"),
            "{gods}"
        );
        assert!(gods.contains("| The Reckoner | coins | 200 % |"), "{gods}");
        assert!(gods.contains("| The Glimmering | gems | 150 % |"), "{gods}");
        assert!(
            gods.contains("| The Big Ones | food, coins | 100 % |"),
            "{gods}"
        );
        assert!(!gods.contains("Frogs"), "{gods}");
        let rates = offerings_rates(&content);
        assert!(
            rates.contains("| Worth in gold for each point of piety | 10 |"),
            "{rates}"
        );
        assert!(
            rates.contains("| Copper coins worth one gold coin | 10 |"),
            "{rates}"
        );
        assert!(
            rates.contains("| Strain eased, for each point of piety | 1 |"),
            "{rates}"
        );
        assert!(rates.contains("taken gladly | 50 |"), "{rates}");
        assert!(
            rates.contains("each level of its creature | 10 |"),
            "{rates}"
        );
        assert!(rates.contains("for each level | 30 |"), "{rates}");
        // Corpses and the living; a faith's row of 0 over its side's.
        assert!(
            gods.contains("| The Never-Full | any corpse | 200 % |"),
            "{gods}"
        );
        assert!(
            gods.contains("| The Howl | any living creature | 150 % |"),
            "{gods}"
        );
        assert!(
            !gods.contains("| The Reckoner | a sapient's corpse"),
            "{gods}"
        );
        let bad = offences(&content);
        assert!(
            bad.contains("| The Weaver | a spider's corpse | 200 | minor |"),
            "{bad}"
        );
        assert!(
            bad.contains("| The Old Scales | a dragon's corpse | 500 | moderate |"),
            "{bad}"
        );
        assert!(
            bad.contains("| The Howl | flask of holy water | 100 | minor |"),
            "{bad}"
        );
    }
}
