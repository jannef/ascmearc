//! A stream's ring: what is rendered ahead goes in at the [`Writer`], and the mixer holds the
//! [`Reader`] in the stream's place, on the audio thread, where it waits for nothing, locks
//! nothing, and allocates and frees nothing. On the desktop the writer is the render thread's
//! (`ahead.rs`); on the web both ends are the worklet's, and the worker's batches come as messages.
//!
//! - **A ring that runs dry** is a block of silence for that stream, nothing taken from the ring, so
//!   the music goes on from where it was; each such block and its frames are counted ([`Dry`]).
//! - **Its end**: once the stream says it has no more, the frames up to it are read and the reader
//!   says so too, as the stream would have.
//! - **Its mark** is where the audio has got to, not the render: the mark of the batch the last frame
//!   heard was in (each batch's is kept while it is in the ring), so a resume after a device change
//!   begins at most a batch earlier than it was heard.

use ascmearc_engine::{Mark, Stream};
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Controls waiting for the writer: more in one lead are dropped.
const CONTROLS: usize = 64;

/// The end of a stream that has not ended.
const OPEN: u64 = u64::MAX;

/// What the two ends share: the marks of the batches in the ring, and the stream's end.
#[derive(Debug)]
struct Shared {
    /// `(frame, mark)` of each batch written, oldest first, at most `keep`.
    marks: Mutex<VecDeque<(u64, Mark)>>,
    keep: usize,
    /// The frames the stream had once it said it has no more; [`OPEN`] until then.
    end: AtomicU64,
}

/// What ran dry, counted over every ring it is given to.
#[derive(Debug, Default)]
pub struct Dry {
    blocks: AtomicU64,
    frames: AtomicU64,
}

impl Dry {
    /// The blocks of silence played for rings that ran dry, and their frames, so far.
    pub fn so_far(&self) -> (u64, u64) {
        (
            self.blocks.load(Ordering::Relaxed),
            self.frames.load(Ordering::Relaxed),
        )
    }
}

/// The end the stream's batches go in at.
#[derive(Debug)]
pub struct Writer {
    ring: Producer<f32>,
    controls: Consumer<(u16, f32)>,
    shared: Arc<Shared>,
    width: usize,
    /// Frames written.
    written: u64,
}

impl Writer {
    /// Frames in the ring.
    pub fn queued(&self) -> usize {
        (self.ring.buffer().capacity() - self.ring.slots()) / self.width
    }

    /// Frames read out of it.
    pub fn heard(&self) -> u64 {
        self.written - self.queued() as u64
    }

    /// Whether its reader is gone.
    pub fn abandoned(&self) -> bool {
        self.ring.is_abandoned()
    }

    /// A control set at the reader and not taken yet.
    pub fn control(&mut self) -> Option<(u16, f32)> {
        self.controls.pop().ok()
    }

    /// Where the stream stands before the next batch.
    pub fn mark(&mut self, mark: Mark) {
        let mut marks = (self.shared.marks.lock()).unwrap_or_else(PoisonError::into_inner);
        if marks.back().is_none_or(|&(frame, _)| frame != self.written) {
            if marks.len() >= self.shared.keep {
                marks.pop_front();
            }
            marks.push_back((self.written, mark));
        }
    }

    /// The next batch, and whether there is more to come. `false`: it had no room, and is lost.
    pub fn write(&mut self, samples: &[f32], more: bool) -> bool {
        let Ok(chunk) = self.ring.write_chunk_uninit(samples.len()) else {
            return false;
        };
        chunk.fill_from_iter(samples.iter().copied());
        self.written += (samples.len() / self.width) as u64;
        if !more {
            self.shared.end.store(self.written, Ordering::Release);
        }
        true
    }
}

/// A stream as the mixer holds it when it is rendered ahead.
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

/// A ring of `lead` frames and a `batch`, of `width` samples each, its dry blocks counted in `dry`.
pub fn ring(lead: usize, batch: usize, width: usize, dry: Arc<Dry>) -> (Writer, Reader) {
    let (ring, read) = RingBuffer::new(width * (lead + batch));
    let (controls, taken) = RingBuffer::new(CONTROLS);
    let keep = lead.div_ceil(batch) + 2;
    let shared = Arc::new(Shared {
        marks: Mutex::new(VecDeque::with_capacity(keep)),
        keep,
        end: AtomicU64::new(OPEN),
    });
    let writer = Writer {
        ring,
        controls: taken,
        shared: Arc::clone(&shared),
        width,
        written: 0,
    };
    let reader = Reader {
        ring: read,
        controls,
        shared,
        dry,
        width,
        heard: 0,
    };
    (writer, reader)
}

impl std::fmt::Debug for Reader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader")
            .field("heard", &self.heard)
            .finish_non_exhaustive()
    }
}

impl Reader {
    /// Frames in the ring.
    pub fn queued(&self) -> usize {
        self.ring.slots() / self.width
    }
}

impl Stream for Reader {
    fn rears(&self) -> bool {
        self.width == 4
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        let frames = out.len() / self.width;
        let mut end = self.shared.end.load(Ordering::Acquire);
        let mut have = self.queued();
        if have < frames && end == OPEN {
            // It may have ended just now: then the frames up to its end are all there.
            end = self.shared.end.load(Ordering::Acquire);
            have = self.queued();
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
