//! The desktop's output on a fake device (docs/design/audio.md §8.3): the real set-up thread,
//! rings, callback, and mixer, with a [`System`] whose "audio thread" mixes a block when a test
//! pulls one, **under `assert_no_alloc`** (the test's allocator aborts on an allocation or a
//! free inside it), and whose default output a test changes at will.
//!
//! - the game's thread is not needed: buffers arrive and a sound plays to its end with no frame
//!   sent, equal to the same mixer driven on one thread;
//! - a device change of rate re-renders the set at each new rate, by both ways of noticing (the
//!   stream's error; a changed default seen at a wake);
//! - a change of channels at the same rate renders nothing and keeps the cache, between every
//!   pair of 1, 2, 3, and 6 channels; the new layout's zeros are exact from its first block;
//! - a change of the Speakers setting reopens nothing;
//! - past the cache's cap a missed buffer is rendered and the last of the order forgotten, and
//!   the cap holds the same buffers at 768 000 Hz as at 48 000;
//! - no device is silence and one line; a rate outside the range opens the nearest listed one;
//! - the set-up thread takes a message within a step of a long rendering, and a hung one holds
//!   the host one wake at the most (timed: `--ignored`, local only);
//! - the callback's state dropped on a third thread hands everything back by the garbage ring;
//! - a panic in the mixer stays in the callback, and silence follows; a panic on the set-up
//!   thread tells the host the sound has stopped (#3242).
//!
//! A test waits on what the threads did (the fake's looks at the default output, a buffer
//! begun), never on the clock: a wait's five seconds only end a test that would hang.
//!
//! A test of its own binary, since the allocator is the whole program's.

use ascmearc_engine::audio::callback::{Callback, Samples, Streamed};
use ascmearc_engine::audio::layout::Speaker;
use ascmearc_engine::audio::system::{Config, Default, Listed, OnError, System, nearest};
use ascmearc_engine::audio::{Command, Garbage, Left, Line, Mixer, Output, Supply};
use ascmearc_engine::frontend::{
    Audio, AudioParams, BUS_MUSIC, BUS_WORLD, BUSES, Buffer, BufferMaker, InputEvent, Mark,
    MixParams, Play, SoundSet, Speakers, Step,
};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

include!("support/audio_fake.rs");

// ---------------------------------------------------------------------------------------------

#[test]
fn every_buffer_arrives_and_a_sound_plays_to_its_end_with_the_games_thread_away() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(6);
    host.until_opened(48000);
    until_rendered(&fake, &asked, 6, 48000);
    assert_eq!(
        begun_at(&asked, 48000),
        [0, 1, 2, 3, 4, 5],
        "in the set's order"
    );
    // Settled: every level arrived, and the limiter holds silence.
    pulled(&fake, 2048, 256);
    host.plays(vec![play(5)]);
    // The game's thread sends nothing more; the sound plays to its end (60 ms) all the same,
    // the samples of the same mixer driven on one thread.
    let heard = pulled(&fake, 4096, 256);
    let want = reference(48000, 2, 5, 2048, 4096, 256);
    assert!(heard.iter().any(|&sample| sample != 0.0));
    assert_eq!(heard, want);
    assert!(
        !asked.elsewhere.load(Ordering::SeqCst),
        "made on the set-up thread only"
    );
    assert!(host.output.stop().is_some());
}

#[test]
fn a_device_of_another_rate_renders_the_set_again_by_both_ways_of_noticing() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(4);
    host.until_opened(48000);
    until_rendered(&fake, &asked, 4, 48000);
    for (turn, rate) in [44100, 96000, 8000, 384_000, 768_000]
        .into_iter()
        .enumerate()
    {
        // Mid-sound.
        host.plays(vec![play(2)]);
        fake.pull(256);
        let opened = fake.opened().len();
        fake.set_default(Some(device("speakers", rate, 2)));
        if turn % 2 == 0 {
            // The stream's error: the configuration was invalidated under it.
            fake.fail();
        }
        // Else nothing is reported, and the set-up thread sees it at a wake.
        host.until_opened(rate);
        assert_eq!(fake.opened().len(), opened + 1);
        until_rendered(&fake, &asked, 4, rate);
        assert_eq!(begun_at(&asked, rate), [0, 1, 2, 3], "{rate}");
        // Each buffer at the new rate is the maker's: a play of one is its mixer's.
        pulled(&fake, settling(rate), 256);
        host.plays(vec![play(1)]);
        let heard = pulled(&fake, 2048, 256);
        let want = reference(rate, 2, 1, settling(rate), 2048, 256);
        assert!(heard.iter().any(|&sample| sample != 0.0), "{rate}");
        assert_eq!(heard, want, "{rate}");
    }
    assert!(!asked.elsewhere.load(Ordering::SeqCst));
    assert!(host.output.stop().is_some());
}

/// A host open on its speakers, and the looks at the default made when headphones come in:
/// another device, the same configuration.
fn headphones_in() -> (Fake, Host, u32) {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(2);
    host.until_opened(48000);
    let before = fake.set_default_seen(Some(device("headphones", 48000, 2)));
    host.until_opened(48000);
    (fake, host, before)
}

#[test]
fn a_changed_default_is_opened_at_the_next_look() {
    let (fake, _host, before) = headphones_in();
    assert_eq!(fake.opened_at().last(), Some(&(before + 1)));
}

#[test]
fn a_changed_default_is_opened_with_no_error() {
    let (fake, host, _) = headphones_in();
    assert!(host.events.is_empty());
    assert_eq!(fake.opened().len(), 2);
}

/// Each pair of 1, 2, 3, and 6 channels, both ways, at the same rate, the device changed with a
/// play on: `each` is given the new count and the blocks heard after a play in the new mixer.
/// The pairs walked and the buffers begun before them, the host, the fake, and the maker's log.
fn every_change_of_channels(mut each: impl FnMut(u16, &[f32])) -> (Walked, Host, Fake, Arc<Asked>) {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(3);
    host.until_opened(48000);
    until_rendered(&fake, &asked, 3, 48000);
    let rendered = asked.begun().len();
    let counts = [1u16, 2, 3, 6];
    let mut turn = 0;
    let mut from = 2;
    let mut pairs = std::collections::BTreeSet::new();
    for &a in &counts {
        for &b in &counts {
            if a == b {
                continue;
            }
            for to in [a, b] {
                if to == from {
                    continue;
                }
                pairs.insert((from, to));
                host.plays(vec![play(2)]);
                fake.pull(256);
                fake.set_default(Some(device(&format!("device {turn}"), 48000, to)));
                if turn % 2 == 1 {
                    fake.fail();
                }
                turn += 1;
                host.until_opened(48000);
                assert_eq!(fake.channels(), usize::from(to));
                host.plays(vec![play(2)]);
                each(to, &pulled(&fake, 1024, 256));
                from = to;
            }
        }
    }
    ((pairs, rendered), host, fake, asked)
}

/// The pairs of channel counts walked, and the buffers begun before the walk.
type Walked = (std::collections::BTreeSet<(u16, u16)>, usize);

#[test]
fn every_change_of_channels_is_walked_both_ways() {
    let ((pairs, _), ..) = every_change_of_channels(|_, _| {});
    assert_eq!(pairs.len(), 12, "every pair, both ways: {pairs:?}");
}

#[test]
fn a_change_of_channels_at_the_same_rate_renders_nothing_again() {
    let ((_, rendered), .., asked) = every_change_of_channels(|_, _| {});
    assert_eq!(asked.begun().len(), rendered);
}

#[test]
fn a_change_of_channels_at_the_same_rate_plays_the_kept_buffers() {
    every_change_of_channels(|to, heard| {
        assert!(heard.iter().any(|&sample| sample != 0.0), "→ {to}");
    });
}

/// The layout's guess for the count names slots 0..3 at the most; every other slot is exact
/// zeros, from the first block.
#[test]
fn a_change_of_channels_leaves_the_slots_the_layout_names_not_exact_zeros() {
    every_change_of_channels(|to, heard| {
        let named: &[usize] = match to {
            1 => &[0],
            2 => &[0, 1],
            3 => &[0, 1, 2],
            _ => &[0, 1, 3],
        };
        for frame in heard.chunks_exact(usize::from(to)) {
            for (slot, sample) in frame.iter().enumerate() {
                if !named.contains(&slot) {
                    assert_eq!(sample.to_bits(), 0, "→ {to}, slot {slot}");
                }
            }
        }
    });
}

#[test]
fn a_change_of_rate_and_channels_together_renders_the_set_again() {
    let (_, mut host, fake, asked) = every_change_of_channels(|_, _| {});
    fake.set_default(Some(device("receiver", 96000, 6)));
    host.until_opened(96000);
    until_rendered(&fake, &asked, 3, 96000);
    assert_eq!(begun_at(&asked, 96000), [0, 1, 2]);
}

#[test]
fn a_speakers_change_reopens_nothing() {
    let fake = Fake::new(Some(device("receiver", 48000, 6)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(3);
    host.until_opened(48000);
    until_rendered(&fake, &asked, 3, 48000);
    for speakers in [
        Speakers::Stereo,
        Speakers::TwoOne,
        Speakers::Mono,
        Speakers::Auto,
    ] {
        host.frame(Audio {
            params: AudioParams {
                speakers,
                ..levels()
            },
            plays: vec![play(2)],
            ..Audio::default()
        });
        pulled(&fake, 4096, 256);
    }
    fake.after_looks(3);
    host.frame(Audio::default());
    assert_eq!(fake.opened().len(), 1);
    assert!(host.events.is_empty());
}

#[test]
fn past_the_cap_a_missed_buffer_is_rendered_and_the_last_of_the_order_forgotten() {
    // At 48 000 Hz buffers 0 to 3 take 3840, 15 360, 23 040, and 7680 bytes: the cap holds
    // the first three and half the fourth, so the in-order pass ends at the fourth.
    let size = |number: u32, rate: u32| rendering(number, rate).samples.len() * 4;
    let held = (0..3).map(|number| size(number, 48000)).sum::<usize>();
    let cap_mb = (held + size(3, 48000) / 2) as f32 / 1_048_576.0;
    for rate in [48000, 768_000] {
        let fake = Fake::new(Some(device("speakers", rate, 2)));
        let asked = Arc::new(Asked::default());
        let mut host = Host::start(&fake, Maker::new(&asked));
        host.frame(Audio {
            params: levels(),
            mix: Some(MixParams {
                cache_mb: cap_mb,
                resume_fade: 0.25,
                music_kib: 16384,
                ahead: ascmearc_engine::frontend::RenderAhead::OFF,
                ..params()
            }),
            sounds: Some(set(6)),
            ..Audio::default()
        });
        host.until_opened(rate);
        until_rendered(&fake, &asked, 4, rate);
        // The in-order pass rendered the fourth, found it past the cap, and stopped: the same
        // three are held at both rates, the cap scaling with the rate.
        assert_eq!(begun_at(&asked, rate), [0, 1, 2, 3], "{rate}");
        // A play of the fifth misses: it is reported, rendered, and room made for it by
        // forgetting from the end of the order.
        host.plays(vec![play(4)]);
        eventually("the missed buffer rendered", || {
            fake.pull(64);
            begun_at(&asked, rate).contains(&4)
        });
        until_rendered(&fake, &asked, 5, rate);
        pulled(&fake, settling(rate), 256);
        host.plays(vec![play(4)]);
        let heard = pulled(&fake, 4096, 256);
        assert!(
            heard.iter().any(|&sample| sample != 0.0),
            "{rate}: it plays"
        );
        // The last of the order held (2) went to make room: played, it misses and comes back.
        host.plays(vec![play(2)]);
        eventually("the forgotten buffer rendered again", || {
            fake.pull(64);
            begun_at(&asked, rate).iter().filter(|&&n| n == 2).count() == 2
        });
        assert!(host.output.stop().is_some());
    }
}

#[test]
fn a_buffer_larger_than_the_whole_cache_is_not_kept_and_forgets_nothing() {
    // 20 000 bytes hold the first two (3840 and 15 360 bytes); the third (23 040) is larger
    // than the whole cap, and the fourth (7680) does not fit beside the first two.
    let cap_mb = 20_000.0 / 1_048_576.0;
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.frame(Audio {
        params: levels(),
        mix: Some(MixParams {
            cache_mb: cap_mb,
            resume_fade: 0.25,
            music_kib: 16384,
            ahead: ascmearc_engine::frontend::RenderAhead::OFF,
            ..params()
        }),
        sounds: Some(set(4)),
        ..Audio::default()
    });
    host.until_opened(48000);
    // The in-order pass goes on past the one that can never be held.
    until_rendered(&fake, &asked, 4, 48000);
    assert_eq!(begun_at(&asked, 48000), [0, 1, 2, 3]);
    // Its plays miss, and it is not rendered again: nothing is forgotten for it.
    for _ in 0..3 {
        host.plays(vec![play(2)]);
        pulled(&fake, 1024, 256);
    }
    fake.after_looks(3);
    pulled(&fake, settling(48000), 256);
    // The first is still held: it plays, rendering nothing.
    host.plays(vec![play(0)]);
    let heard = pulled(&fake, 2048, 256);
    assert!(heard.iter().any(|&sample| sample != 0.0));
    assert_eq!(begun_at(&asked, 48000), [0, 1, 2, 3]);
    assert!(
        (host.logs.iter()).any(|line| line.contains("larger than the sound cache")),
        "{:?}",
        host.logs
    );
    assert!(host.output.stop().is_some());
}

/// A host with no output device, after ten tries at one.
fn no_device() -> (Fake, Host, Arc<Asked>) {
    let fake = Fake::new(None);
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(2);
    fake.after_asks(10);
    host.frame(Audio::default());
    (fake, host, asked)
}

#[test]
fn no_device_is_one_line() {
    let (_fake, host, _) = no_device();
    assert_eq!(host.logs.len(), 1, "{:?}", host.logs);
    assert!(host.logs[0].contains("no audio output device"));
}

#[test]
fn no_device_is_silence() {
    let (_fake, host, asked) = no_device();
    assert!(host.events.is_empty());
    assert!(asked.begun().is_empty());
}

#[test]
fn a_device_appearing_is_opened() {
    let (fake, mut host, _) = no_device();
    fake.set_default(Some(device("speakers", 48000, 2)));
    host.until_opened(48000);
    assert_eq!(fake.opened().len(), 1);
}

#[test]
fn a_device_opened_is_a_line_for_the_log() {
    let (fake, mut host, _) = no_device();
    fake.set_default(Some(device("speakers", 48000, 2)));
    host.until_opened(48000);
    host.frame(Audio::default());
    assert!(
        (host.logs.iter()).any(|line| line == "audio device open: 48000 Hz, 2 channel(s)"),
        "{:?}",
        host.logs
    );
}

/// A host whose default output is at a rate outside the range, with no configuration listed,
/// after five tries at it.
fn out_of_range() -> (Fake, Host) {
    let fake = Fake::new(Some(device("converter", 1_000_000, 2)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(1);
    fake.after_asks(5);
    host.frame(Audio::default());
    (fake, host)
}

#[test]
fn a_rate_outside_the_range_with_nothing_listed_is_silence_and_one_line() {
    let (_fake, host) = out_of_range();
    assert!(host.events.is_empty());
    assert_eq!(host.logs.len(), 1, "{:?}", host.logs);
}

#[test]
fn a_rate_outside_the_range_opens_the_nearest_listed() {
    let (fake, mut host) = out_of_range();
    fake.world().listed = vec![Listed {
        channels: 2,
        min: 44100,
        max: 1_000_000,
    }];
    host.until_opened(768_000);
}

// Timed (#2931): how many steps go by before the stop is taken depends on how the threads are
// scheduled. CI runs none; run it with `--ignored` after changing the set-up thread.
#[test]
#[ignore = "local only: decided by thread timing"]
fn the_set_up_thread_takes_a_message_within_a_step_of_a_long_rendering() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let mut maker = Maker::new(&asked);
    // Ten seconds of sound, a step a millisecond: about 120 steps.
    maker.seconds = Some(10);
    maker.pause = Duration::from_millis(1);
    let mut host = Host::start(&fake, maker);
    host.begin(1);
    host.until_opened(48000);
    eventually("the rendering under way", || {
        asked.steps.load(Ordering::SeqCst) > 5
    });
    let before = asked.steps.load(Ordering::SeqCst);
    assert!(host.output.stop().is_some(), "it stopped");
    let after = asked.steps.load(Ordering::SeqCst);
    assert!(
        after - before <= 2,
        "{} steps after the stop",
        after - before
    );
}

// Timed (#2931): the bound is wall-clock time. CI runs none; run it with `--ignored` after
// changing how the host stops the set-up thread.
#[test]
#[ignore = "local only: decided by wall-clock time"]
fn a_hung_set_up_thread_holds_the_host_one_wake_at_the_most() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(1);
    host.until_opened(48000);
    fake.world().hang = Some(Duration::from_secs(3));
    eventually("the look at the default hangs", || fake.world().hanging);
    let asked_to_stop = Instant::now();
    assert!(host.output.stop().is_none(), "left behind");
    let held = asked_to_stop.elapsed();
    assert!(held < Duration::from_secs_f32(WAKE * 10.0), "{held:?}");
}

#[test]
fn the_callbacks_state_dropped_on_a_third_thread_hands_everything_back() {
    let mixer: Mixer<Samples> = Mixer::new(48000, 2).expect("a mixer");
    let (mut commands, commands_out) = rtrb::RingBuffer::new(64);
    let (mut supplies, supplies_out) = rtrb::RingBuffer::new(64);
    let (garbage_in, mut garbage) = rtrb::RingBuffer::<Garbage<Samples>>::new(64);
    let (misses_in, _misses) = rtrb::RingBuffer::new(64);
    let mut callback = Callback::new(mixer, commands_out, supplies_out, garbage_in, misses_in, 64);
    let kept: Vec<Samples> = (0..10).map(|n| vec![0.1 * n as f32; 480].into()).collect();
    for (number, samples) in kept.iter().enumerate() {
        let supply = Supply::Buffer {
            number: number as u32,
            channels: 1,
            lfe: false,
            samples: Arc::clone(samples),
        };
        assert!(supplies.push(supply).is_ok());
    }
    assert!(commands.push(Command::Mix(params())).is_ok());
    assert!(commands.push(Command::Play(play(3))).is_ok());
    let mut out = vec![0.0; 128];
    assert_no_alloc(|| callback.fill(&mut out));
    std::thread::spawn(move || drop(callback))
        .join()
        .expect("the third thread");
    let mut back = Vec::new();
    while let Ok(item) = garbage.pop() {
        match item {
            Garbage::Buffer { number, samples } => back.push((number, samples)),
            Garbage::Refused { number, .. } => panic!("refused {number}"),
            Garbage::Stream { .. } => panic!("no stream here"),
        }
    }
    back.sort_by_key(|(number, _)| *number);
    assert_eq!(back.len(), kept.len());
    drop(back);
    // Every reference came back here: the kept ones are the last.
    assert!(kept.iter().all(|samples| Arc::strong_count(samples) == 1));
}

/// A steady stream, for the callback's own stream paths.
struct Hum(u64);

impl ascmearc_engine::frontend::Stream for Hum {
    fn render(&mut self, out: &mut [f32]) -> bool {
        out.fill(0.25);
        self.0 += (out.len() / 2) as u64;
        true
    }

    fn set(&mut self, _control: u16, _value: f32) {}

    fn mark(&self) -> Mark {
        Mark([self.0, 0])
    }
}

/// docs/design/music.md §11.3: a third start for a slot waits in the callback, and nothing
/// behind it in the ring is taken before it; the callback's `Drop` hands the waiting start
/// back as refused, with the two streams the mixer holds, and frees none of them.
#[test]
fn a_start_waiting_for_its_slot_keeps_its_place_and_comes_back_when_the_callback_goes() {
    let mixer: Mixer<Samples> = Mixer::new(48000, 2).expect("a mixer");
    let (mut commands, commands_out) = rtrb::RingBuffer::new(64);
    let (mut supplies, supplies_out) = rtrb::RingBuffer::new(64);
    let (garbage_in, mut garbage) = rtrb::RingBuffer::<Garbage<Samples>>::new(64);
    let (misses_in, _misses) = rtrb::RingBuffer::new(64);
    let mut callback = Callback::new(mixer, commands_out, supplies_out, garbage_in, misses_in, 64);
    let start = |serial, fade| Supply::Start {
        slot: 0,
        serial,
        stream: Box::new(Hum(0)) as Streamed,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade,
    };
    assert!(commands.push(Command::Mix(params())).is_ok());
    assert!(supplies.push(start(1, 0.0)).is_ok());
    let mut out = vec![0.0; 128];
    assert_no_alloc(|| callback.fill(&mut out));
    // The second replaces the first over a second; the third finds both places taken.
    assert!(supplies.push(start(2, 1.0)).is_ok());
    assert!(supplies.push(start(3, 1.0)).is_ok());
    let samples: Samples = vec![0.5; 480].into();
    let buffer = Supply::Buffer {
        number: 0,
        channels: 1,
        lfe: false,
        samples: Arc::clone(&samples),
    };
    assert!(supplies.push(buffer).is_ok());
    // 64 frames: the older stream is still going over the steal fade (384 frames).
    assert_no_alloc(|| callback.fill(&mut out));
    assert_eq!(callback.mixer().streams(), 2);
    assert_eq!(
        supplies.slots(),
        63,
        "the buffer behind the waiting start is not taken"
    );
    assert!(garbage.is_empty());

    std::thread::spawn(move || drop(callback))
        .join()
        .expect("the third thread");
    let mut back = Vec::new();
    while let Ok(item) = garbage.pop() {
        match item {
            Garbage::Stream {
                slot,
                serial,
                left,
                stream,
            } => back.push((slot, serial, left, stream.mark().0[0] > 0)),
            other => panic!("not a stream: {other:?}"),
        }
    }
    back.sort_by_key(|&(_, serial, ..)| serial);
    assert_eq!(
        back,
        [
            (0, 1, Left::Leaving, true),
            (0, 2, Left::Current, true),
            (0, 3, Left::Refused, false),
        ]
    );
    // The buffer never taken goes with the ring, here.
    drop(supplies);
    assert_eq!(Arc::strong_count(&samples), 1);
}

/// A stream that panics whenever it is asked for frames, counting the asks.
struct Boom(Arc<AtomicU32>);

impl ascmearc_engine::frontend::Stream for Boom {
    fn render(&mut self, _out: &mut [f32]) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        panic!("the stream broke");
    }

    fn set(&mut self, _control: u16, _value: f32) {}

    fn mark(&self) -> Mark {
        Mark([0, 0])
    }
}

/// #3242: a panic in the mixer stays in the callback (through cpal's thread on macOS it would
/// abort the process): that block and every one after are silence, and the mixer is asked
/// nothing more. Not under `assert_no_alloc`: a panic allocates.
#[test]
fn a_panic_in_the_mixer_stays_in_the_callback_and_silence_follows() {
    let mixer: Mixer<Samples> = Mixer::new(48000, 2).expect("a mixer");
    let (mut commands, commands_out) = rtrb::RingBuffer::new(64);
    let (mut supplies, supplies_out) = rtrb::RingBuffer::new(64);
    let (garbage_in, _garbage) = rtrb::RingBuffer::<Garbage<Samples>>::new(64);
    let (misses_in, _misses) = rtrb::RingBuffer::new(64);
    let mut callback = Callback::new(mixer, commands_out, supplies_out, garbage_in, misses_in, 64);
    let asks = Arc::new(AtomicU32::new(0));
    assert!(commands.push(Command::Mix(params())).is_ok());
    let start = Supply::Start {
        slot: 0,
        serial: 1,
        stream: Box::new(Boom(Arc::clone(&asks))) as Streamed,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
    };
    assert!(supplies.push(start).is_ok());
    for _ in 0..2 {
        let mut out = vec![1.0; 128];
        callback.fill(&mut out);
        assert!(out.iter().all(|&sample| sample == 0.0), "silence");
    }
    assert_eq!(
        asks.load(Ordering::SeqCst),
        1,
        "asked once, then never again"
    );
}

/// #3242: a panic on the set-up thread (here its maker's, rendering a buffer) is caught there:
/// the host is told the sound has stopped, with error lines for the log, and the thread has
/// ended.
#[test]
fn a_panic_on_the_set_up_thread_tells_the_host_the_sound_has_stopped() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let mut maker = Maker::new(&asked);
    maker.boom = true;
    let mut host = Host::start(&fake, maker);
    host.begin(2);
    eventually("the sound stopped", || {
        host.frame(Audio {
            params: levels(),
            ..Audio::default()
        });
        host.events.contains(&InputEvent::AudioStopped)
    });
    // #3251: both lines stand out in the log, at the error level.
    for line in ["set-up thread panicked", "sound has stopped"] {
        assert!(
            host.errors.iter().any(|error| error.contains(line)),
            "{line:?} in {:?}",
            host.errors
        );
    }
    assert!(host.output.stop().is_some(), "the thread has ended");
}
