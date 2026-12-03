//! The stream against design §10.2, §10.3, §11.5, §11.6, and §15.4: the first pass is the
//! second, a lead, tails across the turn, blocks that do not matter, a hold that is repetition,
//! the turn that does not drift, a stream resumed from a mark, mono, and golden hashes.

use crate::Quality;
use std::fmt::Write;

use ascmearc_synth::stats::hash;
use proptest::prelude::*;

use super::*;
use crate::clock::Origins;
use crate::cursor::Part;
use crate::packed::{PackedPiece, PlaybackLimits};
use crate::render::render;
use crate::test_support::{ONE, THREE, clean, left, packed, packed_on, packed_with, score};

/// Two voices over two bars of 2/4 at 120 (two seconds), looped from the start with half a
/// second of rest: voice B fades to −60 dB by the end on a lane, voice A pans across on another
/// and swells on a hairpin held to the end. Nothing rings across the turn.
const FADE: &str = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=120\nK:C\nV:A\n!p!C !<(!D|E F!<)!|\nV:B\nC, D,|E, F,|\n";
const FADE_PERF: &str = "[[voice]]\nid = \"A\"\n[[voice]]\nid = \"B\"\npan = 0.3\n\
     [[lane]]\nvoices = [\"B\"]\nparam = \"gain\"\npoints = [{ at = \"1\", value = 0.0 }, { at = \"end\", value = -60.0 }]\n\
     [[lane]]\nvoices = [\"A\"]\nparam = \"pan\"\npoints = [{ at = \"1\", value = -0.5 }, { at = \"end\", value = 0.5 }]\n\
     [loop]\nfrom = \"1\"\nrest = \"1/2\"\n";

/// The pickup's fixture (as `timed_tests.rs`'s): the lead is a second, a pass 4.5 s.
const LEAD: &str = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nG|C D|E F|\n";

fn lead_perf() -> String {
    format!("{ONE}[loop]\nfrom = \"1\"\nrest = \"1/2\"\n")
}

/// Frames `[from, from + n)` of an interleaved buffer.
fn frames(out: &[f32], from: usize, n: usize) -> &[f32] {
    &out[2 * from..2 * (from + n)]
}

#[test]
fn the_first_pass_is_the_second_and_the_third() {
    let packed = packed(FADE, FADE_PERF);
    for rate in THREE {
        let q = (5 * rate / 2) as usize;
        let out =
            render(&packed, (rate, Quality::Auto), &[1000], 3 * q as u64).expect("it renders");
        clean(&out);
        let pass = |k: usize| frames(&out, k * q, q);
        assert!(pass(0) == pass(1), "{rate}");
        assert!(pass(1) == pass(2), "{rate}");
        // Not two silences: each pass sounds, and B's first note is loud in pass 1 too.
        let loudest = |s: &[f32]| s.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
        assert!(loudest(frames(&out, q, rate as usize / 4)) > 0.01, "{rate}");
    }
}

#[test]
fn the_lead_is_played_once() {
    let packed = packed(LEAD, &lead_perf());
    for rate in THREE {
        let (lead, q) = (rate as usize, 9 * rate as usize / 2);
        let out = render(
            &packed,
            (rate, Quality::Auto),
            &[512, 3000],
            (lead + 3 * q) as u64,
        )
        .expect("it renders");
        clean(&out);
        let pass = |k: usize| frames(&out, lead + k * q, q);
        // The pickup sounds before bar 1.
        assert!(frames(&out, 0, lead).iter().any(|&x| x != 0.0));
        // From `from` on, pass 0 is pass 1 (the pickup's tail is over before it), and 1 is 2.
        assert!(pass(0) == pass(1), "{rate}");
        assert!(pass(1) == pass(2), "{rate}");
        // The second before each later pass is the rest's silence: no pickup again.
        for k in 1..3 {
            let before = lead + k * q - rate as usize / 2;
            assert!(
                frames(&out, before, rate as usize / 2)
                    .iter()
                    .all(|&x| x == 0.0)
            );
        }
    }
}

/// Four quarters at 60, the last on a patch whose 0.4 s decay rings past the turn.
fn tails(rest: &str, notes: &str) -> (String, String) {
    let abc = format!("%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n{notes}\n");
    let perf = format!("[[voice]]\nid = \"1\"\n[loop]\nfrom = \"1\"\nrest = {rest}\n");
    (abc, perf)
}

#[test]
fn a_tail_across_a_whole_turn_is_the_only_difference() {
    let (abc, perf) = tails("0", "C D|E F|");
    let (lone, lone_perf) = tails("0", "z2|z F|");
    let (packed, alone) = (
        packed_on(&abc, &perf, "long"),
        packed_on(&lone, &lone_perf, "long"),
    );
    for rate in THREE {
        let q = 4 * rate as usize;
        let out = render(&packed, (rate, Quality::Auto), &[640], 3 * q as u64).expect("it renders");
        let tail = render(&alone, (rate, Quality::Auto), &[640], 3 * q as u64).expect("it renders");
        clean(&out);
        let pass = |k: usize| frames(&out, k * q, q);
        assert!(pass(1) == pass(2), "{rate}");
        assert!(pass(0) != pass(1), "{rate}");
        // Pass 1 is pass 0 with the last note's tail under it, and nothing else.
        // The lone note's own tail under pass 1's first second; its own note comes later.
        let second = 2 * rate as usize;
        let ring = |k: usize| if k < second { tail[2 * q + k] } else { 0.0 };
        let mut differs = 0;
        for k in 0..2 * q {
            let (zero, one) = (pass(0)[k], pass(1)[k]);
            assert!((one - (zero + ring(k))).abs() <= 1e-6, "{rate}: {k}");
            if zero != one {
                differs = differs.max(k / 2);
            }
        }
        // Only while the tail rings: under half a second.
        assert!(differs > 0 && differs < q / 8, "{rate}: {differs}");
    }
}

#[test]
fn a_tail_across_a_turn_that_is_not_whole_leaves_each_voice_the_same() {
    // A rest of 1/11 s: no pass is a whole number of samples at these rates.
    for notes in ["C z|z z|", "z2|z F|"] {
        let (abc, perf) = tails("\"1/11\"", notes);
        let packed = packed_on(&abc, &perf, "long");
        for rate in THREE {
            let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
            let o = timed.origins();
            assert_ne!(o.r, 0, "{rate}");
            let (o1, c1) = o.turn(o.origin, o.carry);
            let (o2, _) = o.turn(o1, c1);
            let (o1, o2) = (o1 as usize, o2 as usize);
            let at = timed.at(0) as usize;
            let life = timed.life(0) as usize;
            let out = render(
                &packed,
                (rate, Quality::Auto),
                &[999],
                (o2 + 2 * o.q as usize) as u64,
            )
            .expect("it renders");
            assert!(
                frames(&out, o1 + at, life) == frames(&out, o2 + at, life),
                "{notes} {rate}"
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 12, ..ProptestConfig::default() })]

    /// Design §15.4, "Blocks do not matter": any cut into blocks, cuts on the turn among them,
    /// with a hold of 1 and of 3, gives the bits of one block.
    #[test]
    fn blocks_do_not_matter(
        sizes in prop::collection::vec(1_usize..4096, 1..12),
        held in any::<bool>(),
    ) {
        let piece = PackedPiece::read(&packed(FADE, FADE_PERF)).expect("it reads");
        // A device at 144 kHz with a budget of 48 kHz's: a hold of 3.
        let music = PlaybackLimits { budget: piece.costs[0] * 48, ..PlaybackLimits::DEFAULT };
        let (packed, rate) = if held {
            (packed_with(FADE, FADE_PERF, &music), 144_000)
        } else {
            (packed(FADE, FADE_PERF), 48_000)
        };
        // A pass and a half: the turn among the cuts.
        let n = 3 * 5 * u64::from(rate) / 4;
        let whole = render(&packed, (rate, Quality::Auto), &[n as usize], n).expect("it renders");
        let cut = render(&packed, (rate, Quality::Auto), &sizes, n).expect("it renders");
        prop_assert!(whole == cut);
    }
}

#[test]
fn a_cut_on_the_turn_changes_nothing() {
    let packed = packed(FADE, FADE_PERF);
    let q = 5 * 48_000 / 2;
    let n = 3 * q as u64;
    let whole = render(&packed, (48_000, Quality::Auto), &[n as usize], n).expect("it renders");
    for blocks in [[q, q], [q - 1, 1], [q + 1, 7]] {
        assert!(render(&packed, (48_000, Quality::Auto), &blocks, n).expect("it renders") == whole);
    }
}

#[test]
fn a_hold_is_repetition() {
    let piece = PackedPiece::read(&packed(FADE, FADE_PERF)).expect("it reads");
    let music = PlaybackLimits {
        budget: piece.costs[0] * 48,
        least_rate: 8_000,
        ..PlaybackLimits::DEFAULT
    };
    let low = render(
        &packed(FADE, FADE_PERF),
        (48_000, Quality::Auto),
        &[333],
        48_000,
    )
    .expect("it renders");
    let held = packed_with(FADE, FADE_PERF, &music);
    for k in [2_u32, 3, 4, 10] {
        let rate = 48_000 * k;
        let timed = TimedScore::build(&held, rate, Quality::Auto).expect("it times");
        assert_eq!((timed.rate(), timed.rate_divisor()), (48_000, k));
        let out = render(
            &held,
            (rate, Quality::Auto),
            &[333, 1, 4096],
            48_000 * u64::from(k),
        )
        .expect("renders");
        for (frame, pair) in low.as_chunks::<2>().0.iter().enumerate() {
            for copy in 0..k as usize {
                let at = frame * k as usize + copy;
                assert_eq!(&out[2 * at..2 * at + 2], pair, "{k}: frame {frame}");
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 8, ..ProptestConfig::default() })]

    /// Design §15.4, "The turn does not drift": a million turns from the starting origin and
    /// carry, each origin the closed form `floor((2 × (A + k × P) + Q) / 2Q)`, with a lead and
    /// without.
    #[test]
    fn the_turn_does_not_drift(
        den in 1_u128..(1 << 40),
        lead in prop::option::of(0_u128..(1 << 50)),
        pass in 1_u128..(1 << 20),
        over in 0_u128..(1 << 40),
    ) {
        let a = lead.unwrap_or(0);
        let p = pass * den + over % den;
        let o = Origins::of(a, p, den).expect("in range");
        let (mut origin, mut carry) = (o.origin, o.carry);
        for k in 0..1_000_000_u128 {
            let exact = (2 * (a + k * p) + den) / (2 * den);
            prop_assert_eq!(u128::from(origin), exact, "pass {}", k);
            (origin, carry) = o.turn(origin, carry);
        }
    }
}

#[test]
fn a_carry_of_zero_would_drift() {
    // A lead of nothing and a pass of 2.5 samples: the origins are 0, 3, 5, 8 (2.5, 5, 7.5
    // rounded half up), and a carry of 0 in place of Q gives 0, 2, 5, 7.
    let o = Origins::of(0, 5, 2).expect("in range");
    assert_eq!((o.origin, o.carry), (0, 2));
    let walk = |carry| {
        let (mut origin, mut carry) = (o.origin, carry);
        let mut out = vec![origin];
        for _ in 0..3 {
            (origin, carry) = o.turn(origin, carry);
            out.push(origin);
        }
        out
    };
    assert_eq!(walk(o.carry), vec![0, 3, 5, 8]);
    assert_eq!(walk(0), vec![0, 2, 5, 7]);
}

#[test]
fn every_pass_begins_on_its_exact_origin() {
    // A pass of 1 + 1/7 s, with a lead of a quarter (0.25 s): its origins are by the score's
    // own seconds, `samples(S(from) + k × L)`.
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/8\nQ:1/4=120\nK:C\nG|C D E F|\n";
    let perf = "[[voice]]\nid = \"1\"\n[loop]\nfrom = \"1\"\nrest = \"1/7\"\n";
    let s = score(abc, perf);
    let packed = packed_on(abc, perf, "short");
    let from = s
        .tempo
        .seconds_at(s.looped.expect("loops").from)
        .expect("fits");
    let pass = s.pass_seconds().expect("a pass");
    for rate in [8_000, 44_100] {
        let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
        let mut stream = MusicStream::new(timed).expect("it plays");
        let mut seen = vec![stream.cursor().origin()];
        let mut out = vec![0.0; 2 * 97];
        while seen.len() < 60 {
            stream.render(&mut out);
            if stream.cursor().pass() as usize == seen.len() {
                seen.push(stream.cursor().origin());
            }
        }
        for (k, &origin) in seen.iter().enumerate() {
            let k = k as i128;
            // (from.num() / from.den() + k × pass.num() / pass.den()) × rate, rounded half up.
            let num = (from.num() * pass.den() + k * pass.num() * from.den()) * i128::from(rate);
            let den = from.den() * pass.den();
            assert_eq!(
                i128::from(origin),
                (2 * num + den).div_euclid(2 * den),
                "{rate}: {k}"
            );
        }
    }
}

#[test]
fn a_piece_with_no_loop_ends_after_its_last_tail() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nC D|\n";
    let packed = packed(abc, ONE);
    let timed = TimedScore::build(&packed, 48_000, Quality::Auto).expect("it times");
    // D from 1 s, 0.92 s long, and a 25 ms tail.
    assert_eq!(timed.end(), 48_000 + 44_160 + 1_200);
    let out = render(&packed, (48_000, Quality::Auto), &[1000], 10 * 48_000).expect("it renders");
    assert_eq!(out.len(), 2 * 94_000);
    let mut stream = MusicStream::new(timed).expect("it plays");
    let mut block = vec![0.0; 2 * 1000];
    let mut blocks = 0;
    while stream.render(&mut block) {
        blocks += 1;
    }
    assert_eq!(blocks, 93);
    assert_eq!(stream.sounding(), 0);
}

#[test]
fn a_stream_resumed_at_another_rate_keeps_the_beat() {
    let packed = packed(LEAD, &lead_perf());
    // 48 kHz to 44.1 kHz, in pass 1, 0.3 s into its second note (D, from 1 s into the pass).
    let (old, new) = (48_000_u64, 44_100_u64);
    let o1 = old + 9 * old / 2;
    let mut stream =
        MusicStream::new(TimedScore::build(&packed, old as u32, Quality::Auto).expect("it times"))
            .expect("it plays");
    let mut out = vec![0.0; 2 * 100];
    while stream.cursor().position() < o1 + old + old * 3 / 10 {
        stream.render(&mut out);
    }
    let mark = stream.mark();
    assert_eq!(mark.part, Part::Later);
    assert_eq!(crate::seam::words(mark).len(), 2);
    assert_eq!(crate::seam::mark(crate::seam::words(mark)), Some(mark));
    let timed = TimedScore::build(&packed, new as u32, Quality::Auto).expect("it times");
    let mut resumed = MusicStream::at(timed, mark).expect("it resumes");
    // The held note sounds from the first sample, at its true age.
    let place = (2 * mark.frames * new + old) / (2 * old);
    let rest = (9 * new / 2 - place) as usize + 2 * new as usize;
    let mut after = vec![0.0; 2 * rest];
    resumed.render(&mut after);
    clean(&after);
    let left = left(&after);
    assert!(left[..100].iter().any(|&x| x != 0.0));
    // The next note, E, is on `at` of the new rate from the part's start: 2 s into the pass.
    let f = (2 * new - place) as usize;
    assert_eq!(left[f - 50..=f].iter().position(|&x| x != 0.0), None);
    assert_ne!(left[f + 1], 0.0);
    // The lead is not played again: the next pass begins with C, on its origin.
    let next = (9 * new / 2 - place) as usize;
    assert!(
        left[next - new as usize / 4..=next]
            .iter()
            .all(|&x| x == 0.0)
    );
    assert_ne!(left[next + 1], 0.0);
}

#[test]
fn a_stream_resumed_in_the_lead_starts_there() {
    let packed = packed(LEAD, &lead_perf());
    let mark = Mark {
        part: Part::First,
        frames: 24_000,
        rate: 48_000,
    };
    let timed = TimedScore::build(&packed, 96_000, Quality::Auto).expect("it times");
    let mut stream = MusicStream::at(timed, mark).expect("it resumes");
    assert_eq!(stream.cursor().position(), 48_000);
    let mut out = vec![0.0; 2 * 96_000];
    stream.render(&mut out);
    let left = left(&out);
    // The pickup, at its true age, from the first sample.
    assert!(left[..100].iter().any(|&x| x != 0.0));
    // C on bar 1, half a second on.
    assert_eq!(left[47_000..=48_000].iter().position(|&x| x != 0.0), None);
    assert_ne!(left[48_001], 0.0);
}

#[test]
fn mono_reads_every_pan_as_centred() {
    let packed = packed(FADE, FADE_PERF);
    let mut stream =
        MusicStream::new(TimedScore::build(&packed, 48_000, Quality::Auto).expect("it times"))
            .expect("it plays");
    stream.set_mono(true);
    let mut out = vec![0.0; 2 * 48_000];
    stream.render(&mut out);
    assert!(out.as_chunks::<2>().0.iter().all(|p| p[0] == p[1]));
    assert!(out.iter().any(|&x| x != 0.0));
    stream.set_mono(false);
    stream.render(&mut out);
    assert!(out.as_chunks::<2>().0.iter().any(|p| p[0] != p[1]));
}

#[test]
fn a_reset_plays_the_piece_again_from_its_start() {
    let packed = packed(LEAD, &lead_perf());
    let timed = TimedScore::build(&packed, 48_000, Quality::Auto).expect("it times");
    let mut stream = MusicStream::new(timed).expect("it plays");
    let mut first = vec![0.0; 2 * 100_000];
    stream.render(&mut first);
    stream.reset();
    let mut again = vec![0.0; 2 * 100_000];
    stream.render(&mut again);
    assert!(first == again);
}

#[test]
fn short_fixtures_render_to_the_same_bits() {
    let mut text = String::new();
    for (name, abc, perf) in [
        ("fade", FADE, FADE_PERF.to_owned()),
        ("lead", LEAD, lead_perf()),
    ] {
        let packed = packed(abc, &perf);
        for rate in THREE {
            let out = render(&packed, (rate, Quality::Auto), &[512], 2 * u64::from(rate))
                .expect("it renders");
            writeln!(text, "{name} {rate}: {:016x}", hash(&out)).expect("a string");
        }
    }
    insta::assert_snapshot!(text);
}
