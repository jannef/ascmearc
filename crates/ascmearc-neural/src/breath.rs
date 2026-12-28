//! A breath with its words: what the mouth does to a voice that sings the vowels through, the noises it
//! makes, and the air that leaves at the end.

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use core::array::from_fn;

use crate::chance::Chance;
use crate::curves::{exp, smooth};
use crate::filter::{Filter, Sieve};
use crate::network::{Hearing, Room};
use crate::poser::Pose;
use crate::roll::Roll;
use crate::sound::{DB, HOP, RATE};
use crate::speech::{BANDS, FRAMES, Said, Sign, Speech, TOLD, loud, told};
use crate::tract::{Bands, Grid, MEL, partials, power};
use crate::voice::held;

/// Samples of a filter's reach, in steps: so long a noise that has stopped still sounds.
const REACH: usize = 2 * (GAINS - 1) / STEP + 2;
/// dB of the air that leaves at a breath's end against its last vowel, and dB a second it falls.
const LEAVES: [f32; 2] = [-20.0, 230.0];
const GAINS: usize = Filter::GAINS;
const STEP: usize = Filter::STEP;
const SECOND: f32 = RATE as f32;
/// Frames that the mouth's network takes at a time.
const SOME: usize = 16;
/// Frames before the first sound and after the last in which the mouth is as the network has it; outside them
/// it is shut.
const OPEN: [f32; 2] = [10.0, 30.0];
/// Frames to either side over which a vowel's own sound comes and goes: in the vowels the voice is the
/// singer's, and the network has no say; nor has it in an r ([`Roll`]).
const CROSS: i32 = 4;
/// Frames of silence that the network is told of before the first sound and after the last.
const QUIET: [i32; 2] = [40, 60];
/// dB by which a hiss falls over the highest band, at so many Hz: trained men's, sung.
const FALLS: [[f32; 2]; 10] = [
    [7600.0, 0.0],
    [8250.0, -1.9],
    [9750.0, -7.1],
    [11_250.0, -9.1],
    [12_750.0, -15.0],
    [14_250.0, -18.0],
    [15_750.0, -21.1],
    [17_250.0, -26.2],
    [18_750.0, -32.2],
    [20_250.0, -36.0],
];

/// A sound in the frames of the mouth's network.
#[derive(Clone, Copy, Debug)]
struct Place {
    sign: Sign,
    strong: bool,
    from: i32,
    to: i32,
}

impl Place {
    fn is_sung(&self) -> bool {
        self.sign.is_vowel() || self.sign.is_end()
    }
}

/// The vowel that lies under the sounds from a frame on, once it `has come`.
#[derive(Clone, Copy, Debug)]
struct Under {
    from: i32,
    come: i32,
    shape: [f32; BANDS],
}

/// What the mouth does in a frame, as strengths by band: to the voice, and its noise.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    voice: [f32; BANDS],
    noise: [f32; BANDS],
}

impl Move {
    const NONE: Self = Self {
        voice: [1.0; BANDS],
        noise: [0.0; BANDS],
    };
}

/// A breath with its words, from the voice that sings its vowels.
///
/// The voice's first sample is the middle of the first pose. It comes back [`Breath::LATE`] samples
/// later: go on with silence until all of it is out.
#[derive(Debug)]
pub struct Breath {
    /// For each frame of [`HOP`] samples.
    poses: Vec<Pose>,
    said: Vec<Place>,
    under: Vec<Under>,
    rolls: Vec<Roll>,
    bands: Bands,
    /// Frames of the mouth's network in all, those it was told, and what it made of them: from frame `first` on.
    frames: usize,
    asked: usize,
    first: usize,
    moves: VecDeque<Move>,
    hearing: Hearing,
    grid: Box<Grid<GAINS>>,
    bins: Vec<Bin>,
    /// Steps passed.
    step: usize,
    voice: Filter,
    air: Filter,
    /// Steps for which the air still sounds.
    airy: usize,
    chance: Chance,
    /// When its last sound ends, and the strength of the air that leaves then.
    end: f32,
    leaves: f32,
}

/// Where a frequency of a filter lies: its lower band, the share of the next, and what a noise is there.
#[derive(Clone, Copy, Debug)]
struct Bin {
    band: usize,
    share: f32,
    falls: f32,
}

impl Bin {
    fn new(bin: usize) -> Self {
        let hertz = bin as f32 * SECOND / (2 * (GAINS - 1)) as f32;
        let place = (libm::logf(1.0 + hertz / 700.0) - MEL[0]) / MEL[1] * (BANDS - 1) as f32;
        let band = (place.max(0.0) as usize).min(BANDS - 2);
        let next = FALLS.iter().position(|[at, _]| *at > hertz);
        let falls = match next {
            Some(0) => 0.0,
            None => FALLS[FALLS.len() - 1][1],
            Some(k) => {
                let ([from, a], [to, b]) = (FALLS[k - 1], FALLS[k]);
                a + (b - a) * (hertz - from) / (to - from)
            }
        };
        Self {
            band,
            share: held(place - band as f32, 0.0, 1.0),
            falls: exp(falls * DB),
        }
    }

    fn of(&self, bands: &[f32; BANDS]) -> f32 {
        bands[self.band] + (bands[self.band + 1] - bands[self.band]) * self.share
    }
}

impl Breath {
    /// How many samples behind it gives the voice.
    pub const LATE: usize = Filter::LATE;
    /// Samples of a [`Breath::pass`].
    pub const STEP: usize = Filter::STEP;

    /// Of what is said in it, in order, in seconds from its first pose's middle on; its last note begins at
    /// `last`, and its last sound ends at `end`. `seed` is for the noises: another for each breath, and another
    /// than its voice's, whose own noise would be the same. `None` with no poses.
    ///
    /// It allocates and goes through the vowels, so it does not belong on a thread that must not wait;
    /// [`Breath::pass`] does neither.
    #[must_use]
    pub fn new(
        speech: &Speech,
        said: &[Said],
        [last, end]: [f32; 2],
        seed: u64,
        poses: Vec<Pose>,
    ) -> Option<Self> {
        if poses.is_empty() {
            return None;
        }
        let frames = (poses.len() * HOP) as f32 / SECOND * FRAMES;
        let frame = |t: f32| held(libm::roundf(t * FRAMES), 0.0, frames) as i32;
        let place = |said: &Said| Place {
            sign: said.sign,
            strong: said.strong,
            from: frame(said.from),
            to: frame(said.to),
        };
        let said = said.iter().map(place).filter(|place| place.to > place.from);
        let said: Vec<Place> = said.collect();
        // Another chance than the noises', which stay as they are whatever an r does.
        let mut chance = Chance(!seed);
        let mut roll =
            |at: &Place| Some(Roll::new([at.from, at.to], at.sign.rolls()?, &mut chance));
        let mut breath = Self {
            rolls: said.iter().filter_map(&mut roll).collect(),
            bands: Bands::new(),
            said,
            under: Vec::new(),
            frames: frames as usize + 1,
            asked: 0,
            first: 0,
            moves: VecDeque::with_capacity(2 * SOME + 2),
            hearing: Hearing::new(&speech.moves),
            grid: Box::new(Grid::filter()),
            bins: (0..GAINS).map(Bin::new).collect(),
            poses,
            step: 0,
            voice: Filter::new(),
            air: Filter::new(),
            airy: 0,
            chance: Chance(seed),
            end,
            leaves: 1.0,
        };
        breath.under = breath.vowels();
        // How strong the mouth lets the air through while most of it leaves.
        let (mut flow, mut through) = (1e-12, 1e-12);
        for step in -7..29 {
            let t = end + (step * STEP as i32) as f32 / SECOND;
            let (out, pose) = (breath.leaving(t), breath.pose(t));
            let strong = out * strength(&breath.open(&pose));
            flow += out * out;
            through += strong * strong;
        }
        // Of the shortest note its first frame.
        let until = (end - 0.1).max(last + 1.5 * HOP as f32 / SECOND);
        let vowel = exp((loudest(&breath.poses, last, until) + LEAVES[0]) * DB);
        breath.leaves = held(vowel * libm::sqrtf(flow / through), 0.0, 1e3);
        Some(breath)
    }

    /// The pose at a time, between two frames.
    fn pose(&self, t: f32) -> Pose {
        let at = (t * SECOND / HOP as f32).max(0.0);
        let last = self.poses.len() - 1;
        let k = (at as usize).min(last);
        let share = (at - k as f32).min(1.0);
        self.poses[k].towards(&self.poses[(k + 1).min(last)], share)
    }

    /// The air that leaves, at a time.
    fn leaving(&self, t: f32) -> f32 {
        let gone = t - self.end;
        self.leaves * smooth(gone / 0.05 + 0.8) * exp(-LEAVES[1] * gone.max(0.0) * DB)
    }

    /// The strength by frequency of an even breath through the mouth.
    fn open(&self, pose: &Pose) -> [f32; GAINS] {
        let mut all = [0.0; GAINS];
        power(pose, 0.0, &self.grid, &mut all);
        self.grid.rest(pose, &mut all);
        all.map(|power| held(libm::sqrtf(power), 0.0, 1e3))
    }

    /// The vowels that lie under its sounds, each as its middle half is on the mean and as loud as that is at
    /// its loudest: from one to the next the mouth goes while the consonants between them are said, and to a
    /// diphthong's end while that is.
    fn vowels(&self) -> Vec<Under> {
        /// Moments of a vowel that are looked at.
        const LOOKS: usize = 12;
        let shape = |from: i32, to: i32| {
            let (from, long) = (from as f32 / FRAMES, (to - from) as f32 / FRAMES);
            let (mut mean, mut most) = ([0.0; BANDS], f32::MIN);
            for k in 0..LOOKS {
                let share = 0.25 + 0.5 * (k as f32 + 0.5) / LOOKS as f32;
                let now = self.bands.of(&self.pose(from + share * long));
                most = most.max(loud(&now));
                mean.iter_mut()
                    .zip(now)
                    .for_each(|(mean, now)| *mean += now / LOOKS as f32);
            }
            let up = most - loud(&mean);
            mean.map(|x| x + up)
        };
        let mut all: Vec<Under> = Vec::new();
        let mut before = 0;
        for place in self.said.iter().filter(|place| place.is_sung()) {
            let (from, come) = match place.sign.is_end() {
                true => (place.from, place.to),
                false => (before, place.from.max(before + 1)),
            };
            all.push(Under {
                from,
                come,
                shape: shape(place.from, place.to),
            });
            before = place.to;
        }
        if all.is_empty() {
            all.push(Under {
                from: 0,
                come: 1,
                shape: shape(0, self.frames as i32),
            });
        }
        all
    }

    /// The vowel under a frame.
    fn under(&self, frame: i32) -> [f32; BANDS] {
        let next = self
            .under
            .iter()
            .skip(1)
            .position(|under| under.from > frame);
        let k = next.unwrap_or(self.under.len() - 1);
        let Under { from, come, shape } = self.under[k];
        if k == 0 {
            return shape;
        }
        let old = self.under[k - 1].shape;
        let share = smooth((frame - from) as f32 / (come - from).max(1) as f32);
        from_fn(|band| old[band] + (shape[band] - old[band]) * share)
    }

    /// What the network is told of a frame.
    fn told(&self, frame: i32) -> [f32; TOLD] {
        let shape = self.under(frame);
        let row = |sign, strong, from: i32, to: i32| {
            told(
                sign,
                strong,
                (frame - from) as f32 + 0.5,
                (to - from) as f32,
                &shape,
            )
        };
        let next = self.said.partition_point(|place| place.to <= frame);
        let before = next.checked_sub(1).map(|k| self.said[k].to);
        let quiet = match (before, self.said.get(next)) {
            (_, Some(place)) if place.from <= frame => {
                return row(place.sign, place.strong, place.from, place.to);
            }
            (from, Some(place)) => [from.unwrap_or(place.from - QUIET[0]), place.from],
            (Some(from), None) => [from, from + QUIET[1]],
            (None, None) => [0; 2],
        };
        if (quiet[0]..quiet[1]).contains(&frame) {
            row(Sign::SILENCE, false, quiet[0], quiet[1])
        } else {
            [0.0; TOLD]
        }
    }

    /// What the network's answer to a frame is on this voice.
    fn moved(&self, frame: i32, answer: &[f32]) -> Move {
        let ([from, .., to] | [from @ to]) = &self.said[..] else {
            return Move::NONE;
        };
        let past = [
            (from.from - frame) as f32 > OPEN[0],
            (frame - to.to) as f32 >= OPEN[1],
        ];
        if past != [false; 2] {
            return Move {
                voice: [exp(-9.0); BANDS],
                noise: [0.0; BANDS],
            };
        }
        let sung = |at: i32| {
            let at = at.clamp(0, self.frames as i32 - 1);
            let place = self
                .said
                .get(self.said.partition_point(|place| place.to <= at));
            let own = |place: &Place| place.is_sung() || place.sign.rolls().is_some();
            place.is_some_and(|place| place.from <= at && own(place))
        };
        let own = (frame - CROSS..=frame + CROSS)
            .filter(|at| sung(*at))
            .count();
        let mut rolls = self
            .rolls
            .iter()
            .filter(|r| r.is_near(frame as f32))
            .peekable();
        if own == 2 * CROSS as usize + 1 && rolls.peek().is_none() {
            return Move::NONE;
        }
        let share = 1.0 - own as f32 / (2 * CROSS + 1) as f32;
        // A noise is as loud beside the vowel under it as the network has it, and of no vowel's colour.
        let vowel = loud(&self.under(frame));
        let (changes, noises) = answer.split_at(BANDS);
        let mut all = Move {
            voice: from_fn(|band| exp(share * held(changes[band], -9.0, 3.0))),
            noise: from_fn(|band| share * exp(held(noises[band], -12.0, 5.0) + vowel)),
        };
        for roll in rolls {
            let pose = self.pose(frame as f32 / FRAMES);
            let bent = roll.bent(frame as f32, &pose, &self.bands);
            all.voice
                .iter_mut()
                .zip(bent)
                .for_each(|(voice, bent)| *voice *= bent);
        }
        all
    }

    /// Asks the network until it has answered to a frame and the next, and forgets those before them.
    fn reach(&mut self, frame: usize, speech: &Speech, room: &mut Room) {
        let ahead = speech.moves.ahead();
        while self.first + self.moves.len() < frame + 2 {
            let mut controls = [0.0; SOME * TOLD];
            let rows = controls.as_chunks_mut::<TOLD>().0.iter_mut();
            for (row, at) in rows.zip(self.asked..self.frames) {
                *row = self.told(at as i32);
            }
            let mut answer = [0.0; SOME * 2 * BANDS];
            (self.hearing).step(&speech.moves, self.frames, &controls, &mut answer, room);
            for row in answer.as_chunks::<{ 2 * BANDS }>().0 {
                if let Some(at) = self.asked.checked_sub(ahead) {
                    let moved = self.moved(at as i32, row);
                    self.moves.push_back(moved);
                }
                self.asked += 1;
            }
        }
        while self.first < frame {
            self.moves.pop_front();
            self.first += 1;
        }
    }

    /// Takes the voice's next samples, and gives the breath's, [`Breath::LATE`] behind. `speech` is that of
    /// [`Breath::new`], and `room` one for its mouth's network.
    pub fn pass(
        &mut self,
        sound: &mut [f32; STEP],
        sieve: &mut Sieve,
        (speech, room): (&Speech, &mut Room),
    ) {
        self.step += 1;
        let now = (self.step * STEP) as f32;
        let t = (now - Filter::MIDDLE as f32) / SECOND;
        let at = held(t * FRAMES, 0.0, (self.frames - 1) as f32);
        self.reach(at as usize, speech, room);
        let share = at - self.first as f32;
        let [a, b] = [0, 1].map(|k| self.moves[k]);
        let between = |a: &[f32; BANDS], b: &[f32; BANDS]| -> [f32; BANDS] {
            from_fn(|band| a[band] + (b[band] - a[band]) * share)
        };
        let still = [a, b].iter().all(|moved| *moved == Move::NONE);

        // The folds open more and close less sharply before they part (Klatt and Klatt 1990).
        let soft = smooth((t - self.end) / 0.09 + 0.9);
        let voice = between(&a.voice, &b.voice);
        let mut gains: [f32; GAINS] = from_fn(|k| self.bins[k].of(&voice));
        let pose = self.pose(t);
        let bent = gains;
        if soft > 0.0 {
            let folds = [pose.tilt + 12.0 * soft, pose.tilt].map(|tilt| self.grid.fold(tilt));
            for (k, gain) in gains.iter_mut().enumerate() {
                *gain *= libm::sqrtf(folds[0][k] / folds[1][k].max(1e-18));
            }
        }
        let nothing = still && soft == 0.0;
        self.voice.pass(sound, (!nothing).then_some(&gains), sieve);

        let out = self.leaving(t);
        let out = if out > 1e-7 { out } else { 0.0 };
        if out > 0.0 || !still {
            self.airy = REACH;
        }
        if self.airy > 0 {
            self.airy -= 1;
            let noise = between(&a.noise, &b.noise);
            let mut gains: [f32; GAINS] = from_fn(|k| self.bins[k].of(&noise) * self.bins[k].falls);
            if out > 0.0 {
                // The air goes through the mouth as it stands.
                let open = self.open(&pose);
                for (k, gain) in gains.iter_mut().enumerate() {
                    let left = out * open[k] * bent[k];
                    *gain = libm::sqrtf(*gain * *gain + left * left);
                }
            }
            let mut air: [f32; STEP] = from_fn(|_| self.chance.normal());
            self.air.pass(&mut air, Some(&gains), sieve);
            sound.iter_mut().zip(&air).for_each(|(s, a)| *s += a);
        }
    }
}

/// How strong white noise of strength 1 is through a filter.
fn strength(gains: &[f32; GAINS]) -> f32 {
    libm::sqrtf(gains.iter().map(|gain| gain * gain).sum::<f32>() / GAINS as f32)
}

/// The middle one of the vowel's loudnesses between two times, in dB.
fn loudest(poses: &[Pose], from: f32, to: f32) -> f32 {
    let frame = |t: f32| held(t * (SECOND / HOP as f32), 0.0, 1e6) as usize;
    let (from, to) = (frame(from) + 1, (frame(to) + 1).min(poses.len()));
    let loud = |pose: &Pose| {
        let all: f32 = partials(pose, pose.hertz).iter().sum();
        let pulse = 5.0 * pose.open;
        pose.gain + 10.0 * libm::log10f((all * pulse * pulse / 2.0).max(1e-20))
    };
    let mut all: Vec<f32> = poses
        .get(from..to)
        .unwrap_or(&[])
        .iter()
        .map(loud)
        .collect();
    all.sort_unstable_by(f32::total_cmp);
    let middle = all.len().saturating_sub(1) / 2;
    all.get(middle)
        .map_or(-200.0, |loud| held(*loud, -200.0, 60.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curves::sin_cos;
    use crate::network::{Network, Sizes};
    use crate::poser::{Dip, Peak};
    use crate::test_support::{hash, made_up};

    const POSES: usize = 230;
    const END: f32 = 1.02;

    /// Networks of no meaning, the mouth's with an answer that is the same for a silence and for no vowel.
    fn speech() -> Speech {
        let network = |inputs, layers, outputs, seed| {
            let sizes = Sizes {
                inputs,
                nodes: 8,
                layers,
                outputs,
            };
            let weights = made_up(sizes.weights(), seed).into_iter().map(|w| w * 0.3);
            Network::new(sizes, &weights.collect::<Vec<_>>())
                .unwrap()
                .into()
        };
        Speech::new(network(49, 2, 1, 1), network(TOLD, 3, 2 * BANDS, 2)).unwrap()
    }

    /// "hast ei-": an h, a long a, an s, a t, and an a that goes to an e.
    fn said() -> [Said; 6] {
        let on = |ipa, from, to| Said {
            sign: Sign::of(ipa).unwrap(),
            from,
            to,
            strong: from < 0.5,
        };
        [
            on("h", 0.1, 0.16),
            on("a", 0.16, 0.5),
            on("s", 0.5, 0.6),
            on("t", 0.6, 0.65),
            on("a", 0.65, 0.92),
            on("e̯", 0.92, END),
        ]
    }

    /// A mouth that never stands still.
    fn poses() -> Vec<Pose> {
        let pose = |k: usize| {
            // The crate's own sine: the bits must be the same everywhere.
            let wave = |middle: f32, wide: f32, slow: f32| {
                middle + wide * sin_cos(k as f32 / slow / core::f32::consts::TAU).0
            };
            let peak = |hertz, width, level, moves| Peak {
                hertz: hertz * wave(1.0, 0.05, 19.0),
                width,
                level: wave(level, moves, 14.0),
            };
            let dip = |hertz| Dip {
                hertz,
                gain: -1.0,
                q: 2.0,
            };
            Pose {
                hertz: wave(400.0, 60.0, 9.0),
                open: wave(0.6, 0.1, 20.0),
                round: wave(0.3, 0.1, 13.0),
                tilt: wave(6.0, 4.0, 17.0),
                lowpass: wave(9000.0, 3000.0, 23.0),
                highpass: wave(60.0, 20.0, 11.0),
                gain: wave(-10.0, 3.0, 15.0),
                peaks: [
                    peak(700.0, 150.0, 0.0, 0.0),
                    peak(1250.0, 200.0, -6.0, 2.0),
                    peak(2900.0, 300.0, -15.0, 2.0),
                    peak(3900.0, 300.0, -18.0, 2.0),
                    peak(5000.0, 400.0, -25.0, 2.0),
                    peak(8000.0, 5000.0, -35.0, 2.0),
                ],
                dips: [dip(1800.0), dip(4500.0), dip(7000.0)],
            }
        };
        (0..POSES).map(pose).collect()
    }

    /// `voice` as the breath gives it, from the voice's first sample on.
    fn passed(mut breath: Breath, voice: &[f32]) -> Vec<f32> {
        let speech = speech();
        let (mut sieve, mut room) = (Sieve::new(), Room::new(&speech.moves));
        let mut all = Vec::new();
        for at in (0..voice.len() + Breath::LATE).step_by(STEP) {
            let mut sound = from_fn(|i| voice.get(at + i).copied().unwrap_or(0.0));
            breath.pass(&mut sound, &mut sieve, (&speech, &mut room));
            all.extend(sound);
        }
        all.drain(..Breath::LATE);
        all.truncate(voice.len());
        all
    }

    fn breath(said: &[Said]) -> Breath {
        Breath::new(&speech(), said, [0.65, END], 1, poses()).unwrap()
    }

    /// The network has no say in a vowel, but for its edges, nor where nothing is said.
    #[test]
    fn a_vowel_is_the_voices_own() {
        let voice = made_up(POSES * HOP, 3);
        let off = |said: &[Said], at: f32| {
            let sound = passed(breath(said), &voice);
            let from = (at * SECOND) as usize;
            let pairs = voice[from..from + 200].iter().zip(&sound[from..]);
            pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
        };
        for at in [0.2, 0.33, 0.46, 0.75, 0.87] {
            assert!(off(&said(), at) < 1e-5, "{at}");
        }
        assert!(off(&said(), 0.55) > 0.1);
        assert!([0.05, 0.4, 0.55, 0.9].iter().all(|at| off(&[], *at) < 1e-5));
    }

    /// An r is the tongue's tip's, whatever the network has for it, and comes in beats.
    #[test]
    fn an_r_is_rolled() {
        let r = Said {
            sign: Sign::of("r").unwrap(),
            from: 0.3,
            to: 0.41,
            strong: false,
        };
        let breath = breath(&[said()[1], r, said()[4]]);
        let moved = |frame, x: f32| breath.moved(frame, &[x; 2 * BANDS]);
        assert!((64..78).all(|frame| moved(frame, 1.0) == moved(frame, -3.0)));
        let loud: Vec<f32> = (64..78).map(|frame| moved(frame, 0.0).voice[20]).collect();
        let dips = loud.windows(3).filter(|w| w[1] < w[0] && w[1] <= w[2]);
        assert_eq!(dips.count(), 2, "{loud:?}");
    }

    /// The network's answers come to the frames they were asked for, however they are asked.
    #[test]
    fn the_mouth_moves_when_it_should() {
        let (speech, mut breath) = (speech(), breath(&said()));
        let mut room = Room::new(&speech.moves);
        let frames = breath.frames;
        let controls: Vec<f32> = (0..frames + speech.moves.ahead())
            .flat_map(|at| {
                if at < frames {
                    breath.told(at as i32)
                } else {
                    [0.0; TOLD]
                }
            })
            .collect();
        let mut all = Vec::new();
        let mut hearing = Hearing::new(&speech.moves);
        for some in controls.chunks(100 * TOLD) {
            let mut answer = vec![0.0; some.len() / TOLD * 2 * BANDS];
            hearing.step(&speech.moves, frames, some, &mut answer, &mut room);
            all.extend(answer);
        }
        all.drain(..speech.moves.ahead() * 2 * BANDS);
        for frame in [0, 5, 21, 22, 60, 115, 180] {
            breath.reach(frame, &speech, &mut room);
            let wanted = breath.moved(frame as i32, &all[frame * 2 * BANDS..][..2 * BANDS]);
            assert_eq!(breath.moves[0], wanted, "{frame}");
        }
    }

    /// The air that leaves is 20 dB under the last vowel, and gone soon after.
    #[test]
    fn a_breath_ends_in_air() {
        let sound = passed(breath(&[]), &vec![0.0; POSES * HOP]);
        let loud = |from: f32, to: f32| {
            let part = &sound[(from * SECOND) as usize..(to * SECOND) as usize];
            10.0 * (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).log10()
        };
        let vowel = loudest(&poses(), 0.65, END - 0.1);
        assert!((loud(END, END + 0.01) - vowel + 20.0).abs() < 4.0);
        assert!(loud(END + 0.1, END + 0.12) < vowel - 40.0);
    }

    #[test]
    fn whatever_the_numbers_it_can_be_heard() {
        let voice = made_up(POSES * HOP, 3);
        for x in [f32::NAN, f32::INFINITY, -f32::INFINITY, 0.0, -1.0, 1e30] {
            let mut wrong = said();
            (wrong[1].to, wrong[4].from) = (x, x);
            let mut mouths = poses();
            mouths[100].gain = x;
            let (speech, good) = (speech(), said());
            let given = [
                Breath::new(&speech, &wrong, [0.65, END], 1, poses()),
                Breath::new(&speech, &good, [x, END], 1, poses()),
                Breath::new(&speech, &good, [0.65, x], 1, poses()),
                Breath::new(&speech, &good, [0.65, END], 1, mouths),
            ];
            for (k, breath) in given.into_iter().enumerate() {
                let sound = passed(breath.unwrap(), &voice);
                assert!(sound.iter().all(|x| x.is_finite()), "{x}, {k}");
            }
        }
        assert!(Breath::new(&speech(), &said(), [0.65, END], 1, Vec::new()).is_none());
    }

    #[test]
    fn the_same_bits_everywhere() {
        let hash = hash(&passed(breath(&said()), &made_up(POSES * HOP, 3)));
        assert_eq!(hash, 0xd29b_5a18_c154_d4dd, "{hash:#x}");
    }
}
