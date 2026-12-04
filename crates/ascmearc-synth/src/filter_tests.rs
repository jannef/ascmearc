//! The filters against their definitions (docs/design/audio.md §4.3, §4.4, §4.6, §8.2): the
//! response at the corner and either side of it, the same samples as a biquad of another form,
//! a corner that moves, the DC blocker, and the end of a rendering.

use core::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::filter::{BAND_TOP, BandTop, Coeffs, DC_HZ, DcBlocker, Filter, Svf, TINY, TOP};
use crate::loudness::Loudness;
use crate::sound::{Layer, Move, Wave};
use crate::test_support::{decibels, power_at, sound, steady, voiced};
use crate::voice::{TAIL, render};

/// A test's own noise, −1 to 1: nothing of the crate's.
fn noise(count: usize) -> Vec<f64> {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    (0..count)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 52) as f64 - 1.0
        })
        .collect()
}

fn low(corner: Move, resonance: Option<f64>, rate: f64) -> Filter {
    let layer = Layer {
        lowpass: Some(corner),
        resonance,
        hold: 1.0,
        ..Layer::new(Wave::White)
    };
    Filter::low(&layer, &corner, rate)
}

fn high(corner: Move, rate: f64) -> Filter {
    let layer = Layer {
        highpass: Some(corner),
        hold: 1.0,
        ..Layer::new(Wave::White)
    };
    Filter::high(&layer, &corner, rate)
}

/// The gain in dB of `tick` for a sine at `freq`, once it has settled.
fn gain(mut tick: impl FnMut(f64) -> f64, freq: f64, rate: f64) -> f64 {
    let settle = rate as usize;
    let measured: Vec<f64> = (0..2 * settle)
        .map(|index| tick((2.0 * PI * freq * index as f64 / rate).sin()))
        .skip(settle)
        .collect();
    decibels(power_at(&measured, rate, freq))
}

/// The two-pole low-pass's gain in dB at `freq`: `1 / (s² + s/Q + 1)` with the frequency
/// warped as the bilinear transform warps it.
fn low_ideal(freq: f64, corner: f64, q: f64, rate: f64) -> f64 {
    let w = (PI * freq / rate).tan() / (PI * corner / rate).tan();
    -decibels((1.0 - w * w).powi(2) + (w / q).powi(2))
}

/// The two-pole high-pass's: `s² / (s² + s/Q + 1)`.
fn high_ideal(freq: f64, corner: f64, q: f64, rate: f64) -> f64 {
    let w = (PI * freq / rate).tan() / (PI * corner / rate).tan();
    decibels(w.powi(4)) + low_ideal(freq, corner, q, rate)
}

#[test]
fn the_low_pass_has_its_definitions_response() {
    for rate in [44100.0, 48000.0, 96000.0] {
        for q in [0.5, FRAC_1_SQRT_2, 2.0, 8.0] {
            let corner = 1000.0;
            let at = |freq: f64| {
                let mut filter = low(Move::fixed(corner), Some(q), rate);
                gain(|x| filter.tick(x, 0.0, rate), freq, rate)
            };
            // At its corner the gain is Q itself: none for 0.707 but the 3 dB of a two-pole
            // corner, and 18 dB of ringing for 8.
            assert!(
                (at(corner) - decibels(q * q)).abs() < 0.01,
                "Q {q} at {rate}: {} dB at the corner",
                at(corner)
            );
            for freq in [125.0, 500.0, 2000.0, 4000.0, 8000.0] {
                let (measured, ideal) = (at(freq), low_ideal(freq, corner, q, rate));
                assert!(
                    (measured - ideal).abs() < 0.01,
                    "Q {q} at {rate} Hz, {freq} Hz: {measured} dB, not {ideal}"
                );
            }
            // Far below the corner it passes; four octaves above it, it falls 12 dB an octave
            // (a little more nearer half the rate, where the warped response reaches zero).
            assert!(at(50.0).abs() < 0.05);
            let far = |freq: f64| {
                let mut filter = low(Move::fixed(200.0), Some(q), rate);
                gain(|x| filter.tick(x, 0.0, rate), freq, rate)
            };
            let fall = far(3200.0) - far(6400.0);
            assert!((11.9..13.5).contains(&fall), "{fall} dB an octave");
        }
    }
}

#[test]
fn no_resonance_written_is_the_flat_one() {
    let rate = 48000.0;
    let mut plain = low(Move::fixed(1000.0), None, rate);
    let at_corner = gain(|x| plain.tick(x, 0.0, rate), 1000.0, rate);
    assert!(
        (at_corner + 3.0103).abs() < 0.01,
        "{at_corner} dB at the corner"
    );
    // And nowhere above 0 dB: no peak.
    for freq in [300.0, 600.0, 800.0, 900.0] {
        let mut plain = low(Move::fixed(1000.0), None, rate);
        assert!(gain(|x| plain.tick(x, 0.0, rate), freq, rate) < 0.0);
    }
}

#[test]
fn the_high_pass_has_its_definitions_response() {
    for rate in [44100.0, 48000.0, 96000.0] {
        let corner = 1000.0;
        for freq in [125.0, 250.0, 500.0, 1000.0, 2000.0, 8000.0] {
            let mut filter = high(Move::fixed(corner), rate);
            let measured = gain(|x| filter.tick(x, 0.0, rate), freq, rate);
            let ideal = high_ideal(freq, corner, FRAC_1_SQRT_2, rate);
            assert!(
                (measured - ideal).abs() < 0.01,
                "{rate} Hz, {freq} Hz: {measured} dB, not {ideal}"
            );
        }
        let at = |freq: f64| {
            let mut filter = high(Move::fixed(corner), rate);
            gain(|x| filter.tick(x, 0.0, rate), freq, rate)
        };
        assert!((at(corner) + 3.0103).abs() < 0.01);
        let rise = at(250.0) - at(125.0);
        assert!((rise - 12.0).abs() < 0.1, "{rise} dB an octave");
        assert!(at(16000.0).abs() < 0.01);
    }
}

/// The textbook biquad of the same two filters (the bilinear transform of the same analog
/// forms, in direct form 1): another route to the same samples.
fn biquad(input: &[f64], corner: f64, q: f64, rate: f64, highpass: bool) -> Vec<f64> {
    let k = (PI * corner / rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let b = if highpass {
        [1.0 / a0, -2.0 / a0, 1.0 / a0]
    } else {
        [k * k / a0, 2.0 * k * k / a0, k * k / a0]
    };
    let (a1, a2) = (2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    input
        .iter()
        .map(|&x| {
            let y = b[0] * x + b[1] * x1 + b[2] * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            y
        })
        .collect()
}

#[test]
fn a_fixed_corner_is_the_textbook_biquad_sample_for_sample() {
    let input = noise(20000);
    for rate in [8000.0, 44100.0, 192_000.0] {
        for (corner, q) in [(300.0, 0.5), (1000.0, FRAC_1_SQRT_2), (3000.0, 8.0)] {
            let mut filter = low(Move::fixed(corner), Some(q), rate);
            let ours: Vec<f64> = input.iter().map(|&x| filter.tick(x, 0.0, rate)).collect();
            let theirs = biquad(&input, corner, q, rate, false);
            for (index, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
                assert!(
                    (ours - theirs).abs() < 1.0e-9,
                    "low {corner} Hz at {rate}: {ours} and {theirs} at {index}"
                );
            }
        }
        let mut filter = high(Move::fixed(700.0), rate);
        let ours: Vec<f64> = input.iter().map(|&x| filter.tick(x, 0.0, rate)).collect();
        let theirs = biquad(&input, 700.0, FRAC_1_SQRT_2, rate, true);
        for (ours, theirs) in ours.iter().zip(&theirs) {
            assert!((ours - theirs).abs() < 1.0e-9, "high: {ours} and {theirs}");
        }
    }
}

#[test]
fn a_corner_above_what_the_rate_carries_is_the_highest_it_carries() {
    let rate = 8000.0;
    let input = noise(4000);
    let mut written = low(Move::fixed(20000.0), None, rate);
    let mut held = low(Move::fixed(TOP * rate), None, rate);
    for &x in &input {
        assert_eq!(written.tick(x, 0.0, rate), held.tick(x, 0.0, rate));
    }
    // It passes all the rate can carry: a tone at a quarter of the rate comes through whole.
    let mut written = low(Move::fixed(20000.0), None, rate);
    let through = gain(|x| written.tick(x, 0.0, rate), 2000.0, rate);
    assert!(through.abs() < 0.2, "{through} dB");
}

#[test]
fn the_state_never_grows_on_its_own_whatever_the_corner_does() {
    // No input, and a corner that jumps anywhere each sample: the state's length only falls.
    let jumps = noise(40000);
    for q in [0.5, FRAC_1_SQRT_2, 8.0] {
        let mut svf = Svf::with_state(0.7, -0.4);
        let mut before = svf.energy();
        for pair in jumps.chunks(2) {
            // 20 Hz to 20 kHz, by ratio.
            let corner = 20.0 * 1000.0_f64.powf(0.5 * (pair[0] + 1.0));
            let rate = if pair[1] > 0.0 { 44100.0 } else { 8000.0 };
            svf.tick(&Coeffs::new(corner, q, rate), 0.0);
            let after = svf.energy();
            assert!(after <= before * (1.0 + 1.0e-12), "{before} to {after}");
            before = after;
        }
    }
}

#[test]
fn a_moving_corner_stays_bounded_at_full_resonance() {
    // The worst the vocabulary can ask: Q 8, the corner swept over the whole range sixty
    // times a second (and back in one sample at each repeat), full-scale noise going in.
    let rate = 48000.0;
    let corner = Move::new(20.0, 20000.0);
    let layer = Layer {
        lowpass: Some(corner),
        resonance: Some(8.0),
        repeat: Some(60.0),
        hold: 4.0,
        ..Layer::new(Wave::White)
    };
    let mut filter = Filter::low(&layer, &corner, rate);
    let mut peak = 0.0_f64;
    for (index, &x) in noise(4 * 48000).iter().enumerate() {
        peak = peak.max(filter.tick(x, index as f64 / rate, rate).abs());
    }
    assert!(peak.is_finite() && peak < 20.0, "{peak}");
    // A fixed corner at that Q peaks about as high on the same noise, somewhere in the range:
    // moving the corner adds nothing of its own.
    let mut fixed_peak = 0.0_f64;
    for corner in [20.0, 200.0, 2000.0, 20000.0] {
        let mut fixed = low(Move::fixed(corner), Some(8.0), rate);
        for &x in &noise(4 * 48000) {
            fixed_peak = fixed_peak.max(fixed.tick(x, 0.0, rate).abs());
        }
    }
    assert!(peak < 2.0 * fixed_peak, "{peak} against {fixed_peak}");
}

#[test]
fn a_moving_corner_is_where_its_move_says() {
    // A low-pass sweeping down through a steady tone: the tone is whole while the corner is
    // well above it, 3 dB down as the corner passes it, and gone when the corner is well below.
    let rate = 48000;
    let tone = 1000.0;
    let layer = Layer {
        lowpass: Some(Move::new(8000.0, 125.0)),
        ..steady(Wave::Sine, Some(tone), 3.0)
    };
    let samples = voiced(&sound([layer]), rate, 0);
    // The corner at `share` of the layer's length (3.003 s): 8000 × (125 / 8000)^share.
    let level_at = |share: f64| {
        let centre = (share * 3.003 * f64::from(rate)) as usize;
        let part: Vec<f64> = samples[centre - 1200..centre + 1200]
            .iter()
            .map(|&sample| f64::from(sample))
            .collect();
        decibels(power_at(&part, f64::from(rate), tone))
    };
    assert!(
        level_at(0.1).abs() < 0.1,
        "corner near 5.3 kHz: {}",
        level_at(0.1)
    );
    assert!(
        (level_at(0.5) + 3.0).abs() < 0.6,
        "corner at 1 kHz: {}",
        level_at(0.5)
    );
    // At 0.9 the corner is 190 Hz, 2.4 octaves under the tone: about 29 dB.
    assert!(
        (level_at(0.9) + 28.8).abs() < 1.5,
        "corner at 190 Hz: {}",
        level_at(0.9)
    );
}

#[test]
fn the_dc_blocker_is_a_one_pole_high_pass_at_thirty_hertz() {
    for rate in [8000.0, 44100.0, 48000.0, 192_000.0] {
        let ideal = |freq: f64| {
            let w = (PI * freq / rate).tan() / (PI * DC_HZ / rate).tan();
            decibels(w * w / (1.0 + w * w))
        };
        for freq in [10.0, 30.0, 100.0, 1000.0] {
            let mut blocker = DcBlocker::new(rate);
            let measured = gain(|x| blocker.tick(x), freq, rate);
            assert!(
                (measured - ideal(freq)).abs() < 0.01,
                "{freq} Hz at {rate}: {measured} dB, not {}",
                ideal(freq)
            );
        }
        let mut blocker = DcBlocker::new(rate);
        let at_corner = gain(|x| blocker.tick(x), DC_HZ, rate);
        assert!((at_corner + 3.0103).abs() < 0.01, "{at_corner} dB at 30 Hz");
        // A constant is let go of with a time constant of 1 / (2π 30) s = 5.3 ms: after a
        // tenth of a second, 19 time constants, nothing of it is left.
        let mut blocker = DcBlocker::new(rate);
        let mut last = 1.0;
        for _ in 0..(0.1 * rate) as usize {
            last = blocker.tick(1.0);
        }
        assert!(last.abs() < 1.0e-7, "{last}");
    }
}

#[test]
fn a_rendering_has_no_mean_once_it_is_longer_than_the_blocker() {
    // A thin pulse's layer is one-sided before its mean is taken off; a pulse that is not
    // even that is the hardest: a brown noise, which wanders. Two seconds of each.
    for wave in [Wave::Brown, Wave::Pink, Wave::Lfsr] {
        let samples = voiced(&sound([steady(wave, Some(40.0), 2.0)]), 48000, 3);
        let sum: f64 = samples.iter().map(|&sample| f64::from(sample)).sum();
        let peak = samples.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        let mean = sum / samples.len() as f64;
        assert!(mean.abs() < 0.002 * f64::from(peak), "{wave:?}: {mean}");
    }
}

#[test]
fn a_filter_rings_past_its_layers_end_and_the_tail_fades_it_to_zero() {
    let rate = 48000;
    let layer = Layer {
        lowpass: Some(Move::fixed(200.0)),
        resonance: Some(8.0),
        ..steady(Wave::Saw, Some(200.0), 0.05)
    };
    let samples = voiced(&sound([layer.clone()]), rate, 0);
    let end = (0.053 * f64::from(rate)) as usize + 1;
    assert_eq!(
        samples.len(),
        ((0.053 + TAIL) * f64::from(rate)).ceil() as usize
    );
    // It still rings where the layer has ended...
    let ringing = samples[end..end + 48]
        .iter()
        .fold(0.0_f32, |peak, s| peak.max(s.abs()));
    assert!(ringing > 0.5, "{ringing}");
    // ...and the tail takes it down smoothly to exactly nothing.
    assert_eq!(samples[0], 0.0);
    assert_eq!(samples[samples.len() - 1], 0.0);
    let near_end = samples[samples.len() - 5..]
        .iter()
        .fold(0.0_f32, |peak, s| peak.max(s.abs()));
    assert!(near_end < 1.0e-3 * ringing, "{near_end}");
    // Without a filter nothing is left to ring: silence from the layer's end on.
    let plain = Layer {
        lowpass: None,
        resonance: None,
        wave: Wave::Sine,
        freq: Some(Move::fixed(1000.0)),
        ..layer
    };
    let samples = voiced(&sound([plain]), rate, 0);
    assert!(
        samples[end + 1..]
            .iter()
            .all(|&sample| sample.abs() < 1.0e-4)
    );
}

#[test]
fn a_state_too_small_to_hear_is_zero_not_a_subnormal() {
    let rate = 48000.0;
    let mut filter = low(Move::fixed(5000.0), None, rate);
    filter.tick(1.0, 0.0, rate);
    let mut ticks = 0;
    while !filter.quiet() {
        let out = filter.tick(0.0, 0.0, rate);
        assert!(out == 0.0 || out.abs() > TINY * 1.0e-3, "{out}");
        ticks += 1;
        assert!(ticks < 48000, "the state never settles");
    }
    assert_eq!(filter.tick(0.0, 0.0, rate), 0.0);

    let mut blocker = DcBlocker::new(rate);
    blocker.tick(1.0);
    let mut last = 1.0;
    for _ in 0..48000 {
        last = blocker.tick(0.0);
    }
    assert_eq!(last, 0.0);
}

/// §8.2's ring-down: a low-pass at full resonance, struck and then fed silence, is exactly
/// zero within a second, at the slowest common rate and the fastest, and nothing on its way
/// out is subnormal; so is the DC blocker.
#[test]
fn a_ringing_filter_settles_to_zero_at_every_rate() {
    for rate in [48000.0, 768_000.0] {
        let mut filter = low(Move::fixed(5000.0), Some(8.0), rate);
        filter.tick(1.0, 0.0, rate);
        let mut ticks = 0;
        while !filter.quiet() {
            let out = filter.tick(0.0, 0.0, rate);
            assert!(!out.is_subnormal(), "{out} at {rate} Hz");
            ticks += 1;
            assert!(
                f64::from(ticks) < rate,
                "the state never settles at {rate} Hz"
            );
        }
        for _ in 0..1000 {
            assert_eq!(filter.tick(0.0, 0.0, rate), 0.0);
        }
        let mut blocker = DcBlocker::new(rate);
        blocker.tick(1.0);
        let mut last = 1.0;
        for _ in 0..rate as usize {
            last = blocker.tick(0.0);
            assert!(!last.is_subnormal(), "{last} at {rate} Hz");
        }
        assert_eq!(last, 0.0, "{rate} Hz");
    }
}

#[test]
fn the_bands_top_is_an_eighth_order_butterworth_at_twenty_kilohertz() {
    for rate in [48000.0, 88200.0, 96000.0, 192_000.0] {
        // The Butterworth response, with the frequency warped as the bilinear transform
        // warps it: 1 / (1 + w^16).
        let ideal = |freq: f64| {
            let w = (PI * freq / rate).tan() / (PI * BAND_TOP / rate).tan();
            -decibels(1.0 + w.powi(16))
        };
        for freq in [1000.0, 12000.0, 18000.0, 20000.0, 22000.0] {
            let mut top = BandTop::new(rate).expect("the rate carries more than the band");
            let measured = gain(|x| top.tick(x), freq, rate);
            assert!(
                (measured - ideal(freq)).abs() < 0.01,
                "{freq} Hz at {rate}: {measured} dB, not {}",
                ideal(freq)
            );
        }
        // Flat where it matters, 3 dB down at the top, and steep above.
        let at = |freq: f64| {
            let mut top = BandTop::new(rate).expect("the rate carries more than the band");
            gain(|x| top.tick(x), freq, rate)
        };
        assert!(at(12000.0).abs() < 0.01);
        assert!((at(20000.0) + 3.0103).abs() < 0.01);
        if rate > 48000.0 {
            assert!(at(40000.0) < -45.0, "{} dB at 40 kHz", at(40000.0));
        }
    }
    // A device that carries the band or less loses nothing.
    for rate in [8000.0, 22050.0, 32000.0, 40000.0] {
        assert!(BandTop::new(rate).is_none(), "{rate}");
    }
}

#[test]
fn the_bands_top_has_its_knee_where_the_notes_say_at_each_rate() {
    // The table in `BandTop`'s notes, in dB down: the knee is sharper the nearer half the
    // rate is to it, so the rates part between 16 and 20 kHz, by up to 1.4 dB.
    let down = |rate: f64, freq: f64| {
        let mut top = BandTop::new(rate).expect("the rate carries more than the band");
        -gain(|x| top.tick(x), freq, rate)
    };
    let table = [
        (44100.0, [0.00, 0.00, 0.02, 6.30]),
        (48000.0, [0.00, 0.00, 0.10, 3.01]),
        (96000.0, [0.05, 0.45, 1.25, 3.01]),
        (192_000.0, [0.10, 0.67, 1.51, 3.01]),
    ];
    for (rate, wanted) in table {
        for (freq, wanted) in [16000.0, 18000.0, 19000.0, 20000.0].into_iter().zip(wanted) {
            let measured = down(rate, freq);
            assert!(
                (measured - wanted).abs() < 0.006,
                "{freq} Hz at {rate}: {measured:.3} dB down, not {wanted}"
            );
        }
    }
    // A 44.1 kHz device's corner is 0.45 of its rate, the highest corner a filter takes:
    // 3 dB down at 19 845 Hz.
    assert!((down(44100.0, TOP * 44100.0) - 3.0103).abs() < 0.01);
    // The odd case no device opens at: just above 40 kHz the corner is 0.45 of the rate too,
    // 18 kHz, where at 40 kHz there is no filter.
    assert!((down(40001.0, 18000.0) - 3.0).abs() < 0.01);
    assert!(BandTop::new(40000.0).is_none());
}

#[test]
fn the_bands_top_adds_little_to_a_peak() {
    // A low-pass can overshoot. The most this one makes of a signal within ±1 is the sum of
    // its impulse response's magnitudes: under 3.5 at every rate (the most at 44.1 kHz, where
    // the corner is nearest half the rate). (The mean's bound in the property tests leans on
    // this.)
    for rate in [44100.0, 48000.0, 96000.0, 192_000.0] {
        let mut top = BandTop::new(rate).expect("the rate carries more than the band");
        let mut reach = top.tick(1.0).abs();
        for _ in 0..4000 {
            reach += top.tick(0.0).abs();
        }
        assert!(reach > 1.0 && reach < 3.5, "{reach} at {rate}");
    }
}

#[test]
fn a_full_band_noise_is_as_loud_at_every_rate_that_carries_the_band() {
    // The reason for the band's top. White noise has the same power in every hertz at every
    // rate, so a 96 kHz device makes twice as much of it as a 48 kHz one, all of the surplus
    // above what is heard. Measured as it was made, the rendering must read the same.
    let mix = Loudness::DEFAULT;
    let noise = sound([steady(Wave::White, None, 1.0)]);
    let made = |rate: u32| {
        render(&noise, rate, 0, &mix)
            .expect("it renders")
            .loudness
            .lufs()
            .expect("it is heard")
    };
    let at_48 = made(48000);
    for rate in [44100, 88200, 96000, 192_000] {
        assert!(
            (made(rate) - at_48).abs() < 0.1,
            "{rate} Hz: {} LUFS, and {at_48} at 48 kHz",
            made(rate)
        );
    }
}

/// A steady sine of `freq` Hz through a voice muffled at `corner` (none: not muffled): its
/// held part's power.
fn muffled_power(freq: f64, corner: Option<f64>) -> f64 {
    let sound = sound([steady(Wave::Sine, Some(freq), 0.5)]);
    let mut voice = crate::Voice::new(&sound, 48000, 0).expect("a voice");
    if let Some(corner) = corner {
        voice = voice.muffled(corner).expect("a corner in range");
    }
    let mut out = vec![0.0; voice.samples()];
    voice.render(&mut out);
    let held: Vec<f64> = out[4800..24000].iter().map(|&s| f64::from(s)).collect();
    power_at(&held, 48000.0, freq)
}

#[test]
fn a_muffle_is_a_two_pole_low_pass_at_its_corner() {
    // The bilinear transform of the two-pole Butterworth: `1 / (1 + w⁴)` in power, `w` the
    // warped ratio to the corner. As it was well below the corner, 3 dB down at it, and 12 dB an
    // octave above (more near half the rate, where the transform bends the axis).
    let corner = 1200.0;
    let loss = |freq: f64| decibels(muffled_power(freq, Some(corner)) / muffled_power(freq, None));
    let warped = |freq: f64| (PI * freq / 48000.0).tan();
    for freq in [150.0, 600.0, 1200.0, 2400.0, 4800.0, 9600.0] {
        let w = warped(freq) / warped(corner);
        let expected = -decibels(1.0 + w.powi(4));
        assert!(
            (loss(freq) - expected).abs() < 0.1,
            "{freq} Hz: {} for {expected}",
            loss(freq)
        );
    }
    assert!(loss(150.0).abs() < 0.01, "{}", loss(150.0));
    assert!((loss(1200.0) + 3.01).abs() < 0.05, "{}", loss(1200.0));
    // A corner outside the range is refused, naming the field.
    let sound = sound([steady(Wave::Sine, Some(440.0), 0.1)]);
    let voice = crate::Voice::new(&sound, 48000, 0).expect("a voice");
    let refused = voice.muffled(10.0).expect_err("under 20 Hz");
    assert_eq!(refused.field, "muffle");
}
