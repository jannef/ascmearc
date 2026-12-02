//! The stream slots through the mixer's doors (docs/design/music.md §11.3, §15.4 "The mixer"):
//! a stream on its bus under its own gain and the bus's; its fades, sample by sample; a stream
//! replaced, a third one waiting for its slot, one that ends, one stopped, each coming back
//! through the garbage door with its slot, its serial, and how it left; the door full; `let_go`;
//! refusals; and the mix the same bits in any cut into blocks, never over the limiter's ceiling.

use super::mix::{Command, Garbage, REFUSALS, Supply};
use super::ramp::Ramp;
use super::slots::{Left, STREAMS};
use super::test_support::{Mixer, mixer, params, seconds};
use crate::frontend::{BUS_INTERFACE, BUS_MUSIC, BUSES, Mark, MixParams, Stream};
use proptest::prelude::*;
use std::sync::Arc;

const RATE: u32 = 48000;
/// The limiter's look-ahead at 48 kHz: how late everything comes out.
const LATE: usize = 72;
/// The steal fade at 48 kHz.
const STEAL: usize = 384;

/// A stream of known samples: frame `n` is `(value(n), −value(n) / 2)`, or the left in both
/// ears once its control 0 is set (as music's mono is). With a length, it ends there; it
/// panics if asked again after it said so. Its mark is the frames it has made.
#[derive(Debug)]
struct Probe {
    made: u64,
    length: Option<u64>,
    mono: bool,
    ended: bool,
    scale: f32,
}

impl Probe {
    fn boxed() -> Box<dyn Stream> {
        Box::new(Probe::new(None, 1.0))
    }

    fn ending(length: u64) -> Box<dyn Stream> {
        Box::new(Probe::new(Some(length), 1.0))
    }

    fn new(length: Option<u64>, scale: f32) -> Probe {
        Probe {
            made: 0,
            length,
            mono: false,
            ended: false,
            scale,
        }
    }
}

/// Frame `n`'s left: never zero, a binary fraction under 0.76, so a gain of a power of two
/// leaves it exact.
fn value(n: u64) -> f32 {
    ((n % 97) as f32 + 1.0) / 128.0
}

impl Stream for Probe {
    fn render(&mut self, out: &mut [f32]) -> bool {
        assert!(!self.ended, "asked again after it ended");
        for pair in out.as_chunks_mut::<2>().0 {
            let sounding = self.length.is_none_or(|length| self.made < length);
            let left = if sounding {
                value(self.made) * self.scale
            } else {
                0.0
            };
            pair[0] = left;
            pair[1] = if self.mono { left } else { -left / 2.0 };
            self.made += 1;
        }
        let more = self.length.is_none_or(|length| self.made < length);
        self.ended = !more;
        more
    }

    fn set(&mut self, control: u16, value: f32) {
        if control == 0 {
            self.mono = value != 0.0;
        }
    }

    fn mark(&self) -> Mark {
        Mark([self.made, 0])
    }
}

fn start(
    slot: u8,
    serial: u32,
    stream: Box<dyn Stream>,
    gain: f32,
    fade: f32,
) -> Supply<Arc<[f32]>> {
    Supply::Start {
        slot,
        serial,
        stream,
        bus: BUS_MUSIC,
        gain,
        fade,
    }
}

fn give(mixer: &mut Mixer, supply: Supply<Arc<[f32]>>) {
    let refused = mixer.counts().refused;
    assert!(mixer.supply(supply).is_ok(), "taken");
    assert_eq!(mixer.counts().refused, refused, "not refused");
}

/// The next `frames` frames of a stereo device in blocks of `block`.
fn run(mixer: &mut Mixer, frames: usize, block: usize) -> Vec<[f32; 2]> {
    let mut out = vec![0.0; 2 * frames];
    for piece in out.chunks_mut(2 * block) {
        mixer.process(piece);
    }
    out.as_chunks::<2>().0.to_vec()
}

/// A stream that came back, by name: `(slot, serial, how it left, its mark's frames)`.
type Name = (u8, u32, Left, u64);

fn name(item: Garbage<Arc<[f32]>>) -> Name {
    match item {
        Garbage::Stream {
            slot,
            serial,
            left,
            stream,
        } => (slot, serial, left, stream.mark().0[0]),
        other => panic!("not a stream: {other:?}"),
    }
}

/// Everything ready to leave, as a ring with room for all of it would take it.
fn garbage(mixer: &mut Mixer) -> Vec<Name> {
    let mut taken = Vec::new();
    mixer.garbage(|item| {
        taken.push(name(item));
        Ok(())
    });
    taken
}

#[test]
fn a_stream_sounds_on_its_bus_under_its_own_gain_to_the_sample() {
    let mut mixer = mixer(RATE);
    give(&mut mixer, start(0, 1, Probe::boxed(), 0.5, 0.0));
    assert_eq!(mixer.streams(), 1);
    let heard = run(&mut mixer, 3000, 256);
    for (index, frame) in heard.iter().enumerate() {
        let expected = match index.checked_sub(LATE) {
            Some(n) => [value(n as u64) * 0.5, -value(n as u64) / 4.0],
            None => [0.0; 2],
        };
        assert_eq!(*frame, expected, "frame {index}");
    }
    assert!(
        garbage(&mut mixer).is_empty(),
        "a looped stream never leaves"
    );
}

#[test]
fn the_bus_level_is_the_settings_and_the_slot_gain_the_streams_own() {
    let mut mixer = mixer(RATE);
    give(&mut mixer, start(3, 1, Probe::boxed(), 1.0, 0.0));
    let mut buses = [1.0; BUSES];
    buses[usize::from(BUS_MUSIC)] = 0.0;
    mixer.command(Command::Levels { master: 1.0, buses });
    // The bus goes down over `smooth` (960 frames), then is silent; the stream goes on.
    let heard = run(&mut mixer, 4800, 256);
    assert!(heard[960 + LATE..].iter().all(|frame| *frame == [0.0; 2]));
    // The interface's bus is not the music's.
    let mut other = mixer_without_music_on(BUS_INTERFACE);
    give(&mut other, start(0, 1, Probe::boxed(), 1.0, 0.0));
    assert!(
        run(&mut other, 1000, 256)[LATE..]
            .iter()
            .all(|f| f[0] != 0.0)
    );
    // Back up: the stream has been running all along, so it is not at its start.
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    let back = run(&mut mixer, 2000, 256);
    assert_eq!(back[1500][0], value(4800 + 1500 - LATE as u64));
}

/// A mixer with every level at 1 but `bus`'s at 0.
fn mixer_without_music_on(bus: u8) -> Mixer {
    let mut mixer = Mixer::new(RATE, 2).expect("a mixer");
    let mut buses = [1.0; BUSES];
    buses[usize::from(bus)] = 0.0;
    mixer.command(Command::Levels { master: 1.0, buses });
    mixer.command(Command::Mix(params()));
    mixer
}

#[test]
fn a_fade_in_and_a_gain_are_the_ramps_asked_for_sample_by_sample() {
    let mut mixer = mixer(RATE);
    let fade = 1000;
    give(
        &mut mixer,
        start(0, 1, Probe::boxed(), 1.0, seconds(fade, RATE)),
    );
    let heard = run(&mut mixer, 3000, 100);
    let mut ramp = Ramp::at(0.0);
    ramp.aim(1.0, fade);
    for n in 0..2000 {
        let gain = ramp.advance();
        assert_eq!(heard[n + LATE][0], value(n as u64) * gain, "frame {n}");
    }
    assert_eq!(heard[fade as usize + LATE][0], value(u64::from(fade)));
    // A gain of a quarter over 500 frames, from where it is.
    give(
        &mut mixer,
        Supply::Gain {
            slot: 0,
            gain: 0.25,
            over: seconds(500, RATE),
        },
    );
    let heard = run(&mut mixer, 1000, 64);
    let mut ramp = Ramp::at(1.0);
    ramp.aim(0.25, 500);
    let gains: Vec<f32> = (0..1000).map(|_| ramp.advance()).collect();
    for n in LATE..1000 {
        assert_eq!(
            heard[n][0],
            value((3000 + n - LATE) as u64) * gains[n - LATE]
        );
    }
    // The largest step a fade makes is the ramp's, not a jump.
    assert_eq!(heard[999][0], value((3999 - LATE) as u64) * 0.25);
}

#[test]
fn a_stream_replaced_fades_under_the_new_one_and_comes_back_leaving() {
    let mut mixer = mixer(RATE);
    give(&mut mixer, start(1, 7, Probe::boxed(), 1.0, 0.0));
    run(&mut mixer, 1000, 256);
    let fade = 2048;
    give(
        &mut mixer,
        start(1, 8, Probe::boxed(), 1.0, seconds(fade, RATE)),
    );
    assert_eq!(mixer.streams(), 2);
    let heard = run(&mut mixer, 1024, 256);
    // Halfway, the two are crossing: each at about half, the sum of both.
    let mid = 1024 - 1 - LATE;
    let (old, new) = (value(1000 + mid as u64), value(mid as u64));
    let mut down = Ramp::at(1.0);
    down.aim(0.0, fade);
    let mut up = Ramp::at(0.0);
    up.aim(1.0, fade);
    let (mut a, mut b) = (0.0, 0.0);
    for _ in 0..=mid {
        a = down.advance();
        b = up.advance();
    }
    assert_eq!(heard[1023][0], old * a + new * b);
    assert!(garbage(&mut mixer).is_empty(), "still fading");
    run(&mut mixer, 1024, 256);
    // It reached 0 at the fade's end, in the block that ended there: it leaves.
    assert_eq!(garbage(&mut mixer), [(1, 7, Left::Leaving, 1000 + 2048)]);
    assert_eq!(mixer.streams(), 1);
}

#[test]
fn a_third_stream_waits_for_its_slot_and_the_oldest_goes_within_the_steal_fade() {
    let mut mixer = mixer(RATE);
    give(&mut mixer, start(2, 1, Probe::boxed(), 1.0, 0.0));
    give(&mut mixer, start(2, 2, Probe::boxed(), 1.0, 2.0));
    run(&mut mixer, 512, 256);
    // Both places taken: the third is given back, untouched, and counted nowhere.
    let Err(back) = mixer.supply(start(2, 3, Probe::boxed(), 1.0, 0.5)) else {
        panic!("it must wait");
    };
    assert!(matches!(back, Supply::Start { serial: 3, .. }));
    assert_eq!(mixer.counts().refused, 0);
    assert_eq!(mixer.streams(), 2);
    // The older goes over the steal fade, not the two seconds it was given; offered again
    // each block, the third waits until it has.
    let mut waiting = Some(back);
    let mut blocks = 0;
    let mut left = Vec::new();
    while let Some(supply) = waiting.take() {
        run(&mut mixer, 64, 64);
        blocks += 1;
        left.extend(garbage(&mut mixer));
        if let Err(back) = mixer.supply(supply) {
            waiting = Some(back);
        }
        assert!(blocks < 100);
    }
    assert_eq!(blocks, STEAL / 64, "the steal fade, a block at a time");
    assert_eq!(left, [(2, 1, Left::Leaving, 512 + STEAL as u64)]);
    // Now the second fades under the third, which plays.
    assert_eq!(mixer.streams(), 2);
    run(&mut mixer, RATE as usize, 256);
    assert_eq!(garbage(&mut mixer)[0].1, 2);
    assert_eq!(mixer.streams(), 1);
}

#[test]
fn a_stream_that_ends_leaves_its_slot_and_is_not_asked_again() {
    let mut mixer = mixer(RATE);
    give(&mut mixer, start(0, 4, Probe::ending(1000), 1.0, 0.0));
    let heard = run(&mut mixer, 2000, 300);
    assert_eq!(heard[999 + LATE][0], value(999));
    assert_eq!(heard[1000 + LATE][0], 0.0);
    // It was asked for the whole of the mixer's piece it ended in (at most 256 frames: the
    // blocks of 300 are pieces of 256 and 44), and no more.
    assert_eq!(garbage(&mut mixer), [(0, 4, Left::Ended, 1156)]);
    assert_eq!(mixer.streams(), 0);
    // The slot is free: a stop or a gain for it does nothing.
    give(&mut mixer, Supply::Stop { slot: 0, fade: 1.0 });
    give(
        &mut mixer,
        Supply::Gain {
            slot: 0,
            gain: 1.0,
            over: 0.0,
        },
    );
    run(&mut mixer, 500, 256);
    assert!(garbage(&mut mixer).is_empty());
}

#[test]
fn a_stop_fades_the_stream_out_and_it_comes_back_leaving() {
    let mut mixer = mixer(RATE);
    give(&mut mixer, start(5, 9, Probe::boxed(), 1.0, 0.0));
    run(&mut mixer, 256, 256);
    give(
        &mut mixer,
        Supply::Stop {
            slot: 5,
            fade: seconds(512, RATE),
        },
    );
    let heard = run(&mut mixer, 1024, 256);
    let mut down = Ramp::at(1.0);
    down.aim(0.0, 512);
    for n in 0..512 - LATE {
        let gain = down.advance();
        assert_eq!(heard[n + LATE][0], value(256 + n as u64) * gain);
    }
    assert!(heard[512 + LATE..].iter().all(|frame| *frame == [0.0; 2]));
    assert_eq!(garbage(&mut mixer), [(5, 9, Left::Leaving, 256 + 512)]);
    // A stop of no time: gone before it sounds again.
    give(&mut mixer, start(5, 10, Probe::boxed(), 1.0, 0.0));
    give(&mut mixer, Supply::Stop { slot: 5, fade: 0.0 });
    run(&mut mixer, 256, 256);
    assert_eq!(garbage(&mut mixer), [(5, 10, Left::Leaving, 0)]);
}

#[test]
fn a_control_reaches_the_current_stream_between_blocks() {
    let mut mixer = mixer(RATE);
    give(&mut mixer, start(0, 1, Probe::boxed(), 1.0, 0.0));
    run(&mut mixer, 256, 256);
    give(
        &mut mixer,
        Supply::Set {
            slot: 0,
            control: 0,
            value: 1.0,
        },
    );
    let heard = run(&mut mixer, 512, 256);
    assert_eq!(heard[LATE - 1], [value(255), -value(255) / 2.0]);
    assert_eq!(heard[LATE], [value(256), value(256)]);
}

#[test]
fn a_start_before_the_numbers_is_kept_and_sounds_once_they_come() {
    let mut mixer = Mixer::new(RATE, 2).expect("a mixer");
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    give(&mut mixer, start(0, 1, Probe::boxed(), 1.0, 0.0));
    assert!(run(&mut mixer, 512, 256).iter().all(|f| *f == [0.0; 2]));
    mixer.command(Command::Mix(params()));
    let heard = run(&mut mixer, 512, 256);
    // Nothing was asked of it while nothing sounded: it begins at its start.
    assert_eq!(heard[LATE][0], value(0));
}

#[test]
fn what_makes_no_sense_is_refused_and_a_refused_stream_comes_back_with_its_name() {
    let mut mixer = mixer(RATE);
    let bad = [
        start(STREAMS as u8, 1, Probe::boxed(), 1.0, 0.0),
        start(0, 2, Probe::boxed(), f32::NAN, 0.0),
        start(0, 3, Probe::boxed(), -1.0, 0.0),
        start(0, 4, Probe::boxed(), 1.0, f32::INFINITY),
        start(0, 5, Probe::boxed(), 1.0, -1.0),
        Supply::Start {
            slot: 0,
            serial: 6,
            stream: Probe::boxed(),
            bus: BUSES as u8,
            gain: 1.0,
            fade: 0.0,
        },
    ];
    for supply in bad {
        assert!(mixer.supply(supply).is_ok());
    }
    assert_eq!(mixer.counts().refused, 6);
    assert_eq!(mixer.streams(), 0);
    let back = garbage(&mut mixer);
    assert_eq!(
        back.iter().map(|name| (name.1, name.2)).collect::<Vec<_>>(),
        (1..=6)
            .map(|serial| (serial, Left::Refused))
            .collect::<Vec<_>>()
    );
    assert!(back.iter().all(|name| name.3 == 0), "none was rendered");
    give(&mut mixer, start(0, 7, Probe::boxed(), 1.0, 0.0));
    for supply in [
        Supply::Gain {
            slot: STREAMS as u8,
            gain: 1.0,
            over: 0.0,
        },
        Supply::Gain {
            slot: 0,
            gain: f32::NAN,
            over: 0.0,
        },
        Supply::Gain {
            slot: 0,
            gain: 1.0,
            over: f32::NAN,
        },
        Supply::Gain {
            slot: 0,
            gain: 1.0,
            over: -1.0,
        },
        Supply::Set {
            slot: 0,
            control: 0,
            value: f32::NAN,
        },
        Supply::Stop {
            slot: 0,
            fade: f32::NAN,
        },
        Supply::Stop {
            slot: 0,
            fade: -1.0,
        },
        Supply::Stop {
            slot: 200,
            fade: 0.0,
        },
    ] {
        assert!(mixer.supply(supply).is_ok());
    }
    assert_eq!(mixer.counts().refused, 14);
    assert_eq!(run(&mut mixer, 200, 256)[LATE + 10][0], value(10));
}

#[test]
fn with_no_room_to_keep_a_refused_start_it_is_given_back_untouched() {
    let mut mixer = mixer(RATE);
    for serial in 0..REFUSALS as u32 {
        assert!(
            mixer
                .supply(start(99, serial, Probe::boxed(), 1.0, 0.0))
                .is_ok()
        );
    }
    assert!(!mixer.can_supply());
    let Err(Supply::Start { serial: 77, .. }) =
        mixer.supply(start(99, 77, Probe::boxed(), 1.0, 0.0))
    else {
        panic!("given back");
    };
    assert_eq!(garbage(&mut mixer).len(), REFUSALS);
}

/// §2.6: a stream the garbage ring cannot take stays, silent, and is offered again first.
#[test]
fn a_stream_the_ring_cannot_take_stays_silent_and_is_offered_again() {
    let mut mixer = mixer(RATE);
    give(&mut mixer, start(0, 1, Probe::ending(100), 1.0, 0.0));
    give(&mut mixer, start(1, 2, Probe::ending(200), 1.0, 0.0));
    run(&mut mixer, 256, 256);
    // The ring takes nothing: the first is offered, kept, and nothing after it is offered.
    let mut offered = Vec::new();
    mixer.garbage(|item| {
        if let Garbage::Stream { serial, .. } = &item {
            offered.push(*serial);
        }
        Err(item)
    });
    assert_eq!(offered, [1]);
    assert_eq!(mixer.streams(), 2);
    // It is not asked again (the probe would panic) and sounds nothing.
    let heard = run(&mut mixer, 512, 256);
    assert!(heard[256 + LATE..].iter().all(|frame| *frame == [0.0; 2]));
    assert_eq!(
        garbage(&mut mixer),
        [(0, 1, Left::Ended, 256), (1, 2, Left::Ended, 256)]
    );
    assert_eq!(mixer.streams(), 0);
}

/// §2.6: when the device closes, every stream is handed back as it was.
#[test]
fn let_go_hands_back_every_stream_as_it_was() {
    let mut mixer = mixer(RATE);
    give(&mut mixer, start(0, 1, Probe::boxed(), 1.0, 0.0));
    give(&mut mixer, start(0, 2, Probe::boxed(), 1.0, 1.0));
    give(&mut mixer, start(4, 3, Probe::ending(10), 1.0, 0.0));
    give(&mut mixer, start(7, 4, Probe::boxed(), 1.0, 0.0));
    assert!(mixer.supply(start(9, 5, Probe::boxed(), 1.0, 0.0)).is_ok());
    run(&mut mixer, 64, 64);
    let mut back = Vec::new();
    while let Some(item) = mixer.let_go() {
        back.push(name(item));
    }
    assert_eq!(
        back,
        [
            (9, 5, Left::Refused, 0),
            (0, 1, Left::Leaving, 64),
            (0, 2, Left::Current, 64),
            (4, 3, Left::Ended, 64),
            (7, 4, Left::Current, 64),
        ]
    );
    assert_eq!(mixer.streams(), 0);
    assert!(mixer.let_go().is_none());
    // It holds nothing, and takes streams again.
    give(&mut mixer, start(0, 6, Probe::boxed(), 1.0, 0.0));
    assert_eq!(mixer.streams(), 1);
}

/// A script of starts, gains, sets, and stops at frames of the clock, with a stream that ends
/// and a play of a buffer among them, cut into blocks: the same bits in every cut. (A third
/// stream for a slot is not in it: it waits for a place, and is offered again at the next
/// block, so when it starts is the output's blocks' to say.)
fn scripted(blocks: &[usize], frames: usize) -> Vec<f32> {
    let mut mixer = mixer(RATE);
    super::test_support::buffer(&mut mixer, 0, &vec![0.25; 3000]);
    let script: Vec<(usize, Supply<Arc<[f32]>>)> = vec![
        (0, start(0, 1, Probe::boxed(), 0.5, 0.01)),
        (333, start(1, 2, Probe::ending(4000), 1.0, 0.0)),
        (
            1000,
            Supply::Set {
                slot: 0,
                control: 0,
                value: 1.0,
            },
        ),
        (1500, start(0, 3, Probe::boxed(), 0.75, 0.05)),
        (1700, start(2, 4, Probe::boxed(), 1.0, 0.02)),
        (
            2500,
            Supply::Gain {
                slot: 0,
                gain: 0.125,
                over: 0.03,
            },
        ),
        (
            6000,
            Supply::Stop {
                slot: 0,
                fade: 0.04,
            },
        ),
    ];
    let mut script = script.into_iter().peekable();
    let mut waiting: Option<Supply<Arc<[f32]>>> = None;
    let mut out = vec![0.0; 2 * frames];
    let (mut done, mut turn) = (0, 0);
    while done < frames {
        loop {
            let next = waiting.take().or_else(|| {
                script
                    .next_if(|(at, _)| *at <= done)
                    .map(|(_, supply)| supply)
            });
            let Some(supply) = next else { break };
            if let Err(back) = mixer.supply(supply) {
                waiting = Some(back);
                break;
            }
        }
        if done == 400 {
            mixer.command(Command::Play(super::test_support::play(0)));
        }
        let mut count = blocks[turn % blocks.len()].min(frames - done);
        turn += 1;
        if let Some((at, _)) = script.peek() {
            count = count.min(at.saturating_sub(done).max(1));
        }
        if done < 400 {
            count = count.min(400 - done);
        }
        mixer.process(&mut out[2 * done..2 * (done + count)]);
        done += count;
        garbage(&mut mixer);
    }
    out
}

#[test]
fn streams_mix_to_the_same_bits_in_every_cut_into_blocks() {
    let whole = scripted(&[10_000], 9000);
    assert!(whole.iter().any(|&sample| sample != 0.0));
    for blocks in [
        vec![1],
        vec![64],
        vec![256, 7],
        vec![1000, 3, 512],
        vec![4096],
    ] {
        let cut = scripted(&blocks, 9000);
        assert!(
            whole
                .iter()
                .zip(&cut)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "{blocks:?}"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Loud streams in several slots, at any gains and fades, cut into any blocks: no sample
    /// leaves over the ceiling, and every one is finite.
    #[test]
    fn no_stream_passes_the_ceiling(
        starts in prop::collection::vec((0..STREAMS as u8, 0.0_f32..8.0, 0.0_f32..0.05, 1.0_f32..40.0), 1..6),
        block in 1_usize..700,
    ) {
        let mut mixer = mixer(RATE);
        let ceiling = params().limiter_ceiling;
        for (serial, (slot, gain, fade, scale)) in starts.into_iter().enumerate() {
            let stream = Box::new(Probe::new(None, scale));
            let _ = mixer.supply(Supply::Start {
                slot,
                serial: serial as u32,
                stream,
                bus: BUS_MUSIC,
                gain,
                fade,
            });
            for frame in run(&mut mixer, 500, block) {
                for sample in frame {
                    prop_assert!(sample.is_finite() && sample.abs() <= ceiling, "{sample}");
                }
            }
            garbage(&mut mixer);
        }
    }
}

/// The desktop's stream handle and the mix file's numbers cross to the audio thread.
#[test]
fn a_mixer_with_streams_can_change_threads() {
    fn crosses<T: Send + 'static>() {}
    crosses::<Supply<Arc<[f32]>>>();
    crosses::<Garbage<Arc<[f32]>>>();
    crosses::<MixParams>();
}
