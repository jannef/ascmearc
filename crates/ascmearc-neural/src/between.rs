//! From a performer's steps to a moment for each hundredth of a second: [`straight`] for one that sings, and
//! [`leaping`] for one that plays, whose pitch leaps from note to note.

use crate::performer::{Moment, STEP};
use alloc::vec::Vec;
use core::array::from_fn;

/// Semitones from the step before to the step after, one way, from which a pitch leaps: no player's vibrato
/// goes so far in 0.04 s.
const LEAP: f32 = 0.7;

/// Drawn straight between the steps' middles.
pub(crate) fn straight(steps: &[Moment]) -> Vec<Moment> {
    let one = |k: usize| {
        let at = (k as f32 - 0.5 * (STEP as f32 - 1.0)) / STEP as f32;
        let at = at.clamp(0.0, steps.len() as f32 - 1.0);
        let next = steps[(at as usize + 1).min(steps.len() - 1)];
        steps[at as usize].towards(&next, at - at as usize as f32)
    };
    (0..steps.len() * STEP).map(one).collect()
}

/// The same, but a leap takes no longer than it did where it was learnt. A step is the mean of its two
/// moments: one between two notes says by its pitch where in it the leap was.
pub(crate) fn leaping(steps: &[Moment]) -> Vec<Moment> {
    const { assert!(STEP == 2) };
    let mut all = straight(steps);
    let ways: Vec<f32> = steps.windows(2).map(|x| x[1].key - x[0].key).collect();
    // How far a step's two moments part from its mean, until one is its neighbour's: 0 where nothing leaps.
    let part = |k: usize| match k.checked_sub(1).and_then(|before| ways.get(before..=k)) {
        Some(&[a, b]) if a * b > 0.0 && (a + b).abs() >= LEAP => a.abs().min(b.abs()),
        _ => 0.0,
    };
    let parts: Vec<f32> = (0..steps.len()).map(part).collect();
    for k in (0..steps.len()).filter(|k| parts[*k] > 0.0) {
        // Two in a row share the way between them, so that the pitch never turns back.
        let share = |k: usize| (ways[k].abs() / (parts[k] + parts[k + 1])).min(1.0);
        let part = (parts[k] * share(k - 1).min(share(k))).copysign(ways[k]);
        let [first, last] = from_fn(|at| 2 * k + at);
        (all[first].key, all[last].key) = (steps[k].key - part, steps[k].key + part);
        if parts[k - 1] == 0.0 {
            all[first - 1].key = steps[k - 1].key;
        }
        if parts[k + 1] == 0.0 {
            all[last + 1].key = steps[k + 1].key;
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moments(keys: &[f32]) -> Vec<Moment> {
        let one = |&key: &f32| Moment {
            key,
            level: 10.0 * key,
            bright: -key,
        };
        keys.iter().map(one).collect()
    }

    #[test]
    fn between_the_steps_it_goes_straight() {
        // The steps' middles lie half a hundredth after every second hundredth.
        let sure = [1.0, 1.25, 1.75, 2.5, 3.5, 4.0];
        assert_eq!(straight(&moments(&[1.0, 2.0, 4.0])), moments(&sure));
    }

    /// The lessons' own numbers: a leap up and one down, two leaping steps in a row, a slide that is none, and
    /// a vibrato.
    #[test]
    fn a_leap_goes_back_to_where_it_was_in_its_step() {
        let steps = moments(&[
            60.0, 60.1, 60.0, 60.7, 63.0, 63.1, 63.0, 62.2, 58.0, 58.0, 59.5, 64.0, 70.0, 70.1,
            70.0, 69.8, 69.6, 69.4, 69.2, 69.0, 69.3, 69.0, 68.7, 69.0, 69.3, 69.0, 69.0,
        ]);
        let sure = [
            60.0, 60.025, 60.075, 60.075, 60.025, 60.0, 60.0, 61.4, 62.9, 63.1, 63.1, 63.1,
            63.0889, 62.9111, 62.9111, 61.4889, 58.0, 58.0, 58.0, 58.0, 58.375, 60.625, 60.625,
            67.375, 69.9, 70.1, 70.1, 70.075, 70.025, 69.95, 69.85, 69.75, 69.65, 69.55, 69.45,
            69.35, 69.25, 69.15, 69.05, 69.075, 69.225, 69.225, 69.075, 68.925, 68.775, 68.775,
            68.925, 69.075, 69.225, 69.225, 69.075, 69.0, 69.0, 69.0,
        ];
        let all = leaping(&steps);
        assert_eq!(all.len(), sure.len());
        for (k, (moment, sure)) in all.iter().zip(sure).enumerate() {
            assert!(
                (moment.key - sure).abs() < 1e-4,
                "{k}: {moment:?} for {sure}"
            );
        }
        // The rest of it goes straight.
        let loud = |all: &[Moment]| all.iter().map(|x| [x.level, x.bright]).collect::<Vec<_>>();
        assert_eq!(loud(&all), loud(&straight(&steps)));
    }
}
