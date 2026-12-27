//! A piece's exact time at one rate: the sample of a position, and the loop's origins.
//!
//! `S(t) = N(t) / (D × B)`, with `N` summed once over the tempo map's segments ([`Clock::extend`]:
//! a running sum at each segment's start) so that a position costs a search and not a walk.
//! **One definition of the sample an event is played on**: `at(t) = samples(S(t) − S(from))`,
//! the score crate's one rounding, half up; zero or below in the lead. A pass's origin is
//! [`Origins`]'s.

use ascmearc_score::time::{Seconds, TempoMap, samples};

use crate::Error;
use crate::packed::PackedPiece;
use alloc::vec::Vec;

/// `N` and `samples` for one piece at one rate.
#[derive(Clone, Debug)]
pub(crate) struct Clock {
    /// Each segment's start, in `1/D`.
    starts: Vec<u64>,
    periods: Vec<u64>,
    /// `N` at each segment's start.
    sums: Vec<u128>,
    /// `N` at the end of the segments summed so far.
    sum: u128,
    /// `D × B`.
    db: i128,
    /// `N(from)`: 0 without a loop.
    from: i128,
    rate: u32,
}

impl Clock {
    /// The clock of `piece` (checked by [`PackedPiece::read`], so every sum fits) at `rate`, begun:
    /// [`Clock::extend`] sums its segments a bounded number at a time (a tempo map may have a
    /// million), and [`Clock::finish`] places the loop.
    pub(crate) fn begin(piece: &PackedPiece, rate: u32) -> Clock {
        let tempo = &piece.tempo;
        let count = tempo.segments().len();
        Clock {
            starts: Vec::with_capacity(count),
            periods: Vec::with_capacity(count),
            sums: Vec::with_capacity(count),
            sum: 0,
            db: i128::from(tempo.grid()) * i128::from(tempo.base()),
            from: 0,
            rate,
        }
    }

    /// Sums at most `n` more of `tempo`'s segments; whether all of them are summed.
    pub(crate) fn extend(&mut self, tempo: &TempoMap, n: usize) -> bool {
        let first = self.sums.len();
        let last = (first + n).min(tempo.segments().len());
        for k in first..last {
            let s = tempo.segments()[k];
            self.sums.push(self.sum);
            self.starts.push(s.from());
            self.periods.push(s.period());
            let next = tempo
                .segments()
                .get(k + 1)
                .map_or(tempo.end(), |n| n.from());
            self.sum += u128::from(next - s.from()) * u128::from(s.period());
        }
        last == tempo.segments().len()
    }

    /// `N(from)` once every segment is summed.
    pub(crate) fn finish(&mut self, piece: &PackedPiece) {
        if let Some(l) = piece.looped {
            self.from = self.n(l.from);
        }
    }

    /// `N(t)`: `S(t) × D × B`. At most 2^17 × 2^80 (the piece's limits), so an `i128` holds it.
    pub(crate) fn n(&self, t: u64) -> i128 {
        let k = self.starts.partition_point(|&s| s <= t).saturating_sub(1);
        let sum = self.sums[k] + u128::from(t - self.starts[k]) * u128::from(self.periods[k]);
        sum as i128
    }

    /// The sample `t` is played on in its pass, counted from the pass's origin:
    /// `samples(S(t) − S(from))`.
    pub(crate) fn at(&self, t: u64) -> Result<i64, Error> {
        let u = Seconds::new(self.n(t) - self.from, self.db);
        samples(u, self.rate).ok_or_else(|| Error::invalid("a sample past the arithmetic"))
    }

    /// The tempo segments' starts strictly between `from` and `to`: where a straight line of the
    /// score bends against samples.
    pub(crate) fn cuts(&self, from: u64, to: u64) -> &[u64] {
        let first = self.starts.partition_point(|&s| s <= from);
        let last = self.starts.partition_point(|&s| s < to).max(first);
        &self.starts[first..last]
    }
}

impl PackedPiece {
    /// How long it is, in whole milliseconds: what comes before its loop (a piece with none: all
    /// of it), and one time round the loop with its rest (none: 0; a scene: all of it).
    pub fn length(&self) -> Result<(u64, u64), Error> {
        let mut clock = Clock::begin(self, 1000);
        clock.extend(&self.tempo, self.tempo.segments().len());
        clock.finish(self);
        if self.looped.is_none() {
            return Ok((clock.at(self.tempo.end())?.unsigned_abs(), 0));
        }
        let origins = Origins::new(self, &clock)?;
        Ok(match self.looped {
            Some(l) if l.to.is_some() => (origins.q, 0),
            _ => (origins.origin, origins.q),
        })
    }
}

/// How many cuts `[from, to]` has on `tempo`'s segments, without a clock: [`Clock::cuts`]'s
/// count, for the size (the same at every rate).
pub(crate) fn cut_count(tempo: &TempoMap, from: u64, to: u64) -> usize {
    let first = tempo.segments().partition_point(|s| s.from() <= from);
    let last = tempo
        .segments()
        .partition_point(|s| s.from() < to)
        .max(first);
    last - first
}

/// The loop's arithmetic: with `Q` the common denominator, the lead is `A / Q` samples and a
/// pass `P / Q`; a pass is `q = P div Q` samples and `r = P mod Q` over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Origins {
    /// `O_0`: `(2A + Q) div 2Q`.
    pub origin: u64,
    /// `(2A + Q) mod 2Q`.
    pub carry: u128,
    pub q: u64,
    pub r: u128,
    /// `Q`.
    pub den: u128,
}

impl Origins {
    /// A piece with no loop: one pass from 0, and nothing to turn.
    pub const ONCE: Origins = Origins {
        origin: 0,
        carry: 1,
        q: 0,
        r: 0,
        den: 1,
    };

    /// The origins of `piece` at `rate`. `Q` is `D × B` (the rest's denominator divides `B`,
    /// [`PackedPiece::read`]), `A = N(from) × rate`, and `P = (N(end) − N(from) + rest × D × B)
    /// × rate`: under 2^119 by the tempo map's bounds ([`PackedPiece::read`]).
    pub(crate) fn new(piece: &PackedPiece, clock: &Clock) -> Result<Origins, Error> {
        let Some(l) = piece.looped else {
            return Ok(Origins::ONCE);
        };
        let tempo = &piece.tempo;
        let den = clock.db as u128;
        let rate = u128::from(clock.rate);
        // A scene begins at its stream's first sample.
        let a = if l.to.is_some() {
            0
        } else {
            clock.from as u128 * rate
        };
        let (num, rest_den) = l.rest;
        let rest = num.unsigned_abs() as u128
            * (u128::from(tempo.base()) / rest_den.unsigned_abs() as u128)
            * u128::from(tempo.grid());
        let body = clock.n(l.to.unwrap_or(tempo.end())) as u128 - clock.from as u128;
        let p = (body + rest)
            .checked_mul(rate)
            .ok_or_else(|| Error::invalid("a pass past the arithmetic"))?;
        Origins::of(a, p, den)
    }

    /// The origins of a lead of `a / den` samples and a pass of `p / den`.
    pub fn of(a: u128, p: u128, den: u128) -> Result<Origins, Error> {
        let fault = || Error::invalid("a loop past the arithmetic");
        let q = u64::try_from(p / den).map_err(|_| fault())?;
        if q == 0 {
            return Err(Error::invalid("a pass shorter than a sample"));
        }
        let first = a
            .checked_mul(2)
            .and_then(|x| x.checked_add(den))
            .ok_or_else(fault)?;
        let twice = den.checked_mul(2).ok_or_else(fault)?;
        Ok(Origins {
            origin: u64::try_from(first / twice).map_err(|_| fault())?,
            carry: first % twice,
            q,
            r: p % den,
            den,
        })
    }

    /// The origin after one turn from `origin` with `carry`: `origin + q`, and one more when
    /// the carry comes round. Returns the new origin and carry.
    pub fn turn(&self, origin: u64, carry: u128) -> (u64, u128) {
        let mut origin = origin + self.q;
        let mut carry = carry + 2 * self.r;
        if carry >= 2 * self.den {
            carry -= 2 * self.den;
            origin += 1;
        }
        (origin, carry)
    }

    /// The pass a sample falls in, and that pass's origin: the last `k` whose origin `O_k`
    /// (`floor((2 × (A + k × P) + Q) / 2Q)`, the cursor's) is at or before `sample`; pass 0
    /// for a sample before `O_1`, the lead's too. Exact: a search over `k`, each `O_k` in
    /// closed form.
    pub fn pass_of(&self, sample: u64) -> (u64, u64) {
        let at = |k: u64| -> Option<u64> {
            let twice = u128::from(k).checked_mul(self.r.checked_mul(2)?)?;
            let over = self.carry.checked_add(twice)? / self.den.checked_mul(2)?;
            (self.origin)
                .checked_add(k.checked_mul(self.q)?)?
                .checked_add(u64::try_from(over).ok()?)
        };
        if self.q == 0 || sample <= self.origin {
            return (0, self.origin);
        }
        // `O_k` is at least `origin + k × q`, so no later pass begins by `sample`.
        let (mut low, mut high) = (0, (sample - self.origin) / self.q);
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            match at(mid) {
                Some(o) if o <= sample => low = mid,
                _ => high = mid - 1,
            }
        }
        (low, at(low).unwrap_or(self.origin))
    }
}
