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

/// Whole numbers: `whole_sums` gives ROWS rows' sums of a strip of 16 outputs, `place` says where a pair of inputs' weights
/// lie for it. Another way on each machine, and the same sums, as whole numbers have no rounding.
#[cfg(target_arch = "aarch64")]
mod whole {
    use super::own::ROWS;
    use core::arch::aarch64::*;

    pub const fn place(output: usize, input: usize) -> usize {
        16 * input + output
    }
    #[inline(always)]
    pub fn whole_sums(strip: &[i16], rows: &[i16]) -> [[i32; 16]; ROWS] {
        let n = strip.len() / 16;
        assert!(rows.len() >= ROWS * n);
        // SAFETY: every aarch64 has NEON; a strip holds n times 16, the rows ROWS times n.
        unsafe {
            let mut sums = [[vdupq_n_s32(0); 4]; ROWS];
            for i in 0..n {
                let (w, v) = (
                    vld1q_s16(strip.as_ptr().add(16 * i)),
                    vld1q_s16(strip.as_ptr().add(16 * i + 8)),
                );
                for (r, s) in sums.iter_mut().enumerate() {
                    let a = vdupq_n_s16(*rows.get_unchecked(r * n + i));
                    s[0] = vmlal_s16(s[0], vget_low_s16(w), vget_low_s16(a));
                    s[1] = vmlal_high_s16(s[1], w, a);
                    s[2] = vmlal_s16(s[2], vget_low_s16(v), vget_low_s16(a));
                    s[3] = vmlal_high_s16(s[3], v, a);
                }
            }
            core::mem::transmute(sums)
        }
    }
}

#[cfg(not(target_arch = "aarch64"))]
mod whole {
    use super::own::ROWS;
    #[cfg(target_arch = "wasm32")]
    use core::arch::wasm32::*;
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64::*;

    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    type W = __m256i;
    #[cfg(all(target_arch = "x86_64", not(target_feature = "avx2")))]
    type W = __m128i;
    #[cfg(target_arch = "wasm32")]
    type W = v128;
    const PARTS: usize = 64 / size_of::<W>();

    pub const fn place(output: usize, input: usize) -> usize {
        2 * output + input
    }

    #[inline(always)]
    fn add_pairs(sum: W, w: W, a: i32) -> W {
        // SAFETY: the program is built for the lanes it uses here.
        #[allow(unused_unsafe)]
        unsafe {
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            return _mm256_add_epi32(sum, _mm256_madd_epi16(w, _mm256_set1_epi32(a)));
            #[cfg(all(target_arch = "x86_64", not(target_feature = "avx2")))]
            return _mm_add_epi32(sum, _mm_madd_epi16(w, _mm_set1_epi32(a)));
            #[cfg(target_arch = "wasm32")]
            return i32x4_add(sum, i32x4_dot_i16x8(w, i32x4_splat(a)));
        }
    }

    #[inline(always)]
    pub fn whole_sums(strip: &[i16], rows: &[i16]) -> [[i32; 16]; ROWS] {
        let pairs = strip.len() / 32;
        assert!(rows.len() >= ROWS * 2 * pairs);
        // SAFETY: a strip holds `pairs` times 32, the rows ROWS times twice `pairs`; the lanes are plain numbers.
        unsafe {
            let mut sums: [[W; PARTS]; ROWS] = core::mem::zeroed();
            for i in 0..pairs {
                let at = strip.as_ptr().add(32 * i).cast::<W>();
                for (r, s) in sums.iter_mut().enumerate() {
                    let a =
                        (rows.as_ptr().add(r * 2 * pairs + 2 * i).cast::<i32>()).read_unaligned();
                    for (p, s) in s.iter_mut().enumerate() {
                        *s = add_pairs(*s, at.add(p).read_unaligned(), a);
                    }
                }
            }
            core::mem::transmute(sums)
        }
    }
}

pub use own::*;
pub use whole::*;
/// Floats in a `V`.
pub const WIDE: usize = size_of::<V>() / 4;
