//! The event list (design §7.1): the compiled piece. Notes are stored whole, with an onset and
//! a length; NoteOn and NoteOff are a view of them ([`Score::wire`]).

use crate::abc::ast::Span;
use crate::expand::{Bar, TempoMark};
use crate::fixed::Fixed;
use crate::time::{Ratio, Seconds, TempoMap, Time};

/// A compiled piece.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    /// One a voice of the score, in the score's order.
    pub channels: Vec<Channel>,
    /// Sorted by (onset, channel, pitch, then the place it was written); a note's id is its
    /// index here.
    pub notes: Vec<Note>,
    /// Sorted by (note, from).
    pub note_ramps: Vec<NoteRamp>,
    /// Sorted by (channel, param, from). For each channel and param that has a lane, the ramps
    /// cover the piece from 0 to its end with no gap.
    pub channel_ramps: Vec<ChannelRamp>,
    pub tempo: TempoMap,
    /// The bar map, as played.
    pub bars: Vec<Bar>,
    pub length: Time,
    pub looped: Option<Loop>,
    /// The piece's trim in dB, after the loudness reference (`[piece].gain`, design §10.5).
    pub gain: Fixed,
    /// The `X:` number it was compiled from.
    pub tune: u32,
    /// The performance's expressions, for the dump: each word beside what it was turned into.
    pub expressions: Vec<Expression>,
    /// The score's `Q:` marks a performance's `[tempo]` replaced (design §6.3), for the dump.
    pub replaced: Vec<TempoMark>,
    /// The Timeline's summary of what was read and not played.
    pub ignored: Vec<(String, u32)>,
    /// The parser's warnings (design §4.1: deprecated forms, read and played), for the log and
    /// the dump. [`crate::perform::compile`] fills it; [`crate::perform::perform`], which starts
    /// from a Timeline, has none to give.
    pub warnings: Vec<crate::abc::Diagnostic>,
}

/// A voice of the score, as the synthesiser plays it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    /// The score's voice id.
    pub id: String,
    /// Its `name=`, or its id.
    pub name: String,
    /// The `[[voice]]`'s patch: whatever names a sound to the synthesiser that plays the score
    /// (the game checks it against its sounds).
    pub patch: String,
    /// −1 left to 1 right.
    pub pan: Fixed,
    /// dB.
    pub gain: Fixed,
    /// The most of its notes sounding at once that the performance allows, tails included
    /// (design §9.4); `None`: only the piece's limit.
    pub voices: Option<u32>,
    /// The section's players (#2451): each note played by this many voices, 1 to 32; 1 is the
    /// patch as written.
    pub players: u16,
    /// A General MIDI program, for the export only (design §13).
    pub gm: Option<u8>,
}

/// The index of a note in [`Score::notes`].
pub type NoteId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub id: NoteId,
    pub channel: u16,
    pub onset: Time,
    /// Sounding, after the gate. Always above zero.
    pub length: Time,
    /// Semitones, 60 = middle C.
    pub pitch: Fixed,
    /// dB: the dynamic, an accent, an expression.
    pub gain: Fixed,
    /// The written note it came from.
    pub span: Span,
}

impl Note {
    pub fn end(&self) -> Time {
        self.onset
            .checked_add(self.length)
            .expect("a compiled note's end fits")
    }
}

/// A straight line of a note's param against the position, from `from` to `to`, added to the
/// note's own value. Inside its note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteRamp {
    pub note: NoteId,
    pub param: NoteParam,
    pub from: Time,
    pub to: Time,
    pub start: Fixed,
    pub end: Fixed,
}

/// A straight line of a channel's param against the position, added to the channel's own
/// value. Before the first of a channel's ramps the value is that ramp's `start`, after the
/// last that ramp's `end` (design §7.1: a lane is a curve over the whole piece).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelRamp {
    pub channel: u16,
    pub param: ChanParam,
    pub from: Time,
    pub to: Time,
    pub start: Fixed,
    pub end: Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteParam {
    /// dB.
    Gain,
    /// Semitones.
    Pitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChanParam {
    /// dB.
    Gain,
    /// −1 to 1.
    Pan,
}

/// A looped piece (design §7.4): the lead (before `from`) once, then the body (from `from` to
/// the end) and `rest` seconds of silence, again and again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loop {
    /// A bar line.
    pub from: Time,
    /// Seconds.
    pub rest: Ratio,
}

/// A performance's expression (design §6.1), as applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expression {
    pub word: String,
    /// The position as the performance wrote it.
    pub at: String,
    pub voices: Vec<String>,
    pub gain: Option<Fixed>,
    /// A share of each note's written length, exact.
    pub gate: Option<Ratio>,
    /// How many notes it reached.
    pub notes: u32,
}

/// An event of the wire view, at its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    /// The segment of the tempo map that starts here: seconds a whole note.
    Tempo {
        period: Ratio,
    },
    NoteOff {
        note: NoteId,
    },
    ChannelRamp(ChannelRamp),
    NoteOn {
        note: NoteId,
    },
    NoteRamp(NoteRamp),
    /// The end of the body, where a looped piece turns back to `from` after `rest` seconds.
    Loop(Loop),
}

impl Wire {
    fn rank(&self) -> u8 {
        match self {
            Wire::Tempo { .. } => 0,
            Wire::NoteOff { .. } => 1,
            Wire::ChannelRamp(_) => 2,
            Wire::NoteOn { .. } => 3,
            Wire::NoteRamp(_) => 4,
            Wire::Loop(_) => 5,
        }
    }
}

impl Score {
    /// #2303's event names: `NoteOn`, `NoteOff`, the ramps, `Tempo`, and `Loop`, in time order
    /// (at one time: tempo, offs, channel ramps, ons, note ramps, the loop). For the exporter, the
    /// dump, and the tests that speak of events; the list itself stores whole notes.
    pub fn wire(&self) -> Vec<(Time, Wire)> {
        let mut out = Vec::new();
        let d = i64::try_from(self.tempo.grid).expect("D is at most 2^32");
        for s in &self.tempo.segments {
            let at = Time::new(i64::try_from(s.from).expect("fits"), d).expect("D is not 0");
            let b = i64::try_from(self.tempo.base).expect("B is at most 2^48");
            let period = Time::new(i64::try_from(s.period).expect("fits"), b).expect("B is not 0");
            out.push((at, Wire::Tempo { period }));
        }
        for n in &self.notes {
            out.push((n.onset, Wire::NoteOn { note: n.id }));
            out.push((n.end(), Wire::NoteOff { note: n.id }));
        }
        for r in &self.note_ramps {
            out.push((r.from, Wire::NoteRamp(*r)));
        }
        for r in &self.channel_ramps {
            out.push((r.from, Wire::ChannelRamp(*r)));
        }
        if let Some(l) = self.looped {
            out.push((self.length, Wire::Loop(l)));
        }
        out.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.rank().cmp(&b.1.rank()))
                .then_with(|| id_of(&a.1).cmp(&id_of(&b.1)))
        });
        out
    }

    /// The seconds of one pass of a looped piece: `S(end) − S(from) + rest`, exactly, over
    /// `D × B × den(rest)` (design §7.4). `None` for a piece that does not loop.
    pub fn pass_seconds(&self) -> Option<Seconds> {
        let l = self.looped?;
        let end = self.tempo.seconds(self.tempo.end)?;
        let from = self.tempo.seconds_at(l.from)?;
        let body = end.checked_sub(from)?;
        let rd = i128::from(l.rest.den());
        Some(Seconds {
            num: body
                .num
                .checked_mul(rd)?
                .checked_add(i128::from(l.rest.num()).checked_mul(body.den)?)?,
            den: body.den.checked_mul(rd)?,
        })
    }
}

fn id_of(w: &Wire) -> (u32, u8, u32) {
    match w {
        Wire::NoteOn { note } | Wire::NoteOff { note } => (*note, 0, 0),
        Wire::NoteRamp(r) => (r.note, r.param as u8, 0),
        Wire::ChannelRamp(r) => (u32::from(r.channel), r.param as u8, 0),
        Wire::Tempo { .. } | Wire::Loop(_) => (0, 0, 0),
    }
}
