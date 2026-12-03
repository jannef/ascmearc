//! The device's rate changes how finely a sound is drawn and nothing else
//! (docs/design/audio.md §4.1, §8.2): the same length to a sample-period, the same loudness,
//! the same brightness, the same pitch at every moment.

use crate::loudness::Loudness;
use crate::sound::{Layer, Move, Sound, Wave};
use crate::stats::{HEARD, Stats, band_power};
use crate::test_support::dry as render;
use crate::test_support::{decibels, held, hit, patches, sound, steady, voiced};
use crate::voice::{TAIL, samples};

const RATES: [u32; 3] = [44100, 48000, 96000];

/// The rates a device opens at that carry the whole band, but 48 kHz, which they are held to.
const OTHER_RATES: [u32; 4] = [44100, 88200, 96000, 192_000];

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
        for rate in [44100, 48000, 96000, 192_000] {
            let (other_power, other_centroid) = measure(rate);
            // A step's correction spans one sample of a 48 kHz device at that rate and above
            // (`osc.rs`), and a sample below it: a wave with steps is a little duller on a
            // slower device, its top rolled off as sinc²(f / rate) rather than sinc²(f /
            // 48 000), 1 dB more at 16 kHz on a 44.1 kHz one. A thin pulse, whose power is
            // mostly up there, shows it most: half a decibel. Every other wave, and every wave
            // on a faster device, is held to 0.2 dB and 2 %.
            let stepped = sound
                .layers
                .iter()
                .any(|layer| matches!(layer.wave, Wave::Saw | Wave::Pulse));
            let (level, slack) = if stepped && rate < 48000 {
                (0.6, 0.08)
            } else {
                (0.2, 0.02)
            };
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
fn a_clocked_noise_is_the_same_wave_at_every_faster_rate() {
    // A clocked noise draws one value a tick, at the same moments at every rate, so it is one
    // stepped wave; its steps are smoothed over the same time (`osc.rs`), so a faster device
    // draws the same wave more finely. Under a high-pass, where its steps are most of what is
    // left, it was 9 % brighter at 96 kHz than at 48 kHz when the smoothing spanned a sample.
    // What is left is what a device folds back: a smoothed step is still 8 dB down at 24 kHz,
    // which a 48 kHz device folds into the band and a faster one carries and cuts. The busy
    // shift register at 3 kHz shows it most: 2.4 % brighter on every faster device.
    for (wave, clock) in [(Wave::White, 220.0), (Wave::Lfsr, 3000.0)] {
        let layer = Layer {
            highpass: Some(Move::fixed(2500.0)),
            ..steady(wave, Some(clock), 1.0)
        };
        let sound = sound([layer]);
        let measure = |rate| {
            let samples = render(&sound, rate, 5).expect("it renders");
            let power =
                band_power(&samples, rate, 0.0, HEARD) * samples.len() as f64 / f64::from(rate);
            (power, Stats::of(&samples, rate, 0.4).centroid)
        };
        let (power, centroid) = measure(48000);
        for rate in [44100, 88200, 96000, 192_000] {
            let (other_power, other_centroid) = measure(rate);
            let off = decibels(other_power / power);
            assert!(off.abs() < 0.2, "{wave:?} at {rate}: {off:.3} dB");
            assert!(
                (other_centroid / centroid - 1.0).abs() < 0.03,
                "{wave:?} at {rate}: centroid {other_centroid:.0} Hz against {centroid:.0} Hz"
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

/// What a finished rendering of `sound` says at `rate`: how loud its layers made it, in LUFS
/// (§4.6: the number its levelling goes by, so a layer that reads louder at one rate is turned
/// down there), and its power in each of `bands` (Hz) before it was levelled, in dB.
fn made<const N: usize>(sound: &Sound, rate: u32, bands: [(f64, f64); N]) -> (f64, [f64; N]) {
    let rendering = crate::voice::render(sound, rate, 0, &Loudness::DEFAULT).expect("it renders");
    let scale = rendering.scale * rendering.scale;
    let power = |(low, high)| decibels(band_power(&rendering.samples, rate, low, high) / scale);
    (
        rendering.loudness.lufs().expect("it is heard"),
        bands.map(power),
    )
}

/// Under 8 kHz is a crushed noise itself; above it, more and more, what the hold folds over.
const BODY: (f64, f64) = (20.0, 8000.0);
const UPPER: (f64, f64) = (8000.0, 16000.0);
const TOP: (f64, f64) = (16000.0, 20000.0);

/// `layer` through a `crush_rate` of 9 kHz, the design's (§9.2).
fn crushed(layer: Layer) -> Layer {
    Layer {
        crush_rate: Some(Move::fixed(9000.0)),
        ..layer
    }
}

#[test]
fn a_crushed_full_band_noise_is_as_loud_at_every_rate_that_carries_the_band() {
    // A full-band noise is larger on a faster device, by what it has above the band. A hold
    // takes whatever value is there, so its output's power is its input's, the part nobody
    // hears included: a crushed white noise was 2.5 dB louder at 88.2 kHz than at 48 kHz,
    // 2.9 dB at 96 kHz, and 5.9 dB at 192 kHz (and 0.3 dB quieter at 44.1 kHz). With the band's
    // top taken off before the hold, it is the same noise everywhere. Held to 0.3 dB: each
    // rate is another draw.
    let noises = [
        ("white", steady(Wave::White, None, 2.0)),
        ("pink", steady(Wave::Pink, None, 2.0)),
        // The noise of the design's `hit` (§9.2), held steady to be measured.
        (
            "the hit's crack",
            Layer {
                highpass: Some(Move::fixed(400.0)),
                ..steady(Wave::White, None, 2.0)
            },
        ),
    ];
    for (name, layer) in noises {
        let sound = sound([crushed(layer)]);
        let bands = [BODY, UPPER, TOP];
        let (loudness, [body, upper, top]) = made(&sound, 48000, bands);
        for rate in OTHER_RATES {
            let (other_loudness, [other_body, other_upper, other_top]) = made(&sound, rate, bands);
            let (off, body_off) = (other_loudness - loudness, other_body - body);
            assert!(
                off.abs() < 0.3 && body_off.abs() < 0.3,
                "{name} at {rate}: {off:+.2} LU as made and {body_off:+.2} dB under 8 kHz \
                 against 48 kHz"
            );
            // What still follows the rate is the hold's fold-over (§4.5): a hold makes new
            // sound above half the rate, which a slower device folds back and a faster one
            // carries, to have it taken off by the sound's low-pass. It is the top of the
            // band, some 20 dB under the layer: up to 1 dB less between 8 and 16 kHz on a
            // faster device, and 3 to 6 dB less above 16 kHz.
            let (upper_off, top_off) = (other_upper - upper, other_top - top);
            assert!(
                upper_off.abs() < 1.2,
                "{name} at {rate}: {upper_off:+.2} dB between 8 and 16 kHz"
            );
            if rate > 48000 {
                assert!(
                    (-7.0..-2.5).contains(&top_off),
                    "{name} at {rate}: {top_off:+.2} dB above 16 kHz"
                );
            }
        }
    }
}

#[test]
fn a_crushed_and_driven_full_band_noise_is_as_loud_at_every_rate_that_carries_the_band() {
    // The drive after a hold is given the hold's steps, whose size was the surplus's too: the
    // two together read 0.7 dB louder at 96 kHz than at 48 kHz and 1.1 dB at 192 kHz (less
    // than the hold alone: a curve flattens what is pushed into it).
    let layer = Layer {
        drive: Some(6.0),
        ..crushed(steady(Wave::White, None, 2.0))
    };
    let sound = sound([layer]);
    let (loudness, [body]) = made(&sound, 48000, [BODY]);
    for rate in OTHER_RATES {
        let (other_loudness, [other_body]) = made(&sound, rate, [BODY]);
        let (off, body_off) = (other_loudness - loudness, other_body - body);
        assert!(
            off.abs() < 0.3 && body_off.abs() < 0.3,
            "at {rate}: {off:+.2} LU as made and {body_off:+.2} dB under 8 kHz against 48 kHz"
        );
    }
}

#[test]
fn a_driven_full_band_noise_is_given_the_same_noise_at_every_rate() {
    // A curve gives way by how large its input is, so the surplus of a faster device was
    // pushed into the knee with the rest: a white noise driven by 12 dB lost 2.8 dB under
    // 2 kHz at 96 kHz against 48 kHz, and 5.6 dB at 192 kHz. With the band's top taken off
    // first, the curve is given the same noise at every rate.
    //
    // And the stage itself is the same at every rate: its mean spans 1/48 000 s, not a sample
    // (the notes of `rough.rs`). When it spanned a sample, a faster device kept 1 to 2 dB more
    // between 8 and 16 kHz and read up to 1.2 dB louder for it, and a slower one 0.1 to 1.1 dB
    // more under 2 kHz. Now each is within 0.3 dB of 48 kHz (a noise is another draw at
    // another rate: what is left is mostly the draw's).
    let (low, top) = ((100.0, 2000.0), (8000.0, 16000.0));
    for (wave, drive) in [(Wave::White, 6.0), (Wave::White, 12.0), (Wave::Pink, 12.0)] {
        let layer = Layer {
            drive: Some(drive),
            ..steady(wave, None, 2.0)
        };
        let sound = sound([layer]);
        let (loudness, [lows, tops]) = made(&sound, 48000, [low, top]);
        for rate in OTHER_RATES {
            let (other_loudness, [other_lows, other_tops]) = made(&sound, rate, [low, top]);
            let off = other_loudness - loudness;
            let lows_off = other_lows - lows;
            let tops_off = other_tops - tops;
            assert!(
                off.abs() < 0.3 && lows_off.abs() < 0.3 && tops_off.abs() < 0.3,
                "{wave:?} driven {drive} dB at {rate}: {off:+.2} LU as made, {lows_off:+.2} dB \
                 under 2 kHz, and {tops_off:+.2} dB between 8 and 16 kHz against 48 kHz"
            );
        }
    }
}

#[test]
fn a_full_band_noise_rounded_to_bits_needs_no_band_limit_first() {
    // `crush_bits` adds an error of the same size whatever it rounds, so the surplus of a
    // faster device does it no harm: the same noise within 0.2 dB at 4 bits. What follows the
    // rate is the error's own spread: a hiss over all the device carries, so less of it is
    // heard on a faster one. At one bit, where the hiss is a seventh of the whole, that is
    // 0.8 dB at 192 kHz.
    for (bits, held_to) in [(4, 0.2), (1, 1.0)] {
        let layer = Layer {
            crush_bits: Some(bits),
            ..steady(Wave::White, None, 2.0)
        };
        let sound = sound([layer]);
        let (loudness, []) = made(&sound, 48000, []);
        for rate in OTHER_RATES {
            let off = made(&sound, rate, []).0 - loudness;
            assert!(
                off.abs() < held_to,
                "{bits} bits at {rate}: {off:+.2} LU as made against 48 kHz"
            );
        }
    }
}

/// The energy of what a voice makes of `layer` alone with `seed`'s noise: its squares, added,
/// over the rate.
fn energy(layer: &Layer, rate: u32, seed: u64) -> f64 {
    let samples = voiced(&sound([layer.clone()]), rate, seed);
    let squares: f64 = samples
        .iter()
        .map(|&sample| f64::from(sample) * f64::from(sample))
        .sum();
    squares / f64::from(rate)
}

#[test]
fn the_designs_hit_keeps_its_balance_at_every_rate_that_carries_the_band() {
    // The fault as a sound has it: the crack against the thock. The crack is 45 ms of noise,
    // another draw at each rate and each seed, so its energy is the mean over many seeds.
    // It was 3.0 dB louder against the thock at 96 kHz than at 48 kHz, and 6.1 dB at 192 kHz.
    const SEEDS: u64 = 128;
    let [crack, thock] = hit();
    let balance = |rate: u32| {
        let cracks: f64 = (0..SEEDS).map(|seed| energy(&crack, rate, seed)).sum();
        decibels(cracks / SEEDS as f64 / energy(&thock, rate, 0))
    };
    let at_48 = balance(48000);
    for rate in OTHER_RATES {
        let off = balance(rate) - at_48;
        assert!(
            off.abs() < 0.4,
            "at {rate} the crack is {off:+.2} dB against the thock, and against 48 kHz"
        );
    }
}
