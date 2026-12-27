//! The makers the game gives the host (docs/design/audio.md §2.4, docs/design/music.md §11.1):
//! the sound set's [`set::Maker`] (`ascmearc-sfx`) behind the seam's [`BufferMaker`], and
//! `ascmearc-music`'s timed scores and streams behind its [`StreamMaker`]. The host calls them
//! on its set-up thread and nowhere else; the game's thread never does. When the host renders
//! its streams ahead of the audio thread it gives the music more than one thread
//! ([`StreamMaker::threads`]), and each stream's voices are rendered by a shared [`Band`] of
//! them, on as many as its piece costs budgets ([`TimedBuilder::budgets`]; docs/dev/music.md
//! "Rendered ahead").

use crate::frontend::{Buffer, BufferMaker, Mark, Step, Stream, StreamMaker};
use ascmearc_music::{Band, MusicStream, Progress, Quality, TimedBuilder, TimedScore};
use ascmearc_sfx::set;
use ascmearc_synth::{Crew, InTurn};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The kind of piece the [`MusicMaker`] builds: what a `Load` names it by.
pub const MUSIC: u16 = 1;

/// The sound set's buffers, rendered by the synthesiser.
#[derive(Debug, Default)]
pub struct SetMaker(set::Maker);

impl BufferMaker for SetMaker {
    fn load(&mut self, bytes: &[u8]) -> Result<u32, String> {
        self.0.load(bytes).map_err(|error| error.to_string())
    }

    fn begin(&mut self, buffer: u32, rate: u32) -> bool {
        self.0.begin(buffer, rate)
    }

    fn step(&mut self) -> Step<Buffer> {
        match self.0.step() {
            set::Step::More => Step::More,
            set::Step::Failed(why) => Step::Failed(why.to_string()),
            set::Step::Done(rendering) => Step::Done(Buffer {
                channels: rendering.channels as u8,
                lfe: rendering.feed,
                samples: rendering.samples,
            }),
        }
    }
}

/// A piece the maker holds: its packed bytes and the quality it is played at, and what is built
/// of them for the open rate.
#[derive(Debug)]
struct Piece {
    packed: Arc<[u8]>,
    quality: Quality,
    build: Option<TimedBuilder<Arc<[u8]>>>,
    timed: Option<TimedScore<Arc<[u8]>>>,
    /// The budgets the built piece costs: the threads its streams need.
    budgets: u32,
}

/// The music's pieces: each timed for the device's rate in [`TimedBuilder`]'s steps, and played as a
/// [`MusicStream`] over the timed score's shared bytes. The maker keeps a reference to each
/// timed score for as long as its piece is loaded, so a stream that leaves never frees one.
#[derive(Debug, Default)]
pub struct MusicMaker {
    rate: Option<u32>,
    pieces: BTreeMap<u32, Piece>,
    /// The threads the host gives its streams' voices (0 until it says: one).
    threads: usize,
    /// Those threads, made once a piece needs more than one.
    band: Option<Band<Arc<[u8]>>>,
    /// What the band's helpers call first (the host's priority for a render thread).
    start: Option<fn()>,
}

impl StreamMaker for MusicMaker {
    /// `bytes` is the client's request (`ascmearc_music::request`): the quality, then the
    /// packed piece.
    fn load(&mut self, piece: u32, bytes: &[u8]) -> Result<(), String> {
        let (quality, packed) = ascmearc_music::requested(bytes).map_err(|e| e.to_string())?;
        let packed: Arc<[u8]> = Arc::from(packed);
        self.pieces.insert(
            piece,
            Piece {
                packed,
                quality,
                build: None,
                timed: None,
                budgets: 1,
            },
        );
        Ok(())
    }

    fn open(&mut self, rate: u32) {
        if self.rate != Some(rate) {
            self.rate = Some(rate);
            for piece in self.pieces.values_mut() {
                (piece.build, piece.timed) = (None, None);
            }
        }
    }

    fn build(&mut self, piece: u32) -> Step<()> {
        let (Some(rate), Some(held)) = (self.rate, self.pieces.get_mut(&piece)) else {
            return Step::Failed(format!("piece {piece} is not loaded, or no device is open"));
        };
        if held.timed.is_some() {
            return Step::Done(());
        }
        let build = match &mut held.build {
            Some(build) => build,
            None => match TimedBuilder::new(Arc::clone(&held.packed), rate, held.quality) {
                Ok(build) => held.build.insert(build),
                Err(e) => return Step::Failed(e.to_string()),
            },
        };
        match build.step() {
            Progress::More => Step::More,
            Progress::Done(timed) => {
                held.budgets = build.budgets().unwrap_or(1);
                (held.build, held.timed) = (None, Some(timed.shared()));
                Step::Done(())
            }
            Progress::Failed(e) => {
                held.build = None;
                Step::Failed(e.to_string())
            }
        }
    }

    /// A stream on as many threads as its piece costs budgets, at most the host's: one renders
    /// on the render thread alone, more on a handle of the band ([`Band::limited`]).
    fn play(&mut self, piece: u32, resume: Option<Mark>) -> Option<Box<dyn Stream>> {
        let held = self.pieces.get(&piece)?;
        let timed = held.timed.clone()?;
        let threads = (held.budgets as usize).min(self.threads);
        let mark = match resume {
            None => None,
            Some(mark) => Some(ascmearc_sfx::music::mark(mark.0)?),
        };
        if threads <= 1 {
            let stream = MusicStream::with_crew(timed, mark, InTurn(1)).ok()?;
            return Some(Box::new(Playing(stream)));
        }
        let (most, start) = (self.threads, self.start.unwrap_or(|| {}));
        let band = self
            .band
            .get_or_insert_with(|| Band::with_start(most, start));
        let stream = MusicStream::with_crew(timed, mark, band.limited(threads)).ok()?;
        Some(Box::new(Playing(stream)))
    }

    fn forget(&mut self, piece: u32) {
        self.pieces.remove(&piece);
    }

    /// The threads for the streams made from now on (those made before keep theirs): another
    /// number lets the band go, and the next stream that needs one makes it anew, its helpers
    /// calling `start` first.
    fn threads(&mut self, threads: usize, start: fn()) {
        self.start = Some(start);
        if self.threads != threads {
            self.threads = threads;
            self.band = None;
        }
    }
}

/// A piece sounding, as the seam's stream.
struct Playing<C>(MusicStream<Arc<[u8]>, C>);

impl<C: Crew<TimedScore<Arc<[u8]>>> + Send> Stream for Playing<C> {
    fn rears(&self) -> bool {
        self.0.rears()
    }

    fn ready(&mut self, frames: usize, hurry: bool) -> bool {
        self.0.ready(frames, hurry)
    }

    fn late_work(&mut self) -> bool {
        self.0.late_work()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.0.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        ascmearc_sfx::music::set(&mut self.0, control, value);
    }

    fn mark(&self) -> Mark {
        Mark(ascmearc_sfx::music::words(self.0.mark()))
    }
}
