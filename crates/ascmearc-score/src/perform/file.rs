//! The performance file's types and the defaults': what the toml says, before anything is
//! checked against the score. Every value keeps its place in its file, so that an error names
//! the line; a value built in code has the place `0..0`.
//!
//! # The format
//!
//! ABC says what is played; a **performance** says how, for one piece: where each voice sits
//! and how loud, how loud a dynamic is, how much of a note sounds, the tempo, the automation,
//! and the loop. Which sound plays a voice is not the score's: the program that plays the
//! score names it, by the voice's id; its own tables may share the file with these, since
//! [`Performance`] reads only its own. It is a TOML file (read with the `serde` feature), or a
//! [`Performance`] built in code.
//! The **defaults** ([`Defaults`]) hold the mark tables for every piece and must give each of
//! their fields; a piece's performance may restate any field, an ornament's one by one. The
//! crate's own defaults are [`Defaults::standard`].
//!
//! Rules every table keeps:
//!
//! - **Unknown fields are errors**, and every number is checked against its range below:
//!   nothing is clamped. Every error names its file's line and column.
//! - **Numbers that reach time are [`Exact`]**: an integer, or a fraction in a string
//!   (`"121/2"`, `"23/25"`), never a decimal. They are the tempos, the steps, the rest, the
//!   fermata, the breath, every gate, and every length of `[grace]` and `[ornament]`. Every
//!   other number (a gain, a pan) is a TOML number, read into [`Fixed`].
//! - **Gains are in dB**, added to one another; **pans** run from −1 (left) to 1 (right).
//! - **A gate** is the share of a note's written length that sounds: above 0, at most 1.
//! - **Lengths are in whole notes** (`"1/8"` is an eighth).
//! - **Positions** are strings: `"bar"`, `"bar:beat"`, or `"bar:beat+fraction"` (`"17"`,
//!   `"17:4"`, `"17:2+1/2"`, the fraction a share of the beat, below 1), and `"end"`. Bars are numbered as
//!   the score is written: the first whole bar is 1, a pickup is 0. A bar played more than once
//!   takes `@pass` (`"12@2"`); without it a position in a repeated bar means every pass. A beat
//!   is the meter's denominator (in 6/8, 1 to 6), and must be inside its bar.
//! - **Voices** are named by the score's `V:` ids (`"1"` in a tune with no `V:`); a list of
//!   voices ([`VoiceList`]) is a TOML array of ids, or `"all"`.
//!
//! The piece's own tables:
//!
//! | Table | Key | Value |
//! |---|---|---|
//! | `[piece]` | `tune` | the `X:` number of the tune to play; may be left out when the file has one tune |
//! | | `gain` | dB, the piece's trim, −24 to 12 |
//! | `[tempo]` | `beat`, `bpm` | both or neither: `bpm` beats of `beat` whole notes a minute ([`Exact`], above 0). It replaces **every** `Q:` of the score |
//! | `[[tempo.ramp]]` | `from`, `to` | positions, `from` before `to`; no two ramps overlap |
//! | | `bpm` | the tempo the ramp ends on and holds after, in beats of `[tempo].beat` (or of the `Q:` in force at `from`) |
//! | | `step` | whole notes, which must divide the ramp's span: the ramp is played in steps this long |
//! | `[[voice]]` | `id` | a voice of the score: every voice of the score needs a `[[voice]]`, and every `[[voice]]` names one |
//! | | `pan` | −1 to 1, default 0 |
//! | | `gain` | dB, −60 to 12, default 0 |
//! | | `gate` | this voice's gate, over `[gate].default` |
//! | | `players` | 1 to 32, default 1: each written note is played by this many players (a section) |
//! | | `words` | a boolean, default false: it sings its `w:` lines, IPA by syllable (ABC 2.1 §5.1); each breath, up to a rest or a breath mark, is one note whose pitch steps |
//! | | `gm` | 0 to 127: a General MIDI program, for the MIDI export only |
//! | `[[lane]]` | `voices` | the voices it moves |
//! | | `param` | `"gain"` (dB, −60 to 12) or `"pan"` (−1 to 1, and the voice's pan with it stays inside −1 to 1) |
//! | | `points` | an array of `{ at = position, value = number }`, rising in time: the value moves in a line from each point to the next, and is added on top of everything else |
//! | `[[expression]]` | `word` | the word as printed (for the reader and the dump) |
//! | | `at` | the position it starts at |
//! | | `voices` | the voices it applies to |
//! | | `gain` | dB, −60 to 12: added to each voice's dynamic for its notes from `at` until that voice's next dynamic mark, as the mix's ([`crate::score::Note::mix`]) |
//! | | `gate` | the gate of the same notes. An expression gives a `gain`, a `gate`, or both |
//! | `[loop]` | `from` | a position on a bar line: after the end, the piece plays again from here |
//! | | `rest` | seconds of silence before it does, 0 to 60 ([`Exact`]) |
//! | | `turn` | optional, a bar line: the tempo ramps that begin in its bar or later, and the lane points there, are only for the loop (a fade, a slowing). They are left out where the piece runs on into another, and a lane then keeps the value of its last point before them ([`Performance::onward`]) |
//!
//! The mark tables, which the defaults give whole and a piece may restate:
//!
//! | Table | Key | Value |
//! |---|---|---|
//! | `[dynamics]` | `pppp` … `ffff` | dB of each dynamic mark, −60 to 12 |
//! | | `start` | the dynamic before any mark, by its name (`"mf"`) |
//! | | `sfz`, `accent` | dB added to the one note, 0 to 24 |
//! | | `hairpin` | dB a hairpin with no mark at its far end moves, above 0 to 24 (one between two marks joins them) |
//! | `[gate]` | `default` | the gate of a plain note |
//! | | `slur`, `tenuto`, `staccato`, `wedge` | the gate of a note under that mark (a note that a slur goes on past takes `slur`) |
//! | | `breath` | whole notes cut from the end of the note before a breath mark, 0 to 1 |
//! | `[time]` | `fermata` | how many times its length a note or rest under a fermata lasts, 1 to 8 |
//! | `[grace]` | `length` | whole notes each grace note of `{...}` lasts, above 0 to 1 |
//! | | `acciaccatura` | the same, for `{/...}` |
//! | | `takes` | `"before"` (the time comes off the note before) or `"on"` (off the graced note) |
//! | | `most` | the largest share of a note that graces may take from it, above 0 and below 1 |
//! | `[ornament]` | `trill` | `{ step, from }`: whole notes each note of the trill lasts, and `"main"` or `"upper"`, the note it starts on |
//! | | `mordent`, `pralltriller`, `turn`, `invertedturn`, `roll` | `{ step }`: whole notes each of its notes lasts |
//! | | `arpeggio` | `{ spread }`: how far apart a chord's notes enter, low to high |
//! | | `slide` | `{ from, over }`: semitones from the note where a pitch ramp into it starts (−24 to 24), and whole notes it lasts |
//!
//! Every length of `[ornament]` is 1/256 to 1 whole note, a trill's step to 64. The tempo a whole note gets, after
//! the ramps and the fermatas, must last between 2^-14 and 2^15 seconds.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use core::ops::Range;

/// A value of a performance file with its place: the byte range of its text, which a
/// diagnostic about it is placed at. Read from a toml file (behind the `serde` feature) it is
/// where the value was written; made in code it is `0..0`. Two are equal when their values
/// are, wherever they were written.
#[derive(Clone, Debug)]
pub struct Spanned<T> {
    span: Range<usize>,
    value: T,
}

impl<T> Spanned<T> {
    /// `value`, written at `span` of its text (`0..0` for a value made in code).
    pub fn new(span: Range<usize>, value: T) -> Spanned<T> {
        Spanned { span, value }
    }

    /// The byte range of the value in its text.
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// The value.
    pub fn get_ref(&self) -> &T {
        &self.value
    }

    /// The value, to change.
    pub fn get_mut(&mut self) -> &mut T {
        &mut self.value
    }

    /// The value, without its place.
    pub fn into_inner(self) -> T {
        self.value
    }
}

impl<T: PartialEq> PartialEq for Spanned<T> {
    fn eq(&self, other: &Spanned<T>) -> bool {
        self.value == other.value
    }
}

impl<T: Eq> Eq for Spanned<T> {}

/// Through `serde_spanned`, whose place the toml reader fills.
#[cfg(feature = "serde")]
impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Spanned<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Spanned<T>, D::Error> {
        let spanned = serde_spanned::Spanned::<T>::deserialize(d)?;
        Ok(Spanned {
            span: spanned.span(),
            value: spanned.into_inner(),
        })
    }
}

use crate::fixed::Fixed;
use crate::time::Time;

/// A piece's performance (the module's "The format"): read from its file (`toml`, behind the `serde` feature),
/// or built in code ([`Performance::voice`]). It needs a `[[voice]]` for each voice of the score
/// that is not among [`Performance::known`].
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct Performance {
    /// `[piece]`: which tune, and the piece's trim.
    pub piece: Option<Spanned<PieceTable>>,
    /// `[tempo]`: a tempo in place of the score's, and its ramps.
    pub tempo: Option<Spanned<TempoTable>>,
    /// `[[voice]]`: one for each voice of the score.
    #[cfg_attr(feature = "serde", serde(default))]
    pub voice: Vec<Spanned<VoiceEntry>>,
    /// Voices a program knows whatever the piece: the one of its id is that of a voice of the score that has no
    /// `[[voice]]`. The score need not have them. A file does not say it.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub known: Vec<VoiceEntry>,
    /// `[[lane]]`: the automation of voices' gain and pan.
    #[cfg_attr(feature = "serde", serde(default))]
    pub lane: Vec<Spanned<LaneEntry>>,
    /// `[[expression]]`: printed words as a gain and a gate.
    #[cfg_attr(feature = "serde", serde(default))]
    pub expression: Vec<Spanned<ExpressionEntry>>,
    /// `[loop]`: where the piece loops back to.
    #[cfg_attr(feature = "serde", serde(rename = "loop"))]
    pub looped: Option<Spanned<LoopTable>>,
    /// `[dynamics]`, over the defaults'.
    pub dynamics: Option<Spanned<DynamicsTable>>,
    /// `[gate]`, over the defaults'.
    pub gate: Option<Spanned<GateTable>>,
    /// `[time]`, over the defaults'.
    pub time: Option<Spanned<TimeTable>>,
    /// `[grace]`, over the defaults'.
    pub grace: Option<Spanned<GraceTable>>,
    /// `[ornament]`, over the defaults', an ornament at a time.
    pub ornament: Option<Spanned<OrnamentTable>>,
}

/// The performance every piece starts from: each mark table's every field, which a
/// piece's performance may restate. [`Defaults::standard`] is the crate's own; a program may
/// read its own file instead.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct Defaults {
    /// `[dynamics]`, every field given.
    pub dynamics: Option<Spanned<DynamicsTable>>,
    /// `[gate]`, every field given.
    pub gate: Option<Spanned<GateTable>>,
    /// `[time]`, every field given.
    pub time: Option<Spanned<TimeTable>>,
    /// `[grace]`, every field given.
    pub grace: Option<Spanned<GraceTable>>,
    /// `[ornament]`, every ornament given.
    pub ornament: Option<Spanned<OrnamentTable>>,
}

/// `[piece]`: which tune, and the piece's trim.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct PieceTable {
    /// The `X:` number in the `.abc`; may be left out when there is one tune.
    pub tune: Option<Spanned<u32>>,
    /// dB, the piece's trim: on top of whatever level the player brings it to.
    pub gain: Option<Spanned<Fixed>>,
}

/// `[tempo]`: replaces every `Q:` of the score when it has a `beat` and a `bpm`. Its ramps
/// apply over whichever base there is.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct TempoTable {
    /// The beat `bpm` counts, in whole notes (`"1/4"`).
    pub beat: Option<Spanned<Exact>>,
    /// Beats a minute.
    pub bpm: Option<Spanned<Exact>>,
    /// The ritardandos and accelerandos.
    #[cfg_attr(feature = "serde", serde(default))]
    pub ramp: Vec<Spanned<RampEntry>>,
}

/// `[[tempo.ramp]]`: a ritardando or an accelerando, compiled into steps.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct RampEntry {
    /// A position, before `to`.
    pub from: Spanned<String>,
    /// A position.
    pub to: Spanned<String>,
    /// The tempo it ends on, and holds after, in beats of `[tempo].beat` (or of the score's
    /// `Q:` in force at `from`) a minute.
    pub bpm: Spanned<Exact>,
    /// Whole notes; must divide the span.
    pub step: Spanned<Exact>,
}

/// `[[voice]]`: one for each voice of the score.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct VoiceEntry {
    /// The score's `V:` id.
    pub id: Spanned<String>,
    /// −1 left to 1 right.
    pub pan: Option<Spanned<Fixed>>,
    /// dB.
    pub gain: Option<Spanned<Fixed>>,
    /// This voice's gate, over `[gate].default`.
    pub gate: Option<Spanned<Exact>>,
    /// The section's players: each written note played by this many voices.
    pub players: Option<Spanned<u32>>,
    /// It sings the words of its `w:` lines: each breath is one note, whose pitch steps, and as long as
    /// it is written unless `gate` says otherwise.
    #[cfg_attr(feature = "serde", serde(default))]
    pub words: bool,
    /// A General MIDI program, for the export only.
    pub gm: Option<Spanned<u32>>,
}

/// `[[lane]]`: automation of channels' gain or pan, keyed by position.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct LaneEntry {
    /// The voices it moves.
    pub voices: Spanned<VoiceList>,
    /// `"gain"` (dB) or `"pan"`.
    pub param: Spanned<String>,
    /// Rising in time.
    pub points: Vec<Spanned<Point>>,
}

/// A lane's value at a position; it moves in a line to the next point's.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct Point {
    /// A position.
    pub at: Spanned<String>,
    /// dB for a gain lane, −1 to 1 for a pan lane.
    pub value: Spanned<Fixed>,
}

/// `[[expression]]`: a printed word ABC has no decoration for, as a gain and a gate.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct ExpressionEntry {
    /// As printed: for the reader and the dump.
    pub word: Spanned<String>,
    /// The position it starts at.
    pub at: Spanned<String>,
    /// The voices it applies to.
    pub voices: Spanned<VoiceList>,
    /// dB on these voices' notes from `at`, until each voice's next dynamic.
    pub gain: Option<Spanned<Fixed>>,
    /// Their gate over the same notes.
    pub gate: Option<Spanned<Exact>>,
    /// How much of its own vibrato a network's artist has, 0 to 1, until each voice's next expression
    /// that names one: a dynamic says nothing of it.
    pub vibrato: Option<Spanned<Fixed>>,
    /// The tone of the instrument, such as `muted`, for the notes that begin from `at` on, until each
    /// voice's next expression that names one: [`OPEN`] is its own again.
    pub tone: Option<Spanned<String>>,
}

/// The tone that every instrument has by itself.
pub const OPEN: &str = "open";

/// `[loop]`: after its end, the piece plays again from `from`, after `rest` seconds.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct LoopTable {
    /// A bar line.
    pub from: Spanned<String>,
    /// Seconds of silence before the turn.
    pub rest: Spanned<Exact>,
    /// A bar line: what the performance does from here on is for the turn
    /// ([`Performance::onward`]).
    pub turn: Option<Spanned<String>>,
}

/// `"all"`, or a list of voice ids.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
#[non_exhaustive]
pub enum VoiceList {
    /// Must say `"all"`.
    All(String),
    /// The voices' `V:` ids.
    Some(Vec<String>),
}

/// `[dynamics]`: what a dynamic mark means, in dB.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct DynamicsTable {
    /// dB of `!pppp!`, the softest.
    pub pppp: Option<Spanned<Fixed>>,
    /// dB of `!ppp!`.
    pub ppp: Option<Spanned<Fixed>>,
    /// dB of `!pp!`.
    pub pp: Option<Spanned<Fixed>>,
    /// dB of `!p!`.
    pub p: Option<Spanned<Fixed>>,
    /// dB of `!mp!`.
    pub mp: Option<Spanned<Fixed>>,
    /// dB of `!mf!`.
    pub mf: Option<Spanned<Fixed>>,
    /// dB of `!f!`.
    pub f: Option<Spanned<Fixed>>,
    /// dB of `!ff!`.
    pub ff: Option<Spanned<Fixed>>,
    /// dB of `!fff!`.
    pub fff: Option<Spanned<Fixed>>,
    /// dB of `!ffff!`, the loudest.
    pub ffff: Option<Spanned<Fixed>>,
    /// The dynamic before any mark, by its name.
    pub start: Option<Spanned<String>>,
    /// dB on its note, then back.
    pub sfz: Option<Spanned<Fixed>>,
    /// dB on its note.
    pub accent: Option<Spanned<Fixed>>,
    /// dB a hairpin with no mark at its far end moves.
    pub hairpin: Option<Spanned<Fixed>>,
}

/// `[gate]`: the share of a note's written length that sounds. A gate reaches time (every
/// sounding end is its note's length times it), so it is [`Exact`].
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct GateTable {
    /// A plain note's.
    pub default: Option<Spanned<Exact>>,
    /// A note that a slur goes on past.
    pub slur: Option<Spanned<Exact>>,
    /// A note under `!tenuto!`.
    pub tenuto: Option<Spanned<Exact>>,
    /// A note under `!staccato!` (`.`).
    pub staccato: Option<Spanned<Exact>>,
    /// A note under `!wedge!`.
    pub wedge: Option<Spanned<Exact>>,
    /// Whole notes cut from the end of the note before a breath mark.
    pub breath: Option<Spanned<Exact>>,
}

/// `[time]`.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct TimeTable {
    /// How many times its length a note or rest under a fermata lasts.
    pub fermata: Option<Spanned<Exact>>,
}

/// `[grace]`: how grace notes take their time.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct GraceTable {
    /// Whole notes each grace note of `{...}` lasts, a written `{g}` once; `{g2}` twice that.
    pub length: Option<Spanned<Exact>>,
    /// The same, for an acciaccatura, `{/...}`.
    pub acciaccatura: Option<Spanned<Exact>>,
    /// `"before"`: the time comes off the note before; `"on"`: off the graced note.
    pub takes: Option<Spanned<String>>,
    /// The largest share of a note that graces may take from it.
    pub most: Option<Spanned<Exact>>,
}

/// `[ornament]`: what each ornament plays.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct OrnamentTable {
    /// `!trill!`, `T`: main and upper, or upper and main, alternating.
    pub trill: Option<Spanned<TrillTable>>,
    /// `!mordent!`, `!lowermordent!`, `M`: main, lower, main.
    pub mordent: Option<Spanned<StepTable>>,
    /// `!pralltriller!`, `!uppermordent!`, `P`: main, upper, main.
    pub pralltriller: Option<Spanned<StepTable>>,
    /// `!turn!`, `!invertedturnx!`: upper, main, lower, main.
    pub turn: Option<Spanned<StepTable>>,
    /// `!invertedturn!`, `!turnx!` (a stroke inverts a turn): lower, main, upper, main.
    pub invertedturn: Option<Spanned<StepTable>>,
    /// `!roll!`, `~`: main, upper, main, lower, main.
    pub roll: Option<Spanned<StepTable>>,
    /// `!arpeggio!`.
    pub arpeggio: Option<Spanned<ArpeggioTable>>,
    /// `!slide!`.
    pub slide: Option<Spanned<SlideTable>>,
}

/// A trill: its step, and the note it starts on.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct TrillTable {
    /// Whole notes each note of the trill lasts.
    pub step: Option<Spanned<Exact>>,
    /// `"main"` or `"upper"`.
    pub from: Option<Spanned<String>>,
}

/// An ornament of fixed length: whole notes each of its notes lasts.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct StepTable {
    /// Whole notes.
    pub step: Option<Spanned<Exact>>,
}

/// `!arpeggio!`: how far apart a chord's notes enter, low to high, in whole notes.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct ArpeggioTable {
    /// Whole notes.
    pub spread: Option<Spanned<Exact>>,
}

/// `!slide!`: a pitch ramp into the note.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct SlideTable {
    /// Semitones from the note's pitch where the ramp starts.
    pub from: Option<Spanned<Fixed>>,
    /// Whole notes the ramp lasts.
    pub over: Option<Spanned<Exact>>,
}

/// A number that reaches time: an integer, or a fraction in a string (`"121/2"`); never a
/// decimal ("write 121/2, not 60.5"): a decimal would bring rounding into time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exact(
    /// The number, exact.
    pub Time,
);

impl Exact {
    /// `"7/2"`, `"3"`, `"-1/2"`; `None` for anything else.
    pub fn parse(text: &str) -> Option<Exact> {
        let (num, den) = match text.split_once('/') {
            Some((n, d)) => (n, d),
            None => (text, "1"),
        };
        let digits = |s: &str| {
            let s = s.strip_prefix('-').unwrap_or(s);
            !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
        };
        if !digits(num) || !digits(den) || den.starts_with('-') {
            return None;
        }
        Time::new(num.parse().ok()?, den.parse().ok()?).map(Exact)
    }
}

impl fmt::Display for Exact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Exact {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Exact, D::Error> {
        struct Visitor;
        impl serde::de::Visitor<'_> for Visitor {
            type Value = Exact;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(
                    "an integer or a fraction in a string, such as \"121/2\": a number that \
                     reaches time is never a decimal",
                )
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Exact, E> {
                Ok(Exact(Time::whole(v)))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Exact, E> {
                i64::try_from(v)
                    .map(|v| Exact(Time::whole(v)))
                    .map_err(|_| E::custom(format!("{v} is too large")))
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Exact, E> {
                Exact::parse(v).ok_or_else(|| {
                    E::custom(format!(
                        "\"{v}\" is not an integer or a fraction such as \"121/2\""
                    ))
                })
            }
        }
        d.deserialize_any(Visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_numbers_are_integers_and_fractions() {
        assert_eq!(Exact::parse("7/2"), Time::new(7, 2).map(Exact));
        assert_eq!(Exact::parse("4"), Some(Exact(Time::whole(4))));
        assert_eq!(Exact::parse("-1/2"), Time::new(-1, 2).map(Exact));
        assert_eq!(Exact::parse("6/4"), Time::new(3, 2).map(Exact));
        for bad in ["", "1/", "/2", "1/0", "0.5", "1/-2", "a", "1 /2", "+1"] {
            assert_eq!(Exact::parse(bad), None, "{bad}");
        }
    }
}
