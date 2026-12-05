//! Checks: a stat put to the test, rolled like an attack.
//!
//! A check succeeds when 2d12 (its natural roll, the same dice as an attack's: [`combat::
//! roll_natural`]) plus the modifier of the stat it tests reaches its **difficulty**: its
//! [`margin`], the natural roll plus the modifier less the difficulty, is 0 or more ([`makes`]).
//! Unlike an attack ([`combat::hits`]: a natural 2 misses, a natural 22 or better hits), a check
//! has no sure ends: a difficulty out of the modifier's reach is never made, and one within it
//! always is (the owner, #2578). Where a craft has a worst failure (a gem shattered, an item
//! warped), it comes of failing by enough ([`fumbled`], by a margin each craft keeps in data),
//! never of the natural roll alone. Diseases are resisted and fought off with
//! checks, mostly of Toughness, a few of Willpower; disarming a trap is a
//! Dexterity check whose failure counts by how much it fell short ([`roll`]). Rolls come from the
//! gameplay random stream, so they replay exactly; the player never sees a difficulty, a
//! modifier, or a roll: they see what comes of it.
//!
//! A **contest** puts one side's check against the other's: the other side's natural roll plus
//! its modifier is the difficulty (stealing: the thief's Dexterity against
//! the victim's Willpower). A tie goes to the side making the check.

use crate::combat;
use crate::rng::Rng;

/// By how much a check of natural roll `natural` with `modifier` beats `difficulty`: the natural
/// roll plus the modifier less the difficulty, 0 or more when it is made, and the margin a craft
/// grades by. The one reading of a check's dice: every check, contest, and craft reads it.
pub const fn margin(natural: i32, modifier: i32, difficulty: i32) -> i32 {
    natural.saturating_add(modifier).saturating_sub(difficulty)
}

/// Whether a check's natural roll makes it: the natural roll plus the modifier reaches the
/// difficulty ([`margin`] 0 or more), whatever the natural roll.
pub const fn makes(natural: i32, modifier: i32, difficulty: i32) -> bool {
    margin(natural, modifier, difficulty) >= 0
}

/// The band a check that came to `margin` ([`margin`]) falls in: how many of `floors` it
/// reaches, `floors` being rising margins, each the least of the band above it (0 the lowest
/// band). The one reading of a check's outcome: a craft's grades (`[0, fine, marvellous,
/// masterwork]`), a counted recipe's batch (`[-one_within, -half_within, 0]`), and every craft
/// with a worst failure ([`worst`]) name their bands by it, each with its floors from data.
pub fn band(margin: i32, floors: &[i32]) -> usize {
    floors.iter().take_while(|&&floor| margin >= floor).count()
}

/// The floors ([`band`]) of a craft with a worst failure (a gem shattered, an item warped, a rig
/// sprung on its rigger): band 0 failed by `by` or more, band 1 failed by less, band 2 made.
/// `by` comes from the craft's data, at least 1 (a made check never fumbles).
pub const fn worst(by: i32) -> [i32; 2] {
    let by = if by < 1 { 1 } else { by };
    [1 - by, 0]
}

/// How many steps of `every` a check that came to `margin` is past its difficulty: none when
/// it failed, then one more every `every` (a gem's cut, a miner's lumps; `every` from data, at
/// least 1).
pub fn steps(margin: i32, every: i32) -> i32 {
    margin.max(0) / every.max(1)
}

/// Whether a check that came to `margin` ([`margin`]) failed by `by` or more: a craft's worst
/// failure, the lowest of [`worst`]'s bands.
pub fn fumbled(margin: i32, by: i32) -> bool {
    band(margin, &worst(by)) == 0
}

/// Rolls a check with `modifier` against `difficulty`: two draws from `rng` (the natural roll).
pub fn check(rng: &mut Rng, modifier: i32, difficulty: i32) -> bool {
    makes(combat::roll_natural(rng), modifier, difficulty)
}

/// How a check came out, for a rule that cares how badly it failed (disarming a trap: a failure
/// by enough sets it off).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    Made,
    /// It failed, short of the difficulty by this much: the difficulty less the natural roll and
    /// the modifier, at least 1.
    Failed {
        by: i32,
    },
}

/// Rolls a check with `modifier` against `difficulty` and says by how much it failed: two draws
/// from `rng`, as [`check`].
pub fn roll(rng: &mut Rng, modifier: i32, difficulty: i32) -> Checked {
    match margin(combat::roll_natural(rng), modifier, difficulty) {
        m if m >= 0 => Checked::Made,
        m => Checked::Failed { by: -m },
    }
}

/// How many of the 144 natural rolls fail a check with `modifier` against `difficulty` by `by`
/// or more ([`roll`]).
pub fn ways_short_by(modifier: i32, difficulty: i32, by: i32) -> u32 {
    (combat::FUMBLE..=combat::HIGHEST)
        .filter(|&n| !makes(n, modifier, difficulty))
        .filter(|&n| -margin(n, modifier, difficulty) >= by)
        .map(combat::ways)
        .sum()
}

/// How many of the 144 natural rolls make a check with `modifier` against `difficulty`.
pub fn ways(modifier: i32, difficulty: i32) -> u32 {
    (combat::FUMBLE..=combat::HIGHEST)
        .filter(|&n| makes(n, modifier, difficulty))
        .map(combat::ways)
        .sum()
}

/// Rolls a contest: a check with `modifier` against the other side's check with `against`,
/// whose total (its natural roll plus `against`) is the difficulty. Four draws from `rng`: the
/// other side's natural roll, then the check's. A tie goes to the check; neither side's natural
/// 2 or 24 decides it alone.
pub fn contest(rng: &mut Rng, modifier: i32, against: i32) -> bool {
    let difficulty = combat::roll_natural(rng) + against;
    check(rng, modifier, difficulty)
}

/// How many of the 144 × 144 ways both sides' dice can fall win a contest with `modifier`
/// against `against` (out of [`CONTEST_WAYS`]).
pub fn contest_ways(modifier: i32, against: i32) -> u32 {
    (combat::FUMBLE..=combat::HIGHEST)
        .map(|natural| combat::ways(natural) * ways(modifier, natural + against))
        .sum()
}

/// Every way both sides' dice can fall in a contest: 144 × 144.
pub const CONTEST_WAYS: u32 = 144 * 144;

#[cfg(test)]
mod tests {
    use super::*;

    /// 2d12 + 0 against 13: 78 of 144; every point of modifier is a point of difficulty.
    #[test]
    fn a_checks_ways_are_the_attack_rolls() {
        assert_eq!(ways(0, 13), 78);
        assert_eq!(ways(2, 15), 78);
    }

    /// No sure ends (#2578): a difficulty out of reach is never made, not even on a natural 24,
    /// and one within reach always is, even on a natural 2.
    #[test]
    fn a_check_has_no_sure_ends() {
        assert_eq!(ways(-50, 40), 0);
        assert_eq!(ways(0, 25), 0);
        assert_eq!(ways(50, 1), 144);
        assert_eq!(ways(0, 2), 144);
        assert!(makes(combat::FUMBLE, 11, 13));
        assert!(!makes(combat::HIGHEST, -2, 23));
    }

    /// The margin is the roll and the modifier less the difficulty, the one reading of both.
    #[test]
    fn the_margin_is_the_roll_and_the_modifier_less_the_difficulty() {
        assert_eq!(margin(10, 3, 15), -2);
        assert_eq!(margin(combat::HIGHEST, 0, 20), 4);
        assert_eq!(margin(i32::MAX, 1, 0), i32::MAX);
    }

    /// A fumble is failing by enough, never a success taken away.
    #[test]
    fn a_fumble_is_failing_by_enough() {
        assert!(fumbled(-10, 10));
        assert!(fumbled(-11, 10));
        assert!(!fumbled(-9, 10));
        assert!(!fumbled(0, 0));
        assert!(fumbled(-1, 0));
    }

    /// A band is how many floors the margin reaches; a craft's worst failure is failed by `by`
    /// or more, then by less, then made.
    #[test]
    fn a_band_is_how_many_floors_the_margin_reaches() {
        assert_eq!([-1, 0, 11, 40].map(|m| band(m, &[0, 6, 12])), [0, 1, 2, 3]);
        assert_eq!(band(5, &[]), 0);
        assert_eq!(
            [-11, -10, -9, -1, 0].map(|m| band(m, &worst(10))),
            [0, 0, 1, 1, 2]
        );
    }

    /// Steps past the difficulty: none for a failure, one every `every`.
    #[test]
    fn steps_are_counted_past_the_difficulty() {
        assert_eq!([-3, 0, 4, 5, 14].map(|m| steps(m, 5)), [0, 0, 0, 1, 2]);
    }

    /// One check is two draws, the same as an attack roll, made on the natural roll the ways
    /// count: so it is made as often as its ways say.
    #[test]
    fn a_check_is_an_attack_rolls_two_draws() {
        for seed in 0..50 {
            let mut a = Rng::stream(seed, "check-test");
            let mut b = a.clone();
            let natural = combat::roll_natural(&mut b);
            assert_eq!(check(&mut a, 1, 15), makes(natural, 1, 15), "seed {seed}");
            assert_eq!(a, b);
        }
    }

    /// Even sides: a little better than half, ties going to the check.
    #[test]
    fn an_even_contest_is_a_little_better_than_half() {
        let even = contest_ways(0, 0);
        assert!(
            even > CONTEST_WAYS / 2 && even < CONTEST_WAYS * 55 / 100,
            "{even}"
        );
    }

    /// A modifier is worth as much on either side, and better odds never fall.
    #[test]
    fn a_modifier_is_worth_as_much_on_either_side_of_a_contest() {
        assert_eq!(contest_ways(3, 1), contest_ways(2, 0));
        assert!((-10..10).all(|m| contest_ways(m, 0) <= contest_ways(m + 1, 0)));
    }

    /// No sure ends: a lopsided contest is never won, or always (#2578); out of reach by one,
    /// only both ends together win it (a natural 24 against a 2).
    #[test]
    fn a_contest_has_no_sure_ends() {
        assert_eq!(contest_ways(-50, 50), 0);
        assert_eq!(contest_ways(50, -50), CONTEST_WAYS);
        assert_eq!(contest_ways(0, 22), 1);
    }

    /// Four draws: the other side's natural roll, then the check's against it: so it is won as
    /// often as its ways say.
    #[test]
    fn a_contest_is_a_check_against_the_other_sides_roll() {
        for seed in 0..50 {
            let mut a = Rng::stream(seed, "check-test");
            let mut b = a.clone();
            let theirs = combat::roll_natural(&mut b);
            let mine = combat::roll_natural(&mut b);
            assert_eq!(
                contest(&mut a, 1, 2),
                makes(mine, 1, theirs + 2),
                "seed {seed}"
            );
            assert_eq!(a, b);
        }
    }

    #[test]
    fn a_roll_says_how_far_short_it_fell() {
        // The same two draws as a check, and the same result.
        for seed in 0..200 {
            let mut a = Rng::stream(seed, "check-test");
            let mut b = a.clone();
            let natural = combat::roll_natural(&mut b.clone());
            let made = check(&mut b, 2, 15);
            let checked = roll(&mut a, 2, 15);
            assert_eq!(a, b);
            assert_eq!(checked == Checked::Made, made);
            if let Checked::Failed { by } = checked {
                assert_eq!(by, 15 - natural - 2, "natural {natural}");
                assert!(by >= 1);
            }
        }
        // A modifier that reaches the difficulty alone fails nothing, a natural 2 included.
        assert_eq!(ways_short_by(20, 15, 0), 0);
        assert_eq!(ways_short_by(-20, 15, 11), 144);
        // 2d12 + 0 against 14: short by 5 or more is a natural roll of 9 or less (36 of 144),
        // and every failure is short by at least 1.
        assert_eq!(ways_short_by(0, 14, 5), 36);
        assert_eq!(ways_short_by(0, 14, 1), 144 - ways(0, 14));
        // Made and failed together are every roll.
        assert_eq!(ways(3, 17) + ways_short_by(3, 17, 0), 144);
    }
}
