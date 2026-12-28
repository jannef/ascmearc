//! A breath with its words: what the mouth does to a voice that sings the vowels through, the noises it
//! makes, and the air that leaves at the end.

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use core::array::from_fn;

use crate::beside::{BESIDE, beside};
use crate::chance::Chance;
use crate::curves::{exp, smooth};
use crate::filter::{Filter, Sieve};
use crate::network::{Hearing, Room};
use crate::poser::Pose;
use crate::roll::Roll;
use crate::sound::{DB, HOP, RATE};
use crate::speech::{
    ANSWERS, AROUND, BANDS, DRAWN, FRAMES, NOISES, Place, Said, Sign, Speech, TOLD, loud, told,
};
use crate::tract::{Bands, Grid, MEL, partials, power};
use crate::voice::held;

/// Samples of a filter's reach, in steps: so long a noise that has stopped still sounds.
const REACH: usize = 2 * (GAINS - 1) / STEP + 2;
/// dB of the air that leaves at a breath's end against its last vowel, and dB a second it falls.
const LEAVES: [f32; 2] = [-20.0, 230.0];
const GAINS: usize = Filter::GAINS;
const STEP: usize = Filter::STEP;
/// Makes of a breath's seed that of what is drawn for its sounds.
const DRAWS: u64 = 0x5bd1_e995_c6a4_a793;
const SECOND: f32 = RATE as f32;
/// Samples from the first that a step gives to the middle of the step's filter.
const BEHIND: f32 = (Filter::LATE + STEP - Filter::MIDDLE) as f32;
/// Frames that the mouth's network takes at a time.
const SOME: usize = 16;
/// Frames before the first sound and after the last in which the mouth is as the network has it. Before them it
/// is shut; after them it closes, as fast as the air that leaves falls ([`LEAVES`]), until it is [`SHUT`].
const OPEN: [f32; 2] = [10.0, 30.0];
/// Frames to either side over which the network's say goes and comes at an r, in which it has none ([`Roll`]).
const CROSS: i32 = 4;
/// Frames of the network's answers that are there from the one that sounds on: as many as show a [`Burst`].
const AHEAD: usize = Burst::EARLY + Burst::FRAMES + 2;
/// Frames after the last sound from which on nothing is left of it.
const SHUT: i32 = 60;
/// Frames of silence that the network is told of before the first sound and after the last. It hears what comes:
/// a silence that ends within its reach while the mouth still closes is one before a phrase, in which people
/// draw breath, and so would it.
const QUIET: [i32; 2] = [40, 200];
/// The highest band of a noise, in Hz, and the dB by which it falls over that with each: trained men's, sung.
const FALLS: [f32; 2] = [16_000.0, 0.0037];

/// The vowel that lies under the sounds from a frame on, once it `has come`.
#[derive(Clone, Copy, Debug)]
struct Under {
    from: i32,
    come: i32,
    shape: [f32; BANDS],
}

/// A stop's burst: a rise of the noise that no window lies over and nothing glides through. Until it begins the
/// noise stays as before it, and what comes then has the colour of its top from the first sample on.
#[derive(Clone, Copy, Debug)]
struct Burst {
    /// The frame before the noise rises, and that in which it is strongest.
    foot: usize,
    top: usize,
    before: [f32; NOISES],
    after: [f32; NOISES],
    /// dB it rises by, and the seconds that takes.
    rises: f32,
    long: f32,
}

impl Burst {
    /// The least rise in dB that is one, and the most frames it takes.
    const LEAST: f32 = 10.0;
    const FRAMES: usize = 3;
    /// Frames before its foot from which its noise is made, to be whole when it begins.
    const EARLY: usize = 3;
    /// Frames around a stop in which its burst may come.
    const NEAR: [i32; 2] = [6, 12];
    /// The bands it is looked for in, from 2 kHz up.
    const HIGH: usize = 25;

    /// The seconds in which that of a sound rises, if it is a stop: a t's is the slower.
    fn long(sign: Sign) -> Option<f32> {
        match sign.ipa() {
            "t" => Some(0.007),
            "p" | "k" | "b" | "d" | "ɡ" => Some(0.0055),
            _ => None,
        }
    }

    /// How far it has come at a time: steepest at first, as people's. It begins a frame before its top.
    fn come(&self, t: f32) -> f32 {
        let gone = (t - (self.top as f32 - 1.0) / FRAMES) / self.long;
        let left = 1.0 - gone.min(1.0);
        if gone > 0.0 {
            exp(-self.rises * left * left * DB)
        } else {
            0.0
        }
    }
}

/// What the mouth does in a frame, as strengths by band: to the voice, and its noise.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    voice: [f32; BANDS],
    noise: [f32; NOISES],
}

impl Move {
    const NONE: Self = Self {
        voice: [1.0; BANDS],
        noise: [0.0; NOISES],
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
    /// The chance of each sound, and of the silence before it; last that of the silence after them all.
    drawn: Vec<[[f32; DRAWN]; 2]>,
    under: Vec<Under>,
    /// How loud its singer usually is, as [`loud`] counts.
    usual: f32,
    /// What the network is told of each frame of how it goes on around it.
    around: Vec<[f32; BESIDE]>,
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
    /// The noise, and that of the next burst: from one to the other the two change places.
    air: [Filter; 2],
    burst: Option<Burst>,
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
        let band = held(place, 0.0, (NOISES - 2) as f32) as usize;
        let falls = FALLS[1] * (FALLS[0] - hertz).min(0.0);
        Self {
            band,
            share: held(place - band as f32, 0.0, 1.0),
            falls: exp(falls * DB),
        }
    }

    /// The strength there of what `bands` have; over the last as that.
    fn of<const N: usize>(&self, bands: &[f32; N]) -> f32 {
        let [a, b] = [self.band, self.band + 1].map(|band| bands[band.min(N - 1)]);
        a + (b - a) * self.share
    }
}

impl Breath {
    /// How many samples behind it gives the voice.
    pub const LATE: usize = Filter::LATE;
    /// Samples of a [`Breath::pass`].
    pub const STEP: usize = Filter::STEP;

    /// Of what is said in it, in order, in seconds from its first pose's middle on; its last note begins at
    /// `last`, and its last sound ends at `end`. `louder` is how much louder than its singer usually it is at
    /// each pose, in dB. `seed` is for the noises: another for each breath, and another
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
        (poses, louder): (Vec<Pose>, &[f32]),
    ) -> Option<Self> {
        if poses.is_empty() {
            return None;
        }
        let frames = (poses.len() * HOP) as f32 / SECOND * FRAMES;
        let frame = |t: f32| held(libm::roundf(t * FRAMES), 0.0, frames) as i32;
        let place = |said: &Said| Place {
            sign: said.sign,
            strong: said.strong,
            edges: said.edges,
            from: frame(said.from),
            to: frame(said.to),
        };
        let said = said.iter().map(place).filter(|place| place.to > place.from);
        let said: Vec<Place> = said.collect();
        // Another chance than the noises', which stay as they are whatever an r does.
        let mut chance = Chance(!seed);
        let mut roll =
            |at: &Place| Some(Roll::new([at.from, at.to], at.sign.rolls()?, &mut chance));
        // And another than either.
        let mut chance = Chance(seed ^ DRAWS);
        let drawn = (0..=said.len()).map(|_| from_fn(|_| drawn(&mut chance, speech.varied)));
        let drawn = drawn.collect();
        let mut breath = Self {
            rolls: said.iter().filter_map(&mut roll).collect(),
            bands: Bands::new(),
            said,
            drawn,
            under: Vec::new(),
            usual: 0.0,
            around: Vec::new(),
            frames: frames as usize + 1,
            asked: 0,
            first: 0,
            moves: VecDeque::with_capacity(2 * SOME + AHEAD),
            hearing: Hearing::new(&speech.moves),
            grid: Box::new(Grid::filter()),
            bins: (0..GAINS).map(Bin::new).collect(),
            poses,
            step: 0,
            voice: Filter::new(),
            air: [Filter::new(), Filter::new()],
            burst: None,
            airy: 0,
            chance: Chance(seed),
            end,
            leaves: 1.0,
        };
        breath.under = breath.vowels();
        breath.usual = breath.usually(louder);
        let hertz = |frame: i32| breath.pose(frame as f32 / FRAMES).hertz;
        breath.around = beside(&breath.said, breath.frames, hertz);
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

    /// Moments of a sound that says what lies under the others: the middle third of a vowel, the last one of a
    /// diphthong's end, where it is not already `closing` for a consonant or a rest. The lessons' rule.
    fn looks(place: &Place, closing: bool) -> impl Iterator<Item = f32> {
        const LOOKS: usize = 12;
        let long = place.to - place.from;
        let [from, to] = if place.sign.is_end() {
            let to = if closing {
                (long - 4).max(long / 2 + 1)
            } else {
                (long - 1).max(2 * long / 3 + 1)
            };
            let third = 2 * long / 3;
            [if third < to { third } else { (to - 2).max(0) }, to]
        } else {
            [long / 3, (long - long / 3).max(long / 3 + 1)]
        };
        // The first and the last frame are looked at too.
        let (from, wide) = ((place.from + from) as f32, (to - 1 - from) as f32);
        (0..LOOKS).map(move |k| (from + wide * k as f32 / (LOOKS - 1) as f32) / FRAMES)
    }

    /// The mean of a sound's [`Breath::looks`].
    fn shape(&self, place: &Place) -> [f32; BANDS] {
        let next = self.said.iter().find(|next| next.from == place.to);
        let closing = !next.is_some_and(Place::is_sung);
        mean(Self::looks(place, closing).map(|t| self.bands.of(&self.pose(t))))
    }

    /// The vowels that lie under its sounds, each as it is on the mean: from one to the next the mouth goes
    /// while the consonants between them are said, and to a diphthong's end while that is.
    fn vowels(&self) -> Vec<Under> {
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
                shape: self.shape(place),
            });
            before = place.to;
        }
        if all.is_empty() {
            all.push(Under {
                from: 0,
                come: 1,
                shape: self.shape(&self.whole()),
            });
        }
        all
    }

    /// All of it as one sound: what a breath without a vowel has under it.
    fn whole(&self) -> Place {
        Place {
            sign: Sign::SILENCE,
            strong: false,
            edges: None,
            from: 0,
            to: self.frames as i32,
        }
    }

    /// How loud its singer usually is: the median of what its vowels say, without what each is `louder`.
    fn usually(&self, louder: &[f32]) -> f32 {
        let said = |place: &Place| {
            let [more] = mean(Self::looks(place, false).map(|t| {
                let at = t * SECOND / HOP as f32;
                let at_pose = |k: usize| louder.get(k).or(louder.last()).map_or(0.0, |x| *x);
                let [a, b] = [at as usize, at as usize + 1].map(at_pose);
                [held(a + (b - a) * (at - libm::floorf(at)), -60.0, 60.0)]
            }));
            loud(&self.shape(place)) - more * DB
        };
        let vowels = self.said.iter().filter(|place| place.sign.is_vowel());
        let mut all: Vec<f32> = vowels.map(said).collect();
        if all.is_empty() {
            all.push(said(&self.whole()));
        }
        all.sort_unstable_by(f32::total_cmp);
        0.5 * (all[(all.len() - 1) / 2] + all[all.len() / 2])
    }

    /// The vowel under a frame.
    fn under(&self, frame: i32) -> [f32; BANDS] {
        let next = self
            .under
            .iter()
            .skip(1)
            .position(|under| under.from > frame);
        let k = next.unwrap_or(self.under.len() - 1);
        let Under {
            from, come, shape, ..
        } = self.under[k];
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
        let next = self.said.partition_point(|place| place.to <= frame);
        let [quietly, drawn] = &self.drawn[next];
        let row = |sign, strong, from: i32, to: i32, drawn| {
            let mut row = told(
                sign,
                strong,
                (frame - from) as f32 + 0.5,
                (to - from) as f32,
                &shape,
                self.usual,
                drawn,
            );
            row[AROUND..][..BESIDE].copy_from_slice(&self.around[frame as usize]);
            row
        };
        let before = next.checked_sub(1).map(|k| self.said[k].to);
        let quiet = match (before, self.said.get(next)) {
            (_, Some(place)) if place.from <= frame => {
                return row(place.sign, place.strong, place.from, place.to, drawn);
            }
            (from, Some(place)) => [from.unwrap_or(place.from - QUIET[0]), place.from],
            (Some(from), None) => [from, from + QUIET[1]],
            (None, None) => [0; 2],
        };
        if (quiet[0]..quiet[1]).contains(&frame) {
            row(Sign::SILENCE, false, quiet[0], quiet[1], quietly)
        } else {
            [0.0; TOLD]
        }
    }

    /// What the network's answer to a frame is on this voice.
    fn moved(&self, frame: i32, answer: &[f32]) -> Move {
        let ([from, .., to] | [from @ to]) = &self.said[..] else {
            return Move::NONE;
        };
        let past = [(from.from - frame) as f32 > OPEN[0], frame - to.to >= SHUT];
        if past != [false; 2] {
            return Move {
                voice: [exp(-9.0); BANDS],
                noise: [0.0; NOISES],
            };
        }
        let closed = ((frame - to.to) as f32 - OPEN[1]).max(0.0) / FRAMES;
        let left = exp(-LEAVES[1] * closed * DB);
        let rolled = |at: i32| {
            let at = at.clamp(0, self.frames as i32 - 1);
            let place = self
                .said
                .get(self.said.partition_point(|place| place.to <= at));
            place.is_some_and(|place| place.from <= at && place.sign.rolls().is_some())
        };
        let own = (frame - CROSS..=frame + CROSS)
            .filter(|at| rolled(*at))
            .count();
        let rolls = self.rolls.iter().filter(|r| r.is_near(frame as f32));
        let share = 1.0 - own as f32 / (2 * CROSS + 1) as f32;
        // A noise is as loud beside its singer's usual loudness as the network has it, and of no vowel's colour.
        let (changes, noises) = answer.split_at(BANDS);
        let mut all = Move {
            voice: from_fn(|band| left * exp(share * held(changes[band], -9.0, 3.0))),
            noise: from_fn(|band| left * share * exp(held(noises[band], -12.0, 5.0) + self.usual)),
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

    /// Asks the network until it has answered to [`AHEAD`] frames from one on, and forgets those before them.
    fn reach(&mut self, frame: usize, speech: &Speech, room: &mut Room) {
        let ahead = speech.moves.ahead();
        while self.first + self.moves.len() < frame + AHEAD {
            let mut controls = [0.0; SOME * TOLD];
            let rows = controls.as_chunks_mut::<TOLD>().0.iter_mut();
            for (row, at) in rows.zip(self.asked..self.frames) {
                *row = self.told(at as i32);
            }
            let mut answer = [0.0; SOME * ANSWERS];
            (self.hearing).step(&speech.moves, self.frames, &controls, &mut answer, room);
            for row in answer.as_chunks::<ANSWERS>().0 {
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

    /// The burst whose foot is a frame, if one of a stop's is.
    fn bursts(&self, foot: usize) -> Option<Burst> {
        let long = self.said.iter().find_map(|place| {
            let [before, after] = Burst::NEAR;
            let near = (place.from - before..place.to + after).contains(&(foot as i32));
            Burst::long(place.sign).filter(|_| near)
        })?;
        let noise = |frame: usize| self.moves[frame - self.first].noise;
        let strong = |frame: usize| {
            let power: f32 = noise(frame)[Burst::HIGH..].iter().map(|x| x * x).sum();
            10.0 * libm::log10f(power / (NOISES - Burst::HIGH) as f32 + 1e-12)
        };
        let rise = |foot: usize| {
            let tops = (foot + 1..=foot + Burst::FRAMES).map(|top| (top, strong(top)));
            let (top, most) = tops.max_by(|a, b| a.1.total_cmp(&b.1))?;
            Some((top, most - strong(foot)))
        };
        let ((top, rises), (_, next)) = (rise(foot)?, rise(foot + 1)?);
        (rises >= Burst::LEAST && rises >= next).then(|| Burst {
            foot,
            top,
            before: noise(foot),
            after: noise(top),
            rises,
            long,
        })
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
        let still = [a, b].iter().all(|moved| *moved == Move::NONE);

        // The folds open more and close less sharply before they part (Klatt and Klatt 1990).
        let soft = smooth((t - self.end) / 0.09 + 0.9);
        let voice = between(&a.voice, &b.voice, share);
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
            let frame = at as usize;
            if self.burst.is_none() {
                self.burst = self.bursts(frame + Burst::EARLY);
                if self.burst.is_some() {
                    self.air[1].silence();
                }
            }
            let now = between(&a.noise, &b.noise, share);
            let gains = |noise: &[f32; NOISES]| {
                let mut gains = from_fn(|k| self.bins[k].of(noise) * self.bins[k].falls);
                if out > 0.0 {
                    // The air goes through the mouth as it stands.
                    let open = self.open(&pose);
                    for (k, gain) in gains.iter_mut().enumerate() {
                        let left = out * open[k] * bent[k];
                        *gain = libm::sqrtf(*gain * *gain + left * left);
                    }
                }
                gains
            };
            let old = self.burst.filter(|burst| frame >= burst.foot);
            let old = gains(&old.map_or(now, |burst| burst.before));
            let new = (self.burst).map(|burst| {
                gains(if frame < burst.top {
                    &burst.after
                } else {
                    &now
                })
            });
            let mut air: [f32; STEP] = from_fn(|_| self.chance.normal());
            self.air[0].pass(&mut air, Some(&old), sieve);
            if let (Some(burst), Some(new)) = (self.burst, new) {
                let mut next: [f32; STEP] = from_fn(|_| self.chance.normal());
                self.air[1].pass(&mut next, Some(&new), sieve);
                let mut come = 0.0;
                for (k, (air, next)) in air.iter_mut().zip(next).enumerate() {
                    come = burst.come(t + (k as f32 - BEHIND) / SECOND);
                    *air = *air * libm::sqrtf(1.0 - come * come) + next * come;
                }
                if come >= 1.0 {
                    self.air.swap(0, 1);
                    self.burst = None;
                }
            }
            sound.iter_mut().zip(&air).for_each(|(s, a)| *s += a);
        }
    }
}

/// The mean of some rows.
fn mean<const N: usize>(rows: impl Iterator<Item = [f32; N]>) -> [f32; N] {
    let (mut all, mut count) = ([0.0; N], 0.0);
    for row in rows {
        all.iter_mut().zip(row).for_each(|(all, x)| *all += x);
        count += 1.0;
    }
    all.map(|x| x / count)
}

/// The numbers of chance of a sound: anywhere on a ball, and as far out as one normal number is. `varied` is how
/// much of them ([`Speech::new`]).
fn drawn(chance: &mut Chance, varied: f32) -> [f32; DRAWN] {
    let way: [f32; DRAWN] = from_fn(|_| chance.normal());
    let long = libm::sqrtf(way.iter().map(|x| x * x).sum()).max(1e-6);
    let far = varied * chance.normal().abs();
    way.map(|x| x / long * far)
}

/// From `a` on to `b`.
fn between<const N: usize>(a: &[f32; N], b: &[f32; N], share: f32) -> [f32; N] {
    from_fn(|band| a[band] + (b[band] - a[band]) * share)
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
    use crate::speech::SIGNS;
    use crate::test_support::{hash, made_up};

    const POSES: usize = 230;
    const END: f32 = 1.02;

    /// Networks of no meaning, the mouth's with an answer that is the same for a silence and for no vowel.
    fn speech() -> Speech {
        varied(0.0)
    }

    fn varied(varied: f32) -> Speech {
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
        Speech::new(network(49, 2, 1, 1), network(TOLD, 3, ANSWERS, 2), varied).unwrap()
    }

    /// "hast ei-": an h, a long a, an s, a t, and an a that goes to an e.
    fn said() -> [Said; 6] {
        let on = |ipa, from, to| Said {
            sign: Sign::of(ipa).unwrap(),
            from,
            to,
            strong: from < 0.5,
            edges: None,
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
        Breath::new(&speech(), said, [0.65, END], 1, (poses(), &[])).unwrap()
    }

    /// With nothing said the voice stays as it is.
    #[test]
    fn a_voice_without_words_is_left() {
        let voice = made_up(POSES * HOP, 3);
        let off = |said: &[Said], at: f32| {
            let sound = passed(breath(said), &voice);
            let from = (at * SECOND) as usize;
            let pairs = voice[from..from + 200].iter().zip(&sound[from..]);
            pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
        };
        assert!(off(&said(), 0.55) > 0.1);
        assert!([0.05, 0.4, 0.55, 0.9].iter().all(|at| off(&[], *at) < 1e-5));
    }

    /// One who sings louder than usually makes no louder noises, unless the network, which is told, says so.
    #[test]
    fn a_noise_does_not_follow_the_vowel() {
        let louder = |by: f32| {
            let mut poses = poses();
            poses.iter_mut().for_each(|pose| pose.gain += by);
            let louder = vec![by; poses.len()];
            Breath::new(&speech(), &said(), [0.65, END], 1, (poses, &louder)).unwrap()
        };
        let (soft, loud) = (louder(0.0), louder(12.0));
        let noise = |breath: &Breath| breath.moved(110, &[0.0; ANSWERS]).noise[20];
        assert!((noise(&soft) / noise(&loud) - 1.0).abs() < 1e-3);
        let told = |breath: &Breath| breath.told(110)[AROUND - 1];
        assert!((told(&loud) - told(&soft) - 12.0 * DB).abs() < 1e-3);
    }

    /// A vowel counts as loud as it is on the mean, not at its loudest, and its singer's usual with it: a swell
    /// on one makes no noise stronger.
    #[test]
    fn a_vowel_is_as_loud_as_its_mean() {
        let swells = |by: f32| {
            let mut poses = poses();
            let gain = poses[0].gain;
            let louder: Vec<f32> = (0..POSES)
                .map(|k| by * sin_cos(k as f32 / 40.0).0)
                .collect();
            let all = poses.iter_mut().zip(&louder);
            all.for_each(|(pose, by)| pose.gain = gain + by);
            Breath::new(&speech(), &said(), [0.65, END], 1, (poses, &louder)).unwrap()
        };
        let (still, moved) = (swells(0.0), swells(6.0));
        assert!((still.usual - moved.usual).abs() < 0.1 * DB);
    }

    /// A line of `beside.txt`, which the lessons' own program wrote: it says there what stands in it.
    struct Line<'a> {
        name: &'a str,
        usual: f32,
        units: Vec<Vec<&'a str>>,
        said: Vec<Said>,
        hertz: Vec<f32>,
        frames: Vec<Vec<&'a str>>,
        /// The usual loudness in dB if it swells, then that of each vowel.
        swell: Vec<f32>,
    }

    impl Line<'_> {
        fn all() -> Vec<Self> {
            let number = |x: &&str| x.parse::<f32>().unwrap();
            let one = |text: &'static str| {
                let (head, rows) = text.split_once('\n').unwrap();
                let (name, usual) = head.split_once(' ').unwrap();
                let rows = rows.lines().map(|row| row.split(' ').collect());
                let rows: Vec<Vec<&str>> = rows.collect();
                let of = |kind: &str| -> Vec<Vec<&str>> {
                    let own = rows.iter().filter(|row| row[0] == kind);
                    own.map(|row| row[1..].to_vec()).collect()
                };
                let units = of("s");
                let sound = |unit: &Vec<&str>| Said {
                    sign: Sign::of(unit[0]).unwrap(),
                    from: number(&unit[1]) / FRAMES,
                    to: number(&unit[2]) / FRAMES,
                    strong: unit[3] == "1",
                    edges: (unit[4] != "-").then(|| [unit[4] == "1", unit[5] == "1"]),
                };
                let said = units.iter().filter(|unit| unit[0] != "SIL").map(sound);
                Line {
                    name,
                    usual: number(&usual),
                    said: said.collect(),
                    hertz: of("p")[0].iter().map(number).collect(),
                    frames: of("f"),
                    swell: of("swell")[0].iter().map(number).collect(),
                    units,
                }
            };
            let text = include_str!("beside.txt");
            text.split("line ").skip(1).map(one).collect()
        }

        /// Its breath in one colour, whose loudness in dB is `swell` of the frame.
        fn breath(&self, swell: impl Fn(f32) -> f32) -> Breath {
            let long = (self.hertz.len() as f32 / FRAMES * SECOND) as usize / HOP + 2;
            let pose = |k: usize| Pose {
                gain: swell((k * HOP) as f32 / SECOND * FRAMES),
                ..poses()[0]
            };
            let poses = (0..long).map(pose).collect();
            let ends = [0.0, self.said.last().unwrap().to];
            Breath::new(&speech(), &self.said, ends, 1, (poses, &[])).unwrap()
        }
    }

    /// Number by number the network is told what its lessons tell it: of a line whose words are known, one whose
    /// are not, and one where some are.
    #[test]
    fn it_is_told_what_the_lessons_tell() {
        for line in Line::all() {
            let mut breath = line.breath(|_| 0.0);
            // The vowels and the pitch are those that the lessons' program made up.
            let sung = |unit: &str| Sign::of(unit).is_some_and(|s| s.is_vowel() || s.is_end());
            let sung = (line.units.iter().enumerate()).filter(|(_, unit)| sung(unit[0]));
            for ((k, _), under) in sung.zip(&mut breath.under) {
                let shape = |b: usize| ((k * 7 + b * b) % 11) as f32 * 0.2 - b as f32 * 0.05;
                under.shape = from_fn(shape);
            }
            breath.usual = line.usual;
            let hertz = |frame: i32| line.hertz.get(frame as usize).map_or(0.0, |x| *x);
            breath.around = beside(&breath.said, line.hertz.len(), hertz);
            assert!(line.frames.len() > line.units.len());
            for row in &line.frames {
                let told = breath.told(row[0].parse().unwrap());
                let sign: usize = row[1].parse().unwrap();
                assert!((0..SIGNS.len()).all(|k| told[k] == f32::from(u8::from(k == sign))));
                assert_eq!(row.len() - 2, TOLD - SIGNS.len() - DRAWN);
                // These lines say that they are sung, which the game leaves unsaid.
                let said = |(k, _): &(usize, _)| SIGNS.len() + k != AROUND;
                for (k, wanted) in row[2..].iter().enumerate().filter(said) {
                    let (x, wanted) = (told[SIGNS.len() + k], wanted.parse::<f32>().unwrap());
                    let name = line.name;
                    assert!((x - wanted).abs() < 2e-3, "{name}, {row:?}: {k} is {x}");
                }
            }
        }
    }

    /// The frames that say what a vowel is, of sounds of 1, 2, 3 frames and on, are its lessons'.
    #[test]
    fn a_vowel_is_looked_at_where_the_lessons_look() {
        let text = include_str!("beside.txt").lines();
        let rows: Vec<&str> = text.filter_map(|row| row.strip_prefix("looks ")).collect();
        assert_eq!(rows.len(), 3);
        for row in rows {
            let row: Vec<&str> = row.split(' ').collect();
            for (long, ends) in (1..).zip(row[2..].chunks(2)) {
                let place = Place {
                    sign: Sign::of(row[0]).unwrap(),
                    from: 0,
                    to: long,
                    strong: false,
                    edges: None,
                };
                let looks: Vec<f32> = Breath::looks(&place, row[1] == "1").collect();
                for (look, wanted) in [looks[0], looks[looks.len() - 1]].iter().zip(ends) {
                    let wanted: f32 = wanted.parse().unwrap();
                    assert!((look * FRAMES - wanted).abs() < 1e-3, "{} {long}", row[0]);
                }
            }
        }
    }

    /// A vowel that swells counts as loud as its lessons have it, and the singer's usual loudness is theirs.
    #[test]
    fn a_vowel_counts_as_in_the_lessons() {
        for line in Line::all() {
            let still = line.breath(|_| 0.0);
            let breath = line.breath(|t| 4.0 * ((t % 100.0) / 50.0 - 1.0).abs());
            let own = breath.under.iter().zip(&still.under);
            let own = own.map(|(own, still)| loud(&own.shape) - loud(&still.shape));
            let all: Vec<f32> = [breath.usual - still.usual]
                .into_iter()
                .chain(own)
                .collect();
            assert_eq!(all.len(), line.swell.len());
            for (k, (x, wanted)) in all.iter().zip(&line.swell).enumerate() {
                assert!(
                    (x / DB - wanted).abs() < 0.12,
                    "{}, {k}: {}, {wanted}",
                    line.name,
                    x / DB
                );
            }
        }
    }

    /// As long as anything of a breath sounds after its last sound, the network hears nothing ahead but one long
    /// silence: noughts, which stand for no sound at all, it takes for a next phrase, and draws breath for it.
    #[test]
    fn after_the_last_sound_it_hears_silence() {
        let sizes = Sizes {
            inputs: TOLD,
            nodes: 2,
            layers: 5, // as the singers' own
            outputs: ANSWERS,
        };
        let hears = Network::new(sizes, &made_up(sizes.weights(), 2)).unwrap();
        let hears = hears.ahead() as i32;
        assert!(hears > 60);
        let last = said()[0];
        let breath = Breath::new(&speech(), &[last], [0.1, last.to], 1, (poses(), &[])).unwrap();
        let end = breath.said[0].to;
        let until = end + SHUT + hears;
        assert!(until < breath.frames as i32, "too short a breath to tell");
        let place = |frame: i32| breath.told(frame)[SIGNS.len() + 1];
        for frame in end..until {
            let told = breath.told(frame);
            assert!(told[Sign::SILENCE.told()] == 1.0, "{} after", frame - end);
            assert!(frame == end || place(frame) > place(frame - 1));
        }
        assert_eq!(
            breath.moved(end + SHUT, &[0.0; ANSWERS]).noise,
            [0.0; NOISES]
        );
    }

    /// Each sound has its own chance from its first frame to its last, the same each time, and with none of it
    /// the network is told noughts.
    #[test]
    fn chance_is_a_sounds() {
        let told = |much: f32| {
            let breath = Breath::new(&varied(much), &said(), [0.65, END], 1, (poses(), &[]));
            let breath = breath.unwrap();
            move |frame: i32| -> [f32; DRAWN] { from_fn(|k| breath.told(frame)[TOLD - DRAWN + k]) }
        };
        let [none, half, all, again] = [0.0, 0.5, 1.0, 1.0].map(told);
        assert!((0..180).all(|frame| none(frame) == [0.0; DRAWN]));
        assert!((0..180).all(|frame| all(frame) == again(frame)));
        assert!((0..180).all(|frame| half(frame).map(|x| 2.0 * x) == all(frame)));
        // The h, the long a, the s.
        assert_eq!(all(33), all(99));
        assert!(all(31) != all(33) && all(99) != all(101) && all(19) != all(21));
    }

    /// An r is the tongue's tip's, whatever the network has for it, and comes in beats.
    #[test]
    fn an_r_is_rolled() {
        let r = Said {
            sign: Sign::of("r").unwrap(),
            from: 0.3,
            to: 0.41,
            strong: false,
            edges: None,
        };
        let mut before = said()[1];
        before.to = r.from;
        let breath = breath(&[before, r, said()[4]]);
        let moved = |frame, x: f32| breath.moved(frame, &[x; ANSWERS]);
        assert!((64..78).all(|frame| moved(frame, 1.0) == moved(frame, -3.0)));
        let loud: Vec<f32> = (64..78).map(|frame| moved(frame, 0.0).voice[20]).collect();
        let dips = loud.windows(3).filter(|w| w[1] < w[0] && w[1] <= w[2]);
        assert_eq!(dips.count(), 2, "{loud:?}");
    }

    /// A stop's burst begins a frame before its top and is whole 7 ms later, with its closure quiet until then.
    #[test]
    fn a_burst_keeps_its_front() {
        let speech = speech();
        for top in 122..126 {
            let mut breath = breath(&said());
            let noise = |frame| [if frame < top { 1e-4 } else { 0.1 }; NOISES];
            let moved = |frame| Move {
                voice: [1.0; BANDS],
                noise: noise(frame),
            };
            breath.moves = (0..breath.frames + AHEAD).map(moved).collect();
            let sound = {
                let (mut sieve, mut room) = (Sieve::new(), Room::new(&speech.moves));
                let mut all = Vec::new();
                for _ in 0..(0.7 * SECOND) as usize / STEP {
                    let mut sound = [0.0; STEP];
                    breath.pass(&mut sound, &mut sieve, (&speech, &mut room));
                    all.extend(sound);
                }
                all.split_off(Breath::LATE)
            };
            let start = ((top - 1) as f32 / FRAMES * SECOND) as usize;
            let loud = |from: usize, to: usize| {
                let part = &sound[from..to];
                10.0 * (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).log10()
            };
            let whole = loud(start + 600, start + 1200);
            assert!(loud(start - 300, start) < whole - 50.0, "{top}");
            assert!(loud(start + 260, start + 420) > whole - 3.0, "{top}");
        }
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
            let mut answer = vec![0.0; some.len() / TOLD * ANSWERS];
            hearing.step(&speech.moves, frames, some, &mut answer, &mut room);
            all.extend(answer);
        }
        all.drain(..speech.moves.ahead() * ANSWERS);
        for frame in [0, 5, 21, 22, 60, 115, 180] {
            breath.reach(frame, &speech, &mut room);
            let wanted = breath.moved(frame as i32, &all[frame * ANSWERS..][..ANSWERS]);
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
                Breath::new(&speech, &wrong, [0.65, END], 1, (poses(), &[])),
                Breath::new(&speech, &good, [x, END], 1, (poses(), &[])),
                Breath::new(&speech, &good, [0.65, x], 1, (poses(), &[])),
                Breath::new(&speech, &good, [0.65, END], 1, (mouths, &[])),
            ];
            for (k, breath) in given.into_iter().enumerate() {
                let sound = passed(breath.unwrap(), &voice);
                assert!(sound.iter().all(|x| x.is_finite()), "{x}, {k}");
            }
        }
        assert!(Breath::new(&speech(), &said(), [0.65, END], 1, (Vec::new(), &[])).is_none());
    }

    #[test]
    fn the_same_bits_everywhere() {
        let hash = hash(&passed(breath(&said()), &made_up(POSES * HOP, 3)));
        assert_eq!(hash, 0x86eb_bc98_0f69_86a6, "{hash:#x}");
    }
}
