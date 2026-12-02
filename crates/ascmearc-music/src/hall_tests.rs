//! The hall in the rear speakers (#2452; docs/dev/music.md "The hall"): a piece with a hall
//! is the same front, to the bit, as without one, at every rate and under a hold; its rears are
//! the same bits in any cut into blocks, repeated under a hold, played again by a reset, and
//! ring on past a piece's end by the hall's tail; the hall travels packed and timed, and a
//! damaged one is refused; and golden hashes of the rears.

use std::fmt::Write;

use ascmearc_synth::stats::hash;
use ascmearc_synth::{Hall, Reverb};

use crate::pack::{Music, Piece};
use crate::render::{render, render_rears};
use crate::stream::MusicStream;
use crate::test_support::{ONE, THREE, clean, packed_with};
use crate::timed::{HEADER, Quality, Timed};

/// The shipped hall's shape (`data/sounds/mix.toml` holds the shipped numbers).
const HALL: Reverb = Reverb {
    size: 2.5,
    decay: 2.2,
    damp: 5000.0,
    mix: 0.5,
    width: 1.0,
};

/// Two voices over two bars at 120, one panned, looped with half a second of rest.
const TWO: &str =
    "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=120\nK:C\nV:A\nC D|E F|\nV:B\nC, D,|E, F,|\n";
const TWO_PERF: &str = "[[voice]]\nid = \"A\"\npatch = \"long\"\npan = -0.4\n[[voice]]\nid = \"B\"\npatch = \"sine\"\npan = 0.3\n\
     [loop]\nfrom = \"1\"\nrest = \"1/2\"\n";

fn with_hall(music: Music) -> Music {
    Music {
        hall: Some(HALL),
        ..music
    }
}

/// The front of a stream with rears, and its rears, each stereo.
fn apart(out: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let fours = out.as_chunks::<4>().0;
    (
        fours.iter().flat_map(|f| [f[0], f[1]]).collect(),
        fours.iter().flat_map(|f| [f[2], f[3]]).collect(),
    )
}

#[test]
fn the_front_is_the_piece_without_a_hall_to_the_bit() {
    let dry = packed_with(TWO, TWO_PERF, &Music::DEFAULT);
    let wet = packed_with(TWO, TWO_PERF, &with_hall(Music::DEFAULT));
    for rate in THREE {
        let quality = (rate, Quality::Auto);
        let frames = 3 * u64::from(rate);
        let plain = render(&dry, quality, &[512], frames).expect("it renders");
        let (out, rears) =
            render_rears(&wet, quality, &[333, 1, 4096], frames).expect("it renders");
        assert!(rears, "a hall has rears");
        let (front, back) = apart(&out);
        assert!(front == plain, "{rate} Hz: the front as without a hall");
        assert!(render(&wet, quality, &[512], frames).expect("it renders") == plain);
        clean(&back);
        let (left, right): (Vec<f32>, Vec<f32>) =
            back.as_chunks::<2>().0.iter().map(|&[l, r]| (l, r)).unzip();
        assert!(left.iter().any(|&x| x != 0.0), "the hall answers");
        assert!(left != right, "each rear its own room");
    }
}

#[test]
fn the_rears_are_the_same_in_any_cut_and_under_a_hold() {
    let wet = packed_with(TWO, TWO_PERF, &with_hall(Music::DEFAULT));
    let frames = 2 * 48_000;
    let whole = render_rears(&wet, (48_000, Quality::Auto), &[frames as usize], frames)
        .expect("it renders")
        .0;
    for blocks in [&[1][..], &[333, 7], &[255, 256, 257], &[4096]] {
        let out = render_rears(&wet, (48_000, Quality::Auto), blocks, frames).expect("renders");
        assert!(out.0 == whole, "{blocks:?}");
    }
    // Under a hold, each frame (the rears too) is the lower rate's, repeated.
    let piece = Piece::read(&wet).expect("it reads");
    let held = packed_with(
        TWO,
        TWO_PERF,
        &with_hall(Music {
            budget: piece.costs[0] * 48,
            least_rate: 8_000,
            ..Music::DEFAULT
        }),
    );
    let low = render_rears(&held, (48_000, Quality::Auto), &[512], frames)
        .expect("it renders")
        .0;
    for k in [2_u32, 3] {
        let rate = 48_000 * k;
        let timed = Timed::build(&held, rate, Quality::Auto).expect("it times");
        assert_eq!((timed.rate(), timed.hold()), (48_000, k));
        let out = render_rears(
            &held,
            (rate, Quality::Auto),
            &[333, 1, 4096],
            frames * u64::from(k),
        )
        .expect("it renders")
        .0;
        for (n, frame) in out.as_chunks::<4>().0.iter().enumerate() {
            let at = n / k as usize;
            assert_eq!(frame[..], low[4 * at..4 * at + 4], "hold {k}, frame {n}");
        }
    }
}

#[test]
fn a_reset_plays_the_hall_again_from_silence() {
    let wet = packed_with(TWO, TWO_PERF, &with_hall(Music::DEFAULT));
    let timed = Timed::build(&wet, 48_000, Quality::Auto).expect("it times");
    let mut stream = MusicStream::new(timed).expect("it plays");
    assert!(stream.rears());
    let mut first = vec![0.0; 4 * 60_000];
    stream.render(&mut first);
    stream.reset();
    let mut again = vec![0.0; 4 * 60_000];
    stream.render(&mut again);
    assert!(first == again);
}

#[test]
fn a_piece_with_no_loop_ends_after_its_halls_tail() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nC D|\n";
    let wet = packed_with(abc, ONE, &with_hall(Music::DEFAULT));
    let timed = Timed::build(&wet, 48_000, Quality::Auto).expect("it times");
    let end = timed.end() + Hall::tail(&HALL, 48_000.0);
    let out = render_rears(&wet, (48_000, Quality::Auto), &[1000], 10 * 48_000)
        .expect("it renders")
        .0;
    assert_eq!(out.len() as u64, 4 * end.next_multiple_of(1000));
    // Its rears ring on past the notes' end.
    let (_, back) = apart(&out);
    let after = 2 * timed.end() as usize;
    assert!(back[after..].iter().any(|&x| x != 0.0));
}

#[test]
fn the_hall_travels_packed_and_timed_and_a_damaged_one_is_refused() {
    let wet = packed_with(TWO, TWO_PERF, &with_hall(Music::DEFAULT));
    assert_eq!(Piece::read(&wet).expect("it reads").music.hall, Some(HALL));
    let timed = Timed::build(&wet, 48_000, Quality::Auto).expect("it times");
    assert_eq!(timed.hall(), Some(HALL));
    let dry = packed_with(TWO, TWO_PERF, &Music::DEFAULT);
    assert_eq!(Piece::read(&dry).expect("it reads").music.hall, None);
    assert_eq!(
        Timed::build(&dry, 48_000, Quality::Auto)
            .expect("it times")
            .hall(),
        None
    );
    // The packed hall's byte follows the players' numbers: the kind (2), the voices (4), the
    // budget (8), the least rate (4), three `f64` (24), the tiers (8), the players (64).
    let at = 2 + 4 + 8 + 4 + 24 + 8 + 64;
    assert_eq!(wet[at], 1);
    assert_eq!(dry[at], 0);
    let mut damaged = wet.clone();
    damaged[at] = 2;
    assert!(Piece::read(&damaged).is_err());
    // A decay of 9 s (out of its range), in the first number's place after the byte + 8.
    let mut long = wet.clone();
    long[at + 9..at + 17].copy_from_slice(&9.0_f64.to_le_bytes());
    assert!(Piece::read(&long).is_err());
    // And in the timed score: its byte is the header's last but forty.
    let bytes = timed.bytes().to_vec();
    let hall_at = HEADER - 41;
    assert_eq!(bytes[hall_at], 1);
    let mut damaged = bytes.clone();
    damaged[hall_at] = 7;
    assert!(Timed::new(damaged).is_err());
    let mut wide = bytes;
    wide[hall_at + 33..hall_at + 41].copy_from_slice(&3.0_f64.to_le_bytes());
    assert!(Timed::new(wide).is_err());
}

#[test]
fn the_rears_render_to_the_same_bits() {
    let wet = packed_with(TWO, TWO_PERF, &with_hall(Music::DEFAULT));
    let mut text = String::new();
    for rate in THREE {
        let out = render_rears(&wet, (rate, Quality::Auto), &[512], 2 * u64::from(rate))
            .expect("it renders")
            .0;
        let (front, back) = apart(&out);
        writeln!(
            text,
            "{rate}: front {:016x} rears {:016x}",
            hash(&front),
            hash(&back)
        )
        .expect("a string");
    }
    insta::assert_snapshot!(text);
}
