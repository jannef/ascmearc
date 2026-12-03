//! The desktop's crew of threads (docs/dev/music.md "Rendered ahead"): a stream's voices
//! rendered on `threads` threads, the caller's and `threads − 1` helpers of the band's own,
//! **each helper a fixed group of the player's places** (group `k` is helper `k`'s; the first,
//! the caller's). The player sums the groups' samples in the voices' order, so the bits are a
//! single thread's whatever the count (`ascmearc_synth::crew`).
//!
//! - **Only off the audio thread**: a span sends each group that holds a voice to its helper
//!   over a channel and waits for it to come back, so a band is for a stream rendered ahead
//!   (the engine's `audio/ahead.rs`), never for one the audio thread renders. The web has no
//!   band: its worklet renders in turn ([`InTurn`](ascmearc_synth::InTurn)).
//! - **Shared**: a band is a handle, cloned into every stream made with it; the streams are
//!   rendered by one thread at a time (a lock no audio thread takes), so the helpers are a
//!   fixed number however many streams sound.
//! - **The OS schedules the helpers.** A helper that cannot be started leaves the band smaller:
//!   one with none renders everything on the caller's thread. A helper's group whose render
//!   panicked comes back as it is, so the caller never waits for ever.
//! - The helpers end when the last handle goes; that handle's drop waits for them.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SendError, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ascmearc_synth::{Crew, Group, Job};

use crate::timed::TimedScore;

/// How long a thread of the band spins for its next message before it sleeps.
const SPIN: Duration = Duration::from_micros(50);

/// A group sent to its helper, with what it reads.
struct Work<B: AsRef<[u8]>> {
    index: usize,
    group: Box<Group>,
    tables: TimedScore<B>,
    job: Job,
}

/// A helper: its inbox, and its thread.
struct Helper<B: AsRef<[u8]>> {
    work: Option<SyncSender<Work<B>>>,
    thread: Option<JoinHandle<()>>,
}

/// The helpers, and the channel their groups come back on.
struct Helpers<B: AsRef<[u8]>> {
    helpers: Vec<Helper<B>>,
    back: Receiver<(usize, Box<Group>)>,
}

impl<B: AsRef<[u8]>> Drop for Helpers<B> {
    fn drop(&mut self) {
        for helper in &mut self.helpers {
            drop(helper.work.take());
        }
        for helper in &mut self.helpers {
            if let Some(thread) = helper.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

/// A crew of threads: see the module's documentation.
pub struct Band<B: AsRef<[u8]>> {
    helpers: Arc<Mutex<Helpers<B>>>,
    /// Set while the streams rest between two blocks: a helper then sleeps for its next
    /// message at once instead of spinning for it.
    resting: Arc<AtomicBool>,
    groups: usize,
}

impl<B: AsRef<[u8]>> Clone for Band<B> {
    fn clone(&self) -> Band<B> {
        Band {
            helpers: Arc::clone(&self.helpers),
            resting: Arc::clone(&self.resting),
            groups: self.groups,
        }
    }
}

impl<B: AsRef<[u8]>> fmt::Debug for Band<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Band")
            .field("groups", &self.groups)
            .finish_non_exhaustive()
    }
}

impl<B: AsRef<[u8]> + Clone + Send + 'static> Band<B> {
    /// A band of `threads` threads (at least 1): `threads − 1` helpers started, as many as the
    /// system starts.
    pub fn new(threads: usize) -> Band<B> {
        Band::with_start(threads, || {})
    }

    /// [`Band::new`], each helper calling `start` first (the host's priority for a render
    /// thread: the engine's `audio/priority.rs`).
    pub fn with_start(threads: usize, start: fn()) -> Band<B> {
        let (home, back) = sync_channel(threads);
        let resting = Arc::new(AtomicBool::new(true));
        let mut helpers = Vec::new();
        for k in 1..threads.max(1) {
            let (work, inbox) = sync_channel::<Work<B>>(1);
            let home = home.clone();
            let resting = Arc::clone(&resting);
            let started = std::thread::Builder::new()
                .name(format!("music-{k}"))
                .spawn(move || {
                    start();
                    help(&inbox, &home, &resting);
                });
            let Ok(thread) = started else {
                break;
            };
            helpers.push(Helper {
                work: Some(work),
                thread: Some(thread),
            });
        }
        Band {
            groups: helpers.len() + 1,
            helpers: Arc::new(Mutex::new(Helpers { helpers, back })),
            resting,
        }
    }

    /// The threads it renders on: the caller's and its helpers.
    pub fn threads(&self) -> usize {
        self.groups
    }

    /// A handle of the same band that renders on at most `threads` of its threads (at least
    /// the caller's): its streams' players have that many groups, and the other helpers sleep.
    pub fn limited(&self, threads: usize) -> Band<B> {
        Band {
            groups: threads.clamp(1, self.groups),
            ..self.clone()
        }
    }
}

/// The next message of `inbox`, `None` once it is closed: waited for spinning for [`SPIN`]
/// first, since the next span's groups come within a few microseconds while a stream renders,
/// and a thread put to sleep takes tens of them to wake; but not while `resting` (the block is
/// done, and the next is a millisecond or more off), when it sleeps at once.
fn take<T>(inbox: &Receiver<T>, resting: &AtomicBool) -> Option<T> {
    let start = Instant::now();
    loop {
        match inbox.try_recv() {
            Ok(message) => return Some(message),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty)
                if start.elapsed() < SPIN && !resting.load(Ordering::Relaxed) =>
            {
                std::hint::spin_loop();
            }
            Err(TryRecvError::Empty) => return inbox.recv().ok(),
        }
    }
}

/// A helper's life: each group it is sent, rendered and sent back, until its inbox closes.
fn help<B: AsRef<[u8]>>(
    inbox: &Receiver<Work<B>>,
    home: &SyncSender<(usize, Box<Group>)>,
    resting: &AtomicBool,
) {
    while let Some(work) = take(inbox, resting) {
        let Work {
            index,
            mut group,
            tables,
            job,
        } = work;
        let _ = catch_unwind(AssertUnwindSafe(|| group.render(&tables, &job)));
        drop(tables);
        if home.send((index, group)).is_err() {
            return;
        }
    }
}

impl<B: AsRef<[u8]> + Clone + Send + 'static> Crew<TimedScore<B>> for Band<B> {
    fn groups(&self) -> usize {
        self.groups
    }

    fn render(&mut self, tables: &TimedScore<B>, groups: &mut [Option<Box<Group>>], job: &Job) {
        let helpers = self.helpers.lock().unwrap_or_else(PoisonError::into_inner);
        self.resting.store(false, Ordering::Relaxed);
        let mut sent = 0;
        for (index, place) in groups.iter_mut().enumerate().skip(1) {
            let Some(inbox) = helpers.helpers.get(index - 1).and_then(|h| h.work.as_ref()) else {
                break;
            };
            if place.as_ref().is_none_or(|group| group.idle()) {
                continue;
            }
            let Some(group) = place.take() else {
                continue;
            };
            let work = Work {
                index,
                group,
                tables: tables.clone(),
                job: job.clone(),
            };
            match inbox.send(work) {
                Ok(()) => sent += 1,
                // Its helper is gone: the group is rendered here.
                Err(SendError(work)) => *place = Some(work.group),
            }
        }
        for group in groups.iter_mut().flatten() {
            group.render(tables, job);
        }
        for _ in 0..sent {
            let Some((index, group)) = take(&helpers.back, &AtomicBool::new(false)) else {
                break;
            };
            groups[index] = Some(group);
        }
    }

    fn rest(&mut self) {
        self.resting.store(true, Ordering::Relaxed);
    }
}
