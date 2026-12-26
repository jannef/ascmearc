//! What is heard in a take: a list of measures, always the same ones in the same order (`docs/dev/voice-training.md` "The score" says why each). Loudness is taken out first.
//! What a band or a partial has is its share of the whole's loudness ([`loud`]); lengths and
//! strengths of movement are natural logarithms, pitches cents.

use super::dsp::{Fourier, RATE, alike, mean, median, period, quarter, spread};
use super::hearing::{Moment, Pool};
use std::f64::consts::TAU;

/// The terms: the first score's, and from [`SECOND`] on the second's (`hearing.rs`).
pub(super) const TERMS: [&str; 14] = [
    "spectrum", "throat", "noise", "cycles", "movement", "texture", "joins", "hollow", "glare",
    "breath", "rough", "life", "meets", ASIDE,
];
/// What is measured only to be told.
pub(super) const ASIDE: &str = "(aside)";
pub(super) const SECOND: usize = 7;

/// The things heard, as ranges of the terms: the mouth, the folds, the life, the surface, the joins.
pub(super) const THINGS: [std::ops::Range<usize>; 5] = [0..2, 2..4, 4..5, 5..6, 6..7];

/// One measure: its term, its name, its value (none where the take has nothing to measure), and the
/// least two real takes are taken to differ by.
#[derive(Clone, Debug)]
pub(super) struct Measure {
    pub(super) term: usize,
    pub(super) name: String,
    pub(super) value: Option<f64>,
    pub(super) floor: f64,
    /// Whether it stands on a pitch, and the take has none: what is found is then chance's.
    pub(super) unfounded: bool,
}

/// The notes of a take: from which second, and the pitch (60 is the middle C).
pub(super) type Notes = Vec<(f64, f64)>;

pub(super) const HOP: usize = RATE as usize / 100;
/// The bands of the noise and of the modulations (Hz).
const WIDE: [(f64, f64); 4] = [
    (100.0, 1200.0),
    (1200.0, 3000.0),
    (3000.0, 6000.0),
    (6000.0, 12000.0),
];
/// The speeds of a movement within a note (Hz), and of a roughness.
const SLOW: [(f64, f64); 3] = [(1.5, 4.0), (4.0, 9.0), (9.0, 25.0)];
const ROUGH: [(f64, f64); 3] = [(20.0, 50.0), (50.0, 100.0), (100.0, 200.0)];
/// The least two loudnesses are taken to differ by: 1 dB of what is 10 dB under the whole.
const AUDIBLE: f64 = 0.035;
/// What moves further under the whole than this (dB) is not heard to move.
const DEEP: f64 = -45.0;

fn db(power: f64) -> f64 {
    10.0 * power.max(1e-20).log10()
}

/// How loud `part` of `whole` is, `whole` being 1: Stevens' power law. What lies 40 dB under the
/// whole is hardly heard, however much a level in dB differs there.
fn loud(part: f64, whole: f64) -> f64 {
    (part.max(0.0) / whole.max(1e-20)).powf(0.3)
}

fn hertz(key: f64) -> f64 {
    440.0 * 2_f64.powf((key - 69.0) / 12.0)
}

/// `count` bands even on the mel scale, as each bin's band and share.
struct Bands {
    count: usize,
    share: Vec<Vec<(usize, f64)>>,
}

impl Bands {
    fn mel(n: usize, count: usize, low: f64, high: f64) -> Bands {
        let mel = |f: f64| (1.0 + f / 700.0).ln();
        let step = (mel(high) - mel(low)) / (count + 1) as f64;
        let share = |bin: usize| {
            let at = (mel(bin as f64 * f64::from(RATE) / n as f64) - mel(low)) / step;
            let each = (0..count).map(|k| (k, 1.0 - (at - (k + 1) as f64).abs()));
            each.filter(|(_, share)| *share > 0.0).collect()
        };
        Bands {
            count,
            share: (0..=n / 2).map(share).collect(),
        }
    }

    fn of(&self, power: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.count];
        for (p, shares) in power.iter().zip(&self.share) {
            for (band, share) in shares {
                out[*band] += p * share;
            }
        }
        out
    }
}

fn between(power: &[f64], (low, high): (f64, f64)) -> f64 {
    let bin = |f: f64| (f * 2.0 * (power.len() - 1) as f64 / f64::from(RATE)).round() as usize;
    let (low, high) = (bin(low).max(1), bin(high).min(power.len()));
    power.get(low..high).map_or(0.0, |x| x.iter().sum())
}

/// A take on a grid of 10 ms: pitch in cents off the note it should be, level, and tilt (what is
/// over 1500 Hz against what is under).
#[derive(Clone)]
pub(super) struct Course {
    pub(super) cents: Vec<f64>,
    /// Samples of a cycle.
    pub(super) cycle: Vec<f64>,
    /// How alike the sound is to itself a cycle later.
    alike: Vec<f64>,
    level: Vec<f64>,
    tilt: Vec<f64>,
    note: Vec<usize>,
    /// Loud enough, and no join or onset near.
    held: Vec<bool>,
}

impl Course {
    /// The same held only where a voice sounds, no consonant's hiss: what the second score hears.
    fn voiced(mut self) -> (Course, Vec<usize>) {
        for (held, alike) in self.held.iter_mut().zip(&self.alike) {
            *held &= *alike > 0.7;
        }
        let held = (0..self.held.len()).filter(|k| self.held[*k]).collect();
        (self, held)
    }
}

fn course(x: &[f64], notes: &Notes) -> Course {
    let coarse = quarter(x);
    let frames = x.len() / HOP;
    let (mut fourier, mut power) = (Fourier::new(1024), Vec::new());
    let mut c = Course {
        cents: Vec::new(),
        cycle: Vec::new(),
        alike: Vec::new(),
        level: Vec::new(),
        tilt: Vec::new(),
        note: Vec::new(),
        held: Vec::new(),
    };
    let reach = 2_f64.powf(3.0 / 12.0);
    for k in 0..frames {
        let time = k as f64 / 100.0;
        let note = notes.iter().rposition(|(at, _)| *at <= time).unwrap_or(0);
        // Near a join the pitch may be either note's, or between.
        let near = |n: usize, side: f64| {
            let (at, key) = notes.get(n)?;
            ((time - at) * side < 0.25).then_some(*key)
        };
        let key = notes[note].1;
        let last = if note > 0 && near(note, 1.0).is_some() {
            notes[note - 1].1
        } else {
            key
        };
        let next = near(note + 1, -1.0).unwrap_or(key);
        let (low, high) = (key.min(last).min(next), key.max(last).max(next));
        let rate = f64::from(RATE);
        let (short, long) = (rate / hertz(high) / reach, rate / hertz(low) * reach);
        let width = |cycle: f64, cycles: f64| (cycle * cycles) as usize;
        // Coarse at a quarter of the rate, then between the samples.
        let n = width(long / 4.0, 2.0);
        let start = (k * HOP / 4).saturating_sub(n);
        let found = period(
            &coarse,
            start,
            n,
            ((short / 4.0) as usize).max(2),
            (long / 4.0) as usize + 1,
        );
        let near = 4.0 * found.0;
        let n = width(near, 2.0);
        let start = (k * HOP).saturating_sub(n);
        let (cycle, r, _) = period(
            x,
            start,
            n,
            (near as usize).saturating_sub(5).max(2),
            near as usize + 5,
        );
        c.cents.push(1200.0 * (rate / cycle / hertz(key)).log2());
        c.cycle.push(cycle);
        c.alike.push(r);
        fourier.power(x, k * HOP, &mut power);
        let (under, over) = (
            between(&power, (60.0, 1500.0)),
            between(&power, (1500.0, 12000.0)),
        );
        c.level.push(db(under + over));
        c.tilt.push(db(over) - db(under));
        c.note.push(note);
    }
    let loud = c.level.iter().copied().fold(f64::MIN, f64::max);
    let end = frames as f64 / 100.0;
    c.held = (0..frames)
        .map(|k| {
            let time = k as f64 / 100.0;
            let clear = notes
                .iter()
                .all(|(at, _)| !(at - 0.08..at + 0.15).contains(&time));
            clear && time < end - 0.05 && c.level[k] > loud - 25.0
        })
        .collect();
    c
}

/// What `x` gains from the first third of each long note to its last.
fn arcs(x: &[f64], course: &Course) -> Vec<f64> {
    let last = course.note.last().map_or(0, |n| n + 1);
    let one = |note: usize| {
        let inside = (0..x.len()).filter(|k| course.held[*k] && course.note[*k] == note);
        let all: Vec<f64> = inside.map(|k| x[k]).collect();
        let third = all.len() / 3;
        (third >= 12).then(|| median(&all[all.len() - third..]) - median(&all[..third]))
    };
    (0..last).filter_map(one).collect()
}

/// The strength of `x`'s movement in each band of `SLOW` over its held stretches, `x` a grid of
/// 10 ms: what a running mean of one length leaves of a shorter one's.
fn moves(x: &[f64], course: &Course) -> [Option<f64>; 3] {
    let smooth = |x: &[f64], hertz: f64| -> Vec<f64> {
        let half = (0.44 / hertz * 100.0 / 2.0).round() as usize;
        let at = |k: usize| mean(&x[k.saturating_sub(half)..(k + half + 1).min(x.len())]);
        (0..x.len()).map(at).collect()
    };
    let mut stretches: Vec<Vec<f64>> = vec![Vec::new()];
    for k in 0..x.len() {
        let same = k > 0 && course.held[k - 1] && course.note[k] == course.note[k - 1];
        if !same {
            stretches.push(Vec::new());
        }
        if course.held[k] {
            stretches.last_mut().expect("one").push(x[k]);
        }
    }
    SLOW.map(|(low, high)| {
        let least = (70.0 / low) as usize;
        let mut all = Vec::new();
        for stretch in stretches.iter().filter(|s| s.len() >= least.max(12)) {
            let (fast, slow) = (smooth(stretch, high), smooth(stretch, low));
            all.extend(fast.iter().zip(slow).map(|(f, s)| f - s));
        }
        (!all.is_empty()).then(|| spread(&all))
    })
}

pub(super) struct List(pub(super) Vec<Measure>);

impl List {
    pub(super) fn push(&mut self, term: &str, name: String, floor: f64, value: Option<f64>) {
        self.0.push(Measure {
            term: TERMS.iter().position(|t| *t == term).expect("a term"),
            name,
            value: value.filter(|v| v.is_finite()),
            floor,
            unfounded: false,
        });
    }
}

/// The moments of a take for the real ones' pool.
pub(super) fn moments(x: &[f64], notes: &Notes) -> Vec<Moment> {
    let (course, held) = course(x, notes).voiced();
    super::hearing::moments(x, &course, &held).0
}

/// The cycle every 10 ms, and the one of the note as written.
pub(super) fn cycles_and_notes(x: &[f64], notes: &Notes) -> Vec<(f64, f64)> {
    let course = course(x, notes);
    let each = course.cycle.iter().zip(&course.note);
    each.map(|(cycle, note)| (*cycle, f64::from(RATE) / hertz(notes[*note].1)))
        .collect()
}

/// How much pitch, level, and brightness move within a note, at three speeds.
fn movements(course: &Course, term: &str, list: &mut List) {
    let each = [
        ("pitch", &course.cents, 1.0),
        ("level", &course.level, 0.05),
        ("brightness", &course.tilt, 0.1),
    ];
    for (name, x, least) in each {
        for ((low, high), moved) in SLOW.iter().zip(moves(x, course)) {
            let value = moved.map(|m| (m + least).ln());
            list.push(term, format!("{name} {low}-{high} Hz"), 0.15, value);
        }
    }
}

/// Everything heard in `x`, a take of `notes` from its first onset on; `real` as for `hearing::hear`.
pub(super) fn hear(x: &[f64], notes: &Notes, real: (&Pool, Option<usize>)) -> Vec<Measure> {
    let mut list = List(Vec::new());
    let course = course(x, notes);
    let held: Vec<usize> = (0..course.held.len()).filter(|k| course.held[*k]).collect();
    colour(x, notes, &course, &held, &mut list);
    cycles(x, &course, &held, &mut list);
    movements(&course, "movement", &mut list);
    // Where a note goes from its first third to its last, and how far whichever way.
    for (name, x, least) in [
        ("pitch", &course.cents, 5.0),
        ("level", &course.level, 0.5),
        ("brightness", &course.tilt, 0.5),
    ] {
        let gone = arcs(x, &course);
        let far: Vec<f64> = gone.iter().map(|x| x.abs()).collect();
        let of = |x: &[f64]| (!x.is_empty()).then(|| mean(x));
        list.push("movement", format!("{name}'s way"), least, of(&gone));
        list.push("movement", format!("{name}'s arc"), least, of(&far));
    }
    // A voice's pitch goes on from one instant to the next; what noise seems to have leaps about.
    let next = held
        .iter()
        .filter(|k| held.binary_search(&(*k + 1)).is_ok());
    let leaps = next.map(|k| (course.cents[k + 1] - course.cents[*k]).abs());
    let leaps: Vec<f64> = leaps.collect();
    let value = (leaps.len() >= 8).then(|| (mean(&leaps) + 1.0).ln());
    list.push("cycles", "leaps".into(), 0.15, value);
    // Without a pitch the folds and the pitch's movement are nothing's.
    if like_six(x, &course, &held).is_none_or(|r| r < CHANCE) {
        for measure in &mut list.0 {
            let folds = ["noise", "cycles"].contains(&TERMS[measure.term]);
            measure.unfounded = folds || measure.name.starts_with("pitch");
        }
    }
    texture(x, &held, &mut list);
    joins(notes, &course, &mut list);
    let (course, held) = course.voiced();
    movements(&course, "life", &mut list);
    super::hearing::hear(x, &course, &held, real, &mut list);
    list.0
}

/// The spectrum, the throat, and the noise.
fn colour(x: &[f64], notes: &Notes, course: &Course, held: &[usize], list: &mut List) {
    let n = 4096;
    let (mut fourier, mut power) = (Fourier::new(n), Vec::new());
    let mut whole = vec![0.0; n / 2 + 1];
    let mut partials = [0.0; 12];
    let mut noise = [const { Vec::new() }; 4];
    for k in held.iter().step_by(2) {
        fourier.power(x, k * HOP, &mut power);
        for (sum, p) in whole.iter_mut().zip(&power) {
            *sum += p;
        }
        let cycle = course.cycle[*k];
        let first = f64::from(RATE) / cycle;
        for (j, sum) in partials.iter_mut().enumerate() {
            let at = first * (j + 1) as f64;
            *sum += between(&power, (at - 0.3 * first, at + 0.3 * first));
        }
    }
    // Noise is what is not the same a cycle later. A glide is not either, so it is measured where
    // the pitch stands stillest (a vibrato's turns), through a window short beside its swing.
    let slope = |k: usize| match held.binary_search(&(k + 1)) {
        Ok(_) => (course.cents[k + 1] - course.cents[k]).abs(),
        Err(_) => f64::MAX,
    };
    let mut still = held.to_vec();
    still.sort_by(|a, b| slope(*a).total_cmp(&slope(*b)));
    still.truncate(held.len().div_ceil(4));
    let short = 1024;
    let mut fourier = Fourier::new(short);
    for k in &still {
        fourier.power(x, k * HOP, &mut power);
        let at = course.cycle[*k] / short as f64;
        // A Hann window's own likeness to itself so much later.
        let own = (1.0 - at) * (2.0 + (TAU * at).cos()) / 3.0 + (TAU * at).sin() / TAU;
        for (all, band) in noise.iter_mut().zip(WIDE) {
            let bin = |f: f64| (f * short as f64 / f64::from(RATE)) as usize;
            let (mut same, mut sum) = (0.0, 1e-20);
            for (j, p) in power[..bin(band.1)].iter().enumerate().skip(bin(band.0)) {
                same += p * (TAU * at * j as f64).cos();
                sum += p;
            }
            all.push((same / sum / own).max(-1.0));
        }
    }
    let total = whole.iter().sum::<f64>();
    let bands = Bands::mel(n, 32, 60.0, 15000.0).of(&whole);
    for (k, band) in bands.iter().enumerate() {
        let value = loud(*band, total);
        let name = format!("mel band {}", k + 1);
        list.push("spectrum", name, AUDIBLE, Some(value));
    }
    let sum = partials.iter().sum::<f64>();
    let top = notes.iter().map(|(_, key)| hertz(*key)).fold(0.0, f64::max);
    for (j, p) in partials.iter().enumerate() {
        let value = loud(*p, sum);
        let inside = top * ((j + 1) as f64) < 14000.0;
        list.push(
            "throat",
            format!("partial {}", j + 1),
            AUDIBLE,
            inside.then_some(value),
        );
    }
    // The likeness over two cycles flatters noise, whose best of many lags is always somewhat like;
    // over six it is not.
    let six = like_six(x, course, held);
    let value = six.map(|r| db((1.0 - r) / r));
    list.push("noise", "over six cycles".into(), 1.0, value);
    for (all, band) in noise.iter().zip(WIDE) {
        let r = mean(all).clamp(0.001, 0.9999);
        let name = format!("noise {:.0}-{:.0} Hz", band.0, band.1);
        list.push("noise", name, 1.0, Some(db((1.0 - r) / r)));
    }
}

/// The best likeness of noise to itself over six cycles, among as many lags as are tried: a voice
/// under it has no pitch. (Its spread is one over the root of twice the bandwidth times the time, some
/// 300 Hz times 75 ms at the least, and the best of fifty lags lies two and a half times that out.)
const CHANCE: f64 = 0.37;

/// How alike the take is to itself a cycle later, over six cycles.
fn like_six(x: &[f64], course: &Course, held: &[usize]) -> Option<f64> {
    let coarse = quarter(x);
    let six = held.iter().step_by(4).map(|k| {
        let (cycle, half) = (course.cycle[*k] / 4.0, (0.75 * course.cycle[*k]) as usize);
        let start = (k * HOP / 4).saturating_sub(half);
        let (short, long) = (0.8 * cycle, 1.25 * cycle + 1.0);
        period(
            &coarse,
            start,
            2 * half,
            (short as usize).max(2),
            long as usize,
        )
        .1
    });
    let six: Vec<f64> = six.collect();
    (held.len() >= 8).then(|| mean(&six).clamp(0.001, 0.9999))
}

/// One cycle after the other.
fn cycles(x: &[f64], course: &Course, held: &[usize], list: &mut List) {
    let reach = 0.05;
    let (mut off, mut strength, mut shape) = (Vec::new(), Vec::new(), Vec::new());
    let mut later = [const { Vec::new() }; 2];
    let mut last: Option<(usize, f64)> = None;
    let mut at = 0_usize;
    for k in held {
        while at < (k + 1) * HOP {
            let cycle = course.cycle[*k];
            if at < k * HOP {
                (at, last) = (k * HOP, None);
            }
            let n = cycle.round() as usize;
            let far = (cycle * reach).max(2.0) as usize;
            let (found, r, gain) = period(x, at, n, n.saturating_sub(far).max(2), n + far);
            if let Some((_, before)) = last {
                off.push((found - before).abs() / cycle);
                strength.push(20.0 * gain.max(1e-3).log10().abs());
                shape.push(r);
                for (all, times) in later.iter_mut().zip([2.0, 3.0]) {
                    all.push(alike(x, at, n, (times * cycle).round() as usize).0);
                }
            }
            last = Some((at, found));
            at += n.max(1);
        }
    }
    let some = off.len() >= 8;
    let r = mean(&shape);
    let of = |value: f64| some.then_some(value);
    list.push(
        "cycles",
        "jitter".into(),
        0.15,
        of((mean(&off) + 5e-4).ln()),
    );
    list.push(
        "cycles",
        "shimmer".into(),
        0.15,
        of((mean(&strength) + 0.05).ln()),
    );
    list.push("cycles", "shape".into(), 0.15, of((1.0 - r + 1e-3).ln()));
    for (all, name) in later.iter().zip(["every second", "every third"]) {
        list.push("cycles", name.into(), 0.02, of(mean(all) - r));
    }
}

/// How restless the spectrum is, through three windows, and how rough the bands' envelopes are.
fn texture(x: &[f64], held: &[usize], list: &mut List) {
    let mut near = vec![false; x.len() / HOP + 2];
    for k in held {
        near[*k] = true;
    }
    let mut power = Vec::new();
    for n in [256, 1024, 4096] {
        let mut fourier = Fourier::new(n);
        let mel = Bands::mel(n, 16, 60.0, 14000.0);
        let mut last: Option<Vec<f64>> = None;
        let mut moved = [0.0; 16];
        let mut count = 0.0;
        for at in (0..x.len()).step_by(n / 2) {
            if !near[at / HOP] {
                last = None;
                continue;
            }
            fourier.power(x, at, &mut power);
            let mut bands = mel.of(&power);
            let floor = bands.iter().sum::<f64>() * 10_f64.powf(DEEP / 10.0);
            for band in &mut bands {
                *band = db(*band + floor);
            }
            if let Some(last) = &last {
                for ((sum, a), b) in moved.iter_mut().zip(last).zip(&bands) {
                    *sum += (a - b).abs();
                }
                count += 1.0;
            }
            last = Some(bands);
        }
        for (k, sum) in moved.iter().enumerate() {
            let value = (count > 4.0).then(|| (sum / count + 0.1).ln());
            let ms = n as f64 * 1000.0 / f64::from(RATE);
            list.push(
                "texture",
                format!("band {} by {ms:.0} ms", k + 1),
                0.1,
                value,
            );
        }
    }
    // The envelopes every 64 samples, and their spectrum over about a third of a second.
    let (step, span) = (64, 256);
    let mut fourier = Fourier::new(256);
    let mut envelopes = [const { Vec::new() }; 4];
    for at in (0..x.len()).step_by(step) {
        fourier.power(x, at, &mut power);
        for (all, band) in envelopes.iter_mut().zip(WIDE) {
            all.push(between(&power, band).sqrt());
        }
    }
    let mut slow = Fourier::new(span);
    for (envelope, band) in envelopes.iter().zip(WIDE) {
        let mut rough = [0.0; 3];
        let mut count = 0.0;
        for from in (0..envelope.len().saturating_sub(span)).step_by(span / 2) {
            let whole = (from..=from + span)
                .step_by(4)
                .all(|j| near[j * step / HOP]);
            if !whole {
                continue;
            }
            let piece = &envelope[from..from + span];
            let middle = mean(piece).max(1e-12);
            let piece: Vec<f64> = piece.iter().map(|e| e / middle - 1.0).collect();
            slow.power(&piece, span / 2, &mut power);
            let hertz = f64::from(RATE) / (step * span) as f64;
            for (sum, (low, high)) in rough.iter_mut().zip(ROUGH) {
                let bins = (low / hertz).round() as usize..(high / hertz).round() as usize;
                *sum += power[bins].iter().sum::<f64>();
            }
            count += 1.0;
        }
        for (sum, (low, high)) in rough.iter().zip(ROUGH) {
            // The window holds 3/8 of the power, on both sides of the spectrum.
            let scale = 2.0 / (0.375 * (span * span) as f64);
            let value = (count > 0.0).then(|| db(sum / count * scale + 1e-6));
            let name = format!("rough {low:.0}-{high:.0} in {:.0}-{:.0} Hz", band.0, band.1);
            list.push("texture", name, 1.0, value);
        }
    }
}

/// How the first note begins and how the notes meet.
fn joins(notes: &Notes, course: &Course, list: &mut List) {
    let frames = course.cents.len();
    let of_note = |x: &[f64], note: usize| {
        let inside = (0..frames).filter(|k| course.held[*k] && course.note[*k] == note);
        let all: Vec<f64> = inside.map(|k| x[k]).collect();
        (all.len() >= 5).then(|| median(&all))
    };
    // A take that begins with a little silence has its onset; the others are cut from a note.
    let first = of_note(&course.level, 0).filter(|_| notes[0].0 > 0.0);
    let since = |under: f64| {
        let level = first?;
        course.level.iter().position(|l| *l > level - under)
    };
    let rise = since(20.0).zip(since(3.0));
    let rise = rise.map(|(a, b)| (0.01 * b.saturating_sub(a) as f64 + 0.01).ln());
    list.push("joins", "onset".into(), 0.2, rise);
    let scoop = since(12.0).zip(of_note(&course.cents, 0)).map(|(k, held)| {
        let early = &course.cents[(k + 1).min(frames)..(k + 6).min(frames)];
        (median(early) - held).clamp(-300.0, 300.0)
    });
    list.push("joins", "onset's pitch".into(), 15.0, scoop);
    let (mut slides, mut dips, mut past) = (Vec::new(), Vec::new(), Vec::new());
    for j in 1..notes.len() {
        let (at, step) = (notes[j].0, 100.0 * (notes[j].1 - notes[j - 1].1));
        let (Some(from), Some(to)) = (of_note(&course.cents, j - 1), of_note(&course.cents, j))
        else {
            continue;
        };
        let middle = (at * 100.0) as usize;
        let around = middle.saturating_sub(20)..(middle + 25).min(frames);
        // The share of the step gone, 0 before and 1 after.
        let gone = |k: usize| {
            let cents = course.cents[k] + 100.0 * (notes[course.note[k]].1 - notes[j - 1].1);
            (cents - from) / (step + to - from)
        };
        let early = around.clone().rev().find(|k| gone(*k) < 0.15);
        let done = early.and_then(|early| (early..around.end).find(|k| gone(*k) > 0.85));
        if let (Some(early), Some(done)) = (early, done) {
            slides.push((0.01 * (done - early) as f64).ln());
            let after = done..(done + 20).min(frames);
            let most = after.map(gone).fold(1.0, f64::max);
            past.push(((most - 1.0) * step.abs()).min(150.0));
        }
        let least = course.level[around]
            .iter()
            .copied()
            .fold(f64::MAX, f64::min);
        let level = of_note(&course.level, j - 1).zip(of_note(&course.level, j));
        dips.extend(level.map(|(a, b)| a.min(b) - least));
    }
    let of = |all: &[f64]| (!all.is_empty()).then(|| mean(all));
    list.push("joins", "slide".into(), 0.2, of(&slides));
    list.push("joins", "dip".into(), 1.0, of(&dips));
    list.push("joins", "past the note".into(), 10.0, of(&past));
}
