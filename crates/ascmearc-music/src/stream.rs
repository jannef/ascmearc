//! The stream (design §10.3): a timed score, its cursor, and a player, together. It is what
//! the seam's `Stream` wraps (in the client's maker, M5; in `mixed_tests.rs`, the engine's
//! mixer): [`MusicStream::render`] is the cursor's block, and [`MusicStream::set`] takes the
//! one control music has, mono.
//!
//! - **It says when it has ended**: a looped piece never does; one with no loop once its last
//!   voice's tail is over.
//! - **A hold above 1 writes each frame that many times** (design §11.5), counted from the
//!   stream's first frame and not from a block's, so a block's edge anywhere changes nothing:
//!   the output is the piece at the lower rate with each frame repeated, bit for bit.
//! - **Made whole off the audio thread** ([`MusicStream::new`], [`MusicStream::at`]: the pool
//!   allocated); **started again in place** by [`MusicStream::reset`], which allocates nothing.
//!   `render`, `set`, and `reset` allocate nothing, free nothing, and lock nothing.

use ascmearc_synth::Player;

use crate::Error;
use crate::cursor::{Cursor, Mark};
use crate::timed::Timed;

/// Frames of the lower rate made at once under a hold: the stack's scratch.
const HELD: usize = 256;

/// The control that reads every pan as 0: any value but 0 is on.
pub const MONO: u16 = 0;

/// A piece sounding: see the module's documentation.
#[derive(Debug)]
pub struct MusicStream<B: AsRef<[u8]>> {
    timed: Timed<B>,
    cursor: Cursor,
    player: Player,
    /// The frame being held, and the copies of it still to write.
    frame: [f32; 2],
    copies: u32,
}

impl<B: AsRef<[u8]>> MusicStream<B> {
    /// A stream of `timed` from its start: its player made.
    pub fn new(timed: Timed<B>) -> Result<MusicStream<B>, Error> {
        let player = Player::new(&timed.setup()?, timed.rate())?;
        Ok(MusicStream {
            cursor: Cursor::new(&timed),
            timed,
            player,
            frame: [0.0; 2],
            copies: 0,
        })
    }

    /// A stream of `timed` from `mark` (design §11.6): the same beat, at `timed`'s rate, with
    /// the notes that span it sounding at their true age. A scan of the notes, made where the
    /// stream is made.
    pub fn at(timed: Timed<B>, mark: Mark) -> Result<MusicStream<B>, Error> {
        let mut player = Player::new(&timed.setup()?, timed.rate())?;
        let cursor = Cursor::at(&timed, mark, &mut player)?;
        Ok(MusicStream {
            cursor,
            timed,
            player,
            frame: [0.0; 2],
            copies: 0,
        })
    }

    /// From the start again, every voice free. No allocation; the work is bounded by the pool.
    pub fn reset(&mut self) {
        self.cursor = Cursor::new(&self.timed);
        self.player.reset();
        self.copies = 0;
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
            self.cursor.block(&self.timed, &mut self.player, out);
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
            self.cursor.block(&self.timed, &mut self.player, made);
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
        self.more()
    }

    fn more(&self) -> bool {
        self.timed.looped() || self.cursor.position() < self.timed.end()
    }

    /// A control: [`MONO`] (every pan read as 0, from the next block). Others do nothing.
    pub fn set(&mut self, control: u16, value: f32) {
        if control == MONO {
            self.player.set_mono(value != 0.0);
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
