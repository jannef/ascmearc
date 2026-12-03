//! The worklet's music (docs/design/music.md §11.4): the timed scores the worker built and sent,
//! and the streams of them, [`Tune`]s, that the mixer's stream slots play.
//!
//! - **A piece arrives as a buffer does**: begun with its length and what a stream of it takes
//!   ([`Tunes::begin`]), its bytes in pieces of 64 KiB, then checked whole and kept
//!   ([`Tunes::end`]: `TimedScore::new`, which reads every record once). Its bytes are an
//!   `Arc<[u8]>`, so a stream holds them for as long as it lives, and a piece forgotten (or
//!   built again) while it sounds is freed only when its last stream is.
//! - **A stream is made in the message handler, never in `process()`** ([`Tunes::tune`], for a
//!   `Play`): one that played the same piece before and came back is started again in place
//!   (`MusicStream::reset`, which allocates nothing); otherwise a new one is made, which
//!   allocates its player. The mixer hands a stream back in `process()`: it is put among the
//!   idle ones ([`Tunes::left`], a push within the room made for it), never dropped there.
//!   Idle streams are dropped in a handler, when their room is wanted.
//! - **The room is counted, not tried.** The worklet's memory is fixed and an allocation that
//!   fails is a trap, so every piece's bytes and every stream's measured need (the worker's
//!   measure of the same code, sent with the piece) are counted against the room the worklet
//!   made when it started ([`room`]). A piece or a stream past it is refused, and the worker
//!   hears of it: silence and a line in the log, never a trap.

use ascmearc_engine::audio::STREAMS;
use ascmearc_engine::frontend::{Mark, Stream};
use ascmearc_music::{MusicStream, TimedScore};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Bytes of one piece of a timed score as it arrives: 64 KiB.
pub const BYTES: usize = 64 * 1024;

/// The most streams the worklet holds at once, sounding, waiting for a place, and idle.
pub const TUNES: usize = 3 * STREAMS;

/// What the room keeps for streams: three of a piece (a slot's two places and a third waiting
/// for one). A stream's pool is its piece's exact peak, every section player counted
/// (docs/dev/music.md "Section players"): measured natively, the shipped pieces at the Music
/// quality's Auto take at most about 3 MB at any rate, and at Max 5.5 MB (the *Vorspiel*) and
/// 6.3 MB (the death music, its harps' delay lines) up to 96 kHz, less in wasm; a test holds
/// them under a third of it. A tier whose stream would not fit a third (Max at a higher rate:
/// the death music's 18.7 MB at 768 kHz) is built a tier lower by the worker (`builds.rs`), so
/// no quality asked for is ever silent for want of room.
pub const STREAM_ROOM: usize = 24 << 20;

/// What is counted over a stream's measured need, for the allocator's own books.
pub(crate) const SLACK: usize = 64 << 10;

/// The room for the timed scores and their streams, for the limits' `music_kib`.
pub fn room(music_kib: u32) -> usize {
    music_kib as usize * 1024 + STREAM_ROOM
}

/// A piece sounding: what the mixer's stream slots hold on the web.
#[derive(Debug)]
pub struct Tune {
    /// Boxed, so that a stream moves through the mixer as a pointer.
    stream: Box<MusicStream<Arc<[u8]>>>,
    /// Bytes counted for it.
    need: usize,
}

impl Stream for Tune {
    fn rears(&self) -> bool {
        self.stream.rears()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.stream.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        ascmearc_music::seam::set(&mut self.stream, control, value);
    }

    fn mark(&self) -> Mark {
        Mark(ascmearc_music::seam::words(self.stream.mark()))
    }
}

/// A piece the worklet holds.
#[derive(Debug)]
struct Piece {
    timed: TimedScore<Arc<[u8]>>,
    /// The timed score's bytes, which its streams share.
    bytes: Arc<[u8]>,
    /// What a stream of it takes, measured by the worker, with the slack.
    need: usize,
}

/// A piece arriving.
#[derive(Debug)]
struct Arriving {
    piece: u32,
    bytes: Arc<[u8]>,
    written: usize,
    need: usize,
}

/// The worklet's pieces and streams.
#[derive(Debug)]
pub struct Tunes {
    room: usize,
    pieces: BTreeMap<u32, Piece>,
    /// Bytes of pieces let go of that a stream still holds.
    gone: Vec<Arc<[u8]>>,
    arriving: Option<Arriving>,
    /// Streams the mixer handed back: room for [`TUNES`], made with it.
    idle: Vec<Tune>,
    /// Streams made and not dropped: in the mixer, on their way to it, or idle.
    made: usize,
    /// Bytes counted for them.
    tunes_bytes: usize,
    /// Where the script puts a piece of a timed score.
    inbox: Box<[u8]>,
}

impl Tunes {
    /// Room for `room` bytes of pieces and streams.
    pub fn new(room: usize) -> Tunes {
        Tunes {
            room,
            pieces: BTreeMap::new(),
            gone: Vec::new(),
            arriving: None,
            idle: Vec::with_capacity(TUNES),
            made: 0,
            tunes_bytes: 0,
            inbox: vec![0; BYTES].into_boxed_slice(),
        }
    }

    /// Where the script writes a piece of a timed score.
    pub fn inbox(&mut self) -> &mut [u8] {
        &mut self.inbox
    }

    /// Bytes counted against the room.
    pub fn used(&self) -> usize {
        let pieces: usize = self.pieces.values().map(|p| p.timed.bytes().len()).sum();
        let gone: usize = self.gone.iter().map(|bytes| bytes.len()).sum();
        let arriving = self.arriving.as_ref().map_or(0, |a| a.bytes.len());
        pieces + gone + arriving + self.tunes_bytes
    }

    /// Streams held: sounding, waiting, or idle.
    pub fn streams(&self) -> usize {
        self.made
    }

    /// The pieces held.
    pub fn pieces(&self) -> usize {
        self.pieces.len()
    }

    /// `piece`'s timed score begins to arrive: `len` bytes, and a stream of it takes `need`.
    /// A piece still arriving is given up. `false`: there is no room for it.
    pub fn begin(&mut self, piece: u32, len: usize, need: usize) -> bool {
        self.arriving = None;
        if len == 0 || !self.make_room(len) {
            return false;
        }
        self.arriving = Some(Arriving {
            piece,
            bytes: std::iter::repeat_n(0, len).collect(),
            written: 0,
            need: need.saturating_add(SLACK),
        });
        true
    }

    /// The first `count` bytes of the inbox, the next of the piece arriving. `false`: none is
    /// arriving, or they run past its end.
    pub fn write(&mut self, count: usize) -> bool {
        let Some(arriving) = &mut self.arriving else {
            return false;
        };
        let data = &self.inbox[..count.min(BYTES)];
        let end = arriving.written + data.len();
        match Arc::get_mut(&mut arriving.bytes) {
            Some(bytes) if end <= bytes.len() => {
                bytes[arriving.written..end].copy_from_slice(data);
                arriving.written = end;
                true
            }
            _ => false,
        }
    }

    /// The piece arriving is whole: checked, and kept in place of one under its number. Its
    /// number, or `Err` with it when it was not whole or not a timed score.
    pub fn end(&mut self) -> Result<u32, Option<u32>> {
        let arriving = self.arriving.take().ok_or(None)?;
        if arriving.written != arriving.bytes.len() {
            return Err(Some(arriving.piece));
        }
        let timed =
            TimedScore::new(Arc::clone(&arriving.bytes)).map_err(|_| Some(arriving.piece))?;
        let piece = Piece {
            timed,
            bytes: arriving.bytes,
            need: arriving.need,
        };
        if let Some(old) = self.pieces.insert(arriving.piece, piece) {
            self.let_go(old);
        }
        Ok(arriving.piece)
    }

    /// The piece is not played again: its bytes are freed once no stream holds them.
    pub fn forget(&mut self, piece: u32) {
        if let Some(old) = self.pieces.remove(&piece) {
            self.let_go(old);
        }
    }

    /// A stream of `piece` for a `Play`, from its start or from `at` (a performance joined in
    /// the middle; words no mark has are the start): an idle one of it started again in place,
    /// or a new one. `None`: no such piece, no room, or as many streams as are held.
    pub fn tune(&mut self, piece: u32, at: Option<Mark>) -> Option<Tune> {
        let at = at.and_then(|mark| ascmearc_music::seam::mark(mark.0));
        let (bytes, need) = {
            let held = self.pieces.get(&piece)?;
            (held.bytes.as_ptr(), held.need)
        };
        let of = |tune: &Tune| tune.stream.timed().bytes().as_ptr() == bytes;
        if let Some(index) = self.idle.iter().position(of) {
            let mut tune = self.idle.remove(index);
            match at {
                Some(mark) if tune.stream.reset_at(mark).is_ok() => {}
                _ => tune.stream.reset(),
            }
            tune.stream.set_mono(false);
            return Some(tune);
        }
        if !self.make_room(need) {
            return None;
        }
        if self.made >= TUNES && !self.drop_idle() {
            return None;
        }
        let timed = self.pieces.get(&piece)?.timed.clone();
        let stream = match at.and_then(|mark| MusicStream::at(timed.clone(), mark).ok()) {
            Some(stream) => Box::new(stream),
            None => Box::new(MusicStream::new(timed).ok()?),
        };
        self.made += 1;
        self.tunes_bytes += need;
        Some(Tune { stream, need })
    }

    /// A stream the mixer handed back (in `process()`): kept idle, not dropped. `Err` with it
    /// when there is no room to keep it, which the count of streams made rules out.
    pub fn left(&mut self, tune: Tune) -> Result<(), Tune> {
        if self.idle.len() == self.idle.capacity() {
            return Err(tune);
        }
        self.idle.push(tune);
        Ok(())
    }

    /// A stream that never reached the mixer, dropped (in a handler).
    pub fn drop_tune(&mut self, tune: Tune) {
        self.made -= 1;
        self.tunes_bytes -= tune.need;
        drop(tune);
    }

    /// Room for `bytes` more: idle streams dropped, oldest first, and freed pieces let go of,
    /// until it is there. `false`: it cannot be.
    fn make_room(&mut self, bytes: usize) -> bool {
        self.sweep();
        while self.used() + bytes > self.room {
            if !self.drop_idle() {
                return false;
            }
            self.sweep();
        }
        true
    }

    /// The oldest idle stream, dropped. `false`: there is none.
    fn drop_idle(&mut self) -> bool {
        if self.idle.is_empty() {
            return false;
        }
        let tune = self.idle.remove(0);
        self.drop_tune(tune);
        true
    }

    /// A piece let go of: its idle streams dropped, and its bytes kept while a stream holds them.
    fn let_go(&mut self, old: Piece) {
        let bytes = old.bytes.as_ptr();
        let mut index = 0;
        while index < self.idle.len() {
            if self.idle[index].stream.timed().bytes().as_ptr() == bytes {
                let tune = self.idle.remove(index);
                self.drop_tune(tune);
            } else {
                index += 1;
            }
        }
        // A stream that sounds keeps the bytes alive: they are kept, and counted, until it goes.
        drop(old.timed);
        if Arc::strong_count(&old.bytes) > 1 {
            self.gone.push(old.bytes);
        }
        self.sweep();
    }

    /// Pieces let go of that no stream holds any more, freed.
    fn sweep(&mut self) {
        self.gone.retain(|bytes| Arc::strong_count(bytes) > 1);
    }
}
