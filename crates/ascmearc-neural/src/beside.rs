//! What the mouth's network is told of a frame beside its sound and the vowel under it: how the singer goes on
//! around it. The rules are the lessons' own, and `beside.txt` holds the two together.

use alloc::vec;
use alloc::vec::Vec;

use crate::curves::middle;
use crate::speech::{FRAMES, Place};

/// That it is sung; the pitch and its movement; whether the sound is the first of its word and the last; the
/// speed; and of a consonant how many stand together, which of them it is, and to which vowel it belongs.
pub(crate) const BESIDE: usize = 9;

/// Whether it is sung, 1, or read, -1: left unsaid. Half of the lessons did not say it, and the network answers
/// oddly less often so.
const SUNG: f32 = 0.0;
/// Frames of a vowel beside another sound that say nothing of the pitch.
const EDGE: i32 = 3;
/// Frames that a pitch is the middle one of, and then the mean of.
const WIDE: usize = 9;
/// The pitch that counts as 0, in Hz, and the least and the most that is told, as logarithms.
const PITCH: (f32, [f32; 2]) = (200.0, [-1.5, 1.7]);
/// Frames before and after between which it moves.
const MOVES: usize = 10;
/// Frames to either side that the speed is counted over, and the sounds a second that count as 0.
const PACE: (f32, f32) = (100.0, 10.0);

/// The consonants that a German word may begin with, more than one.
const BEGINS: [&[&str]; 43] = [
    &["p", "l"],
    &["p", "ʁ"],
    &["b", "l"],
    &["b", "ʁ"],
    &["t", "ʁ"],
    &["d", "ʁ"],
    &["k", "l"],
    &["k", "ʁ"],
    &["k", "n"],
    &["k", "v"],
    &["ɡ", "l"],
    &["ɡ", "ʁ"],
    &["ɡ", "n"],
    &["f", "l"],
    &["f", "ʁ"],
    &["v", "ʁ"],
    &["ʃ", "l"],
    &["ʃ", "m"],
    &["ʃ", "n"],
    &["ʃ", "ʁ"],
    &["ʃ", "v"],
    &["ʃ", "p"],
    &["ʃ", "t"],
    &["ʃ", "p", "l"],
    &["ʃ", "p", "ʁ"],
    &["ʃ", "t", "ʁ"],
    &["t", "s"],
    &["t", "s", "v"],
    &["p", "f"],
    &["p", "f", "l"],
    &["p", "f", "ʁ"],
    &["t", "ʃ"],
    &["s", "k"],
    &["s", "k", "l"],
    &["s", "k", "ʁ"],
    &["s", "t"],
    &["s", "t", "ʁ"],
    &["s", "p"],
    &["s", "p", "l"],
    &["s", "p", "ʁ"],
    &["s", "l"],
    &["s", "m"],
    &["s", "n"],
];

/// The rows of so many frames, in which `said` is sung at `hertz`.
pub(crate) fn beside(
    said: &[Place],
    frames: usize,
    hertz: impl Fn(i32) -> f32,
) -> Vec<[f32; BESIDE]> {
    let pitch = pitch(said, frames, hertz);
    let at = |frame: usize| pitch[frame.min(frames - 1)];
    let mut rows = vec![[0.0; BESIDE]; frames];
    for (frame, row) in rows.iter_mut().enumerate() {
        let moved = at(frame + MOVES) - at(frame.saturating_sub(MOVES));
        row[0] = SUNG;
        row[1] = pitch[frame].clamp(PITCH.1[0], PITCH.1[1]);
        row[2] = moved.clamp(-1.0, 1.0);
    }
    for run in runs(said) {
        for (place, [count, which, side]) in run.iter().zip(stands(run)) {
            let edges = place.edges.map_or([0.0; 2], |edges| {
                edges.map(|is| if is { 1.0 } else { -1.0 })
            });
            let own = place.from.max(0)..place.to.min(frames as i32);
            for frame in own {
                let pace = pace(run, frame as f32 + 0.5).max(1.0);
                rows[frame as usize][3..].copy_from_slice(&[
                    edges[0],
                    edges[1],
                    libm::logf(pace / PACE.1),
                    count,
                    which,
                    side,
                ]);
            }
        }
    }
    rows
}

/// What is said without a rest between.
fn runs(said: &[Place]) -> impl Iterator<Item = &[Place]> {
    said.chunk_by(|a, b| a.to == b.from)
}

/// The pitch as a logarithm: from the vowels alone and straight between them, so that what a consonant does to
/// it never tells which one stands there.
fn pitch(said: &[Place], frames: usize, hertz: impl Fn(i32) -> f32) -> Vec<f32> {
    let mut known: Vec<(f32, f32)> = Vec::new();
    for run in runs(said) {
        for (k, place) in run.iter().enumerate().filter(|(_, place)| place.is_sung()) {
            let edge = |near: Option<&Place>| match near {
                Some(near) if near.is_sung() => 0,
                _ => EDGE,
            };
            let from = place.from + edge(k.checked_sub(1).map(|k| &run[k]));
            let to = place.to - edge(run.get(k + 1));
            let own = (from.max(0)..to.min(frames as i32)).map(|frame| (frame, hertz(frame)));
            let own = own.filter(|(_, hertz)| *hertz > 50.0 && hertz.is_finite());
            known.extend(own.map(|(frame, hertz)| (frame as f32, libm::logf(hertz / PITCH.0))));
        }
    }
    if known.len() < 3 {
        return vec![0.0; frames];
    }
    let near = |k: usize, count: usize| {
        (0..WIDE).map(move |by| (k + by).saturating_sub(WIDE / 2).min(count - 1))
    };
    let even: Vec<(f32, f32)> = (0..known.len())
        .map(|k| {
            let all = near(k, known.len()).map(|k| known[k].1);
            (known[k].0, middle(all.collect()))
        })
        .collect();
    let mut next = 0;
    let straight: Vec<f32> = (0..frames)
        .map(|frame| {
            let at = frame as f32;
            while even.get(next).is_some_and(|known| known.0 <= at) {
                next += 1;
            }
            match (next.checked_sub(1).map(|k| even[k]), even.get(next)) {
                (Some((from, a)), Some((to, b))) => a + (b - a) * (at - from) / (to - from),
                (Some((_, a)), None) | (None, Some(&(_, a))) => a,
                (None, None) => 0.0,
            }
        })
        .collect();
    (0..frames)
        .map(|k| near(k, frames).map(|k| straight[k]).sum::<f32>() / WIDE as f32)
        .collect()
}

/// Sounds a second about a moment of a run, half a second to either side and never beyond it.
fn pace(run: &[Place], at: f32) -> f32 {
    let ends = [run[0].from as f32, run[run.len() - 1].to as f32];
    let (from, to) = ((at - PACE.0).max(ends[0]), (at + PACE.0).min(ends[1]));
    let share = |place: &Place| {
        let [a, b] = [place.from as f32, place.to as f32];
        (to.min(b) - from.max(a)).max(0.0) / (b - a)
    };
    run.iter().map(share).sum::<f32>() / (to - from) * FRAMES
}

/// For each of a run: of a consonant how many stand together, as a share of five, which of them it is, from
/// nearly -1 to nearly 1, and 1 where it leads to the next vowel or -1 where it closes the last; noughts of a
/// vowel.
fn stands(run: &[Place]) -> Vec<[f32; 3]> {
    let mut all = Vec::with_capacity(run.len());
    let mut from = 0;
    for some in run.chunk_by(|a, b| a.is_sung() == b.is_sung()) {
        let to = from + some.len();
        if some[0].is_sung() {
            all.resize(to, [0.0; 3]);
        } else {
            let leads = leads(run, from, to);
            let count = some.len() as f32;
            all.extend((from..to).map(|k| {
                let which = (2 * (k - from) + 1) as f32 / count - 1.0;
                let side = if k >= leads { 1.0 } else { -1.0 };
                [count.min(5.0) / 5.0, which, side]
            }));
        }
        from = to;
    }
    all
}

/// The first of the consonants `from..to` that leads to the next vowel: a word's edge parts them, and without
/// one as many lead to it as a word may begin with, one at least but no ng.
fn leads(run: &[Place], from: usize, to: usize) -> usize {
    if from == 0 {
        return from;
    }
    if to == run.len() {
        return to;
    }
    if run[from - 1..=to].iter().all(|place| place.edges.is_some()) {
        let begins = |k: &usize| run[*k].edges.is_some_and(|[first, _]| first);
        if let Some(edge) = (from..=to).rev().find(begins) {
            return edge;
        }
    }
    let ipa = |k: usize| run[k].sign.told_as();
    let mut leads = to - 1;
    while leads > from && ipa(leads) == "ʰ" {
        leads -= 1;
    }
    if ["ŋ", "ɐ̯"].contains(&ipa(leads)) {
        leads = to;
    }
    for first in (from..leads).rev() {
        let own = (first..to).map(ipa).filter(|ipa| *ipa != "ʰ");
        if BEGINS
            .iter()
            .any(|begins| own.clone().eq(begins.iter().copied()))
        {
            leads = first;
        }
    }
    leads
}
