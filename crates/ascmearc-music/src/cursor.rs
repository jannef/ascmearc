//! The cursor (design §10.2): the index that walks a timed score, starting each note on its
//! sample, and the loop's turn.
//!
//! Each block: every note whose sample `origin + at` falls in the block is started at its
//! offset; when the pass's last sample is inside the block the cursor **turns** there, and
//! carries on with the next pass's first notes in the same block. The turn moves the origin by
//! `q` and the carry by `2r`, one more sample when the carry comes round, so pass `k`'s origin
//! is `floor((2 × (A + k × P) + Q) / 2Q)` exactly, and no number in it grows with `k`.
//!
//! It allocates nothing, asks nothing, and waits for nothing: a few integers, an index that
//! moves forward, and a comparison for each note that begins.

use ascmearc_score::time::{Seconds, samples};
use ascmearc_synth::{Crew, InTurn, Player};

use crate::Error;
use crate::timed::Timed;

/// Frames the cursor hands the player at once: within so few, a compiled piece starts at most
/// twice its pool of notes (a voice's life is at least its 7 ms tail, 56 samples at the lowest
/// rate), well within what the player holds of notes not yet begun.
const SUB: usize = 64;

/// Which part of the piece a place is in (design §11.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The lead and the first pass, counted from the stream's first frame.
    First,
    /// A later pass, counted from its origin.
    Later,
}

/// A stream's place: `frames` into its part, counted at `rate` (the rate the piece was timed
/// for). It names the same beat at any rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub part: Part,
    pub frames: u64,
    pub rate: u32,
}

impl Mark {
    /// As the seam's two words (design §11.1): the frames, then the rate with the part above it.
    pub fn words(self) -> [u64; 2] {
        let later = u64::from(self.part == Part::Later);
        [self.frames, u64::from(self.rate) | later << 32]
    }

    /// From [`Mark::words`]; `None` for words no mark has.
    pub fn from_words(words: [u64; 2]) -> Option<Mark> {
        let part = match words[1] >> 32 {
            0 => Part::First,
            1 => Part::Later,
            _ => return None,
        };
        Some(Mark {
            part,
            frames: words[0],
            rate: u32::try_from(words[1] & u64::from(u32::MAX)).ok()?,
        })
    }
}

/// The walk: see the module's documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// Samples rendered since the stream began (the player's count too).
    position: u64,
    /// The current pass's first sample, `O_k`.
    origin: u64,
    /// The remainder that makes `O_k` exact.
    carry: u128,
    /// The next note record.
    note: u32,
    /// 0 in the first part, then the passes after it.
    pass: u64,
}

impl Cursor {
    /// At the start of `timed`: its first origin and carry, from the header.
    pub fn new<B: AsRef<[u8]>>(timed: &Timed<B>) -> Cursor {
        let o = timed.origins();
        Cursor {
            position: 0,
            origin: o.origin,
            carry: o.carry,
            note: 0,
            pass: 0,
        }
    }

    /// At `mark`, on `player` (reset there): the stream's position is `samples(frames / rate)`
    /// of `timed`'s rate into the mark's part, and every note of the part that spans it is
    /// started at its true age. A later pass is counted from its own start, as a piece with no
    /// lead: the lead is not played again. A mark in the first part past its end, on a looped
    /// piece, is the time since the stream's first frame (a performance joined in the middle,
    /// #2457): it names the pass that time falls in ([`Origins::pass_of`]), counted as a later
    /// pass's mark is.
    ///
    /// [`Origins::pass_of`]: crate::Origins::pass_of
    pub fn at<B: AsRef<[u8]>>(
        timed: &Timed<B>,
        mark: Mark,
        player: &mut Player,
    ) -> Result<Cursor, Error> {
        let since = Seconds {
            num: i128::from(mark.frames),
            den: i128::from(mark.rate),
        };
        let mut place = samples(since, timed.rate())
            .and_then(|s| u64::try_from(s).ok())
            .ok_or_else(|| Error::new("a mark past the arithmetic"))?;
        let o = timed.origins();
        let mut part = mark.part;
        if part == Part::First && timed.looped() {
            let (pass, origin) = o.pass_of(place);
            if pass > 0 {
                (part, place) = (Part::Later, place - origin);
            }
        }
        let mut cursor = match part {
            Part::First => Cursor::new(timed),
            Part::Later if timed.looped() => Cursor {
                position: 0,
                origin: 0,
                carry: o.den,
                note: timed.body(),
                pass: 1,
            },
            Part::Later => return Err(Error::new("a later pass of a piece with no loop")),
        };
        cursor.position = place;
        player.reset_at(place);
        while cursor.note < timed.notes() {
            let begin = cursor.sample(timed);
            if begin >= i128::from(place) {
                break;
            }
            let life = i128::from(timed.life(cursor.note));
            if begin + life > i128::from(place) {
                let age = (i128::from(place) - begin) as u64;
                player.start(&timed.start(cursor.note, cursor.origin, age), 0);
            }
            cursor.note += 1;
        }
        Ok(cursor)
    }

    /// The sample of the next note.
    fn sample<B: AsRef<[u8]>>(&self, timed: &Timed<B>) -> i128 {
        i128::from(self.origin) + i128::from(timed.at(self.note))
    }

    /// The next `out.len() / 2` frames of `timed` from `player`: the notes that begin in them
    /// started, the passes turned, the frames rendered.
    pub fn block<B: AsRef<[u8]>>(
        &mut self,
        timed: &Timed<B>,
        player: &mut Player,
        out: &mut [f32],
    ) {
        self.block_with(timed, player, &mut InTurn(1), out);
    }

    /// [`Cursor::block`], the player's groups rendered by `crew` (`ascmearc_synth::crew`).
    pub fn block_with<B: AsRef<[u8]>, C: Crew<Timed<B>>>(
        &mut self,
        timed: &Timed<B>,
        player: &mut Player,
        crew: &mut C,
        out: &mut [f32],
    ) {
        for piece in out.chunks_mut(2 * SUB) {
            let frames = (piece.len() / 2) as u64;
            self.start(timed, player, frames);
            player.render_with(timed, crew, piece);
            self.position += frames;
        }
    }

    /// Starts the notes of the next `frames` samples, turning where a pass ends.
    fn start<B: AsRef<[u8]>>(&mut self, timed: &Timed<B>, player: &mut Player, frames: u64) {
        let end = i128::from(self.position + frames);
        loop {
            if self.note < timed.notes() {
                let begin = self.sample(timed);
                if begin < end {
                    let offset = (begin - i128::from(self.position)).max(0) as u32;
                    player.start(&timed.start(self.note, self.origin, 0), offset);
                    self.note += 1;
                    continue;
                }
                break;
            }
            if !timed.looped() {
                break;
            }
            let (next, carry) = timed.origins().turn(self.origin, self.carry);
            if i128::from(next) >= end {
                break;
            }
            self.origin = next;
            self.carry = carry;
            self.note = timed.body();
            self.pass += 1;
        }
    }

    /// Samples rendered since the stream began.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// The current pass's origin.
    pub fn origin(&self) -> u64 {
        self.origin
    }

    /// The current pass: 0 for the first part.
    pub fn pass(&self) -> u64 {
        self.pass
    }

    /// Where the cursor has got to, in `rate`'s frames.
    pub fn mark(&self, rate: u32) -> Mark {
        if self.pass == 0 {
            Mark {
                part: Part::First,
                frames: self.position,
                rate,
            }
        } else {
            Mark {
                part: Part::Later,
                frames: self.position.saturating_sub(self.origin),
                rate,
            }
        }
    }
}
