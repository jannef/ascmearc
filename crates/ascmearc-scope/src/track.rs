//! A track: finished sound, and how much of it is there. Whoever makes it (a file being read, the engine working
//! ahead) puts whole chunks in at the end; the speaker and the window read the same chunks. Nothing in it is moved or
//! thrown away, so going back is instant, and reading waits for nothing and allocates nothing.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

/// Left and right.
pub type Frame = [f32; 2];

/// Makes a track's sound: long work, for a thread of its own.
pub type Fill = Box<dyn FnOnce() -> Result<(), String> + Send>;

/// Frames in a chunk.
const CHUNK: usize = 8192;
/// Frames that a chunk's extremes are kept for, so that a long stretch is drawn without reading all of it.
const PEAK: usize = 256;

#[derive(Debug)]
struct Chunk {
    frames: Box<[Frame]>,
    /// The lowest and the highest sample of each [`PEAK`] frames.
    peaks: Box<[[f32; 2]]>,
}

#[derive(Debug)]
pub struct Track {
    pub rate: u32,
    chunks: Box<[OnceLock<Chunk>]>,
    /// Its frames, as whoever makes it said before.
    expected: usize,
    /// Its first frame that is made: those before stay silent.
    begins: usize,
    ready: AtomicUsize,
    done: AtomicBool,
}

/// The lowest and highest sample of `frames`, with what was found before.
fn extremes(found: [f32; 2], frames: &[Frame]) -> [f32; 2] {
    (frames.iter().flatten()).fold(found, |[low, high], &x| [low.min(x), high.max(x)])
}

/// No sample yet.
const NONE: [f32; 2] = [f32::INFINITY, f32::NEG_INFINITY];

impl Track {
    /// An empty track that will have `expected` frames, and its writer.
    pub fn new(rate: u32, expected: usize) -> (Arc<Track>, Writer) {
        Track::from(rate, expected, 0)
    }

    /// One whose first frames are not made: up to `begins` at the most, to a whole chunk.
    pub fn from(rate: u32, expected: usize, begins: usize) -> (Arc<Track>, Writer) {
        let chunk = begins.min(expected) / CHUNK;
        let chunks = (0..expected.div_ceil(CHUNK)).map(|_| OnceLock::new());
        let track = Arc::new(Track {
            rate,
            chunks: chunks.collect(),
            expected,
            begins: chunk * CHUNK,
            ready: AtomicUsize::new(chunk * CHUNK),
            done: AtomicBool::new(false),
        });
        let writer = Writer {
            track: Arc::clone(&track),
            part: Vec::with_capacity(CHUNK),
            chunk,
        };
        (track, writer)
    }

    pub fn begins(&self) -> usize {
        self.begins
    }

    /// Up to which frame it can be read.
    pub fn ready(&self) -> usize {
        self.ready.load(Ordering::Acquire)
    }

    /// No more will come.
    pub fn done(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }

    /// Its frames, as far as is known.
    pub fn len(&self) -> usize {
        match self.done() {
            true => self.ready(),
            false => self.expected,
        }
    }

    pub fn seconds(&self) -> f64 {
        self.len() as f64 / f64::from(self.rate)
    }

    /// Frame `at`; silence where there is none, before the beginning too.
    pub fn frame(&self, at: i64) -> Frame {
        let place = usize::try_from(at).unwrap_or(usize::MAX);
        let chunk = self.chunks.get(place / CHUNK).and_then(OnceLock::get);
        let frame = chunk.and_then(|chunk| chunk.frames.get(place % CHUNK));
        frame.copied().unwrap_or_default()
    }

    /// The lowest and the highest sample from frame `from` to before `to`, of what is ready.
    pub fn span(&self, from: usize, to: usize) -> Option<[f32; 2]> {
        let to = to.min(self.ready());
        let from = from.max(self.begins);
        let (mut at, mut found) = (from, NONE);
        while at < to {
            let chunk = self.chunks[at / CHUNK].get()?;
            let (inner, whole) = (at % CHUNK, at.is_multiple_of(PEAK) && at + PEAK <= to);
            if whole {
                let [low, high] = chunk.peaks[inner / PEAK];
                found = [found[0].min(low), found[1].max(high)];
                at += PEAK;
            } else {
                let end = (at / PEAK * PEAK + PEAK).min(to);
                found = extremes(found, &chunk.frames[inner..inner + end - at]);
                at = end;
            }
        }
        (from < to).then_some(found)
    }

    /// Its two channels, each by itself, as far as it is ready.
    pub fn channels(&self) -> [Vec<f32>; 2] {
        let chunks = || self.chunks.iter().map_while(OnceLock::get);
        [0, 1].map(|side| {
            let frames = chunks().flat_map(|chunk| chunk.frames.iter());
            frames.map(|frame| frame[side]).collect()
        })
    }

    /// A number for exactly these samples (FNV-1a over their bits): what tells two files called alike apart.
    pub fn hash(&self) -> u64 {
        let chunks = self.chunks.iter().map_while(OnceLock::get);
        let samples = chunks.flat_map(|chunk| chunk.frames.iter().flatten());
        hash(samples.map(|sample| sample.to_bits()))
    }
}

pub fn hash(parts: impl Iterator<Item = u32>) -> u64 {
    parts.fold(0xcbf2_9ce4_8422_2325, |hash, part| {
        (hash ^ u64::from(part)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The one end that a track grows at.
#[derive(Debug)]
pub struct Writer {
    track: Arc<Track>,
    part: Vec<Frame>,
    /// Chunks put in.
    chunk: usize,
}

impl Writer {
    /// The next frames; those past the length that was said are left out.
    pub fn write(&mut self, mut frames: &[Frame]) {
        while !frames.is_empty() {
            let (now, later) = frames.split_at(frames.len().min(CHUNK - self.part.len()));
            self.part.extend_from_slice(now);
            if self.part.len() == CHUNK {
                self.put();
            }
            frames = later;
        }
    }

    /// Whether nobody holds the track any more.
    pub fn abandoned(&self) -> bool {
        Arc::strong_count(&self.track) == 1
    }

    /// The frame that comes next.
    pub fn at(&self) -> usize {
        self.chunk * CHUNK + self.part.len()
    }

    /// Whether it has all the frames that were said.
    pub fn full(&self) -> bool {
        self.at() >= self.track.expected
    }

    fn put(&mut self) {
        let mut frames = std::mem::replace(&mut self.part, Vec::with_capacity(CHUNK));
        let ready = self.chunk * CHUNK;
        frames.truncate(self.track.expected.saturating_sub(ready));
        if frames.is_empty() {
            return;
        }
        let peaks = frames.chunks(PEAK).map(|part| extremes(NONE, part));
        let chunk = Chunk {
            peaks: peaks.collect(),
            frames: frames.into(),
        };
        let ready = ready + chunk.frames.len();
        let _ = self.track.chunks[self.chunk].set(chunk);
        self.chunk += 1;
        self.track.ready.store(ready, Ordering::Release);
    }

    /// What is left goes in, and no more will come.
    pub fn finish(mut self) {
        self.put();
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        // Whoever made it may have failed: then it ends here.
        self.track.done.store(true, Ordering::Release);
    }
}
