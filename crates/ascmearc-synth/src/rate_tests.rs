//! The device's rate changes how finely a sound is drawn and nothing else
//! (docs/design/audio.md §4.1, §8.2): the same length to a sample-period, the same loudness,
//! the same brightness, the same pitch at every moment.

use crate::sound::{Layer, Move, Wave};
use crate::stats::{HEARD, Stats, band_power};
use crate::test_support::dry as render;
use crate::test_support::{decibels, held, patches, sound, steady};
use crate::voice::{TAIL, samples};

const RATES: [u32; 3] = [44100, 48000, 96000];

#[test]
fn a_renderings_length_is_the_sounds_and_the_tail_to_the_sample() {
    for (name, sound) in patches() {
        for rate in [8000, 11025, 44100, 48000, 96000, 192_000] {
            let count = samples(&sound, rate);
            assert_eq!(render(&sound, rate, 0).expect("it renders").len(), count);
            let seconds = count as f64 / f64::from(rate);
            let wanted = sound.length() + TAIL;
            assert!(
                seconds >= wanted && seconds - wanted < 1.0 / f64::from(rate),
                "{name} at {rate}: {seconds} s for {wanted} s"
            );
        }
    }
}

#[test]
fn the_plain_waves_are_as_loud_and_as_bright_at_every_rate() {
    for (name, sound) in patches() {
        // A noise is another draw at another rate: its measures wander with the draw, and are
        // held by `noise_tests.rs` to their definitions instead.
        if sound.layers.iter().any(|layer| !layer.wave.pitched()) {
            continue;
        }
        let measure = |rate| {
            let samples = render(&sound, rate, 0).expect("it renders");
            // The power of what is heard, in absolute terms: the mean square times the length.
            let power =
                band_power(&samples, rate, 0.0, HEARD) * samples.len() as f64 / f64::from(rate);
            (power, Stats::of(&samples, rate, 0.4).centroid)
        };
        let (power, centroid) = measure(48000);
        for rate in RATES {
            let (other_power, other_centroid) = measure(rate);
            // A wave with steps is a little duller on a slower device: the two-sample
            // correction rolls the top of the band off as sinc²(f / rate), 6 dB at 20 kHz on
            // a 44.1 kHz device and 1.3 dB on a 96 kHz one. A thin pulse, whose power is
            // mostly up there, shows it most: half a decibel. Every other wave is held to
            // 0.2 dB and 2 %.
            let stepped = sound
                .layers
                .iter()
                .any(|layer| matches!(layer.wave, Wave::Saw | Wave::Pulse));
            let (level, slack) = if stepped { (0.6, 0.08) } else { (0.2, 0.02) };
            let off = decibels(other_power / power);
            assert!(
                off.abs() < level,
                "{name} at {rate}: {off:.3} dB against 48 kHz"
            );
            let ratio = other_centroid / centroid;
            assert!(
                (ratio - 1.0).abs() < slack,
                "{name} at {rate}: centroid {other_centroid:.0} Hz against {centroid:.0} Hz"
            );
        }
    }
}

#[test]
fn white_noise_is_as_loud_below_20_khz_at_every_rate() {
    let sound = sound([steady(Wave::White, None, 1.0)]);
    let measure = |rate| {
        let samples = render(&sound, rate, 11).expect("it renders");
        let part = held(&samples, rate, 1.0);
        (
            band_power(part, rate, 20.0, HEARD),
            Stats::of(part, rate, 0.4).centroid,
        )
    };
    let (power, centroid) = measure(48000);
    for rate in RATES {
        let (other_power, other_centroid) = measure(rate);
        assert!(
            decibels(other_power / power).abs() < 0.2,
            "{rate}: {other_power} vs {power}"
        );
        assert!(
            (other_centroid / centroid - 1.0).abs() < 0.02,
            "{rate}: {other_centroid}"
        );
    }
}

/// How many times the samples cross zero upwards.
fn cycles(samples: &[f32]) -> usize {
    samples
        .windows(2)
        .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
        .count()
}

#[test]
fn a_pitch_is_its_number_at_every_rate() {
    for rate in [8000, 22050, 44100, 48000, 96000, 192_000] {
        for wave in [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Pulse] {
            for freq in [55.0, 440.0, 1000.3, 3100.0] {
                let samples =
                    render(&sound([steady(wave, Some(freq), 2.0)]), rate, 0).expect("it renders");
                let counted = cycles(held(&samples, rate, 2.0)) as f64 / 2.0;
                assert!(
                    (counted - freq).abs() <= 1.0,
                    "{wave:?} of {freq} Hz at {rate}: {counted} cycles a second"
                );
            }
        }
    }
}

#[test]
fn a_slide_is_at_the_same_pitch_at_the_same_moment_at_every_rate() {
    // An octave down over a second: the cycles in each tenth of it are the integral of the
    // pitch there, whatever the rate.
    let layer = Layer {
        freq: Some(Move::new(2000.0, 1000.0)),
        attack: 0.001,
        hold: 1.0,
        decay: 0.002,
        ..Layer::new(Wave::Sine)
    };
    let sound = sound([layer]);
    for rate in RATES {
        let samples = render(&sound, rate, 0).expect("it renders");
        for tenth in 0..10 {
            let (from, to) = (f64::from(tenth) / 10.0, f64::from(tenth + 1) / 10.0);
            let part = &samples[(from * f64::from(rate)) as usize..(to * f64::from(rate)) as usize];
            // ∫ 2000 · 2^(−t / T) dt over the tenth, T the layer's 1.003 s.
            let length = 1.003;
            let turns = |t: f64| -2000.0 * length / 2.0_f64.ln() * 2.0_f64.powf(-t / length);
            let expected = turns(to) - turns(from);
            let counted = cycles(part) as f64;
            assert!(
                (counted - expected).abs() <= 1.5,
                "at {rate}, tenth {tenth}: {counted} cycles for {expected:.1}"
            );
        }
    }
}

#[test]
fn a_wave_above_what_the_rate_carries_is_silent_not_folded() {
    // 7 kHz on an 8 kHz device is past half the rate; 3.5 kHz is in the fade (0.4375 of it).
    for wave in [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Pulse] {
        let silent = render(&sound([steady(wave, Some(7000.0), 0.1)]), 8000, 0).expect("renders");
        assert!(silent.iter().all(|&sample| sample == 0.0), "{wave:?}");
        let faded = render(&sound([steady(wave, Some(3500.0), 0.1)]), 8000, 0).expect("renders");
        let full = render(&sound([steady(wave, Some(3100.0), 0.1)]), 8000, 0).expect("renders");
        let (faded, full) = (
            Stats::of(&faded, 8000, 0.4).rms,
            Stats::of(&full, 8000, 0.4).rms,
        );
        assert!(
            faded > 0.0 && faded < 0.5 * full,
            "{wave:?}: {faded} against {full}"
        );
    }
}
