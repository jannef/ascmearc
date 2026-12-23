//! The loot sources (`data/loot_sources.toml`, docs/dev/items.md "Loot"): every place
//! an item is found or made, the least rarity of what it gives, whether the finder's talents
//! count, whether a curse may roll, and whether arms and armour may come Fine or better; then
//! which of them may give a unique of the drop pool. And the odds of one find by its least
//! rarity, the drop pool's included. Coins and loose gems are the purse's (`purses.rs`).

use super::util::{percent_of, thousands};
use ascmearc_simulation::content::{Content, Rarity};
use ascmearc_simulation::magic::LootGrade;
use ascmearc_simulation::magic::loot::Origin;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("loot-sources.md", loot_sources),
    ("loot-odds.md", loot_odds),
    ("loot-higher.md", loot_higher),
];

/// Where `origin`'s items are found, in a player's words, linked to where the wiki tells of it.
fn place(origin: Origin) -> &'static str {
    match origin {
        Origin::Floor => "On the floor of a dungeon level",
        Origin::VaultCell => "In a vault",
        Origin::Chest => "In a [chest](chests.md#what-a-chest-holds), a treasure room's too",
        Origin::Hoard => "In a [tempting hoard](special-rooms.md#room-hoard)",
        Origin::Den => "In a [teeming den](teeming-dens.md)'s hoard",
        Origin::RoomLoot => {
            "A special room's own loot (a [scriptorium](special-rooms.md#room-scriptorium)'s scrolls)"
        }
        Origin::Drop => "Dropped by a creature where it dies",
        Origin::Feature => "Left by a [feature](altars-forges-springs.md)",
        Origin::Stipend => "The [aristocrat's stipend](class-aristocrat.md#stipend)",
        Origin::Quarrel => "The hoard of [the wizards' quarrel](quests.md#the-wizards-quarrel)",
        Origin::Gear => "A creature's magic [gear](creature-gear.md)",
        Origin::Goods => "A [shop](shops.md#buying)'s goods",
        Origin::Kit => "A [starting kit](starting-kit.md)'s magic item, a background's gift",
        Origin::Animated => "What an [animated thing](animated.md) is made of",
    }
}

/// `origin`'s items in a few words, for the sentence after the table.
fn short(origin: Origin) -> &'static str {
    match origin {
        Origin::Floor => "on a floor",
        Origin::VaultCell => "in a vault",
        Origin::Chest => "in a chest",
        Origin::Hoard => "in a tempting hoard",
        Origin::Den => "in a den's hoard",
        Origin::RoomLoot => "in a special room's own loot",
        Origin::Drop => "dropped by a creature",
        Origin::Feature => "left by a feature",
        Origin::Stipend => "of the stipend",
        Origin::Quarrel => "of the quarrel's hoard",
        Origin::Gear => "of a creature's gear",
        Origin::Goods => "of a shop",
        Origin::Kit => "of a kit",
        Origin::Animated => "of an animated thing",
    }
}

/// The places of `origins` as a list in words: "a, b, and c".
fn listed(origins: &[Origin]) -> String {
    match origins {
        [] => "nowhere".to_string(),
        [one] => short(*one).to_string(),
        [rest @ .., last] => {
            let rest: Vec<&str> = rest.iter().map(|o| short(*o)).collect();
            format!("{}, or {}", rest.join(", "), short(*last))
        }
    }
}

/// Who decides the least rarity of a source whose own data gives it.
fn given(word: &str) -> &'static str {
    match word {
        "legend" => "set by the vault",
        "band" => "set by the chest",
        "outcome" => "set by the feature",
        "line" => "set by the kit",
        _ => "set by the place",
    }
}

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// Every source, in the table's order, with its row; then which may give a unique of the drop
/// pool, and how many a stack of ammunition found holds.
pub(super) fn loot_sources(content: &Content) -> String {
    let sources = content.loot_sources();
    let mut out = String::from(
        "| Where | Rarity at least | Talents count | Can be cursed | Can be Fine or better |\n\
         |---|---|:---:|:---:|:---:|\n",
    );
    for origin in Origin::ALL {
        let rule = sources.rule(origin);
        let least = match (rule.grade, origin.given()) {
            (Some(LootGrade::Any), _) => "any",
            (Some(LootGrade::Magic), _) => "magic",
            (Some(LootGrade::Rare), _) => "rare",
            (None, Some(word)) => given(word),
            (None, None) => "any",
        };
        let _ = writeln!(
            out,
            "| <a id=\"loot-source-{}\"></a>{} | {least} | {} | {} | {} |",
            origin.id().replace('_', "-"),
            place(origin),
            yes(rule.finder),
            yes(rule.curses),
            yes(rule.make),
        );
    }
    let (pool, never): (Vec<Origin>, Vec<Origin>) =
        (Origin::ALL.into_iter()).partition(|&o| sources.rule(o).pool);
    let _ = writeln!(
        out,
        "\nA rare item found {} may be a unique of [the drop pool](#the-drop-pool). One {} never is.",
        listed(&pool),
        listed(&never),
    );
    let [least, most] = sources.ammo;
    let _ = write!(
        out,
        "\nA stack of arrows, bolts, or sling stones found holds {least} to {most}, each as likely.\n"
    );
    out
}

/// "1 in N" for a chance of `part` in `of`, when N is whole; else the percent.
fn one_in(part: u64, of: u64) -> String {
    match (part, of) {
        (0, _) => "never".to_string(),
        (p, o) if o % p == 0 => format!(
            "1 in {}",
            thousands(u32::try_from(o / p).unwrap_or(u32::MAX))
        ),
        (p, o) => super::util::percent(p as f64 * 100.0 / o as f64),
    }
}

/// The odds of one item found, by the least rarity of its place, with no talents: normal,
/// magic, or rare, and a unique of the drop pool (where the place gives one and a unique is
/// open to the find's item level).
pub(super) fn loot_odds(content: &Content) -> String {
    let affixes = content.affixes();
    let unique = u64::from(affixes.unique_pool);
    let mut out = String::from(
        "| Rarity at least | Normal | Magic | Rare | A unique of the drop pool |\n\
         |---|:---:|:---:|:---:|:---:|\n",
    );
    for (word, least) in [
        ("any", Rarity::Normal),
        ("magic", Rarity::Magic),
        ("rare", Rarity::Rare),
    ] {
        let kept: Vec<(Rarity, u32)> = (Rarity::ROLLED.iter())
            .map(|&r| {
                (
                    r,
                    if r >= least {
                        affixes.rarity_weight(r)
                    } else {
                        0
                    },
                )
            })
            .collect();
        let total: u32 = kept.iter().map(|(_, w)| w).sum();
        let cell = |r: Rarity| {
            let w = kept.iter().find(|(k, _)| *k == r).map_or(0, |(_, w)| *w);
            if w == 0 {
                "-".to_string()
            } else {
                percent_of(w, total.max(1))
            }
        };
        let rare = u64::from(affixes.rarity_weight(Rarity::Rare));
        let _ = writeln!(
            out,
            "| {word} | {} | {} | {} | {} |",
            cell(Rarity::Normal),
            cell(Rarity::Magic),
            cell(Rarity::Rare),
            one_in(rare * unique, u64::from(total.max(1)) * 10_000),
        );
    }
    out
}

/// How many steps of the exploding item-level roll the table lists one by one; the rest share
/// a last row.
const HIGHER_ROWS: usize = 5;

/// The exploding item-level roll (`[item] explode`): which places' finds take it, then
/// how likely a find is to be made as if 0, 1, 2, ... danger levels higher, exactly (of the
/// 2^32 values of the one draw).
pub(super) fn loot_higher(content: &Content) -> String {
    let sources = content.loot_sources();
    let explode = &sources.explode;
    let (rolled, never): (Vec<Origin>, Vec<Origin>) =
        (Origin::ALL.into_iter()).partition(|&o| sources.rule(o).explode);
    let mut out = format!(
        "An item found {} may be made higher. One {} never is.\n\n",
        listed(&rolled),
        listed(&never),
    );
    out.push_str("| Made as if the danger were | Chance |\n|---|:---:|\n");
    let whole = (1u64 << 32) as f64;
    let share = |k: usize| explode.reach(k) as f64 * 100.0 / whole;
    for k in 0..HIGHER_ROWS {
        let what = match k {
            0 => "as it is".to_string(),
            1 => "1 level higher".to_string(),
            k => format!("{k} levels higher"),
        };
        let _ = writeln!(
            out,
            "| {what} | {} |",
            super::util::percent(share(k) - share(k + 1))
        );
    }
    let _ = writeln!(
        out,
        "| {HIGHER_ROWS} or more levels higher | {} |",
        super::util::percent(share(HIGHER_ROWS))
    );
    out
}
