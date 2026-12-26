//! A real transform of 2048 points on a complex one of 1024: Stockham's, radix 4, five passes, no reordering.
//! Real and imaginary parts lie apart, so every pass is a plain loop over lanes. Checked against the sum itself.

pub const SIZE: usize = 2048;
pub const BINS: usize = SIZE / 2 + 1;
const HALF: usize = SIZE / 2;

pub struct Fft {
    /// For each pass, `cos, -sin` of p, 2p and 3p steps.
    passes: Vec<[Vec<f32>; 6]>,
    turn: [Vec<f32>; 2],
    work: [Vec<f32>; 4],
}

fn step(k: usize, n: usize) -> (f32, f32) {
    let a = core::f64::consts::TAU * k as f64 / n as f64;
    (libm::cos(a) as f32, -libm::sin(a) as f32)
}

impl Default for Fft {
    fn default() -> Self {
        let mut passes = vec![];
        let mut n = HALF;
        while n > 1 {
            let mut w: [Vec<f32>; 6] = Default::default();
            for p in 0..n / 4 {
                for j in 0..3 {
                    let (c, s) = step((j + 1) * p % n, n);
                    w[2 * j].push(c);
                    w[2 * j + 1].push(s);
                }
            }
            passes.push(w);
            n /= 4;
        }
        let turn = (0..=HALF).map(|k| step(k, SIZE)).unzip();
        Self {
            passes,
            turn: [turn.0, turn.1],
            work: core::array::from_fn(|_| vec![0.0; HALF]),
        }
    }
}

/// One butterfly's four outputs, from four inputs and the three turns.
#[inline(always)]
fn four(a: [f32; 8], w: [f32; 6]) -> [f32; 8] {
    let [ar, ai, br, bi, cr, ci, dr, di] = a;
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

fn quarters(x: &[f32]) -> [&[f32]; 4] {
    let (a, b) = x.split_at(HALF / 2);
    let (a, c) = (a.split_at(HALF / 4), b.split_at(HALF / 4));
    [a.0, a.1, c.0, c.1]
}

fn pass(xr: &[f32], xi: &[f32], yr: &mut [f32], yi: &mut [f32], w: &[Vec<f32>; 6], stride: usize) {
    let (qr, qi) = (quarters(xr), quarters(xi));
    if stride == 1 {
        // Lanes over the butterflies: 8 of them, then their outputs side by side.
        const L: usize = 8;
        for at in (0..HALF / 4).step_by(L) {
            let mut out = [[0.0f32; L]; 8];
            let q: [[f32; L]; 4] = core::array::from_fn(|k| qr[k][at..at + L].try_into().unwrap());
            let s: [[f32; L]; 4] = core::array::from_fn(|k| qi[k][at..at + L].try_into().unwrap());
            let v: [[f32; L]; 6] = core::array::from_fn(|k| w[k][at..at + L].try_into().unwrap());
            for l in 0..L {
                let o = four(
                    [
                        q[0][l], s[0][l], q[1][l], s[1][l], q[2][l], s[2][l], q[3][l], s[3][l],
                    ],
                    core::array::from_fn(|k| v[k][l]),
                );
                for k in 0..8 {
                    out[k][l] = o[k];
                }
            }
            let (tr, ti) = (&mut yr[4 * at..4 * (at + L)], &mut yi[4 * at..4 * (at + L)]);
            for l in 0..L {
                for k in 0..4 {
                    tr[4 * l + k] = out[2 * k][l];
                    ti[4 * l + k] = out[2 * k + 1][l];
                }
            }
        }
        return;
    }
    let groups = yr
        .chunks_exact_mut(4 * stride)
        .zip(yi.chunks_exact_mut(4 * stride))
        .enumerate();
    for (p, (tr, ti)) in groups {
        let turns: [f32; 6] = core::array::from_fn(|k| w[k][p]);
        let q: [&[f32]; 4] = core::array::from_fn(|k| &qr[k][p * stride..][..stride]);
        let s: [&[f32]; 4] = core::array::from_fn(|k| &qi[k][p * stride..][..stride]);
        let (a, b) = tr.split_at_mut(2 * stride);
        let ((r0, r1), (r2, r3)) = (a.split_at_mut(stride), b.split_at_mut(stride));
        let (a, b) = ti.split_at_mut(2 * stride);
        let ((i0, i1), (i2, i3)) = (a.split_at_mut(stride), b.split_at_mut(stride));
        for l in 0..stride {
            let o = four(
                [
                    q[0][l], s[0][l], q[1][l], s[1][l], q[2][l], s[2][l], q[3][l], s[3][l],
                ],
                turns,
            );
            [r0[l], i0[l], r1[l], i1[l], r2[l], i2[l], r3[l], i3[l]] = o;
        }
    }
}

impl Fft {
    /// In `work[0..2]`, by way of `work[2..4]`; the result is in `work[2..4]`. `back`: the parts change places, which turns it over.
    fn run(&mut self, back: bool) {
        let [a, b, c, d] = &mut self.work;
        let (mut x, mut y) = if back {
            ((b, a), (d, c))
        } else {
            ((a, b), (c, d))
        };
        let mut stride = 1;
        for w in &self.passes {
            pass(x.0, x.1, y.0, y.1, w, stride);
            stride *= 4;
            core::mem::swap(&mut x, &mut y);
        }
    }

    /// The spectrum, not scaled.
    pub fn forward(&mut self, x: &[f32], re: &mut [f32; BINS], im: &mut [f32; BINS]) {
        for (k, two) in x.as_chunks::<2>().0.iter().enumerate().take(HALF) {
            self.work[0][k] = two[0];
            self.work[1][k] = two[1];
        }
        self.work[0][x.len() / 2..].fill(0.0);
        self.work[1][x.len() / 2..].fill(0.0);
        self.run(false);
        let (zr, zi) = (&self.work[2][..HALF], &self.work[3][..HALF]);
        let (c, s) = (&self.turn[0][..BINS], &self.turn[1][..BINS]);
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

    /// The sound of a spectrum, scaled: after `forward`, the same again.
    pub fn back(&mut self, re: &[f32; BINS], im: &[f32; BINS], x: &mut [f32]) {
        let (c, s) = (&self.turn[0][..BINS], &self.turn[1][..BINS]);
        let [zr, zi, ..] = &mut self.work;
        let (zr, zi) = (&mut zr[..HALF], &mut zi[..HALF]);
        let scale = 1.0 / SIZE as f32;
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
        for (k, two) in x.as_chunks_mut::<2>().0.iter_mut().enumerate().take(HALF) {
            two[0] = self.work[2][k];
            two[1] = self.work[3][k];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_sum() {
        let mut fft = Fft::default();
        let x: Vec<f32> = (0..SIZE)
            .map(|i| ((i * i * 7919 + 13 * i) % 1009) as f32 / 504.5 - 1.0)
            .collect();
        let (mut re, mut im) = ([0.0; BINS], [0.0; BINS]);
        fft.forward(&x, &mut re, &mut im);
        for k in 0..BINS {
            let (mut a, mut b) = (0.0f64, 0.0f64);
            for (i, v) in x.iter().enumerate() {
                let turn = core::f64::consts::TAU * ((i * k) % SIZE) as f64 / SIZE as f64;
                a += f64::from(*v) * libm::cos(turn);
                b -= f64::from(*v) * libm::sin(turn);
            }
            assert!(
                (a - f64::from(re[k])).abs() < 1e-4 && (b - f64::from(im[k])).abs() < 1e-4,
                "{k}: {a} {b} {} {}",
                re[k],
                im[k]
            );
        }
        let mut y = vec![0.0; SIZE];
        fft.back(&re, &im, &mut y);
        assert!(x.iter().zip(&y).all(|(a, b)| (a - b).abs() < 1e-6));
    }
}
