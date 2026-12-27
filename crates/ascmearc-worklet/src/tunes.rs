//! The worklet's music: a ring for each stream, which the worker renders ahead ([`crate::streams`])
//! and sends a batch at a time, and the readers of them that the mixer's stream slots play
//! (`ascmearc_audio::ring`, the desktop's own). Nothing is rendered here.
//!
//! - **A ring is made in the message handler, never in `process()`** ([`Tunes::begin`]), and dropped
//!   in one: a reader the mixer hands back in `process()` is only laid aside ([`Tunes::left`]).
//! - **The room is counted, not tried.** The worklet's memory is fixed and an allocation that fails is
//!   a trap, so there is room for [`RINGS`] rings, and one more is refused: the worker hears of it,
//!   and that stream is silence and a line in the log.
//! - **What was heard is told a batch at a time** ([`Tunes::heard`]): that is what the worker renders by.

use ascmearc_audio::ring::{Dry, Reader, Writer, ring};
use std::sync::Arc;

/// Seconds of each stream rendered ahead of what is heard. The worker works in bursts (an effect, a
/// long breath of a singer), and a page has no thread that may starve without silence; what this
/// delays is only what is in the notes, for levels, fades, and stops are the mixer's.
pub const LEAD: f64 = 1.0;

/// Batches a second: a message for each, and the longest the worker's messages wait for one to be made.
const BATCHES: u32 = 50;

/// The most rings at once: a slot's two places and a third that gets ready, in four slots.
pub const RINGS: usize = 12;

/// Frames a ring keeps ahead at `rate`, and the frames of a batch.
pub fn depth(rate: u32) -> (usize, usize) {
    let batch = rate.div_ceil(BATCHES) as usize;
    ((LEAD * f64::from(rate)) as usize, batch)
}

/// The samples of the largest batch at `rate`, of a stream with rears.
pub fn batch_samples(rate: u32) -> usize {
    4 * depth(rate).1
}

/// The bytes of every ring at `rate`, each with rears, and the allocator's own books.
pub fn room(rate: u32) -> usize {
    let (lead, batch) = depth(rate);
    RINGS * (4 * (lead + batch) * size_of::<f32>() + (64 << 10))
}

/// A stream's ring.
#[derive(Debug)]
struct Road {
    tune: u32,
    writer: Writer,
    /// Its reader, until a `Play` takes it.
    reader: Option<Reader>,
    /// Frames the worker knows were heard.
    told: u64,
}

/// The worklet's rings.
#[derive(Debug)]
pub struct Tunes {
    rate: u32,
    roads: Vec<Road>,
    /// Readers the mixer handed back, to be dropped in a handler.
    left: Vec<Reader>,
    dry: Arc<Dry>,
    /// Where the script puts a batch.
    inbox: Box<[f32]>,
}

impl Tunes {
    pub fn new(rate: u32) -> Tunes {
        Tunes {
            rate,
            roads: Vec::with_capacity(RINGS),
            left: Vec::with_capacity(RINGS),
            dry: Arc::default(),
            inbox: vec![0.0; batch_samples(rate)].into_boxed_slice(),
        }
    }

    /// Where the script writes a batch.
    pub fn inbox(&mut self) -> &mut [f32] {
        &mut self.inbox
    }

    /// Rings held.
    pub fn rings(&self) -> usize {
        self.roads.len()
    }

    /// The blocks of silence played for rings that ran dry, and their frames, so far.
    pub fn dry(&self) -> (u64, u64) {
        self.dry.so_far()
    }

    /// The stream `tune` begins, with rears or without. `false`: there is no room for it.
    pub fn begin(&mut self, tune: u32, rears: bool) -> bool {
        self.sweep();
        if self.roads.len() >= RINGS {
            return false;
        }
        let ((lead, batch), width) = (depth(self.rate), if rears { 4 } else { 2 });
        let (writer, reader) = ring(lead, batch, width, Arc::clone(&self.dry));
        self.roads.push(Road {
            tune,
            writer,
            reader: Some(reader),
            told: 0,
        });
        true
    }

    /// The first `count` samples of the inbox, `tune`'s next batch, and whether there is more to come.
    pub fn write(&mut self, tune: u32, count: usize, more: bool) -> bool {
        self.sweep();
        let samples = &self.inbox[..count.min(self.inbox.len())];
        (self.roads.iter_mut())
            .find(|road| road.tune == tune)
            .is_some_and(|road| road.writer.write(samples, more))
    }

    /// The reader of `tune`, for a `Play`.
    pub fn take(&mut self, tune: u32) -> Option<Reader> {
        let mut roads = self.roads.iter_mut();
        roads.find(|road| road.tune == tune)?.reader.take()
    }

    /// `tune` is not played after all.
    pub fn forget(&mut self, tune: u32) {
        self.roads
            .retain(|road| road.tune != tune || road.reader.is_none());
    }

    /// A reader the mixer handed back in `process()`. `Err` with it when there is no place, which the
    /// count of rings rules out.
    pub fn left(&mut self, reader: Reader) -> Result<(), Reader> {
        if self.left.len() == self.left.capacity() {
            return Err(reader);
        }
        self.left.push(reader);
        Ok(())
    }

    /// Tells of each batch heard since the last call, by its stream, for as long as `tell` takes it.
    pub fn heard(&mut self, mut tell: impl FnMut(u32) -> bool) {
        let batch = depth(self.rate).1 as u64;
        for road in &mut self.roads {
            while road.writer.heard() >= road.told + batch && tell(road.tune) {
                road.told += batch;
            }
        }
    }

    /// The readers handed back and the rings they read, dropped.
    fn sweep(&mut self) {
        self.left.clear();
        self.roads.retain(|road| !road.writer.abandoned());
    }
}
