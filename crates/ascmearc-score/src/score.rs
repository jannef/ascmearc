//! The event list: the compiled piece. Notes are stored whole, with an onset and
//! a length; NoteOn and NoteOff are a view of them ([`Score::wire`]).
//!
//! A [`Score`] holds only what a synthesiser plays, so anything can make one: the ABC compiler
//! ([`crate::perform::compile_piece`]), a MIDI importer, or a generator. What compiling ABC found out
//! on the way (the bars, the notes' places in the text, the warnings) is its
//! [`crate::report::Report`], beside the score and never inside it.

use crate::fixed::Fixed;
use crate::time::{Seconds, TempoMap, Time};
use alloc::string::String;
use alloc::vec::Vec;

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
    /// What its singers sing, sorted by (note, at): none but of a voice that sings its words.
    pub words: Vec<Word>,
    /// How its notes are played, sorted by (note, at): of the written notes that have a mark.
    pub marks: Vec<Marked>,
    /// The tones other than its own that a voice is given ([`Marked::tone`]), by name: `muted`.
    /// What each does to an instrument is the player's to say.
    pub tones: Vec<String>,
    /// Sorted by (channel, param, from). For each channel and param that has a lane, the ramps
    /// cover the piece from 0 to its end with no gap.
    pub channel_ramps: Vec<ChannelRamp>,
    /// The tempo map: each position's time in seconds and in samples.
    pub tempo: TempoMap,
    /// The piece's length in whole notes: where every voice's music ends. A note may ring on
    /// past it.
    pub length: Time,
    /// How the piece loops, or `None` when it plays once.
    pub looped: Option<Loop>,
    /// The piece's trim in dB (the performance's `[piece] gain`), applied on top of whatever
    /// level the player brings it to.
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
    /// −1 left to 1 right.
    pub pan: Fixed,
    /// dB.
    pub gain: Fixed,
    /// The section's players: each note played by this many voices; 1 is the sound as
    /// written.
    pub players: u16,
    /// A General MIDI program, for the MIDI export only ([`crate::midi`]).
    pub gm: Option<u8>,
}

impl Channel {
    /// Voice `id`, named by its id, centred, at 0 dB, by one player, with no General MIDI
    /// program. Which sound plays it is the player's to say, by the id.
    pub fn new(id: impl Into<String>) -> Channel {
        let id = id.into();
        Channel {
            name: id.clone(),
            id,
            pan: Fixed::ZERO,
            gain: Fixed::ZERO,
            players: 1,
            gm: None,
        }
    }
}

/// The index of a note in [`Score::notes`].
pub type NoteId = u32;

/// A note, whole: where it starts, how long it sounds, its pitch, and its gain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Note {
    /// Its index in [`Score::notes`].
    pub id: NoteId,
    /// Its channel: an index in [`Score::channels`].
    pub channel: u16,
    /// Where it starts, in whole notes from the start of the piece.
    pub onset: Time,
    /// Sounding, after the gate. Always above zero.
    pub length: Time,
    /// Semitones, 60 = middle C.
    pub pitch: Fixed,
    /// dB: the dynamic, an accent, an expression, and `mix`.
    pub gain: Fixed,
    /// How many dB of `gain` say nothing of how it is played: what two joined pieces are apart in
    /// their trims and their voices' gains ([`Score::join`]), and a performance's own `[[expression]]`s.
    pub mix: Fixed,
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
            mix: Fixed::ZERO,
        }
    }

    /// Where it stops sounding: `onset + length`.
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
    /// The note it bends.
    pub note: NoteId,
    /// What it changes.
    pub param: NoteParam,
    /// Where it starts, in whole notes from the start of the piece.
    pub from: Time,
    /// Where it ends.
    pub to: Time,
    /// The value added at `from`.
    pub start: Fixed,
    /// The value added at `to`.
    pub end: Fixed,
    /// It only leads from one level to the next, between two notes of a breath or over a seam, and is
    /// no swell the score asks for.
    pub eased: bool,
}

/// A syllable a note is sung on: a note has several when it is a breath ([`Score::words`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Word {
    /// The note.
    pub note: NoteId,
    /// Where the written note it stands under begins: its vowel's place.
    pub at: Time,
    /// As written, in the phonetic alphabet.
    pub text: String,
}

/// The marks of a written note ([`Score::marks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Marked {
    /// The note it is, or is in: a breath is one note of several.
    pub note: NoteId,
    /// Where it begins.
    pub at: Time,
    /// Its marks.
    pub marks: Marks,
    /// How much of its own vibrato whoever sings or plays it has, 0 to 1.
    pub vibrato: Fixed,
    /// The tone it has from its beginning to its end, an index in [`Score::tones`]; `None`, its
    /// instrument's own.
    pub tone: Option<u16>,
}

impl Marked {
    /// `marks` of the written note of `note` that begins at `at`, with all of its vibrato and its
    /// instrument's own tone.
    pub fn new(note: NoteId, at: Time, marks: Marks) -> Marked {
        Marked {
            note,
            at,
            marks,
            vibrato: Fixed::ONE,
            tone: None,
        }
    }

    /// Whether it says more than a note without marks does.
    pub(crate) fn says(&self) -> bool {
        self.marks != Marks::default() || self.vibrato != Fixed::ONE || self.tone.is_some()
    }
}

/// How a note is to be played, as its marks say, whatever its gate made of its length and an accent
/// of its loudness.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks(u8);

impl Marks {
    /// Every mark.
    pub const ALL: Marks = Marks(63);
    /// A slur goes on from it to its voice's next note; so does an ornament from each of its steps to
    /// the next, and a grace to its note.
    pub const SLUR: Marks = Marks(1);
    /// `!staccato!`, or a dot.
    pub const STACCATO: Marks = Marks(2);
    /// `!wedge!`.
    pub const WEDGE: Marks = Marks(4);
    /// `!tenuto!`.
    pub const TENUTO: Marks = Marks(8);
    /// `!accent!`. An ornament has it, and an sfz, on its first step.
    pub const ACCENT: Marks = Marks(16);
    /// `!sfz!`.
    pub const SFZ: Marks = Marks(32);

    /// The marks of `bits`; those past the last are left out.
    pub fn of_bits(bits: u8) -> Marks {
        Marks(bits & Marks::ALL.0)
    }

    /// A bit for each mark, in the order they stand here, the slur's the lowest.
    pub fn bits(self) -> u8 {
        self.0
    }

    /// Whether it has all of `marks`.
    pub fn has(self, marks: Marks) -> bool {
        self.0 & marks.0 == marks.0
    }

    /// These and `marks`.
    pub fn and(self, marks: Marks) -> Marks {
        Marks(self.0 | marks.0)
    }

    /// These without `marks`.
    pub fn without(self, marks: Marks) -> Marks {
        Marks(self.0 & !marks.0)
    }
}

impl Word {
    /// `text` sung on `note` at `at`.
    pub fn new(note: NoteId, at: Time, text: &str) -> Word {
        Word {
            note,
            at,
            text: text.into(),
        }
    }
}

impl NoteRamp {
    /// A ramp of `note`'s `param` from `from` to `to`, going from `start` to `end`.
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
            eased: false,
        }
    }
}

/// A straight line of a channel's param against the position, added to the channel's own
/// value. Before the first of a channel's ramps the value is that ramp's `start`, after the
/// last that ramp's `end`: a channel's ramps of one param are a curve over the whole piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChannelRamp {
    /// The channel: an index in [`Score::channels`].
    pub channel: u16,
    /// What it changes.
    pub param: ChanParam,
    /// Where it starts, in whole notes from the start of the piece.
    pub from: Time,
    /// Where it ends.
    pub to: Time,
    /// The value added at `from`.
    pub start: Fixed,
    /// The value added at `to`.
    pub end: Fixed,
}

impl ChannelRamp {
    /// A ramp of `channel`'s `param` from `from` to `to`, going from `start` to `end`.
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

/// What a [`NoteRamp`] changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum NoteParam {
    /// dB.
    Gain,
    /// Semitones.
    Pitch,
    /// dB, added to [`Note::mix`]: how much of its `Gain` lines is the mix's, in a note held over a
    /// seam or a breath of words. It changes no sound.
    Mix,
}

/// What a [`ChannelRamp`] changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum ChanParam {
    /// dB.
    Gain,
    /// −1 to 1.
    Pan,
}

/// A looped piece: the lead (before `from`) once, then the body (from `from` to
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
    /// A loop back to `from` after `rest` seconds of silence.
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
        /// Seconds a whole note.
        period: Time,
    },
    /// A note stops.
    NoteOff {
        /// Its index in [`Score::notes`].
        note: NoteId,
    },
    /// A channel's ramp starts.
    ChannelRamp(ChannelRamp),
    /// A note starts.
    NoteOn {
        /// Its index in [`Score::notes`].
        note: NoteId,
    },
    /// A note's ramp starts.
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

#[cfg(test)]
impl Score {
    /// Every note whose onset is in `[from, to)`, in order, added to `out`: two binary searches
    /// and a copy, for the property that the answers over any cut of a stretch, joined, are the
    /// answer over the whole of it.
    pub(crate) fn query(&self, from: Time, to: Time, out: &mut Vec<Note>) {
        if from >= to {
            return;
        }
        let a = self.notes.partition_point(|n| n.onset < from);
        let b = self.notes.partition_point(|n| n.onset < to);
        out.extend_from_slice(&self.notes[a..b]);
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
            words: Vec::new(),
            marks: Vec::new(),
            tones: Vec::new(),
            channel_ramps: Vec::new(),
            tempo,
            length,
            looped: None,
            gain: Fixed::ZERO,
        }
    }

    /// The score as a stream of events, the way a MIDI file or a synthesiser's queue sees it:
    /// `NoteOn`, `NoteOff`, the ramps, `Tempo`, and `Loop`, in time order (at one time: tempo,
    /// offs, channel ramps, ons, note ramps, the loop). The list itself stores whole notes.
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
    /// `D × B × den(rest)` (the tempo map's grid and base, [`TempoMap`]). `None` for a piece that does not loop.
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
