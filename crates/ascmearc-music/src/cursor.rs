//! The cursor: it reads a [`Program`] as one endless score, some way ahead of what is heard, and
//! starts each note on its sample.
//!
//! **Two places.** The *reader* goes ahead, as far as the **horizon**: it puts each note into a ring
//! of [`Event`]s, turns where a pass or a seam does, and past it nothing is read. The *player* takes an
//! event when its sample comes. Whoever sings or shapes a line reads the same ring
//! ([`Cursor::ahead`]). Nothing after the reader knows a piece from the next.
//!
//! **What comes next is asked for when the reader gets to a seam's last moment**
//! ([`Program::commit`]), and not before: [`Cursor::follow`] may be told, and told otherwise, until
//! then. Once read it stands. So the choice is open until the horizon before that moment is
//! heard.
//!
//! **The turn of a loop** moves the origin by `q` and the carry by `2r`, one more sample when the
//! carry comes round, so pass `k`'s origin is `floor((2 × (A + k × P) + Q) / 2Q)` exactly, and no
//! number in it grows with `k`. A seam moves them the same way.
//!
//! The reader reads in cells of [`SUB`] samples counted from the stream's first, so what it has read,
//! and what it decided, does not depend on the blocks asked for. It allocates nothing and
//! waits for nothing: a full ring only shortens the horizon until the player has taken from it.

use ascmearc_score::time::{Seconds, samples};
use ascmearc_synth::{Crew, Player, Tie};

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use crate::Error;
use crate::program::{Program, Turn};

/// Frames the cursor hands the player at once: within so few, a compiled piece starts at most
/// twice its pool of notes (a voice's life is at least its 7 ms tail, 56 samples at the lowest
/// rate), well within what the player holds of notes not yet begun.
const SUB: usize = 64;

/// Which part of the piece a place is in.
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
    /// The part of the piece it is in.
    pub part: Part,
    /// Frames into the part.
    pub frames: u64,
    /// The rate the frames are counted at, in Hz.
    pub rate: u32,
}

/// The ring's events, at most: at a thousand notes a second, four seconds.
const RING: usize = 4096;

/// What the reader hands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// The sample it is due on, from the stream's first at the timed rate; never less than the one
    /// before it.
    pub at: i64,
    /// What it is.
    pub kind: Kind,
}

/// An [`Event`]'s kind. A note is its piece's and its number there ([`Program::note`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The note begins.
    Note {
        /// Its piece.
        piece: usize,
        /// Its number.
        note: u32,
        /// Its piece's origin.
        origin: i64,
    },
    /// A note that sounds is held over a seam: it goes on as another, and ends where that ends.
    Tie {
        /// The sample it began on, and its seed: which it is.
        first: (i64, u64),
        /// The piece it goes on in, the note it is there, and that piece's origin.
        piece: usize,
        /// Its number there.
        note: u32,
        /// The origin there.
        origin: i64,
        /// The seam's bar line.
        seam: i64,
        /// Samples its level takes to its new mark.
        over: u64,
    },
    /// A note that sounds ends at a seam, sooner than its own piece has it.
    Cut {
        /// Which.
        first: (i64, u64),
        /// The seam's bar line.
        seam: i64,
    },
    /// Another pass or piece from here on.
    Turn(At),
}

/// A piece's pass on the stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    /// The piece.
    pub piece: usize,
    /// The sample its pass is counted from.
    pub origin: i64,
    /// 0 in the stream's first part, then the passes and pieces after it.
    pub pass: u64,
}

/// A note of the reader's piece that began in another: its number, and what the player knows it by.
type Held = (u32, (i64, u64));

/// The walk: see the module's documentation.
#[derive(Clone, Debug)]
pub(crate) struct Cursor {
    /// Samples rendered since the stream began (the player's count too).
    position: u64,
    now: At,
    ring: VecDeque<Event>,
    /// Samples the reader keeps ahead.
    horizon: u64,
    /// The piece asked for next.
    wanted: Option<usize>,

    /// The reader's pass, the remainder that makes its origin exact, and the next note.
    read: At,
    carry: u128,
    note: u32,
    /// Its first note in this piece, and the place it came in at.
    first: u32,
    entered: i64,
    /// The next of the program's seams to decide, and the one decided for.
    seam: usize,
    taken: Option<usize>,
    /// The notes held into this piece, and those to be held into the next.
    held: Vec<Held>,
    onward: Vec<Held>,
}

impl Cursor {
    /// At the start of `program`'s first piece, reading `horizon` samples ahead.
    pub fn new<B: AsRef<[u8]>>(program: &Program<B>, horizon: u64) -> Cursor {
        let most = program.turns().iter().map(|t| t.crossing.len()).max();
        let mut cursor = Cursor {
            position: 0,
            now: At {
                piece: 0,
                origin: 0,
                pass: 0,
            },
            ring: VecDeque::with_capacity(RING.max(2 * most.unwrap_or(0) + 2)),
            horizon,
            wanted: None,
            read: At {
                piece: 0,
                origin: 0,
                pass: 0,
            },
            carry: 0,
            note: 0,
            first: 0,
            entered: 0,
            seam: 0,
            taken: None,
            held: Vec::with_capacity(most.unwrap_or(0)),
            onward: Vec::with_capacity(most.unwrap_or(0)),
        };
        cursor.restart(program, 0);
        cursor
    }

    /// At the start of piece `piece`, nothing asked for. No allocation.
    pub fn restart<B: AsRef<[u8]>>(&mut self, program: &Program<B>, piece: usize) {
        let timed = program.piece(piece);
        let o = timed.origins();
        self.position = 0;
        self.now = At {
            piece,
            origin: o.origin as i64,
            pass: 0,
        };
        self.ring.clear();
        self.wanted = None;
        self.read = self.now;
        self.carry = match timed.looped() {
            true => o.carry,
            false => program.half(piece),
        };
        (self.note, self.first, self.entered) = (0, 0, i64::MIN);
        (self.seam, self.taken) = (0, None);
        self.held.clear();
        self.onward.clear();
    }

    /// At `mark` in piece `piece`, on `player` (reset there): the stream's position is
    /// `samples(frames / rate)` of the timed rate into the mark's part, and every note of the part
    /// that spans it is started at its true age. A later pass is counted from its own start, as a
    /// piece with no lead: the lead is not played again. A mark in the first part past its end, on a
    /// looped piece, is the time since the stream's first frame (a performance joined in the
    /// middle): it names the pass that time falls in ([`Origins::pass_of`]), counted as a later
    /// pass's mark is.
    ///
    /// [`Origins::pass_of`]: crate::clock::Origins::pass_of
    pub fn seek<B: AsRef<[u8]>>(
        &mut self,
        program: &Program<B>,
        (piece, mark): (usize, Mark),
        player: &mut Player,
    ) -> Result<(), Error> {
        self.restart(program, piece);
        let timed = program.piece(piece);
        let since = Seconds::new(i128::from(mark.frames), i128::from(mark.rate));
        let mut place = samples(since, timed.rate())
            .and_then(|s| u64::try_from(s).ok())
            .ok_or_else(|| Error::invalid("a mark past the arithmetic"))?;
        let o = timed.origins();
        let mut part = mark.part;
        if part == Part::First && timed.looped() {
            let (pass, origin) = o.pass_of(place);
            if pass > 0 {
                (part, place) = (Part::Later, place - origin);
            }
        }
        match part {
            Part::First => {}
            Part::Later if timed.looped() => {
                self.now = At {
                    piece,
                    origin: 0,
                    pass: 1,
                };
                (self.read, self.carry, self.note) = (self.now, o.den, timed.body());
            }
            Part::Later => return Err(Error::invalid("a later pass of a piece with no loop")),
        }
        self.first = self.note;
        self.position = place;
        self.entered = place as i64 - self.read.origin;
        player.reset_at(place);
        while self.note < timed.notes() {
            let begin = self.read.origin + timed.at(self.note);
            if begin >= place as i64 {
                break;
            }
            if begin + timed.life(self.note) as i64 > place as i64 {
                let age = (place as i64 - begin) as u64;
                player.start(&program.start(piece, self.note, self.read.origin, age), 0);
            }
            self.note += 1;
        }
        Ok(())
    }

    /// The piece to follow at the next seam that leads to it, from the reader's place on; `None`:
    /// what the seams do by themselves. It holds until such a seam is taken, or another is asked for.
    pub fn follow(&mut self, piece: Option<usize>) {
        self.wanted = piece;
    }

    /// What has been read and is not due yet, in order.
    pub fn ahead(&self) -> impl Iterator<Item = &Event> {
        self.ring.iter()
    }

    /// The next `out.len() / 2` frames of `program` from `player`: the notes that begin in them
    /// started, the passes turned, the frames rendered.
    #[cfg(test)]
    pub fn block<B: AsRef<[u8]>>(
        &mut self,
        program: &Program<B>,
        player: &mut Player,
        out: &mut [f32],
    ) {
        self.block_with(program, player, &mut ascmearc_synth::InTurn(1), out);
    }

    /// The next `out.len() / 2` frames of `program` from `player`, the player's groups rendered
    /// by `crew` (`ascmearc_synth::crew`): the notes that begin in them started, the passes
    /// turned, the frames rendered.
    pub fn block_with<B: AsRef<[u8]>, C: Crew<Program<B>>>(
        &mut self,
        program: &Program<B>,
        player: &mut Player,
        crew: &mut C,
        mut out: &mut [f32],
    ) {
        while !out.is_empty() {
            // To the cell's end, or the next change of a note that sounds.
            let cell = SUB as u64 - self.position % SUB as u64;
            let frames = cell.min((out.len() / 2) as u64);
            let frames = self.start(program, player, frames, (self.position + cell) as i64);
            let (now, rest) = out.split_at_mut(2 * frames as usize);
            player.render_with(program, crew, now);
            self.position += frames;
            out = rest;
        }
    }

    /// Reads to the horizon past `cell`, and starts the notes of the next `frames` samples. Fewer when a
    /// tie or a cut stands among them, which is done between two samples: how many are to be
    /// rendered before the next call.
    fn start<B: AsRef<[u8]>>(
        &mut self,
        program: &Program<B>,
        player: &mut Player,
        frames: u64,
        cell: i64,
    ) -> u64 {
        let position = self.position as i64;
        let end = position + frames as i64;
        loop {
            let all = self.read(program, cell + self.horizon as i64);
            while let Some(&event) = self.ring.front().filter(|e| e.at < end) {
                let offset = (event.at - position).max(0);
                match event.kind {
                    Kind::Note {
                        piece,
                        note,
                        origin,
                    } => player.start(&program.start(piece, note, origin, 0), offset as u32),
                    Kind::Turn(at) => self.now = at,
                    Kind::Tie { .. } | Kind::Cut { .. } if offset > 0 => return offset as u64,
                    Kind::Tie {
                        first,
                        piece,
                        note,
                        origin,
                        seam,
                        over,
                    } => {
                        let (length, leg) = program.leg(piece, note, origin, seam, over);
                        let length = (leg.onset + length as i64 - first.0) as u64;
                        let leg = Some(leg);
                        player.tie(first.0, first.1, &Tie { length, leg });
                    }
                    Kind::Cut { first, seam } => {
                        let length = (seam - first.0) as u64;
                        player.tie(first.0, first.1, &Tie { length, leg: None });
                    }
                }
                self.ring.pop_front();
            }
            if all {
                return frames;
            }
        }
    }

    /// Reads every event before `until` into the ring; false when it is full first.
    fn read<B: AsRef<[u8]>>(&mut self, program: &Program<B>, until: i64) -> bool {
        loop {
            let timed = program.piece(self.read.piece);
            let origin = self.read.origin;
            let next = (self.note < timed.notes()).then(|| timed.at(self.note));
            // The seams this piece still has before it, the next to decide first.
            let open = |t: &Turn| t.from == self.read.piece && t.leave > self.entered;
            let turns = program.turns();
            while self.taken.is_none() && turns.get(self.seam).is_some_and(|t| !open(t)) {
                self.seam += 1;
            }
            let room = self.ring.capacity().min(RING) - self.ring.len();
            if let Some(k) = self.taken {
                let turn = &turns[k];
                if next.is_none_or(|at| at >= turn.leave) {
                    let (origin, carry) = turn.turn(origin, self.carry);
                    let seam = origin + turn.enter;
                    if seam >= until {
                        return true;
                    }
                    if room == 0 {
                        return false;
                    }
                    self.go_into(program, turn, (origin, carry), seam);
                    continue;
                }
            } else if let Some(turn) = turns.get(self.seam)
                && next.is_none_or(|at| turn.commit <= at)
            {
                if origin + turn.commit >= until {
                    return true;
                }
                if room <= turn.crossing.len() {
                    return false;
                }
                let into = self.wanted;
                if into == Some(turn.into) || (into.is_none() && turn.always) {
                    self.wanted = None;
                    self.taken = Some(self.seam);
                    for &(note, _) in &turn.crossing {
                        if note < self.note {
                            self.cross(program, turn, note, origin + turn.commit);
                        }
                    }
                }
                self.seam += 1;
                continue;
            }
            let Some(at) = next else {
                // The end, or the loop's turn.
                let o = timed.origins();
                if !timed.looped() {
                    return true;
                }
                let (pass, carry) = o.turn(0, self.carry);
                let next = origin + pass as i64;
                if next >= until {
                    return true;
                }
                if room == 0 {
                    return false;
                }
                self.carry = carry;
                self.read.origin = next;
                self.read.pass += 1;
                self.note = timed.body();
                (self.first, self.entered) = (self.note, 0);
                self.seam = 0;
                self.held.clear();
                self.push(next, Kind::Turn(self.read));
                continue;
            };
            if origin + at >= until {
                return true;
            }
            if room < 2 {
                return false;
            }
            let note = self.note;
            self.note += 1;
            if !self.held.iter().any(|&(held, _)| held == note) {
                let kind = Kind::Note {
                    piece: self.read.piece,
                    note,
                    origin,
                };
                self.push(origin + at, kind);
            }
            if let Some(k) = self.taken {
                self.cross(program, &turns[k], note, origin + at);
            }
        }
    }

    fn push(&mut self, at: i64, kind: Kind) {
        // A stream that came in after a seam's last moment decides at once.
        let at = self.ring.back().map_or(at, |last| at.max(last.at));
        self.ring.push_back(Event { at, kind });
    }

    /// Note `note`, which has been read, crosses `turn` if it is among those that do: said at `at`.
    fn cross<B: AsRef<[u8]>>(&mut self, program: &Program<B>, turn: &Turn, note: u32, at: i64) {
        let crossing = turn.crossing.iter().find(|&&(k, _)| k == note);
        let Some(&(_, into)) = crossing.filter(|_| {
            // One that began before the stream came in is not known.
            note >= self.first || self.held.iter().any(|&(k, _)| k == note)
        }) else {
            return;
        };
        let timed = program.piece(self.read.piece);
        let held = self.held.iter().find(|&&(k, _)| k == note);
        let first = held.map_or_else(
            || {
                let n = timed.note(note);
                (self.read.origin + n.at, n.seed)
            },
            |&(_, first)| first,
        );
        let (origin, _) = turn.turn(self.read.origin, self.carry);
        let seam = origin + turn.enter;
        let kind = match into {
            Some(note) => {
                self.onward.push((note, first));
                Kind::Tie {
                    first,
                    piece: turn.into,
                    note,
                    origin,
                    seam,
                    over: turn.ease,
                }
            }
            None => Kind::Cut { first, seam },
        };
        self.push(at, kind);
    }

    /// Into the piece `turn` enters, on the sample `seam`.
    fn go_into<B: AsRef<[u8]>>(
        &mut self,
        program: &Program<B>,
        turn: &Turn,
        (origin, carry): (i64, u128),
        seam: i64,
    ) {
        self.carry = match turn.from == turn.into {
            true => carry,
            false => program.half(turn.into),
        };
        self.read = At {
            piece: turn.into,
            origin,
            pass: self.read.pass + 1,
        };
        (self.note, self.first, self.entered) = (turn.note, turn.note, turn.enter);
        (self.seam, self.taken) = (0, None);
        core::mem::swap(&mut self.held, &mut self.onward);
        self.onward.clear();
        self.push(seam, Kind::Turn(self.read));
    }

    /// Where the music ends for good, if it does: in a piece with no loop, once no seam out of it is
    /// left.
    pub fn end<B: AsRef<[u8]>>(&self, program: &Program<B>) -> Option<u64> {
        let timed = program.piece(self.read.piece);
        let ahead = program.turns().iter().skip(self.seam);
        let more = self.taken.is_some()
            || timed.looped()
            || ahead
                .into_iter()
                .any(|t| t.from == self.read.piece && t.leave > self.entered);
        (!more).then(|| (self.read.origin + timed.end() as i64).max(0) as u64)
    }

    /// Samples rendered since the stream began.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// The pass that is heard.
    pub fn now(&self) -> At {
        self.now
    }

    /// The current pass's origin.
    #[cfg(test)]
    pub fn origin(&self) -> u64 {
        self.now.origin as u64
    }

    /// The current pass: 0 for the first part.
    #[cfg(test)]
    pub fn pass(&self) -> u64 {
        self.now.pass
    }

    /// Where the cursor has got to in its piece, in `rate`'s frames.
    pub fn mark(&self, rate: u32) -> Mark {
        if self.now.pass == 0 {
            Mark {
                part: Part::First,
                frames: self.position,
                rate,
            }
        } else {
            Mark {
                part: Part::Later,
                frames: (self.position as i64 - self.now.origin).max(0) as u64,
                rate,
            }
        }
    }
}
