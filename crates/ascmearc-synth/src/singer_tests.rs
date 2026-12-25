//! A singer: the tract against the published formants, the mouth that follows the note, and the
//! glottal pulse.

use core::f64::consts::TAU;

use crate::check::{Problem, validate};
use crate::noise::Rng;
use crate::osc::glottal;
use crate::singer::Throat;
use crate::sound::{Layer, Limits, Move, Part, Say, Singer, Sound, Vowel, VowelRow, Wave};

use crate::voice::Voice;

const RATE: f64 = 48000.0;

/// The game's vowels.
fn rows() -> Vec<VowelRow> {
    let text = include_str!("../../../assets/data/sounds/vowels.toml");
    toml::from_str::<crate::File>(text)
        .expect("the rows read")
        .vowels
}

fn singer(part: Part, vowel: Vowel) -> Singer {
    let mut singer = Singer {
        part,
        vowel,
        ring: 0.0,
        top: -60.0,
        mouth: 0.0,
        tuning: 10.0,
        late: 0.05,
        swell: 0.5,
        waver: 5.0,
        ..Singer::new(part, vowel)
    };
    singer.give(&rows());
    singer
}

/// The tract's gain at each of `hertz`, singing a note of `pitch`: its answer to one click.
fn gains(singer: Singer, pitch: f64, hertz: &[f64]) -> Vec<f64> {
    let mut tract = Throat::new(&singer, 0.0, &mut Rng::new(1, 0));
    tract.begin(pitch, RATE);
    let answer: Vec<f64> = (0..16384)
        .map(|n| {
            let mut x = [if n == 0 { 1.0 } else { 0.0 }];
            tract.lanes(&mut x);
            x[0]
        })
        .collect();
    (hertz.iter())
        .map(|hertz| {
            let turn = TAU * hertz / RATE;
            let (mut re, mut im) = (0.0, 0.0);
            for (n, x) in answer.iter().enumerate() {
                re += x * (turn * n as f64).cos();
                im += x * (turn * n as f64).sin();
            }
            re.hypot(im)
        })
        .collect()
}

#[test]
fn a_sung_vowel_has_the_published_formants() {
    for part in [Part::Soprano, Part::Alto, Part::Tenor, Part::Bass] {
        for vowel in [Vowel::Ah, Vowel::Ooh, Vowel::Oh, Vowel::Eh, Vowel::Ee] {
            let singer = singer(part, vowel);
            let shape = singer.formants.expect("a row for each");
            let hertz = shape.map(|[freq, _, _]| freq);
            let gains = gains(singer, 100.0, &hertz);
            for ([freq, level, _], gain) in shape.into_iter().zip(&gains) {
                // As sung: the glottal wave falls 6 dB an octave.
                let sung = 20.0 * (gain / gains[0] * hertz[0] / freq).log10();
                // One under -40 dB is lost in the others' skirts.
                assert!(
                    (sung - level).abs() < 4.0 || (level < -40.0 && sung < -35.0),
                    "{part:?} {vowel:?} {freq} Hz: {sung:.1} dB, not {level}"
                );
            }
        }
    }
}

#[test]
fn the_first_formant_stays_over_the_partial_it_follows() {
    for (partial, peak) in [(1.0, 840.0), (2.0, 1680.0)] {
        let singer = Singer {
            partial,
            ..singer(Part::Soprano, Vowel::Ah)
        };
        let hertz = [0.8 * peak, peak, 0.5 * peak];
        let gains = gains(singer, 800.0, &hertz);
        assert!(gains[1] > 2.0 * gains[0] && gains[1] > 2.0 * gains[2]);
    }
}

#[test]
fn the_glottal_pulse_has_no_mean_and_at_its_default_a_sines_power() {
    let count = 100_000;
    let wave = |n: usize| glottal(n as f64 / count as f64, 1e-9, (0.6, 0.0));
    let mean = (0..count).map(wave).sum::<f64>() / count as f64;
    let power = (0..count).map(|n| wave(n) * wave(n)).sum::<f64>() / count as f64;
    assert!(mean.abs() < 1e-4, "{mean}");
    assert!((power - 0.5).abs() < 1e-3, "{power}");
}

#[test]
fn a_singer_out_of_range_or_without_a_glottis_is_refused() {
    let refused = |wave, edit: fn(&mut Singer)| {
        let mut layer = Layer::new(wave);
        layer.freq = Some(Move::fixed(220.0));
        let mut singer = singer(Part::Bass, Vowel::Ah);
        edit(&mut singer);
        layer.singer = Some(Box::new(singer));
        validate(&Sound::new("singer", vec![layer]), &Limits::CEILING)
            .err()
            .map(|error| (error.field, matches!(error.problem, Problem::Needs { .. })))
    };
    assert_eq!(refused(Wave::Glottal, |_| {}), None);
    assert_eq!(refused(Wave::Saw, |_| {}), Some(("singer", true)));
    for (field, edit) in [
        ("singer.ring", (|s| s.ring = 25.0) as fn(&mut Singer)),
        ("singer.top", |s| s.top = 1.0),
        ("singer.mouth", |s| s.mouth = 0.3),
        ("singer.tuning", |s| s.tuning = 51.0),
        ("singer.late", |s| s.late = 0.6),
        ("singer.swell", |s| s.swell = 0.0),
        ("singer.waver", |s| s.waver = 51.0),
        ("singer.size", |s| s.size = 0.6),
        ("singer.partial", |s| s.partial = 0.5),
        ("singer.growl.depth", |s| s.growl.depth = 1.1),
        ("singer.life.level", |s| s.life.level = 7.0),
        ("singer.life.octaves", |s| s.life.octaves = 0),
    ] {
        assert_eq!(refused(Wave::Glottal, edit), Some((field, false)));
    }
}

/// A held note of a lively singer, a second of it.
fn held(edit: fn(&mut Singer)) -> Vec<f32> {
    let mut layer = Layer::new(Wave::Glottal);
    layer.freq = Some(Move::fixed(220.0));
    layer.hold = 1.0;
    let mut singer = singer(Part::Alto, Vowel::Ah);
    singer.waver = 0.0;
    edit(&mut singer);
    layer.singer = Some(Box::new(singer));
    let sound = Sound::new("held", vec![layer]);
    let mut voice = Voice::new(&sound, 48000, 3).expect("a singer");
    let mut out = vec![0.0; 48000];
    voice.render(&mut out);
    out
}

/// The level in dB of each tenth of a second.
fn levels(x: &[f32]) -> Vec<f64> {
    (x[4800..].as_chunks::<4800>().0.iter())
        .map(|x| 10.0 * x.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>().log10())
        .collect()
}

#[test]
fn a_held_note_stands_still_until_it_is_asked_to_live() {
    let range = |x: &[f32]| {
        let levels = levels(x);
        let most = levels.iter().copied().fold(f64::MIN, f64::max);
        most - levels.iter().copied().fold(f64::MAX, f64::min)
    };
    let (still, alive) = (held(|_| {}), held(|s| s.life.level = 3.0));
    assert!(range(&still) < 0.3, "{:?}", levels(&still));
    assert!(range(&alive) > 1.0, "{:?}", levels(&alive));
}

#[test]
fn a_growl_repeats_every_second_or_third_cycle_and_not_every_one() {
    for every in [2, 3] {
        let x = match every {
            2 => held(|s| (s.growl.depth, s.growl.torn, s.growl.jitter) = (0.7, 0.0, 0.0)),
            _ => held(|s| {
                (s.growl.depth, s.growl.torn, s.growl.jitter) = (0.7, 0.0, 0.0);
                s.growl.every = 3;
            }),
        };
        // How like itself the sound is `cycles` of its 220 Hz on.
        let like = |cycles: usize| {
            let lag = (cycles as f64 * 48000.0 / 220.0).round() as usize;
            let (a, b) = (&x[12000..24000], &x[12000 + lag..24000 + lag]);
            let dot = |a: &[f32], b: &[f32]| -> f64 {
                a.iter()
                    .zip(b)
                    .map(|(&a, &b)| f64::from(a) * f64::from(b))
                    .sum()
            };
            dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
        };
        assert!(like(every) > 0.95 && like(1) < 0.9, "{every}: {}", like(1));
    }
}

#[test]
fn a_mouth_moves_from_vowel_to_vowel() {
    // "ee" has nothing between 400 and 1600 Hz; "ah" has two formants there.
    let x = held(|s| {
        s.vowels.push(Say {
            at: 0.4,
            vowel: Vowel::Ee,
            over: 0.1,
            formants: None,
        });
        s.give(&rows());
    });
    let tone = |x: &[f32], hertz: f64| {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, &x) in x.iter().enumerate() {
            let turn = TAU * hertz / RATE * n as f64;
            re += f64::from(x) * turn.cos();
            im += f64::from(x) * turn.sin();
        }
        re.hypot(im)
    };
    // The note's fourth partial.
    let (ah, ee) = (tone(&x[4800..16800], 880.0), tone(&x[28800..40800], 880.0));
    assert!(ah > 4.0 * ee, "{ah} {ee}");
}

#[test]
fn a_singer_needs_a_row_for_each_vowel() {
    let mut layer = Layer::new(Wave::Glottal);
    layer.freq = Some(Move::fixed(220.0));
    layer.singer = Some(Box::new(Singer::new(Part::Bass, Vowel::Oh)));
    let mut sound = Sound::new("singer", vec![layer]);
    let error = validate(&sound, &Limits::CEILING).expect_err("no formants");
    assert_eq!(error.field, "singer.formants");
    sound.give_vowels(&rows());
    validate(&sound, &Limits::CEILING).expect("the row is there");
}

#[test]
fn a_joined_note_slides_where_the_written_pitch_steps() {
    let mut singer = singer(Part::Alto, Vowel::Ah);
    singer.waver = 0.0;
    singer.join.over = 0.1;
    singer.join.vary = 0.0;
    let mut throat = Throat::new(&singer, 0.0, &mut Rng::new(1, 0));
    throat.begin(220.0, RATE);
    // Up an octave at a tenth of a second, over a step of the player's controls.
    let offs: Vec<f64> = (0..14400)
        .map(|n| {
            let up = ((f64::from(n) - 4800.0) / 32.0).clamp(0.0, 1.0);
            let time = f64::from(n) / RATE;
            throat.live(time, RATE, 220.0 * up.exp2());
            12.0 * up + throat.waver().off(time)
        })
        .collect();
    assert!(offs[..4800].iter().all(|off| off.abs() < 1e-9));
    // Halfway in the middle of the slide, and there at its end.
    assert!((offs[4800 + 32 + 2400] - 6.0).abs() < 0.2);
    assert!(offs[9700..].iter().all(|off| (off - 12.0).abs() < 1e-9));
    let steps = offs.windows(2).map(|w| (w[1] - w[0]).abs());
    assert!(steps.fold(0.0, f64::max) < 0.01, "it never jumps");
}
