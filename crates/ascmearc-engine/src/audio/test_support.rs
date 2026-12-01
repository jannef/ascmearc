//! What the mixer's tests share: the design's own numbers, a mixer ready to sound, and a way
//! to run one in any cut into blocks.

use super::mix::{Command, Mixer, Play};
use super::stream::{Start, StreamEvent};
use crate::frontend::{BUS_ALERTS, BUS_WORLD, BUSES, MixParams};
use ascmearc_synth::{Curve, Layer, Move, Sound, Voice, Wave};

/// The mix file's numbers as the design has them (docs/design/audio.md §3.5).
pub(crate) fn params() -> MixParams {
    let mut ducked = [true; BUSES];
    ducked[usize::from(BUS_ALERTS)] = false;
    MixParams {
        voices: 24,
        streams: 48,
        steal_fade: 0.008,
        smooth: 0.02,
        duck_attack: 0.01,
        duck_release: 0.4,
        ducked,
        // −1 dBFS.
        limiter_ceiling: 0.891_250_9,
        limiter_lookahead: 0.0015,
        limiter_release: 0.08,
    }
}

/// A mixer at `rate` with [`params`] and every level at 1, arrived.
pub(crate) fn mixer(rate: u32) -> Mixer {
    mixer_with(rate, params())
}

pub(crate) fn mixer_with(rate: u32, params: MixParams) -> Mixer {
    let mut mixer = Mixer::new(rate);
    // The levels before the numbers: with no smoothing time yet they are there at once.
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    mixer.command(Command::Mix(params));
    mixer
}

/// Puts `samples` in `slot`.
pub(crate) fn buffer(mixer: &mut Mixer, slot: u16, samples: &[f32]) {
    let refused = mixer.command(Command::Buffer {
        slot,
        samples: samples.into(),
    });
    assert!(refused.is_none(), "slot {slot} was held");
}

/// A play of `slot` on the world's bus, hard left (so the left channel is the buffer times
/// the gain and the right is silence), ducking nothing.
pub(crate) fn play(slot: u16) -> Play {
    Play {
        slot,
        delay: 0,
        gain: 1.0,
        pan: -1.0,
        bus: BUS_WORLD,
        priority: 5,
        group: u32::from(slot),
        instances: 8,
        duck: 1.0,
    }
}

/// The next `frames` frames, in blocks of `block` frames.
pub(crate) fn run(mixer: &mut Mixer, frames: usize, block: usize) -> Vec<[f32; 2]> {
    let mut out = vec![0.0; frames * 2];
    for piece in out.chunks_mut(block * 2) {
        mixer.process(piece);
    }
    out.as_chunks::<2>().0.to_vec()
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

/// A patch: a sine at `freq` held for `hold` seconds.
pub(crate) fn tone(freq: f64, hold: f64) -> Sound {
    Sound {
        layers: vec![Layer {
            freq: Some(Move::fixed(freq)),
            attack: 0.002,
            hold,
            decay: 0.01,
            curve: Curve::Linear,
            ..Layer::new(Wave::Sine)
        }],
    }
}

/// A stream event that starts `sound` at frame `at`, hard left on the music bus's track 0, at
/// half its level (a patch's full scale is over the limiter's ceiling).
pub(crate) fn start(mixer: &Mixer, at: u64, key: u32, sound: &Sound) -> StreamEvent {
    StreamEvent {
        at,
        change: super::stream::Change::Start(Start {
            key,
            voice: Voice::new(sound, mixer.rate(), u64::from(key)).expect("a sound"),
            bus: crate::frontend::BUS_MUSIC,
            track: 0,
            gain: 0.5,
            pan: -1.0,
            priority: 5,
            group: key,
            instances: 8,
        }),
    }
}

/// Something done to a mixer on a frame of its clock.
// A stream event is large by value, as it is in the mixer.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Step {
    Play(Play),
    Levels(f32, [f32; BUSES]),
    Hush(bool),
    Stop,
    Stream(StreamEvent),
}

/// Runs `script` (frames in order) and `frames` frames in all, in blocks of the sizes of
/// `blocks`, taken in turn; a block is cut short at a step's frame, as an output's commands
/// come between blocks.
pub(crate) fn run_script(
    mixer: &mut Mixer,
    script: Vec<(u64, Step)>,
    frames: usize,
    blocks: &[usize],
) -> Vec<f32> {
    let mut out = vec![0.0; frames * 2];
    let mut script = script.into_iter().peekable();
    let (mut done, mut turn) = (0, 0);
    while done < frames {
        while let Some((_, step)) = script.next_if(|(at, _)| *at as usize <= done) {
            match step {
                Step::Play(play) => drop(mixer.command(Command::Play(play))),
                Step::Levels(master, buses) => {
                    drop(mixer.command(Command::Levels { master, buses }));
                }
                Step::Hush(hushed) => drop(mixer.command(Command::Hush(hushed))),
                Step::Stop => drop(mixer.command(Command::Stop)),
                Step::Stream(event) => assert!(mixer.stream(event)),
            }
        }
        let mut count = blocks[turn % blocks.len()].min(frames - done);
        turn += 1;
        if let Some((at, _)) = script.peek() {
            count = count.min(*at as usize - done);
        }
        mixer.process(&mut out[done * 2..(done + count) * 2]);
        done += count;
    }
    out
}
