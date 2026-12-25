//! Burden: its levels, the races' sizes, and sample carrying limits.

use super::util::{at_normal_pace, factor, word};
use ascmearc_simulation::burden::{self, Burden, Load};
use ascmearc_simulation::content::{BASE_TURN, Content, price};
use ascmearc_simulation::object::format_weight;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("burden.md", burden_levels),
    ("burden-races.md", burden_races),
    ("burden-examples.md", burden_examples),
];

/// What each level of burden costs, from the rules' own numbers.
pub(super) fn burden_levels(_content: &Content) -> String {
    let mut out = String::from(
        "| Burden | You carry | Every action takes | Dexterity adds to Defence | Your steps |\n\
         |---|---|---|---|---|\n",
    );
    for b in Burden::ALL {
        let carried = match b {
            Burden::Unburdened => "up to a third of your limit",
            Burden::Burdened => "up to two thirds",
            Burden::Strained => "up to your limit",
            Burden::Overloaded => "more than your limit",
        };
        // How long a normal action takes, from its price: 6 s at a normal pace.
        let normal = price(ascmearc_simulation::content::NORMAL_COST, BASE_TURN);
        let takes = match (b.can_move(), at_normal_pace(b.slow(normal))) {
            (true, t) if b == Burden::Unburdened => format!("{t} (as usual)"),
            (true, t) => format!("{t} (×{})", factor(b.slow(100))),
            (false, t) => format!("{t} (×{}); you cannot move", factor(b.slow(100))),
        };
        let dex = b
            .max_dex()
            .map_or("all of it".to_string(), |cap| match cap {
                0 => "nothing".to_string(),
                cap => format!("at most +{cap}"),
            });
        let steps = match b.footsteps() {
            100 => "as loud as ever".to_string(),
            _ if !b.can_move() => "-".to_string(),
            percent => format!("×{} as loud", factor(i64::from(percent))),
        };
        let _ = writeln!(
            out,
            "| {} | {carried} | {takes} | {dex} | {steps} |",
            word(b.name(), "Bare")
        );
    }
    out
}

/// Each race's size and what it carries next to a medium race, and whether it shrugs off
/// Burdened.
pub(super) fn burden_races(content: &Content) -> String {
    let mut out = String::from("| Race | Size | Carries | When burdened |\n|---|---|:---:|---|\n");
    for r in content.races().offered() {
        let size = content.size(r.size);
        let burdened = if r.ignores_burdened {
            "no penalty at all"
        } else {
            "slowed, louder, less nimble"
        };
        let _ = writeln!(
            out,
            "| {} | {} | ×{} | {burdened} |",
            r.name,
            size.name,
            factor(i64::from(size.carry))
        );
    }
    out
}

/// Carrying limits of a few characters: the race's size with the given Strength and Toughness.
pub(super) fn burden_examples(content: &Content) -> String {
    let mut out = String::from(
        "| Character | Limit | Unburdened up to | Burdened up to | Strained up to |\n\
         |---|---:|---:|---:|---:|\n",
    );
    for (race, strength, toughness) in [
        ("human", 10, 10),
        ("half_orc", 16, 14),
        ("dwarf", 14, 16),
        ("halfling", 8, 12),
        ("elf", 6, 8),
    ] {
        let Some(r) = content.race(race) else {
            continue;
        };
        let load = Load {
            carried: 0,
            limit: burden::limit(strength, toughness, content.size(r.size).carry),
            ignores_burdened: r.ignores_burdened,
            stout: false,
        };
        let [burdened, strained, overloaded] = load.thresholds().map(|(_, g)| format_weight(g));
        let _ = writeln!(
            out,
            "| {}, St {strength} To {toughness} | {overloaded} | {burdened} | {strained} | \
             {overloaded} |",
            r.name
        );
    }
    out
}
