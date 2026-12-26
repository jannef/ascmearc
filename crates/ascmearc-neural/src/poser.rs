//! How a mouth of few numbers stands as it sings: a pulse, six resonances, and three dips, a frame
//! at a time, from what is wished of a voice. A consonant bends these numbers, where the many of a
//! [`crate::Voice`] have no such meaning.
//!
//! The network is two recurrent layers that go through a breath both ways, so a breath is worked
//! out before it is sung ([`Posing`]). The ranges in here are the lessons'.

use alloc::vec;
use alloc::vec::Vec;
use core::array::from_fn;
use core::iter::Copied;
use core::slice::Iter;

use crate::curves::{exp, gelu};
use crate::network::{Matrix, gated, matrix};
use crate::sound::ZERO;
use crate::voice::{KNOWN, Wish, held};

const PEAKS: usize = 6;
const DIPS: usize = 3;
/// What the lessons gave silence as.
const QUIET: f32 = -34.0;
/// dB between a wish's level and that of the first resonance, as the network counts it.
const UNDER: f32 = ZERO + 25.0;

/// Where a number may lie, whether it goes by its logarithm, and where it lies when the network
/// says 0.
struct Range(f32, f32, bool, f32);

/// The pulse's opening, roundness, and tilt, and the low and the high pass; then the breath's
/// strength, middle, width, and puffs, which nobody asks for: a [`crate::Voice`] has its own.
const PULSE: [Range; 9] = [
    Range(0.3, 0.95, false, 0.6),
    Range(-1.0, 2.0, false, 0.3),
    Range(0.05, 36.0, false, 4.0),
    Range(1000.0, 20_000.0, true, 10_000.0),
    Range(20.0, 1000.0, true, 40.0),
    Range(-60.0, 0.0, false, -35.0),
    Range(500.0, 12_000.0, true, 3000.0),
    Range(0.3, 3.0, true, 0.5),
    Range(0.0, 1.0, false, 0.6),
];
/// A resonance's place and width; all but the first have a level, [`LOWER`], after them.
const PEAK: [[Range; 2]; PEAKS] = [
    [
        Range(200.0, 1500.0, true, 700.0),
        Range(30.0, 500.0, true, 150.0),
    ],
    [
        Range(500.0, 3000.0, true, 1250.0),
        Range(30.0, 800.0, true, 200.0),
    ],
    [
        Range(1700.0, 4200.0, true, 2900.0),
        Range(30.0, 1000.0, true, 300.0),
    ],
    [
        Range(2500.0, 5500.0, true, 3900.0),
        Range(30.0, 1000.0, true, 300.0),
    ],
    [
        Range(3500.0, 8000.0, true, 5000.0),
        Range(30.0, 1000.0, true, 400.0),
    ],
    [
        Range(5000.0, 15_000.0, true, 8000.0),
        Range(500.0, 14_000.0, true, 5000.0),
    ],
];
/// Where each resonance's level lies when the network says 0; they go from −80 to 12.
const LOWER: [f32; PEAKS] = [0.0, -6.0, -15.0, -18.0, -25.0, -35.0];
/// Where each dip lies when the network says 0.
const DIP: [f32; DIPS] = [1800.0, 4500.0, 7000.0];
/// Numbers in the network's answer: the ranges' and the gain.
const ANSWERS: usize = PULSE.len() + 3 * PEAKS - 1 + 3 * DIPS + 1;

/// The ranges of an answer, in its order.
fn ranges() -> impl Iterator<Item = Range> {
    let peaks = PEAK.into_iter().zip(LOWER).enumerate();
    let peaks = peaks.flat_map(|(k, (peak, lower))| {
        let level = (k > 0).then_some(Range(-80.0, 12.0, false, lower));
        peak.into_iter().chain(level)
    });
    let dips = DIP.into_iter().flat_map(|hertz| {
        [
            Range(200.0, 12_000.0, true, hertz),
            Range(-24.0, 12.0, false, -1.0),
            Range(0.5, 8.0, true, 2.0),
        ]
    });
    PULSE.into_iter().chain(peaks).chain(dips)
}

/// A range as it is used: its least, how far it goes (by the logarithm, of its logarithm), and
/// what the network's answer is counted from.
#[derive(Clone, Copy, Debug)]
struct Scale {
    least: f32,
    far: f32,
    log: bool,
    from: f32,
}

impl Scale {
    fn new(Range(least, most, log, usual): Range) -> Self {
        let far = |x: f32| {
            if log {
                libm::logf(x / least)
            } else {
                x - least
            }
        };
        let share = far(usual) / far(most);
        Self {
            least,
            far: far(most),
            log,
            from: libm::logf(share / (1.0 - share)),
        }
    }

    /// Within the range whatever is answered: no number is the least.
    fn of(&self, answer: f32) -> f32 {
        let share = 1.0 / (1.0 + exp(-(answer + self.from)));
        let on = self.far * share.max(0.0);
        if self.log {
            self.least * exp(on)
        } else {
            self.least + on
        }
    }
}

impl Pose {
    /// A `share` of the way to another.
    pub(crate) fn towards(&self, other: &Self, share: f32) -> Self {
        let on = |a: f32, b: f32| a + (b - a) * share;
        let peak = |(a, b): (&Peak, &Peak)| Peak {
            hertz: on(a.hertz, b.hertz),
            width: on(a.width, b.width),
            level: on(a.level, b.level),
        };
        let dip = |(a, b): (&Dip, &Dip)| Dip {
            hertz: on(a.hertz, b.hertz),
            gain: on(a.gain, b.gain),
            q: on(a.q, b.q),
        };
        Self {
            hertz: on(self.hertz, other.hertz),
            open: on(self.open, other.open),
            round: on(self.round, other.round),
            tilt: on(self.tilt, other.tilt),
            lowpass: on(self.lowpass, other.lowpass),
            highpass: on(self.highpass, other.highpass),
            gain: on(self.gain, other.gain),
            peaks: from_fn(|k| peak((&self.peaks[k], &other.peaks[k]))),
            dips: from_fn(|k| dip((&self.dips[k], &other.dips[k]))),
        }
    }
}

/// A resonance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Peak {
    /// Where it lies.
    pub hertz: f32,
    /// How wide it is, in Hz.
    pub width: f32,
    /// dB against the first.
    pub level: f32,
}

/// A dip, or a small rise, of the whole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dip {
    /// Where it lies.
    pub hertz: f32,
    /// dB at its middle.
    pub gain: f32,
    /// How narrow it is.
    pub q: f32,
}

/// How the folds and the mouth stand in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// The pitch, as wished.
    pub hertz: f32,
    /// The share of a cycle in which the folds stand open.
    pub open: f32,
    /// How round their pulse is.
    pub round: f32,
    /// dB the pulse has lost at 3 kHz.
    pub tilt: f32,
    /// What lies above so many Hz fades.
    pub lowpass: f32,
    /// What lies under so many Hz fades.
    pub highpass: f32,
    /// dB of the whole.
    pub gain: f32,
    /// The resonances, the lowest first.
    pub peaks: [Peak; PEAKS],
    /// The dips.
    pub dips: [Dip; DIPS],
}

/// A gated recurrent layer that goes one way: rows for what to reset, what to keep, and what is
/// new, in this order.
#[derive(Debug)]
struct Way {
    into: Matrix,
    own: Matrix,
}

impl Way {
    fn new(from: usize, nodes: usize, next: &mut Copied<Iter<f32>>) -> Self {
        Self {
            into: Matrix::new(from, 3 * nodes, next),
            own: Matrix::new(nodes, 3 * nodes, next),
        }
    }

    fn step(&self, x: &[f32], state: &mut [f32], [a, b]: &mut [Vec<f32>; 2]) {
        self.into.run(x, a);
        self.own.run(state, b);
        gated(a, b, state);
    }
}

/// The network's weights, shared by all who sing.
#[derive(Debug)]
pub struct Poser {
    place: usize,
    nodes: usize,
    first: Matrix,
    /// Of each layer the way on and the way back.
    layers: [[Way; 2]; 2],
    last: Matrix,
    scales: Vec<Scale>,
}

/// A breath whose poses are being worked out.
#[derive(Debug)]
pub struct Posing {
    wishes: Vec<Wish>,
    /// What the network gets of a frame: what its wish tells, and always the singer's place.
    known: Vec<f32>,
    nodes: usize,
    /// Steps that are done: in the first round each frame is taken in, in one for each layer and
    /// way it is remembered, in the last it is answered.
    done: usize,
    /// All frames' nodes, as the round's layer gets them and as it leaves them.
    x: Vec<f32>,
    y: Vec<f32>,
    state: Vec<f32>,
    sums: [Vec<f32>; 2],
    poses: Vec<Pose>,
}

const ROUNDS: usize = 6;

impl Poser {
    /// How many weights such a network has: for `place` numbers of the singer's place, and with
    /// `nodes` nodes, half of them for each way. The most a `usize` holds where they are more.
    #[must_use]
    pub fn weights(place: usize, nodes: usize) -> usize {
        let half = nodes / 2;
        let way = |from| {
            let gates = half.saturating_mul(3);
            matrix(from, gates).saturating_add(matrix(half, gates))
        };
        matrix(place.saturating_add(KNOWN), nodes)
            .saturating_add(way(nodes).saturating_mul(4))
            .saturating_add(matrix(nodes, ANSWERS))
    }

    /// From its weights: the layer the inputs enter by, what a wish says and then the place; of
    /// each recurrent layer the way on and the way back, each a matrix from the layer before and
    /// then one from its own last state, with the rows for what to reset, then those for what to
    /// keep, then those for what is new; and the layer the answer leaves by. A matrix is its weights
    /// output by output, then its bias.
    ///
    /// `None` when there are not [`Poser::weights`] of them, or the nodes are none or odd.
    #[must_use]
    pub fn new(place: usize, nodes: usize, weights: &[f32]) -> Option<Self> {
        if nodes == 0 || nodes % 2 == 1 || weights.len() != Self::weights(place, nodes) {
            return None;
        }
        let next = &mut weights.iter().copied();
        Some(Self {
            place,
            nodes,
            first: Matrix::new(KNOWN + place, nodes, next),
            layers: from_fn(|_| from_fn(|_| Way::new(nodes, nodes / 2, next))),
            last: Matrix::new(nodes, ANSWERS, next),
            scales: ranges().map(Scale::new).collect(),
        })
    }

    /// Begins a breath of a singer at `place`, a wish for each frame, and allocates for all of it.
    /// `None` where the place has another length than the network's, or a number of it is not
    /// finite.
    ///
    /// Of a wish count the pitch, the loudness, the brightness, and the vowels: the mouth is told
    /// that the folds sound in every frame, as it stands on its vowels in the rests too. It knows
    /// nothing softer than −34, so a rest, or anything under that, gets the pose and the gain of
    /// −34: whoever makes sound of the poses fades the rests.
    #[must_use]
    pub fn begin(&self, wishes: &[Wish], place: &[f32]) -> Option<Posing> {
        if place.len() != self.place || !place.iter().all(|x| x.is_finite()) {
            return None;
        }
        let held = |wish: &Wish| {
            let wish = wish.held();
            let level = wish.level.max(QUIET);
            Wish {
                level,
                voiced: 1.0,
                ..wish
            }
        };
        let floats = |count| vec![0.0; count];
        Some(Posing {
            wishes: wishes.iter().map(held).collect(),
            known: [&[0.0; KNOWN], place].concat(),
            nodes: self.nodes,
            done: 0,
            x: floats(wishes.len() * self.nodes),
            y: floats(wishes.len() * self.nodes),
            state: floats(self.nodes / 2),
            sums: from_fn(|_| floats(3 * self.nodes / 2)),
            poses: Vec::with_capacity(wishes.len()),
        })
    }

    fn pose(&self, answer: &[f32], wish: &Wish) -> Pose {
        let mut all = self.scales.iter().zip(answer).map(|(s, x)| s.of(*x));
        let mut next = || all.next().unwrap_or(0.0);
        let mut pose = Pose {
            hertz: wish.hertz,
            open: next(),
            round: next(),
            tilt: next(),
            lowpass: next(),
            highpass: next(),
            ..Pose::default()
        };
        let _breath: [f32; 4] = from_fn(|_| next());
        for (k, peak) in pose.peaks.iter_mut().enumerate() {
            (peak.hertz, peak.width) = (next(), next());
            peak.level = if k > 0 { next() } else { 0.0 };
        }
        for dip in &mut pose.dips {
            (dip.hertz, dip.gain, dip.q) = (next(), next(), next());
        }
        pose.gain = wish.level - UNDER + held(10.0 * answer[ANSWERS - 1], -60.0, 60.0);
        pose
    }
}

impl Posing {
    /// Goes on with it for so many steps, six for each frame in all, and says whether there is more
    /// to do. How it is cut up changes nothing. It never belongs on the thread that must not wait:
    /// a step may take a while, and the last round's fill [`Posing::poses`].
    ///
    /// # Panics
    ///
    /// When it was begun by a network of another size.
    pub fn go_on(&mut self, poser: &Poser, steps: usize) -> bool {
        let sizes = (self.known.len() - KNOWN, self.nodes);
        assert_eq!(sizes, (poser.place, poser.nodes), "the network it is of");
        let all = ROUNDS * self.wishes.len();
        for _ in 0..steps.min(all - self.done) {
            self.step(poser);
        }
        self.done < all
    }

    /// The poses that are done, from the first frame on: all come in the last round.
    #[must_use]
    pub fn poses(&self) -> &[Pose] {
        &self.poses
    }

    fn step(&mut self, poser: &Poser) {
        let (frames, n) = (self.wishes.len(), self.nodes);
        let (round, k) = (self.done / frames, self.done % frames);
        self.done += 1;
        let of = |k: usize| k * n..(k + 1) * n;
        match round {
            0 => {
                self.known[..KNOWN].copy_from_slice(&self.wishes[k].known());
                let x = &mut self.x[of(k)];
                poser.first.run(&self.known, x);
                x.iter_mut().for_each(|x| *x = gelu(*x));
            }
            1..5 => {
                let (layer, way) = ((round - 1) / 2, (round - 1) % 2);
                if k == 0 {
                    self.state.fill(0.0);
                }
                let at = if way == 0 { k } else { frames - 1 - k };
                let x = &self.x[of(at)];
                poser.layers[layer][way].step(x, &mut self.state, &mut self.sums);
                let half = n / 2;
                self.y[of(at)][way * half..][..half].copy_from_slice(&self.state);
                if way == 1 && k == frames - 1 {
                    core::mem::swap(&mut self.x, &mut self.y);
                }
            }
            _ => {
                let mut answer = [0.0; ANSWERS];
                poser.last.run(&self.x[of(k)], &mut answer);
                self.poses.push(poser.pose(&answer, &self.wishes[k]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{hash, made_up};

    const PLACE: [f32; 2] = [0.5, -0.25];
    const NODES: usize = 4;

    fn poser() -> Poser {
        Poser::new(2, NODES, &made_up(Poser::weights(2, NODES), 1)).unwrap()
    }

    /// Seven frames that rise, swell, and go from one vowel towards the next.
    fn wishes() -> Vec<Wish> {
        let wish = |k: f32| Wish {
            hertz: 200.0 + 50.0 * k,
            level: 10.0 + 4.0 * k,
            bright: -12.0 + 2.0 * k,
            voiced: 1.0,
            vowels: [1.0 - k / 8.0, k / 8.0, 0.0, 0.0, 0.0],
            life: 1.0,
            breath: 0.0,
        };
        (0..7).map(|k| wish(k as f32)).collect()
    }

    fn posed(poser: &Poser, wishes: &[Wish], steps: usize) -> Vec<Pose> {
        let mut posing = poser.begin(wishes, &PLACE).unwrap();
        while posing.go_on(poser, steps) {}
        posing.poses().to_vec()
    }

    fn numbers(pose: &Pose) -> Vec<f32> {
        let mut all = vec![pose.open, pose.round, pose.tilt];
        all.extend([pose.lowpass, pose.highpass, pose.gain]);
        all.extend(pose.peaks.iter().flat_map(|x| [x.hertz, x.width, x.level]));
        all.extend(pose.dips.iter().flat_map(|x| [x.hertz, x.gain, x.q]));
        all
    }

    #[test]
    fn it_answers_as_the_lessons_own_code() {
        // Of the same weights and wishes, in the third frame and the last.
        let third = [
            0.6143136,
            0.5814059,
            1.93283,
            11804.88,
            67.31107,
            -42.52294,
            370.6436,
            248.7873,
            0.0,
            1156.337,
            122.3389,
            0.9124222,
            3446.737,
            443.5243,
            -47.1395,
            4503.643,
            199.896,
            -7.274826,
            5026.973,
            126.9287,
            -48.59069,
            6479.841,
            2858.777,
            -34.38205,
            3346.477,
            0.8125935,
            2.773368,
            7075.66,
            -6.385399,
            4.752892,
            3995.756,
            0.002950668,
            2.586668,
        ];
        let last = [
            0.5884001, 0.6920652, 2.973023, 12733.39, 53.93016, -27.63216, 365.0536, 203.8748, 0.0,
            1434.019, 147.4765, 5.378647, 3506.075, 472.9272, -46.14386, 4823.548, 279.0968,
            -7.845535, 5303.935, 226.593, -50.95708, 5840.45, 3786.917, -38.34969, 2571.995,
            -2.699469, 2.023578, 9017.923, -11.49628, 3.30312, 6437.191, 0.1149387, 2.009211,
        ];
        let poses = posed(&poser(), &wishes(), usize::MAX);
        assert_eq!(poses.len(), 7);
        for (pose, sure) in [(&poses[2], third), (&poses[6], last)] {
            for (k, (ours, sure)) in numbers(pose).iter().zip(sure).enumerate() {
                let off = (ours - sure).abs() / sure.abs().max(1.0);
                assert!(off < 1e-5, "{k}: {ours} for {sure}");
            }
        }
    }

    #[test]
    fn the_same_bits_everywhere_however_it_is_cut_up() {
        let all = posed(&poser(), &wishes(), usize::MAX);
        assert!((1..=43).all(|steps| posed(&poser(), &wishes(), steps) == all));
        let all: Vec<f32> = all.iter().flat_map(numbers).collect();
        let hash = hash(&all);
        assert_eq!(hash, 0xb859_b473_03c6_aa62, "{hash:#x}");
        assert!(posed(&poser(), &[], 1).is_empty());
    }

    #[test]
    fn whatever_it_is_given_a_pose_is_one_a_mouth_can_take() {
        let count = Poser::weights(2, NODES);
        assert!(Poser::new(2, NODES, &made_up(count + 1, 1)).is_none());
        assert!(Poser::new(2, 0, &made_up(Poser::weights(2, 0), 1)).is_none());
        assert!(Poser::new(2, 5, &made_up(Poser::weights(2, 5), 1)).is_none());
        for place in [&[0.5][..], &[0.5, f32::NAN]] {
            assert!(poser().begin(&wishes(), place).is_none());
        }

        let held = |pose: &Pose| {
            let mut ranges: Vec<Range> = ranges().collect();
            // The breath's four, which no pose has.
            ranges.drain(5..9);
            let mut all = numbers(pose);
            // The gain, and the first resonance's level, which is 0.
            assert!(all.remove(5).is_finite() && all.remove(7) == 0.0);
            assert_eq!(all.len(), ranges.len());
            for (x, Range(least, most, ..)) in all.into_iter().zip(ranges) {
                let hair = 1e-5 * least.abs().max(most.abs());
                assert!((least - hair..=most + hair).contains(&x), "{x}: {pose:?}");
            }
        };
        // The lessons knew nothing softer than −34.
        let at = |level| {
            let given: Vec<Wish> = wishes().iter().map(|x| Wish { level, ..*x }).collect();
            posed(&poser(), &given, 5)
        };
        assert!(at(-60.0) == at(-34.0) && at(-34.0) != at(-33.0));
        let mute: Vec<Wish> = (wishes().iter())
            .map(|x| Wish { voiced: 0.0, ..*x })
            .collect();
        assert!(posed(&poser(), &mute, 5) == posed(&poser(), &wishes(), 5));
        for wrong in [f32::NAN, f32::INFINITY, -f32::INFINITY] {
            let mut given = wishes();
            given[3] = Wish {
                hertz: wrong,
                level: wrong,
                bright: wrong,
                voiced: wrong,
                vowels: [wrong; 5],
                ..given[3]
            };
            posed(&poser(), &given, 5).iter().for_each(held);
        }
        for huge in [f32::MAX, -f32::MAX] {
            let broken = Poser::new(2, NODES, &vec![huge; count]).unwrap();
            posed(&broken, &wishes(), 5).iter().for_each(held);
        }
    }
}
