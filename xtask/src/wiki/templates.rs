//! The templates: the layers a body carries whatever its species,
//! with the bodies each fits and what it does, on the races page beside the lineages that give
//! them (the half-elf).

use super::talents::effects_text;
use super::util::{Term, anchored, stat_name};
use ascmearc_simulation::content::{Changes, Content, TraitId, spoken};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[("templates.md", templates)];

/// Every template in file order: the bodies it fits (the traits it needs and refuses), its pull
/// on alignment, what it does, and what it makes of a creature.
pub(super) fn templates(content: &Content) -> String {
    let book = content.talents();
    let mut out = String::from("| Template | Fits | What it does |\n|---|---|---|\n");
    let mut any = false;
    for template in content.templates().iter() {
        any = true;
        let def = book.get(template.talent);
        let mut fits = match template.needs.is_empty() {
            true => "any body".to_string(),
            false => format!(
                "a body with the trait {}",
                named(content, &template.needs, " and ")
            ),
        };
        if !template.refuses.is_empty() {
            let _ = write!(
                fits,
                "; never one with the trait {}",
                named(content, &template.refuses, " or ")
            );
        }
        let mut does = effects_text(content, def);
        if let Some(changes) = &template.creature {
            let _ = write!(does, "; {}", makes(changes));
        }
        if template.alignment != 0 {
            let _ = write!(
                does,
                "; alignment {:+} once, as it is given",
                template.alignment
            );
        }
        let _ = writeln!(
            out,
            "| {} | {fits} | {does} |",
            anchored(Term::Talent, &def.id, &def.name),
        );
    }
    if !any {
        return "There are no templates.\n".into();
    }
    out
}

/// The traits `ids`, each linked to its row.
fn named(content: &Content, ids: &[TraitId], and: &str) -> String {
    let link = |&t: &TraitId| {
        let id = content.trait_name(t);
        let page = match content.traits()[t.place()].means {
            Some(_) => "creature-traits.md",
            None => "quests.md",
        };
        format!("[{}]({page}#trait-{id})", spoken(id))
    };
    ids.iter().map(link).collect::<Vec<_>>().join(and)
}

/// What a template makes of a creature, in words.
fn makes(changes: &Changes) -> String {
    let mut out = vec![format!(
        "makes a creature a \"{}\", of its own level and natural attacks",
        changes.name.replace("{}", "…")
    )];
    let scores = (changes.scores.iter()).map(|(s, n)| format!("{} {n}", stat_name(*s)));
    out.extend(scores);
    out.extend(changes.sight.map(|n| format!("sees {n} cells")));
    out.extend((changes.speed_most).map(|n| format!("speed {n} at most")));
    if changes.weight_percent != 100 {
        out.push(format!("{}% of the weight", changes.weight_percent));
    }
    if !changes.immune.is_empty() {
        out.push(format!("immune to {}", changes.immune.join(", ")));
    }
    if let Some(bare) = &changes.bare_attack {
        out.push(format!("a {} where it has no attack of its own", bare.name));
    }
    out.join(", ")
}
