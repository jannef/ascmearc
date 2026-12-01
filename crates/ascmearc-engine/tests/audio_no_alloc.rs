//! The mixer's callback allocates nothing and frees nothing (docs/design/audio.md §6.5, §8.3):
//! the test's own allocator aborts the test on either inside `assert_no_alloc`.
//!
//! The script takes every path a callback has: buffers handed over and refused, plays into a
//! full pool, voices giving way and being stopped, ducks up to the table's end and past it,
//! a buffer forgotten and its memory handed back, the levels and the numbers changed, the
//! focus lost, streaming voices started, moved, ended, and dropped, the queue filled, and
//! the limiter at work, in blocks of several sizes.
//!
//! A test of its own binary, since the allocator is the whole program's.

use ascmearc_engine::audio::{
    Change, Command, Garbage, Mixer, Play, QUEUE, Start, StreamEvent, VOICES_MAX,
};
use ascmearc_engine::frontend::{BUS_MAGIC, BUS_MUSIC, BUS_WORLD, BUSES, MixParams};
use ascmearc_synth::{Layer, Move, Sound, Voice, Wave};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const RATE: u32 = 48000;

fn params() -> MixParams {
    MixParams {
        voices: 16,
        streams: 4,
        steal_fade: 0.008,
        smooth: 0.02,
        duck_attack: 0.01,
        duck_release: 0.05,
        ducked: [true; BUSES],
        limiter_ceiling: 0.89,
        limiter_lookahead: 0.0015,
        limiter_release: 0.08,
    }
}

fn play(slot: u16) -> Play {
    Play {
        slot,
        delay: 0,
        gain: 1.0,
        pan: 0.0,
        bus: BUS_WORLD,
        priority: 5,
        group: u32::from(slot),
        instances: 200,
        duck: 1.0,
    }
}

fn note(freq: f64, seconds: f64) -> Voice {
    let sound = Sound {
        layers: vec![Layer {
            freq: Some(Move::fixed(freq)),
            hold: seconds,
            ..Layer::new(Wave::Saw)
        }],
    };
    Voice::new(&sound, RATE, 1).expect("a sound")
}

fn start(at: u64, key: u32, voice: &Voice) -> StreamEvent {
    StreamEvent {
        at,
        change: Change::Start(Start {
            key,
            voice: voice.clone(),
            bus: BUS_MUSIC,
            track: (key % 4) as u8,
            gain: 0.5,
            pan: 0.2,
            priority: (key % 3) as u8,
            group: key % 2,
            instances: 3,
        }),
    }
}

#[test]
fn the_callback_allocates_and_frees_nothing() {
    // Everything the callback is handed is made out here, as an output's host thread makes it.
    let mut mixer = Mixer::new(RATE);
    let mut buffers: Vec<Option<Box<[f32]>>> = vec![
        Some(vec![0.6; 4800].into()),
        Some(vec![-0.4; 300].into()),
        Some(vec![0.2; 48000].into()),
        // One for a slot that is held, and one for a slot that does not exist.
        Some(vec![0.1; 10].into()),
        Some(vec![0.1; 10].into()),
    ];
    let mut garbage: Vec<Garbage> = Vec::with_capacity(16);
    let long = note(110.0, 2.0);
    let short = note(880.0, 0.01);
    let mut out = vec![0.0_f32; 2 * 4096];
    let mut peak = 0.0_f32;
    let (mut held, mut notes) = (0, 0);

    assert_no_alloc(|| {
        let mut block = |mixer: &mut Mixer, frames: usize| {
            mixer.process(&mut out[..frames * 2]);
            peak = out[..frames * 2]
                .iter()
                .fold(peak, |peak, sample| peak.max(sample.abs()));
        };
        // Before its numbers: nothing plays, and nothing breaks.
        mixer.command(Command::Play(play(0)));
        block(&mut mixer, 64);
        mixer.command(Command::Mix(params()));
        mixer.command(Command::Levels {
            master: 1.0,
            buses: [1.0; BUSES],
        });
        for (slot, place) in [(0, 0), (1, 1), (2, 2), (2, 3), (60000, 4)] {
            let samples = buffers[place].take().expect("a buffer");
            if let Some(refused) = mixer.command(Command::Buffer { slot, samples }) {
                garbage.push(refused);
            }
        }

        // More plays than the pool has voices and than it has places; ducks past the table.
        for index in 0..VOICES_MAX as u32 * 3 {
            let delay = index * 7;
            let bus = if index % 2 == 0 { BUS_MAGIC } else { BUS_WORLD };
            mixer.command(Command::Play(Play {
                delay,
                bus,
                duck: 0.5,
                priority: (index / 48) as u8,
                pan: (index % 5) as f32 * 0.5 - 1.0,
                ..play((index % 3) as u16)
            }));
        }
        held = mixer.sounding().0;
        // Bad numbers.
        mixer.command(Command::Play(Play {
            gain: f32::NAN,
            ..play(0)
        }));
        mixer.command(Command::Play(Play { slot: 9, ..play(0) }));
        // A frame on, the voices that gave way before they began are gone, and a dozen that
        // all duck find room in the pool and not in the ducks' table.
        block(&mut mixer, 1);
        for _ in 0..12 {
            mixer.command(Command::Play(Play {
                duck: 0.5,
                priority: 9,
                ..play(1)
            }));
        }

        // Notes: more than the pool, some late, with their levels and tracks moving.
        for key in 0..12 {
            mixer.stream(start(
                u64::from(key) * 50,
                key,
                if key % 2 == 0 { &long } else { &short },
            ));
        }
        mixer.stream(StreamEvent {
            at: 700,
            change: Change::Level {
                key: 2,
                gain: 1.5,
                over: 4000,
            },
        });
        mixer.stream(StreamEvent {
            at: 900,
            change: Change::Track {
                track: 2,
                gain: 0.3,
                over: 500,
            },
        });
        mixer.stream(StreamEvent {
            at: 1500,
            change: Change::End { key: 4, over: 200 },
        });
        for frames in [1, 64, 256, 441, 1024, 4096, 3] {
            block(&mut mixer, frames);
            while let Some(done) = mixer.garbage() {
                garbage.push(done);
            }
        }
        notes = mixer.sounding().1;

        // A buffer forgotten while it plays, the levels and the numbers changed mid-sound,
        // the focus lost and found, a stop, the stream queue filled, and everything ended.
        mixer.command(Command::Forget { slot: 2 });
        mixer.command(Command::Forget { slot: 1 });
        mixer.command(Command::Levels {
            master: 0.5,
            buses: [0.7; BUSES],
        });
        mixer.command(Command::Hush(true));
        block(&mut mixer, 300);
        mixer.command(Command::Mix(MixParams {
            voices: 2,
            limiter_lookahead: 0.004,
            ..params()
        }));
        mixer.command(Command::Hush(false));
        mixer.command(Command::Play(play(0)));
        block(&mut mixer, 2000);
        mixer.command(Command::Stop);
        let now = mixer.clock();
        for index in 0..QUEUE as u64 + 5 {
            mixer.stream(StreamEvent {
                at: now + 100 + index,
                change: Change::Silence { over: 64 },
            });
        }
        for _ in 0..30 {
            block(&mut mixer, 4096);
            while let Some(done) = mixer.garbage() {
                garbage.push(done);
            }
        }
    });

    assert_eq!(held, VOICES_MAX * 2, "the pool's every place was held");
    assert!(notes >= 3, "the notes sounded: {notes}");
    assert!(peak > 0.88 && peak <= 0.89, "the limiter worked: {peak}");
    let counts = mixer.counts();
    assert!(
        counts.dropped > 0 && counts.refused > 0 && counts.late > 0,
        "{counts:?}"
    );
    assert!(counts.unducked > 0 && counts.overflowed == 5, "{counts:?}");
    // Both refused buffers and both forgotten ones came back, to be freed out here.
    let mut slots: Vec<u16> = garbage.iter().map(|garbage| garbage.slot).collect();
    slots.sort_unstable();
    assert_eq!(slots, [1, 2, 2, 60000]);
    assert_eq!(mixer.sounding(), (0, 0));
}
