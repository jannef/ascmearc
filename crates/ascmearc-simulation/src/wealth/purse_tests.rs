//! The purse roll: its draws, each kind on its own generator of the find's fork, the chances
//! that draw nothing, a kind asked alone, what each die gives, and the finder's fields each
//! changing only its own kind, exactly.

use super::{Coins, Gems, Kind, Purse, PurseSpec, Source, currency, purse, purse_placed};
use crate::dice::Dice;
use crate::magic::finder::Finder;
use crate::object::Stack;
use crate::rng::{Fork, Rng};
use crate::test_support::CONTENT;

const NONE: Finder = Finder::NONE;

fn dice(text: &str) -> Dice {
    text.parse().expect(text)
}

fn spec(purse: Purse) -> PurseSpec {
    PurseSpec {
        source: Source::Chest,
        level: 5,
        purse,
        only: None,
    }
}

fn coins(chance: u8, text: &str) -> Coins {
    Coins {
        chance,
        heaps: Dice::fixed(1),
        dice: dice(text),
        each: 1,
    }
}

/// The find's fork of seed `seed`.
fn fork(seed: u64) -> Fork {
    Rng::stream(seed, "purse").fork()
}

/// The next draw of `rng`: whether two generators stand at the same place.
fn next(mut rng: Rng) -> u32 {
    rng.next_u32()
}

/// Each kind's chance draws on its own generator: none when certain or never, one between.
/// Where each generator stands is seen by the place drawn for the kind's first stack.
#[test]
fn a_certain_or_impossible_chance_draws_nothing() {
    for (chance, draws) in [(100, false), (50, true)] {
        let both = Purse {
            coins: Some(coins(chance, "1")),
            gems: Some(Gems {
                chance,
                dice: Dice::fixed(1),
            }),
        };
        for seed in 0..40 {
            let f = fork(seed);
            let mut at = Vec::new();
            purse_placed(&CONTENT, &spec(both), &NONE, f, |rng| {
                at.push(next(rng.clone()));
                Some(())
            });
            // Each kind came (or not) by its own draw; where it came, its generator stood past
            // that draw alone.
            let mut expect = Vec::new();
            for mut rng in [f.coins(), f.gems()] {
                if draws && !rng.chance(50) {
                    continue;
                }
                expect.push(next(rng));
            }
            assert_eq!(at, expect, "chance {chance}, seed {seed}");
        }
    }
    // Never draws nothing and gives nothing.
    let never = Purse {
        coins: Some(coins(0, "5")),
        gems: Some(Gems {
            chance: 0,
            dice: Dice::fixed(1),
        }),
    };
    assert!(purse(&CONTENT, &spec(never), &NONE, fork(7)).is_empty());
}

#[test]
fn coins_come_before_gems_a_stack_a_heap_and_one_a_gem() {
    let gems = CONTENT.gems().object;
    let coin = currency(&CONTENT);
    let both = Purse {
        coins: Some(Coins {
            heaps: dice("3"),
            ..coins(100, "2d6")
        }),
        gems: Some(Gems {
            chance: 100,
            dice: dice("2"),
        }),
    };
    let held = purse(&CONTENT, &spec(both), &NONE, fork(3));
    let objects: Vec<_> = held.iter().map(|s| s.object).collect();
    assert_eq!(objects, [coin, coin, coin, gems, gems]);
    assert!(held[..3].iter().all(|s| (2..=12).contains(&s.count)));
    assert!(held[3..].iter().all(|s| s.count == 1));
}

#[test]
fn a_kind_asked_alone_comes_certainly_and_the_other_never() {
    let rare = Purse {
        coins: Some(coins(1, "5")),
        gems: Some(Gems {
            chance: 1,
            dice: Dice::fixed(1),
        }),
    };
    let gem = CONTENT.gems().object;
    for seed in 0..20 {
        let only = |kind| spec(rare).only(kind);
        let coins = purse(&CONTENT, &only(Kind::Coins), &NONE, fork(seed));
        assert_eq!(coins.len(), 1);
        assert_eq!(coins[0].count, 5);
        let gems = purse(&CONTENT, &only(Kind::Gems), &NONE, fork(seed));
        assert_eq!(gems.iter().map(|s| s.object).collect::<Vec<_>>(), [gem]);
    }
}

/// A purse is its data as the dice fall, each kind on its own generator: per heap its place, then
/// its dice × `each`; the gems' chance, how many, and per gem its place, then the gem.
#[test]
fn a_purse_is_its_heaps_and_gems_as_the_dice_fall() {
    let given = Purse {
        coins: Some(Coins {
            heaps: dice("1d3"),
            each: 5,
            ..coins(100, "2d6")
        }),
        gems: Some(Gems {
            chance: 50,
            dice: dice("1d2"),
        }),
    };
    let s = PurseSpec::of(&CONTENT, Source::Chest, 5, Some(&given));
    assert_eq!(s.purse, given, "the band's own");
    let falls =
        |mut rng: Rng, draws: &[(u32, u32)]| draws.iter().all(|&(n, at)| rng.below(n) == at);
    let heaps = [(3, 1), (4, 2), (6, 0), (6, 5), (4, 0), (6, 5), (6, 5)];
    let coins = (0..1_000_000)
        .map(fork)
        .find(|f| falls(f.coins(), &heaps))
        .expect("a seed");
    let free = [10, 11, 12, 13];
    let placed = |f| purse_placed(&CONTENT, &s, &NONE, f, |r| r.pick(&free).copied());
    let coin = |count| Stack::new(currency(&CONTENT), count);
    let mut found = placed(coins);
    found.retain(|(_, s)| s.object == currency(&CONTENT));
    assert_eq!(found, [(12, coin(35)), (10, coin(60))]);
    for (chance, count) in [(49, 2), (50, 0)] {
        let gems = (0..1_000_000)
            .map(fork)
            .find(|f| falls(f.gems(), &[(100, chance), (2, 1)]));
        let gems = gems.expect("a seed");
        let mut by_hand = gems.gems();
        by_hand.below(100);
        by_hand.below(2);
        let mut found = placed(gems);
        found.retain(|(_, s)| s.object == CONTENT.gems().object);
        assert_eq!(found.len(), count, "a draw of {chance} under 50 %");
        for (at, gem) in found {
            assert_eq!(Some(&at), by_hand.pick(&free));
            assert_eq!(Some(gem), crate::gem::loose(&CONTENT, &mut by_hand, 5));
        }
    }
}

#[test]
fn the_one_rule_raises_the_chance_first_and_past_certain_the_amount() {
    let scaled = |chance, percent| {
        let s = super::scale(chance, percent);
        (s.chance, s.amount)
    };
    assert_eq!(scaled(5, 0), (5, 100));
    assert_eq!(scaled(5, 100), (10, 100), "a sprinkle comes twice as often");
    assert_eq!(
        scaled(100, 100),
        (100, 200),
        "a certain kind is twice as much"
    );
    assert_eq!(scaled(80, 50), (100, 120));
    assert_eq!(
        scaled(100, -50),
        (50, 100),
        "a negative percent lowers the chance only"
    );
    assert_eq!(scaled(40, -150), (0, 100));
    assert_eq!(scaled(0, 500), (0, 100), "never stays never");
    let s = super::scale(100, 50);
    assert_eq!((s.nearest(5), s.nearest(3), s.hundredths(3)), (8, 5, 450));
}

/// Purses of every shape of chance: never, a sprinkle, even, likely, certain; several heaps.
fn shapes() -> Vec<Purse> {
    let mut out = Vec::new();
    for (c, g) in [(0, 5), (5, 0), (50, 30), (80, 100), (100, 100), (100, 25)] {
        out.push(Purse {
            coins: Some(Coins {
                heaps: dice("1d3"),
                each: 2,
                ..coins(c, "2d6")
            }),
            gems: Some(Gems {
                chance: g,
                dice: dice("1d3-1"),
            }),
        });
    }
    out
}

fn with(coins: i32, gems: i32) -> Finder {
    Finder {
        coins,
        gems,
        ..NONE
    }
}

/// The purse's half of the invariant, exact for the same fork: the item fields change nothing;
/// `gems`, of any sign, changes no coin, and `coins`, of any sign, no gem (each kind draws on
/// its own generator); more of a kind's own field never gives fewer of it, heap for heap and
/// gem for gem.
#[test]
fn a_finder_field_changes_only_its_own_kind() {
    let gem = CONTENT.gems().object;
    let roll = |p: Purse, finder: Finder, seed| -> (Vec<Stack>, Vec<Stack>) {
        (purse(&CONTENT, &spec(p), &finder, fork(seed)).into_iter()).partition(|s| s.object != gem)
    };
    let items = Finder {
        quantity: 200,
        rarity: 100,
        unique: 50,
        ..NONE
    };
    // How often a raised chance brought coins or gems where none came: the case is in here.
    let mut raised = [0, 0];
    for p in shapes() {
        for seed in 0..20 {
            let (coins, gems) = roll(p, NONE, seed);
            assert_eq!(roll(p, items, seed), (coins.clone(), gems.clone()));
            for g in [-100, -50, 50, 100, 250] {
                assert_eq!(
                    roll(p, with(0, g), seed).0,
                    coins,
                    "gems {g}: the same coins"
                );
            }
            for c in [-100, -50, 0, 30, 100, 250] {
                let (more, same) = roll(p, with(c, 0), seed);
                assert_eq!(same, gems, "coins {c}: the same gems");
                if c < 0 {
                    continue;
                }
                // As many heaps or more (a chance raised), each never fewer coins.
                assert!(more.len() >= coins.len(), "{p:?} seed {seed}");
                raised[0] += u32::from(more.len() > coins.len() && coins.is_empty());
                for (m, n) in more.iter().zip(&coins) {
                    assert!(m.count >= n.count, "coins {c}: {m:?} after {n:?}");
                }
            }
            for g in [30, 100, 250] {
                let more = roll(p, with(0, g), seed).1;
                raised[1] += u32::from(more.len() > gems.len() && gems.is_empty());
                assert_eq!(
                    more[..gems.len()],
                    gems[..],
                    "gems {g}: the same gems first"
                );
            }
        }
    }
    assert!(!raised.contains(&0), "{raised:?}");
}

/// A row whose `finder` is false (the quarrel's: a quest's pay) rolls as with none.
#[test]
fn a_row_without_the_finder_ignores_it() {
    let quarrel = PurseSpec {
        source: Source::Quarrel,
        ..spec(shapes()[3])
    };
    for seed in 0..50 {
        assert_eq!(
            purse(&CONTENT, &quarrel, &with(300, 300), fork(seed)),
            purse(&CONTENT, &quarrel, &NONE, fork(seed)),
        );
    }
}
