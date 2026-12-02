//! The worklet's side (docs/design/audio.md §6.6): the engine's [`Mixer`] in the
//! `AudioWorklet`, the web's audio thread. It holds its buffers in a [`Region`] of its fixed
//! memory, takes the page's commands as words ([`wire`]), and makes the device's frames a
//! render quantum at a time, planar, for the processor's script to copy out.
//!
//! **It is the desktop's callback, moved.** Between two quanta the script hands it what came
//! on its ports, in the order it came: a buffer's pieces and its adoption, a forget (from the
//! worker), and the commands (from the page). Then [`Worklet::process`] mixes, and what the
//! mixer let go of comes back with its name: the place is freed here, and the worker is told
//! ([`Heard`]), as the desktop's garbage ring tells the set-up thread. After [`Worklet::new`]
//! nothing here allocates.

use crate::region::Region;
use ascmearc_engine::audio::{Garbage, MISSES, Mixer, REFUSALS, Supply, TABLE, cache_bytes, wire};
use ascmearc_engine::frontend::{Mark, Stream};

/// The frames of one render quantum: what the browser asks of a processor at a time.
pub const QUANTUM: usize = 128;

/// The words of commands one call takes: a frame's worth, the desktop's command ring
/// (1024 commands) at the longest command's length.
pub const COMMAND_WORDS: usize = 1024 * wire::LONGEST;

/// The samples of one piece of a buffer: 64 KiB.
pub const PIECE: usize = 16 * 1024;

/// News for the worker: a kind word and a buffer's number, a pair for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Heard {
    /// The buffer's place is free again: the mixer let it go (it was forgotten).
    Freed = 1,
    /// The mixer did not take the buffer (a number or a shape it refuses): not sent again for
    /// this set.
    Refused = 2,
    /// There was no place for it (or no room for the mixer to take it now): it may be sent
    /// again, as a missed buffer is.
    NoRoom = 3,
    /// A play found no buffer under the number.
    Missed = 4,
}

impl Heard {
    pub fn of(word: u32) -> Option<Heard> {
        [Heard::Freed, Heard::Refused, Heard::NoRoom, Heard::Missed]
            .into_iter()
            .find(|&heard| heard as u32 == word)
    }
}

/// The most news one quantum can make: everything the mixer can hand back, and every miss.
const NEWS: usize = 2 * (TABLE + REFUSALS + MISSES);

/// A buffer whose pieces are arriving.
#[derive(Clone, Copy, Debug)]
struct Pending {
    number: u32,
    start: usize,
    len: usize,
    written: usize,
}

/// The worklet's stream handle: it takes no streams yet (the web's music is later), so its
/// mixer's slots stay empty and no stream can come back as garbage.
#[derive(Debug)]
pub enum NoStream {}

impl Stream for NoStream {
    fn render(&mut self, _out: &mut [f32]) -> bool {
        match *self {}
    }

    fn set(&mut self, _control: u16, _value: f32) {
        match *self {}
    }

    fn mark(&self) -> Mark {
        match *self {}
    }
}

/// The worklet's state.
#[derive(Debug)]
pub struct Worklet {
    mixer: Mixer<&'static [f32], NoStream>,
    region: Region,
    channels: usize,
    /// Where the script puts a batch of commands.
    commands: Box<[u32]>,
    /// Where the script puts a piece of a buffer.
    piece: Box<[f32]>,
    pending: Option<Pending>,
    /// A quantum, interleaved as the mixer makes it.
    interleaved: Box<[f32]>,
    /// The same, planar: each channel's [`QUANTUM`] frames in turn.
    out: Box<[f32]>,
    /// Pairs of a [`Heard`] and a number, for the worker.
    news: Vec<u32>,
}

impl Worklet {
    /// The worklet for a context at `rate` with `channels` output channels, its region the
    /// cache's cap at that rate: everything it will ever use. `None` for a rate or a channel
    /// count the mixer does not take.
    pub fn new(rate: u32, channels: usize, cache_mb: f32) -> Option<Worklet> {
        let mixer = Mixer::new(rate, channels)?;
        let samples = cache_bytes(cache_mb, rate) / size_of::<f32>();
        Some(Worklet {
            mixer,
            // A place for every buffer the table holds, and one arriving.
            region: Region::new(samples, TABLE + REFUSALS + 1),
            channels,
            commands: vec![0; COMMAND_WORDS].into_boxed_slice(),
            piece: vec![0.0; PIECE].into_boxed_slice(),
            pending: None,
            interleaved: vec![0.0; QUANTUM * channels].into_boxed_slice(),
            out: vec![0.0; QUANTUM * channels].into_boxed_slice(),
            news: Vec::with_capacity(NEWS),
        })
    }

    pub fn mixer(&self) -> &Mixer<&'static [f32], NoStream> {
        &self.mixer
    }

    pub fn region(&self) -> &Region {
        &self.region
    }

    /// Where the script writes a batch of commands ([`Worklet::commands`] reads them).
    pub fn command_inbox(&mut self) -> &mut [u32] {
        &mut self.commands
    }

    /// Where the script writes a piece of a buffer ([`Worklet::piece`] takes it).
    pub fn piece_inbox(&mut self) -> &mut [f32] {
        &mut self.piece
    }

    /// The first `len` words of the command inbox, done in order. How many commands.
    pub fn commands(&mut self, len: usize) -> usize {
        let words = &self.commands[..len.min(COMMAND_WORDS)];
        let mixer = &mut self.mixer;
        wire::read_all(words, |command| mixer.command(command))
    }

    /// A buffer of `len` samples begins to arrive under `number`: a place is taken for it. A
    /// buffer still arriving is given up. `false`: there is no place (the worker hears
    /// [`Heard::NoRoom`]).
    pub fn place(&mut self, number: u32, len: usize) -> bool {
        if let Some(pending) = self.pending.take() {
            self.region.cancel(pending.start);
        }
        match self.region.take(len) {
            Some(start) if (number as usize) < TABLE => {
                self.pending = Some(Pending {
                    number,
                    start,
                    len,
                    written: 0,
                });
                true
            }
            Some(start) => {
                self.region.cancel(start);
                self.tell(Heard::Refused, number);
                false
            }
            None => {
                self.tell(Heard::NoRoom, number);
                false
            }
        }
    }

    /// The first `count` samples of the piece inbox, the next of the buffer arriving. `false`:
    /// none is arriving, or they run past its end.
    pub fn piece(&mut self, count: usize) -> bool {
        let Some(pending) = &mut self.pending else {
            return false;
        };
        let data = &self.piece[..count.min(PIECE)];
        if !self.region.write(pending.start, pending.written, data) {
            return false;
        }
        pending.written += data.len();
        true
    }

    /// The buffer arriving is whole: the mixer is handed it, `channels` planes and the feed's
    /// if `lfe`. `false`: none was arriving, it is not whole, or the mixer has no room to take
    /// one now (the worker hears [`Heard::NoRoom`]).
    pub fn adopt(&mut self, channels: u8, lfe: bool) -> bool {
        let Some(pending) = self.pending.take() else {
            return false;
        };
        if pending.written != pending.len || !self.mixer.can_supply() {
            self.region.cancel(pending.start);
            self.tell(Heard::NoRoom, pending.number);
            return false;
        }
        let Some(samples) = self.region.adopt(pending.start) else {
            return false;
        };
        let supply = Supply::Buffer {
            number: pending.number,
            channels,
            lfe,
            samples,
        };
        match self.mixer.supply(supply) {
            Ok(()) => true,
            // Cannot happen by `can_supply`: the place is freed, the worker may send it again.
            Err(_) => {
                self.region.release(samples);
                self.tell(Heard::NoRoom, pending.number);
                false
            }
        }
    }

    /// The worker forgets the buffer: it plays no more, and its place is freed once no voice
    /// reads it.
    pub fn forget(&mut self, number: u32) {
        // A forget never comes back: the mixer counts one it cannot do.
        let _ = self.mixer.supply(Supply::Forget { number });
    }

    /// Makes the next `frames` (at most a quantum) into [`Worklet::out`], then takes back what
    /// the mixer let go of. How many words of news there are.
    pub fn process(&mut self, frames: usize) -> usize {
        let frames = frames.min(QUANTUM);
        let channels = self.channels;
        let interleaved = &mut self.interleaved[..frames * channels];
        self.mixer.process(interleaved);
        for (frame, samples) in interleaved.chunks_exact(channels).enumerate() {
            for (channel, &sample) in samples.iter().enumerate() {
                self.out[channel * QUANTUM + frame] = sample;
            }
        }
        let (region, news) = (&mut self.region, &mut self.news);
        self.mixer.garbage(|item| {
            if news.len() + 2 > news.capacity() {
                return Err(item);
            }
            let (heard, number, samples) = match item {
                Garbage::Buffer { number, samples } => (Heard::Freed, number, samples),
                Garbage::Refused { number, samples } => (Heard::Refused, number, samples),
                Garbage::Stream { stream, .. } => match stream {},
            };
            region.release(samples);
            news.extend([heard as u32, number]);
            Ok(())
        });
        self.mixer.misses(|number| {
            let room = news.len() + 2 <= news.capacity();
            if room {
                news.extend([Heard::Missed as u32, number]);
            }
            room
        });
        self.news.len()
    }

    /// The last quantum, planar: channel `c`'s frames are `[c * QUANTUM..][..frames]`.
    pub fn out(&self) -> &[f32] {
        &self.out
    }

    /// The news since [`Worklet::news_taken`]: pairs of a [`Heard`] and a number.
    pub fn news(&self) -> &[u32] {
        &self.news
    }

    pub fn news_taken(&mut self) {
        self.news.clear();
    }

    fn tell(&mut self, heard: Heard, number: u32) {
        if self.news.len() + 2 <= self.news.capacity() {
            self.news.extend([heard as u32, number]);
        }
    }
}
