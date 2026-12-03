//! The pattern query: "every event whose onset is in [from, to)".
//!
//! A compiled score is not asked while it plays: it is walked. The trait is for generative
//! patterns, which a sequencer asks ahead of time, never from a real-time audio callback. A
//! [`Score`] answers it too, with two binary searches
//! and a copy, for the dump, the exporter, and the property that the answers over any cut of a
//! stretch, joined, are the answer over the whole of it.

use crate::score::{Note, Score};
use crate::time::Time;

/// What a query adds to: notes, in onset order.
pub type Events = Vec<Note>;

/// Something that can say which notes start in a stretch of time: a score, or a generator.
pub trait Pattern {
    /// Every event whose onset is in `[from, to)`, in order, added to `out`. May allocate.
    fn query(&self, from: Time, to: Time, out: &mut Events);
}

impl Pattern for Score {
    fn query(&self, from: Time, to: Time, out: &mut Events) {
        if from >= to {
            return;
        }
        let a = self.notes.partition_point(|n| n.onset < from);
        let b = self.notes.partition_point(|n| n.onset < to);
        out.extend_from_slice(&self.notes[a..b]);
    }
}
