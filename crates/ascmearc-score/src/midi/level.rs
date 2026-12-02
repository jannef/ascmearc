//! dB and pans to MIDI's numbers, in integers (design §14: no floating point in the crate).
//!
//! A level is read by the curve the standard's §4.14 velocities and `defaults.toml`'s
//! dynamics share, `dB = 40 log10(v / max)`, which is also General MIDI's curve for channel
//! volume: so `v = max × 10^(dB / 40)`, rounded to the nearest. [`share`] is `10^(dB / 40)` in
//! 32-bit fixed point, computed as `2^(−dB × log2(10) / 40)` bit by bit from a table of
//! `2^(−2^−i)`: integer arithmetic only, the same on every machine. Its error is under two of
//! its 2^−32 steps (under one part in 10^9 of full scale), far below the step of a 16-bit
//! velocity; the tests check it against values worked out apart, in 80-digit decimal
//! arithmetic.

use crate::fixed::Fixed;

/// `log2(10) / 40` in 0.32 fixed point, rounded to the nearest.
const LOG2_10_OVER_40: u128 = 356_689_313;

/// `2^(−2^−i)` for `i` from 1 to 48, in 2.62 fixed point, rounded to the nearest.
const HALVINGS: [u128; 48] = [
    3260954456333195553,
    3877950241171266237,
    4228934724888366668,
    4416165660797809419,
    4512867096753504463,
    4562008997483360349,
    4586780255215411731,
    4599216278082138665,
    4605446927862164404,
    4608565417332308035,
    4610125453837388245,
    4610905670110601999,
    4611295827762151833,
    4611490918967884501,
    4611588467665893036,
    4611637242788701951,
    4611661630543559956,
    4611673824469352645,
    4611679921444339948,
    4611682969934856344,
    4611684494180870228,
    4611685256304066092,
    4611685637365711255,
    4611685827896545643,
    4611685923161965790,
    4611685970794676601,
    4611685994611032191,
    4611686006519210032,
    4611686012473298964,
    4611686015450343433,
    4611686016938865668,
    4611686017683126786,
    4611686018055257345,
    4611686018241322625,
    4611686018334355264,
    4611686018380871584,
    4611686018404129744,
    4611686018415758824,
    4611686018421573364,
    4611686018424480634,
    4611686018425934269,
    4611686018426661087,
    4611686018427024495,
    4611686018427206200,
    4611686018427297052,
    4611686018427342478,
    4611686018427365191,
    4611686018427376547,
];

/// One in 2.62.
const ONE_62: u128 = 1 << 62;

/// `10^(dB / 40)` for `dB` at most 0, as a share of `2^32`: 0 dB is `2^32` exactly, −40 dB
/// `2^32 / 10`. A level above 0 dB is taken as 0 dB: no MIDI number goes past its maximum.
pub fn share(db: Fixed) -> u64 {
    let down = u128::from(db.0.min(0).unsigned_abs());
    // −dB × log2(10) / 40: 16.16 times 0.32 is 48 fractional bits.
    let e = down * LOG2_10_OVER_40;
    let whole = e >> 48;
    let fraction = e & ((1 << 48) - 1);
    let mut acc = ONE_62;
    for (i, k) in HALVINGS.iter().enumerate() {
        if fraction & (1 << (47 - i)) != 0 {
            acc = (acc * k + (1 << 61)) >> 62;
        }
    }
    // 2.62 to 32.32, halved `whole` more times, rounded to the nearest.
    let shift = 30 + whole;
    if shift >= 126 {
        return 0;
    }
    u64::try_from((acc + (1 << (shift - 1))) >> shift).expect("at most 2^32")
}

/// `round(max × share / 2^32)`, between `min` and `max`.
fn scaled(db: Fixed, min: u64, max: u64) -> u64 {
    let v = (u128::from(share(db)) * u128::from(max) + (1 << 31)) >> 32;
    u64::try_from(v).expect("at most max").clamp(min, max)
}

/// A MIDI 1.0 velocity, 1 to 127 (0 would be a Note Off).
pub fn velocity7(db: Fixed) -> u8 {
    u8::try_from(scaled(db, 1, 127)).expect("at most 127")
}

/// A MIDI 2.0 velocity, 1 to 65535 (0 is allowed there, but would be heard as nothing).
pub fn velocity16(db: Fixed) -> u16 {
    u16::try_from(scaled(db, 1, 0xFFFF)).expect("at most 65535")
}

/// Channel volume (controller 7), MIDI 1.0: 0 to 127.
pub fn volume7(db: Fixed) -> u8 {
    u8::try_from(scaled(db, 0, 127)).expect("at most 127")
}

/// Channel volume (controller 7), MIDI 2.0: 0 to `u32::MAX`.
pub fn volume32(db: Fixed) -> u32 {
    u32::try_from(scaled(db, 0, u64::from(u32::MAX))).expect("at most u32::MAX")
}

/// A pan from −1 (left) to 1 (right) as controller 10, MIDI 1.0: 64 is the centre, a step is
/// 1/64, and 1 is 127.
pub fn pan7(pan: Fixed) -> u8 {
    let v = 64 + round_shift(i64::from(pan.0) * 64, 16);
    u8::try_from(v.clamp(0, 127)).expect("clamped")
}

/// The same, MIDI 2.0: `2^31` is the centre, a step is `2^−31`, and 1 is `u32::MAX`.
pub fn pan32(pan: Fixed) -> u32 {
    let v = (1_i64 << 31) + round_shift(i64::from(pan.0) << 31, 16);
    u32::try_from(v.clamp(0, i64::from(u32::MAX))).expect("clamped")
}

/// `x / 2^bits`, rounded to the nearest, halves up.
fn round_shift(x: i64, bits: u32) -> i64 {
    (x + (1 << (bits - 1))) >> bits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(n: i32) -> Fixed {
        Fixed::int(n).expect("fits")
    }

    /// `round(2^32 × 10^(dB / 40))`, worked out in 80-digit decimal arithmetic.
    #[test]
    fn the_share_is_ten_to_the_db_over_forty() {
        for (d, want) in [
            (0, 4_294_967_296_u64),
            (-1, 4_054_710_589),
            (-6, 3_040_603_991),
            (-9, 2_558_349_426),
            (-13, 2_032_169_183),
            (-18, 1_523_911_903),
            (-25, 1_018_497_251),
            (-40, 429_496_730),
            (-60, 135_818_791),
            (-96, 17_098_573),
        ] {
            let got = share(db(d));
            assert!(got.abs_diff(want) <= 1, "{d} dB: {got}, not {want}");
        }
        assert_eq!(share(db(6)), 1 << 32, "above 0 dB is 0 dB");
        assert_eq!(share(Fixed(i32::MIN)), 0);
    }

    #[test]
    fn velocities_follow_the_standards_curve() {
        // The standard's §4.14 velocities read back from the dynamics' dB.
        let cases = [
            (0, 127, 65535),
            (-1, 120, 61869),
            (-6, 90, 46395),
            (-9, 76, 39037),
            (-13, 60, 31008),
            (-18, 45, 23253),
            (-25, 30, 15541),
            (-60, 4, 2072),
        ];
        for (d, v7, v16) in cases {
            assert_eq!(velocity7(db(d)), v7, "{d} dB");
            assert_eq!(velocity16(db(d)), v16, "{d} dB");
        }
        assert_eq!(velocity7(db(-200)), 1, "never a Note Off");
        assert_eq!(velocity16(db(-200)), 1);
        assert_eq!(volume7(db(-200)), 0);
        assert_eq!(volume32(db(0)), u32::MAX);
        assert_eq!(volume7(db(3)), 127);
    }

    #[test]
    fn the_share_falls_as_the_level_falls() {
        let mut last = u64::MAX;
        for raw in (-70 * 65536..=0).rev().step_by(997) {
            let s = share(Fixed(raw));
            assert!(s <= last, "{raw}");
            last = s;
        }
    }

    #[test]
    fn pans_put_the_centre_in_the_middle() {
        assert_eq!(pan7(Fixed::ZERO), 64);
        assert_eq!(pan7(Fixed(-65536)), 0);
        assert_eq!(pan7(Fixed(65536)), 127);
        assert_eq!(pan7(Fixed(-32768)), 32);
        assert_eq!(pan32(Fixed::ZERO), 1 << 31);
        assert_eq!(pan32(Fixed(-65536)), 0);
        assert_eq!(pan32(Fixed(65536)), u32::MAX);
    }
}
