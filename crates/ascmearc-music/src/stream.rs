//! The stream: a timed score, its cursor, and a player, together, what a program's audio
//! callback or mixer wraps. [`MusicStream::render`] is the cursor's block, and its setters take
//! mono ([`MusicStream::set_mono`]) and a piece placed in a scene, its balance, muffle, and level
//! ([`MusicStream::set_pan`], [`MusicStream::set_muffle`], [`MusicStream::set_level`]:
//! `ascmearc_synth::place`), which a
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
//! - **What networks sing or play of it** is silent unless the stream is given its artists
//!   ([`MusicStream::sung_by`]). Then `render`, `reset`, and `reset_at` allocate and free, and all of them
//!   belong on a thread that works ahead
//!   ([`crate::chorus`]).
//! - **Networks begin before the first beat** where one sings or plays on it: a voice is heard a little before
//!   its note. Such a stream begins as much earlier as its first breaths need, and until its first beat
//!   nothing else sounds. No other stream does: not one without its artists, nor one
//!   from a mark in the middle; and what a scene has so soon after a line sounds in the scene before it
//!   ([`crate::scenes`]), as a loop's later passes begin in the one before.
//! - **Its voices are rendered by a crew** (`ascmearc_synth::crew`): [`InTurn`], one group on
//!   the caller's thread, unless it is made [`MusicStream::with_crew`] (a
//!   [`Band`](crate::band::Band) of threads, when the stream is rendered ahead of the audio
//!   thread). The same bits either way.

use ascmearc_synth::place::Placer;
use ascmearc_synth::{Crew, Hall, InTurn, Player};

use crate::Error;
use crate::chorus::{Cast, Chorus};
use crate::cursor::{Cursor, Mark};
use crate::timed::TimedScore;

/// Frames of the lower rate made at once under a hold or for a hall: the stack's scratch.
const HELD: usize = 256;

/// A piece sounding: see the module's documentation.
#[derive(Debug)]
pub struct MusicStream<B: AsRef<[u8]>, C = InTurn> {
    timed: TimedScore<B>,
    cursor: Cursor,
    player: Player,
    crew: C,
    chorus: Option<Chorus>,
    /// Samples to come before the cursor's first: see [`Chorus::opening`].
    opening: u64,
    /// See [`MusicStream::set_mono`]; for the chorus.
    mono: bool,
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

impl<B: AsRef<[u8]>, C: Crew<TimedScore<B>>> MusicStream<B, C> {
    /// A stream of `timed` from its start, or from `mark` ([`MusicStream::at`]), whose
    /// player's groups `crew` renders: as many groups as it renders at once.
    pub fn with_crew(timed: TimedScore<B>, mark: Option<Mark>, crew: C) -> Result<Self, Error> {
        let mut player = Player::new_in(&timed.setup()?, timed.rate(), crew.groups())?;
        let cursor = match mark {
            None => Cursor::new(&timed),
            Some(mark) => Cursor::at(&timed, mark, &mut player)?,
        };
        let placer = Placer::new(timed.rate().saturating_mul(timed.rate_divisor()));
        let rate = f64::from(timed.rate());
        let hall =
            (timed.hall()).map(|reverb| (Hall::new(&reverb, rate), Hall::tail(&reverb, rate)));
        Ok(MusicStream {
            placer,
            cursor,
            timed,
            player,
            crew,
            chorus: None,
            opening: 0,
            mono: false,
            hall,
            frame: [0.0; 4],
            copies: 0,
        })
    }

    /// The stream with its networks' voices, sung and played by the `cast`. Refused where the piece names
    /// one that is not in it.
    ///
    /// From then on a block may take long, the first above all, unless [`MusicStream::ready`] was asked:
    /// a breath that sounds there is performed and made in it.
    pub fn sung_by(mut self, cast: Cast) -> Result<Self, Error> {
        self.chorus = Chorus::new(&self.timed, cast, None)?;
        self.place_chorus();
        Ok(self)
    }

    /// [`MusicStream::sung_by`], the breaths made by the threads of `workshop`: the same bits. A block
    /// takes long only where it must wait for them.
    #[cfg(feature = "std")]
    pub fn sung_with(mut self, cast: Cast, workshop: &crate::Workshop) -> Result<Self, Error> {
        self.chorus = Chorus::new(&self.timed, cast, workshop.hands())?;
        self.place_chorus();
        Ok(self)
    }

    /// Does one piece of the work that the networks' voices need before the next `frames` at the device's
    /// rate, and says whether none is left: [`MusicStream::render`] would do all of it in its first
    /// block. In a `hurry` it does not wait for the breaths that are not there yet. From then on no block
    /// does, until the stream is put elsewhere: what is late comes in when it is there, from where the
    /// music is. A voice without words that is in the middle of a passage begins there too, so its samples
    /// are not those of a stream that has played all of it.
    pub fn ready(&mut self, frames: usize, hurry: bool) -> bool {
        let frames = frames.div_ceil(self.timed.rate_divisor() as usize);
        (self.chorus.as_mut()).is_none_or(|chorus| chorus.ready(&self.timed, frames, hurry))
    }

    /// Does one piece of the work on a breath that is late, and says whether there was any: for when there
    /// is time to spare. A workshop's threads do it by themselves.
    pub fn late_work(&mut self) -> bool {
        self.chorus.as_mut().is_some_and(Chorus::late_work)
    }

    /// How many voices of the networks fell silent for want of time since it was last asked.
    pub fn lost(&mut self) -> u64 {
        self.chorus.as_mut().map_or(0, Chorus::lost)
    }

    /// The last change of how many play a voice, if there was one since it was last asked: how many now, 0
    /// where even one is too many ([`MusicStream::overtaxed`]), and the seconds that were made ahead of the
    /// breath that had the least.
    pub fn step(&mut self) -> Option<(u16, f64)> {
        self.chorus.as_mut().and_then(Chorus::step)
    }

    /// Whether a cast that [yields](Cast::yields) is down to one player a voice and the machine still does not
    /// keep up: time for the piece without networks.
    pub fn overtaxed(&self) -> bool {
        self.chorus.as_ref().is_some_and(Chorus::overtaxed)
    }

    /// Puts the networks' voices where the cursor is.
    fn place_chorus(&mut self) {
        if let Some(chorus) = &mut self.chorus {
            let ((position, origin, carry), later) = self.cursor.place();
            self.opening = match position {
                0 => chorus.opening(&self.timed, origin, later),
                _ => 0,
            };
            chorus.put((position, origin + self.opening, carry), later);
        }
    }

    /// The next frames at the piece's rate, before the hall.
    fn make(&mut self, out: &mut [f32]) {
        let before = self.opening.min(out.len() as u64 / 2);
        self.opening -= before;
        let (silent, sounds) = out.split_at_mut(2 * before as usize);
        silent.fill(0.0);
        (self.cursor).block_with(&self.timed, &mut self.player, &mut self.crew, sounds);
        if let Some(chorus) = &mut self.chorus {
            chorus.add(&self.timed, out, self.mono);
        }
    }

    /// From the start again, every voice free and the hall silent. No allocation but for networks' voices; the work is
    /// bounded by the pool and the hall's lines.
    pub fn reset(&mut self) {
        self.silence();
        self.place_chorus();
    }

    /// [`MusicStream::reset`] but for the networks' voices.
    fn silence(&mut self) {
        self.cursor = Cursor::new(&self.timed);
        self.player.reset();
        if let Some((hall, _)) = &mut self.hall {
            hall.clear();
        }
        self.copies = 0;
        self.placer.reset();
    }

    /// From `mark` again ([`MusicStream::at`]), every voice free, in the middle and unmuffled:
    /// what [`MusicStream::reset`] is for a start, its allocations too; the scan of the notes is as
    /// long as the part the mark is in.
    pub fn reset_at(&mut self, mark: Mark) -> Result<(), Error> {
        self.silence();
        let cursor = Cursor::at(&self.timed, mark, &mut self.player);
        let at = cursor.map(|cursor| self.cursor = cursor);
        self.place_chorus();
        at
    }

    /// What is written of it up to its sample `to`: the breaths of its networks, each by where it begins, and the notes
    /// of its synthesiser. Nothing is made for it.
    #[cfg(feature = "watched")]
    pub fn written(&self, to: u64) -> crate::soundings::Laid {
        let to = (to / u64::from(self.timed.rate_divisor())) as i64;
        let breaths = crate::soundings::breaths(&self.timed, self.opening, to);
        (
            breaths,
            crate::soundings::struck(&self.timed, self.opening, 0..to),
        )
    }

    /// Every breath of its networks that begins before its sample `to`, each player's by itself, and every note of the
    /// synthesiser that sounds before it: of a stream that has rendered nothing yet.
    #[cfg(feature = "watched")]
    pub fn soundings(self, to: u64) -> crate::soundings::Soundings {
        let to = to / u64::from(self.timed.rate_divisor());
        let struck = crate::soundings::struck(&self.timed, self.opening, 0..to as i64);
        let sung = self.chorus.map(|chorus| chorus.soundings(&self.timed, to));
        crate::soundings::Soundings {
            struck,
            ..sung.unwrap_or_default()
        }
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
        let hold = self.timed.rate_divisor();
        if hold == 1 && self.hall.is_none() {
            self.make(out);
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
            self.make(made);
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

    /// The frames at the device's rate until the next scene begins ([`Scenes`](crate::Scenes)); `None` for a piece that
    /// is no scene.
    pub fn left(&self) -> Option<u64> {
        let left = (self.timed.leads_on()?).saturating_sub(self.cursor.position()) + self.opening;
        Some(left * u64::from(self.timed.rate_divisor()) + u64::from(self.copies))
    }

    fn more(&self) -> bool {
        let tail = self.hall.as_ref().map_or(0, |&(_, tail)| tail);
        let sings = self.chorus.as_ref().is_some_and(Chorus::sounds);
        self.timed.looped()
            || sings
            || self.cursor.position() < self.timed.end().saturating_add(tail)
    }

    /// Mono or not, from the next block: mono reads every pan of the piece as 0.
    pub fn set_mono(&mut self, mono: bool) {
        self.player.set_mono(mono);
        self.mono = mono;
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

    /// The stream's loudness, from the next block: a gain from 0 to 1, 1 where every stream starts, 0 silence. A hall's rears
    /// keep theirs.
    pub fn set_level(&mut self, level: f64) {
        self.placer.level(level);
    }

    /// The place in the piece that the stream has got to, whoever plays it: with networks or without, a stream made
    /// there goes on with the same beat. It is the start's until the first beat, and so the frames that a stream was
    /// asked for may be more.
    pub fn mark(&self) -> Mark {
        self.cursor.mark(self.timed.rate())
    }

    /// The timed score.
    pub fn timed(&self) -> &TimedScore<B> {
        &self.timed
    }

    /// The cursor.
    #[cfg(test)]
    pub(crate) fn cursor(&self) -> &Cursor {
        &self.cursor
    }

    /// The samples, at its timed score's rate, still to come before its first beat: a voice comes before its note.
    pub fn opening(&self) -> u64 {
        self.opening
    }

    /// The voices sounding now.
    pub fn sounding(&self) -> usize {
        self.player.sounding()
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
