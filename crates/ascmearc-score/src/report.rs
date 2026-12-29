//! What compiling ABC reports about the score it made: the bars, each note's place in the text,
//! the performance's expressions and replaced tempos, what was read and not played, and the
//! warnings. None of it is played: a [`Score`] made another way (a MIDI importer, a
//! generator) has no report, and nothing that plays a score reads one. The dump
//! ([`crate::dump::score`]) and a caller's log do.

use crate::Diagnostic;
use crate::abc::ast::Span;
use crate::expand::{Bar, TempoMark};
use crate::fixed::Fixed;
use crate::perform::Position;
use crate::score::{NoteId, Score};
use crate::time::{Share, Time};
use alloc::string::String;
use alloc::vec::Vec;

/// A score and what its compile reported: [`crate::perform::compile_piece`]'s result.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Compiled {
    /// The events.
    pub score: Score,
    /// What the compile found out on the way.
    pub report: Report,
}

impl Compiled {
    /// `at` named as the compile's errors and the dump name a position: `"97:4"`,
    /// `"12@2:1+1/2"` (a bar played more than once, on its second pass), `"end"`; in a bar
    /// with no meter, its number and the whole notes into it (`"3+1/2"`).
    pub fn position(&self, at: Time) -> String {
        crate::perform::position_name(at, &self.report.bars, self.score.length)
    }

    /// The time of the bar line `position` names as a performance file does: `"137"`, `"12@2"`,
    /// `"end"`. The refusal calls it `what` (`"the seam's leave"`).
    pub fn bar_line(&self, position: &str, what: &str) -> Result<Time, String> {
        let bars = &self.report.bars;
        Position::bar_line(position, what, bars, self.score.length)
    }
}

/// What compiling ABC found out besides the events.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Report {
    /// The `X:` number it was compiled from.
    pub tune: u32,
    /// The bar map, as played.
    pub bars: Vec<Bar>,
    /// The written note each note of [`Score::notes`] came from, indexed by its [`NoteId`].
    pub spans: Vec<Span>,
    /// Of a voice that sings its words, whose notes are one a breath: each written note, by its channel
    /// and its onset.
    pub sung: Vec<(u16, Time, Span)>,
    /// The `w:` line each of [`Score::words`] came from.
    pub words: Vec<Span>,
    /// The performance's expressions, for the dump: each word beside what it was turned into.
    pub expressions: Vec<Expression>,
    /// The score's `Q:` marks a performance's `[tempo]` replaced, for the dump.
    pub replaced: Vec<TempoMark>,
    /// The Timeline's summary of what was read and not played.
    pub ignored: Vec<(String, u32)>,
    /// The parser's warnings (deprecated forms, read and played), then the expander's
    /// ([`crate::expand::Timeline::warnings`]), for a log and the dump.
    /// [`crate::perform::compile_piece`] fills it; [`crate::perform::perform`], which starts
    /// from a Timeline, has none to give.
    pub warnings: Vec<Diagnostic>,
}

impl Report {
    /// The written note `note` came from.
    pub fn span(&self, note: NoteId) -> Option<Span> {
        self.spans.get(note as usize).copied()
    }
}

/// A performance's expression (`[[expression]]`), as applied.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Expression {
    /// The word, as printed.
    pub word: String,
    /// The position as the performance wrote it.
    pub at: String,
    /// When that is, once a pass of its bar.
    pub times: Vec<Time>,
    /// The voices it applies to, by id.
    pub voices: Vec<String>,
    /// dB on those voices' notes, until each voice's next dynamic.
    pub gain: Option<Fixed>,
    /// A share of each note's written length, exact.
    pub gate: Option<Share>,
    /// How much of its vibrato is left to each, 0 to 1.
    pub vibrato: Option<Fixed>,
    /// The tone they have from there on.
    pub tone: Option<String>,
    /// How many notes it reached.
    pub notes: u32,
}
