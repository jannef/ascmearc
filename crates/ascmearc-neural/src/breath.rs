//! A breath with its consonants: what bends the voice, the hisses, the h, and the air that leaves
//! at the end, laid on a voice that sings the vowels through.

use alloc::vec::Vec;
use core::array::from_fn;

use crate::bend::{Bends, Held};
use crate::chance::Chance;
use crate::curves::{exp, smooth};
use crate::filter::{Filter, Sieve};
use crate::poser::Pose;
use crate::sound::{DB, HOP, RATE, WHITE};
use crate::tract::{Grid, Resonance, partials};
use crate::voice::held;

/// Samples of a filter's reach, in steps: so long a noise that has stopped still sounds.
const REACH: usize = 2 * (GAINS - 1) / STEP + 2;
/// dB of the air that leaves at a breath's end against its last vowel, and dB a second it falls.
const LEAVES: [f32; 2] = [-20.0, 230.0];
/// Seconds before its full strength at which a burst is 60 dB weaker. It rises as people's do: by 10 to 20 dB
/// a millisecond, and the last 10 dB in some 3.
const RISES: f32 = 0.007;
const GAINS: usize = Filter::GAINS;
const STEP: usize = Filter::STEP;
const SECOND: f32 = RATE as f32;

/// A breath with its consonants, from the voice that sings its vowels.
///
/// The voice's first sample is the middle of the first pose. It comes back [`Breath::LATE`] samples
/// later: go on with silence until all of it is out.
#[derive(Debug)]
pub struct Breath {
    bends: Bends,
    /// For each frame of [`HOP`] samples.
    poses: Vec<Pose>,
    /// Steps passed.
    step: usize,
    voice: Filter,
    air: Filter,
    /// Steps for which the air still sounds.
    airy: usize,
    chance: Chance,
    /// Turns of the folds, under 1, as the voice counts them.
    phase: f64,
    hisses: Vec<Hiss>,
    /// When the folds have parted, and the strength of the air that leaves then.
    parts: f32,
    leaves: f32,
    /// That its noises are left out, though they are made: for who asks what they do to a sound.
    pub silent: bool,
}

impl Breath {
    /// How many samples behind it gives the voice.
    pub const LATE: usize = Filter::LATE;
    /// Samples of a [`Breath::pass`].
    pub const STEP: usize = Filter::STEP;

    /// Of its consonants, in order, in seconds from its first pose's middle on; its last note begins
    /// at `last`, and its last sound ends at `end`. `size` is how many times as short as the table's
    /// the singer's throat is. `seed` is for the noises: another for each breath, and another than its
    /// voice's, whose own noise would be the same. The poses begin before the first consonant does.
    /// `None` with no poses.
    ///
    /// It allocates and goes through the vowels' loudness, so it does not belong on a thread that must
    /// not wait; [`Breath::pass`] does neither.
    #[must_use]
    pub fn new(
        consonants: &[Held],
        [last, end]: [f32; 2],
        size: f32,
        seed: u64,
        poses: Vec<Pose>,
    ) -> Option<Self> {
        if poses.is_empty() {
            return None;
        }
        let bends = Bends::new(consonants, end, size, seed);
        let burst = |held: &Held| held.last.is_some() && held.made.burst > 0.0;
        // A last stop lets go before its end.
        let parts = end
            - if consonants.last().is_some_and(burst) {
                0.012
            } else {
                0.0
            };
        let hisses = (0..consonants.len()).filter(|k| consonants[*k].made.noise[3] > 0.0);
        let mut breath = Self {
            hisses: hisses
                .map(|k| Hiss::among(consonants, k, size, &poses))
                .collect(),
            bends,
            poses,
            step: 0,
            voice: Filter::new(),
            air: Filter::new(),
            airy: 0,
            chance: Chance(seed),
            phase: 0.0,
            parts,
            leaves: 1.0,
            silent: false,
        };
        // How strong the mouth lets the air through while most of it leaves.
        let (mut flow, mut through) = (1e-12, 1e-12);
        for step in -7..29 {
            let t = end + (step * STEP as i32) as f32 / SECOND;
            let (out, pose) = (breath.leaving(t), breath.pose(t));
            let strong = out * strength(&breath.bends.air(t, &pose, 0.0, 1.0));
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
        let gone = t - self.parts;
        self.leaves * smooth(gone / 0.05 + 0.8) * exp(-LEAVES[1] * gone.max(0.0) * DB)
    }

    /// Takes the voice's next samples, and gives the breath's, [`Breath::LATE`] behind.
    pub fn pass(&mut self, sound: &mut [f32; STEP], sieve: &mut Sieve) {
        self.step += 1;
        let now = (self.step * STEP) as f32;
        let t = (now - Filter::MIDDLE as f32) / SECOND;
        let pose = self.pose(t);
        let gains = self.bends.gains(t, &pose);
        self.voice.pass(sound, gains.as_ref(), sieve);

        let out = self.leaving(t);
        let out = if out > 1e-7 { out } else { 0.0 };
        let h = self.bends.breathed(t);
        if out > 0.0 || h > 0.0 {
            self.airy = REACH;
        }
        if self.airy > 0 {
            self.airy -= 1;
            let mut air: [f32; STEP] = from_fn(|_| self.chance.normal());
            // An h's breath is even noise, two thirds of the power of the voice's own, which comes in puffs.
            let h = h * exp(pose.gain * DB) * (WHITE * 0.816_496_6);
            let gains = self.bends.air(t, &pose, h, out);
            self.air.pass(&mut air, Some(&gains), sieve);
            if !self.silent {
                sound.iter_mut().zip(&air).for_each(|(s, a)| *s += a);
            }
        }

        for (i, sound) in sound.iter_mut().enumerate() {
            // The voice's own samples, and its turns from their first on.
            let Some(at) = (self.step * STEP + i).checked_sub(STEP + Self::LATE) else {
                continue;
            };
            let frame = |k: usize| &self.poses[k.min(self.poses.len() - 1)];
            let (a, b) = (frame(at / HOP), frame(at / HOP + 1));
            let share = (at % HOP) as f32 / HOP as f32;
            self.phase += f64::from(a.hertz + (b.hertz - a.hertz) * share) / f64::from(RATE);
            self.phase -= if self.phase >= 1.0 { 1.0 } else { 0.0 };
            let shut = self.phase >= f64::from(a.open + (b.open - a.open) * share);
            let t = at as f32 / SECOND;
            for hiss in &mut self.hisses {
                if t >= hiss.held.at && t < hiss.held.to + 0.06 {
                    // Where the folds beat under it, on its hiss too.
                    let share = if hiss.voiced && shut { 0.5 } else { 1.0 };
                    let hiss = share * hiss.next(t, self.chance.normal());
                    *sound += if self.silent { 0.0 } else { hiss };
                }
            }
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

/// A consonant's hiss, or the burst of a stop.
#[derive(Debug)]
struct Hiss {
    held: Held,
    voiced: bool,
    strength: f32,
    band: Resonance,
    /// Of one that is no burst the seconds it takes to come and to go, and the share of its going that is left as it
    /// ends.
    sides: [f32; 3],
    /// What the band remembers: it is passed twice.
    past: [[f32; 2]; 2],
}

impl Hiss {
    /// That of a consonant among a breath's. Where two meet, each is half there: the one is still going as the
    /// other comes.
    fn among(consonants: &[Held], k: usize, size: f32, poses: &[Pose]) -> Self {
        let mut hiss = Self::new(consonants[k], size, poses);
        if consonants[k].made.hisses() {
            let meet = |a: usize, b: usize| {
                let pair = consonants.get(a).zip(consonants.get(b));
                pair.is_some_and(|(a, b)| a.made.hisses() && b.made.hisses() && a.meets(b))
            };
            let [rise, fall, _] = hiss.sides;
            hiss.held.at -= if k > 0 && meet(k - 1, k) {
                rise / 2.0
            } else {
                0.0
            };
            hiss.held.to += if meet(k, k + 1) { fall / 2.0 } else { 0.0 };
        }
        hiss
    }

    fn new(held: Held, size: f32, poses: &[Pose]) -> Self {
        let [place, lean, db, width] = held.made.noise;
        let Held { at, to, .. } = held;
        // Beside the vowel before it, or the one it leads into where that is louder.
        let before = loudest(poses, at - 0.25, at - 0.05);
        let beside = if held.last.is_some() {
            before
        } else {
            before.max(loudest(poses, to + 0.05, to + 0.25))
        };
        // Some grow by less than a dB with a dB of their vowel, off the vowels' middle.
        let beside = held
            .made
            .follows
            .map_or(beside, |[share, middle]| middle + share * (beside - middle));
        let frame = ((to * SECOND / HOP as f32).max(0.0) as usize).min(poses.len() - 1);
        let second = poses[frame].peaks[1].hertz;
        let place = place * size;
        let hertz = self::held(place + lean * (second - place), 50.0, 0.45 * SECOND);
        let soft = if held.last.is_some() && held.made.burst > 0.0 {
            6.0
        } else {
            0.0
        };
        let band = Resonance::new(hertz, self::held(width, 0.01 * hertz, 100.0 * hertz));
        let (mut re, mut im) = ([0.0; GAINS], [0.0; GAINS]);
        let grid = Grid::filter();
        band.add(1.0, true, &grid.tangents, &mut re, &mut im);
        let powers = re.iter().zip(&im).map(|(re, im)| re * re + im * im);
        let twice = libm::sqrtf(powers.map(|power| power * power).sum::<f32>() / GAINS as f32);
        let long = to - at;
        let (fall, still) = if held.last.is_some() {
            (0.1, 0.3)
        } else {
            (held.made.ends.unwrap_or(0.025), 0.0)
        };
        Self {
            sides: [(long / 3.0).min(0.035), fall.min(long / 2.0), still],
            held,
            voiced: held.made.voiced(),
            strength: exp(self::held(db - soft + beside, -200.0, 40.0) * DB) / twice,
            band,
            past: [[0.0; 2]; 2],
        }
    }

    /// How much of it there is: soon there, and level; or a burst as it lets go.
    fn swell(&self, t: f32) -> f32 {
        let Held {
            made, at, to, pace, ..
        } = self.held;
        let left = to - t;
        if made.burst > 0.0 {
            // A last one lets go at its end, and its breath goes on.
            let burst = made.burst * pace.min(1.0);
            let early = ((left - burst / 3.0) / RISES).max(0.0);
            return exp(-60.0 * early * early * DB) * smooth(left / burst + 2.0 / 3.0);
        }
        let [rise, fall, still] = self.sides;
        smooth((t - at) / rise) * smooth(left / fall + still)
    }

    /// The next sample, of white noise.
    fn next(&mut self, t: f32, noise: f32) -> f32 {
        let (g, k) = (1.0 / self.band.scale, self.band.narrow);
        let mut x = noise;
        for [a, b] in &mut self.past {
            let band = (*a + g * (x - *b)) / (1.0 + g * (g + k));
            let low = *b + g * band;
            (*a, *b) = (2.0 * band - *a, 2.0 * low - *b);
            x = band;
        }
        x * self.strength * self.swell(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bend::Consonant;
    use crate::curves::sin_cos;
    use crate::poser::{Dip, Peak};
    use crate::test_support::{hash, made_up};
    use crate::{BINS, SIZE, Transform};

    const FRAMES: usize = 230;
    const END: f32 = 1.02;

    /// A mouth that shuts, but for its first resonance, `[Hz, dB]`, and its second's place.
    fn made([hertz, db]: [f32; 2], second: [f32; 2]) -> Consonant {
        Consonant {
            mouth: [
                [hertz, 0.0, db],
                [second[0], second[1], 70.0],
                [2900.0, 0.5, 70.0],
                [4000.0, 0.8, 70.0],
                [5000.0, 1.0, 70.0],
            ],
            into: 0.045,
            out: 0.045,
            shut: 0.012,
            ..Consonant::default()
        }
    }

    /// h, s, z, a quick t, and a last t.
    fn consonants() -> [Held; 5] {
        let same = |hertz| [hertz, 1.0, 0.0];
        let h = Consonant {
            mouth: [500.0, 1500.0, 2500.0, 4000.0, 5000.0].map(same),
            into: 0.017,
            out: 0.021,
            shut: 0.02,
            breath: Some([-0.183, 0.772]),
            ..Consonant::default()
        };
        let s = Consonant {
            noise: [7800.0, 0.0, -14.7, 5500.0],
            follows: Some([0.6, 0.0]),
            ..made([370.0, 70.0], [1721.0, 0.592])
        };
        let z = Consonant {
            noise: [7800.0, 0.3, -18.7, 5500.0],
            ..made([275.0, 5.0], [1721.0, 0.592])
        };
        let t = Consonant {
            noise: [6000.0, 0.0, -22.7, 6000.0],
            burst: 0.02,
            ..made([310.0, 70.0], [2088.0, 0.42])
        };
        let on = |made, at, to, pace| Held {
            made,
            at,
            to,
            pace,
            ..Held::default()
        };
        [
            on(h, 0.05, 0.13, 1.0),
            on(s, 0.25, 0.36, 0.9),
            on(z, 0.45, 0.55, 1.0),
            Held {
                leak: Some(-36.0),
                ..on(t, 0.70, 0.76, 0.8)
            },
            Held {
                last: Some(0.4),
                ..on(t, 0.95, END, 1.1)
            },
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
        (0..FRAMES).map(pose).collect()
    }

    /// `voice` as the breath gives it, from the voice's first sample on.
    fn passed(mut breath: Breath, voice: &[f32]) -> Vec<f32> {
        let mut sieve = Sieve::new();
        let mut all = Vec::new();
        for at in (0..voice.len() + Breath::LATE).step_by(STEP) {
            let mut sound = from_fn(|i| voice.get(at + i).copied().unwrap_or(0.0));
            breath.pass(&mut sound, &mut sieve);
            all.extend(sound);
        }
        all.drain(..Breath::LATE);
        all.truncate(voice.len());
        all
    }

    #[test]
    fn its_noises_are_as_loud_and_as_dark_as_the_originals() {
        // The mean of 200 runs of that one's own code (`render` in voice-lab's mouth.py, 6b3e40b02), in
        // dB, in four bands of 5.5 kHz each: in every consonant, and after the end. Chance moves the
        // mean of 40 runs by some 0.3 dB, and it lies 0.7 above in one band, 23 dB under the loudest.
        const MANY: u64 = 40;
        let sure = [
            (0.09, [8.08, 0.77, -7.82, -19.16]),
            (0.305, [-7.49, 9.5, -2.24, -23.45]),
            (0.5, [-13.18, -8.09, -23.28, -37.59]),
            // Its burst begins at once: [-17.35, -11.3, -25.5, -41.18]. Rising by RISES it has 1.2 dB more in this
            // span, but 1.5 less in the highest band, where the jump was heard (as measured here).
            (0.755, [-16.15, -10.1, -24.3, -42.7]),
            (1.02, [-8.32, -15.46, -23.46, -34.23]),
            (1.05, [-15.87, -26.0, -38.82, -50.67]),
        ];
        let mut found = [[0.0; 4]; 6];
        let mut transform = Transform::new();
        for seed in 0..MANY {
            let breath = Breath::new(&consonants(), [0.0, END], 1.08, seed, poses()).unwrap();
            let sound = passed(breath, &vec![0.0; FRAMES * HOP]);
            for ((at, _), found) in sure.iter().zip(&mut found) {
                let mut span = sound[(at * SECOND) as usize - SIZE / 2..][..SIZE].to_vec();
                for (i, x) in span.iter_mut().enumerate() {
                    *x *= 0.5 - 0.5 * (core::f32::consts::TAU * i as f32 / SIZE as f32).cos();
                }
                let (mut re, mut im) = ([0.0; BINS], [0.0; BINS]);
                transform.forward(&span, &mut re, &mut im);
                for bin in 0..BINS - 1 {
                    let power = re[bin] * re[bin] + im[bin] * im[bin];
                    found[bin / 256] += power / (256 * MANY) as f32;
                }
            }
        }
        for ((at, sure), found) in sure.iter().zip(found) {
            let found = found.map(|power| 10.0 * power.log10());
            let top = sure.iter().copied().fold(f32::MIN, f32::max);
            for (found, sure) in found.iter().zip(sure) {
                // What lies 30 dB under the loudest band is not heard.
                let near = (found - sure).abs() < 0.8 || *sure < top - 30.0;
                assert!(near, "{at} s: {found} for {sure}");
            }
        }
    }

    #[test]
    fn two_hisses_that_meet_are_each_half_there() {
        let s = |at, to| Held {
            at,
            to,
            pace: 1.0,
            ..consonants()[1]
        };
        let swells = |held: [Held; 2]| {
            [0, 1].map(|k| Hiss::among(&held, k, 1.0, &poses()).swell(held[0].to))
        };
        let near = |x: f32| (x - 0.5).abs() < 1e-3;
        assert!(swells([s(0.3, 0.4), s(0.4, 0.5)]).into_iter().all(near));
        assert_eq!(swells([s(0.3, 0.4), s(0.41, 0.5)]), [0.0; 2]);
    }

    /// A z's hiss is whole while the voice's folds are open and halved while they are shut, counted from its first sample.
    #[test]
    fn a_hiss_beats_with_the_voice() {
        // The two sides of what makes one voiced.
        let edge = crate::bend::VOICELESS;
        let [soft, hard] = [edge - 1.0, edge].map(|db| {
            let mut z = consonants()[2];
            z.made.mouth[0][2] = db;
            let breath = Breath::new(&[z], [0.0, END], 1.0, 1, poses()).unwrap();
            passed(breath, &vec![0.0; FRAMES * HOP])
        });
        let (poses, mut turns, mut both) = (poses(), 0.0, [0; 2]);
        for (at, (soft, hard)) in soft.iter().zip(&hard).enumerate().take(HOP * (FRAMES - 1)) {
            let (a, b) = (&poses[at / HOP], &poses[at / HOP + 1]);
            let share = (at % HOP) as f64 / HOP as f64;
            let between = |a: f32, b: f32| f64::from(a) + f64::from(b - a) * share;
            turns = (turns + between(a.hertz, b.hertz) / f64::from(RATE)).fract();
            let away = (turns - between(a.open, b.open)).abs();
            if *hard != 0.0 && (at as f32) < 0.6 * SECOND && away > 1e-3 && turns > 1e-3 {
                let shut = turns > between(a.open, b.open);
                assert_eq!(soft / hard, if shut { 0.5 } else { 1.0 }, "{at}");
                both[usize::from(shut)] += 1;
            }
        }
        assert!(both.iter().all(|count| *count > 500), "{both:?}");
    }

    #[test]
    fn with_no_consonants_the_voice_is_left_alone_until_it_ends() {
        let voice = made_up(FRAMES * HOP, 3);
        let breath =
            |consonants: &[Held]| Breath::new(consonants, [0.0, END], 1.0, 1, poses()).unwrap();
        let sound = passed(breath(&[]), &voice);
        let end = ((END - 0.1) * SECOND) as usize;
        for (k, (a, b)) in voice.iter().zip(&sound).enumerate().take(end) {
            assert!((a - b).abs() < 1e-5, "{k}: {b} for {a}");
        }
        // With them, their noises are laid on what the consonants leave of it.
        let turn = |k: usize| (k % 441) as f32 / 441.0 * core::f32::consts::TAU;
        let voice: Vec<f32> = (0..voice.len())
            .map(|k| (4.0 * turn(k)).sin() + (25.0 * turn(k)).sin())
            .collect();
        let with = passed(breath(&consonants()), &voice);
        let noise = passed(breath(&consonants()), &vec![0.0; voice.len()]);
        let power = |sound: &[f32]| sound.iter().map(|x| x * x).sum::<f32>();
        let middle = (0.305 * SECOND) as usize..(0.33 * SECOND) as usize;
        let left: Vec<f32> = with.iter().zip(&noise).map(|(a, b)| a - b).collect();
        let share = power(&left[middle.clone()]) / power(&voice[middle]);
        assert!(share < 1e-5, "{share}");
    }

    #[test]
    fn whatever_the_numbers_it_can_be_heard() {
        let voice = made_up(FRAMES * HOP, 3);
        let good = consonants();
        for x in [f32::NAN, f32::INFINITY, -f32::INFINITY, 0.0, -1.0, 1e30] {
            let mut wrong = good;
            wrong[1].made.noise = [x; 4];
            wrong[1].made.follows = Some([x; 2]);
            wrong[2].made.ends = Some(x);
            wrong[3].made.burst = x;
            wrong[4].at = x;
            let mut mouths = poses();
            mouths[100].gain = x;
            let given = [
                Breath::new(&wrong, [0.0, END], 1.0, 1, poses()),
                Breath::new(&good, [x, END], x, 1, poses()),
                Breath::new(&good, [0.0, x], 1.0, 1, poses()),
                Breath::new(&good, [0.0, END], 1.0, 1, mouths),
            ];
            for (k, breath) in given.into_iter().enumerate() {
                let sound = passed(breath.unwrap(), &voice);
                assert!(sound.iter().all(|x| x.is_finite()), "{x}, {k}");
            }
        }
        assert!(Breath::new(&good, [0.0, END], 1.0, 1, vec![]).is_none());
    }

    #[test]
    fn the_same_bits_everywhere() {
        let breath = Breath::new(&consonants(), [0.0, END], 1.08, 1, poses()).unwrap();
        let hash = hash(&passed(breath, &made_up(FRAMES * HOP, 3)));
        assert_eq!(hash, 0xc918_8c02_3553_78d0, "{hash:#x}");
    }
}
