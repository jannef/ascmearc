//! The rough stages against their definitions (docs/design/audio.md §4.5, §8.2): the crush's
//! clock, the rounding, and the drive's curve, its antiderivative, and what the two together
//! do to aliasing.

use core::f64::consts::TAU;

use crate::control::Sweep;
use crate::osc_tests::{RATE, aliasing};
use crate::rough::{Crush, Drive, antiderivative, bits, curve, levels};
use crate::sound::{Layer, Move, Wave};
use crate::test_support::{decibels, dry, power_at, sound, steady};

#[test]
fn the_curve_is_soft_and_never_passes_one() {
    // Through zero with a slope of one: a quiet signal gets the drive's gain and no more.
    assert_eq!(curve(0.0), 0.0);
    assert!((curve(1.0e-6) / 1.0e-6 - 1.0).abs() < 1.0e-9);
    // Odd, rising, and inside ±1 everywhere; exactly ±1 from the knee on.
    let mut before = -1.0;
    for step in -4000..=4000 {
        let u = f64::from(step) / 1000.0;
        let y = curve(u);
        assert_eq!(curve(-u), -y);
        assert!(y >= before && y.abs() <= 1.0, "{y} at {u}");
        before = y;
    }
    assert_eq!((curve(1.5), curve(7.0), curve(-1.5)), (1.0, 1.0, -1.0));
    // No corner where it meets ±1: the slope there is zero from both sides. (A hard clip's
    // slope jumps from one to zero.)
    let slope = (curve(1.5) - curve(1.5 - 1.0e-6)) / 1.0e-6;
    assert!(slope.abs() < 1.0e-5, "{slope}");
    assert!(curve(1.0) > 0.85 && curve(1.0) < 0.86, "4/27 off at one");
}

#[test]
fn the_antiderivative_is_the_curves() {
    // Its slope is the curve, across the knee too, and it is the same on both sides of zero.
    for step in -4000..=4000 {
        let u = f64::from(step) / 1000.0 + 0.000_37;
        let h = 1.0e-5;
        let slope = (antiderivative(u + h) - antiderivative(u - h)) / (2.0 * h);
        assert!((slope - curve(u)).abs() < 1.0e-8, "{slope} at {u}");
        assert_eq!(antiderivative(-u), antiderivative(u));
    }
    assert_eq!(antiderivative(0.0), 0.0);
    let knee = 1.5;
    assert!((antiderivative(knee) - antiderivative(knee - 1.0e-12)).abs() < 1.0e-11);
}

/// The curve's mean over the straight line from `a` to `b`, by Simpson's rule on each of the
/// curve's pieces (below the lower knee, between the knees, above the upper one). The rule is
/// exact for a cubic, so this is the mean itself, reached without the antiderivative.
fn mean(a: f64, b: f64) -> f64 {
    if a == b {
        return curve(a);
    }
    let (low, high) = (a.min(b), a.max(b));
    let mut cuts = vec![low];
    cuts.extend(
        [-1.5, 1.5]
            .into_iter()
            .filter(|&knee| knee > low && knee < high),
    );
    cuts.push(high);
    let integral: f64 = cuts
        .windows(2)
        .map(|piece| {
            let (p, q) = (piece[0], piece[1]);
            (q - p) / 6.0 * (curve(p) + 4.0 * curve(0.5 * (p + q)) + curve(q))
        })
        .sum();
    integral / (high - low)
}

#[test]
fn a_driven_sample_is_the_curves_mean_between_two_samples() {
    // Unity drive would be 0 dB; the vocabulary's least is 1. The gain is taken out here.
    let gain = 10.0_f64.powf(1.0 / 20.0);
    let pairs = [
        (0.0, 0.3),
        (0.3, -0.9),
        (-0.9, 1.4),
        (1.4, 1.6),
        (1.6, 9.0),
        (9.0, -9.0),
        (-9.0, -1.5),
        (0.2, 0.2 + 0.99e-4),
        (0.2, 0.2 + 1.01e-4),
        (1.5, 1.5 + 0.5e-4),
        (0.7, 0.7),
    ];
    for (a, b) in pairs {
        let mut drive = Drive::new(1.0, 48000.0);
        drive.tick(a / gain);
        let out = drive.tick(b / gain);
        assert!(
            (out - mean(a, b)).abs() < 2.0e-9,
            "{a} to {b}: {out}, not {}",
            mean(a, b)
        );
        assert!(out.abs() <= 1.0);
    }
}

#[test]
fn a_quiet_driven_layer_is_the_mean_of_two_samples() {
    // Where the curve is straight the stage is a two-sample mean: half a sample late, and the
    // top of the band rolled off. That is the price named in the module's notes.
    let gain = 10.0_f64.powf(12.0 / 20.0);
    let mut drive = Drive::new(12.0, 48000.0);
    let mut before = 0.0;
    for index in 0..200 {
        let x = 1.0e-4 * (TAU * 1000.0 * f64::from(index) / 48000.0).sin();
        let out = drive.tick(x);
        let wanted = gain * 0.5 * (x + before);
        assert!((out - wanted).abs() < 1.0e-9, "{out}, not {wanted}");
        before = x;
    }
}

#[test]
fn a_quiet_driven_layer_on_a_faster_device_is_the_mean_over_the_same_time() {
    // At 96 kHz the line runs from two samples back: the same 1/48 000 s.
    let mut drive = Drive::new(12.0, 96000.0);
    let gain = 10.0_f64.powf(12.0 / 20.0);
    let mut inputs = vec![0.0, 0.0];
    for index in 0..200 {
        let x = 1.0e-4 * (TAU * 1000.0 * f64::from(index) / 96000.0).sin();
        let out = drive.tick(x);
        let wanted = gain * 0.5 * (x + inputs[inputs.len() - 2]);
        assert!((out - wanted).abs() < 1.0e-9, "{out}, not {wanted}");
        inputs.push(x);
    }
}

#[test]
fn a_driven_layers_top_is_the_same_at_every_rate() {
    // The mean spans 1/48 000 s at every rate, so where the curve is straight its response is
    // cos(π f / 48 000) everywhere, in dB down: 0.95 at 7 kHz, 3.01 at 12, 4.31 at 14, 6.02
    // at 16 (the table in the module's notes). Exactly so where the span is a whole number of
    // samples; read between two samples, within 0.5 dB to 16 kHz.
    // At the least drive, on a signal too quiet for the curve to bend: whatever the setting,
    // this is taken from a driven layer's top.
    let gain = 10.0_f64.powf(1.0 / 20.0);
    let down = |rate: f64, freq: f64| {
        let mut drive = Drive::new(1.0, rate);
        let sine = |index: usize| 1.0e-3 * (TAU * freq * index as f64 / rate).sin();
        let (input, output): (Vec<f64>, Vec<f64>) = (0..rate as usize)
            .map(|index| (sine(index), drive.tick(sine(index)) / gain))
            .unzip();
        decibels(power_at(&input, rate, freq) / power_at(&output, rate, freq))
    };
    for (rate, slack) in [
        (44100.0, 0.5),
        (48000.0, 1.0e-3),
        (88200.0, 0.15),
        (96000.0, 1.0e-3),
        (192_000.0, 1.0e-3),
        (768_000.0, 1.0e-3),
    ] {
        for freq in [7000.0, 12000.0, 14000.0, 16000.0] {
            let measured = down(rate, freq);
            let wanted = -20.0 * (core::f64::consts::PI * freq / 48000.0).cos().log10();
            assert!(
                (measured - wanted).abs() < slack,
                "{freq} Hz at {rate}: {measured:.3} dB down, not {wanted:.3}"
            );
        }
    }
}

#[test]
fn the_drive_folds_back_less_than_the_curve_alone_not_nothing() {
    // A sine pushed 24 dB into the curve is nearly a square: harmonics far past half the
    // rate. Applied sample by sample they fold back; averaged over each step, less of them
    // does: 5 to 13 dB less, by the note. Measured as the oscillators' aliasing is (at
    // 44.1 kHz, where the mean spans 0.92 of a sample), against the same sine through the
    // bare curve: all that folds back, in dB against the fundamental. The table in the
    // module's notes.
    let gain = 10.0_f64.powf(24.0 / 20.0);
    let table = [
        (311.0, -56.0, -60.7),
        (1245.0, -23.5, -29.1),
        (3100.0, -15.1, -23.9),
        (7000.0, -10.6, -23.4),
        (9001.0, -7.0, -14.7),
    ];
    for (freq, bare_wanted, driven_wanted) in table {
        let sine: Vec<f64> = (0..RATE as usize)
            .map(|index| (TAU * freq * index as f64 / RATE).sin())
            .collect();
        let bare: Vec<f64> = sine.iter().map(|&x| curve(gain * x)).collect();
        let mut drive = Drive::new(24.0, RATE);
        let driven: Vec<f64> = sine.iter().map(|&x| drive.tick(x)).collect();
        let (bare_all, _) = aliasing(&bare, freq);
        let (driven_all, _) = aliasing(&driven, freq);
        assert!(
            (bare_all - bare_wanted).abs() < 0.3 && (driven_all - driven_wanted).abs() < 0.3,
            "{freq} Hz: {driven_all:.1} dB against the bare curve's {bare_all:.1}"
        );
        // Less of it, by 4.5 dB at the least; and still there.
        assert!(driven_all < bare_all - 4.5 && driven_all > -70.0);
    }
}

fn clock(rate: Move) -> Sweep {
    let layer = Layer {
        crush_rate: Some(rate),
        hold: 1.0,
        ..Layer::new(Wave::Sine)
    };
    Sweep::new(&layer, &rate)
}

#[test]
fn the_crush_holds_each_value_until_its_clocks_next_tick() {
    // A clock of 1 kHz on a 48 kHz device: a new value every 48 samples, the value the layer
    // had at the tick. The input is the time itself, so a held value says when it was taken.
    let rate = 48000.0;
    let mut crush = Crush::new(clock(Move::fixed(1000.0)));
    let out: Vec<f64> = (0..4800)
        .map(|index| {
            let time = f64::from(index) / rate;
            crush.tick(time, time, rate)
        })
        .collect();
    // (The clock is a 32-bit phase, as an oscillator's is: 2³² / 48 is not a whole number,
    // so a tick that should fall on a sample falls a hair after it, and the sample after
    // takes the value.)
    let mut values = 0;
    for (index, pair) in out.windows(2).enumerate() {
        if pair[1] != pair[0] {
            values += 1;
            assert_eq!(index % 48, 0, "a new value at {}", index + 1);
            let apart = pair[1] - pair[0];
            assert!(
                (apart - 0.001).abs() < 1.0 / rate + 1.0e-12,
                "{apart} s apart"
            );
        }
    }
    assert_eq!(values, 99);
    // At 44.1 kHz the ticks fall between samples: each value is taken at the first sample
    // after its tick, so the ticks are the same moments at every rate.
    let rate = 44100.0;
    let mut crush = Crush::new(clock(Move::fixed(1000.0)));
    for index in 0..4410 {
        let time = f64::from(index) / rate;
        let held = crush.tick(time, time, rate);
        let tick = (time * 1000.0 - 1.0e-6).floor().max(0.0) / 1000.0;
        assert!(
            held >= tick - 1.0e-9 && held < tick + 1.0 / rate + 1.0e-9,
            "{held} at {time}"
        );
    }
}

#[test]
fn a_crush_as_fast_as_the_device_holds_nothing() {
    let rate = 8000.0;
    let mut crush = Crush::new(clock(Move::fixed(20000.0)));
    for index in 0..100 {
        let x = f64::from(index) * 0.01;
        assert_eq!(crush.tick(x, f64::from(index) / rate, rate), x);
    }
}

#[test]
fn a_moving_crush_clock_ticks_faster_as_it_rises() {
    let rate = 48000.0;
    let mut crush = Crush::new(clock(Move::over(500.0, 8000.0, 1.0)));
    let mut changes = [0_usize; 2];
    let mut before = -1.0;
    for index in 0..48000 {
        let time = f64::from(index) / rate;
        let held = crush.tick(time, time, rate);
        if held != before {
            changes[usize::from(index >= 24000)] += 1;
        }
        before = held;
    }
    // By ratio: 500 Hz to 2 kHz in the first half second, 2 to 8 kHz in the second. The mean
    // of a clock moving by ratio from a to b is (b − a) / ln(b / a).
    let mean = |a: f64, b: f64| (b - a) / (b / a).ln() / 2.0;
    assert!(
        (changes[0] as f64 - mean(500.0, 2000.0)).abs() < 3.0,
        "{changes:?}"
    );
    assert!(
        (changes[1] as f64 - mean(2000.0, 8000.0)).abs() < 3.0,
        "{changes:?}"
    );
}

#[test]
fn rounding_to_bits_keeps_silence_and_adds_no_dc() {
    for count in 1..=16 {
        let steps = levels(count);
        assert_eq!(steps, 2.0_f64.powi(count as i32 - 1));
        // Zero is a level, and what is nearer zero than half a step is zero.
        assert_eq!(bits(0.0, steps), 0.0);
        assert_eq!(bits(0.49 / steps, steps), 0.0);
        assert_eq!(bits(-0.49 / steps, steps), 0.0);
        // The two sides mirror each other, so the rounding has no mean.
        for index in 0..1000 {
            let x = f64::from(index) / 400.0;
            let rounded = bits(x, steps);
            assert_eq!(bits(-x, steps), -rounded);
            assert!((rounded - x).abs() <= 0.5 / steps + 1.0e-12);
            assert_eq!((rounded * steps).fract(), 0.0);
        }
    }
    // One bit is three levels: silence and full scale either way.
    assert_eq!(
        (bits(0.6, 1.0), bits(-0.6, 1.0), bits(0.4, 1.0)),
        (1.0, -1.0, 0.0)
    );
    // Four bits: steps of an eighth.
    assert_eq!(bits(0.3, levels(4)), 0.25);
}

#[test]
fn the_rough_stages_see_a_layer_at_full_scale_whatever_its_level() {
    // A layer's level is its weight in the sum, applied after its crush and its drive: the
    // same layer 20 dB down is the same samples, a tenth as large.
    let rough = |level: f64| Layer {
        level,
        crush_rate: Some(Move::fixed(6000.0)),
        crush_bits: Some(3),
        drive: Some(12.0),
        ..steady(Wave::Saw, Some(440.0), 0.05)
    };
    let full = dry(&sound([rough(0.0)]), 48000, 0).expect("it renders");
    let quiet = dry(&sound([rough(-20.0)]), 48000, 0).expect("it renders");
    assert!(full.iter().any(|&sample| sample.abs() > 0.5));
    for (full, quiet) in full.iter().zip(&quiet) {
        assert!((quiet - 0.1 * full).abs() < 1.0e-6, "{quiet} and {full}");
    }
}

#[test]
fn a_layer_goes_through_its_stages_in_the_vocabularys_order() {
    // Crush, then bits, then drive: a full-scale square through 1 bit is ±1 (its height,
    // 0.707, rounds to 1), and ±1 driven by 6 dB is past the curve's knee, so the layer is a
    // square of height exactly 1 between its edges.
    let layer = Layer {
        crush_bits: Some(1),
        drive: Some(6.0),
        ..steady(Wave::Pulse, Some(100.0), 0.05)
    };
    let samples = dry(&sound([layer]), 48000, 0).expect("it renders");
    let flat = samples
        .iter()
        .filter(|&&sample| (sample.abs() - 1.0).abs() < 1.0e-6)
        .count();
    assert!(flat > samples.len() * 8 / 10, "{flat} of {}", samples.len());
    assert!(samples.iter().all(|&sample| sample.abs() <= 1.0));
}
