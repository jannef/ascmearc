// The fake device, maker, and host of the desktop output's tests (`audio_output.rs`,
// `audio_streams.rs`), included into each: each test is a binary of its own, for its
// allocator.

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
        resume_fade: 0.25,
        music_kib: 16384,
        ahead: ascmearc_engine::frontend::RenderAhead::OFF,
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
    /// Its every step panics (#3242).
    boom: bool,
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
            boom: false,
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
        assert!(!self.boom, "the maker broke");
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
    /// Mix a block of these frames; without `assert_no_alloc` if loose.
    Pull(usize, bool),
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
    /// The set-up thread's looks at the default output, and its asks for the configuration to
    /// open: what a test waits on instead of the clock (#2931).
    looks: u32,
    asks: u32,
    /// The looks made by each opening, in order.
    opened_at: Vec<u32>,
    /// The next look at the default output hangs this long.
    hang: Option<Duration>,
    hanging: bool,
    /// Keep the callbacks of closed streams here instead of dropping them (an audio side that
    /// has not let go when the set-up thread ends).
    keep: bool,
    kept: Vec<Callback>,
    /// Mix the blocks without `assert_no_alloc`: for a panic on the audio thread, which
    /// allocates (#3242).
    loose: bool,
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

    /// Sets the default output, and gives the looks at it made before the change: the next one
    /// sees it.
    fn set_default_seen(&self, default: Option<Device>) -> u32 {
        let mut world = self.world();
        world.default = default;
        world.looks
    }

    /// The looks made by each opening, in order.
    fn opened_at(&self) -> Vec<u32> {
        self.world().opened_at.clone()
    }

    /// Waits until the set-up thread has looked at the default output `count` times more: it
    /// has gone round its loop, and handled what was sent before, that many times.
    fn after_looks(&self, count: u32) {
        let from = self.world().looks;
        eventually(&format!("{count} looks more"), || {
            self.world().looks >= from + count
        });
    }

    /// Waits until the set-up thread has asked for a configuration `count` times more: with no
    /// device open, it tries one at each wake.
    fn after_asks(&self, count: u32) {
        let from = self.world().asks;
        eventually(&format!("{count} asks more"), || {
            self.world().asks >= from + count
        });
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
        to.send(ToAudio::Pull(frames, world.loose)).ok()?;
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
        let mut world = self.world();
        world.looks += 1;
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
        let mut world = self.world();
        world.asks += 1;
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
        let fake = self.clone();
        let thread = std::thread::Builder::new()
            .name("fake-audio".into())
            .spawn(move || {
                while let Ok(message) = inbox.recv() {
                    match message {
                        ToAudio::Pull(frames, loose) => {
                            let mut out = vec![0.0; frames * channels];
                            if loose {
                                callback.fill(&mut out);
                            } else {
                                assert_no_alloc(|| callback.fill(&mut out));
                            }
                            if blocks.send(out).is_err() {
                                return;
                            }
                        }
                        ToAudio::Close(back) => {
                            let mut world = fake.world();
                            if world.keep {
                                world.kept.push(callback);
                            } else {
                                drop(world);
                                let _ = back.send(callback);
                            }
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
        let looks = world.looks;
        world.opened_at.push(looks);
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
    /// Every line for the log.
    logs: Vec<String>,
    /// The lines for the log at the error level.
    errors: Vec<String>,
}

impl Host {
    fn start(fake: &Fake, maker: Maker) -> Host {
        Host::with_streams(fake, maker, Vec::new())
    }

    /// With the game's stream makers.
    fn with_streams(
        fake: &Fake,
        maker: Maker,
        streams: Vec<(u16, Box<dyn ascmearc_engine::frontend::StreamMaker>)>,
    ) -> Host {
        let output =
            Output::start(fake.clone(), Box::new(maker), streams).expect("the set-up thread");
        Host {
            output,
            events: Vec::new(),
            logs: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn frame(&mut self, audio: Audio) {
        self.output.frame(&audio, true);
        let (logs, errors) = (&mut self.logs, &mut self.errors);
        self.output.news(&mut self.events, |line| match line {
            Line::Info(line) => logs.push(line),
            Line::Error(line) => {
                errors.push(line.clone());
                logs.push(line);
            }
        });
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
    fake.after_looks(2);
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
