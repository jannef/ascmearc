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
//!   the host one wake at the most;
//! - the callback's state dropped on a third thread hands everything back by the garbage ring.
//!
//! A test of its own binary, since the allocator is the whole program's.

use ascmearc_engine::audio::callback::{Callback, Samples, Streamed};
use ascmearc_engine::audio::layout::Speaker;
use ascmearc_engine::audio::system::{Config, Default, Listed, OnError, System, nearest};
use ascmearc_engine::audio::{Command, Garbage, Left, Mixer, Output, Supply};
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

/// The tests' wake: short, so a change is seen soon.
const WAKE: f32 = 0.02;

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
        wake: WAKE,
        cache_mb: 32.0,
    }
}

fn levels() -> AudioParams {
    AudioParams {
        master: 1.0,
        buses: [1.0; BUSES],
        mute_unfocused: false,
        speakers: Speakers::Auto,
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
        instances: 8,
        duck: 1.0,
    }
}

/// Polls `done` until it holds, for five seconds at the most.
fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < until, "never: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

// ---------------------------------------------------------------------------------------------
// The fake maker: a buffer is a formula of its number and the rate.

/// Buffer `number` at `rate`: its channels, its feed, and its planar samples. Its length is
/// a time (20 ms, 40 ms, or 60 ms), so it has more frames at a higher rate.
fn rendering(number: u32, rate: u32) -> Buffer {
    let frames = (rate / 50) as usize * (1 + number as usize % 3);
    let channels = 1 + (number % 2) as u8;
    let lfe = number % 3 == 2;
    let planes = usize::from(channels) + usize::from(lfe);
    let mut samples = Vec::with_capacity(planes * frames);
    for plane in 0..planes {
        let height = (number + 1) as f32 * 0.01 + plane as f32 * 0.003;
        samples.extend((0..frames).map(|frame| height * (1.0 - frame as f32 / frames as f32)));
    }
    Buffer {
        channels,
        lfe,
        samples,
    }
}

/// What the maker was asked, for the tests to read.
#[derive(Default)]
struct Asked {
    /// Each buffer begun: its number and rate.
    begun: Mutex<Vec<(u32, u32)>>,
    steps: AtomicU32,
    /// A call from a thread other than the set-up thread.
    elsewhere: AtomicBool,
}

impl Asked {
    fn begun(&self) -> Vec<(u32, u32)> {
        self.begun.lock().expect("the maker's log").clone()
    }
}

struct Maker {
    asked: Arc<Asked>,
    count: u32,
    /// Frames per step, and a pause each step takes (the "long rendering").
    step: usize,
    pause: Duration,
    /// For the long rendering: every buffer this many seconds.
    seconds: Option<u32>,
    current: Option<(Buffer, usize)>,
}

impl Maker {
    fn new(asked: &Arc<Asked>) -> Maker {
        Maker {
            asked: Arc::clone(asked),
            count: 0,
            step: 4096,
            pause: Duration::ZERO,
            seconds: None,
            current: None,
        }
    }

    fn here(&self) {
        if std::thread::current().name() != Some("audio-setup") {
            self.asked.elsewhere.store(true, Ordering::SeqCst);
        }
    }
}

impl BufferMaker for Maker {
    fn load(&mut self, bytes: &[u8]) -> Result<u32, String> {
        self.here();
        self.count = bytes.len() as u32;
        Ok(self.count)
    }

    fn begin(&mut self, buffer: u32, rate: u32) -> bool {
        self.here();
        if buffer >= self.count {
            return false;
        }
        self.asked
            .begun
            .lock()
            .expect("the log")
            .push((buffer, rate));
        let mut made = rendering(buffer, rate);
        if let Some(seconds) = self.seconds {
            made.samples = vec![0.1; (rate * seconds) as usize];
            made.channels = 1;
            made.lfe = false;
        }
        self.current = Some((made, 0));
        true
    }

    fn step(&mut self) -> Step<Buffer> {
        self.here();
        self.asked.steps.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(self.pause);
        let Some((buffer, done)) = &mut self.current else {
            return Step::Failed("nothing begun".into());
        };
        let planes = usize::from(buffer.channels) + usize::from(buffer.lfe);
        *done += self.step;
        if *done * planes >= buffer.samples.len() {
            let (buffer, _) = self.current.take().expect("begun");
            return Step::Done(buffer);
        }
        Step::More
    }
}

fn set(count: usize) -> SoundSet {
    SoundSet {
        kind: 1,
        bytes: vec![0; count].into(),
    }
}

// ---------------------------------------------------------------------------------------------
// The fake system.

#[derive(Clone, Debug)]
struct Device {
    name: String,
    rate: u32,
    channels: u16,
    positions: Option<Vec<Speaker>>,
}

fn device(name: &str, rate: u32, channels: u16) -> Device {
    Device {
        name: name.into(),
        rate,
        channels,
        positions: None,
    }
}

enum ToAudio {
    Pull(usize),
    Close(Sender<Callback>),
}

#[derive(Default)]
struct World {
    default: Option<Device>,
    listed: Vec<Listed>,
    hook: Option<OnError>,
    audio: Option<(Sender<ToAudio>, Receiver<Vec<f32>>, usize)>,
    /// Every configuration opened, in order.
    opened: Vec<Config>,
    /// The next look at the default output hangs this long.
    hang: Option<Duration>,
    hanging: bool,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<World>>);

impl Fake {
    fn new(default: Option<Device>) -> Fake {
        let fake = Fake::default();
        fake.world().default = default;
        fake
    }

    fn world(&self) -> std::sync::MutexGuard<'_, World> {
        self.0.lock().expect("the fake world")
    }

    fn set_default(&self, default: Option<Device>) {
        self.world().default = default;
    }

    fn opened(&self) -> Vec<Config> {
        self.world().opened.clone()
    }

    /// The open stream reports an error, as cpal's error callback does.
    fn fail(&self) {
        if let Some(hook) = &mut self.world().hook {
            hook();
        }
    }

    /// The device's audio thread mixes `frames` frames; `None` if no stream is open.
    fn pull(&self, frames: usize) -> Option<Vec<f32>> {
        let world = self.world();
        let (to, from, _) = world.audio.as_ref()?;
        to.send(ToAudio::Pull(frames)).ok()?;
        from.recv_timeout(Duration::from_secs(5)).ok()
    }

    fn channels(&self) -> usize {
        self.world().audio.as_ref().map_or(0, |audio| audio.2)
    }
}

/// A fake stream: its audio thread, which gives the callback back to be dropped on the thread
/// that closes it, as cpal's streams drop theirs.
struct Stream {
    to: Sender<ToAudio>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        let (back, callback) = mpsc::channel();
        if self.to.send(ToAudio::Close(back)).is_ok() {
            drop(callback.recv());
        }
        if let Some(thread) = self.thread.take() {
            thread.join().expect("the fake audio thread");
        }
    }
}

impl System for Fake {
    type Stream = Stream;

    fn default_output(&mut self, _open: bool) -> Option<Default> {
        let hang = self.world().hang.take();
        if let Some(hang) = hang {
            self.world().hanging = true;
            std::thread::sleep(hang);
        }
        let world = self.world();
        world.default.as_ref().map(|device| Default {
            name: device.name.clone(),
            config: Some(Config {
                rate: device.rate,
                channels: device.channels,
                positions: None,
            }),
        })
    }

    fn config(&mut self) -> Result<(String, Config), String> {
        let world = self.world();
        let device = world.default.as_ref().ok_or("no audio output device")?;
        let (rate, channels) = nearest(device.rate, device.channels, &world.listed)
            .ok_or(format!("{} Hz and nothing listed inside", device.rate))?;
        Ok((
            device.name.clone(),
            Config {
                rate,
                channels,
                positions: device.positions.clone(),
            },
        ))
    }

    fn open(
        &mut self,
        config: &Config,
        mut callback: Callback,
        error: OnError,
    ) -> Result<Stream, String> {
        let (to, inbox) = mpsc::channel();
        let (blocks, from) = mpsc::channel();
        let channels = usize::from(config.channels);
        let thread = std::thread::Builder::new()
            .name("fake-audio".into())
            .spawn(move || {
                while let Ok(message) = inbox.recv() {
                    match message {
                        ToAudio::Pull(frames) => {
                            let mut out = vec![0.0; frames * channels];
                            assert_no_alloc(|| callback.fill(&mut out));
                            if blocks.send(out).is_err() {
                                return;
                            }
                        }
                        ToAudio::Close(back) => {
                            let _ = back.send(callback);
                            return;
                        }
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        let mut world = self.world();
        world.hook = Some(error);
        world.audio = Some((to.clone(), from, channels));
        world.opened.push(config.clone());
        Ok(Stream {
            to,
            thread: Some(thread),
        })
    }
}

// ---------------------------------------------------------------------------------------------
// The host's side.

struct Host {
    output: Output,
    events: Vec<InputEvent>,
    logs: Vec<String>,
}

impl Host {
    fn start(fake: &Fake, maker: Maker) -> Host {
        let output =
            Output::start(fake.clone(), Box::new(maker), Vec::new()).expect("the set-up thread");
        Host {
            output,
            events: Vec::new(),
            logs: Vec::new(),
        }
    }

    fn frame(&mut self, audio: Audio) {
        self.output.frame(&audio, true);
        let logs = &mut self.logs;
        self.output.news(&mut self.events, |line| logs.push(line));
    }

    /// The first frame: the numbers, the levels, and a set of `count` buffers.
    fn begin(&mut self, count: usize) {
        self.frame(Audio {
            params: levels(),
            mix: Some(params()),
            sounds: Some(set(count)),
            ..Audio::default()
        });
    }

    /// Frames with nothing new until the device is open at `rate`: the opened events seen.
    fn until_opened(&mut self, rate: u32) {
        eventually(&format!("a device at {rate} Hz"), || {
            self.frame(Audio {
                params: levels(),
                ..Audio::default()
            });
            self.events.contains(&InputEvent::AudioOpened { rate })
        });
        self.events.clear();
        // One frame more: the new mixer's numbers and levels go with it.
        self.frame(Audio {
            params: levels(),
            ..Audio::default()
        });
    }

    fn plays(&mut self, plays: Vec<Play>) {
        self.frame(Audio {
            params: levels(),
            plays,
            ..Audio::default()
        });
    }
}

/// The set's buffers begun at `rate`, in order.
fn begun_at(asked: &Asked, rate: u32) -> Vec<u32> {
    (asked.begun().into_iter())
        .filter(|&(_, at)| at == rate)
        .map(|(number, _)| number)
        .collect()
}

/// Pulls until every buffer of `count` is rendered at `rate` and handed over (a few blocks
/// more take them from the ring).
fn until_rendered(fake: &Fake, asked: &Asked, count: usize, rate: u32) {
    eventually(&format!("{count} buffers at {rate} Hz"), || {
        fake.pull(64);
        begun_at(asked, rate).len() >= count
    });
    std::thread::sleep(Duration::from_millis(30));
    for _ in 0..4 {
        fake.pull(64);
    }
}

/// The same mixer on one thread: the numbers, the levels, `frames` of silence, the buffer, and
/// the play; then `after` frames, in blocks of `block`.
fn reference(
    rate: u32,
    channels: usize,
    number: u32,
    frames: usize,
    after: usize,
    block: usize,
) -> Vec<f32> {
    let mut mixer: Mixer<Samples> = Mixer::new(rate, channels).expect("a mixer");
    mixer.command(Command::Mix(params()));
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    let mut silence = vec![0.0; frames * channels];
    mixer.process(&mut silence);
    let buffer = rendering(number, rate);
    let supply = Supply::Buffer {
        number,
        channels: buffer.channels,
        lfe: buffer.lfe,
        samples: buffer.samples.into(),
    };
    assert!(mixer.supply(supply).is_ok());
    mixer.command(Command::Play(play(number)));
    let mut out = vec![0.0; after * channels];
    for piece in out.chunks_mut(block * channels) {
        mixer.process(piece);
    }
    out
}

/// Frames for every level to arrive and the limiter to hold silence at `rate`: 40 ms, at least
/// 2048, in whole blocks of 256.
fn settling(rate: u32) -> usize {
    (rate as usize / 25).max(2048).next_multiple_of(256)
}

fn pulled(fake: &Fake, frames: usize, block: usize) -> Vec<f32> {
    let mut out = Vec::new();
    for _ in 0..frames / block {
        out.extend(fake.pull(block).expect("an open device"));
    }
    out
}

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

#[test]
fn a_changed_default_is_seen_within_a_wake_without_an_error() {
    let fake = Fake::new(Some(device("speakers", 48000, 2)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(2);
    host.until_opened(48000);
    // Headphones in: another device, the same configuration. Seen at the next wake: the bound
    // is wide only so that a loaded machine does not fail it.
    let changed = Instant::now();
    fake.set_default(Some(device("headphones", 48000, 2)));
    host.until_opened(48000);
    let seen = changed.elapsed();
    assert!(
        seen < Duration::from_secs_f32(WAKE * 25.0),
        "seen after {seen:?}"
    );
    assert!(host.events.is_empty());
    assert_eq!(fake.opened().len(), 2);
}

/// Each pair of 1, 2, 3, and 6 channels, both ways, at the same rate: the cache is kept (no
/// buffer is rendered again), the kept buffers play in the new mixer, and the slots the new
/// layout does not name are exact zeros from its first block.
#[test]
fn a_change_of_channels_at_the_same_rate_keeps_the_cache() {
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
                let heard = pulled(&fake, 1024, 256);
                let channels = usize::from(to);
                // The layout's guess for the count names slots 0..3 at the most; every other
                // slot is exact zeros, from the first block.
                let named: &[usize] = match to {
                    1 => &[0],
                    2 => &[0, 1],
                    3 => &[0, 1, 2],
                    _ => &[0, 1, 3],
                };
                for frame in heard.chunks_exact(channels) {
                    for (slot, sample) in frame.iter().enumerate() {
                        if !named.contains(&slot) {
                            assert_eq!(sample.to_bits(), 0, "{from} → {to}, slot {slot}");
                        }
                    }
                }
                assert!(heard.iter().any(|&sample| sample != 0.0), "{from} → {to}");
                from = to;
            }
        }
    }
    assert_eq!(pairs.len(), 12, "every pair, both ways: {pairs:?}");
    assert_eq!(asked.begun().len(), rendered, "nothing rendered again");
    // The rate and the channels together: rendered again.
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
    std::thread::sleep(Duration::from_secs_f32(WAKE * 3.0));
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
    std::thread::sleep(Duration::from_secs_f32(WAKE * 3.0));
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

#[test]
fn no_device_is_silence_and_one_line() {
    let fake = Fake::new(None);
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(2);
    for _ in 0..10 {
        std::thread::sleep(Duration::from_secs_f32(WAKE));
        host.frame(Audio::default());
    }
    assert!(host.events.is_empty());
    assert_eq!(host.logs.len(), 1, "{:?}", host.logs);
    assert!(host.logs[0].contains("no audio output device"));
    assert!(asked.begun().is_empty());
    // A device appears: it is opened at the next wake.
    fake.set_default(Some(device("speakers", 48000, 2)));
    host.until_opened(48000);
    // And the opening is a line for the log too.
    host.frame(Audio::default());
    assert!(
        (host.logs.iter()).any(|line| line == "audio device open: 48000 Hz, 2 channel(s)"),
        "{:?}",
        host.logs
    );
}

#[test]
fn a_rate_outside_the_range_opens_the_nearest_listed_and_none_is_silence() {
    let fake = Fake::new(Some(device("converter", 1_000_000, 2)));
    let asked = Arc::new(Asked::default());
    let mut host = Host::start(&fake, Maker::new(&asked));
    host.begin(1);
    for _ in 0..5 {
        std::thread::sleep(Duration::from_secs_f32(WAKE));
        host.frame(Audio::default());
    }
    assert!(host.events.is_empty());
    assert_eq!(host.logs.len(), 1, "{:?}", host.logs);
    fake.world().listed = vec![Listed {
        channels: 2,
        min: 44100,
        max: 1_000_000,
    }];
    host.until_opened(768_000);
}

#[test]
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

#[test]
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
