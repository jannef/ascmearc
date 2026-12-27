//! Talents: every tree with its talents, their prerequisites and their rules
//! in full (the game says them in words), and the talents by system.

use super::util::{Term, anchored, link, signed};
use super::weapon_abilities::written_power;
use ascmearc_simulation::content::{
    ClassDef, Content, Keep, KitLineSpec, Need, Ref, ResourceDef, SignActive, SpellData,
    SpellModSpec, StatusDef, StatusId, TalentDef, TalentEffect, TreeId,
};
use ascmearc_simulation::talent::{CraftEffect, FortuneEffect, MagicEffect, SignEffect};
use std::fmt::Write as _;

mod ally;
mod beast;
mod craft;
mod defence;
mod delving;
mod faith;
mod fortune;
mod growth;
mod hunger;
mod magic;
mod martial;
mod movement;
mod offence;
mod resource;
mod senses;
mod sign;
mod slots;
mod song;
mod stealth;
mod vigour;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("talents-creation.md", creation),
    ("talents-origins.md", talents_origins),
    ("talents-body.md", talents_body),
    ("talents-fighting.md", talents_fighting),
    ("talents-exploring.md", talents_exploring),
    ("talents-mind.md", talents_mind),
    ("talents-racial.md", racial),
    ("talents-heirlooms.md", heirlooms),
    ("crafts-trades.md", trades),
    ("talents-by-system.md", by_system),
    ("class-levels.md", class_levels),
];

/// The tree of the birth signs' gifts: on the horoscope page, not the talents page.
const STARS: &str = "stars";

/// The pages the pickable trees are on (the talents page split by tree group), each with
/// its trees in display order. Every pickable tree is on one (a test checks).
const PAGES: [(&str, &[&str]); 5] = [
    ("talents-origins.md", &["heritage", "crafts", "racial"]),
    ("talents-body.md", &["vigour", "might", "finesse", "grit"]),
    ("talents-fighting.md", &["weaponcraft", "guard"]),
    ("talents-exploring.md", &["shadow", "wayfarer", "delver"]),
    ("talents-mind.md", &["scholar", "spellcraft"]),
];

/// The page pickable tree `tree` (its id) is on, by [`PAGES`].
fn tree_page(tree: &str) -> Option<&'static str> {
    (PAGES.iter())
        .find(|(_, trees)| trees.contains(&tree))
        .map(|&(page, _)| page)
}

/// The page a talent's row is on: a birth sign's gift on the horoscope page, a class
/// ability in its first class's level table, on that class's page, a profane gift on the profane gifts page, a craving's talent in the craving's table
/// on the food page, an oath band's in the oath table and a template in the templates' table on the
/// races page, any other on its tree group's page.
fn talent_page(content: &Content, def: &TalentDef) -> String {
    let book = content.talents();
    if book.tree_id(STARS) == Some(def.tree) {
        "horoscope.md".into()
    } else if book.tree(def.tree).id == "profane" {
        "profane-gifts.md".into()
    } else if book.tree(def.tree).id == "craving" {
        // The ratfolk craving's rows, in its table on the food page.
        "food.md".into()
    } else if book.tree(def.tree).id == "oath" {
        // The dwarves' oath table's bands, in its table on the races page.
        "races.md".into()
    } else if book.tree(def.tree).id == "bargain" {
        // The old altars' bargains, in their table on the altars' page.
        "altars-forges-springs.md".into()
    } else if book.tree(def.tree).id == "template" {
        // The templates, in their table on the races page beside the half-elf.
        "races.md".into()
    } else if book.tree(def.tree).class {
        match home_class(content, &def.id) {
            Some(class) => super::character::class_page(&class.id),
            // A god's gift, in the gifts' table on the piety page.
            None if is_gift(content, &def.id) => "piety.md".into(),
            None if of_callings(content).any(|d| d.id == def.id) => "creature-bodies.md".into(),
            None => "classes.md".into(),
        }
    } else {
        let tree = &book.tree(def.tree).id;
        tree_page(tree).map_or_else(|| "talents.md".into(), String::from)
    }
}

/// The class abilities only a creature's calling gives, no class or god.
pub(super) fn of_callings(content: &Content) -> impl Iterator<Item = &TalentDef> {
    let book = content.talents();
    (book.iter().map(|(_, def)| def)).filter(move |def| {
        let given = |c: &ClassDef| c.abilities.iter().any(|(_, a)| *a == def.id);
        book.tree(def.tree).class
            && content.callings().iter().any(given)
            && home_class(content, &def.id).is_none()
            && !is_gift(content, &def.id)
    })
}

/// The class whose level table a class ability's row is anchored in: the first (in New run's
/// order) that teaches it.
fn home_class<'c>(content: &'c Content, id: &str) -> Option<&'c ClassDef> {
    (content.classes().iter()).find(|c| c.abilities.iter().any(|(_, a)| a == id))
}

/// A link to the row that defines talent `id`, on whichever page it is: its tree
/// group's page, the horoscope page, or a class's level table.
pub(super) fn talent_link(content: &Content, id: &str, name: &str) -> String {
    let anchor = link(Term::Talent, id, name);
    match content.talents().id(id) {
        Some(t) => {
            let page = talent_page(content, content.talents().get(t));
            anchor.replacen("](talents.md#", &format!("]({page}#"), 1)
        }
        None => anchor,
    }
}

/// The trees of page `page` of [`PAGES`], in its order: a heading, its description, and its
/// talents (name, what it needs, and what it does as the rule). The stars' gifts are on the
/// horoscope page and the class abilities in the class tables.
fn trees_of(content: &Content, page: &str) -> String {
    let book = content.talents();
    let trees = (PAGES.iter())
        .find(|(p, _)| *p == page)
        .map_or(&[][..], |p| p.1);
    let mut out = String::new();
    for id in trees {
        let Some(tree) = book.tree_id(id) else {
            continue;
        };
        let def = book.tree(tree);
        let _ = writeln!(out, "### {}\n\n{}\n", def.name, def.description);
        tree_table(content, tree, &mut out);
    }
    out
}

/// The Heritage, Crafts, and Racial trees ([`trees_of`]).
pub(super) fn talents_origins(content: &Content) -> String {
    trees_of(content, "talents-origins.md")
}

/// The Vigour, Might, Finesse, and Grit trees ([`trees_of`]).
pub(super) fn talents_body(content: &Content) -> String {
    trees_of(content, "talents-body.md")
}

/// The Weaponcraft and Guard trees ([`trees_of`]).
pub(super) fn talents_fighting(content: &Content) -> String {
    trees_of(content, "talents-fighting.md")
}

/// The Shadow, Wayfarer, and Delver trees ([`trees_of`]).
pub(super) fn talents_exploring(content: &Content) -> String {
    trees_of(content, "talents-exploring.md")
}

/// The Scholar and Spellcraft trees ([`trees_of`]).
pub(super) fn talents_mind(content: &Content) -> String {
    trees_of(content, "talents-mind.md")
}

/// One tree's table: each talent with what it needs and what it does.
fn tree_table(content: &Content, tree: TreeId, out: &mut String) {
    let rows: Vec<&TalentDef> = content.talents().of_tree(tree).map(|(_, t)| t).collect();
    if rows.is_empty() {
        out.push_str("No talents yet.\n\n");
        return;
    }
    out.push_str("| Talent | Needs | Effect |\n|---|---|---|\n");
    for def in rows {
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            anchored(Term::Talent, &def.id, &name(def)),
            needs_text(content, def),
            effects_text(content, def),
        );
    }
    out.push('\n');
}

/// The talents each class picks at creation: everyone's and the class's
/// more, by class name.
pub(super) fn creation(content: &Content) -> String {
    let base = content.experience().creation_talents();
    let mut out = String::from("| Class | Talents at creation |\n|---|---:|\n");
    let mut classes: Vec<_> = content.classes().iter().collect();
    classes.sort_by(|a, b| a.name.cmp(&b.name));
    for class in classes {
        let n = base.saturating_add(class.creation_talents);
        let _ = writeln!(out, "| {} | {n} |", class.name);
    }
    out
}

/// The heirlooms (Father's sword): each race's weapon, races by name, then the one every
/// other race gets.
pub(super) fn heirlooms(content: &Content) -> String {
    let mut out = String::from("| Race | Heirloom |\n|---|---|\n");
    let object = |id: &str| {
        (content.object_id(id)).map_or_else(|| id.to_string(), |o| content.object(o).name.clone())
    };
    for (_, def) in content.talents().iter() {
        for effect in &def.effects {
            let TalentEffect::Fortune(FortuneEffect::Heirloom {
                weapons, fallback, ..
            }) = effect
            else {
                continue;
            };
            let mut races: Vec<_> = content.races().offered().collect();
            races.sort_by(|a, b| a.name.cmp(&b.name));
            let mut others = false;
            for race in races {
                match weapons.get(&race.id) {
                    Some(weapon) => {
                        let _ = writeln!(
                            out,
                            "| {} | {} |",
                            link(Term::Race, &race.id, &race.name),
                            object(weapon)
                        );
                    }
                    None => others = true,
                }
            }
            if others || weapons.is_empty() {
                let _ = writeln!(out, "| any other | {} |", object(fallback));
            }
        }
    }
    out
}

/// The Crafts trades (the craftsperson design §3): each trade's skill, its dice, the tools of
/// the trade, and the races it is closed to (those whose people all have the skill), trades by
/// name.
pub(super) fn trades(content: &Content) -> String {
    let mut rows: Vec<&TalentDef> = (content.talents().iter())
        .map(|(_, t)| t)
        .filter(|t| {
            (t.effects.iter()).any(|e| matches!(e, TalentEffect::Craft(CraftEffect::Trade { .. })))
        })
        .collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out = String::from(
        "| Trade | Skill | Dice | Tools of the trade | Closed to |\n|---|---|---|---|---|\n",
    );
    for def in rows {
        for effect in &def.effects {
            let TalentEffect::Craft(CraftEffect::Trade { skill, dice, tools }) = effect else {
                continue;
            };
            let s = content.skill(skill.id());
            let closed: Vec<String> = (def.needs.iter())
                .filter_map(|n| match n {
                    Need::RaceLacks(skill) => Some(skill),
                    _ => None,
                })
                .flat_map(|skill| content.races().teaching(skill))
                .map(|r| link(Term::Race, &r.id, &r.name))
                .collect();
            let _ = writeln!(
                out,
                "| {} | {} | {dice} | {} | {} |",
                talent_link(content, &def.id, &def.name),
                link(Term::Skill, &s.id, &s.name),
                tools_text(content, tools),
                if closed.is_empty() {
                    "—".to_string()
                } else {
                    closed.join(", ")
                }
            );
        }
    }
    out
}

/// A trade's tools in words: each line's alternatives joined by "or", lines by commas, a
/// readied one marked.
fn tools_text(content: &Content, tools: &[KitLineSpec]) -> String {
    let Ok(kit) = content.kit_lines(tools) else {
        return "—".to_string();
    };
    let lines: Vec<String> = (kit.items().iter())
        .map(|line| {
            let one_of: Vec<String> = (line.one_of.iter())
                .map(|stacks| {
                    (stacks.iter())
                        .map(|s| s.describe(content))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .collect();
            let text = one_of.join(" or ");
            match line.keep {
                Keep::Carry => text,
                Keep::Wield => format!("{text} (readied if its slot is free)"),
                Keep::Wear => format!("{text} (worn if its slot is free)"),
            }
        })
        .collect();
    if lines.is_empty() {
        "—".to_string()
    } else {
        lines.join(", ")
    }
}

/// The racial talents (the Racial tree), race by race: those a race grants,
/// then those that ask for it, each with what else it needs and its rule. Races and talents
/// sort by name.
pub(super) fn racial(content: &Content) -> String {
    let book = content.talents();
    let Some(tree) = book.tree_id("racial") else {
        return "No racial talents yet.\n".to_string();
    };
    let mut races: Vec<_> = content.races().offered().collect();
    races.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out = String::from("| Race | Talent | Needs | Effect |\n|---|---|---|---|\n");
    for race in races {
        let mut rows: Vec<&TalentDef> = (book.of_tree(tree))
            .map(|(_, t)| t)
            .filter(|t| {
                race.talents.contains(&t.id)
                    || t.needs
                        .iter()
                        .any(|n| matches!(&n, Need::Race(ids) if ids.contains(&race.id)))
            })
            .collect();
        rows.sort_by_key(|t| (!t.granted, t.name.clone()));
        for def in rows {
            let others: Vec<String> = (def.needs.iter())
                .filter(|n| !matches!(n, Need::Race(_)))
                .map(|n| n.words(content))
                .collect();
            let needs = match (def.granted, others.is_empty()) {
                (true, _) => "given, never picked".to_string(),
                (false, true) => "—".to_string(),
                (false, false) => others.join(", "),
            };
            let _ = writeln!(
                out,
                "| {} | {} | {needs} | {} |",
                race.name,
                def.name,
                effects_text(content, def)
            );
        }
    }
    out
}

/// The classes' level tables, in the order New run offers them:
/// each class with a table, its bonus talent picks, and every level's ability with its rule.
pub(super) fn class_levels(content: &Content) -> String {
    let mut out = String::new();
    for class in content.classes() {
        level_table(content, class, &mut out);
    }
    if out.is_empty() {
        out.push_str("No class has a level table yet.\n");
    }
    out
}

/// One class's table (its page has its own heading, and its card says what the class is): its
/// creation bonus picks, then each row's ability with what it does, between mdBook
/// anchors named by its id, so a page can include one class's section
/// (`{{#include generated/class-levels.md:paladin}}`) and follow it with prose. A class with no
/// rows (the berserker) says so in a line.
fn level_table(content: &Content, class: &ClassDef, out: &mut String) {
    let book = content.talents();
    let _ = writeln!(out, "<!-- ANCHOR: {} -->\n", class.id);
    if class.abilities.is_empty() {
        out.push_str("No class abilities come with its levels.\n\n");
        let _ = writeln!(out, "<!-- ANCHOR_END: {} -->\n", class.id);
        return;
    }
    let creation = (class.creation_bonus.as_ref()).zip(class.creation_trees(book));
    if let Some((bonus, trees)) = creation {
        let trees: Vec<String> = (trees.iter()).map(|&t| book.tree(t).name.clone()).collect();
        let _ = writeln!(
            out,
            "{} bonus talent{} at character creation, from {}, taken before the others.\n",
            [
                "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight"
            ][usize::from(bonus.count.clamp(1, 8)) - 1],
            if bonus.count == 1 { "" } else { "s" },
            trees.join(" or ")
        );
    }
    out.push_str("| Level | Ability | Effect |\n|---:|---|---|\n");
    let mut seen: Vec<&str> = Vec::new();
    for (level, id) in &class.abilities {
        let Some(talent) = book.id(id) else { continue };
        let def = book.get(talent);
        let effects = effects_text(content, def);
        // A class ability's row is anchored in every class's table that gives it, at its first
        // level there, so each class's page links its own row; the rest of the
        // wiki links its first class's ([`talent_link`]). A later row of the same table names it.
        let home = book.tree(def.tree).class;
        let ability = if home && !seen.contains(&id.as_str()) {
            anchored(Term::Talent, &def.id, &def.name)
        } else if home {
            def.name.clone()
        } else {
            talent_link(content, &def.id, &def.name)
        };
        seen.push(id);
        // A raced row names the races it is given to.
        let ability = match super::character::race_names(content, class.races_of(id)) {
            races if races.is_empty() => ability,
            races => format!("{ability} ({races})"),
        };
        let _ = writeln!(out, "| {level} | {ability} | {effects} |");
    }
    out.push('\n');
    let _ = writeln!(out, "<!-- ANCHOR_END: {} -->\n", class.id);
}

/// The talents by system: every system of `data/talents/systems/` with the talents
/// that touch it. Systems and talents sort by name, never by file order.
pub(super) fn by_system(content: &Content) -> String {
    let book = content.talents();
    let mut systems: Vec<_> = (0u8..).zip(&book.systems).collect();
    systems.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    let mut out = String::from("| System | Talents |\n|---|---|\n");
    for (i, system) in systems {
        let mut names: Vec<String> = (book.of_system(ascmearc_simulation::content::SystemId(i)))
            // A parked class talent (granted, on no table) is nobody's: left out.
            .filter(|(_, t)| !parked(content, t))
            .map(|(_, t)| {
                // A class's, a race's, or a birth sign's gift is marked: given, never picked.
                let racial = book.tree_id("racial");
                if t.granted && book.tree(t.tree).class {
                    format!("{} (class)", t.name)
                } else if t.granted && Some(t.tree) == racial {
                    format!("{} (race)", t.name)
                } else if t.granted {
                    format!("{} (birth sign)", t.name)
                } else {
                    t.name.clone()
                }
            })
            .collect();
        names.sort();
        let talents = if names.is_empty() {
            "—".to_string()
        } else {
            names.join(", ")
        };
        let _ = writeln!(out, "| {} | {talents} |", system.name);
    }
    out
}

/// "Weapon focus (a weapon skill)" for a talent with a choice, "Slight (flaw)" for a birth
/// sign's flaw, else the name.
fn name(def: &TalentDef) -> String {
    match def.choice {
        Some(kind) => format!("{} ({})", def.name, kind.words()),
        None if def.flaw => format!("{} (flaw)", def.name),
        None => def.name.clone(),
    }
}

/// A class-tree talent that no class's table names and no god gives (Champion, Battle
/// rhythm, Weapon mastery): kept in data, granted to nobody, picked by nobody.
fn parked(content: &Content, def: &TalentDef) -> bool {
    def.granted
        && content.talents().tree(def.tree).class
        && home_class(content, &def.id).is_none()
        && !is_gift(content, &def.id)
}

/// Whether a faith's god gives talent `id` (`gifts`, the piety page's table).
fn is_gift(content: &Content, id: &str) -> bool {
    (content.faiths().list()).any(|(_, f)| f.gifts.iter().any(|g| g.talent == id))
}

/// The prerequisites; "—" for none; a granted talent is never picked.
pub(super) fn needs_text(content: &Content, def: &TalentDef) -> String {
    if parked(content, def) {
        return "given by nothing yet, never picked".into();
    }
    if def.granted
        && content.talents().tree(def.tree).class
        && home_class(content, &def.id).is_none()
    {
        return "given by a god, never picked".into();
    }
    if def.granted && content.talents().tree(def.tree).class {
        return "given by a class's table, never picked".into();
    }
    if def.granted {
        let mut races: Vec<String> = (content.races().offered())
            .filter(|r| r.talents.contains(&def.id))
            .map(|r| r.name.to_lowercase())
            .collect();
        races.sort();
        if !races.is_empty() {
            return format!("given to every {}, never picked", races.join(", "));
        }
        return "given by a birth sign, never picked".into();
    }
    if def.needs.is_empty() {
        return "—".to_string();
    }
    (def.needs.iter())
        .map(|n| match n {
            Need::Creation => "only at character creation".to_string(),
            n => n.words(content),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// What the talent does, as the rule.
pub(super) fn effects_text(content: &Content, def: &TalentDef) -> String {
    let chosen = def.choice.is_some();
    let text_of = |e: &TalentEffect| match e {
        TalentEffect::Magic(MagicEffect::SpellMod(spec)) => spell_mod_text(content, spec, chosen),
        other => effect_text(content, other),
    };
    // An effect under a status (`while`): its text, then "while raging" (the status's name).
    let under = |(status, e): &(StatusId, TalentEffect)| {
        let name = content.status(*status).name.to_lowercase();
        format!("{} while {name}", text_of(e))
    };
    let plain = (def.effects.iter()).map(text_of);
    let mut parts: Vec<String> = plain.chain(def.effects_while.iter().map(under)).collect();
    parts.extend(def.powers.iter().map(|p| written_power(content, p)));
    if let Some(cost) = def.resource {
        let name = content.resource(cost.resource).name.to_lowercase();
        parts.push(format!("costs {} {name}", cost.amount));
    }
    parts.join("; ")
}

/// A `spell_mod` effect as the rule (the spell scaling design §7.1): each hook it uses, in the
/// cast's order, and the spells it acts on (`chosen`: a talent chosen for a school or an
/// element, whose choice is its filter).
fn spell_mod_text(content: &Content, spec: &SpellModSpec, chosen: bool) -> String {
    let n = |v: i32, one: &str, many: &str| {
        let word = if v.abs() == 1 { one } else { many };
        format!("{} {word}", signed(v))
    };
    let mut parts = Vec::new();
    let rungs = [
        (spec.scroll_rungs, "for the spell scrolls you read"),
        (spec.wand_rungs, "for the wands you use"),
        (spec.reach_rungs, "on their reach ladders"),
        (spec.degree_rungs, "on their degrees ladders"),
    ];
    for (v, what) in rungs {
        if v != 0 {
            parts.push(format!("{} {what}", n(v, "rung", "rungs")));
        }
    }
    if spec.sides > 0 {
        parts.push(format!(
            "every die {} bigger",
            n(spec.sides as i32, "side", "sides")
        ));
    }
    if spec.dice > 0 {
        parts.push(format!(
            "{} on the roll",
            n(spec.dice as i32, "die", "dice")
        ));
    }
    if spec.bonus != 0 {
        parts.push(format!("{} on the roll", signed(spec.bonus)));
    }
    if spec.reroll > 0 {
        parts.push(format!(
            "a die showing {} or less is rolled again, once",
            spec.reroll
        ));
    }
    if let Some(rider) = &spec.rider {
        let name = (content.status_id(&rider.status))
            .map_or_else(|| rider.status.clone(), |s| content.status(s).name.clone());
        parts.push(format!(
            "what they harm is {name} ({}) besides",
            rider.severity
        ));
    }
    if spec.cells != 0 {
        parts.push(format!(
            "range or length {}",
            n(spec.cells, "cell", "cells")
        ));
    }
    if spec.radius_cells != 0 {
        parts.push(format!(
            "a burst's radius {}",
            n(spec.radius_cells, "cell", "cells")
        ));
    }
    if spec.degrees != 0 {
        parts.push(format!(
            "their status {}",
            n(spec.degrees, "degree", "degrees")
        ));
    }
    if spec.cost != 0 {
        parts.push(format!("mana {} %", signed(spec.cost)));
    }
    let whose = if chosen {
        "spells of the chosen school or element".to_string()
    } else if spec.when.is_empty() {
        "your spells".to_string()
    } else {
        // A tag that names a spell is that spell, linked; the rest are kinds of spell.
        let (named, tags): (Vec<&String>, Vec<&String>) =
            (spec.when.iter()).partition(|t| content.spell_id(t).is_some());
        let named: Vec<String> = (named.into_iter())
            .map(|t| {
                let def = content.spell(content.spell_id(t).expect("partitioned"));
                format!(
                    "[{}](magic.md#spell-{})",
                    def.name,
                    def.id.replace('_', "-")
                )
            })
            .collect();
        let tags: Vec<&str> = tags.iter().map(|t| t.as_str()).collect();
        match (named.is_empty(), tags.is_empty()) {
            (true, _) => format!("your {} spells", tags.join(" or ")),
            (false, true) => format!("your {}", named.join(" or ")),
            (false, false) => format!(
                "your {} spells, or {}",
                tags.join(" or "),
                named.join(" or ")
            ),
        }
    };
    format!("{whose}: {}", parts.join(", "))
}

/// One effect as the rule (talents' and class abilities').
/// A cooldown status by name and how long `degrees` of it last: "Graceless for 24 h".
fn cooldown_for(content: &Content, id: Ref<StatusDef>, degrees: u16) -> String {
    let def = content.status(id.id());
    match def.eases.map(|s| s * u32::from(degrees)) {
        Some(s) if s % 3600 == 0 => format!("{} for {} h", def.name, s / 3600),
        Some(s) if s % 60 == 0 => format!("{} for {} min", def.name, s / 60),
        Some(s) => format!("{} for {s} s", def.name),
        None => def.name.clone(),
    }
}

/// The cooldown of the birth sign's active `active` at `degrees`, as [`cooldown_for`] says it.
fn sign_cooldown(content: &Content, active: SignActive, degrees: u16) -> String {
    let id = (content.sign_active(active).into_iter())
        .flat_map(|def| def.effects.iter())
        .find_map(|e| match e {
            TalentEffect::Sign(SignEffect::HornsGrace { cooldown, .. })
            | TalentEffect::Sign(SignEffect::Stare { cooldown, .. }) => Some(*cooldown),
            _ => None,
        });
    id.map_or_else(
        || format!("{degrees} degree of its cooldown"),
        |id| cooldown_for(content, id, degrees),
    )
}

/// An alternative resource's name ("Rage"), or its id when content has none by it.
fn resource_name(content: &Content, id: &Ref<ResourceDef>) -> String {
    content.resource(id.id()).name.clone()
}

/// A buff status in words: its name, what it adds to fighting, and how long it lasts
/// ("Inspired (to hit +1, Dodge +1, 5 min)").
fn buff(content: &Content, id: &str) -> String {
    let Some(s) = content.status_id(id).map(|s| content.status(s)) else {
        return id.to_string();
    };
    let c = s.combat;
    let parts = [
        ("to hit", c.to_hit),
        ("damage", c.damage),
        ("Dodge", c.dodge),
        ("Parry", c.parry),
        ("Shield", c.shield),
        ("Deflection", c.deflection),
    ];
    let mut said: Vec<String> = (parts.iter())
        .filter(|(_, v)| *v != 0)
        .map(|(what, v)| format!("{what} {}", signed(*v)))
        .collect();
    let each = if s.max > 1 { " a degree" } else { "" };
    said.extend(s.eases.map(|e| match e {
        e if e % 60 == 0 => format!("{} min{each}", e / 60),
        e => format!("{e} s{each}"),
    }));
    format!("{} ({})", s.name, said.join(", "))
}

pub(super) fn effect_text(content: &Content, effect: &TalentEffect) -> String {
    match effect {
        TalentEffect::Beast(effect) => beast::text(effect),
        TalentEffect::Offence(effect) => offence::text(content, effect),
        TalentEffect::Defence(effect) => defence::text(content, effect),
        TalentEffect::Vigour(effect) => vigour::text(content, effect),
        TalentEffect::Hunger(effect) => hunger::text(content, effect),
        TalentEffect::Magic(effect) => magic::text(content, effect),
        TalentEffect::Senses(effect) => senses::text(content, effect),
        TalentEffect::Stealth(effect) => stealth::text(content, effect),
        TalentEffect::Movement(effect) => movement::text(content, effect),
        TalentEffect::Slots(effect) => slots::text(content, effect),
        TalentEffect::Delving(effect) => delving::text(effect),
        TalentEffect::Fortune(effect) => fortune::text(content, effect),
        TalentEffect::Growth(effect) => growth::text(content, effect),
        TalentEffect::Craft(effect) => craft::text(content, effect),
        TalentEffect::Sign(effect) => sign::text(content, effect),
        TalentEffect::Faith(effect) => faith::text(effect),
        TalentEffect::Martial(effect) => martial::text(content, effect),
        TalentEffect::Resource(effect) => resource::text(content, effect),
        TalentEffect::Song(effect) => song::text(content, effect),
        TalentEffect::Ally(effect) => ally::text(content, effect),
    }
}

/// A caster's spell, as the class tables say it: what it does, its spell level and mana, and its
/// time.
fn spell_text(content: &Content, def: &SpellData) -> String {
    let casts = match def.casts {
        1 => "a cast".to_string(),
        n => format!("{n} casts"),
    };
    let mana = content.spell_rules().mana(def, 0);
    format!(
        "the spell {} (difficulty {}, {casts}, {mana} mana): {}",
        link(Term::Spell, &def.id, &def.name),
        def.difficulty,
        super::spells::does(content, def)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every tree a talent may be picked from is on one of the tree groups' pages, so
    /// none falls off the wiki when a tree is added.
    #[test]
    fn every_pickable_tree_has_a_page() {
        let content = crate::wiki::util::builtin();
        let book = content.talents();
        for tree in &book.trees {
            if tree.class
                || tree.id == STARS
                || tree.id == "profane"
                || tree.id == "craving"
                || tree.id == "oath"
                || tree.id == "template"
                || tree.id == "bargain"
            {
                continue;
            }
            assert!(tree_page(&tree.id).is_some(), "{} is on no page", tree.id);
        }
        for (_, trees) in PAGES {
            for id in trees {
                assert!(book.tree_id(id).is_some(), "{id} is no tree");
            }
        }
    }
}
