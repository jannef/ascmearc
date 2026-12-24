//! The loudness measure against Recommendation ITU-R BS.1770-5 and EBU Tech 3341
//! (docs/design/audio.md §4.6, §8.2): the standard's own coefficients at 48 kHz, the same
//! response at every other rate, the standard's stated reading of a full-scale sine, and the
//! EBU's test signals for the gate and for the momentary measure.

use core::f64::consts::TAU;

use crate::loudness::{
    Biquad, KWeight, Loudness, SILENCE, TABLE_1, TABLE_2, integrated, level, lkfs, momentary,
    short_term,
};
use crate::sound::{Layer, Move, Sound, Wave};
use crate::test_support::{decibels, sound};
use crate::voice::render;

fn coefficients(biquad: &Biquad) -> [f64; 5] {
    [biquad.b0, biquad.b1, biquad.b2, biquad.a1, biquad.a2]
}

#[test]
fn at_48_khz_the_weighting_is_the_standards_tables() {
    // BS.1770-5, Annex 1, Tables 1 and 2, as printed (read from the Recommendation's text,
    // pages 4 and 5). (b0, b1, b2, a1, a2).
    let table_1 = [
        1.53512485958697,
        -2.69169618940638,
        1.19839281085285,
        -1.69065929318241,
        0.73248077421585,
    ];
    let table_2 = [1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621];
    assert_eq!(TABLE_1, table_1);
    assert_eq!(TABLE_2, table_2);
    let weight = KWeight::new(48000.0);
    assert_eq!(coefficients(&weight.shelf), table_1);
    assert_eq!(coefficients(&weight.high), table_2);
    // Stage 1 passes 0 Hz as it is: the table's two sums are the same number.
    let lead = table_1[0] + table_1[1] + table_1[2];
    assert!((lead - (1.0 + table_1[3] + table_1[4])).abs() < 1.0e-14);
}

#[test]
fn the_fit_gives_the_tables_back_at_their_own_rate() {
    // The method that makes the other rates' coefficients, run at 48 kHz, must find the
    // filters it was fitted to.
    let fitted = KWeight::fitted_at_table_rate();
    for (ours, table) in coefficients(&fitted.shelf).iter().zip(TABLE_1) {
        assert!(
            (ours - table).abs() < 1.0e-9,
            "stage 1: {ours}, not {table}"
        );
    }
    for (ours, table) in coefficients(&fitted.high).iter().zip(TABLE_2) {
        assert!(
            (ours - table).abs() < 1.0e-9,
            "stage 2: {ours}, not {table}"
        );
    }
}

/// A section's gain in dB at `freq` on a device at `rate`, from its coefficients.
fn response(c: [f64; 5], freq: f64, rate: f64) -> f64 {
    let w = TAU * freq / rate;
    let (cos1, sin1, cos2, sin2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
    let num = (c[0] + c[1] * cos1 + c[2] * cos2).powi(2) + (c[1] * sin1 + c[2] * sin2).powi(2);
    let den = (1.0 + c[3] * cos1 + c[4] * cos2).powi(2) + (c[3] * sin1 + c[4] * sin2).powi(2);
    decibels(num / den)
}

fn weighting(rate: f64, freq: f64) -> f64 {
    let weight = KWeight::new(rate);
    response(coefficients(&weight.shelf), freq, rate)
        + response(coefficients(&weight.high), freq, rate)
}

#[test]
fn at_every_other_rate_the_weighting_has_the_tables_response() {
    // "Implementations at other sampling rates will require different coefficient values,
    // which should be chosen to provide the same frequency response that the specified filter
    // provides at 48 kHz." Held here from 10 Hz up to 20 kHz, or to 0.45 of a slower rate, at
    // every rate the renderer is defined for.
    let table = |freq: f64| response(TABLE_1, freq, 48000.0) + response(TABLE_2, freq, 48000.0);
    let mut rate = 8000.0;
    while rate <= 768_000.0 {
        let weight = KWeight::new(rate);
        let all = coefficients(&weight.shelf)
            .into_iter()
            .chain(coefficients(&weight.high));
        for coefficient in all {
            assert!(coefficient.is_finite(), "{rate} Hz");
        }
        // Both sections are stable: their poles are inside the unit circle.
        for section in [&weight.shelf, &weight.high] {
            assert!(
                section.a2 < 1.0 && section.a1.abs() < 1.0 + section.a2,
                "{rate} Hz"
            );
        }
        let mut worst = 0.0_f64;
        let mut freq = 10.0;
        while freq <= 20000.0_f64.min(0.45 * rate) {
            worst = worst.max((weighting(rate, freq) - table(freq)).abs());
            freq *= 1.02;
        }
        let allowed = if rate >= 32000.0 {
            0.001
        } else if rate >= 16000.0 {
            0.005
        } else {
            0.03
        };
        assert!(
            worst < allowed,
            "{rate} Hz: {worst} dB off the table's response"
        );
        rate *= 1.013;
    }
    // And at every rate a device could name, in steps of 50 Hz: the fit has an answer, and
    // it is a stable filter.
    for step in 0..=15200 {
        let rate = 8000.0 + 50.0 * f64::from(step);
        let weight = KWeight::new(rate);
        for section in [&weight.shelf, &weight.high] {
            assert!(
                coefficients(section).iter().all(|c| c.is_finite()),
                "{rate} Hz"
            );
            assert!(
                section.a2 < 1.0 && section.a1.abs() < 1.0 + section.a2,
                "{rate} Hz"
            );
        }
    }
    // The shape itself: 4 dB up at the top, a high-pass at the bottom, and the 0.691 dB at
    // 997 Hz that the loudness formula's constant takes off again (the standard's Note 1).
    assert!((table(997.0) - 0.691).abs() < 0.001, "{}", table(997.0));
    assert!((table(10000.0) - 4.0).abs() < 0.05);
    assert!(table(20.0) < -10.0);
}

fn sine(freq: f64, decibels_fs: f64, seconds: f64, rate: u32) -> Vec<f32> {
    let amplitude = 10.0_f64.powf(decibels_fs / 20.0);
    (0..(seconds * f64::from(rate)).round() as usize)
        .map(|index| (amplitude * (TAU * freq * index as f64 / f64::from(rate)).sin()) as f32)
        .collect()
}

#[test]
fn a_full_scale_sine_at_997_hz_reads_minus_3_01() {
    // BS.1770-5, Annex 1: "If a 0 dB FS, 1 kHz (997 Hz to be exact, see Notes 1 and 2) sine
    // wave is applied to the left, centre, or right channel input, the indicated loudness
    // will equal −3.01 LKFS."
    for rate in [
        8000, 11025, 16000, 22050, 32000, 44100, 48000, 88200, 96000, 192_000,
    ] {
        let tone = sine(997.0, 0.0, 5.0, rate);
        let gated = integrated(&[&tone], rate).expect("it is not silence");
        assert!((gated + 3.01).abs() < 0.01, "{rate} Hz: {gated} LKFS");
        let loudest = momentary(&tone, rate, 0.4).expect("it is not silence");
        assert!((loudest + 3.01).abs() < 0.01, "{rate} Hz: {loudest} LKFS");
    }
}

/// A sequence of 1 kHz tones, each `(dB FS, seconds)`, phase running through.
fn tones(parts: &[(f64, f64)], rate: u32) -> Vec<f32> {
    let mut out = Vec::new();
    for &(decibels_fs, seconds) in parts {
        let amplitude = 10.0_f64.powf(decibels_fs / 20.0);
        let count = (seconds * f64::from(rate)).round() as usize;
        let from = out.len();
        out.extend((from..from + count).map(|index| {
            (amplitude * (TAU * 1000.0 * index as f64 / f64::from(rate)).sin()) as f32
        }));
    }
    out
}

#[test]
fn the_gate_reads_the_ebus_test_signals() {
    // EBU Tech 3341 (2023), Table 1, "Minimum requirements test signals", cases 1 to 5: a
    // stereo 1 kHz sine, the same in both channels, at the levels and for the times below.
    // Each must read the stated integrated loudness within 0.1 LU.
    let cases: [(&[(f64, f64)], f64); 5] = [
        (&[(-23.0, 20.0)], -23.0),
        (&[(-33.0, 20.0)], -33.0),
        (&[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)], -23.0),
        (
            &[
                (-72.0, 10.0),
                (-36.0, 10.0),
                (-23.0, 60.0),
                (-36.0, 10.0),
                (-72.0, 10.0),
            ],
            -23.0,
        ),
        (&[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)], -23.0),
    ];
    for rate in [44100, 48000] {
        for (number, (parts, wanted)) in cases.iter().enumerate() {
            let channel = tones(parts, rate);
            let read = integrated(&[&channel, &channel], rate).expect("it is not silence");
            assert!(
                (read - wanted).abs() < 0.1,
                "case {} at {rate} Hz: {read} LUFS, not {wanted}",
                number + 1
            );
        }
    }
}

#[test]
fn the_gate_is_what_makes_those_readings() {
    // Case 3 without a gate would be the mean of all its blocks; with the relative gate
    // (10 LU under the first pass) the two quiet ends, 13 dB down, are left out.
    let channel = tones(&[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)], 48000);
    let ungated = lkfs(
        2.0 * channel
            .iter()
            .map(|&sample| f64::from(sample).powi(2))
            .sum::<f64>()
            / channel.len() as f64,
    );
    assert!(
        ungated < -24.0,
        "{ungated}: the plain mean is over 1 LU low"
    );
    // Nothing above the absolute gate (−70 LKFS) is no reading at all.
    let hush = tones(&[(-80.0, 5.0)], 48000);
    assert_eq!(integrated(&[&hush, &hush], 48000), None);
    // And a buffer shorter than one block has no block.
    assert_eq!(integrated(&[&channel[..10000]], 48000), None);
}

#[test]
fn the_momentary_measure_reads_the_ebus_test_signals() {
    // EBU Tech 3341 (2023), Table 1, case 13: 400 ms of the stereo 1 kHz sine at −23 dB FS
    // between silences; the momentary loudness's maximum is −23.0 ±0.1 LUFS. One channel of
    // that pair carries half its power, 3.01 dB less, and this measure is of one channel.
    for rate in [44100, 48000] {
        for lead in [0.0, 0.02, 0.2] {
            let signal = tones(&[(-200.0, lead), (-23.0, 0.4), (-200.0, 1.0)], rate);
            let read = momentary(&signal, rate, 0.4).expect("it is not silence");
            assert!((read + 23.0 + 3.0103).abs() < 0.1, "{read} LUFS");
        }
        // Case 12: 0.18 s at −20 and 0.22 s at −30, repeated: every 400 ms window holds one of
        // each, and reads −23.0 (±0.1) with both channels.
        let pattern: Vec<(f64, f64)> = (0..25)
            .flat_map(|_| [(-20.0, 0.18), (-30.0, 0.22)])
            .collect();
        let signal = tones(&pattern, rate);
        let read = momentary(&signal, rate, 0.4).expect("it is not silence");
        assert!((read + 23.0 + 3.0103).abs() < 0.1, "{read} LUFS");
    }
}

#[test]
fn the_short_term_measure_reads_the_ebus_test_signal() {
    // EBU Tech 3341 (2023), Table 1, case 9: 1.34 s at −20 and 1.66 s at −30, repeated, in both
    // channels: every 3 s window holds one of each, and reads −23.0 (±0.1).
    for rate in [44100, 48000] {
        let pattern = [(-20.0, 1.34), (-30.0, 1.66)].repeat(5);
        let signal = tones(&pattern, rate);
        let through = short_term(&[&signal, &signal], rate);
        assert_eq!(through.len(), 121, "15 s, a window each 0.1 s");
        assert!(
            through.iter().all(|s| (s + 23.0).abs() < 0.1),
            "{through:?}"
        );
    }
}

#[test]
fn a_short_sound_is_measured_over_its_own_length() {
    // The window is the sound's length, held between the mix's two numbers (§4.6): a steady
    // tone reads the same at any window it fills, and a tone shorter than the window reads
    // lower by the share of the window it leaves empty.
    let mix = Loudness::DEFAULT;
    assert_eq!(mix.window_for(0.02), 0.1);
    assert_eq!(mix.window_for(0.25), 0.25);
    assert_eq!(mix.window_for(3.0), 0.4);
    let tone = sine(997.0, -20.0, 1.0, 48000);
    let whole = momentary(&tone, 48000, 0.4).expect("heard");
    assert!((whole + 23.01).abs() < 0.01, "{whole}");
    assert!((momentary(&tone, 48000, 0.1).expect("heard") - whole).abs() < 0.01);
    // 20 ms in a 100 ms window: a fifth of it, 7 dB.
    let tick = sine(997.0, -20.0, 0.02, 48000);
    let read = momentary(&tick, 48000, 0.1).expect("heard");
    assert!((read - (whole - 6.99)).abs() < 0.3, "{read}");
}

#[test]
fn levelling_brings_the_loudest_window_to_the_reference() {
    let mix = Loudness::DEFAULT;
    for (decibels_fs, rate) in [(-40.0, 48000), (-3.0, 44100), (-20.0, 96000)] {
        let mut tone = sine(440.0, decibels_fs, 1.0, rate);
        let levelled = level(&mut tone, rate, 1.0, 0.0, &mix);
        let was = levelled.loudness.expect("heard");
        assert!((levelled.scale - 10.0_f64.powf((-18.0 - was) / 20.0)).abs() < 1.0e-12);
        let now = momentary(&tone, rate, 0.4).expect("heard");
        assert!((now + 18.0).abs() < 0.001, "{now} LUFS");
    }
    // The sound's own gain comes last, on top.
    let mut tone = sine(440.0, -20.0, 1.0, 48000);
    level(&mut tone, 48000, 1.0, -6.0, &mix);
    let now = momentary(&tone, 48000, 0.4).expect("heard");
    assert!((now + 24.0).abs() < 0.001, "{now} LUFS");
}

#[test]
fn levelling_holds_the_peak_under_the_ceiling() {
    // A click is all peak and no loudness: brought to the reference it would be far over
    // full scale. It is held at the ceiling, −6 dB FS, and so sits under the reference.
    let mix = Loudness::DEFAULT;
    let ceiling = 10.0_f64.powf(-6.0 / 20.0);
    let mut click = vec![0.0_f32; 4800];
    click[100] = 0.01;
    click[101] = -0.01;
    let levelled = level(&mut click, 48000, 0.1, 0.0, &mix);
    let peak = click.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    assert!((f64::from(peak) - ceiling).abs() < 1.0e-7, "{peak}");
    assert!((levelled.scale - ceiling / f64::from(0.01_f32)).abs() < 1.0e-6);
    assert!(momentary(&click, 48000, 0.1).expect("heard") < -18.0);
    // With a gain, the peak is the ceiling times the gain.
    let mut click = vec![0.0_f32; 4800];
    click[100] = 0.01;
    level(&mut click, 48000, 0.1, 6.0, &mix);
    let peak = click.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    assert!((f64::from(peak) - ceiling * 10.0_f64.powf(0.3)).abs() < 1.0e-6);
}

#[test]
fn silence_stays_silence() {
    // No division by a loudness of nothing, no logarithm of zero, no NaN: the scale is 0.
    let mix = Loudness::DEFAULT;
    for hush in [0.0_f32, 1.0e-30, 1.0e-7, -1.0e-7] {
        let mut samples = vec![hush; 4800];
        let levelled = level(&mut samples, 48000, 0.1, 6.0, &mix);
        assert_eq!((levelled.loudness, levelled.scale), (None, 0.0));
        assert!(samples.iter().all(|&sample| sample == 0.0));
        assert_eq!(momentary(&vec![hush; 4800], 48000, 0.1), None);
    }
    assert_eq!(momentary(&[], 48000, 0.1), None);
    let mut none: [f32; 0] = [];
    assert_eq!(level(&mut none, 48000, 0.1, 0.0, &mix).scale, 0.0);
    // Just above the floor is a sound, however quiet, and is brought up like any other.
    let amplitude = (4.0 * SILENCE).sqrt();
    let mut quiet: Vec<f32> = sine(997.0, 20.0 * amplitude.log10(), 0.5, 48000);
    let levelled = level(&mut quiet, 48000, 0.5, 0.0, &mix);
    assert!(levelled.loudness.expect("heard") < -110.0);
    let now = momentary(&quiet, 48000, 0.4).expect("heard");
    assert!((now + 18.0).abs() < 0.01, "{now}");
    assert!(quiet.iter().all(|sample| sample.is_finite()));
}

#[test]
fn a_sound_that_makes_nothing_renders_to_silence() {
    // A tone under a high-pass a thousand times its pitch, rounded to one bit: every sample
    // of the layer is zero. The rendering is silence, said so, with no NaN anywhere.
    let layer = Layer {
        freq: Some(Move::fixed(20.0)),
        highpass: Some(Move::fixed(20000.0)),
        crush_bits: Some(1),
        ..Layer::new(Wave::Sine)
    };
    let sound = Sound {
        gain: 6.0,
        ..sound([layer])
    };
    for rate in [8000, 48000, 192_000] {
        let rendering = render(&sound, rate, 0, &Loudness::DEFAULT).expect("it is accepted");
        assert_eq!(
            (rendering.loudness, rendering.scale),
            (crate::Measured::Silence, 0.0)
        );
        assert!(rendering.samples.iter().all(|&sample| sample == 0.0));
        assert_eq!(rendering.samples.len(), crate::voice::samples(&sound, rate));
    }
}

#[test]
fn the_mix_numbers_have_ranges() {
    assert_eq!(Loudness::DEFAULT.validate(), Ok(()));
    let refused = |mix: Loudness| mix.validate().expect_err("refused").to_string();
    let mix = Loudness::DEFAULT;
    assert_eq!(
        refused(Loudness {
            reference: 0.0,
            ..mix
        }),
        "`loudness.reference` is 0, outside -40 to -6"
    );
    assert_eq!(
        refused(Loudness {
            ceiling: 3.0,
            ..mix
        }),
        "`loudness.ceiling` is 3, outside -24 to 0"
    );
    assert_eq!(
        refused(Loudness {
            window: [0.0, 0.4],
            ..mix
        }),
        "`loudness.window` is 0, outside 0.05 to 1"
    );
    // The window's ends do not cross.
    assert_eq!(
        refused(Loudness {
            window: [0.4, 0.1],
            ..mix
        }),
        "`loudness.window` is 0.1, outside 0.4 to 1"
    );
    assert_eq!(
        refused(Loudness { trim: -50.0, ..mix }),
        "`loudness.trim` is -50, outside -120 to -60"
    );
    assert_eq!(
        refused(Loudness {
            crossover: 300.0,
            ..mix
        }),
        "`lfe.crossover` is 300, outside 40 to 250"
    );
    assert!(
        Loudness {
            reference: f64::NAN,
            ..mix
        }
        .validate()
        .is_err()
    );
}

/// Rendering without making equal: the voice's planes as its layers made them, times the
/// sound's `gain` and nothing else, in a mono sound and in a stereo one with an `lfe` (whose
/// feed it leaves out: the feed's corner is the mix's).
#[test]
fn a_rendering_not_made_equal_is_the_voice_times_its_gain() {
    let saw = Layer {
        freq: Some(Move::fixed(440.0)),
        decay: 0.2,
        ..Layer::new(Wave::Saw)
    };
    let mut mono = sound([saw.clone()]);
    mono.gain = -6.0;
    let mut stereo = sound([Layer { pan: 0.5, ..saw }]);
    stereo.gain = 3.0;
    stereo.lfe = Some(-6.0);
    for (sound, ears) in [(mono, 1), (stereo, 2)] {
        let rate = 48000;
        let mut voice = crate::Voice::slot(&sound, rate, 0).expect("the sound is valid");
        assert_eq!(voice.channels(), ears);
        let frames = voice.samples();
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        voice.render_planes(&mut left, (ears == 2).then_some(&mut right[..]), None);
        let scale = 10_f64.powf(sound.gain / 20.0);
        let wanted: Vec<f32> = left
            .iter()
            .chain(if ears == 2 { &right[..] } else { &[] })
            .map(|&sample| (f64::from(sample) * scale) as f32)
            .map(|sample| {
                if sample.abs() < f32::MIN_POSITIVE {
                    0.0
                } else {
                    sample
                }
            })
            .collect();
        let rendering = crate::render_unlevelled(&sound, rate, 0).expect("renders");
        assert_eq!((rendering.channels, rendering.feed), (ears, false));
        assert_eq!(rendering.loudness, crate::Measured::Unmeasured);
        assert!((rendering.scale - scale).abs() < 1e-12 * scale);
        assert_eq!(rendering.samples, wanted);
        // Made equal, the same sound is measured, scaled otherwise, and given its feed.
        let equal = render(&sound, rate, 0, &Loudness::DEFAULT).expect("renders");
        assert!(equal.loudness.lufs().is_some());
        assert_eq!(equal.feed, ears == 2);
    }
}
