//! The familiar (`data/familiars.toml`): the beasts each familiar spell's tier calls, the growth
//! table of the small beasts only a familiar is, and the rules in words.

use super::companions::{beast, growth_table};
use super::util::{Term, link};
use ascmearc_core::content::{Content, CreatureId};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("familiar-beasts.md", beasts),
    ("familiar-growth.md", growth),
    ("familiar-rules.md", rules),
];

/// The beasts the first tier's spell calls, by the caster's race.
pub(super) fn beasts(content: &Content) -> String {
    let Some(first) = content.familiars().and_then(|r| r.tier(1)) else {
        return String::new();
    };
    let mut out = String::from("| Race | Beasts |\n|---|---|\n");
    for (race, list) in &first.by_race {
        let name = content.race(race).map_or(race.clone(), |r| r.name.clone());
        let beasts: Vec<String> = list.iter().map(|&b| beast(content, b)).collect();
        let _ = writeln!(
            out,
            "| {} | {} |",
            link(Term::Race, race, &name),
            beasts.join(", ")
        );
    }
    out.push_str("\nThe beast's level is in brackets.\n");
    out
}

/// The growth table of the beasts a familiar may be that no one tames: the rest are in
/// the companions' table.
pub(super) fn growth(content: &Content) -> String {
    let Some(rules) = content.familiars() else {
        return String::new();
    };
    let mut beasts: Vec<CreatureId> = (rules.every_kind().into_iter())
        .filter(|&id| !content.creature(id).tameable)
        .collect();
    beasts.sort_by_key(|&id| {
        let def = content.creature(id);
        (def.level, def.name.clone())
    });
    growth_table(content, &beasts)
}

/// The familiar's rules in words and numbers.
pub(super) fn rules(content: &Content) -> String {
    let Some(r) = content.familiars() else {
        return String::new();
    };
    let spell = content.spell(r.touch);
    let status = spell
        .effect
        .status
        .map(|(status, _)| content.status(status));
    let rows = [
        (
            "The touch",
            format!(
                "its melee hit on a creature that lives lays {} at the degrees its master would \
                 cast {} now, and its master is its giver",
                status.map_or(String::new(), |s| link(Term::Status, &s.id, &s.name)),
                spell.name,
            ),
        ),
        (
            "Its master's other hexes",
            "each on the creature it hit starts afresh at its own degree, when it is one that \
             stacks by refreshing"
                .to_string(),
        ),
        (
            "Its nose",
            format!(
                "with [Familiar's senses](#familiars-senses), it finds foes for its master \
                 within {} cells, or its kind's Nose where that is farther",
                r.nose
            ),
        ),
        (
            "Its level by the call",
            format!(
                "{} levels above yours for each rung of the spell that called it, up to rung \
                 {}; it keeps the lead as you level",
                r.rung_grade, r.graded_rungs
            ),
        ),
        (
            "Names",
            format!("one of {}: {}", r.names.len(), r.names.join(", ")),
        ),
    ];
    let mut out = String::from("| Rule | What it is |\n|---|---|\n");
    for (name, text) in rows {
        let _ = writeln!(out, "| {name} | {text} |");
    }
    out
}
