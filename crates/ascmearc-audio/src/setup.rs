//! The set-up thread (docs/design/audio.md §2.3, §2.6, §6.5): `audio-setup`, the engine's one
//! audio thread of its own. It opens, closes, and reopens the device; renders every buffer of
//! the sound set with the game's [`BufferMaker`], one bounded step at a time; owns the cache;
//! hands buffers to the audio thread and frees what comes back. **Nothing of it runs on the
//! game's thread**, which only sends it messages ([`ToSetup`]) on a channel that never blocks,
//! and reads its news ([`News`]) once a frame.
//!
//! - **It sleeps on its channel** and wakes for a message, and at least every `wake` seconds
//!   (the mix file's `[setup].wake`) to empty the garbage and misses rings and to ask the system
//!   for its default output. Until the first numbers come it opens nothing: the wake and the
//!   cache are data, not code.
//! - **It works in steps**: one bounded [`BufferMaker::step`] between two looks at its
//!   channel, so a message waits a step at the most however long the buffer.
//! - **The cache** is the table of buffers by number, `Arc<[f32]>`, one reference here and one
//!   in the mixer. The set is rendered in its order until `cache_mb` ([`cache_bytes`]) is
//!   reached; a buffer a play missed is then rendered on its report, forgetting from the end of
//!   the order to make room. A buffer is handed over under a number only when the one handed
//!   over before under it has come back. **The reference here is always the last to go**, so
//!   nothing is freed on the audio thread.
//! - **A device that changes** (its error callback, or a default output whose name, rate, or
//!   channels differ at a wake): the stream is dropped (the callback's state hands everything
//!   back by the garbage ring), the host is told [`News::Closed`], the default device is opened
//!   at the configuration the system now gives, and the host is told [`News::Opened`] with the
//!   new rate and the new mixer's command ring. **At the same rate the cache is kept** and
//!   handed to the new mixer in the set's order, rendering nothing; at another rate it is
//!   emptied and the set rendered again. The game's thread takes no part.
//! - **No device is not an error**: one line for the log, silence, and the next wake looks
//!   again.
//! - **A panic ends the sound for the run**: the mixer's, caught in the callback, is
//!   seen at the next wake ([`Callback::lost`]): the device is closed and the thread ends with
//!   [`News::Stopped`]. Its own, caught around [`Setup::run`] (`output.rs`), ends it the same
//!   way. Nothing is opened again: the same panic would most likely come back.

use super::callback::{Callback, Samples};
use super::mix::{Command, Garbage, MISSES, Mixer, REFUSALS, Supply, TABLE, cache_bytes};
use super::slots::STREAMS;
use super::streaming::Streaming;
use super::system::{Config, System};
use ascmearc_engine::{BufferMaker, MixParams, SoundSet, Step, StreamCommand, StreamMaker};
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// The shortest and longest wake, in seconds: the mix file's `[setup].wake` is held within.
pub const WAKE: (f32, f32) = (0.01, 1.0);

/// How long it sleeps at most while a start waits to be primed.
const HELD: Duration = Duration::from_millis(5);

pub use super::mix::CACHE_MB_MAX;

/// Commands one mixer's ring holds: the host's thread sends a frame's worth at a time.
pub const COMMANDS: usize = 1024;

/// Buffers and forgets one mixer's supply ring holds: a buffer and a forget for every place
/// of the table, so a whole set kept across a reopening goes over at once.
const SUPPLIES: usize = 2 * TABLE;

/// The garbage ring: everything the audio side can hold at once (a buffer a number, the
/// refused ones it keeps, two streams a slot, and a start waiting for its slot), so it is
/// never full (§2.6; docs/design/music.md §11.3).
const GARBAGE: usize = TABLE + REFUSALS + 2 * STREAMS + 1;

/// Frames of `f32` scratch a callback converts through for a device of another sample format.
const SCRATCH: usize = 4096;

/// What the host's thread (and a stream's error callback) tells the set-up thread.
#[derive(Debug)]
pub enum ToSetup {
    /// The mixer's numbers: the set-up thread reads the wake, the cache's size, and the fade
    /// a resumed stream takes.
    Mix(MixParams),
    /// A sound set: its buffers are rendered for the device, in order.
    Sounds(SoundSet),
    /// A frame's stream commands, in order (docs/design/music.md §11.2).
    Streams(Vec<StreamCommand>),
    /// The stream opened as this generation reported an error: the device is reopened.
    Error(u64),
    /// The host is ending: close the device and stop.
    Stop,
}

/// What the set-up thread tells the host's thread.
#[derive(Debug)]
pub enum News {
    /// A device is open at `rate` with `channels`: the host sends this mixer's commands on
    /// `commands` from now on (and everything a new mixer needs again).
    Opened {
        rate: u32,
        channels: u16,
        commands: Producer<Command>,
    },
    /// The device is closed, and there is none (yet).
    Closed,
    /// A piece begins in a stream slot, so many seconds after it was asked for.
    Started { slot: u8, piece: u32, late: f32 },
    /// The sound has stopped for the rest of the run: the mixer or the set-up thread panicked,
    /// and the thread has ended.
    Stopped,
    /// A line for the log.
    Log(String),
    /// A line for the log at the error level: the sound has failed.
    Error(String),
}

/// One place of the cache.
#[derive(Debug, Default)]
struct Slot {
    /// The rendering at the held rate.
    held: Option<Samples>,
    channels: u8,
    lfe: bool,
    /// A buffer under this number is in the current mixer, or on its way there or back: none
    /// is handed over under it until it has come back.
    out: bool,
    /// A forgotten rendering the mixer still holds: kept until it comes back.
    returning: Option<Samples>,
    /// The maker has no such buffer, or its rendering was refused: not tried again for this set.
    absent: bool,
}

/// What waits to go to the mixer on the supply ring, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    Buffer(u32),
    Forget(u32),
}

/// The open device and the set-up thread's ends of its rings.
struct Device<St> {
    stream: St,
    name: String,
    config: Config,
    generation: u64,
    supplies: Producer<Supply<Samples>>,
    garbage: Consumer<Garbage<Samples>>,
    misses: Consumer<u32>,
    /// The callback's mixer panicked ([`Callback::lost`]).
    lost: Arc<AtomicBool>,
}

/// A closed device's rings, until the audio side's end of the garbage ring is gone: what it
/// held comes back on it, and the references kept here go only after.
struct Closing {
    garbage: Consumer<Garbage<Samples>>,
    /// Held so that what the mixer never took from it (a start the audio thread never took
    /// among it) is dropped here, with the ring.
    supplies: Producer<Supply<Samples>>,
    keep: Vec<Samples>,
}

impl Closing {
    /// The audio side's end is gone and everything it handed back is taken.
    fn done(&self) -> bool {
        self.garbage.is_abandoned() && self.garbage.is_empty()
    }
}

/// The rendering in progress.
#[derive(Clone, Copy, Debug)]
struct Work {
    number: u32,
    /// Rendered because a play missed it: room is made for it.
    missed: bool,
}

/// What the maker was asked for, counted (for the tests: a reopening at the same rate renders
/// nothing).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Made {
    pub begun: u32,
    pub steps: u32,
}

/// The set-up thread's state. [`Setup::run`] is the thread.
pub struct Setup<S: System> {
    system: S,
    maker: Box<dyn BufferMaker>,
    /// The streams: their makers, pieces, and each slot's shadow.
    streaming: Streaming,
    inbox: Receiver<ToSetup>,
    me: Sender<ToSetup>,
    news: Sender<News>,
    wake: Option<Duration>,
    /// The limits' `cache_mb`: the cap at a rate is [`cache_bytes`].
    cache_mb: f32,
    set: Option<SoundSet>,
    count: u32,
    slots: Vec<Slot>,
    /// The rate the held renderings are for.
    rate: Option<u32>,
    /// Bytes of the held renderings.
    bytes: usize,
    device: Option<Device<S::Stream>>,
    closing: Vec<Closing>,
    pending: VecDeque<Hand>,
    /// The next number of the in-order pass.
    next: u32,
    /// The in-order pass reached the cap: the rest are rendered when missed.
    full: bool,
    missed: VecDeque<u32>,
    work: Option<Work>,
    generation: u64,
    /// When the default output was last asked for.
    checked: Option<Instant>,
    /// The last line logged about having no device, so it is logged once.
    silent: Option<String>,
    made: Made,
    stop: bool,
}

impl<S: System> Setup<S> {
    /// The set-up thread's state: `inbox` is its channel and `me` a sender on it (for the
    /// streams' error callbacks); `news` goes to the host. `streams` are the game's stream
    /// makers, each with the kind of piece it builds.
    pub fn new(
        system: S,
        maker: Box<dyn BufferMaker>,
        streams: Vec<(u16, Box<dyn StreamMaker>)>,
        inbox: Receiver<ToSetup>,
        me: Sender<ToSetup>,
        news: Sender<News>,
    ) -> Setup<S> {
        Setup {
            system,
            maker,
            streaming: Streaming::new(streams),
            inbox,
            me,
            news,
            wake: None,
            cache_mb: 0.0,
            set: None,
            count: 0,
            slots: (0..TABLE).map(|_| Slot::default()).collect(),
            rate: None,
            bytes: 0,
            device: None,
            closing: Vec::new(),
            pending: VecDeque::new(),
            next: 0,
            full: false,
            missed: VecDeque::new(),
            work: None,
            generation: 0,
            checked: None,
            silent: None,
            made: Made::default(),
            stop: false,
        }
    }

    /// The thread: until [`ToSetup::Stop`] (or the host's end of the channel is gone).
    /// Returns what the maker was asked for.
    pub fn run(mut self) -> Made {
        let mut lost = false;
        while !self.stop {
            self.take_messages();
            if self.stop {
                break;
            }
            if self.mixer_lost() {
                self.news(News::Error("the audio thread's mixer panicked".into()));
                lost = true;
                break;
            }
            self.tend();
            self.step();
            self.stream_lines();
        }
        self.finish();
        if lost {
            self.news(News::Stopped);
        }
        self.made
    }

    /// The open device's mixer panicked.
    fn mixer_lost(&self) -> bool {
        (self.device.as_ref()).is_some_and(|device| device.lost.load(Ordering::Relaxed))
    }

    /// Whether there is work to do now, so the channel is looked at without waiting.
    fn busy(&self) -> bool {
        let Some(device) = &self.device else {
            return false;
        };
        let renders = self.work.is_some()
            || !self.missed.is_empty()
            || (!self.full && self.next < self.count && self.set.is_some());
        let hands =
            (!self.pending.is_empty() || self.streaming.hands()) && !device.supplies.is_full();
        renders || hands || self.streaming.builds()
    }

    fn take_messages(&mut self) {
        let first = match self.wake {
            None => self
                .inbox
                .recv()
                .map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) if self.busy() => match self.inbox.try_recv() {
                Ok(message) => Ok(message),
                Err(TryRecvError::Empty) => Err(RecvTimeoutError::Timeout),
                Err(TryRecvError::Disconnected) => Err(RecvTimeoutError::Disconnected),
            },
            Some(wake) => {
                let since = self.checked.map_or(wake, |checked| checked.elapsed());
                let mut wait = wake.saturating_sub(since);
                if self.streaming.held() {
                    wait = wait.min(HELD);
                }
                self.inbox.recv_timeout(wait)
            }
        };
        let mut message = match first {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                self.stop = true;
                return;
            }
        };
        while let Some(taken) = message.take() {
            self.handle(taken);
            if self.stop {
                return;
            }
            message = match self.inbox.try_recv() {
                Ok(next) => Some(next),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    self.stop = true;
                    return;
                }
            };
        }
    }

    fn handle(&mut self, message: ToSetup) {
        match message {
            ToSetup::Mix(mix) => {
                if mix.wake.is_finite() {
                    let wake = mix.wake.clamp(WAKE.0, WAKE.1);
                    self.wake = Some(Duration::from_secs_f32(wake));
                } else if self.wake.is_none() {
                    self.wake = Some(Duration::from_secs_f32(WAKE.1));
                }
                if mix.cache_mb.is_finite() {
                    self.cache_mb = mix.cache_mb;
                }
                self.streaming.mix(&mix);
            }
            ToSetup::Sounds(set) => self.load(set),
            ToSetup::Streams(commands) => self.streaming.commands(commands),
            ToSetup::Error(generation) => {
                if self.device.as_ref().map(|device| device.generation) == Some(generation) {
                    self.report("the audio device reported an error; opening it again".into());
                    self.close();
                    self.open();
                }
            }
            ToSetup::Stop => self.stop = true,
        }
    }

    /// A new sound set: everything held is forgotten, and the new set is rendered in order.
    fn load(&mut self, set: SoundSet) {
        if self.set.as_ref() == Some(&set) {
            return;
        }
        let count = match self.maker.load(&set.bytes) {
            Ok(count) => count.min(TABLE as u32),
            Err(error) => {
                self.report(format!("the sound set was refused: {error}"));
                0
            }
        };
        for number in 0..self.count {
            self.forget(number);
        }
        for slot in &mut self.slots {
            slot.absent = false;
        }
        self.set = Some(set);
        self.count = count;
        self.next = 0;
        self.full = false;
        self.missed.clear();
        self.work = None;
    }

    /// The number's rendering is let go of: at once if the mixer does not hold it, else once
    /// it has come back.
    fn forget(&mut self, number: u32) {
        let slot = &mut self.slots[number as usize];
        let Some(held) = slot.held.take() else {
            return;
        };
        self.bytes -= held.len() * size_of::<f32>();
        if slot.out {
            slot.returning = Some(held);
            self.pending.retain(|&hand| hand != Hand::Buffer(number));
            self.pending.push_back(Hand::Forget(number));
        }
    }

    /// The rings emptied, the closed devices let go of, the default output asked for at its
    /// wake, and what waits handed over.
    fn tend(&mut self) {
        self.collect();
        let streaming = &mut self.streaming;
        let any = !self.closing.is_empty();
        self.closing.retain_mut(|closing| {
            while let Ok(item) = closing.garbage.pop() {
                streaming.returned(item, false);
            }
            // Once the audio side's end is gone, nothing more comes, and what is kept here is
            // the last reference: it is freed here, on this thread.
            !closing.done()
        });
        if any && self.closing.is_empty() {
            // Every stream of the closed devices is back, with its mark: the slots may resume.
            self.streaming.settled(self.device.is_some());
        }
        let due = match (self.wake, self.checked) {
            (Some(_), None) => true,
            (Some(wake), Some(checked)) => checked.elapsed() >= wake,
            (None, _) => false,
        };
        if due {
            self.checked = Some(Instant::now());
            self.look();
        }
        self.hand_over();
    }

    /// The current mixer's garbage and misses.
    fn collect(&mut self) {
        let Some(device) = &mut self.device else {
            return;
        };
        while let Ok(item) = device.garbage.pop() {
            let (number, refused) = match &item {
                Garbage::Buffer { number, .. } => (*number, false),
                Garbage::Refused { number, .. } => (*number, true),
                // A stream: its name read, and the stream freed here, on this thread.
                Garbage::Stream { .. } => {
                    self.streaming.returned(item, true);
                    continue;
                }
            };
            drop(item);
            let Some(slot) = self.slots.get_mut(number as usize) else {
                continue;
            };
            slot.out = false;
            slot.returning = None;
            if refused {
                // A rendering the mixer cannot take is not offered again.
                if let Some(held) = slot.held.take() {
                    self.bytes -= held.len() * size_of::<f32>();
                }
                slot.absent = true;
            } else if slot.held.is_some() {
                self.pending.push_back(Hand::Buffer(number));
            }
        }
        while let Ok(number) = device.misses.pop() {
            let Some(slot) = self.slots.get(number as usize) else {
                continue;
            };
            let rendering = self.work.is_some_and(|work| work.number == number);
            if number < self.count
                && slot.held.is_none()
                && !slot.absent
                && !rendering
                && !self.missed.contains(&number)
            {
                self.missed.push_back(number);
            }
        }
    }

    /// Asks the system for its default output: opens one if none is open, and reopens when
    /// the open one is no longer the default or its configuration changed.
    fn look(&mut self) {
        let Some(device) = &self.device else {
            return self.open();
        };
        let changed = match self.system.default_output(true) {
            None => true,
            Some(default) => {
                default.name != device.name
                    || default
                        .config
                        .is_some_and(|config| !config.same_shape(&device.config))
            }
        };
        if changed {
            self.close();
            self.open();
        }
    }

    /// Opens the default output at the configuration the system gives.
    fn open(&mut self) {
        self.checked = Some(Instant::now());
        let (name, config) = match self.system.config() {
            Ok(found) => found,
            Err(line) => return self.silence(line),
        };
        let channels = usize::from(config.channels);
        let Some(mixer) = Mixer::for_device(config.rate, channels, config.layout()) else {
            return self.silence(format!(
                "the audio device's configuration has no mixer: {} Hz, {channels} channels",
                config.rate
            ));
        };
        let (commands, commands_out) = RingBuffer::new(COMMANDS);
        let (supplies, supplies_out) = RingBuffer::new(SUPPLIES);
        let (garbage_in, garbage) = RingBuffer::new(GARBAGE);
        let (misses_in, misses) = RingBuffer::new(MISSES);
        let callback = Callback::new(
            mixer,
            commands_out,
            supplies_out,
            garbage_in,
            misses_in,
            SCRATCH,
        );
        let lost = callback.lost();
        self.generation += 1;
        let generation = self.generation;
        let me = self.me.clone();
        let error = Box::new(move || {
            let _ = me.send(ToSetup::Error(generation));
        });
        let stream = match self.system.open(&config, callback, error) {
            Ok(stream) => stream,
            Err(line) => return self.silence(line),
        };
        self.silent = None;
        if self.rate != Some(config.rate) {
            // Buffers are for one rate: the old ones go (the closed mixers' references are
            // kept with their rings), and the set is rendered again.
            for slot in &mut self.slots {
                slot.held = None;
                slot.returning = None;
                slot.out = false;
            }
            self.bytes = 0;
            self.next = 0;
            self.full = false;
            self.missed.clear();
            self.work = None;
            self.rate = Some(config.rate);
        }
        // What is held goes to the new mixer, in the set's order; nothing is rendered for it.
        self.pending.clear();
        for number in 0..self.count {
            if self.slots[number as usize].held.is_some() {
                self.pending.push_back(Hand::Buffer(number));
            }
        }
        self.news(News::Opened {
            rate: config.rate,
            channels: config.channels,
            commands,
        });
        // The music first (docs/design/music.md §11.6): the makers are told the rate, and the
        // slots that played resume once the closed devices' streams are back.
        self.streaming.opened(config.rate, self.closing.is_empty());
        self.device = Some(Device {
            stream,
            name,
            config,
            generation,
            supplies,
            garbage,
            misses,
            lost,
        });
    }

    /// No device, or none that can be opened: logged once until one opens.
    fn silence(&mut self, line: String) {
        if self.silent.as_ref() != Some(&line) {
            self.report(format!("no sound: {line}"));
            self.silent = Some(line);
        }
    }

    /// Closes the device: the stream is dropped, and its rings kept until what the mixer held
    /// has come back.
    fn close(&mut self) {
        let Some(device) = self.device.take() else {
            return;
        };
        let Device {
            stream,
            supplies,
            mut garbage,
            ..
        } = device;
        drop(stream);
        // What was not yet on the ring is dropped here; the slots that play are to resume.
        self.streaming.closed();
        let mut keep = Vec::new();
        for slot in &mut self.slots {
            if slot.out {
                keep.extend(slot.held.clone());
                keep.extend(slot.returning.take());
                slot.out = false;
            }
        }
        while let Ok(item) = garbage.pop() {
            self.streaming.returned(item, false);
        }
        let closing = Closing {
            garbage,
            supplies,
            keep,
        };
        // A system that dropped the callback with the stream has handed everything back: the
        // rings go now, here. Else they wait for the audio side's end.
        if !closing.done() {
            self.closing.push(closing);
        }
        self.pending.clear();
        self.news(News::Closed);
    }

    /// Hands what waits to the mixer, in order, while its ring has room.
    fn hand_over(&mut self) {
        let Some(device) = &mut self.device else {
            return;
        };
        // The streams' supplies first, in each slot's order.
        while let Some(supply) = self.streaming.take() {
            let start = match &supply {
                Supply::Start { slot, serial, .. } => Some((*slot, *serial)),
                _ => None,
            };
            match device.supplies.push(supply) {
                Ok(()) => {
                    if let (Some((piece, late)), Some((slot, _))) =
                        (self.streaming.sent(start), start)
                    {
                        let _ = self.news.send(News::Started { slot, piece, late });
                    }
                }
                Err(rtrb::PushError::Full(supply)) => {
                    self.streaming.back(supply);
                    break;
                }
            }
        }
        while let Some(&hand) = self.pending.front() {
            let supply = match hand {
                Hand::Buffer(number) => {
                    let slot = &self.slots[number as usize];
                    match &slot.held {
                        Some(held) if !slot.out => Some(Supply::Buffer {
                            number,
                            channels: slot.channels,
                            lfe: slot.lfe,
                            samples: held.clone(),
                        }),
                        _ => None,
                    }
                }
                Hand::Forget(number) => Some(Supply::Forget { number }),
            };
            let Some(supply) = supply else {
                self.pending.pop_front();
                continue;
            };
            if device.supplies.push(supply).is_err() {
                break;
            }
            self.pending.pop_front();
            if let Hand::Buffer(number) = hand {
                self.slots[number as usize].out = true;
            }
        }
    }

    /// One step of rendering: a buffer begun, or a step of the one begun.
    fn step(&mut self) {
        // A piece's build first: the music before the effects' buffers.
        if self.streaming.step(self.device.is_some()) {
            return;
        }
        let Some(rate) = self.rate.filter(|_| self.device.is_some()) else {
            return;
        };
        if self.work.is_none() {
            self.work = self.pick();
            let Some(work) = self.work else {
                return;
            };
            self.made.begun += 1;
            if !self.maker.begin(work.number, rate) {
                self.slots[work.number as usize].absent = true;
                self.work = None;
                return;
            }
        }
        let Some(work) = self.work else {
            return;
        };
        self.made.steps += 1;
        match self.maker.step() {
            Step::More => {}
            Step::Failed(error) => {
                self.report(format!("buffer {} was not made: {error}", work.number));
                self.slots[work.number as usize].absent = true;
                self.work = None;
            }
            Step::Done(buffer) => {
                self.work = None;
                self.keep(work, buffer, rate);
            }
        }
    }

    /// The next buffer to render: a missed one first, then the set's order until the cap.
    fn pick(&mut self) -> Option<Work> {
        while let Some(number) = self.missed.pop_front() {
            let slot = &self.slots[number as usize];
            if slot.held.is_none() && !slot.absent {
                return Some(Work {
                    number,
                    missed: true,
                });
            }
        }
        while !self.full && self.next < self.count {
            let number = self.next;
            self.next += 1;
            let slot = &self.slots[number as usize];
            if slot.held.is_none() && !slot.absent {
                return Some(Work {
                    number,
                    missed: false,
                });
            }
        }
        None
    }

    /// A finished rendering into the cache, if it fits: a missed one makes room by forgetting
    /// from the end of the order; one of the in-order pass that does not fit ends the pass.
    /// One larger than the whole cache is never kept, and forgets nothing.
    fn keep(&mut self, work: Work, buffer: ascmearc_engine::Buffer, rate: u32) {
        let size = buffer.samples.len() * size_of::<f32>();
        let cap = cache_bytes(self.cache_mb, rate);
        if size > cap {
            // Larger than the whole cache: never held, so not tried again for this set, and
            // nothing is forgotten for it (else every play of it would empty the cache).
            self.report(format!(
                "buffer {} is larger than the sound cache: not kept",
                work.number
            ));
            self.slots[work.number as usize].absent = true;
            return;
        }
        if work.missed {
            for number in (0..self.count).rev() {
                if self.bytes + size <= cap {
                    break;
                }
                if number != work.number {
                    self.forget(number);
                }
            }
        }
        if self.bytes + size > cap {
            if !work.missed {
                self.full = true;
            }
            return;
        }
        let slot = &mut self.slots[work.number as usize];
        slot.channels = buffer.channels;
        slot.lfe = buffer.lfe;
        slot.held = Some(buffer.samples.into());
        self.bytes += size;
        self.pending.push_back(Hand::Buffer(work.number));
    }

    /// The device closed, and everything let go of: what the audio side still holds when the
    /// host stops waiting is left to the process's end, never freed where it is.
    fn finish(&mut self) {
        self.close();
        for mut closing in std::mem::take(&mut self.closing) {
            while let Ok(item) = closing.garbage.pop() {
                self.streaming.returned(item, false);
            }
            if !closing.garbage.is_abandoned() {
                // The audio side has not let go: its references may be the last, and what is
                // still on the supply ring (a start never taken), or what the mixer hands to
                // the garbage ring when it lets go (a stream it holds), would be freed with
                // its ring by whichever end goes last. All are left to the process's end.
                std::mem::forget(closing.keep);
                std::mem::forget(closing.supplies);
                std::mem::forget(closing.garbage);
            }
        }
    }

    /// The streams' lines, to the log.
    fn stream_lines(&mut self) {
        let lines: Vec<String> = self.streaming.lines().collect();
        for line in lines {
            self.report(line);
        }
    }

    fn news(&self, news: News) {
        let _ = self.news.send(news);
    }

    fn report(&self, line: String) {
        self.news(News::Log(line));
    }
}

impl<S: System> std::fmt::Debug for Setup<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup")
            .field("count", &self.count)
            .field("rate", &self.rate)
            .field("bytes", &self.bytes)
            .field("open", &self.device.is_some())
            .field("closing", &self.closing.len())
            .field("made", &self.made)
            .finish_non_exhaustive()
    }
}
