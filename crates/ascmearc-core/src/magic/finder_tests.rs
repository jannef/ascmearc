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

#[test]
fn the_count_reads_quantity_alone_and_draws_nothing_without_it() {
    let spec = Spec::new(Origin::Floor, 6).count(3);
    for seed in 0..200 {
        let fresh = Rng::stream(seed, "finder-test");
        for finder in [Finder::NONE, quality(50), quality(300)] {
            let mut rng = fresh.clone();
            assert_eq!(loot::count(&CONTENT, &spec, &finder, &mut rng), 3);
            assert_eq!(rng, fresh, "no draw");
        }
    }
}

#[test]
fn a_find_never_reads_quantity() {
    for grade in [super::LootGrade::Any, super::LootGrade::Magic] {
        let spec = Spec::new(Origin::Floor, 12).grade(grade);
        for seed in 0..300 {
            let fresh = Rng::stream(seed, "finder-test");
            let (mut plain, mut more) = (fresh.clone(), fresh);
            let finder = quality(50);
            let with = Finder {
                quantity: 200,
                ..finder
            };
            let (mut a, mut b) = (BTreeSet::new(), BTreeSet::new());
            assert_eq!(
                loot::find(CONTENT.view(""), &spec, &finder, &mut a, &mut plain),
                loot::find(CONTENT.view(""), &spec, &with, &mut b, &mut more),
                "the same item"
            );
            assert_eq!(plain, more, "from the same draws");
        }
    }
}

/// More quantity is never fewer finds, from the same stream (an invariant of each).
#[test]
fn more_quantity_is_never_fewer_finds() {
    let spec = Spec::new(Origin::Floor, 6).count(2);
    for seed in 0..200 {
        let fresh = Rng::stream(seed, "finder-test");
        let mut last = 2;
        for q in [10, 25, 50, 100, 150] {
            let n = loot::count(&CONTENT, &spec, &quantity(q), &mut fresh.clone());
            assert!(n >= last, "{q} %: {n} after {last}");
            last = n;
        }
    }
}

/// Two finds 25 % more are two and a half: two, and a third on a draw under the half (50 of
/// 100), none on one of it. How many a quantity brings on average is a balance probe (`cargo
/// xtask balance --only loot_count`).
#[test]
fn a_fraction_of_a_find_is_one_more_on_a_draw_under_it() {
    let spec = Spec::new(Origin::Floor, 6).count(2);
    let count = |draw| {
        loot::count(
            &CONTENT,
            &spec,
            &quantity(25),
            &mut drawing("q", &[(100, draw)]),
        )
    };
    assert_eq!(count(49), 3);
    assert_eq!(count(50), 2);
}

/// A row that takes no finder takes no quantity.
#[test]
fn a_row_that_takes_no_finder_takes_no_quantity() {
    let room = Spec::new(Origin::RoomLoot, 6).count(2);
    let mut rng = Rng::stream(1, "finder-test");
    assert_eq!(loot::count(&CONTENT, &room, &quantity(100), &mut rng), 2);
}

/// Likelier rarities never change how many are found, from the same stream (an invariant of
/// each).
#[test]
fn likelier_rarities_never_change_how_many_are_found() {
    let spec = Spec::new(Origin::Floor, 6).count(3);
    for seed in 0..200 {
        let finds = |finder: &Finder| {
            let mut rng = Rng::stream(seed, "finder-test");
            loot::finds(
                CONTENT.view(""),
                &spec,
                finder,
                &mut BTreeSet::new(),
                &mut rng,
            )
            .len()
        };
        assert_eq!(finds(&Finder::NONE), finds(&quality(100)), "seed {seed}");
    }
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
fn the_wealth_talents_are_the_finders_coins_and_gems() {
    let talents = TalentMods {
        fortune: FortuneMods {
            loot_magic_percent: 50,
            coin_find_percent: 30,
            gem_find_percent: 150,
            ..FortuneMods::default()
        },
        ..TalentMods::default()
    };
    let expected = Finder {
        coins: 30,
        gems: 150,
        ..quality(0).with_rarity(50)
    };
    assert_eq!(Finder::of(&talents), expected);
}

/// Finders whose wealth fields are all that differ from `NONE`'s.
const WEALTHY: [Finder; 4] = [
    Finder {
        coins: 100,
        ..Finder::NONE
    },
    Finder {
        gems: 250,
        ..Finder::NONE
    },
    Finder {
        coins: -50,
        gems: -50,
        ..Finder::NONE
    },
    Finder {
        coins: 40,
        gems: 75,
        ..Finder::NONE
    },
];

/// The invariant's (a): no item step reads `coins` or `gems`, so a
/// finder's wealth fields change no item, nor any draw of the items.
#[test]
fn no_item_step_reads_coins_or_gems() {
    for grade in [super::LootGrade::Any, super::LootGrade::Magic] {
        let spec = Spec::new(Origin::Floor, 9).grade(grade).count(3);
        for seed in 0..300 {
            let fresh = Rng::stream(seed, "finder-test");
            let mut plain = fresh.clone();
            let taken = &mut BTreeSet::new();
            let none = loot::finds(CONTENT.view(""), &spec, &quantity(50), taken, &mut plain);
            for wealth in WEALTHY {
                let finder = Finder {
                    quantity: 50,
                    ..wealth
                };
                let mut rng = fresh.clone();
                let found = loot::finds(
                    CONTENT.view(""),
                    &spec,
                    &finder,
                    &mut BTreeSet::new(),
                    &mut rng,
                );
                assert_eq!(found, none, "{finder:?}, seed {seed}");
                assert_eq!(rng, plain, "from the same draws");
            }
        }
    }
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

/// Finders that differ from `NONE` in one kind's fields alone: the items', the coins', the
/// gems'; each of either sign.
fn of_kind(kind: usize) -> Vec<Finder> {
    match kind {
        0 => vec![quantity(100), quality(200), quantity(-50), quality(-50)],
        1 => vec![
            WEALTHY[0],
            Finder {
                coins: -50,
                ..Finder::NONE
            },
        ],
        _ => vec![
            WEALTHY[1],
            Finder {
                gems: -50,
                ..Finder::NONE
            },
        ],
    }
}

/// That over `roll`, a modifier of one kind leaves every other kind exactly as with none.
fn each_kind_alone(what: &str, roll: impl Fn(&Finder) -> Kinds) {
    let none = roll(&Finder::NONE);
    for kind in 0..3 {
        for finder in of_kind(kind) {
            let with = roll(&finder);
            for other in (0..3).filter(|&k| k != kind) {
                assert_eq!(
                    with[other], none[other],
                    "{what}: {finder:?} moved kind {other}"
                );
            }
        }
    }
}

/// The invariant across kinds, exact: every source draws one fork
/// of its stream and its items, its coins, and its gems each from a generator of their own, so
/// no modifier of one kind changes another kind at all, seed for seed. Over the chests of every
/// band.
#[test]
fn no_modifier_of_one_kind_changes_another_kind_in_a_chest() {
    for level in (1..=crate::content::MAX_ITEM_LEVEL).step_by(3) {
        for seed in 0..10 {
            each_kind_alone(&format!("chest {level}, seed {seed}"), |finder| {
                let mut rng = Rng::stream(seed, "finder-test");
                let taken = &mut BTreeSet::new();
                kinds(&crate::chest::roll_contents(
                    CONTENT.view(""),
                    &mut rng,
                    level,
                    finder,
                    taken,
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

/// What a chest of item level 9 rolled from seed `seed` holds, by kind, for `finder`.
fn chest(seed: u64, finder: &Finder) -> Kinds {
    let mut rng = Rng::stream(seed, "finder-test");
    let taken = &mut BTreeSet::new();
    kinds(&crate::chest::roll_contents(
        CONTENT.view(""),
        &mut rng,
        9,
        finder,
        taken,
    ))
}

/// A chest's whole count of kind `kind`.
fn total(kinds: &Kinds, kind: usize) -> u32 {
    kinds[kind].values().sum()
}

/// More of a kind's own field never lowers that kind: a chest's coins and its gems, seed for
/// seed (an invariant of each). How much more they bring on the whole is a balance probe
/// (`cargo xtask balance --only chest_purse`).
#[test]
fn a_wealth_field_never_lowers_its_own_kind() {
    for seed in 0..200 {
        let (plain, wealthy) = (chest(seed, &Finder::NONE), chest(seed, &WEALTHY[3]));
        assert!(total(&wealthy, 1) >= total(&plain, 1), "seed {seed}: coins");
        assert!(total(&wealthy, 2) >= total(&plain, 2), "seed {seed}: gems");
    }
}
impl Finder {
    fn with_rarity(self, rarity: i32) -> Self {
        Self { rarity, ..self }
    }
}
