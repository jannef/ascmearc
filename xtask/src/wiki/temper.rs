//! Working an item at an anvil: the odds of an attempt, computed from
//! `data/rules/temper.toml` and the 2d12 rules, and the grades of a worked item with their worth,
//! from `magic/worked.rs`.

use super::util::capital;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::magic::worked::{DAMAGED, GRADES, SIDES_PER_DIE};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("temper-odds.md", temper_odds),
    ("temper-grades.md", temper_grades),
];

/// The modifiers the odds table has a row for.
const MODIFIERS: [i32; 4] = [0, 4, 8, 12];
/// The attempts already made the odds table has a column for.
const ATTEMPTS: std::ops::Range<u8> = 0..6;

/// The chance of a check of `modifier` against `against`, in percent (`check::ways`).
fn chance(modifier: i32, against: i32) -> f64 {
    f64::from(ascmearc_simulation::check::ways(modifier, against)) * 100.0 / 144.0
}

/// An attempt's odds by the check's modifier and the attempts already made on the item, then the
/// numbers behind them.
pub(super) fn temper_odds(content: &Content) -> String {
    let rules = content.temper();
    let mut out = String::from("| Modifier |");
    for n in ATTEMPTS {
        let _ = write!(out, " Attempt {} |", n + 1);
    }
    out.push_str("\n|:---:|");
    out.push_str(&":---:|".repeat(ATTEMPTS.len()));
    out.push('\n');
    for modifier in MODIFIERS {
        let _ = write!(out, "| {modifier:+} |");
        for n in ATTEMPTS {
            let _ = write!(out, " {:.0}% |", chance(modifier, rules.against(n)));
        }
        out.push('\n');
    }
    let stat = (content.stock().group("metal"))
        .and_then(|g| g.profession.as_ref())
        .map_or_else(
            || "Strength".to_string(),
            |p| super::util::stat_name(p.stat),
        );
    let _ = write!(
        out,
        "\nAn attempt takes {} seconds ({} minutes). Its check is 2d12 plus your {stat} \
         modifier, what Metalcraft gives, and what talents add to {stat} checks, against {} \
         plus {} for every attempt ever made on the item, plus the \
         [work](crafting.md#which-skill-makes-what) of the item's metal (steel 0, mithril +{}), \
         with no sure ends (see [checks](stats.md#checks-and-contests)): a 0% is out of reach \
         until the modifier grows. The table is for steel.\n",
        rules.seconds,
        rules.seconds / 60,
        rules.difficulty,
        rules.per_attempt,
        (content.material_id("mithril")).map_or(0, |m| content.material(m).work),
    );
    out
}

/// What a worked item is called and what it is worth, then what an improvement may better.
pub(super) fn temper_grades(_: &Content) -> String {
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
