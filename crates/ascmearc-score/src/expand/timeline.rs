//! The Timeline (design §5.2): the music in the order it is played, every note at its time,
//! with nothing of ABC's left in it. An importer of another format would produce it too.

use std::fmt;

use crate::abc::ast::Span;
use crate::time::Time;

/// A whole piece, unrolled.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Timeline {
    /// In the order the score names them.
    pub voices: Vec<TimelineVoice>,
    /// The bar map, unrolled: one entry per bar as played (the first voice's).
    pub bars: Vec<Bar>,
    /// The score's own tempo marks (`Q:`), at their times, sorted.
    pub tempo: Vec<TempoMark>,
    /// Where the piece ends: every voice's advances end here. A chord's note longer than its
    /// chord may ring on past it (§4.17: each note sounds its own length).
    pub length: Time,
    /// What was read and is not played, by name, with how often (design §4.2's "ignored"
    /// summary): decorations that only typeset or that the standard does not know, chord
    /// symbols, annotations. Sorted by name.
    pub ignored: Vec<(String, u32)>,
    /// How many ties join two spellings of one pitch (`^c-_d`, design §5.6): counted, so a
    /// slip is seen.
    pub enharmonic_ties: u32,
    /// What a tune read loosely (§2.1, §12.2) plays otherwise than written: each bar that does
    /// not add up to its meter, played as written, and each tie that cannot be joined, left
    /// out. A strict tune refuses those instead, and has none. The parser's own warnings are [`crate::abc::Parsed::warnings`].
    pub warnings: Vec<crate::Diagnostic>,
}

/// One bar as played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Bar {
    /// Its number as written, from 1; a pickup is bar 0.
    pub number: u32,
    /// Which pass of its repeat (or which playing of its part) this is, from 1.
    pub pass: u32,
    pub start: Time,
    /// The meter's length; `None` in free meter.
    pub meter: Option<Time>,
    /// The meter's beat, one over its denominator (`M:6/8`: 1/8; `M:C` 1/4, `M:C|` 1/2): the
    /// unit a performance file's positions count in (design §6.1). `None` in free meter.
    pub beat: Option<Time>,
}

/// A tempo the score writes (§3.1.8): `beat` (the sum of the beats written) `bpm` times a
/// minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TempoMark {
    pub at: Time,
    pub beat: Time,
    pub bpm: u32,
    pub span: Span,
}

impl TempoMark {
    /// Seconds a whole note (design §7.3): `Q:3/8=60` is 8/3.
    pub fn period(&self) -> Option<crate::time::Time> {
        crate::time::period(self.beat, Time::whole(i64::from(self.bpm)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimelineVoice {
    pub id: String,
    /// Its `name=`, or its id when it has none.
    pub name: String,
    /// Where it is first named: its `V:` field, or its first bar for the voice of a score with
    /// none.
    pub span: Span,
    /// Sorted by layer, then by time: a voice's own music is layer 0, and each overlay (`&`)
    /// a layer above it.
    pub items: Vec<Item>,
}

/// A note, a chord, or a rest, as played.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Item {
    pub at: Time,
    /// The advance: how far the voice moves on. A chord's is its first note's (§4.17).
    pub length: Time,
    /// 0 for the voice's own music, `n` for its `n`th overlay (§7.4).
    pub layer: u32,
    /// Empty: a rest, or (with `rest` false) an item every note of which was tied into the
    /// one before it, kept for its marks. Several: a chord.
    pub notes: Vec<ChordNote>,
    pub rest: bool,
    /// On the whole item: dynamics, articulations, ornaments, slur and hairpin ends.
    pub marks: Vec<Mark>,
    /// The grace notes written before it (§4.12).
    pub graces: Vec<Grace>,
    /// Where it was written.
    pub span: Span,
}

/// One note of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChordNote {
    pub pitch: Pitch,
    /// This note's own length; ties already joined into it (design §5.6).
    pub length: Time,
    /// On this note alone: `[!accent!CE]`.
    pub marks: Vec<Mark>,
    /// The scale degree below it and the one above, sounding (design §6.2: an ornament's
    /// neighbours): the key in force with the bar's accidentals as they stand at this note. A
    /// trill on G in E-flat major reaches A-flat. Not checked against MIDI's
    /// range here: only an ornament sounds them, and the performance checks it then.
    pub lower: Pitch,
    pub upper: Pitch,
    pub span: Span,
}

/// A group of grace notes. Their length is the performance's (design §6.2): each keeps only
/// its written length, as a multiple of a grace unit the performance chooses.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Grace {
    /// `{/...}`
    pub acciaccatura: bool,
    pub notes: Vec<GraceNote>,
    pub span: Span,
}

/// A grace note, or a chord of them.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct GraceNote {
    pub pitches: Vec<Pitch>,
    /// As written, broken rhythm applied: `{a3/2b/}` is 3/2 and 1/2.
    pub length: Time,
}

/// A mark the performance reads (design §4.4).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Mark {
    /// A played decoration, by its canonical name: `staccato`, `accent` (for `>`, `L`, and
    /// `emphasis`), `crescendo(` (for `<(`), `p`, `fermata`, `trill`.
    Decoration(String),
    /// A slur starts on this item (`(`); `dotted` for `.(`.
    SlurStart { dotted: bool },
    /// A slur ends on it.
    SlurEnd { dotted: bool },
}

/// A sounding pitch, in equal temperament: the MIDI note number, so ABC's `C` (middle C) is
/// 60. Spelling is gone by here: `^c` and `_d` are one pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pitch(pub i32);

impl fmt::Display for Pitch {
    /// `C4` (60), `F#3`, `C-1` (0). Sharps only: the spelling is gone.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const NAMES: [&str; 12] = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let octave = self.0.div_euclid(12) - 1;
        let name = NAMES[self.0.rem_euclid(12) as usize];
        write!(f, "{name}{octave}")
    }
}

impl Timeline {
    /// How many notes sound in the piece: each chord note once, ties joined.
    pub fn note_count(&self) -> usize {
        self.voices
            .iter()
            .flat_map(|v| &v.items)
            .map(|i| i.notes.len())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::Pitch;

    #[test]
    fn pitch_names() {
        assert_eq!(Pitch(60).to_string(), "C4");
        assert_eq!(Pitch(69).to_string(), "A4");
        assert_eq!(Pitch(61).to_string(), "C#4");
        assert_eq!(Pitch(0).to_string(), "C-1");
        assert_eq!(Pitch(-1).to_string(), "B-2");
        assert_eq!(Pitch(27).to_string(), "D#1");
    }
}
