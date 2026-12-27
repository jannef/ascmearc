//! Streams rendered ahead of the audio clock (docs/dev/client.md "Rendered ahead"): the
//! set-up thread wraps each stream a maker gives it in a [`Reader`], and a thread of its own,
//! `audio-ahead`, renders the stream into a lock-free ring (`rtrb`, as the other rings) some
//! `lead` seconds ahead of what is heard. **The audio thread only reads the ring**: it never
//! waits, locks, allocates, or frees for a stream.
//!
//! - **What the mixer does is unchanged**: a slot's gain, its fades, a stop, the bus's level,
//!   and the master are the mixer's, on the audio thread, over the stream as it comes out of
//!   the ring, so they are heard at once. A `Play` is a new stream with a ring of its own; the
//!   one it replaces fades out of what it rendered, and its ring goes with it when the garbage
//!   ring brings it back (nothing of a stream is ever re-rendered or skipped).
//! - **A stream with rears** ([`Stream::rears`]: music's hall) is carried as it renders,
//!   four samples a frame, its ring twice a stereo one's: the hall is the stream's (rendered
//!   with its notes, here, ahead), and the mixer places its plane as it would a stream's on the
//!   audio thread.
//! - **A control** ([`Stream::set`]: music's mono) goes into a small ring to the render thread,
//!   and is taken there before the next batch: it is heard the lead later.
//! - **The ring is filled `lead` deep**, a batch at a time, the stream least ahead
//!   first. A stream is primed before it is handed over: whoever has it from [`Ahead::begin`]
//!   keeps it until its ring holds the lead ([`Primed`]), and does other work meanwhile.
//! - **A stream gets ready before its first batch** ([`Stream::ready`]), a piece of work at a time and
//!   only while no other wants a batch, so one that begins never makes another run dry. After
//!   [`READY_WAIT`] it begins with what it has, which is counted for the log ([`Ahead::hurried`]).
//!   What is late then, or later, is made up for in the same way ([`Stream::late_work`]).
//! - **A ring that runs dry** (the render thread starved of a core) is a block of silence for
//!   that stream, nothing taken from the ring, so the music goes on from where it was; each
//!   such block and its frames are counted ([`Ahead::dry`]) for the log.
//! - **Its end**: once the stream says it has no more, the frames up to it are read and the
//!   reader says so too, as the stream would have.
//! - **Its mark** is where the audio has got to, not the render: the mark of the batch the
//!   last frame heard was in (each batch's is kept while it is in the ring), so a resume after
//!   a device change begins at most a batch earlier than it was heard.
//! - **Its priority**: the thread, and the music's helpers (`StreamMaker::threads`'s `start`),
//!   are raised to macOS's user-interactive class at their start (`priority.rs`), so that a
//!   busy machine or a window in the background does not starve them.
//! - **Leaving**: a reader is dropped where every stream is, on the set-up thread; its ring's
//!   end with it. The render thread drops a stream whose ring has no reader left, so a stream
//!   is freed there or here, never on the audio thread. [`Ahead`]'s drop ends the thread and
//!   waits for it.

use super::callback::Streamed;
use super::mix::BLOCK;
use super::priority;
use ascmearc_engine::{Mark, Stream};
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The longest lead: what a ring may hold.
pub const LEAD_MAX: f32 = 0.5;

/// The longest a stream waits for its ring to be primed before it is handed over anyway.
pub const PRIME_WAIT: Duration = Duration::from_secs(1);

/// The longest a stream may take to get ready, before it begins with what it has.
pub const READY_WAIT: Duration = Duration::from_secs(2);

/// Batches a second: a batch is 5 ms of frames (at least [`BATCH_LEAST`]).
const BATCHES: u32 = 200;

/// The fewest frames in a batch.
const BATCH_LEAST: usize = 64;

/// Controls waiting for the render thread: more in one lead are dropped.
const CONTROLS: usize = 64;

/// The end of a stream that has not ended.
const OPEN: u64 = u64::MAX;

/// What a reader and the render thread share: the marks of the batches in the ring, and the
/// stream's end.
#[derive(Debug)]
struct Shared {
    /// `(frame, mark)` of each batch rendered, oldest first, at most `keep`.
    marks: Mutex<VecDeque<(u64, Mark)>>,
    keep: usize,
    /// The frames the stream had once it said it has no more; [`OPEN`] until then.
    end: AtomicU64,
}

/// What ran dry, counted over every stream of an [`Ahead`].
#[derive(Debug, Default)]
struct Dry {
    blocks: AtomicU64,
    frames: AtomicU64,
    /// Streams that began before they were ready.
    hurried: AtomicU64,
}

/// A stream on the render thread.
struct Entry {
    stream: Streamed,
    ring: Producer<f32>,
    controls: Consumer<(u16, f32)>,
    shared: Arc<Shared>,
    /// The device's rate.
    rate: u32,
    /// Frames to keep in the ring, and the frames of a batch.
    lead: usize,
    batch: usize,
    /// Samples a frame: 2, or 4 for a stream with rears.
    width: usize,
    /// A batch, interleaved.
    scratch: Vec<f32>,
    /// Frames rendered.
    rendered: u64,
    ended: bool,
    /// Until it is ready: when it begins all the same.
    waits: Option<Instant>,
    /// Set once the ring holds the lead.
    primed: Arc<AtomicBool>,
}

impl Entry {
    /// Frames in the ring.
    fn queued(&self) -> usize {
        (self.ring.buffer().capacity() - self.ring.slots()) / self.width
    }

    /// Whether it wants a batch: it is ready, and a batch would keep it within its lead.
    fn wants(&self) -> bool {
        !self.ended && self.waits.is_none() && self.queued() + self.batch <= self.lead
    }

    /// Renders a batch into the ring: its controls first, its mark kept.
    fn render(&mut self) {
        while let Ok((control, value)) = self.controls.pop() {
            self.stream.set(control, value);
        }
        {
            let mut marks = (self.shared.marks.lock()).unwrap_or_else(PoisonError::into_inner);
            if marks
                .back()
                .is_none_or(|&(frame, _)| frame != self.rendered)
            {
                if marks.len() >= self.shared.keep {
                    marks.pop_front();
                }
                marks.push_back((self.rendered, self.stream.mark()));
            }
        }
        self.scratch.fill(0.0);
        let more = self.stream.render(&mut self.scratch);
        if let Ok(chunk) = self.ring.write_chunk_uninit(self.scratch.len()) {
            chunk.fill_from_iter(self.scratch.iter().copied());
        }
        self.rendered += self.batch as u64;
        if !more {
            self.ended = true;
            self.shared.end.store(self.rendered, Ordering::Release);
        }
    }

    /// Says that the ring is primed, once it is.
    fn tell(&self) {
        if self.waits.is_none() && !self.wants() {
            self.primed.store(true, Ordering::Release);
        }
    }
}

/// What the set-up thread sends the render thread.
enum ToAhead {
    Add(Box<Entry>),
}

/// Whether a stream may be handed over.
#[derive(Debug)]
pub struct Primed {
    done: Arc<AtomicBool>,
    until: Instant,
}

impl Primed {
    /// Its ring holds its lead, or it has had its time ([`READY_WAIT`] and [`PRIME_WAIT`]).
    pub fn there(&self) -> bool {
        self.done.load(Ordering::Acquire) || self.until <= Instant::now()
    }

    fn wait(&self) {
        while !self.there() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// The render thread's handle, on the set-up thread: see the module's documentation.
pub struct Ahead {
    to: Option<Sender<ToAhead>>,
    thread: Option<JoinHandle<()>>,
    dry: Arc<Dry>,
    /// [`READY_WAIT`], but for the tests.
    ready_wait: Duration,
}

impl std::fmt::Debug for Ahead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ahead")
            .field("dry", &self.dry)
            .finish_non_exhaustive()
    }
}

impl Ahead {
    /// The render thread started, its priority raised ([`priority::raise`]); `None` if the
    /// system starts none.
    pub fn start() -> Option<Ahead> {
        Ahead::start_with(priority::raise)
    }

    /// [`Ahead::start`], the thread calling `start` first instead (the measurements' classes).
    pub fn start_with(start: fn()) -> Option<Ahead> {
        let (to, inbox) = mpsc::channel();
        let dry = Arc::<Dry>::default();
        let counted = Arc::clone(&dry);
        let thread = std::thread::Builder::new()
            .name("audio-ahead".into())
            .spawn(move || {
                start();
                run(&inbox, &counted);
            })
            .ok()?;
        Some(Ahead {
            to: Some(to),
            thread: Some(thread),
            dry,
            ready_wait: READY_WAIT,
        })
    }

    /// [`Ahead::begin`], waiting here until it is primed. A render thread gone gives `stream` back.
    pub fn wrap(&mut self, stream: Streamed, rate: u32, lead: f32) -> Streamed {
        match self.begin(stream, rate, lead) {
            Ok((reader, primed)) => {
                primed.wait();
                Box::new(reader)
            }
            Err(stream) => stream,
        }
    }

    /// `stream`, at `rate` Hz, rendered `lead` seconds ahead (held within the mixer's largest piece
    /// and a batch, and [`LEAD_MAX`]): the reader the mixer takes in its place, and whether its ring is
    /// primed. `Err` gives the stream back when the render thread is gone: the set-up thread then makes
    /// one for the audio thread instead (a stream made for a band of threads waits for them, which the
    /// audio thread never does).
    pub fn begin(
        &mut self,
        stream: Streamed,
        rate: u32,
        lead: f32,
    ) -> Result<(Reader, Primed), Streamed> {
        let Some(to) = &self.to else {
            return Err(stream);
        };
        let batch = (rate / BATCHES).max(BATCH_LEAST as u32) as usize;
        let lead = f64::from(lead.clamp(0.0, LEAD_MAX)) * f64::from(rate);
        let lead = (lead.ceil() as usize).max(BLOCK + batch);
        let width = if stream.rears() { 4 } else { 2 };
        let (ring, read) = RingBuffer::new(width * (lead + batch));
        let (controls, taken) = RingBuffer::new(CONTROLS);
        let keep = lead.div_ceil(batch) + 2;
        let mut marks = VecDeque::with_capacity(keep);
        marks.push_back((0, stream.mark()));
        let shared = Arc::new(Shared {
            marks: Mutex::new(marks),
            keep,
            end: AtomicU64::new(OPEN),
        });
        let primed = Arc::new(AtomicBool::new(false));
        let entry = Entry {
            stream,
            ring,
            rate,
            controls: taken,
            shared: Arc::clone(&shared),
            lead,
            batch,
            width,
            scratch: vec![0.0; width * batch],
            rendered: 0,
            ended: false,
            waits: Some(Instant::now() + self.ready_wait),
            primed: Arc::clone(&primed),
        };
        if let Err(mpsc::SendError(ToAhead::Add(entry))) = to.send(ToAhead::Add(Box::new(entry))) {
            return Err(entry.stream);
        }
        let primed = Primed {
            done: primed,
            until: Instant::now() + self.ready_wait + PRIME_WAIT,
        };
        let reader = Reader {
            ring: read,
            controls,
            shared,
            dry: Arc::clone(&self.dry),
            width,
            heard: 0,
        };
        Ok((reader, primed))
    }

    /// How many streams began before they were ready, so far.
    pub fn hurried(&self) -> u64 {
        self.dry.hurried.load(Ordering::Relaxed)
    }

    /// The blocks of silence played for rings that ran dry, and their frames, so far.
    pub fn dry(&self) -> (u64, u64) {
        (
            self.dry.blocks.load(Ordering::Relaxed),
            self.dry.frames.load(Ordering::Relaxed),
        )
    }
}

impl Drop for Ahead {
    fn drop(&mut self) {
        drop(self.to.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The render thread: until the set-up thread's end of the channel is gone.
fn run(inbox: &Receiver<ToAhead>, counted: &Dry) {
    let mut entries: Vec<Box<Entry>> = Vec::new();
    let mut nap = Duration::ZERO;
    loop {
        let first = if nap.is_zero() {
            inbox.try_recv().map_err(|e| match e {
                TryRecvError::Empty => RecvTimeoutError::Timeout,
                TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
            })
        } else {
            inbox.recv_timeout(nap)
        };
        let mut message = match first {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        while let Some(ToAhead::Add(mut entry)) = message.take() {
            // At once, so that one with no work to do waits for no other.
            if entry.stream.ready(entry.lead, false) {
                entry.waits = None;
            }
            entries.push(entry);
            message = inbox.try_recv().ok();
        }
        // A stream whose reader is gone is dropped here.
        entries.retain(|entry| !entry.ring.is_abandoned());
        for entry in &mut entries {
            if entry.waits.is_some_and(|until| until <= Instant::now()) {
                entry.waits = None;
                if !entry.stream.ready(entry.lead, false) {
                    entry.stream.ready(entry.lead, true);
                    counted.hurried.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        // The stream least ahead of its lead, a batch; and when none wants one, some work on the
        // first that is not ready, or else on what is late in one that plays.
        let next = (entries.iter_mut())
            .filter(|entry| entry.wants())
            .min_by_key(|entry| entry.queued());
        nap = match next {
            Some(entry) => {
                entry.render();
                entry.tell();
                Duration::ZERO
            }
            None => {
                for entry in &mut entries {
                    entry.tell();
                }
                if let Some(entry) = entries.iter_mut().find(|entry| entry.waits.is_some()) {
                    if entry.stream.ready(entry.lead, false) {
                        entry.waits = None;
                    }
                    nap = Duration::ZERO;
                    continue;
                }
                let mut playing = entries.iter_mut().filter(|entry| !entry.ended);
                if playing.any(|entry| entry.stream.late_work()) {
                    nap = Duration::ZERO;
                    continue;
                }
                // Till the first to want a batch again: at least a millisecond, at most 5.
                let soonest = (entries.iter())
                    .filter(|entry| !entry.ended)
                    .map(|entry| {
                        // The reader may have taken frames since: then at once.
                        let frames = (entry.queued() + entry.batch).saturating_sub(entry.lead);
                        frames as f64 / f64::from(entry.rate)
                    })
                    .fold(f64::INFINITY, f64::min);
                Duration::from_secs_f64(soonest.min(1.0))
                    .clamp(Duration::from_millis(1), Duration::from_millis(5))
            }
        };
    }
}

/// A stream as the mixer holds it on the desktop when it is rendered ahead: it reads the
/// render thread's ring. On the audio thread it waits for nothing, locks nothing, and
/// allocates and frees nothing.
pub struct Reader {
    ring: Consumer<f32>,
    controls: Producer<(u16, f32)>,
    shared: Arc<Shared>,
    dry: Arc<Dry>,
    /// Samples a frame: the stream's, 2 or 4.
    width: usize,
    /// Frames read.
    heard: u64,
}

impl std::fmt::Debug for Reader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader")
            .field("heard", &self.heard)
            .finish_non_exhaustive()
    }
}

impl Stream for Reader {
    fn rears(&self) -> bool {
        self.width == 4
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        let frames = out.len() / self.width;
        let mut end = self.shared.end.load(Ordering::Acquire);
        let mut have = self.ring.slots() / self.width;
        if have < frames && end == OPEN {
            // It may have ended just now: then the frames up to its end are all there.
            end = self.shared.end.load(Ordering::Acquire);
            have = self.ring.slots() / self.width;
        }
        let take = if have >= frames {
            frames
        } else if end != OPEN {
            have
        } else {
            out.fill(0.0);
            self.dry.blocks.fetch_add(1, Ordering::Relaxed);
            self.dry.frames.fetch_add(frames as u64, Ordering::Relaxed);
            return true;
        };
        if let Ok(chunk) = self.ring.read_chunk(self.width * take) {
            let (first, second) = chunk.as_slices();
            out[..first.len()].copy_from_slice(first);
            out[first.len()..first.len() + second.len()].copy_from_slice(second);
            chunk.commit_all();
        }
        out[self.width * take..].fill(0.0);
        self.heard += take as u64;
        end == OPEN || self.heard < end
    }

    fn set(&mut self, control: u16, value: f32) {
        let _ = self.controls.push((control, value));
    }

    fn mark(&self) -> Mark {
        let marks = (self.shared.marks.lock()).unwrap_or_else(PoisonError::into_inner);
        let heard = marks.iter().rev().find(|(frame, _)| *frame <= self.heard);
        heard
            .or(marks.front())
            .map_or(Mark([0, 0]), |&(_, mark)| mark)
    }
}

#[cfg(test)]
#[path = "ahead_tests.rs"]
mod tests;
