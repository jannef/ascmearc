//! The web's path is the desktop's, sample for sample: a set rendered by the worker, sent in
//! pieces into the worklet's region, adopted, and played through the worklet's mixer gives
//! the very samples the desktop's mixer gives for the same plays (its buffers by reference,
//! rendered by the same maker), at two and six channels. And the region's places, the
//! worker's cache, and the module's sizes.

use crate::region::Region;
use crate::worker::{Action, Worker};
use crate::worklet::{Heard, PIECE, QUANTUM, Worklet};
use crate::{BASE_PAGES, SPARE_BYTES, pages};
use ascmearc_engine::audio::{Command, Mixer, Supply, TABLE, wire};
use ascmearc_engine::frontend::{BUS_INTERFACE, BUS_MAGIC, BUSES, MixParams, Play, Speakers};
use ascmearc_synth::set::{self, Maker, Step};
use ascmearc_synth::{Category, Curve, Layer, Loudness, Move, Reverb, Sound, Wave};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

fn loudness() -> Loudness {
    Loudness {
        reference: -18.0,
        ceiling: -6.0,
        window: [0.1, 0.4],
        trim: -66.0,
        crossover: 120.0,
    }
}

/// A beep: one square, mono.
fn beep() -> Sound {
    let mut layer = Layer::new(Wave::Pulse);
    layer.freq = Some(Move::fixed(880.0));
    layer.attack = 0.002;
    layer.hold = 0.07;
    layer.decay = 0.03;
    layer.curve = Curve::Linear;
    Sound::new("beep", Category::Interface, vec![layer])
}

/// A rumble with a room of two ears and a feed: stereo, and an LFE plane.
fn rumble() -> Sound {
    let mut layer = Layer::new(Wave::Brown);
    layer.lowpass = Some(Move::fixed(900.0));
    layer.attack = 0.005;
    layer.hold = 0.05;
    layer.decay = 0.25;
    let mut sound = Sound::new("rumble", Category::Magic, vec![layer]);
    sound.reverb = Some(Reverb {
        size: 1.0,
        decay: 0.3,
        damp: 3000.0,
        mix: 0.3,
        width: 0.8,
    });
    sound.lfe = Some(-6.0);
    sound
}

fn set() -> Vec<u8> {
    set::pack(&[beep(), rumble()], &loudness(), &[])
}

fn params() -> MixParams {
    let mut spares = [false; BUSES];
    spares[4] = true;
    MixParams {
        voices: 24,
        steal_fade: 0.008,
        smooth: 0.02,
        duck_attack: 0.01,
        duck_release: 0.4,
        spares,
        limiter_ceiling: 0.891_250_9,
        limiter_lookahead: 0.0015,
        limiter_release: 0.08,
        wake: 0.25,
        cache_mb: 32.0,
        resume_fade: 0.25,
    }
}

fn play(buffer: u32, bus: u8, delay: f32, pan: f32) -> Play {
    Play {
        buffer,
        delay,
        gain: 0.8,
        pan,
        width: 1.0,
        bus,
        priority: 5,
        group: buffer,
        instances: 2,
        duck: if bus == BUS_MAGIC { 0.5 } else { 1.0 },
    }
}

/// The commands of the test: the levels, the numbers, a beep at once, the rumble a little
/// later and to the left, another beep over it.
fn commands() -> Vec<Command> {
    vec![
        Command::Levels {
            master: 0.36,
            buses: [1.0; BUSES],
        },
        Command::Mix(params()),
        Command::Speakers(Speakers::Auto),
        Command::Play(play(0, BUS_INTERFACE, 0.0, 0.0)),
        Command::Play(play(1, BUS_MAGIC, 0.01, -0.5)),
        Command::Play(play(0, BUS_INTERFACE, 0.05, 0.3)),
    ]
}

/// The desktop's: each buffer made by the maker, held by reference, the commands done, then
/// `frames` mixed in blocks of 512.
fn desktop(rate: u32, channels: usize, frames: usize) -> Vec<f32> {
    let mut maker = Maker::default();
    let count = maker.load(&set()).expect("the set loads");
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(rate, channels).expect("a mixer");
    for number in 0..count {
        assert!(maker.begin(number, rate));
        let rendering = loop {
            match maker.step() {
                Step::More => {}
                Step::Done(rendering) => break rendering,
                Step::Failed(why) => panic!("{why}"),
            }
        };
        let supply = Supply::Buffer {
            number,
            channels: rendering.channels as u8,
            lfe: rendering.feed,
            samples: rendering.samples.into(),
        };
        mixer.supply(supply).expect("taken");
    }
    for command in commands() {
        mixer.command(command);
    }
    let mut out = vec![0.0; frames * channels];
    for block in out.chunks_mut(512 * channels) {
        mixer.process(block);
    }
    out
}

/// The web's: the worker renders and the script's part is done here as the scripts do it
/// (each buffer copied out in pieces into the worklet's inbox), the commands go as words, and
/// the worklet makes quanta of 128 frames, planar, interleaved again here.
fn web(rate: u32, channels: usize, frames: usize) -> Vec<f32> {
    let mut worker = Worker::new(rate, params().cache_mb);
    let set = set();
    worker.inbox(set.len()).copy_from_slice(&set);
    assert_eq!(worker.load(), Ok(2));
    let mut worklet = Worklet::new(rate, channels, params().cache_mb).expect("a worklet");
    deliver(&mut worker, &mut worklet);
    let mut words = Vec::new();
    for command in commands() {
        wire::write(command, &mut words);
    }
    worklet.command_inbox()[..words.len()].copy_from_slice(&words);
    assert_eq!(worklet.commands(words.len()), commands().len());
    let mut out = vec![0.0; frames * channels];
    for block in out.chunks_mut(QUANTUM * channels) {
        let frames = block.len() / channels;
        worklet.process(frames);
        for frame in 0..frames {
            for channel in 0..channels {
                block[frame * channels + channel] = worklet.out()[channel * QUANTUM + frame];
            }
        }
    }
    out
}

/// What the worker's script and the worklet's do between them until the worker is idle.
fn deliver(worker: &mut Worker, worklet: &mut Worklet) {
    loop {
        match worker.step() {
            Action::Idle => break,
            Action::Worked => {}
            Action::Forget(number) => worklet.forget(number),
            Action::Failed(number, why) => panic!("buffer {number}: {why}"),
            Action::Send => {
                let ready = worker.ready().expect("a buffer to send");
                assert!(worklet.place(ready.number, ready.samples.len()));
                for piece in ready.samples.chunks(PIECE) {
                    worklet.piece_inbox()[..piece.len()].copy_from_slice(piece);
                    assert!(worklet.piece(piece.len()));
                }
                assert!(worklet.adopt(ready.channels, ready.lfe));
                worker.sent();
            }
        }
    }
}

fn hash(samples: &[f32]) -> u64 {
    samples.iter().fold(0xcbf2_9ce4_8422_2325, |hash, sample| {
        (hash ^ u64::from(sample.to_bits())).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
fn the_web_mixes_what_the_desktop_mixes_to_the_bit() {
    for (rate, channels) in [(48000, 2), (48000, 6), (44100, 2), (96000, 6)] {
        let frames = rate as usize / 2;
        let desktop = desktop(rate, channels, frames);
        let web = web(rate, channels, frames);
        assert!(desktop.iter().any(|&s| s != 0.0), "something sounds");
        assert_eq!(hash(&desktop), hash(&web), "{rate} Hz, {channels} channels");
    }
}

#[test]
fn six_channels_carry_the_ears_and_the_feed_and_nothing_else() {
    let out = web(48000, 6, 24000);
    let channel = |c: usize| out.iter().skip(c).step_by(6).copied().collect::<Vec<f32>>();
    assert!(channel(0).iter().any(|&s| s != 0.0));
    assert!(channel(1).iter().any(|&s| s != 0.0));
    assert!(channel(3).iter().any(|&s| s != 0.0), "the feed in slot 3");
    for silent in [2, 4, 5] {
        assert!(
            channel(silent).iter().all(|&s| s.to_bits() == 0),
            "{silent}"
        );
    }
}

#[test]
fn a_forgotten_buffer_frees_its_place_and_the_worker_hears_it() {
    let mut worker = Worker::new(48000, 32.0);
    let set = set();
    worker.inbox(set.len()).copy_from_slice(&set);
    worker.load().expect("loads");
    let mut worklet = Worklet::new(48000, 2, 32.0).expect("a worklet");
    deliver(&mut worker, &mut worklet);
    let held = worklet.region().used();
    assert!(held > 0);
    assert_eq!(worker.bytes(), held * 4);
    // A new set forgets both; the worklet frees them after its next quantum.
    worker.inbox(set.len()).copy_from_slice(&set);
    worker.load().expect("loads");
    deliver(&mut worker, &mut worklet);
    worklet.process(QUANTUM);
    let news = worklet.news().to_vec();
    worklet.news_taken();
    assert_eq!(news, [Heard::Freed as u32, 1, Heard::Freed as u32, 0]);
    assert_eq!(worklet.region().used(), 0);
    for pair in news.chunks(2) {
        worker.heard(Heard::of(pair[0]).expect("a kind"), pair[1]);
    }
    assert_eq!(worker.bytes(), 0);
    // And the new set is sent again into the freed places.
    deliver(&mut worker, &mut worklet);
    assert_eq!(worklet.region().used(), held);
}

#[test]
fn a_play_of_a_buffer_not_there_is_reported_once() {
    let mut worklet = Worklet::new(48000, 2, 32.0).expect("a worklet");
    let mut words = Vec::new();
    for command in commands() {
        wire::write(command, &mut words);
    }
    worklet.command_inbox()[..words.len()].copy_from_slice(&words);
    worklet.commands(words.len());
    worklet.process(QUANTUM);
    assert_eq!(
        worklet.news(),
        [Heard::Missed as u32, 0, Heard::Missed as u32, 1]
    );
}

#[test]
fn a_buffer_with_no_place_is_said_to_have_no_room() {
    // A cache of a tenth of a megabyte at 8 kHz: 17 476 bytes, 4369 samples.
    let mut worklet = Worklet::new(8000, 2, 0.1).expect("a worklet");
    assert!(!worklet.place(3, 5000));
    assert_eq!(worklet.news(), [Heard::NoRoom as u32, 3]);
    assert!(worklet.place(3, 4000));
    // A piece past its end is refused; a buffer not whole is not adopted.
    worklet.piece_inbox()[..10].fill(0.5);
    assert!(worklet.piece(10));
    assert!(!worklet.adopt(1, false));
    // A number past the table is refused for good.
    worklet.news_taken();
    assert!(!worklet.place(TABLE as u32, 10));
    assert_eq!(worklet.news(), [Heard::Refused as u32, TABLE as u32]);
}

#[test]
fn places_are_first_fit_and_freed_ones_are_taken_again() {
    let mut region = Region::new(100, 8);
    assert_eq!(region.take(30), Some(0));
    assert_eq!(region.take(30), Some(30));
    assert_eq!(region.take(30), Some(60));
    assert_eq!(region.take(30), None);
    assert!(region.write(30, 0, &[1.0; 30]));
    assert!(!region.write(30, 1, &[1.0; 30]), "past its end");
    let middle = region.adopt(30).expect("pending");
    assert!(
        !region.write(30, 0, &[2.0]),
        "an adopted place is not written"
    );
    assert_eq!(middle, &[1.0; 30]);
    assert!(region.cancel(0));
    assert!(!region.cancel(30), "adopted: given back by its handle only");
    assert!(region.release(middle));
    assert_eq!(region.take(55), Some(0));
    assert_eq!(region.take(5), Some(55));
    assert_eq!(region.take(11), None);
    assert_eq!(region.take(10), Some(90));
    assert_eq!(region.used(), 100);
    // A handle that is not the region's is not released.
    assert!(!region.release(&[1.0; 30]));
}

#[test]
fn the_cache_stops_at_the_cap_and_a_miss_makes_room_from_the_end() {
    let set = set::pack(&[beep(), beep(), beep(), beep()], &loudness(), &[]);
    // Each beep is 0.1 s at 8 kHz: 801 samples, 3204 bytes. The cap holds two.
    let cap_mb = 7000.0 * 6.0 / 1_048_576.0;
    let mut worker = Worker::new(8000, cap_mb);
    worker.inbox(set.len()).copy_from_slice(&set);
    assert_eq!(worker.load(), Ok(4));
    let mut worklet = Worklet::new(8000, 2, cap_mb).expect("a worklet");
    deliver(&mut worker, &mut worklet);
    assert!(worklet.region().used() > 0);
    let sent = worker.bytes();
    assert!(sent <= 7000 && sent > 3500, "two held: {sent}");
    // A play of buffer 3 misses: the worker forgets from the end (buffer 1) to make room.
    worker.heard(Heard::Missed, 3);
    loop {
        match worker.step() {
            Action::Worked => {}
            Action::Forget(number) => {
                assert_eq!(number, 1);
                worklet.forget(number);
            }
            Action::Idle => break,
            other => panic!("{other:?}"),
        }
    }
    // It waits for the place to come back, then sends.
    worklet.process(QUANTUM);
    let news = worklet.news().to_vec();
    worklet.news_taken();
    assert_eq!(news, [Heard::Freed as u32, 1]);
    worker.heard(Heard::Freed, 1);
    assert_eq!(worker.step(), Action::Send);
    let ready = worker.ready().expect("the missed buffer");
    assert_eq!(ready.number, 3);
}

/// A beep of `units` tenths of a second, named `name`.
fn tone(name: &str, units: f64) -> Sound {
    let mut layer = Layer::new(Wave::Pulse);
    layer.freq = Some(Move::fixed(440.0));
    layer.attack = 0.002;
    layer.hold = 0.1 * units - 0.032;
    layer.decay = 0.03;
    layer.curve = Curve::Linear;
    Sound::new(name, Category::Interface, vec![layer])
}

/// What the scripts do until neither side has anything left to do: the worker's steps, and
/// the worklet's quanta and news. The numbers placed and adopted, in order, and those the
/// worker forgot.
fn exchange(worker: &mut Worker, worklet: &mut Worklet) -> (Vec<u32>, Vec<u32>) {
    let (mut placed, mut forgot) = (Vec::new(), Vec::new());
    for _ in 0..100_000 {
        match worker.step() {
            Action::Worked => {}
            Action::Failed(number, why) => panic!("buffer {number}: {why}"),
            Action::Forget(number) => {
                forgot.push(number);
                worklet.forget(number);
            }
            Action::Send => {
                let ready = worker.ready().expect("a buffer to send");
                if worklet.place(ready.number, ready.samples.len()) {
                    for piece in ready.samples.chunks(PIECE) {
                        worklet.piece_inbox()[..piece.len()].copy_from_slice(piece);
                        assert!(worklet.piece(piece.len()));
                    }
                    if worklet.adopt(ready.channels, ready.lfe) {
                        placed.push(ready.number);
                    }
                }
                worker.sent();
            }
            Action::Idle => {
                worklet.process(QUANTUM);
                let news = worklet.news().to_vec();
                worklet.news_taken();
                if news.is_empty() {
                    return (placed, forgot);
                }
                for &[heard, number] in news.as_chunks::<2>().0 {
                    worker.heard(Heard::of(heard).expect("a kind"), number);
                }
            }
        }
    }
    panic!("the worker and the worklet never settled");
}

/// The region's places are first fit: once a miss has forgotten a buffer in the middle, the
/// bytes the worker counts may lie in stretches each too short for the missed buffer. It then
/// forgets more from the end of the order until it has a place (the review of #2385).
#[test]
fn a_miss_with_the_bytes_but_no_stretch_long_enough_forgets_more_and_is_placed() {
    // At 8 kHz, in tenths of a second: 0 = 4, 1 = 7, 2 = 2, 3 = 2, 4 = 4, 5 = 2. The cap holds
    // 0, 3, and 4.
    let units = [4.0, 7.0, 2.0, 2.0, 4.0, 2.0];
    let sounds: Vec<Sound> = units
        .iter()
        .enumerate()
        .map(|(i, &units)| tone(&format!("tone{i}"), units))
        .collect();
    let set = set::pack(&sounds, &loudness(), &[]);
    let mut maker = Maker::default();
    maker.load(&set).expect("the set loads");
    let lengths: Vec<usize> = (0..units.len() as u32)
        .map(|number| {
            assert!(maker.begin(number, 8000));
            loop {
                match maker.step() {
                    Step::More => {}
                    Step::Done(rendering) => break rendering.samples.len(),
                    Step::Failed(why) => panic!("{why}"),
                }
            }
        })
        .collect();
    let cap = lengths[0] + lengths[3] + lengths[4];
    // `cache_bytes` counts megabytes at 48 kHz: the three and less than a sample over.
    let cap_mb = ((cap * size_of::<f32>() + 2) * 6) as f32 / 1_048_576.0;
    let mut worker = Worker::new(8000, cap_mb);
    worker.inbox(set.len()).copy_from_slice(&set);
    assert_eq!(worker.load(), Ok(6));
    let mut worklet = Worklet::new(8000, 2, cap_mb).expect("a worklet");
    assert_eq!(worklet.region().len(), cap);
    // The in-order pass holds 0 (1 is past the cap); misses place 5, then 3 after it.
    assert_eq!(exchange(&mut worker, &mut worklet), (vec![0], vec![]));
    worker.heard(Heard::Missed, 5);
    assert_eq!(exchange(&mut worker, &mut worklet), (vec![5], vec![]));
    worker.heard(Heard::Missed, 3);
    assert_eq!(exchange(&mut worker, &mut worklet), (vec![3], vec![]));
    // A miss of 4 forgets 5: then the bytes are there, but in two stretches each too short.
    let free = worklet.region().len() - worklet.region().used() + lengths[5];
    assert!(free >= lengths[4], "{free}");
    worker.heard(Heard::Missed, 4);
    let (placed, forgot) = exchange(&mut worker, &mut worklet);
    assert_eq!(
        forgot,
        [5, 3],
        "3 forgotten too, for one stretch long enough"
    );
    assert_eq!(placed, [4]);
    assert_eq!(worklet.region().used(), lengths[0] + lengths[4]);
}

/// Counts what this thread allocates: the worklet's memory is sized by it, and its audio
/// thread's calls must allocate nothing.
struct Counting;

thread_local! {
    static ALLOCATED: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

#[allow(unsafe_code)]
// SAFETY: the system's allocator, with a count beside it.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATED.try_with(|count| {
            let (calls, bytes) = count.get();
            count.set((calls + 1, bytes + layout.size()));
        });
        // SAFETY: as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn allocated() -> (usize, usize) {
    ALLOCATED.with(Cell::get)
}

#[test]
fn the_worklets_memory_holds_what_it_makes() {
    // The pages asked for hold the region and everything else the worklet makes, with room.
    for (rate, channels) in [(8000, 1), (48000, 2), (192_000, 8), (768_000, 32)] {
        let region = ascmearc_engine::audio::cache_bytes(32.0, rate);
        let before = allocated().1;
        let worklet = Worklet::new(rate, channels, 32.0).expect("a worklet");
        let made = allocated().1 - before;
        assert!(made >= region);
        assert!(
            made - region < SPARE_BYTES / 2,
            "{} bytes besides the region",
            made - region
        );
        let pages = pages(rate, channels as u32, 32.0) as usize;
        assert!((pages - BASE_PAGES as usize) * 65536 >= made + SPARE_BYTES / 2);
        drop(worklet);
    }
}

#[test]
fn the_worklet_allocates_nothing_after_it_is_made() {
    let mut worker = Worker::new(48000, 32.0);
    let set = set();
    worker.inbox(set.len()).copy_from_slice(&set);
    worker.load().expect("loads");
    let mut readies = Vec::new();
    loop {
        match worker.step() {
            Action::Idle => break,
            Action::Send => {
                let ready = worker.ready().expect("ready");
                readies.push((
                    ready.number,
                    ready.channels,
                    ready.lfe,
                    ready.samples.clone(),
                ));
                worker.sent();
            }
            _ => {}
        }
    }
    let mut words = Vec::new();
    for command in commands() {
        wire::write(command, &mut words);
    }
    let mut worklet = Worklet::new(48000, 6, 32.0).expect("a worklet");
    let before = allocated().0;
    for (number, channels, lfe, samples) in &readies {
        assert!(worklet.place(*number, samples.len()));
        for piece in samples.chunks(PIECE) {
            worklet.piece_inbox()[..piece.len()].copy_from_slice(piece);
            assert!(worklet.piece(piece.len()));
        }
        assert!(worklet.adopt(*channels, *lfe));
    }
    worklet.command_inbox()[..words.len()].copy_from_slice(&words);
    worklet.commands(words.len());
    for _ in 0..400 {
        worklet.process(QUANTUM);
        worklet.news_taken();
    }
    worklet.forget(0);
    worklet.forget(1);
    for _ in 0..400 {
        worklet.process(QUANTUM);
        worklet.news_taken();
    }
    assert_eq!(worklet.region().used(), 0);
    assert_eq!(allocated().0, before, "allocations on the audio thread");
}
