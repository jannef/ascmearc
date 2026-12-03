//! Creatures' bodies: the kinds whose natural Protection is off their body's rule by level
//! (`data/rules/tuning.toml` `[body]`, `content::BodyRules`), so the hand-tuned exceptions the
//! wiki lists are the data's and cannot drift (#2635).

use super::order;
use super::util::{Term, capital, link};
use ascmearc_core::content::{BodyKind, Content, CreatureDef};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[("creature-body-exceptions.md", exceptions)];

/// A body's name on the page, as the page's table of bodies has it.
fn body_name(kind: BodyKind) -> &'static str {
    match kind {
        BodyKind::None => "None",
        BodyKind::Hide => "Hide",
        BodyKind::Bony => "Bony",
        BodyKind::Armoured => "Armoured",
    }
}

/// Creature type `c`'s body, its Protection by its body's rule, and its own.
fn protection(content: &Content, c: &CreatureDef) -> (BodyKind, i32, i32) {
    let (body, own) = (c.natural.as_ref()).map_or((BodyKind::Hide, 0), |h| (h.body, h.protection));
    (body, content.tuning().body.protection(body, c.level), own)
}

/// Whether creature type `c` is one the page's rule of armour covers: it has no Protection of its
/// own and may spawn with gear, or is one of the people (`grades = false`: a shopkeeper and the
/// traders wear the keeper's kit, `data/shops.toml`), so what it wears is its Protection.
fn wears_its_protection(content: &Content, c: &CreatureDef) -> bool {
    protection(content, c).2 == 0 && (!c.gear.is_empty() || is_people(c))
}

/// Whether creature type `c` is one of the people: its file says `grades = false` (no unique or
/// mimic, whose grades are off for their own reasons).
fn is_people(c: &CreatureDef) -> bool {
    !c.grades && !c.unique && c.mimic.is_none()
}

/// Every creature type whose Protection is not its body's at its level, by name: the animated
/// objects (their own table) and those who wear their Protection left out.
fn exceptions(content: &Content) -> String {
    let mut out = String::from(
        "| Creature | Body | Level | By its body | Its own |\n|---|---|:---:|:---:|:---:|\n",
    );
    for (_, c) in order::creatures(content) {
        if c.id == "player" || c.animated.is_some() || wears_its_protection(content, c) {
            continue;
        }
        let (body, rule, own) = protection(content, c);
        if rule == own {
            continue;
        }
        let _ = writeln!(
            out,
            "| {} | {} | {} | {rule} | {own} |",
            link(Term::Creature, &c.id, &capital(&c.name)),
            body_name(body),
            c.level,
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The row of creature type `id` in the table, if it has one.
    fn row<'a>(table: &'a str, content: &Content, id: &str) -> Option<&'a str> {
        let c = content.creature(content.creature_id(id).expect(id));
        let start = format!("| {} |", link(Term::Creature, id, &capital(&c.name)));
        table.lines().find(|l| l.starts_with(&start))
    }

    /// Every type off its body's rule has a row, but the animated objects and the armed ones and
    /// the people without Protection; every row is off its rule (#2635: the list had missed nine
    /// gates, the rotting drakes, and four campaign constructs).
    #[test]
    fn every_type_off_its_rule_is_listed() {
        let content = ascmearc_assets::content().expect("content");
        let table = exceptions(&content);
        let rows = table.lines().filter(|l| l.starts_with("| [")).count();
        let mut off = 0;
        for (_, c) in order::creatures(&content) {
            let (_, rule, own) = protection(&content, c);
            let listed = row(&table, &content, &c.id).is_some();
            let wanted = c.id != "player"
                && c.animated.is_none()
                && rule != own
                && !(own == 0 && (!c.gear.is_empty() || is_people(c)));
            assert_eq!(listed, wanted, "{}", c.id);
            off += usize::from(wanted);
        }
        assert_eq!(rows, off);
        let gilded = row(&table, &content, "gilded_likeness").expect("gilded likeness");
        assert!(gilded.ends_with(" | Armoured | 14 | 4 | 6 |"), "{gilded}");
        for id in [
            "rotting_drake",
            "rotting_dragon",
            "galvanic_homunculus",
            "storm_gargoyle",
        ] {
            assert!(row(&table, &content, id).is_some(), "{id}");
        }
        // On their line: the brass peacock's brass, and an iron gate's warded rim.
        for id in ["brass_peacock", "iron_gate"] {
            assert!(row(&table, &content, id).is_none(), "{id}");
        }
        // An armed troll chieftain wears his Protection, and so do the keepers in the shared kit.
        for id in [
            "troll_chieftain",
            "shopkeeper",
            "duergar_trader",
            "deep_gnome_trader",
        ] {
            assert!(row(&table, &content, id).is_none(), "{id}");
        }
    }
}
