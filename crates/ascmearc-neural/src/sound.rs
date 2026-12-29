//! From the network's frames to sound: a pulse of partials and a breath of noise, each through a
//! filter that the network draws anew for every frame.
//!
//! The numbers in here are the lessons': the weights were learned against them, so none can be
//! turned by itself.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::array::from_fn;
use core::f32::consts::{LN_10, TAU};
use core::f64::consts;
use core::ops::Range;

use crate::chance::Chance;
use crate::colour::{SLOW, Tint};
use crate::curves::{exp, sin_cos, tanh};
use crate::folds::{self, Wander, deep};
use crate::tone::Tone;
use crate::transform::{BINS, SIZE, Transform};

/// Samples a second.
pub const RATE: u32 = 44_100;
/// Samples a frame.
pub const HOP: usize = 220;
/// Samples of sound a frame is laid over.
pub(crate) const SPAN: usize = 1024;

/// Points of the mouth's curve.
const KNOTS: usize = 80;
/// Points of the breath's curve.
const NOISE: usize = 48;
/// Partials that have a strength of their own.
const OWN: usize = 12;
/// What shapes the pulse: how long the folds stand open, and how round.
const PULSE: usize = 2;
/// How the breath swells with the pulse: two waves, each by its cosine and its sine.
const PUFF: usize = 4;
/// Numbers in a frame of the network's answer, in this order.
pub(crate) const OUTPUTS: usize = KNOTS + NOISE + OWN + PULSE + PUFF;

/// The parts of an answer that the partials' filter is drawn from.
pub(crate) const TONE: [Range<usize>; 2] = [0..KNOTS, KNOTS + NOISE..OUTPUTS - PUFF];

/// What the lessons count loudness from: 10 log₁₀ 384 dB.
pub(crate) const ZERO: f32 = 25.843_312;
/// Frames to either side whose loudness the guard looks at.
const NEAR: usize = 10;
/// How many frames a frame's sound comes after it.
pub(crate) const LATE: usize = NEAR;
/// Frames kept: from the one that sounds to the newest.
const HELD: usize = NEAR + 1;
/// Samples kept: from half a span before the frame that sounds to the newest.
const KEPT: usize = SPAN / 2 + NEAR * HOP;

/// A decibel, as the logarithm of a strength.
pub(crate) const DB: f32 = LN_10 / 20.0;
/// White noise is as strong as this at 1: a sine's power over 24 kHz, `√(22050 / 48000)`.
pub(crate) const WHITE: f32 = 0.677_772_1;
const HZ: f32 = RATE as f32;

/// For each bin the first of the three points of a curve it lies between, and their shares.
type Shares = Vec<(usize, [f32; 3])>;

/// The tables for a mouth of one size.
#[derive(Clone, Debug)]
pub(crate) struct Mouth {
    hertz: Vec<f32>,
    /// What every mouth lets through, before the network draws on it.
    slope: Vec<f32>,
    /// The pulse, softened as by two samples' averaging.
    soft: Vec<f32>,
    tone: Shares,
    air: Shares,
    window: Vec<f32>,
    /// The window again, over the sum of the squares of all that lie over a sample.
    lap: Vec<f32>,
    /// Whether the breath's noise swells with the folds ([`crate::folds`]), whatever the network says of it.
    pub(crate) beats: bool,
}

impl Mouth {
    pub(crate) fn new(size: f32) -> Self {
        let hertz: Vec<f64> = (0..BINS)
            .map(|k| (k as f64 * f64::from(RATE) / SIZE as f64).max(20.0))
            .collect();
        let (window, lap) = bells(SPAN, HOP);
        let table = |f: &dyn Fn(f64) -> f64| hertz.iter().map(|hertz| f(*hertz) as f32).collect();
        Self {
            slope: table(&|hertz| -libm::log(1.0 + hertz / 1500.0)),
            soft: hertz.iter().map(|hertz| soft(*hertz)).collect(),
            tone: shares(&hertz, KNOTS, f64::from(size)),
            air: shares(&hertz, NOISE, f64::from(size)),
            window,
            lap,
            beats: false,
            hertz: table(&|hertz| hertz),
        }
    }
}

/// How the folds' flow is softened at a frequency, as by two samples' averaging.
pub(crate) fn soft(hertz: f64) -> f32 {
    let x = consts::PI * hertz / 48_000.0;
    let s = libm::sin(x) / x;
    (s * s) as f32
}

/// The bell that a filter is laid on through, over `span` samples of every `hop`th on, and the bell
/// for what comes out of it: over the sum of the squares of all that lie over a sample, so that a
/// filter that changes nothing leaves the sound as it was.
pub(crate) fn bells(span: usize, hop: usize) -> (Vec<f32>, Vec<f32>) {
    let bell: Vec<f64> = (0..span)
        .map(|i| 0.5 - 0.5 * libm::cos(consts::TAU * i as f64 / span as f64))
        .collect();
    let lap = |i: usize| -> f64 {
        let over = bell.iter().skip(i % hop).step_by(hop);
        bell[i] / over.map(|w| w * w).sum::<f64>()
    };
    let laps = (0..span).map(|i| lap(i) as f32).collect();
    (bell.iter().map(|w| *w as f32).collect(), laps)
}

/// Where the bins lie between `knots` points that stand evenly to the ear (on the mel scale) up to
/// 20 kHz, for a mouth `size` times as large, whose resonances lie so much lower.
fn shares(hertz: &[f64], knots: usize, size: f64) -> Shares {
    let last = (knots - 1) as f64;
    let mel = |hertz: f64| libm::log(1.0 + hertz / 700.0);
    let place = |bin: usize| (mel(hertz[bin]) / mel(20_000.0) * last).min(last);
    let one = |bin: usize| {
        let mut at = bin as f64;
        if size != 1.0 {
            at = (at * size).min(BINS as f64 - 1.001);
        }
        let low = at as usize;
        let first = (place(low) as usize).min(knots - 3);
        let mut share = [0.0; 3];
        for (bin, part) in [(low, 1.0 - (at - low as f64)), (low + 1, at - low as f64)] {
            if part > 0.0 {
                let knot = (place(bin) as usize).min(knots - 2);
                let over = place(bin) - knot as f64;
                share[knot - first] += part * (1.0 - over);
                share[knot + 1 - first] += part * over;
            }
        }
        (first, share.map(|share| share as f32))
    };
    (0..BINS).map(one).collect()
}

/// The network's points, held softly within `most` of nothing.
fn held<const N: usize>(answer: &[f32], most: f32, steep: f32) -> [f32; N] {
    from_fn(|k| most * tanh(answer[k] * steep))
}

/// A curve through `points`, for every bin.
fn draw(curve: &mut [f32; BINS], shares: &Shares, points: &[f32]) {
    for (c, (first, [a, b, d])) in curve.iter_mut().zip(shares) {
        let points = &points[*first..][..3];
        *c = points[0] * a + points[1] * b + points[2] * d;
    }
}

/// Room for a frame's work.
#[derive(Debug)]
pub(crate) struct Bench {
    transform: Transform,
    spectra: [[f32; BINS]; 6],
    samples: [f32; SIZE],
}

impl Bench {
    pub(crate) fn new() -> Self {
        Self {
            transform: Transform::new(),
            spectra: [[0.0; BINS]; 6],
            samples: [0.0; SIZE],
        }
    }
}

/// What was wished for a frame, and the network's answer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub(crate) hertz: f32,
    pub(crate) level: f32,
    pub(crate) breath: f32,
    pub(crate) answer: [f32; OUTPUTS],
}

/// One voice's sound, frame after frame.
#[derive(Debug)]
pub(crate) struct Sound {
    /// The newest last.
    frames: [Frame; HELD],
    levels: [f32; 2 * NEAR + 1],
    /// Frames that have come.
    count: usize,
    /// Turns of the folds, under 1.
    phase: f64,
    chance: Chance,
    wander: Wander,
    /// The partials' plain sum and the breath, unfiltered; the newest sample last.
    tone: Vec<f32>,
    air: Vec<f32>,
    /// What sounds already of the samples to come.
    out: Vec<f32>,
    pub(crate) tint: Tint,
    /// The tone of each frame from the first; with none, or past the last, all is the instrument's own.
    pub(crate) tones: Vec<Option<Arc<Tone>>>,
}

impl Sound {
    pub(crate) fn new(chance: Chance) -> Self {
        const SILENT: f32 = -200.0;
        let still = Frame {
            hertz: 100.0,
            level: SILENT,
            breath: 0.0,
            answer: [0.0; OUTPUTS],
        };
        Self {
            frames: [still; HELD],
            levels: [SILENT; 2 * NEAR + 1],
            count: 0,
            phase: 0.0,
            wander: Wander::new(Chance(!chance.0)),
            chance,
            tone: vec![0.0; KEPT],
            air: vec![0.0; KEPT],
            out: vec![0.0; SPAN],
            tint: Tint::new(Vec::new()),
            tones: Vec::new(),
        }
    }

    /// Takes the next frame, and gives the next samples: those that begin half a span before the
    /// middle of the frame [`LATE`] before it.
    pub(crate) fn push(
        &mut self,
        mouth: &Mouth,
        frame: Frame,
        sound: &mut [f32; HOP],
        bench: &mut Bench,
    ) {
        self.frames.rotate_left(1);
        self.frames[HELD - 1] = frame;
        self.levels.rotate_left(1);
        self.levels[2 * NEAR] = frame.level;
        self.tone.copy_within(HOP.., 0);
        self.air.copy_within(HOP.., 0);
        if self.count > 0 {
            self.excite(mouth.beats);
        }
        self.count += 1;
        if self.count > LATE - SLOW {
            self.see(mouth, bench);
        }
        if self.count > LATE {
            self.shape(mouth, bench);
        }
        sound.copy_from_slice(&self.out[..HOP]);
        self.out.copy_within(HOP.., 0);
        self.out[SPAN - HOP..].fill(0.0);
    }

    /// The partials and the breath between the last two frames; whether that `beats`: [`Mouth::beats`].
    fn excite(&mut self, beats: bool) {
        let [.., a, b] = &self.frames;
        // From −½ to ½, where a small phase keeps all its digits: the sum below divides by its sine.
        let (mut phase, mut hertz) = ([0.0_f32; HOP], [0.0_f32; HOP]);
        let from = f64::from(a.hertz);
        let step = (f64::from(b.hertz) - from) / HOP as f64;
        for i in 0..HOP {
            let now = from + step * i as f64;
            self.phase += now / f64::from(RATE);
            self.phase -= if self.phase >= 1.0 { 1.0 } else { 0.0 };
            phase[i] = (self.phase - if self.phase >= 0.5 { 1.0 } else { 0.0 }) as f32;
            hertz[i] = now as f32;
        }
        let tone = &mut self.tone[KEPT - HOP..];
        for ((tone, phase), hertz) in tone.iter_mut().zip(&phase).zip(&hertz) {
            // So many cosines of height 1, by their sum's closed form.
            let count = (0.45 * HZ / hertz) as i32 as f32;
            let under = sin_cos(0.5 * phase).0;
            let sum = sin_cos((count + 0.5) * phase).0 / (2.0 * under) - 0.5;
            *tone = if under.abs() < 1e-4 { count } else { sum };
        }
        let puff = |frame: &Frame| held::<PUFF>(&frame.answer[OUTPUTS - PUFF..], 0.5, 1.0);
        let (p, q) = (puff(a), puff(b));
        let mut noise = [0.0; HOP];
        noise.iter_mut().for_each(|n| *n = self.chance.normal());
        let depth = deep(b.hertz, self.wander.next(b.hertz * (HOP as f32 / HZ)));
        let air = &mut self.air[KEPT - HOP..];
        for (i, ((air, noise), phase)) in air.iter_mut().zip(&noise).zip(&phase).enumerate() {
            let share = i as f32 * (1.0 / HOP as f32);
            let at = |k: usize| p[k] + (q[k] - p[k]) * share;
            let (s, c) = sin_cos(*phase);
            let swell =
                1.0 + at(0) * c + at(1) * s + at(2) * (c * c - s * s) + at(3) * (2.0 * s * c);
            let swell = if beats {
                folds::swell(*phase, depth)
            } else {
                swell.max(0.0)
            };
            *air = noise * WHITE * swell;
        }
    }

    /// Shows the frame that sounds [`SLOW`] later to its colour.
    fn see(&mut self, mouth: &Mouth, bench: &mut Bench) {
        let Some(colour) = self.tint.of(self.count + SLOW - LATE - 1) else {
            return;
        };
        let frame = &self.frames[SLOW];
        let curve = &mut bench.spectra[0];
        strength(curve, mouth, frame);
        partials(
            curve,
            mouth,
            frame.hertz,
            &frame.answer[KNOTS + NOISE..][..OWN],
        );
        let pulse = Flow::of(&frame.answer[KNOTS + NOISE + OWN..]);
        self.tint.see(colour, frame.hertz, curve, &pulse);
    }

    /// The oldest frame through its two filters, laid over what sounds already.
    fn shape(&mut self, mouth: &Mouth, bench: &mut Bench) {
        let frame = &self.frames[0];
        let Bench {
            transform,
            spectra: [air, tr, ti, re, im, colour],
            samples,
        } = bench;
        let (_, rest) = frame.answer.split_at(KNOTS);
        let (noise, rest) = rest.split_at(NOISE);
        let (strengths, shape) = rest.split_at(OWN);

        // The mouth's strength, and from it the phase of least delay: its cepstrum folded forward.
        strength(tr, mouth, frame);
        ti.fill(0.0);
        transform.back(tr, ti, samples);
        samples[0] = 0.0;
        samples[SIZE / 2..].fill(0.0);
        samples[..SIZE / 2].iter_mut().for_each(|v| *v *= 2.0);
        transform.forward(samples, re, ti);

        partials(tr, mouth, frame.hertz, strengths);
        self.tint.draw(frame.hertz, colour);
        if let Some(Some(tone)) = self.tones.get(self.count - LATE - 1) {
            tone.draw(colour);
        }
        tr.iter_mut().zip(&*colour).for_each(|(t, c)| *t += c);
        pulse(tr, ti, mouth, frame.hertz, shape);

        let mut spectrum = |x: &[f32], re: &mut [f32; BINS], im: &mut [f32; BINS]| {
            let part = &mut samples[..SPAN];
            for ((s, x), w) in part.iter_mut().zip(x).zip(&mouth.window) {
                *s = x * w;
            }
            transform.forward(part, re, im);
        };
        spectrum(&self.tone, re, im);
        for k in 0..BINS {
            let (a, b) = (re[k], im[k]);
            (tr[k], ti[k]) = (a * tr[k] - b * ti[k], a * ti[k] + b * tr[k]);
        }
        draw(air, &mouth.air, &held::<NOISE>(noise, 15.0, 1.0 / 3.0));
        spectrum(&self.air, re, im);
        let loud = (frame.level - ZERO - 45.0 + frame.breath) * DB;
        for k in 0..BINS {
            let g = exp(air[k] + loud + colour[k]);
            re[k] = re[k] * g + tr[k];
            im[k] = im[k] * g + ti[k];
        }
        let Some(cut) = guard(re, im, &self.levels) else {
            return;
        };
        transform.back(re, im, samples);
        for ((out, sample), lap) in self.out.iter_mut().zip(samples).zip(&mouth.lap) {
            *out += *sample * lap * cut;
        }
    }
}

/// The mouth's strength for every bin, as a logarithm.
fn strength(gain: &mut [f32; BINS], mouth: &Mouth, frame: &Frame) {
    draw(gain, &mouth.tone, &held::<KNOTS>(&frame.answer, 20.0, 0.25));
    let loud = (frame.level - ZERO - 25.0) * DB;
    gain.iter_mut()
        .zip(&mouth.slope)
        .for_each(|(gain, slope)| *gain += slope + loud);
}

/// Lays the first partials' own strengths on the mouth's: in between from each to the next, and
/// faded out over the last four.
fn partials(gain: &mut [f32; BINS], mouth: &Mouth, hertz: f32, strengths: &[f32]) {
    let strengths: [f32; OWN] = held(strengths, 8.0, 0.25);
    let over = 1.0 / hertz;
    let mut from = 0;
    for k in 0..OWN {
        let to = (k + 1) as f32 * hertz * (SIZE as f32 / HZ);
        let to = (to as usize + 1).clamp(from, BINS);
        let (low, high) = (strengths[k.saturating_sub(1)], strengths[k]);
        for (gain, bin) in gain[from..to].iter_mut().zip(&mouth.hertz[from..to]) {
            let n = bin * over;
            let share = (n - k as f32).clamp(0.0, 1.0);
            *gain += (low + (high - low) * share) * ((OWN as f32 - n) * 0.25).clamp(0.0, 1.0);
        }
        from = to;
    }
}

/// The pulse's spectrum through the mouth, in closed form: the folds' flow goes up in two parabolas
/// while they stand open, `round` from one shape of them to the other. `re` and `im` come as the
/// logarithm of the mouth's strength and its phase, and go as the two parts of the product.
fn pulse(re: &mut [f32; BINS], im: &mut [f32; BINS], mouth: &Mouth, hertz: f32, shape: &[f32]) {
    let over = 1.0 / hertz;
    let flow = Flow::of(shape);
    for k in 0..BINS {
        let n = mouth.hertz[k] * over;
        // Under the first partial nothing sounds.
        let sounds = if n > 0.5 { 5.0 * flow.open } else { 0.0 };
        let (pr, pi) = flow.at(if n < 0.5 { 0.5 } else { n }, mouth.soft[k]);
        let (ms, mc) = sin_cos(im[k] * (1.0 / TAU));
        let g = sounds * exp(re[k]);
        re[k] = g * (pr * mc - pi * ms);
        im[k] = g * (pr * ms + pi * mc);
    }
}

/// The folds' flow while they stand open: the values and the slopes at its two ends.
pub(crate) struct Flow {
    open: f32,
    a1: f32,
    e1: f32,
    a2: f32,
    e2: f32,
    e3: f32,
}

impl Flow {
    /// Of folds that stand open for a share of a turn.
    pub(crate) fn new(open: f32, round: f32) -> Self {
        Self {
            open,
            a1: 2.0 + 2.0 * round,
            e1: -4.0 + 2.0 * round,
            a2: -6.0 - 12.0 * round,
            e2: -6.0 + 12.0 * round,
            e3: 24.0 * round,
        }
    }

    /// Of the network's answer.
    fn of(shape: &[f32]) -> Self {
        let open = 0.3 + 0.65 / (1.0 + exp(-(shape[0] + 0.2)));
        Self::new(open, tanh(shape[1]))
    }

    /// The power of the partial after the `n`th.
    pub(crate) fn power(&self, n: usize, soft: f32) -> f32 {
        let (re, im) = self.at((n + 1) as f32, soft);
        re * re + im * im
    }

    /// The two parts of its `n`th partial, over 5 times `open`, the share of a turn that the folds
    /// stand open; `soft` softens its end.
    #[inline]
    pub(crate) fn at(&self, n: f32, soft: f32) -> (f32, f32) {
        let Self {
            open,
            a1,
            e1,
            a2,
            e2,
            e3,
        } = self;
        let turns = n * open;
        let (s, c) = sin_cos(turns);
        let v = 1.0 / (TAU * turns);
        let v2 = v * v;
        let pr = -s * v * soft - (a1 - e1 * c) * v2 - e2 * s * v2 * v + e3 * (1.0 - c) * v2 * v2;
        let pi = -c * v * soft - e1 * s * v2 + (a2 - e2 * c) * v2 * v + e3 * s * v2 * v2;
        (pr, pi)
    }
}

/// What a frame's strength is turned down by: a rare draw of the chance can ask the filters for any
/// strength at all, and none may stand far over what was wished near it. `None` for a frame that is
/// not to sound, as its strength is no number.
fn guard(re: &[f32; BINS], im: &[f32; BINS], levels: &[f32]) -> Option<f32> {
    /// dB of a frame's usual strength over the loudness wished for.
    const USUAL: f32 = 4.7;
    /// dB over the usual that pass untouched.
    const FREE: f32 = 9.0;
    /// dB over those that nothing passes.
    const MORE: f32 = 3.0;
    let mut sums = [0.0; 16];
    for (re, im) in re.as_chunks::<16>().0.iter().zip(im.as_chunks::<16>().0) {
        for (sum, (re, im)) in sums.iter_mut().zip(re.iter().zip(im)) {
            *sum += re * re + im * im;
        }
    }
    let power = sums.iter().sum::<f32>() + re[BINS - 1] * re[BINS - 1] + 1e-20;
    if !power.is_finite() {
        return None;
    }
    let wished = levels.iter().fold(-200.0, |a: f32, b| a.max(*b));
    let over = 10.0 * libm::log10f(power) - wished - USUAL - FREE;
    if over <= 0.0 {
        return Some(1.0);
    }
    Some(exp((MORE * tanh(over / MORE) - over) * DB))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guard_leaves_the_usual_and_holds_what_is_far_over_it() {
        // One strong bin, `over` dB over the loudness wished for at the edge of what is near.
        let cut = |over: f32| {
            let mut re = [0.0; BINS];
            re[100] = 10.0_f32.powf((20.0 + over) / 20.0);
            let mut levels = [-60.0; 2 * NEAR + 1];
            levels[0] = 20.0;
            20.0 * guard(&re, &[0.0; BINS], &levels).unwrap().log10()
        };
        for over in [-80.0, 0.0, 4.7, 13.6] {
            assert_eq!(cut(over), 0.0, "{over}");
        }
        for over in [14.0, 20.0, 60.0] {
            let left = over + cut(over);
            assert!(left > 13.7 && left < 16.71, "{over} dB over: {left} left");
        }
    }

    #[test]
    fn the_guard_looks_as_far_ahead_as_back() {
        // Filters that ask for far too much throughout, and one frame that is wished loud: only the
        // frames near it may be.
        const LOUD: usize = 30;
        let mut answer = [0.0; OUTPUTS];
        answer[..KNOTS].fill(2.0);
        let (mouth, mut bench) = (Mouth::new(1.0), Bench::new());
        let mut sound = Sound::new(Chance(1));
        let mut all = Vec::new();
        for k in 0..60 + LATE {
            let frame = Frame {
                hertz: 880.0,
                level: if k == LOUD { 20.0 } else { -60.0 },
                breath: 0.0,
                answer,
            };
            let mut hop = [0.0; HOP];
            sound.push(&mouth, frame, &mut hop, &mut bench);
            all.extend(hop);
        }
        let loud = |x: &f32| x.abs() > 1e-3;
        let first = all.iter().position(loud).unwrap();
        let last = all.iter().rposition(loud).unwrap();
        // The frames' sound lies half a span to either side of their middles.
        let middle = (LOUD + LATE) * HOP + SPAN / 2;
        assert!(
            (first + last).abs_diff(2 * middle) < HOP,
            "{first} to {last} about {middle}"
        );
        let long = last - first;
        assert!(
            (2 * NEAR * HOP..2 * NEAR * HOP + SPAN).contains(&long),
            "{long} samples"
        );
    }
}
