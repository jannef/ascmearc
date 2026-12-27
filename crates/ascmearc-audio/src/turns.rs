//! Whose turn it is among the streams rendered ahead, on one thread: the desktop's `audio-ahead`
//! (`ahead.rs`) and the web's worker (`crates/ascmearc-worklet`) alike.
//!
//! - **Each is filled `lead` deep**, a batch at a time, the stream least ahead first.
//! - **A stream gets ready before its first batch** ([`Stream::ready`]), a piece of work at a time and
//!   only while no other wants a batch, so one that begins never makes another run dry. After
//!   [`READY_WAIT`] it begins with what it has, which is counted for the log. What is late then, or
//!   later, is made up for in the same way ([`Stream::late_work`]).

use ascmearc_engine::Stream;
use std::time::Duration;

/// The longest a stream may take to get ready, before it begins with what it has.
pub const READY_WAIT: Duration = Duration::from_secs(2);

/// Where a stream's batches go.
pub trait Sink {
    /// Frames sent and not heard yet.
    fn queued(&self) -> usize;
    /// Before a batch: the controls set since the last, and where the stream stands.
    fn before(&mut self, _stream: &mut impl Stream) {}
    /// A batch, and whether there is more to come.
    fn write(&mut self, samples: &[f32], more: bool);
}

/// A stream rendered ahead.
#[derive(Debug)]
pub struct Fill<S, K> {
    pub stream: S,
    pub sink: K,
    /// Frames to keep queued, and the frames of a batch.
    lead: usize,
    batch: usize,
    /// A batch, interleaved.
    scratch: Vec<f32>,
    ended: bool,
    /// Until it is ready: when it begins all the same.
    waits: Option<Duration>,
}

impl<S: Stream, K: Sink> Fill<S, K> {
    /// `stream`, kept `lead` frames ahead by batches of `batch`. It is asked at once whether it is
    /// ready, so that one with no work to do waits for no other; `until` is the longest it may take.
    pub fn new(mut stream: S, sink: K, (lead, batch): (usize, usize), until: Duration) -> Self {
        let waits = (!stream.ready(lead, false)).then_some(until);
        let width = if stream.rears() { 4 } else { 2 };
        Fill {
            stream,
            sink,
            lead,
            batch,
            scratch: vec![0.0; width * batch],
            ended: false,
            waits,
        }
    }

    /// Whether it wants a batch: it is ready, and a batch would keep it within its lead.
    fn wants(&self) -> bool {
        !self.ended && self.waits.is_none() && self.sink.queued() + self.batch <= self.lead
    }

    /// Whether its lead is made (or all there is of it): it may be heard.
    pub fn primed(&self) -> bool {
        self.waits.is_none() && !self.wants()
    }

    /// Frames to be heard before it wants a batch; `None`: it wants no more.
    pub fn spare(&self) -> Option<usize> {
        (!self.ended).then(|| (self.sink.queued() + self.batch).saturating_sub(self.lead))
    }

    fn render(&mut self) {
        self.sink.before(&mut self.stream);
        self.scratch.fill(0.0);
        let more = self.stream.render(&mut self.scratch);
        self.ended = !more;
        self.sink.write(&self.scratch, more);
    }
}

/// What time was too short for.
#[derive(Debug, Default)]
pub struct Short {
    /// Streams that began before they were ready, so far.
    pub hurried: u64,
    /// The streams' lines for the log ([`Stream::news`]), until they are taken.
    pub news: Vec<String>,
}

/// One piece of work at `now`: a batch for the stream least ahead of its lead; when none wants one,
/// some work on the first that is not ready, or else on what is late in one that plays. `false`: there
/// was nothing to do. `short` says what time was too short for.
pub fn turn<S: Stream, K: Sink>(
    fills: &mut [Fill<S, K>],
    now: Duration,
    short: &mut Short,
) -> bool {
    for fill in fills.iter_mut() {
        if fill.waits.is_some_and(|until| until <= now) {
            fill.waits = None;
            if !fill.stream.ready(fill.lead, false) {
                fill.stream.ready(fill.lead, true);
                short.hurried += 1;
            }
        }
    }
    let next = (fills.iter_mut())
        .filter(|fill| fill.wants())
        .min_by_key(|fill| fill.sink.queued());
    if let Some(fill) = next {
        fill.render();
        short.news.extend(fill.stream.news());
        return true;
    }
    if let Some(fill) = fills.iter_mut().find(|fill| fill.waits.is_some()) {
        if fill.stream.ready(fill.lead, false) {
            fill.waits = None;
        }
        return true;
    }
    let mut playing = fills.iter_mut().filter(|fill| !fill.ended);
    playing.any(|fill| fill.stream.late_work())
}
