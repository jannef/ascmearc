//! From a phrase's notes to how a person sings them: the bends of pitch, loudness, and brightness
//! between and on them.
//!
//! The network draws each step's move from a mixture of normal curves, knowing the notes and what
//! it sang so far. No two draws are the same, and some lie off, so a phrase is drawn up to
//! [`DRAWS`] times and the truest is kept.

use alloc::vec;
use alloc::vec::Vec;
use core::array::from_fn;

use crate::chance::Chance;
use crate::curves::{exp, tanh};

/// Draws at most.
const DRAWS: usize = 16;
/// Draws side by side in every sum.
const LANES: usize = 4;
/// Rows of a matrix that go together, so that no sum waits for its own last addition.
const ROWS: usize = 8;
/// Hundredths of a second in a step.
const STEP: usize = 2;
/// What it hears of its own last steps.
const HEARD: usize = 9;
/// Numbers for each curve of the mixture: its weight, middle (3), spread (3), and how the three
/// hang together (3).
const PART: usize = 10;
/// What the notes tell in each step, before the phrase's manner.
const TOLD: usize = 27;
/// A usual move in a step: semitones, dB, dB.
const MOVES: [f32; 3] = [0.35, 1.6, 1.5];
/// Semitones past the notes about: no voice goes there.
const FAR: f32 = 5.0;
/// Steps to either side whose notes are about.
const ABOUT: usize = 25;
/// Silence, dB under the phrase's middle.
const FLOOR: f32 = -30.0;
/// Semitones a note's middle may lie off at no cost.
const STRAY: f32 = 0.5;
/// dB brighter for each dB louder.
const BRIGHT: f32 = 0.85;

type Lanes = [f32; LANES];

/// A note to be sung, its times in seconds from the phrase's beginning, which is some 0.1 s before
/// the first note's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// When it begins.
    pub on: f32,
    /// When it ends.
    pub off: f32,
    /// Its pitch as a MIDI key.
    pub key: f32,
}

/// How a phrase is sung at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// The pitch as a MIDI key.
    pub key: f32,
    /// dB over the singer's middle loudness.
    pub level: f32,
    /// dB over the singer's middle brightness.
    pub bright: f32,
}

/// How large a performer's network is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    /// Numbers that say how a phrase is meant.
    pub manner: usize,
    /// Numbers that say who sings.
    pub place: usize,
    /// Nodes in each layer.
    pub nodes: usize,
    /// Recurrent layers.
    pub layers: usize,
    /// Normal curves in the mixture.
    pub parts: usize,
}

impl Shape {
    /// What it knows of the notes in a step.
    fn score(&self) -> usize {
        TOLD + self.manner
    }

    /// How many weights such a network has.
    #[must_use]
    pub fn weights(&self) -> usize {
        let linear = |inputs, outputs| (inputs + 1) * outputs;
        linear(self.score() + self.place + HEARD, self.nodes)
            + self.layers * 2 * linear(self.nodes, 3 * self.nodes)
            + linear(self.score() + self.nodes, PART * self.parts)
    }
}

/// A matrix by rows, and what is added after.
#[derive(Clone, Debug)]
struct Linear {
    inputs: usize,
    weights: Vec<f32>,
    bias: Vec<f32>,
}

impl Linear {
    fn take(from: &mut &[f32], inputs: usize, outputs: usize) -> Self {
        let mut some = |count| {
            let (now, rest) = from.split_at(count);
            *from = rest;
            now.to_vec()
        };
        Self {
            inputs,
            weights: some(inputs * outputs),
            bias: some(outputs),
        }
    }

    /// Each row's sum over the first inputs, which all draws share.
    fn shared(&self, x: &[f32], y: &mut [f32]) {
        let rows = self.weights.chunks_exact(self.inputs).zip(&self.bias);
        for (y, (row, bias)) in y.iter_mut().zip(rows) {
            *y = row.iter().zip(x).fold(*bias, |sum, (w, x)| sum + w * x);
        }
    }

    /// Goes on with each row's sum from `begin`, over the last inputs, `x`.
    fn run(&self, begin: &[f32], x: &[Lanes], y: &mut [Lanes]) {
        let first = self.inputs - x.len();
        let rows = self.weights.chunks(ROWS * self.inputs);
        for ((y, rows), begin) in y.chunks_mut(ROWS).zip(rows).zip(begin.chunks(ROWS)) {
            let row = |k: usize| &rows[k * self.inputs..][first..self.inputs];
            if let (Ok(y), Ok(begin)) = (<&mut [Lanes; ROWS]>::try_from(&mut *y), begin.try_into())
            {
                *y = sums(from_fn(row), begin, x);
            } else {
                for (k, (y, begin)) in y.iter_mut().zip(begin).enumerate() {
                    [*y] = sums([row(k)], [*begin], x);
                }
            }
        }
    }
}

#[inline]
fn sums<const N: usize>(rows: [&[f32]; N], begin: [f32; N], x: &[Lanes]) -> [Lanes; N] {
    let rows = rows.map(|row| &row[..x.len()]);
    let mut sums = begin.map(|b| [b; LANES]);
    for (i, x) in x.iter().enumerate() {
        for (sum, row) in sums.iter_mut().zip(rows) {
            for (sum, x) in sum.iter_mut().zip(x) {
                *sum += row[i] * x;
            }
        }
    }
    sums
}

/// A gated recurrent layer: rows for what to reset, what to keep, and what is new, in this order.
#[derive(Clone, Debug)]
struct Gates {
    into: Linear,
    own: Linear,
}

impl Gates {
    fn step(&self, x: &[Lanes], state: &mut [Lanes], [a, b]: &mut [Vec<Lanes>; 2]) {
        self.into.run(&self.into.bias, x, a);
        self.own.run(&self.own.bias, state, b);
        let nodes = state.len();
        for (k, state) in state.iter_mut().enumerate() {
            for (d, state) in state.iter_mut().enumerate() {
                let gate = |k: usize| 1.0 / (1.0 + exp(-(a[k][d] + b[k][d])));
                let (reset, keep) = (gate(k), gate(nodes + k));
                let new = tanh(a[2 * nodes + k][d] + reset * b[2 * nodes + k][d]);
                *state = (1.0 - keep) * new + keep * *state;
            }
        }
    }
}

/// The weights of a performer, shared by all who sing.
#[derive(Clone, Debug)]
pub struct Performer {
    shape: Shape,
    enter: Linear,
    layers: Vec<Gates>,
    leave: Linear,
}

/// A phrase as the network knows it.
#[derive(Debug)]
struct Phrase<'a> {
    /// A row for each step.
    score: Vec<f32>,
    place: &'a [f32],
    /// The key of each step's note.
    keys: Vec<f32>,
}

impl Performer {
    /// From its weights: the layer the inputs enter by, the recurrent ones, and the one the answer
    /// leaves by; of each a matrix by rows, then its bias. `None` when they are too many or too few,
    /// or there are no nodes or no parts.
    ///
    /// Of the inputs come first what the notes tell, then the manner; after them where the inputs
    /// enter the place and what it hears of itself, and where the answer leaves the last layer's
    /// nodes.
    #[must_use]
    pub fn new(shape: Shape, weights: &[f32]) -> Option<Self> {
        if [shape.nodes, shape.parts].contains(&0) || weights.len() != shape.weights() {
            return None;
        }
        let (from, nodes) = (&mut &*weights, shape.nodes);
        let enter = Linear::take(from, shape.score() + shape.place + HEARD, nodes);
        let gates = |_| Gates {
            into: Linear::take(from, nodes, 3 * nodes),
            own: Linear::take(from, nodes, 3 * nodes),
        };
        let layers = (0..shape.layers).map(gates).collect();
        let leave = Linear::take(from, shape.score() + nodes, PART * shape.parts);
        Some(Self {
            shape,
            enter,
            layers,
            leave,
        })
    }

    /// Sings a phrase, its notes in order, at `loud` dB over the singer's middle: a moment for each
    /// hundredth of a second, `length` of them, or one more where that is odd.
    ///
    /// # Panics
    ///
    /// When there is no note, or `manner` or `place` has another length than the network's.
    #[must_use]
    pub fn sing(
        &self,
        notes: &[Note],
        length: usize,
        manner: &[f32],
        place: &[f32],
        loud: f32,
        seed: u64,
    ) -> Vec<Moment> {
        assert!(!notes.is_empty(), "a phrase has a note");
        assert_eq!(manner.len(), self.shape.manner, "a manner of this network");
        assert_eq!(place.len(), self.shape.place, "a place of this network");
        let phrase = Phrase::new(notes, length.div_ceil(STEP), manner, place);
        hundredths(&self.truest(notes, &phrase, loud, seed))
    }

    /// The truest draw, its steps, as loud as asked.
    fn truest(&self, notes: &[Note], phrase: &Phrase<'_>, loud: f32, seed: u64) -> Vec<Moment> {
        let (mut best, mut least) = (Vec::new(), f32::INFINITY);
        for first in (0..DRAWS).step_by(LANES) {
            if least == 0.0 {
                break; // No later draw could win.
            }
            let seed = seed.wrapping_mul(DRAWS as u64).wrapping_add(first as u64);
            for draw in phrase.draw(self, seed) {
                let astray = astray(notes, &draw);
                if astray < least {
                    (best, least) = (draw, astray);
                }
            }
        }
        at_loudness(notes, &mut best, loud);
        best
    }
}

/// A moment for each hundredth of a second, drawn straight between the steps' middles.
fn hundredths(steps: &[Moment]) -> Vec<Moment> {
    let one = |k: usize| {
        let at = (k as f32 - 0.5 * (STEP as f32 - 1.0)) / STEP as f32;
        let at = at.clamp(0.0, steps.len() as f32 - 1.0);
        let (a, b) = (
            steps[at as usize],
            steps[(at as usize + 1).min(steps.len() - 1)],
        );
        let mix = |a: f32, b: f32| a + (b - a) * (at - at as usize as f32);
        Moment {
            key: mix(a.key, b.key),
            level: mix(a.level, b.level),
            bright: mix(a.bright, b.bright),
        }
    };
    (0..steps.len() * STEP).map(one).collect()
}

/// The time of a step's middle, in seconds.
fn time(step: usize) -> f32 {
    ((step * STEP) as f32 + 0.5 * (STEP as f32 - 1.0)) / 100.0
}

impl<'a> Phrase<'a> {
    fn new(notes: &[Note], steps: usize, manner: &[f32], place: &'a [f32]) -> Self {
        let mut score = Vec::with_capacity(steps * (TOLD + manner.len()));
        let mut keys = Vec::with_capacity(steps);
        for t in (0..steps).map(time) {
            let now = notes.iter().rposition(|note| note.on <= t).unwrap_or(0);
            score.extend(told(notes, now, t));
            score.extend(manner);
            keys.push(notes[now].key);
        }
        Self { score, place, keys }
    }

    /// [`LANES`] draws, their chance from `seed` on.
    fn draw(&self, net: &Performer, seed: u64) -> [Vec<Moment>; LANES] {
        let start = |d| Chance((seed.wrapping_add(d as u64)).wrapping_mul(0x9e6c_63d0_876a_68ed));
        let mut chance: [Chance; LANES] = from_fn(start);
        let mut hand = Hand::new(net);
        let steps = self.keys.len();
        let first = [self.keys.first().copied().unwrap_or(0.0), FLOOR, 0.0];
        let mut past = [first.map(|x| [x; LANES]); 3];
        let mut all = [(); LANES].map(|()| Vec::with_capacity(steps));
        for t in 0..steps {
            let about = &self.keys[t.saturating_sub(ABOUT)..(t + ABOUT + 1).min(steps)];
            let low = about.iter().copied().fold(f32::INFINITY, f32::min) - FAR;
            let high = about.iter().copied().fold(-f32::INFINITY, f32::max) + FAR;
            let bounds = [(low, high), (FLOOR, 12.0), (-25.0, 25.0)];
            hand.step(net, self, t, &past);
            let mut next = past[0];
            for (d, (chance, all)) in chance.iter_mut().zip(&mut all).enumerate() {
                let step = hand.pick(d, chance);
                let [key, level, bright] = from_fn(|c| {
                    let (low, high) = bounds[c];
                    next[c][d] = (next[c][d] + step[c] * MOVES[c]).clamp(low, high);
                    next[c][d]
                });
                all.push(Moment { key, level, bright });
            }
            past = [next, past[0], past[1]];
        }
        all
    }
}

/// What the notes tell at `t`, in the note `now`: its key and times, its neighbours, and how far
/// the phrase has come. The lessons' own numbers.
fn told(notes: &[Note], now: usize, t: f32) -> [f32; TOLD] {
    let note = notes[now];
    let (first, last) = (notes[0], notes[notes.len() - 1]);
    // A time twice: finely where it is short, and as it is.
    let time = |x: f32| {
        let x = x.max(0.0);
        [libm::log1pf(10.0 * x) / 3.0, x.min(2.0)]
    };
    // Whether there is a note so many on, the step to it, up or down, and its length.
    let near = |on: isize| {
        let near = now.checked_add_signed(on).and_then(|at| notes.get(at));
        let step = near.map_or(0.0, |near| near.key - note.key);
        let way = if step == 0.0 { 0.0 } else { step.signum() };
        let [short, long] = time(near.map_or(0.0, |near| near.off - near.on));
        let there = f32::from(u8::from(near.is_some()));
        [there, step.clamp(-12.0, 12.0) / 6.0, way, short, long]
    };
    let silent = f32::from(u8::from(t < first.on || t > last.off));
    let mut told = [0.0; TOLD];
    let all = ([(note.key - 60.0) / 12.0].into_iter())
        .chain(
            [t - note.on, note.off - t, note.off - note.on]
                .into_iter()
                .flat_map(time),
        )
        .chain([-1, 1, 2].into_iter().flat_map(near))
        .chain([t, last.off - t].into_iter().flat_map(time))
        .chain([silent]);
    told.iter_mut().zip(all).for_each(|(told, x)| *told = x);
    told
}

/// Some draws on their way through a phrase.
struct Hand {
    state: Vec<Vec<Lanes>>,
    begin: Vec<f32>,
    x: Vec<Lanes>,
    gates: [Vec<Lanes>; 2],
    end: Vec<f32>,
    out: Vec<Lanes>,
}

impl Hand {
    fn new(net: &Performer) -> Self {
        let none = |count: usize| vec![[0.0; LANES]; count];
        let Shape {
            nodes,
            layers,
            parts,
            ..
        } = net.shape;
        Self {
            state: vec![none(nodes); layers],
            begin: vec![0.0; nodes],
            x: none(nodes),
            gates: [none(3 * nodes), none(3 * nodes)],
            end: vec![0.0; PART * parts],
            out: none(PART * parts),
        }
    }

    /// The mixture for step `t`, from the three steps before, the last first.
    fn step(&mut self, net: &Performer, phrase: &Phrase<'_>, t: usize, past: &[[Lanes; 3]; 3]) {
        let row = net.shape.score();
        let score = &phrase.score[t * row..][..row];
        let mut heard = [[0.0; LANES]; HEARD];
        for d in 0..LANES {
            let of = |k: usize, c: usize| past[k][c][d];
            let off = (of(0, 0) - phrase.keys[t]).clamp(-14.0, 14.0);
            let move_ = |c: usize| (of(0, c) - of(1, c)) / MOVES[c];
            let turn = |c: usize| (of(0, c) - 2.0 * of(1, c) + of(2, c)) / MOVES[c];
            let all = [
                off,
                tanh(off / 0.7),
                of(0, 1) / 8.0,
                of(0, 2) / 8.0,
                move_(0),
                move_(1),
                move_(2),
                turn(0),
                turn(1),
            ];
            heard
                .iter_mut()
                .zip(all)
                .for_each(|(h, x)| h[d] = x.clamp(-8.0, 8.0));
        }
        let known = &[score, phrase.place].concat();
        net.enter.shared(known, &mut self.begin);
        net.enter.run(&self.begin, &heard, &mut self.x);
        self.x.iter_mut().flatten().for_each(|x| *x = tanh(*x));
        for (gates, state) in net.layers.iter().zip(&mut self.state) {
            gates.step(&self.x, state, &mut self.gates);
            self.x.copy_from_slice(state);
        }
        net.leave.shared(score, &mut self.end);
        net.leave.run(&self.end, &self.x, &mut self.out);
    }

    /// A move of draw `d`, from one curve of the mixture.
    fn pick(&self, d: usize, chance: &mut Chance) -> [f32; 3] {
        let parts = self.out.as_chunks::<PART>().0;
        let top = parts.iter().fold(f32::MIN, |top, part| top.max(part[0][d]));
        let weight = |part: &[Lanes; PART]| exp(part[0][d] - top);
        let mut left = chance.even() * parts.iter().fold(0.0, |sum, part| sum + weight(part));
        let chosen = parts.iter().position(|part| {
            left -= weight(part);
            left < 0.0
        });
        let part = parts[chosen.unwrap_or(parts.len() - 1)].map(|x| x[d]);
        let [first, second, third] =
            from_fn(|c| chance.normal() * exp(part[4 + c].clamp(-6.0, 4.0)));
        let second = second - part[7] * first;
        let third = third - part[8] * first - part[9] * second;
        [part[1] + first, part[2] + second, part[3] + third]
    }
}

/// How far the notes' middles lie off beyond [`STRAY`], summed over them, semitones.
fn astray(notes: &[Note], draw: &[Moment]) -> f32 {
    let far = |note: &Note| {
        let from = |share: f32| {
            let t = note.on + share * (note.off - note.on);
            (0..draw.len())
                .find(|s| time(*s) >= t)
                .unwrap_or(draw.len())
        };
        let a = from(0.35).min(draw.len().saturating_sub(1));
        let b = from(0.8).max(a + 1).min(draw.len());
        let key = middle(draw[a..b].iter().map(|x| x.key).collect());
        ((key - note.key).abs() - STRAY).max(0.0)
    };
    notes.iter().fold(0.0, |sum, note| sum + far(note))
}

/// The one in the middle, or the mean of the two that are; 0 of none.
fn middle(mut x: Vec<f32>) -> f32 {
    x.sort_by(f32::total_cmp);
    match x.len() {
        0 => 0.0,
        n if n % 2 == 1 => x[n / 2],
        n => 0.5 * (x[n / 2 - 1] + x[n / 2]),
    }
}

/// Brings a phrase's middle loudness to `loud`, and its brightness to a singer's there. Its shape
/// stays: left to itself the performer sings a short phrase too softly.
fn at_loudness(notes: &[Note], draw: &mut [Moment], loud: f32) {
    let sung = |s: usize| {
        notes
            .iter()
            .any(|note| (note.on..note.off).contains(&time(s)))
    };
    let of = |what: fn(&Moment) -> f32| {
        let all = draw.iter().enumerate().filter(|(s, _)| sung(*s));
        middle(all.map(|(_, x)| what(x)).collect())
    };
    let (level, bright) = (loud - of(|x| x.level), BRIGHT * loud - of(|x| x.bright));
    for moment in draw {
        if moment.level > FLOOR + 1.0 {
            moment.level += level;
        }
        moment.bright += bright;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{hash, made_up};

    const SHAPE: Shape = Shape {
        manner: 2,
        place: 3,
        nodes: 11,
        layers: 2,
        parts: 4,
    };
    /// A phrase of 1.5 s: two notes that touch, and one after a gap, whose times binary numbers
    /// hold exactly.
    const NOTES: [Note; 3] = [
        Note {
            on: 0.125,
            off: 0.5,
            key: 60.0,
        },
        Note {
            on: 0.5,
            off: 0.75,
            key: 67.0,
        },
        Note {
            on: 0.875,
            off: 1.375,
            key: 64.0,
        },
    ];
    const STEPS: usize = 75;
    const MANNER: [f32; 2] = [1.0, 0.0];
    const PLACE: [f32; 3] = [0.5, -0.25, 0.75];

    fn performer() -> Performer {
        let mut weights = made_up(SHAPE.weights(), 3);
        weights.iter_mut().for_each(|w| *w *= 0.5);
        Performer::new(SHAPE, &weights).unwrap()
    }

    #[test]
    fn another_number_of_weights_is_no_performer() {
        assert!(Performer::new(SHAPE, &vec![0.0; SHAPE.weights() - 1]).is_none());
        assert!(Performer::new(SHAPE, &vec![0.0; SHAPE.weights() + 1]).is_none());
        let none = Shape { parts: 0, ..SHAPE };
        assert!(Performer::new(none, &vec![0.0; none.weights()]).is_none());
    }

    #[test]
    fn the_notes_tell_what_the_lessons_told() {
        let (short, long) = (|x: f32| (1.0 + 10.0 * x).ln() / 3.0, |x: f32| x);
        let two = |x: f32| [short(x), long(x)];
        // In the second note, 0.1 s after its beginning.
        let t = 0.6;
        let sure = [
            &[7.0 / 12.0][..],
            &two(t - 0.5),
            &two(0.75 - t),
            &two(0.25),
            &[1.0, -7.0 / 6.0, -1.0],
            &two(0.375),
            &[1.0, -0.5, -1.0],
            &two(0.5),
            &[0.0, 0.0, 0.0],
            &two(0.0),
            &two(t),
            &two(1.375 - t),
            &[0.0],
        ]
        .concat();
        let told = told(&NOTES, 1, t);
        assert_eq!(sure.len(), TOLD);
        for (k, (told, sure)) in told.iter().zip(&sure).enumerate() {
            assert!((told - sure).abs() < 1e-6, "{k}: {told} for {sure}");
        }
    }

    #[test]
    fn it_keeps_the_truest_draw_and_sings_it_as_loud_as_asked() {
        let (performer, seed, loud) = (performer(), 5, 4.0);
        let phrase = Phrase::new(&NOTES, STEPS, &MANNER, &PLACE);
        let sung = performer.truest(&NOTES, &phrase, loud, seed);
        let draws = (0..DRAWS / LANES)
            .flat_map(|k| phrase.draw(&performer, seed * DRAWS as u64 + (k * LANES) as u64));
        let off: Vec<f32> = draws.map(|draw| astray(&NOTES, &draw)).collect();
        let least = off.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(off[0] > least, "the first draw is the truest: no test");
        assert_eq!(astray(&NOTES, &sung), least);

        let on = |s: &usize| NOTES.iter().any(|n| (n.on..n.off).contains(&time(*s)));
        let levels = (0..STEPS).filter(on).map(|s| sung[s].level).collect();
        assert!((middle(levels) - loud).abs() < 1e-5);
    }

    #[test]
    fn between_the_steps_it_goes_straight() {
        let steps = [1.0, 2.0, 4.0].map(|x| Moment {
            key: x,
            level: 10.0 * x,
            bright: -x,
        });
        // The steps' middles lie half a hundredth after every second hundredth.
        let sure = [1.0, 1.25, 1.75, 2.5, 3.5, 4.0];
        let all = hundredths(&steps);
        assert_eq!(all.iter().map(|x| x.key).collect::<Vec<_>>(), sure);
        assert!(
            all.iter()
                .all(|x| x.level == 10.0 * x.key && x.bright == -x.key)
        );
    }

    /// The draws' distances from the notes, the truest first.
    fn distances(notes: &[Note], seed: u64) -> Vec<f32> {
        let phrase = Phrase::new(notes, STEPS, &MANNER, &PLACE);
        let first = seed * DRAWS as u64;
        let draws = (0..DRAWS as u64)
            .step_by(LANES)
            .flat_map(|k| phrase.draw(&performer(), first + k));
        let mut off: Vec<f32> = draws.map(|draw| astray(notes, &draw)).collect();
        off.sort_by(f32::total_cmp);
        off
    }

    #[test]
    fn the_same_bits_everywhere_even_where_it_hangs_on_the_last_one() {
        // A step's middle lies on the edge of the first note's: 0.1 s + 0.35 of 0.3 s.
        let mut notes = NOTES;
        (notes[0].on, notes[0].off) = (0.1, 0.4);
        // Of this seed's draws two are equally true but for the last bit or so of a key.
        let close = 23_077;
        let off = distances(&notes, close);
        assert!(off[1] - off[0] < 1e-5, "{off:?}");
        let sing = |seed| performer().sing(&notes, 2 * STEPS, &MANNER, &PLACE, -2.0, seed);
        let sung = [1, 2, 3, close].into_iter().flat_map(sing);
        let all: Vec<f32> = sung.flat_map(|x| [x.key, x.level, x.bright]).collect();
        let hash = hash(&all);
        assert_eq!(hash, 0x45cd_88f8_57d6_f979, "{hash:#x}");
    }
}
