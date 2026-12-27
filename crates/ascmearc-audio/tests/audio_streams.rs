//! Streams on the desktop's output (docs/design/music.md §11.2, §11.6, §15.4): the real set-up
//! thread, rings, callback, and mixer on the fake device of `support/audio_fake.rs`, whose
//! "audio thread" mixes a block when a test pulls one **under `assert_no_alloc`**, with a fake
//! stream maker whose stream is a formula of its place and whose mark is `[frames, rate]`.
//!
//! - the game's thread is not needed: a piece plays on with no frame sent, equal to the same
//!   mixer driven on one thread; and a `Stop` is taken within a step of a ten-second buffer's
//!   rendering, not after it (timed: `--ignored`, local only);
//! - a device of another rate (noticed by the stream's error, and by a changed default with no
//!   error) resumes the slot that played from its mark at the new rate, with its gain and
//!   controls, before any buffer of the set is rendered; a slot that was stopping and one whose
//!   stream had ended stay silent;
//! - a change of channels at the same rate resumes with no build;
//! - a start the audio thread never took is dropped on the set-up thread, and its slot resumes
//!   from the piece's start;
//! - at the set-up thread's end, a start still on the supply ring of an audio side that has
//!   not let go, or a stream its mixer still holds, is never freed by that side;
//! - a stream that panics on the audio thread ends the sound for the run: the device is closed
//!   and the host told.
//!
//! Every stream, and every timed score, is dropped on the set-up thread (a drop probe records
//! the thread); a drop on the fake audio thread would allocate under `assert_no_alloc`.

#![allow(dead_code, unused_imports)]

use ascmearc_audio::callback::{Callback, Samples, Streamed};
use ascmearc_audio::layout::Speaker;
use ascmearc_audio::system::{Config, Default, Listed, OnError, System, nearest};
use ascmearc_audio::{Command, Garbage, Left, Line, Mixer, Output, Supply};
use ascmearc_engine::{
    Audio, AudioParams, BUS_MUSIC, BUS_WORLD, BUSES, Buffer, BufferMaker, InputEvent, Mark,
    MixParams, Play, RenderAhead, SoundSet, Speakers, Step, StreamCommand, StreamMaker,
};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

include!("support/audio_fake.rs");

// ---------------------------------------------------------------------------------------------
// The fake stream maker.

/// The kind of piece the fake maker builds.
const KIND: u16 = 9;

/// Frames a piece whose bytes begin with 1 lasts before it ends; any other never ends.
const ENDS: u64 = 2000;

/// A stream's sample at frame `at` of the piece: never zero, under 0.1.
fn value(at: u64) -> f32 {
    ((at % 997) as f32 + 1.0) * 1e-4
}

/// The frames of a batch the render thread renders ahead at 48 kHz (`audio/ahead.rs`, private
/// there: checked against the frames its stream is asked for, [`Live::batch`]).
const BATCH: u64 = 240;

/// How long a stream's render stalls at its [`Live::stall`].
const STALL: Duration = Duration::from_millis(100);

/// What a stream did, readable from the test while it plays (atomics only: the stream runs
/// under `assert_no_alloc`).
#[derive(Debug, Default)]
struct Live {
    piece: u32,
    rate: u32,
    /// The frame of the piece it began at.
    start: u64,
    rendered: AtomicU64,
    /// The frames of its last render: rendered ahead, the render thread's batch.
    batch: AtomicU64,
    /// A frame (0: none): the render that counts past it then stalls for [`STALL`], once, as
    /// a thread taken off its core between a batch rendered and the batch handed on.
    stall: AtomicU64,
    /// The last control set, and its value's bits.
    control: AtomicU32,
    set: AtomicU32,
    /// Its next render panics.
    boom: AtomicBool,
}

/// A `play`: the piece, the rate, the mark, and how many of the set's buffers had begun at that
/// rate by then.
type Played = (u32, u32, Option<Mark>, usize);

/// What the maker and its streams did.
#[derive(Debug, Default)]
struct Record {
    /// Each `play`, in order.
    plays: Mutex<Vec<Played>>,
    streams: Mutex<Vec<Arc<Live>>>,
    builds: AtomicU32,
    /// The thread each stream and each timed score was dropped on.
    drops: Mutex<Vec<String>>,
    /// No stream is ready.
    unready: AtomicBool,
}

impl Record {
    fn plays(&self) -> Vec<Played> {
        self.plays.lock().expect("plays").clone()
    }

    fn stream(&self, k: usize) -> Arc<Live> {
        Arc::clone(&self.streams.lock().expect("streams")[k])
    }

    fn count(&self) -> usize {
        self.streams.lock().expect("streams").len()
    }

    fn drops(&self) -> Vec<String> {
        self.drops.lock().expect("drops").clone()
    }
}

/// Records the thread it is dropped on.
#[derive(Debug)]
struct Probe(Arc<Record>);

impl Drop for Probe {
    fn drop(&mut self) {
        let name = std::thread::current().name().unwrap_or("?").to_string();
        self.0.drops.lock().expect("drops").push(name);
    }
}

struct Tone {
    live: Arc<Live>,
    at: u64,
    end: Option<u64>,
    _score: Arc<Probe>,
    _probe: Probe,
}

impl ascmearc_engine::Stream for Tone {
    fn ready(&mut self, _frames: usize, _hurry: bool) -> bool {
        !self._probe.0.unready.load(Ordering::SeqCst)
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        assert!(!self.live.boom.load(Ordering::SeqCst), "the stream broke");
        let mut more = true;
        for pair in out.as_chunks_mut::<2>().0 {
            if self.end.is_some_and(|end| self.at >= end) {
                pair.fill(0.0);
                more = false;
                continue;
            }
            let v = value(self.at);
            pair[0] = v;
            pair[1] = -v;
            self.at += 1;
        }
        let frames = out.len() as u64 / 2;
        self.live.batch.store(frames, Ordering::SeqCst);
        let rendered = self.live.rendered.fetch_add(frames, Ordering::SeqCst) + frames;
        let stall = self.live.stall.load(Ordering::SeqCst);
        if stall != 0 && rendered >= stall && self.live.stall.swap(0, Ordering::SeqCst) != 0 {
            std::thread::sleep(STALL);
        }
        more
    }

    fn set(&mut self, control: u16, value: f32) {
        self.live
            .control
            .store(u32::from(control), Ordering::SeqCst);
        self.live.set.store(value.to_bits(), Ordering::SeqCst);
    }

    fn mark(&self) -> Mark {
        Mark([self.at, u64::from(self.live.rate)])
    }
}

struct Music {
    record: Arc<Record>,
    /// The buffer maker's log: how many buffers had begun at a rate.
    asked: Arc<Asked>,
    rate: u32,
    ends: BTreeMap<u32, bool>,
    built: BTreeMap<u32, Arc<Probe>>,
    /// Steps a build takes.
    steps: u32,
    progress: u32,
}

impl Music {
    fn new(record: &Arc<Record>, asked: &Arc<Asked>) -> Music {
        Music {
            record: Arc::clone(record),
            asked: Arc::clone(asked),
            rate: 0,
            ends: BTreeMap::new(),
            built: BTreeMap::new(),
            steps: 3,
            progress: 0,
        }
    }

    fn boxed(self) -> Vec<(u16, Box<dyn StreamMaker>)> {
        vec![(KIND, Box::new(self))]
    }
}

impl StreamMaker for Music {
    fn load(&mut self, piece: u32, bytes: &[u8]) -> Result<(), String> {
        self.ends.insert(piece, bytes.first() == Some(&1));
        self.built.remove(&piece);
        Ok(())
    }

    fn open(&mut self, rate: u32) {
        if rate != self.rate {
            self.built.clear();
            self.progress = 0;
        }
        self.rate = rate;
    }

    fn build(&mut self, piece: u32) -> Step<()> {
        self.record.builds.fetch_add(1, Ordering::SeqCst);
        self.progress += 1;
        if self.progress < self.steps {
            return Step::More;
        }
        self.progress = 0;
        let score = Arc::new(Probe(Arc::clone(&self.record)));
        self.built.insert(piece, score);
        Step::Done(())
    }

    fn play(
        &mut self,
        piece: u32,
        resume: Option<Mark>,
    ) -> Option<Box<dyn ascmearc_engine::Stream>> {
        let score = Arc::clone(self.built.get(&piece)?);
        let rate = self.rate;
        // The same place at this rate: frames at the mark's rate, scaled.
        let start = resume.map_or(0, |Mark([frames, at])| {
            (u128::from(frames) * u128::from(rate) / u128::from(at)) as u64
        });
        let begun = begun_at(&self.asked, rate).len();
        (self.record.plays.lock().expect("plays")).push((piece, rate, resume, begun));
        let live = Arc::new(Live {
            piece,
            rate,
            start,
            ..Live::default()
        });
        self.record
            .streams
            .lock()
            .expect("streams")
            .push(Arc::clone(&live));
        Some(Box::new(Tone {
            live,
            at: start,
            end: self.ends[&piece].then_some(ENDS),
            _score: score,
            _probe: Probe(Arc::clone(&self.record)),
        }))
    }

    fn forget(&mut self, piece: u32) {
        self.built.remove(&piece);
        self.ends.remove(&piece);
    }
}

// ---------------------------------------------------------------------------------------------
// The host's side.

fn load(piece: u32, ends: bool) -> StreamCommand {
    StreamCommand::Load {
        piece,
        kind: KIND,
        bytes: vec![u8::from(ends); 4].into(),
    }
}

fn play_in(slot: u8, piece: u32, gain: f32) -> StreamCommand {
    StreamCommand::Play {
        slot,
        piece,
        bus: BUS_MUSIC,
        gain,
        fade: 0.0,
        at: None,
    }
}

impl Host {
    fn streams(&mut self, streams: Vec<StreamCommand>) {
        self.frame(Audio {
            params: levels(),
            streams,
            ..Audio::default()
        });
    }
}

/// A host on `fake` with a set of `count` buffers and the fake music, its device open at
/// `rate`.
fn music_host(fake: &Fake, rate: u32, count: usize) -> (Host, Arc<Record>, Arc<Asked>) {
    let asked = Arc::new(Asked::default());
    let record = Arc::new(Record::default());
    let music = Music::new(&record, &asked);
    let mut host = Host::with_streams(fake, Maker::new(&asked), music.boxed());
    host.begin(count);
    host.until_opened(rate);
    (host, record, asked)
}

/// Pulls blocks of 256 until stream `k` has rendered.
fn until_sounding(fake: &Fake, record: &Record, k: usize) {
    eventually(&format!("stream {k} sounding"), || {
        fake.pull(256);
        record.count() > k && record.stream(k).rendered.load(Ordering::SeqCst) > 0
    });
}

/// The peak of `samples`.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m, &x| m.max(x.abs()))
}

/// Every stream and timed score let go of was dropped on the set-up thread.
fn all_on_the_set_up_thread(record: &Record) {
    let drops = record.drops();
    assert!(!drops.is_empty());
    assert!(
        drops.iter().all(|name| name == "audio-setup"),
        "dropped on {drops:?}"
    );
}

// ---------------------------------------------------------------------------------------------

/// A stream that panics on the audio thread is caught in the callback, whose block is
/// silence; the set-up thread sees the mixer lost at its next wake, closes the device, and
/// tells the host the sound has stopped, with error lines for the log. The panicking block is
/// mixed without `assert_no_alloc`: a panic allocates.
#[test]
fn a_panic_in_the_mixer_tells_the_host_the_sound_has_stopped() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let (mut host, record, _) = music_host(&fake, 48000, 0);
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
    until_sounding(&fake, &record, 0);
    fake.world().loose = true;
    record.stream(0).boom.store(true, Ordering::SeqCst);
    let block = fake.pull(256).expect("a block from the open device");
    assert!(block.iter().all(|&sample| sample == 0.0), "silence");
    eventually("the sound stopped", || {
        host.streams(Vec::new());
        host.events.contains(&InputEvent::AudioStopped)
    });
    assert!(fake.pull(256).is_none(), "the device is closed");
    // Both lines stand out in the log, at the error level.
    for line in ["mixer panicked", "sound has stopped"] {
        assert!(
            host.errors.iter().any(|error| error.contains(line)),
            "{line:?} in {:?}",
            host.errors
        );
    }
}

/// §15.4 "The game's thread is not needed".
#[test]
fn a_piece_plays_on_with_the_games_thread_away() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let (mut host, record, _) = music_host(&fake, 48000, 0);
    // Settled: every level arrived, and the limiter holds silence.
    pulled(&fake, settling(48000), 256);
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
    // The game's thread sends nothing more. The device pulls until the start is taken: the
    // block in which the stream first renders.
    eventually("the start taken", || {
        record.count() == 1 && {
            let heard = fake.pull(256).expect("open");
            let rendered = record.stream(0).rendered.load(Ordering::SeqCst);
            if rendered > 0 {
                // Ten seconds from that block on, after this first one.
                let mut all = heard;
                all.extend(pulled(&fake, 10 * 48000 / 256 * 256, 256));
                let mut mixer: Mixer<Samples, Streamed> = Mixer::new(48000, 2).expect("a mixer");
                mixer.command(Command::Mix(params()));
                mixer.command(Command::Levels {
                    master: 1.0,
                    buses: [1.0; BUSES],
                });
                mixer.process(&mut vec![0.0; 2048 * 2]);
                let probe = Arc::new(Probe(Arc::new(Record::default())));
                let tone = Tone {
                    live: Arc::new(Live {
                        rate: 48000,
                        ..Live::default()
                    }),
                    at: 0,
                    end: None,
                    _score: probe,
                    _probe: Probe(Arc::new(Record::default())),
                };
                let start = Supply::Start {
                    slot: 0,
                    serial: 1,
                    stream: Box::new(tone) as Streamed,
                    bus: BUS_MUSIC,
                    gain: 1.0,
                    fade: 0.0,
                };
                assert!(mixer.supply(start).is_ok());
                let mut want = vec![0.0; all.len()];
                for block in want.chunks_mut(2 * 256) {
                    mixer.process(block);
                }
                assert!(peak(&all) > 0.05);
                let unequal = all.iter().zip(&want).position(|(a, b)| a != b);
                assert_eq!(unequal, None, "the mixed reference, bit for bit");
                while let Some(item) = mixer.let_go() {
                    drop(item);
                }
                true
            } else {
                false
            }
        }
    });
    assert!(host.output.stop().is_some());
}

/// §15.4: a `Stop` is taken within a step of a ten-second buffer's rendering, not after it.
// Timed: how many steps go by before the stop is taken depends on how the threads are
// scheduled. CI runs none; run it with `--ignored` after changing the set-up thread.
#[test]
#[ignore = "local only: decided by thread timing"]
fn a_stop_waits_a_step_not_a_buffer() {
    // A ten-second buffer, rendered a step of 4096 frames at a time, 2 ms each.
    let steps = 10 * 48000 / 4096 + 1;
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let record = Arc::new(Record::default());
    let mut maker = Maker::new(&asked);
    maker.seconds = Some(10);
    maker.pause = Duration::from_millis(2);
    let music = Music::new(&record, &asked);
    let mut host = Host::with_streams(&fake, maker, music.boxed());
    host.frame(Audio {
        params: levels(),
        mix: Some(params()),
        streams: vec![load(1, false), play_in(0, 1, 1.0)],
        ..Audio::default()
    });
    host.until_opened(48000);
    until_sounding(&fake, &record, 0);
    host.frame(Audio {
        params: levels(),
        sounds: Some(set(1)),
        ..Audio::default()
    });
    eventually("the buffer's rendering under way", || {
        asked.steps.load(Ordering::SeqCst) >= 10
    });
    let sent = asked.steps.load(Ordering::SeqCst);
    host.streams(vec![StreamCommand::Stop { slot: 0, fade: 0.0 }]);
    eventually("the stream stopped and back", || {
        fake.pull(256);
        !record.drops().is_empty()
    });
    let gone = asked.steps.load(Ordering::SeqCst);
    assert!(
        gone < steps as u32 && gone - sent <= 20,
        "taken within a step or so: sent at {sent}, back at {gone}, of {steps}"
    );
    let back = pulled(&fake, 2048, 256);
    assert!(back.iter().all(|&x| x == 0.0), "silent once stopped");
    assert!(host.output.stop().is_some());
    all_on_the_set_up_thread(&record);
}

/// A device of another rate, `from` → `to` (noticed by the stream's error on an even `turn`,
/// else by the changed default with none): three slots played (the first with a gain and a
/// control), some way in, the second stopping over ten seconds and the third's piece ended,
/// then the change. The host, the record, the fake, and the frame the first slot had got to.
struct Changed {
    fake: Fake,
    host: Host,
    record: Arc<Record>,
    at: u64,
}

fn changed_rate(turn: usize, from: u32, to: u32) -> Changed {
    let fake = Fake::new(Some(device("speakers", from, 2)));
    let (mut host, record, _) = music_host(&fake, from, 4);
    host.streams(vec![
        load(1, false),
        load(2, false),
        load(3, true),
        play_in(0, 1, 0.5),
        StreamCommand::Set {
            slot: 0,
            control: 5,
            value: 0.75,
        },
        play_in(1, 2, 1.0),
        play_in(2, 3, 1.0),
    ]);
    for k in 0..3 {
        until_sounding(&fake, &record, k);
    }
    pulled(&fake, 256 * (20 + 7 * turn), 256);
    host.streams(vec![StreamCommand::Stop {
        slot: 1,
        fade: 10.0,
    }]);
    // The stop taken: the set-up thread has been round its loop since.
    fake.after_looks(3);
    pulled(&fake, 2048, 256);
    let first = record.stream(0);
    let at = first.rendered.load(Ordering::SeqCst);
    assert_eq!(first.control.load(Ordering::SeqCst), 5);
    fake.set_default(Some(device("speakers", to, 2)));
    if turn.is_multiple_of(2) {
        fake.fail();
    }
    host.until_opened(to);
    eventually("the slot resumed", || {
        fake.pull(256);
        record.plays().len() == 4
    });
    Changed {
        fake,
        host,
        record,
        at,
    }
}

/// Every change of rate the resume tests make: up, down, and past 384 kHz.
fn every_change_of_rate(mut each: impl FnMut(u32, u32, Changed)) {
    let pairs = [
        (48000, 44100),
        (44100, 96000),
        (48000, 8000),
        (96000, 384_000),
        (384_000, 768_000),
        (768_000, 48000),
    ];
    for (turn, (from, to)) in pairs.into_iter().enumerate() {
        each(from, to, changed_rate(turn, from, to));
    }
}

/// §15.4 "A device change resumes at the same beat": the slot that played, from its mark at the
/// old rate.
#[test]
fn a_device_of_another_rate_resumes_the_playing_slot_from_its_mark() {
    every_change_of_rate(|from, to, changed| {
        let (piece, rate, mark, _) = changed.record.plays()[3];
        assert_eq!((piece, rate), (1, to), "{from} → {to}");
        assert_eq!(
            mark,
            Some(Mark([changed.at, u64::from(from)])),
            "{from} → {to}"
        );
    });
}

#[test]
fn a_device_of_another_rate_resumes_the_music_before_the_sets_buffers() {
    every_change_of_rate(|from, to, changed| {
        let (.., begun) = changed.record.plays()[3];
        assert_eq!(begun, 0, "{from} → {to}");
    });
}

#[test]
fn a_device_of_another_rate_starts_the_resumed_stream_at_the_marks_place_at_its_rate() {
    every_change_of_rate(|from, to, changed| {
        let start = (u128::from(changed.at) * u128::from(to) / u128::from(from)) as u64;
        assert_eq!(changed.record.stream(3).start, start, "{from} → {to}");
    });
}

#[test]
fn a_device_of_another_rate_resumes_the_slot_with_its_control() {
    every_change_of_rate(|from, to, changed| {
        until_sounding(&changed.fake, &changed.record, 3);
        let resumed = changed.record.stream(3);
        assert_eq!(resumed.control.load(Ordering::SeqCst), 5, "{from} → {to}");
        assert_eq!(
            resumed.set.load(Ordering::SeqCst),
            0.75_f32.to_bits(),
            "{from} → {to}"
        );
    });
}

#[test]
fn a_device_of_another_rate_fades_the_resumed_slot_in_at_its_gain() {
    every_change_of_rate(|from, to, changed| {
        until_sounding(&changed.fake, &changed.record, 3);
        let fade = (params().resume_fade * to as f32) as usize;
        let rise = pulled(
            &changed.fake,
            (fade + to as usize / 10).next_multiple_of(256),
            256,
        );
        let early = peak(&rise[..2 * (fade / 10).max(1)]);
        let late = peak(&rise[2 * fade..]);
        assert!(late > 0.04 && late <= 0.05 + 1e-6, "{from} → {to}: {late}");
        assert!(early < late / 4.0, "{from} → {to}: {early} then {late}");
    });
}

#[test]
fn a_device_of_another_rate_resumes_no_slot_stopping_or_ended() {
    every_change_of_rate(|from, to, changed| {
        until_sounding(&changed.fake, &changed.record, 3);
        pulled(&changed.fake, to as usize / 10, 256);
        assert_eq!(changed.record.plays().len(), 4, "{from} → {to}");
    });
}

#[test]
fn a_device_of_another_rate_drops_every_stream_on_the_set_up_thread() {
    every_change_of_rate(|_, _, changed| {
        assert!(changed.host.output.stop().is_some());
        all_on_the_set_up_thread(&changed.record);
    });
}

/// §15.4 "A layout change resumes too": at one rate, between every pair of 1, 2, 3, and 6
/// channels both ways, the slot resumes from its mark and nothing is built again.
#[test]
fn a_change_of_channels_resumes_with_no_build() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let (mut host, record, _) = music_host(&fake, 48000, 0);
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
    until_sounding(&fake, &record, 0);
    let builds = record.builds.load(Ordering::SeqCst);
    let counts = [1, 2, 3, 6];
    let mut channels = 2;
    let mut k = 0;
    for &a in &counts {
        for &b in &counts {
            for next in [a, b] {
                if next == channels {
                    continue;
                }
                pulled(&fake, 256 * 5, 256);
                let live = record.stream(k);
                // The piece's frame it had got to: where it began, and what it rendered.
                let at = live.start + live.rendered.load(Ordering::SeqCst);
                fake.set_default(Some(device("speakers", 48000, next)));
                fake.fail();
                host.until_opened(48000);
                k += 1;
                until_sounding(&fake, &record, k);
                assert_eq!(fake.channels(), usize::from(next));
                let (_, _, mark, _) = record.plays()[k];
                assert_eq!(mark, Some(Mark([at, 48000])), "{channels} → {next}");
                assert_eq!(record.stream(k).start, at);
                channels = next;
            }
        }
    }
    assert!(k >= 12);
    assert_eq!(
        record.builds.load(Ordering::SeqCst),
        builds,
        "nothing built again"
    );
    assert!(host.output.stop().is_some());
    all_on_the_set_up_thread(&record);
}

/// §15.4 "…with no allocation, and by the garbage ring": a start the audio thread never took,
/// on the ring when the device changes: the record and the fake, the device reopened at 44.1 kHz
/// and the slot sounding again.
fn a_start_never_taken() -> (Fake, Host, Arc<Record>) {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let (mut host, record, _) = music_host(&fake, 48000, 0);
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
    eventually("the stream made", || record.count() == 1);
    // On the ring (the set-up thread has been round its loop since): no block is pulled.
    fake.after_looks(3);
    fake.set_default(Some(device("speakers", 44100, 2)));
    fake.fail();
    host.until_opened(44100);
    until_sounding(&fake, &record, 1);
    assert_eq!(record.stream(0).rendered.load(Ordering::SeqCst), 0);
    (fake, host, record)
}

#[test]
fn a_start_never_taken_resumes_from_the_start() {
    let (_fake, _host, record) = a_start_never_taken();
    assert_eq!(record.plays()[1].2, None);
}

#[test]
fn a_start_never_taken_is_dropped_on_the_set_up_thread() {
    let (_fake, host, record) = a_start_never_taken();
    assert!(host.output.stop().is_some());
    all_on_the_set_up_thread(&record);
}

/// docs/design/music.md §11.2: when the set-up thread ends with an audio side that has not let
/// go, a start still on the supply ring is left to the process's end, never freed by that side.
#[test]
fn at_the_end_a_start_the_audio_side_still_holds_is_never_freed_there() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let (mut host, record, _) = music_host(&fake, 48000, 0);
    fake.world().keep = true;
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
    eventually("the stream made", || record.count() == 1);
    // On the ring: the set-up thread has been round its loop since.
    fake.after_looks(3);
    assert!(host.output.stop().is_some());
    let kept = std::mem::take(&mut fake.world().kept);
    assert_eq!(kept.len(), 1);
    std::thread::Builder::new()
        .name("late-audio".into())
        .spawn(move || drop(kept))
        .expect("a thread")
        .join()
        .expect("dropped");
    let drops = record.drops();
    assert!(
        !drops.iter().any(|name| name == "late-audio"),
        "freed by the audio side: {drops:?}"
    );
}

/// The same with the stream taken: a stream the mixer holds when the set-up thread ends goes
/// onto the garbage ring when the audio side lets go, and is never freed by that side either.
#[test]
fn at_the_end_a_stream_the_mixer_holds_is_never_freed_by_the_audio_side() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let (mut host, record, _) = music_host(&fake, 48000, 0);
    pulled(&fake, settling(48000), 256);
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
    until_sounding(&fake, &record, 0);
    fake.world().keep = true;
    assert!(host.output.stop().is_some());
    let kept = std::mem::take(&mut fake.world().kept);
    assert_eq!(kept.len(), 1);
    std::thread::Builder::new()
        .name("late-audio".into())
        .spawn(move || drop(kept))
        .expect("a thread")
        .join()
        .expect("dropped");
    let drops = record.drops();
    assert!(
        !drops.iter().any(|name| name == "late-audio"),
        "freed by the audio side: {drops:?}"
    );
}

/// Rendered ahead (`audio/ahead.rs`), with a lead: a piece played for a second, each block
/// pulled once the render has made it, while its stream renders on the render thread and the
/// audio thread, which pulls under `assert_no_alloc`, only reads. The fake, the host, the
/// record, the stream, what was heard, and the frames heard.
struct AheadRun {
    fake: Fake,
    host: Host,
    record: Arc<Record>,
    live: Arc<Live>,
    all: Vec<f32>,
    heard: u64,
}

/// A host whose music is rendered ahead, its device open at 48 kHz, with a set of no buffers.
fn ahead_host(fake: &Fake) -> (Host, Arc<Record>, Arc<Asked>) {
    let asked = Arc::new(Asked::default());
    let record = Arc::new(Record::default());
    let music = Music::new(&record, &asked);
    let mut host = Host::with_streams(fake, Maker::new(&asked), music.boxed());
    let ahead = RenderAhead {
        lead: 0.05,
        spare_cores: 0,
        most_threads: 2,
    };
    host.frame(Audio {
        params: levels(),
        mix: Some(MixParams { ahead, ..params() }),
        sounds: Some(set(0)),
        ..Audio::default()
    });
    host.until_opened(48000);
    (host, record, asked)
}

/// Whether the client was told that piece 1 began.
fn told(host: &mut Host) -> bool {
    host.streams(Vec::new());
    let told = |e: &InputEvent| {
        matches!(
            e,
            InputEvent::AudioStarted {
                slot: 0,
                piece: 1,
                ..
            }
        )
    };
    host.events.iter().any(told)
}

/// While a piece waits to begin, the set-up thread makes the effects and hands them over.
#[test]
fn effects_are_heard_while_a_piece_waits_to_begin() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let (mut host, record, asked) = ahead_host(&fake);
    record.unready.store(true, Ordering::SeqCst);
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
    eventually("the piece's stream", || record.count() == 1);
    host.frame(Audio {
        params: levels(),
        sounds: Some(set(1)),
        ..Audio::default()
    });
    until_rendered(&fake, &asked, 1, 48000);
    host.plays(vec![play(0)]);
    assert!(peak(&pulled(&fake, 2048, 256)) > 0.0, "the effect is heard");
    assert!(!told(&mut host), "the piece still waits");
    record.unready.store(false, Ordering::SeqCst);
    eventually("the client told of the start", || told(&mut host));
}

fn rendered_ahead() -> AheadRun {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let (mut host, record, _) = ahead_host(&fake);
    pulled(&fake, settling(48000), 256);
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
    eventually("the client told of the start", || told(&mut host));
    // The first block it sounds in: primed before it was handed over, it sounds from the
    // block its start is taken in.
    let mut all = Vec::new();
    eventually("the start taken", || {
        let block = fake.pull(256).expect("open");
        let sounds = block.iter().any(|&x| x != 0.0);
        if sounds {
            all = block;
        }
        sounds
    });
    let live = record.stream(0);
    // The render stalls once, a batch rendered but not yet in the ring, when the test has
    // caught up with it (the render is never more than a lead past what was pulled).
    live.stall.store(9600, Ordering::SeqCst);
    // A second, each block pulled once the render has made it: no ring runs dry. The stream
    // counts a batch as it renders it, and the render thread puts the batch in the ring after:
    // what it has counted is in the ring only up to the batch before its last.
    let mut heard = 256;
    while heard < 48000 {
        eventually("the render ahead of the pull", || {
            live.rendered.load(Ordering::SeqCst) >= heard + 256 + BATCH
        });
        all.extend(fake.pull(256).expect("open"));
        heard += 256;
    }
    assert_eq!(live.stall.load(Ordering::SeqCst), 0, "the render stalled");
    assert_eq!(
        live.batch.load(Ordering::SeqCst),
        BATCH,
        "the render thread's batch"
    );
    AheadRun {
        fake,
        host,
        record,
        live,
        all,
        heard,
    }
}

#[test]
fn rendered_ahead_a_piece_plays_the_samples_the_audio_thread_would_have_made() {
    let AheadRun { all, .. } = rendered_ahead();
    // The same mixer on one thread, the stream in it.
    let mut mixer: Mixer<Samples, Streamed> = Mixer::new(48000, 2).expect("a mixer");
    mixer.command(Command::Mix(params()));
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    mixer.process(&mut vec![0.0; 2048 * 2]);
    let tone = Tone {
        live: Arc::new(Live {
            rate: 48000,
            ..Live::default()
        }),
        at: 0,
        end: None,
        _score: Arc::new(Probe(Arc::new(Record::default()))),
        _probe: Probe(Arc::new(Record::default())),
    };
    let start = Supply::Start {
        slot: 0,
        serial: 1,
        stream: Box::new(tone) as Streamed,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
    };
    assert!(mixer.supply(start).is_ok());
    let mut want = vec![0.0; all.len()];
    for block in want.chunks_mut(2 * 256) {
        mixer.process(block);
    }
    assert!(peak(&all) > 0.05);
    let unequal = all.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(unequal, None, "the mixed reference, bit for bit");
    while let Some(item) = mixer.let_go() {
        drop(item);
    }
}

/// Rendered ahead, a device of other channels with the render a lead past what was heard.
fn rendered_ahead_and_changed() -> AheadRun {
    let mut ahead = rendered_ahead();
    let heard = ahead.heard;
    eventually("the render a lead ahead", || {
        ahead.live.rendered.load(Ordering::SeqCst) > heard + 2000
    });
    ahead.fake.set_default(Some(device("speakers", 48000, 6)));
    ahead.fake.fail();
    ahead.host.until_opened(48000);
    eventually("the slot resumed", || {
        ahead.fake.pull(256);
        ahead.record.plays().len() == 2
    });
    ahead
}

/// The slot resumes from the batch the last frame heard was in, though the render was a lead
/// past it.
#[test]
fn rendered_ahead_a_device_change_resumes_from_the_batch_heard_last() {
    let AheadRun { record, heard, .. } = rendered_ahead_and_changed();
    let (_, _, mark, _) = record.plays()[1];
    let Some(Mark([at, 48000])) = mark else {
        panic!("a mark at 48 kHz: {mark:?}");
    };
    assert_eq!(at % BATCH, 0);
    assert!(at <= heard && heard - at < BATCH, "{at} of {heard}");
}

#[test]
fn rendered_ahead_every_stream_is_dropped_on_the_set_up_thread_or_the_render_thread() {
    let AheadRun { host, record, .. } = rendered_ahead_and_changed();
    assert!(host.output.stop().is_some());
    let drops = record.drops();
    assert!(!drops.is_empty());
    assert!(
        (drops.iter()).all(|name| name == "audio-setup" || name == "audio-ahead"),
        "dropped on {drops:?}"
    );
}
