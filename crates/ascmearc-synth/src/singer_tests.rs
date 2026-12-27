//! A singer: the tract against the published formants, the mouth that follows the note, and the
//! glottal pulse.

use core::f64::consts::TAU;

use crate::check::{Problem, validate};
use crate::noise::Rng;
use crate::osc::glottal;
use crate::singer::{Throat, by_pitch};
use crate::sound::{
    Layer, Limits, Move, Part, Register, Say, Singer, Sound, Vibrato, Vowel, VowelRow, Wave,
};

use crate::voice::Voice;

const RATE: f64 = 48000.0;

/// The game's vowels.
fn rows() -> Vec<VowelRow> {
    let text = include_str!("../tests/vowels.toml");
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
    brightened(singer, 0.0, pitch, hertz)
}

fn brightened(singer: Singer, db: f64, pitch: f64, hertz: &[f64]) -> Vec<f64> {
    let mut tract = Throat::new(&singer, None, &mut Rng::new(1, 0));
    tract.brighten(db);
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
fn a_score_brightens_a_singer_above_the_first_formant() {
    let singer = singer(Part::Soprano, Vowel::Ee);
    let shape = singer.formants.expect("a row");
    let at = |db| brightened(singer.clone(), db, 100.0, &[shape[0][0], shape[2][0]]);
    let (plain, bright) = (at(0.0), at(6.0));
    let gained = |k: usize| 20.0 * (bright[k] / plain[k]).log10();
    assert!(gained(0).abs() < 0.3, "{}", gained(0));
    assert!((gained(1) - 6.0).abs() < 0.3, "{}", gained(1));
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
    sung(|layer| edit(layer.singer.as_mut().expect("the singer")))
}

/// The same with its layer to change.
fn sung(edit: impl Fn(&mut Layer)) -> Vec<f32> {
    let mut layer = Layer::new(Wave::Glottal);
    layer.freq = Some(Move::fixed(220.0));
    layer.hold = 1.0;
    let mut singer = singer(Part::Alto, Vowel::Ah);
    singer.waver = 0.0;
    layer.singer = Some(Box::new(singer));
    edit(&mut layer);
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

/// How strong `hertz` is in `x`.
fn tone(x: &[f32], hertz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, &x) in x.iter().enumerate() {
        let turn = TAU * hertz / RATE * n as f64;
        re += f64::from(x) * turn.cos();
        im += f64::from(x) * turn.sin();
    }
    re.hypot(im)
}

/// How many dB `a` is over `b`.
fn over(a: f64, b: f64) -> f64 {
    20.0 * (a / b).log10()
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
    let mut throat = Throat::new(&singer, None, &mut Rng::new(1, 0));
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

#[test]
fn a_scoop_is_no_step_to_join() {
    let mut singer = singer(Part::Alto, Vowel::Ah);
    (singer.waver, singer.join.over) = (0.0, 0.1);
    let mut throat = Throat::new(&singer, None, &mut Rng::new(1, 0));
    throat.begin(220.0, RATE);
    for n in 0..4800 {
        let left = 1.0 - f64::from(n) / 4800.0;
        throat.live(
            f64::from(n) / RATE,
            RATE,
            220.0 * (-left * left / 12.0).exp2(),
        );
        assert_eq!(throat.waver().off(0.0), 0.0, "sample {n}");
    }
}

#[test]
fn folds_that_shut_softly_tilt_the_pulse() {
    let (plain, soft) = (held(|_| {}), held(|s| s.glottis.tilt = 12.0));
    let lost = |hertz| {
        over(
            tone(&plain[12000..36000], hertz),
            tone(&soft[12000..36000], hertz),
        )
    };
    assert!(lost(220.0) < 1.0, "{}", lost(220.0));
    // The partial nearest 3000 Hz.
    assert!((lost(3080.0) - 12.0).abs() < 1.0, "{}", lost(3080.0));
}

#[test]
fn an_open_glottis_loosens_the_first_formant_and_never_clicks() {
    let plain = held(|_| {});
    // Its fourth partial is near the first formant.
    let wide = held(|s| s.glottis.widen = 600.0);
    let lost = over(
        tone(&plain[12000..36000], 880.0),
        tone(&wide[12000..36000], 880.0),
    );
    assert!((1.0..20.0).contains(&lost), "{lost}");
    let open = held(|s| (s.glottis.lift, s.glottis.widen) = (200.0, 600.0));
    let peak = |x: &[f32]| x.iter().fold(0.0_f32, |peak, x| peak.max(x.abs()));
    assert!(peak(&open) < 1.5 * peak(&plain));
    // A click would fill the top of the band.
    let top = |x: &[f32]| {
        (50..80)
            .map(|n| tone(&x[12000..36000], 220.0 * f64::from(n)))
            .sum()
    };
    let (plain, open): (f64, f64) = (top(&plain), top(&open));
    assert!(over(open, plain) < 6.0, "{}", over(open, plain));
}

#[test]
fn loudness_swings_with_the_vibrato() {
    let layer = |level: f64| {
        sung(|layer| {
            layer.vibrato = Some(Vibrato {
                depth: 0.0,
                rate: 5.0,
                after: 0.0,
            });
            let singer = layer.singer.as_mut().expect("the singer");
            (singer.swell, singer.swing.level) = (0.01, level);
        })
    };
    let swing = |x: &[f32]| {
        let levels = levels(x);
        let steps = levels.windows(2).map(|w| (w[1] - w[0]).abs());
        steps.sum::<f64>() / (levels.len() - 1) as f64
    };
    // A tenth of a second is half its swing.
    let (still, swung) = (swing(&layer(0.0)), swing(&layer(4.0)));
    assert!(still < 0.1 && swung > 2.0, "{still} {swung}");
}

#[test]
fn a_register_changes_the_voice_by_the_octave_and_at_its_turn() {
    let mut register = Register {
        at: 220.0,
        tilt: 6.0,
        ..Register::PLAIN
    };
    assert_eq!(by_pitch(&register, 220.0).1, 0.0);
    assert!((by_pitch(&register, 440.0).1 - 6.0).abs() < 1e-9);
    (register.turn, register.over, register.turn_ring) = (660.0, 0.5, -10.0);
    let ring = |pitch| by_pitch(&register, pitch).2;
    assert_eq!((ring(500.0), ring(900.0)), (0.0, -10.0));
    assert!((ring(660.0) + 5.0).abs() < 1e-9);
    // Heard: the same note, written low and written high.
    let high = held(|s| (s.register.at, s.register.tilt) = (110.0, 12.0));
    let plain = held(|_| {});
    let lost = over(
        tone(&plain[12000..36000], 3080.0),
        tone(&high[12000..36000], 3080.0),
    );
    assert!((lost - 12.0).abs() < 1.0, "{lost}");
}

/// A consonant written for an alto's mouth is moved to the singer's own, by their vowels as they
/// are sung: neither by their size alone nor by their part.
#[test]
fn a_singers_throat_is_told_by_their_vowels() {
    let sized = |part, size| Singer {
        size,
        ..singer(part, Vowel::Ah)
    };
    // The second formant of a d before "ah": the place is 2088 Hz, the vowel's share 0.42.
    let d = |singer: &Singer| {
        let vowel = singer.formants.expect("given")[1][0] * singer.size;
        0.42 * vowel + 0.58 * 2088.0 * singer.shorter(Part::Alto, &rows())
    };
    let woglinde = d(&sized(Part::Tenor, 1.3));
    assert!((woglinde / 1801.0 - 1.0).abs() < 0.06, "{woglinde}");
    let wellgunde = sized(Part::Alto, 0.92).shorter(Part::Alto, &rows());
    assert!((wellgunde - 0.92).abs() < 1e-9, "{wellgunde}");
    let bass = sized(Part::Bass, 1.0);
    let shorter = bass.shorter(Part::Alto, &rows());
    assert!((shorter - 0.747).abs() < 0.001, "{shorter}");
    // One of the five vowels sung a tenth higher than its row.
    let mut own = bass;
    (own.formants.iter_mut().flatten()).for_each(|formant| formant[0] *= 1.1);
    let moved = own.shorter(Part::Alto, &rows()) / shorter;
    assert!((moved - libm::pow(1.1, 0.2)).abs() < 1e-9, "{moved}");
}
