//! A few floats at once, as each machine has them, for the one loop the compiler does not lay out well by itself.
//! Which of these is used changes the speed and never a bit, as every lane rounds as a lone float does
//! (but for `fused`, which rounds once where the others round twice).

#[cfg(target_arch = "aarch64")]
mod own {
    use core::arch::aarch64::*;
    pub type V = float32x4_t;
    /// Rows of `Linear::run` at once: as many as the registers hold.
    pub const ROWS: usize = 4;

    #[inline(always)]
    pub fn load(x: &[f32; 4]) -> V {
        // SAFETY: four floats are there to be read.
        unsafe { vld1q_f32(x.as_ptr()) }
    }
    #[inline(always)]
    pub fn all(x: f32) -> V {
        // SAFETY: every aarch64 has NEON.
        unsafe { vdupq_n_f32(x) }
    }
    #[inline(always)]
    pub fn add_product(sum: V, a: V, b: V) -> V {
        // SAFETY: every aarch64 has NEON.
        unsafe {
            if cfg!(feature = "fused") {
                vfmaq_f32(sum, a, b)
            } else {
                vaddq_f32(sum, vmulq_f32(a, b))
            }
        }
    }
    #[inline(always)]
    pub fn store(v: V, x: &mut [f32; 4]) {
        // SAFETY: there is room for four floats.
        unsafe { vst1q_f32(x.as_mut_ptr(), v) }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx2",
    target_feature = "fma"
))]
mod own {
    use core::arch::x86_64::*;
    pub type V = __m256;
    pub const ROWS: usize = 4;

    #[inline(always)]
    pub fn load(x: &[f32; 8]) -> V {
        // SAFETY: eight floats are there to be read.
        unsafe { _mm256_loadu_ps(x.as_ptr()) }
    }
    #[inline(always)]
    pub fn all(x: f32) -> V {
        // SAFETY: the whole program is built for AVX2 and FMA.
        unsafe { _mm256_set1_ps(x) }
    }
    #[inline(always)]
    pub fn add_product(sum: V, a: V, b: V) -> V {
        // SAFETY: as above.
        unsafe {
            if cfg!(feature = "fused") {
                _mm256_fmadd_ps(a, b, sum)
            } else {
                _mm256_add_ps(sum, _mm256_mul_ps(a, b))
            }
        }
    }
    #[inline(always)]
    pub fn store(v: V, x: &mut [f32; 8]) {
        // SAFETY: there is room for eight floats.
        unsafe { _mm256_storeu_ps(x.as_mut_ptr(), v) }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    not(all(target_feature = "avx2", target_feature = "fma"))
))]
mod own {
    use core::arch::x86_64::*;
    pub type V = __m128;
    pub const ROWS: usize = 2;

    #[inline(always)]
    pub fn load(x: &[f32; 4]) -> V {
        // SAFETY: four floats are there to be read.
        unsafe { _mm_loadu_ps(x.as_ptr()) }
    }
    #[inline(always)]
    pub fn all(x: f32) -> V {
        // SAFETY: every x86-64 has SSE2.
        unsafe { _mm_set1_ps(x) }
    }
    #[inline(always)]
    pub fn add_product(sum: V, a: V, b: V) -> V {
        // SAFETY: every x86-64 has SSE2.
        unsafe { _mm_add_ps(sum, _mm_mul_ps(a, b)) }
    }
    #[inline(always)]
    pub fn store(v: V, x: &mut [f32; 4]) {
        // SAFETY: there is room for four floats.
        unsafe { _mm_storeu_ps(x.as_mut_ptr(), v) }
    }
}

#[cfg(target_arch = "wasm32")]
mod own {
    use core::arch::wasm32::*;
    pub type V = v128;
    pub const ROWS: usize = 2;

    #[inline(always)]
    pub fn load(x: &[f32; 4]) -> V {
        // SAFETY: four floats are there to be read, and wasm asks for no alignment.
        unsafe { v128_load(x.as_ptr().cast()) }
    }
    #[inline(always)]
    pub fn all(x: f32) -> V {
        f32x4_splat(x)
    }
    #[inline(always)]
    pub fn add_product(sum: V, a: V, b: V) -> V {
        f32x4_add(sum, f32x4_mul(a, b))
    }
    #[inline(always)]
    pub fn store(v: V, x: &mut [f32; 4]) {
        // SAFETY: there is room for four floats.
        unsafe { v128_store(x.as_mut_ptr().cast(), v) }
    }
}

pub use own::*;
/// Floats in a `V`.
pub const WIDE: usize = size_of::<V>() / 4;
