//! The voice network (`Reach` in `../singer/hybrid.py`), a few frames at a time. What a frame needs from the
//! future is waited for: `Hearing` keeps each layer's past, and the answer comes `Weights::ahead` frames late.
//!
//! Every output is one sum in one order, whatever the machine's lanes: without `fused`, the same bits everywhere.

use crate::lanes::{self, ROWS, WIDE};
use crate::math::gelu;

/// Frames a block. Two or four at a time share a pass over the weights.
pub const BLOCK: usize = 8;
const LANES: usize = 16;
const PARTS: usize = LANES / WIDE;

#[inline(always)]
fn add_product(sum: f32, a: f32, b: f32) -> f32 {
    if cfg!(feature = "fused") {
        a.mul_add(b, sum)
    } else {
        sum + a * b
    }
}

/// A matrix, its outputs in strips of 16 side by side, and what is added after.
pub struct Linear {
    inputs: usize,
    outputs: usize,
    strips: Vec<f32>,
    bias: Vec<f32>,
    whole: Option<Whole>,
}

/// The same matrix in whole numbers of 12 bits, two inputs of a strip side by side (`lanes::place`), and what a one of
/// each output is worth. 288 products of 12 bits by 12 fit an `i32`, so that the order of the sums is free.
struct Whole {
    strips: Vec<i16>,
    worth: Vec<f32>,
}

const MOST: f32 = 2047.0;

impl Linear {
    /// From rows of outputs, as PyTorch keeps them.
    pub fn new(inputs: usize, outputs: usize, weight: &[f32], bias: &[f32]) -> Self {
        let wide = outputs.div_ceil(LANES);
        let mut strips = vec![0.0; wide * LANES * inputs];
        for o in 0..outputs {
            for i in 0..inputs {
                strips[(o / LANES) * LANES * inputs + i * LANES + o % LANES] =
                    weight[o * inputs + i];
            }
        }
        let mut bias = bias.to_vec();
        bias.resize(wide * LANES, 0.0);
        Self {
            inputs,
            outputs,
            strips,
            bias,
            whole: None,
        }
    }

    fn make_whole(&mut self) {
        let (n, wide) = (self.inputs, self.outputs.div_ceil(LANES));
        assert!(n <= 288, "the sums would run over");
        let mut strips = vec![0; wide * n.div_ceil(2) * 2 * LANES];
        let mut worth = vec![0.0; wide * LANES];
        for (o, worth) in worth.iter_mut().enumerate() {
            let at = |i: usize| self.strips[(o / LANES) * LANES * n + i * LANES + o % LANES];
            let top = (0..n).fold(1e-20f32, |m, i| m.max(at(i).abs()));
            *worth = top / MOST;
            for i in 0..n {
                strips[(o / LANES) * LANES * n.div_ceil(2) * 2
                    + (i / 2) * 2 * LANES
                    + lanes::place(o % LANES, i % 2)] = (at(i) / top * MOST).round() as i16;
            }
        }
        self.whole = Some(Whole { strips, worth });
    }

    fn run_whole(&self, whole: &Whole, x: &[f32], y: &mut [f32], room: &mut Vec<i16>) {
        let pairs = self.inputs.div_ceil(2);
        room.clear();
        let mut ones = [0.0f32; 128];
        for (row, one) in x.chunks_exact(self.inputs).zip(&mut ones) {
            let top = largest(row);
            *one = top / MOST;
            let scale = MOST / top;
            // Added to so large a number, a float keeps its nearest whole.
            let near = |v: &f32| ((v * scale + 12_582_912.0).to_bits() as i32 - 0x4b40_0000) as i16;
            room.extend(row.iter().map(near));
            room.resize(room.len().next_multiple_of(2 * pairs), 0);
        }
        for (s, strip) in whole.strips.chunks_exact(pairs * 2 * LANES).enumerate() {
            let at = s * LANES;
            let wide = LANES.min(self.outputs - at);
            let rows = room.chunks_exact(2 * pairs * ROWS);
            for ((rows, out), ones) in rows
                .zip(y.chunks_exact_mut(ROWS * self.outputs))
                .zip(ones.as_chunks::<ROWS>().0)
            {
                let sums = lanes::whole_sums(strip, rows);
                for ((row, sum), one) in out.chunks_exact_mut(self.outputs).zip(&sums).zip(ones) {
                    for l in 0..wide {
                        row[at + l] =
                            sum[l] as f32 * (whole.worth[at + l] * one) + self.bias[at + l];
                    }
                }
            }
        }
    }

    /// `x` holds rows of `inputs`, `y` as many of `outputs`: a multiple of ROWS.
    fn run(&self, x: &[f32], y: &mut [f32], room: &mut Vec<i16>) {
        if let Some(whole) = &self.whole {
            return self.run_whole(whole, x, y, room);
        }
        let n = self.inputs;
        // A strip at a time, so that it is read from memory once for all the rows.
        for (s, strip) in self.strips.chunks_exact(n * LANES).enumerate() {
            for (rows, out) in x
                .chunks_exact(ROWS * n)
                .zip(y.chunks_exact_mut(ROWS * self.outputs))
            {
                let bias = &self.bias[s * LANES..][..LANES].as_chunks::<WIDE>().0;
                let mut sums: [[lanes::V; PARTS]; ROWS] =
                    [core::array::from_fn(|p| lanes::load(&bias[p])); ROWS];
                for (i, w) in strip.as_chunks::<LANES>().0.iter().enumerate() {
                    let w: [lanes::V; PARTS] =
                        core::array::from_fn(|p| lanes::load(&w.as_chunks::<WIDE>().0[p]));
                    for (r, sums) in sums.iter_mut().enumerate() {
                        // SAFETY: `rows` holds ROWS rows of n, and i < n as a strip holds n times LANES.
                        let a = lanes::all(unsafe { *rows.get_unchecked(r * n + i) });
                        for (sum, w) in sums.iter_mut().zip(w) {
                            *sum = lanes::add_product(*sum, a, w);
                        }
                    }
                }
                let at = s * LANES;
                let wide = LANES.min(self.outputs - at);
                for (row, sum) in out.chunks_exact_mut(self.outputs).zip(&sums) {
                    let mut all = [0.0f32; LANES];
                    all.as_chunks_mut::<WIDE>()
                        .0
                        .iter_mut()
                        .zip(sum)
                        .for_each(|(a, v)| lanes::store(*v, a));
                    row[at..at + wide].copy_from_slice(&all[..wide]);
                }
            }
        }
    }

    /// As if kept in `bits` bits a weight, each output with a scale of its own.
    fn round(&mut self, bits: u32) {
        let most = ((1u32 << (bits - 1)) - 1) as f32;
        for strip in self.strips.chunks_exact_mut(self.inputs * LANES) {
            for l in 0..LANES {
                let top = strip
                    .iter()
                    .skip(l)
                    .step_by(LANES)
                    .fold(0.0f32, |m, w| m.max(w.abs()))
                    .max(1e-20);
                strip
                    .iter_mut()
                    .skip(l)
                    .step_by(LANES)
                    .for_each(|w| *w = (*w / top * most).round() / most * top);
            }
        }
    }
}

fn largest(row: &[f32]) -> f32 {
    let mut lanes = [1e-20f32; LANES];
    let (whole, rest) = row.as_chunks::<LANES>();
    let larger = |m: f32, v: f32| if v.abs() > m { v.abs() } else { m };
    for c in whole {
        for l in 0..LANES {
            lanes[l] = larger(lanes[l], c[l]);
        }
    }
    (lanes.iter().chain(rest)).fold(0.0, |m, v| larger(m, *v))
}

struct Layer {
    /// Five taps for each node, one after the other.
    near: Vec<f32>,
    bias: Vec<f32>,
    scale: Vec<f32>,
    shift: Vec<f32>,
    wide: Linear,
    narrow: Linear,
    reach: usize,
}

pub struct Weights {
    pub inputs: usize,
    pub nodes: usize,
    pub outputs: usize,
    into: Linear,
    layers: Vec<Layer>,
    out: Linear,
}

/// Little-endian numbers, one after the other.
pub struct Reader<'a>(pub &'a [u8]);

impl Reader<'_> {
    pub fn whole(&mut self) -> usize {
        let (head, rest) = self
            .0
            .split_first_chunk::<4>()
            .expect("the file is cut short");
        self.0 = rest;
        u32::from_le_bytes(*head) as usize
    }

    pub fn floats(&mut self, count: usize) -> Vec<f32> {
        let (head, rest) = self.0.split_at(4 * count);
        self.0 = rest;
        head.as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()
    }
}

impl Weights {
    pub fn read(bytes: &[u8]) -> Self {
        let mut r = Reader(bytes);
        let [inputs, nodes, depth, outputs] = core::array::from_fn(|_| r.whole());
        let made = Self::build([inputs, nodes, depth, outputs], |n| r.floats(n));
        assert!(r.0.is_empty(), "the file holds more than the network");
        made
    }

    /// A network of another size with weights of no meaning, to be timed.
    pub fn made_up(inputs: usize, nodes: usize, depth: usize, outputs: usize) -> Self {
        let mut chance = crate::sound::Chance::new(1);
        let spread = 0.3 / (nodes as f32).sqrt();
        Self::build([inputs, nodes, depth, outputs], |n| {
            (0..n).map(|_| chance.normal() * spread).collect()
        })
    }

    fn build(
        [inputs, nodes, depth, outputs]: [usize; 4],
        mut next: impl FnMut(usize) -> Vec<f32>,
    ) -> Self {
        let linear = |next: &mut dyn FnMut(usize) -> Vec<f32>, i: usize, o: usize| {
            let weight = next(i * o);
            Linear::new(i, o, &weight, &next(o))
        };
        let into = linear(&mut next, inputs, nodes);
        let layers = (0..depth)
            .map(|k| {
                let taps = next(5 * nodes);
                Layer {
                    near: (0..5)
                        .flat_map(|t| taps.iter().skip(t).step_by(5).copied().collect::<Vec<_>>())
                        .collect(),
                    bias: next(nodes),
                    scale: next(nodes),
                    shift: next(nodes),
                    wide: linear(&mut next, nodes, 2 * nodes),
                    narrow: linear(&mut next, 2 * nodes, nodes),
                    reach: 1 << (k % 7),
                }
            })
            .collect();
        Self {
            inputs,
            nodes,
            outputs,
            into,
            layers,
            out: linear(&mut next, nodes, outputs),
        }
    }

    /// How many frames of the future an answer needs.
    pub fn ahead(&self) -> usize {
        self.layers.iter().map(|l| 2 * l.reach).sum()
    }

    pub fn count(&self) -> usize {
        let linear = |l: &Linear| (l.inputs + 1) * l.outputs;
        linear(&self.into)
            + linear(&self.out)
            + self
                .layers
                .iter()
                .map(|l| linear(&l.wide) + linear(&l.narrow) + 8 * self.nodes)
                .sum::<usize>()
    }

    /// The matrices in whole numbers from here on: another sound to the bit, but the same one everywhere.
    pub fn make_whole(&mut self) {
        self.into.make_whole();
        self.out.make_whole();
        for l in &mut self.layers {
            l.wide.make_whole();
            l.narrow.make_whole();
        }
    }

    pub fn round(&mut self, bits: u32) {
        self.into.round(bits);
        self.out.round(bits);
        for l in &mut self.layers {
            l.wide.round(bits);
            l.narrow.round(bits);
        }
    }
}

/// One voice's place in its song: what each layer has heard so far.
pub struct Hearing {
    /// Each layer's inputs: 4 * reach frames of the past, and room for more before they are moved down.
    past: Vec<(Vec<f32>, usize)>,
    /// The frame that comes next.
    next: isize,
}

/// Room to work in, one for each thread.
#[derive(Default)]
pub struct Room {
    x: Vec<f32>,
    y: Vec<f32>,
    wide: Vec<f32>,
    whole: Vec<i16>,
}

/// Frames kept beyond a layer's reach before they are moved down.
const ROOM: usize = 16 * BLOCK;

impl Hearing {
    pub fn new(w: &Weights) -> Self {
        let past = w
            .layers
            .iter()
            .map(|l| (vec![0.0; (4 * l.reach + ROOM) * w.nodes], 4 * l.reach))
            .collect();
        Self { past, next: 0 }
    }

    pub fn bytes(&self) -> usize {
        4 * self.past.iter().map(|p| p.0.len()).sum::<usize>()
    }
}

/// BLOCK frames in for each voice, and BLOCK out: those `ahead` earlier. Several voices share the passes over the weights,
/// and each gets the bits it would get alone. `ends`: how many frames each song has; before the first and after the last one
/// the network heard zeros in its lessons, and so here.
pub fn step(
    w: &Weights,
    voices: &mut [&mut Hearing],
    ends: &[usize],
    controls: &[f32],
    out: &mut [f32],
    room: &mut Room,
) {
    let n = w.nodes;
    let Room { x, y, wide, whole } = room;
    x.resize(voices.len() * BLOCK * n, 0.0);
    y.resize(voices.len() * BLOCK * n, 0.0);
    wide.resize(voices.len() * BLOCK * 2 * n, 0.0);
    w.into.run(controls, x, whole);
    let mut late = 0;
    for (k, layer) in w.layers.iter().enumerate() {
        let long = 4 * layer.reach;
        for (((voice, end), x), y) in (voices.iter_mut().zip(ends))
            .zip(x.chunks_exact_mut(BLOCK * n))
            .zip(y.chunks_exact_mut(BLOCK * n))
        {
            for (row, t) in x.chunks_exact_mut(n).zip(voice.next - late..) {
                if t < 0 || t >= *end as isize {
                    row.fill(0.0);
                }
            }
            let (past, filled) = &mut voice.past[k];
            if *filled + BLOCK > long + ROOM {
                past.copy_within((*filled - long) * n..*filled * n, 0);
                *filled = long;
            }
            past[*filled * n..][..BLOCK * n].copy_from_slice(x);
            let from = *filled - long;
            *filled += BLOCK;
            for (row, y) in y.chunks_exact_mut(n).enumerate() {
                let tap = |k: usize| &past[(from + row + k * layer.reach) * n..][..n];
                let t: [&[f32]; 5] = core::array::from_fn(tap);
                let c: [&[f32]; 5] = core::array::from_fn(|k| &layer.near[k * n..][..n]);
                let bias = &layer.bias[..n];
                let y = &mut y[..n];
                for i in 0..n {
                    let mut s = bias[i];
                    for k in 0..5 {
                        s = add_product(s, t[k][i], c[k][i]);
                    }
                    y[i] = s;
                }
                even(y, &layer.scale, &layer.shift);
            }
        }
        layer.wide.run(y, wide, whole);
        wide.iter_mut().for_each(|v| *v = gelu(*v));
        layer.narrow.run(wide, x, whole);
        for (voice, x) in voices.iter().zip(x.chunks_exact_mut(BLOCK * n)) {
            let (past, filled) = &voice.past[k];
            let middle = &past[(filled - BLOCK - 2 * layer.reach) * n..][..BLOCK * n];
            x.iter_mut().zip(middle).for_each(|(x, m)| *x += m);
        }
        late += 2 * layer.reach as isize;
    }
    w.out.run(x, out, whole);
    voices.iter_mut().for_each(|v| v.next += BLOCK as isize);
}

/// A layer norm: the frame's mean taken off and its spread made 1. Summed in 16 lanes, in the same order everywhere.
fn even(y: &mut [f32], scale: &[f32], shift: &[f32]) {
    let sum = |y: &[f32], off: f32, square: bool| {
        let mut lanes = [0.0f32; LANES];
        let (whole, rest) = y.as_chunks::<LANES>();
        for c in whole {
            for l in 0..LANES {
                let d = c[l] - off;
                lanes[l] += if square { d * d } else { d };
            }
        }
        for (l, v) in rest.iter().enumerate() {
            let d = v - off;
            lanes[l] += if square { d * d } else { d };
        }
        lanes.iter().fold(0.0, |a, b| a + b)
    };
    let n = y.len() as f32;
    let mean = sum(y, 0.0, false) / n;
    let turn = 1.0 / (sum(y, mean, true) / n + 1e-5).sqrt();
    for ((v, a), b) in y.iter_mut().zip(scale).zip(shift) {
        *v = (*v - mean) * turn * a + b;
    }
}
