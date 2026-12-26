//! The Timeline: the music in the order it is played, every note at its time,
//! with nothing of ABC's left in it. An importer of another format would produce it too.

use core::fmt;

use crate::abc::ast::Span;
use crate::time::Time;
use alloc::string::String;
use alloc::vec::Vec;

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
    /// What was read and is not played, by name, with how often: decorations that only typeset or that the standard does not know, chord
    /// symbols, annotations. Sorted by name.
    pub ignored: Vec<(String, u32)>,
    /// How many ties join two spellings of one pitch (`^c-_d`): counted, so a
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
    /// Where it starts, in whole notes from the start of the piece.
    pub start: Time,
    /// The meter's length; `None` in free meter.
    pub meter: Option<Time>,
    /// The meter's beat, one over its denominator (`M:6/8`: 1/8; `M:C` 1/4, `M:C|` 1/2): the
    /// unit a performance's positions count in ([`crate::perform::file`]). `None` in free
    /// meter.
    pub beat: Option<Time>,
}

/// A tempo the score writes (§3.1.8): `beat` (the sum of the beats written) `bpm` times a
/// minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TempoMark {
    /// Where it takes effect, in whole notes from the start of the piece.
    pub at: Time,
    /// The beat it counts, in whole notes: `Q:1/4=120` counts quarters, `Q:1/8 3/8=40` a half.
    pub beat: Time,
    /// Beats a minute.
    pub bpm: u32,
    /// Where it was written.
    pub span: Span,
}

impl TempoMark {
    /// Seconds a whole note: `Q:3/8=60` is 8/3. `None` when it does not fit.
    pub fn period(&self) -> Option<crate::time::Time> {
        crate::time::period(self.beat, Time::whole(i64::from(self.bpm)))
    }
}

/// One voice of the piece, unrolled.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimelineVoice {
    /// Its `V:` id (`1` for the voice of a score with no `V:`).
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
    /// Where it starts, in whole notes from the start of the piece.
    pub at: Time,
    /// The advance: how far the voice moves on. A chord's is its first note's (§4.17).
    pub length: Time,
    /// 0 for the voice's own music, `n` for its `n`th overlay (§7.4).
    pub layer: u32,
    /// Empty: a rest, or (with `rest` false) an item every note of which was tied into the
    /// one before it, kept for its marks. Several: a chord.
    pub notes: Vec<ChordNote>,
    /// A rest (`z`, `x`, `Z`, `X`).
    pub rest: bool,
    /// On the whole item: dynamics, articulations, ornaments, slur and hairpin ends.
    pub marks: Vec<Mark>,
    /// The grace notes written before it (§4.12).
    pub graces: Vec<Grace>,
    /// The syllable a `w:` line puts under it (§5.1), and where that line is.
    pub syllable: Option<(String, Span)>,
    /// Where it was written.
    pub span: Span,
}

/// One note of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChordNote {
    /// Its sounding pitch.
    pub pitch: Pitch,
    /// This note's own length; ties already joined into it.
    pub length: Time,
    /// On this note alone: `[!accent!CE]`.
    pub marks: Vec<Mark>,
    /// The scale degree below it, sounding: the neighbour an ornament (a mordent, a turn)
    /// plays, in the key in force with the bar's accidentals as they stand at this note. Not
    /// checked against MIDI's range here: only an ornament sounds it, and the performance
    /// checks it then.
    pub lower: Pitch,
    /// The scale degree above it, sounding, found as [`ChordNote::lower`] is: a trill on G in
    /// E-flat major reaches A-flat.
    pub upper: Pitch,
    /// Where it was written.
    pub span: Span,
}

/// A group of grace notes. Their length is the performance's: each keeps only its written
/// length, as a multiple of a grace unit the performance chooses.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Grace {
    /// `{/...}`
    pub acciaccatura: bool,
    /// The notes, in order.
    pub notes: Vec<GraceNote>,
    /// Where it was written.
    pub span: Span,
}

/// A grace note, or a chord of them.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct GraceNote {
    /// Its sounding pitches: one, or a chord's.
    pub pitches: Vec<Pitch>,
    /// As written, broken rhythm applied: `{a3/2b/}` is 3/2 and 1/2.
    pub length: Time,
}

/// A mark the performance reads.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Mark {
    /// A played decoration, by its canonical name: `staccato`, `accent` (for `>`, `L`, and
    /// `emphasis`), `crescendo(` (for `<(`), `p`, `fermata`, `trill`.
    Decoration(String),
    /// A slur starts on this item (`(`).
    SlurStart {
        /// A dotted slur, `.(`.
        dotted: bool,
    },
    /// A slur ends on it.
    SlurEnd {
        /// The slur was dotted.
        dotted: bool,
    },
}

/// A sounding pitch, in equal temperament: the MIDI note number, so ABC's `C` (middle C) is
/// 60. Spelling is gone by here: `^c` and `_d` are one pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pitch(
    /// The MIDI note number. Not held to MIDI's 0 to 127 here.
    pub i32,
);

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
