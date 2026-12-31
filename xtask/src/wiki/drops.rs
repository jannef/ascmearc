//! Material drops: the herbs and essences each creature's body leaves, its rows resolved as the
//! game rolls them (its tags', corpse and size applied), and the rows of each tag's file as
//! written.

use super::order;
use super::util::{Term, capital, link, per_mille};
use ascmearc_simulation::content::{Content, Drop, TagDrops};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("creature-drops.md", creature_drops),
    ("drops-by-tag.md", tag_drops),
];

/// One row in words: "essence of fire (1, 25%)", how many and the chance.
fn row_text(content: &Content, row: &Drop) -> String {
    let count = row.count.to_string();
    // A fixed count reads as a plain number: "1", not "+1".
    let count = count.trim_start_matches('+');
    let what = &content.object(row.object).name;
    let chance = per_mille(u32::from(row.chance));
    format!("{what} ({count}, {chance})")
}

/// Every creature type that leaves anything, by name: its resolved rows, each with its chance
/// to drop as rolled (a small one's halved) and its count.
pub(super) fn creature_drops(content: &Content) -> String {
    let mut out = String::from("| Creature | Drops |\n|---|---|\n");
    for (_, c) in order::creatures(content) {
        if c.drops.is_empty() {
            continue;
        }
        let rows: Vec<String> = c.drops.iter().map(|r| row_text(content, r)).collect();
        let _ = writeln!(
            out,
            "| <a id=\"drops-{}\"></a>{} | {} |",
            c.id.replace(['_', '+'], "-"),
            link(Term::Creature, &c.id, &capital(&c.name)),
            rows.join("; "),
        );
    }
    out
}

/// Each tag's rows as written (before a small body halves them), by tag, and whether they reach
/// a creature that leaves no corpse.
pub(super) fn tag_drops(content: &Content) -> String {
    let mut out = String::from("| Tag | Without a body too | Drops |\n|---|:---:|---|\n");
    let mut tags: Vec<&TagDrops> = content.tag_drops().iter().collect();
    tags.sort_by(|a, b| a.tag.cmp(&b.tag));
    for t in tags {
        let rows: Vec<String> = t.rows.iter().map(|r| row_text(content, r)).collect();
        let _ = writeln!(
            out,
            "| <a id=\"drops-tag-{}\"></a>`{}` | {} | {} |",
            t.tag,
            t.tag,
            if t.bodiless { "yes" } else { "no" },
            rows.join("; "),
        );
    }
    out
}
