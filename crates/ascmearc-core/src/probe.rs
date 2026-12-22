//! Dev probes: stable text about what the content and the generators make, printed by
//! `ascmearc-cli` (`docs/dev/cli.md`) so a branch can be diffed against `main` instead of writing
//! a throwaway test. Ground truth: dev tools only, never presentation.
//!
//! - [`loot()`]: a histogram of what one loot source finds, over many rolls (the item levels its
//!   magic and rare finds were made at among it).
//! - [`level`]: one line per generated level: its size, what stands and lies on it, and a hash
//!   of the whole template.

use crate::chest;
use crate::content::{Content, LevelTemplate, Rarity};
use crate::magic::loot::{self, Finder, Origin, Spec};
use crate::object::Stack;
use crate::rng::Rng;
use crate::world::fnv1a;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// The loot source named `id` (a row of `data/loot_sources.toml`: `chest`, `drop`, `floor`, ...).
pub fn origin(id: &str) -> Result<Origin, String> {
    (Origin::ALL.iter().copied())
        .find(|o| o.id() == id)
        .ok_or_else(|| {
            let known: Vec<&str> = Origin::ALL.iter().map(|o| o.id()).collect();
            format!("unknown loot source `{id}` (known: {})", known.join(", "))
        })
}

/// What `rolls` finds of `origin` at item level `level` hold for `finder`, counted: a chest as
/// [`chest::roll_contents`] fills one (its items and its purse), any other source as
/// [`loot::finds`] makes one find. Roll `i` draws from the stream `probe/loot/i` of `seed`, and
/// each starts with no unique found, so the rolls are independent.
pub fn loot(
    content: &Content,
    (origin, level): (Origin, u8),
    rolls: u32,
    finder: &Finder,
    seed: u64,
) -> String {
    let mut bases: BTreeMap<&str, (u32, u64)> = BTreeMap::new();
    let mut rarities = [0u32; 4];
    let mut affixes: BTreeMap<(String, u8), u32> = BTreeMap::new();
    let mut uniques: BTreeMap<String, u32> = BTreeMap::new();
    let mut levels: BTreeMap<u8, u32> = BTreeMap::new();
    let mut stacks = 0u32;
    let view = content.view("");
    for i in 0..rolls {
        let mut rng = Rng::stream(seed, &format!("probe/loot/{i}"));
        let mut found = BTreeSet::new();
        let found = match origin {
            Origin::Chest => chest::roll_contents(view, &mut rng, level, finder, &mut found),
            _ => loot::finds(
                view,
                &Spec::new(origin, level),
                finder,
                &mut found,
                &mut rng,
            ),
        };
        for stack in &found {
            stacks += 1;
            let base = bases.entry(&content.object(stack.object).name).or_default();
            base.0 += 1;
            base.1 += u64::from(stack.count);
            rarities[stack.rarity() as usize] += 1;
            if let Some(magic) = stack.magic().filter(|m| m.unique.is_none()) {
                *levels.entry(magic.level).or_default() += 1;
            }
            tally_magic(stack, &mut affixes, &mut uniques);
        }
    }
    let mut out = String::new();
    let per = f64::from(stacks) / f64::from(rolls.max(1));
    let _ = writeln!(
        out,
        "loot: {} at item level {level}, {rolls} rolls, seed {seed}, finder {finder:?}",
        origin.id()
    );
    let _ = writeln!(out, "stacks {stacks} ({per:.2} a roll)");
    let names = ["normal", "magic", "rare", "unique"];
    let rarity: Vec<String> = (names.iter().zip(rarities))
        .map(|(n, c)| format!("{n} {c}"))
        .collect();
    let _ = writeln!(out, "rarity: {}", rarity.join(", "));
    // The item levels magic and rare finds were made at (the exploding roll's).
    let levels: Vec<String> = (levels.iter())
        .map(|(level, n)| format!("{level} {n}"))
        .collect();
    let _ = writeln!(out, "item level (magic and rare): {}", levels.join(", "));
    let _ = writeln!(out, "\nbases (stacks, items):");
    let mut bases: Vec<_> = bases.into_iter().collect();
    bases.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
    for (name, (n, items)) in bases {
        let _ = writeln!(out, "{n:>7} {items:>9}  {name}");
    }
    let _ = writeln!(out, "\naffixes (id, tier):");
    let mut affixes: Vec<_> = affixes.into_iter().collect();
    affixes.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for ((id, tier), n) in affixes {
        let _ = writeln!(out, "{n:>7}  {id} {tier}");
    }
    if !uniques.is_empty() {
        let _ = writeln!(out, "\nuniques:");
        for (id, n) in uniques {
            let _ = writeln!(out, "{n:>7}  {id}");
        }
    }
    out
}

/// Counts `stack`'s affixes by id and tier, or the unique it is.
fn tally_magic(
    stack: &Stack,
    affixes: &mut BTreeMap<(String, u8), u32>,
    uniques: &mut BTreeMap<String, u32>,
) {
    let Some(magic) = stack.magic() else {
        return;
    };
    if magic.rarity == Rarity::Unique {
        let id = magic.unique.map(String::from).unwrap_or_default();
        *uniques.entry(id).or_default() += 1;
        return;
    }
    for affix in &magic.affixes {
        *affixes
            .entry((affix.id.to_string(), affix.tier))
            .or_default() += 1;
    }
}

/// One line about a generated level: its id and size; its creatures, its piles' stacks (magic,
/// rare, and unique among them), its chests and their stacks, traps, lights, secret doors, and
/// special rooms; and a 64-bit FNV-1a hash of the template's `Debug`, which moves with anything
/// on it, so two branches' lines differ wherever their levels do.
pub fn level(level: &LevelTemplate) -> String {
    let piles = level.objects.values().flatten();
    let held = level.chests.values().flat_map(|c| &c.holds);
    let mut rarities = [0usize; 4];
    for stack in piles.clone() {
        rarities[stack.rarity() as usize] += 1;
    }
    format!(
        "{} {}x{}: creatures {}, stacks {} (magic {}, rare {}, unique {}), chests {} holding {}, \
         traps {}, lights {}, secrets {}, rooms {}, hash {:016x}",
        level.id,
        level.terrain.width(),
        level.terrain.height(),
        level.creatures.len(),
        piles.count(),
        rarities[Rarity::Magic as usize],
        rarities[Rarity::Rare as usize],
        rarities[Rarity::Unique as usize],
        level.chests.len(),
        held.count(),
        level.traps.len(),
        level.lights.len(),
        level.secrets.len(),
        level.rooms.len(),
        fnv1a(format!("{level:?}").as_bytes()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::builtin;

    #[test]
    fn loot_is_the_same_for_the_same_seed_and_counts_every_stack() {
        let content = builtin();
        let chest = origin("chest").expect("a source");
        let a = loot(&content, (chest, 12), 200, &Finder::NONE, 1);
        assert_eq!(a, loot(&content, (chest, 12), 200, &Finder::NONE, 1));
        assert_ne!(a, loot(&content, (chest, 12), 200, &Finder::NONE, 2));
        assert!(
            a.starts_with("loot: chest at item level 12, 200 rolls"),
            "{a}"
        );
        assert!(a.contains("rarity: normal "), "{a}");
        // A chest's band raises its item level; the exploding roll makes some higher
        // still: more than one level among them.
        let levels = (a.lines())
            .find_map(|l| l.strip_prefix("item level (magic and rare): "))
            .expect("the item levels line");
        assert!(levels.contains(", "), "{levels}");
        let lucky = Finder {
            rarity: 200,
            ..Finder::NONE
        };
        assert_ne!(a, loot(&content, (chest, 12), 200, &lucky, 1));
        assert!(origin("nowhere").unwrap_err().contains("chest"));
    }

    #[test]
    fn a_level_line_names_its_level_and_hash() {
        let content = builtin();
        let made = crate::mapgen::generate(&content, ("showcase", 1), "depths:2", None)
            .expect("generates");
        let line = level(&made);
        assert!(line.starts_with("depths:2 "), "{line}");
        assert_eq!(line, level(&made.clone()));
        let other = crate::mapgen::generate(&content, ("showcase", 2), "depths:2", None)
            .expect("generates");
        assert_ne!(line, level(&other));
    }

    /// The magic, rare, and unique counts are of the floor's stacks only: a chest's magic
    /// stacks count among what it holds, not among the floor's.
    #[test]
    fn a_level_line_counts_rarities_on_the_floor_only() {
        let content = builtin();
        let mut made = crate::mapgen::generate(&content, ("showcase", 1), "depths:2", None)
            .expect("generates");
        let lucky = Finder {
            rarity: 1000,
            ..Finder::NONE
        };
        let mut rng = Rng::stream(1, "probe/test");
        let magic: Vec<Stack> =
            chest::roll_contents(content.view(""), &mut rng, 20, &lucky, &mut BTreeSet::new())
                .into_iter()
                .filter(|s| s.rarity() != Rarity::Normal)
                .collect();
        assert!(!magic.is_empty(), "a lucky chest holds magic");
        made.objects.clear();
        made.chests.clear();
        let held = magic.len();
        let chest = chest::Chest {
            level: 20,
            holds: magic,
        };
        made.chests.insert(crate::geom::Pos::new(1, 1), chest);
        let line = level(&made);
        assert!(
            line.contains(&format!(
                "stacks 0 (magic 0, rare 0, unique 0), chests 1 holding {held}"
            )),
            "{line}"
        );
    }
}
