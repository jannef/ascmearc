//! The stream (design §10.3): a timed score, its cursor, and a player, together. It is what
//! the seam's `Stream` wraps (in the client's maker, M5; in `mixed_tests.rs`, the engine's
//! mixer): [`MusicStream::render`] is the cursor's block, and [`MusicStream::set`] takes its
//! controls: mono, and a piece placed in the world's balance and muffle ([`PAN`], [`MUFFLE`]:
//! `ascmearc_synth::place`, #2457), which a stream never placed leaves untouched, bit for bit.
//!
//! - **It says when it has ended**: a looped piece never does; one with no loop once its last
//!   voice's tail is over.
//! - **A hold above 1 writes each frame that many times** (design §11.5), counted from the
//!   stream's first frame and not from a block's, so a block's edge anywhere changes nothing:
//!   the output is the piece at the lower rate with each frame repeated, bit for bit.
//! - **Made whole off the audio thread** ([`MusicStream::new`], [`MusicStream::at`]: the pool
//!   allocated); **started again in place** by [`MusicStream::reset`], which allocates nothing.
//!   `render`, `set`, and `reset` allocate nothing, free nothing, and lock nothing.
//! - **Its voices are rendered by a crew** (`ascmearc_synth::crew`): [`InTurn`], one group on
//!   the caller's thread, unless it is made [`MusicStream::with_crew`] (the desktop's
//!   [`Band`](crate::band::Band) of threads, when the stream is rendered ahead of the audio
//!   thread). The same bits either way.

use ascmearc_synth::place::Placer;
use ascmearc_synth::{Crew, InTurn, Player};

use crate::Error;
use crate::cursor::{Cursor, Mark};
use crate::timed::Timed;

/// Frames of the lower rate made at once under a hold: the stack's scratch.
const HELD: usize = 256;

/// The control that reads every pan as 0: any value but 0 is on.
pub const MONO: u16 = 0;

/// The control that places the stream left or right: −1 to 1, a balance (a piece placed in the
/// world, #2457). 0, the middle, is where every stream starts.
pub const PAN: u16 = 1;

/// The control that muffles the stream: a low-pass's corner in Hz, as a muffled sound's
/// (a piece heard through a door, #2457); 0, where every stream starts, is none.
pub const MUFFLE: u16 = 2;

/// A piece sounding: see the module's documentation.
#[derive(Debug)]
pub struct MusicStream<B: AsRef<[u8]>, C = InTurn> {
    timed: Timed<B>,
    cursor: Cursor,
    player: Player,
    crew: C,
    /// The frame being held, and the copies of it still to write.
    frame: [f32; 2],
    copies: u32,
    /// Its balance and muffle ([`PAN`], [`MUFFLE`]), at the device's rate.
    placer: Placer,
}

impl<B: AsRef<[u8]>> MusicStream<B> {
    /// A stream of `timed` from its start: its player made.
    pub fn new(timed: Timed<B>) -> Result<MusicStream<B>, Error> {
        MusicStream::with_crew(timed, None, InTurn(1))
    }

    /// A stream of `timed` from `mark` (design §11.6): the same beat, at `timed`'s rate, with
    /// the notes that span it sounding at their true age. A scan of the notes, made where the
    /// stream is made.
    pub fn at(timed: Timed<B>, mark: Mark) -> Result<MusicStream<B>, Error> {
        MusicStream::with_crew(timed, Some(mark), InTurn(1))
    }
}

impl<B: AsRef<[u8]>, C: Crew<Timed<B>>> MusicStream<B, C> {
    /// A stream of `timed` from its start, or from `mark` ([`MusicStream::at`]), whose
    /// player's groups `crew` renders: as many groups as it renders at once.
    pub fn with_crew(timed: Timed<B>, mark: Option<Mark>, crew: C) -> Result<Self, Error> {
        let mut player = Player::new_in(&timed.setup()?, timed.rate(), crew.groups())?;
        let cursor = match mark {
            None => Cursor::new(&timed),
            Some(mark) => Cursor::at(&timed, mark, &mut player)?,
        };
        let placer = Placer::new(timed.rate().saturating_mul(timed.hold()));
        Ok(MusicStream {
            placer,
            cursor,
            timed,
            player,
            crew,
            frame: [0.0; 2],
            copies: 0,
        })
    }

    /// From the start again, every voice free. No allocation; the work is bounded by the pool.
    pub fn reset(&mut self) {
        self.cursor = Cursor::new(&self.timed);
        self.player.reset();
        self.copies = 0;
        self.placer.reset();
    }

    /// From `mark` again ([`MusicStream::at`]), every voice free, in the middle and unmuffled:
    /// what [`MusicStream::reset`] is for a start. No allocation; the scan of the notes is as
    /// long as the part the mark is in.
    pub fn reset_at(&mut self, mark: Mark) -> Result<(), Error> {
        self.reset();
        self.cursor = Cursor::at(&self.timed, mark, &mut self.player)?;
        Ok(())
    }

    /// The next frames at the device's rate, stereo and interleaved. Returns whether more is to
    /// come; once it says no, the rest of the piece is silence.
    ///
    /// # Panics
    ///
    /// If `out`'s length is odd.
    pub fn render(&mut self, out: &mut [f32]) -> bool {
        assert!(out.len().is_multiple_of(2), "two channels, interleaved");
        let hold = self.timed.hold();
        if hold == 1 {
            (self.cursor).block_with(&self.timed, &mut self.player, &mut self.crew, out);
            self.crew.rest();
            self.placer.process(out);
            return self.more();
        }
        let frames = out.len() / 2;
        let mut done = 0;
        while done < frames {
            if self.copies > 0 {
                out[2 * done..2 * done + 2].copy_from_slice(&self.frame);
                self.copies -= 1;
                done += 1;
                continue;
            }
            let want = (frames - done).div_ceil(hold as usize).min(HELD);
            let mut scratch = [0.0_f32; 2 * HELD];
            let made = &mut scratch[..2 * want];
            (self.cursor).block_with(&self.timed, &mut self.player, &mut self.crew, made);
            for pair in made.as_chunks::<2>().0 {
                self.frame = *pair;
                self.copies = hold;
                while self.copies > 0 && done < frames {
                    out[2 * done..2 * done + 2].copy_from_slice(&self.frame);
                    self.copies -= 1;
                    done += 1;
                }
            }
        }
        self.crew.rest();
        self.placer.process(out);
        self.more()
    }

    fn more(&self) -> bool {
        self.timed.looped() || self.cursor.position() < self.timed.end()
    }

    /// A control, from the next block: [`MONO`] (every pan read as 0), [`PAN`], [`MUFFLE`].
    /// Others do nothing.
    pub fn set(&mut self, control: u16, value: f32) {
        match control {
            MONO => self.player.set_mono(value != 0.0),
            PAN => self.placer.pan(f64::from(value)),
            MUFFLE => self.placer.muffle(f64::from(value)),
            _ => {}
        }
    }

    /// Where the stream has got to (design §11.6).
    pub fn mark(&self) -> Mark {
        self.cursor.mark(self.timed.rate())
    }

    /// The timed score.
    pub fn timed(&self) -> &Timed<B> {
        &self.timed
    }

    /// The cursor.
    pub fn cursor(&self) -> &Cursor {
        &self.cursor
    }

    /// The voices sounding now.
    pub fn sounding(&self) -> usize {
        self.player.sounding()
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
