//! Blood and char: how much a big hit and a kill spill (`data/rules/blood.toml`), how much
//! each size spills (`data/sizes.toml`), and how much fire leaves where it burns (`data/rules/char.toml`), for hit-points.md's Blood and Char.

use ascmearc_core::content::Content;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("blood-amounts.md", blood),
    ("blood-sizes.md", blood_sizes),
    ("char-amounts.md", char),
];

/// The blood a kill and a big hit spill, for a medium-sized victim (`blood.rs::Wound::volume`).
pub(super) fn blood(content: &Content) -> String {
    let Some(rules) = content.blood() else {
        return "Nothing bleeds in this content.\n".into();
    };
    let rows = [
        ("A kill".to_string(), rules.kill),
        (
            format!(
                "A big hit: at least 1/{} of the victim's maximum hit points, or any critical",
                rules.big_share
            ),
            rules.big_hit,
        ),
    ];
    let mut out = String::from("| Blow | Blood |\n|---|---|\n");
    for (blow, amount) in rows {
        let _ = writeln!(out, "| {blow} | {amount} |");
    }
    out
}

/// How much each size spills, in percent of a medium victim's (`blood` in `data/sizes.toml`).
pub(super) fn blood_sizes(content: &Content) -> String {
    let mut out = String::from("| Size | Blood |\n|---|---|\n");
    for size in content.sizes() {
        let _ = writeln!(out, "| {} | {} % |", size.name, size.blood);
    }
    out
}

/// The char fire leaves where it burns, before the jitter (`scorch.rs`, `world/combat/sear.rs`).
pub(super) fn char(content: &Content) -> String {
    let Some(rules) = content.scorch() else {
        return "Nothing chars in this content.\n".into();
    };
    let rows = [
        (
            "Each floor cell a blast reaches",
            format!("{}, {} at the blast's edge", rules.area, rules.area / 2),
        ),
        ("Each cell a cone of fire covers", rules.area.to_string()),
        ("Each cell a fire zone is laid on", rules.zone.to_string()),
        (
            "The cell of a creature burned by fire",
            format!(
                "{}, plus a third of the blood the blow would have spilled",
                rules.blow
            ),
        ),
        (
            "The side of a wall beside a burning cell",
            format!(
                "{} % of that cell's char, {} % across a corner",
                rules.wall,
                rules.wall / 2
            ),
        ),
    ];
    let mut out = String::from("| Where | Char |\n|---|---|\n");
    for (place, value) in rows {
        let _ = writeln!(out, "| {place} | {value} |");
    }
    out
}
