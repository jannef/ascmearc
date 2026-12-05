//! The noises against their definitions: the shift register's two periods, the slopes of pink
//! and brown at every rate, the levels, and a clocked noise's band-limited steps
//! (docs/design/audio.md §8.2). Each is held to its formula; what a rendering of a random noise
//! measures (its level, its octaves, its start) is the balance probes' (`noise_*`,
//! docs/dev/balance.md; #2931).

use core::f64::consts::FRAC_1_SQRT_2;

use crate::noise::{
    Held, Lfsr, Noise, PINK_POWER, Rng, Shaper, TURN, brown_prototype, pink_prototype,
};

use crate::osc;
use crate::sound::Wave;
use crate::test_support::decibels;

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

/// What a noise's values are its draws ([`Rng::unit`], uniform in −1 to 1) multiplied by: the
/// same every value, for `wave` unshaped on a device at `rate`.
fn scale(wave: Wave, rate: f64, clocked: bool) -> f64 {
    let mut noise = Noise::new(wave, rate, clocked, Rng::new(7, 0));
    // The register's seed is the generator's first draw.
    let mut draws = Rng::new(7, 0);
    draws.unit();
    let scales: Vec<f64> = (0..100).map(|_| noise.next() / draws.unit()).collect();
    for scale in &scales {
        assert!((scale / scales[0] - 1.0).abs() < 1e-12, "{scales:?}");
    }
    scales[0]
}

/// A uniform draw's power is a third; times the scale squared it is a sine's (one half)
/// spread over the reference band, 24 kHz: the same power in every hertz at every rate.
#[test]
fn a_full_band_white_has_a_sines_power_over_24_khz_in_every_hertz_at_every_rate() {
    for rate in RATES {
        let power = scale(Wave::White, rate, false).powi(2) / 3.0;
        let per_hertz = power / (rate / 2.0);
        assert!(
            (per_hertz / (0.5 / 24000.0) - 1.0).abs() < 1e-12,
            "{rate}: {per_hertz}"
        );
    }
}

/// A clocked white's band is its clock's, not the device's: its values have a sine's power.
#[test]
fn a_clocked_white_has_a_sines_power_at_every_rate() {
    for rate in RATES {
        let power = scale(Wave::White, rate, true).powi(2) / 3.0;
        assert!((power / 0.5 - 1.0).abs() < 1e-12, "{rate}: {power}");
    }
}

/// The register's values are a square's, of a sine's power: ±1/√2.
#[test]
fn the_registers_values_have_a_sines_power() {
    for wave in [Wave::Lfsr, Wave::LfsrShort] {
        let mut noise = Noise::new(wave, 48000.0, true, Rng::new(5, 0));
        for _ in 0..1000 {
            let value = noise.next();
            assert!((value * value - 0.5).abs() < 1e-15, "{wave:?}: {value}");
        }
    }
}

/// The power gain of `power`, a filter's at a frequency, over 0 to `top` Hz: by the midpoint
/// rule, in steps of a tenth of a hertz at the most.
fn integral(top: f64, power: impl Fn(f64) -> f64) -> f64 {
    let steps = (top * 10.0) as u32;
    let width = top / f64::from(steps);
    (0..steps)
        .map(|step| power((f64::from(step) + 0.5) * width) * width)
        .sum()
}

/// A shaped noise is white through its shaper, scaled to a sine's power for the prototype's
/// power over the reference band: so the shaper at every rate carries what the prototype does,
/// within half a decibel (pink's octave above 24 kHz on a fast device is the most of it).
#[test]
fn the_shapers_carry_their_prototypes_power_at_every_rate() {
    let pink = integral(24000.0, pink_prototype);
    let brown = integral(24000.0, brown_prototype);
    for rate in [44100.0, 48000.0, 96000.0] {
        let shapers = [
            ("pink", Shaper::pink(rate), pink),
            ("brown", Shaper::brown(rate), brown),
        ];
        for (name, shaper, prototype) in shapers {
            let carried = integral(rate / 2.0, |freq| shaper.power(freq, rate));
            let off = decibels(carried / prototype);
            assert!(off.abs() < 0.5, "{name} at {rate}: {off:.3} dB");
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
