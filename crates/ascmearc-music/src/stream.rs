//! The stream: a timed score, its cursor, and a player, together, what a program's audio
//! callback or mixer wraps. [`MusicStream::render`] is the cursor's block, and its setters take
//! mono ([`MusicStream::set_mono`]) and a piece placed in a scene, its balance and muffle
//! ([`MusicStream::set_pan`], [`MusicStream::set_muffle`]: `ascmearc_synth::place`), which a
//! stream never placed leaves untouched, bit for bit.
//!
//! - **It says when it has ended**: a looped piece never does; one with no loop once its last
//!   voice's tail is over, and its hall's.
//! - **A rate divisor above 1 writes each frame that many times** ([`TimedScore::rate_divisor`],
//!   the hold), counted from the stream's first frame and not from a block's, so a block's edge
//!   anywhere changes nothing: the output is the piece at the lower rate with each frame
//!   repeated, bit for bit.
//! - **A piece with a hall** has **rears**: four samples a frame, the front as ever and then the
//!   hall's left and right, the synthesiser's [`Hall`] fed the front's mid at the timed rate
//!   (under a hold, before the frame is repeated). The front is the same bits as the piece's
//!   without a hall.
//! - **Made whole off the audio thread** ([`MusicStream::new`], [`MusicStream::at`]: the pool
//!   allocated, and the hall's lines); **started again in place** by [`MusicStream::reset`],
//!   which allocates nothing. `render`, the setters, and `reset` allocate nothing, free nothing, and
//!   lock nothing.
//! - **Its voices are rendered by a crew** (`ascmearc_synth::crew`): [`InTurn`], one group on
//!   the caller's thread, unless it is made [`MusicStream::with_crew`] (a
//!   [`Band`](crate::band::Band) of threads, when the stream is rendered ahead of the audio
//!   thread). The same bits either way.

use ascmearc_synth::place::Placer;
use ascmearc_synth::{Crew, Hall, InTurn, Player};

use crate::Error;
use crate::cursor::{At, Cursor, Event, Mark};
use crate::program::Program;
use crate::timed::TimedScore;

/// Frames of the lower rate made at once under a hold or for a hall: the stack's scratch.
const HELD: usize = 256;

/// A piece sounding: see the module's documentation.
#[derive(Debug)]
pub struct MusicStream<B: AsRef<[u8]>, C = InTurn> {
    program: Program<B>,
    cursor: Cursor,
    player: Player,
    crew: C,
    /// The hall, and the samples it rings on for after the piece's end.
    hall: Option<(Hall, u64)>,
    /// The frame being held (its rears too, with a hall), and the copies of it still to write.
    frame: [f32; 4],
    copies: u32,
    /// Its balance and muffle ([`MusicStream::set_pan`], [`MusicStream::set_muffle`]), at the
    /// device's rate.
    placer: Placer,
}

impl<B: AsRef<[u8]>> MusicStream<B> {
    /// A stream of `timed` from its start: its player made.
    pub fn new(timed: TimedScore<B>) -> Result<MusicStream<B>, Error> {
        MusicStream::with_crew(timed, None, InTurn(1))
    }

    /// A stream of `timed` from `mark`: the same beat, at `timed`'s rate, with the notes that
    /// span it sounding at their true age. A scan of the notes, made where the stream is made.
    /// Its hall starts from silence.
    pub fn at(timed: TimedScore<B>, mark: Mark) -> Result<MusicStream<B>, Error> {
        MusicStream::with_crew(timed, Some(mark), InTurn(1))
    }
}

impl<B: AsRef<[u8]>, C: Crew<Program<B>>> MusicStream<B, C> {
    /// A stream of `timed` from its start, or from `mark` ([`MusicStream::at`]), whose
    /// player's groups `crew` renders: as many groups as it renders at once.
    pub fn with_crew(timed: TimedScore<B>, mark: Option<Mark>, crew: C) -> Result<Self, Error> {
        MusicStream::of(Program::one(timed)?, mark.map(|mark| (0, mark)), 0, crew)
    }

    /// A stream of `program` from the start of its first piece, or from `mark` in the piece of
    /// that number, read `horizon` samples (at the timed rate) ahead of what is heard: how long before
    /// a seam what follows is settled ([`MusicStream::follow`]), and how far a singer sees
    /// ([`MusicStream::ahead`]).
    pub fn of(
        program: Program<B>,
        mark: Option<(usize, Mark)>,
        horizon: u64,
        crew: C,
    ) -> Result<Self, Error> {
        let timed = program.first();
        let mut player = Player::new_in(&program.setup()?, timed.rate(), crew.groups())?;
        let mut cursor = Cursor::new(&program, horizon);
        if let Some(mark) = mark {
            cursor.seek(&program, mark, &mut player)?;
        }
        let placer = Placer::new(timed.rate().saturating_mul(timed.rate_divisor()));
        let rate = f64::from(timed.rate());
        let hall =
            (timed.hall()).map(|reverb| (Hall::new(&reverb, rate), Hall::tail(&reverb, rate)));
        Ok(MusicStream {
            placer,
            cursor,
            program,
            player,
            crew,
            hall,
            frame: [0.0; 4],
            copies: 0,
        })
    }

    /// From the start again, every voice free and the hall silent. No allocation; the work is
    /// bounded by the pool and the hall's lines.
    pub fn reset(&mut self) {
        self.cursor.restart(&self.program, 0);
        self.player.reset();
        if let Some((hall, _)) = &mut self.hall {
            hall.clear();
        }
        self.copies = 0;
        self.placer.reset();
    }

    /// From `mark` again ([`MusicStream::at`]), every voice free, in the middle and unmuffled:
    /// what [`MusicStream::reset`] is for a start. No allocation; the scan of the notes is as
    /// long as the part the mark is in.
    pub fn reset_at(&mut self, mark: Mark) -> Result<(), Error> {
        self.reset();
        (self.cursor).seek(&self.program, (0, mark), &mut self.player)
    }

    /// Whether its frames carry the hall's rears: four samples a frame, else two.
    pub fn rears(&self) -> bool {
        self.hall.is_some()
    }

    /// The next frames at the device's rate, interleaved: stereo, or four samples a frame with
    /// [`MusicStream::rears`]. Returns whether more is to come; once it says no, the rest of
    /// the piece is silence.
    ///
    /// # Panics
    ///
    /// If `out`'s length is not a whole number of frames.
    pub fn render(&mut self, out: &mut [f32]) -> bool {
        let width = if self.rears() { 4 } else { 2 };
        assert!(out.len().is_multiple_of(width), "whole frames, interleaved");
        let hold = self.program.first().rate_divisor();
        if hold == 1 && self.hall.is_none() {
            (self.cursor).block_with(&self.program, &mut self.player, &mut self.crew, out);
            self.crew.rest();
            self.placer.process(out);
            return self.more();
        }
        let frames = out.len() / width;
        let mut done = 0;
        while done < frames {
            if self.copies > 0 {
                out[width * done..width * (done + 1)].copy_from_slice(&self.frame[..width]);
                self.copies -= 1;
                done += 1;
                continue;
            }
            let want = (frames - done).div_ceil(hold as usize).min(HELD);
            let mut scratch = [0.0_f32; 2 * HELD];
            let made = &mut scratch[..2 * want];
            (self.cursor).block_with(&self.program, &mut self.player, &mut self.crew, made);
            for &[left, right] in made.as_chunks::<2>().0 {
                let [rear_left, rear_right] = match &mut self.hall {
                    Some((hall, _)) => {
                        let (a, b) = hall.tick(0.5 * (f64::from(left) + f64::from(right)));
                        [a as f32, b as f32]
                    }
                    None => [0.0; 2],
                };
                self.frame = [left, right, rear_left, rear_right];
                self.copies = hold;
                while self.copies > 0 && done < frames {
                    out[width * done..width * (done + 1)].copy_from_slice(&self.frame[..width]);
                    self.copies -= 1;
                    done += 1;
                }
            }
        }
        self.crew.rest();
        // A placed piece's front; a hall's rears are the room's, left as they are.
        self.placer.process_frames(out, width);
        self.more()
    }

    fn more(&self) -> bool {
        let tail = self.hall.as_ref().map_or(0, |&(_, tail)| tail);
        (self.cursor.end(&self.program))
            .is_none_or(|end| self.cursor.position() < end.saturating_add(tail))
    }

    /// The piece to go into at the next seam that leads to it; `None`, what the seams do by
    /// themselves. It may be said, and said otherwise, until the reader is at the seam: the horizon
    /// before [`Program::commit`]'s place is heard. Said later, it waits for the next such seam.
    pub fn follow(&mut self, piece: Option<usize>) {
        self.cursor.follow(piece);
    }

    /// What has been read ahead and is not heard yet, in order.
    pub fn ahead(&self) -> impl Iterator<Item = &Event> {
        self.cursor.ahead()
    }

    /// The piece and pass heard now, and the samples rendered since the stream began.
    pub fn now(&self) -> (At, u64) {
        (self.cursor.now(), self.cursor.position())
    }

    /// What it plays.
    pub fn program(&self) -> &Program<B> {
        &self.program
    }

    /// Mono or not, from the next block: mono reads every pan of the piece as 0.
    pub fn set_mono(&mut self, mono: bool) {
        self.player.set_mono(mono);
    }

    /// The stream placed left or right, from the next block: a balance from −1 (left) to 1
    /// (right), held to that range, and a number that is not finite is the middle; 0, the
    /// middle, is where every stream starts, and leaves its bits untouched.
    pub fn set_pan(&mut self, pan: f64) {
        self.placer.pan(pan);
    }

    /// The stream muffled, from the next block: a low-pass's corner in Hz, held to the
    /// synthesiser's range for a muffle (a piece heard through a door); 0 (or below, or a number
    /// that is not finite), where every stream starts, is none.
    pub fn set_muffle(&mut self, corner: f64) {
        self.placer.muffle(corner);
    }

    /// Where the stream has got to.
    pub fn mark(&self) -> Mark {
        self.cursor.mark(self.program.first().rate())
    }

    /// The timed score: the first piece's.
    pub fn timed(&self) -> &TimedScore<B> {
        self.program.first()
    }

    /// The cursor.
    #[cfg(test)]
    pub(crate) fn cursor(&self) -> &Cursor {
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
