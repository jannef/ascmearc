//! Streams rendered ahead: a reader plays its stream's frames to the bit in any cut into
//! blocks; a ring run dry is a block of silence, counted, and the stream goes on where it was
//! (held by the stream's gate, never by the clock); its end is the stream's; a control reaches
//! it a lead later; its mark is the batch the audio has got to; a stream whose reader is gone
//! is dropped on the render thread, which ends with its handle; one that is not ready lets the others
//! play on, and begins without what it lacks after a while.

use super::{Ahead, Reader};
use crate::callback::Streamed;
use crate::priority::{self, Qos};
use ascmearc_engine::{Mark, Stream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

const RATE: u32 = 48000;

/// A batch at [`RATE`]: 5 ms.
const BATCH: u64 = 240;

/// A stream's sample at frame `at`, with `offset` added: never zero.
fn value(at: u64, offset: f32) -> f32 {
    ((at % 9973) as f32 + 1.0) * 1e-5 + offset
}

/// A stream that counts: frame `k` is `value(k)` left and its negation right; `set(0, v)`
/// adds `v` from the next block; it ends at `end`; it renders only as far as its `gate` lets
/// it (frames), waiting until it may.
struct Count {
    at: u64,
    offset: f32,
    end: Option<u64>,
    gate: Arc<AtomicU64>,
    rendered: Arc<AtomicU64>,
    dropped: Arc<AtomicBool>,
}

impl Count {
    fn new() -> Count {
        Count {
            at: 0,
            offset: 0.0,
            end: None,
            gate: Arc::new(AtomicU64::new(u64::MAX)),
            rendered: Arc::default(),
            dropped: Arc::default(),
        }
    }

    /// Its frames `from..to`, as one rendering would make them, with no offset.
    fn frames(from: u64, to: u64) -> Vec<f32> {
        (from..to)
            .flat_map(|k| [value(k, 0.0), -value(k, 0.0)])
            .collect()
    }
}

impl Drop for Count {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

impl Stream for Count {
    fn render(&mut self, out: &mut [f32]) -> bool {
        while self.at >= self.gate.load(Ordering::SeqCst) {
            sleep(Duration::from_millis(1));
        }
        let mut more = true;
        for pair in out.as_chunks_mut::<2>().0 {
            if self.end.is_some_and(|end| self.at >= end) {
                *pair = [0.0; 2];
                more = false;
                continue;
            }
            let v = value(self.at, self.offset);
            *pair = [v, -v];
            self.at += 1;
        }
        self.rendered
            .fetch_add(out.len() as u64 / 2, Ordering::SeqCst);
        more
    }

    fn set(&mut self, control: u16, value: f32) {
        if control == 0 {
            self.offset = value;
        }
    }

    fn mark(&self) -> Mark {
        Mark([self.at, u64::from(RATE)])
    }
}

impl Ahead {
    /// [`Ahead::begin`], once it is primed.
    fn reader(&mut self, stream: Streamed, rate: u32, lead: f32) -> Result<Reader, Streamed> {
        let (reader, primed) = self.begin(stream, rate, lead)?;
        primed.wait();
        Ok(reader)
    }
}

/// Waits (at most two seconds) for `done`.
fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(2), "{what}");
        sleep(Duration::from_millis(1));
    }
}

/// Reads `frames` in blocks of the sizes in `blocks`, in turn, each once its ring holds it.
fn read(reader: &mut Reader, frames: usize, blocks: &[usize]) -> Vec<f32> {
    let mut out = vec![0.0; 2 * frames];
    let (mut done, mut sizes) = (0, blocks.iter().cycle());
    while done < frames {
        let size = (*sizes.next().expect("a size")).min(frames - done);
        eventually("the ring holds a block", || reader.queued() >= size);
        assert!(reader.render(&mut out[2 * done..2 * (done + size)]));
        done += size;
    }
    out
}

#[test]
fn a_reader_plays_its_stream_to_the_bit() {
    let mut ahead = Ahead::start().expect("a thread");
    for (lead, blocks) in [(0.05, &[256][..]), (0.0, &[1, 97, 256]), (0.3, &[4096, 3])] {
        let mut reader = ahead
            .reader(Box::new(Count::new()), RATE, lead)
            .expect("a reader");
        // Primed: the lead (at least the mixer's piece and a batch) is there, to within a
        // batch, before it is handed over.
        let lead_frames = ((lead * RATE as f32).ceil() as usize).max(256 + BATCH as usize);
        let queued = reader.queued();
        assert!(
            queued + BATCH as usize > lead_frames,
            "lead {lead}: {queued}"
        );
        let frames = RATE as usize / 2;
        assert!(read(&mut reader, frames, blocks) == Count::frames(0, frames as u64));
    }
    assert_eq!(ahead.dry(), (0, 0));
}

/// A reader whose ring has run dry: the render held at the lead (the gate), the ring read
/// empty, then one block more. The ahead, the reader, the gate, the frames heard before the
/// dry block, and the dry block.
fn run_dry() -> (Ahead, Reader, Arc<AtomicU64>, Vec<f32>, Vec<f32>) {
    let mut ahead = Ahead::start().expect("a thread");
    let held = Count::new();
    let gate = Arc::clone(&held.gate);
    gate.store(960, Ordering::SeqCst);
    let mut reader = ahead.reader(Box::new(held), RATE, 0.02).expect("a reader");
    eventually("the render at the gate", || reader.queued() >= 960);
    let heard = read(&mut reader, 960, &[240]);
    let mut dry = vec![1.0; 2 * 240];
    assert!(reader.render(&mut dry));
    (ahead, reader, gate, heard, dry)
}

#[test]
fn a_dry_ring_is_a_block_of_silence() {
    let (_ahead, _reader, gate, _, dry) = run_dry();
    gate.store(u64::MAX, Ordering::SeqCst);
    assert!(dry.iter().all(|&x| x == 0.0));
}

#[test]
fn a_dry_ring_is_counted() {
    let (ahead, _reader, gate, ..) = run_dry();
    gate.store(u64::MAX, Ordering::SeqCst);
    assert_eq!(ahead.dry(), (1, 240));
}

#[test]
fn after_a_dry_ring_the_stream_goes_on_where_it_was() {
    let (_ahead, mut reader, gate, heard, _) = run_dry();
    gate.store(u64::MAX, Ordering::SeqCst);
    let after = read(&mut reader, 960, &[240]);
    assert!(heard == Count::frames(0, 960));
    assert!(after == Count::frames(960, 1920));
}

#[test]
fn its_end_is_the_streams_end() {
    let mut ahead = Ahead::start().expect("a thread");
    let mut ends = Count::new();
    ends.end = Some(1000);
    let mut reader = ahead.reader(Box::new(ends), RATE, 0.05).expect("a reader");
    let mut out = vec![1.0; 2 * 2000];
    let mut more = Vec::new();
    for block in out.chunks_mut(2 * 100) {
        more.push(reader.render(block));
    }
    // Its last frames are read and silence after them; it says it has ended once the batch
    // it ended in is read.
    assert!(out[..2000] == Count::frames(0, 1000));
    assert!(out[2000..].iter().all(|&x| x == 0.0));
    let last = more.iter().position(|&m| !m).expect("it ends");
    assert_eq!(last, (1000_u64.div_ceil(BATCH) * BATCH) as usize / 100 - 1);
    assert_eq!(ahead.dry(), (0, 0));
}

#[test]
fn the_mark_is_the_batch_heard_last() {
    let mut ahead = Ahead::start().expect("a thread");
    let mut reader = ahead
        .reader(Box::new(Count::new()), RATE, 0.05)
        .expect("a reader");
    assert_eq!(reader.mark(), Mark([0, u64::from(RATE)]));
    read(&mut reader, 1000, &[100]);
    // The batch heard last began at 960, though the render is a lead past it.
    assert_eq!(reader.mark(), Mark([960, u64::from(RATE)]));
    read(&mut reader, 9000, &[100]);
    assert_eq!(reader.mark(), Mark([9840, u64::from(RATE)]));
}

#[test]
fn a_control_reaches_the_stream_on_a_batch_at_most_a_lead_later() {
    let mut ahead = Ahead::start().expect("a thread");
    let mut reader = ahead
        .reader(Box::new(Count::new()), RATE, 0.05)
        .expect("a reader");
    let before = read(&mut reader, 1000, &[100]);
    assert!(before == Count::frames(0, 1000));
    reader.set(0, 1.0);
    let after = read(&mut reader, 9000, &[100]);
    let first = after
        .iter()
        .position(|&x| x > 1.0)
        .expect("the control came")
        / 2;
    let at = 1000 + first as u64;
    // On a batch, past what was in the ring when it was set: at most the lead.
    assert_eq!(at % BATCH, 0, "at {at}");
    assert!((1000..=1000 + 2400 + BATCH).contains(&at), "at {at}");
    assert!(after[..2 * first] == Count::frames(1000, at));
}

/// Two readers on one render thread, the first dropped and its stream seen dropped: the
/// ahead, the second reader, and the second stream's dropped flag and frames rendered.
fn one_reader_gone() -> (Ahead, Reader, Arc<AtomicBool>, Arc<AtomicU64>) {
    let mut ahead = Ahead::start().expect("a thread");
    let (one, two) = (Count::new(), Count::new());
    let (gone, kept) = (Arc::clone(&one.dropped), Arc::clone(&two.dropped));
    let rendered = Arc::clone(&two.rendered);
    let reader = ahead.reader(Box::new(one), RATE, 0.05).expect("a reader");
    let other = ahead.reader(Box::new(two), RATE, 0.05).expect("a reader");
    drop(reader);
    eventually("the stream dropped", || gone.load(Ordering::SeqCst));
    (ahead, other, kept, rendered)
}

#[test]
fn a_stream_whose_reader_is_gone_is_dropped_by_the_render_thread_alone() {
    let (_ahead, _other, kept, _) = one_reader_gone();
    assert!(!kept.load(Ordering::SeqCst));
}

#[test]
fn the_render_thread_ends_with_its_handle_dropping_what_it_renders() {
    let (ahead, _other, kept, _) = one_reader_gone();
    drop(ahead);
    assert!(kept.load(Ordering::SeqCst));
}

#[test]
fn a_reader_whose_render_thread_ended_plays_its_ring_then_silence() {
    let (ahead, mut other, _, rendered) = one_reader_gone();
    drop(ahead);
    let queued = rendered.load(Ordering::SeqCst);
    let mut out = vec![0.0; 2 * queued as usize];
    assert!(other.render(&mut out));
    assert!(out == Count::frames(0, queued));
    assert!(other.render(&mut out[..2]));
    assert_eq!(out[..2], [0.0; 2]);
}

/// A stream with rears: frame `k` is `value(k)` and its negation in front, and half
/// and a quarter of it behind.
struct Four(u64);

impl Four {
    fn frames(from: u64, to: u64) -> Vec<f32> {
        (from..to)
            .flat_map(|k| {
                let v = value(k, 0.0);
                [v, -v, v / 2.0, -v / 4.0]
            })
            .collect()
    }
}

impl Stream for Four {
    fn rears(&self) -> bool {
        true
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        for (frame, four) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let v = value(self.0 + frame as u64, 0.0);
            *four = [v, -v, v / 2.0, -v / 4.0];
        }
        self.0 += out.len() as u64 / 4;
        true
    }

    fn set(&mut self, _: u16, _: f32) {}

    fn mark(&self) -> Mark {
        Mark([self.0, u64::from(RATE)])
    }
}

#[test]
fn a_stream_with_rears_is_carried_four_samples_a_frame_to_the_bit() {
    let mut ahead = Ahead::start().expect("a thread");
    let mut reader = ahead
        .reader(Box::new(Four(0)), RATE, 0.05)
        .expect("a reader");
    assert!(reader.rears());
    let frames = RATE as usize / 2;
    let mut out = vec![0.0; 4 * frames];
    let (mut done, mut sizes) = (0, [1_usize, 97, 256, 1000].iter().cycle());
    while done < frames {
        let size = (*sizes.next().expect("a size")).min(frames - done);
        eventually("the ring holds a block", || reader.queued() >= size);
        assert!(reader.render(&mut out[4 * done..4 * (done + size)]));
        done += size;
    }
    assert!(out == Four::frames(0, frames as u64));
    // A stereo stream's reader has none.
    let stereo = ahead
        .reader(Box::new(Count::new()), RATE, 0.05)
        .expect("a reader");
    assert!(!stereo.rears());
    assert_eq!(ahead.dry(), (0, 0));
}

/// The render thread is raised before it renders anything (macOS's user-interactive
/// class; nothing elsewhere), so that a busy machine or a window in the background does not
/// starve it.
#[test]
fn the_render_thread_is_raised_before_it_renders() {
    type Seen = Arc<std::sync::Mutex<Option<Option<Qos>>>>;
    struct Class(Seen);
    impl Stream for Class {
        fn render(&mut self, out: &mut [f32]) -> bool {
            (self.0.lock().expect("class")).get_or_insert(priority::current());
            out.fill(0.0);
            true
        }
        fn set(&mut self, _: u16, _: f32) {}
        fn mark(&self) -> Mark {
            Mark([0, 0])
        }
    }
    let seen = Seen::default();
    let mut ahead = Ahead::start().expect("a thread");
    let _reader = (ahead.reader(Box::new(Class(Arc::clone(&seen))), RATE, 0.05)).expect("a reader");
    let class = *seen.lock().expect("class");
    let raised = cfg!(target_os = "macos").then_some(Qos::Interactive);
    assert_eq!(class, Some(raised));
}

/// A stream that is ready once its gate opens, or in a hurry, and then counts, so long for each batch.
struct Slow(Count, Arc<AtomicBool>, Duration);

impl Stream for Slow {
    fn ready(&mut self, frames: usize, hurry: bool) -> bool {
        assert!(frames > 0 && self.0.at == 0, "asked before its first frame");
        hurry || self.1.load(Ordering::SeqCst)
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        sleep(self.2);
        self.0.render(out)
    }

    fn set(&mut self, _control: u16, _value: f32) {}

    fn mark(&self) -> Mark {
        self.0.mark()
    }
}

#[test]
fn one_that_gets_ready_lets_the_others_play() {
    let mut ahead = Ahead::start().expect("a thread");
    ahead.ready_wait = Duration::from_secs(60);
    let mut old = (ahead.reader(Box::new(Count::new()), RATE, 0.05)).expect("a reader");
    let open = Arc::new(AtomicBool::new(false));
    let slow = Box::new(Slow(Count::new(), Arc::clone(&open), Duration::ZERO));
    let mut new = std::thread::scope(|scope| {
        let new = scope.spawn(|| ahead.reader(slow, RATE, 0.05));
        // Many times its lead, while the other is waited for.
        let played = catch_unwind(AssertUnwindSafe(|| read(&mut old, 48_000, &[256])));
        let early = new.is_finished();
        open.store(true, Ordering::SeqCst);
        let new = new.join().expect("no panic").expect("a reader");
        assert!(played.is_ok_and(|played| played == Count::frames(0, 48_000)) && !early);
        new
    });
    assert!(read(&mut new, 4800, &[256]) == Count::frames(0, 4800));
    assert_eq!(ahead.hurried(), 0);
}

#[test]
fn one_that_is_never_ready_begins_all_the_same() {
    let mut ahead = Ahead::start().expect("a thread");
    ahead.ready_wait = Duration::from_millis(20);
    let slow = Slow(Count::new(), Arc::default(), Duration::ZERO);
    let mut reader = (ahead.reader(Box::new(slow), RATE, 0.05)).expect("a reader");
    assert!(read(&mut reader, 4800, &[256]) == Count::frames(0, 4800));
    assert_eq!(ahead.hurried(), 1);
}

/// What a stream has to say of its block reaches the set-up thread, a line for each.
#[test]
fn a_streams_news_is_handed_on() {
    struct Told(Count);
    impl Stream for Told {
        fn news(&mut self) -> Option<String> {
            Some("slow".into())
        }
        fn render(&mut self, out: &mut [f32]) -> bool {
            self.0.render(out)
        }
        fn set(&mut self, _: u16, _: f32) {}
        fn mark(&self) -> Mark {
            self.0.mark()
        }
    }
    let mut ahead = Ahead::start().expect("a thread");
    let _reader = (ahead.reader(Box::new(Told(Count::new())), RATE, 0.05)).expect("a reader");
    assert!(ahead.news().next().is_some_and(|line| line == "slow"));
}

/// One that is ready at once does not wait for another that always wants a batch.
#[test]
fn one_with_nothing_to_do_begins_at_once() {
    let mut ahead = Ahead::start().expect("a thread");
    let open = Arc::new(AtomicBool::new(true));
    let slow = Box::new(Slow(Count::new(), open, Duration::from_millis(2)));
    let mut old = (ahead.reader(slow, RATE, 0.5)).expect("a reader");
    let _ = read(&mut old, 24_000, &[256]);
    let mut new = (ahead.reader(Box::new(Count::new()), RATE, 0.02)).expect("a reader");
    assert!(old.queued() < 12_000, "the old one's ring is full");
    assert!(read(&mut new, 480, &[256]) == Count::frames(0, 480));
}

/// Late work is done when no stream wants a batch, and only then: another's ring stays full through it.
#[test]
fn late_work_lets_the_others_play() {
    struct Late(Count, Arc<AtomicU64>);
    impl Stream for Late {
        fn late_work(&mut self) -> bool {
            assert!(self.0.at > 0, "asked before it plays");
            sleep(Duration::from_millis(2));
            self.1.fetch_add(1, Ordering::SeqCst) < 100
        }
        fn render(&mut self, out: &mut [f32]) -> bool {
            self.0.render(out)
        }
        fn set(&mut self, _: u16, _: f32) {}
        fn mark(&self) -> Mark {
            self.0.mark()
        }
    }
    let mut ahead = Ahead::start().expect("a thread");
    let done = Arc::new(AtomicU64::new(0));
    let late = Box::new(Late(Count::new(), Arc::clone(&done)));
    let _late = (ahead.reader(late, RATE, 0.05)).expect("a reader");
    let mut other = (ahead.reader(Box::new(Count::new()), RATE, 0.05)).expect("a reader");
    assert!(done.load(Ordering::SeqCst) < 100, "it is not waited for");
    assert!(read(&mut other, 48_000, &[256]) == Count::frames(0, 48_000));
    eventually("all of it is done", || done.load(Ordering::SeqCst) > 100);
}
