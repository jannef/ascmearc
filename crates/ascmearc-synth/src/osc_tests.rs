//! The pitched waves against their definitions: aliasing against a naive reference, levels,
//! means, where they start, and the fade near half the rate (docs/design/audio.md §8.2).

use crate::noise::TURN;
use crate::osc;
use crate::test_support::{decibels, power_at};

pub(crate) const RATE: f64 = 44100.0;

/// One second of `wave` at `freq`, stepped as the voice steps it: a 32-bit phase.
fn second(freq: f64, wave: impl Fn(f64, f64) -> f64) -> Vec<f64> {
    let step = freq / RATE;
    let advance = (step * TURN) as u32;
    let mut phase = 0_u32;
    (0..RATE as usize)
        .map(|_| {
            let value = wave(f64::from(phase) / TURN, step);
            phase = phase.wrapping_add(advance);
            value
        })
        .collect()
}

fn naive_saw(phase: f64, _step: f64) -> f64 {
    let phase = (phase + 0.5) % 1.0;
    1.224_744_871_391_589 * (2.0 * phase - 1.0)
}

fn naive_square(phase: f64, _step: f64) -> f64 {
    core::f64::consts::FRAC_1_SQRT_2 * if phase < 0.5 { 1.0 } else { -1.0 }
}

fn naive_triangle(phase: f64, _step: f64) -> f64 {
    let value = if phase < 0.25 {
        4.0 * phase
    } else if phase < 0.75 {
        2.0 - 4.0 * phase
    } else {
        4.0 * phase - 4.0
    };
    1.224_744_871_391_589 * value
}

/// Where the harmonics above half the rate fold back to: the frequencies below it that are no
/// harmonic of `freq`, each of which a band-limited wave leaves empty.
fn alias_frequencies(freq: f64) -> Vec<f64> {
    let first_above = (RATE / 2.0 / freq) as u32 + 1;
    let mut aliases = Vec::new();
    for harmonic in first_above..first_above + 60 {
        let folded = (f64::from(harmonic) * freq).rem_euclid(RATE);
        let folded = folded.min(RATE - folded);
        let nearest = (folded / freq).round() * freq;
        let known = aliases
            .iter()
            .any(|&alias: &f64| (alias - folded).abs() < 1.0);
        if folded > 20.0 && (folded - nearest).abs() > 20.0 && !known {
            aliases.push(folded);
        }
    }
    aliases
}

/// The alias power in dB against the fundamental's: (all of it together, the worst single
/// one below 10 kHz, where the ear has nothing to hide it behind).
pub(crate) fn aliasing(samples: &[f64], freq: f64) -> (f64, f64) {
    let fundamental = power_at(samples, RATE, freq);
    let (mut total, mut worst) = (0.0, 0.0_f64);
    for alias in alias_frequencies(freq) {
        let power = power_at(samples, RATE, alias);
        total += power;
        if alias < 10000.0 {
            worst = worst.max(power);
        }
    }
    (decibels(total / fundamental), decibels(worst / fundamental))
}

/// The measure sees aliasing where there is some (the naive wave's is above `audible` dB
/// against its fundamental), and the band-limited wave has far less of it: at least `better`
/// dB less in all, and no alias below 10 kHz above `ceiling` dB.
fn assert_band_limited(
    name: &str,
    freq: f64,
    naive: impl Fn(f64, f64) -> f64,
    wave: impl Fn(f64, f64) -> f64,
    (audible, better, ceiling): (f64, f64, f64),
) {
    let (naive_total, naive_worst) = aliasing(&second(freq, naive), freq);
    let (total, worst) = aliasing(&second(freq, wave), freq);
    assert!(
        naive_total > audible,
        "{name} {freq}: the naive wave aliases ({naive_total:.1} dB)"
    );
    assert!(
        total < naive_total - better,
        "{name} {freq}: aliases {total:.1} dB, the naive wave's {naive_total:.1} dB"
    );
    assert!(
        worst < ceiling && worst < naive_worst - better,
        "{name} {freq}: worst alias {worst:.1} dB, the naive wave's {naive_worst:.1} dB"
    );
}

#[test]
fn a_saw_and_a_square_alias_far_less_than_the_naive_waves() {
    let square = |phase, step| osc::pulse(phase, step, 0.5);
    // Measured: the saw's aliases together are 9 dB under its fundamental naive and 26 dB
    // under band-limited at 3.1 kHz (6 and 25 at 7 kHz); the square's 13 and 32 (9 and 37).
    assert_band_limited("saw", 3100.0, naive_saw, osc::saw, (-15.0, 15.0, -48.0));
    assert_band_limited("saw", 7000.0, naive_saw, osc::saw, (-15.0, 15.0, -35.0));
    assert_band_limited("square", 3100.0, naive_square, square, (-15.0, 15.0, -50.0));
    assert_band_limited("square", 7000.0, naive_square, square, (-15.0, 15.0, -35.0));
}

#[test]
fn a_triangle_aliases_less_than_the_naive_one() {
    // A triangle's harmonics fall twice as fast as a saw's, so even the naive one aliases
    // little: 35 dB under its fundamental at 3.1 kHz, and 51 dB under band-limited.
    assert_band_limited(
        "triangle",
        3100.0,
        naive_triangle,
        osc::triangle,
        (-40.0, 12.0, -75.0),
    );
    assert_band_limited(
        "triangle",
        7000.0,
        naive_triangle,
        osc::triangle,
        (-40.0, 20.0, -48.0),
    );
}

fn rms(samples: &[f64]) -> f64 {
    (samples.iter().map(|sample| sample * sample).sum::<f64>() / samples.len() as f64).sqrt()
}

fn mean(samples: &[f64]) -> f64 {
    samples.iter().sum::<f64>() / samples.len() as f64
}

#[test]
fn every_pitched_wave_has_a_sines_rms() {
    let sine = core::f64::consts::FRAC_1_SQRT_2;
    for freq in [55.0, 440.0, 3100.0] {
        let waves: [(&str, Vec<f64>); 4] = [
            ("sine", second(freq, |phase, _| osc::sine(phase))),
            ("triangle", second(freq, osc::triangle)),
            ("saw", second(freq, osc::saw)),
            (
                "square",
                second(freq, |phase, step| osc::pulse(phase, step, 0.5)),
            ),
        ];
        for (name, samples) in waves {
            let rms = rms(&samples);
            // The band limit takes the harmonics above half the rate, and their power with
            // them: a little, and more the higher the pitch (a saw at 3.1 kHz has seven
            // harmonics left on this device, and nine tenths of its RMS).
            let slack = if freq > 1000.0 { 0.11 } else { 0.02 };
            assert!(
                (rms / sine - 1.0).abs() < slack,
                "{name} at {freq}: rms {rms}"
            );
            assert!(
                mean(&samples).abs() < 1e-3,
                "{name} at {freq}: mean {}",
                mean(&samples)
            );
        }
    }
}

#[test]
fn a_pulse_keeps_its_height_and_loses_its_mean() {
    for duty in [0.05, 0.12, 0.25, 0.5, 0.8, 0.95] {
        let samples = second(220.0, |phase, step| osc::pulse(phase, step, duty));
        // Height 1/√2 either side of its mean: the RMS is 2 A √(d (1 − d)).
        let expected = 2.0 * core::f64::consts::FRAC_1_SQRT_2 * (duty * (1.0 - duty)).sqrt();
        // Less what the band limit takes, most from the thinnest.
        assert!(
            (rms(&samples) / expected - 1.0).abs() < 0.04,
            "duty {duty}: {}",
            rms(&samples)
        );
        assert!(
            mean(&samples).abs() < 1e-3,
            "duty {duty}: mean {}",
            mean(&samples)
        );
    }
}

#[test]
fn the_waves_start_at_zero_but_the_pulse() {
    let step = 440.0 / RATE;
    assert_eq!(osc::sine(0.0), 0.0);
    assert_eq!(osc::triangle(0.0, step), 0.0);
    assert_eq!(osc::saw(0.0, step), 0.0);
    // And rise.
    assert!(osc::sine(step) > 0.0 && osc::triangle(step, step) > 0.0 && osc::saw(step, step) > 0.0);
}

#[test]
fn the_corrections_touch_only_the_samples_beside_a_step() {
    let step = 0.01;
    for phase in [0.02, 0.1, 0.3, 0.6, 0.97] {
        assert_eq!(
            osc::saw(phase, step),
            naive_saw(phase, step),
            "saw at {phase}"
        );
    }
    for phase in [0.02, 0.2, 0.45, 0.52, 0.9, 0.98] {
        let square = osc::pulse(phase, step, 0.5);
        assert_eq!(square, naive_square(phase, step), "square at {phase}");
    }
    for phase in [0.0, 0.1, 0.4, 0.6, 0.9] {
        assert_eq!(
            osc::triangle(phase, step),
            naive_triangle(phase, step),
            "triangle at {phase}"
        );
    }
}

#[test]
fn a_wave_fades_out_as_its_pitch_nears_half_the_rate() {
    assert_eq!(osc::fade(16000.0 / 44100.0), 1.0);
    assert_eq!(osc::fade(0.40), 1.0);
    assert!((osc::fade(0.425) - 0.5).abs() < 1e-12);
    assert_eq!(osc::fade(0.45), 0.0);
    assert_eq!(osc::fade(2.0), 0.0);
}

#[test]
fn the_sine_is_libms_within_a_quarter_wave_tables_error() {
    // Linear interpolation between points `h` apart is out by at most `h² / 8` times the
    // curve's largest bend, which for a sine is 1: with 1024 steps a quarter turn, 2.9e-7.
    let h = core::f64::consts::FRAC_PI_2 / 1024.0;
    let bound = h * h / 8.0 + 1e-15;
    // Every phase a 32-bit accumulator can hold, 4093 apart (a prime: every offset in a step).
    let worst = (0..=u32::MAX)
        .step_by(4093)
        .map(|phase| f64::from(phase) / TURN)
        .map(|phase| (osc::sine(phase) - libm::sin(core::f64::consts::TAU * phase)).abs())
        .fold(0.0, f64::max);
    assert!(worst <= bound, "{worst:e} over {bound:e}");
}

#[test]
fn the_sines_second_half_is_its_first_negated_to_the_bit() {
    // A 32-bit phase and the one half a cycle on: a cycle sums to zero, so the sine holds no DC.
    for phase in (0..1_u32 << 31).step_by(4093) {
        let first = osc::sine(f64::from(phase) / TURN);
        let second = osc::sine(f64::from(phase + (1 << 31)) / TURN);
        assert_eq!(second.to_bits(), (-first).to_bits(), "at {phase}");
    }
}
