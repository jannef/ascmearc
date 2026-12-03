//! Fire: what burns, how long, how long it takes to catch in each weather, and what it leaves
//! (each terrain's `burn` table), the harm of a burning cell, and the soot of a burnt-out one
//! (`data/rules/fire.toml`).

use super::util::{Term, capital, damage_link, link, word};
use ascmearc_core::content::{Burn, Content, TerrainId};
use ascmearc_core::weather::Weather;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("fire-burnable.md", burnable),
    ("fire-catch.md", catch),
    ("fire-harm.md", harm),
    ("fire-soot.md", soot),
];

/// The burnable terrains, `key` grouping those that share a row, in the order of their keys,
/// each row's names linked.
fn rows<K: Ord + Copy>(content: &Content, key: impl Fn(&Burn) -> K) -> Vec<(K, Vec<String>)> {
    let mut rows: Vec<(K, Vec<String>)> = Vec::new();
    for t in content.terrain_defs() {
        let Some(burn) = t.burn else {
            continue;
        };
        let name = link(Term::Terrain, &t.id, &capital(&t.name));
        let k = key(&burn);
        match rows.iter_mut().find(|(r, _)| *r == k) {
            Some((_, names)) => names.push(name),
            None => rows.push((k, vec![name])),
        }
    }
    rows.sort_by_key(|(k, _)| *k);
    rows
}

/// The terrain that burns, shortest fire first: how long it burns and what it leaves; terrain
/// that burns alike shares a row.
pub(super) fn burnable(content: &Content) -> String {
    let rows = rows(content, |b| (b.burns, b.leaves));
    if rows.is_empty() {
        return "Nothing burns in this content.\n".into();
    }
    let mut out = String::from("| What burns | Burns for | Leaves |\n|---|---:|---|\n");
    for ((burns, left), names) in rows {
        let _ = writeln!(
            out,
            "| {} | {burns} seconds | {} |",
            names.join(", "),
            leaves(content, left)
        );
    }
    out
}

/// How long each burnable terrain must stand beside fire before it catches, in each weather,
/// quickest first; terrain that catches alike shares a row.
pub(super) fn catch(content: &Content) -> String {
    let rows = rows(content, |b| Weather::ALL.map(|w| b.catch.under(w)));
    if rows.is_empty() {
        return "Nothing burns in this content.\n".into();
    }
    let mut out = String::from("| What burns |");
    for w in Weather::ALL {
        let _ = write!(out, " {} |", word(w.name(), "Bare"));
    }
    out.push_str("\n|---|---:|---:|---:|---:|\n");
    for (times, names) in rows {
        let _ = write!(out, "| {} |", names.join(", "));
        for t in times {
            let _ = write!(out, " {t} s |");
        }
        out.push('\n');
    }
    out
}

/// What a fire leaves, linked to its terrain row; none: the ground the feature stood on.
fn leaves(content: &Content, t: Option<TerrainId>) -> String {
    let Some(t) = t else {
        return "The ground it stood on".into();
    };
    let def = content.terrain(t);
    link(Term::Terrain, &def.id, &capital(&def.name))
}

/// The harm of a burning cell and how creatures treat fire.
pub(super) fn harm(content: &Content) -> String {
    let Some(rules) = content.fire() else {
        return "Fire does nothing in this content.\n".into();
    };
    let rows = [
        (
            "Harm",
            format!(
                "{} {} each turn you start in it and each step into it",
                rules.harm,
                damage_link(content, rules.damage_type)
            ),
        ),
        (
            "A creature's way through a burning cell",
            format!(
                "counts as {} steps longer, so it goes round when it can",
                rules.avoid
            ),
        ),
    ];
    let mut out = String::from("| Rule | Value |\n|---|---|\n");
    for (rule, value) in rows {
        let _ = writeln!(out, "| {rule} | {value} |");
    }
    out
}

/// The char a burnt-out cell leaves around it and on its own cell (`scorch.rs::burn_out`).
pub(super) fn soot(content: &Content) -> String {
    let Some(rules) = content.fire() else {
        return "Fire leaves no soot in this content.\n".into();
    };
    let rows = [
        ("Each floor cell beside it", rules.soot.to_string()),
        (
            "Each floor cell across a corner",
            (rules.soot / 2).to_string(),
        ),
        (
            "The side of a wall beside it",
            content.scorch().map_or_else(
                || "none".into(),
                |c| format!("{} % of the floor's share", c.wall),
            ),
        ),
        (
            "The floor a web, furniture, or a door burns away to",
            rules.burnt.to_string(),
        ),
    ];
    let mut out = String::from("| Where | Char |\n|---|---|\n");
    for (place, value) in rows {
        let _ = writeln!(out, "| {place} | {value} |");
    }
    out
}
