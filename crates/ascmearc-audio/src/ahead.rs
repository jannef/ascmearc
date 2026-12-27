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
//! - **Whose turn it is** on the render thread is `turns.rs`, and the ring `ring.rs`: both the web's too.
//! - **A stream is primed before it is handed over**: whoever has it from [`Ahead::begin`] keeps it
//!   until its ring holds the lead ([`Primed`]), and does other work meanwhile.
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
pub use super::ring::Reader;
use super::ring::{Dry, Writer, ring};
pub use super::turns::READY_WAIT;
use super::turns::{Fill, Short, Sink, turn};
use ascmearc_engine::Stream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The longest lead: what a ring may hold.
pub const LEAD_MAX: f32 = 0.5;

/// The longest a stream waits for its ring to be primed before it is handed over anyway.
pub const PRIME_WAIT: Duration = Duration::from_secs(1);

/// Batches a second: a batch is 5 ms of frames (at least [`BATCH_LEAST`]).
const BATCHES: u32 = 200;

/// The fewest frames in a batch.
const BATCH_LEAST: usize = 64;

/// The render thread's end of a stream.
struct Road {
    ring: Writer,
    /// The device's rate.
    rate: u32,
    /// Set once the ring holds the lead.
    primed: Arc<AtomicBool>,
}

impl Sink for Road {
    fn queued(&self) -> usize {
        self.ring.queued()
    }

    fn before(&mut self, stream: &mut impl Stream) {
        while let Some((control, value)) = self.ring.control() {
            stream.set(control, value);
        }
        self.ring.mark(stream.mark());
    }

    fn write(&mut self, samples: &[f32], more: bool) {
        self.ring.write(samples, more);
    }
}

/// A stream on its way to the render thread, and on it.
struct Entry {
    stream: Streamed,
    road: Road,
    lead: usize,
    batch: usize,
    /// When it begins, ready or not.
    until: Duration,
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
    to: Option<Sender<Entry>>,
    thread: Option<JoinHandle<()>>,
    dry: Arc<Dry>,
    /// Streams that began before they were ready.
    hurried: Arc<AtomicU64>,
    /// The streams' lines for the log.
    news: Receiver<String>,
    /// What the render thread's times count from.
    since: Instant,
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
        let (hurried, since) = (Arc::<AtomicU64>::default(), Instant::now());
        let counted = Arc::clone(&hurried);
        let (told, news) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("audio-ahead".into())
            .spawn(move || {
                start();
                run(&inbox, since, (&counted, &told));
            })
            .ok()?;
        Some(Ahead {
            to: Some(to),
            thread: Some(thread),
            dry: Arc::default(),
            hurried,
            news,
            since,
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
        let (mut ring, reader) = ring(lead, batch, width, Arc::clone(&self.dry));
        ring.mark(stream.mark());
        let done = Arc::new(AtomicBool::new(false));
        let entry = Entry {
            stream,
            road: Road {
                ring,
                rate,
                primed: Arc::clone(&done),
            },
            lead,
            batch,
            until: self.since.elapsed() + self.ready_wait,
        };
        if let Err(mpsc::SendError(entry)) = to.send(entry) {
            return Err(entry.stream);
        }
        let primed = Primed {
            done,
            until: Instant::now() + self.ready_wait + PRIME_WAIT,
        };
        Ok((reader, primed))
    }

    /// How many streams began before they were ready, so far.
    pub fn hurried(&self) -> u64 {
        self.hurried.load(Ordering::Relaxed)
    }

    /// The streams' lines for the log since the last call ([`Stream::news`]).
    pub fn news(&self) -> impl Iterator<Item = String> + '_ {
        self.news.try_iter()
    }

    /// The blocks of silence played for rings that ran dry, and their frames, so far.
    pub fn dry(&self) -> (u64, u64) {
        self.dry.so_far()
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
fn run(inbox: &Receiver<Entry>, since: Instant, (counted, told): (&AtomicU64, &Sender<String>)) {
    let mut fills: Vec<Fill<Streamed, Road>> = Vec::new();
    let mut nap = Duration::ZERO;
    let mut short = Short::default();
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
        while let Some(entry) = message.take() {
            let depth = (entry.lead, entry.batch);
            fills.push(Fill::new(entry.stream, entry.road, depth, entry.until));
            message = inbox.try_recv().ok();
        }
        // A stream whose reader is gone is dropped here.
        fills.retain(|fill| !fill.sink.ring.abandoned());
        let worked = turn(&mut fills, since.elapsed(), &mut short);
        counted.store(short.hurried, Ordering::Relaxed);
        for line in short.news.drain(..) {
            // The handle may be gone already.
            let _ = told.send(line);
        }
        for fill in fills.iter().filter(|fill| fill.primed()) {
            fill.sink.primed.store(true, Ordering::Release);
        }
        nap = if worked {
            Duration::ZERO
        } else {
            // Till the first to want a batch again (at once, if frames were read since): at least a
            // millisecond, at most 5.
            let spare = |fill: &Fill<_, Road>| {
                (fill.spare()).map(|frames| frames as f64 / f64::from(fill.sink.rate))
            };
            let soonest = fills.iter().filter_map(spare).fold(1.0, f64::min);
            Duration::from_secs_f64(soonest)
                .clamp(Duration::from_millis(1), Duration::from_millis(5))
        };
    }
}

#[cfg(test)]
#[path = "ahead_tests.rs"]
mod tests;
