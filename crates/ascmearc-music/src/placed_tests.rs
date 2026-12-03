//! A piece placed in the world (#2457; docs/dev/music.md "A piece placed in the world"): a
//! performance joined in the middle by the time since its start ([`Cursor::at`] folding a mark
//! past the first part into its pass, `Origins::pass_of`), and the stream's balance and muffle
//! ([`MusicStream::set_pan`], [`MusicStream::set_muffle`]), which leave a stream never placed untouched.

use crate::Quality;
use crate::cursor::{Mark, Part};
use crate::stream::MusicStream;
use crate::test_support::{ONE, THREE, clean, packed, packed_on};
use crate::timed::TimedScore;

/// The pickup's fixture (as `stream_tests.rs`'s): the lead is a second, a pass 4.5 s.
const LEAD: &str = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nG|C D|E F|\n";

/// Two voices, one panned, looped: as `stream_tests.rs`'s fade, without its lanes.
const TWO: &str =
    "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=120\nK:C\nV:A\nC D|E F|\nV:B\nC, D,|E, F,|\n";
const TWO_PERF: &str = "[[voice]]\nid = \"A\"\n[[voice]]\nid = \"B\"\npan = 0.3\n\
     [loop]\nfrom = \"1\"\nrest = \"1/2\"\n";

fn lead_perf() -> String {
    format!("{ONE}[loop]\nfrom = \"1\"\nrest = \"1/2\"\n")
}

/// A mark `micros` microseconds into the first part.
fn since(micros: u64) -> Mark {
    Mark {
        part: Part::First,
        frames: micros,
        rate: 1_000_000,
    }
}

#[test]
fn a_mark_past_the_first_part_is_the_pass_that_time_falls_in() {
    let packed = packed(LEAD, &lead_perf());
    for rate in THREE {
        let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
        // 1 s of lead, three passes of 4.5 s, and 2.3 s into the fourth.
        let joined = since(1_000_000 + 3 * 4_500_000 + 2_300_000);
        let later = Mark {
            part: Part::Later,
            frames: 2_300_000,
            rate: 1_000_000,
        };
        let mut a = MusicStream::at(timed.clone(), joined).expect("it joins");
        let mut b = MusicStream::at(timed.clone(), later).expect("it resumes");
        assert_eq!(a.cursor().pass(), 1, "{rate}");
        let (mut x, mut y) = (vec![0.0; 2 * 30_000], vec![0.0; 2 * 30_000]);
        for _ in 0..12 {
            a.render(&mut x);
            b.render(&mut y);
            assert!(x == y, "{rate}");
        }
        clean(&x);
        // In the lead or the first pass it is the first part's, as before.
        let stream = MusicStream::at(timed.clone(), since(3_000_000)).expect("it joins");
        assert_eq!(stream.cursor().pass(), 0);
        assert_eq!(stream.cursor().position(), 3 * u64::from(rate));
        // `reset_at` is `at`, in place.
        let mut again = MusicStream::new(timed.clone()).expect("it plays");
        again.render(&mut x);
        again.reset_at(joined).expect("it joins");
        let mut fresh = MusicStream::at(timed, joined).expect("it joins");
        again.render(&mut x);
        fresh.render(&mut y);
        assert!(x == y, "{rate}");
    }
}

#[test]
fn pass_of_is_the_cursors_turns() {
    // A pass of 1 + 1/7 s, so the carry comes round now and then.
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/8\nQ:1/4=120\nK:C\nG|C D E F|\n";
    let perf = "[[voice]]\nid = \"1\"\n[loop]\nfrom = \"1\"\nrest = \"1/7\"\n";
    let packed = packed_on(abc, perf, "short");
    for rate in [8_000, 44_100] {
        let o = TimedScore::build(&packed, rate, Quality::Auto)
            .expect("it times")
            .origins();
        assert_eq!(o.pass_of(0), (0, o.origin));
        let (mut origin, mut carry) = (o.origin, o.carry);
        for k in 1..200_u64 {
            let before = origin;
            (origin, carry) = o.turn(origin, carry);
            assert_eq!(o.pass_of(origin), (k, origin), "{rate}: {k}");
            assert_eq!(o.pass_of(origin - 1), (k - 1, before), "{rate}: {k}");
        }
    }
}

#[test]
fn a_placed_stream_is_balanced_and_muffled_and_an_unplaced_one_untouched() {
    let packed = packed(TWO, TWO_PERF);
    let timed = TimedScore::build(&packed, 48_000, Quality::Auto).expect("it times");
    let mut plain = MusicStream::new(timed.clone()).expect("it plays");
    let mut centred = MusicStream::new(timed.clone()).expect("it plays");
    // The middle and no muffle, asked for: the same bits as a stream never placed.
    centred.set_pan(0.0);
    centred.set_muffle(0.0);
    let (mut x, mut y) = (vec![0.0; 2 * 48_000], vec![0.0; 2 * 48_000]);
    plain.render(&mut x);
    centred.render(&mut y);
    assert!(x == y);
    // Hard left: the right ear silent once the balance has arrived.
    let mut left_only = MusicStream::new(timed.clone()).expect("it plays");
    left_only.set_pan(-1.0);
    left_only.render(&mut y);
    assert!(y.as_chunks::<2>().0[4_800..].iter().all(|p| p[1] == 0.0));
    assert!(y.iter().any(|&v| v != 0.0));
    // Muffled, then not: the filter is let go, and the stream is the plain one's again.
    let mut muffled = MusicStream::new(timed).expect("it plays");
    muffled.set_muffle(1200.0);
    let mut z = vec![0.0; 2 * 48_000];
    muffled.render(&mut z);
    clean(&z);
    assert!(z != x);
    muffled.set_muffle(0.0);
    muffled.render(&mut z);
    plain.render(&mut x);
    assert!(z[48_000..] == x[48_000..]);
    // A reset puts it back in the middle.
    muffled.set_pan(1.0);
    muffled.reset();
    plain.reset();
    muffled.render(&mut z);
    plain.render(&mut x);
    assert!(z == x);
}
