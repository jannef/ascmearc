//! The endings: the ways a run ends other than by death, each campaign's rows
//! (`data/endings/`), the best first.

use super::order;
use super::util::table_text;
use ascmearc_core::content::{Content, EndingDef};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[("endings.md", endings)];

/// Every ending of the campaigns the wiki describes: by place, the best first (of the rows met
/// where the player stands, the highest is the one taken), each with its outcome and what it
/// needs. A row that needs nothing is always met there.
pub(super) fn endings(content: &Content) -> String {
    let mut out = String::from("| Ending | Outcome | Where | What it needs |\n|---|---|---|---|\n");
    for campaign in order::campaigns(content) {
        let mut rows: Vec<&EndingDef> = (content.endings().iter())
            .filter(|e| e.campaign == campaign.id)
            .collect();
        rows.sort_by(|a, b| (&a.level, &a.at, b.rank).cmp(&(&b.level, &b.at, a.rank)));
        for e in rows {
            let _ = writeln!(
                out,
                "| <a id=\"ending-{}\"></a>**{}** | {} | {} | {} |",
                e.id.replace('_', "-"),
                e.title,
                outcome(e),
                e.at,
                table_text(&needs(content, e)),
            );
        }
    }
    out
}

fn outcome(e: &EndingDef) -> &'static str {
    match e.outcome.id() {
        "victory" => "Victory",
        _ => "Loss",
    }
}

/// What row `e` needs, in words: the unique carried, the creatures slain or still alive.
fn needs(content: &Content, e: &EndingDef) -> String {
    let mut parts = Vec::new();
    if let Some(id) = &e.carries {
        let name = content.unique(id).map_or(id.as_str(), |u| u.name.as_str());
        parts.push(format!("carrying {name}"));
    }
    let names = |ids: &[String]| -> String {
        (ids.iter())
            .map(|id| {
                (content.creature_id(id)).map_or(id.clone(), |c| content.creature(c).name.clone())
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    if !e.slain.is_empty() {
        parts.push(format!("{} slain", names(&e.slain)));
    }
    if !e.lives.is_empty() {
        parts.push(format!("{} still alive", names(&e.lives)));
    }
    match parts.is_empty() {
        true => "nothing: always met".to_string(),
        false => parts.join("; "),
    }
}
