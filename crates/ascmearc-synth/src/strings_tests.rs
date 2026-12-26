//! Unison and the plucked string (docs/design/synth-orchestra/strings.md): a pluck is in tune to a
//! quarter of a cent and rings as long as it says, a section's copies sit where its detune and its
//! spread put them and are as loud as one, both are the same sound at every rate, and both are held
//! by golden hashes at three rates.

use core::f64::consts::TAU;
use core::fmt::Write;

use crate::check::{self, Problem};
use crate::loudness::Loudness;
use crate::noise::Rng;
use crate::sound::{Layer, Move, Pluck, Sound, Unison, Wave};
use crate::stats::{HEARD, Stats, band_power, hash};
use crate::test_support::PATCH_LIMITS;
use crate::test_support::{decibels, dry, power_at, rms, sound, steady};
use crate::voice::{LayerVoice, render};

/// A pluck at `freq`, held `hold` seconds.
fn pluck(freq: f64, hold: f64, pluck: Pluck) -> Layer {
    Layer {
        pluck: Some(pluck),
        ..steady(Wave::Pluck, Some(freq), hold)
    }
}

/// A section of `voices` copies of `wave` at `freq`, held `hold` seconds.
fn section(wave: Wave, freq: f64, hold: f64, unison: Unison) -> Layer {
    Layer {
        unison: Some(unison),
        ..steady(wave, Some(freq), hold)
    }
}

fn unison(voices: u32, detune: f64, spread: f64) -> Unison {
    Unison {
        voices,
        detune,
        spread,
        phase: 1.0,
    }
}

/// The complex bin of `samples[from..from + count]` at `freq`, under a Hann window.
fn bin(samples: &[f32], rate: f64, from: usize, count: usize, freq: f64) -> (f64, f64) {
    let (mut re, mut im) = (0.0, 0.0);
    for index in 0..count {
        let window = 0.5 - 0.5 * (TAU * index as f64 / count as f64).cos();
        let angle = TAU * freq * (from + index) as f64 / rate;
        let sample = f64::from(samples[from + index]);
        re += window * sample * angle.cos();
        im -= window * sample * angle.sin();
    }
    (re, im)
}

/// The frequency near `guess` in `samples` from `at` seconds on: the phase a bin at `guess`
/// turns between two windows `apart` seconds apart, over that time.
fn frequency(samples: &[f32], rate: u32, at: f64, apart: f64, guess: f64) -> f64 {
    let rate = f64::from(rate);
    let count = (0.05 * rate) as usize;
    let first = (at * rate) as usize;
    let second = ((at + apart) * rate) as usize;
    let (a, b) = (
        bin(samples, rate, first, count, guess),
        bin(samples, rate, second, count, guess),
    );
    // Each bin's phase is against the absolute time, so a pitch of exactly `guess` turns by
    // nothing between them.
    let turned = b.1.atan2(b.0) - a.1.atan2(a.0);
    let wrapped = turned - TAU * (turned / TAU).round();
    let seconds = (second - first) as f64 / rate;
    guess + wrapped / (TAU * seconds)
}

fn cents(freq: f64, wanted: f64) -> f64 {
    1200.0 * (freq / wanted).log2()
}

#[test]
fn a_pluck_is_in_tune_to_a_quarter_cent_at_every_rate() {
    let string = Pluck {
        ring: 3.0,
        damp: 5000.0,
        ..Pluck::DEFAULT
    };
    for rate in [44100, 48000, 96000, 192_000] {
        for wanted in [41.2, 55.0, 110.0, 261.63, 440.0, 1046.5, 2093.0, 3520.0] {
            let samples = dry(&sound([pluck(wanted, 0.6, string)]), rate, 3).expect("it renders");
            // Coarse, then fine: a short span cannot be a whole turn out.
            let coarse = frequency(&samples, rate, 0.1, 0.01, wanted);
            let fine = frequency(&samples, rate, 0.1, 0.4, coarse);
            let off = cents(fine, wanted);
            assert!(
                off.abs() < 0.25,
                "{wanted} Hz at {rate}: {fine:.3} Hz, {off:.2} cents"
            );
        }
    }
}

#[test]
fn a_pluck_below_its_lowest_is_refused_and_a_note_below_it_sounds_at_it() {
    let string = Pluck {
        lowest: 100.0,
        ..Pluck::DEFAULT
    };
    let low = sound([pluck(90.0, 0.2, string)]);
    let error = check::validate(&low, &crate::Limits::CEILING).expect_err("refused");
    assert_eq!(error.field, "freq");
    assert!(matches!(error.problem, Problem::Reaches { .. }), "{error}");
    // Its loop holds the pitch at `lowest`: what a note transposed below it plays.
    let written = pluck(100.0, 0.5, string);
    let (mut layer, _) = LayerVoice::<1>::note(
        &written,
        48000.0,
        Rng::new(1, 0),
        0.5,
        &crate::section::Vary::NONE,
    );
    let mut lines = vec![0.0_f32; LayerVoice::line_len(&written, 48000.0)];
    layer.place_line(0);
    let samples: Vec<f32> = (0..24000)
        .map(|n| {
            layer.sample(
                f64::from(n) / 48000.0,
                48000.0,
                0.5,
                &mut crate::singer::Store::of(&mut lines),
            )[0] as f32
        })
        .collect();
    let heard = frequency(&samples, 48000, 0.1, 0.01, 100.0);
    let heard = frequency(&samples, 48000, 0.1, 0.2, heard);
    assert!(cents(heard, 100.0).abs() < 1.0, "{heard} Hz");
}

#[test]
fn a_pluck_rings_as_long_as_it_says() {
    // Far below `damp`, the fundamental falls 60 dB in `ring` seconds.
    for (freq, ring) in [(110.0, 2.0), (220.0, 1.0), (880.0, 0.5)] {
        let string = Pluck {
            ring,
            damp: 20000.0,
            ..Pluck::DEFAULT
        };
        let rate = 48000;
        let samples = dry(&sound([pluck(freq, 1.5, string)]), rate, 9).expect("it renders");
        let level = |at: f64| {
            let from = (at * f64::from(rate)) as usize;
            let span: Vec<f64> = samples[from..from + 4800]
                .iter()
                .map(|&x| f64::from(x))
                .collect();
            power_at(&span, f64::from(rate), freq)
        };
        let fell = decibels(level(0.2) / level(1.2));
        let wanted = 60.0 * 1.0 / ring;
        assert!(
            (fell / wanted - 1.0).abs() < 0.05,
            "{freq} Hz, ring {ring}: fell {fell:.2} dB in a second, wanted {wanted:.2}"
        );
    }
}

#[test]
fn a_partial_at_damp_dies_twice_as_fast() {
    let rate = 48000;
    let (freq, damp) = (220.0, 1100.0);
    let string = Pluck {
        ring: 4.0,
        damp,
        bright: 1.0,
        ..Pluck::DEFAULT
    };
    let samples = dry(&sound([pluck(freq, 1.5, string)]), rate, 4).expect("it renders");
    let fall = |partial: f64| {
        let level = |at: f64| {
            let from = (at * f64::from(rate)) as usize;
            let span: Vec<f64> = samples[from..from + 4800]
                .iter()
                .map(|&x| f64::from(x))
                .collect();
            power_at(&span, f64::from(rate), partial)
        };
        decibels(level(0.1) / level(0.6))
    };
    // The fifth partial is at `damp`: it falls twice the fundamental's base rate, and the
    // fundamental a little more than its base (the low-pass takes a little of it too).
    let base = 60.0 * 0.5 / 4.0;
    let fifth = fall(5.0 * freq);
    assert!(
        (fifth / (2.0 * base) - 1.0).abs() < 0.08,
        "the fifth partial fell {fifth:.2} dB in half a second, wanted {:.2}",
        2.0 * base
    );
    let first = fall(freq);
    assert!(
        first > base && first < 1.1 * base,
        "{first:.2} against {base:.2}"
    );
}

#[test]
fn a_section_and_a_pluck_are_as_loud_and_as_bright_at_every_rate() {
    let sounds = [
        (
            "saw section",
            sound([section(Wave::Saw, 220.0, 1.0, unison(6, 18.0, 0.0))]),
        ),
        (
            "pulse section",
            sound([Layer {
                duty: Some(Move::fixed(0.3)),
                ..section(Wave::Pulse, 330.0, 1.0, unison(3, 30.0, 0.0))
            }]),
        ),
        (
            "harp",
            sound([pluck(
                196.0,
                1.0,
                Pluck {
                    ring: 2.0,
                    damp: 3000.0,
                    bright: 0.7,
                    lowest: 40.0,
                },
            )]),
        ),
        (
            "lute",
            sound([pluck(
                98.0,
                1.0,
                Pluck {
                    ring: 1.0,
                    damp: 1200.0,
                    bright: 0.4,
                    lowest: 40.0,
                },
            )]),
        ),
    ];
    for (name, sound) in sounds {
        let measure = |rate| {
            let samples = dry(&sound, rate, 5).expect("it renders");
            let power =
                band_power(&samples, rate, 0.0, HEARD) * samples.len() as f64 / f64::from(rate);
            (power, Stats::of(&samples, rate, 0.4).centroid)
        };
        let (power, centroid) = measure(48000);
        for rate in [44100, 96000, 192_000] {
            let (other_power, other_centroid) = measure(rate);
            let off = decibels(other_power / power);
            let (level, slack) = if rate < 48000 {
                (0.6, 0.08)
            } else {
                (0.2, 0.02)
            };
            assert!(off.abs() < level, "{name} at {rate}: {off:.3} dB");
            let ratio = other_centroid / centroid;
            assert!(
                (ratio - 1.0).abs() < slack,
                "{name} at {rate}: centroid {other_centroid:.0} Hz against {centroid:.0} Hz"
            );
        }
    }
}

#[test]
fn a_sections_copies_sit_where_its_detune_puts_them() {
    // Three sines 100 cents from lowest to highest: a quarter tone each side of the written one.
    let rate = 48000;
    let written = 1000.0;
    let samples = dry(
        &sound([section(Wave::Sine, written, 1.0, unison(3, 100.0, 0.0))]),
        rate,
        2,
    )
    .expect("it renders");
    let span: Vec<f64> = samples[4800..43200].iter().map(|&x| f64::from(x)).collect();
    let quarter = 2.0_f64.powf(1.0 / 24.0);
    for freq in [written / quarter, written, written * quarter] {
        // Each copy is one third of the power: an amplitude of 1 / √3 each.
        let power = power_at(&span, f64::from(rate), freq);
        assert!(
            (decibels(power / (1.0 / 3.0))).abs() < 0.2,
            "{freq:.1} Hz: {:.2} dB",
            decibels(power / (1.0 / 3.0))
        );
    }
    // And nothing between them.
    let between = power_at(&span, f64::from(rate), written * quarter.sqrt());
    assert!(decibels(between / (1.0 / 3.0)) < -40.0);
}

#[test]
fn a_sections_spread_puts_its_lowest_copy_left_and_its_highest_right() {
    let rate = 48000;
    let wide = sound([section(Wave::Sine, 1000.0, 1.0, unison(2, 100.0, 1.0))]);
    assert!(wide.stereo());
    let mix = Loudness::DEFAULT;
    let rendering = render(&wide, rate, 0, &mix).expect("it renders");
    assert_eq!(rendering.channels, 2);
    let ear = |plane: usize| -> Vec<f64> {
        rendering.plane(plane)[4800..43200]
            .iter()
            .map(|&x| f64::from(x))
            .collect()
    };
    let (left, right) = (ear(0), ear(1));
    let quarter = 2.0_f64.powf(1.0 / 24.0);
    let (low, high) = (1000.0 / quarter, 1000.0 * quarter);
    let at = |ear: &[f64], freq| power_at(ear, f64::from(rate), freq);
    // Hard left and hard right: each copy is in one ear only.
    assert!(decibels(at(&left, low) / at(&right, low)) > 60.0);
    assert!(decibels(at(&right, high) / at(&left, high)) > 60.0);
    // A half spread puts each copy on its side, at the pan's law.
    let half = sound([section(Wave::Sine, 1000.0, 1.0, unison(2, 100.0, 0.5))]);
    let rendering = render(&half, rate, 0, &mix).expect("it renders");
    let left: Vec<f64> = rendering.plane(0)[4800..43200]
        .iter()
        .map(|&x| f64::from(x))
        .collect();
    let right: Vec<f64> = rendering.plane(1)[4800..43200]
        .iter()
        .map(|&x| f64::from(x))
        .collect();
    let (l, r) = crate::voice::pan_gains(-0.5);
    let wanted = decibels((l * l) / (r * r));
    let got = decibels(at(&left, low) / at(&right, low));
    assert!(
        (got - wanted).abs() < 0.1,
        "{got:.2} dB against {wanted:.2}"
    );
}

#[test]
fn a_section_is_as_loud_as_one_copy() {
    let rate = 48000;
    let one = dry(&sound([steady(Wave::Saw, Some(220.0), 2.0)]), rate, 1).expect("it renders");
    for voices in [2, 4, 8] {
        let many = dry(
            &sound([section(Wave::Saw, 220.0, 2.0, unison(voices, 25.0, 0.0))]),
            rate,
            1,
        )
        .expect("it renders");
        let off = 20.0 * (rms(&many[4800..96000]) / rms(&one[4800..96000])).log10();
        assert!(off.abs() < 1.0, "{voices} copies: {off:.2} dB");
    }
}

#[test]
fn copies_at_phase_zero_start_together() {
    // No detune and no drawn start: every copy is the one wave, so the sum is one copy times
    // √voices, to rounding.
    let rate = 48000;
    let one = dry(&sound([steady(Wave::Triangle, Some(330.0), 0.2)]), rate, 1).expect("it renders");
    let together = Unison {
        phase: 0.0,
        ..unison(4, 0.0, 0.0)
    };
    let many = dry(
        &sound([section(Wave::Triangle, 330.0, 0.2, together)]),
        rate,
        1,
    )
    .expect("it renders");
    for (a, b) in one.iter().zip(&many) {
        assert!((f64::from(*a) * 2.0 - f64::from(*b)).abs() < 1e-5);
    }
}

#[test]
fn the_vocabulary_holds_unison_and_pluck_to_their_waves() {
    let limits = crate::Limits::CEILING;
    let refused = |layer: Layer| {
        check::validate(&sound([layer]), &limits)
            .expect_err("refused")
            .field
    };
    let mut noise = steady(Wave::White, None, 0.1);
    noise.unison = Some(unison(2, 10.0, 0.0));
    assert_eq!(refused(noise), "unison");
    let mut plucked = pluck(220.0, 0.1, Pluck::DEFAULT);
    plucked.unison = Some(unison(2, 10.0, 0.0));
    assert_eq!(refused(plucked), "unison");
    let mut saw = steady(Wave::Saw, Some(220.0), 0.1);
    saw.pluck = Some(Pluck::DEFAULT);
    assert_eq!(refused(saw), "pluck");
    // A bank of partials is in the one wave's place, as a pluck's loop and a section are.
    let partial = crate::sound::Partial {
        ratio: 2.0,
        level: 0.0,
        attack: 0.0,
        decay: None,
    };
    let mut plucked = pluck(220.0, 0.1, Pluck::DEFAULT);
    plucked.partials = vec![partial];
    assert_eq!(refused(plucked), "partials");
    let mut banked = section(Wave::Saw, 220.0, 0.1, unison(2, 10.0, 0.0));
    banked.partials = vec![partial];
    assert_eq!(refused(banked), "partials");
    assert_eq!(
        refused(section(Wave::Saw, 220.0, 0.1, unison(9, 10.0, 0.0))),
        "unison.voices"
    );
    assert_eq!(
        refused(section(Wave::Saw, 220.0, 0.1, unison(1, 10.0, 0.0))),
        "unison.voices"
    );
    assert_eq!(
        refused(section(Wave::Saw, 220.0, 0.1, unison(2, 101.0, 0.0))),
        "unison.detune"
    );
    // The copies' reach is checked as the vibrato's is.
    assert_eq!(
        refused(section(Wave::Saw, 20.1, 0.1, unison(2, 40.0, 0.0))),
        "freq"
    );
    let ring = Pluck {
        ring: 0.01,
        ..Pluck::DEFAULT
    };
    assert_eq!(refused(pluck(220.0, 0.1, ring)), "pluck.ring");
    // A pluck with no table is the default string.
    check::validate(&sound([steady(Wave::Pluck, Some(220.0), 0.1)]), &limits)
        .expect("a pluck needs no table");
    // A patch may spread its section (two lanes, `lanes.rs`), but a layer's pan stays the
    // player's.
    let mut patch = sound([section(Wave::Saw, 220.0, 0.1, unison(3, 10.0, 0.5))]);
    patch.root = Some(57);
    check::validate_patch(&patch, &PATCH_LIMITS).expect("a wide section is a patch");
    patch.layers[0].unison = Some(unison(3, 10.0, 0.0));
    check::validate_patch(&patch, &PATCH_LIMITS).expect("a narrow section is a patch");
    patch.layers[0].pan = 0.5;
    let error = check::validate_patch(&patch, &PATCH_LIMITS).expect_err("refused");
    assert_eq!((error.field, error.problem), ("pan", Problem::NotInPatch));
}

/// The test sounds the golden hashes hold: a section (mono and spread) and two plucks.
fn strings() -> Vec<(&'static str, Sound)> {
    let violins = Layer {
        attack: 0.08,
        lowpass: Some(Move::fixed(3500.0)),
        vibrato: Some(crate::sound::Vibrato {
            depth: 0.1,
            rate: 5.5,
            after: 0.1,
        }),
        ..section(Wave::Saw, 440.0, 0.4, unison(5, 16.0, 0.0))
    };
    let wide = Layer {
        unison: Some(unison(4, 20.0, 0.8)),
        ..violins.clone()
    };
    vec![
        ("violins", sound([violins])),
        ("wide violins", sound([wide])),
        (
            "harp",
            sound([pluck(
                196.0,
                0.4,
                Pluck {
                    ring: 2.5,
                    damp: 3500.0,
                    bright: 0.7,
                    lowest: 30.0,
                },
            )]),
        ),
        (
            "pizzicato",
            sound([pluck(
                110.0,
                0.3,
                Pluck {
                    ring: 0.4,
                    damp: 900.0,
                    bright: 0.35,
                    lowest: 40.0,
                },
            )]),
        ),
    ]
}

#[test]
fn the_strings_render_to_the_same_bits_at_three_rates() {
    let mut report = String::new();
    let mix = Loudness::DEFAULT;
    for (name, sound) in strings() {
        for rate in [44100, 48000, 96000] {
            let rendering = render(&sound, rate, 0, &mix).expect("it renders");
            let stats = Stats::of(&rendering.samples, rate, mix.window_for(sound.length()));
            writeln!(
                report,
                "{name} at {rate}: {:016x}\n  {stats}",
                hash(&rendering.samples)
            )
            .expect("a string");
        }
    }
    insta::assert_snapshot!(report);
}

/// The player's tables, empty: a note with no ramp on a channel with no curve.
struct NoTables;

impl crate::player::Tables for NoTables {
    fn ramp(&self, _: u32) -> crate::player::Ramp {
        unreachable!("no note reads a ramp")
    }

    fn curve(&self, _: u32) -> crate::player::Ramp {
        unreachable!("no note reads a curve")
    }
}

/// The left channel of `frames` frames of `player`, `start` started on frame `at` of them.
fn played(
    player: &mut crate::player::Player,
    start: &crate::player::Start,
    at: usize,
    frames: usize,
) -> Vec<f32> {
    let mut out = vec![0.0_f32; 2 * frames];
    let (before, after) = out.split_at_mut(2 * at);
    if !before.is_empty() {
        player.render(&NoTables, before);
    }
    player.start(start, 0);
    player.render(&NoTables, after);
    out.iter().step_by(2).copied().collect()
}

#[test]
fn a_plucked_patch_plays_in_tune_and_a_place_used_again_starts_clean() {
    use crate::player::{Patch, Player, Setup, Start};
    let rate = 48000;
    let mut harp = sound([pluck(
        440.0,
        0.0,
        Pluck {
            ring: 2.0,
            damp: 4000.0,
            bright: 0.6,
            lowest: 40.0,
        },
    )]);
    harp.root = Some(69);
    let setup = Setup {
        patches: vec![Patch {
            sound: harp,
            level: 0.0,
        }],
        voices: 1,
        plucked: usize::MAX,
        steal_fade: 0.008,
        players: crate::section::Players::DEFAULT,
    };
    let note = |pitch: f64, origin: u64| Start {
        patch: 0,
        seed: 4,
        length: 24000,
        pitch,
        gain_db: 0.0,
        age: 0,
        ramps: 0..0,
        gain: 0..0,
        pan: 0..0,
        origin,
        players: 1,
        section: 0,
    };
    // A high note, then a low one in the same place once it has ended.
    let mut used = Player::new(&setup, rate).expect("the setup is accepted");
    let first = played(&mut used, &note(81.0, 0), 0, 36000);
    assert!(first.iter().any(|&x| x.abs() > 0.01));
    let again = played(&mut used, &note(45.0, 36000), 0, 30000);
    let mut fresh = Player::new(&setup, rate).expect("the setup is accepted");
    let alone = played(&mut fresh, &note(45.0, 0), 0, 30000);
    assert_eq!(
        again.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        alone.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        "the place's line held nothing of the note before"
    );
    // Transposed two octaves down from the root: 110 Hz.
    let heard = frequency(&alone, rate, 0.1, 0.01, 110.0);
    let heard = frequency(&alone, rate, 0.1, 0.3, heard);
    assert!(cents(heard, 110.0).abs() < 0.25, "{heard} Hz");
}
