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

use ascmearc_engine::audio::{Command, Garbage, Mixer, Supply, TABLE, VOICES_MAX};
use ascmearc_engine::frontend::{BUS_MAGIC, BUS_WORLD, BUSES, MixParams, Play, Speakers};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use std::sync::Arc;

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
