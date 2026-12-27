//! The few curves the voice needs, from `+ - * /` and the bits of a float alone: the same result on every
//! machine, however many lanes the compiler lays them in. No branch, no call, so loops over them become SIMD.

const TO_INT: f32 = 12_582_912.0; // 1.5 * 2^23: adding it leaves the nearest integer in the low bits

#[inline(always)]
pub fn nearest(x: f32) -> f32 {
    (x + TO_INT) - TO_INT
}

#[inline(always)]
pub fn below(x: f32) -> f32 {
    let r = nearest(x);
    if r > x { r - 1.0 } else { r }
}

#[inline(always)]
pub fn between(x: f32, low: f32, high: f32) -> f32 {
    let x = if x < low { low } else { x };
    if x > high { high } else { x }
}

/// e^x within 2e-7 of itself, for -87 to 88 and held there (Cephes' `expf`).
#[inline(always)]
pub fn exp(x: f32) -> f32 {
    let x = between(x, -87.0, 88.0);
    let k = x * core::f32::consts::LOG2_E + TO_INT;
    let n = k - TO_INT;
    let r = x - n * 0.693_359_4 + n * 2.121_944_4e-4;
    let p = ((((1.987_569_1e-4 * r + 1.398_199_9e-3) * r + 8.333_452e-3) * r + 4.166_579_6e-2) * r
        + 0.166_666_65)
        * r
        + 0.5;
    let scale = f32::from_bits(k.to_bits().wrapping_sub(TO_INT.to_bits()).wrapping_add(127) << 23);
    (p * r * r + r + 1.0) * scale
}

#[inline(always)]
pub fn tanh(x: f32) -> f32 {
    let x = between(x, -9.0, 9.0);
    1.0 - 2.0 / (exp(2.0 * x) + 1.0)
}

/// x times the normal distribution's share below x (Abramowitz and Stegun 7.1.26, 1.5e-7).
#[inline(always)]
pub fn gelu(x: f32) -> f32 {
    let a = x.abs() * core::f32::consts::FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * a);
    let p = ((((1.061_405_4 * t - 1.453_152) * t + 1.421_413_8) * t - 0.284_496_74) * t
        + 0.254_829_6)
        * t;
    let half = 0.5 * p * exp(-a * a);
    x * if x > 0.0 { 1.0 - half } else { half }
}

/// The sine and cosine of `turns` whole turns.
#[inline(always)]
pub fn sin_cos(turns: f32) -> (f32, f32) {
    let k = 4.0 * turns + TO_INT;
    let quarter = k.to_bits();
    let r = (turns - (k - TO_INT) * 0.25) * core::f32::consts::TAU;
    let z = r * r;
    let s = ((-1.951_529_6e-4 * z + 8.332_161e-3) * z - 0.166_666_55) * z * r + r;
    let c = ((2.443_315_7e-5 * z - 1.388_731_6e-3) * z + 4.166_664_6e-2) * z * z - 0.5 * z + 1.0;
    let (a, b) = if quarter & 1 == 0 { (s, c) } else { (c, s) };
    (
        f32::from_bits(a.to_bits() ^ ((quarter & 2) << 30)),
        f32::from_bits(b.to_bits() ^ ((quarter.wrapping_add(1) & 2) << 30)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_the_true_ones() {
        let mut worst = [0.0f64; 4];
        for i in -80_000..80_000 {
            let x = i as f32 / 1000.0;
            let d = f64::from(x);
            worst[0] = worst[0].max((f64::from(exp(x)) / libm::exp(d) - 1.0).abs());
            worst[1] = worst[1].max((f64::from(tanh(x)) - libm::tanh(d)).abs());
            let t = x / 10.0;
            let (s, c) = sin_cos(t);
            let turn = f64::from(t) * core::f64::consts::TAU;
            worst[2] = worst[2]
                .max((f64::from(s) - libm::sin(turn)).abs())
                .max((f64::from(c) - libm::cos(turn)).abs());
            let share = 0.5 * libm::erfc(-d / core::f64::consts::SQRT_2);
            worst[3] = worst[3].max((f64::from(gelu(x)) - d * share).abs() / (1.0 + d.abs()));
        }
        assert!(worst.iter().all(|w| *w < 4e-7), "{worst:?}");
    }
}
