//! The tempo map: exact seconds, and the proof that they fit.
//!
//! A tempo is kept as its **period**, seconds a whole note. The map is built from plain values
//! ([`TempoPlan`]: tempos, ramps, fermatas), in three layers: the base tempos,
//! each from its place to the next; the ramps, each replacing the base over its span with
//! steps whose periods rise in a straight line, its last tempo holding after; and the
//! fermatas, multiplying whatever the first two say over their stretches. Where the plan comes
//! from (the score's `Q:`, a performance's `[tempo]` tables) is [`crate::perform`]'s: this
//! module needs no performance.
//!
//! The map's numbers are integers over **one grid `D` and one base `B` for the whole piece**,
//! so the second of a position is an integer over `D × B` ([`TempoMap::seconds`]) and the one
//! rounding there is, seconds to a sample, is [`samples`]. Five numbers are limited, and a plan
//! past any of them is refused naming what pushed it over: with them, the largest number
//! [`samples`] forms is under 2^119, so the `i128` arithmetic cannot overflow (the crate's
//! tests check that bound against big integers).

use core::fmt;

use super::{Time, lcm};
use crate::expand::GRID;
use alloc::vec::Vec;

/// `B`'s limit: every period of a piece is a whole number of `1/B` seconds, `B` ≤ 2^48.
pub const BASE_MAX: u64 = 1 << 48;
/// `T`'s limit: a piece's seconds (the lead, one pass, and its rest) are at most 2^17 (36 hours).
pub const SECONDS_MAX: u64 = 1 << 17;
/// The shortest period: a whole note every 2^-14 s (61 µs).
pub const PERIOD_MIN: Time = Time {
    num: 1,
    den: 1 << 14,
};
/// The longest period: a whole note every 2^15 s (nine hours).
pub const PERIOD_MAX: Time = Time {
    num: 1 << 15,
    den: 1,
};
/// The highest rate [`samples`] takes, 2^20 Hz: a bound of the arithmetic, a power of two above
/// every common device rate (8 000 to 768 000 Hz).
pub const RATE_MAX: u32 = 1 << 20;
/// The most segments a map may hold, ramp steps and fermata ends included: a guard on memory,
/// not one of the five limits (a ramp of `1/1024` steps over a hundred whole notes would be
/// 102 400).
pub const SEGMENTS_MAX: u64 = 1 << 20;

/// What a tempo map is built from: plain values, every time in whole notes from the piece's
/// start, every period in seconds a whole note.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TempoPlan {
    /// Where the piece ends.
    pub(crate) length: Time,
    /// Every other time that will be asked of the map (onsets, ends, lane points) is a multiple
    /// of `1 / grid`; the map's `D` is a multiple of it. 1 when there are none (0 reads as 1).
    pub(crate) grid: u64,
    /// The base: each holds from its place to the next. Sorted by place; the first must be at
    /// 0, since nothing gives a default tempo. One at or past the end is ignored, and of two at
    /// one place the later wins.
    pub(crate) tempos: Vec<Tempo>,
    /// Ritardandos and accelerandos; they may not overlap.
    pub(crate) ramps: Vec<Ramp>,
    /// The stretches under fermatas. Equal stretches are one fermata; others may not overlap.
    pub(crate) fermatas: Vec<Fermata>,
    /// How many times a fermata's stretch is slowed (a performance's `[time] fermata`). Above 0.
    pub(crate) fermata: Time,
    /// Seconds of silence after the piece (a loop's rest), counted in `T`.
    pub(crate) rest: Time,
}

impl TempoPlan {
    /// A piece of `length` with its base `tempos` (the first at 0), with no ramp, no fermata
    /// (slowed by 1 if one is added), and no rest. The `with_` methods add the rest.
    ///
    /// Every time that will be asked of the map ([`TempoMap::seconds_at`]: onsets, ends, lane
    /// points) is a multiple of `1 / grid`, at most [`GRID`]: the lcm of their denominators,
    /// 1 when there are none. The plan's own times join it by themselves. It is the caller's
    /// to give, since no one grid holds every time a score can: `1/3` and `1/2^32` are each
    /// allowed, but together they need a grid past `GRID`.
    pub fn new(length: Time, grid: u64, tempos: Vec<Tempo>) -> TempoPlan {
        TempoPlan {
            length,
            grid,
            tempos,
            ramps: Vec::new(),
            fermatas: Vec::new(),
            fermata: Time::WHOLE,
            rest: Time::ZERO,
        }
    }

    /// The ritardandos and accelerandos; they may not overlap.
    pub fn with_ramps(mut self, ramps: Vec<Ramp>) -> TempoPlan {
        self.ramps = ramps;
        self
    }

    /// The stretches under fermatas, each slowed `factor` times.
    pub fn with_fermatas(mut self, fermatas: Vec<Fermata>, factor: Time) -> TempoPlan {
        self.fermatas = fermatas;
        self.fermata = factor;
        self
    }

    /// Seconds of silence after the piece.
    pub fn with_rest(mut self, rest: Time) -> TempoPlan {
        self.rest = rest;
        self
    }

    /// Where the piece ends.
    pub fn length(&self) -> Time {
        self.length
    }

    /// Every other time that will be asked of the map is a multiple of `1 / grid`.
    pub fn grid(&self) -> u64 {
        self.grid
    }

    /// The base tempos, by place.
    pub fn tempos(&self) -> &[Tempo] {
        &self.tempos
    }

    /// The ritardandos and accelerandos.
    pub fn ramps(&self) -> &[Ramp] {
        &self.ramps
    }

    /// The stretches under fermatas.
    pub fn fermatas(&self) -> &[Fermata] {
        &self.fermatas
    }

    /// How many times a fermata's stretch is slowed.
    pub fn fermata(&self) -> Time {
        self.fermata
    }

    /// Seconds of silence after the piece.
    pub fn rest(&self) -> Time {
        self.rest
    }
}

/// A base tempo from `at` on.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tempo {
    /// Where it starts, in whole notes.
    pub at: Time,
    /// Seconds a whole note: [`period`] of a beat and beats a minute.
    pub period: Time,
}

impl Tempo {
    /// A base tempo of `period` seconds a whole note from `at` on.
    pub fn new(at: Time, period: Time) -> Tempo {
        Tempo { at, period }
    }
}

/// A ramp over `[from, to)` to `period`, in steps of `step` whole notes, which must divide the
/// span. Step `k` of `N` has `p_0 + (p_1 − p_0) × (k + 1) / N`, where `p_0` is the period in
/// force at `from` without the ramp: the last step has the new tempo, and it holds after, until
/// the next base tempo or ramp.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ramp {
    /// Where it starts, in whole notes.
    pub from: Time,
    /// Where it ends.
    pub to: Time,
    /// The tempo it reaches, in seconds a whole note.
    pub period: Time,
    /// The length of each step, in whole notes.
    pub step: Time,
}

impl Ramp {
    /// A ramp over `[from, to)` to `period`, in steps of `step`.
    pub fn new(from: Time, to: Time, period: Time, step: Time) -> Ramp {
        Ramp {
            from,
            to,
            period,
            step,
        }
    }
}

/// The stretch `[from, to)` of a note or rest under a fermata.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fermata {
    /// Where the held note or rest starts, in whole notes.
    pub from: Time,
    /// Where it ends.
    pub to: Time,
}

impl Fermata {
    /// The stretch `[from, to)`.
    pub fn new(from: Time, to: Time) -> Fermata {
        Fermata { from, to }
    }
}

/// Seconds a whole note for `bpm` beats of `beat` a minute: `Q:3/8=60` is 8/3. `None` for a
/// beat or tempo of zero or below, or past the arithmetic.
pub fn period(beat: Time, bpm: Time) -> Option<Time> {
    if !beat.is_positive() || !bpm.is_positive() {
        return None;
    }
    Time::whole(60).checked_div(beat.checked_mul(bpm)?)
}

/// A piece's tempo map: segments over one grid and one base. Made by
/// [`TempoMap::build`], or from a map's numbers stored elsewhere ([`TempoMap::from_parts`]).
///
/// A position in whole notes ([`Time`]) becomes exact [`Seconds`] by the map, and a sample
/// at a rate by [`samples`], the one rounding:
///
/// ```
/// use ascmearc_score::time::{Tempo, TempoMap, TempoPlan, Time, period, samples};
///
/// // Two bars of 4/4 at 120 quarter notes a minute, then a bar at 60.
/// let quarter = Time::new(1, 4).unwrap();
/// let fast = period(quarter, Time::whole(120)).unwrap(); // seconds a whole note: 2
/// let slow = period(quarter, Time::whole(60)).unwrap(); // 4
/// let plan = TempoPlan::new(
///     Time::whole(3),
///     4, // every time asked is a multiple of a quarter note
///     vec![Tempo::new(Time::ZERO, fast), Tempo::new(Time::whole(2), slow)],
/// );
/// let map = TempoMap::build(&plan)?;
///
/// let at = Time::new(5, 2).unwrap(); // half-way through the third bar
/// let seconds = map.seconds_at(at).unwrap();
/// assert_eq!(seconds.num(), 6 * seconds.den()); // two bars of 2 s, then 2 s more
/// assert_eq!(samples(seconds, 48_000), Some(288_000));
/// # Ok::<(), ascmearc_score::time::TempoError>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TempoMap {
    /// `D`: every time of the piece is a whole number of `1/D` whole notes.
    pub(crate) grid: u64,
    /// `B`: every period of the piece, and its rest, is a whole number of `1/B` seconds.
    pub(crate) base: u64,
    /// In order, covering `[0, end)` with no gap; two neighbours never have one period.
    pub(crate) segments: Vec<Segment>,
    /// Where the piece ends, in `1/D`.
    pub(crate) end: u64,
}

/// A stretch with one period, from its `from` to the next segment's (or the piece's end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    /// In `1/D` whole notes.
    pub(crate) from: u64,
    /// In `1/B` seconds a whole note.
    pub(crate) period: u64,
}

impl Segment {
    /// A segment from `from` (in `1/D` whole notes) with `period` (in `1/B` seconds a whole
    /// note).
    pub const fn new(from: u64, period: u64) -> Segment {
        Segment { from, period }
    }

    /// Where it starts, in `1/D` whole notes.
    #[inline]
    pub const fn from(&self) -> u64 {
        self.from
    }

    /// Its period, in `1/B` seconds a whole note.
    #[inline]
    pub const fn period(&self) -> u64 {
        self.period
    }
}

/// A number of seconds, `num / den`, not reduced; `den` is above 0. The map's are over `D × B`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seconds {
    pub(crate) num: i128,
    pub(crate) den: i128,
}

impl Seconds {
    /// `num / den` seconds, as given: not reduced, and `den` not checked ([`samples`] refuses a
    /// `den` not above 0).
    pub const fn new(num: i128, den: i128) -> Seconds {
        Seconds { num, den }
    }

    /// The numerator.
    #[inline]
    pub const fn num(&self) -> i128 {
        self.num
    }

    /// The denominator.
    #[inline]
    pub const fn den(&self) -> i128 {
        self.den
    }

    /// `self − other`, both over one denominator (as every second of one map is).
    pub fn checked_sub(self, other: Seconds) -> Option<Seconds> {
        if self.den != other.den {
            return None;
        }
        Some(Seconds {
            num: self.num.checked_sub(other.num)?,
            den: self.den,
        })
    }
}

/// Seconds `u` to a sample at `rate`, rounding half up: `floor((2 × n × rate + d) / (2 × d))`.
/// The only rounding of time there is. `u` may be below zero (a note of the lead,
/// measured from the loop's `from`). `None` for a rate of 0 or past [`RATE_MAX`], a denominator
/// not above 0, or past the arithmetic (which a map's limits rule out for its seconds).
pub fn samples(u: Seconds, rate: u32) -> Option<i64> {
    if rate == 0 || rate > RATE_MAX || u.den <= 0 {
        return None;
    }
    let numerator = u
        .num
        .checked_mul(2)?
        .checked_mul(i128::from(rate))?
        .checked_add(u.den)?;
    let divisor = u.den.checked_mul(2)?;
    i64::try_from(numerator.div_euclid(divisor)).ok()
}

/// What in a plan an error names: an index into its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// The plan's `length`, `grid`, or `rest`.
    Plan,
    /// A base tempo, by its index in [`TempoPlan::tempos`].
    Tempo(usize),
    /// A ramp, by its index in [`TempoPlan::ramps`].
    Ramp(usize),
    /// A fermata, by its index in [`TempoPlan::fermatas`].
    Fermata(usize),
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Source::Plan => write!(f, "the piece"),
            Source::Tempo(i) => write!(f, "tempo {}", i + 1),
            Source::Ramp(i) => write!(f, "ramp {}", i + 1),
            Source::Fermata(i) => write!(f, "fermata {}", i + 1),
        }
    }
}

/// Why a plan is refused. Each names what in the plan caused it; the loader turns that into a
/// file and a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TempoError {
    /// The piece has no length.
    Empty,
    /// No base tempo at 0: the standard gives no default.
    NoTempo,
    /// The tempos are not in order, or one is before 0.
    TempoOrder(usize),
    /// A ramp is empty, outside the piece, or its step is not above 0.
    RampSpan(usize),
    /// A ramp's step does not divide its span.
    RampStep(usize),
    /// Two ramps overlap.
    RampsOverlap(usize, usize),
    /// A fermata's stretch is empty or outside the piece.
    FermataSpan(usize),
    /// Two fermatas' stretches overlap and are not the same: two pauses asked at one moment.
    FermatasOverlap(usize, usize),
    /// The fermata factor is not above 0, or the rest is below 0.
    Value,
    /// `D` past 2^32.
    Grid(Source),
    /// `B` past 2^48.
    Base(Source),
    /// A period outside 2^-14 to 2^15 seconds a whole note.
    Period(Source),
    /// The piece's seconds and its rest past 2^17.
    Length,
    /// More segments than [`SEGMENTS_MAX`].
    Segments(Source),
    /// The exact arithmetic ran past `i64` while building.
    Overflow(Source),
}

impl fmt::Display for TempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TempoError::Empty => write!(f, "the piece has no length"),
            TempoError::NoTempo => write!(
                f,
                "no tempo at the start: the standard gives no default, so write a Q: or a [tempo]"
            ),
            TempoError::TempoOrder(i) => write!(f, "tempo {} is out of order", i + 1),
            TempoError::RampSpan(i) => write!(
                f,
                "ramp {} must end after it starts, inside the piece, with a step above 0",
                i + 1
            ),
            TempoError::RampStep(i) => write!(f, "ramp {}'s step does not divide its span", i + 1),
            TempoError::RampsOverlap(a, b) => {
                write!(f, "ramps {} and {} overlap", a + 1, b + 1)
            }
            TempoError::FermataSpan(i) => {
                write!(
                    f,
                    "fermata {} must end after it starts, inside the piece",
                    i + 1
                )
            }
            TempoError::FermatasOverlap(a, b) => write!(
                f,
                "fermatas {} and {} overlap without being the same stretch: two pauses at one moment",
                a + 1,
                b + 1
            ),
            TempoError::Value => write!(
                f,
                "the fermata factor must be above 0, and the rest not below 0"
            ),
            TempoError::Grid(s) => write!(
                f,
                "{s} takes the times' common denominator past 2^32: use a coarser step"
            ),
            TempoError::Base(s) => write!(
                f,
                "{s} takes the periods' common denominator past 2^48: use a rounder tempo or a coarser step"
            ),
            TempoError::Period(s) => write!(
                f,
                "{s} makes a whole note last outside 2^-14 to 2^15 seconds"
            ),
            TempoError::Length => write!(f, "the piece and its rest last past 2^17 seconds"),
            TempoError::Segments(s) => write!(
                f,
                "{s} takes the tempo map past {SEGMENTS_MAX} segments: use a coarser step"
            ),
            TempoError::Overflow(s) => write!(f, "{s} runs past the exact arithmetic"),
        }
    }
}

impl core::error::Error for TempoError {}

/// A segment while the map is built: its place and period as fractions, what set it, and the
/// fermata that slowed it.
#[derive(Clone, Copy, Debug)]
struct Entry {
    at: Time,
    period: Time,
    /// Before a fermata multiplied it.
    plain: Time,
    source: Source,
    fermata: Option<usize>,
}

impl Entry {
    fn new(at: Time, period: Time, source: Source) -> Entry {
        Entry {
            at,
            period,
            plain: period,
            source,
            fermata: None,
        }
    }
}

/// The index of the entry in force at `x`: the last at or before it. The first entry is at 0.
fn in_force(entries: &[Entry], x: Time) -> usize {
    entries.partition_point(|e| e.at <= x).saturating_sub(1)
}

/// Makes `x` an entry's place, with the period in force there, unless it is one already or the
/// end. Returns its index.
fn split(entries: &mut Vec<Entry>, x: Time) -> usize {
    let i = entries.partition_point(|e| e.at < x);
    if entries.get(i).is_some_and(|e| e.at == x) {
        return i;
    }
    let mut e = entries[i - 1];
    e.at = x;
    entries.insert(i, e);
    i
}

/// `a / b ≤ c / d` for `b`, `d` above 0, exactly and with no product (by their continued
/// fractions).
fn fraction_le(a: u128, b: u128, c: u128, d: u128) -> bool {
    let (qa, qc) = (a / b, c / d);
    if qa != qc {
        return qa < qc;
    }
    let (ra, rc) = (a % b, c % d);
    if ra == 0 {
        return true;
    }
    if rc == 0 {
        return false;
    }
    // ra/b ≤ rc/d ⇔ d/rc ≤ b/ra
    fraction_le(d, rc, b, ra)
}

fn in_piece(x: Time, length: Time) -> bool {
    x >= Time::ZERO && x <= length
}

impl TempoMap {
    /// Builds the map of a plan, or refuses it: a plan out of order, or past one of the limits
    /// above.
    pub fn build(plan: &TempoPlan) -> Result<TempoMap, TempoError> {
        let length = plan.length;
        if !length.is_positive() {
            return Err(TempoError::Empty);
        }
        if !plan.fermata.is_positive() || plan.rest < Time::ZERO {
            return Err(TempoError::Value);
        }

        // 1. The base.
        let mut entries: Vec<Entry> = Vec::new();
        for (i, t) in plan.tempos.iter().enumerate() {
            // Against the tempo before, even one past the end that is ignored.
            let before = i.checked_sub(1).map(|j| plan.tempos[j].at);
            if t.at < Time::ZERO || before.is_some_and(|b| b > t.at) {
                return Err(TempoError::TempoOrder(i));
            }
            if t.at >= length {
                continue;
            }
            if entries.last().is_some_and(|e| e.at == t.at) {
                entries.pop();
            }
            entries.push(Entry::new(t.at, t.period, Source::Tempo(i)));
        }
        if entries.first().is_none_or(|e| !e.at.is_zero()) {
            return Err(TempoError::NoTempo);
        }

        // 2. The ramps, in order of place.
        let mut ramps: Vec<usize> = (0..plan.ramps.len()).collect();
        ramps.sort_by_key(|&i| plan.ramps[i].from);
        let mut steps_total: u64 = 0;
        let mut counts = vec![0_i64; plan.ramps.len()];
        for (n, &i) in ramps.iter().enumerate() {
            let r = &plan.ramps[i];
            if r.from >= r.to || !in_piece(r.from, length) || !in_piece(r.to, length) {
                return Err(TempoError::RampSpan(i));
            }
            if !r.step.is_positive() {
                return Err(TempoError::RampSpan(i));
            }
            if let Some(&j) = n.checked_sub(1).map(|p| &ramps[p])
                && plan.ramps[j].to > r.from
            {
                return Err(TempoError::RampsOverlap(j, i));
            }
            let overflow = TempoError::Overflow(Source::Ramp(i));
            let count =
                r.to.checked_sub(r.from)
                    .and_then(|span| span.checked_div(r.step))
                    .ok_or(overflow)?;
            if count.den() != 1 {
                return Err(TempoError::RampStep(i));
            }
            counts[i] = count.num();
            steps_total = steps_total.saturating_add(count.num().unsigned_abs());
            if steps_total > SEGMENTS_MAX {
                return Err(TempoError::Segments(Source::Ramp(i)));
            }
        }
        for &i in &ramps {
            let r = &plan.ramps[i];
            let overflow = TempoError::Overflow(Source::Ramp(i));
            let p0 = entries[in_force(&entries, r.from)].period;
            let rise = r.period.checked_sub(p0).ok_or(overflow)?;
            let n = counts[i];
            let start = entries.partition_point(|e| e.at < r.from);
            let stop = entries.partition_point(|e| e.at < r.to);
            let held_by_base = entries.get(stop).is_some_and(|e| e.at == r.to);
            let mut steps = Vec::with_capacity(usize::try_from(n).unwrap_or(0) + 1);
            for k in 0..n {
                let at = r
                    .step
                    .checked_scale(k, 1)
                    .and_then(|o| r.from.checked_add(o))
                    .ok_or(overflow)?;
                let p = rise
                    .checked_scale(k + 1, n)
                    .and_then(|d| p0.checked_add(d))
                    .ok_or(overflow)?;
                steps.push(Entry::new(at, p, Source::Ramp(i)));
            }
            if !held_by_base && r.to < length {
                steps.push(Entry::new(r.to, r.period, Source::Ramp(i)));
            }
            entries.splice(start..stop, steps);
        }

        // 3. The fermatas, multiplied on top.
        let mut fermatas: Vec<usize> = (0..plan.fermatas.len()).collect();
        fermatas.sort_by_key(|&i| (plan.fermatas[i].from, plan.fermatas[i].to));
        let mut last: Option<usize> = None;
        for &i in &fermatas {
            let s = plan.fermatas[i];
            if s.from >= s.to || !in_piece(s.from, length) || !in_piece(s.to, length) {
                return Err(TempoError::FermataSpan(i));
            }
            if let Some(j) = last {
                let prev = plan.fermatas[j];
                if prev == s {
                    continue; // the same stretch in another voice: one fermata
                }
                if prev.to > s.from {
                    return Err(TempoError::FermatasOverlap(j, i));
                }
            }
            last = Some(i);
            let first = split(&mut entries, s.from);
            let stop = if s.to < length {
                split(&mut entries, s.to)
            } else {
                entries.len()
            };
            for e in &mut entries[first..stop] {
                e.period = e
                    .period
                    .checked_mul(plan.fermata)
                    .ok_or(TempoError::Overflow(Source::Fermata(i)))?;
                e.fermata = Some(i);
            }
            if entries.len() as u64 > SEGMENTS_MAX {
                return Err(TempoError::Segments(Source::Fermata(i)));
            }
        }

        // The periods' range, before neighbours are merged, so that whether a period is checked
        // does not depend on its neighbour's.
        for e in &entries {
            let out = |p: Time| p < PERIOD_MIN || p > PERIOD_MAX;
            if out(e.plain) {
                return Err(TempoError::Period(e.source));
            }
            if out(e.period) {
                return Err(TempoError::Period(
                    e.fermata.map_or(e.source, Source::Fermata),
                ));
            }
        }

        // Neighbours with one period are one segment.
        entries.dedup_by(|later, earlier| later.period == earlier.period);

        // `D` and `B`.
        let grid = grid(plan, &entries)?;
        let mut base: u64 = 1;
        for e in &entries {
            let with = |b: u64, p: Time| lcm(b, p.den().unsigned_abs()).filter(|&b| b <= BASE_MAX);
            // Over the limit: the fermata is named only if the period it slowed was not.
            let cause = match with(base, e.plain) {
                Some(_) => e.fermata.map_or(e.source, Source::Fermata),
                None => e.source,
            };
            base = with(base, e.period).ok_or(TempoError::Base(cause))?;
        }
        // The rest's denominator joins `B` (design §7.4), so a pass's length, `S(end) − S(from)
        // + rest`, is an integer over `D × B` and the bound covers it.
        base = lcm(base, plan.rest.den().unsigned_abs())
            .filter(|&b| b <= BASE_MAX)
            .ok_or(TempoError::Base(Source::Plan))?;

        // Integers over `D` and `B`. A place is under the end ≤ 2^63 (checked below by `T`);
        // a period is under 2^15 × B ≤ 2^63.
        let ticks = |t: Time| -> Option<u128> {
            let den = u128::from(t.den().unsigned_abs());
            u128::from(t.num().unsigned_abs()).checked_mul(u128::from(grid) / den)
        };
        let end = ticks(length).ok_or(TempoError::Length)?;
        let mut whole: u128 = 0; // N(end)
        let mut segments = Vec::with_capacity(entries.len());
        for (k, e) in entries.iter().enumerate() {
            let from = ticks(e.at).ok_or(TempoError::Length)?;
            let next = entries.get(k + 1).map_or(Some(end), |n| ticks(n.at));
            let next = next.ok_or(TempoError::Length)?;
            let period = u128::from(e.period.num().unsigned_abs())
                * (u128::from(base) / u128::from(e.period.den().unsigned_abs()));
            whole = (next - from)
                .checked_mul(period)
                .and_then(|n| whole.checked_add(n))
                .ok_or(TempoError::Length)?;
            segments.push((from, period));
        }

        // `T`: N(end) / (D × B) + rest ≤ 2^17.
        let db = u128::from(grid) * u128::from(base);
        let most = u128::from(SECONDS_MAX) * db;
        let rest = (
            u128::from(plan.rest.num().unsigned_abs()),
            u128::from(plan.rest.den().unsigned_abs()),
        );
        if whole > most || !fraction_le(rest.0, rest.1, most - whole, db) {
            return Err(TempoError::Length);
        }

        // By the limits every field fits its type (§7.3); checked all the same.
        let fit = |x: u128| u64::try_from(x).map_err(|_| TempoError::Length);
        Ok(TempoMap {
            grid,
            base,
            segments: segments
                .into_iter()
                .map(|(from, period)| {
                    Ok(Segment {
                        from: fit(from)?,
                        period: fit(period)?,
                    })
                })
                .collect::<Result<_, TempoError>>()?,
            end: fit(end)?,
        })
    }

    /// A map from its numbers as another store keeps them (a packed piece's), not checked:
    /// the other methods assume what [`TempoMap::build`] guarantees (segments in order from 0,
    /// before `end`, `grid` and `base` above 0), so a caller that reads stored numbers checks
    /// them.
    pub fn from_parts(grid: u64, base: u64, segments: Vec<Segment>, end: u64) -> TempoMap {
        TempoMap {
            grid,
            base,
            segments,
            end,
        }
    }

    /// `D`: every time of the piece is a whole number of `1/D` whole notes.
    #[inline]
    pub fn grid(&self) -> u64 {
        self.grid
    }

    /// `B`: every period of the piece, and its rest, is a whole number of `1/B` seconds.
    #[inline]
    pub fn base(&self) -> u64 {
        self.base
    }

    /// In order, covering `[0, end)` with no gap; two neighbours never have one period.
    #[inline]
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Where the piece ends, in `1/D`.
    #[inline]
    pub fn end(&self) -> u64 {
        self.end
    }

    /// `t` in `1/D`; `None` when it is not on the grid or is outside the piece.
    pub fn ticks(&self, t: Time) -> Option<u64> {
        if t < Time::ZERO {
            return None;
        }
        let den = t.den().unsigned_abs();
        if !self.grid.is_multiple_of(den) {
            return None;
        }
        let n = u128::from(t.num().unsigned_abs()) * u128::from(self.grid / den);
        u64::try_from(n).ok().filter(|&n| n <= self.end)
    }

    /// `S(t)`: the second at which `t` (in `1/D`) falls, over `D × B`. `None` past the end.
    pub fn seconds(&self, t: u64) -> Option<Seconds> {
        if t > self.end {
            return None;
        }
        let mut n: u128 = 0;
        for (k, s) in self.segments.iter().enumerate() {
            if s.from >= t {
                break;
            }
            let next = self.segments.get(k + 1).map_or(self.end, |n| n.from).min(t);
            n = n.checked_add(u128::from(next - s.from).checked_mul(u128::from(s.period))?)?;
        }
        Some(Seconds {
            num: i128::try_from(n).ok()?,
            den: i128::from(self.grid).checked_mul(i128::from(self.base))?,
        })
    }

    /// `S(t)` of a time in whole notes. `None`, as [`TempoMap::ticks`], when `t` is not on the
    /// map's grid (a multiple of `1/D`, [`TempoPlan::new`]'s `grid`) or is outside the piece.
    pub fn seconds_at(&self, t: Time) -> Option<Seconds> {
        self.seconds(self.ticks(t)?)
    }
}

/// `D`: the lcm of the plan's grid and the denominator of every time in it, at most 2^32,
/// naming the first to push it over.
fn grid(plan: &TempoPlan, entries: &[Entry]) -> Result<u64, TempoError> {
    let mut d: u64 = 1;
    let join = |d0: &mut u64, n: u64, s: Source| {
        *d0 = lcm(*d0, n)
            .filter(|&g| g <= GRID)
            .ok_or(TempoError::Grid(s))?;
        Ok::<(), TempoError>(())
    };
    let den = |t: Time| t.den().unsigned_abs();
    join(&mut d, plan.grid.max(1), Source::Plan)?;
    join(&mut d, den(plan.length), Source::Plan)?;
    for (i, t) in plan.tempos.iter().enumerate() {
        if t.at < plan.length {
            join(&mut d, den(t.at), Source::Tempo(i))?;
        }
    }
    for (i, r) in plan.ramps.iter().enumerate() {
        for t in [r.from, r.to, r.step] {
            join(&mut d, den(t), Source::Ramp(i))?;
        }
    }
    for (i, f) in plan.fermatas.iter().enumerate() {
        for t in [f.from, f.to] {
            join(&mut d, den(t), Source::Fermata(i))?;
        }
    }
    // Every entry's place is one of the times above, or a ramp's `from` plus steps.
    debug_assert!(entries.iter().all(|e| d.is_multiple_of(den(e.at))));
    Ok(d)
}
