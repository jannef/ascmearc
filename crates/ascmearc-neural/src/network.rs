//! A network of layers in time, a few frames at a step.
//!
//! Each layer mixes, node by node, five frames that lie its reach apart, two of them in the
//! future, then all nodes of the frame, and adds what it made to what it was given. What it needs
//! of the future is waited for, so the answer comes [`Network::ahead`] frames late, and what it
//! needs of the past each voice keeps ([`Hearing`]): nothing is worked twice.

use alloc::vec;
use alloc::vec::Vec;
use core::array::from_fn;
use core::iter::Copied;
use core::slice::Iter;

use crate::curves::{exp, gelu, tanh};

/// The most frames a step takes.
pub const MOST_FRAMES: usize = 128;

/// Frames a layer mixes.
const TAPS: usize = 5;
/// A layer's reach is twice the last one's, and starts again at 1 after so many.
const REACHES: usize = 7;
/// Sums that a frame's own sum is made of, so that it runs in lanes.
const LANES: usize = 16;

/// How large a network is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sizes {
    /// Numbers a frame of controls holds.
    pub inputs: usize,
    /// Numbers a layer hands on for each frame.
    pub nodes: usize,
    /// Layers between the first matrix and the last.
    pub layers: usize,
    /// Numbers a frame of the answer holds.
    pub outputs: usize,
}

impl Sizes {
    /// How many weights such a network has, or the most a `usize` holds where they are more.
    #[must_use]
    pub fn weights(&self) -> usize {
        let (n, wide) = (self.nodes, self.nodes.saturating_mul(2));
        let layer = (n.saturating_mul(TAPS + 3))
            .saturating_add(matrix(n, wide))
            .saturating_add(matrix(wide, n));
        matrix(self.inputs, n)
            .saturating_add(layer.saturating_mul(self.layers))
            .saturating_add(matrix(n, self.outputs))
    }
}

/// How many weights a matrix and its bias have, or the most a `usize` holds.
pub(crate) fn matrix(inputs: usize, outputs: usize) -> usize {
    inputs.saturating_add(1).saturating_mul(outputs)
}

/// A gated recurrent layer's next state, from the sums over what it gets, `a`, and over its last
/// state, `b`: a third each for what to reset, what to keep, and what is new, in this order.
pub(crate) fn gated(a: &mut [f32], b: &[f32], state: &mut [f32]) {
    let nodes = state.len();
    let (gates, news) = a.split_at_mut(2 * nodes);
    let (of_gates, of_news) = b.split_at(2 * nodes);
    for (a, b) in gates.iter_mut().zip(of_gates) {
        *a = 1.0 / (1.0 + exp(-(*a + b)));
    }
    let gates = gates.split_at(nodes);
    let sums = news.iter().zip(of_news);
    for ((state, (a, b)), (reset, keep)) in
        state.iter_mut().zip(sums).zip(gates.0.iter().zip(gates.1))
    {
        *state = (1.0 - keep) * tanh(a + reset * b) + keep * *state;
    }
}

/// A matrix, and what is added after it.
#[derive(Debug)]
pub(crate) struct Matrix {
    inputs: usize,
    outputs: usize,
    /// All that an input adds to the outputs, input by input.
    weights: Vec<f32>,
    bias: Vec<f32>,
}

impl Matrix {
    /// From the weights output by output.
    pub(crate) fn new(inputs: usize, outputs: usize, next: &mut Copied<Iter<f32>>) -> Self {
        let mut weights = vec![0.0; inputs * outputs];
        for output in 0..outputs {
            let column = weights[output..].iter_mut().step_by(outputs);
            column.zip(&mut *next).for_each(|(w, given)| *w = given);
        }
        Self {
            inputs,
            outputs,
            weights,
            bias: next.take(outputs).collect(),
        }
    }

    /// `y`, rows of outputs, from as many rows of inputs. Four inputs at a time go into every row,
    /// so their weights are read from memory once; each output is still one sum in one order.
    pub(crate) fn run(&self, x: &[f32], y: &mut [f32]) {
        const SOME: usize = 4;
        let n = self.outputs;
        for row in y.chunks_exact_mut(n) {
            row.copy_from_slice(&self.bias);
        }
        let mut fours = self.weights.chunks_exact(SOME * n);
        let mut input = 0;
        for four in &mut fours {
            let w: [&[f32]; SOME] = from_fn(|k| &four[k * n..][..n]);
            for (x, y) in x.chunks_exact(self.inputs).zip(y.chunks_exact_mut(n)) {
                let x: [f32; SOME] = from_fn(|k| x[input + k]);
                for (o, y) in y.iter_mut().enumerate() {
                    *y = (0..SOME).fold(*y, |sum, k| sum + x[k] * w[k][o]);
                }
            }
            input += SOME;
        }
        for w in fours.remainder().chunks_exact(n) {
            for (x, y) in x.chunks_exact(self.inputs).zip(y.chunks_exact_mut(n)) {
                y.iter_mut().zip(w).for_each(|(y, w)| *y += x[input] * w);
            }
            input += 1;
        }
    }
}

#[derive(Debug)]
struct Layer {
    reach: usize,
    /// Each node's weight for the earliest frame, then for the next, to the latest.
    taps: Vec<f32>,
    bias: Vec<f32>,
    scale: Vec<f32>,
    shift: Vec<f32>,
    widen: Matrix,
    narrow: Matrix,
}

impl Layer {
    /// Frames it keeps for the next step.
    fn past(&self) -> usize {
        (TAPS - 1) * self.reach
    }

    /// Frames of the future it waits for.
    fn late(&self) -> usize {
        self.past() / 2
    }
}

/// A network's weights, shared by all its voices.
#[derive(Debug)]
pub struct Network {
    sizes: Sizes,
    first: Matrix,
    layers: Vec<Layer>,
    last: Matrix,
}

impl Network {
    /// A network of `sizes` from its weights: `None` where a size is 0 (but for the layers), or
    /// there are not [`Sizes::weights`] of them.
    ///
    /// They stand in the order they are used. A matrix is its weights output by output, then its
    /// bias. A layer is five taps for each node, from the earliest frame to the
    /// latest, their bias, the scale and the shift that follow
    /// its norm, and its two matrices, to twice the nodes and back.
    #[must_use]
    pub fn new(sizes: Sizes, weights: &[f32]) -> Option<Self> {
        let Sizes {
            inputs,
            nodes: n,
            layers,
            outputs,
        } = sizes;
        if [inputs, n, outputs].contains(&0) || weights.len() != sizes.weights() {
            return None;
        }
        let next = &mut weights.iter().copied();
        Some(Self {
            sizes,
            first: Matrix::new(inputs, n, next),
            layers: (0..layers)
                .map(|k| {
                    let taps: Vec<f32> = next.take(TAPS * n).collect();
                    let tap = |t| taps.iter().skip(t).step_by(TAPS).copied();
                    let mut some = || next.take(n).collect();
                    Layer {
                        reach: 1 << (k % REACHES),
                        taps: (0..TAPS).flat_map(tap).collect(),
                        bias: some(),
                        scale: some(),
                        shift: some(),
                        widen: Matrix::new(n, 2 * n, next),
                        narrow: Matrix::new(2 * n, n, next),
                    }
                })
                .collect(),
            last: Matrix::new(n, outputs, next),
        })
    }

    /// How large it is.
    #[must_use]
    pub fn sizes(&self) -> Sizes {
        self.sizes
    }

    /// How many frames of the future an answer waits for.
    #[must_use]
    pub fn ahead(&self) -> usize {
        self.layers.iter().map(Layer::late).sum()
    }
}

/// Room for a step's work: one for each thread, for any voice of the network.
#[derive(Debug)]
pub struct Room {
    x: Vec<f32>,
    y: Vec<f32>,
    wide: Vec<f32>,
}

impl Room {
    /// Room for a step of [`MOST_FRAMES`].
    #[must_use]
    pub fn new(network: &Network) -> Self {
        let floats = |nodes| vec![0.0; MOST_FRAMES * nodes];
        let n = network.sizes.nodes;
        Self {
            x: floats(n),
            y: floats(n),
            wide: floats(2 * n),
        }
    }
}

/// What a layer was given: the frames it still needs, and room for more before they move down.
#[derive(Clone, Debug)]
struct Past {
    frames: Vec<f32>,
    filled: usize,
}

/// One voice's place in its song: all that the network remembers of it.
#[derive(Clone, Debug)]
pub struct Hearing {
    /// Its network's.
    sizes: Sizes,
    pasts: Vec<Past>,
    /// The frame that comes next.
    next: usize,
}

impl Hearing {
    /// Before a song's first frame.
    #[must_use]
    pub fn new(network: &Network) -> Self {
        let past = |layer: &Layer| Past {
            frames: vec![0.0; (layer.past() + MOST_FRAMES) * network.sizes.nodes],
            filled: layer.past(),
        };
        Self {
            sizes: network.sizes,
            pasts: network.layers.iter().map(past).collect(),
            next: 0,
        }
    }

    /// Hears the next frames' `controls`, and answers with as many frames: those
    /// [`Network::ahead`] earlier, so the first answers belong to no frame and mean nothing.
    ///
    /// The song is `song` frames long. After them go on with any controls, until the last answer
    /// is out: outside the song every layer hears silence, as in the lessons.
    ///
    /// # Panics
    ///
    /// When there are more frames than [`MOST_FRAMES`], the two slices hold different numbers of
    /// whole frames, the voice was made for a network of other sizes, or the room for one of fewer
    /// nodes.
    pub fn step(
        &mut self,
        network: &Network,
        song: usize,
        controls: &[f32],
        answer: &mut [f32],
        room: &mut Room,
    ) {
        let Sizes {
            inputs,
            nodes: n,
            outputs,
            ..
        } = network.sizes;
        let frames = controls.len() / inputs;
        assert!(
            (controls.len(), answer.len()) == (frames * inputs, frames * outputs),
            "whole frames, and as many of the answer"
        );
        assert_eq!(
            self.sizes, network.sizes,
            "a voice of a network of these sizes"
        );
        let (x, y) = (&mut room.x[..frames * n], &mut room.y[..frames * n]);
        let wide = &mut room.wide[..frames * 2 * n];
        network.first.run(controls, x);
        let mut late = 0;
        for (layer, past) in network.layers.iter().zip(&mut self.pasts) {
            for (row, at) in x.chunks_exact_mut(n).zip(self.next..) {
                if at < late || at - late >= song {
                    row.fill(0.0);
                }
            }
            let heard = past.hear(layer.past(), n, x);
            for (row, y) in y.chunks_exact_mut(n).enumerate() {
                let frames: [&[f32]; TAPS] =
                    from_fn(|tap| &heard[(row + tap * layer.reach) * n..][..n]);
                let taps: [&[f32]; TAPS] = from_fn(|tap| &layer.taps[tap * n..][..n]);
                for (node, (y, bias)) in y.iter_mut().zip(&layer.bias).enumerate() {
                    *y =
                        (0..TAPS).fold(*bias, |sum, tap| sum + frames[tap][node] * taps[tap][node]);
                }
                norm(y, &layer.scale, &layer.shift);
            }
            layer.widen.run(y, wide);
            wide.iter_mut().for_each(|v| *v = gelu(*v));
            layer.narrow.run(wide, x);
            let given = &heard[layer.late() * n..];
            x.iter_mut().zip(given).for_each(|(x, given)| *x += given);
            late += layer.late();
        }
        network.last.run(x, answer);
        self.next += frames;
    }
}

impl Past {
    /// Takes in rows of `n`, and returns them with the `keep` rows before them.
    fn hear(&mut self, keep: usize, n: usize, rows: &[f32]) -> &[f32] {
        let new = rows.len() / n;
        if self.filled + new > keep + MOST_FRAMES {
            let kept = (self.filled - keep) * n..self.filled * n;
            self.frames.copy_within(kept, 0);
            self.filled = keep;
        }
        self.frames[self.filled * n..][..rows.len()].copy_from_slice(rows);
        self.filled += new;
        &self.frames[(self.filled - new - keep) * n..self.filled * n]
    }
}

/// Takes the frame's mean off, makes its spread 1, and gives each node its own scale and shift.
fn norm(frame: &mut [f32], scale: &[f32], shift: &[f32]) {
    let count = frame.len() as f32;
    let mean = in_lanes(frame, |v| v) / count;
    let spread = in_lanes(frame, |v| (v - mean) * (v - mean)) / count;
    let even = 1.0 / libm::sqrtf(spread + 1e-5);
    for ((v, scale), shift) in frame.iter_mut().zip(scale).zip(shift) {
        *v = (*v - mean) * even * scale + shift;
    }
}

/// The sum of `term` over a frame, in [`LANES`] sums side by side.
#[inline]
fn in_lanes(frame: &[f32], term: impl Fn(f32) -> f32) -> f32 {
    let mut sums = [0.0; LANES];
    let (whole, rest) = frame.as_chunks::<LANES>();
    for some in whole {
        for (sum, v) in sums.iter_mut().zip(some) {
            *sum += term(*v);
        }
    }
    for (sum, v) in sums.iter_mut().zip(rest) {
        *sum += term(*v);
    }
    sums.iter().fold(0.0, |all, sum| all + sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{hash, made_up};

    const SIZES: Sizes = Sizes {
        inputs: 5,
        nodes: 22,
        layers: 8,
        outputs: 7,
    };
    const SONG: usize = 300;

    fn weights() -> Vec<f32> {
        made_up(SIZES.weights(), 1)
            .iter()
            .map(|w| w * 0.3)
            .collect()
    }

    fn network() -> Network {
        Network::new(SIZES, &weights()).unwrap()
    }

    /// What it answers to a song of [`SONG`] frames, `frames` at a step, without the first
    /// answers, which belong to no frame. Another voice sings in the same room between the steps.
    fn sung(network: &Network, frames: usize) -> Vec<f32> {
        let all = SONG + network.ahead();
        let mut controls = made_up(SONG * SIZES.inputs, 2);
        controls.resize(all * SIZES.inputs, 0.7);
        let (mut voice, mut room) = (Hearing::new(network), Room::new(network));
        let mut other = voice.clone();
        let mut answers = Vec::new();
        for some in controls.chunks(frames * SIZES.inputs) {
            let mut answer = vec![0.0; some.len() / SIZES.inputs * SIZES.outputs];
            other.step(
                network,
                SONG,
                &vec![0.4; some.len()],
                &mut answer,
                &mut room,
            );
            voice.step(network, SONG, some, &mut answer, &mut room);
            answers.extend(answer);
        }
        answers.split_off(network.ahead() * SIZES.outputs)
    }

    /// The same answer worked out plainly, in 64 bits: every layer over the whole song at once.
    fn plainly(weights: &[f32]) -> Vec<f64> {
        let mut weights = weights.iter().map(|w| f64::from(*w));
        let mut take = |count: usize| weights.by_ref().take(count).collect::<Vec<f64>>();
        let n = SIZES.nodes;
        let mut matrix = |inputs: usize, outputs: usize| (take(inputs * outputs), take(outputs));
        let times = |(w, bias): &(Vec<f64>, Vec<f64>), x: &[f64]| -> Vec<f64> {
            let row = |(w, b): (&[f64], &f64)| b + w.iter().zip(x).map(|(w, x)| w * x).sum::<f64>();
            w.chunks(x.len()).zip(bias).map(row).collect()
        };
        let first = matrix(SIZES.inputs, n);
        let controls = made_up(SONG * SIZES.inputs, 2);
        let wide: Vec<f64> = controls.iter().map(|c| f64::from(*c)).collect();
        let mut x: Vec<Vec<f64>> = wide
            .chunks(SIZES.inputs)
            .map(|c| times(&first, c))
            .collect();
        for k in 0..SIZES.layers {
            let ((taps, bias), (scale, shift)) = (matrix(TAPS, n), matrix(1, n));
            let (widen, narrow) = (matrix(n, 2 * n), matrix(2 * n, n));
            let reach = 1 << (k % REACHES);
            let mixed = |at: usize| -> Vec<f64> {
                let mut y: Vec<f64> = (0..n)
                    .map(|node| {
                        let tap = |t: usize| {
                            let frame = (at + t * reach).checked_sub(2 * reach);
                            let given = frame.and_then(|f| x.get(f)).map_or(0.0, |f| f[node]);
                            given * taps[node * TAPS + t]
                        };
                        bias[node] + (0..TAPS).map(tap).sum::<f64>()
                    })
                    .collect();
                let mean = y.iter().sum::<f64>() / n as f64;
                let spread = y.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64;
                for (node, v) in y.iter_mut().enumerate() {
                    *v = (*v - mean) / (spread + 1e-5).sqrt() * scale[node] + shift[node];
                }
                let mut wide = times(&widen, &y);
                let share = |v: f64| 0.5 * libm::erfc(-v / core::f64::consts::SQRT_2);
                wide.iter_mut().for_each(|v| *v *= share(*v));
                let made = times(&narrow, &wide);
                made.iter().zip(&x[at]).map(|(a, b)| a + b).collect()
            };
            x = (0..SONG).map(mixed).collect();
        }
        let last = matrix(n, SIZES.outputs);
        x.iter().flat_map(|x| times(&last, x)).collect()
    }

    #[test]
    fn it_answers_what_the_sums_say() {
        let answers = sung(&network(), 8);
        let plain = plainly(&weights());
        assert_eq!(answers.len(), plain.len());
        for (at, (ours, plain)) in answers.iter().zip(&plain).enumerate() {
            assert!(
                (f64::from(*ours) - plain).abs() < 1e-4,
                "{at}: {ours} {plain}"
            );
        }
    }

    #[test]
    fn the_same_bits_everywhere_and_whatever_a_step_takes() {
        for frames in [1, 3, 8, MOST_FRAMES] {
            let hash = hash(&sung(&network(), frames));
            assert_eq!(
                hash, 0x9195_31e7_a95a_4e3c,
                "{frames} frames a step: {hash:#x}"
            );
        }
    }

    #[test]
    #[should_panic(expected = "a voice of a network of these sizes")]
    fn a_voice_of_a_smaller_network_is_refused() {
        let fewer = Sizes { nodes: 20, ..SIZES };
        let fewer = Network::new(fewer, &vec![0.0; fewer.weights()]).unwrap();
        let (network, mut answer) = (network(), [0.0; SIZES.outputs]);
        let mut room = Room::new(&network);
        Hearing::new(&fewer).step(&network, 1, &[0.0; SIZES.inputs], &mut answer, &mut room);
    }

    #[test]
    fn another_number_of_weights_is_no_network() {
        assert!(Network::new(SIZES, &weights()[1..]).is_none());
        let none = Sizes { nodes: 0, ..SIZES };
        assert!(Network::new(none, &vec![0.0; none.weights()]).is_none());
    }
}
