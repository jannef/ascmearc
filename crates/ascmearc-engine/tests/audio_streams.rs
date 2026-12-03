//! Streams on the desktop's output (docs/design/music.md §11.2, §11.6, §15.4): the real set-up
//! thread, rings, callback, and mixer on the fake device of `support/audio_fake.rs`, whose
//! "audio thread" mixes a block when a test pulls one **under `assert_no_alloc`**, with a fake
//! stream maker whose stream is a formula of its place and whose mark is `[frames, rate]`.
//!
//! - the game's thread is not needed: a piece plays on with no frame sent, equal to the same
//!   mixer driven on one thread; and a `Stop` is taken within a step of a ten-second buffer's
//!   rendering, not after it;
//! - a device of another rate (noticed by the stream's error, and by a changed default with no
//!   error) resumes the slot that played from its mark at the new rate, with its gain and
//!   controls, before any buffer of the set is rendered; a slot that was stopping and one whose
//!   stream had ended stay silent;
//! - a change of channels at the same rate resumes with no build;
//! - a start the audio thread never took is dropped on the set-up thread, and its slot resumes
//!   from the piece's start;
//! - at the set-up thread's end, a start still on the supply ring of an audio side that has
//!   not let go, or a stream its mixer still holds, is never freed by that side.
//!
//! Every stream, and every timed score, is dropped on the set-up thread (a drop probe records
//! the thread); a drop on the fake audio thread would allocate under `assert_no_alloc`.

#![allow(dead_code, unused_imports)]

use ascmearc_engine::audio::callback::{Callback, Samples, Streamed};
use ascmearc_engine::audio::layout::Speaker;
use ascmearc_engine::audio::system::{Config, Default, Listed, OnError, System, nearest};
use ascmearc_engine::audio::{Command, Garbage, Left, Mixer, Output, Supply};
use ascmearc_engine::frontend::{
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

/// The frames of a batch the render thread renders ahead at 48 kHz (5 ms, `audio/ahead.rs`;
/// private there, so the test checks it against the frames its stream is asked for, [`Live::batch`]).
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

impl ascmearc_engine::frontend::Stream for Tone {
    fn render(&mut self, out: &mut [f32]) -> bool {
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
    ) -> Option<Box<dyn ascmearc_engine::frontend::Stream>> {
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

/// §15.4 "The game's thread is not needed".
#[test]
fn a_piece_plays_on_with_the_games_thread_away_and_a_stop_waits_a_step_not_a_buffer() {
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

    // A ten-second buffer, rendered a step of 4096 frames at a time, 2 ms each.
    let steps = 10 * 48000 / 4096 + 1;
    host.output.stop();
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

/// §15.4 "A device change resumes at the same beat" and "A change is noticed", for the
/// engine's part: the mark, the rate, the shadow, and the order.
#[test]
fn a_device_of_another_rate_resumes_the_playing_slot_from_its_mark_before_the_buffers() {
    let pairs = [
        (48000, 44100),
        (44100, 96000),
        (48000, 8000),
        (96000, 384_000),
        (384_000, 768_000),
        (768_000, 48000),
    ];
    for (turn, (from, to)) in pairs.into_iter().enumerate() {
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
        // Some way in; then slot 1 is stopped over ten seconds (still fading at the close), and
        // slot 2's piece has ended.
        pulled(&fake, 256 * (20 + 7 * turn), 256);
        host.streams(vec![StreamCommand::Stop {
            slot: 1,
            fade: 10.0,
        }]);
        std::thread::sleep(Duration::from_millis(50));
        pulled(&fake, 2048, 256);
        let first = record.stream(0);
        let at = first.rendered.load(Ordering::SeqCst);
        assert_eq!(first.control.load(Ordering::SeqCst), 5);

        // Both ways of noticing: the stream's error, and a changed default with none.
        fake.set_default(Some(device("speakers", to, 2)));
        if turn % 2 == 0 {
            fake.fail();
        }
        host.until_opened(to);
        eventually("the slot resumed", || {
            fake.pull(256);
            record.plays().len() == 4
        });
        let (piece, rate, mark, begun) = record.plays()[3];
        assert_eq!((piece, rate), (1, to), "{from} → {to}");
        assert_eq!(mark, Some(Mark([at, u64::from(from)])), "{from} → {to}");
        assert_eq!(
            begun, 0,
            "{from} → {to}: the music before the set's buffers"
        );
        let resumed = record.stream(3);
        assert_eq!(
            resumed.start,
            (u128::from(at) * u128::from(to) / u128::from(from)) as u64
        );
        until_sounding(&fake, &record, 3);
        // The shadow's control and gain went with it, and it fades in over the resume fade.
        assert_eq!(resumed.control.load(Ordering::SeqCst), 5);
        assert_eq!(resumed.set.load(Ordering::SeqCst), 0.75_f32.to_bits());
        let fade = (params().resume_fade * to as f32) as usize;
        let rise = pulled(&fake, (fade + to as usize / 10).next_multiple_of(256), 256);
        let early = peak(&rise[..2 * (fade / 10).max(1)]);
        let late = peak(&rise[2 * fade..]);
        assert!(late > 0.04 && late <= 0.05 + 1e-6, "{from} → {to}: {late}");
        assert!(early < late / 4.0, "{from} → {to}: {early} then {late}");
        // Nothing else resumed: the stopping slot and the ended one stay silent.
        pulled(&fake, to as usize / 10, 256);
        assert_eq!(record.plays().len(), 4, "{from} → {to}");
        assert!(host.output.stop().is_some());
        all_on_the_set_up_thread(&record);
    }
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

/// §15.4 "…with no allocation, and by the garbage ring": a start the audio thread never took
/// is dropped on the set-up thread with its ring, and its slot resumes from the start.
#[test]
fn a_start_never_taken_is_dropped_on_the_set_up_thread_and_resumes_from_the_start() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let (mut host, record, _) = music_host(&fake, 48000, 0);
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
    eventually("the stream made", || record.count() == 1);
    // On the ring: no block is pulled.
    std::thread::sleep(Duration::from_millis(50));
    fake.set_default(Some(device("speakers", 44100, 2)));
    fake.fail();
    host.until_opened(44100);
    until_sounding(&fake, &record, 1);
    assert_eq!(record.stream(0).rendered.load(Ordering::SeqCst), 0);
    assert_eq!(record.plays()[1].2, None, "from the piece's start");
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
    std::thread::sleep(Duration::from_millis(50));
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

/// Rendered ahead (#2451; `audio/ahead.rs`): with a lead, a piece plays the samples the audio
/// thread would have made itself, bit for bit through the mixer, while its stream renders on
/// the render thread; the audio thread, which pulls under `assert_no_alloc`, only reads; and a
/// device change resumes the slot from the batch it was heard in, behind where the render had
/// got to. Every stream is dropped on the set-up thread or the render thread.
#[test]
fn rendered_ahead_a_piece_plays_the_same_samples_and_resumes_from_where_it_was_heard() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let record = Arc::new(Record::default());
    let music = Music::new(&record, &asked);
    let mut host = Host::with_streams(&fake, Maker::new(&asked), music.boxed());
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
    pulled(&fake, settling(48000), 256);
    host.streams(vec![load(1, false), play_in(0, 1, 1.0)]);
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
    // what it has counted is in the ring only up to the batch before its last (#2515).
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

    // A device of other channels: the slot resumes from the batch (5 ms) the last frame heard
    // was in, though the render was a lead past it.
    eventually("the render a lead ahead", || {
        live.rendered.load(Ordering::SeqCst) > heard + 2000
    });
    fake.set_default(Some(device("speakers", 48000, 6)));
    fake.fail();
    host.until_opened(48000);
    eventually("the slot resumed", || {
        fake.pull(256);
        record.plays().len() == 2
    });
    let (_, _, mark, _) = record.plays()[1];
    let Some(Mark([at, 48000])) = mark else {
        panic!("a mark at 48 kHz: {mark:?}");
    };
    assert_eq!(at % BATCH, 0);
    assert!(at <= heard && heard - at < BATCH, "{at} of {heard}");
    assert!(host.output.stop().is_some());
    let drops = record.drops();
    assert!(!drops.is_empty());
    assert!(
        (drops.iter()).all(|name| name == "audio-setup" || name == "audio-ahead"),
        "dropped on {drops:?}"
    );
}
