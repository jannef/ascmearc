//! The set-up thread's streams on one thread (docs/design/music.md §11.2, §11.6): each slot's
//! order, a `Stop` that takes a waiting `Play` with it, the shadow, the cap on streams out, and
//! a slot resumed from its mark with its bus, gain, and controls. The threads, the rings, and a
//! fake device are `tests/audio_streams.rs`'.

use super::callback::Streamed;
use super::mix::{Garbage, Supply};
use super::slots::{Left, STREAMS};
use super::streaming::{OUT, Streaming};
use super::test_support::params;
use ascmearc_engine::{
    BUS_MUSIC, Mark, MixParams, RenderAhead, Step, Stream, StreamCommand, StreamMaker,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What the maker was asked, in order.
#[derive(Clone, Debug, PartialEq)]
enum Asked {
    Open(u32),
    Build(u32),
    Play(u32, Option<Mark>),
    Forget(u32),
    Threads(usize),
}

/// A stream that knows its piece and where it is.
struct Fake {
    piece: u32,
    at: u64,
    sets: Arc<Mutex<Vec<(u16, f32)>>>,
    ready: Arc<AtomicBool>,
}

impl Stream for Fake {
    fn ready(&mut self, _frames: usize, _hurry: bool) -> bool {
        self.ready.load(Ordering::SeqCst)
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        out.fill(0.0);
        self.at += out.len() as u64 / 2;
        true
    }

    fn set(&mut self, control: u16, value: f32) {
        self.sets.lock().expect("sets").push((control, value));
    }

    fn mark(&self) -> Mark {
        Mark([u64::from(self.piece), self.at])
    }
}

/// A maker whose builds take `steps` steps.
struct Maker {
    asked: Arc<Mutex<Vec<Asked>>>,
    steps: u32,
    done: u32,
    /// Whether its streams are ready.
    ready: Arc<AtomicBool>,
}

impl StreamMaker for Maker {
    fn load(&mut self, piece: u32, bytes: &[u8]) -> Result<(), String> {
        if bytes.is_empty() {
            return Err("no bytes".into());
        }
        let _ = piece;
        Ok(())
    }

    fn open(&mut self, rate: u32) {
        self.asked.lock().expect("asked").push(Asked::Open(rate));
    }

    fn build(&mut self, piece: u32) -> Step<()> {
        self.asked.lock().expect("asked").push(Asked::Build(piece));
        self.done += 1;
        if self.done < self.steps {
            return Step::More;
        }
        self.done = 0;
        Step::Done(())
    }

    fn play(&mut self, piece: u32, resume: Option<Mark>) -> Option<Box<dyn Stream>> {
        self.asked
            .lock()
            .expect("asked")
            .push(Asked::Play(piece, resume));
        Some(Box::new(Fake {
            piece,
            at: resume.map_or(0, |mark| mark.0[1]),
            sets: Arc::default(),
            ready: Arc::clone(&self.ready),
        }))
    }

    fn forget(&mut self, piece: u32) {
        self.asked.lock().expect("asked").push(Asked::Forget(piece));
    }

    fn threads(&mut self, threads: usize, _: fn()) {
        (self.asked.lock().expect("asked")).push(Asked::Threads(threads));
    }
}

const KIND: u16 = 3;

/// The mix file's `[music].resume_fade`, as the set-up thread is given it.
const RESUME_FADE: f32 = 0.375;

fn streaming(steps: u32) -> (Streaming, Arc<Mutex<Vec<Asked>>>) {
    let (streaming, asked, _) = streaming_ready(steps);
    (streaming, asked)
}

/// The same, and whether its streams are ready, which they are.
fn streaming_ready(steps: u32) -> (Streaming, Arc<Mutex<Vec<Asked>>>, Arc<AtomicBool>) {
    let ready = Arc::new(AtomicBool::new(true));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let maker = Maker {
        asked: Arc::clone(&asked),
        steps,
        done: 0,
        ready: Arc::clone(&ready),
    };
    let mut streaming = Streaming::new(vec![(KIND, Box::new(maker))]);
    streaming.mix(&MixParams {
        resume_fade: RESUME_FADE,
        ..params()
    });
    (streaming, asked, ready)
}

fn load(piece: u32) -> StreamCommand {
    StreamCommand::Load {
        piece,
        kind: KIND,
        bytes: vec![1, 2, 3].into(),
    }
}

fn play(slot: u8, piece: u32) -> StreamCommand {
    StreamCommand::Play {
        slot,
        piece,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.5,
        at: None,
    }
}

/// Steps until no build is left.
fn build_all(streaming: &mut Streaming) {
    for _ in 0..100 {
        if !streaming.step(true) {
            return;
        }
    }
    panic!("builds without end");
}

/// Everything the outbox gives, as the ring would take it.
fn drain(streaming: &mut Streaming) -> Vec<Supply<std::sync::Arc<[f32]>, Streamed>> {
    let mut out = Vec::new();
    while let Some(supply) = streaming.take() {
        streaming.sent(started(&supply));
        out.push(supply);
    }
    out
}

/// The slot and serial of a start.
fn started(supply: &Supply<Arc<[f32]>, Streamed>) -> Option<(u8, u32)> {
    match supply {
        Supply::Start { slot, serial, .. } => Some((*slot, *serial)),
        _ => None,
    }
}

/// A supply's shape, for comparing: `(kind, slot, serial)`.
fn shape(supply: &Supply<std::sync::Arc<[f32]>, Streamed>) -> (&'static str, u8, u32) {
    match supply {
        Supply::Start { slot, serial, .. } => ("start", *slot, *serial),
        Supply::Gain { slot, .. } => ("gain", *slot, 0),
        Supply::Set { slot, .. } => ("set", *slot, 0),
        Supply::Stop { slot, .. } => ("stop", *slot, 0),
        Supply::Buffer { .. } | Supply::Forget { .. } => ("buffer", 0, 0),
    }
}

#[test]
fn a_play_waits_for_its_build_and_what_follows_for_its_slot_waits_behind_it() {
    let (mut streaming, asked) = streaming(3);
    streaming.opened(48000, true);
    streaming.commands(vec![
        load(7),
        play(0, 7),
        StreamCommand::Gain {
            slot: 0,
            gain: 0.5,
            over: 1.0,
        },
        // Another slot's command does not wait for slot 0's build.
        StreamCommand::Stop { slot: 1, fade: 0.0 },
    ]);
    assert_eq!(
        drain(&mut streaming).iter().map(shape).collect::<Vec<_>>(),
        [("stop", 1, 0)]
    );
    build_all(&mut streaming);
    assert_eq!(
        drain(&mut streaming).iter().map(shape).collect::<Vec<_>>(),
        [("start", 0, 1), ("gain", 0, 0)]
    );
    let asked = asked.lock().expect("asked").clone();
    assert_eq!(
        asked,
        [
            Asked::Open(48000),
            Asked::Build(7),
            Asked::Build(7),
            Asked::Build(7),
            Asked::Play(7, None),
        ]
    );
}

#[test]
fn a_play_with_a_mark_starts_its_stream_there() {
    // A performance joined in the middle: the maker is asked for the piece at the
    // `Play`'s mark.
    let (mut streaming, asked) = streaming(1);
    streaming.opened(48000, true);
    let at = Mark([2_500_000, 1_000_000]);
    streaming.commands(vec![
        load(7),
        StreamCommand::Play {
            slot: 0,
            piece: 7,
            bus: BUS_MUSIC,
            gain: 1.0,
            fade: 0.5,
            at: Some(at),
        },
    ]);
    build_all(&mut streaming);
    assert_eq!(
        drain(&mut streaming).iter().map(shape).collect::<Vec<_>>(),
        [("start", 0, 1)]
    );
    let asked = asked.lock().expect("asked").clone();
    assert_eq!(asked.last(), Some(&Asked::Play(7, Some(at))));
}

#[test]
fn a_stop_behind_a_play_not_yet_started_takes_it_with_it() {
    let (mut streaming, asked) = streaming(3);
    streaming.opened(48000, true);
    streaming.commands(vec![
        load(7),
        play(0, 7),
        StreamCommand::Stop { slot: 0, fade: 1.0 },
    ]);
    build_all(&mut streaming);
    assert_eq!(
        drain(&mut streaming).iter().map(shape).collect::<Vec<_>>(),
        [("stop", 0, 0)]
    );
    assert!(
        !(asked.lock().expect("asked").iter()).any(|a| matches!(a, Asked::Play(..))),
        "never started"
    );
}

#[test]
fn what_makes_no_sense_does_nothing() {
    let (mut streaming, asked) = streaming(1);
    streaming.opened(48000, true);
    streaming.commands(vec![
        load(1),
        StreamCommand::Load {
            piece: 2,
            kind: KIND + 1,
            bytes: vec![1].into(),
        },
        play(STREAMS as u8, 1),
        StreamCommand::Play {
            slot: 0,
            piece: 1,
            bus: 200,
            gain: 1.0,
            fade: 0.0,
            at: None,
        },
        StreamCommand::Play {
            slot: 0,
            piece: 1,
            bus: BUS_MUSIC,
            gain: f32::NAN,
            fade: 0.0,
            at: None,
        },
        StreamCommand::Play {
            slot: 0,
            piece: 1,
            bus: BUS_MUSIC,
            gain: 1.0,
            fade: -1.0,
            at: None,
        },
        StreamCommand::Gain {
            slot: 0,
            gain: 1.0,
            over: -1.0,
        },
        StreamCommand::Stop {
            slot: 0,
            fade: f32::INFINITY,
        },
        // A piece nobody loaded.
        play(0, 9),
    ]);
    build_all(&mut streaming);
    assert!(drain(&mut streaming).is_empty());
    assert!(
        !(asked.lock().expect("asked").iter()).any(|a| matches!(a, Asked::Play(..))),
        "nothing played"
    );
    assert!(
        streaming.lines().count() >= 2,
        "the kind and the piece logged"
    );
}

#[test]
fn starts_out_and_not_back_are_capped_so_the_garbage_ring_always_suffices() {
    let (mut streaming, _) = streaming(1);
    streaming.opened(48000, true);
    streaming.commands(vec![load(1)]);
    build_all(&mut streaming);
    streaming.commands((0..3 * OUT).map(|k| play((k % STREAMS) as u8, 1)).collect());
    let first = drain(&mut streaming);
    assert_eq!(first.len(), OUT, "the cap");
    assert!(!streaming.hands());
    // One back from the mixer: one more may go.
    let Some(Supply::Start {
        slot,
        serial,
        stream,
        ..
    }) = first.into_iter().next()
    else {
        panic!("a start");
    };
    streaming.returned(
        Garbage::Stream {
            slot,
            serial,
            left: Left::Leaving,
            stream,
        },
        true,
    );
    assert_eq!(drain(&mut streaming).len(), 1);
    // A closed device's ring is another: its streams do not count against the next.
    streaming.closed();
    streaming.opened(48000, true);
    let resumed = drain(&mut streaming);
    assert_eq!(
        resumed.len(),
        STREAMS,
        "each slot resumed: {}",
        resumed.len()
    );
}

#[test]
fn a_closed_device_resumes_each_playing_slot_from_its_mark_with_its_shadow() {
    let (mut streaming, asked) = streaming(2);
    streaming.opened(48000, true);
    streaming.commands(vec![
        load(1),
        load(2),
        play(0, 1),
        play(1, 2),
        play(2, 1),
        play(3, 2),
    ]);
    build_all(&mut streaming);
    streaming.commands(vec![
        StreamCommand::Gain {
            slot: 0,
            gain: 0.25,
            over: 2.0,
        },
        StreamCommand::Set {
            slot: 0,
            control: 0,
            value: 1.0,
        },
        StreamCommand::Set {
            slot: 0,
            control: 0,
            value: 0.0,
        },
        StreamCommand::Stop { slot: 1, fade: 4.0 },
    ]);
    let mut taken = drain(&mut streaming);
    // Slot 3's start was never taken by the mixer: it is dropped with its ring.
    taken.retain(|supply| !matches!(supply, Supply::Start { slot: 3, .. }));
    streaming.closed();
    // What the mixer hands back as its device closes: slot 0 where it had got to, slot 1
    // leaving, slot 2 ended.
    for supply in taken {
        let Supply::Start {
            slot,
            serial,
            mut stream,
            ..
        } = supply
        else {
            continue;
        };
        stream.render(&mut [0.0; 2 * 300]);
        let left = match slot {
            0 => Left::Current,
            1 => Left::Leaving,
            _ => Left::Ended,
        };
        streaming.returned(
            Garbage::Stream {
                slot,
                serial,
                left,
                stream,
            },
            false,
        );
    }
    asked.lock().expect("asked").clear();
    // The same rate: nothing is built again; slot 0 from its mark, slot 3 from the start.
    streaming.opened(48000, true);
    let resumed = drain(&mut streaming);
    let asked = asked.lock().expect("asked").clone();
    assert_eq!(
        asked,
        [
            Asked::Open(48000),
            Asked::Play(1, Some(Mark([1, 300]))),
            Asked::Play(2, None),
        ]
    );
    let [
        Supply::Start {
            slot: 0,
            bus,
            gain,
            fade,
            ..
        },
        Supply::Set {
            slot: 0,
            control: 0,
            value,
        },
        Supply::Start { slot: 3, .. },
    ] = resumed.as_slice()
    else {
        panic!("{:?}", resumed.iter().map(shape).collect::<Vec<_>>());
    };
    assert_eq!(
        (*bus, *gain, *fade, *value),
        (BUS_MUSIC, 0.25, RESUME_FADE, 0.0)
    );
}

#[test]
fn at_another_rate_the_resumed_pieces_are_built_first() {
    let (mut streaming, asked) = streaming(2);
    streaming.opened(48000, true);
    streaming.commands(vec![load(1), load(2), load(3), play(0, 3)]);
    build_all(&mut streaming);
    drain(&mut streaming);
    streaming.closed();
    asked.lock().expect("asked").clear();
    // Not settled: the closed device's streams are not all back.
    streaming.opened(96000, false);
    assert!(streaming.step(true));
    assert!(streaming.step(true));
    assert!(drain(&mut streaming).is_empty(), "waits for the marks");
    streaming.settled(true);
    assert_eq!(drain(&mut streaming).len(), 1);
    build_all(&mut streaming);
    let asked = asked.lock().expect("asked").clone();
    assert_eq!(
        asked,
        [
            Asked::Open(96000),
            Asked::Build(3),
            Asked::Build(3),
            Asked::Play(3, None),
            Asked::Build(1),
            Asked::Build(1),
            Asked::Build(2),
            Asked::Build(2),
        ]
    );
}

#[test]
fn a_forgotten_piece_is_let_go_and_not_resumed() {
    let (mut streaming, asked) = streaming(1);
    streaming.opened(48000, true);
    streaming.commands(vec![load(1), play(0, 1)]);
    build_all(&mut streaming);
    drain(&mut streaming);
    streaming.commands(vec![StreamCommand::Forget { piece: 1 }]);
    streaming.closed();
    streaming.opened(48000, true);
    assert!(drain(&mut streaming).is_empty());
    assert!(asked.lock().expect("asked").contains(&Asked::Forget(1)));
}

#[test]
fn a_play_for_a_slot_waiting_to_be_resumed_takes_its_place() {
    let (mut streaming, asked) = streaming(2);
    streaming.opened(48000, true);
    streaming.commands(vec![load(1), load(2), play(0, 1)]);
    build_all(&mut streaming);
    drain(&mut streaming);
    streaming.closed();
    asked.lock().expect("asked").clear();
    // Another rate: nothing is built for it yet when the client asks for another piece.
    streaming.opened(96000, true);
    streaming.commands(vec![play(0, 2)]);
    build_all(&mut streaming);
    let started: Vec<_> = drain(&mut streaming).iter().map(shape).collect();
    assert_eq!(started, [("start", 0, 2)]);
    // Piece 2 is built first and played from its start; piece 1 is never played again, and
    // built only after, as any loaded piece is.
    let asked = asked.lock().expect("asked").clone();
    assert_eq!(
        asked,
        [
            Asked::Open(96000),
            Asked::Build(2),
            Asked::Build(2),
            Asked::Play(2, None),
            Asked::Build(1),
            Asked::Build(1),
        ]
    );
}

#[test]
fn the_makers_are_told_their_threads_only_when_streams_are_rendered_ahead() {
    let (mut streaming, asked) = streaming(1);
    assert_eq!(streaming.threads(), 1);
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let with = |lead: f32, spare_cores: u32, most_threads: u32| MixParams {
        ahead: RenderAhead {
            lead,
            spare_cores,
            most_threads,
        },
        ..params()
    };
    // Nothing rendered ahead: one thread, whatever the cores.
    streaming.mix(&with(0.0, 0, 64));
    assert_eq!(streaming.threads(), 1);
    // The cores less the spare ones, within 1 and the most.
    streaming.mix(&with(0.05, 0, 2));
    assert_eq!(streaming.threads(), cores.min(2));
    streaming.mix(&with(0.05, 64, 8));
    assert_eq!(streaming.threads(), 1);
    streaming.mix(&with(0.05, 1, 64));
    assert_eq!(streaming.threads(), (cores - 1).max(1));
    // A lead that is no time keeps the last; one past the ceiling is held to it.
    streaming.mix(&with(f32::NAN, 1, 64));
    assert_eq!(streaming.threads(), (cores - 1).max(1));
    let told: Vec<usize> = (asked.lock().expect("asked").iter())
        .filter_map(|asked| match asked {
            Asked::Threads(n) => Some(*n),
            _ => None,
        })
        .collect();
    // Told on each change only (on a machine of three cores or more, every step a change).
    if cores >= 3 {
        assert_eq!(told, vec![2, 1, cores - 1]);
    }
}

/// [`streaming_ready`] with a lead, pieces 1 and 2 built.
fn rendered_ahead() -> (Streaming, Arc<Mutex<Vec<Asked>>>, Arc<AtomicBool>) {
    let (mut streaming, asked, ready) = streaming_ready(1);
    let ahead = RenderAhead {
        lead: 0.05,
        spare_cores: 0,
        most_threads: 1,
    };
    streaming.mix(&MixParams { ahead, ..params() });
    streaming.opened(48000, true);
    streaming.commands(vec![load(1), load(2)]);
    build_all(&mut streaming);
    (streaming, asked, ready)
}

/// Waits until no start waits.
fn primed(streaming: &Streaming) {
    let begun = Instant::now();
    while streaming.held() {
        assert!(begun.elapsed() < Duration::from_secs(5), "never primed");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn shapes(streaming: &mut Streaming) -> Vec<(&'static str, u8, u32)> {
    drain(streaming).iter().map(shape).collect()
}

fn fade(slot: u8, over: f32) -> StreamCommand {
    let gain = 0.0;
    StreamCommand::Gain { slot, gain, over }
}

/// Rendered ahead, the thread goes on while a start is not ready; the fade told with it waits for it,
/// and a stop does not. The client hears how late it was.
#[test]
fn a_start_that_is_not_ready_holds_what_goes_with_it_but_no_stop() {
    let (mut streaming, _, ready) = rendered_ahead();
    streaming.commands(vec![play(0, 1)]);
    primed(&streaming);
    assert_eq!(shapes(&mut streaming), [("start", 0, 1)]);

    ready.store(false, Ordering::SeqCst);
    let stop = |slot| StreamCommand::Stop { slot, fade: 0.5 };
    let begun = Instant::now();
    streaming.commands(vec![fade(0, 1.0), play(1, 2)]);
    assert!(begun.elapsed() < Duration::from_secs(1), "it waited");
    std::thread::sleep(Duration::from_millis(20));
    assert!(streaming.held() && !streaming.hands() && streaming.take().is_none());
    ready.store(true, Ordering::SeqCst);
    primed(&streaming);
    assert_eq!(streaming.take().as_ref().map(shape), Some(("gain", 0, 0)));
    let start = streaming.take().expect("the start");
    let (piece, late) = streaming.sent(started(&start)).expect("it is late");
    assert_eq!((shape(&start), piece), (("start", 1, 2), 2));
    assert!(late >= 0.02, "{late}");

    ready.store(false, Ordering::SeqCst);
    streaming.commands(vec![fade(0, 1.0), play(2, 1)]);
    streaming.commands(vec![stop(1)]);
    assert_eq!(shapes(&mut streaming), [("stop", 1, 0)]);
    // With its own stop a start is gone, and what waited for it goes over.
    streaming.commands(vec![stop(2)]);
    assert_eq!(shapes(&mut streaming), [("stop", 2, 0), ("gain", 0, 0)]);
}

/// A slot stopped while its fade is held fades over that, for the client takes it to be nearly silent.
#[test]
fn a_stop_takes_the_time_of_the_fade_it_drops() {
    let (mut streaming, _, ready) = rendered_ahead();
    streaming.commands(vec![play(0, 1)]);
    primed(&streaming);
    drain(&mut streaming);
    ready.store(false, Ordering::SeqCst);
    let stop = StreamCommand::Stop { slot: 0, fade: 0.1 };
    streaming.commands(vec![fade(0, 5.0), play(1, 2), fade(0, 2.0)]);
    streaming.commands(vec![stop]);
    let taken = drain(&mut streaming);
    let [Supply::Stop { slot: 0, fade }] = taken.as_slice() else {
        panic!("{:?}", taken.iter().map(shape).collect::<Vec<_>>());
    };
    assert_eq!(*fade, 2.0);
}

/// A start that is ready goes over with what stands before it, whatever waits behind it; and one that
/// waits is dropped for the next of its slot.
#[test]
fn a_start_waits_for_no_later_one_and_gives_way_to_its_slots_next() {
    let (mut streaming, _, ready) = rendered_ahead();
    streaming.commands(vec![fade(2, 1.0), play(0, 1)]);
    primed(&streaming);
    ready.store(false, Ordering::SeqCst);
    streaming.commands(vec![fade(3, 1.0), play(1, 2)]);
    let ready_ones = [("gain", 2, 0), ("start", 0, 1)];
    assert_eq!(shapes(&mut streaming), ready_ones);
    streaming.commands(vec![play(1, 1)]);
    assert!(shapes(&mut streaming).is_empty());
    ready.store(true, Ordering::SeqCst);
    primed(&streaming);
    assert_eq!(shapes(&mut streaming), [("gain", 3, 0), ("start", 1, 3)]);
}

/// The device closes again while a resumed piece waits: it still begins at its mark.
#[test]
fn a_resumed_piece_that_never_went_over_keeps_its_mark() {
    let (mut streaming, asked, ready) = rendered_ahead();
    let at = Some(Mark([1, 300]));
    let mut from = play(0, 1);
    if let StreamCommand::Play { at: from, .. } = &mut from {
        *from = at;
    }
    streaming.commands(vec![from]);
    ready.store(false, Ordering::SeqCst);
    for _ in 0..2 {
        streaming.closed();
        streaming.opened(48000, true);
    }
    let asked = asked.lock().expect("asked");
    let plays = asked.iter().filter(|a| matches!(a, Asked::Play(..)));
    assert_eq!(plays.collect::<Vec<_>>(), [&Asked::Play(1, at); 3]);
}
