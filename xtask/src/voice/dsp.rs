//! What the measures stand on: a recording read, the Fourier transform, and a note's pitch followed.

use std::f64::consts::TAU;

/// The rate everything is measured at (Hz): the collections' own.
pub(super) const RATE: u32 = 44_100;

/// The samples of a WAV file, its channels' mean: 16, 24, or 32 bits, or 32-bit floats.
pub(super) fn read_wav(bytes: &[u8]) -> Result<(u32, Vec<f64>), String> {
    let word = |at: usize, n: usize| -> Option<u32> {
        let bytes = bytes.get(at..at + n)?;
        Some(bytes.iter().rev().fold(0, |x, b| (x << 8) | u32::from(*b)))
    };
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err("no WAV file".into());
    }
    let (mut at, mut form) = (12, None);
    while let (Some(id), Some(size)) = (bytes.get(at..at + 4), word(at + 4, 4)) {
        let (body, size) = (at + 8, size as usize);
        if id == b"fmt " {
            let of = |at, n| word(body + at, n).ok_or("a short `fmt ` chunk");
            let tag = of(0, 2)?;
            let tag = if tag == 0xFFFE { of(24, 2)? } else { tag };
            form = Some((tag, of(2, 2)? as usize, of(4, 4)?, of(14, 2)? as usize));
        } else if id == b"data" {
            let (tag, channels, rate, bits) = form.ok_or("samples before their form")?;
            let data = &bytes[body..(body + size).min(bytes.len())];
            let width = bits / 8;
            let one = |b: &[u8]| -> f64 {
                let raw = b.iter().rev().fold(0_u32, |x, b| (x << 8) | u32::from(*b));
                if tag == 3 {
                    return f64::from(f32::from_bits(raw));
                }
                let shift = 32 - bits as u32;
                f64::from((raw << shift) as i32) / 2_f64.powi(31)
            };
            if !matches!((tag, bits), (1, 16 | 24 | 32) | (3, 32)) || channels == 0 {
                return Err(format!("a form not read here: {tag}, {bits} bits"));
            }
            let mean = |frame: &[u8]| frame.chunks_exact(width).map(one).sum::<f64>();
            let frames = data.chunks_exact(width * channels);
            return Ok((rate, frames.map(|f| mean(f) / channels as f64).collect()));
        }
        at = body + size + size % 2;
    }
    Err("no samples".into())
}

/// A power spectrum of windows of `n` samples (a power of two), Hann.
pub(super) struct Fourier {
    n: usize,
    turn: Vec<(f64, f64)>,
    window: Vec<f64>,
    work: Vec<(f64, f64)>,
}

impl Fourier {
    pub(super) fn new(n: usize) -> Fourier {
        assert!(n.is_power_of_two());
        let angle = |k: usize, of: usize| TAU * k as f64 / of as f64;
        Fourier {
            n,
            turn: (0..n / 2)
                .map(|k| (angle(k, n).cos(), -angle(k, n).sin()))
                .collect(),
            window: (0..n).map(|k| 0.5 - 0.5 * angle(k, n).cos()).collect(),
            work: vec![(0.0, 0.0); n],
        }
    }

    /// The powers of bins 0 to `n / 2` of the window round `x[centre]`; past the ends is silence.
    pub(super) fn power(&mut self, x: &[f64], centre: usize, out: &mut Vec<f64>) {
        let n = self.n;
        let shift = usize::BITS - n.trailing_zeros();
        for (k, w) in self.window.iter().enumerate() {
            let sample = (centre + k).checked_sub(n / 2).and_then(|at| x.get(at));
            self.work[k.reverse_bits() >> shift] = (sample.copied().unwrap_or(0.0) * w, 0.0);
        }
        let mut half = 1;
        while half < n {
            let stride = n / (2 * half);
            for block in self.work.chunks_exact_mut(2 * half) {
                let (low, high) = block.split_at_mut(half);
                for (k, (a, b)) in low.iter_mut().zip(high).enumerate() {
                    let (cos, sin) = self.turn[k * stride];
                    let to = (b.0 * cos - b.1 * sin, b.0 * sin + b.1 * cos);
                    *b = (a.0 - to.0, a.1 - to.1);
                    *a = (a.0 + to.0, a.1 + to.1);
                }
            }
            half *= 2;
        }
        out.clear();
        out.extend(self.work[..=n / 2].iter().map(|(re, im)| re * re + im * im));
    }
}

/// How alike two stretches of `n` samples are, `lag` apart: -1 to 1, and the second's strength
/// over the first's.
pub(super) fn alike(x: &[f64], at: usize, n: usize, lag: usize) -> (f64, f64) {
    let (Some(a), Some(b)) = (x.get(at..at + n), x.get(at + lag..at + lag + n)) else {
        return (0.0, 1.0);
    };
    let (mut ab, mut aa, mut bb) = (0.0, 1e-12, 1e-12);
    for (a, b) in a.iter().zip(b) {
        ab += a * b;
        aa += a * a;
        bb += b * b;
    }
    (ab / (aa * bb).sqrt(), (bb / aa).sqrt())
}

/// The lag between `low` and `high` at which `n` samples from `at` are most alike, between samples
/// by a parabola, with that likeness and the strengths' ratio.
pub(super) fn period(x: &[f64], at: usize, n: usize, low: usize, high: usize) -> (f64, f64, f64) {
    let mut best = (low, -1.0, 1.0);
    for lag in low..=high {
        let (r, gain) = alike(x, at, n, lag);
        if r > best.1 {
            best = (lag, r, gain);
        }
    }
    let (lag, r, gain) = best;
    let (before, after) = (alike(x, at, n, lag - 1).0, alike(x, at, n, lag + 1).0);
    let bend = before - 2.0 * r + after;
    let off = if bend < -1e-12 {
        (0.5 * (before - after) / bend).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let top = r - 0.25 * (before - after) * off;
    (lag as f64 + off, top.min(1.0), gain)
}

/// `x` at a quarter of its rate, low-passed by a windowed sinc.
pub(super) fn quarter(x: &[f64]) -> Vec<f64> {
    const HALF: usize = 24;
    let tap = |k: usize| {
        let t = k as f64 - HALF as f64;
        let sinc = if t == 0.0 {
            0.2
        } else {
            (TAU * 0.1 * t).sin() / (TAU * 0.5 * t)
        };
        sinc * (0.5 + 0.5 * (TAU * 0.5 * t / (HALF as f64 + 1.0)).cos())
    };
    let taps: Vec<f64> = (0..=2 * HALF).map(tap).collect();
    (0..x.len() / 4)
        .map(|k| {
            let from = 4 * k as isize - HALF as isize;
            let each = taps.iter().enumerate();
            each.map(|(j, t)| t * x.get((from + j as isize) as usize).unwrap_or(&0.0))
                .sum()
        })
        .collect()
}

pub(super) fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len().max(1) as f64
}

pub(super) fn spread(x: &[f64]) -> f64 {
    let middle = mean(x);
    (x.iter().map(|x| (x - middle).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

pub(super) fn median(x: &[f64]) -> f64 {
    let mut x = x.to_vec();
    x.sort_by(f64::total_cmp);
    x.get(x.len() / 2).copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hertz: f64, n: usize) -> Vec<f64> {
        let at = |k| (TAU * hertz * k as f64 / f64::from(RATE)).sin();
        (0..n).map(at).collect()
    }

    #[test]
    fn a_sine_stands_in_its_bin_with_its_whole_power() {
        let (n, bin) = (1024, 32);
        let x = sine(f64::from(RATE) * bin as f64 / n as f64, 4 * n);
        let mut power = Vec::new();
        Fourier::new(n).power(&x, 2 * n, &mut power);
        // A Hann window's peak is a quarter of the samples, squared.
        assert!((power[bin] / (n as f64 / 4.0).powi(2) - 1.0).abs() < 1e-6);
        assert!(power[bin + 3] < 1e-9 * power[bin]);
    }

    #[test]
    fn a_period_is_found_between_the_samples() {
        for hertz in [73.4, 220.0, 587.33] {
            let want = f64::from(RATE) / hertz;
            let x = sine(hertz, 8192);
            let (low, high) = ((want * 0.8) as usize, (want * 1.25) as usize);
            let (found, alike, _) = period(&x, 100, 2 * want as usize, low, high);
            assert!((found / want - 1.0).abs() < 1e-3, "{hertz}: {found} {want}");
            assert!(alike > 0.999);
        }
    }
}
