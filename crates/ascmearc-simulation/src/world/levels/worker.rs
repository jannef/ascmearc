//! The worker (`docs/design/continuous-world.md` §3.2, §8.3, §13 O10c): natively, a thread of
//! its own that makes the surface's squares' **terrain** ahead of the action that commits them
//! (`surface.rs`), so that action only draws the contents and stamps the square. Like the cache
//! (`chunk_cache.rs`), it is **not state**: never saved or hashed, and a world cloned or loaded
//! starts with a worker of its own, idle.
//!
//! A square's terrain is a pure function of the campaign, the run's seed, and the square
//! ([`Lay::terrain`], the run's lay handed to the thread as it starts); its contents are drawn in
//! the turn, from the run as it stands ([`crate::mapgen::contents`]), and the worker never makes them. So the action that
//! commits a square takes the terrain the worker made, waits for the one it is making, or makes
//! it itself, and the state is the same whichever it does: the worker's timing changes how long
//! an action takes, never what it does. It reads no clock and does no I/O.
//!
//! **The web** has no threads (`wasm32-unknown-unknown`): there the thread is compiled out, the
//! worker is never started, and the action makes the terrain itself (§8.3: "On the web, one
//! thread").

use crate::chunk::Chunk;
use crate::content::Content;
use crate::mapgen::{Lay, Terrain};
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Condvar, Mutex, MutexGuard},
};

/// A square's terrain: the campaign, the run's seed, and the square's level id.
pub(in crate::world) type Key = (String, u64, String);

/// Where the worker was last asked from: the level, its anchor, the moves of the anchor it was
/// asked ahead for (`surface.rs`), and the count of its chunks made; on the map, the player's
/// square and the next one (`walk_map.rs`).
type From = (String, Chunk, Vec<Chunk>, usize);

/// The worker (module docs).
#[derive(Default)]
pub(in crate::world) struct Worker {
    /// The thread, once it is started.
    #[cfg(not(target_arch = "wasm32"))]
    thread: Option<Thread>,
    /// Whether it is off: never started, every terrain made in the action (tests).
    off: bool,
    /// What it was last asked for, first first.
    asked: Vec<Key>,
    /// Where it was last asked from ([`Worker::moved`]).
    from: Option<From>,
    /// How many terrains the commits took from it (tests).
    #[cfg(test)]
    took: usize,
}

/// The thread's side as the world holds it: dropped with the world, it ends the thread.
#[cfg(not(target_arch = "wasm32"))]
struct Thread(Arc<Shared>);

/// What the thread and the turn share.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Shared {
    jobs: Mutex<Jobs>,
    /// Wakes the thread when there is work, and the turn when a square is made.
    wake: Condvar,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Jobs {
    /// The squares to make, first first.
    waiting: VecDeque<Key>,
    /// The square being made.
    making: Option<Key>,
    /// The squares made, not yet taken (`None`: its making failed or panicked; the action makes
    /// it itself, and fails as it would have).
    made: BTreeMap<Key, Option<Terrain>>,
    /// The world is gone: the thread ends.
    closed: bool,
}

impl Clone for Worker {
    /// A worker of its own, idle (module docs).
    fn clone(&self) -> Self {
        Self {
            off: self.off,
            ..Self::default()
        }
    }
}

impl std::fmt::Debug for Worker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Worker")
            .field("asked", &self.asked)
            .finish()
    }
}

impl Worker {
    /// A worker that is never started: every terrain made in the action (tests).
    #[cfg(test)]
    pub(in crate::world) fn off() -> Self {
        Self {
            off: true,
            ..Self::default()
        }
    }

    /// Whether `from` is not where the worker was last asked from (then it is now): from the
    /// same place, what it would be asked for is what it was (`surface.rs`).
    pub(in crate::world) fn moved(
        &mut self,
        (id, a, moves, made): (&str, Chunk, &[Chunk], usize),
    ) -> bool {
        let same = (self.from.as_ref())
            .is_some_and(|f| f.0 == id && (f.1, f.3) == (a, made) && f.2 == moves);
        if !same {
            self.from = Some((id.to_owned(), a, moves.to_vec(), made));
        }
        !same
    }

    /// Asks for `wanted`, first first, in place of what was asked before: a square made and
    /// still wanted is kept, one no longer wanted is dropped, and the thread starts on the first
    /// still to make. Started on the first ask, making with `content` and the run's `lay`; on
    /// the web, or when off, nothing.
    pub(in crate::world) fn ask(
        &mut self,
        (content, lay): (&Arc<Content>, &Arc<Lay>),
        wanted: Vec<Key>,
    ) {
        if wanted == self.asked || self.off {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if wanted.is_empty() && self.thread.is_none() {
                return;
            }
            let shared = &(self.thread)
                .get_or_insert_with(|| start(content.clone(), lay.clone()))
                .0;
            let mut jobs = lock(shared);
            jobs.made.retain(|key, _| wanted.contains(key));
            let to_make = (wanted.iter())
                .filter(|key| !jobs.made.contains_key(*key) && jobs.making.as_ref() != Some(*key));
            jobs.waiting = to_make.cloned().collect();
            shared.wake.notify_all();
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (content, lay);
        self.asked = wanted;
    }

    /// Whether the terrain of `key` is made, or being made.
    pub(in crate::world) fn has(&self, key: &Key) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(Thread(shared)) = &self.thread {
            let jobs = lock(shared);
            return jobs.made.contains_key(key) || jobs.making.as_ref() == Some(key);
        }
        let _ = key;
        false
    }

    /// The terrain of `key`, if the worker made it or is making it (then waited for); `None`
    /// when the action is to make it itself (it was never asked for, or is not yet started:
    /// then it is no longer asked for).
    pub(in crate::world) fn take(&mut self, key: &Key) -> Option<Terrain> {
        self.asked.retain(|k| k != key);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let shared = &self.thread.as_ref()?.0;
            let mut jobs = lock(shared);
            loop {
                if let Some(made) = jobs.made.remove(key) {
                    #[cfg(test)]
                    {
                        self.took += usize::from(made.is_some());
                    }
                    return made;
                }
                if jobs.making.as_ref() != Some(key) {
                    jobs.waiting.retain(|k| k != key);
                    return None;
                }
                jobs = shared.wake.wait(jobs).unwrap_or_else(|e| e.into_inner());
            }
        }
        #[cfg(target_arch = "wasm32")]
        None
    }

    /// Waits until the worker has made all it was asked for (tests: so the commits take its
    /// terrain whatever the machine's speed).
    #[cfg(test)]
    pub(in crate::world) fn finish(&self) {
        let Some(Thread(shared)) = &self.thread else {
            return;
        };
        let mut jobs = lock(shared);
        while !jobs.closed && (!jobs.waiting.is_empty() || jobs.making.is_some()) {
            jobs = shared.wake.wait(jobs).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// How many terrains the commits took from it (tests).
    #[cfg(test)]
    pub(in crate::world) fn took(&self) -> usize {
        self.took
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Thread {
    fn drop(&mut self) {
        lock(&self.0).closed = true;
        self.0.wake.notify_all();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn lock(shared: &Shared) -> MutexGuard<'_, Jobs> {
    shared.jobs.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts the thread, making with `content` and the run's `lay`.
#[cfg(not(target_arch = "wasm32"))]
fn start(content: Arc<Content>, lay: Arc<Lay>) -> Thread {
    let shared = Arc::new(Shared::default());
    let theirs = shared.clone();
    let spawned = std::thread::Builder::new()
        .name("squares".into())
        .spawn(move || work(&theirs, (&content, &lay)));
    if spawned.is_err() {
        // No thread to be had: nothing is ever made ahead, and every action makes its own.
        lock(&shared).closed = true;
    }
    Thread(shared)
}

/// The thread: makes each square waiting, first first, until the world is gone.
#[cfg(not(target_arch = "wasm32"))]
fn work(shared: &Shared, (content, lay): (&Content, &Lay)) {
    loop {
        let key = {
            let mut jobs = lock(shared);
            loop {
                if jobs.closed {
                    return;
                }
                if let Some(key) = jobs.waiting.pop_front() {
                    jobs.making = Some(key.clone());
                    break key;
                }
                jobs = shared.wake.wait(jobs).unwrap_or_else(|e| e.into_inner());
            }
        };
        let (campaign, seed, id) = &key;
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lay.terrain(content, (campaign, *seed), id).ok()
        }));
        let mut jobs = lock(shared);
        jobs.making = None;
        jobs.made.insert(key, made.ok().flatten());
        shared.wake.notify_all();
    }
}

impl crate::world::World {
    /// Turns the worker off: every terrain is made in the action (tests).
    #[cfg(test)]
    pub(crate) fn drop_worker(&mut self) {
        self.worker = Worker::off();
    }

    /// Waits until the worker has made all it was asked for (tests).
    #[cfg(test)]
    pub(crate) fn worker_finish(&self) {
        self.worker.finish();
    }

    /// How many terrains the commits took from the worker (tests).
    #[cfg(test)]
    pub(crate) fn worker_took(&self) -> usize {
        self.worker.took()
    }

    /// What the worker is asked for now, first first (tests).
    #[cfg(test)]
    pub(in crate::world) fn worker_asked(&self) -> Vec<Key> {
        self.worker.asked.clone()
    }
}
