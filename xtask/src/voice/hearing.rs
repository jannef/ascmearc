//! The second score's measures (`docs/dev/voice-training.md` "The second score"): what is heard of a
//! sound's levels, breath, and roughness, by the ear's own bands, what a louder neighbour hides left
//! out. It joins them to the first score's list.

use super::dsp::{Fourier, RATE, alike, mean, median, quarter};
use super::ear::{Course, HOP, List, Notes, TERMS};
use std::f64::consts::TAU;

/// The critical bands' edges (Hz; Zwicker 1961).
const BARK: [f64; 25] = [
    0.0, 100.0, 200.0, 300.0, 400.0, 510.0, 630.0, 770.0, 920.0, 1080.0, 1270.0, 1480.0, 1720.0,
    2000.0, 2320.0, 2700.0, 3150.0, 3700.0, 4400.0, 5300.0, 6400.0, 7700.0, 9500.0, 12000.0,
    15500.0,
];
const COUNT: usize = BARK.len() - 1;
type Bands = [f64; COUNT];
/// How loud a voice is taken to be played (dB SPL).
const PLAYED: f64 = 70.0;
/// How a tone hides what lies beside it (dB for each band; Zwicker and Fastl, at about 70 dB).
const BELOW: f64 = 27.0;
const ABOVE: f64 = 12.0;
/// What is over this can glare (Hz).
const BRIGHT: f64 = 2000.0;
/// The bands whose cycles are laid side by side (Hz).
const APART: [(f64, f64); 6] = [
    (300.0, 900.0),
    (900.0, 1500.0),
    (1500.0, 2300.0),
    (2300.0, 3300.0),
    (3300.0, 4700.0),
    (4700.0, 7000.0),
];

fn ten(db: f64) -> f64 {
    10_f64.powf(db / 10.0)
}

fn middle(band: usize) -> f64 {
    0.5 * (BARK[band] + BARK[band + 1])
}

/// The threshold in quiet of each band (Terhardt 1979), as a power over 0 dB SPL.
fn quiet() -> Bands {
    std::array::from_fn(|b| {
        let f = middle(b) / 1000.0;
        let db = 3.64 * f.powf(-0.8) - 6.5 * (-0.6 * (f - 3.3).powi(2)).exp() + 1e-3 * f.powi(4);
        ten(db.min(60.0))
    })
}

fn banded(power: &[f64]) -> Bands {
    let bin = |f: f64| (f * 2.0 * (power.len() - 1) as f64 / f64::from(RATE)).round() as usize;
    std::array::from_fn(|b| {
        power[bin(BARK[b]).max(1)..bin(BARK[b + 1]).min(power.len())]
            .iter()
            .sum()
    })
}

/// What each band is stirred by, its own and its neighbours' sound.
fn stirred(own: &Bands) -> Bands {
    std::array::from_fn(|b| {
        let one = |a: usize| {
            let slope = if a > b { BELOW } else { ABOVE };
            own[a] * ten(-slope * a.abs_diff(b) as f64)
        };
        (0..COUNT).map(one).sum()
    })
}

/// A band's loudness, its threshold in quiet known (Zwicker's formula for the specific loudness).
fn loudness(stirred: f64, quiet: f64) -> f64 {
    (quiet.powf(0.23) * ((0.5 + 0.5 * stirred / quiet).powf(0.23) - 1.0)).max(0.0)
}

pub(super) fn hear(x: &[f64], course: &Course, held: &[usize], list: &mut List) {
    levels(x, course, held, list);
    cycles(x, course, held, list);
    // How it moves within a note and how notes meet are the first score's measures.
    for (new, old) in [("life", "movement"), ("meets", "joins")] {
        let of = |t: &str| TERMS.iter().position(|x| *x == t).expect("a term");
        let own = list.0.iter().filter(|m| m.term == of(old));
        let own = own.filter(|m| old == "joins" || m.name.ends_with("Hz"));
        let own: Vec<_> = own.cloned().collect();
        list.0.extend(own.into_iter().map(|mut m| {
            m.term = of(new);
            m
        }));
    }
}

/// The loudness of each band on the mean and at the brightest tenth of the moments, and the breath's,
/// all as shares of the whole's.
fn levels(x: &[f64], course: &Course, held: &[usize], list: &mut List) {
    let quiet = quiet();
    let (mut fourier, mut power) = (Fourier::new(2048), Vec::new());
    let mut frames: Vec<Bands> = Vec::new();
    for k in held.iter().step_by(2) {
        fourier.power(x, k * HOP, &mut power);
        frames.push(banded(&power));
    }
    let whole = frames.iter().flatten().sum::<f64>() / frames.len().max(1) as f64;
    let gain = ten(PLAYED) / whole.max(1e-20);
    for frame in &mut frames {
        let up = frame.map(|p| p * gain);
        let up = stirred(&up);
        *frame = std::array::from_fn(|b| loudness(up[b], quiet[b]));
    }
    let of = |b: usize| -> Vec<f64> { frames.iter().map(|f| f[b]).collect() };
    let means: Bands = std::array::from_fn(|b| mean(&of(b)));
    let all = means.iter().sum::<f64>().max(1e-9);
    let some = frames.len() >= 4;
    for (b, level) in means.iter().enumerate() {
        let name = format!("level {:.0} Hz", middle(b));
        list.push("hollow", name, 0.0, some.then_some(level / all));
    }
    for b in (0..COUNT).filter(|b| BARK[*b] >= BRIGHT) {
        let mut each = of(b);
        each.sort_by(f64::total_cmp);
        let top = each.get(each.len() * 9 / 10).map(|t| t / all);
        list.push("glare", format!("bright {:.0} Hz", middle(b)), 0.0, top);
    }
    // Breath is what is not the same a cycle later, where the pitch stands stillest.
    let slope = |k: usize| match held.binary_search(&(k + 1)) {
        Ok(_) => (course.cents[k + 1] - course.cents[k]).abs(),
        Err(_) => f64::MAX,
    };
    let mut still = held.to_vec();
    still.sort_by(|a, b| slope(*a).total_cmp(&slope(*b)));
    still.truncate(held.len().div_ceil(4));
    let n = 1024;
    let mut fourier = Fourier::new(n);
    let (mut sum, mut same) = ([0.0; COUNT], [0.0; COUNT]);
    for k in &still {
        fourier.power(x, k * HOP, &mut power);
        let at = course.cycle[*k] / n as f64;
        // A Hann window's own likeness to itself so much later.
        let own = (1.0 - at) * (2.0 + (TAU * at).cos()) / 3.0 + (TAU * at).sin() / TAU;
        let bands = banded(&power);
        for (j, p) in power.iter_mut().enumerate() {
            *p *= (TAU * at * j as f64).cos() / own;
        }
        let alike = banded(&power);
        for b in 0..COUNT {
            sum[b] += bands[b];
            same[b] += alike[b].clamp(0.0, bands[b]);
        }
    }
    let gain = ten(PLAYED) / sum.iter().sum::<f64>().max(1e-20);
    let voice = stirred(&same.map(|p| p * gain));
    for b in 3..COUNT {
        let air = (sum[b] - same[b]) * gain;
        // A tone hides a noise 14.5 dB and its band's number under it (Schroeder 1979; Johnston 1988).
        let hidden = quiet[b] + voice[b] * ten(-14.5 - b as f64);
        let heard = (hidden + 0.5 * air).powf(0.23) - hidden.powf(0.23);
        let name = format!("breath {:.0} Hz", middle(b));
        list.push("breath", name, 0.0, some.then_some(heard / all));
    }
}

/// How uneven one cycle is after the other. Breath moves every band's cycles by itself; a rough
/// voice's cycle comes early, late, or weak in all of them. So what two bands apart do *together* is
/// roughness, however much breath there is. And clicks.
fn cycles(x: &[f64], course: &Course, held: &[usize], list: &mut List) {
    const N: usize = 512;
    /// The bend through each nine cycles (Savitzky and Golay 1964): what a vibrato and a swell do.
    const BEND: [f64; 9] = [-21.0, 14.0, 39.0, 54.0, 59.0, 54.0, 39.0, 14.0, -21.0];
    const SLOW: usize = BEND.len();
    /// The most a cycle is taken to be off (%): more is a slip of the measuring.
    const MOST: f64 = 10.0;
    let rate = f64::from(RATE);
    let mut fourier = Fourier::new(N);
    let mut runs: Vec<Vec<[f64; 2 * APART.len()]>> = vec![Vec::new()];
    let (mut last, mut now) = (Vec::new(), Vec::new());
    // The last cycle's length, where this one follows it.
    let (mut before, mut at) = (None, 0);
    let (mut peaks, mut clicks, mut cycles) = (vec![Vec::new()], 0.0, 0);
    for k in held {
        if at < k * HOP {
            (before, at) = (None, k * HOP);
        }
        while at < (k + 1) * HOP {
            // Between two moments the pitch glides, or its steps would pass for jitter.
            let gone = (at - k * HOP) as f64 / HOP as f64;
            let own = course.cycle[*k];
            let next = course.cycle.get(k + 1).filter(|c| (*c / own - 1.0).abs() < 0.05);
            let cycle = own + gone * (next.unwrap_or(&own) - own);
            let step = cycle.round() as usize;
            now.clear();
            fourier.bins(x, at, |re, im| now.push((re, im)));
            if let Some(gone) = before {
                let turn = TAU * gone as f64 / cycle;
                let bin = rate / N as f64;
                let one = |(low, high): (f64, f64)| {
                    let bins = (low / bin).ceil() as usize..(high / bin) as usize;
                    let (mut re, mut im, mut a, mut b) = (0.0, 0.0, 1e-20, 1e-20);
                    let (mut sum, mut nths) = (1e-20, 0.0);
                    for j in bins {
                        let (p, q): ((f64, f64), (f64, f64)) = (last[j], now[j]);
                        let partial = j as f64 * bin * cycle / rate;
                        let nth = partial.round();
                        a += p.0 * p.0 + p.1 * p.1;
                        b += q.0 * q.0 + q.1 * q.1;
                        // What lies between two partials belongs to neither.
                        if (partial - nth).abs() < 0.3 && nth > 0.0 {
                            let c = (p.0 * q.0 + p.1 * q.1, p.0 * q.1 - p.1 * q.0);
                            let (cos, sin) = ((turn * nth).cos(), (turn * nth).sin());
                            re += c.0 * cos + c.1 * sin;
                            im += c.1 * cos - c.0 * sin;
                            let strong = (c.0 * c.0 + c.1 * c.1).sqrt();
                            sum += strong;
                            nths += strong * nth;
                        }
                    }
                    // The cycle this band has, whatever the one looked for was.
                    let more = im.atan2(re) / TAU * sum / nths.max(1e-20);
                    let own = (1.0 / cycle + more / gone as f64).max(1e-6);
                    (-100.0 * own.ln(), 50.0 * (b / a).ln())
                };
                let mut row = [0.0; 2 * APART.len()];
                for (b, band) in APART.iter().enumerate() {
                    (row[b], row[b + APART.len()]) = one(*band);
                }
                    runs.last_mut().expect("one").push(row);
            } else {
                runs.push(Vec::new());
                peaks.push(Vec::new());
            }
            std::mem::swap(&mut last, &mut now);
            let sharp = x.get(at..at + step + 2).unwrap_or_default().windows(3);
            let sharp = sharp.map(|w| (w[0] - 2.0 * w[1] + w[2]).abs());
            peaks.last_mut().expect("one").push(sharp.fold(0.0, f64::max));
            cycles += 1;
            at += step.max(1);
            before = Some(step.max(1));
        }
    }
    for run in &peaks {
        for (k, peak) in run.iter().enumerate() {
            let near = &run[k.saturating_sub(SLOW)..(k + SLOW + 1).min(run.len())];
            clicks += f64::from(*peak > 3.0 * median(near));
        }
    }
    // Neighbours share a partial; two bands apart share nothing but the pulse.
    let pairs = (0..APART.len()).flat_map(|a| (a + 2..APART.len()).map(move |b| (a, b)));
    let pairs: Vec<(usize, usize)> = pairs.collect();
    let mut together = [const { Vec::new() }; 2].map(|mut all: Vec<f64>| {
        all.resize(pairs.len(), 0.0);
        all
    });
    let mut count = 0.0;
    let half = SLOW / 2;
    for run in runs.iter().filter(|run| run.len() > 2 * SLOW) {
        for k in half..run.len() - half {
            let near = &run[k - half..=k + half];
            let off: [f64; 2 * APART.len()] = std::array::from_fn(|b| {
                let others = near.iter().zip(BEND).map(|(row, by)| by * row[b]).sum::<f64>() / 231.0;
                (run[k][b] - others).clamp(-MOST, MOST)
            });
            for (sums, off) in together.iter_mut().zip(off.chunks(APART.len())) {
                for (sum, (a, b)) in sums.iter_mut().zip(&pairs) {
                    *sum += off[*a] * off[*b];
                }
            }
            count += 1.0;
        }
    }
    let some = count >= 20.0;
    for ((name, least), sums) in [("jitter", 0.05), ("shimmer", 0.5)].iter().zip(&together) {
        let value = (median(sums) / f64::max(count, 1.0)).max(0.0).sqrt();
        let name = format!("{name} of all bands");
        list.push("rough", name, 0.15, some.then_some((value + least).ln()));
    }
    let share = clicks / f64::from(cycles).max(1.0);
    list.push("rough", "clicks".into(), 0.3, some.then_some((share + 0.003).ln()));
}

/// The notes of a woman's voice whose score is not known: where its pitch, a vibrato evened out,
/// comes to stand most of a semitone off the last note's.
pub(super) fn notes(x: &[f64]) -> Result<Notes, String> {
    const EVEN: usize = 12;
    let coarse = quarter(x);
    let rate = f64::from(RATE) / 4.0;
    let key = |k: usize| {
        let (at, n) = (k * HOP / 4, HOP / 4 * 3);
        let all: Vec<f64> = (9..76).map(|lag| alike(&coarse, at, n, lag).0).collect();
        let peaks = (1..all.len() - 1).filter(|j| all[*j] >= all[j - 1].max(all[j + 1]));
        let best = peaks.clone().map(|j| all[j]).fold(0.0, f64::max);
        // The first cycle as like as the best is the pitch, two of them its octave below.
        let first = peaks.clone().find(|j| all[*j] >= 0.92 * best)?;
        let level = coarse.get(at..at + n)?.iter().map(|x| x * x).sum::<f64>();
        (best > 0.8).then(|| (69.0 + 12.0 * (rate / (first + 9) as f64 / 440.0).log2(), level))
    };
    let found: Vec<Option<(f64, f64)>> = (0..x.len() / HOP).map(key).collect();
    let loudest = found.iter().flatten().map(|(_, l)| *l).fold(0.0, f64::max);
    let sung = |k: usize| found[k].filter(|(_, l)| *l > 1e-3 * loudest).map(|(key, _)| key);
    let mut notes = Notes::new();
    let mut off = 0;
    for k in 0..found.len() {
        let near = k.saturating_sub(EVEN)..(k + EVEN).min(found.len());
        let near: Vec<f64> = near.filter_map(sung).collect();
        if sung(k).is_none() || near.len() < EVEN {
            continue;
        }
        let key = median(&near);
        match notes.last_mut() {
            Some((_, last)) if (key - *last).abs() < 0.7 => {
                *last += 0.05 * (key - *last);
                off = 0;
            }
            Some(_) if off < 6 => off += 1,
            _ => {
                notes.push(((k as f64 - 6.0).max(0.0) / 100.0, key));
                off = 0;
            }
        }
    }
    if notes.is_empty() {
        return Err("no sung note found".into());
    }
    Ok(notes)
}
