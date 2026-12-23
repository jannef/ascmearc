// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The loot probes (core's loot tests check each rule on rigged draws): what finds come to over
//! many, made by core's public loot steps (`magic/loot.rs`) as floor loot, a chest, or a kit makes
//! them. Each seed's sample is the share of [`FINDS`] finds of its own stream that show the thing
//! measured.

use super::{Probe, Unit};
use ascmearc_simulation::content::{Content, MAX_ITEM_LEVEL, ObjectId};
use ascmearc_simulation::magic::loot::{self, Finder, Origin, Spec};
use ascmearc_simulation::magic::{LootGrade, Rarity};
use ascmearc_simulation::object::Stack;
use ascmearc_simulation::rng::Rng;
use std::collections::BTreeSet;
use std::sync::Arc;

/// The finds each seed makes: a share over them is that seed's sample.
const FINDS: u32 = 50;

/// A probe whose seed's sample is the share of [`FINDS`] draws `shows` says yes to, each draw
/// handed that seed's stream `label`; `None` from `shows` does not count.
fn share(
    id: &str,
    label: &'static str,
    shows: impl Fn(&Arc<Content>, &mut Rng) -> Option<bool> + 'static,
) -> Probe {
    Probe {
        id: id.into(),
        unit: Unit::Percent,
        sample: Box::new(move |c, seed| {
            let mut rng = Rng::stream(seed, label);
            let seen: Vec<bool> = (0..FINDS).filter_map(|_| shows(c, &mut rng)).collect();
            let yes = seen.iter().filter(|&&s| s).count();
            (!seen.is_empty()).then(|| yes as f64 / seen.len() as f64)
        }),
    }
}

fn object(c: &Content, id: &str) -> ObjectId {
    c.object_id(id).unwrap_or_else(|| panic!("object `{id}`"))
}

/// A floor find of item level `level`, at least of `grade`, for `finder`, none found yet.
fn find(
    c: &Content,
    (level, grade): (u8, LootGrade),
    finder: &Finder,
    rng: &mut Rng,
) -> Option<Stack> {
    let spec = Spec::new(Origin::Floor, level).grade(grade);
    loot::find(c.view(""), &spec, finder, &mut BTreeSet::new(), rng)
}

/// What a stack holds that core keeps to its rules (its magic, its make), read from its save
/// form: a probe looks at a find as the save does, the game's public face of a stack.
fn saved(stack: &Stack) -> serde_json::Value {
    serde_json::to_value(stack).unwrap_or_default()
}

/// How many affixes `stack` rolled, if it is magic.
fn affixes(stack: &Stack) -> Option<usize> {
    saved(stack)["rare"]["magic"]["affixes"]
        .as_array()
        .map(Vec::len)
}

/// Whether `stack` is made finer than plain (Fine, Marvellous, or Masterwork).
fn improved(stack: &Stack) -> bool {
    (saved(stack)["rare"]["worked"]["improved"].as_array()).is_some_and(|a| !a.is_empty())
}

/// Whether `stack` is a unique of the drop pool.
fn unique(c: &Content, stack: &Stack) -> bool {
    ascmearc_simulation::magic::drop_pool::member(c, stack).is_some()
}

/// Every class loot may roll magic, for a find made short of its trim.
fn magic_classes(c: &Content) -> Vec<ascmearc_simulation::content::ItemClassId> {
    let mut classes: Vec<_> = (c.object_defs().iter())
        .filter(|o| o.frequency > 0 && o.kind.is_some())
        .map(|o| o.class)
        .collect();
    classes.sort();
    classes.dedup();
    classes
}

/// A rare find of floor loot at `level` short of its trim, and its affixes.
fn untrimmed_rare(c: &Content, level: u8, rng: &mut Rng) -> Option<Stack> {
    let classes = magic_classes(c);
    let spec = Spec::new(Origin::Floor, level).classes(&classes);
    let base = loot::base(c, &spec, rng)?;
    let spec = spec.grade(LootGrade::Rare);
    Some(loot::make_unfinished(c, &spec, base, 1, &Finder::NONE, rng))
}

/// The affixes a rare find of `level` keeps once trimmed.
fn kept(c: &Content, level: u8, rng: &mut Rng) -> Option<usize> {
    let made = untrimmed_rare(c, level, rng)?;
    let done = loot::finished(c, rng, made);
    affixes(&done)
}

pub(super) fn probes() -> Vec<Probe> {
    let finder = |unique| Finder {
        unique,
        ..Finder::NONE
    };
    let rarity = |want: Rarity| {
        move |c: &Arc<Content>, rng: &mut Rng| {
            find(c, (4, LootGrade::Any), &Finder::NONE, rng).map(|s| s.rarity() == want)
        }
    };
    let rolled = |n: usize| {
        move |c: &Arc<Content>, rng: &mut Rng| {
            untrimmed_rare(c, 8, rng).and_then(|s| affixes(&s).map(|a| a == n))
        }
    };
    let kept_three =
        |level: u8| move |c: &Arc<Content>, rng: &mut Rng| kept(c, level, rng).map(|n| n >= 3);
    let improved = |id: &'static str, count: u32| {
        move |c: &Arc<Content>, rng: &mut Rng| {
            let spec = Spec::new(Origin::Floor, 20);
            let made = loot::make(c, &spec, object(c, id), count, &Finder::NONE, rng);
            Some(improved(&made))
        }
    };
    vec![
        share("loot_unique_of_rare_il40", "loot/unique", move |c, rng| {
            find(c, (MAX_ITEM_LEVEL, LootGrade::Rare), &finder(0), rng).map(|s| unique(c, &s))
        }),
        share(
            "loot_unique_of_rare_il40_finder100",
            "loot/unique",
            move |c, rng| {
                find(c, (MAX_ITEM_LEVEL, LootGrade::Rare), &finder(100), rng).map(|s| unique(c, &s))
            },
        ),
        share(
            "loot_rarity_normal_il4",
            "loot/rarity",
            rarity(Rarity::Normal),
        ),
        share(
            "loot_rarity_magic_il4",
            "loot/rarity",
            rarity(Rarity::Magic),
        ),
        share("loot_rarity_rare_il4", "loot/rarity", rarity(Rarity::Rare)),
        share("loot_magic_two_affixes_il8", "loot/magic", |c, rng| {
            let spec = Spec::new(Origin::Floor, 8)
                .classes(&[])
                .grade(LootGrade::Magic);
            let base = loot::base(c, &spec, rng)?;
            let made = loot::make_unfinished(c, &spec, base, 1, &Finder::NONE, rng);
            (made.rarity() == Rarity::Magic).then(|| affixes(&made) == Some(2))
        }),
        share("loot_rare_rolled_three_il8", "loot/rare", rolled(3)),
        share("loot_rare_rolled_six_il8", "loot/rare", rolled(6)),
        share("loot_rare_kept_three_il1", "loot/kept", kept_three(1)),
        share("loot_rare_kept_three_il8", "loot/kept", kept_three(8)),
        share("loot_rare_kept_three_il32", "loot/kept", kept_three(32)),
        share("loot_rare_kept_three_il40", "loot/kept", kept_three(40)),
        share("loot_item_level_raised", "loot/explode", |c, rng| {
            Some(loot::item_level(c, &Spec::new(Origin::Floor, 5), rng) > 5)
        }),
        share("loot_count_quantity25_three", "loot/count", |c, rng| {
            let more = Finder {
                quantity: 25,
                ..Finder::NONE
            };
            Some(loot::count(c, &Spec::new(Origin::Floor, 6).count(2), &more, rng) == 3)
        }),
        share(
            "make_long_sword_il20_improved",
            "loot/make",
            improved("long_sword", 1),
        ),
        share(
            "make_arrows_il20_improved",
            "loot/make",
            improved("arrow", 12),
        ),
        share("grimoire_of_a_spell_scroll", "loot/grimoire", |c, rng| {
            let scroll = object(c, "scroll_of_frost");
            Some(c.grimoire_or(rng, scroll) != scroll)
        }),
        share("chest_purse_more_coins_finder40", "loot/chest", |c, rng| {
            let coin = ascmearc_simulation::wealth::currency(c);
            let coins = |finder: &Finder, rng: &mut Rng| -> u32 {
                let found = &mut BTreeSet::new();
                (ascmearc_simulation::chest::roll_contents(c.view(""), rng, 9, finder, found)
                    .iter())
                .filter(|s| s.object == coin)
                .map(|s| s.count)
                .sum()
            };
            let wealthy = Finder {
                coins: 40,
                ..Finder::NONE
            };
            let fresh = rng.clone();
            rng.next_u32();
            Some(coins(&wealthy, &mut fresh.clone()) > coins(&Finder::NONE, &mut fresh.clone()))
        }),
    ]
}
