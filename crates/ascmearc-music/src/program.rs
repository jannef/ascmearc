//! What a stream plays: timed pieces, and the **seams** where one runs on into another (or into
//! itself), as if they were one score. The pieces are as they are built, each on its own; a
//! program adds only where each seam is, in samples, and which notes cross it.
//!
//! **A seam** ([`Seam`]) leaves a piece at a place and enters one at a place, both at a bar line as a
//! rule. The rules:
//!
//! - **Time.** The entered place falls on the left one, to the sample. Each piece keeps its own tempo
//!   map: a different tempo is a new tempo at the bar line. A seam of a piece with itself carries the
//!   fraction of a sample over, as a loop does, and so never drifts; between two pieces the join is
//!   rounded once.
//! - **What crosses.** A note of the left piece that would sound past the seam ends there. In a voice
//!   the seam names as `tied`, one that reaches the bar line and stands in the entered voice's first
//!   notes at the same pitch **is** that note: struck once, ended where the second ends.
//! - **Level.** A tied note goes from its own level and pan to the second's over `ease`; nothing else
//!   is moved. Each piece keeps its trim.
//! - **Notes before the entered place** (a pickup, a grace on it) are not played.
//! - **Until when it is open**: [`Program::commit`].

use alloc::sync::Arc;
use alloc::vec::Vec;

use ascmearc_synth::player::{self, Leg, Patch, Setup, Start, Tables};

use crate::Error;
use crate::clock::Clock;
use crate::packed::PackedPiece;
use crate::timed::{Quality, TimedScore, tier};

/// Where one piece runs on into another, in the numbers of their packed bytes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seam {
    /// The piece left.
    pub from: usize,
    /// Where: in `1/D` of its tempo map.
    pub leave: u64,
    /// The piece entered.
    pub into: usize,
    /// Where, in its own.
    pub enter: u64,
    /// The channels that are one player: the left piece's, the entered piece's.
    pub voices: Vec<(u16, u16)>,
    /// The left piece's channels that hold their note over.
    pub tied: Vec<u16>,
    /// Seconds a tied note's level takes to its new mark.
    pub ease: f64,
    /// Taken when nothing else was asked for; else only when it is.
    pub always: bool,
}

/// A seam in samples.
#[derive(Clone, Debug)]
pub(crate) struct Turn {
    pub from: usize,
    pub into: usize,
    /// The left place and the entered one, from each piece's origin.
    pub leave: i64,
    pub enter: i64,
    /// The entered piece's first note.
    pub note: u32,
    /// The new origin less the old, and the fraction over, of `den` (as `Origins`' `q` and `r`).
    q: i64,
    r: u128,
    den: u128,
    /// Where it is decided at the latest, from the left piece's origin.
    pub commit: i64,
    /// The left piece's notes that cross it, and the note each is there.
    pub crossing: Vec<(u32, Option<u32>)>,
    pub ease: u64,
    pub always: bool,
}

impl Turn {
    /// The new origin and carry.
    pub fn turn(&self, origin: i64, carry: u128) -> (i64, u128) {
        let carry = carry + 2 * self.r;
        let over = carry >= 2 * self.den;
        let less = if over { 2 * self.den } else { 0 };
        (origin + self.q + i64::from(over), carry - less)
    }
}

#[derive(Debug)]
struct Piece<B: AsRef<[u8]>> {
    timed: TimedScore<B>,
    /// The first of its ramps' and curves' indices among the program's.
    ramps: u32,
    curves: u32,
    /// Its patches' indices among the program's, and its channels' sections: a channel a seam
    /// joins to an earlier piece's is that one's section, the same players.
    patches: Vec<u16>,
    sections: Vec<u64>,
}

#[derive(Debug)]
struct Inner<B: AsRef<[u8]>> {
    pieces: Vec<Piece<B>>,
    /// By the piece left, then by `commit`.
    turns: Vec<Turn>,
    patches: Vec<Patch>,
    voices: usize,
}

/// Pieces and their seams: see the module's documentation. A clone is a reference.
#[derive(Debug)]
pub struct Program<B: AsRef<[u8]>>(Arc<Inner<B>>);

impl<B: AsRef<[u8]>> Clone for Program<B> {
    fn clone(&self) -> Program<B> {
        Program(Arc::clone(&self.0))
    }
}

impl<B: AsRef<[u8]>> Program<B> {
    /// `timed` alone.
    pub fn one(timed: TimedScore<B>) -> Result<Program<B>, Error> {
        Program::of(vec![timed], Vec::new(), &[])
    }

    fn of(
        pieces: Vec<TimedScore<B>>,
        mut turns: Vec<Turn>,
        seams: &[Seam],
    ) -> Result<Program<B>, Error> {
        let first = pieces.first().ok_or_else(|| Error::invalid("no piece"))?;
        let one = |t: &TimedScore<B>| (t.rate(), t.rate_divisor(), t.hall(), t.players());
        if pieces.iter().any(|t| one(t) != one(first)) {
            return Err(Error::invalid(
                "the pieces of one stream differ in rate, hall, or players",
            ));
        }
        let mut patches: Vec<Patch> = Vec::new();
        let mut held: Vec<Piece<B>> = Vec::new();
        let (mut ramps, mut curves) = (0, 0);
        let mut peaks: Vec<usize> = Vec::new();
        for (p, timed) in pieces.into_iter().enumerate() {
            let setup = timed.setup()?;
            peaks.push(setup.voices);
            let index = |patch: Patch| {
                let k = patches.iter().position(|q| *q == patch);
                k.unwrap_or_else(|| {
                    patches.push(patch);
                    patches.len() - 1
                }) as u16
            };
            // A piece alone keeps its own list, repeats and all.
            let mapped = setup.patches.into_iter().map(index).collect();
            let sections = (0..timed.channels())
                .map(|c| {
                    let same = |s: &&Seam| s.into == p && s.from < p;
                    (seams.iter().filter(same))
                        .find_map(|s| {
                            let (a, _) = s.voices.iter().find(|(_, b)| usize::from(*b) == c)?;
                            held[s.from].sections.get(usize::from(*a)).copied()
                        })
                        .unwrap_or((64 * p + c) as u64)
                })
                .collect();
            let (r, c) = timed.lines();
            held.push(Piece {
                timed,
                ramps,
                curves,
                patches: mapped,
                sections,
            });
            (ramps, curves) = (ramps + r, curves + c);
        }
        // The left piece's tails and the entered one's notes sound together for a moment.
        peaks.sort_unstable_by(|a, b| b.cmp(a));
        let voices = peaks.iter().take(2).sum();
        turns.sort_by_key(|t| (t.from, t.commit));
        Ok(Program(Arc::new(Inner {
            pieces: held,
            turns,
            patches,
            voices,
        })))
    }

    pub(crate) fn piece(&self, p: usize) -> &TimedScore<B> {
        &self.0.pieces[p].timed
    }

    /// Its first piece: whose rate, hold, hall, and players are the program's.
    pub fn first(&self) -> &TimedScore<B> {
        self.piece(0)
    }

    pub(crate) fn turns(&self) -> &[Turn] {
        &self.0.turns
    }

    /// The carry of a pass of piece `p` that begins on a whole sample: half, in the units of its loop
    /// and its seams with itself.
    pub(crate) fn half(&self, p: usize) -> u128 {
        let own = |t: &&Turn| (t.from, t.into) == (p, p);
        match self.0.turns.iter().find(own) {
            Some(turn) => turn.den,
            None => self.piece(p).origins().den,
        }
    }

    /// Samples, at the timed rate, from the origin of the piece seam `k` leaves (its bar 1, or its
    /// loop's start) to where the seam is decided: at the bar line it leaves at, or where the
    /// first of its tied notes would be let go, if that is sooner. A stream decides once it has read
    /// that far (the horizon of [`crate::MusicStream::of`] before it is heard).
    pub fn commit(&self, from: usize, into: usize) -> Option<i64> {
        let turn = (self.0.turns.iter()).find(|t| (t.from, t.into) == (from, into))?;
        Some(turn.commit)
    }

    /// Samples from the same origin to the bar line the seam leaves at.
    pub fn leave(&self, from: usize, into: usize) -> Option<i64> {
        let turn = (self.0.turns.iter()).find(|t| (t.from, t.into) == (from, into))?;
        Some(turn.leave)
    }

    /// Note `k` of piece `p`: its samples from the piece's origin, its length, its section (one
    /// number for one player in every piece the seams join), and its pitch.
    pub fn note(&self, p: usize, k: u32) -> (i64, u64, u64, f64) {
        let piece = &self.0.pieces[p];
        let n = piece.timed.note(k);
        let section = piece.sections[usize::from(n.channel)];
        (n.at, n.length, section, n.pitch)
    }

    /// What a player of it is made from: every piece's patches, and room for a piece's voices
    /// beside those of the one it follows.
    pub(crate) fn setup(&self) -> Result<Setup, Error> {
        if self.0.pieces.len() == 1 {
            return self.first().setup();
        }
        Ok(Setup {
            patches: self.0.patches.clone(),
            voices: self.0.voices,
            ..self.first().setup()?
        })
    }

    pub(crate) fn start(&self, p: usize, k: u32, origin: i64, age: u64) -> Start {
        let piece = &self.0.pieces[p];
        let start = piece.timed.start(k, origin as u64, age);
        if self.0.pieces.len() == 1 {
            return start;
        }
        let moved = |s: core::ops::Range<u32>, by: u32| s.start + by..s.end + by;
        Start {
            patch: piece.patches[usize::from(start.patch)],
            section: piece.sections[start.section as usize],
            ramps: moved(start.ramps, piece.ramps),
            gain: moved(start.gain, piece.curves),
            pan: moved(start.pan, piece.curves),
            ..start
        }
    }

    /// Note `k` of piece `p` on `origin`, as what a tied note goes on as from sample `at`.
    pub(crate) fn leg(&self, p: usize, k: u32, origin: i64, at: i64, over: u64) -> (u64, Leg) {
        let start = self.start(p, k, origin, 0);
        let leg = Leg {
            at,
            onset: origin + self.piece(p).at(k),
            origin,
            gain_db: start.gain_db,
            ramps: start.ramps,
            gain: start.gain,
            pan: start.pan,
            over,
        };
        (start.length, leg)
    }

    /// The piece an index of ramps or curves is in, and its index there.
    fn find(&self, index: u32, base: impl Fn(&Piece<B>) -> u32) -> (&TimedScore<B>, u32) {
        let pieces = &self.0.pieces;
        let p = (pieces.iter().rposition(|p| base(p) <= index)).unwrap_or(0);
        (&pieces[p].timed, index - base(&pieces[p]))
    }
}

impl<B: AsRef<[u8]>> Tables for Program<B> {
    fn ramp(&self, index: u32) -> player::Ramp {
        let (timed, index) = self.find(index, |p| p.ramps);
        timed.ramp(index)
    }

    fn curve(&self, index: u32) -> player::Ramp {
        let (timed, index) = self.find(index, |p| p.curves);
        timed.curve(index)
    }
}

impl Program<Vec<u8>> {
    /// The packed pieces timed for a device at `rate` Hz, all at one quality (the least any of them
    /// gets at `quality`), and their seams. Not in steps: a seam costs one walk of its left piece's
    /// notes.
    pub fn join(
        packed: &[&[u8]],
        seams: &[Seam],
        rate: u32,
        quality: Quality,
    ) -> Result<Program<Vec<u8>>, Error> {
        let read: Vec<PackedPiece> = (packed.iter())
            .map(|b| PackedPiece::read(b))
            .collect::<Result<_, _>>()?;
        let least = (read.iter().filter_map(|p| tier(p, rate, quality)))
            .map(|(t, ..)| t)
            .min()
            .ok_or_else(|| Error::invalid("no piece has a rate within the budget"))?;
        let timed: Vec<TimedScore<Vec<u8>>> = (packed.iter())
            .map(|b| TimedScore::build(b, rate, Quality::Tier(least as u8)))
            .collect::<Result<_, _>>()?;
        let turns = (seams.iter())
            .map(|seam| resolve(seam, &read, &timed))
            .collect::<Result<_, _>>()?;
        Program::of(timed, turns, seams)
    }
}

/// `seam` in samples.
fn resolve(
    seam: &Seam,
    read: &[PackedPiece],
    timed: &[TimedScore<Vec<u8>>],
) -> Result<Turn, Error> {
    let (Some(a), Some(b)) = (timed.get(seam.from), timed.get(seam.into)) else {
        return Err(Error::invalid("a seam of a piece that is not there"));
    };
    let clock = |p: usize| {
        let mut clock = Clock::begin(&read[p], timed[p].rate());
        clock.extend(&read[p].tempo, read[p].tempo.segments().len());
        clock.finish(&read[p]);
        clock
    };
    let (from, into) = (clock(seam.from), clock(seam.into));
    if seam.leave > read[seam.from].tempo.end() || seam.enter >= read[seam.into].tempo.end() {
        return Err(Error::invalid("a seam past its piece's end"));
    }
    let (leave, enter) = (from.at(seam.leave)?, into.at(seam.enter)?);
    let tempo = &read[seam.from].tempo;
    let den = i128::from(tempo.grid()) * i128::from(tempo.base());
    let (q, r) = if seam.from == seam.into {
        let p = (from.n(seam.leave) - from.n(seam.enter)) * i128::from(a.rate());
        (p.div_euclid(den) as i64, p.rem_euclid(den) as u128)
    } else {
        (leave - enter, 0)
    };
    let notes = |t: &TimedScore<Vec<u8>>, at: i64| (0..t.notes()).find(|&k| t.at(k) >= at);
    let note = notes(b, enter).unwrap_or(b.notes());
    let mut crossing: Vec<(u32, Option<u32>)> = Vec::new();
    let mut commit = leave;
    for k in 0..notes(a, leave).unwrap_or(a.notes()) {
        let n = a.note(k);
        let end = n.at + n.length as i64;
        // Its last fifth may be its gate: such a note was written up to the bar line.
        let reaches = 5 * (end - n.at) >= 4 * (leave - n.at);
        let tied = seam.tied.contains(&n.channel) && reaches;
        let to = tied.then(|| {
            (note..b.notes())
                .take_while(|&m| b.at(m) == enter)
                .find(|&m| {
                    let to = b.note(m);
                    to.pitch == n.pitch && seam.voices.contains(&(n.channel, to.channel))
                })
        });
        if let Some(Some(m)) = to {
            commit = commit.min(end);
            crossing.push((k, Some(m)));
        } else if end > leave {
            crossing.push((k, None));
        }
    }
    Ok(Turn {
        from: seam.from,
        into: seam.into,
        leave,
        enter,
        note,
        q,
        r,
        den: den as u128,
        commit,
        crossing,
        ease: (seam.ease.max(0.0) * f64::from(a.rate())) as u64,
        always: seam.always,
    })
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod tests;
