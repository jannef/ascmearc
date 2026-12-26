//! The networks' voices in a stream: where their breaths sound, that the samples are the same
//! however they are asked for, round a loop and from a mark, and what is refused.

use super::*;
use crate::MusicStream;
use crate::networks_tests::{HEAD, WORDS, alphabet};
use crate::packed::{PlaybackLimits, pack_sung};
use crate::playback::Playback;
use crate::sing::tests::artist;
use crate::test_support::{patches, score};
use crate::timed::Quality;

const HZ: u32 = 8000;

fn stream(abc: &str, perf: &str) -> MusicStream<Vec<u8>> {
    let score = score(&format!("{HEAD}{abc}"), &format!("{WORDS}{perf}"));
    let playback = Playback::default().network("1", "someone");
    let limits = PlaybackLimits::DEFAULT;
    let packed = pack_sung(&score, &playback, &patches(), &limits, &alphabet()).expect("it packs");
    let timed = TimedScore::build(&packed, HZ, Quality::Auto).expect("it is timed");
    MusicStream::new(TimedScore::new(timed.bytes().to_vec()).expect("it reads"))
        .expect("it streams")
}

fn sung(abc: &str, perf: &str) -> MusicStream<Vec<u8>> {
    let artists = Artists::from([("someone".into(), artist(true))]);
    (stream(abc, perf).sung_by(Arc::new(artists), 2)).expect("it is sung")
}

/// So many seconds of a stream, in blocks of so many frames.
fn heard(stream: &mut MusicStream<Vec<u8>>, seconds: f64, block: usize) -> Vec<f32> {
    let mut out = vec![0.0; 2 * (seconds * f64::from(HZ)) as usize];
    out.chunks_mut(2 * block).for_each(|block| {
        stream.render(block);
    });
    out
}

fn loud(out: &[f32], from: f64, to: f64) -> f32 {
    let at = |seconds: f64| 2 * (seconds * f64::from(HZ)) as usize;
    let part = &out[at(from)..at(to)];
    (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt()
}

/// Two breaths, from 1 s to 2 s and from 3 s to 4 s.
const TWO: &str = "z C z E|\nw: a ma\n";

#[test]
fn a_breath_sounds_where_it_is_written() {
    let mut stream = sung(TWO, "");
    let out = heard(&mut stream, 5.0, 480);
    assert!(out.iter().all(|x| x.is_finite()));
    let there = loud(&out, 1.2, 1.8).min(loud(&out, 3.2, 3.8));
    let silent = [(0.0, 0.7), (2.4, 2.7), (4.5, 5.0)].map(|(a, b)| loud(&out, a, b));
    assert!(there > 1e-3, "{there}");
    assert!(
        silent.iter().all(|x| *x < there / 100.0),
        "{silent:?} beside {there}"
    );
    // It says when it is over, and not while something sounds.
    assert!(!stream.render(&mut [0.0; 2]));
    let mut stream = sung(TWO, "");
    heard(&mut stream, 3.5, 480);
    assert!(stream.render(&mut [0.0; 2]));
}

#[test]
fn the_blocks_do_not_matter() {
    let of = |block| heard(&mut sung(TWO, "pan = 0.5\n"), 5.0, block);
    let sure = of(480);
    assert!(sure == of(37) && sure == of(40_000));
}

#[test]
fn its_loudness_and_its_pan_are_the_pieces() {
    let of = |perf: &str| heard(&mut sung(TWO, perf), 5.0, 480);
    let side =
        |out: &[f32], k: usize| -> Vec<f32> { out[k..].iter().step_by(2).copied().collect() };
    let whole = of("");
    assert!(side(&whole, 0) == side(&whole, 1));
    let softer = of("gain = -20.0\n");
    for (a, b) in whole.iter().zip(&softer) {
        assert!((0.1 * a - b).abs() < 1e-6 + 1e-4 * a.abs(), "{a}, {b}");
    }
    let left = of("pan = -1.0\n");
    assert!(side(&left, 0).iter().any(|x| *x != 0.0));
    assert!(side(&left, 1).iter().all(|x| x.abs() < 1e-9));
    // A listener with one loudspeaker hears it as from the middle.
    let mut mono = sung(TWO, "pan = -1.0\n");
    mono.set_mono(true);
    assert!(heard(&mut mono, 5.0, 480) == whole);
}

/// A performance is kept, so a loop asks the performer for nothing, and every pass is the same.
#[test]
fn a_pass_is_the_one_before() {
    let mut stream = sung(TWO, "[loop]\nfrom = \"1\"\nrest = \"1/1\"\n");
    let out = heard(&mut stream, 15.0, 480);
    // Of 5 s each, but for the beginning, where the one before still rings.
    let pass = |k: usize| &out[(10 * k + 1) * HZ as usize..][..9 * HZ as usize];
    assert!(pass(0).iter().any(|x| *x != 0.0));
    assert!(pass(0) == pass(1) && pass(1) == pass(2));
}

#[test]
fn from_a_mark_it_sings_on() {
    let whole = heard(&mut sung(TWO, ""), 5.0, 480);
    let mut stream = sung(TWO, "");
    heard(&mut stream, 1.5, 480);
    let mark = stream.mark();
    let from = 2 * 12_000;
    let mut anew = sung(TWO, "");
    anew.reset_at(mark).expect("the mark holds");
    for stream in [&mut stream, &mut anew] {
        assert!(heard(stream, 3.5, 480) == whole[from..]);
    }
    stream.reset();
    assert!(heard(&mut stream, 5.0, 480) == whole);
}

#[test]
fn what_nobody_can_sing_is_refused() {
    assert!(stream(TWO, "").sung_by(Arc::default(), 2).is_err());
    let mut short = artist(true);
    short.manner = Vec::new();
    let shape = ascmearc_neural::Shape {
        manner: 9,
        ..short.performer.shape()
    };
    short.performer =
        Arc::new(ascmearc_neural::Performer::new(shape, &vec![0.1; shape.weights()]).unwrap());
    let artists = Artists::from([("someone".into(), short)]);
    assert!(stream(TWO, "").sung_by(Arc::new(artists), 2).is_err());
    // Without its artists it is silent.
    assert!(
        heard(&mut stream(TWO, ""), 5.0, 480)
            .iter()
            .all(|x| *x == 0.0)
    );
}

#[test]
fn the_oldest_performance_goes_first() {
    let mut kept = Kept::default();
    let moment = ascmearc_neural::Moment {
        key: 60.0,
        level: 0.0,
        bright: 0.0,
    };
    let many = KEPT / size_of_val(&moment) / 2;
    for breath in 0..4 {
        let moments = vec![moment; many];
        kept.keep(
            breath,
            Performance {
                first: 0.0,
                moments,
            },
        );
        assert!(kept.bytes <= KEPT);
    }
    let left: Vec<_> = kept.all.keys().copied().collect();
    assert_eq!(left, [2, 3]);
}
