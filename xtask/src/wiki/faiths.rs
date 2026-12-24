//! The faiths (`data/faiths/`): who answers each, whose it is, and which a race may profess.

use super::util::{Term, anchored, link};
use ascmearc_simulation::alignment::Alignment;
use ascmearc_simulation::content::{Content, Face, FaithId, Listens, RaceDef};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] =
    &[("faiths.md", faiths), ("race-faiths.md", race_faiths)];

/// A faith's name at the start of a cell: "The Mynster".
pub(super) fn name(content: &Content, id: FaithId) -> String {
    ascmearc_simulation::text::capitalized(&content.faith(id).name)
}

/// Who answers a faith's prayers, in words.
fn answered_by(content: &Content, id: FaithId) -> &'static str {
    let def = content.faith(id);
    match def.face {
        Some(Face::Holy) => "the Light",
        Some(Face::Dark) => "the dark powers",
        Some(Face::Alien) => "something that hums at crude altars",
        None if def.listens == Listens::Altar => "whoever listens at its altars",
        None => "nothing",
    }
}

/// The kind of a faith's altars, by its side: hallowed (goodly), unhallowed (wicked), crude.
fn altars(content: &Content, id: FaithId) -> &'static str {
    match content.faith(id).side {
        Some(Alignment::Good) => "hallowed (goodly)",
        Some(Alignment::Evil) => "unhallowed (wicked)",
        Some(Alignment::Neutral) | None => "crude",
    }
}

/// The races whose own faith `id` is, the only met among them.
fn people(content: &Content, id: FaithId) -> Vec<&RaceDef> {
    (content.races().list.iter())
        .filter(|r| r.faith == Some(id))
        .collect()
}

/// Every faith in the order creation lists them: whose own it is, who answers it, and which
/// altars are its own.
pub(super) fn faiths(content: &Content) -> String {
    let mut out =
        String::from("| Faith | Whose own faith | Answered by | Its altars |\n|---|---|---|---|\n");
    for (id, def) in content.faiths().list() {
        let races: Vec<String> = (people(content, id).iter())
            .map(|r| link(Term::Race, &r.id, &r.name))
            .collect();
        let races = if races.is_empty() {
            "—".to_string()
        } else {
            races.join(", ")
        };
        let _ = writeln!(
            out,
            "| {} | {races} | {} | {} |",
            anchored(Term::Faith, &def.id, &name(content, id)),
            answered_by(content, id),
            altars(content, id),
        );
    }
    out
}

/// Each race's own faith, which they start with, and the others a heretic of the race may be
/// taken in by. The faiths are not linked: their rows are on the same page.
pub(super) fn race_faiths(content: &Content) -> String {
    let mut out = String::from(
        "| Race | Their own faith | Churches that may take them in |\n|---|---|---|\n",
    );
    for r in content.races().offered() {
        let faith = |id: FaithId| name(content, id);
        let own = r.faith.map_or("—".to_string(), faith);
        let others: Vec<String> = r.faiths.iter().map(|&f| faith(f)).collect();
        let others = if others.is_empty() {
            "—".to_string()
        } else {
            others.join(", ")
        };
        let race = link(Term::Race, &r.id, &r.name);
        let _ = writeln!(out, "| {race} | {own} | {others} |");
    }
    out
}
