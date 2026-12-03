//! The orchestra's percussion (docs/design/synth-orchestra/percussion.md): the examples in
//! `percussion/percussion.toml` read, are accepted, render to the same bits at three rates, are the
//! same sounds at every rate, and the tuned metals ring at their written pitches.

use std::fmt::Write;

use ascmearc_synth::stats::{Stats, hash, power_spectrum};
use ascmearc_synth::{File, Limits, Loudness, Partial, Sound, render, validate};

const PERCUSSION: &str = include_str!("percussion/percussion.toml");

/// The rates the renderings are held at: the two a device opens at, and a fast one.
const RATES: [u32; 3] = [44100, 48000, 96000];

fn percussion() -> Vec<Sound> {
    toml::from_str::<File>(PERCUSSION)
        .expect("the percussion reads")
        .sounds
}

fn named(id: &str) -> Sound {
    percussion()
        .into_iter()
        .find(|sound| sound.id == id)
        .expect("the sound is there")
}

/// The frequency of key `key` in equal temperament at A4 = 440 Hz.
fn equal(key: i32) -> f64 {
    440.0 * libm::pow(2.0, f64::from(key - 69) / 12.0)
}

#[test]
fn the_percussion_reads_and_is_accepted() {
    let sounds = percussion();
    let ids: Vec<&str> = sounds.iter().map(|sound| sound.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "cymbal_crash",
            "tam_tam",
            "triangle_roll",
            "anvil",
            "nibelheim_anvils",
            "timpani",
            "bass_drum",
            "glockenspiel",
            "church_bell",
        ]
    );
    for sound in &sounds {
        assert_eq!(validate(sound, &Limits::CEILING), Ok(()), "{}", sound.id);
    }
    // A partial as written: what is left out is the default.
    let cymbal = &sounds[0].layers[0];
    assert_eq!(cymbal.partials.len(), 8);
    assert_eq!(cymbal.partials[0], Partial::new(1.0, 3.5));
    let bloom = sounds[1].layers[0].partials[3];
    let wanted = Partial {
        ratio: 2.61,
        level: -2.0,
        attack: 0.15,
        decay: Some(6.0),
    };
    assert_eq!(bloom, wanted);
    // The bass drum is the vocabulary as it was.
    assert!(
        named("bass_drum")
            .layers
            .iter()
            .all(|l| l.partials.is_empty())
    );
}

#[test]
fn a_partial_that_is_not_the_vocabulary_is_refused() {
    let text = "[[sound]]\nid = \"x\"\n[[sound.layer]]\nwave = \
                \"sine\"\nfreq = 440\npartials = [{ ratio = 2, ring = 3 }]\n";
    let message = toml::from_str::<File>(text)
        .expect_err("refused")
        .to_string();
    assert!(message.contains("unknown field `ring`"), "{message}");
    let text = "[[sound]]\nid = \"x\"\n[[sound.layer]]\nwave = \
                \"sine\"\nfreq = 440\npartials = [{ level = -3 }]\n";
    let message = toml::from_str::<File>(text)
        .expect_err("refused")
        .to_string();
    assert!(message.contains("missing field `ratio`"), "{message}");
}

#[test]
fn the_percussion_renders_to_the_same_bits_at_three_rates() {
    let mix = Loudness::DEFAULT;
    let mut report = String::new();
    for sound in percussion() {
        for rate in RATES {
            let rendering = render(&sound, rate, 0, &mix).expect("the sound renders");
            let stats = Stats::of(&rendering.samples, rate, mix.window_for(sound.length()));
            writeln!(
                report,
                "{} at {rate}: {:016x}\n    {stats}",
                sound.id,
                hash(&rendering.samples)
            )
            .expect("writing to a String");
        }
    }
    insta::assert_snapshot!(report);
}

#[test]
fn the_metals_are_the_same_sounds_at_every_rate() {
    // The banks alone: a noise is another draw at another rate (`rate_tests.rs`). The loudness
    // the layers made, and the brightness, against 48 kHz's: 0.2 dB and 2 % (§8.2), and for a
    // bank of squares on a device slower than 48 kHz the half decibel and 8 % every stepped
    // wave is allowed there (`rate_tests.rs`, `osc.rs`).
    let mix = Loudness::DEFAULT;
    for mut sound in percussion() {
        sound.layers.retain(|layer| !layer.partials.is_empty());
        if sound.layers.is_empty() {
            continue;
        }
        let stepped = sound
            .layers
            .iter()
            .any(|layer| !matches!(layer.wave, ascmearc_synth::Wave::Sine));
        let at = |rate: u32| {
            let rendering = render(&sound, rate, 0, &mix).expect("the sound renders");
            let stats = Stats::of(&rendering.samples, rate, mix.window_for(sound.length()));
            (
                rendering.loudness.lufs().expect("it is heard"),
                stats.centroid,
            )
        };
        let (made, centroid) = at(48000);
        for rate in [44100, 88200, 96000, 192_000] {
            let (other_made, other_centroid) = at(rate);
            let (level, slack) = if stepped && rate < 48000 {
                (0.6, 0.08)
            } else {
                (0.2, 0.02)
            };
            let id = &sound.id;
            assert!(
                (other_made - made).abs() < level,
                "{id} at {rate}: made at {other_made:.3} LUFS, not {made:.3}"
            );
            assert!(
                (other_centroid / centroid - 1.0).abs() < slack,
                "{id} at {rate}: centroid {other_centroid:.0} Hz, not {centroid:.0}"
            );
        }
    }
}

#[test]
fn the_nibelheim_anvils_are_in_f_in_three_octaves() {
    let anvils = named("nibelheim_anvils");
    assert_eq!(anvils.layers.len(), 8);
    for (index, layer) in anvils.layers.iter().enumerate() {
        let freq = layer.freq.expect("a pitch").from;
        // F4, F5, or F6, to a hundredth of a cent.
        let nearest = [65, 77, 89]
            .into_iter()
            .map(|key| 1200.0 * libm::log2(freq / equal(key)))
            .fold(f64::INFINITY, |best, cents| {
                if cents.abs() < best.abs() {
                    cents
                } else {
                    best
                }
            });
        assert!(
            nearest.abs() < 0.01,
            "stroke {index}: {freq} Hz is {nearest} cents off F"
        );
        assert_eq!(
            layer.partials[0].ratio, 1.0,
            "stroke {index} rings at its F"
        );
    }
    let anvil = named("anvil");
    assert!((anvil.layers[0].freq.expect("a pitch").from - equal(77)).abs() < 1e-3);
}

/// The frequency of the strongest bin within 3 % of `near`, refined by a parabola through it
/// and its neighbours, in a spectrum of `size` padded samples at `rate`.
fn peak(spectrum: &[f64], rate: u32, near: f64) -> f64 {
    let bin_hz = f64::from(rate) / (2.0 * (spectrum.len() - 1) as f64);
    let low = (near * 0.97 / bin_hz) as usize;
    let high = (near * 1.03 / bin_hz) as usize;
    let best = (low..=high)
        .max_by(|&a, &b| spectrum[a].total_cmp(&spectrum[b]))
        .expect("a bin");
    let (a, b, c) = (spectrum[best - 1], spectrum[best], spectrum[best + 1]);
    let shift = 0.5 * (a - c) / (a - 2.0 * b + c);
    (best as f64 + shift) * bin_hz
}

#[test]
fn the_tuned_metals_ring_at_their_partials() {
    // The anvil and the glockenspiel, rendered: each partial is where its ratio puts it, to a
    // tenth of a percent, at every rate.
    for id in ["anvil", "glockenspiel"] {
        let mut sound = named(id);
        sound.layers.truncate(1);
        let layer = &sound.layers[0];
        let pitch = layer.freq.expect("a pitch").from;
        for rate in RATES {
            let rendering = render(&sound, rate, 0, &Loudness::DEFAULT).expect("it renders");
            let spectrum = power_spectrum(&rendering.samples);
            for partial in &layer.partials {
                let wanted = pitch * partial.ratio;
                let found = peak(&spectrum, rate, wanted);
                assert!(
                    (found / wanted - 1.0).abs() < 1e-3,
                    "{id} at {rate}: the partial at {} rings at {found:.2} Hz, not {wanted:.2}",
                    partial.ratio
                );
            }
        }
    }
}
