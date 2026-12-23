//! The finder (`magic/finder.rs`): each modifier is read at its one step, and none takes from
//! another's kind:
//! more finds take no rarity, likelier rarities take no finds, and no modifier of one kind
//! (items, coins, gems) changes another kind at all. The purse's own half is in
//! `wealth/purse_tests.rs`.

use super::finder::Finder;
use super::loot::{self, Origin, Spec};
use crate::content::Rarity;
use crate::object::Stack;
use crate::rng::Rng;
use crate::talent::{FortuneMods, TalentMods};
use crate::test_support::CONTENT;
use crate::test_support::drawing;
use crate::wealth;
use std::collections::{BTreeMap, BTreeSet};

/// A finder with only `rarity` and `unique`, of `value` each.
fn quality(value: i32) -> Finder {
    Finder {
        rarity: value,
        unique: value,
        ..Finder::NONE
    }
}

fn quantity(value: i32) -> Finder {
    Finder {
        quantity: value,
        ..Finder::NONE
    }
}

/// `count` finds with a finder: how many, and the draw of a hundred it makes, if any. Only
/// `quantity` counts, and only a fraction of a find is drawn for: one more on a draw under it. How
/// many a quantity brings on average is a balance probe (`cargo xtask balance --only loot_count`).
#[test]
fn the_count_reads_quantity_alone_and_draws_only_for_a_fraction() {
    for (count, finder, drawn, finds) in [
        (3, Finder::NONE, None, 3),
        (
            3,
            Finder {
                coins: 300,
                gems: 300,
                ..quality(300)
            },
            None,
            3,
        ),
        (2, quantity(25), Some(49), 3),
        (2, quantity(25), Some(50), 2),
        (2, quantity(100), None, 4),
        (2, quantity(-50), None, 1),
    ] {
        let mut rng = drawing("q", &drawn.map_or(vec![], |d| vec![(100, d)]));
        let mut after = rng.clone();
        if drawn.is_some() {
            after.below(100);
        }
        let spec = Spec::new(Origin::Floor, 6).count(count);
        let got = loot::count(&CONTENT, &spec, &finder, &mut rng);
        assert_eq!(
            (got, rng),
            (finds, after),
            "{count} for {finder:?}, {drawn:?}"
        );
    }
}

/// A find is the same item from the same draws whatever its finder's `quantity`, `coins`, and
/// `gems`.
#[test]
fn a_find_reads_no_quantity_coins_or_gems() {
    let finder = quality(50);
    let find = |finder: &Finder, grade, seed| {
        let mut rng = Rng::stream(seed, "finder-test");
        let (spec, taken) = (
            Spec::new(Origin::Floor, 12).grade(grade),
            &mut BTreeSet::new(),
        );
        let found = loot::find(CONTENT.view(""), &spec, finder, taken, &mut rng);
        (found, rng)
    };
    for with in [
        Finder {
            quantity: 200,
            ..finder
        },
        Finder {
            coins: 100,
            ..finder
        },
        Finder {
            gems: 250,
            ..finder
        },
    ] {
        for grade in [super::LootGrade::Any, super::LootGrade::Magic] {
            for seed in 0..5 {
                let (plain, more) = (find(&finder, grade, seed), find(&with, grade, seed));
                assert_eq!(plain, more, "{with:?}, seed {seed}");
            }
        }
    }
}

/// A row that takes no finder takes no quantity.
#[test]
fn a_row_that_takes_no_finder_takes_no_quantity() {
    let room = Spec::new(Origin::RoomLoot, 6).count(2);
    let mut rng = Rng::stream(1, "finder-test");
    assert_eq!(loot::count(&CONTENT, &room, &quantity(100), &mut rng), 2);
}

/// The finder's `rarity` weighs magic and rare more: on a stream whose rarity draw is a normal
/// find's with no finder, a finder of +100 % finds the same ring magic or better.
#[test]
fn a_finders_rarity_turns_a_normal_find_magic() {
    let c = &*CONTENT;
    let ring = (c.object_defs().iter().enumerate())
        .find(|(_, o)| o.is_jewellery() && o.kind.is_some())
        .map(|(i, _)| crate::content::ObjectId(i as u16))
        .expect("a ring");
    let weight = |r: Rarity| c.affixes().rarity_weight(r);
    let normal = weight(Rarity::Normal);
    let plain = normal + weight(Rarity::Magic) + weight(Rarity::Rare);
    let scaled = |r| u32::try_from(TalentMods::scaled(u64::from(weight(r)), 100)).expect("small");
    let lucky = normal + scaled(Rarity::Magic) + scaled(Rarity::Rare);
    let rng = crate::test_support::rigged_stream("rarity", |r| {
        r.clone().below(plain) < normal && r.below(lucky) >= normal
    });
    let spec = Spec::new(Origin::Floor, 6);
    let make = |finder: &Finder| loot::make_unfinished(c, &spec, ring, 1, finder, &mut rng.clone());
    assert_eq!(make(&Finder::NONE).rarity(), Rarity::Normal);
    assert_ne!(make(&quality(100)).rarity(), Rarity::Normal);
}

#[test]
fn the_wealth_talents_are_the_finders_gems_and_rarity() {
    let talents = TalentMods {
        fortune: FortuneMods {
            loot_magic_percent: 50,
            gem_find_percent: 150,
            ..FortuneMods::default()
        },
        ..TalentMods::default()
    };
    let expected = Finder {
        gems: 150,
        rarity: 50,
        ..Finder::NONE
    };
    assert_eq!(Finder::of(&talents), expected);
}

/// What a roll gave, by kind: its items, its coins, its loose gems, each counted by what the
/// stack is (all but its count), so stacks joined on a cell count the same as apart.
type Kinds = [BTreeMap<String, u32>; 3];

fn kinds<'a>(stacks: impl IntoIterator<Item = &'a Stack>) -> Kinds {
    let coin = wealth::currency(&CONTENT);
    let gem = CONTENT.gems().object;
    let mut out: Kinds = Default::default();
    for stack in stacks {
        let kind = match stack.object {
            o if o == coin => 1,
            o if o == gem => 2,
            _ => 0,
        };
        let mut one = stack.clone();
        one.count = 1;
        *out[kind].entry(format!("{one:?}")).or_default() += stack.count;
    }
    out
}

/// A finder of one kind's fields alone: the items', the coins', the gems'.
const OF_KIND: [Finder; 3] = [
    Finder {
        quantity: 100,
        rarity: 200,
        unique: 200,
        ..Finder::NONE
    },
    Finder {
        coins: 100,
        ..Finder::NONE
    },
    Finder {
        gems: 250,
        ..Finder::NONE
    },
];

/// That over `roll`, a modifier of one kind leaves every other kind exactly as with none.
fn each_kind_alone(what: &str, roll: impl Fn(&Finder) -> Kinds) {
    let none = roll(&Finder::NONE);
    for (kind, finder) in OF_KIND.iter().enumerate() {
        let with = roll(finder);
        for other in (0..3).filter(|&k| k != kind) {
            let moved = format!("{what}: {finder:?} moved kind {other}");
            assert_eq!(with[other], none[other], "{moved}");
        }
    }
}

/// The invariant across kinds, exact: every source draws one fork
/// of its stream and its items, its coins, and its gems each from a generator of their own, so
/// no modifier of one kind changes another kind at all, seed for seed: in a chest.
#[test]
fn no_modifier_of_one_kind_changes_another_kind_in_a_chest() {
    for level in [1, 12, 40] {
        for seed in 0..3 {
            each_kind_alone(&format!("chest {level}, seed {seed}"), |finder| {
                let mut rng = Rng::stream(seed, "finder-test");
                let taken = &mut BTreeSet::new();
                let view = CONTENT.view("");
                kinds(&crate::chest::roll_contents(
                    view, &mut rng, level, finder, taken,
                ))
            });
        }
    }
}

/// The same over a whole generated level each of three kinds (the floor, its vault cells,
/// hoards, dens, chests, and treasure rooms): one floor of each.
#[test]
fn no_modifier_of_one_kind_changes_another_kind_on_a_generated_level() {
    for id in ["wyrtholm:2", "fennmynster:3", "skeul_hir:1"] {
        each_kind_alone(id, |finder| {
            let visit = crate::mapgen::Visit {
                finder: *finder,
                ..Default::default()
            };
            let t = crate::mapgen::generate_for(&CONTENT, ("ascmearc", 0), id, None, &visit)
                .expect("level");
            let held = t.chests.values().flat_map(|c| c.holds.iter());
            kinds(t.objects.values().flatten().chain(held))
        });
    }
}
