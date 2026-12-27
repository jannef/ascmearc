//! The second score's measures (`docs/dev/voice-training.md` "The second score"): what is heard of a
//! sound's levels, breath, and roughness, by the ear's own bands, what a louder neighbour hides left
//! out. It joins them to the first score's list.

use super::dsp::{Fourier, RATE, alike, mean, median, quarter};
use super::ear::{ASIDE, Course, HOP, List, Notes, TERMS};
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

/// `but`: the recording `x` is from, whose moments are not held against itself.
pub(super) fn hear(
    x: &[f64],
    course: &Course,
    held: &[usize],
    (pool, but): (&Pool, Option<usize>),
    list: &mut List,
) {
    let (own, all) = moments(x, course, held);
    colour(&own, pool, but, list);
    breath(x, course, held, all.max(1e-9), list);
    cycles(x, course, held, list);
    // How notes meet are the first score's measures.
    let of = |t: &str| TERMS.iter().position(|x| *x == t).expect("a term");
    let own = list.0.iter().filter(|m| m.term == of("joins"));
    let own: Vec<_> = own.cloned().collect();
    list.0.extend(own.into_iter().map(|mut m| {
        m.term = of("meets");
        m
    }));
}

/// A moment of a voice: its pitch (cycles a second), and each band's share of its loudness.
#[derive(Clone, Copy)]
pub(super) struct Moment {
    hertz: f64,
    shares: Bands,
}

/// The real moments a voice is held against, from low to high, each with the number of the recording
/// it is from.
#[derive(Default)]
pub(super) struct Pool(Vec<(usize, Moment)>);

impl Pool {
    pub(super) fn new(mut all: Vec<(usize, Moment)>) -> Pool {
        all.sort_by(|a, b| a.1.hertz.total_cmp(&b.1.hertz));
        Pool(all)
    }

    /// Those a semitone either way of a pitch, but those of one recording.
    fn near(&self, hertz: f64, but: Option<usize>) -> impl Iterator<Item = &Moment> {
        let semitone = 2_f64.powf(1.0 / 12.0);
        let from = |hertz: f64| self.0.partition_point(|(_, m)| m.hertz < hertz);
        let near = &self.0[from(hertz / semitone)..from(hertz * semitone)];
        let others = near.iter().filter(move |(from, _)| Some(*from) != but);
        others.map(|(_, moment)| moment)
    }
}

/// The moments of a sound, every 40 ms, and how loud it is on the mean.
pub(super) fn moments(x: &[f64], course: &Course, held: &[usize]) -> (Vec<Moment>, f64) {
    let quiet = quiet();
    let (mut fourier, mut power) = (Fourier::new(2048), Vec::new());
    let mut frames: Vec<(f64, Bands)> = Vec::new();
    for k in held.iter().step_by(4) {
        fourier.power(x, k * HOP, &mut power);
        frames.push((f64::from(RATE) / course.cycle[*k], banded(&power)));
    }
    let whole = frames.iter().flat_map(|(_, f)| f).sum::<f64>() / frames.len().max(1) as f64;
    let gain = ten(PLAYED) / whole.max(1e-20);
    let mut all = 0.0;
    let one = |(hertz, frame): &(f64, Bands)| {
        let up = stirred(&frame.map(|p| p * gain));
        let loud: Bands = std::array::from_fn(|b| loudness(up[b], quiet[b]));
        let sum = loud.iter().sum::<f64>().max(1e-9);
        all += sum;
        Moment {
            hertz: *hertz,
            shares: loud.map(|l| l / sum),
        }
    };
    let list: Vec<Moment> = frames.iter().map(one).collect();
    (list, all / frames.len().max(1) as f64)
}

/// The colour. Every moment is held against the real moments of its pitch (a semitone either way)
/// most like it, whatever was sung there: so any notes and vowels can be judged. What it lacks beside
/// them is hollow; what it has too much over 2 kHz glares, at its worst tenth of the moments.
fn colour(own: &[Moment], pool: &Pool, but: Option<usize>, list: &mut List) {
    const LIKE: usize = 5;
    let mut off = [0.0; COUNT];
    let (mut hollow, mut glare) = (Vec::new(), Vec::new());
    for moment in own {
        let mut like: Vec<(f64, &Bands)> = (pool.near(moment.hertz, but))
            .map(|real| {
                let each = real.shares.iter().zip(&moment.shares);
                (each.map(|(a, b)| (a - b).abs()).sum(), &real.shares)
            })
            .collect();
        if like.len() < LIKE {
            continue;
        }
        like.select_nth_unstable_by(LIKE - 1, |a, b| a.0.total_cmp(&b.0));
        let (mut lacks, mut over) = (0.0, 0.0);
        for (b, (share, off)) in moment.shares.iter().zip(&mut off).enumerate() {
            let real = like[..LIKE].iter().map(|(_, x)| x[b]).sum::<f64>() / LIKE as f64;
            lacks += (real - share).max(0.0);
            if BARK[b] >= BRIGHT {
                over += (share - real).max(0.0);
            }
            *off += share - real;
        }
        hollow.push(lacks);
        glare.push(over);
    }
    let some = hollow.len() >= 4;
    let value = some.then(|| mean(&hollow));
    list.push("hollow", "what is missing".into(), 0.0, value);
    glare.sort_by(f64::total_cmp);
    let top = glare.get(glare.len() * 9 / 10).copied();
    list.push(
        "glare",
        "too much over 2 kHz".into(),
        0.0,
        top.filter(|_| some),
    );
    for (b, off) in off.iter().enumerate() {
        let value = some.then_some(off / hollow.len().max(1) as f64);
        list.push(ASIDE, format!("colour {:.0} Hz", middle(b)), 0.01, value);
    }
}

/// The spectrum of the breath: how loud the noise is in each band, as a share of the voice's loudness.
fn breath(x: &[f64], course: &Course, held: &[usize], all: f64, list: &mut List) {
    let quiet = quiet();
    let mut power = Vec::new();
    let some = held.len() >= 8;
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
            let next = course.cycle.get(k + 1).copied().unwrap_or(own);
            let next = if (next / own - 1.0).abs() < 0.05 {
                next
            } else {
                own
            };
            let cycle = own + gone * (next - own);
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
            peaks
                .last_mut()
                .expect("one")
                .push(sharp.fold(0.0, f64::max));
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
    // The middling stretch counts: a voice is rough where it is rough everywhere, not for the few
    // cycles where a consonant starts or ends.
    const STRETCH: usize = 40;
    let mut together: [Vec<f64>; 2] = Default::default();
    let half = SLOW / 2;
    for run in runs.iter().filter(|run| run.len() > 2 * SLOW) {
        let own = |k: usize| -> [f64; 2 * APART.len()] {
            let near = &run[k - half..=k + half];
            std::array::from_fn(|b| {
                let others = near.iter().zip(BEND).map(|(row, by)| by * row[b]);
                (run[k][b] - others.sum::<f64>() / 231.0).clamp(-MOST, MOST)
            })
        };
        let off: Vec<_> = (half..run.len() - half).map(own).collect();
        for off in off.as_chunks::<STRETCH>().0 {
            for (kind, all) in together.iter_mut().enumerate() {
                let kind = kind * APART.len();
                let both = |(a, b): &(usize, usize)| {
                    off.iter().map(|o| o[kind + a] * o[kind + b]).sum::<f64>()
                };
                let each: Vec<f64> = pairs.iter().map(both).collect();
                all.push(median(&each) / STRETCH as f64);
            }
        }
    }
    let some = !together[0].is_empty();
    for ((name, least), all) in [("jitter", 0.05), ("shimmer", 0.5)].iter().zip(&together) {
        let value = some.then(|| (median(all).max(0.0).sqrt() + least).ln());
        list.push("rough", format!("{name} of all bands"), 0.15, value);
    }
    let share = clicks / f64::from(cycles).max(1.0);
    list.push(
        "rough",
        "clicks".into(),
        0.3,
        some.then_some((share + 0.003).ln()),
    );
}

/// The notes of a woman's voice whose score is not known, and how much of what sounds is voice, 0 to 1.
/// Its pitch is the path of lags that are like and lie near each other (Boersma 1993); a note begins
/// where it, a vibrato evened out, comes to stand most of a semitone off the last note's.
pub(super) fn notes(x: &[f64]) -> Result<(Notes, f64), String> {
    const EVEN: usize = 12;
    /// 145 to 1000 Hz.
    const LAGS: std::ops::Range<usize> = 11..77;
    /// What an octave lower costs, and a leap of one, in likeness.
    const LOWER: f64 = 0.05;
    const LEAP: f64 = 0.5;
    let coarse = quarter(x);
    let rate = f64::from(RATE) / 4.0;
    let octaves: Vec<f64> = LAGS.map(|lag| (lag as f64).log2()).collect();
    let mut likes: Vec<Vec<f64>> = Vec::new();
    let mut levels = Vec::new();
    let mut costs = vec![0.0; octaves.len()];
    let mut back: Vec<Vec<usize>> = Vec::new();
    for k in 0..x.len() / HOP {
        let (at, n) = (k * HOP / 4, HOP / 4 * 3);
        let like: Vec<f64> = LAGS.map(|lag| alike(&coarse, at, n, lag).0).collect();
        let level = coarse.get(at..at + n).unwrap_or_default();
        levels.push(level.iter().map(|x| x * x).sum::<f64>());
        let reach = |j: usize| {
            let each = (0..costs.len()).map(|i| (i, (octaves[i] - octaves[j]).abs()));
            let each = each.map(|(i, far): (usize, f64)| (i, costs[i] + LEAP * far));
            each.min_by(|a, b| a.1.total_cmp(&b.1)).expect("a lag")
        };
        let (from, least): (Vec<usize>, Vec<f64>) = (0..octaves.len()).map(reach).unzip();
        let own = |j: usize| least[j] + 1.0 - like[j] + LOWER * octaves[j];
        costs = (0..octaves.len()).map(own).collect();
        back.push(from);
        likes.push(like);
    }
    let end = (0..costs.len()).min_by(|a, b| costs[*a].total_cmp(&costs[*b]));
    let mut lag = end.ok_or("no sound")?;
    let mut path = vec![0; back.len()];
    for k in (0..back.len()).rev() {
        path[k] = lag;
        lag = back[k][lag];
    }
    let loudest = levels.iter().copied().fold(0.0, f64::max);
    let sounds = |k: usize| levels[k] > 1e-3 * loudest;
    let key = |k: usize| 69.0 + 12.0 * (rate / 440.0).log2() - 12.0 * octaves[path[k]];
    let sung = |k: usize| (sounds(k) && likes[k][path[k]] > 0.8).then(|| key(k));
    let mut notes = Notes::new();
    let (mut off, mut voiced, mut sounding) = (0, 0.0, 0.0);
    for k in 0..path.len() {
        sounding += f64::from(sounds(k));
        voiced += f64::from(sung(k).is_some());
        let near = k.saturating_sub(EVEN)..(k + EVEN).min(path.len());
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
    Ok((notes, voiced / sounding))
}

#[cfg(test)]
mod tests {
    use super::super::ear;
    use super::super::faults::{Fault, spoil};
    use super::*;

    /// Two seconds of thirty partials at 330 Hz with a singer's vibrato.
    fn voice() -> Vec<f64> {
        let mut turn = 0.0;
        let one = |k: usize| {
            let at = k as f64 / f64::from(RATE);
            turn += 330.0 * 2_f64.powf(0.04 * (TAU * 5.5 * at).sin()) / f64::from(RATE);
            let partial = |n: u32| (TAU * turn * f64::from(n)).sin() / f64::from(n);
            0.1 * (1..=30).map(partial).sum::<f64>()
        };
        (0..2 * RATE as usize).map(one).collect()
    }

    #[test]
    fn jitter_is_roughness_and_breath_is_not() {
        let jitter = |fault: Option<Fault>| {
            let notes = vec![(0.0, 64.02)];
            let x = voice();
            let x = fault.map_or(x.clone(), |f| {
                spoil(&x, &ear::cycles_and_notes(&x, &notes), f)
            });
            let heard = ear::hear(&x, &notes, (&Pool::default(), None));
            let own = heard.iter().find(|m| m.name == "jitter of all bands");
            own.and_then(|m| m.value).expect("measured").exp() - 0.05
        };
        let [clean, breathy, rough] =
            [None, Some(Fault::Hiss(-20.0)), Some(Fault::Jitter(0.5))].map(jitter);
        assert!(clean < 0.03, "{clean}");
        assert!(breathy < 0.1, "{breathy}");
        // Less than was put in: a window holds nearly four of these cycles and evens them out.
        assert!((0.1..0.5).contains(&rough), "{rough}");
    }

    #[test]
    fn notes_are_found_without_a_score() {
        let x = voice();
        let up = |k: usize| x[(k as f64 * 1.5) as usize];
        let joined: Vec<f64> = x
            .iter()
            .copied()
            .chain((0..RATE as usize).map(up))
            .collect();
        let (notes, voiced) = notes(&joined).expect("notes");
        let keys: Vec<f64> = notes.iter().map(|(_, key)| key.round()).collect();
        assert_eq!(keys, [64.0, 71.0]);
        assert!((notes[1].0 - 2.0).abs() < 0.1 && voiced > 0.95);
    }
}
