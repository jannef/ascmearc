//! What the mixer's tests share: the design's own numbers, a mixer ready to sound, buffers
//! handed to it as the set-up thread hands them, and a way to run one in any cut into blocks.

use super::mix::{Command, Supply};
use crate::frontend::{BUS_ALERTS, BUS_WORLD, BUSES, MixParams, Play, Speakers};
use std::sync::Arc;

/// The desktop's mixer: buffers by reference, the set-up thread holding the other.
pub(crate) type Mixer = super::mix::Mixer<Arc<[f32]>>;

/// The mix file's numbers as the design has them (docs/design/audio.md §3.5).
pub(crate) fn params() -> MixParams {
    let mut spares = [false; BUSES];
    spares[usize::from(BUS_ALERTS)] = true;
    MixParams {
        voices: 24,
        steal_fade: 0.008,
        smooth: 0.02,
        duck_attack: 0.01,
        duck_release: 0.4,
        spares,
        // −1 dBFS.
        limiter_ceiling: 0.891_250_9,
        limiter_lookahead: 0.0015,
        limiter_release: 0.08,
        wake: 0.25,
        cache_mb: 32.0,
        resume_fade: 0.25,
        music_kib: 16384,
        ahead: crate::frontend::RenderAhead::OFF,
    }
}

/// A mixer at `rate` on a stereo device with [`params`] and every level at 1, arrived.
pub(crate) fn mixer(rate: u32) -> Mixer {
    mixer_with(rate, params())
}

pub(crate) fn mixer_with(rate: u32, params: MixParams) -> Mixer {
    mixer_on(rate, 2, params)
}

/// A mixer at `rate` on a device of `channels` channels, in the count's own layout.
pub(crate) fn mixer_on(rate: u32, channels: usize, params: MixParams) -> Mixer {
    device(rate, channels, Speakers::Auto, params)
}

/// A mixer at `rate` on a device of `channels` channels in the layout `speakers` makes there,
/// from the start (with no numbers yet, a layout is taken at once, with nothing to fade).
pub(crate) fn device(rate: u32, channels: usize, speakers: Speakers, params: MixParams) -> Mixer {
    let mut mixer = Mixer::new(rate, channels).expect("a rate and channels a mixer takes");
    mixer.command(Command::Speakers(speakers));
    // The levels before the numbers: with no smoothing time yet they are there at once.
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    mixer.command(Command::Mix(params));
    mixer
}

/// Puts the planes (one or two channels, and the feed if `feed`) under `number`.
pub(crate) fn planes(mixer: &mut Mixer, number: u32, planes: &[&[f32]], lfe: bool) {
    let samples: Vec<f32> = planes
        .iter()
        .flat_map(|plane| plane.iter().copied())
        .collect();
    let channels = (planes.len() - usize::from(lfe)) as u8;
    let supply = Supply::Buffer {
        number,
        channels,
        lfe,
        samples: samples.into(),
    };
    let refused = mixer.counts().refused;
    assert!(mixer.supply(supply).is_ok());
    assert_eq!(mixer.counts().refused, refused, "buffer {number} was taken");
}

/// Puts mono `samples` under `number`.
pub(crate) fn buffer(mixer: &mut Mixer, number: u32, samples: &[f32]) {
    planes(mixer, number, &[samples], false);
}

/// A play of `number` on the world's bus, hard left (so the left channel is the buffer times
/// the gain and the right is silence), ducking nothing.
pub(crate) fn play(number: u32) -> Play {
    Play {
        buffer: number,
        delay: 0.0,
        gain: 1.0,
        pan: -1.0,
        width: 1.0,
        bus: BUS_WORLD,
        priority: 5,
        group: number,
        instances: 8,
        duck: 1.0,
    }
}

/// `frames` frames at `rate` Hz, as the seconds a play's delay is written in.
pub(crate) fn seconds(frames: u32, rate: u32) -> f32 {
    (f64::from(frames) / f64::from(rate)) as f32
}

/// The next `frames` frames, interleaved, in blocks of `block` frames.
pub(crate) fn run_device(mixer: &mut Mixer, frames: usize, block: usize) -> Vec<f32> {
    let channels = mixer.channels();
    let mut out = vec![0.0; frames * channels];
    for piece in out.chunks_mut(block * channels) {
        mixer.process(piece);
    }
    out
}

/// The next `frames` frames of a stereo device, in blocks of `block` frames.
pub(crate) fn run(mixer: &mut Mixer, frames: usize, block: usize) -> Vec<[f32; 2]> {
    assert_eq!(mixer.channels(), 2);
    run_device(mixer, frames, block).as_chunks::<2>().0.to_vec()
}

/// The left channel.
pub(crate) fn left(frames: &[[f32; 2]]) -> Vec<f32> {
    frames.iter().map(|frame| frame[0]).collect()
}

/// The largest difference between two frames in a row, on the left.
pub(crate) fn largest_step(frames: &[[f32; 2]]) -> f32 {
    (frames.windows(2))
        .map(|pair| (pair[1][0] - pair[0][0]).abs())
        .fold(0.0, f32::max)
}

/// A hash of samples' bits (FNV-1a, 64 bits): the same on every platform.
pub(crate) fn hash(samples: &[f32]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for sample in samples {
        for byte in sample.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// Something done to a mixer on a frame of its clock.
pub(crate) enum Step {
    Play(Play),
    Levels(f32, [f32; BUSES]),
    Hush(bool),
    Speakers(Speakers),
    Stop,
}

/// Runs `script` (frames in order) and `frames` frames in all, in blocks of the sizes of
/// `blocks`, taken in turn; a block is cut short at a step's frame, as an output's commands
/// come between blocks. The output is interleaved.
pub(crate) fn run_script(
    mixer: &mut Mixer,
    script: Vec<(u64, Step)>,
    frames: usize,
    blocks: &[usize],
) -> Vec<f32> {
    let channels = mixer.channels();
    let mut out = vec![0.0; frames * channels];
    let mut script = script.into_iter().peekable();
    let (mut done, mut turn) = (0, 0);
    while done < frames {
        while let Some((_, step)) = script.next_if(|(at, _)| *at as usize <= done) {
            mixer.command(match step {
                Step::Play(play) => Command::Play(play),
                Step::Levels(master, buses) => Command::Levels { master, buses },
                Step::Hush(hushed) => Command::Hush(hushed),
                Step::Speakers(speakers) => Command::Speakers(speakers),
                Step::Stop => Command::Stop,
            });
        }
        let mut count = blocks[turn % blocks.len()].min(frames - done);
        turn += 1;
        if let Some((at, _)) = script.peek() {
            count = count.min(*at as usize - done);
        }
        mixer.process(&mut out[done * channels..(done + count) * channels]);
        done += count;
    }
    out
}
