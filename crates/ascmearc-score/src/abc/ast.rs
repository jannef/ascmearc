//! The syntax tree of an ABC 2.1 file: what was written, with where.
//!
//! Nothing here is interpreted. A note is a letter, its marks, and a length as written; a key is
//! a tonic and a mode word; a repeat is a bar line's shape. Meaning (which pitch sounds, how long
//! a bar is, what a repeat plays) belongs to the stage after this one. Section numbers are those
//! of *The abc music standard 2.1*.

use alloc::string::String;
use alloc::vec::Vec;

/// A place in the source: byte offsets, `start <= end`, both on character boundaries.
///
/// A node that came out of a macro's replacement (§9) carries the span of the macro's **use**:
/// the text the transcriber wrote, never a place inside the definition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    /// The first byte.
    pub start: u32,
    /// One past the last byte.
    pub end: u32,
}

/// A fraction as written, not reduced: `3/8` stays 3 and 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fraction {
    /// The numerator.
    pub num: u32,
    /// The denominator.
    pub den: u32,
}

/// A whole file (§2.2): an optional file header, then tunes, text, and (deprecated) defaults.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AbcFile {
    /// How the file's first line says it is read (§2.1): [`Reading::Strict`] under
    /// `%abc-2.1`, [`Reading::Loose`] with no version, or one of 2.0 or less. A tune may say
    /// otherwise for itself ([`Tune::reading`]).
    pub reading: Reading,
    /// The file header (§2.2.2): empty when the file has none.
    pub header: Vec<HeaderLine>,
    /// The tunes, the free text, and the deprecated defaults, in the order written.
    pub sections: Vec<Section>,
}

/// How a file or a tune is read (§2.1, §12). The standard reads a file that declares version
/// 2.1 or higher strictly, with its errors told as errors, and one that declares no version,
/// or 2.0 or less, loosely: as well as a reader can. The loose reading turns a few errors into
/// warnings: a bar that does not add up to its meter plays as written, a tie that cannot be
/// joined is left out, a `!` that nothing closes is the old line-break (§12.2), `+name+` is a
/// decoration without `I:decoration +`, and a field may stand between `X:` and `T:`.
/// Everything else is read as strictly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reading {
    #[default]
    /// Errors are errors: a file that declares 2.1 or later.
    Strict,
    /// As well as a reader can: a file that declares no version, or 2.0 or less. A few rules become warnings.
    Loose,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A block of a file between empty lines (§2.2): a tune, free text, or defaults.
pub enum Section {
    /// A tune.
    Tune(Tune),
    /// Free text and typeset text between tunes (§2.2.3): prose, and the stylesheet
    /// directives among it (`%%text`, `%%center`, ...).
    FreeText {
        /// Where the block stands.
        span: Span,
        /// Its lines, in order.
        lines: Vec<TextLine>,
    },
    /// Fields between tunes that set defaults for the tunes after them: deprecated (§10.5.2),
    /// read with a warning.
    Defaults {
        /// Where the block stands.
        span: Span,
        /// Its fields and directives, in order.
        lines: Vec<HeaderLine>,
    },
}

/// A line of free text (§2.2.3).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextLine {
    /// Prose, without its comment and the white-space at its end.
    Text(String),
    /// A stylesheet directive among the text.
    Directive(Directive),
}

/// A line of a header: an information field or a stylesheet directive. Comments are not kept
/// (§2.2.5: code is processed as if they were removed).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HeaderLine {
    /// An information field.
    Field(Field),
    /// A stylesheet directive.
    Directive(Directive),
}

/// One tune (§2.2.1).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tune {
    /// Where the tune stands, from `X:` to its last line.
    pub span: Span,
    /// From `X:` to the first `K:`, inclusive. Stylesheet directives written directly above
    /// `X:` are its first lines.
    pub header: Vec<HeaderLine>,
    /// The tune body, after the `K:`.
    pub body: Vec<BodyLine>,
    /// The file's reading, or the one an `I:abc-version` in the file header, the defaults,
    /// or the tune's own header names (§2.1, §3.1.17).
    pub reading: Reading,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A line of a tune body (§2.2.1).
pub enum BodyLine {
    /// A line of music code.
    Music(MusicLine),
    /// A field on a line of its own, such as a `K:` or `V:` that changes key or voice.
    Field(Field),
    /// A stylesheet directive.
    Directive(Directive),
}

/// One line of music code (§2.2.1).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MusicLine {
    /// Where the line stands.
    pub span: Span,
    /// What it holds, in the order written.
    pub elements: Vec<Element>,
    /// The line ended in a backslash (§6.1.1): no score line-break here. Typesetting only.
    pub continues: bool,
}

/// An information field (§3): a line `K:...`, or inline `[K:...]` (§3.2).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Field {
    /// Where the field stands.
    pub span: Span,
    /// Its letter, as written: `K` for `K:`.
    pub letter: char,
    /// Written inline, `[K:...]`, inside a line of music.
    pub inline: bool,
    /// The value, read by the field's letter.
    pub value: FieldValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A field's value, read by its letter (§3).
pub enum FieldValue {
    /// A string-type field (`A B C D F G H N O R S T W Z`, the deprecated `E`), a remark `r:`,
    /// and any letter the standard does not define (§3: ignored). The text as written.
    Text(String),
    /// `X:` (§3.1.1); empty is legal.
    Reference(Option<u32>),
    /// `M:` (§3.1.6).
    Meter(Meter),
    /// `L:` (§3.1.7).
    UnitLength(Fraction),
    /// `Q:` (§3.1.8).
    Tempo(Tempo),
    /// `P:` in a tune header (§3.1.9): the order the parts are played in.
    PartOrder(Vec<PartItem>),
    /// `P:` in a tune body: the part that starts here.
    PartLabel(String),
    /// `K:` (§3.1.14).
    Key(Key),
    /// `I:` (§3.1.17): a directive in field form.
    Instruction(DirectiveValue),
    /// `m:` (§9).
    Macro(MacroDef),
    /// `U:` (§4.16).
    UserSymbol(UserSymbol),
    /// `V:` (§7).
    Voice(Voice),
    /// `w:` (§5.1).
    Lyrics(Vec<LyricToken>),
    /// `s:` (§4.15).
    Symbols(Vec<SymbolToken>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A meter, `M:` (§3.1.6).
pub enum Meter {
    /// `M:none`: free meter.
    None,
    /// `M:C`: common time.
    Common,
    /// `M:C|`: cut time.
    Cut,
    /// `M:6/8`, `M:(2+3+2)/8`, `M:2+3+2/8`.
    Fraction {
        /// The numerators: `[2, 3, 2]` for `(2+3+2)/8`, `[6]` for `6/8`.
        numerator: Vec<u32>,
        /// The numerators were written in parentheses.
        parenthesised: bool,
        /// The denominator.
        denominator: u32,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
/// A tempo, `Q:` (§3.1.8): its texts and its rate.
pub struct Tempo {
    /// A text before the definition: `Q:"Allegro" 1/4=120`.
    pub before: Option<String>,
    /// Its rate: beats a minute, or none.
    pub rate: TempoRate,
    /// A text after it: `Q:3/8=50 "Slowly"`.
    pub after: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
/// A tempo's rate (§3.1.8).
pub enum TempoRate {
    /// Text only: `Q:"Andante"`.
    #[default]
    None,
    /// `Q:1/4 3/8 1/4 3/8=40`: up to four beats, and beats a minute.
    Beats {
        /// The beats, `1/4` or `1/4 3/8`.
        beats: Vec<Fraction>,
        /// Beats a minute.
        bpm: u32,
    },
    /// Deprecated (§10.1): `Q:120` and `Q:C=120`, unit note lengths a minute; `Q:C3=40`
    /// counts three of them as a beat. `letter` says the `C` was written.
    UnitLengths {
        /// The `C` was written.
        letter: bool,
        /// How many unit lengths a beat is, `3` in `Q:C3=40`.
        count: Option<u32>,
        /// Beats a minute.
        bpm: u32,
    },
}

/// A term of a header `P:` (§3.1.9). Dots are legibility only and are not kept.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PartItem {
    /// A part, `A` or `A3`.
    Part {
        /// The part's letter.
        name: char,
        /// How many times it is played, when written.
        repeat: Option<u32>,
    },
    /// Parts in parentheses, `(AB)2`.
    Group {
        /// The parts inside.
        items: Vec<PartItem>,
        /// How many times the group is played, when written.
        repeat: Option<u32>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
/// A key, `K:` (§3.1.14): its signature, then its clef and other properties.
pub struct Key {
    /// The tonic, mode, and accidentals.
    pub signature: KeySignature,
    /// Clef and transposition (§4.6), in the order written.
    pub properties: Vec<Property>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
/// What a `K:` says before its properties (§3.1.14).
pub enum KeySignature {
    /// Nothing written before the properties: `K:`, `K:clef=bass`.
    #[default]
    Empty,
    /// `K:none`.
    None,
    /// `K:HP`: highland pipes, no signature drawn.
    HighlandNoSignature,
    /// `K:Hp`: highland pipes, F sharp, C sharp, G natural.
    Highland,
    /// A tonic with its mode and any accidentals written after them: `K:F#mix ^g`.
    Tonal {
        /// `A` to `G`.
        tonic: char,
        /// `#` or `b` after the tonic.
        accidental: Option<KeyAccidental>,
        /// The mode word, when written (none is major).
        mode: Option<Mode>,
        /// `exp`: the accidentals are the whole signature.
        explicit: bool,
        /// Modifying (or, with `exp`, explicit) accidentals: `^f`, `_b`, `=c`.
        accidentals: Vec<KeyNote>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A sharp or flat after a key's tonic: `F#`, `Bb`.
pub enum KeyAccidental {
    /// `#`.
    Sharp,
    /// `b`.
    Flat,
}

/// A mode word (§3.1.14): only its first three letters are read, in any case; `m` is minor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Mode {
    /// `maj`. A key with no mode word is major too, but has no mode here
    /// ([`KeySignature::Tonal`]'s `mode` is `None`).
    Major,
    /// `min`, or `m` alone.
    Minor,
    /// `ion`: the major scale.
    Ionian,
    /// `aeo`: the natural minor scale.
    Aeolian,
    /// `mix`: major with a flat seventh.
    Mixolydian,
    /// `dor`: minor with a sharp sixth.
    Dorian,
    /// `phr`: minor with a flat second.
    Phrygian,
    /// `lyd`: major with a sharp fourth.
    Lydian,
    /// `loc`: the scale from the seventh degree of major.
    Locrian,
}

/// An accidental of a key signature and the letter it is on, in the case written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct KeyNote {
    /// The accidental.
    pub accidental: Accidental,
    /// `a` to `g` or `A` to `G`, as written.
    pub letter: char,
}

/// A clef or voice property of `K:` and `V:` (§4.6, §7.1).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Property {
    /// `clef=`, or a clef name written alone.
    Clef(Clef),
    /// `middle=` (`m=`): typesetting only.
    Middle(String),
    /// `transpose=` (`t=`), in semitones.
    Transpose(i32),
    /// `octave=`.
    Octave(i32),
    /// `stafflines=`.
    StaffLines(u32),
    /// `name=` (`nm=`).
    Name(String),
    /// `subname=` (`snm=`).
    Subname(String),
    /// `stem=up` (true) or `stem=down`.
    StemUp(bool),
    /// A specifier the standard does not define: ignored, as §4.6 and §7.1 ask.
    Other {
        /// The specifier.
        key: String,
        /// Its value, when one is written.
        value: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A clef (§4.6): a name, a staff line, and an octave.
pub struct Clef {
    /// The clef's name.
    pub name: ClefName,
    /// The staff line, `bass3`.
    pub line: Option<u8>,
    /// `+8`: 1, `-8`: -1, else 0. The player transposes by this many octaves.
    pub octave: i8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A clef's name (§4.6).
pub enum ClefName {
    /// `treble`.
    Treble,
    /// `alto`.
    Alto,
    /// `tenor`.
    Tenor,
    /// `bass`.
    Bass,
    /// `perc`: percussion.
    Perc,
    /// `none`.
    None,
    /// A name after `clef=` that the standard does not list: ignored (§4.6).
    Other(String),
}

/// `m:` (§9): a target and its replacement, both as written (trimmed).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MacroDef {
    /// The text a macro use replaces.
    pub target: String,
    /// What it is replaced with.
    pub replacement: String,
    /// The target has the letter `n`: any note (§9.2).
    pub transposing: bool,
}

/// `U:` (§4.16).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UserSymbol {
    /// `H` to `W`, `h` to `w`, or `~`.
    pub symbol: char,
    /// What the letter stands for.
    pub definition: UserDefinition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// What a `U:` letter stands for (§4.16).
pub enum UserDefinition {
    /// `!trill!`: the decoration's name.
    Decoration(String),
    /// `"^+"`: the text between the quotes.
    Text(String),
    /// `!nil!` or `!none!`: the letter means nothing again.
    Nil,
}

/// `V:` (§7).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Voice {
    /// The voice's id, the text after `V:` up to the first property.
    pub id: String,
    /// Its clef and other properties, in the order written.
    pub properties: Vec<Property>,
}

/// A token of a `w:` line (§5.1).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LyricToken {
    /// A syllable as written (`~` and `\-` stay in it); `hyphen` when a `-` ends it. An empty
    /// text with a hyphen is the lone `-` that is a syllable of its own.
    Syllable {
        /// The syllable's text.
        text: String,
        /// A `-` ends it.
        hyphen: bool,
    },
    /// `_`: the syllable before is held for one more note.
    Hold,
    /// `*`: one note is skipped.
    Skip,
    /// `|`: on to the next bar.
    Bar,
}

/// A token of an `s:` line (§4.15).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SymbolToken {
    /// A decoration, `!f!`.
    Decoration(Decoration),
    /// A chord symbol or an annotation in quotes.
    Text(TextMark),
    /// `*`: one note is skipped.
    Skip,
    /// `|`: on to the next bar.
    Bar,
}

/// A stylesheet directive (§11): a `%%name ...` line.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Directive {
    /// Where the line stands.
    pub span: Span,
    /// The directive's name and arguments.
    pub value: DirectiveValue,
}

/// A directive's name and what it says. `I:name ...` carries the same (§3.1.17).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DirectiveValue {
    /// The name, `linebreak` in `%%linebreak $`.
    pub name: String,
    /// What follows it, read by the name.
    pub args: DirectiveArgs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A directive's arguments, read by its name (§11).
pub enum DirectiveArgs {
    /// `abc-charset`, `abc-version`, `abc-creator`, the text directives, and others whose
    /// value is a text.
    Text(String),
    /// `linebreak`: which symbols typeset a score line-break (§6.1.1). Empty is `<none>`.
    Linebreak(Vec<LinebreakSymbol>),
    /// `decoration`: `!` or `+` (§12.1.2).
    DecorationDialect(char),
    /// `score` and `staves` (§11.1): the tokens, in order.
    Score(Vec<ScoreToken>),
    /// `MIDI voice` (§11.2). Its `mute` would change the sound in a way the
    /// standard does not define: it is refused, so it is not here.
    MidiVoice {
        /// The voice, when the line names one.
        id: Option<String>,
        /// The General MIDI program, when written.
        instrument: Option<u32>,
        /// The bank, when written.
        bank: Option<u32>,
    },
    /// `MIDI chordprog` (§11.2).
    MidiChordProgram(u32),
    /// `propagate-accidentals` (§11.3).
    PropagateAccidentals(Propagate),
    /// `writeout-accidentals` (§11.3).
    WriteoutAccidentals(Writeout),
    /// A length (§11.4): the number as written, and `cm`, `in`, `pt`, or no unit.
    Length {
        /// The number, as written.
        number: String,
        /// `cm`, `in`, `pt`, or empty.
        unit: String,
    },
    /// A directive that takes `true` or `false` (§11.4).
    Logical(bool),
    /// A directive that takes a whole number (§11.4).
    Integer(i32),
    /// A number with decimals, as written (this crate does no floating point).
    Number(String),
    /// A font directive (§11.4.2): `size` is a number or `*`.
    Font {
        /// The font's name.
        name: String,
        /// Its size, when written.
        size: Option<String>,
    },
    /// `begintext` to `endtext` (§11.4.5): the lines between.
    TextBlock(Vec<String>),
    /// `writefields` (§11.4.6).
    WriteFields {
        /// The field letters, as written.
        fields: String,
        /// `true`: the fields are typeset; `false`: they are not.
        on: bool,
    },
    /// A directive the standard does not list: ignored, as §11.0.2 asks. Its text as written.
    Unknown(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A symbol that typesets a score line-break, as `I:linebreak` lists them (§6.1.1).
pub enum LinebreakSymbol {
    /// `<EOL>`
    Eol,
    /// `$`
    Dollar,
    /// `!`: deprecated (§10.2.1).
    Bang,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A token of `%%score` or `%%staves` (§11.1).
pub enum ScoreToken {
    /// A voice's id.
    Voice(String),
    /// One of `( ) { } [ ]`.
    Bracket(char),
    /// `|`
    Bar,
    /// `*`: the next voice floats.
    Float,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// How far an accidental reaches, `%%propagate-accidentals` (§11.3).
pub enum Propagate {
    /// `not`: only the note it is written on.
    Not,
    /// `octave`: the notes of that pitch in that octave, to the end of the bar.
    Octave,
    /// `pitch`: the notes of that letter in every octave, to the end of the bar.
    Pitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// Where the key's accidentals are typeset, `%%writeout-accidentals` (§11.3): in the key
/// signature or before the notes. Typesetting only: it changes no pitch.
pub enum Writeout {
    /// `none`, the standard's default: the key signature shows every accidental of the `K:`
    /// field, its mode's and those it adds or states explicitly.
    None,
    /// `added`: the key signature shows only the mode's accidentals; those the `K:` field adds
    /// or states explicitly are written before each note they apply to.
    Added,
    /// `all`: no key signature; every accidental, the mode's and the added ones, is written
    /// before each note it applies to.
    All,
}

/// One thing in a line of music code (§4).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Element {
    /// A note.
    Note(Note),
    /// A rest, `z` or `x` (§4.5).
    Rest(Rest),
    /// `Z4`, `X`: whole bars of rest (§4.5).
    BarRest(BarRest),
    /// A chord.
    Chord(Chord),
    /// A bar line.
    Bar(BarLine),
    /// `[1`, `|2`, `[1,3,5-7` (§4.9, §4.10).
    Ending(Ending),
    /// A tuplet's opening.
    Tuplet(Tuplet),
    /// `(` and `.(` (§4.11).
    SlurStart {
        /// Where it stands.
        span: Span,
        /// `.(`: a dotted slur.
        dotted: bool,
    },
    /// `)` and `.)`.
    SlurEnd {
        /// Where it stands.
        span: Span,
        /// `.)`.
        dotted: bool,
    },
    /// Grace notes.
    Grace(Grace),
    /// A decoration.
    Decoration(Decoration),
    /// `"Am7"` (§4.18) and `"^text"` (§4.19).
    Text(TextMark),
    /// `>`, `>>`, `<<<` (§4.4).
    BrokenRhythm(BrokenRhythm),
    /// `[K:...]` (§3.2).
    InlineField(Field),
    /// `&` (§7.4); `count` is how many were written together.
    Overlay {
        /// Where it stands.
        span: Span,
        /// How many `&` were written together.
        count: u32,
    },
    /// White-space between notes: it breaks a beam (§4.7). Typesetting only.
    Space {
        /// Where it stands.
        span: Span,
    },
    /// A back quote between notes (§4.7): legibility only, it breaks no beam.
    BeamJoin {
        /// Where it stands.
        span: Span,
    },
    /// `y` (§6.1.2). Typesetting only.
    Spacer {
        /// Where it stands.
        span: Span,
    },
    /// `$`, or `!` under `I:linebreak !` (§6.1.1). Typesetting only.
    LineBreak {
        /// Where it stands.
        span: Span,
        /// The character written.
        symbol: char,
    },
    /// One of `# * ; ? @` (§8.1): reserved, and ignored between notes.
    Reserved {
        /// Where it stands.
        span: Span,
        /// The character written.
        symbol: char,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// An accidental before a note (§4.2).
pub enum Accidental {
    /// `__`.
    DoubleFlat,
    /// `_`.
    Flat,
    /// `=`.
    Natural,
    /// `^`.
    Sharp,
    /// `^^`.
    DoubleSharp,
}

/// A length as written after a note (§4.3): `2`, `/`, `//`, `/4`, `3/2`, or nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Length {
    /// The number before any `/`.
    pub numerator: Option<u32>,
    /// How many `/` were written.
    pub slashes: u8,
    /// The number after a single `/`.
    pub denominator: Option<u32>,
}

/// `-` after a note or chord (§4.11); `.-` is dotted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tie {
    /// `.-`: a dotted tie.
    pub dotted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A note (§4.1 to §4.3): its accidental, letter, octave marks, length, and tie, as written.
pub struct Note {
    /// Where it stands.
    pub span: Span,
    /// `^`, `=`, `_`, and their doubles, when written.
    pub accidental: Option<Accidental>,
    /// `C` to `B` or `c` to `b`, as written.
    pub letter: char,
    /// Apostrophes minus commas (§4.1: any combination is read).
    pub octave: i32,
    /// Its length as written.
    pub length: Length,
    /// `-` after it.
    pub tie: Option<Tie>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A rest (§4.5): `z` or `x` and a length.
pub struct Rest {
    /// Where it stands.
    pub span: Span,
    /// `z` is printed, `x` is not.
    pub visible: bool,
    /// Its length as written.
    pub length: Length,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A rest of whole bars (§4.5): `Z`, `Z4`, `X`.
pub struct BarRest {
    /// Where it stands.
    pub span: Span,
    /// `Z` is printed, `X` is not.
    pub visible: bool,
    /// How many bars, when a number is written (none is one bar).
    pub bars: Option<u32>,
}

/// `[CEG]2-` (§4.17): each note has its own marks, length, and tie; the chord has its own
/// length (the two multiply) and tie.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Chord {
    /// Where it stands.
    pub span: Span,
    /// Its notes, in the order written.
    pub notes: Vec<ChordNote>,
    /// The chord's own length, which multiplies each note's.
    pub length: Length,
    /// `-` after the closing bracket: every note is tied.
    pub tie: Option<Tie>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A note of a chord, with the decorations written before it inside the brackets.
pub struct ChordNote {
    /// Decorations written inside the chord before this note: `[!1!C!3!E]`.
    pub decorations: Vec<Decoration>,
    /// The note.
    pub note: Note,
}

/// A bar line (§4.8): its characters as written, of `| [ ] :`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BarLine {
    /// Where it stands.
    pub span: Span,
    /// The characters as written: `|`, `||`, `|]`, `:|`, `|:`, `::`, ...
    pub shape: String,
    /// `.|`
    pub dotted: bool,
}

impl BarLine {
    /// The colons before the first bar character: `:|` is 1, `::|` is 2. For `::` and its
    /// kin with no bar character, half of them.
    pub fn repeat_end(&self) -> u32 {
        self.colons(self.shape.chars())
    }

    /// The colons after the last bar character: `|:` is 1.
    pub fn repeat_start(&self) -> u32 {
        self.colons(self.shape.chars().rev())
    }

    fn colons(&self, chars: impl Iterator<Item = char>) -> u32 {
        let run = chars.take_while(|c| *c == ':').count() as u32;
        if run as usize == self.shape.chars().count() {
            run / 2
        } else {
            run
        }
    }
}

/// A variant ending's numbers (§4.10).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Ending {
    /// Where it stands.
    pub span: Span,
    /// `[1` is true; `|1` (the number against the bar line) is false.
    pub bracket: bool,
    /// `1,3,5-7` is `[(1,1), (3,3), (5,7)]`.
    pub passes: Vec<(u32, u32)>,
}

/// `(p:q:r` (§4.13).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tuplet {
    /// Where it stands.
    pub span: Span,
    /// 2 to 9 when `q` is not written (its default is known only up to `(9`); any from 2
    /// when it is.
    pub p: u32,
    /// `q`, when written: the `p` notes take the time of `q`.
    pub q: Option<u32>,
    /// `r`, when written: how many notes the tuplet covers.
    pub r: Option<u32>,
}

/// `{...}` (§4.12).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Grace {
    /// Where it stands.
    pub span: Span,
    /// `{/...}`
    pub acciaccatura: bool,
    /// The notes, chords, and broken rhythms inside the braces.
    pub items: Vec<GraceItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A thing inside grace-note braces.
pub enum GraceItem {
    /// A note.
    Note(Note),
    /// A chord.
    Chord(Chord),
    /// A broken rhythm between two of the grace notes.
    BrokenRhythm(BrokenRhythm),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// A broken rhythm between two notes (§4.4): `>`, `<<`, ...
pub struct BrokenRhythm {
    /// Where it stands.
    pub span: Span,
    /// `>`: the note before is dotted. `<`: the note after is.
    pub dots_first: bool,
    /// 1 to 3.
    pub count: u8,
}

/// A decoration (§4.14).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Decoration {
    /// Where it stands.
    pub span: Span,
    /// What it marks.
    pub mark: Mark,
    /// The letter (or `.` or `~`) it was written with, when not as `!name!`.
    pub shorthand: Option<char>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// What a decoration marks (§4.14).
pub enum Mark {
    /// `.`
    Staccato,
    /// `!name!`, or a letter `U:` gives that name.
    Named(String),
}

/// A quoted text before a note: a chord symbol, or an annotation with its placement.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextMark {
    /// Where it stands.
    pub span: Span,
    /// One of `^ _ < > @` for an annotation (§4.19); `None` for a chord symbol (§4.18).
    pub placement: Option<char>,
    /// The text, without the placement character.
    pub text: String,
    /// The letter `U:` gave this text, when written with one.
    pub shorthand: Option<char>,
}
