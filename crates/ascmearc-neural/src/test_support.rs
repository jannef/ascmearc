//! What the tests of several modules use.

use alloc::vec::Vec;

/// Numbers of no meaning between −1 and 1, whole steps of 2⁻²³: the same everywhere.
pub(crate) fn made_up(count: usize, mut state: u32) -> Vec<f32> {
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / 8_388_608.0 - 1.0
    };
    (0..count).map(|_| next()).collect()
}

/// FNV-1a over the numbers' bits.
pub(crate) fn hash(numbers: &[f32]) -> u64 {
    let bits = numbers.iter().map(|v| v.to_bits());
    bits.fold(0xcbf2_9ce4_8422_2325, |hash, bits| {
        (hash ^ u64::from(bits)).wrapping_mul(0x0100_0000_01b3)
    })
}
