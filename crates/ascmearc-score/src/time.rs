//! Musical time: a reduced fraction of a **whole note**, `i64` over `i64`, with
//! checked arithmetic. Nothing is ever rounded: ABC's lengths are fractions of a whole note
//! already, and tuplets bring 3, 5, 7, and 9 into the denominator.
//!
//! The tempo map, seconds, and samples are in [`tempo`].

use core::cmp::Ordering;
use core::fmt;

#[cfg(test)]
mod big;
pub mod tempo;
#[cfg(test)]
mod tempo_proptests;
#[cfg(test)]
mod tempo_tests;

pub use tempo::{
    Fermata, Ramp, Seconds, Segment, Source, Tempo, TempoError, TempoMap, TempoPlan, period,
    samples,
};

/// A point or a length in whole notes, or another exact fraction the music's time is reckoned
/// with: seconds, a period (seconds a whole note), a factor, a tempo's beats a minute. Always
/// reduced, with a positive denominator, so two equal times have equal fields and `==` is
/// exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Time {
    num: i64,
    den: i64,
}

/// The greatest common divisor of two numbers' magnitudes, as `u64` (so `i64::MIN` has one).
fn gcd(a: i64, b: i64) -> u64 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Time {
    /// Nothing: the start of a piece.
    pub const ZERO: Time = Time { num: 0, den: 1 };
    /// One whole note.
    pub const WHOLE: Time = Time { num: 1, den: 1 };

    /// `num / den`, reduced; `None` when `den` is zero or the reduced fraction does not fit.
    pub fn new(num: i64, den: i64) -> Option<Time> {
        if den == 0 {
            return None;
        }
        let g = gcd(num, den).max(1);
        let n = i64::try_from(num.unsigned_abs() / g).ok()?;
        let d = i64::try_from(den.unsigned_abs() / g).ok()?;
        let negative = n != 0 && (num < 0) != (den < 0);
        Some(Time {
            num: if negative { -n } else { n },
            den: d,
        })
    }

    /// A whole number of whole notes.
    pub const fn whole(n: i64) -> Time {
        Time { num: n, den: 1 }
    }

    /// The numerator, carrying the sign.
    pub const fn num(self) -> i64 {
        self.num
    }

    /// The denominator: always above zero.
    pub const fn den(self) -> i64 {
        self.den
    }

    /// Whether it is zero.
    pub const fn is_zero(self) -> bool {
        self.num == 0
    }

    /// Whether it is above zero.
    pub const fn is_positive(self) -> bool {
        self.num > 0
    }

    /// `self + other`; `None` when the reduced sum does not fit.
    pub fn checked_add(self, other: Time) -> Option<Time> {
        let g = i64::try_from(gcd(self.den, other.den)).ok()?;
        let left = self.num.checked_mul(other.den / g)?;
        let right = other.num.checked_mul(self.den / g)?;
        let den = (self.den / g).checked_mul(other.den)?;
        Time::new(left.checked_add(right)?, den)
    }

    /// `self − other`; `None` when the reduced difference does not fit.
    pub fn checked_sub(self, other: Time) -> Option<Time> {
        self.checked_add(Time {
            num: other.num.checked_neg()?,
            den: other.den,
        })
    }

    /// `self × other`; `None` when the reduced product does not fit.
    pub fn checked_mul(self, other: Time) -> Option<Time> {
        // Cross-reduce first, so a product that fits once reduced is not refused.
        let a = i64::try_from(gcd(self.num, other.den).max(1)).ok()?;
        let b = i64::try_from(gcd(other.num, self.den).max(1)).ok()?;
        Time::new(
            (self.num / a).checked_mul(other.num / b)?,
            (self.den / b).checked_mul(other.den / a)?,
        )
    }

    /// `self × num / den`.
    pub fn checked_scale(self, num: i64, den: i64) -> Option<Time> {
        self.checked_mul(Time::new(num, den)?)
    }

    /// `self / other`; `None` when `other` is zero.
    pub fn checked_div(self, other: Time) -> Option<Time> {
        if other.num == 0 {
            return None;
        }
        self.checked_mul(Time::new(other.den, other.num)?)
    }
}

impl Ord for Time {
    fn cmp(&self, other: &Time) -> Ordering {
        // Both denominators are positive, so cross-multiplying keeps the order. In 128 bits
        // the products cannot overflow.
        (i128::from(self.num) * i128::from(other.den))
            .cmp(&(i128::from(other.num) * i128::from(self.den)))
    }
}

impl PartialOrd for Time {
    fn partial_cmp(&self, other: &Time) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Time {
    /// `0`, `3`, `3/8`, `-1/2`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

/// A share of a length: an exact fraction above 0 and at most 1. A gate is one, the part of a
/// note's written length that sounds; it is not a time, though it multiplies one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Share(Time);

impl Share {
    /// All of a length.
    pub const ALL: Share = Share(Time::WHOLE);

    /// `x` as a share; `None` unless it is above 0 and at most 1.
    pub fn new(x: Time) -> Option<Share> {
        (x.is_positive() && x <= Time::WHOLE).then_some(Share(x))
    }

    /// The fraction.
    pub const fn get(self) -> Time {
        self.0
    }

    /// This share of `length`; `None` when the product does not fit.
    pub fn of(self, length: Time) -> Option<Time> {
        length.checked_mul(self.0)
    }
}

impl fmt::Display for Share {
    /// As its fraction: `1`, `7/8`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The least common multiple of two positive numbers, or `None` past `u64`.
pub(crate) fn lcm(a: u64, b: u64) -> Option<u64> {
    let mut x = a;
    let mut y = b;
    while y != 0 {
        (x, y) = (y, x % y);
    }
    (a / x.max(1)).checked_mul(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(num: i64, den: i64) -> Time {
        Time::new(num, den).expect("a time")
    }

    #[test]
    fn times_are_reduced_with_a_positive_denominator() {
        assert_eq!(t(6, 8), t(3, 4));
        assert_eq!((t(6, 8).num(), t(6, 8).den()), (3, 4));
        assert_eq!((t(3, -4).num(), t(3, -4).den()), (-3, 4));
        assert_eq!((t(-3, -4).num(), t(-3, -4).den()), (3, 4));
        assert_eq!((t(0, -4).num(), t(0, -4).den()), (0, 1));
        assert_eq!(Time::new(1, 0), None);
        assert_eq!(Time::new(i64::MIN, 1), None);
        assert_eq!(Time::new(i64::MIN, 2), Some(t(i64::MIN / 2, 1)));
    }

    #[test]
    fn arithmetic_is_exact() {
        assert_eq!(t(1, 3).checked_add(t(1, 6)), Some(t(1, 2)));
        assert_eq!(t(1, 3).checked_sub(t(1, 2)), Some(t(-1, 6)));
        assert_eq!(t(2, 3).checked_mul(t(9, 4)), Some(t(3, 2)));
        assert_eq!(t(3, 8).checked_scale(2, 3), Some(t(1, 4)));
        assert_eq!(t(3, 8).checked_div(t(1, 8)), Some(t(3, 1)));
        assert_eq!(t(3, 8).checked_div(Time::ZERO), None);
        // The Vorspiel: 136 bars of 6/8 are 102 whole notes.
        let bar = t(6, 8);
        assert_eq!(bar.checked_scale(136, 1), Some(Time::whole(102)));
    }

    #[test]
    fn overflow_is_none_never_a_wrapped_number() {
        let big = t(i64::MAX, 1);
        assert_eq!(big.checked_add(Time::WHOLE), None);
        assert_eq!(big.checked_mul(t(2, 1)), None);
        // Cross-reduction lets a product that fits through.
        assert_eq!(
            t(i64::MAX, 3).checked_mul(t(3, i64::MAX)),
            Some(Time::WHOLE)
        );
        let p = t(1, 2_147_483_647); // primes under 2^31: their product fits, a third does not
        let q = t(1, 2_147_483_629);
        assert_eq!(p.checked_add(q).map(|_| ()), Some(()));
        assert_eq!(p.checked_mul(q).and_then(|x| x.checked_mul(p)), None);
    }

    #[test]
    fn order_and_display() {
        assert!(t(1, 3) < t(1, 2));
        assert!(t(-1, 2) < Time::ZERO);
        assert!(t(i64::MAX, 3) > t(i64::MAX - 1, 3));
        assert_eq!(t(3, 8).to_string(), "3/8");
        assert_eq!(Time::whole(3).to_string(), "3");
        assert_eq!(t(-1, 2).to_string(), "-1/2");
    }

    #[test]
    fn a_share_is_above_0_and_at_most_all() {
        assert_eq!(Share::new(Time::ZERO), None);
        assert_eq!(Share::new(t(-1, 2)), None);
        assert_eq!(Share::new(t(9, 8)), None);
        assert_eq!(Share::new(Time::WHOLE), Some(Share::ALL));
        let seven = Share::new(t(7, 8)).expect("a share");
        assert_eq!(seven.get(), t(7, 8));
        assert_eq!(seven.of(t(1, 4)), Some(t(7, 32)));
        assert_eq!(seven.to_string(), "7/8");
        assert!(seven < Share::ALL);
    }

    #[test]
    fn lcm_is_checked() {
        assert_eq!(lcm(4, 6), Some(12));
        assert_eq!(lcm(u64::MAX, 2), None);
    }
}
