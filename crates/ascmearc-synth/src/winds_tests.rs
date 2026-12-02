//! The brass and woodwinds (docs/design/synth-orchestra/brass-winds.md): a low-pass that
//! follows the dynamic, the scoop, the breath, and the formants, each held to its definition,
//! the same at every rate, and the demonstration patches held by their hashes at three rates.

use std::fmt::Write;

use crate::brass::{self, Bright};
use crate::breath::BreathVoice;
use crate::check::{Problem, validate, validate_patch};
use crate::formant::Formants;
use crate::loudness::Loudness;
use crate::noise::Rng;
use crate::player::{Param, Patch, Player, Ramp, Setup, Start, Tables};
use crate::sound::{
    Breath, Category, Formant, Layer, Limits, MAX_FORMANTS, Move, Onset, PatchLimits, Scoop, Sound,
    Vibrato, Wave,
};
use crate::stats::{Stats, band_power, hash};
use crate::test_support::{decibels, power_at, sound};
use crate::voice::render;

/// The tables as plain lists.
#[derive(Default)]
struct Lists {
    ramps: Vec<Ramp>,
}

impl Tables for Lists {
    fn ramp(&self, index: u32) -> Ramp {
        self.ramps[index as usize]
    }

    fn curve(&self, _: u32) -> Ramp {
        unreachable!("no channel curves here")
    }
}

fn patch(id: &str, root: u8, layers: Vec<Layer>) -> Sound {
    let mut sound = Sound::new(id, Category::Music, layers);
    sound.root = Some(root);
    sound.spatial = false;
    sound
}

fn formant(freq: f64, gain: f64, q: f64) -> Option<Formant> {
    Some(Formant { freq, gain, q })
}

/// A French horn, written at A3 for its loudest note: a saw through a low-pass that darkens
/// 0.07 octaves a decibel, a lip's scoop up onto the note, a breathy onset, and the bell's
/// warmth.
pub(crate) fn horn() -> Sound {
    patch(
        "horn",
        57,
        vec![Layer {
            freq: Some(Move::fixed(220.0)),
            attack: 0.06,
            decay: 0.25,
            lowpass: Some(Move::fixed(2400.0)),
            resonance: Some(1.1),
            bright: Some(0.07),
            scoop: Some(Scoop {
                semitones: -0.7,
                over: 0.05,
            }),
            breath: Some(Breath {
                level: -40.0,
                centre: 1500.0,
                q: Some(0.7),
                onset: Some(Onset {
                    level: -14.0,
                    fall: 0.05,
                }),
            }),
            formants: [formant(450.0, 4.0, 1.5), None, None],
            vibrato: Some(Vibrato {
                depth: 0.05,
                rate: 5.0,
                after: 0.4,
            }),
            ..Layer::new(Wave::Saw)
        }],
    )
}

/// An oboe at A4: a saw through the double reed's two nasal peaks and a dip below them, with
/// a reed's hiss.
pub(crate) fn oboe() -> Sound {
    patch(
        "oboe",
        69,
        vec![Layer {
            freq: Some(Move::fixed(440.0)),
            attack: 0.03,
            decay: 0.12,
            lowpass: Some(Move::fixed(6000.0)),
            formants: [
                formant(1100.0, 10.0, 5.0),
                formant(2900.0, 7.0, 6.0),
                formant(350.0, -6.0, 1.0),
            ],
            breath: Some(Breath {
                level: -36.0,
                centre: 3000.0,
                q: None,
                onset: None,
            }),
            vibrato: Some(Vibrato {
                depth: 0.12,
                rate: 5.2,
                after: 0.3,
            }),
            ..Layer::new(Wave::Saw)
        }],
    )
}

/// A flute at A5: a sine and a quiet triangle, and the air across the embouchure, with a
/// chiff at the onset.
pub(crate) fn flute() -> Sound {
    patch(
        "flute",
        81,
        vec![
            Layer {
                freq: Some(Move::fixed(880.0)),
                attack: 0.05,
                decay: 0.15,
                breath: Some(Breath {
                    level: -22.0,
                    centre: 2500.0,
                    q: Some(0.6),
                    onset: Some(Onset {
                        level: -10.0,
                        fall: 0.06,
                    }),
                }),
                vibrato: Some(Vibrato {
                    depth: 0.15,
                    rate: 5.0,
                    after: 0.25,
                }),
                ..Layer::new(Wave::Sine)
            },
            Layer {
                freq: Some(Move::fixed(880.0)),
                attack: 0.05,
                decay: 0.15,
                level: -14.0,
                ..Layer::new(Wave::Triangle)
            },
        ],
    )
}

/// A player of `patches`, each at level 0.
fn player(patches: &[Sound], rate: u32) -> Player {
    let setup = Setup {
        patches: (patches.iter())
            .map(|sound| Patch {
                sound: sound.clone(),
                level: 0.0,
            })
            .collect(),
        voices: 4,
        steal_fade: 0.008,
        players: crate::section::Players::DEFAULT,
    };
    Player::new(&setup, rate).expect("the setup is accepted")
}

/// A note of patch 0 at `pitch`, `seconds` long, at `gain_db`, with the ramps `ramps`.
fn note(pitch: f64, seconds: f64, gain_db: f64, rate: u32, ramps: std::ops::Range<u32>) -> Start {
    Start {
        patch: 0,
        seed: 7,
        length: (seconds * f64::from(rate)) as u64,
        pitch,
        gain_db,
        age: 0,
        ramps,
        gain: 0..0,
        pan: 0..0,
        origin: 0,
        players: 1,
        section: 0,
    }
}

/// The left channel of one note of `patch` played for `frames` frames, every sample finite and
/// never subnormal.
fn play(patch: &Sound, start: &Start, tables: &Lists, rate: u32, frames: usize) -> Vec<f32> {
    let mut player = player(std::slice::from_ref(patch), rate);
    player.start(start, 0);
    let mut out = vec![0.0_f32; 2 * frames];
    for block in out.chunks_mut(2 * 512) {
        player.render(tables, block);
    }
    for (index, &sample) in out.iter().enumerate() {
        assert!(
            sample == 0.0 || (sample.is_normal() && sample.abs() >= 1e-20),
            "sample {index} is {sample:e}"
        );
    }
    out.iter().step_by(2).copied().collect()
}

/// How bright `samples` are from `from` to `to` seconds: the power above 2 kHz against the
/// power below 1 kHz, in dB.
fn brightness(samples: &[f32], rate: u32, from: f64, to: f64) -> f64 {
    let span = &samples[(from * f64::from(rate)) as usize..(to * f64::from(rate)) as usize];
    decibels(band_power(span, rate, 2000.0, 20000.0) / band_power(span, rate, 0.0, 1000.0))
}

#[test]
fn bright_at_zero_db_is_the_plain_low_pass_to_the_bit() {
    let rate = 48000;
    let bright = horn();
    let mut plain = bright.clone();
    plain.layers[0].bright = None;
    let tables = Lists::default();
    let start = note(57.0, 0.3, 0.0, rate, 0..0);
    let a = play(&bright, &start, &tables, rate, 19200);
    let b = play(&plain, &start, &tables, rate, 19200);
    assert_eq!(hash(&a), hash(&b));
    // And a sound, always at 0 dB, renders as without it.
    let mut sound = bright.clone();
    sound.category = Category::World;
    sound.root = None;
    sound.layers[0].hold = 0.2;
    let mut without = sound.clone();
    without.layers[0].bright = None;
    let mix = Loudness::DEFAULT;
    let one = render(&sound, rate, 0, &mix).expect("renders").samples;
    let two = render(&without, rate, 0, &mix).expect("renders").samples;
    assert_eq!(hash(&one), hash(&two));
}

#[test]
fn a_brass_note_is_brighter_the_louder_it_is() {
    let rate = 48000;
    let tables = Lists::default();
    let mut last = f64::NEG_INFINITY;
    for gain_db in [-25.0, -18.0, -9.0, -3.3, 0.0] {
        let start = note(57.0, 0.6, gain_db, rate, 0..0);
        let out = play(&horn(), &start, &tables, rate, 28800);
        let bright = brightness(&out, rate, 0.2, 0.5);
        assert!(
            bright > last + 0.5,
            "at {gain_db} dB the top is {bright:.2} dB of the whole, after {last:.2}"
        );
        last = bright;
    }
}

#[test]
fn the_corner_follows_the_dynamic_by_its_octaves() {
    let layer = &horn().layers[0];
    let corner = layer.lowpass.expect("a low-pass");
    for rate in [44100.0, 48000.0, 96000.0] {
        let mut bright = Bright::new(layer, &corner, 0.07, rate);
        for dynamic in [-25.0, -12.0, 0.0, 3.0] {
            bright.tick(0.0, 0.1, rate, dynamic);
            let expected = 2400.0 * 2.0_f64.powf(0.07 * dynamic);
            assert!((bright.corner() / expected - 1.0).abs() < 1e-12);
        }
        // Held to the corners' range.
        bright.tick(0.0, 0.1, rate, -400.0);
        assert_eq!(bright.corner(), 20.0);
    }
}

#[test]
fn a_hairpin_on_a_held_note_brightens_it() {
    let rate = 48000;
    let tables = Lists {
        ramps: vec![Ramp {
            from: 4800,
            to: 43200,
            start: 0.0,
            end: 18.0,
            param: Param::Gain,
        }],
    };
    let start = note(57.0, 1.2, -18.0, rate, 0..1);
    let out = play(&horn(), &start, &tables, rate, 57600);
    let (early, late) = (
        brightness(&out, rate, 0.1, 0.2),
        brightness(&out, rate, 0.95, 1.1),
    );
    assert!(late > early + 3.0, "{early:.2} dB to {late:.2} dB");
}

#[test]
fn the_scoop_starts_below_and_arrives_exactly() {
    let scoop = Scoop {
        semitones: -0.7,
        over: 0.05,
    };
    assert!((brass::scoop(&scoop, 0.0) - 2.0_f64.powf(-0.7 / 12.0)).abs() < 1e-15);
    assert_eq!(brass::scoop(&scoop, 0.05), 1.0);
    assert_eq!(brass::scoop(&scoop, 1.0), 1.0);
    // It rises the whole way, fastest at first.
    let at = |t| brass::scoop(&scoop, t);
    assert!(at(0.01) > at(0.0) && at(0.02) > at(0.01) && at(0.049) > at(0.02));
    assert!(at(0.01) - at(0.0) > at(0.04) - at(0.03));
}

#[test]
fn a_scooped_note_is_flat_at_its_start_and_on_pitch_after() {
    let rate = 96000;
    let mut patch = patch(
        "scoop",
        69,
        vec![Layer {
            freq: Some(Move::fixed(440.0)),
            attack: 0.002,
            scoop: Some(Scoop {
                semitones: -2.0,
                over: 0.1,
            }),
            ..Layer::new(Wave::Sine)
        }],
    );
    patch.id = "scoop".into();
    let out = play(
        &patch,
        &note(69.0, 0.4, 0.0, rate, 0..0),
        &Lists::default(),
        rate,
        38400,
    );
    let samples: Vec<f64> = out.iter().map(|&x| f64::from(x)).collect();
    let hz = |from: f64, to: f64| {
        let span = &samples[(from * 96000.0) as usize..(to * 96000.0) as usize];
        let crossings: Vec<usize> = (1..span.len())
            .filter(|&i| span[i - 1] < 0.0 && span[i] >= 0.0)
            .collect();
        (crossings.len() - 1) as f64 * 96000.0
            / (crossings[crossings.len() - 1] - crossings[0]) as f64
    };
    let early = hz(0.003, 0.015);
    let late = hz(0.15, 0.35);
    assert!(early < 440.0 * 2.0_f64.powf(-1.4 / 12.0), "{early}");
    assert!((late / 440.0 - 1.0).abs() < 1e-3, "{late}");
}

#[test]
fn a_formant_is_its_gain_at_its_frequency_and_nothing_far_from_it() {
    for rate in [44100.0, 48000.0, 96000.0, 192_000.0] {
        for (freq, gain, q) in [
            (1100.0, 10.0, 5.0),
            (2900.0, -6.0, 2.0),
            (400.0, 18.0, 12.0),
        ] {
            let formants = [formant(freq, gain, q), None, None];
            let gain_at = |hz: f64| {
                let mut stage = Formants::new(&formants, rate).expect("a formant");
                let count = (rate * 0.5) as usize;
                let out: Vec<f64> = (0..count)
                    .map(|n| {
                        let x = (std::f64::consts::TAU * hz * n as f64 / rate).sin();
                        stage.tick(x)
                    })
                    .collect();
                // The second half, once it has settled.
                let tail = &out[count / 2..];
                10.0 * power_at(tail, rate, hz).log10()
            };
            let at = gain_at(freq);
            assert!((at - gain).abs() < 0.05, "{freq} Hz at {rate}: {at:.3} dB");
            for far in [freq / 16.0, freq * 5.0] {
                if far * 2.2 > rate || far < 20.0 {
                    continue;
                }
                let away = gain_at(far);
                assert!(away.abs() < 0.25, "{far} Hz at {rate}: {away:.3} dB");
            }
        }
    }
}

/// The largest gain a row of formants gives any frequency the device carries, in dB: a sine at
/// each of 200 frequencies up to 0.45 of the rate.
fn loudest(formants: &[Option<Formant>; MAX_FORMANTS], rate: f64) -> f64 {
    (1..=200)
        .map(|k| {
            let hz = 0.45 * rate * f64::from(k) / 200.0;
            let mut stage = Formants::new(formants, rate).expect("a formant");
            let count = (rate * 0.4) as usize;
            let out: Vec<f64> = (0..count)
                .map(|n| stage.tick((std::f64::consts::TAU * hz * n as f64 / rate).sin()))
                .collect();
            10.0 * power_at(&out[count / 2..], rate, hz).log10()
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn a_formant_past_what_the_rate_carries_is_flat_and_one_near_it_is_faded() {
    // #2404's review: 12 kHz at +24 dB was +12.6 dB at 3.5 kHz on an 8 kHz device.
    for rate in [8000.0, 11025.0] {
        let past = [formant(12000.0, 24.0, 4.0), None, None];
        let at = loudest(&past, rate);
        assert!(at.abs() < 0.05, "12 kHz at {rate}: {at:.3} dB somewhere");
        // Halfway into the fade (0.4 of the rate): half the gain in dB, at its own frequency.
        let halfway = 0.4 * rate;
        let faded = [formant(halfway, 12.0, 4.0), None, None];
        let mut stage = Formants::new(&faded, rate).expect("a formant");
        let count = (rate * 0.5) as usize;
        let out: Vec<f64> = (0..count)
            .map(|n| stage.tick((std::f64::consts::TAU * halfway * n as f64 / rate).sin()))
            .collect();
        let gain = 10.0 * power_at(&out[count / 2..], rate, halfway).log10();
        assert!(
            (gain - 6.0).abs() < 0.1,
            "{halfway} Hz at {rate}: {gain:.3} dB"
        );
        // One under the fade is its whole gain.
        let low = [formant(0.3 * rate, 10.0, 4.0), None, None];
        let full = loudest(&low, rate);
        assert!(
            (full - 10.0).abs() < 0.3,
            "{} Hz at {rate}: {full:.3} dB",
            0.3 * rate
        );
    }
    // The patches' centres (under 15.4 kHz) are whole from 44.1 kHz up.
    assert_eq!(crate::filter::near_top(15_400.0, 44_100.0), 1.0);
}

#[test]
fn a_breath_past_what_the_rate_carries_is_silent_and_one_near_it_is_faded() {
    let breath = |centre| Breath {
        level: -6.0,
        centre,
        q: Some(1.0),
        onset: Some(Onset {
            level: 6.0,
            fall: 0.05,
        }),
    };
    for rate in [8000, 11025] {
        let past = breathing(rate, breath(12000.0), 3);
        assert!(past.iter().all(|&s| s == 0.0), "a 12 kHz breath at {rate}");
        // Halfway into the fade (0.4 of the rate) the breath's level and its onset's are half.
        let r = f64::from(rate);
        let whole = BreathVoice::new(&breath(0.3 * r), r, Rng::new(1, 0));
        let half = BreathVoice::new(&breath(0.4 * r), r, Rng::new(1, 0));
        for t in [0.0, 0.02, 0.05, 1.0] {
            let ratio = half.gain(t) / whole.gain(t);
            assert!(
                (ratio - 0.5).abs() < 1e-12,
                "at {t} s and {rate} Hz: {ratio}"
            );
        }
    }
}

#[test]
fn a_formant_left_out_is_not_there() {
    assert!(Formants::<1>::new(&[None; MAX_FORMANTS], 48000.0).is_none());
    // A bell of 0 dB passes everything unchanged.
    let mut flat = Formants::new(&[formant(1000.0, 0.0, 3.0), None, None], 48000.0).expect("one");
    for n in 0..1000 {
        let x = (n as f64 * 0.37).sin();
        assert_eq!(flat.tick(x), x);
    }
}

/// The breath alone: a layer with it, less the same layer without it (the layers are added
/// before anything that is not linear, so what is left is the breath to the rounding).
fn breathing(rate: u32, breath: Breath, seed: u64) -> Vec<f32> {
    let without = Layer {
        freq: Some(Move::fixed(20.0)),
        attack: 0.001,
        hold: 2.0,
        decay: 0.002,
        ..Layer::new(Wave::Sine)
    };
    let with = Layer {
        breath: Some(breath),
        ..without.clone()
    };
    let dry = |layer| crate::test_support::dry(&sound([layer]), rate, seed).expect("renders");
    let (with, without) = (dry(with), dry(without));
    with.iter().zip(&without).map(|(a, b)| a - b).collect()
}

#[test]
fn the_breath_is_the_same_breath_at_every_rate() {
    let breath = Breath {
        level: -6.0,
        centre: 3000.0,
        q: Some(1.0),
        onset: None,
    };
    // Near the band's middle the breath is the same within a few hundredths of a decibel; over
    // its whole skirt the bilinear transform's bend near half a slow rate takes a little off
    // its top (the same bend every filter here has: `filter.rs`).
    for (low, high, within) in [(1500.0, 4500.0, 0.1), (300.0, 16000.0, 0.5)] {
        // Over four noises, two seconds each: a measured noise's power is itself a little
        // random.
        let power = |rate: u32| {
            let from = (0.1 * f64::from(rate)) as usize;
            (1..=4)
                .map(|seed| band_power(&breathing(rate, breath, seed)[from..], rate, low, high))
                .sum::<f64>()
        };
        let reference = power(96000);
        for rate in [44100, 48000, 192_000] {
            let off = decibels(power(rate) / reference);
            assert!(
                off.abs() < within,
                "{low} to {high} Hz at {rate} Hz: {off:.3} dB off 96 kHz's"
            );
        }
    }
}

#[test]
fn the_breath_onset_falls_to_its_level() {
    let steady = Breath {
        level: -30.0,
        centre: 2000.0,
        q: None,
        onset: None,
    };
    let burst = Breath {
        onset: Some(Onset {
            level: -6.0,
            fall: 0.1,
        }),
        ..steady
    };
    let rate = 48000;
    let (a, b) = (breathing(rate, steady, 5), breathing(rate, burst, 5));
    let window = |samples: &[f32], from: f64, to: f64| {
        let span = &samples[(from * 48000.0) as usize..(to * 48000.0) as usize];
        band_power(span, 48000, 500.0, 20000.0)
    };
    // At the start the burst is about 24 dB above the steady breath; after `fall`, the same
    // noise to the bit.
    let start = decibels(window(&b, 0.002, 0.012) / window(&a, 0.002, 0.012));
    assert!(start > 18.0, "{start:.2} dB");
    assert_eq!(&a[4900..20000], &b[4900..20000]);
}

#[test]
fn the_brass_and_woodwind_fields_are_checked() {
    let field = |layer: Layer| match validate(&sound([layer]), &Limits::CEILING) {
        Err(error) => (error.field, error.problem),
        Ok(()) => ("", Problem::Empty),
    };
    let tone = || Layer {
        freq: Some(Move::fixed(440.0)),
        ..Layer::new(Wave::Saw)
    };
    let needs = |needs| Problem::Needs { needs };
    assert_eq!(
        field(Layer {
            bright: Some(0.1),
            ..tone()
        }),
        ("bright", needs("`lowpass`"))
    );
    assert_eq!(
        field(Layer {
            breath: Some(Breath {
                level: -20.0,
                centre: 2000.0,
                q: None,
                onset: None,
            }),
            ..Layer::new(Wave::White)
        }),
        ("breath", needs("a pitched wave"))
    );
    assert_eq!(
        field(Layer {
            formants: [formant(1000.0, 30.0, 2.0), None, None],
            ..tone()
        })
        .0,
        "formants.gain"
    );
    // A scoop counts towards the pitch's reach.
    let low = Layer {
        freq: Some(Move::fixed(21.0)),
        scoop: Some(Scoop {
            semitones: -2.0,
            over: 0.05,
        }),
        ..Layer::new(Wave::Saw)
    };
    assert!(matches!(field(low).1, Problem::Reaches { .. }));
    // Every demonstration patch is a patch.
    for patch in [horn(), oboe(), flute()] {
        validate_patch(&patch, &PatchLimits::DEFAULT).expect("a patch of two layers or fewer");
    }
}

/// The demonstration patches' notes at the three rates the hashes are held at: the horn soft,
/// loud, and swelling from soft to loud, the oboe, and the flute.
#[test]
fn the_brass_and_winds_render_to_the_same_bits() {
    let mut report = String::new();
    for rate in [44100, 48000, 96000] {
        // From pp to ff over the note's 0.3 s.
        let swell = Lists {
            ramps: vec![Ramp {
                from: 0,
                to: i64::from(rate) * 3 / 10,
                start: 0.0,
                end: 18.0,
                param: Param::Gain,
            }],
        };
        let frames = rate as usize / 2;
        let cases = [
            ("horn, pp", horn(), 57.0, -18.0, 0..0),
            ("horn, ff", horn(), 57.0, 0.0, 0..0),
            ("horn, swelling", horn(), 52.0, -18.0, 0..1),
            ("oboe", oboe(), 69.0, -6.0, 0..0),
            ("flute", flute(), 84.0, -6.0, 0..0),
        ];
        for (name, patch, pitch, gain_db, ramps) in cases {
            let start = note(pitch, 0.3, gain_db, rate, ramps);
            let out = play(&patch, &start, &swell, rate, frames);
            let stats = Stats::of(&out, rate, 0.1);
            writeln!(
                report,
                "{name} at {rate} Hz: {:016x}\n  {stats}",
                hash(&out)
            )
            .expect("a string");
        }
    }
    insta::assert_snapshot!(report);
}

/// The demonstration patches' notes at the device rates sound the same: their loudness and
/// their brightness within a hair of 48 kHz's.
#[test]
fn the_brass_and_winds_are_the_same_at_every_rate() {
    let measure = |patch: &Sound, pitch: f64, gain_db: f64, rate: u32| {
        let start = note(pitch, 0.4, gain_db, rate, 0..0);
        let out = play(patch, &start, &Lists::default(), rate, rate as usize / 2);
        let loudness = Stats::of(&out, rate, 0.1).loudness.expect("not silent");
        (loudness, brightness(&out, rate, 0.1, 0.4))
    };
    for (name, patch, pitch, gain_db) in [
        ("horn, pp", horn(), 57.0, -18.0),
        ("horn, ff", horn(), 57.0, 0.0),
        ("oboe", oboe(), 69.0, -6.0),
        ("flute", flute(), 84.0, -6.0),
    ] {
        let (loudness, bright) = measure(&patch, pitch, gain_db, 48000);
        for rate in [44100, 96000, 192_000] {
            let (other, other_bright) = measure(&patch, pitch, gain_db, rate);
            assert!(
                (other - loudness).abs() < 0.1,
                "{name} at {rate} Hz: {other:.3} LUFS against {loudness:.3}"
            );
            assert!(
                (other_bright - bright).abs() < 0.3,
                "{name} at {rate} Hz: brightness {other_bright:.3} dB against {bright:.3}"
            );
        }
    }
}

#[cfg(feature = "serde")]
#[test]
fn the_files_write_the_brass_and_woodwind_fields() {
    let text = r#"
        [[sound]]
        id = "oboe"
        category = "music"
        root = "A4"

        [[sound.layer]]
        wave = "saw"
        freq = 440
        lowpass = 6000
        bright = 0.05
        scoop = { semitones = -0.5, over = 0.04 }
        breath = { level = -36, centre = 3000, onset = { level = -12, fall = 0.05 } }
        formants = [{ freq = 1100, gain = 10, q = 5 }, { freq = 2900, gain = 7, q = 6 }]
    "#;
    let file: crate::File = toml::from_str(text).expect("it reads");
    let layer = &file.sounds[0].layers[0];
    assert_eq!(layer.bright, Some(0.05));
    assert_eq!(
        layer.scoop,
        Some(Scoop {
            semitones: -0.5,
            over: 0.04
        })
    );
    assert_eq!(
        layer.breath,
        Some(Breath {
            level: -36.0,
            centre: 3000.0,
            q: None,
            onset: Some(Onset {
                level: -12.0,
                fall: 0.05
            }),
        })
    );
    assert_eq!(
        layer.formants,
        [formant(1100.0, 10.0, 5.0), formant(2900.0, 7.0, 6.0), None]
    );
    let four = text.replace(
        "formants = [",
        "formants = [{ freq = 500, gain = 3, q = 1 }, { freq = 700, gain = 3, q = 1 }, ",
    );
    let error = toml::from_str::<crate::File>(&four).expect_err("four formants");
    assert!(
        error.to_string().contains("4 `formants`, outside 0 to 3"),
        "{error}"
    );
}
