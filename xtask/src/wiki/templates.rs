//! The templates: the layers a body carries whatever its species,
//! with the bodies each fits and what it does, on the races page beside the lineages that give
//! them (the half-elf).

use super::talents::{effects_text, of_callings, talent_link};
use super::util::{Term, anchored, signed, stat_name};
use ascmearc_simulation::content::{
    Changes, Content, Layer, Practised, SkillRef, TalentId, TraitId, spoken,
};
use ascmearc_simulation::stats::Stat;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("templates.md", templates),
    ("callings.md", callings),
    ("calling-talents.md", calling_talents),
];

/// Every template in file order: the bodies it fits (the traits it needs and refuses), its pull
/// on alignment, what it does, and what it makes of a creature.
pub(super) fn templates(content: &Content) -> String {
    let book = content.talents();
    let mut out = String::from("| Template | Fits | What it does |\n|---|---|---|\n");
    let mut any = false;
    for template in content.templates().iter() {
        any = true;
        let def = book.get(template.talent);
        let calling = template.layer == Layer::Calling;
        let mut fits = match template.needs.is_empty() {
            true if calling => "a people that has the calling".to_string(),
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
            let and = if does.is_empty() { "" } else { "; " };
            let _ = write!(does, "{and}{}", makes(content, template.talent, changes));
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

/// What template `talent` makes of a creature, in words, with the peoples whose rank stands
/// otherwise.
fn makes(content: &Content, talent: TalentId, changes: &Changes) -> String {
    let own = content.called().filter_map(|id| {
        let def = content.creature(id);
        let made = def.layered.as_ref().filter(|l| l.templates == [talent])?;
        let by = def.level - content.born_level(def);
        (by != changes.levels)
            .then(|| format!(" (for the {}, {by})", content.creature(made.base).name))
    });
    let own: String = own.collect();
    let mut out = vec![format!(
        "makes a creature a \"{}\", of its own natural attacks and {}",
        changes.name.replace("{}", "…"),
        match changes.levels {
            0 => "level".to_string(),
            1 => format!("1 level above its people's{own}"),
            n => format!("{n} levels above its people's{own}"),
        }
    )];
    let scores = (changes.scores.iter()).map(|(s, n)| format!("{} {n}", stat_name(*s)));
    out.extend(scores);
    out.extend(changes.sight.map(|n| format!("sees {n} cells")));
    out.extend((changes.speed_most).map(|n| format!("speed {n} at most")));
    if changes.weight_percent != 100 {
        out.push(format!("{}% of the weight", changes.weight_percent));
    }
    if let Some(bare) = &changes.bare_attack {
        out.push(format!("a {} where it has no attack of its own", bare.name));
    }
    out.join(", ")
}

/// The talents only a calling gives, and what each does.
fn calling_talents(content: &Content) -> String {
    let mut out = String::from("| Talent | Effect |\n|---|---|\n");
    for def in of_callings(content) {
        let name = anchored(Term::Talent, &def.id, &def.name);
        let _ = writeln!(out, "| {name} | {} |", effects_text(content, def));
    }
    out
}

/// Every calling (`data/callings/`): what it adds to what its people have, what it learns easily
/// and hard, where its levels' rolls go, and its talents by level.
fn callings(content: &Content) -> String {
    let mut out = String::from(
        "| Calling | Adds | Easy to learn; hard to learn | Practises | Talents |\n\
         |---|---|---|---|---|\n",
    );
    let (book, weapons) = (content.talents(), content.weapon_skills());
    for class in content.callings() {
        let stats = (Stat::ALL.iter())
            .map(|&s| (stat_name(s), class.stats[s].min()))
            .filter(|(_, by)| *by != 0);
        let skills =
            (class.skills.iter()).map(|(id, by)| (content.skill(*id).name.clone(), by.min()));
        let known = (class.weapon_skills.iter().chain(&class.styles))
            .map(|(id, by)| (weapons.skill(*id).name.clone(), by.min()));
        let attack = (class.attack_skill).map(|by| ("what it attacks with".to_string(), by.min()));
        let adds: Vec<String> = (stats.chain(skills).chain(known).chain(attack))
            .map(|(name, by)| format!("{name} {}", signed(by)))
            .collect();
        let practises: Vec<&str> = (class.practises.iter())
            .map(|p| match p {
                Practised::Attack => "what it attacks with",
                Practised::Skill(SkillRef::Weapon(id)) => &weapons.skill(*id).name,
                Practised::Skill(SkillRef::Skill(id)) => &content.skill(*id).name,
                Practised::Skill(SkillRef::Spell(id)) => &content.spell(*id).name,
            })
            .collect();
        let talents: Vec<String> = (class.abilities.iter())
            .filter_map(|(level, id)| {
                let def = book.get(book.id(id)?);
                let name = talent_link(content, &def.id, &def.name);
                Some(format!("{name} at level {level}"))
            })
            .collect();
        let affinity = |easy| super::skills::affinity_list(content, &class.affinity, easy);
        let _ = writeln!(
            out,
            "| **{}** | {} | {}; {} | {} | {} |",
            class.name,
            adds.join(", "),
            affinity(true),
            affinity(false),
            practises.join(", then "),
            talents.join(", "),
        );
    }
    out
}
