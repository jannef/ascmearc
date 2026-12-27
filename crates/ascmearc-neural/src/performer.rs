//! From a phrase's notes to how a person sings them: the bends of pitch, loudness, and brightness
//! between and on them.
//!
//! The network draws each step's move from a mixture of normal curves, knowing the notes and what
//! it sang so far. No two draws are the same, and some lie off, so a phrase is drawn a few times and
//! the truest is kept. In a long line each draw has a wrong note somewhere, so who plays picks anew every few
//! notes, and all draws go on from the one that was picked.
//!
//! The constants in here are the lessons': the weights were learned against them. What a person may
//! turn is [`Asked`].

use alloc::vec;
use alloc::vec::Vec;
use core::array::from_fn;

use crate::between::{leaping, straight};
use crate::chance::Chance;
use crate::curves::{exp, middle, sin_cos, smooth, tanh};
use crate::network::{gated, matrix};

/// Draws at most: so many have a chance of their own.
const DRAWS: usize = 16;
/// Draws side by side in every sum.
const LANES: usize = 4;
/// Rows of a matrix that go together, so that no sum waits for its own last addition.
const ROWS: usize = 8;
/// Hundredths of a second in a step.
pub(crate) const STEP: usize = 2;
/// What it hears of its own last steps.
const HEARD: usize = 9;
/// Numbers for each curve of the mixture: its weight, middle (3), spread (3), and how the three
/// hang together (3).
const PART: usize = 10;
/// What the notes tell in each step, before the note's manner.
const TOLD: usize = 27;
/// A usual move in a step: semitones, dB, dB.
const MOVES: [f32; 3] = [0.35, 1.6, 1.5];
/// Semitones past the notes about: no voice goes there.
const FAR: f32 = 5.0;
/// Steps to either side whose notes are about.
const ABOUT: usize = 25;
/// Silence, dB under the phrase's middle.
const FLOOR: f32 = -30.0;
/// dB a phrase's middle counts as at least: one that is nearly all silence would be blown up.
const QUIET: f32 = -20.0;
/// Steps to either side of one that tell where a note goes without its vibrato: two turns of one.
const BELL: usize = 9;
/// Steps a note has to itself before its vibrato is touched, and those in which it then narrows and
/// widens again: how it begins and how it is left stay as they are.
const OWN: usize = 3;
const NARROWS: [f32; 2] = [6.0, 5.0];

/// Where the lessons of a performer who was told how loud each note is laid every note: dB of its upper
/// quarter. Then how far one may lie off, and how far a long one's slow course may go, at no cost; and
/// the dB beyond that cost as much as a semitone.
const LAID: f32 = 3.0;
const FREE: f32 = 1.5;
const GOES: f32 = 10.0;
const WORTH: f32 = 4.0;
/// dB under what is told: softer throughout, a note hardly sounds.
const SOFTEST: f32 = -14.0;
/// Notes a player's draws go on for until the truest is picked.
const EVERY: usize = 8;
/// Seconds from which on a note's fault counts before all sums: 0.12, less what a time in seconds is rounded by.
const LONG: f32 = 0.1199;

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
    /// Numbers that say how a note is meant.
    pub manner: usize,
    /// Numbers that say who sings.
    pub place: usize,
    /// Nodes in each layer.
    pub nodes: usize,
    /// Recurrent layers.
    pub layers: usize,
    /// Normal curves in the mixture.
    pub parts: usize,
    /// How it was taught the distances between notes.
    pub reach: Reach,
}

/// What a performer was taught of the distances between notes; the default is what the first ones were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    /// Semitones a leap is told up to.
    pub leap: usize,
    /// Semitones up to which it hears how far it is from its note.
    pub own: usize,
    /// Whether its last layer hears that distance too, straight and not only through the others.
    pub straight: bool,
}

impl Default for Reach {
    fn default() -> Self {
        Self {
            leap: 12,
            own: 8,
            straight: false,
        }
    }
}

impl Shape {
    /// What it knows of the notes in a step.
    fn score(&self) -> usize {
        self.manner.saturating_add(TOLD)
    }

    /// How many weights such a network has, or the most a `usize` holds where they are more.
    #[must_use]
    pub fn weights(&self) -> usize {
        let (score, nodes) = (self.score(), self.nodes);
        let known = score.saturating_add(self.place).saturating_add(HEARD);
        let gates = matrix(nodes, nodes.saturating_mul(3)).saturating_mul(2);
        matrix(known, nodes)
            .saturating_add(gates.saturating_mul(self.layers))
            .saturating_add(matrix(
                score
                    .saturating_add(nodes)
                    .saturating_add(self.reach.straight.into()),
                self.parts.saturating_mul(PART),
            ))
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
        gated(
            a.as_flattened_mut(),
            b.as_flattened(),
            state.as_flattened_mut(),
        );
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

/// What a performer was told of its notes' loudness, which says what its own is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Loudness<'a> {
    /// Nothing: a phrase's middle is brought to [`Asked::loud`].
    Untold,
    /// How loud each is, by numbers of [`Asked::manner`]. A phrase is left as loud as it is drawn, and a draw whose
    /// notes are not as loud as they were told is less true.
    Told,
    /// The same, but it draws only how far it departs from these dB, one for each note. They are laid under the
    /// phrase, and a draw is as true as its pitch.
    Departs(&'a [f32]),
}

/// How a phrase is to be sung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked<'a> {
    /// How each note is meant, one after the other: as many numbers for each as the network has.
    /// Before the first note it is meant as the first, and in a gap and after the end as the last that
    /// began.
    pub manner: &'a [f32],
    /// What `manner` says of each note's loudness; `loud` and `course` come on top.
    pub loudness: Loudness<'a>,
    /// How much is left on each note of the vibrato that the singer has by nature, with its ripple of
    /// loudness and brightness, 0 to 1; with none, all of it. Those who sing together sing with less.
    pub vibrato: &'a [f32],
    /// Who sings, as many numbers as the network has for it.
    pub place: &'a [f32],
    /// dB over the singer's middle loudness.
    pub loud: f32,
    /// How far the loudness lies from `loud` in the course of the phrase: seconds, in order, and dB, straight
    /// from one to the next and level before the first and after the last. With none it lies nowhere off.
    pub course: &'a [[f32; 2]],
    /// dB brighter for each dB louder: 0.85 was measured in men, 1.06 in women.
    pub brighter: f32,
    /// Semitones a note's middle may lie off at no cost; 0.5 is as real singers do.
    pub stray: f32,
    /// How often it is drawn at most, of 16; four are drawn at once. More are truer and cost more. Who sings is
    /// picked from them at the end, who plays (all but [`Loudness::Untold`]) after every eight notes.
    pub draws: usize,
}

/// What the network knows of a phrase.
#[derive(Clone, Debug)]
struct Score {
    /// A row for each step.
    rows: Vec<f32>,
    place: Vec<f32>,
    /// The key of each step's note.
    keys: Vec<f32>,
}

/// A phrase on its way from notes to how it is sung.
#[derive(Debug)]
pub struct Phrase {
    /// Its network's.
    shape: Shape,
    notes: Vec<Note>,
    vibrato: Vec<f32>,
    score: Score,
    /// [`Loudness::Untold`] or not, and what [`Loudness::Departs`] has.
    marked: bool,
    dynamics: Option<Vec<f32>>,
    loud: f32,
    course: Vec<[f32; 2]>,
    brighter: f32,
    stray: f32,
    draws: usize,
    /// The notes and steps after which one is picked, the last after all. One who sings has only that.
    picks: Vec<[usize; 2]>,
    /// How many are picked.
    picked: usize,
    /// How far the last one that was picked had come.
    begun: Way,
    /// Of every [`LANES`] draws, as they go on.
    chances: Vec<[Chance; LANES]>,
    /// Draws that are done since then.
    drawn: usize,
    hand: Hand,
    /// The truest of them, how many longer notes are wrong in it, and how far it lies off.
    best: Option<(Way, (usize, f32))>,
}

impl Moment {
    /// So large a share of the way to another.
    #[must_use]
    pub fn towards(&self, to: &Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Self {
            key: mix(self.key, to.key),
            level: mix(self.level, to.level),
            bright: mix(self.bright, to.bright),
        }
    }
}

impl Performer {
    /// The [`Moment::level`] up to which nothing sounds.
    pub const SILENT: f32 = FLOOR + 1.0;

    /// From its weights: the layer the inputs enter by, the recurrent ones, and the one the answer
    /// leaves by. `None` when they are too many or too few, or there are no nodes or no parts.
    ///
    /// A layer is a matrix by rows, then its bias. A recurrent one is two such: from the layer below
    /// it, then from its own last state, each with the rows for what to reset, then those for what
    /// to keep, then those for what is new.
    ///
    /// Of the inputs come first what the notes tell, then the manner; after them where the inputs
    /// enter the place and what it hears of itself, and where the answer leaves its distance from the
    /// note, if it hears it there ([`Reach::straight`]), and the last layer's nodes.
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
        let last = shape.score() + usize::from(shape.reach.straight) + nodes;
        let leave = Linear::take(from, last, PART * shape.parts);
        Some(Self {
            shape,
            enter,
            layers,
            leave,
        })
    }

    /// How large it is.
    #[must_use]
    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// Begins a phrase, its notes in order, of `length` hundredths of a second or one more where that
    /// is odd. `None` where there is no note, a number is not finite or a share none, or there are not as
    /// many of them for the manner or the place as the network has, or for the vibrato as notes.
    #[must_use]
    pub fn begin(
        &self,
        notes: &[Note],
        length: usize,
        asked: &Asked<'_>,
        seed: u64,
    ) -> Option<Phrase> {
        let Asked {
            manner,
            place,
            vibrato,
            loudness,
            ..
        } = *asked;
        let dynamics = match loudness {
            Loudness::Departs(dynamics) => Some(dynamics),
            _ => None,
        };
        let mut all = (notes.iter().flat_map(|note| [note.on, note.off, note.key]))
            .chain([asked.loud, asked.brighter, asked.stray])
            .chain(manner.iter().chain(place).copied())
            .chain(asked.course.iter().flatten().copied())
            .chain(dynamics.into_iter().flatten().copied());
        let manners = notes.len().checked_mul(self.shape.manner);
        if notes.is_empty()
            || (Some(manner.len()), place.len()) != (manners, self.shape.place)
            || !all.all(f32::is_finite)
            || dynamics.is_some_and(|each| each.len() != notes.len())
            || !(vibrato.is_empty() || vibrato.len() == notes.len())
            || !vibrato.iter().all(|share| (0.0..=1.0).contains(share))
        {
            return None;
        }
        let leap = self.shape.reach.leap as f32;
        let score = Score::new(notes, length.div_ceil(STEP), manner, place, leap);
        let draws = asked.draws.clamp(1, DRAWS);
        let seed = seed.wrapping_mul(DRAWS as u64);
        let chance = |k: usize| {
            Chance(
                seed.wrapping_add(k as u64)
                    .wrapping_mul(0x9e6c_63d0_876a_68ed),
            )
        };
        let chances: Vec<_> = (0..draws.div_ceil(LANES))
            .map(|k| from_fn(|d| chance(k * LANES + d)))
            .collect();
        let marked = loudness != Loudness::Untold;
        let every = if marked { EVERY } else { usize::MAX };
        let begun = Way::new(self.shape, &score);
        Some(Phrase {
            shape: self.shape,
            notes: notes.to_vec(),
            vibrato: vibrato.to_vec(),
            hand: Hand::new(self.shape, &begun, chances[0].clone()),
            picks: picks(notes, score.keys.len(), every),
            picked: 0,
            begun,
            chances,
            score,
            marked,
            dynamics: dynamics.map(<[f32]>::to_vec),
            loud: asked.loud,
            course: asked.course.to_vec(),
            brighter: asked.brighter,
            stray: asked.stray,
            draws,
            drawn: 0,
            best: None,
        })
    }
}

impl Phrase {
    /// Goes on with it for so many steps, each of them 20 ms of [`LANES`] draws, and says whether
    /// there is more to do. How it is cut up changes nothing.
    ///
    /// All of a long phrase takes some tenths of a second, and it allocates: it never belongs on the
    /// thread that must not wait. `usize::MAX` steps are all of it.
    ///
    /// # Panics
    ///
    /// When it was begun by a performer of another shape.
    pub fn draw(&mut self, performer: &Performer, steps: usize) -> bool {
        assert_eq!(self.shape, performer.shape, "the performer it was begun by");
        for _ in 0..steps {
            if self.is_drawn() {
                return false;
            }
            let [_, until] = self.picks[self.picked];
            if self.hand.next < until {
                self.hand.step(performer, &self.score);
            }
            if self.hand.next == until {
                self.judge();
            }
        }
        !self.is_drawn()
    }

    /// The truest draw so far, as loud as asked: a moment for each hundredth of a second. `None`
    /// before the first are done to the end.
    #[must_use]
    pub fn sung(&self) -> Option<Vec<Moment>> {
        let (best, _) = self.best.as_ref().filter(|_| self.is_last())?;
        let mut best = best.draw.clone();
        if let Some(dynamics) = &self.dynamics {
            lay(&self.notes, dynamics, &mut best, self.brighter);
        }
        if self.marked {
            follow(&[[0.0, self.loud]], &mut best, self.brighter);
        } else {
            at_loudness(&self.notes, &mut best, self.loud, self.brighter);
        }
        for (note, share) in self.notes.iter().zip(&self.vibrato) {
            narrow(note, &mut best, *share);
        }
        follow(&self.course, &mut best, self.brighter);
        // Whoever is told how loud each note is plays; a voice glides, and its vibrato is wide.
        Some(match self.marked {
            true => leaping(&best),
            false => straight(&best),
        })
    }

    /// Whether nothing is left to be picked but the phrase's end.
    fn is_last(&self) -> bool {
        self.picked + 1 == self.picks.len()
    }

    /// Whether all draws are done as far as the next is picked, or no later one could win.
    fn can_pick(&self) -> bool {
        self.drawn >= self.draws || self.best.as_ref().is_some_and(|(_, off)| *off == (0, 0.0))
    }

    fn is_drawn(&self) -> bool {
        self.is_last() && self.can_pick()
    }

    /// Keeps the truest of the draws that are done now, and begins the next: from where these began, or once
    /// it is picked, from the truest.
    fn judge(&mut self) {
        let from = self
            .picked
            .checked_sub(1)
            .map_or(0, |last| self.picks[last][0]);
        let notes = &self.notes[from..self.picks[self.picked][0]];
        for (d, draw) in self.hand.draws.iter().enumerate() {
            let off = self.off(notes, draw);
            if self.best.as_ref().is_none_or(|(_, least)| off < *least) {
                self.best = Some((self.hand.way(d), off));
            }
        }
        let these = self.drawn / LANES;
        self.chances[these].clone_from(&self.hand.chance);
        self.drawn += LANES;
        if self.is_drawn() {
            return;
        }
        if self.can_pick() {
            (self.picked, self.drawn) = (self.picked + 1, 0);
            if let Some((best, _)) = self.best.take() {
                self.begun = best;
            }
        }
        let chance = self.chances[self.drawn / LANES].clone();
        self.hand = Hand::new(self.shape, &self.begun, chance);
    }

    /// How true a draw is in some of the notes, the less the truer: for a player first how many longer ones are
    /// wrong, and among equals the sum of what lies off.
    fn off(&self, notes: &[Note], draw: &[Moment]) -> (usize, f32) {
        let mut off = astray(notes, draw, self.stray);
        if self.dynamics.is_some() {
            off += unheard(notes, draw);
        } else if self.marked {
            off += unlike(notes, draw);
        }
        (if self.marked { wrong(notes, draw) } else { 0 }, off)
    }
}

/// Where one of the draws of so many `steps` is picked: after `every` so many notes, at the first step whose middle
/// does not lie before the next one, and at the end.
fn picks(notes: &[Note], steps: usize, every: usize) -> Vec<[usize; 2]> {
    let cut = |at: usize| Some([at, (0..steps).find(|s| time(*s) >= notes[at].on)?]);
    let inner = (every..notes.len()).step_by(every).map_while(cut);
    inner.chain([[notes.len(), steps]]).collect()
}

/// The note that began last at `t`, or the first.
fn note_at(notes: &[Note], t: f32) -> usize {
    notes.iter().rposition(|note| note.on <= t).unwrap_or(0)
}

/// The time of a step's middle, in seconds.
fn time(step: usize) -> f32 {
    ((step * STEP) as f32 + 0.5 * (STEP as f32 - 1.0)) / 100.0
}

impl Score {
    /// `manner` has as many numbers for each note; `leap` is the widest that is told.
    fn new(notes: &[Note], steps: usize, manner: &[f32], place: &[f32], leap: f32) -> Self {
        let each = manner.len() / notes.len();
        let mut rows = Vec::with_capacity(steps * (TOLD + each));
        let mut keys = Vec::with_capacity(steps);
        for t in (0..steps).map(time) {
            let now = note_at(notes, t);
            rows.extend(told(notes, now, t, leap));
            rows.extend(&manner[now * each..][..each]);
            keys.push(notes[now].key);
        }
        Self {
            rows,
            place: place.to_vec(),
            keys,
        }
    }
}

/// What the notes tell at `t`, in the note `now`: its key and times, its neighbours, and how far
/// the phrase has come. The lessons' own numbers, a leap held within `leap`.
fn told(notes: &[Note], now: usize, t: f32, leap: f32) -> [f32; TOLD] {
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
        [there, step.clamp(-leap, leap) / 6.0, way, short, long]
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

/// How far one draw has come, and all that its next step hangs on but chance.
#[derive(Clone, Debug)]
struct Way {
    past: [[f32; 3]; 3],
    state: Vec<Vec<f32>>,
    draw: Vec<Moment>,
}

impl Way {
    /// Before the first step.
    fn new(shape: Shape, score: &Score) -> Self {
        Self {
            past: [[score.keys.first().copied().unwrap_or(0.0), FLOOR, 0.0]; 3],
            state: vec![vec![0.0; shape.nodes]; shape.layers],
            draw: Vec::with_capacity(score.keys.len()),
        }
    }
}

/// [`LANES`] draws on their way through a phrase.
#[derive(Debug)]
struct Hand {
    chance: [Chance; LANES],
    /// The step that comes next.
    next: usize,
    /// Pitch, loudness, and brightness of the last three steps, the last first.
    past: [[Lanes; 3]; 3],
    draws: [Vec<Moment>; LANES],
    known: Vec<f32>,
    state: Vec<Vec<Lanes>>,
    begin: Vec<f32>,
    /// Its distance from the note, then what a layer hands on.
    x: Vec<Lanes>,
    gates: [Vec<Lanes>; 2],
    end: Vec<f32>,
    out: Vec<Lanes>,
}

impl Hand {
    /// All from where one has come, each with a chance of its own.
    fn new(shape: Shape, from: &Way, chance: [Chance; LANES]) -> Self {
        let none = |count: usize| vec![[0.0; LANES]; count];
        let all = |layer: &Vec<f32>| layer.iter().map(|x| [*x; LANES]).collect();
        let Shape { nodes, parts, .. } = shape;
        Self {
            chance,
            next: from.draw.len(),
            past: from.past.map(|step| step.map(|x| [x; LANES])),
            draws: from_fn(|_| from.draw.clone()),
            known: Vec::with_capacity(shape.score() + shape.place),
            state: from.state.iter().map(all).collect(),
            begin: vec![0.0; nodes],
            x: none(1 + nodes),
            gates: [none(3 * nodes), none(3 * nodes)],
            end: vec![0.0; PART * parts],
            out: none(PART * parts),
        }
    }

    /// How far draw `d` has come.
    fn way(&self, d: usize) -> Way {
        let of = |layer: &Vec<Lanes>| layer.iter().map(|x| x[d]).collect();
        Way {
            past: self.past.map(|step| step.map(|x| x[d])),
            state: self.state.iter().map(of).collect(),
            draw: self.draws[d].clone(),
        }
    }

    /// The next step of each.
    fn step(&mut self, net: &Performer, score: &Score) {
        let (t, keys) = (self.next, &score.keys);
        self.mix(net, score);
        let about = &keys[t.saturating_sub(ABOUT)..(t + ABOUT + 1).min(keys.len())];
        let low = about.iter().copied().fold(f32::INFINITY, f32::min) - FAR;
        let high = about.iter().copied().fold(-f32::INFINITY, f32::max) + FAR;
        let bounds = [(low, high), (FLOOR, 12.0), (-25.0, 25.0)];
        let mut next = self.past[0];
        for d in 0..LANES {
            let step = self.pick(d);
            let [key, level, bright] = from_fn(|c| {
                let (low, high) = bounds[c];
                next[c][d] = (next[c][d] + step[c] * MOVES[c]).clamp(low, high);
                next[c][d]
            });
            self.draws[d].push(Moment { key, level, bright });
        }
        self.past = [next, self.past[0], self.past[1]];
        self.next += 1;
    }

    /// The mixture for the next step, from the three before.
    fn mix(&mut self, net: &Performer, score: &Score) {
        let (row, past) = (net.shape.score(), &self.past);
        let key = score.keys[self.next];
        let told = &score.rows[self.next * row..][..row];
        let Reach { own, straight, .. } = net.shape.reach;
        let own = own as f32;
        let mut heard = [[0.0; LANES]; HEARD];
        for d in 0..LANES {
            let of = |k: usize, c: usize| past[k][c][d];
            let off = (of(0, 0) - key).clamp(-own, own);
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
            heard[0][d] = off;
        }
        self.known.clear();
        self.known.extend(told.iter().chain(&score.place));
        net.enter.shared(&self.known, &mut self.begin);
        self.x[0] = heard[0];
        let x = &mut self.x[1..];
        net.enter.run(&self.begin, &heard, x);
        x.iter_mut().flatten().for_each(|x| *x = tanh(*x));
        for (gates, state) in net.layers.iter().zip(&mut self.state) {
            gates.step(x, state, &mut self.gates);
            x.copy_from_slice(state);
        }
        net.leave.shared(told, &mut self.end);
        let x = &self.x[usize::from(!straight)..];
        net.leave.run(&self.end, x, &mut self.out);
    }

    /// A move of draw `d`, from one curve of the mixture.
    fn pick(&mut self, d: usize) -> [f32; 3] {
        let chance = &mut self.chance[d];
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

/// How far the notes' middles lie off beyond `stray`, summed over them, semitones; without end where
/// one is no number.
fn astray(notes: &[Note], draw: &[Moment], stray: f32) -> f32 {
    let far = |note: &Note| {
        let far = off(note, draw, time).unwrap_or(0.0).abs();
        if far.is_nan() {
            f32::INFINITY
        } else {
            (far - stray).max(0.0)
        }
    };
    notes.iter().fold(0.0, |sum, note| sum + far(note))
}

/// How far the notes' loudness lies off what a performer was told, summed over them, as semitones; without
/// end where one is no number.
fn unlike(notes: &[Note], draw: &[Moment]) -> f32 {
    let step = |t: f32| ((t * 100.0 / STEP as f32).max(0.0) as usize).min(draw.len());
    let far = |note: &Note| {
        let from = step(note.on);
        let to = step(note.off).max(from + 2).min(draw.len());
        let level: Vec<f32> = draw[from..to].iter().map(|x| x.level).collect();
        let far = (loudness(&level) - LAID).abs() - FREE;
        let far = far.max(0.0) + (course_of(&level) - GOES).max(0.0);
        if far.is_nan() { f32::INFINITY } else { far }
    };
    notes.iter().map(far).sum::<f32>() / WORTH
}

/// What the notes count for that hardly sound, an octave each, in a draw that departs from real dynamics: a pitch
/// nobody hears would else be as true as any.
fn unheard(notes: &[Note], draw: &[Moment]) -> f32 {
    12.0 * notes.iter().filter(|note| is_silent(note, draw)).count() as f32
}

/// Whether a note hardly sounds. How loud one is shows past its first fifth, where the note before may still sound.
fn is_silent(note: &Note, draw: &[Moment]) -> bool {
    let steps = among(draw, time, note.on + 0.2 * (note.off - note.on), note.off);
    !steps.is_empty() && steps.iter().all(|x| x.level < SOFTEST)
}

/// How many of the longer notes lie over a semitone off or hardly sound.
fn wrong(notes: &[Note], draw: &[Moment]) -> usize {
    let far =
        |note: &Note| off(note, draw, time).is_some_and(|off| off.is_nan() || off.abs() > 1.0);
    let wrong = |note: &&Note| note.off - note.on >= LONG && (far(note) || is_silent(note, draw));
    notes.iter().filter(wrong).count()
}

/// How loud a note is, `level` its steps: the upper quarter of its tenths of a second, a brief one's
/// loudest.
fn loudness(level: &[f32]) -> f32 {
    let power = |x: &f32| exp(x * (core::f32::consts::LN_10 / 10.0));
    let tenth = level.windows(level.len().clamp(1, 5));
    let mut tenths: Vec<f32> = tenth
        .map(|x| 10.0 * libm::log10f(x.iter().map(power).sum::<f32>() / x.len() as f32))
        .collect();
    tenths.sort_by(f32::total_cmp);
    let Some(last) = tenths.len().checked_sub(1) else {
        return LAID;
    };
    let share = if level.len() > 15 { 0.75 } else { 1.0 };
    let at = share * last as f32;
    let (low, high) = (tenths[at as usize], tenths[(at as usize + 1).min(last)]);
    low + (high - low) * (at - at as usize as f32)
}

/// dB between the loudest and the softest place of a long note's slow course; 0 of one under a second.
fn course_of(level: &[f32]) -> f32 {
    const WIDE: usize = 21;
    if level.len() < 50 {
        return 0.0;
    }
    let slow = |x: &[f32]| -> f32 {
        let weigh = |(k, x): (usize, &f32)| {
            let (_, cos) = sin_cos((k + 1) as f32 / (WIDE + 1) as f32);
            x * (1.0 - cos) / (WIDE + 1) as f32
        };
        x.iter().enumerate().map(weigh).sum()
    };
    let inner = level[5..level.len() - 5].windows(WIDE).map(slow);
    let (low, high) = inner.fold((f32::INFINITY, -f32::INFINITY), |(low, high), x| {
        (low.min(x), high.max(x))
    });
    high - low
}

/// How many semitones the middle of a note lies off its key, `time` telling when each moment is.
/// `None` where it was not sung.
fn off(note: &Note, sung: &[Moment], time: fn(usize) -> f32) -> Option<f32> {
    let at = |share: f32| note.on + share * (note.off - note.on);
    let keys = among(sung, time, at(0.35), at(0.8)).iter().map(|x| x.key);
    (keys.len() > 0).then(|| middle(keys.collect()) - note.key)
}

/// The moments from `a` to `b` seconds, one at the least; none where `a` is past the end.
fn among(sung: &[Moment], time: fn(usize) -> f32, a: f32, b: f32) -> &[Moment] {
    let from = |t| (0..sung.len()).find(|k| time(*k) >= t);
    let Some(a) = from(a) else {
        return &[];
    };
    &sung[a..from(b).unwrap_or(sung.len()).max(a + 1)]
}

/// Brings a phrase's middle loudness to `loud`, and its brightness to a singer's there. Its shape
/// stays: left to itself the performer sings a short phrase too softly.
fn at_loudness(notes: &[Note], draw: &mut [Moment], loud: f32, brighter: f32) {
    let sung = |s: usize| {
        notes
            .iter()
            .any(|note| (note.on..note.off).contains(&time(s)))
    };
    let of = |what: fn(&Moment) -> f32| {
        let all = draw.iter().enumerate().filter(|(s, _)| sung(*s));
        middle(all.map(|(_, x)| what(x)).collect())
    };
    let level = loud - of(|x| x.level).max(QUIET);
    let bright = brighter * loud - of(|x| x.bright);
    for moment in draw {
        if moment.level > Performer::SILENT {
            moment.level += level;
        }
        moment.bright += bright;
    }
}

/// Lays each note's dynamic under a performer's departures from it, eased over a tenth of a second, and as much
/// brightness as it takes. The lessons' own rule.
fn lay(notes: &[Note], dynamics: &[f32], draw: &mut [Moment], brighter: f32) {
    const EASED: usize = 5;
    let last = draw.len().saturating_sub(1);
    let told = |s: usize| dynamics[note_at(notes, time(s))];
    for (s, moment) in draw.iter_mut().enumerate() {
        let near = (0..EASED).map(|k| told((s + k).saturating_sub(EASED / 2).min(last)));
        let db = near.sum::<f32>() / EASED as f32;
        if moment.level > Performer::SILENT {
            moment.level = (moment.level + db).max(FLOOR);
        }
        moment.bright += brighter * db;
    }
}

/// Lays a course of the loudness on a phrase, and as much brightness as it takes.
fn follow(course: &[[f32; 2]], draw: &mut [Moment], brighter: f32) {
    let (Some(first), Some(last)) = (course.first(), course.last()) else {
        return;
    };
    for (s, moment) in draw.iter_mut().enumerate() {
        let at = time(s);
        let within = course
            .windows(2)
            .find(|two| (two[0][0]..two[1][0]).contains(&at));
        let db = match within {
            Some(&[[from, a], [to, b]]) => a + (b - a) * (at - from) / (to - from),
            _ if at < first[0] => first[1],
            _ => last[1],
        };
        if moment.level > Performer::SILENT {
            moment.level += db;
        }
        moment.bright += brighter * db;
    }
}

/// Leaves `share` of the ripple about a note's slow course. One too short to have any stays.
fn narrow(note: &Note, sung: &mut [Moment], share: f32) {
    let steps = |t: f32| t * 100.0 / STEP as f32;
    let from = libm::ceilf(steps(note.on)).max(0.0) as usize + OWN;
    let to = (steps(note.off).max(0.0) as usize).saturating_sub(1);
    let to = to.min(sung.len());
    if share == 1.0 || to < from + 2 * BELL + 1 {
        return;
    }
    let own = sung[from..to].to_vec();
    let last = own.len() - 1;
    // Past its ends it goes on as it came, turned about them.
    let at = |k: usize| match k.checked_sub(BELL) {
        None => own[0].towards(&own[BELL - k], -1.0),
        Some(k) if k > last => own[last].towards(&own[2 * last - k], -1.0),
        Some(k) => own[k],
    };
    for (t, moment) in sung[from..to].iter_mut().enumerate() {
        let mut slow = Moment {
            key: 0.0,
            level: 0.0,
            bright: 0.0,
        };
        for k in 0..=2 * BELL {
            let (_, cos) = sin_cos((k + 1) as f32 / (2 * BELL + 2) as f32);
            // Together they are 1.
            let weight = (1.0 - cos) / (2 * BELL + 2) as f32;
            let near = at(t + k);
            slow.key += weight * near.key;
            slow.level += weight * near.level;
            slow.bright += weight * near.bright;
        }
        let [begins, ends] = NARROWS;
        let inside = smooth((t as f32 / begins).min((last - t) as f32 / ends));
        *moment = moment.towards(&slow, (1.0 - share) * inside);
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
        reach: Reach {
            leap: 12,
            own: 8,
            straight: false,
        },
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
    const ASKED: Asked<'_> = Asked {
        manner: &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
        loudness: Loudness::Untold,
        vibrato: &[],
        course: &[],
        place: &[0.5, -0.25, 0.75],
        loud: -2.0,
        brighter: 1.06,
        stray: 0.5,
        draws: DRAWS,
    };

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
        let told = told(&NOTES, 1, t, 12.0);
        assert_eq!(sure.len(), TOLD);
        for (k, (told, sure)) in told.iter().zip(&sure).enumerate() {
            assert!((told - sure).abs() < 1e-6, "{k}: {told} for {sure}");
        }
    }

    #[test]
    fn long_notes_and_wide_leaps_tell_no_more_than_their_limits() {
        let note = |on, off, key| Note { on, off, key };
        let notes = [
            note(0.5, 3.0, 60.0),
            note(3.0, 3.5, 79.0),
            note(3.75, 4.0, 62.0),
        ];
        // What the lessons' own code says of them: late in the first note, and after the last.
        let late = [
            0.0, 1.051623, 2.0, 0.4223159, 0.255, 1.086032, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0,
            1.0, 0.5972531, 0.5, 1.0, 0.3333333, 1.0, 0.4175877, 0.25, 1.116049, 2.0, 0.8687955,
            1.255, 0.0,
        ];
        let after = [
            0.1666667, 0.5050424, 0.355, 0.0, 0.0, 0.4175877, 0.25, 1.0, 2.0, 1.0, 0.5972531, 0.5,
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.246287, 2.0, 0.0, 0.0, 1.0,
        ];
        for (now, t, sure) in [(0, 2.745, late), (2, 4.105, after)] {
            for (k, (told, sure)) in told(&notes, now, t, 12.0).iter().zip(&sure).enumerate() {
                assert!((told - sure).abs() < 1e-6, "{t}, {k}: {told} for {sure}");
            }
        }
    }

    #[test]
    fn a_steps_manner_is_its_notes() {
        let manner = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let score = Score::new(&NOTES, STEPS, &manner, ASKED.place, 12.0);
        // Before the first note, in each, in the gap after the second, and after the last.
        let sure = [(2, 1), (10, 1), (30, 3), (40, 3), (45, 5), (72, 5)];
        for (step, first) in sure {
            let row = &score.rows[step * (TOLD + 2)..][..TOLD + 2];
            assert_eq!(row[TOLD..], [first as f32, first as f32 + 1.0], "{step}");
            assert_eq!(row[0], (score.keys[step] - 60.0) / 12.0);
        }
    }

    /// All of a phrase's draws, each by itself.
    fn draws(notes: &[Note], seed: u64) -> Vec<Vec<Moment>> {
        let performer = performer();
        let score = Score::new(notes, STEPS, ASKED.manner, ASKED.place, 12.0);
        let hands = (0..DRAWS).step_by(LANES).flat_map(|k| {
            let mut phrase = performer.begin(notes, 2 * STEPS, &ASKED, seed).unwrap();
            let mut hand = Hand::new(SHAPE, &phrase.begun, phrase.chances.swap_remove(k / LANES));
            (0..STEPS).for_each(|_| hand.step(&performer, &score));
            hand.draws
        });
        hands.collect()
    }

    /// The one of them that a player would pick by `off`.
    fn truest(all: &[Vec<Moment>], off: impl Fn(&Vec<Moment>) -> f32) -> &Vec<Moment> {
        let least = all.iter().map(|draw| wrong(&NOTES, draw)).min();
        let few = (all.iter()).filter(|draw| Some(wrong(&NOTES, draw)) == least);
        few.min_by(|a, b| off(a).total_cmp(&off(b))).unwrap()
    }

    fn distances(notes: &[Note], seed: u64) -> Vec<f32> {
        let far = |draw: &Vec<Moment>| astray(notes, draw, ASKED.stray);
        draws(notes, seed).iter().map(far).collect()
    }

    fn sing(notes: &[Note], asked: &Asked<'_>, seed: u64, steps: usize) -> Vec<Moment> {
        let performer = performer();
        let mut phrase = performer.begin(notes, 2 * STEPS, asked, seed).unwrap();
        assert!(phrase.sung().is_none());
        while phrase.draw(&performer, steps) {}
        phrase.sung().unwrap()
    }

    #[test]
    fn it_keeps_the_truest_of_as_many_draws_as_asked_for() {
        let (all, off) = (draws(&NOTES, 6), distances(&NOTES, 6));
        let truest =
            |count: usize| (0..count).fold(0, |best, k| if off[k] < off[best] { k } else { best });
        assert!(
            truest(DRAWS) >= LANES,
            "the first draws are the truest: no test"
        );
        for count in [1, LANES, DRAWS, 100] {
            let asked = Asked {
                draws: count,
                ..ASKED
            };
            let mut sure = all[truest(count.next_multiple_of(LANES).min(DRAWS))].clone();
            at_loudness(&NOTES, &mut sure, ASKED.loud, ASKED.brighter);
            assert!(
                sing(&NOTES, &asked, 6, usize::MAX) == straight(&sure),
                "of {count}"
            );
        }
    }

    /// The lab's own case: nineteen notes and four made-up draws, so many semitones off in each note, 0.1 where
    /// nothing else is said, and hardly heard in some. In two stretches of three the sum alone would pick another.
    #[test]
    fn a_wrong_note_counts_before_all_that_lies_off() {
        let long = [
            24, 25, 13, 12, 11, 30, 41, 11, 19, 24, 11, 36, 25, 12, 24, 23, 24, 11, 50,
        ];
        let mut end = 10;
        let notes = long.map(|long| {
            end += long;
            let [on, off] = [end - long, end].map(|t| t as f32 / 100.0);
            Note { on, off, key: 60.0 }
        });
        assert_eq!(picks(&notes, 226, EVERY), [[8, 89], [16, 176], [19, 226]]);
        assert_eq!(picks(&notes, 226, usize::MAX), [[19, 226]]);
        assert_eq!(picks(&notes[..8], 97, EVERY), [[8, 97]]);
        type Draw<'a> = (&'a [(usize, f32)], &'a [usize]);
        let draws: [Draw<'_>; 4] = [
            (&[(2, 1.3), (9, 1.2), (16, 0.3), (17, 0.3), (18, 0.3)], &[]),
            (
                &[
                    (0, 0.45),
                    (1, 0.45),
                    (2, 0.45),
                    (3, 0.45),
                    (4, 0.45),
                    (5, 0.45),
                    (10, 3.0),
                    (18, 1.2),
                ],
                &[13],
            ),
            (
                &[
                    (5, 1.6),
                    (8, 0.7),
                    (9, 0.7),
                    (10, 0.7),
                    (11, 0.7),
                    (12, 0.7),
                    (13, 0.7),
                    (14, 0.7),
                    (15, 0.7),
                    (17, 1.5),
                ],
                &[7],
            ),
            (&[(1, -2.0), (12, -1.1), (13, -1.1), (14, -1.1)], &[6, 18]),
        ];
        let made = draws.map(|(off, silent)| -> Vec<Moment> {
            let moment = |s| {
                let n = note_at(&notes, time(s));
                let off = off
                    .iter()
                    .find(|(at, _)| *at == n)
                    .map_or(0.1, |(_, off)| *off);
                Moment {
                    key: 60.0 + off,
                    level: if silent.contains(&n) { -22.0 } else { 0.0 },
                    bright: 0.0,
                }
            };
            (0..226).map(moment).collect()
        });
        let sure = [
            (0..8, 89, [(1, 1.1), (0, 1.5), (1, 13.4), (2, 13.8)]),
            (8..16, 176, [(1, 1.0), (1, 14.8), (0, 4.0), (3, 2.7)]),
            (16..19, 226, [(0, 0.3), (1, 1.0), (0, 1.3), (1, 12.0)]),
        ];
        let performer = performer();
        let asked = Asked {
            loudness: Loudness::Departs(&[0.0; 3]),
            stray: 0.2,
            ..ASKED
        };
        let phrase = performer.begin(&NOTES, 150, &asked, 1).unwrap();
        for (some, until, sure) in sure {
            for (draw, (wrong, sum)) in made.iter().zip(sure) {
                let off = phrase.off(&notes[some.clone()], &draw[..until]);
                assert_eq!(off.0, wrong, "{some:?}");
                assert!((off.1 - sum).abs() < 1e-3, "{some:?}: {off:?} for {sum}");
            }
        }
    }

    /// Of a player's four draws the truest is picked after eight notes, and all go on from it, each by its own chance.
    #[test]
    fn all_draws_of_a_player_go_on_from_the_one_that_was_picked() {
        let note = |k: usize| Note {
            on: 0.125 + 0.25 * k as f32,
            off: 0.375 + 0.25 * k as f32,
            key: 60.0 + [0.0, 7.0, 4.0][k % 3],
        };
        let notes: Vec<Note> = (0..11).map(note).collect();
        let performer = performer();
        let asked = Asked {
            manner: &[1.0, 0.0].repeat(11),
            loudness: Loudness::Departs(&[0.0; 11]),
            draws: LANES,
            ..ASKED
        };
        let begin = |asked: &Asked<'_>| performer.begin(&notes, 300, asked, 6).unwrap();
        let mut phrase = begin(&asked);
        let [_, cut] = phrase.picks[0];
        phrase.draw(&performer, cut - 1);
        // The last step to the cut, by hand.
        let (chances, now) = (phrase.hand.chance.clone(), phrase.hand.next);
        assert_eq!((now, phrase.picked), (cut - 1, 0));
        phrase.hand.step(&performer, &phrase.score);
        let off: Vec<_> = (phrase.hand.draws.iter())
            .map(|draw| phrase.off(&notes[..8], draw))
            .collect();
        let best = (1..LANES).fold(0, |best, d| if off[d] < off[best] { d } else { best });
        assert!(best > 0, "the first is the truest: no test");
        let truest = phrase.hand.way(best);
        let chances = [chances, phrase.hand.chance.clone()];
        assert!(chances[0][0].0 != chances[1][0].0);
        phrase.judge();
        assert!(phrase.sung().is_none(), "not to its end yet");
        for d in 0..LANES {
            let way = phrase.hand.way(d);
            assert!(
                way.past == truest.past && way.state == truest.state && way.draw == truest.draw
            );
            assert_eq!(phrase.hand.chance[d].0, chances[1][d].0);
        }
        phrase.draw(&performer, 1);
        assert!(phrase.hand.draws[0][cut] != phrase.hand.draws[1][cut]);

        // However it is cut up, and with more draws than go side by side.
        let sing = |asked: &Asked<'_>, steps: usize| {
            let mut phrase = begin(asked);
            while phrase.draw(&performer, steps) {}
            assert!(phrase.hand.next == 150 && phrase.picked == 1);
            phrase.sung().unwrap()
        };
        while phrase.draw(&performer, 5) {}
        assert!(phrase.sung().unwrap() == sing(&asked, usize::MAX));
        let more = Asked {
            draws: DRAWS,
            ..asked
        };
        assert!(sing(&more, 7) == sing(&more, usize::MAX) && sing(&more, 7) != sing(&asked, 7));
    }

    /// The lessons' own numbers for a brief note, one of half a second, and a long one.
    #[test]
    fn a_note_is_as_loud_as_its_upper_quarter() {
        let level = |t: usize| (if t % 7 == 3 { 6.0 } else { 2.0 }) - 0.09 * t as f32;
        let level: Vec<f32> = (0..120).map(level).collect();
        let measured = [
            (0..8, 2.948077, 0.0),
            (8..30, 1.670758, 0.0),
            (30..118, -1.961272, 5.131246),
        ];
        for (steps, loud, goes) in measured {
            let note = &level[steps];
            assert!((loudness(note) - loud).abs() < 1e-4, "{}", loudness(note));
            assert!((course_of(note) - goes).abs() < 1e-4, "{}", course_of(note));
        }
    }

    /// One that was told how loud each note is chooses by that too, and stays as loud as it is drawn.
    #[test]
    fn a_marked_phrase_stays_as_it_is_drawn() {
        let all = draws(&NOTES, 6);
        let off = |draw: &Vec<Moment>| astray(&NOTES, draw, ASKED.stray) + unlike(&NOTES, draw);
        let truest = truest(&all, off);
        let pitch = distances(&NOTES, 6);
        let least = pitch.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(astray(&NOTES, truest, ASKED.stray) > least, "no test");
        let marked = Asked {
            loudness: Loudness::Told,
            ..ASKED
        };
        let mut truest = truest.clone();
        for moment in truest.iter_mut() {
            if moment.level > Performer::SILENT {
                moment.level += ASKED.loud;
            }
            moment.bright += ASKED.brighter * ASKED.loud;
        }
        let sung = leaping(&truest);
        assert!(sung != straight(&truest), "no leap: no test");
        assert!(sing(&NOTES, &marked, 6, usize::MAX) == sung);
    }

    /// A note counts that is under -14 dB from its first fifth on, to its end.
    #[test]
    fn a_note_that_is_not_heard_is_no_true_one() {
        let draw = |level: &dyn Fn(f32) -> f32| -> Vec<Moment> {
            let moment = |s| Moment {
                key: 60.0,
                level: level(time(s)),
                bright: 0.0,
            };
            (0..STEPS).map(moment).collect()
        };
        let [first, second, _] = NOTES;
        let begins = first.on + 0.2 * (first.off - first.on);
        assert_eq!(unheard(&NOTES, &draw(&|_| -13.9)), 0.0);
        assert_eq!(unheard(&NOTES, &draw(&|_| -14.1)), 36.0);
        // What the note before leaves in its beginning is not it, and any step after that is.
        let until = |end: f32| move |t: f32| if t < end { 0.0 } else { -20.0 };
        assert_eq!(unheard(&NOTES, &draw(&until(begins))), 36.0);
        assert_eq!(unheard(&NOTES, &draw(&until(begins + 0.021))), 24.0);
        let only = |t: f32| if t < second.off { -20.0 } else { 0.0 };
        assert_eq!(unheard(&NOTES, &draw(&only)), 24.0);
    }

    #[test]
    fn it_is_as_loud_and_as_bright_as_asked() {
        let mut draw = draws(&NOTES, 18).swap_remove(14);
        at_loudness(&NOTES, &mut draw, 4.0, 1.06);
        let on = |s: &usize| NOTES.iter().any(|n| (n.on..n.off).contains(&time(*s)));
        let of = |what: fn(&Moment) -> f32| {
            middle((0..STEPS).filter(on).map(|s| what(&draw[s])).collect())
        };
        assert!((of(|x| x.level) - 4.0).abs() < 1e-5);
        assert!((of(|x| x.bright) - 4.24).abs() < 1e-5);

        // All but a few steps silent: those are not blown up.
        let step = |s| Moment {
            key: 60.0,
            level: if s % 10 == 0 { 0.0 } else { FLOOR },
            bright: 0.0,
        };
        let mut silent: Vec<Moment> = (0..STEPS).map(step).collect();
        at_loudness(&NOTES, &mut silent, 0.0, 1.0);
        assert!(silent.iter().all(|x| x.level <= -QUIET));
    }

    /// The lab's own numbers for five notes at -3, 0, 4, 1.5, and -2.5 dB, the second too short to hold
    /// its loudness. Silence stays silence, and none at all moves no bit.
    #[test]
    fn a_course_is_laid_on_what_sounds() {
        let course = [
            [0.22, -3.0],
            [0.58, -3.0],
            [0.875, 0.0],
            [1.17, 4.0],
            [2.18, 4.0],
            [2.5, 1.5],
            [2.82, -2.5],
            [4.18, -2.5],
        ];
        // The lab has a step's middle 5 ms later.
        let course = course.map(|[at, db]| [at - 0.005, db]);
        let step = |s| Moment {
            key: 60.0,
            level: if s == 31 { FLOOR } else { -4.0 },
            bright: -8.0,
        };
        let plain: Vec<Moment> = (0..223).map(step).collect();
        let mut sung = plain.clone();
        follow(&course, &mut sung, 0.85);
        let measured = [
            (0, -3.0),
            (29, -2.89831),
            (30, -2.69492),
            (100, 4.0),
            (222, -2.5),
        ];
        for (s, db) in measured {
            assert!(
                (sung[s].level + 4.0 - db).abs() < 1e-4,
                "{s}: {:?}",
                sung[s]
            );
            assert!((sung[s].bright + 8.0 - 0.85 * db).abs() < 1e-4, "{s}");
        }
        assert_eq!(sung[31].level, FLOOR);
        assert!(sung[31].bright < -8.0 && sung.iter().all(|x| x.key == 60.0));
        let mut none = plain.clone();
        follow(&[], &mut none, 0.85);
        assert_eq!(none, plain);
    }

    /// A swing about a course that glides from one note to the next: half of it is left where half is
    /// asked for, and no bit moves of the other note, of either's ends, or where all of it is.
    #[test]
    fn a_share_of_the_vibrato_is_left_and_all_else_stays() {
        let note = |on, off, key| Note { on, off, key };
        let notes = [note(0.0, 1.0, 60.0), note(1.0, 3.0, 64.0)];
        let course = |s: usize| 60.0 + 4.0 * smooth((s as f32 - 47.0) / 6.0);
        let sung = |s: usize| {
            let (swing, _) = sin_cos(5.5 * time(s));
            Moment {
                key: course(s) + swing,
                level: 2.0 * swing - 5.0,
                bright: 3.0 * swing - 10.0,
            }
        };
        let whole: Vec<Moment> = (0..150).map(sung).collect();
        let of = |share| {
            let mut sung = whole.clone();
            narrow(&notes[1], &mut sung, share);
            sung
        };
        assert_eq!(of(1.0), whole);
        for share in [0.5, 0.2, 0.0] {
            let less = of(share);
            assert_eq!(less[..53], whole[..53], "{share}");
            assert_eq!(less[149], whole[149]);
            for s in 62..142 {
                let far = |x: &Moment| [x.key - course(s), x.level + 5.0, x.bright + 10.0];
                for (less, whole) in far(&less[s]).iter().zip(far(&whole[s])) {
                    assert!((less - share * whole).abs() < 0.09, "{share}, {s}: {less}");
                }
            }
        }
        // Too short a note has none.
        let mut short = whole.clone();
        narrow(&note(1.0, 1.4, 64.0), &mut short, 0.0);
        assert_eq!(short, whole);
    }

    #[test]
    fn a_phrase_is_narrowed_note_by_note_as_asked() {
        let notes = [
            NOTES[0],
            NOTES[1],
            Note {
                off: 1.475,
                ..NOTES[2]
            },
        ];
        let sing = |vibrato| sing(&notes, &Asked { vibrato, ..ASKED }, 6, usize::MAX);
        let (whole, last) = (sing(&[]), sing(&[1.0, 1.0, 0.0]));
        assert_eq!(whole, sing(&[1.0; 3]));
        assert!(last[..90] == whole[..90] && last != whole);
    }

    #[test]
    fn what_is_no_number_is_refused_and_a_draw_that_is_none_loses() {
        let performer = performer();
        let begin = |notes: &[Note], asked: Asked<'_>| performer.begin(notes, 150, &asked, 1);
        assert!(begin(&NOTES, ASKED).is_some());
        assert!(begin(&[], ASKED).is_none());
        let place = &[0.5, f32::NAN, 0.0];
        assert!(begin(&NOTES, Asked { place, ..ASKED }).is_none());
        for manner in [&[1.0, 0.0][..], &[1.0; 5], &[1.0; 8]] {
            assert!(begin(&NOTES, Asked { manner, ..ASKED }).is_none());
        }
        for vibrato in [&[0.5; 2][..], &[1.0, 0.0, 1.5], &[1.0, f32::NAN, 1.0]] {
            assert!(begin(&NOTES, Asked { vibrato, ..ASKED }).is_none());
        }
        let course = &[[0.1, 0.0], [0.2, f32::NAN]];
        assert!(begin(&NOTES, Asked { course, ..ASKED }).is_none());
        let loud = f32::INFINITY;
        assert!(begin(&NOTES, Asked { loud, ..ASKED }).is_none());
        let key = f32::NAN;
        assert!(begin(&NOTES.map(|note| Note { key, ..note }), ASKED).is_none());

        let none = [Moment {
            key,
            level: 0.0,
            bright: 0.0,
        }; STEPS];
        assert_eq!(astray(&NOTES, &none, 0.5), f32::INFINITY);
        // By weights that overflow no draw is a number; the phrase still ends, as long as asked.
        let broken = Performer::new(SHAPE, &vec![f32::MAX; SHAPE.weights()]).unwrap();
        let mut phrase = broken.begin(&NOTES, 150, &ASKED, 1).unwrap();
        assert!(!phrase.draw(&broken, usize::MAX));
        assert_eq!(phrase.sung().unwrap().len(), 150);
    }

    #[test]
    fn the_same_bits_everywhere_even_where_it_hangs_on_the_last_one() {
        // A step's middle lies on the edge of the first note's: 0.1 s + 0.35 of 0.3 s.
        let mut notes = NOTES;
        (notes[0].on, notes[0].off) = (0.1, 0.4);
        // Of this seed's draws two are equally true but for the last bit or so of a key.
        let close = 23_077;
        let mut off = distances(&notes, close);
        off.sort_by(f32::total_cmp);
        assert!(off[1] - off[0] < 1e-5, "{off:?}");
        let all = |steps| -> Vec<f32> {
            let sung = [1, 2, 3, close].into_iter();
            let sung = sung.flat_map(|seed| sing(&notes, &ASKED, seed, steps));
            sung.flat_map(|x| [x.key, x.level, x.bright]).collect()
        };
        let all_at_once = all(usize::MAX);
        assert!(all(1) == all_at_once && all(7) == all_at_once);
        let hash = hash(&all_at_once);
        assert_eq!(hash, 0x0651_cc1b_474f_46b2, "{hash:#x}");
    }

    /// SHAPE's performer with wider bounds, and its last layer told its distance with weights of `straight` times
    /// some of no meaning.
    fn reaching(straight: f32) -> Performer {
        let reach = Reach {
            leap: 24,
            own: 24,
            straight: true,
        };
        let shape = Shape { reach, ..SHAPE };
        let mut wide = Performer {
            shape,
            ..performer()
        };
        let (told, columns) = (SHAPE.score(), wide.leave.inputs);
        let rows = wide.leave.weights.chunks_exact(columns);
        let own = made_up(PART * SHAPE.parts, 5);
        let rows = rows.zip(own).map(|(row, own)| {
            let (told, nodes) = row.split_at(told);
            [told, &[own * straight], nodes].concat()
        });
        wide.leave.weights = rows.flatten().collect();
        wide.leave.inputs += 1;
        wide
    }

    #[test]
    fn a_wide_reach_counts_where_the_notes_leap_and_the_straight_way_where_it_has_weights() {
        let far = |key| {
            let mut notes = NOTES;
            notes[1].key = key;
            notes
        };
        let sing = |performer: &Performer, notes: &[Note]| {
            let mut phrase = performer.begin(notes, 2 * STEPS, &ASKED, 1).unwrap();
            while phrase.draw(performer, 9) {}
            phrase.sung().unwrap()
        };
        let (plain, wide) = (performer(), reaching(0.0));
        assert!(
            sing(&plain, &far(79.0)) != sing(&wide, &far(79.0)),
            "19 semitones"
        );
        assert!(
            sing(&reaching(0.1), &NOTES) != sing(&wide, &NOTES),
            "straight"
        );
        assert_eq!(told(&far(79.0), 0, 0.3, 24.0)[13], 19.0 / 6.0);
        assert_eq!(told(&far(90.0), 0, 0.3, 24.0)[13], 4.0);
        let sung = sing(&reaching(0.1), &far(79.0));
        let numbers: Vec<f32> = sung
            .iter()
            .flat_map(|x| [x.key, x.level, x.bright])
            .collect();
        let hash = hash(&numbers);
        assert_eq!(hash, 0xc716_75f0_7118_9e8d, "{hash:#x}");
    }

    /// Told real dynamics it draws its departures: they are laid under it where it sounds, and it is chosen by its
    /// pitch alone.
    #[test]
    fn dynamics_are_laid_under_what_departs_from_them() {
        let dynamics = [-7.0, 10.0, 2.0];
        let asked = Asked {
            loudness: Loudness::Departs(&dynamics),
            loud: 0.0,
            ..ASKED
        };
        let all = draws(&NOTES, 6);
        let off = |draw: &Vec<Moment>| astray(&NOTES, draw, ASKED.stray) + unheard(&NOTES, draw);
        let mut sure = truest(&all, off).clone();
        for (s, moment) in sure.iter_mut().enumerate() {
            // Mostly a note's own; the second begins at step 25, the third at 44.
            let db = match s {
                0..23 => -7.0,
                23..27 => -7.0 + 17.0 * (s as f32 - 22.0) / 5.0,
                27..42 => 10.0,
                42..46 => 10.0 - 8.0 * (s as f32 - 41.0) / 5.0,
                _ => 2.0,
            };
            if moment.level > Performer::SILENT {
                moment.level = (moment.level + db).max(FLOOR);
            }
            moment.bright += ASKED.brighter * db;
        }
        let sung = sing(&NOTES, &asked, 6, 9);
        for (k, (sung, sure)) in sung.iter().zip(leaping(&sure)).enumerate() {
            assert_eq!(sung.key, sure.key);
            let far = (sung.level - sure.level)
                .abs()
                .max((sung.bright - sure.bright).abs());
            assert!(far < 1e-4, "{k}: {sung:?} for {sure:?}");
        }
        for wrong in [&dynamics[1..], &[0.0, f32::NAN, 0.0]] {
            let loudness = Loudness::Departs(wrong);
            let asked = Asked { loudness, ..asked };
            assert!(performer().begin(&NOTES, 150, &asked, 1).is_none());
        }
    }
}
