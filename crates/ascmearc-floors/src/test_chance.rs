//! A small source of chance for the crate's tests.

/// Draws from `seed`: `draw(n)` in `0..n`.
pub fn chance(seed: u64) -> impl FnMut(u32) -> u32 {
    let mut state = seed;
    move |n| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (((state >> 32) * u64::from(n)) >> 32) as u32
    }
}
