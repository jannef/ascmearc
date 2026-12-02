//! The makers the game gives the host (docs/design/audio.md §2.4, docs/design/music.md §11.1):
//! the synthesiser's [`set::Maker`] behind the seam's [`BufferMaker`], and `ascmearc-music`'s
//! timed scores and streams behind its [`StreamMaker`]. The host calls them on its set-up
//! thread and nowhere else; the game's thread never does.

use crate::frontend::{Buffer, BufferMaker, Mark, Step, Stream, StreamMaker};
use ascmearc_music::{Build, MusicStream, Progress, Quality, Timed};
use ascmearc_synth::set;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The kind of piece the [`MusicMaker`] builds: what a `Load` names it by.
pub const MUSIC: u16 = 1;

/// The sound set's buffers, rendered by the synthesiser.
#[derive(Debug, Default)]
pub struct SetMaker(set::Maker);

impl BufferMaker for SetMaker {
    fn load(&mut self, bytes: &[u8]) -> Result<u32, String> {
        self.0.load(bytes)
    }

    fn begin(&mut self, buffer: u32, rate: u32) -> bool {
        self.0.begin(buffer, rate)
    }

    fn step(&mut self) -> Step<Buffer> {
        match self.0.step() {
            set::Step::More => Step::More,
            set::Step::Failed(why) => Step::Failed(why),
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
    build: Option<Build<Arc<[u8]>>>,
    timed: Option<Timed<Arc<[u8]>>>,
}

/// The music's pieces: each timed for the device's rate in [`Build`]'s steps, and played as a
/// [`MusicStream`] over the timed score's shared bytes. The maker keeps a reference to each
/// timed score for as long as its piece is loaded, so a stream that leaves never frees one.
#[derive(Debug, Default)]
pub struct MusicMaker {
    rate: Option<u32>,
    pieces: BTreeMap<u32, Piece>,
}

impl StreamMaker for MusicMaker {
    /// `bytes` is the client's request (`ascmearc_music::request`): the quality, then the
    /// packed piece.
    fn load(&mut self, piece: u32, bytes: &[u8]) -> Result<(), String> {
        let (quality, packed) = ascmearc_music::requested(bytes).map_err(|e| e.0)?;
        let packed: Arc<[u8]> = Arc::from(packed);
        self.pieces.insert(
            piece,
            Piece {
                packed,
                quality,
                build: None,
                timed: None,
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
            None => match Build::new(Arc::clone(&held.packed), rate, held.quality) {
                Ok(build) => held.build.insert(build),
                Err(e) => return Step::Failed(e.0),
            },
        };
        match build.step() {
            Progress::More => Step::More,
            Progress::Done(timed) => {
                (held.build, held.timed) = (None, Some(timed.shared()));
                Step::Done(())
            }
            Progress::Failed(e) => {
                held.build = None;
                Step::Failed(e.0)
            }
        }
    }

    fn play(&mut self, piece: u32, resume: Option<Mark>) -> Option<Box<dyn Stream>> {
        let timed = self.pieces.get(&piece)?.timed.clone()?;
        let stream = match resume {
            None => MusicStream::new(timed),
            Some(mark) => MusicStream::at(timed, ascmearc_music::Mark::from_words(mark.0)?),
        };
        Some(Box::new(Playing(stream.ok()?)))
    }

    fn forget(&mut self, piece: u32) {
        self.pieces.remove(&piece);
    }
}

/// A piece sounding, as the seam's stream.
struct Playing(MusicStream<Arc<[u8]>>);

impl Stream for Playing {
    fn render(&mut self, out: &mut [f32]) -> bool {
        self.0.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        self.0.set(control, value);
    }

    fn mark(&self) -> Mark {
        Mark(self.0.mark().words())
    }
}
