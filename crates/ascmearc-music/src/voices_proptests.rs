//! The voice count's properties (design §9.4, §15.4's "the voice check" as far as a Score
//! goes), over generated pieces: chords, rests, gates, tempos, loops with and without a lead,
//! and tails from nothing to longer than a bar.
//!
//! - The count equals a brute force that shares nothing with the sweep: every interval of six
//!   passes, compared point by point as fractions.
//! - It is **at least the player's peak at every rate**: the notes placed on samples as the timed
//!   score places them (design §10.1, `O_k + at(t)`, a length of at least one sample, the tail
//!   rounded up) and counted half-open over five passes, at seven rates from 8 000 to 768 000 Hz.
//! - A longer tail never lowers it; no channel's peak is above the piece's, and the channels'
//!   peaks together are at least the piece's.

use proptest::prelude::*;

use ascmearc_score::score::Score;
use ascmearc_score::time::{Seconds, Time, samples};

use crate::test_support::try_compiled;
use crate::voices::{CountError, GUARD_US, count};

/// Ways to fill a 4/4 bar in eighths.
const BARS: &[&[u32]] = &[
    &[8],
    &[4, 4],
    &[2, 2, 4],
    &[1, 1, 1, 1, 1, 1, 1, 1],
    &[3, 1, 2, 2],
    &[6, 1, 1],
];

const RATES: [u32; 7] = [8_000, 11_025, 44_100, 48_000, 96_000, 192_000, 768_000];

#[derive(Clone, Debug)]
struct Piece {
    /// Each voice's bars, each bar its items: (eighths, notes in the chord; 0 a rest).
    voices: Vec<Vec<Vec<(u32, u8)>>>,
    /// Each voice's gate, or the default; those near 1 leave gaps of a few samples.
    gates: Vec<Option<&'static str>>,
    bpm: u32,
    /// (from bar, rest as a fraction string).
    looped: Option<(usize, &'static str)>,
    pickup: bool,
    tails: Vec<u32>,
}

impl Piece {
    fn abc(&self) -> String {
        let mut s = format!(
            "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/8\nQ:1/4={}\nK:C\n",
            self.bpm
        );
        for (v, bars) in self.voices.iter().enumerate() {
            s.push_str(&format!("V:{}\n", v + 1));
            if self.pickup {
                s.push_str("G2|");
            }
            for bar in bars {
                for (k, &(eighths, chord)) in bar.iter().enumerate() {
                    let pitches = ["C", "E", "G"];
                    match chord {
                        0 => s.push('z'),
                        1 => s.push(['C', 'D', 'E', 'F'][k % 4]),
                        n => {
                            s.push('[');
                            for p in &pitches[..usize::from(n)] {
                                s.push_str(p);
                            }
                            s.push(']');
                        }
                    }
                    s.push_str(&eighths.to_string());
                    s.push(' ');
                }
                s.push('|');
            }
            s.push_str("]\n");
        }
        s
    }

    fn perf(&self) -> String {
        let mut s = String::new();
        for (v, gate) in self.gates.iter().enumerate() {
            s.push_str(&format!("[[voice]]\nid = \"{}\"\npatch = \"x\"\n", v + 1));
            if let Some(g) = gate {
                s.push_str(&format!("gate = \"{g}\"\n"));
            }
        }
        if let Some((from, rest)) = self.looped {
            s.push_str(&format!("[loop]\nfrom = \"{from}\"\nrest = \"{rest}\"\n"));
        }
        s
    }
}

fn bar() -> impl Strategy<Value = Vec<(u32, u8)>> {
    proptest::sample::select(BARS).prop_flat_map(|lengths| {
        proptest::collection::vec(
            prop_oneof![4 => Just(1_u8), 1 => Just(0_u8), 1 => 2_u8..=3],
            lengths.len(),
        )
        .prop_map(move |kinds| lengths.iter().copied().zip(kinds).collect())
    })
}

fn tail() -> impl Strategy<Value = u32> {
    prop_oneof![
        1 => 0_u32..=600,
        2 => 5_000_u32..=200_000,
        2 => 200_000_u32..=2_500_000,
    ]
}

fn piece() -> impl Strategy<Value = Piece> {
    (1_usize..=3, 1_usize..=3).prop_flat_map(|(voices, bars)| {
        (
            proptest::collection::vec(proptest::collection::vec(bar(), bars), voices),
            proptest::collection::vec(
                proptest::option::of(proptest::sample::select(vec![
                    "1/2", "23/25", "99/100", "199/200", "999/1000", "1",
                ])),
                voices,
            ),
            proptest::sample::select(vec![40_u32, 60, 97, 120, 333]),
            proptest::option::of((
                1..=bars,
                proptest::sample::select(vec!["0", "1/3", "2", "7/5"]),
            )),
            any::<bool>(),
            proptest::collection::vec(tail(), voices),
        )
            .prop_map(|(voices, gates, bpm, looped, pickup, tails)| Piece {
                voices,
                gates,
                bpm,
                looped,
                pickup,
                tails,
            })
    })
}

/// A point in seconds as a fraction, from a map's seconds and microseconds.
fn point(s: Seconds, us: i128) -> (i128, i128) {
    (s.num * 1_000_000 + us * s.den, s.den * 1_000_000)
}

fn le(a: (i128, i128), b: (i128, i128)) -> bool {
    a.0 * b.1 <= b.0 * a.1
}

fn add(a: (i128, i128), b: (i128, i128)) -> (i128, i128) {
    (a.0 * b.1 + b.0 * a.1, a.1 * b.1)
}

fn reduce((n, d): (i128, i128)) -> (i128, i128) {
    let (mut a, mut b) = (n.abs(), d.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    (n / a.max(1), d / a.max(1))
}

/// The pass in seconds and whether each note is of the body.
fn passes(s: &Score) -> (Option<(i128, i128)>, Vec<bool>) {
    let pass = s.pass_seconds().map(|p| reduce((p.num, p.den)));
    let body = s
        .notes
        .iter()
        .map(|n| s.looped.is_some_and(|l| n.onset >= l.from))
        .collect();
    (pass, body)
}

/// Every interval of the lead and six passes of the body, compared point by point: the most
/// over the points before the sixth pass begins, where nothing later can reach.
fn brute(s: &Score, tails: &[u32], channel: Option<u16>) -> u32 {
    let g = i128::from(GUARD_US);
    let (pass, body) = passes(s);
    let mut iv = Vec::new();
    let mut horizon = None;
    for (n, &b) in s.notes.iter().zip(&body) {
        if channel.is_some_and(|c| c != n.channel) {
            continue;
        }
        let on = s.tempo.seconds_at(n.onset).expect("on the grid");
        let end = s.tempo.seconds_at(n.end()).expect("on the grid");
        let tail = i128::from(tails[usize::from(n.channel)]);
        let a = reduce(point(on, -g));
        let z = reduce(point(end, tail + g));
        let k_max = if b { 5 } else { 0 };
        for k in 0..=k_max {
            let shift = pass.map_or((0, 1), |p| (p.0 * k, p.1));
            iv.push((add(a, shift), add(z, shift)));
        }
    }
    if let (Some(p), Some(l)) = (pass, s.looped) {
        let from = s.tempo.seconds_at(l.from).expect("on the grid");
        horizon = Some(add(reduce(point(from, -g)), (p.0 * 5, p.1)));
    }
    iv.iter()
        .map(|i| i.0)
        .filter(|&x| horizon.is_none_or(|h| !le(h, x)))
        .map(|x| {
            u32::try_from(iv.iter().filter(|i| le(i.0, x) && le(x, i.1)).count()).expect("fits")
        })
        .max()
        .unwrap_or(0)
}

/// The player's peak at `rate`: each note on `O_k + at(onset)`, `max(1, at(end) − at(onset))`
/// samples long, then `ceil(tail × rate)` more, half-open; the lead with pass 0's origin, the
/// body on five passes.
pub(super) fn player(s: &Score, tails: &[u32], rate: u32) -> u32 {
    let (_, body) = passes(s);
    let from = s.looped.map_or(Time::ZERO, |l| l.from);
    let s_from = s.tempo.seconds_at(from).expect("on the grid");
    let pass = s.pass_seconds();
    let at = |t| {
        let u = s.tempo.seconds_at(t).expect("on the grid");
        samples(u.checked_sub(s_from).expect("one denominator"), rate).expect("a sample")
    };
    let origin = |k: i128| match pass {
        None => samples(s_from, rate).expect("a sample"),
        Some(p) => {
            let f = p.den / s_from.den;
            let u = Seconds {
                num: s_from.num * f + p.num * k,
                den: p.den,
            };
            samples(u, rate).expect("a sample")
        }
    };
    let mut events = Vec::new();
    for (n, &b) in s.notes.iter().zip(&body) {
        let a = at(n.onset);
        let len = (at(n.end()) - a).max(1);
        let tail_us = i64::from(tails[usize::from(n.channel)]);
        let tail = (tail_us * i64::from(rate) + 999_999) / 1_000_000;
        for k in 0..=if b { 4 } else { 0 } {
            let start = origin(k) + a;
            events.push((start, 1_i32));
            events.push((start + len + tail, -1));
        }
    }
    // Half-open: at one sample, the ends first.
    events.sort_unstable();
    let mut held = 0_i32;
    let mut most = 0_i32;
    for (_, d) in events {
        held += d;
        most = most.max(held);
    }
    u32::try_from(most).expect("not below 0")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(600))]

    #[test]
    fn the_count_is_exact_generous_and_monotone(p in piece()) {
        let abc = p.abc();
        let perf = p.perf();
        let s = match try_compiled(&abc, &perf) {
            Ok(c) => c.score,
            // Every generated piece is valid.
            Err(e) => panic!("{}\n{abc}\n{perf}", e[0]),
        };
        let v = match count(&s, &p.tails) {
            Ok(v) => v,
            Err(CountError::ShortPass { .. }) => return Ok(()),
            Err(e) => panic!("{e}"),
        };
        prop_assert_eq!(v.piece.voices, brute(&s, &p.tails, None), "{}\n{}", abc, perf);
        for (c, peak) in (0_u16..).zip(&v.channels) {
            prop_assert_eq!(peak.voices, brute(&s, &p.tails, Some(c)));
            prop_assert!(peak.voices <= v.piece.voices);
        }
        prop_assert!(v.channels.iter().map(|c| c.voices).sum::<u32>() >= v.piece.voices);
        for rate in RATES {
            let heard = player(&s, &p.tails, rate);
            prop_assert!(v.piece.voices >= heard, "rate {}: {} < {}\n{}\n{}", rate,
                v.piece.voices, heard, abc, perf);
        }
        // A longer tail on every channel never lowers the count.
        let longer: Vec<u32> = p.tails.iter().map(|t| t + 37_000).collect();
        if let Ok(w) = count(&s, &longer) {
            prop_assert!(w.piece.voices >= v.piece.voices);
        }
    }
}
