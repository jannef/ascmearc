//! Altars (`data/altars.toml`, the dungeons' `altars` and `altar_faith`): how often a generated
//! altar is of each kind, by place; and what each altar does with a prayer, by the praying
//! faith's side (`prayer.toml`'s `[altar]`, the faiths' `stranger`).

use super::util::percent;
use ascmearc_core::alignment::Alignment;
use ascmearc_core::content::{Altar, AltarWeights, Content, FaithId, Relation, Stranger};
use std::fmt::Write as _;

/// A row's shares of the three kinds, hallowed, old, unhallowed.
fn shares(w: &AltarWeights) -> String {
    let total = f64::from(w.total().max(1));
    (Alignment::ALL.iter())
        .map(|&s| percent(f64::from(w.of(s)) * 100.0 / total))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// How often a generated altar is hallowed, old, or unhallowed: everywhere by default, then each
/// run of floors of a dungeon that sets its own, with the church its altars are named for.
pub(super) fn altar_places(content: &Content) -> String {
    let defaults = content.altars().weights;
    let mut out =
        String::from("| Place | Hallowed | Old | Unhallowed |\n|---|:---:|:---:|:---:|\n");
    let _ = writeln!(out, "| Anywhere else | {} |", shares(&defaults));
    let mut branches: Vec<_> = content.dungeons().collect();
    branches.sort_by(|a, b| a.name.cmp(&b.name));
    for d in branches {
        // Runs of floors with the same weights and church.
        let mut runs: Vec<(u32, u32, AltarWeights, Option<FaithId>)> = Vec::new();
        for depth in 1..=d.depth {
            let Some(plan) = d.plan(depth) else { continue };
            let key = (plan.altars, plan.altar_faith);
            match runs.last_mut() {
                Some(run) if (run.2, run.3) == key && run.1 + 1 == depth => run.1 = depth,
                _ => runs.push((depth, depth, key.0, key.1)),
            }
        }
        let own =
            |run: &&(u32, u32, AltarWeights, Option<FaithId>)| run.2 != defaults || run.3.is_some();
        let whole = runs.len() == 1;
        for (from, to, weights, faith) in runs.iter().filter(own) {
            let floors = match (whole, from == to) {
                (true, _) => String::new(),
                (false, true) => format!(", floor {from}"),
                (false, false) => format!(", floors {from}–{to}"),
            };
            let named = faith.map_or(String::new(), |f| format!(" ({}'s)", content.faith(f).name));
            let _ = writeln!(out, "| {}{floors}{named} | {} |", d.name, shares(weights));
        }
    }
    out
}

/// What an altar does with a stranger's prayer, in words.
fn custom(stranger: Stranger) -> &'static str {
    match stranger {
        Stranger::Cold => "Not heard: no strain, and nothing happens",
        Stranger::Hears => "Heard by the altar's own god, at the full strain; your alignment moves",
        Stranger::Bane => "Not heard, and the god strikes: one minor or moderate bane",
    }
}

/// The strain a prayer of the altar's own side adds there, in percent, as a faith of the side
/// would have it (the first faith of `side`, every shipped faith's being the same).
fn own_strain(content: &Content, side: Alignment, relation: Relation) -> String {
    let faith = (content.faiths().list()).find(|(_, d)| d.side == Some(side));
    faith.map_or("—".into(), |(id, _)| {
        format!("{}%", content.altar_strain(id, relation))
    })
}

/// What each kind of living altar, and each church's named altar, does with a prayer: of its
/// own side (the share of the strain), and of a stranger (the custom).
pub(super) fn altar_customs(content: &Content) -> String {
    let mut out =
        String::from("| Altar | A prayer of its side | A stranger's prayer |\n|---|:---:|---|\n");
    for side in [Alignment::Good, Alignment::Evil] {
        let kind = content.altars().kind(side);
        let _ = writeln!(
            out,
            "| {} {} | {} of the strain | {} |",
            super::util::capital(super::util::article(&kind.name)),
            kind.name,
            own_strain(content, side, Relation::Own),
            custom(kind.stranger),
        );
    }
    for (id, def) in content.faiths().list() {
        let Some(side) = def.side.filter(|&s| s != Alignment::Neutral) else {
            continue;
        };
        let altar = Altar {
            side,
            faith: Some(id),
            home: false,
        };
        let Relation::Stranger(stranger) = content.altar_relation(None, &altar) else {
            continue;
        };
        let home = content.altar_strain(id, Relation::Home);
        let _ = writeln!(
            out,
            "| One named for {} | {} of the strain ({home}% for its own faithful at its home altar) | {} |",
            def.name,
            own_strain(content, side, Relation::Own),
            custom(stranger),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_customs_name_every_church_of_a_side() {
        let content = ascmearc_assets::content().expect("content loads");
        let table = altar_customs(&content);
        assert!(table.contains("| A hallowed altar | 50% of the strain | Not heard"));
        assert!(table.contains("One named for the Hearth"));
        assert!(table.contains("One named for the Howl"));
        assert!(!table.contains("the Frogs Beyond"));
    }
}
