//! The album's targets (docs/dev/music.md "The album"): what every built-in piece's rendering is
//! held to by `cargo xtask music --check`, so that the pieces sit together and none sinks under
//! the game. It costs one more K-weighting of a rendering the check has made for its hash.

use ascmearc_synth::loudness::{integrated, short_term};

/// The loudness (LUFS) of a piece, and of one a performer plays in the world, a small instrument;
/// and how far from it a piece may be (LU).
const LOUDNESS: f64 = -22.0;
const PERFORMED: f64 = -24.0;
const TOLERANCE: f64 = 1.5;
/// The most a piece's loudness ranges (LU).
const RANGE: f64 = 15.0;
/// A stretch is quiet when its short-term loudness is under this (LUFS); and the longest it stays
/// so (seconds), the rest at the loop's turn counted.
const FLOOR: f64 = -32.0;
const QUIET: f64 = 8.0;
/// The most a sample peaks at (dBFS).
const PEAK: f64 = -2.0;

/// What of the targets a piece's rendering, both ears of it, misses, each in words; and its
/// numbers, for the check to print.
pub(crate) fn hold(ears: [&[f32]; 2], rate: u32, performed: bool) -> (String, Vec<String>) {
    let target = if performed { PERFORMED } else { LOUDNESS };
    let loudness = integrated(&ears, rate).unwrap_or(f64::NEG_INFINITY);
    let through = short_term(&ears, rate);
    let range = range(&through);
    let (quiet, at) = quiet(&through);
    let top = (ears.iter().copied().flatten()).fold(0.0_f32, |m, x| m.max(x.abs()));
    let peak = 20.0 * f64::from(top).log10();
    let numbers = format!(
        "{loudness:.1} LUFS, range {range:.1} LU, quiet for {quiet:.1} s at most (to {at:.0} s), \
         peak {peak:.1} dBFS"
    );
    let misses = [
        (
            (loudness - target).abs() > TOLERANCE,
            format!("its loudness is {loudness:.1} LUFS, not {target} ± {TOLERANCE}"),
        ),
        (
            range > RANGE,
            format!("its range is {range:.1} LU, over {RANGE}"),
        ),
        (
            quiet > QUIET,
            format!("it is under {FLOOR} LUFS for {quiet:.1} s, to {at:.0} s: over {QUIET} s"),
        ),
        (
            peak > PEAK,
            format!("it peaks at {peak:.1} dBFS, over {PEAK}"),
        ),
    ];
    let misses = misses.into_iter().filter(|m| m.0).map(|m| m.1).collect();
    (numbers, misses)
}

/// The loudness range (EBU Tech 3342): from the 10th to the 95th percentile of the short-term
/// loudness over -70 LUFS and over 20 LU under the mean of what that leaves.
fn range(through: &[f64]) -> f64 {
    let mut heard: Vec<f64> = through.iter().copied().filter(|&l| l >= -70.0).collect();
    let power: f64 = heard.iter().map(|l| 10_f64.powf(l / 10.0)).sum();
    let gate = 10.0 * (power / heard.len().max(1) as f64).log10() - 20.0;
    heard.retain(|&l| l >= gate);
    heard.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let index = (heard.len().saturating_sub(1)) as f64 * share;
        heard.get(index.round() as usize).copied().unwrap_or(0.0)
    };
    at(0.95) - at(0.10)
}

/// The longest stretch under [`FLOOR`], in seconds, and the second it ends at.
fn quiet(through: &[f64]) -> (f64, f64) {
    let (mut longest, mut end, mut run) = (0_u32, 0, 0);
    for (i, &loudness) in through.iter().enumerate() {
        run = if loudness < FLOOR { run + 1 } else { 0 };
        if run > longest {
            (longest, end) = (run, i);
        }
    }
    // The windows are 3 s long and 0.1 s apart.
    (f64::from(longest) / 10.0, end as f64 / 10.0 + 3.0)
}

#[cfg(test)]
mod tests {
    use super::hold;

    /// Stretches of a 1 kHz tone in both ears, each `(seconds, dBFS)`.
    fn tone(parts: &[(u32, f64)]) -> Vec<f32> {
        let mut out = Vec::new();
        for &(seconds, level) in parts {
            let top = 10_f64.powf(level / 20.0);
            for _ in 0..seconds * 48_000 {
                let turn = out.len() as f64 / 48.0;
                out.push((top * (std::f64::consts::TAU * turn).sin()) as f32);
            }
        }
        out
    }

    #[test]
    fn a_piece_off_the_albums_targets_is_named_with_each_it_misses() {
        let misses = |parts: &[(u32, f64)], performed| {
            let ear = tone(parts);
            hold([&ear, &ear], 48_000, performed).1
        };
        // A 1 kHz tone in both ears reads its level in LUFS.
        assert_eq!(misses(&[(60, -22.0)], false), Vec::<String>::new());
        assert_eq!(misses(&[(60, -24.0)], true), Vec::<String>::new());
        let cases = [
            (vec![(60, -24.0)], "its loudness is -24.0"),
            // EBU Tech 3342's first signals, moved to the album's loudness.
            (vec![(40, -21.0), (40, -37.0)], "its range is 16.0"),
            (
                vec![(60, -22.0), (12, -40.0), (60, -22.0)],
                "it is under -32",
            ),
        ];
        for (parts, says) in cases {
            let found = misses(&parts, false);
            assert!(found.iter().any(|m| m.starts_with(says)), "{found:?}");
        }
        assert!(misses(&[(60, -1.0)], false)[1].starts_with("it peaks at -1.0"));
    }
}
