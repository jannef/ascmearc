//! The mixer's callback allocates nothing and frees nothing (docs/design/audio.md §6.5, §8.3):
//! the test's own allocator aborts the test on either inside `assert_no_alloc`.
//!
//! The script takes every path a callback has, on devices of 1, 2, 3, and 6 channels: buffers
//! handed over (mono, stereo, with and without a feed) and refused, plays into a full pool,
//! voices giving way and being stopped, ducks up to the table's end and past it, buffers
//! missed and reported (and a report the ring refuses), a buffer forgotten while it plays and
//! handed back (and one the garbage ring refuses, offered again), the levels and the numbers
//! changed, the focus lost, the speakers changed mid-sound, the limiter at work, everything let
//! go at the end, in blocks of several sizes.
//!
//! A test of its own binary, since the allocator is the whole program's.

use ascmearc_engine::audio::ahead::Ahead;
use ascmearc_engine::audio::{Command, Garbage, Left, Mixer, Supply, TABLE, VOICES_MAX};
use ascmearc_engine::frontend::{
    BUS_MAGIC, BUS_MUSIC, BUS_WORLD, BUSES, Mark, MixParams, Play, Speakers, Stream,
};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const RATE: u32 = 48000;

fn params() -> MixParams {
    MixParams {
        voices: 16,
        steal_fade: 0.008,
        smooth: 0.02,
        duck_attack: 0.01,
        duck_release: 0.05,
        spares: [false; BUSES],
        limiter_ceiling: 0.89,
        limiter_lookahead: 0.0015,
        limiter_release: 0.08,
        wake: 0.25,
        cache_mb: 32.0,
        resume_fade: 0.25,
        music_kib: 16384,
        ahead: ascmearc_engine::frontend::RenderAhead::OFF,
    }
}

fn play(buffer: u32) -> Play {
    Play {
        buffer,
        delay: 0.0,
        gain: 1.0,
        pan: 0.0,
        width: 1.0,
        bus: BUS_WORLD,
        priority: 5,
        group: buffer,
        instances: 200,
        duck: 1.0,
    }
}

fn supply(
    number: u32,
    channels: u8,
    lfe: bool,
    samples: &Arc<[f32]>,
) -> Option<Supply<Arc<[f32]>>> {
    Some(Supply::Buffer {
        number,
        channels,
        lfe,
        samples: Arc::clone(samples),
    })
}

/// What the script saw, for the assertions after it.
#[derive(Debug, Default)]
struct Seen {
    held: usize,
    peak: f32,
    misses: usize,
    kept: usize,
}

#[test]
fn the_callback_allocates_and_frees_nothing() {
    for channels in [1, 2, 3, 6] {
        script(channels);
    }
}

fn script(channels: usize) {
    // Everything the callback is handed is made out here, as the set-up thread makes it, and
    // kept out here too, so that nothing the callback lets go of is the last reference.
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(RATE, channels).expect("a mixer");
    let mono: Arc<[f32]> = vec![0.6; 4800].into();
    let short: Arc<[f32]> = vec![-0.4; 300].into();
    let stereo: Arc<[f32]> = vec![0.2; 2 * 48000].into();
    let fed: Arc<[f32]> = vec![0.3; 3 * 9600].into();
    let tiny: Arc<[f32]> = vec![0.1; 10].into();
    let mut supplies = [
        supply(0, 1, false, &mono),
        supply(1, 1, true, &short),
        supply(2, 2, false, &stereo),
        supply(3, 2, true, &fed),
        // One for a number that is held, one for a number outside the table, one of a shape
        // no rendering has.
        supply(2, 1, false, &tiny),
        supply(TABLE as u32 + 7, 1, false, &tiny),
        supply(4, 2, true, &tiny),
    ];
    let mut garbage: Vec<Garbage<Arc<[f32]>>> = Vec::with_capacity(64);
    let mut missed: Vec<u32> = Vec::with_capacity(64);
    let mut out = vec![0.0_f32; channels * 4096];
    let mut seen = Seen::default();

    assert_no_alloc(|| {
        let mut block = |mixer: &mut Mixer<Arc<[f32]>>, frames: usize, seen: &mut Seen| {
            mixer.process(&mut out[..frames * channels]);
            seen.peak = out[..frames * channels]
                .iter()
                .fold(seen.peak, |peak, sample| peak.max(sample.abs()));
        };
        // Before its numbers: nothing plays, and nothing breaks.
        mixer.command(Command::Play(play(0)));
        block(&mut mixer, 64, &mut seen);
        mixer.command(Command::Mix(params()));
        mixer.command(Command::Levels {
            master: 1.0,
            buses: [1.0; BUSES],
        });
        for place in &mut supplies {
            if let Some(supply) = place.take() {
                assert!(mixer.supply(supply).is_ok());
            }
        }

        // More plays than the pool has voices and than it has places; ducks past the table.
        for index in 0..VOICES_MAX as u32 * 3 {
            let bus = if index % 2 == 0 { BUS_MAGIC } else { BUS_WORLD };
            mixer.command(Command::Play(Play {
                delay: index as f32 * 0.0002,
                bus,
                duck: 0.5,
                priority: (index / 48) as u8,
                pan: (index % 5) as f32 * 0.5 - 1.0,
                width: (index % 3) as f32 * 0.5,
                gain: 2.0,
                ..play(index % 4)
            }));
        }
        seen.held = mixer.sounding();
        // Bad numbers, and buffers not held: missed, and reported once each.
        mixer.command(Command::Play(Play {
            gain: f32::NAN,
            ..play(0)
        }));
        for _ in 0..3 {
            mixer.command(Command::Play(play(9)));
            mixer.command(Command::Play(play(10)));
        }
        let mut room = 1;
        mixer.misses(|number| {
            if room == 0 {
                return false;
            }
            room -= 1;
            missed.push(number);
            true
        });
        mixer.command(Command::Play(play(10)));
        mixer.misses(|number| {
            missed.push(number);
            true
        });
        seen.misses = missed.len();
        // A frame on, the voices that gave way before they began are gone, and a dozen that
        // all duck find room in the pool and not in the ducks' table.
        block(&mut mixer, 1, &mut seen);
        for _ in 0..12 {
            mixer.command(Command::Play(Play {
                duck: 0.5,
                priority: 9,
                ..play(1)
            }));
        }
        for frames in [1, 64, 256, 441, 1024, 4096, 3] {
            block(&mut mixer, frames, &mut seen);
            mixer.garbage(|item| {
                garbage.push(item);
                Ok(())
            });
        }

        // Buffers forgotten while they play, the levels and the numbers changed mid-sound,
        // the focus lost and found, the speakers changed, a stop.
        for number in [2, 1, 3] {
            assert!(mixer.supply(Supply::Forget { number }).is_ok());
        }
        mixer.command(Command::Levels {
            master: 0.5,
            buses: [0.7; BUSES],
        });
        mixer.command(Command::Hush(true));
        mixer.command(Command::Speakers(Speakers::Mono));
        block(&mut mixer, 300, &mut seen);
        mixer.command(Command::Mix(MixParams {
            voices: 2,
            limiter_lookahead: 0.004,
            ..params()
        }));
        mixer.command(Command::Hush(false));
        mixer.command(Command::Play(play(0)));
        block(&mut mixer, 2000, &mut seen);
        mixer.command(Command::Speakers(Speakers::TwoOne));
        mixer.command(Command::Play(play(0)));
        block(&mut mixer, 3000, &mut seen);
        mixer.command(Command::Stop);
        // The garbage ring full for one round: what it refused stays, and comes next time.
        let mut room = 1;
        for _ in 0..30 {
            block(&mut mixer, 4096, &mut seen);
            mixer.garbage(|item| {
                if room == 0 {
                    seen.kept += 1;
                    room = usize::MAX;
                    return Err(item);
                }
                room -= 1;
                garbage.push(item);
                Ok(())
            });
        }
        // The device closes: everything the mixer holds is let go of.
        while let Some(item) = mixer.let_go() {
            garbage.push(item);
        }
    });

    assert_eq!(seen.held, VOICES_MAX * 2, "the pool's every place was held");
    assert!(
        seen.peak > 0.88 && seen.peak <= 0.89,
        "the limiter worked: {seen:?}"
    );
    assert_eq!(
        seen.misses, 2,
        "9 and 10 once each, and 10 again after its report was dropped"
    );
    assert_eq!(seen.kept, 1, "the garbage ring refused one");
    let counts = mixer.counts();
    assert!(
        counts.dropped > 0 && counts.refused > 0 && counts.missed == 7 && counts.unducked > 0,
        "{counts:?}"
    );
    // The three refused, the three forgotten, and the one still held came back, each with its
    // name, to be freed out here.
    let mut names: Vec<(bool, u32)> = (garbage.iter())
        .map(|item| match item {
            Garbage::Buffer { number, .. } => (false, *number),
            Garbage::Refused { number, .. } => (true, *number),
            Garbage::Stream { .. } => panic!("no stream here"),
        })
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            (false, 0),
            (false, 1),
            (false, 2),
            (false, 3),
            (true, 2),
            (true, 4),
            (true, TABLE as u32 + 7)
        ],
        "{channels} channels"
    );
    assert_eq!(mixer.sounding(), 0);
    assert!(mixer.let_go().is_none());
}

/// A stream that writes a slow saw, ends after `length` frames if it has one, and is told mono
/// by its control 0: nothing in it allocates.
#[derive(Debug)]
struct Saw {
    made: u64,
    length: Option<u64>,
    mono: bool,
    /// Four samples a frame: the saw, and half of it behind (#2452).
    rears: bool,
}

impl Stream for Saw {
    fn rears(&self) -> bool {
        self.rears
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        let width = if self.rears { 4 } else { 2 };
        for frame in out.chunks_exact_mut(width) {
            let left = (self.made % 200) as f32 / 100.0 - 1.0;
            frame[0] = left;
            frame[1] = if self.mono { left } else { -left };
            if self.rears {
                frame[2] = left / 2.0;
                frame[3] = -left / 2.0;
            }
            self.made += 1;
        }
        self.length.is_none_or(|length| self.made < length)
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

fn saw(length: Option<u64>) -> Box<dyn Stream> {
    Box::new(Saw {
        made: 0,
        length,
        mono: false,
        rears: false,
    })
}

/// A [`Saw`] with rears.
fn hall_saw(length: Option<u64>) -> Box<dyn Stream> {
    Box::new(Saw {
        made: 0,
        length,
        mono: false,
        rears: true,
    })
}

/// A [`Saw`] that renders only as far as its gate (in frames) lets it, waiting on the render
/// thread until it may: what the test lets the render thread do, instead of the clock (#2931).
#[derive(Debug)]
struct Gated {
    saw: Saw,
    gate: Arc<AtomicU64>,
}

impl Stream for Gated {
    fn rears(&self) -> bool {
        self.saw.rears
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        while self.saw.made >= self.gate.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        self.saw.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        self.saw.set(control, value);
    }

    fn mark(&self) -> Mark {
        self.saw.mark()
    }
}

fn gated(length: Option<u64>, rears: bool, gate: &Arc<AtomicU64>) -> Box<dyn Stream> {
    Box::new(Gated {
        saw: Saw {
            made: 0,
            length,
            mono: false,
            rears,
        },
        gate: Arc::clone(gate),
    })
}

fn begin(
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

/// docs/design/music.md §11.3, §15.4: the callback around streams starting (before the
/// numbers, too), replaced, a third arriving for a slot and waiting, fading, given a control
/// and a gain, stopping, ending, refused, two with rears (#2452) on 5.1 and 7.1 too, and a
/// garbage ring that cannot take an item, then everything let go: nothing allocated, nothing
/// freed.
#[test]
fn the_callback_allocates_and_frees_nothing_with_streams() {
    for channels in [1, 2, 6, 8] {
        streams(channels);
    }
}

fn streams(channels: usize) {
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(RATE, channels).expect("a mixer");
    let tone: Arc<[f32]> = vec![0.3; 9600].into();
    let mut first = [
        Some(begin(0, 1, saw(None), 0.5, 0.0)),
        supply(0, 1, false, &tone),
        Some(begin(1, 2, hall_saw(Some(50_000)), 0.5, 0.05)),
        // Refused: no such slot, and a gain that is no number.
        Some(begin(200, 3, saw(None), 0.5, 0.0)),
        Some(begin(2, 4, saw(None), f32::NAN, 0.0)),
    ];
    let mut later = [
        // Replaced, and a third for the same slot, which waits.
        Some(begin(0, 5, saw(None), 0.5, 0.5)),
        Some(begin(0, 6, saw(None), 0.5, 0.1)),
        Some(Supply::Set {
            slot: 0,
            control: 0,
            value: 1.0,
        }),
        Some(Supply::Gain {
            slot: 0,
            gain: 2.0,
            over: 0.2,
        }),
        Some(Supply::Stop { slot: 1, fade: 0.3 }),
        Some(begin(3, 7, hall_saw(Some(700)), 0.5, 0.0)),
        Some(Supply::Stop {
            slot: 0,
            fade: 0.05,
        }),
    ];
    let mut garbage: Vec<Garbage<Arc<[f32]>>> = Vec::with_capacity(64);
    let mut out = vec![0.0_f32; channels * 4096];
    let mut waited = 0;
    let mut kept = 0;

    assert_no_alloc(|| {
        for place in &mut first {
            if let Some(supply) = place.take() {
                assert!(mixer.supply(supply).is_ok());
            }
        }
        mixer.process(&mut out[..128 * channels]);
        mixer.command(Command::Levels {
            master: 1.0,
            buses: [1.0; BUSES],
        });
        mixer.command(Command::Mix(params()));
        mixer.command(Command::Play(play(0)));
        // A callback's way: what waits first, then the ring in order, two at most a block;
        // a block; the garbage into a ring that takes one item, and every third block none.
        let mut waiting: Option<Supply<Arc<[f32]>>> = None;
        let mut next = 0;
        let sizes = [64, 1, 441, 256, 1000, 4096, 17, 3000, 4096, 4096, 512];
        for round in 0..60 {
            for _ in 0..2 {
                let supply = match waiting.take() {
                    Some(supply) => supply,
                    None => match later.get_mut(next).and_then(Option::take) {
                        Some(supply) => {
                            next += 1;
                            supply
                        }
                        None => break,
                    },
                };
                if let Err(back) = mixer.supply(supply) {
                    waited += 1;
                    waiting = Some(back);
                    break;
                }
            }
            let frames = sizes[round % sizes.len()];
            mixer.process(&mut out[..frames * channels]);
            let mut room = usize::from(round % 3 != 0);
            mixer.garbage(|item| {
                if room == 0 {
                    kept += 1;
                    return Err(item);
                }
                room -= 1;
                garbage.push(item);
                Ok(())
            });
        }
        while let Some(item) = mixer.let_go() {
            garbage.push(item);
        }
    });

    assert!(waited > 0, "a third stream waited");
    assert!(kept > 0, "the ring refused one");
    let mut names: Vec<(u32, Left)> = (garbage.iter())
        .filter_map(|item| match item {
            Garbage::Stream { serial, left, .. } => Some((*serial, *left)),
            _ => None,
        })
        .collect();
    names.sort_unstable_by_key(|name| name.0);
    assert_eq!(
        names,
        [
            (1, Left::Leaving),
            (2, Left::Leaving),
            (3, Left::Refused),
            (4, Left::Refused),
            (5, Left::Leaving),
            (6, Left::Leaving),
            (7, Left::Ended),
        ],
        "{channels} channels"
    );
    assert_eq!(mixer.streams(), 0);
}

/// `count` blocks of `out` mixed, the garbage gathered.
fn blocks(
    mixer: &mut Mixer<Arc<[f32]>>,
    out: &mut [f32],
    garbage: &mut Vec<Garbage<Arc<[f32]>>>,
    count: usize,
) {
    for _ in 0..count {
        mixer.process(out);
        mixer.garbage(|item| {
            garbage.push(item);
            Ok(())
        });
    }
}

/// #2451: streams rendered ahead (`audio/ahead.rs`), read by the callback from their rings
/// while their render thread fills them: a start, a ring that runs dry, a stream that ends, a
/// control, a stop, and everything let go. The audio thread allocates nothing and frees
/// nothing; the render thread does what it likes.
///
/// The render thread is held by the streams' gate, not by the clock: first it may render 4800
/// frames of each, fewer than the blocks read, so a ring runs dry; then as much as it likes,
/// and the blocks are read until the second stream has ended.
#[test]
fn the_callback_allocates_and_frees_nothing_with_streams_rendered_ahead() {
    let mut ahead = Ahead::start().expect("a render thread");
    let gate = Arc::new(AtomicU64::new(4800));
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(RATE, 2).expect("a mixer");
    let first = begin(
        0,
        1,
        ahead.wrap(gated(None, false, &gate), RATE, 0.05),
        0.5,
        0.0,
    );
    let second = ahead.wrap(gated(Some(9000), true, &gate), RATE, 0.05);
    let second = begin(1, 2, second, 0.5, 0.0);
    let mut supplies = [Some(first), Some(second)];
    let mut garbage: Vec<Garbage<Arc<[f32]>>> = Vec::with_capacity(16);
    let mut out = vec![0.0_f32; 2 * 4096];
    let mut ended = false;
    assert_no_alloc(|| {
        mixer.command(Command::Levels {
            master: 1.0,
            buses: [1.0; BUSES],
        });
        mixer.command(Command::Mix(params()));
        for place in &mut supplies {
            assert!(mixer.supply(place.take().expect("a start")).is_ok());
        }
        // More than the gate lets the render make: a ring runs dry.
        blocks(&mut mixer, &mut out, &mut garbage, 40);
        gate.store(u64::MAX, Ordering::SeqCst);
        // The second played to its end, the render thread let go (a thousand naps of a
        // millisecond at the most).
        for _ in 0..1000 {
            blocks(&mut mixer, &mut out, &mut garbage, 1);
            ended = garbage.iter().any(|item| {
                matches!(
                    item,
                    Garbage::Stream {
                        serial: 2,
                        left: Left::Ended,
                        ..
                    }
                )
            });
            if ended {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(
            mixer
                .supply(Supply::Set {
                    slot: 0,
                    control: 0,
                    value: 1.0,
                })
                .is_ok()
        );
        blocks(&mut mixer, &mut out, &mut garbage, 4);
        assert!(
            mixer
                .supply(Supply::Stop {
                    slot: 0,
                    fade: 0.05,
                })
                .is_ok()
        );
        blocks(&mut mixer, &mut out, &mut garbage, 4);
        while let Some(item) = mixer.let_go() {
            garbage.push(item);
        }
    });
    assert!(ended, "the second stream ended");
    assert!(ahead.dry().0 > 0, "a ring ran dry");
    let names: Vec<(u32, Left)> = (garbage.iter())
        .filter_map(|item| match item {
            Garbage::Stream { serial, left, .. } => Some((*serial, *left)),
            _ => None,
        })
        .collect();
    assert_eq!(names, [(2, Left::Ended), (1, Left::Leaving)]);
    drop(garbage);
    drop(ahead);
}
