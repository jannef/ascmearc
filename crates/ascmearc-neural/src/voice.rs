//! A singer, or a player of an instrument that holds its notes, from what is wished of them to
//! their sound.

use alloc::collections::VecDeque;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::calm::{Bells, Calm};
use crate::chance::Chance;
use crate::colour::{Colour, Tint};
use crate::curves::exp;
use crate::network::{Hearing, MOST_FRAMES, Network, Room, Sizes};
use crate::poser::Pose;
use crate::sound::{Bench, Frame, HOP, LATE, Mouth, OUTPUTS, RATE, SPAN, Sound, ZERO};
use crate::tone::Tone;

/// Kinds of vowel a wish is mixed of.
pub const VOWELS: usize = 5;
/// Noises that hold still through a song.
pub const REST: usize = 4;
/// Noises that move from frame to frame, for the life in the voice.
const MOVING: usize = 4;

/// Numbers a network is told of a wish.
pub(crate) const KNOWN: usize = 4 + VOWELS;

/// The level of silence.
const SILENCE: f32 = -60.0;

/// What is wished of a voice for one frame. Each number is held within what a voice can take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    /// The pitch; where nothing sounds, the pitch on the way to the next note.
    pub hertz: f32,
    /// How loud, in dB as the lessons count them: about 22 in the middle of a voice's range, and
    /// −60 for silence, which is the least.
    pub level: f32,
    /// How bright, in dB as the lessons count them.
    pub bright: f32,
    /// 1 where the folds sound, 0 where only breath does.
    pub voiced: f32,
    /// The shares of the vowels the lessons were sung on: ah, eh, ee, oh, ooh. They sum to 1.
    pub vowels: [f32; VOWELS],
    /// How much of the chance that moves reaches the network, 1 for all of it.
    pub life: f32,
    /// dB laid on the breath.
    pub breath: f32,
}

/// `x` within its bounds, and the least where it is no number.
pub(crate) fn held(x: f32, least: f32, most: f32) -> f32 {
    x.max(least).min(most)
}

impl Wish {
    /// The [`level`](Self::level) that the lessons gave silence as.
    pub const QUIET: f32 = -34.0;

    /// Silence, before anything was wished for.
    const NONE: Self = Self {
        hertz: 440.0,
        level: SILENCE,
        bright: 0.0,
        voiced: 0.0,
        vowels: [0.0; VOWELS],
        life: 1.0,
        breath: 0.0,
    };

    /// With all its numbers within what a voice can take. One that is no number becomes the least:
    /// the network would remember it for seconds.
    pub(crate) fn held(self) -> Self {
        Self {
            hertz: held(self.hertz, 20.0, RATE as f32 / 2.0),
            level: held(self.level, SILENCE, 60.0),
            bright: held(self.bright, -60.0, 60.0),
            voiced: held(self.voiced, 0.0, 1.0),
            vowels: self.vowels.map(|share| held(share, 0.0, 1.0)),
            life: held(self.life, 0.0, 4.0),
            breath: held(self.breath, -60.0, 60.0),
        }
    }

    /// What every network is told of it.
    pub(crate) fn known(&self) -> [f32; KNOWN] {
        let [a, b, c, d, e] = self.vowels;
        let key = libm::log2f(self.hertz / 440.0);
        let level = (self.level - ZERO) / 20.0;
        [key, level, self.bright / 10.0, self.voiced, a, b, c, d, e]
    }
}

/// Who sings: shared by all voices of the same singer.
#[derive(Clone, Debug)]
pub struct Singer {
    size: f32,
    mouth: Mouth,
    rest: [f32; REST],
    place: Vec<f32>,
    /// See [`Singer::slowed`]; one 1 where nothing is slowed.
    bell: Vec<f32>,
    /// See [`Singer::calmed`].
    calm: Option<Bells>,
}

impl Singer {
    /// `size` is the mouth's against the one the lessons knew, `rest` the noises that hold still,
    /// `place` where the singer stands among those of the lessons.
    #[must_use]
    pub fn new(size: f32, rest: [f32; REST], place: &[f32]) -> Self {
        Self {
            size: held(size, 0.1, 10.0),
            mouth: Mouth::new(size),
            rest,
            place: place.to_vec(),
            bell: vec![1.0],
            calm: None,
        }
    }

    /// With held notes made calm, for a network whose tone shakes in them (`calm.rs`).
    #[must_use]
    pub fn calmed(mut self) -> Self {
        self.calm = Some(Bells::new());
        self
    }

    /// With a breath whose noise swells with the folds as people's does, for a network that does not say so: one
    /// that was taught by the strengths of its sound hears no difference (`folds.rs`).
    #[must_use]
    pub fn beating(mut self) -> Self {
        self.mouth.beats = true;
        self
    }

    /// With the chance that moves no faster than so many hertz, for a network that was taught so: each of its
    /// noises is the mean of its draws under a bell, half as strong at that speed as one that holds still.
    /// What is slowed is weaker, and is left so. With 0 nothing is slowed.
    #[must_use]
    pub fn slowed(mut self, hertz: f32) -> Self {
        self.bell = vec![1.0];
        if hertz > 0.0 {
            // No wider than a second: the bell has four of these to each side.
            let wide = libm::sqrtf(core::f32::consts::LN_2) / core::f32::consts::TAU / hertz;
            let wide = (wide * (RATE as f32 / HOP as f32)).min(50.0);
            let reach = libm::ceilf(4.0 * wide) as i32;
            let bell = (-reach..=reach).map(|k| exp(-0.5 * (k as f32 / wide) * (k as f32 / wide)));
            self.bell = bell.collect();
            let sum: f32 = self.bell.iter().sum();
            self.bell.iter_mut().for_each(|share| *share /= sum);
        }
        self
    }

    /// How large a network for this singer is, but for its nodes and layers.
    #[must_use]
    pub fn sizes(&self, nodes: usize, layers: usize) -> Sizes {
        Sizes {
            inputs: KNOWN + REST + MOVING + self.place.len(),
            nodes,
            layers,
            outputs: OUTPUTS,
        }
    }

    /// How a mouth that a [`crate::Poser`] gives stands in this singer: a larger one has all its
    /// resonances lower.
    #[must_use]
    pub fn standing(&self, mut pose: Pose) -> Pose {
        pose.peaks
            .iter_mut()
            .for_each(|peak| peak.hertz /= self.size);
        pose
    }

    /// A frame of the network's controls.
    fn controls(&self, wish: &Wish, life: &mut Life, controls: &mut [f32]) {
        let moving = life.next(&self.bell).map(|noise| noise * wish.life);
        let known = wish.known();
        let all = (known.iter())
            .chain(&self.rest)
            .chain(&moving)
            .chain(&self.place);
        controls.iter_mut().zip(all).for_each(|(c, v)| *c = *v);
    }
}

/// The noises that move, with the draws that those to come are made of.
#[derive(Debug)]
struct Life {
    chance: Chance,
    drawn: VecDeque<[f32; MOVING]>,
}

impl Life {
    /// The next frame's, each the sum of its draws by the shares of `bell`.
    fn next(&mut self, bell: &[f32]) -> [f32; MOVING] {
        while self.drawn.len() < bell.len() {
            let draws = core::array::from_fn(|_| self.chance.normal());
            self.drawn.push_back(draws);
        }
        let each = |n: usize| {
            let draws = self.drawn.iter().zip(bell);
            draws.map(|(draws, share)| draws[n] * share).sum()
        };
        let moving = core::array::from_fn(each);
        self.drawn.pop_front();
        moving
    }
}

/// Room for a voice's work: one for each thread, for any voice of the network.
#[derive(Debug)]
pub struct Desk {
    room: Room,
    controls: Vec<f32>,
    answers: Vec<f32>,
    bench: Bench,
}

impl Desk {
    /// Room for [`MOST_FRAMES`] at a time.
    #[must_use]
    pub fn new(network: &Network) -> Self {
        let sizes = network.sizes();
        Self {
            room: Room::new(network),
            controls: vec![0.0; MOST_FRAMES * sizes.inputs],
            answers: vec![0.0; MOST_FRAMES * sizes.outputs],
            bench: Bench::new(),
        }
    }
}

/// One voice in its song.
///
/// ```
/// use ascmearc_neural::{Desk, HOP, Network, Singer, Voice, Wish};
///
/// let singer = Singer::new(1.0, [0.0; 4], &[0.0; 16]);
/// let sizes = singer.sizes(16, 7); // of real weights, the file says how many
/// let network = Network::new(sizes, &vec![0.0; sizes.weights()]).expect("as many as asked for");
///
/// let song = 400; // frames, about two seconds
/// let (mut voice, mut desk) = (Voice::new(&network, song, 1), Desk::new(&network));
/// let wish = Wish {
///     hertz: 440.0,
///     level: 22.0,
///     bright: -12.0,
///     voiced: 1.0,
///     vowels: [1.0, 0.0, 0.0, 0.0, 0.0],
///     life: 1.0,
///     breath: 0.0,
/// };
/// let mut sound = [0.0; 8 * HOP];
/// for _ in 0..(song * HOP + Voice::late(&network, &singer)).div_ceil(sound.len()) {
///     voice.sing(&network, &singer, &[wish; 8], &mut sound, &mut desk);
/// }
/// ```
#[derive(Debug)]
pub struct Voice {
    song: usize,
    /// Frames wished for so far.
    next: usize,
    /// The song's last wish so far.
    last: Wish,
    hearing: Hearing,
    life: Life,
    /// The wishes that the network has not answered yet.
    waiting: VecDeque<Wish>,
    calm: Calm,
    sound: Sound,
}

impl Voice {
    /// Before a song of so many frames; `seed` for its breath and its life. A song is what is sung in
    /// one go, such as a breath of a piece: the next one is another voice's, of the same singer.
    #[must_use]
    pub fn new(network: &Network, song: usize, seed: u64) -> Self {
        Self {
            song,
            next: 0,
            last: Wish::NONE,
            hearing: Hearing::new(network),
            life: Life {
                chance: Chance(!seed),
                drawn: VecDeque::new(),
            },
            waiting: VecDeque::with_capacity(network.ahead() + MOST_FRAMES),
            calm: Calm::default(),
            sound: Sound::new(Chance(seed)),
        }
    }

    /// How many samples come before the middle of the song's first frame.
    #[must_use]
    pub fn late(network: &Network, singer: &Singer) -> usize {
        let calm = singer.calm.as_ref().map_or(0, |_| Calm::LATE);
        (network.ahead() + calm + LATE) * HOP + SPAN / 2
    }

    /// The same with its vowels moved, a colour for each of the song's frames from the first.
    ///
    /// # Panics
    ///
    /// When there are not as many as frames.
    #[must_use]
    pub fn coloured(mut self, colours: Vec<Colour>) -> Self {
        assert_eq!(colours.len(), self.song, "a colour for each frame");
        self.sound.tint = Tint::new(colours);
        self
    }

    /// The same with a tone for each of the song's frames from the first, in place of the instrument's
    /// own; a frame past the last, or with `None`, keeps that, in the same bits.
    #[must_use]
    pub fn toned(mut self, tones: Vec<Option<Arc<Tone>>>) -> Self {
        self.sound.tones = tones;
        self
    }

    /// Hears the next wishes and sings [`HOP`] samples for each, [`Voice::late`] behind. The wishes
    /// after the song's last frame count for nothing: go on until the sound is out.
    ///
    /// # Panics
    ///
    /// When there are more wishes than [`MOST_FRAMES`], `sound` is not [`HOP`] samples for each, or
    /// the voice, the singer, or the desk belongs to a network of other sizes.
    pub fn sing(
        &mut self,
        network: &Network,
        singer: &Singer,
        wishes: &[Wish],
        sound: &mut [f32],
        desk: &mut Desk,
    ) {
        let Sizes {
            inputs, outputs, ..
        } = network.sizes();
        assert_eq!(
            singer.sizes(0, 0).inputs,
            inputs,
            "a singer of this network"
        );
        assert_eq!(outputs, OUTPUTS, "a voice's network");
        assert_eq!(sound.len(), wishes.len() * HOP, "a hop for each wish");
        let controls = &mut desk.controls[..wishes.len() * inputs];
        let answers = &mut desk.answers[..wishes.len() * outputs];
        for (k, controls) in controls.chunks_exact_mut(inputs).enumerate() {
            if self.next + k < self.song {
                self.last = wishes[k].held();
            } else {
                // The last pitch goes on, for the last frames' sound to fade under.
                self.last.level = SILENCE;
            }
            self.waiting.push_back(self.last);
            singer.controls(&self.last, &mut self.life, controls);
        }
        // A calm voice's last sound comes later still, and needs no answer of its own.
        if singer.calm.is_none() || self.next < self.song + network.ahead() {
            self.hearing
                .step(network, self.song, controls, answers, &mut desk.room);
        }
        let frames = answers.as_chunks().0.iter().zip(sound.as_chunks_mut().0);
        for (answer, sound) in frames {
            self.next += 1;
            if self.next <= network.ahead() {
                sound.fill(0.0);
            } else if let Some(wish) = self.waiting.pop_front() {
                let frame = Frame {
                    hertz: wish.hertz,
                    level: wish.level,
                    breath: wish.breath,
                    answer: *answer,
                };
                let frame = match &singer.calm {
                    Some(bells) => self.calm.pass(bells, self.song, frame),
                    None => Some(frame),
                };
                match frame {
                    Some(frame) => {
                        (self.sound).push(&singer.mouth, frame, sound, &mut desk.bench);
                    }
                    None => sound.fill(0.0),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{hash, made_up};
    use crate::tract::partials;
    use crate::{BINS, Dip, Peak, Pose, RATE, SIZE, Transform};

    const SONG: usize = 300;
    const WISH: Wish = Wish {
        hertz: 440.0,
        level: 22.0,
        bright: -12.0,
        voiced: 1.0,
        vowels: [1.0, 0.0, 0.0, 0.0, 0.0],
        life: 1.0,
        breath: 0.0,
    };

    /// A song from its first frame's middle on, by weights of no meaning times `strength`.
    fn sung(strength: f32, frames: usize, wish: impl Fn(usize) -> Wish) -> Vec<f32> {
        sung_by(3, strength, frames, vec![], wish)
    }

    fn sung_by(
        layers: usize,
        strength: f32,
        frames: usize,
        colours: Vec<Colour>,
        wish: impl Fn(usize) -> Wish,
    ) -> Vec<f32> {
        let singer = Singer::new(1.05, [0.3, -1.0, 0.5, 1.2], &[0.5, -0.5]);
        let sizes = singer.sizes(20, layers);
        let mut weights = made_up(sizes.weights(), 1);
        weights.iter_mut().for_each(|w| *w *= strength);
        let network = Network::new(sizes, &weights).unwrap();
        let (mut voice, mut desk) = (Voice::new(&network, SONG, 7), Desk::new(&network));
        if !colours.is_empty() {
            voice = voice.coloured(colours);
        }
        let late = Voice::late(&network, &singer);
        let wishes: Vec<Wish> = (0..SONG + late.div_ceil(HOP)).map(wish).collect();
        let mut all = Vec::new();
        for wishes in wishes.chunks(frames) {
            let mut sound = vec![0.0; wishes.len() * HOP];
            voice.sing(&network, &singer, wishes, &mut sound, &mut desk);
            all.extend(sound);
        }
        all.split_off(late)
    }

    /// A clear mouth on an ah.
    fn ah() -> Pose {
        let peak = |hertz, width, level| Peak {
            hertz,
            width,
            level,
        };
        let dip = |hertz| Dip {
            hertz,
            gain: -1.0,
            q: 2.0,
        };
        Pose {
            hertz: 440.0,
            open: 0.6,
            round: 0.0,
            tilt: 3.0,
            lowpass: 9000.0,
            highpass: 40.0,
            gain: 0.0,
            peaks: [
                peak(800.0, 150.0, 0.0),
                peak(1300.0, 200.0, -4.0),
                peak(2800.0, 300.0, -10.0),
                peak(3900.0, 300.0, -12.0),
                peak(5000.0, 400.0, -15.0),
                peak(8000.0, 5000.0, -25.0),
            ],
            dips: [dip(1800.0), dip(4500.0), dip(7000.0)],
        }
    }

    /// `share` for each frame of the song.
    fn towards_ah(share: impl Fn(usize) -> f32) -> Vec<Colour> {
        let one = |frame| Colour {
            pose: ah(),
            share: share(frame),
        };
        (0..SONG).map(one).collect()
    }

    #[test]
    fn a_larger_singers_simple_mouth_is_lower_too() {
        let mut pose = Pose {
            hertz: 200.0,
            ..Pose::default()
        };
        pose.peaks[1].hertz = 1200.0;
        let stands = Singer::new(1.2, [0.0; REST], &[]).standing(pose);
        assert!((stands.peaks[1].hertz - 1000.0).abs() < 0.01);
        assert_eq!(stands.hertz, 200.0);
    }

    /// A bell of 20 Hz, and what goes through it: weaker by as much as the bell says, and slower.
    #[test]
    fn a_slowed_chance_moves_slowly() {
        let singer = Singer::new(1.0, [0.0; REST], &[]);
        assert_eq!(singer.clone().slowed(0.0).bell, [1.0]);
        let bell = singer.slowed(20.0).bell;
        let half = [0.300_39, 0.226_24, 0.096_66, 0.023_42, 0.003_22, 0.000_25];
        for (k, share) in half.into_iter().enumerate() {
            for share_there in [bell[6 - k], bell[6 + k]] {
                assert!((share_there - share).abs() < 2e-5, "{k}: {share_there}");
            }
        }
        assert_eq!(bell.len(), 13);
        let noise = |bell: &[f32]| -> Vec<f32> {
            let (chance, drawn) = (Chance(3), VecDeque::new());
            let mut life = Life { chance, drawn };
            (0..20_000).map(|_| life.next(bell)[1]).collect()
        };
        let mean = |noise: &[f32], by: usize| {
            let each = noise.iter().zip(&noise[by..]);
            each.map(|(a, b)| a * b).sum::<f32>() / noise.len() as f32
        };
        let (quick, slow) = (noise(&[1.0]), noise(&bell));
        assert!((mean(&quick, 0) - 1.0).abs() < 0.03 && mean(&quick, 1).abs() < 0.03);
        assert!((libm::sqrtf(mean(&slow, 0)) - 0.461).abs() < 0.01);
        assert!((0.8..0.92).contains(&(mean(&slow, 1) / mean(&slow, 0))));
    }

    #[test]
    fn a_colour_reaches_its_own_frame() {
        const FROM: usize = 100;
        let colours = towards_ah(|frame| if frame < FROM { 0.0 } else { 1.0 });
        let plain = sung(1.0, 8, |_| WISH);
        let coloured = sung_by(3, 1.0, 8, colours, |_| WISH);
        let first = plain.iter().zip(&coloured).position(|(a, b)| a != b);
        // A frame sounds from half a span before its middle on.
        let sounds = FROM * HOP - SPAN / 2;
        assert!(
            (sounds..sounds + HOP).contains(&first.unwrap()),
            "{first:?}"
        );
    }

    #[test]
    fn a_coloured_vowel_is_the_clear_mouths_in_the_tone_and_in_the_breath() {
        // In dB, the strengths about a held note's first partials.
        let heard = |breath, colours| {
            let sound = sung_by(3, 0.0, 8, colours, |_| Wish { breath, ..WISH });
            let power = powers(&sound);
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12].map(|n| {
                let at = (n as f32 * 440.0 * SIZE as f32 / RATE as f32).round() as usize;
                10.0 * power[at - 3..=at + 3].iter().sum::<f32>().log10()
            })
        };
        let plain = heard(-60.0, vec![]);
        let clear = heard(-60.0, towards_ah(|_| 1.0));
        let sure = partials(&ah(), 440.0).map(|power| 10.0 * power.log10());
        // How the partials stand to each other; between two of them the way has a corner at each, so
        // one that stands out loses a little.
        let same = |ours: [f32; 12], sure: [f32; 12]| {
            let apart: [f32; 12] = core::array::from_fn(|n| ours[n] - sure[n]);
            let mean = apart.iter().sum::<f32>() / 12.0;
            assert!(
                apart.iter().all(|apart| (apart - mean).abs() < 0.6),
                "{ours:?} for {sure:?}"
            );
        };
        same(clear, core::array::from_fn(|n| sure[n]));
        // With so much breath nothing of the tone is left.
        let (windy, clear_wind) = (heard(60.0, vec![]), heard(60.0, towards_ah(|_| 1.0)));
        let more = |a: [f32; 12], b: [f32; 12]| core::array::from_fn(|n| a[n] - b[n]);
        same(more(clear_wind, windy), more(clear, plain));
    }

    /// The strengths of the bins in the middle of a song.
    fn powers(sound: &[f32]) -> Vec<f32> {
        let (mut re, mut im) = ([0.0; BINS], [0.0; BINS]);
        let mut middle = sound[SONG / 2 * HOP..][..SIZE].to_vec();
        for (i, v) in middle.iter_mut().enumerate() {
            *v *= (core::f32::consts::PI * i as f32 / SIZE as f32)
                .sin()
                .powi(2);
        }
        Transform::new().forward(&middle, &mut re, &mut im);
        re.iter().zip(&im).map(|(a, b)| a * a + b * b).collect()
    }

    /// Of a held note, sung with next to no breath.
    fn spectrum(level: f32) -> Vec<f32> {
        let breath = -60.0;
        powers(&sung(0.0, 8, |_| Wish {
            level,
            breath,
            ..WISH
        }))
    }

    #[test]
    fn it_sings_the_pitch_and_the_loudness_wished_for() {
        let a4 = spectrum(22.0);
        let at = |bin: usize| bin as f32 * RATE as f32 / SIZE as f32;
        let near = |bin: usize| (at(bin) / 440.0 - (at(bin) / 440.0).round()).abs() < 0.15;
        let all: f32 = a4.iter().sum();
        let partials: f32 = (0..BINS).filter(|k| near(*k)).map(|k| a4[k]).sum();
        assert!(
            partials > 0.999 * all,
            "{partials} of {all} in the partials"
        );
        let louder: f32 = (spectrum(32.0).iter()).sum();
        let more = 10.0 * (louder / all).log10();
        assert!((more - 10.0).abs() < 0.01, "{more} dB louder");
    }

    #[test]
    fn a_wish_that_makes_no_sense_neither_reaches_the_ears_nor_silences_the_voice() {
        for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for wrong in [
                Wish { hertz: x, ..WISH },
                Wish { level: x, ..WISH },
                Wish { bright: x, ..WISH },
                Wish { voiced: x, ..WISH },
                Wish {
                    vowels: [0.0, x, 0.0, 0.0, 0.0],
                    ..WISH
                },
                Wish { life: x, ..WISH },
                Wish { breath: x, ..WISH },
            ] {
                let sound = sung(0.3, 8, |frame| if frame == 100 { wrong } else { WISH });
                assert!(sound.iter().all(|x| x.is_finite()), "{wrong:?}");
                for (k, some) in sound[..SONG * HOP].chunks(10 * HOP).enumerate() {
                    let power = some.iter().map(|x| x * x).sum::<f32>() / some.len() as f32;
                    assert!(power > 1e-7, "{power} at {k} with {wrong:?}");
                }
            }
        }
    }

    #[test]
    fn wishes_after_the_songs_end_change_nothing() {
        let other = Wish {
            hertz: 100.0,
            level: 40.0,
            vowels: [0.0, 1.0, 0.0, 0.0, 0.0],
            ..WISH
        };
        for layers in [0, 3] {
            let song = sung_by(layers, 0.3, 8, vec![], |_| WISH);
            let then = |frame| if frame < SONG { WISH } else { other };
            assert!(
                song == sung_by(layers, 0.3, 8, vec![], then),
                "{layers} layers"
            );
        }
    }

    #[test]
    fn the_same_bits_everywhere_and_whatever_is_asked_at_once() {
        // Up and down through two octaves and in and out of silence; `at` is a whole number.
        let wish = |frame: usize| {
            let at = (frame % 200).abs_diff(100) as f32;
            Wish {
                hertz: 220.0 + 6.0 * at,
                level: if frame % 90 < 30 {
                    -60.0
                } else {
                    14.0 + 0.125 * at
                },
                vowels: [0.5, 0.25, 0.25, 0.0, 0.0],
                breath: 3.0,
                ..WISH
            }
        };
        for frames in [1, 8, MOST_FRAMES] {
            let hash = hash(&sung(0.3, frames, wish));
            assert_eq!(
                hash, 0x68d8_6b1e_2323_8102,
                "{frames} frames at once: {hash:#x}"
            );
        }
    }

    /// Calm or not, a song begins and ends where it did, in the same bits whatever is asked at once.
    #[test]
    fn a_calm_voice_keeps_its_place() {
        let singer = Singer::new(1.0, [0.0; REST], &[0.5, -0.5]);
        let sizes = singer.sizes(20, 3);
        let mut weights = made_up(sizes.weights(), 1);
        weights.iter_mut().for_each(|w| *w *= 0.3);
        let network = Network::new(sizes, &weights).unwrap();
        let sing = |singer: &Singer, frames: usize| {
            let late = Voice::late(&network, singer);
            let (mut voice, mut desk) = (Voice::new(&network, SONG, 7), Desk::new(&network));
            let mut all = Vec::new();
            while all.len() < late + SONG * HOP {
                let mut sound = vec![0.0; frames * HOP];
                voice.sing(&network, singer, &vec![WISH; frames], &mut sound, &mut desk);
                all.extend(sound);
            }
            all[late..late + SONG * HOP].to_vec()
        };
        let calm = singer.clone().calmed();
        let (plain, one) = (sing(&singer, 8), sing(&calm, 1));
        for frames in [8, MOST_FRAMES] {
            assert!(one == sing(&calm, frames), "{frames} frames at once");
        }
        let loud = |sound: &[f32]| sound.iter().map(|v| v * v).sum::<f32>();
        for part in [0..HOP * 20, HOP * (SONG - 20)..HOP * SONG] {
            let share = loud(&one[part.clone()]) / loud(&plain[part]);
            assert!((0.5..2.0).contains(&share), "as loud at its ends: {share}");
        }
        assert!(one != plain, "it does something");
    }
}
