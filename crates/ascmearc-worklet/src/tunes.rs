//! The worklet's music: a ring for each stream, which the worker renders ahead ([`crate::streams`])
//! and sends a batch at a time, and the readers of them that the mixer's stream slots play
//! (`ascmearc_audio::ring`, the desktop's own). Nothing is rendered here.
//!
//! - **A ring is made in the message handler, never in `process()`** ([`Tunes::begin`]), and dropped
//!   in one: a reader the mixer hands back in `process()` is only laid aside ([`Tunes::left`]).
//! - **The room is counted, not tried.** The worklet's memory is fixed and an allocation that fails is
//!   a trap, so there is room for [`RINGS`] rings, and one more is refused: the worker hears of it,
//!   and that stream is silence and a line in the log.
//! - **What was heard is told every [`TOLD`] batches** ([`Tunes::news`]), for each message is an object
//!   made on the audio thread: that is what the worker renders by. That a ring ran dry is told once,
//!   and again only after it has had half of its lead back.
//! - **A stream's place in the world is laid on here** ([`Played`]), as the last thing, where the
//!   desktop's stream has it too: whoever walks past a performer hears it at once.

use crate::worklet::Heard;
use ascmearc_audio::ring::{Dry, Reader, Writer, ring};
use ascmearc_engine::{Mark, Stream};
use ascmearc_sfx::music::{MUFFLE, PAN};
use ascmearc_synth::place::Placer;
use std::sync::Arc;

/// Seconds of each stream rendered ahead of what is heard. The worker works in bursts (an effect, a
/// long breath of a singer), and a page has no thread that may starve without silence; what this
/// delays is what is in the notes, and the places and levels of a troupe's parts (`ascmearc_engine::Together`); a
/// stream's level, fades, and stops are the mixer's, and a lone performer's place is laid on behind the ring.
pub const LEAD: f64 = 1.0;

/// Batches a second: a message for each, and the longest the worker's messages wait for one to be made.
const BATCHES: u32 = 50;

/// The batches that are told of at once: a fifth of a second.
pub const TOLD: u32 = BATCHES / 5;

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

/// A stream as the worklet's mixer plays it: its ring, then its place in the world.
#[derive(Debug)]
pub struct Played {
    ring: Reader,
    placer: Placer,
}

impl Stream for Played {
    fn rears(&self) -> bool {
        self.ring.rears()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        let more = self.ring.render(out);
        let width = if self.rears() { 4 } else { 2 };
        self.placer.process_frames(out, width);
        more
    }

    fn set(&mut self, control: u16, value: f32) {
        match control {
            PAN => self.placer.pan(f64::from(value)),
            MUFFLE => self.placer.muffle(f64::from(value)),
            _ => {}
        }
    }

    fn mark(&self) -> Mark {
        self.ring.mark()
    }
}

/// A stream's ring.
#[derive(Debug)]
struct Road {
    tune: u32,
    writer: Writer,
    /// Its reader, until a `Play` takes it.
    reader: Option<Played>,
    /// Frames the worker knows were heard.
    told: u64,
    /// What it played while it was dry; the blocks of it that are over; and whether it is dry, as the
    /// worker knows.
    dry: Arc<Dry>,
    past: u64,
    thin: bool,
}

/// The worklet's rings.
#[derive(Debug)]
pub struct Tunes {
    rate: u32,
    roads: Vec<Road>,
    /// Readers the mixer handed back, to be dropped in a handler.
    left: Vec<Played>,
    /// The dry blocks and frames of the rings that are gone.
    dry: (u64, u64),
    /// Where the script puts a batch.
    inbox: Box<[f32]>,
}

impl Tunes {
    pub fn new(rate: u32) -> Tunes {
        Tunes {
            rate,
            roads: Vec::with_capacity(RINGS),
            left: Vec::with_capacity(RINGS),
            dry: (0, 0),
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
        (self.roads.iter()).fold(self.dry, |(blocks, frames), road| {
            let (b, f) = road.dry.so_far();
            (blocks + b, frames + f)
        })
    }

    /// The stream `tune` begins, with rears or without. `false`: there is no room for it.
    pub fn begin(&mut self, tune: u32, rears: bool) -> bool {
        self.sweep();
        if self.roads.len() >= RINGS {
            return false;
        }
        let ((lead, batch), width) = (depth(self.rate), if rears { 4 } else { 2 });
        let dry = Arc::new(Dry::default());
        let (writer, ring) = ring(lead, batch, width, Arc::clone(&dry));
        let placer = Placer::new(self.rate);
        self.roads.push(Road {
            tune,
            writer,
            reader: Some(Played { ring, placer }),
            told: 0,
            dry,
            past: 0,
            thin: false,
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
    pub fn take(&mut self, tune: u32) -> Option<Played> {
        let mut roads = self.roads.iter_mut();
        roads.find(|road| road.tune == tune)?.reader.take()
    }

    /// `tune` is not played after all.
    pub fn forget(&mut self, tune: u32) {
        self.roads
            .retain(|road| road.tune != tune || road.reader.is_none());
    }

    /// Whether there is a place for a reader more that the mixer hands back: the count of rings sees to it.
    pub fn takes(&self) -> bool {
        self.left.len() < self.left.capacity()
    }

    /// A reader the mixer handed back in `process()`, laid aside where [`Tunes::takes`] it.
    pub fn left(&mut self, reader: Played) {
        self.left.push(reader);
    }

    /// Tells of each [`TOLD`] batches heard since the last call, and of each ring that ran dry, by
    /// its stream, for as long as `tell` takes it.
    pub fn news(&mut self, mut tell: impl FnMut(Heard, u32) -> bool) {
        let (lead, batch) = depth(self.rate);
        let some = (TOLD as usize * batch) as u64;
        for road in &mut self.roads {
            while road.writer.heard() >= road.told + some && tell(Heard::Played, road.tune) {
                road.told += some;
            }
            let blocks = road.dry.so_far().0;
            if road.thin && 2 * road.writer.queued() >= lead {
                (road.thin, road.past) = (false, blocks);
            } else if !road.thin && blocks > road.past {
                road.thin = tell(Heard::Dry, road.tune);
            }
        }
    }

    /// The readers handed back and the rings they read, dropped.
    fn sweep(&mut self) {
        self.left.clear();
        let dry = &mut self.dry;
        self.roads.retain(|road| {
            let gone = road.writer.abandoned();
            if gone {
                let (blocks, frames) = road.dry.so_far();
                *dry = (dry.0 + blocks, dry.1 + frames);
            }
            !gone
        });
    }
}
