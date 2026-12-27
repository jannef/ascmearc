//! Real takes spoiled by one fault at a time, to prove the score by: it must hear each, the stronger
//! one more, and by its own name.

use super::cma::unit;
use super::dsp::RATE;
use ascmearc_simulation::rng::Rng;
use std::f64::consts::{PI, TAU};

/// What is done to a take.
#[derive(Clone, Copy, Debug)]
pub(super) enum Fault {
    /// Each cycle's length off by so many % of it.
    Jitter(f64),
    /// White noise so many dB under the voice.
    Hiss(f64),
    /// So many dB more (or fewer) between two frequencies.
    Shelf(f64, f64, f64),
    /// The pitch held so far still, 0 to 1.
    Still(f64),
    /// So many a second.
    Clicks(f64),
}

/// Every fault at two strengths, and the term that is to hear it.
pub(super) const FAULTS: [(&str, &str, [Fault; 2]); 7] = [
    (
        "jitter 0.3, 0.6 %",
        "rough",
        [Fault::Jitter(0.3), Fault::Jitter(0.6)],
    ),
    (
        "hiss -20, -14 dB",
        "breath",
        [Fault::Hiss(-20.0), Fault::Hiss(-14.0)],
    ),
    (
        "2.5-4.5 kHz -12, -20 dB",
        "hollow",
        [
            Fault::Shelf(2500.0, 4500.0, -12.0),
            Fault::Shelf(2500.0, 4500.0, -20.0),
        ],
    ),
    (
        "2.5-4.5 kHz +8, +14 dB",
        "glare",
        [
            Fault::Shelf(2500.0, 4500.0, 8.0),
            Fault::Shelf(2500.0, 4500.0, 14.0),
        ],
    ),
    (
        "pitch half, all still",
        "life",
        [Fault::Still(0.5), Fault::Still(1.0)],
    ),
    (
        "2, 8 clicks a second",
        "rough",
        [Fault::Clicks(2.0), Fault::Clicks(8.0)],
    ),
    (
        "nothing over 5, 3 kHz",
        "hollow",
        [
            Fault::Shelf(5000.0, 22050.0, -60.0),
            Fault::Shelf(3000.0, 22050.0, -60.0),
        ],
    ),
];

fn normal(rng: &mut Rng) -> f64 {
    (0..12).map(|_| unit(rng)).sum::<f64>() - 6.0
}

/// `x` between its samples.
fn between(x: &[f64], at: f64) -> f64 {
    const HALF: isize = 16;
    let near = at.floor() as isize;
    let each = (near - HALF + 1..=near + HALF).map(|j| {
        let t = j as f64 - at;
        let sinc = if t.abs() < 1e-9 {
            1.0
        } else {
            (PI * t).sin() / (PI * t)
        };
        let sample = usize::try_from(j)
            .ok()
            .and_then(|j| x.get(j))
            .unwrap_or(&0.0);
        sample * sinc * (0.5 + 0.5 * (PI * t / HALF as f64).cos())
    });
    each.sum()
}

/// `x` read at a speed for each sample.
fn read(x: &[f64], speed: impl Fn(usize) -> f64) -> Vec<f64> {
    let (mut at, mut out) = (0.0, Vec::with_capacity(x.len()));
    while (at as usize) < x.len() && out.len() < x.len() {
        out.push(between(x, at));
        at += speed(at as usize);
    }
    out
}

/// `cycles`: the take's cycle (samples) every 10 ms, and what it would be held still.
pub(super) fn spoil(x: &[f64], cycles: &[(f64, f64)], fault: Fault) -> Vec<f64> {
    let mut rng = Rng::stream(7, "fault");
    let level = (x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64).sqrt();
    let of = |at: usize| cycles[(at * 100 / RATE as usize).min(cycles.len() - 1)];
    match fault {
        Fault::Jitter(by) => {
            let (mut speeds, mut left, mut now) = (Vec::new(), 0.0, 1.0);
            for k in 0..x.len() {
                if left <= 0.0 {
                    left = of(k).0;
                    now = 1.0 + 0.01 * by * normal(&mut rng);
                }
                left -= 1.0;
                speeds.push(now);
            }
            read(x, |at| speeds[at.min(speeds.len() - 1)])
        }
        Fault::Hiss(db) => {
            let by = level * 10_f64.powf(db / 20.0);
            x.iter().map(|x| x + by * normal(&mut rng)).collect()
        }
        Fault::Still(share) => read(x, |at| {
            let (cycle, still) = of(at);
            (cycle / still).powf(share)
        }),
        Fault::Clicks(rate) => {
            let mut out = x.to_vec();
            for _ in 0..(rate * x.len() as f64 / f64::from(RATE)).ceil() as usize {
                let at = (unit(&mut rng) * x.len() as f64) as usize;
                for (k, out) in out[at..].iter_mut().take(60).enumerate() {
                    *out += 2.0 * level * normal(&mut rng) * (-(k as f64) / 12.0).exp();
                }
            }
            out
        }
        Fault::Shelf(low, high, db) => {
            // The band by itself (a windowed sinc's), added or taken away.
            const HALF: isize = 200;
            let gain = 10_f64.powf(db / 20.0) - 1.0;
            let rate = f64::from(RATE);
            let tap = |k: isize| {
                let t = k as f64;
                let sinc = |f: f64| match k {
                    0 => 2.0 * f / rate,
                    _ => (TAU * f * t / rate).sin() / (PI * t),
                };
                (sinc(high) - sinc(low)) * (0.5 + 0.5 * (PI * t / (HALF + 1) as f64).cos())
            };
            let taps: Vec<f64> = (-HALF..=HALF).map(tap).collect();
            let one = |k: usize| {
                let from = k as isize - HALF;
                let each = taps.iter().enumerate().map(|(j, tap)| {
                    let at = usize::try_from(from + j as isize).ok();
                    tap * at.and_then(|at| x.get(at)).unwrap_or(&0.0)
                });
                x[k] + gain * each.sum::<f64>()
            };
            (0..x.len()).map(one).collect()
        }
    }
}
