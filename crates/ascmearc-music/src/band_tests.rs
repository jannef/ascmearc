//! The band: a stream whose voices threads render is a single thread's stream to the
//! bit, at 1, 2, and many threads, from its start and from a mark, at every tier, over a
//! loop's turn, at the rates the goldens are held at and one that is held.

use alloc::sync::Arc;

use crate::band::Band;
use crate::cursor::{Mark, Part};
use crate::packed::PlaybackLimits;
use crate::stream::MusicStream;
use crate::test_support::{THREE, clean, packed_by, play};
use crate::timed::{Quality, TimedScore};

/// A section of eight over a chord, a lone voice, and a long patch's tails, looped with a rest
/// short enough that tails ring over the turn.
fn piece() -> Vec<u8> {
    packed_with_music(&PlaybackLimits::DEFAULT)
}

/// `frames` of a stream of `timed` (from `mark`), in blocks of `block`, by a band of
/// `threads`, or in turn with `None`.
fn stream(
    timed: &TimedScore<Arc<[u8]>>,
    mark: Option<Mark>,
    threads: Option<usize>,
    (frames, block): (usize, usize),
) -> Vec<f32> {
    let mut out = vec![0.0_f32; 2 * frames];
    match threads {
        None => {
            let mut stream = match mark {
                None => MusicStream::new(timed.clone()),
                Some(mark) => MusicStream::at(timed.clone(), mark),
            }
            .expect("a stream");
            for piece in out.chunks_mut(2 * block) {
                assert!(stream.render(piece));
            }
        }
        Some(n) => {
            let band = Band::new(n);
            assert_eq!(band.threads(), n);
            let mut stream = MusicStream::with_crew(timed.clone(), mark, band).expect("a stream");
            for piece in out.chunks_mut(2 * block) {
                assert!(stream.render(piece));
            }
        }
    }
    clean(&out);
    out
}

#[test]
fn a_band_plays_a_single_threads_bits() {
    let packed = piece();
    for rate in THREE {
        for quality in [Quality::Tier(0), Quality::Tier(2), Quality::MAX] {
            let timed = TimedScore::build(&packed, rate, quality)
                .expect("it times")
                .shared();
            // Past the loop's turn: the piece is 2 bars of 1.6 s and its rest.
            let frames = 4 * rate as usize;
            let alone = stream(&timed, None, None, (frames, 512));
            assert!(alone.iter().any(|&x| x != 0.0));
            // How the voices are shared hangs on the threads and the block, what a voice makes on
            // the rate and the tier: every pair of the one at one of the other, and one at every.
            let all = [1, 2, 3, 8].map(|threads| [(threads, 512), (threads, 97)]);
            let ways = if (rate, quality) == (THREE[1], Quality::MAX) {
                all.as_flattened()
            } else {
                &[(3, 97)]
            };
            for &(threads, block) in ways {
                let band = stream(&timed, None, Some(threads), (frames, block));
                assert!(
                    alone == band,
                    "{rate} Hz, {quality:?}, {threads} threads, blocks of {block}"
                );
            }
            let mark = Mark {
                part: Part::First,
                frames: u64::from(timed.rate()),
                rate: timed.rate(),
            };
            let resumed = stream(&timed, Some(mark), None, (rate as usize, 512));
            let band = stream(&timed, Some(mark), Some(4), (rate as usize, 512));
            assert!(resumed == band, "{rate} Hz, {quality:?}, from a mark");
        }
    }
}

#[test]
fn a_band_plays_a_held_rate_and_shares_its_threads() {
    // A budget under the piece at 96 kHz: timed at 48 kHz, each frame held twice.
    let packed = piece();
    let p = crate::packed::PackedPiece::read(&packed).expect("it reads");
    let music = PlaybackLimits {
        budget: p.costs[0] * 60,
        ..PlaybackLimits::DEFAULT
    };
    let packed = packed_with_music(&music);
    let timed = TimedScore::build(&packed, 96_000, Quality::Tier(0))
        .expect("it times")
        .shared();
    assert_eq!(timed.rate_divisor(), 2);
    let frames = 96_000;
    let alone = stream(&timed, None, None, (frames, 300));
    // Two streams on one band, rendered in turn, as a crossfade's are.
    let band = Band::new(3);
    let mut a = MusicStream::with_crew(timed.clone(), None, band.clone()).expect("a stream");
    let mut b = MusicStream::with_crew(timed.clone(), None, band).expect("a stream");
    let (mut out_a, mut out_b) = (vec![0.0_f32; 2 * frames], vec![0.0_f32; 2 * frames]);
    for (x, y) in out_a.chunks_mut(600).zip(out_b.chunks_mut(600)) {
        a.render(x);
        b.render(y);
    }
    assert!(alone == out_a && alone == out_b);
}

#[test]
fn a_limited_band_plays_a_single_threads_bits() {
    let band = Band::<Arc<[u8]>>::new(8);
    assert_eq!(band.limited(0).threads(), 1);
    assert_eq!(band.limited(3).threads(), 3);
    assert_eq!(band.limited(20).threads(), 8);
    let packed = piece();
    let timed = TimedScore::build(&packed, 48_000, Quality::MAX)
        .expect("it times")
        .shared();
    let frames = 48_000;
    let alone = stream(&timed, None, None, (frames, 240));
    for threads in [1, 2, 5] {
        let mut stream =
            MusicStream::with_crew(timed.clone(), None, band.limited(threads)).expect("a stream");
        let mut out = vec![0.0_f32; 2 * frames];
        for piece in out.chunks_mut(2 * 240) {
            assert!(stream.render(piece));
        }
        assert!(alone == out, "{threads} of the band's 8 threads");
    }
}

#[test]
fn the_costliest_scene_says_how_many_budgets_a_programme_costs() {
    use crate::scenes::{Reel, bind};
    let packed = piece();
    let cost = crate::packed::PackedPiece::read(&packed)
        .expect("it reads")
        .costs;
    let max = cost.len() - 1;
    let unit = f64::from(ascmearc_synth::cost::UNIT);
    // The default budget holds the little piece many times over; one that Max at 96 kHz is
    // two and a half of needs three.
    let tight = (cost[max] as f64 * 96_000.0 / unit / 2.5) as u64;
    let scenes = [(PlaybackLimits::DEFAULT.budget, 1), (tight, 3)].map(|(budget, want)| {
        let music = PlaybackLimits {
            budget,
            ..PlaybackLimits::DEFAULT
        };
        let packed = packed_with_music(&music);
        let reel = Reel::new(&packed, 96_000, Quality::MAX).expect("a piece");
        assert_eq!(reel.budgets(), want, "a budget of {budget}");
        packed
    });
    // Known before anything is timed, whichever scene it is.
    let [light, dear] = scenes.each_ref().map(|scene| &scene[..]);
    for programme in [[light, dear], [dear, light]] {
        let reel = Reel::new(&bind(&programme), 96_000, Quality::MAX).expect("a programme");
        assert_eq!(reel.budgets(), 3);
    }
}

/// Each helper calls the band's `start` once, first (the host raises its priority).
#[test]
fn each_helper_calls_start_first() {
    use core::sync::atomic::{AtomicUsize, Ordering};
    static STARTED: AtomicUsize = AtomicUsize::new(0);
    let band = Band::<Vec<u8>>::with_start(4, || {
        STARTED.fetch_add(1, Ordering::SeqCst);
    });
    let helpers = band.threads() - 1;
    drop(band);
    assert_eq!(STARTED.load(Ordering::SeqCst), helpers);
}

/// [`piece`] packed with `music`'s numbers.
fn packed_with_music(music: &PlaybackLimits) -> Vec<u8> {
    let abc = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/8\nQ:1/4=150\nK:C\nV:S\n[CEG]2 [DFA]2 [EGB]2 [CEG]2|\
               [FAc]4 [GBd]4|\nV:L\nc d e f g a b c'|C,8|\nV:T\nE,4 G,4|A,8|\n";
    let perf = "[[voice]]\nid = \"S\"\nplayers = 8\npan = -0.4\n\
                [[voice]]\nid = \"L\"\npan = 0.5\n\
                [[voice]]\nid = \"T\"\n\
                [loop]\nfrom = \"1\"\nrest = \"1/8\"\n";
    let playback = play(&[("S", "sine"), ("L", "short"), ("T", "long")]);
    packed_by(abc, perf, &playback, music)
}
