//! Values in 16.16 fixed point, so that no value needs a float: a gain in dB, a pitch in semitones, a pan,
//! a share. Every one is an integer count of 1/65536.
//!
//! This is the crate's one file that names a float: [`Fixed::from_toml`], which turns a toml
//! number into fixed point by one IEEE multiply by a power of two (exact) and one round (exact
//! too), and the deserializer that calls it. The crate's tests allow this file and no other.

use core::fmt;

use crate::time::Time;
use alloc::string::String;

/// `raw / 65536`: [`Fixed::from_raw`] and [`Fixed::raw`] are the count itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fixed(pub(crate) i32);

/// One, in raw units.
pub const ONE: i32 = 1 << 16;

impl Fixed {
    /// Zero.
    pub const ZERO: Fixed = Fixed(0);
    /// One.
    pub const ONE: Fixed = Fixed(ONE);

    /// `raw` units of 1/65536.
    pub const fn from_raw(raw: i32) -> Fixed {
        Fixed(raw)
    }

    /// The count of 1/65536.
    pub const fn raw(self) -> i32 {
        self.0
    }

    /// A whole number, or `None` past the 16 integer bits.
    pub const fn int(n: i32) -> Option<Fixed> {
        if n < -(1 << 15) || n >= (1 << 15) {
            None
        } else {
            Some(Fixed(n << 16))
        }
    }

    /// A toml number: one multiply by 65536 (exact: a power of two) and a round to the nearest,
    /// halves away from zero (exact). `None` for a number that is not finite or does not fit.
    /// The one place a float is named.
    #[allow(clippy::float_arithmetic)]
    pub fn from_toml(x: f64) -> Option<Fixed> {
        let scaled = x * 65536.0;
        // The numbers that round into the 32 bits; NaN fails both comparisons. Both bounds are
        // exact in an `f64`.
        if !(scaled > -2_147_483_648.5 && scaled < 2_147_483_647.5) {
            return None;
        }
        // `f64::round` without the standard library (`no_std`): the cast truncates towards zero,
        // exactly in this range, and the fraction left is exact too (both are multiples of the
        // value's last bit), so a half or more moves one away from zero.
        let whole = scaled as i64;
        let fraction = scaled - whole as f64;
        let rounded = if fraction >= 0.5 {
            whole + 1
        } else if fraction <= -0.5 {
            whole - 1
        } else {
            whole
        };
        // In range, by the bounds above.
        i32::try_from(rounded).ok().map(Fixed)
    }

    /// `self + other`; `None` past the 32 bits.
    pub fn checked_add(self, other: Fixed) -> Option<Fixed> {
        self.0.checked_add(other.0).map(Fixed)
    }

    /// `self − other`; `None` past the 32 bits.
    pub fn checked_sub(self, other: Fixed) -> Option<Fixed> {
        self.0.checked_sub(other.0).map(Fixed)
    }

    /// As an exact fraction.
    pub fn ratio(self) -> Time {
        Time::new(i64::from(self.0), i64::from(ONE)).expect("65536 is not 0")
    }

    /// The nearest fixed-point value to an exact fraction, halves rounded up (towards plus
    /// infinity); `None` when it does not fit.
    pub fn nearest(x: Time) -> Option<Fixed> {
        let n = i128::from(x.num()) * i128::from(ONE);
        let d = i128::from(x.den());
        let raw = (2 * n + d).div_euclid(2 * d);
        i32::try_from(raw).ok().map(Fixed)
    }

    /// `self + (to − self) × share`, for a share in `[0, 1]`, rounded to the nearest: the value
    /// a straight line from `self` to `to` has at that share of its way.
    pub fn lerp(self, to: Fixed, share: Time) -> Option<Fixed> {
        let span = Time::whole(i64::from(to.0) - i64::from(self.0));
        let step = span.checked_mul(share)?;
        let x = Time::whole(i64::from(self.0)).checked_add(step)?;
        // `x` is in raw units: round it to an integer.
        let raw =
            (2 * i128::from(x.num()) + i128::from(x.den())).div_euclid(2 * i128::from(x.den()));
        i32::try_from(raw).ok().map(Fixed)
    }

    /// The value with `places` decimals, rounded half up, as text: `-3.30`, `0.92`, `27.0000`.
    pub fn decimal(self, places: u32) -> String {
        let scale = 10_i64.pow(places);
        let n = i128::from(self.0) * i128::from(scale);
        let rounded = (2 * n + i128::from(ONE)).div_euclid(2 * i128::from(ONE));
        let sign = if rounded < 0 { "-" } else { "" };
        let whole = rounded.unsigned_abs() / scale as u128;
        let frac = rounded.unsigned_abs() % scale as u128;
        if places == 0 {
            format!("{sign}{whole}")
        } else {
            format!("{sign}{whole}.{frac:0width$}", width = places as usize)
        }
    }
}

impl fmt::Display for Fixed {
    /// Two decimals: dB and pans are read so.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.decimal(2))
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Fixed {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Fixed, D::Error> {
        struct Visitor;
        impl serde::de::Visitor<'_> for Visitor {
            type Value = Fixed;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number")
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Fixed, E> {
                i32::try_from(v)
                    .ok()
                    .and_then(Fixed::int)
                    .ok_or_else(|| E::custom(format!("{v} is too large")))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Fixed, E> {
                i32::try_from(v)
                    .ok()
                    .and_then(Fixed::int)
                    .ok_or_else(|| E::custom(format!("{v} is too large")))
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Fixed, E> {
                Fixed::from_toml(v).ok_or_else(|| E::custom(format!("{v} is too large")))
            }
        }
        d.deserialize_any(Visitor)
    }
}

#[cfg(test)]
#[allow(clippy::float_arithmetic)]
mod tests {
    use super::*;

    #[test]
    fn toml_numbers_become_fixed_point_exactly() {
        assert_eq!(Fixed::from_toml(1.0), Some(Fixed(65536)));
        assert_eq!(Fixed::from_toml(-3.0), Some(Fixed(-196_608)));
        assert_eq!(Fixed::from_toml(0.5), Some(Fixed(32768)));
        // 0.92 × 65536 = 60293.12: the nearest is 60293.
        assert_eq!(Fixed::from_toml(0.92), Some(Fixed(60293)));
        assert_eq!(Fixed::from_toml(-3.3), Some(Fixed(-216_269)));
        assert_eq!(Fixed::from_toml(f64::NAN), None);
        assert_eq!(Fixed::from_toml(40000.0), None);
        assert_eq!(Fixed::int(-60), Some(Fixed(-60 * 65536)));
        assert_eq!(Fixed::int(1 << 15), None);
    }

    proptest::proptest! {
        /// The rounding without the standard library is `f64::round`'s, halves and the edges
        /// of the range included.
        #[test]
        fn toml_numbers_round_as_f64_round(
            raw in proptest::prelude::any::<i64>(),
            x in proptest::prelude::any::<f64>(),
        ) {
            let by_std = |x: f64| {
                let scaled = (x * 65536.0).round();
                if !scaled.is_finite() || scaled < -2_147_483_648.0 || scaled > 2_147_483_647.0 {
                    return None;
                }
                Some(Fixed(scaled as i32))
            };
            // Halves and near-halves around the range's ends and zero, and any number at all.
            let near = (raw % (1 << 34)) as f64 / 4.0 / 65536.0;
            for x in [x, near, near + f64::EPSILON, near - f64::EPSILON] {
                proptest::prop_assert_eq!(Fixed::from_toml(x), by_std(x), "{}", x);
            }
        }
    }

    #[test]
    fn toml_numbers_at_the_edges() {
        let edge = |scaled: f64| Fixed::from_toml(scaled / 65536.0);
        assert_eq!(edge(2_147_483_647.0), Some(Fixed(i32::MAX)));
        assert_eq!(edge(2_147_483_647.49), Some(Fixed(i32::MAX)));
        assert_eq!(edge(2_147_483_647.5), None);
        assert_eq!(edge(-2_147_483_648.0), Some(Fixed(i32::MIN)));
        assert_eq!(edge(-2_147_483_648.49), Some(Fixed(i32::MIN)));
        assert_eq!(edge(-2_147_483_648.5), None);
        assert_eq!(edge(2.5), Some(Fixed(3)));
        assert_eq!(edge(-2.5), Some(Fixed(-3)));
        assert_eq!(edge(-0.5), Some(Fixed(-1)));
        assert_eq!(edge(0.49999999999999994), Some(Fixed(0)));
        assert_eq!(Fixed::from_toml(f64::INFINITY), None);
        assert_eq!(Fixed::from_toml(f64::NEG_INFINITY), None);
    }

    #[test]
    fn decimals_round_half_up() {
        assert_eq!(Fixed(-216_269).to_string(), "-3.30");
        assert_eq!(Fixed(60293).decimal(4), "0.9200");
        assert_eq!(Fixed(27 << 16).decimal(4), "27.0000");
        assert_eq!(Fixed(0).to_string(), "0.00");
        assert_eq!(Fixed(-1).to_string(), "0.00");
        assert_eq!(Fixed(-655).to_string(), "-0.01");
    }

    #[test]
    fn a_straight_line_is_rounded_to_the_nearest() {
        let a = Fixed::int(-6).expect("fits");
        let b = Fixed::int(0).expect("fits");
        let half = Time::new(1, 2).expect("1/2");
        assert_eq!(a.lerp(b, half), Fixed::int(-3));
        assert_eq!(a.lerp(b, Time::ZERO), Some(a));
        assert_eq!(a.lerp(b, Time::WHOLE), Some(b));
        // A third of 1 raw unit is 0; two thirds is 1.
        let one = Fixed(1);
        assert_eq!(
            Fixed(0).lerp(one, Time::new(1, 3).expect("1/3")),
            Some(Fixed(0))
        );
        assert_eq!(
            Fixed(0).lerp(one, Time::new(2, 3).expect("2/3")),
            Some(Fixed(1))
        );
        assert_eq!(
            Fixed::nearest(Time::new(1, 2).expect("1/2")),
            Some(Fixed(32768))
        );
    }
}
