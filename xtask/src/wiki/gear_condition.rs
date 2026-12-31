//! The condition gear is in: the odds creature gear spawns with, by tribe from
//! `data/gear_condition.toml`, exactly, what damaged gear of each material is called, and what an
//! improvement does (`magic/worked.rs`).

use super::util::{capital, per_mille};
use ascmearc_simulation::content::{Content, ItemHarm, Odds, PER_MILLE};
use ascmearc_simulation::magic::worked::{DAMAGED, GRADES, SIDES_PER_DIE};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("gear-condition.md", gear_condition),
    ("gear-item-level.md", gear_item_level),
    ("improvement-grades.md", improvement_grades),
];

/// One row of odds.
fn row(out: &mut String, who: &str, odds: &Odds) {
    let bands = [odds.damaged, odds.fine, odds.marvellous, odds.masterwork].map(u32::from);
    let made = PER_MILLE - bands.iter().sum::<u32>();
    let _ = write!(out, "| {who} |");
    for n in bands.into_iter().chain([made]) {
        let _ = write!(out, " {} |", per_mille(n));
    }
    out.push('\n');
}

/// The odds of each tribe (by creature tag, sorted by it) and of everyone else, then the order a
/// creature of several tribes takes them in, then the words by material.
pub(super) fn gear_condition(content: &Content) -> String {
    let rules = content.gear_condition();
    let mut out = String::from(
        "| Creatures | Damaged | Fine | Marvellous | Masterwork | As made |\n\
         |---|:---:|:---:|:---:|:---:|:---:|\n",
    );
    let mut tribes: Vec<_> = rules.tribes.iter().collect();
    tribes.sort_by(|a, b| a.tag.cmp(&b.tag));
    for tribe in tribes {
        row(&mut out, &format!("`{}`", tribe.tag), &tribe.odds);
    }
    row(&mut out, "Everyone else", &rules.default);
    let order: Vec<String> = (rules.tribes.iter())
        .map(|t| format!("`{}`", t.tag))
        .collect();
    let _ = writeln!(
        out,
        "\nA creature with more than one of these tags takes the first in this order: {}.",
        order.join(", ")
    );
    let mut groups: Vec<_> = rules.kinds.iter().collect();
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    for (group, kinds) in groups {
        let words: Vec<String> = (kinds.iter())
            .map(|k| format!("*{}* ({})", k.word(), kind_of(*k)))
            .collect();
        let _ = writeln!(
            out,
            "\nDamaged gear of {group} is {}, whichever its material withstands less (the first \
             on a tie), never one it always withstands; one that always withstands them all is \
             plainly *damaged*. Gear of anything else is plainly *damaged*.",
            words.join(" or "),
        );
    }
    out
}

/// The make and gems of finds by item level, from `[[item_level]]`: each row's chances of
/// Fine, Marvellous, and Masterwork, and the percent more of a set gem, for the item levels it
/// covers.
pub(super) fn gear_item_level(content: &Content) -> String {
    let rows = &content.gear_condition().item_level;
    let mut out = String::from(
        "| Item level | Fine | Marvellous | Masterwork | Better made in all | A set gem |\n\
         |---|:---:|:---:|:---:|:---:|:---:|\n",
    );
    if let Some(first) = rows.first().filter(|r| r.level > 1) {
        let below = match first.level {
            2 => "1".to_string(),
            n => format!("1 to {}", n - 1),
        };
        let _ = writeln!(out, "| {below} | 0% | 0% | 0% | 0% | +0% |");
    }
    for (i, row) in rows.iter().enumerate() {
        let levels = match rows.get(i + 1) {
            Some(next) if next.level == row.level + 1 => row.level.to_string(),
            Some(next) => format!("{} to {}", row.level, next.level - 1),
            None => format!("{} and up", row.level),
        };
        let odds = row.odds();
        let _ = write!(out, "| {levels} |");
        for n in [odds.fine, odds.marvellous, odds.masterwork].map(u32::from) {
            let _ = write!(out, " {} |", per_mille(n));
        }
        let _ = writeln!(
            out,
            " {} | +{}% |",
            per_mille(odds.improved()),
            row.ornament
        );
    }
    out
}

/// What the kind is, in words.
fn kind_of(harm: ItemHarm) -> &'static str {
    match harm {
        ItemHarm::Acid => "corrosion",
        ItemHarm::Rust => "rust",
        ItemHarm::Fire => "heat",
        ItemHarm::Wear => "plain wear",
    }
}

/// What an improved item is called and what it is worth, then what an improvement may better.
pub(super) fn improvement_grades(_: &Content) -> String {
    let mut out = String::from(
        "| Improvements | Called | Worth |\n\
         |:---:|---|:---:|\n",
    );
    for (i, (word, times)) in GRADES.iter().enumerate() {
        let _ = writeln!(out, "| {} | {word} | ×{times} |", i + 1);
    }
    let _ = writeln!(out, "| none | {} | ×½, rounded up |", capital(DAMAGED));
    let _ = write!(
        out,
        "\n| Betters | Which items | Each time |\n\
         |---|---|---|\n\
         | Damage dice | Anything with an attack | {SIDES_PER_DIE} more sides on its dice (1d8 \
         becomes 1d{}, 2d6 becomes 2d{}) |\n\
         | To hit | Anything with an attack | +1 |\n\
         | Damage | Anything with an attack | +1 |\n\
         | Defence | Armour, shields, and parrying weapons | +1, of the kind it gives |\n\
         | Protection | Anything that gives Protection | +1 |\n",
        8 + SIDES_PER_DIE,
        6 + SIDES_PER_DIE,
    );
    out
}
