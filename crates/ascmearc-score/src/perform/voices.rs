//! The voice count (design §9.4): the most notes of a [`Score`] that ever sound at once, their
//! tails included, for the piece and for each channel; and the check that refuses a piece past
//! its limit, or a channel past its `[[voice]].voices`, with the note where it happens.
//!
//! A note counts over the closed interval `[S(onset) − g, S(end) + tail + g]` in exact seconds,
//! where `tail` is its channel's patch's longest `decay` plus the 5 ms, and `g` is
//! [`GUARD_US`]: generous by a few samples so that the count is at least the player's peak at
//! every rate (the argument is the design's). A looped piece is counted around the turn: the
//! lead once, then the body pass after pass, so the tails of one pass are counted under the
//! first notes of the next.
//!
//! The tails come from the patches, which this crate does not know: the caller gives each
//! channel's in whole **microseconds**, rounded up (a decay is a float in the sounds' toml; a
//! tail a little long only makes the count more generous). Everything else is the Score's exact
//! seconds: every point is an integer over one denominator, `D × B × 10^6`, so the count is
//! comparisons of `i128`s and never rounds.

use std::fmt;

use super::file::Performance;
use super::{Fault, PieceError, Texts, position_name};
use crate::report::Compiled;
use crate::score::{NoteId, Score};
use crate::time::Time;

/// The guard `g`, in microseconds: 1/4000 s, two samples at 8 000 Hz, the lowest rate there is
/// (design §9.4).
pub const GUARD_US: u32 = 250;

/// Microseconds a second.
const US: i128 = 1_000_000;

/// Where a peak is first reached: the note whose onset reaches it (the first of the notes that
/// start there, in the list's order), and on which time through the piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub note: NoteId,
    /// 0 the first time through (the lead, and the body's first pass), 1 the body's second
    /// pass, and so on. A looped piece's peak may first be reached on pass 1, where the tails
    /// of pass 0 ring under its first notes.
    pub pass: u32,
}

/// A count's peak and where it is first reached; `at` is `None` when no note sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peak {
    pub voices: u32,
    pub at: Option<Moment>,
}

/// A piece's voice count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voices {
    /// All channels together.
    pub piece: Peak,
    /// At the piece's peak, the channel that holds the most notes (the first of equals), and how
    /// many.
    pub most: Option<(u16, u32)>,
    /// One a channel, in the score's order: each channel's own peak, counted alone.
    pub channels: Vec<Peak>,
}

/// Why a piece could not be counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountError {
    /// The tails are not one a channel.
    Tails { channels: usize, tails: usize },
    /// A looped piece whose pass is no longer than its longest tail and twice the guard: a tail
    /// would ring under its own next pass's (design §7.4). In microseconds, the pass rounded
    /// down; the channel whose tail it is.
    ShortPass {
        pass_us: i128,
        tail_us: u32,
        channel: u16,
    },
    /// A time off the tempo map's grid, or past the arithmetic: neither happens for a compiled
    /// Score (the tempo map's bound, design §7.3, holds every point here under 2^120).
    Arithmetic,
}

impl fmt::Display for CountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CountError::Tails { channels, tails } => {
                write!(f, "{tails} tails for {channels} channels")
            }
            CountError::ShortPass {
                pass_us, tail_us, ..
            } => write!(
                f,
                "a pass of the loop lasts {} s, no longer than its longest tail ({} s) and twice \
                 the voice count's guard: a tail would ring under its own next pass's. Lengthen \
                 the rest",
                seconds(*pass_us),
                seconds(i128::from(*tail_us)),
            ),
            CountError::Arithmetic => f.write_str("the voice count is past the exact arithmetic"),
        }
    }
}

impl std::error::Error for CountError {}

/// Microseconds as seconds, with no trailing zeros: `1.25`, `4.005`, `3`.
fn seconds(us: i128) -> String {
    let whole = us.div_euclid(US);
    let mut part = format!("{:06}", us.rem_euclid(US));
    while part.ends_with('0') {
        part.pop();
    }
    if part.is_empty() {
        whole.to_string()
    } else {
        format!("{whole}.{part}")
    }
}

/// A note's interval on one time through, in `1/(D × B × r × 10^6)` seconds.
#[derive(Clone, Copy, Debug)]
struct Interval {
    start: i128,
    end: i128,
    channel: u16,
    note: NoteId,
    pass: u32,
}

/// The most notes of `score` that ever sound at once, with `tails_us[c]` the tail of channel
/// `c` in microseconds.
pub fn count(score: &Score, tails_us: &[u32]) -> Result<Voices, CountError> {
    if tails_us.len() != score.channels.len() {
        return Err(CountError::Tails {
            channels: score.channels.len(),
            tails: tails_us.len(),
        });
    }
    let intervals = intervals(score, tails_us)?;
    Ok(sweep(&intervals, score.channels.len()))
}

/// Every note's interval: once for a piece that does not loop; for one that does, the lead's
/// once and the body's on passes 0 and 1. With the pass longer than every tail and twice the
/// guard, an interval of pass `k` ends before pass `k + 2` begins, and the lead's (which ends by
/// `from`, design §7.4) before pass 1's do. So from pass 1's first point to pass 2's, passes 0
/// and 1 are all that sound, and there the counts are those of every later pass, shifted by
/// whole passes; later, without pass 2, they can only be lower. The most of these intervals is
/// the most the piece ever reaches.
fn intervals(score: &Score, tails_us: &[u32]) -> Result<Vec<Interval>, CountError> {
    let map = &score.tempo;
    let db = i128::from(map.grid)
        .checked_mul(i128::from(map.base))
        .ok_or(CountError::Arithmetic)?;
    let rest = score.looped.map_or(Time::ZERO, |l| l.rest);
    // A compiled Score's rest is a whole number of `1/B` (design §7.4), so `r` is 1; a Score made
    // by hand need not be.
    let rd = i128::from(rest.den());
    let r = rd / gcd(rd, db);
    // Units a microsecond, and units a `1/(D × B)` second.
    let per_us = db.checked_mul(r).ok_or(CountError::Arithmetic)?;
    let scale = r.checked_mul(US).ok_or(CountError::Arithmetic)?;
    let at = |t: Time| -> Result<i128, CountError> {
        let s = map.seconds_at(t).ok_or(CountError::Arithmetic)?;
        debug_assert_eq!(s.den, db);
        s.num.checked_mul(scale).ok_or(CountError::Arithmetic)
    };
    let guard = per_us
        .checked_mul(i128::from(GUARD_US))
        .ok_or(CountError::Arithmetic)?;
    let tail = |c: u16| -> Result<i128, CountError> {
        per_us
            .checked_mul(i128::from(tails_us[usize::from(c)]))
            .ok_or(CountError::Arithmetic)
    };
    let mut out = Vec::with_capacity(score.notes.len());
    let mut body = Vec::new();
    for n in &score.notes {
        let i = Interval {
            start: at(n.onset)?
                .checked_sub(guard)
                .ok_or(CountError::Arithmetic)?,
            end: at(n.end())?
                .checked_add(tail(n.channel)?)
                .and_then(|x| x.checked_add(guard))
                .ok_or(CountError::Arithmetic)?,
            channel: n.channel,
            note: n.id,
            pass: 0,
        };
        out.push(i);
        if score.looped.is_some_and(|l| n.onset >= l.from) {
            body.push(i);
        }
    }
    let Some(l) = score.looped else {
        return Ok(out);
    };
    // The pass: `S(end) − S(from) + rest`, over the same denominator.
    let end = map
        .seconds(map.end)
        .ok_or(CountError::Arithmetic)?
        .num
        .checked_mul(scale)
        .ok_or(CountError::Arithmetic)?;
    let rest_units = i128::from(rest.num())
        .checked_mul(per_us.checked_mul(US).ok_or(CountError::Arithmetic)? / rd)
        .ok_or(CountError::Arithmetic)?;
    let pass = end
        .checked_sub(at(l.from)?)
        .and_then(|x| x.checked_add(rest_units))
        .ok_or(CountError::Arithmetic)?;
    let sounding = |c: u16| score.notes.iter().any(|n| n.channel == c);
    if let Some((c, &longest)) = (0u16..)
        .zip(tails_us)
        .filter(|&(c, _)| sounding(c))
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(&a.0)))
    {
        let reach = tail(c)?
            .checked_add(guard.checked_mul(2).ok_or(CountError::Arithmetic)?)
            .ok_or(CountError::Arithmetic)?;
        if pass <= reach {
            return Err(CountError::ShortPass {
                pass_us: pass.div_euclid(per_us),
                tail_us: longest,
                channel: c,
            });
        }
    }
    for i in &body {
        out.push(Interval {
            start: i.start.checked_add(pass).ok_or(CountError::Arithmetic)?,
            end: i.end.checked_add(pass).ok_or(CountError::Arithmetic)?,
            pass: 1,
            ..*i
        });
    }
    Ok(out)
}

/// The most work the notes of `score` ever ask at once: the largest sum, over the notes sounding
/// together, of their channels' `weights` (`weights[c]`, channel `c`'s cost a voice, in whatever
/// unit the caller weighs in; the synthesiser's is a thousandth of its planning voice). Counted
/// over the same closed intervals as [`count`], around the turn alike, so it is at least what
/// the player's voices weigh on any sample at any rate, by [`count`]'s argument: voices that
/// share a sample have intervals with a point in common, and there the sum counts each of them.
/// With every weight 1 it is [`count`]'s peak.
pub fn cost(score: &Score, tails_us: &[u32], weights: &[u32]) -> Result<u64, CountError> {
    if tails_us.len() != score.channels.len() || weights.len() != score.channels.len() {
        return Err(CountError::Tails {
            channels: score.channels.len(),
            tails: tails_us.len().min(weights.len()),
        });
    }
    let intervals = intervals(score, tails_us)?;
    // (point, 0 a start or 1 an end, weight): at one point every start before any end.
    let mut events: Vec<(i128, u8, u64)> = Vec::with_capacity(intervals.len() * 2);
    for i in &intervals {
        let w = u64::from(weights[usize::from(i.channel)]);
        events.push((i.start, 0, w));
        events.push((i.end, 1, w));
    }
    events.sort_unstable();
    let (mut total, mut most) = (0u64, 0u64);
    for (_, kind, w) in events {
        if kind == 0 {
            total += w;
            most = most.max(total);
        } else {
            total -= w;
        }
    }
    Ok(most)
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}

/// The sweep over the intervals' ends. The intervals are closed, so at one point every start
/// is counted before any end: two notes that only meet are two voices. The most over a set of
/// closed intervals is reached at a start, so the counts are read after each point's starts.
fn sweep(intervals: &[Interval], channels: usize) -> Voices {
    // (point, 0 a start or 1 an end, pass, note): the starts at a point in the list's order.
    let mut events: Vec<(i128, u8, u32, NoteId, usize)> = Vec::with_capacity(intervals.len() * 2);
    for (k, i) in intervals.iter().enumerate() {
        events.push((i.start, 0, i.pass, i.note, k));
        events.push((i.end, 1, i.pass, i.note, k));
    }
    events.sort_unstable();
    let mut held = vec![0u32; channels];
    let mut total = 0u32;
    let mut out = Voices {
        piece: Peak {
            voices: 0,
            at: None,
        },
        most: None,
        channels: vec![
            Peak {
                voices: 0,
                at: None,
            };
            channels
        ],
    };
    let mut k = 0;
    while k < events.len() {
        let (x, kind, ..) = events[k];
        if kind == 1 {
            let c = usize::from(intervals[events[k].4].channel);
            held[c] -= 1;
            total -= 1;
            k += 1;
            continue;
        }
        // Every start at `x`, then the counts.
        let first = k;
        while k < events.len() && events[k].0 == x && events[k].1 == 0 {
            let c = usize::from(intervals[events[k].4].channel);
            held[c] += 1;
            total += 1;
            k += 1;
        }
        let starts = &events[first..k];
        let moment = |i: &Interval| Moment {
            note: i.note,
            pass: i.pass,
        };
        if total > out.piece.voices {
            let i = &intervals[starts[0].4];
            out.piece = Peak {
                voices: total,
                at: Some(moment(i)),
            };
            out.most = (0u16..)
                .zip(&held)
                .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(&a.0)))
                .map(|(c, &n)| (c, n));
        }
        for e in starts {
            let i = &intervals[e.4];
            let c = usize::from(i.channel);
            if held[c] > out.channels[c].voices {
                out.channels[c] = Peak {
                    voices: held[c],
                    at: Some(moment(i)),
                };
            }
        }
    }
    out
}

/// Counts the voices and refuses a piece past `limit` (`limits.toml`'s `voices`), or a channel
/// past its `[[voice]].voices`, at the note where its peak is first reached: "bar 97:4: 55
/// notes sound at once, the limit is 52 (Vl1 holds 6)". A looped piece whose pass is too short
/// for its tails is refused at its `[loop]`.
///
/// # Panics
///
/// When `tails_us` is not one a channel: the caller's mistake, not the piece's.
pub fn check(
    compiled: &Compiled,
    tails_us: &[u32],
    limit: u32,
    perf: &Performance,
    texts: &Texts<'_>,
) -> Result<Voices, PieceError> {
    let (score, report) = (&compiled.score, &compiled.report);
    let voices = match count(score, tails_us) {
        Ok(v) => v,
        Err(e @ CountError::Tails { .. }) => panic!("{e}"),
        Err(e) => {
            let span = perf.looped.as_ref().map_or(0..0, |l| l.span());
            return Err(Fault::perf(span, e.to_string()).place(texts));
        }
    };
    let note = |m: Moment| &score.notes[m.note as usize];
    let place = |m: Moment| {
        let at = position_name(note(m).onset, &report.bars, score.length);
        if m.pass == 0 {
            format!("bar {at}")
        } else {
            format!("bar {at}, pass {}", m.pass + 1)
        }
    };
    if voices.piece.voices > limit
        && let Some(m) = voices.piece.at
    {
        let most = voices
            .most
            .map(|(c, n)| format!(" ({} holds {n})", score.channels[usize::from(c)].id))
            .unwrap_or_default();
        return Err(Fault::score(
            report.spans[m.note as usize],
            "4.1",
            "note",
            format!(
                "{}: {} notes sound at once, the limit is {limit}{most}",
                place(m),
                voices.piece.voices
            ),
        )
        .place(texts));
    }
    for (ch, peak) in score.channels.iter().zip(&voices.channels) {
        if let (Some(own), Some(m)) = (ch.voices, peak.at)
            && peak.voices > own
        {
            return Err(Fault::score(
                report.spans[m.note as usize],
                "4.1",
                "note",
                format!(
                    "{}: voice {} sounds {} notes at once, its [[voice]].voices is {own}",
                    place(m),
                    ch.id,
                    peak.voices
                ),
            )
            .place(texts));
        }
    }
    Ok(voices)
}

/// The count as the score's dump writes it (design §7.5): the piece's peak against the limit,
/// then each channel's.
pub fn dump(compiled: &Compiled, voices: &Voices, limit: u32) -> String {
    let (score, report) = (&compiled.score, &compiled.report);
    let at = |p: &Peak| match p.at {
        None => String::new(),
        Some(m) => {
            let n = &score.notes[m.note as usize];
            let pass = if m.pass == 0 {
                String::new()
            } else {
                format!(" pass {}", m.pass + 1)
            };
            format!(
                " at bar {}{pass}",
                position_name(n.onset, &report.bars, score.length)
            )
        }
    };
    let mut out = format!(
        "voices  peak {}{} (limit {limit})",
        voices.piece.voices,
        at(&voices.piece)
    );
    if let Some((c, n)) = voices.most {
        out.push_str(&format!("  most {} {n}", score.channels[usize::from(c)].id));
    }
    out.push('\n');
    for (k, (ch, p)) in score.channels.iter().zip(&voices.channels).enumerate() {
        let own = ch
            .voices
            .map(|n| format!(" (voices {n})"))
            .unwrap_or_default();
        out.push_str(&format!(
            "voices  ch{k:<3} {:<6} peak {}{}{own}\n",
            ch.id,
            p.voices,
            at(p)
        ));
    }
    out
}
