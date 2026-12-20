//! The familiar (`data/familiars.toml`): the beasts each familiar spell's tier calls, the growth
//! table of the small beasts only a familiar is, the tiers, and the rules in words.

use super::companions::{beast, growth_table};
use super::util::{Term, link};
use ascmearc_core::content::{Content, CreatureId, Trait};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("familiar-beasts.md", beasts),
    ("familiar-growth.md", growth),
    ("familiar-rules.md", rules),
    ("familiar-tiers.md", tiers),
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
        .filter(|&id| !content.kind_has(id, Trait::Tameable))
        .collect();
    beasts.sort_by_key(|&id| {
        let def = content.creature(id);
        (def.level, def.name.clone())
    });
    growth_table(content, &beasts)
}

/// The familiar spells' tiers: the spell, the beasts of the tiers above the first (the first's
/// are by race, `beasts`), and what each adds.
pub(super) fn tiers(content: &Content) -> String {
    let Some(rules) = content.familiars() else {
        return String::new();
    };
    let mut out = String::from("| Tier | Spell | Beasts | Adds |\n|---|---|---|---|\n");
    for (at, tier) in rules.tiers.iter().enumerate() {
        let number = u8::try_from(at + 1).unwrap_or(u8::MAX);
        let spell = (content.spells().iter())
            .find(|s| s.effect.familiar == Some(number))
            .map_or(String::new(), |s| link(Term::Spell, &s.id, &s.name));
        let beasts = if tier.by_race.is_empty() {
            let list: Vec<String> = tier.list.iter().map(|&b| beast(content, b)).collect();
            list.join(", ")
        } else {
            "by your race (below)".to_string()
        };
        let mut adds = Vec::new();
        if number == 1 {
            adds.push("the touch, the hunt".to_string());
        }
        if tier.adds.senses {
            adds.push("[its senses](#a-greater-familiars-senses)".to_string());
        }
        if tier.adds.bite > 0 {
            adds.push("[the bite](#the-bite)".to_string());
        }
        if tier.adds.tithe.is_some() {
            adds.push("[the tithe](#the-tithe)".to_string());
        }
        let _ = writeln!(
            out,
            "| {number} | {spell} | {beasts} | {} |",
            adds.join(", ")
        );
    }
    out.push_str("\nEach tier also has every power of the tiers below it. The beast's level is in brackets.\n");
    out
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
                "for the master of a [greater familiar](#a-greater-familiars-senses), it finds \
                 foes within {} cells, or its kind's Nose where that is farther",
                r.nose
            ),
        ),
        (
            "The bite",
            format!(
                "a greater familiar's hit does {} more damage to a creature under a hex of its \
                 master's",
                r.powers(u8::MAX).bite
            ),
        ),
        (
            "The tithe",
            format!(
                "while a fiend familiar lives, a creature dying under its master's hex pays her \
                 its level divided by {} in mana (rounded down, at least 1)",
                r.powers(u8::MAX).tithe.unwrap_or(1)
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
        ("The top rung", top_rung(content, r)),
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

/// The top rung's row: the template a familiar called above the graded rungs takes, by its
/// caster's lean, linked to its row on the races page.
fn top_rung(content: &Content, r: &ascmearc_core::content::FamiliarRules) -> String {
    let template = |id: &Option<String>| {
        let def = (id.as_deref())
            .and_then(|id| content.talents().id(id))
            .map(|t| content.talents().get(t));
        def.map_or("none".to_string(), |d| {
            format!("[{}](races.md#talent-{})", d.name, d.id.replace('_', "-"))
        })
    };
    format!(
        "called at rung {} or higher, it takes the template {} if you are good (an alignment \
         score of 1 or more), {} if you are evil (-1 or less), and none at exactly 0; a body the \
         template does not fit, such as a fiend's, takes none",
        r.graded_rungs + 1,
        template(&r.templates.good),
        template(&r.templates.evil),
    )
}
