//! The event list (design §7.1): the compiled piece. Notes are stored whole, with an onset and
//! a length; NoteOn and NoteOff are a view of them ([`Score::wire`]).
//!
//! A [`Score`] holds only what a synthesiser plays, so anything can make one: the ABC compiler
//! ([`crate::perform::compile_piece`]), a MIDI importer, or a generator. What compiling ABC found out
//! on the way (the bars, the notes' places in the text, the warnings) is its
//! [`crate::report::Report`], beside the score and never inside it.

use crate::fixed::Fixed;
use crate::time::{Seconds, TempoMap, Time};

/// A compiled piece: its events.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Score {
    /// One a voice of the score, in the score's order.
    pub channels: Vec<Channel>,
    /// Sorted by onset (the compiler's ties: channel, pitch, then the place it was written); a
    /// note's id is its index here.
    pub notes: Vec<Note>,
    /// Sorted by (note, from).
    pub note_ramps: Vec<NoteRamp>,
    /// Sorted by (channel, param, from). For each channel and param that has a lane, the ramps
    /// cover the piece from 0 to its end with no gap.
    pub channel_ramps: Vec<ChannelRamp>,
    pub tempo: TempoMap,
    pub length: Time,
    pub looped: Option<Loop>,
    /// The piece's trim in dB, after the loudness reference (`[piece].gain`, design §10.5).
    pub gain: Fixed,
}

/// A voice of the score, as the synthesiser plays it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
    /// The section's players (#2451): each note played by this many voices, 1 to 32; 1 is the
    /// patch as written.
    pub players: u16,
    /// A General MIDI program, for the export only (design §13).
    pub gm: Option<u8>,
}

impl Channel {
    /// Voice `id`, played by `patch`, named by its id, centred, at 0 dB, by one player, with no
    /// General MIDI program.
    pub fn new(id: impl Into<String>, patch: impl Into<String>) -> Channel {
        let id = id.into();
        Channel {
            name: id.clone(),
            id,
            patch: patch.into(),
            pan: Fixed::ZERO,
            gain: Fixed::ZERO,
            players: 1,
            gm: None,
        }
    }
}

/// The index of a note in [`Score::notes`].
pub type NoteId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
}

impl Note {
    /// Note `id` of `channel`, at `onset` for `length`, at `pitch` and `gain`.
    pub fn new(
        id: NoteId,
        channel: u16,
        onset: Time,
        length: Time,
        pitch: Fixed,
        gain: Fixed,
    ) -> Note {
        Note {
            id,
            channel,
            onset,
            length,
            pitch,
            gain,
        }
    }

    pub fn end(&self) -> Time {
        self.onset
            .checked_add(self.length)
            .expect("a compiled note's end fits")
    }
}

/// A straight line of a note's param against the position, from `from` to `to`, added to the
/// note's own value. Inside its note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct NoteRamp {
    pub note: NoteId,
    pub param: NoteParam,
    pub from: Time,
    pub to: Time,
    pub start: Fixed,
    pub end: Fixed,
}

impl NoteRamp {
    pub fn new(
        note: NoteId,
        param: NoteParam,
        (from, to): (Time, Time),
        (start, end): (Fixed, Fixed),
    ) -> NoteRamp {
        NoteRamp {
            note,
            param,
            from,
            to,
            start,
            end,
        }
    }
}

/// A straight line of a channel's param against the position, added to the channel's own
/// value. Before the first of a channel's ramps the value is that ramp's `start`, after the
/// last that ramp's `end` (design §7.1: a lane is a curve over the whole piece).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChannelRamp {
    pub channel: u16,
    pub param: ChanParam,
    pub from: Time,
    pub to: Time,
    pub start: Fixed,
    pub end: Fixed,
}

impl ChannelRamp {
    pub fn new(
        channel: u16,
        param: ChanParam,
        (from, to): (Time, Time),
        (start, end): (Fixed, Fixed),
    ) -> ChannelRamp {
        ChannelRamp {
            channel,
            param,
            from,
            to,
            start,
            end,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum NoteParam {
    /// dB.
    Gain,
    /// Semitones.
    Pitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum ChanParam {
    /// dB.
    Gain,
    /// −1 to 1.
    Pan,
}

/// A looped piece (design §7.4): the lead (before `from`) once, then the body (from `from` to
/// the end) and `rest` seconds of silence, again and again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Loop {
    /// A bar line.
    pub from: Time,
    /// Seconds.
    pub rest: Time,
}

impl Loop {
    pub fn new(from: Time, rest: Time) -> Loop {
        Loop { from, rest }
    }
}

/// An event of the wire view, at its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WireEvent {
    /// The segment of the tempo map that starts here: seconds a whole note.
    Tempo {
        period: Time,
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

impl WireEvent {
    fn rank(&self) -> u8 {
        match self {
            WireEvent::Tempo { .. } => 0,
            WireEvent::NoteOff { .. } => 1,
            WireEvent::ChannelRamp(_) => 2,
            WireEvent::NoteOn { .. } => 3,
            WireEvent::NoteRamp(_) => 4,
            WireEvent::Loop(_) => 5,
        }
    }
}

impl Score {
    /// A score of `length` with its tempo map, and nothing in it yet: no channel, no note, no
    /// ramp, no loop, no trim. Whoever makes one fills the lists in their order (above).
    pub fn new(tempo: TempoMap, length: Time) -> Score {
        Score {
            channels: Vec::new(),
            notes: Vec::new(),
            note_ramps: Vec::new(),
            channel_ramps: Vec::new(),
            tempo,
            length,
            looped: None,
            gain: Fixed::ZERO,
        }
    }

    /// #2303's event names: `NoteOn`, `NoteOff`, the ramps, `Tempo`, and `Loop`, in time order
    /// (at one time: tempo, offs, channel ramps, ons, note ramps, the loop). For the exporter, the
    /// dump, and the tests that speak of events; the list itself stores whole notes.
    pub fn wire(&self) -> Vec<(Time, WireEvent)> {
        let mut out = Vec::new();
        let d = i64::try_from(self.tempo.grid).expect("D is at most 2^32");
        for s in &self.tempo.segments {
            let at = Time::new(i64::try_from(s.from).expect("fits"), d).expect("D is not 0");
            let b = i64::try_from(self.tempo.base).expect("B is at most 2^48");
            let period = Time::new(i64::try_from(s.period).expect("fits"), b).expect("B is not 0");
            out.push((at, WireEvent::Tempo { period }));
        }
        for n in &self.notes {
            out.push((n.onset, WireEvent::NoteOn { note: n.id }));
            out.push((n.end(), WireEvent::NoteOff { note: n.id }));
        }
        for r in &self.note_ramps {
            out.push((r.from, WireEvent::NoteRamp(*r)));
        }
        for r in &self.channel_ramps {
            out.push((r.from, WireEvent::ChannelRamp(*r)));
        }
        if let Some(l) = self.looped {
            out.push((self.length, WireEvent::Loop(l)));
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

fn id_of(w: &WireEvent) -> (u32, u8, u32) {
    match w {
        WireEvent::NoteOn { note } | WireEvent::NoteOff { note } => (*note, 0, 0),
        WireEvent::NoteRamp(r) => (r.note, r.param as u8, 0),
        WireEvent::ChannelRamp(r) => (u32::from(r.channel), r.param as u8, 0),
        WireEvent::Tempo { .. } | WireEvent::Loop(_) => (0, 0, 0),
    }
}
