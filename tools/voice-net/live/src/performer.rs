//! The performer (`../curves/net.py`): a breath's pitch, loudness and brightness, 50 steps a second, drawn up to 16 times,
//! and the truest draw chosen as `../curves/breath.py` does. Four draws lie side by side in every sum. One order of sums and
//! chance of our own: the same choice, to the bit, on every machine.

use crate::math::{between, exp, tanh};
use crate::sound::Chance;

/// Draws at most.
pub const DRAWS: usize = 16;
/// Draws at once: as many floats as the least of our machines counts together.
const LANES: usize = 4;
const ROWS: usize = 8;
/// Frames of 10 ms in a step.
const STEP: usize = 2;
const HEARD: usize = 9;
/// Numbers for each Gaussian: its weight, middle, spread, and how the three hang together.
const PART: usize = 10;
const MOVES: [f32; 3] = [0.35, 1.6, 1.5];
/// Semitones past the notes about: no voice goes there.
const FAR: f32 = 5.0;
const FLOOR: f32 = -30.0;
const STRAY: f32 = 0.5;
const BRIGHT: f32 = 0.85;

type Lanes = [f32; LANES];

/// Key, loudness, brightness.
pub type Curve = [f32; 3];

/// A matrix by rows, and what is added after.
struct Linear {
    inputs: usize,
    weight: Vec<f32>,
    bias: Vec<f32>,
}

impl Linear {
    /// The part of every row that the draws share, from the first inputs.
    fn shared(&self, x: &[f32], y: &mut [f32]) {
        for ((y, row), bias) in y
            .iter_mut()
            .zip(self.weight.chunks_exact(self.inputs))
            .zip(&self.bias)
        {
            *y = row.iter().zip(x).fold(*bias, |sum, (w, x)| sum + w * x);
        }
    }

    /// Each row's sum from `begin` on, over the inputs from `first`. `ROWS` rows go together, so that no sum waits for its own
    /// last addition.
    fn run(&self, first: usize, begin: &[f32], x: &[Lanes], y: &mut [Lanes]) {
        for ((y, rows), begin) in y
            .chunks_mut(ROWS)
            .zip(self.weight.chunks(ROWS * self.inputs))
            .zip(begin.chunks(ROWS))
        {
            if y.len() < ROWS {
                for ((y, row), begin) in y.iter_mut().zip(rows.chunks(self.inputs)).zip(begin) {
                    [*y] = sums([&row[first..]], [*begin], x);
                }
            } else {
                let row = |k: usize| &rows[k * self.inputs..][first..self.inputs];
                let begin = std::array::from_fn(|k| begin[k]);
                y.copy_from_slice(&sums::<ROWS>(std::array::from_fn(row), begin, x));
            }
        }
    }
}

#[inline(always)]
fn sums<const N: usize>(rows: [&[f32]; N], begin: [f32; N], x: &[Lanes]) -> [Lanes; N] {
    let rows = rows.map(|r| &r[..x.len()]);
    let mut sums = begin.map(|b| [b; LANES]);
    for (i, x) in x.iter().enumerate() {
        for (sum, row) in sums.iter_mut().zip(rows) {
            let w = row[i];
            for (s, x) in sum.iter_mut().zip(x) {
                *s += w * x;
            }
        }
    }
    sums
}

/// A recurrent layer as PyTorch has it: rows for what to reset, what to keep, and what is new, in this order.
struct Gates {
    into: Linear,
    own: Linear,
}

impl Gates {
    fn step(&self, x: &[Lanes], state: &mut [Lanes], a: &mut [Lanes], b: &mut [Lanes]) {
        self.into.run(0, &self.into.bias, x, a);
        self.own.run(0, &self.own.bias, state, b);
        let n = state.len();
        for k in 0..n {
            for d in 0..LANES {
                let gate = |k: usize| 1.0 / (1.0 + exp(-(a[k][d] + b[k][d])));
                let (reset, keep) = (gate(k), gate(n + k));
                let new = tanh(a[2 * n + k][d] + reset * b[2 * n + k][d]);
                state[k][d] = (1.0 - keep) * new + keep * state[k][d];
            }
        }
    }
}

pub struct Performer {
    enter: Linear,
    layers: Vec<Gates>,
    leave: Linear,
    hidden: usize,
}

/// What is asked of a breath.
pub struct Breath {
    /// From, to (frames of 10 ms), key.
    pub notes: Vec<Curve>,
    /// Who sings, then what the score knows (`knows` in `../curves/phrases.py`), a row a step.
    who: Vec<f32>,
    score: Vec<f32>,
    /// The key of each step's note.
    now: Vec<f32>,
}

/// Floats from a file of `export_performer.py`.
pub struct Reader<'a>(pub &'a [u8]);

impl Reader<'_> {
    pub fn count(&mut self) -> usize {
        let (four, rest) = self.0.split_first_chunk().unwrap();
        self.0 = rest;
        u32::from_le_bytes(*four) as usize
    }

    pub fn floats(&mut self, n: usize) -> Vec<f32> {
        let (now, rest) = self.0.split_at(4 * n);
        self.0 = rest;
        now.as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()
    }
}

impl Performer {
    pub fn read(bytes: &[u8]) -> Self {
        let mut r = Reader(bytes);
        let (known, hidden, layers, outputs) = (r.count(), r.count(), r.count(), r.count());
        let mut linear = |inputs: usize, outputs: usize| Linear {
            inputs,
            weight: r.floats(inputs * outputs),
            bias: r.floats(outputs),
        };
        Self {
            enter: linear(known + HEARD, hidden),
            layers: (0..layers)
                .map(|_| Gates {
                    into: linear(hidden, 3 * hidden),
                    own: linear(hidden, 3 * hidden),
                })
                .collect(),
            // Its inputs in the file are the score's, then the layers'.
            leave: linear(known - 8 + hidden, outputs),
            hidden,
        }
    }

    pub fn count(&self) -> usize {
        let of = |l: &Linear| l.weight.len() + l.bias.len();
        of(&self.enter)
            + of(&self.leave)
            + self
                .layers
                .iter()
                .map(|g| of(&g.into) + of(&g.own))
                .sum::<usize>()
    }
}

/// The draws of one breath on their way.
struct Draws<'a> {
    net: &'a Performer,
    breath: &'a Breath,
    state: Vec<Vec<Lanes>>,
    known: Vec<f32>,
    begin: Vec<f32>,
    end: Vec<f32>,
    x: Vec<Lanes>,
    a: Vec<Lanes>,
    b: Vec<Lanes>,
    out: Vec<Lanes>,
}

impl<'a> Draws<'a> {
    fn new(net: &'a Performer, breath: &'a Breath) -> Self {
        let none = |n: usize| vec![[0.0; LANES]; n];
        let outputs = net.leave.bias.len();
        Self {
            net,
            breath,
            state: net.layers.iter().map(|_| none(net.hidden)).collect(),
            known: vec![],
            begin: vec![0.0; net.hidden],
            end: vec![0.0; outputs],
            x: none(net.hidden),
            a: none(3 * net.hidden),
            b: none(3 * net.hidden),
            out: none(outputs),
        }
    }

    /// The Gaussians of step `t`, from the three steps before, the last first.
    fn step(&mut self, t: usize, past: &[[Lanes; 3]; 3]) {
        let row = self.breath.score.len() / self.breath.now.len();
        let score = &self.breath.score[t * row..][..row];
        let mut heard = [[0.0; LANES]; HEARD];
        for d in 0..LANES {
            let of = |k: usize, c: usize| past[k][c][d];
            let off = between(of(0, 0) - self.breath.now[t], -14.0, 14.0);
            heard[0][d] = off;
            heard[1][d] = tanh(off / 0.7);
            for c in 0..2 {
                heard[2 + c][d] = of(0, c + 1) / 8.0;
                heard[7 + c][d] = (of(0, c) - 2.0 * of(1, c) + of(2, c)) / MOVES[c];
            }
            for c in 0..3 {
                heard[4 + c][d] = (of(0, c) - of(1, c)) / MOVES[c];
            }
            heard
                .iter_mut()
                .for_each(|h| h[d] = between(h[d], -8.0, 8.0));
        }
        self.known.clear();
        self.known.extend_from_slice(score);
        self.known.extend_from_slice(&self.breath.who);
        self.net.enter.shared(&self.known, &mut self.begin);
        self.net
            .enter
            .run(self.known.len(), &self.begin, &heard, &mut self.x);
        self.x.iter_mut().flatten().for_each(|x| *x = tanh(*x));
        for (gates, state) in self.net.layers.iter().zip(&mut self.state) {
            gates.step(&self.x, state, &mut self.a, &mut self.b);
            self.x.copy_from_slice(state);
        }
        self.net.leave.shared(score, &mut self.end);
        self.net.leave.run(row, &self.end, &self.x, &mut self.out);
    }

    /// A move of draw `d` from its Gaussians.
    fn draw(&self, d: usize, chance: &mut Chance) -> Curve {
        let parts = self.out.len() / PART;
        let at = |k: usize, n: usize| self.out[k * PART + n][d];
        let top = (0..parts).fold(f32::MIN, |m, k| if at(k, 0) > m { at(k, 0) } else { m });
        let sum = (0..parts).fold(0.0, |s, k| s + exp(at(k, 0) - top));
        let mut left = chance.even() * sum;
        let mut k = 0;
        while k + 1 < parts {
            left -= exp(at(k, 0) - top);
            if left < 0.0 {
                break;
            }
            k += 1;
        }
        let z = [0, 1, 2].map(|c| chance.normal() * exp(between(at(k, 4 + c), -6.0, 4.0)));
        let second = z[1] - at(k, 7) * z[0];
        let third = z[2] - at(k, 8) * z[0] - at(k, 9) * second;
        [at(k, 1) + z[0], at(k, 2) + second, at(k, 3) + third]
    }
}

fn middle(mut x: Vec<f32>) -> f32 {
    x.sort_by(f32::total_cmp);
    let n = x.len();
    if n % 2 == 1 {
        x[n / 2]
    } else {
        (x[n / 2 - 1] + x[n / 2]) / 2.0
    }
}

/// The time of a step's middle, in frames.
fn time(step: usize) -> f32 {
    (step * STEP) as f32 + (STEP as f32 - 1.0) / 2.0
}

impl Breath {
    pub fn read(r: &mut Reader) -> Self {
        let (notes, steps, known, who) = (r.count(), r.count(), r.count(), r.count());
        Self {
            notes: r.floats(3 * notes).as_chunks::<3>().0.to_vec(),
            who: r.floats(who),
            score: r.floats(steps * known),
            now: r.floats(steps),
        }
    }

    pub fn steps(&self) -> usize {
        self.now.len()
    }

    /// The truest of up to `DRAWS` draws, the first if several are, at `loud` dB; how far off its notes lie past what is
    /// free; and how many were drawn. Once nothing is astray no later draw could win, so none is made.
    pub fn sing(&self, net: &Performer, seed: u64, loud: f32) -> (Vec<Curve>, f32, usize) {
        let mut best = (vec![], f32::MAX, 0);
        for first in (0..DRAWS).step_by(LANES) {
            best.2 += LANES;
            for x in self.some(net, seed.wrapping_mul(DRAWS as u64) + first as u64) {
                let off = self.stray(&x);
                if off < best.1 {
                    (best.0, best.1) = (x, off);
                }
            }
            if best.1 == 0.0 {
                break;
            }
        }
        self.at_loudness(&mut best.0, loud);
        best
    }

    /// `LANES` draws, their chance from `seed` on.
    fn some(&self, net: &Performer, seed: u64) -> Vec<Vec<Curve>> {
        let n = self.steps();
        let mut chance: [Chance; LANES] = std::array::from_fn(|d| {
            Chance::new((seed + d as u64).wrapping_mul(0x9e6c_63d0_876a_68ed))
        });
        let mut draws = Draws::new(net, self);
        let first = [[self.now[0]; LANES], [FLOOR; LANES], [0.0; LANES]];
        let mut past = [first; 3];
        let mut all = vec![vec![[0.0f32; 3]; n]; LANES];
        for t in 0..n {
            let about = &self.now[t.saturating_sub(25)..(t + 26).min(n)];
            let low = about
                .iter()
                .fold(f32::MAX, |m, x| if *x < m { *x } else { m })
                - FAR;
            let high = about
                .iter()
                .fold(f32::MIN, |m, x| if *x > m { *x } else { m })
                + FAR;
            draws.step(t, &past);
            let mut next = past[0];
            for d in 0..LANES {
                let step = draws.draw(d, &mut chance[d]);
                for (c, (low, high)) in [(low, high), (FLOOR, 12.0), (-25.0, 25.0)]
                    .into_iter()
                    .enumerate()
                {
                    next[c][d] = between(next[c][d] + step[c] * MOVES[c], low, high);
                    all[d][t][c] = next[c][d];
                }
            }
            past = [next, past[0], past[1]];
        }
        all
    }

    /// How far the notes' middles lie off beyond `STRAY`, summed over them, semitones.
    fn stray(&self, x: &[Curve]) -> f32 {
        self.notes.iter().fold(0.0, |sum, note| {
            let far = Self::off(note, x) - STRAY;
            sum + if far > 0.0 { far } else { 0.0 }
        })
    }

    /// How far a note's middle lies off its key, semitones.
    pub fn off([on, off, key]: &Curve, x: &[Curve]) -> f32 {
        let from = |t: f32| (0..x.len()).find(|s| time(*s) >= t).unwrap_or(x.len());
        let a = from(on + 0.35 * (off - on)).min(x.len() - 1);
        let b = from(on + 0.8 * (off - on)).max(a + 1);
        (middle(x[a..b].iter().map(|x| x[0]).collect()) - key).abs()
    }

    fn at_loudness(&self, x: &mut [Curve], loud: f32) {
        let sung = |s: usize| self.notes.iter().any(|n| time(s) >= n[0] && time(s) < n[1]);
        let of = |c: usize| {
            middle(
                (x.iter().enumerate().filter(|(s, _)| sung(*s)))
                    .map(|(_, x)| x[c])
                    .collect(),
            )
        };
        let (level, bright) = (loud - of(1), BRIGHT * loud - of(2));
        for x in x {
            x[1] += if x[1] > FLOOR + 1.0 { level } else { 0.0 };
            x[2] += bright;
        }
    }

    /// The largest difference of the Gaussians' numbers from PyTorch's, on curves both are given.
    pub fn prove(&self, net: &Performer, curves: &[Curve], theirs: &[f32]) -> f32 {
        let mut draws = Draws::new(net, self);
        let at = |t: usize| curves[t].map(|x| [x; LANES]);
        let mut worst = 0.0f32;
        for (t, theirs) in theirs.chunks_exact(net.leave.bias.len()).enumerate() {
            draws.step(t, &[at(t + 2), at(t + 1), at(t)]);
            for (a, b) in draws.out.iter().zip(theirs) {
                worst = worst.max((a[0] - b).abs());
            }
        }
        worst
    }
}
