//! Visual randomness for what the client draws itself on the CPU: a spell effect's shapes
//! (`render/spells.rs`) and the standing flames (`ui/flames.rs`); and how much quieter a play
//! of a sound is (`audio/mod.rs`, `jitter`). Never gameplay randomness,
//! and not the particles' (theirs is the engine's 32-bit hash, `frontend::particles`).

/// SplitMix64: a tiny, well-mixed generator for visual randomness only.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator for `stream` of `key`; equal inputs give equal sequences on every platform.
    pub fn new(key: u64, stream: u64) -> Self {
        let mut rng = Rng(key ^ stream.wrapping_mul(0xd1b5_4a32_d192_ed03));
        rng.next_u64();
        rng
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in `[-1, 1)`.
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// A stable 64-bit key for a level position, used to seed what is drawn at a cell.
pub fn cell_key(x: i32, y: i32) -> u64 {
    (u64::from(x as u32) << 32) | u64::from(y as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_is_deterministic_and_uniform() {
        let a: Vec<u64> = (0..4).map(|_| Rng::new(7, 3).next_u64()).collect();
        assert!(a.windows(2).all(|w| w[0] == w[1]));
        assert_ne!(Rng::new(7, 3).next_u64(), Rng::new(7, 4).next_u64());
        assert_ne!(Rng::new(7, 3).next_u64(), Rng::new(8, 3).next_u64());
        let mut rng = Rng::new(1, 2);
        let mut buckets = [0u32; 4];
        for _ in 0..4000 {
            let u = rng.unit();
            assert!((0.0..1.0).contains(&u));
            buckets[(u * 4.0) as usize] += 1;
        }
        assert!(
            buckets.iter().all(|&n| (850..1150).contains(&n)),
            "{buckets:?}"
        );
    }
}
