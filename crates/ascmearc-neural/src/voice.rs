//! A singer, or a player of an instrument that holds its notes, from what is wished of them to
//! their sound.

use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

use crate::chance::Chance;
use crate::network::{Hearing, MOST_FRAMES, Network, Room, Sizes};
use crate::sound::{Bench, Frame, HOP, LATE, Mouth, OUTPUTS, SPAN, Sound, ZERO};

/// Kinds of vowel a wish is mixed of.
pub const VOWELS: usize = 5;
/// Noises that hold still through a song.
pub const REST: usize = 4;
/// Noises that move from frame to frame, for the life in the voice.
const MOVING: usize = 4;

/// What is wished of a voice for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    /// The pitch, never 0: where nothing sounds, the pitch on the way to the next note.
    pub hertz: f32,
    /// How loud, in dB as the lessons count them: about 22 in the middle of a voice's range, and
    /// −60 for silence.
    pub level: f32,
    /// How bright, in dB as the lessons count them.
    pub bright: f32,
    /// 1 where the folds sound, 0 where only breath does.
    pub voiced: f32,
    /// The shares of the vowels the lessons were sung on. They sum to 1.
    pub vowels: [f32; VOWELS],
    /// How much of the chance that moves reaches the network, 1 for all of it.
    pub life: f32,
    /// dB laid on the breath.
    pub breath: f32,
}

/// Who sings: shared by all voices of the same singer.
#[derive(Clone, Debug)]
pub struct Singer {
    mouth: Mouth,
    rest: [f32; REST],
    place: Vec<f32>,
}

impl Singer {
    /// `size` is the mouth's against the one the lessons knew, `rest` the noises that hold still,
    /// `place` where the singer stands among those of the lessons.
    #[must_use]
    pub fn new(size: f32, rest: [f32; REST], place: &[f32]) -> Self {
        Self {
            mouth: Mouth::new(size),
            rest,
            place: place.to_vec(),
        }
    }

    /// How large a network for this singer is, but for its nodes and layers.
    #[must_use]
    pub fn sizes(&self, nodes: usize, layers: usize) -> Sizes {
        Sizes {
            inputs: 4 + VOWELS + REST + MOVING + self.place.len(),
            nodes,
            layers,
            outputs: OUTPUTS,
        }
    }

    /// A frame of the network's controls.
    fn controls(&self, wish: &Wish, chance: &mut Chance, controls: &mut [f32]) {
        let known = [
            libm::log2f(wish.hertz / 440.0),
            (wish.level - ZERO) / 20.0,
            wish.bright / 10.0,
            wish.voiced,
        ];
        let moving: [f32; MOVING] = core::array::from_fn(|_| chance.normal() * wish.life);
        let all = known
            .iter()
            .chain(&wish.vowels)
            .chain(&self.rest)
            .chain(&moving)
            .chain(&self.place);
        controls.iter_mut().zip(all).for_each(|(c, v)| *c = *v);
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
/// for _ in 0..(song + Voice::late(&network) / HOP + 1) / 8 {
///     voice.sing(&network, &singer, &[wish; 8], &mut sound, &mut desk);
/// }
/// ```
#[derive(Clone, Debug)]
pub struct Voice {
    song: usize,
    /// Frames wished for so far.
    next: usize,
    hearing: Hearing,
    life: Chance,
    /// The wishes that the network has not answered yet.
    waiting: VecDeque<Wish>,
    sound: Sound,
}

impl Voice {
    /// Before a song of so many frames; `seed` for its breath and its life.
    #[must_use]
    pub fn new(network: &Network, song: usize, seed: u64) -> Self {
        Self {
            song,
            next: 0,
            hearing: Hearing::new(network),
            life: Chance(!seed),
            waiting: VecDeque::with_capacity(network.ahead() + MOST_FRAMES),
            sound: Sound::new(Chance(seed)),
        }
    }

    /// How many samples come before the middle of the song's first frame.
    #[must_use]
    pub fn late(network: &Network) -> usize {
        (network.ahead() + LATE) * HOP + SPAN / 2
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
        for (wish, controls) in wishes.iter().zip(controls.chunks_exact_mut(inputs)) {
            singer.controls(wish, &mut self.life, controls);
        }
        self.hearing
            .step(network, self.song, controls, answers, &mut desk.room);
        let frames = answers.as_chunks().0.iter().zip(sound.as_chunks_mut().0);
        for (wish, (answer, sound)) in wishes.iter().zip(frames) {
            // After the end the last pitch goes on, for the last frames' sound to fade under.
            let wish = match self.waiting.back() {
                Some(last) if self.next >= self.song => Wish {
                    level: -60.0,
                    ..*last
                },
                _ => *wish,
            };
            self.waiting.push_back(wish);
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
                self.sound
                    .push(&singer.mouth, frame, sound, &mut desk.bench);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{hash, made_up};
    use crate::{BINS, RATE, SIZE, Transform};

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
        let singer = Singer::new(1.05, [0.3, -1.0, 0.5, 1.2], &[0.5, -0.5]);
        let sizes = singer.sizes(20, 3);
        let mut weights = made_up(sizes.weights(), 1);
        weights.iter_mut().for_each(|w| *w *= strength);
        let network = Network::new(sizes, &weights).unwrap();
        let (mut voice, mut desk) = (Voice::new(&network, SONG, 7), Desk::new(&network));
        let late = Voice::late(&network);
        let wishes: Vec<Wish> = (0..SONG + late.div_ceil(HOP)).map(wish).collect();
        let mut all = Vec::new();
        for wishes in wishes.chunks(frames) {
            let mut sound = vec![0.0; wishes.len() * HOP];
            voice.sing(&network, &singer, wishes, &mut sound, &mut desk);
            all.extend(sound);
        }
        all.split_off(late)
    }

    /// The strengths of the bins of a held note's middle, sung with next to no breath.
    fn spectrum(level: f32) -> Vec<f32> {
        let breath = -60.0;
        let sound = sung(0.0, 8, |_| Wish {
            level,
            breath,
            ..WISH
        });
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
    fn the_same_bits_everywhere_and_whatever_is_asked_at_once() {
        // Up and down through two octaves and in and out of silence; `at` is a whole number.
        let wish = |frame: usize| {
            let at = (frame % 200).abs_diff(100) as f32;
            Wish {
                hertz: 220.0 + 6.0 * at,
                level: if frame % 90 < 10 {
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
                hash, 0xd8d3_f8d0_e01d_4e36,
                "{frames} frames at once: {hash:#x}"
            );
        }
    }
}
