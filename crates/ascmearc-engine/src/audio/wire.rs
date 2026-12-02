//! The mixer's commands as words (docs/design/audio.md §6.6): how the web's page hands a
//! frame's [`Command`]s to the worklet, where the same [`Mixer`](super::Mixer) runs in wasm.
//! The page's [`Feed`](super::Feed) says what to send, as on the desktop; each command is
//! written here as a few `u32` words (a number's bits, as they are), posted on the node's port,
//! and read back in the worklet's module. Plain values only: no sample is ever written.
//!
//! The stream commands (docs/design/music.md §11.4) cross the same way, on their own road: the
//! page posts them to the worker, which passes each on to the worklet in order, behind the
//! piece it names ([`write_stream`], [`read_stream`]). A `Load` is not written: its bytes go
//! as bytes.
//!
//! A command is a tag word and its fields in a fixed order. A batch that ends in the middle of
//! one, or holds a tag that is not one of these, is read up to there and no further: a
//! command that cannot be read whole is not done.

use super::mix::Command;
use crate::frontend::{BUSES, Mark, MixParams, Play, RenderAhead, Speakers, StreamCommand};

const MIX: u32 = 1;
const LEVELS: u32 = 2;
const HUSH: u32 = 3;
const SPEAKERS: u32 = 4;
const PLAY: u32 = 5;
const STOP: u32 = 6;
const STREAM_PLAY: u32 = 16;
const STREAM_GAIN: u32 = 17;
const STREAM_SET: u32 = 18;
const STREAM_STOP: u32 = 19;
const STREAM_FORGET: u32 = 20;

/// The most words one command takes.
pub const LONGEST: usize = 17;

const SPEAKER_KINDS: [Speakers; 7] = [
    Speakers::Auto,
    Speakers::Mono,
    Speakers::Stereo,
    Speakers::TwoOne,
    Speakers::Quad,
    Speakers::FiveOne,
    Speakers::SevenOne,
];

/// Writes `command` at the end of `words`.
pub fn write(command: Command, words: &mut Vec<u32>) {
    let f = f32::to_bits;
    match command {
        Command::Mix(mix) => {
            let spares = (mix.spares.iter().enumerate())
                .fold(0, |bits, (bus, &spared)| bits | (u32::from(spared) << bus));
            words.extend([
                MIX,
                mix.voices,
                f(mix.steal_fade),
                f(mix.smooth),
                f(mix.duck_attack),
                f(mix.duck_release),
                spares,
                f(mix.limiter_ceiling),
                f(mix.limiter_lookahead),
                f(mix.limiter_release),
                f(mix.wake),
                f(mix.cache_mb),
                f(mix.resume_fade),
                mix.music_kib,
                f(mix.ahead.lead),
                mix.ahead.spare_cores,
                mix.ahead.most_threads,
            ]);
        }
        Command::Levels { master, buses } => {
            words.extend([LEVELS, f(master)]);
            words.extend(buses.map(f));
        }
        Command::Hush(hushed) => words.extend([HUSH, u32::from(hushed)]),
        Command::Speakers(speakers) => {
            let index = SPEAKER_KINDS.iter().position(|&kind| kind == speakers);
            words.extend([SPEAKERS, index.unwrap_or(0) as u32]);
        }
        Command::Play(play) => words.extend([
            PLAY,
            play.buffer,
            f(play.delay),
            f(play.gain),
            f(play.pan),
            f(play.width),
            u32::from(play.bus),
            u32::from(play.priority),
            play.group,
            u32::from(play.instances),
            f(play.duck),
        ]),
        Command::Stop => words.push(STOP),
    }
}

/// Reads the first command of `words`, and how many words it took; `None` if they do not
/// begin with a whole command. A byte field written wider than a byte is refused, so that a
/// word cannot become a smaller number than it says.
pub fn read(words: &[u32]) -> Option<(Command, usize)> {
    let f = |i: usize| words.get(i).copied().map(f32::from_bits);
    let u = |i: usize| words.get(i).copied();
    let byte = |i: usize| u(i).and_then(|word| u8::try_from(word).ok());
    let command = match *words.first()? {
        MIX => {
            let spares = u(6)?;
            Command::Mix(MixParams {
                voices: u(1)?,
                steal_fade: f(2)?,
                smooth: f(3)?,
                duck_attack: f(4)?,
                duck_release: f(5)?,
                spares: std::array::from_fn(|bus| spares >> bus & 1 == 1),
                limiter_ceiling: f(7)?,
                limiter_lookahead: f(8)?,
                limiter_release: f(9)?,
                wake: f(10)?,
                cache_mb: f(11)?,
                resume_fade: f(12)?,
                music_kib: u(13)?,
                ahead: RenderAhead {
                    lead: f(14)?,
                    spare_cores: u(15)?,
                    most_threads: u(16)?,
                },
            })
        }
        LEVELS => {
            let mut buses = [0.0; BUSES];
            for (bus, level) in buses.iter_mut().enumerate() {
                *level = f(2 + bus)?;
            }
            Command::Levels {
                master: f(1)?,
                buses,
            }
        }
        HUSH => Command::Hush(match u(1)? {
            0 => false,
            1 => true,
            _ => return None,
        }),
        SPEAKERS => Command::Speakers(*SPEAKER_KINDS.get(u(1)? as usize)?),
        PLAY => Command::Play(Play {
            buffer: u(1)?,
            delay: f(2)?,
            gain: f(3)?,
            pan: f(4)?,
            width: f(5)?,
            bus: byte(6)?,
            priority: byte(7)?,
            group: u(8)?,
            instances: byte(9)?,
            duck: f(10)?,
        }),
        STOP => Command::Stop,
        _ => return None,
    };
    let length = match command {
        Command::Mix(_) => 17,
        Command::Levels { .. } => 2 + BUSES,
        Command::Hush(_) | Command::Speakers(_) => 2,
        Command::Play(_) => 11,
        Command::Stop => 1,
    };
    Some((command, length))
}

/// Every whole command of `words`, in order, to `apply`; reading stops at the first that is
/// not one. How many were read.
pub fn read_all(mut words: &[u32], mut apply: impl FnMut(Command)) -> usize {
    let mut count = 0;
    while let Some((command, length)) = read(words) {
        apply(command);
        words = &words[length..];
        count += 1;
    }
    count
}

/// Writes a stream command at the end of `words`; `false` for a `Load`, which is not written.
pub fn write_stream(command: &StreamCommand, words: &mut Vec<u32>) -> bool {
    let f = f32::to_bits;
    match *command {
        StreamCommand::Load { .. } => return false,
        StreamCommand::Play {
            slot,
            piece,
            bus,
            gain,
            fade,
            at,
        } => {
            // The mark, if any: a word that says so, then its two halves, low word first.
            let [a, b] = at.map_or([0; 2], |mark| mark.0);
            let half = |x: u64| [x as u32, (x >> 32) as u32];
            let ([a0, a1], [b0, b1]) = (half(a), half(b));
            words.extend([
                STREAM_PLAY,
                u32::from(slot),
                piece,
                u32::from(bus),
                f(gain),
                f(fade),
                u32::from(at.is_some()),
                a0,
                a1,
                b0,
                b1,
            ]);
        }
        StreamCommand::Gain { slot, gain, over } => {
            words.extend([STREAM_GAIN, u32::from(slot), f(gain), f(over)]);
        }
        StreamCommand::Set {
            slot,
            control,
            value,
        } => words.extend([STREAM_SET, u32::from(slot), u32::from(control), f(value)]),
        StreamCommand::Stop { slot, fade } => words.extend([STREAM_STOP, u32::from(slot), f(fade)]),
        StreamCommand::Forget { piece } => words.extend([STREAM_FORGET, piece]),
    }
    true
}

/// Reads the first stream command of `words`, and how many words it took, as [`read`] does.
pub fn read_stream(words: &[u32]) -> Option<(StreamCommand, usize)> {
    let f = |i: usize| words.get(i).copied().map(f32::from_bits);
    let u = |i: usize| words.get(i).copied();
    let byte = |i: usize| u(i).and_then(|word| u8::try_from(word).ok());
    Some(match *words.first()? {
        STREAM_PLAY => {
            let long = |i: usize| Some(u64::from(u(i)?) | u64::from(u(i + 1)?) << 32);
            // Every word is read, a mark or not: a command cut short is not done.
            let mark = Mark([long(7)?, long(9)?]);
            let at = match u(6)? {
                0 => None,
                1 => Some(mark),
                _ => return None,
            };
            (
                StreamCommand::Play {
                    slot: byte(1)?,
                    piece: u(2)?,
                    bus: byte(3)?,
                    gain: f(4)?,
                    fade: f(5)?,
                    at,
                },
                11,
            )
        }
        STREAM_GAIN => (
            StreamCommand::Gain {
                slot: byte(1)?,
                gain: f(2)?,
                over: f(3)?,
            },
            4,
        ),
        STREAM_SET => (
            StreamCommand::Set {
                slot: byte(1)?,
                control: u16::try_from(u(2)?).ok()?,
                value: f(3)?,
            },
            4,
        ),
        STREAM_STOP => (
            StreamCommand::Stop {
                slot: byte(1)?,
                fade: f(2)?,
            },
            3,
        ),
        STREAM_FORGET => (StreamCommand::Forget { piece: u(1)? }, 2),
        _ => return None,
    })
}

/// Every whole stream command of `words`, in order, to `apply`, as [`read_all`] does.
pub fn read_streams(mut words: &[u32], mut apply: impl FnMut(StreamCommand)) -> usize {
    let mut count = 0;
    while let Some((command, length)) = read_stream(words) {
        apply(command);
        words = &words[length..];
        count += 1;
    }
    count
}
