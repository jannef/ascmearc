//! Chance, in whole numbers.

/// SplitMix64, from any number.
#[derive(Clone, Debug)]
pub struct Chance(pub u64);

impl Chance {
    fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Anywhere from 0 to under 1, all alike.
    #[must_use]
    pub fn even(&mut self) -> f32 {
        (self.bits() >> 40) as f32 / (1 << 24) as f32
    }

    /// Four even draws of 16 bits, summed and brought to a spread of 1: near enough to the normal
    /// curve for a breath.
    #[inline]
    #[must_use]
    pub fn normal(&mut self) -> f32 {
        let z = self.bits();
        let sum = (z & 0xffff) + (z >> 16 & 0xffff) + (z >> 32 & 0xffff) + (z >> 48);
        (sum as i32 - 131_070) as f32 * (1.732_050_8 / 65_536.0)
    }
}
