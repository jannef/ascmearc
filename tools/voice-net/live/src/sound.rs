//! From the network's frames to sound (`Free.filters`, `excite`, `guarded` and the transforms of `../singer/hybrid.py`).

use std::sync::Arc;

use crate::fft::{BINS, Fft, SIZE};
use crate::math::{below, between, exp, sin_cos, tanh};
use crate::net::Room;

pub const RATE: usize = 44_100;
pub const HOP: usize = RATE / 200;
const SPAN: usize = 1024;
pub const KNOTS: usize = 80;
pub const NOISE: usize = 48;
pub const OWN: usize = 12;
pub const OUTPUTS: usize = KNOTS + NOISE + OWN + 2 + 4;
/// The decibels the loudness was once counted from: 10 log10 384.
pub const ZERO: f32 = 25.843_312;
/// Frames the guard looks to either side.
const NEAR: usize = 10;
const NEPER: f32 = core::f32::consts::LN_10 / 20.0;

/// Chance of our own (SplitMix64).
pub struct Chance(u64);

impl Chance {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    #[inline(always)]
    fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Anywhere from 0 to under 1, all alike.
    #[inline(always)]
    pub fn even(&mut self) -> f32 {
        (self.bits() >> 40) as f32 / (1 << 24) as f32
    }

    /// Four even draws of 16 bits, summed: near enough to the normal curve for a breath, in whole numbers.
    #[inline(always)]
    pub fn normal(&mut self) -> f32 {
        let z = self.bits();
        let sum = (z & 0xffff) + (z >> 16 & 0xffff) + (z >> 32 & 0xffff) + (z >> 48);
        (sum as i32 - 131_070) as f32 * (1.732_050_8 / 65_536.0)
    }
}

/// Where each bin lies between a curve's points: the first of three, and their shares.
type Shares = Vec<(u16, [f32; 3])>;

/// What the voices share: tables, for a mouth of one size.
pub struct Tables {
    hertz: Vec<f32>,
    slope: Vec<f32>,
    /// The pulse's closing step, smoothed as the synth smooths it.
    smooth: Vec<f32>,
    mouth: Shares,
    noise: Shares,
    window: Vec<f32>,
    /// The window over the sum of its overlapping squares, for each place in a hop.
    lap: Vec<f32>,
}

impl Tables {
    pub fn new(size: f32) -> Self {
        let hertz: Vec<f64> = (0..BINS)
            .map(|k| (k as f64 * RATE as f64 / SIZE as f64).max(20.0))
            .collect();
        let window: Vec<f64> = (0..SPAN)
            .map(|i| 0.5 - 0.5 * libm::cos(core::f64::consts::TAU * i as f64 / SPAN as f64))
            .collect();
        let laps: Vec<f64> = (0..HOP)
            .map(|i| window.iter().skip(i).step_by(HOP).map(|w| w * w).sum())
            .collect();
        Self {
            slope: hertz
                .iter()
                .map(|f| -libm::log(1.0 + f / 1500.0) as f32)
                .collect(),
            smooth: hertz
                .iter()
                .map(|f| {
                    let x = core::f64::consts::PI * f / 48_000.0;
                    let s = libm::sin(x) / x;
                    (s * s) as f32
                })
                .collect(),
            mouth: shares(&hertz, KNOTS, f64::from(size)),
            noise: shares(&hertz, NOISE, f64::from(size)),
            lap: (0..SPAN)
                .map(|i| (window[i] / laps[i % HOP]) as f32)
                .collect(),
            window: window.iter().map(|w| *w as f32).collect(),
            hertz: hertz.iter().map(|f| *f as f32).collect(),
        }
    }
}

fn shares(hertz: &[f64], knots: usize, size: f64) -> Shares {
    let place = |bin: usize| {
        (libm::log(1.0 + hertz[bin] / 700.0) / libm::log(1.0 + 20_000.0 / 700.0)
            * (knots - 1) as f64)
            .min((knots - 1) as f64)
    };
    (0..BINS)
        .map(|bin| {
            let at = if size == 1.0 {
                bin as f64
            } else {
                (bin as f64 * size).min(BINS as f64 - 1.001)
            };
            let low = at as usize;
            let part = at - low as f64;
            let first = (place(low) as usize).min(knots - 3);
            let mut share = [0.0f64; 3];
            for (bin, part) in [(low, 1.0 - part), (low + 1, part)] {
                if part > 0.0 {
                    let p = place(bin);
                    let knot = (p as usize).min(knots - 2);
                    share[knot - first] += part * (1.0 - (p - knot as f64));
                    share[knot + 1 - first] += part * (p - knot as f64);
                }
            }
            (first as u16, share.map(|s| s as f32))
        })
        .collect()
}

fn blend(shares: &Shares, points: &[f32], out: &mut [f32; BINS]) {
    for (o, (first, share)) in out.iter_mut().zip(shares) {
        let p: &[f32; 3] = points[*first as usize..][..3].try_into().unwrap();
        *o = p[0] * share[0] + p[1] * share[1] + p[2] * share[2];
    }
}

/// Room to work in, one for each thread.
pub struct Desk {
    pub room: Room,
    /// What several voices' network hears and says at once.
    pub controls: Vec<f32>,
    pub out: Vec<f32>,
    fft: Fft,
    a: [[f32; BINS]; 6],
    x: Vec<f32>,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            room: Room::default(),
            controls: vec![],
            out: vec![],
            fft: Fft::default(),
            a: [[0.0; BINS]; 6],
            x: vec![0.0; SIZE],
        }
    }
}

/// One frame's wishes and the network's answer to them.
#[derive(Clone, Copy)]
pub struct Frame {
    pub f0: f32,
    pub level: f32,
    pub x: [f32; OUTPUTS],
}

/// Where the breath's noise comes from.
pub enum Breath {
    Drawn(Chance),
    Given(std::vec::IntoIter<f32>),
}

/// How many frames lie between a frame's coming and its sound.
pub const LATE: usize = NEAR;
const HELD: usize = NEAR + 2;

/// One voice's sound, frame after frame.
pub struct Sound {
    tables: Arc<Tables>,
    frames: [Frame; HELD],
    levels: [f32; 2 * NEAR + 1],
    count: usize,
    phase: f64,
    breath: Breath,
    /// What is laid on the breath by hand, as a factor.
    airy: f32,
    /// The partials' sum and the breath, as far as they are made; the oldest whole frame's middle at `START`.
    comb: Vec<f32>,
    air: Vec<f32>,
    out: Vec<f32>,
    /// The guard: frames it touched, and the most it took, dB.
    pub touched: (usize, f32),
}

const START: usize = SPAN / 2;
const KEPT: usize = START + NEAR * HOP;

impl Sound {
    pub fn new(tables: Arc<Tables>, start: f32, breath: Breath, airy: f32) -> Self {
        let still = Frame {
            f0: 100.0,
            level: -200.0,
            x: [0.0; OUTPUTS],
        };
        Self {
            tables,
            frames: [still; HELD],
            levels: [-200.0; 2 * NEAR + 1],
            count: 0,
            phase: f64::from(start),
            breath,
            airy: exp(airy * NEPER),
            comb: vec![0.0; KEPT],
            air: vec![0.0; KEPT],
            out: vec![0.0; SPAN],
            touched: (0, 0.0),
        }
    }

    pub fn bytes(&self) -> usize {
        size_of::<Self>() + 4 * (self.comb.len() + self.air.len() + self.out.len())
    }

    /// The next frame; the sound of the one `LATE` before it, from half a window before its middle: HOP samples.
    pub fn push(&mut self, desk: &mut Desk, frame: Frame, y: &mut [f32]) {
        self.frames.copy_within(1.., 0);
        self.frames[HELD - 1] = frame;
        self.levels.copy_within(1.., 0);
        self.levels[2 * NEAR] = frame.level;
        self.comb.copy_within(HOP.., 0);
        self.air.copy_within(HOP.., 0);
        if self.count > 0 {
            self.excite();
        }
        self.count += 1;
        if self.count > LATE {
            self.shape(desk);
        }
        y.copy_from_slice(&self.out[..HOP]);
        self.out.copy_within(HOP.., 0);
        self.out[SPAN - HOP..].fill(0.0);
    }

    /// The samples between the last two frames, unfiltered.
    fn excite(&mut self) {
        let (a, b) = (&self.frames[HELD - 2], &self.frames[HELD - 1]);
        let mut phase = [0.0f32; HOP];
        let mut f0 = [0.0f32; HOP];
        let (from, step) = (
            f64::from(a.f0),
            (f64::from(b.f0) - f64::from(a.f0)) / HOP as f64,
        );
        for i in 0..HOP {
            let hertz = from + step * i as f64;
            self.phase += hertz / RATE as f64;
            self.phase -= if self.phase >= 1.0 { 1.0 } else { 0.0 };
            // From -1/2 to 1/2, where a small phase keeps all its digits: the sum below divides by its sine.
            phase[i] = (self.phase - if self.phase >= 0.5 { 1.0 } else { 0.0 }) as f32;
            f0[i] = hertz as f32;
        }
        let comb = &mut self.comb[KEPT - HOP..][..HOP];
        for i in 0..HOP {
            let count = below(0.45 * RATE as f32 / f0[i]);
            let under = sin_cos(0.5 * phase[i]).0;
            let sum = sin_cos((count + 0.5) * phase[i]).0 / (2.0 * under) - 0.5;
            comb[i] = if under.abs() < 1e-4 { count } else { sum };
        }
        let mut noise = [0.0f32; HOP];
        match &mut self.breath {
            Breath::Drawn(chance) => noise.iter_mut().for_each(|n| *n = chance.normal()),
            Breath::Given(given) => noise.iter_mut().zip(given).for_each(|(n, g)| *n = g),
        }
        let puff =
            |f: &Frame| -> [f32; 4] { core::array::from_fn(|k| 0.5 * tanh(f.x[OUTPUTS - 4 + k])) };
        let (p, q) = (puff(a), puff(b));
        let strength = (0.5f32 * RATE as f32 / 48_000.0).sqrt() * self.airy;
        let air = &mut self.air[KEPT - HOP..][..HOP];
        for i in 0..HOP {
            let share = i as f32 * (1.0 / HOP as f32);
            let at = |k: usize| p[k] + (q[k] - p[k]) * share;
            let (s, c) = sin_cos(phase[i]);
            let swell =
                1.0 + at(0) * c + at(1) * s + at(2) * (c * c - s * s) + at(3) * (2.0 * s * c);
            air[i] = noise[i] * strength * if swell < 0.0 { 0.0 } else { swell };
        }
    }

    /// The oldest whole frame through its two filters, laid over what already sounds.
    fn shape(&mut self, desk: &mut Desk) {
        let t = self.tables.clone();
        let f = self.frames[HELD - 1 - NEAR];
        let Desk {
            fft,
            a: [gain, own, tr, ti, re, im],
            x: seg,
            ..
        } = desk;
        let mut points = [0.0f32; KNOTS];
        for (p, v) in points.iter_mut().zip(&f.x) {
            *p = 20.0 * tanh(v * 0.25);
        }
        // The mouth's strength, in nepers, and from it the phase of least delay: its cepstrum folded forward.
        blend(&t.mouth, &points, gain);
        let loud = (f.level - ZERO - 25.0) * NEPER;
        gain.iter_mut()
            .zip(&t.slope)
            .for_each(|(g, s)| *g += s + loud);
        ti.fill(0.0);
        fft.back(gain, ti, seg);
        seg[0] = 0.0;
        seg[SIZE / 2] = 0.0;
        seg[SIZE / 2 + 1..].fill(0.0);
        seg[1..SIZE / 2].iter_mut().for_each(|v| *v *= 2.0);
        fft.forward(&seg[..SIZE], re, ti);
        // The first partials' own strengths.
        own.fill(0.0);
        let mut strengths = [0.0f32; OWN];
        for (s, v) in strengths.iter_mut().zip(&f.x[KNOTS + NOISE..]) {
            *s = 8.0 * tanh(v * 0.25);
        }
        let over = 1.0 / f.f0;
        let mut from = 0;
        for k in 0..OWN {
            // Bins between partial k and k + 1 (from the first bin to the first partial: its own).
            let to = ((((k + 1) as f32 * f.f0) * (SIZE as f32 / RATE as f32)) as usize + 1)
                .clamp(from, BINS);
            let (low, high) = (strengths[k.saturating_sub(1)], strengths[k]);
            for (o, hertz) in own[from..to].iter_mut().zip(&t.hertz[from..to]) {
                let n = hertz * over;
                let share = between(n - k as f32, 0.0, 1.0);
                *o = (low + (high - low) * share) * between((OWN as f32 - n) * 0.25, 0.0, 1.0);
            }
            from = to;
        }
        // The folds' pulse (`singer.source`) through the mouth.
        let pulse = &f.x[KNOTS + NOISE + OWN..];
        let open = 0.3 + 0.65 / (1.0 + exp(-(pulse[0] + 0.2)));
        let r = tanh(pulse[1]);
        let (a1, e1, a2, e2, e3) = (
            2.0 + 2.0 * r,
            -4.0 + 2.0 * r,
            -6.0 - 12.0 * r,
            -6.0 + 12.0 * r,
            24.0 * r,
        );
        for k in 0..BINS {
            let n = t.hertz[k] * over;
            let sounds = if n > 0.5 { 5.0 * open } else { 0.0 };
            let turns = if n < 0.5 { 0.5 } else { n } * open;
            let (s, c) = sin_cos(turns);
            let v = 1.0 / (core::f32::consts::TAU * turns);
            let (v2, m) = (v * v, t.smooth[k]);
            let pr = -s * v * m - (a1 - e1 * c) * v2 - e2 * s * v2 * v + e3 * (1.0 - c) * v2 * v2;
            let pi = -c * v * m - e1 * s * v2 + (a2 - e2 * c) * v2 * v + e3 * s * v2 * v2;
            let (ms, mc) = sin_cos(ti[k] * (1.0 / core::f32::consts::TAU));
            let g = sounds * exp(gain[k] + own[k]);
            tr[k] = g * (pr * mc - pi * ms);
            ti[k] = g * (pr * ms + pi * mc);
        }
        let mut middle = |x: &[f32], re: &mut [f32; BINS], im: &mut [f32; BINS]| {
            let part = &x[..SPAN];
            seg[..SPAN]
                .iter_mut()
                .zip(part)
                .zip(&t.window)
                .for_each(|((s, x), w)| *s = x * w);
            fft.forward(&seg[..SPAN], re, im);
        };
        middle(&self.comb, re, im);
        for k in 0..BINS {
            let (a, b) = (re[k], im[k]);
            (tr[k], ti[k]) = (a * tr[k] - b * ti[k], a * ti[k] + b * tr[k]);
        }
        let mut points = [0.0f32; NOISE];
        for (p, v) in points.iter_mut().zip(&f.x[KNOTS..]) {
            *p = 15.0 * tanh(v * (1.0 / 3.0));
        }
        blend(&t.noise, &points, gain);
        middle(&self.air, re, im);
        let loud = (f.level - ZERO - 45.0) * NEPER;
        for k in 0..BINS {
            let g = exp(gain[k] + loud);
            re[k] = re[k] * g + tr[k];
            im[k] = im[k] * g + ti[k];
        }
        let cut = self.guard(re, im);
        fft.back(re, im, seg);
        self.out
            .iter_mut()
            .zip(&seg[..SPAN])
            .zip(&t.lap)
            .for_each(|((o, s), w)| *o += s * w * cut);
    }

    /// No frame more than 12 dB over the usual strength for the loudness asked nearby.
    fn guard(&mut self, re: &[f32; BINS], im: &[f32; BINS]) -> f32 {
        let mut lanes = [0.0f32; 16];
        for (a, b) in re[..BINS - 1]
            .as_chunks::<16>()
            .0
            .iter()
            .zip(im.as_chunks::<16>().0)
        {
            for l in 0..16 {
                lanes[l] += a[l] * a[l] + b[l] * b[l];
            }
        }
        let power = lanes.iter().sum::<f32>() + re[BINS - 1] * re[BINS - 1] + 1e-20;
        let asked = self
            .levels
            .iter()
            .fold(-200.0f32, |a, b| if *b > a { *b } else { a });
        let over = 10.0 * libm::log10f(power) - asked - 4.7 - 9.0;
        if over <= 0.0 {
            return 1.0;
        }
        let cut = 3.0 * tanh(over / 3.0) - over;
        self.touched = (self.touched.0 + 1, self.touched.1.min(cut));
        exp(cut * NEPER)
    }
}
