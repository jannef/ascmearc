//! A singer: the tract against the published formants, the mouth that follows the note, and the
//! glottal pulse.

use core::f64::consts::TAU;

use crate::check::{Problem, validate};
use crate::osc::glottal;
use crate::singer::{Tract, shape};
use crate::sound::{Layer, Limits, Move, Part, Singer, Sound, Vowel, Wave};

const RATE: f64 = 48000.0;

fn singer(part: Part, vowel: Vowel) -> Singer {
    Singer {
        part,
        vowel,
        ring: 0.0,
        top: -60.0,
        mouth: 0.0,
        tuning: 10.0,
        late: 0.05,
        swell: 0.5,
        waver: 5.0,
        size: 1.0,
        partial: 1.0,
        growl: 0.0,
    }
}

/// The tract's gain at each of `hertz`, singing a note of `pitch`: its answer to one click.
fn gains(singer: Singer, pitch: f64, hertz: &[f64]) -> Vec<f64> {
    let mut tract = Tract::<1>::new(singer);
    tract.sing(pitch, RATE);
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
        for vowel in [Vowel::Ah, Vowel::Ooh] {
            let shape = shape(part, vowel);
            let hertz = shape.map(|[freq, _, _]| freq);
            let gains = gains(singer(part, vowel), 100.0, &hertz);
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
    let wave = |n: usize| glottal(n as f64 / count as f64, 1e-9, 0.6);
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
        layer.singer = Some(singer);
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
        ("singer.growl", |s| s.growl = 1.1),
    ] {
        assert_eq!(refused(Wave::Glottal, edit), Some((field, false)));
    }
}
