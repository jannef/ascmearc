//! A sound's space (docs/design/audio.md §4.9): what comes after its layers are added and
//! before the band's top and the DC blocker. An echo, and a small Schroeder/Moorer room:
//! parallel damped feedback combs, then all-passes in series. And the LFE feed's low-pass,
//! which comes after the DC blocker.
//!
//! Every length is written in seconds and turned into whole samples for the device's rate; a
//! comb's feedback is then worked out from the delay it really got, so the room's decay time
//! is the same at every rate. The delay lines are made once, with the voice, and never grow.
//! Every state, a line's samples included, is flushed as the filters' are (§4.4).
//!
//! The room's delays below are the room's structure, as the band's top's sections and the DC
//! blocker's corner are theirs: what a sound may change of it (`size`, `decay`, `damp`,
//! `mix`, `width`) is in its data.

use std::f64::consts::PI;

use crate::check::{Range, range};
use crate::filter::flush;
use crate::sound::{Echo, Reverb};

/// A one-pole low-pass's share for a corner at `hz`.
fn share(hz: f64, rate: f64) -> f64 {
    1.0 - libm::exp(-2.0 * PI * hz / rate)
}

/// `seconds` in whole samples at `rate`, at least one.
fn samples(seconds: f64, rate: f64) -> usize {
    (libm::round(seconds * rate) as usize).max(1)
}

/// A delay line with a damped feedback: `y[n] = lp(x[n − d] + feedback × y[n − d])`.
#[derive(Clone, Debug)]
struct Comb {
    line: Vec<f64>,
    at: usize,
    feedback: f64,
    share: f64,
    low: f64,
}

impl Comb {
    fn new(delay: usize, feedback: f64, share: f64) -> Comb {
        Comb {
            line: vec![0.0; delay],
            at: 0,
            feedback,
            share,
            low: 0.0,
        }
    }

    /// What comes out of the line now, damped; [`Comb::write`] must follow.
    fn read(&mut self) -> f64 {
        let delayed = self.line[self.at];
        self.low = flush(self.low + self.share * (delayed - self.low));
        self.low
    }

    /// Puts `x` into the line as it is (the caller adds the feedback) and steps on.
    fn write(&mut self, x: f64) {
        self.line[self.at] = flush(x);
        self.at += 1;
        if self.at == self.line.len() {
            self.at = 0;
        }
    }

    /// What comes out of the line now (the damped, delayed signal), with `x` and the feedback
    /// going in.
    fn tick(&mut self, x: f64) -> f64 {
        let out = self.read();
        self.write(x + self.feedback * out);
        out
    }
}

/// A Schroeder all-pass: flat in level, smears in time.
#[derive(Clone, Debug)]
struct AllPass {
    line: Vec<f64>,
    at: usize,
}

/// The all-passes' gain (§4.9).
const ALLPASS_GAIN: f64 = 0.5;

impl AllPass {
    fn tick(&mut self, x: f64) -> f64 {
        let delayed = self.line[self.at];
        let into = flush(x + ALLPASS_GAIN * delayed);
        self.line[self.at] = into;
        self.at += 1;
        if self.at == self.line.len() {
            self.at = 0;
        }
        delayed - ALLPASS_GAIN * into
    }
}

/// The combs' delays at `size` 1, in seconds: mutually unrelated, 25 to 37 ms (Moorer's and
/// Freeverb's neighbourhood).
const COMBS: [f64; 6] = [0.02531, 0.02694, 0.02896, 0.03075, 0.03381, 0.03667];
/// The all-passes' delays at `size` 1, in seconds.
const ALLPASSES: [f64; 3] = [0.01261, 0.00773, 0.00510];
/// The right ear's room, when the room is wide: other lengths in the same neighbourhood, so
/// the two rooms ring alike and never agree.
const COMBS_RIGHT: [f64; 6] = [0.02617, 0.02789, 0.02953, 0.03183, 0.03469, 0.03593];
const ALLPASSES_RIGHT: [f64; 3] = [0.01193, 0.00811, 0.00467];

/// A room: its answer to what goes in, without what went in.
#[derive(Clone, Debug)]
struct Room {
    combs: Vec<Comb>,
    allpasses: Vec<AllPass>,
    /// Brings the answer's energy for a click to the click's, times `mix`.
    wet: f64,
}

impl Room {
    fn new(reverb: &Reverb, rate: f64, combs: &[f64; 6], allpasses: &[f64; 3]) -> Room {
        let share = share(reverb.damp, rate);
        let mut energy = 0.0;
        let combs = combs
            .iter()
            .map(|seconds| {
                let delay = samples(seconds * reverb.size, rate);
                // 60 dB down after `decay` seconds, by the delay the line really has.
                let feedback = libm::pow(10.0, -3.0 * (delay as f64 / rate) / reverb.decay);
                energy += 1.0 / (1.0 - feedback * feedback);
                Comb::new(delay, feedback, share)
            })
            .collect();
        let allpasses = allpasses
            .iter()
            .map(|seconds| AllPass {
                line: vec![0.0; samples(seconds * reverb.size, rate)],
                at: 0,
            })
            .collect();
        Room {
            combs,
            allpasses,
            wet: reverb.mix / libm::sqrt(energy),
        }
    }

    /// The room's answer to `x`.
    fn wet(&mut self, x: f64) -> f64 {
        let mut wet = 0.0;
        for comb in &mut self.combs {
            wet += comb.tick(x);
        }
        for allpass in &mut self.allpasses {
            wet = allpass.tick(wet);
        }
        self.wet * wet
    }

    /// Silent again, as it was made: every line and state zero. No allocation.
    fn clear(&mut self) {
        for comb in &mut self.combs {
            comb.line.fill(0.0);
            comb.at = 0;
            comb.low = 0.0;
        }
        for allpass in &mut self.allpasses {
            allpass.line.fill(0.0);
            allpass.at = 0;
        }
    }
}

/// The constant-power pair for a share `spread` of the way to one side (§4.9):
/// `√2 cos φ` and `√2 sin φ` with `φ = (1 − spread) π / 4`. Both exactly 1 at 0 (the same in
/// both ears), √2 and 0 at 1.
fn pair(spread: f64) -> (f64, f64) {
    if spread == 0.0 {
        return (1.0, 1.0);
    }
    let angle = (1.0 - spread) * PI / 4.0;
    let root = libm::sqrt(2.0);
    (root * libm::cos(angle), root * libm::sin(angle))
}

/// A sound's echo and room, in that order.
#[derive(Clone, Debug)]
pub(crate) struct Space {
    /// The echo's line (a spread echo's odd repeats), and its `mix`.
    echo: Option<(Comb, f64)>,
    room: Option<Room>,
    /// A stereo sound's more: the spread and the width.
    wide: Option<Wide>,
}

/// What a stereo sound's space has more than a mono one's.
///
/// **The ping-pong** is the mono echo cut in two: the first line holds the odd repeats and
/// feeds the second, which holds the even ones and feeds the first. Their sum is the mono
/// echo, repeat for repeat. The odd ones go to one side and the even ones to the other by
/// `near` and `far`, a constant-power pair, so the echo's energy over both ears does not
/// depend on the spread.
///
/// **The wide room** is a second room of other lengths fed the same signal; each ear takes
/// `own` of its room and `other` of the other one's, again a constant-power pair (times √½).
#[derive(Clone, Debug)]
struct Wide {
    /// The even repeats' line, and the odd repeats' share in the left ear and the right.
    pong: Option<(Comb, f64, f64)>,
    /// The right ear's room, and the two shares.
    right: Option<(Room, f64, f64)>,
}

impl Space {
    /// The space of a sound with this echo and room at `rate`, two-eared when `stereo`;
    /// `None` when it has neither.
    pub(crate) fn new(
        echo: Option<&Echo>,
        reverb: Option<&Reverb>,
        rate: f64,
        stereo: bool,
    ) -> Option<Space> {
        if echo.is_none() && reverb.is_none() {
            return None;
        }
        let line = |echo: &Echo| {
            Comb::new(
                samples(echo.delay, rate),
                echo.feedback,
                share(echo.lowpass, rate),
            )
        };
        let wide = stereo.then(|| Wide {
            pong: echo.filter(|echo| echo.spread != 0.0).map(|echo| {
                // Above 0 the first repeat goes left, below 0 right.
                let (near, far) = pair(echo.spread.abs());
                let (left, right) = if echo.spread < 0.0 {
                    (far, near)
                } else {
                    (near, far)
                };
                (line(echo), left, right)
            }),
            right: reverb.filter(|reverb| reverb.width != 0.0).map(|reverb| {
                let (own, other) = pair(reverb.width);
                let root = libm::sqrt(0.5);
                let room = Room::new(reverb, rate, &COMBS_RIGHT, &ALLPASSES_RIGHT);
                (room, own * root, other * root)
            }),
        });
        Some(Space {
            wide,
            echo: echo.map(|echo| (line(echo), echo.mix)),
            room: reverb.map(|reverb| Room::new(reverb, rate, &COMBS, &ALLPASSES)),
        })
    }

    /// A mono sound's sample, with its echo and its room.
    pub(crate) fn tick(&mut self, mut x: f64) -> f64 {
        if let Some((comb, mix)) = &mut self.echo {
            x += *mix * comb.tick(x);
        }
        if let Some(room) = &mut self.room {
            x += room.wet(x);
        }
        x
    }

    /// A stereo sound's sample. The echo and the room are fed the two ears' mean; the dry
    /// sound stays where its layers put it.
    pub(crate) fn tick_stereo(&mut self, mut left: f64, mut right: f64) -> (f64, f64) {
        let wide = self.wide.as_mut();
        let (pong, other_room) = match wide {
            Some(wide) => (wide.pong.as_mut(), wide.right.as_mut()),
            None => (None, None),
        };
        if let Some((ping, mix)) = &mut self.echo {
            let x = 0.5 * (left + right);
            match pong {
                Some((pong, to_left, to_right)) => {
                    // What comes out of each line now; each feeds the other.
                    let odd = ping.read();
                    let even = pong.read();
                    ping.write(x + ping.feedback * even);
                    pong.write(pong.feedback * odd);
                    left += *mix * (*to_left * odd + *to_right * even);
                    right += *mix * (*to_right * odd + *to_left * even);
                }
                None => {
                    let wet = *mix * ping.tick(x);
                    left += wet;
                    right += wet;
                }
            }
        }
        if let Some(room) = &mut self.room {
            let x = 0.5 * (left + right);
            let first = room.wet(x);
            match other_room {
                Some((other_room, own, other)) => {
                    let second = other_room.wet(x);
                    left += *own * first + *other * second;
                    right += *own * second + *other * first;
                }
                None => {
                    left += first;
                    right += first;
                }
            }
        }
        (left, right)
    }
}

/// Music's hall (#2452; docs/dev/music.md "The hall"): the late answer of the sound's room,
/// for the rear speakers, while the orchestra stays dry in front. Two rooms of the room's two
/// sets of lengths (the wide room's), fed the same signal, each rear taking `own` of its room
/// and `other` of the other's by the reverb's `width` (1: each its own, so the rears never
/// agree), as the wide room's ears do. Its answer alone: nothing of what went in.
///
/// Made once (its lines are allocated with it); [`Hall::tick`] allocates nothing.
#[derive(Clone, Debug)]
pub struct Hall {
    left: Room,
    right: Room,
    own: f64,
    other: f64,
}

impl Hall {
    /// The hall of `reverb`'s numbers at `rate` Hz.
    pub fn new(reverb: &Reverb, rate: f64) -> Hall {
        let (own, other) = pair(reverb.width);
        let root = libm::sqrt(0.5);
        Hall {
            left: Room::new(reverb, rate, &COMBS, &ALLPASSES),
            right: Room::new(reverb, rate, &COMBS_RIGHT, &ALLPASSES_RIGHT),
            own: own * root,
            other: other * root,
        }
    }

    /// The hall's numbers against a sound's room's ranges (`check::range::REVERB_*`): the
    /// first out of its range, with its name, its value, and the range.
    pub fn check(reverb: &Reverb) -> Result<(), (&'static str, f64, Range)> {
        [
            ("size", reverb.size, range::REVERB_SIZE),
            ("decay", reverb.decay, range::REVERB_DECAY),
            ("damp", reverb.damp, range::REVERB_DAMP),
            ("mix", reverb.mix, range::REVERB_MIX),
            ("width", reverb.width, range::REVERB_WIDTH),
        ]
        .into_iter()
        .find(|(_, value, range)| !range.holds(*value))
        .map_or(Ok(()), Err)
    }

    /// Samples at `rate` the hall rings on after its last sound: its longest path through the
    /// lines, and `decay` (60 dB down) after it, rounded up.
    pub fn tail(reverb: &Reverb, rate: f64) -> u64 {
        let longest = |combs: &[f64; 6], allpasses: &[f64; 3]| {
            combs.iter().fold(0.0, |a: f64, &b| a.max(b)) + allpasses.iter().sum::<f64>()
        };
        let lines = longest(&COMBS, &ALLPASSES).max(longest(&COMBS_RIGHT, &ALLPASSES_RIGHT));
        libm::ceil((lines * reverb.size + reverb.decay) * rate) as u64
    }

    /// Silent again, as it was made. No allocation.
    pub fn clear(&mut self) {
        self.left.clear();
        self.right.clear();
    }

    /// The rears' answer to `x`, the front's mid: left and right, each flushed to zero under
    /// the filters' `TINY`, as a state is, so that no slow subnormal leaves it.
    pub fn tick(&mut self, x: f64) -> (f64, f64) {
        let first = self.left.wet(x);
        let second = self.right.wet(x);
        (
            flush(self.own * first + self.other * second),
            flush(self.own * second + self.other * first),
        )
    }
}

/// Seconds an echo rings on to 60 dB under the sound (§4.9): `delay` times the repeats it
/// takes, `1 + ⌈log10(0.001 / mix) / log10(feedback)⌉`, or one repeat when `feedback` is 0.
pub(crate) fn echo_tail(echo: &Echo) -> f64 {
    let mut repeats = 1.0;
    if echo.feedback > 0.0 && echo.mix > 0.001 {
        repeats += libm::ceil(libm::log10(0.001 / echo.mix) / libm::log10(echo.feedback));
    }
    repeats * echo.delay
}

/// The LFE feed's low-pass (§4.9): two second-order Butterworth sections at one corner (a
/// Linkwitz-Riley slope, 24 dB an octave), and the sound's `lfe` as a gain.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LowFeed {
    b: f64,
    a1: f64,
    a2: f64,
    state: [[f64; 2]; 2],
    gain: f64,
}

impl LowFeed {
    /// The feed at `crossover` Hz (under a quarter of the slowest rate, so `tan` stays under a
    /// quarter turn) and `level` dB, at `rate`.
    pub(crate) fn new(crossover: f64, level: f64, rate: f64) -> LowFeed {
        let k = libm::tan(PI * crossover / rate);
        let q = libm::sqrt(0.5);
        let norm = 1.0 / (1.0 + k / q + k * k);
        LowFeed {
            b: k * k * norm,
            a1: 2.0 * (k * k - 1.0) * norm,
            a2: (1.0 - k / q + k * k) * norm,
            state: [[0.0; 2]; 2],
            gain: libm::pow(10.0, level / 20.0),
        }
    }

    pub(crate) fn tick(&mut self, mut x: f64) -> f64 {
        for state in &mut self.state {
            let y = self.b * x + state[0];
            let next = [
                2.0 * self.b * x - self.a1 * y + state[1],
                self.b * x - self.a2 * y,
            ];
            // A section's two states are flushed together: near DC they nearly cancel, and
            // zeroing one alone kicks the section's large gain there into a limit cycle.
            *state = if next.iter().all(|value| flush(*value) == 0.0) {
                [0.0; 2]
            } else {
                next
            };
            x = y;
        }
        self.gain * x
    }
}
