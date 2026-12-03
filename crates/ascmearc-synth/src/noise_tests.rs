//! The noises against their definitions: the shift register's two periods, the slopes of pink
//! and brown at every rate, the levels, and a clocked noise's band-limited steps
//! (docs/design/audio.md §8.2).

use core::f64::consts::FRAC_1_SQRT_2;

use crate::noise::{
    Held, Lfsr, Noise, PINK_POWER, Rng, Shaper, TURN, brown_prototype, pink_prototype,
};
use crate::osc;
use crate::sound::Wave;
use crate::stats::band_power;
use crate::test_support::dry as render;
use crate::test_support::{decibels, held, rms, sound, steady};

const RATES: [f64; 8] = [
    8000.0, 16000.0, 22050.0, 32000.0, 44100.0, 48000.0, 96000.0, 192_000.0,
];

fn period(seed: u64, short: bool) -> u64 {
    let mut lfsr = Lfsr::new(seed, short);
    let start = lfsr.state();
    assert_ne!(start, 0, "the register is seeded non-zero");
    for step in 1..=40000 {
        lfsr.shift();
        assert_ne!(lfsr.state(), 0);
        if lfsr.state() == start {
            return step;
        }
    }
    panic!("the register never came round");
}

#[test]
fn the_register_is_32767_steps_long_and_93_in_short_mode() {
    for seed in [0, 1, 2, 92, 93, 12345, 32766, 32767, u64::MAX] {
        assert_eq!(period(seed, false), Lfsr::LONG_PERIOD, "seed {seed}");
        assert_eq!(period(seed, true), Lfsr::SHORT_PERIOD, "seed {seed}, short");
    }
}

#[test]
fn the_register_shifts_as_the_consoles_does() {
    // From the power-on state, 1: bit 0 feeds the top bit, then fourteen zeros come out.
    let mut lfsr = Lfsr::new(0, false);
    assert_eq!(lfsr.state(), 1);
    assert!(lfsr.bit());
    lfsr.shift();
    assert_eq!(lfsr.state(), 0x4000);
    lfsr.shift();
    assert_eq!(lfsr.state(), 0x2000);
    for _ in 0..12 {
        lfsr.shift();
    }
    // Bit 1 set, bit 0 clear: the feedback is 1 again.
    assert_eq!(lfsr.state(), 0x0002);
    lfsr.shift();
    assert_eq!(lfsr.state(), 0x4001);
    // Short mode taps bit 6 instead: 0x0040 feeds back, 0x0002 does not.
    let mut short = Lfsr::new(0, true);
    for _ in 0..9 {
        short.shift();
    }
    assert_eq!(short.state(), 0x0040);
    short.shift();
    assert_eq!(short.state(), 0x4020);
}

/// The frequencies a slope is checked at: 40 Hz to 16 kHz, or to 0.4 of a slower rate.
fn band(rate: f64) -> impl Iterator<Item = f64> {
    let top = 16000.0_f64.min(0.4 * rate);
    (0..=200).map(move |step| 40.0 * (top / 40.0).powf(f64::from(step) / 200.0))
}

#[test]
fn pink_falls_three_decibels_an_octave_at_every_rate() {
    for rate in RATES {
        let shaper = Shaper::pink(rate);
        for freq in band(rate) {
            // Against the line itself: 3.01 dB an octave is the power halving as the
            // frequency doubles, so power × frequency is a constant (the prototype's, at 1 kHz).
            let line = pink_prototype(1000.0) * 1000.0 / freq;
            let off = decibels(shaper.power(freq, rate) / line);
            assert!(
                off.abs() < 0.25,
                "pink at {rate}: {off:.3} dB off the line at {freq:.0} Hz"
            );
        }
    }
}

#[test]
fn brown_falls_six_decibels_an_octave_at_every_rate() {
    for rate in RATES {
        let shaper = Shaper::brown(rate);
        for freq in band(rate) {
            let line = brown_prototype(1000.0) * (1000.0 / freq) * (1000.0 / freq);
            let off = decibels(shaper.power(freq, rate) / line);
            assert!(
                off.abs() < 0.35,
                "brown at {rate}: {off:.3} dB off the line at {freq:.0} Hz"
            );
        }
    }
}

#[test]
fn the_shapers_pass_dc_whole() {
    for rate in RATES {
        assert!((Shaper::pink(rate).power(0.0, rate) - 1.0).abs() < 1e-9);
        assert!((Shaper::brown(rate).power(0.0, rate) - 1.0).abs() < 1e-9);
    }
}

#[test]
fn the_pink_prototypes_power_is_the_constant() {
    // The integral of the prototype's power gain over the reference band, by the midpoint
    // rule, over the reference rate.
    let steps = 2_000_000;
    let width = 24000.0 / f64::from(steps);
    let integral: f64 = (0..steps)
        .map(|step| pink_prototype((f64::from(step) + 0.5) * width) * width)
        .sum();
    assert!(
        (integral / 48000.0 / PINK_POWER - 1.0).abs() < 1e-6,
        "{}",
        integral / 48000.0
    );
}

/// A second of full-band noise at full, at `rate`, with `seed`.
fn noise(wave: Wave, rate: u32, seed: u64, hold: f64) -> Vec<f32> {
    let samples = render(&sound([steady(wave, None, hold)]), rate, seed).expect("it renders");
    held(&samples, rate, hold).to_vec()
}

#[test]
fn white_has_the_same_power_per_hertz_at_every_rate() {
    for rate in [22050, 44100, 48000, 96000, 192_000] {
        let samples = noise(Wave::White, rate, 7, 1.0);
        // A sine's power over 24 kHz: at 48 kHz the RMS is a sine's, at 96 kHz √2 times it.
        let expected = FRAC_1_SQRT_2 * (f64::from(rate) / 48000.0).sqrt();
        assert!(
            (rms(&samples) / expected - 1.0).abs() < 0.02,
            "{rate}: {}",
            rms(&samples)
        );
        // And so the band from 1 to 9 kHz holds the same power whatever the rate: a third of
        // a sine's.
        let share = band_power(&samples, rate, 1000.0, 9000.0);
        assert!(
            decibels(share * 3.0).abs() < 0.2,
            "{rate}: {:.3} dB",
            decibels(share * 3.0)
        );
    }
}

/// The mean power of `wave` over a few seeds, as a share of a sine's.
fn mean_power(wave: Wave, rate: u32) -> f64 {
    let seeds = 12_u32;
    let power = |seed| rms(&noise(wave, rate, u64::from(seed), 3.9)).powi(2) / 0.5;
    (0..seeds).map(power).sum::<f64>() / f64::from(seeds)
}

#[test]
fn pink_and_brown_are_as_loud_as_a_sine() {
    // The power of brown, and much of pink's, is in the lowest few hertz, where four seconds
    // hold few cycles: the measure wanders, so it is a mean over seeds, held to a decibel.
    for rate in [44100, 48000, 96000] {
        for wave in [Wave::Pink, Wave::Brown] {
            let off = decibels(mean_power(wave, rate));
            assert!(
                off.abs() < 1.0,
                "{wave:?} at {rate}: {off:.2} dB against a sine"
            );
        }
    }
}

#[test]
fn the_rendered_noises_slope_as_their_filters_say() {
    // Octave bands of the rendering itself. Pink holds the same power in every octave; brown
    // halves it (3 dB) from each octave to the next.
    for rate in [44100, 48000, 96000] {
        for (wave, fall) in [(Wave::Pink, 0.0), (Wave::Brown, 3.01)] {
            let samples = noise(wave, rate, 3, 3.9);
            let first = band_power(&samples, rate, 80.0, 160.0);
            for octave in 1..7 {
                let low = 80.0 * 2.0_f64.powi(octave);
                let power = band_power(&samples, rate, low, 2.0 * low);
                let off = decibels(power / first) + fall * f64::from(octave);
                assert!(
                    off.abs() < 1.0,
                    "{wave:?} at {rate}: {off:.2} dB off at {low} Hz"
                );
            }
        }
    }
}

#[test]
fn a_noise_starts_at_its_level() {
    // The filters are run in before the first sample: the first 30 ms of brown are as loud as
    // the rest, not the slow swell of a filter started from nothing.
    let seeds = 200_u32;
    let power = |seed| rms(&noise(Wave::Brown, 48000, u64::from(seed), 0.03)).powi(2) / 0.5;
    let power = (0..seeds).map(power).sum::<f64>() / f64::from(seeds);
    // 30 ms cannot hold the lows whole (a stretch's power about its own mean is less than the
    // power about zero), so it reads low, but nowhere near the 10 dB of a cold start.
    assert!(decibels(power).abs() < 2.0, "{:.2} dB", decibels(power));
}

#[test]
fn a_clocked_noise_and_the_register_are_as_loud_as_a_sine_at_every_clock() {
    for rate in [44100, 48000, 96000] {
        for clock in [200.0, 3000.0, 16000.0] {
            for wave in [Wave::White, Wave::Lfsr, Wave::LfsrShort] {
                let layer = steady(wave, Some(clock), 1.0);
                let samples = render(&sound([layer]), rate, 5).expect("it renders");
                let rms = rms(held(&samples, rate, 1.0));
                // The band limit takes what the steps hold above half the rate; the short
                // register's 93 steps are not evenly ones and zeros (its mean is not zero).
                assert!(
                    (decibels(rms * rms / 0.5)).abs() < 1.5,
                    "{wave:?} clocked at {clock} on {rate}: rms {rms}"
                );
            }
        }
    }
}

#[test]
fn a_held_values_steps_are_band_limited_as_a_pulses_edges() {
    // A clock at twice a pitch, handing out high and low in turn, is a square at that pitch:
    // the same samples as the pulse, corrections and all.
    let rate = 44100.0;
    let freq = 3100.0;
    let (step, tick) = (freq / rate, 2.0 * freq / rate);
    let mut held = Held::new(1.0, 0);
    let mut high = true;
    let mut phase = 0_u32;
    for index in 0..2000 {
        let value = held.sample(tick, 1.0, || {
            high = !high;
            if high { 1.0 } else { -1.0 }
        });
        let square = osc::pulse(f64::from(phase) / TURN, step, 0.5) / FRAC_1_SQRT_2;
        phase = phase.wrapping_add((step * TURN) as u32);
        // The first sample is the pulse's own start: an edge the clock does not have.
        if index > 0 {
            assert!(
                (value - square).abs() < 1e-4,
                "sample {index}: {value} against {square}"
            );
        }
    }
}

#[test]
fn a_clock_faster_than_the_device_ticks_once_a_sample() {
    let mut held = Held::new(0.0, 0);
    let mut ticks = 0;
    for _ in 0..1000 {
        held.sample(3.7, 1.0, || {
            ticks += 1;
            1.0
        });
    }
    // A turn less one part in 2³² a sample: every sample but the first ticks.
    assert_eq!(ticks, 999);
}

#[test]
fn layers_and_seeds_draw_different_noise() {
    let mut firsts = Vec::new();
    for seed in 0..8 {
        for layer in 0..8 {
            let mut noise = Noise::new(Wave::White, 48000.0, false, Rng::new(seed, layer));
            firsts.push(noise.next().to_bits());
        }
    }
    let count = firsts.len();
    firsts.sort_unstable();
    firsts.dedup();
    assert_eq!(firsts.len(), count);
}
