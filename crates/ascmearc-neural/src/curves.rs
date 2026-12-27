//! The curves a network and its sound need, without a branch or a call, so that a loop over them
//! runs in lanes.

use alloc::vec::Vec;
use core::f32::consts::{FRAC_1_SQRT_2, LOG2_E, TAU};

/// 1.5 · 2²³: added to a small number, it leaves the nearest whole number in the lowest bits.
const TO_WHOLE: f32 = 12_582_912.0;

/// e^`x` within 2·10⁻⁷ of itself, `x` held to −87 to 88. (The polynomial is Cephes' `expf`.)
#[inline]
#[must_use]
pub fn exp(x: f32) -> f32 {
    let x = x.clamp(-87.0, 88.0);
    let shifted = x * LOG2_E + TO_WHOLE;
    let whole = shifted - TO_WHOLE;
    let r = x - whole * 0.693_359_4 + whole * 2.121_944_4e-4;
    let p = ((((1.987_569_1e-4 * r + 1.398_199_9e-3) * r + 8.333_452e-3) * r + 4.166_579_6e-2) * r
        + 0.166_666_65)
        * r
        + 0.5;
    let power = shifted.to_bits().wrapping_sub(TO_WHOLE.to_bits());
    (p * r * r + r + 1.0) * f32::from_bits(power.wrapping_add(127) << 23)
}

/// The hyperbolic tangent, within 4·10⁻⁷.
#[inline]
#[must_use]
pub fn tanh(x: f32) -> f32 {
    1.0 - 2.0 / (exp(2.0 * x.clamp(-9.0, 9.0)) + 1.0)
}

/// `x` times the share of a normal distribution that lies under it. (Abramowitz and Stegun,
/// 7.1.26.)
#[inline]
#[must_use]
pub fn gelu(x: f32) -> f32 {
    let a = x.abs() * FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * a);
    let p = ((((1.061_405_4 * t - 1.453_152) * t + 1.421_413_8) * t - 0.284_496_74) * t
        + 0.254_829_6)
        * t;
    let half = 0.5 * p * exp(-a * a);
    x * if x > 0.0 { 1.0 - half } else { half }
}

/// The sine and the cosine of `turns` whole turns, under a million either way.
#[inline]
#[must_use]
pub fn sin_cos(turns: f32) -> (f32, f32) {
    let shifted = 4.0 * turns + TO_WHOLE;
    let quarter = shifted.to_bits();
    let r = (turns - (shifted - TO_WHOLE) * 0.25) * TAU;
    let z = r * r;
    let s = ((-1.951_529_6e-4 * z + 8.332_161e-3) * z - 0.166_666_55) * z * r + r;
    let c = ((2.443_315_7e-5 * z - 1.388_731_6e-3) * z + 4.166_664_6e-2) * z * z - 0.5 * z + 1.0;
    let (sin, cos) = if quarter & 1 == 0 { (s, c) } else { (c, s) };
    (
        f32::from_bits(sin.to_bits() ^ ((quarter & 2) << 30)),
        f32::from_bits(cos.to_bits() ^ ((quarter.wrapping_add(1) & 2) << 30)),
    )
}

/// 0 up to 0 and 1 from 1 on, with no corner between; 0 for what is no number.
#[must_use]
pub fn smooth(x: f32) -> f32 {
    let x = crate::voice::held(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The one in the middle, or the mean of the two that are; 0 of none.
#[must_use]
pub fn middle(mut x: Vec<f32>) -> f32 {
    x.sort_by(f32::total_cmp);
    match x.len() {
        0 => 0.0,
        n if n % 2 == 1 => x[n / 2],
        n => 0.5 * (x[n / 2 - 1] + x[n / 2]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f64::consts;

    #[test]
    fn the_curves_lie_on_the_true_ones() {
        let mut worst = [0.0_f64; 4];
        for i in -32_000_i16..=32_000 {
            let x = f32::from(i) / 256.0;
            let wide = f64::from(x);
            let (sin, cos) = sin_cos(x);
            let turn = wide * consts::TAU;
            let under = 0.5 * libm::erfc(-wide / consts::SQRT_2);
            let held = wide.clamp(-87.0, 88.0);
            for (worst, off) in worst.iter_mut().zip([
                f64::from(exp(x)) / held.exp() - 1.0,
                f64::from(tanh(x)) - wide.tanh(),
                (f64::from(sin) - turn.sin()).hypot(f64::from(cos) - turn.cos()),
                (f64::from(gelu(x)) - wide * under) / (1.0 + wide.abs()),
            ]) {
                *worst = worst.max(off.abs());
            }
        }
        assert!(worst.iter().all(|off| *off < 4e-7), "{worst:?}");
    }
}
