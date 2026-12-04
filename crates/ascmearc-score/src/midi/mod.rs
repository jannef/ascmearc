//! Export: a [`Score`] to the bytes of a Standard MIDI File ([`smf`]) and of a MIDI 2.0 Clip
//! File ([`clip`]). Pure functions, no I/O: the caller writes the bytes where it likes. Any
//! sequencer or notation program can then play or show the piece, which makes the export a
//! way to hear a score without a synthesiser, and an oracle to test a player against.
//!
//! Each takes the score's bar map besides the score ([`crate::report::Report::bars`] for a
//! compiled one): the time signatures are written from it, and an error names its place by it
//! (`bar 3:2`). A score made without bars passes `&[]`: no time signatures, and places as
//! whole notes from the start.
//!
//! What the two share is here: the clock (ticks a quarter note, exact), the conductor's tempo
//! and meters, a channel's controls stepped each 1/32 note, and the level curves
//! ([`level`]). What each format holds is in its own module, with the sections of its
//! specification named.
//!
//! **Ticks are exact.** The division is the least common multiple of the denominator of every
//! time the file holds, counted in quarter notes. A piece whose division passes what the
//! format's header can hold is refused, naming the note (or the place) that forced it: a
//! rounded time would make the export no oracle.

mod clip;
pub mod level;
mod smf;

#[cfg(all(test, feature = "serde"))]
mod abcjs_tests;
#[cfg(all(test, feature = "serde"))]
mod clip_tests;
#[cfg(all(test, feature = "serde"))]
mod proptests;
#[cfg(all(test, feature = "serde"))]
mod read;
#[cfg(all(test, feature = "serde"))]
mod smf_tests;

use core::fmt;

use crate::expand::Bar;
use crate::fixed::Fixed;
use crate::score::{ChanParam, ChannelRamp, NoteId, NoteParam, NoteRamp, Score};
use crate::time::{Time, lcm};

use alloc::string::String;
use alloc::vec::Vec;
pub use clip::clip;
pub use smf::smf;

/// Why a score cannot be exported. Each names its place in the score as the dump does
/// (`bar 3:2`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The ticks a quarter note the times need pass what the format's header holds.
    Division {
        /// Where, as the dump names a position.
        place: String,
        /// The note whose time forced it, if a note did.
        note: Option<NoteId>,
        /// The most ticks a quarter note the format holds.
        limit: u64,
    },
    /// A tick past what the format can count.
    Length {
        /// Where, as the dump names a position.
        place: String,
        /// The most ticks the format counts.
        limit: u64,
    },
    /// A note the format cannot hold: in a `.mid`, a pitch off the twelve-tone grid.
    Pitch {
        /// The note.
        note: NoteId,
        /// Where, as the dump names a position.
        place: String,
    },
    /// More channels than the format has.
    Channels {
        /// The channels the score needs.
        needed: usize,
        /// The most the format has.
        limit: usize,
    },
    /// A tempo past what the format's tempo message holds.
    Tempo {
        /// Where, as the dump names a position.
        place: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Division { place, note, limit } => {
                let what = note.map_or(String::new(), |n| format!("note #{n} at "));
                write!(
                    f,
                    "{what}{place} needs more than {limit} ticks a quarter note, the format's most: a time is never rounded"
                )
            }
            Error::Length { place, limit } => {
                write!(f, "{place} is past the format's last tick ({limit})")
            }
            Error::Pitch { note, place } => write!(
                f,
                "note #{note} at {place} is off the twelve-tone grid or outside MIDI's 128 keys"
            ),
            Error::Channels { needed, limit } => write!(
                f,
                "the piece needs {needed} channels, and the format has {limit}"
            ),
            Error::Tempo { place } => write!(f, "the tempo at {place} is past the format's"),
        }
    }
}

impl core::error::Error for Error {}

/// A position in the score as the dump names it, by the bar map `bars`.
fn place(score: &Score, bars: &[Bar], t: Time) -> String {
    format!(
        "bar {}",
        crate::perform::position_name(t, bars, score.length)
    )
}

/// Ticks a quarter note, and the times to ticks; with the bar map and the piece's length, to
/// name an error's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Clock<'a> {
    per_quarter: u64,
    bars: &'a [Bar],
    length: Time,
}

impl<'a> Clock<'a> {
    /// The least common multiple of every time's denominator in quarter notes, at most
    /// `limit`. `times` are each with the note it belongs to, if any, for the error.
    fn new(
        score: &Score,
        bars: &'a [Bar],
        times: impl IntoIterator<Item = (Time, Option<NoteId>)>,
        limit: u64,
    ) -> Result<Clock<'a>, Error> {
        let mut q: u64 = 1;
        for (t, note) in times {
            let quarters = t.checked_scale(4, 1).ok_or_else(|| Error::Length {
                place: place(score, bars, t),
                limit: u64::MAX,
            })?;
            let den = quarters.den().unsigned_abs();
            q = lcm(q, den)
                .filter(|&q| q <= limit)
                .ok_or_else(|| Error::Division {
                    place: place(score, bars, t),
                    note,
                    limit,
                })?;
        }
        Ok(Clock {
            per_quarter: q,
            bars,
            length: score.length,
        })
    }

    /// `t` in ticks: exact, as `t` was among the times the clock was made from. `None` below
    /// zero or past `limit`.
    fn ticks(&self, t: Time, limit: u64) -> Option<u64> {
        let n = i128::from(t.num()) * 4 * i128::from(self.per_quarter);
        let d = i128::from(t.den());
        debug_assert_eq!(n % d, 0, "a time the clock was not made from");
        u64::try_from(n / d).ok().filter(|&x| x <= limit)
    }

    /// Like [`Clock::ticks`], with the error.
    fn at(&self, t: Time, limit: u64) -> Result<u64, Error> {
        self.ticks(t, limit).ok_or_else(|| Error::Length {
            place: self.place(t),
            limit,
        })
    }

    /// `t` as the dump names it.
    fn place(&self, t: Time) -> String {
        format!(
            "bar {}",
            crate::perform::position_name(t, self.bars, self.length)
        )
    }
}

/// The positions a ramp from `from` to `to` is stepped at: `from`, every 1/32 note after it,
/// and `to`.
fn steps(from: Time, to: Time) -> Vec<Time> {
    let step = Time::new(1, 32).expect("1/32");
    let mut out = vec![from];
    let mut t = from;
    while let Some(next) = t.checked_add(step).filter(|&n| n < to) {
        out.push(next);
        t = next;
    }
    if to > from {
        out.push(to);
    }
    out
}

/// A ramp's value at `t` inside it.
fn ramp_value(from: Time, to: Time, start: Fixed, end: Fixed, t: Time) -> Fixed {
    if t >= to || to <= from {
        return end;
    }
    let share = t
        .checked_sub(from)
        .and_then(|x| x.checked_div(to.checked_sub(from)?))
        .expect("inside the ramp");
    start.lerp(end, share).unwrap_or(end)
}

/// A channel's lane of `param` at `t` (a curve over the whole piece; 0 with no lane).
fn lane(score: &Score, channel: u16, param: ChanParam, t: Time) -> Fixed {
    let ramps: Vec<&ChannelRamp> = score
        .channel_ramps
        .iter()
        .filter(|r| r.channel == channel && r.param == param)
        .collect();
    let Some(first) = ramps.first() else {
        return Fixed::ZERO;
    };
    if t < first.from {
        return first.start;
    }
    let k = ramps.partition_point(|r| r.from <= t) - 1;
    let r = ramps[k];
    ramp_value(r.from, r.to, r.start, r.end, t)
}

/// The positions a channel's lane of `param` is stepped at, from 0.
fn lane_steps(score: &Score, channel: u16, param: ChanParam) -> Vec<Time> {
    let mut out = vec![Time::ZERO];
    for r in score
        .channel_ramps
        .iter()
        .filter(|r| r.channel == channel && r.param == param)
    {
        if r.start == r.end {
            out.push(r.from);
        } else {
            out.extend(steps(r.from, r.to));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// A channel's level at `t`, in dB: its gain, the piece's trim, and its gain lane.
fn channel_gain(score: &Score, channel: u16, t: Time) -> Fixed {
    let c = &score.channels[usize::from(channel)];
    c.gain
        .checked_add(score.gain)
        .and_then(|g| g.checked_add(lane(score, channel, ChanParam::Gain, t)))
        .unwrap_or(Fixed(i32::MIN))
}

/// A channel's pan at `t`, −1 to 1.
fn channel_pan(score: &Score, channel: u16, t: Time) -> Fixed {
    let c = &score.channels[usize::from(channel)];
    c.pan
        .checked_add(lane(score, channel, ChanParam::Pan, t))
        .unwrap_or(Fixed::ZERO)
        .clamp(Fixed(-65536), Fixed(65536))
}

/// The ramps of one note and param, in order.
fn note_ramps(score: &Score, note: NoteId, param: NoteParam) -> Vec<&NoteRamp> {
    let k = score.note_ramps.partition_point(|r| r.note < note);
    score.note_ramps[k..]
        .iter()
        .take_while(|r| r.note == note)
        .filter(|r| r.param == param)
        .collect()
}

/// A note's own ramps of `param` at `t`: 0 before the first, then the latest one's line, and
/// its end after it.
fn note_offset(ramps: &[&NoteRamp], t: Time) -> Fixed {
    match ramps.iter().rev().find(|r| r.from <= t) {
        Some(r) => ramp_value(r.from, r.to, r.start, r.end, t),
        None => Fixed::ZERO,
    }
}

/// The most a note's gain ramps raise it, at least 0. A volume cannot rise above its full
/// value, so a ramped note's velocity carries its peak and its volume falls from there: the
/// sum is the note's level at every step.
fn peak(score: &Score, note: NoteId) -> Fixed {
    note_ramps(score, note, NoteParam::Gain)
        .iter()
        .flat_map(|r| [r.start, r.end])
        .max()
        .unwrap_or(Fixed::ZERO)
        .max(Fixed::ZERO)
}

/// A note's velocity level: its gain and its ramps' peak.
fn onset_gain(score: &Score, note: NoteId) -> Fixed {
    let n = &score.notes[note as usize];
    n.gain.checked_add(peak(score, note)).unwrap_or(n.gain)
}

/// A note's gain ramps at `t`, less their peak: at most 0.
fn below_peak(score: &Score, note: NoteId, t: Time) -> Fixed {
    let off = note_offset(&note_ramps(score, note, NoteParam::Gain), t);
    off.checked_sub(peak(score, note)).unwrap_or(off)
}

/// The positions a note's ramps are stepped at.
fn note_steps(ramps: &[&NoteRamp]) -> Vec<Time> {
    let mut out: Vec<Time> = ramps.iter().flat_map(|r| steps(r.from, r.to)).collect();
    out.sort();
    out.dedup();
    out
}

/// Each segment of the tempo map: where it starts, and its period (seconds a whole note).
fn tempos(score: &Score) -> Vec<(Time, Time)> {
    let d = i64::try_from(score.tempo.grid).expect("D is at most 2^32");
    let b = i64::try_from(score.tempo.base).expect("B fits");
    score
        .tempo
        .segments
        .iter()
        .map(|s| {
            let at = Time::new(i64::try_from(s.from).expect("fits"), d).expect("D is not 0");
            let period = Time::new(i64::try_from(s.period).expect("fits"), b).expect("B is not 0");
            (at, period)
        })
        .collect()
}

/// A period (seconds a whole note) as whole `1/units` seconds a quarter note, rounded to the
/// nearest, halves up: microseconds for a `.mid` (`units` 10^6), tens of nanoseconds for a
/// Clip File (10^8).
fn per_quarter(period: Time, units: i128) -> Option<u64> {
    let n = i128::from(period.num()) * units;
    let d = i128::from(period.den()) * 4;
    u64::try_from((2 * n + d).div_euclid(2 * d)).ok()
}

/// A time signature: `numerator / 2^exponent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Meter {
    numerator: u8,
    exponent: u8,
}

/// Where the bars as played change their time signature. A bar's signature is its length as
/// played (so a pickup is a short bar) over the meter's denominator, or the smallest power of
/// two above it that makes the count whole; a bar whose length no signature of at most 255
/// over 2^7 holds, and a bar of free meter, get none.
fn meters(score: &Score, bars: &[Bar]) -> Vec<(Time, Meter)> {
    let mut out: Vec<(Time, Meter)> = Vec::new();
    for (k, b) in bars.iter().enumerate() {
        let end = bars.get(k + 1).map_or(score.length, |n| n.start);
        let Some(length) = end.checked_sub(b.start).filter(|l| l.is_positive()) else {
            continue;
        };
        if b.meter.is_none() {
            continue;
        }
        let first = b
            .beat
            .map(|beat| beat.den())
            .filter(|d| beat_is_power(*d))
            .map_or(0, |d| d.trailing_zeros());
        let found = (first..=7).find_map(|e| {
            let n = length.checked_scale(1 << e, 1)?;
            (n.den() == 1).then_some(())?;
            let numerator = u8::try_from(n.num()).ok()?;
            Some(Meter {
                numerator,
                exponent: u8::try_from(e).expect("at most 7"),
            })
        });
        if let Some(m) = found
            && out.last().is_none_or(|(_, last)| *last != m)
        {
            out.push((b.start, m));
        }
    }
    out
}

fn beat_is_power(d: i64) -> bool {
    d > 0 && d & (d - 1) == 0
}

/// Every time of the conductor's: tempo segments, meters, the end.
fn conductor_times(score: &Score, bars: &[Bar]) -> Vec<(Time, Option<NoteId>)> {
    let mut out: Vec<(Time, Option<NoteId>)> =
        tempos(score).into_iter().map(|(t, _)| (t, None)).collect();
    out.extend(meters(score, bars).into_iter().map(|(t, _)| (t, None)));
    out.push((score.length, None));
    out
}
