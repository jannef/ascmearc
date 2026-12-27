//! When a run may end: not when no improvement can be shown, but when it is shown that there is
//! none worth having (an equivalence test). Its data are the scores of the crowd's middle on all
//! excerpts, taken every [`EVERY`] rounds.

use super::dsp::mean;

/// Rounds from one checkpoint to the next.
pub(super) const EVERY: usize = 10;
/// The least improvement worth another hundred rounds.
pub(super) const WORTH: f64 = 0.01;
/// A crowd wider than this along its middling axis (a share of the numbers' ranges) has not settled.
/// Not its longest: numbers the score does not hear drift for ever, and only make that one longer.
const SETTLED: f64 = 0.1;

/// Whether the crowd, so wide at each checkpoint, is narrow and no longer growing.
pub(super) fn settled(widths: &[f64]) -> bool {
    let back = |rounds: usize| widths.iter().rev().nth(rounds / EVERY);
    let (Some(now), Some(then)) = (back(0), back(100)) else {
        return false;
    };
    *now < SETTLED && *now < 1.5 * then
}

/// The least and the largest rate (per hundred rounds) at which the score may be falling: the two
/// ends of its 90 % interval, so each is passed by chance once in twenty. The line goes through the means of ten blocks, for
/// neighbouring checkpoints are alike. It looks at 300 rounds, or at the last half of a longer run.
pub(super) fn rate(course: &[f64]) -> Option<(f64, f64)> {
    const BLOCKS: usize = 10;
    let block = (course.len() / 2).max(300 / EVERY) / BLOCKS;
    let from = course.len().checked_sub(block * BLOCKS)?;
    let means: Vec<f64> = course[from..].chunks(block).map(mean).collect();
    let (middle, level) = (0.5 * (BLOCKS - 1) as f64, mean(&means));
    let at = |k: usize| (k as f64 - middle) * (block * EVERY) as f64 / 100.0;
    let wide: f64 = (0..BLOCKS).map(|k| at(k).powi(2)).sum();
    let rise = means
        .iter()
        .enumerate()
        .map(|(k, m)| at(k) * (m - level))
        .sum::<f64>()
        / wide;
    let off = |(k, m): (usize, &f64)| (m - level - rise * at(k)).powi(2);
    let rest: f64 = means.iter().enumerate().map(off).sum();
    // Student's t, one side, 95 %, 8 degrees of freedom.
    let doubt = 1.86 * (rest / (BLOCKS - 2) as f64 / wide).sqrt();
    Some((-rise - doubt, -rise + doubt))
}

/// Whether improvement is shown to have ended: at this checkpoint, and also at those 100 and 200
/// rounds ago, since a test asked again and again passes once by luck.
pub(super) fn ended(course: &[f64]) -> bool {
    [0, 10, 20].iter().all(|back| {
        let then = course.len().checked_sub(*back).map(|n| &course[..n]);
        then.and_then(rate).is_some_and(|(_, most)| most < WORTH)
    })
}

#[cfg(test)]
mod tests {
    use super::super::cma::unit;
    use super::*;
    use ascmearc_simulation::rng::Rng;

    /// The round at which each of 200 made-up runs ends, at most `most`: the score `falls` with the
    /// round, and wanders by 0.02, a checkpoint much like the one before.
    fn ends(falls: impl Fn(f64) -> f64, most: usize) -> Vec<Option<usize>> {
        let one = |seed: u64| {
            let mut rng = Rng::stream(seed, "stop");
            let (mut off, mut course) = (0.0, Vec::new());
            for k in 0..most / EVERY {
                let normal = (0..12).map(|_| unit(&mut rng)).sum::<f64>() - 6.0;
                off = 0.6 * off + 0.02 * 0.8 * normal;
                course.push(falls((k * EVERY) as f64) + off);
                if ended(&course) {
                    return Some(k * EVERY);
                }
            }
            None
        };
        (0..200).map(one).collect()
    }

    #[test]
    fn a_score_still_falling_slowly_does_not_end() {
        let early = ends(|round| 2.0 - 0.0003 * round, 3000);
        assert!(early.iter().flatten().count() <= 2, "{early:?}");
    }

    #[test]
    fn a_flat_one_ends_at_last() {
        let mut rounds: Vec<usize> = ends(|_| 1.5, 6000).into_iter().flatten().collect();
        rounds.sort_unstable();
        assert_eq!(rounds.len(), 200);
        println!(
            "flat: ends at {} (median), {} (last)",
            rounds[100], rounds[199]
        );
        assert!(rounds[100] <= 2500, "{}", rounds[100]);
    }

    #[test]
    fn a_growing_crowd_has_not_settled() {
        let grows = |by: f64| (0..30).map(|k| 0.02 * by.powi(k)).collect::<Vec<f64>>();
        assert!(settled(&grows(1.0)) && settled(&grows(0.9)));
        assert!(!settled(&grows(1.05)) && !settled(&[0.02; 5]) && !settled(&[0.2; 30]));
    }

    #[test]
    fn a_long_flat_before_a_fall_fools_it() {
        // No rule sees what is to come; this says how long a flat it sits out.
        for (flat, least, most) in [(300.0, 0, 10), (2500.0, 100, 200)] {
            let falls = |round: f64| 1.5 - 0.0005 * (round - flat).max(0.0);
            let fooled = ends(falls, flat as usize).iter().flatten().count();
            println!("flat for {flat} rounds: fooled {fooled} of 200");
            assert!((least..=most).contains(&fooled), "{flat}: {fooled}");
        }
    }
}
