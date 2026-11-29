//! Offerings (`data/piety.toml` `[sacrifice]` and `offerings`, each faith's own rows): what an
//! offering on an altar buys, and what each god takes and at what share of its worth. The game
//! says none of it; the wiki states every number.

use ascmearc_core::content::{Content, Offerings};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// What each god takes, its side's rows and its own merged, a row per share of the worth: the
/// things named by their class (or object), lower-case.
pub(super) fn offerings(content: &Content) -> String {
    let Some(rules) = content.piety().filter(|p| p.sacrifice.is_some()) else {
        return "No god takes an offering.\n".into();
    };
    let mut out = String::from("| God | Takes | Counts for |\n|---|---|:---:|\n");
    for (id, def) in content.faiths().list() {
        let Some(table) = rules.table(id) else {
            continue;
        };
        let god = ascmearc_core::text::capitalized(&def.name);
        for (worth, things) in by_worth(content, &table.offerings).into_iter().rev() {
            let _ = writeln!(out, "| {god} | {} | {worth} % |", things.join(", "));
        }
    }
    out
}

/// The things `offerings` takes, grouped by the percent of their worth they count for, each
/// group in the classes' order, then the objects'.
fn by_worth(content: &Content, offerings: &Offerings) -> BTreeMap<u16, Vec<String>> {
    let mut out: BTreeMap<u16, Vec<String>> = BTreeMap::new();
    for (&class, &worth) in &offerings.classes {
        let name = content.item_class(class).name.to_lowercase();
        out.entry(worth).or_default().push(name);
    }
    for (&object, &worth) in &offerings.objects {
        let name = content.object(object).name.clone();
        out.entry(worth).or_default().push(name);
    }
    out
}

/// What an offering buys: the gold to a point of piety, each other coin's rate, the strain it
/// eases, and from where it is taken gladly.
pub(super) fn offerings_rates(content: &Content) -> String {
    let Some(rules) = content.piety().and_then(|p| p.sacrifice.as_ref()) else {
        return "No god takes an offering.\n".into();
    };
    let mut out = String::from("| An offering | Amount |\n|---|:---:|\n");
    let _ = writeln!(
        out,
        "| Worth in gold for each point of piety | {} |",
        rules.gold
    );
    for (&coin, &per) in &rules.coins {
        let name = &content.object(coin).plural;
        let _ = writeln!(out, "| {} worth one gold coin | {per} |", capital(name));
    }
    let _ = writeln!(
        out,
        "| Strain eased, for each point of piety | {} |",
        f64::from(rules.ease) / 100.0
    );
    let _ = writeln!(
        out,
        "| Piety from which the offering is taken gladly | {} |",
        rules.great
    );
    out
}

fn capital(s: &str) -> String {
    ascmearc_core::text::capitalized(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_is_made_from_the_data() {
        let content = ascmearc_assets::content().expect("content");
        let gods = offerings(&content);
        assert!(
            gods.contains("| The Mynster | light sources, potions, coins | 100 % |"),
            "{gods}"
        );
        assert!(gods.contains("| The Reckoner | coins | 200 % |"), "{gods}");
        assert!(gods.contains("| The Glimmering | gems | 150 % |"), "{gods}");
        assert!(
            gods.contains("| The Big Ones | food, coins | 100 % |"),
            "{gods}"
        );
        assert!(!gods.contains("Frogs"), "{gods}");
        let rates = offerings_rates(&content);
        assert!(
            rates.contains("| Worth in gold for each point of piety | 10 |"),
            "{rates}"
        );
        assert!(
            rates.contains("| Copper coins worth one gold coin | 10 |"),
            "{rates}"
        );
        assert!(
            rates.contains("| Strain eased, for each point of piety | 1 |"),
            "{rates}"
        );
        assert!(rates.contains("taken gladly | 50 |"), "{rates}");
    }
}
