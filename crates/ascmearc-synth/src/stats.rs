//! A rendering's hash, and what its numbers say (docs/design/audio.md §8.1).
//!
//! The hash holds a rendering to the bit. When it changes, the statistics say how the sound
//! changed ("the centroid fell 400 Hz: it got duller"), so a reviewer reads a change instead of
//! trusting a new hash. Nothing here runs where audio is made: it allocates freely.

use std::f64::consts::TAU;
use std::fmt;

/// FNV-1a, 64 bits (Fowler, Noll, and Vo): the hash of a rendering, and of a slot's seed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fnv(u64);

impl Fnv {
    pub(crate) fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }

    pub(crate) fn byte(&mut self, byte: u8) {
        self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }

    pub(crate) fn finish(self) -> u64 {
        self.0
    }
}

/// A hash of the samples' bits: FNV-1a, 64 bits, over each sample's four bytes, low byte first.
pub fn hash(samples: &[f32]) -> u64 {
    let mut hash = Fnv::new();
    for sample in samples {
        for byte in sample.to_bits().to_le_bytes() {
            hash.byte(byte);
        }
    }
    hash.finish()
}

/// The top of what is heard, in Hz: the spectral centroid is taken below it, so that it is the
/// same number at every device rate.
pub const HEARD: f64 = 20000.0;

/// What a rendering's numbers say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub samples: usize,
    pub seconds: f64,
    /// The largest sample, as a magnitude.
    pub peak: f64,
    pub rms: f64,
    /// The mean.
    pub dc: f64,
    /// How many times the signal changes sign.
    pub crossings: usize,
    /// The power spectrum's centre of mass up to [`HEARD`], in Hz: how bright the sound is.
    pub centroid: f64,
    /// The loudest window's loudness in LUFS (`loudness::momentary`); `None` for silence.
    pub loudness: Option<f64>,
}

impl Stats {
    /// The numbers of `samples` at `rate`, the loudness over a window of `window` seconds
    /// (`Loudness::window_for` gives the one a sound was made equal by).
    pub fn of(samples: &[f32], rate: u32, window: f64) -> Stats {
        let count = samples.len().max(1) as f64;
        let mut peak = 0.0_f64;
        let mut squares = 0.0;
        let mut sum = 0.0;
        let mut crossings = 0;
        let mut sign = 0.0;
        for &sample in samples {
            let sample = f64::from(sample);
            peak = peak.max(sample.abs());
            squares += sample * sample;
            sum += sample;
            if sample != 0.0 {
                if sign != 0.0 && (sample > 0.0) != (sign > 0.0) {
                    crossings += 1;
                }
                sign = sample;
            }
        }
        Stats {
            samples: samples.len(),
            seconds: samples.len() as f64 / f64::from(rate),
            peak,
            rms: libm::sqrt(squares / count),
            dc: sum / count,
            crossings,
            centroid: centroid(samples, rate),
            loudness: crate::loudness::momentary(samples, rate, window),
        }
    }
}

impl fmt::Display for Stats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} samples ({:.4} s), peak {:.4}, rms {:.4}, dc {:+.5}, {} crossings, centroid {:.0} Hz, ",
            self.samples, self.seconds, self.peak, self.rms, self.dc, self.crossings, self.centroid
        )?;
        match self.loudness {
            Some(loudness) => write!(f, "{loudness:.2} LUFS"),
            None => write!(f, "silent"),
        }
    }
}

/// The samples' power spectrum: bin `k` of the result is the power at `k × rate / (2 × (len −
/// 1))` Hz, from 0 to half the rate. The samples are padded with silence to a power of two.
pub fn power_spectrum(samples: &[f32]) -> Vec<f64> {
    let size = samples.len().max(2).next_power_of_two();
    let mut re: Vec<f64> = samples.iter().map(|&sample| f64::from(sample)).collect();
    re.resize(size, 0.0);
    let mut im = vec![0.0; size];
    fft(&mut re, &mut im);
    (0..=size / 2)
        .map(|bin| re[bin] * re[bin] + im[bin] * im[bin])
        .collect()
}

/// The power between `low` and `high` Hz, as a share of the power of a full-scale sine filling
/// the same samples; so the square root of it is the band's RMS against the sine's.
pub fn band_power(samples: &[f32], rate: u32, low: f64, high: f64) -> f64 {
    let spectrum = power_spectrum(samples);
    let size = (spectrum.len() - 1) * 2;
    let width = f64::from(rate) / size as f64;
    let mut power = 0.0;
    for (bin, value) in spectrum.iter().enumerate() {
        let freq = bin as f64 * width;
        if freq >= low && freq <= high {
            power += sides(bin, size) * value;
        }
    }
    // Parseval: the sum of the squares is the spectrum's sum over the size; a full-scale
    // sine's mean square is one half.
    power / size as f64 / samples.len().max(1) as f64 / 0.5
}

/// Every bin but the first and the last stands for itself and its mirror image.
fn sides(bin: usize, size: usize) -> f64 {
    if bin == 0 || bin == size / 2 {
        1.0
    } else {
        2.0
    }
}

fn centroid(samples: &[f32], rate: u32) -> f64 {
    let spectrum = power_spectrum(samples);
    let size = (spectrum.len() - 1) * 2;
    let width = f64::from(rate) / size as f64;
    let (mut weighted, mut total) = (0.0, 0.0);
    for (bin, power) in spectrum.iter().enumerate() {
        let freq = bin as f64 * width;
        if freq > HEARD {
            break;
        }
        let power = sides(bin, size) * power;
        weighted += freq * power;
        total += power;
    }
    if total > 0.0 { weighted / total } else { 0.0 }
}

/// An in-place radix-2 transform. `re.len()` is a power of two.
fn fft(re: &mut [f64], im: &mut [f64]) {
    let size = re.len();
    let mut swap = 0;
    for index in 1..size {
        let mut bit = size >> 1;
        while swap & bit != 0 {
            swap ^= bit;
            bit >>= 1;
        }
        swap |= bit;
        if index < swap {
            re.swap(index, swap);
            im.swap(index, swap);
        }
    }
    let mut span = 2;
    while span <= size {
        let half = span / 2;
        for k in 0..half {
            let angle = -TAU * k as f64 / span as f64;
            let (cos, sin) = (libm::cos(angle), libm::sin(angle));
            let mut start = 0;
            while start < size {
                let (a, b) = (start + k, start + k + half);
                let (tr, ti) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                start += span;
            }
        }
        span *= 2;
    }
}
