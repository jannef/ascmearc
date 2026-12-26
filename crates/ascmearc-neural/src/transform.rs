//! A real transform on a complex one of half as many points: Stockham's, radix 4, which leaves its
//! answer in order. Real and imaginary parts lie apart, so that every pass runs in lanes.

use alloc::vec;
use alloc::vec::Vec;
use core::array::from_fn;
use core::f64::consts::TAU;
use core::mem::swap;

/// Samples a voice's transform takes.
pub const SIZE: usize = 2048;
/// Frequencies in its spectrum, from 0 to half the rate.
pub const BINS: usize = SIZE / 2 + 1;
/// The transform of a voice's sound.
pub type Transform = Halves<{ SIZE / 2 }>;

/// A transform of twice `HALF` samples: its tables and its room to work in.
#[derive(Clone, Debug)]
pub struct Halves<const HALF: usize> {
    /// For each pass and each step in it, the real and imaginary parts of three turns.
    passes: Vec<[Vec<f32>; 6]>,
    /// The turns that part the two halves of the real signal.
    turns: [Vec<f32>; 2],
    work: [Vec<f32>; 4],
}

/// `part` of `whole` of a turn backwards: its real and imaginary parts.
fn turn(part: usize, whole: usize) -> [f32; 2] {
    let angle = TAU * part as f64 / whole as f64;
    [libm::cos(angle) as f32, -libm::sin(angle) as f32]
}

impl<const HALF: usize> Default for Halves<HALF> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const HALF: usize> Halves<HALF> {
    /// Makes the tables.
    #[must_use]
    pub fn new() -> Self {
        const {
            // The first pass runs in 8 lanes.
            assert!(HALF.is_power_of_two() && HALF.ilog2().is_multiple_of(2) && HALF >= 64);
        }
        let pass = |n: usize| {
            from_fn(|k| {
                let table = |p| turn((k / 2 + 1) * p % n, n)[k % 2];
                (0..n / 4).map(table).collect()
            })
        };
        Self {
            passes: (0..HALF.ilog(4)).map(|k| pass(HALF >> (2 * k))).collect(),
            turns: from_fn(|part| (0..HALF).map(|k| turn(k, 2 * HALF)[part]).collect()),
            work: from_fn(|_| vec![0.0; HALF]),
        }
    }

    /// The spectrum of `sound`, not scaled, by its real and imaginary parts.
    ///
    /// # Panics
    ///
    /// When `sound` is longer than twice `HALF`, or odd, or the spectrum has not one frequency more
    /// than `HALF`. A shorter sound is followed by silence.
    pub fn forward(&mut self, sound: &[f32], re: &mut [f32], im: &mut [f32]) {
        assert_eq!([re.len(), im.len()], [HALF + 1; 2]);
        let (re, im) = (&mut re[..=HALF], &mut im[..=HALF]);
        let (twos, odd) = sound.as_chunks::<2>();
        assert!(odd.is_empty(), "an even number of samples");
        let [even_ones, odd_ones, ..] = &mut self.work;
        for (k, two) in twos.iter().enumerate() {
            [even_ones[k], odd_ones[k]] = *two;
        }
        even_ones[twos.len()..].fill(0.0);
        odd_ones[twos.len()..].fill(0.0);
        self.run(false);
        let (zr, zi) = (&self.work[2][..HALF], &self.work[3][..HALF]);
        let (c, s) = (&self.turns[0][..HALF], &self.turns[1][..HALF]);
        for k in 1..HALF {
            let (a, b, p, q) = (zr[k], zi[k], zr[HALF - k], zi[HALF - k]);
            let (er, ei) = (0.5 * (a + p), 0.5 * (b - q));
            let (or, oi) = (0.5 * (b + q), 0.5 * (p - a));
            re[k] = er + or * c[k] - oi * s[k];
            im[k] = ei + or * s[k] + oi * c[k];
        }
        (re[0], im[0]) = (zr[0] + zi[0], 0.0);
        (re[HALF], im[HALF]) = (zr[0] - zi[0], 0.0);
    }

    /// The sound of a spectrum, scaled so that it undoes [`Halves::forward`].
    ///
    /// # Panics
    ///
    /// When the sound has not twice `HALF` samples, or the spectrum not one frequency more than
    /// `HALF`.
    pub fn back(&mut self, re: &[f32], im: &[f32], sound: &mut [f32]) {
        assert_eq!(
            [re.len(), im.len(), sound.len()],
            [HALF + 1, HALF + 1, 2 * HALF]
        );
        let scale = 0.5 / HALF as f32;
        let (re, im) = (&re[..=HALF], &im[..=HALF]);
        let (c, s) = (&self.turns[0][..HALF], &self.turns[1][..HALF]);
        let [zr, zi, ..] = &mut self.work;
        let (zr, zi) = (&mut zr[..HALF], &mut zi[..HALF]);
        for k in 1..HALF {
            let (a, b, p, q) = (re[k], im[k], re[HALF - k], im[HALF - k]);
            let (er, ei) = (a + p, b - q);
            let (dr, di) = (a - p, b + q);
            let (or, oi) = (dr * c[k] + di * s[k], di * c[k] - dr * s[k]);
            zr[k] = (er - oi) * scale;
            zi[k] = (ei + or) * scale;
        }
        zr[0] = (re[0] + re[HALF]) * scale;
        zi[0] = (re[0] - re[HALF]) * scale;
        self.run(true);
        for (k, two) in sound.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            *two = [self.work[2][k], self.work[3][k]];
        }
    }

    /// The complex transform of `work[0..2]`, into `work[2..4]`: pass after pass from one pair to
    /// the other. `back`: the two parts change places, which turns it over.
    fn run(&mut self, back: bool) {
        let [a, b, c, d] = &mut self.work;
        let (mut x, mut y) = if back {
            ((b, a), (d, c))
        } else {
            ((a, b), (c, d))
        };
        let mut stride = 1;
        for turns in &self.passes {
            pass::<HALF>(x.0, x.1, y.0, y.1, turns, stride);
            stride *= 4;
            swap(&mut x, &mut y);
        }
        if self.passes.len().is_multiple_of(2) {
            let (first, second) = self.work.split_at_mut(2);
            first.swap_with_slice(second);
        }
    }
}

/// Four outputs from four inputs and three turns, each by its real and imaginary parts.
#[inline(always)]
fn butterfly([ar, ai, br, bi, cr, ci, dr, di]: [f32; 8], w: [f32; 6]) -> [f32; 8] {
    let (sr, si, tr, ti) = (ar + cr, ai + ci, ar - cr, ai - ci);
    let (ur, ui, vr, vi) = (br + dr, bi + di, br - dr, bi - di);
    let (r1, i1) = (tr + vi, ti - vr);
    let (r2, i2) = (sr - ur, si - ui);
    let (r3, i3) = (tr - vi, ti + vr);
    [
        sr + ur,
        si + ui,
        r1 * w[0] - i1 * w[1],
        r1 * w[1] + i1 * w[0],
        r2 * w[2] - i2 * w[3],
        r2 * w[3] + i2 * w[2],
        r3 * w[4] - i3 * w[5],
        r3 * w[5] + i3 * w[4],
    ]
}

/// One pass, whose turns stay the same for `stride` butterflies on end.
fn pass<const HALF: usize>(
    xr: &[f32],
    xi: &[f32],
    yr: &mut [f32],
    yi: &mut [f32],
    turns: &[Vec<f32>; 6],
    stride: usize,
) {
    let quarter = HALF / 4;
    let given: [&[f32]; 8] = from_fn(|k| &[xr, xi][k % 2][k / 2 * quarter..][..quarter]);
    if stride == 1 {
        // The lanes run over the butterflies here, whose outputs lie side by side.
        const LANES: usize = 8;
        for at in (0..quarter).step_by(LANES) {
            let x: [[f32; LANES]; 8] = from_fn(|k| from_fn(|l| given[k][at + l]));
            let w: [[f32; LANES]; 6] = from_fn(|k| from_fn(|l| turns[k][at + l]));
            let mut y = [[0.0; LANES]; 8];
            for l in 0..LANES {
                let made = butterfly(from_fn(|k| x[k][l]), from_fn(|k| w[k][l]));
                (0..8).for_each(|k| y[k][l] = made[k]);
            }
            for l in 0..LANES {
                for k in 0..4 {
                    yr[4 * (at + l) + k] = y[2 * k][l];
                    yi[4 * (at + l) + k] = y[2 * k + 1][l];
                }
            }
        }
        return;
    }
    let groups = yr
        .chunks_exact_mut(4 * stride)
        .zip(yi.chunks_exact_mut(4 * stride));
    for (p, (yr, yi)) in groups.enumerate() {
        let x: [&[f32]; 8] = from_fn(|k| &given[k][p * stride..][..stride]);
        let w = from_fn(|k| turns[k][p]);
        let (a, b) = yr.split_at_mut(2 * stride);
        let ((r0, r1), (r2, r3)) = (a.split_at_mut(stride), b.split_at_mut(stride));
        let (a, b) = yi.split_at_mut(2 * stride);
        let ((i0, i1), (i2, i3)) = (a.split_at_mut(stride), b.split_at_mut(stride));
        for l in 0..stride {
            [r0[l], i0[l], r1[l], i1[l], r2[l], i2[l], r3[l], i3[l]] =
                butterfly(from_fn(|k| x[k][l]), w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The largest error against the sums written out, and after going back again.
    fn off<const HALF: usize>() -> (f64, f32) {
        let size = 2 * HALF;
        let sound = |i: usize| ((i * i * 7919 + 13 * i) % 1009) as f32 / 504.5 - 1.0;
        let sound: Vec<f32> = (0..size).map(sound).collect();
        let mut transform = Halves::<HALF>::new();
        let (mut re, mut im) = (vec![0.0; HALF + 1], vec![0.0; HALF + 1]);
        transform.forward(&sound, &mut re, &mut im);
        let one = |k: usize| {
            let (mut a, mut b) = (0.0, 0.0);
            for (i, v) in sound.iter().enumerate() {
                let (sin, cos) = (TAU * (i * k % size) as f64 / size as f64).sin_cos();
                a += f64::from(*v) * cos;
                b -= f64::from(*v) * sin;
            }
            (a - f64::from(re[k])).hypot(b - f64::from(im[k]))
        };
        let there = (0..=HALF).map(one).fold(0.0, f64::max);
        let mut again = vec![0.0; size];
        transform.back(&re, &im, &mut again);
        let back = sound.iter().zip(&again).map(|(a, b)| (a - b).abs());
        (there, back.fold(0.0, f32::max))
    }

    #[test]
    fn it_is_the_sum_and_back_again() {
        // An odd number of passes, and an even one.
        for (there, back) in [off::<1024>(), off::<256>()] {
            assert!(there < 2e-4 && back < 1e-6, "{there}, {back}");
        }
    }
}
