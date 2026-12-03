//! The syntax tree of an ABC 2.1 file: what was written, with where.
//!
//! Nothing here is interpreted. A note is a letter, its marks, and a length as written; a key is
//! a tonic and a mode word; a repeat is a bar line's shape. Meaning (which pitch sounds, how long
//! a bar is, what a repeat plays) belongs to the stage after this one. Section numbers are the
//! standard's (abc:standard:v2.1).

/// A place in the source: byte offsets, `start <= end`, both on character boundaries.
///
/// A node that came out of a macro's replacement (§9) carries the span of the macro's **use**:
/// the text the transcriber wrote, never a place inside the definition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

/// A fraction as written, not reduced: `3/8` stays 3 and 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fraction {
    pub num: u32,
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
    pub sections: Vec<Section>,
}

/// How a file or a tune is read (§2.1, §12). The standard reads a file that declares version
/// 2.1 or higher strictly, with its errors told as errors, and one that declares no version,
/// or 2.0 or less, loosely: as well as a reader can. What the loose reading relaxes here is
/// listed in `docs/dev/music.md` "The loose reading"; everything else is read as strictly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reading {
    #[default]
    Strict,
    Loose,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Section {
    Tune(Tune),
    /// Free text and typeset text between tunes (§2.2.3): prose, and the stylesheet
    /// directives among it (`%%text`, `%%center`, ...).
    FreeText {
        span: Span,
        lines: Vec<TextLine>,
    },
    /// Fields between tunes that set defaults for the tunes after them: deprecated (§10.5.2),
    /// read with a warning.
    Defaults {
        span: Span,
        lines: Vec<HeaderLine>,
    },
}

/// A line of free text (§2.2.3).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextLine {
    /// Prose, without its comment and the white-space at its end.
    Text(String),
    Directive(Directive),
}

/// A line of a header: an information field or a stylesheet directive. Comments are not kept
/// (§2.2.5: code is processed as if they were removed).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HeaderLine {
    Field(Field),
    Directive(Directive),
}

/// One tune (§2.2.1).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tune {
    pub span: Span,
    /// From `X:` to the first `K:`, inclusive. Stylesheet directives written directly above
    /// `X:` are its first lines.
    pub header: Vec<HeaderLine>,
    pub body: Vec<BodyLine>,
    /// The file's reading, or the one an `I:abc-version` in the file header, the defaults,
    /// or the tune's own header names (§2.1, §3.1.17).
    pub reading: Reading,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BodyLine {
    Music(MusicLine),
    Field(Field),
    Directive(Directive),
}

/// One line of music code (§2.2.1).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MusicLine {
    pub span: Span,
    pub elements: Vec<Element>,
    /// The line ended in a backslash (§6.1.1): no score line-break here. Typesetting only.
    pub continues: bool,
}

/// An information field (§3): a line `K:...`, or inline `[K:...]` (§3.2).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Field {
    pub span: Span,
    pub letter: char,
    pub inline: bool,
    pub value: FieldValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
pub enum Meter {
    /// `M:none`: free meter.
    None,
    /// `M:C`: common time.
    Common,
    /// `M:C|`: cut time.
    Cut,
    /// `M:6/8`, `M:(2+3+2)/8`, `M:2+3+2/8`.
    Fraction {
        numerator: Vec<u32>,
        parenthesised: bool,
        denominator: u32,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tempo {
    /// A text before the definition: `Q:"Allegro" 1/4=120`.
    pub before: Option<String>,
    pub rate: TempoRate,
    /// A text after it: `Q:3/8=50 "Slowly"`.
    pub after: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum TempoRate {
    /// Text only: `Q:"Andante"`.
    #[default]
    None,
    /// `Q:1/4 3/8 1/4 3/8=40`: up to four beats, and beats a minute.
    Beats { beats: Vec<Fraction>, bpm: u32 },
    /// Deprecated (§10.1): `Q:120` and `Q:C=120`, unit note lengths a minute; `Q:C3=40`
    /// counts three of them as a beat. `letter` says the `C` was written.
    UnitLengths {
        letter: bool,
        count: Option<u32>,
        bpm: u32,
    },
}

/// A term of a header `P:` (§3.1.9). Dots are legibility only and are not kept.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PartItem {
    Part {
        name: char,
        repeat: Option<u32>,
    },
    Group {
        items: Vec<PartItem>,
        repeat: Option<u32>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Key {
    pub signature: KeySignature,
    /// Clef and transposition (§4.6), in the order written.
    pub properties: Vec<Property>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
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
    Tonal {
        /// `A` to `G`.
        tonic: char,
        accidental: Option<KeyAccidental>,
        mode: Option<Mode>,
        /// `exp`: the accidentals are the whole signature.
        explicit: bool,
        /// Modifying (or, with `exp`, explicit) accidentals: `^f`, `_b`, `=c`.
        accidentals: Vec<KeyNote>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyAccidental {
    Sharp,
    Flat,
}

/// A mode word (§3.1.14): only its first three letters are read, in any case; `m` is minor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Mode {
    Major,
    Minor,
    Ionian,
    Aeolian,
    Mixolydian,
    Dorian,
    Phrygian,
    Lydian,
    Locrian,
}

/// An accidental of a key signature and the letter it is on, in the case written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct KeyNote {
    pub accidental: Accidental,
    pub letter: char,
}

/// A clef or voice property of `K:` and `V:` (§4.6, §7.1).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Property {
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
        key: String,
        value: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Clef {
    pub name: ClefName,
    /// The staff line, `bass3`.
    pub line: Option<u8>,
    /// `+8`: 1, `-8`: -1, else 0. The player transposes by this many octaves.
    pub octave: i8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClefName {
    Treble,
    Alto,
    Tenor,
    Bass,
    Perc,
    None,
    /// A name after `clef=` that the standard does not list: ignored (§4.6).
    Other(String),
}

/// `m:` (§9): a target and its replacement, both as written (trimmed).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MacroDef {
    pub target: String,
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
    pub definition: UserDefinition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
    pub id: String,
    pub properties: Vec<Property>,
}

/// A token of a `w:` line (§5.1).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LyricToken {
    /// A syllable as written (`~` and `\-` stay in it); `hyphen` when a `-` ends it. An empty
    /// text with a hyphen is the lone `-` that is a syllable of its own.
    Syllable { text: String, hyphen: bool },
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
    Decoration(Decoration),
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
    pub span: Span,
    pub value: DirectiveValue,
}

/// A directive's name and what it says. `I:name ...` carries the same (§3.1.17).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DirectiveValue {
    pub name: String,
    pub args: DirectiveArgs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
    /// `MIDI voice` (§11.2). Its `mute` is refused (design §4.2), so it is not here.
    MidiVoice {
        id: Option<String>,
        instrument: Option<u32>,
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
        number: String,
        unit: String,
    },
    Logical(bool),
    Integer(i32),
    /// A number with decimals, as written (this crate does no floating point).
    Number(String),
    /// A font directive (§11.4.2): `size` is a number or `*`.
    Font {
        name: String,
        size: Option<String>,
    },
    /// `begintext` to `endtext` (§11.4.5): the lines between.
    TextBlock(Vec<String>),
    /// `writefields` (§11.4.6).
    WriteFields {
        fields: String,
        on: bool,
    },
    /// A directive the standard does not list: ignored, as §11.0.2 asks. Its text as written.
    Unknown(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
pub enum ScoreToken {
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
pub enum Propagate {
    Not,
    Octave,
    Pitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Writeout {
    None,
    Added,
    All,
}

/// One thing in a line of music code (§4).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Element {
    Note(Note),
    Rest(Rest),
    /// `Z4`, `X`: whole bars of rest (§4.5).
    BarRest(BarRest),
    Chord(Chord),
    Bar(BarLine),
    /// `[1`, `|2`, `[1,3,5-7` (§4.9, §4.10).
    Ending(Ending),
    Tuplet(Tuplet),
    /// `(` and `.(` (§4.11).
    SlurStart {
        span: Span,
        dotted: bool,
    },
    /// `)` and `.)`.
    SlurEnd {
        span: Span,
        dotted: bool,
    },
    Grace(Grace),
    Decoration(Decoration),
    /// `"Am7"` (§4.18) and `"^text"` (§4.19).
    Text(TextMark),
    /// `>`, `>>`, `<<<` (§4.4).
    BrokenRhythm(BrokenRhythm),
    /// `[K:...]` (§3.2).
    InlineField(Field),
    /// `&` (§7.4); `count` is how many were written together.
    Overlay {
        span: Span,
        count: u32,
    },
    /// White-space between notes: it breaks a beam (§4.7). Typesetting only.
    Space {
        span: Span,
    },
    /// A back quote between notes (§4.7): legibility only, it breaks no beam.
    BeamJoin {
        span: Span,
    },
    /// `y` (§6.1.2). Typesetting only.
    Spacer {
        span: Span,
    },
    /// `$`, or `!` under `I:linebreak !` (§6.1.1). Typesetting only.
    LineBreak {
        span: Span,
        symbol: char,
    },
    /// One of `# * ; ? @` (§8.1): reserved, and ignored between notes.
    Reserved {
        span: Span,
        symbol: char,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Accidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

/// A length as written after a note (§4.3): `2`, `/`, `//`, `/4`, `3/2`, or nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Length {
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
    pub dotted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Note {
    pub span: Span,
    pub accidental: Option<Accidental>,
    /// `C` to `B` or `c` to `b`, as written.
    pub letter: char,
    /// Apostrophes minus commas (§4.1: any combination is read).
    pub octave: i32,
    pub length: Length,
    pub tie: Option<Tie>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Rest {
    pub span: Span,
    /// `z` is printed, `x` is not.
    pub visible: bool,
    pub length: Length,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BarRest {
    pub span: Span,
    /// `Z` is printed, `X` is not.
    pub visible: bool,
    pub bars: Option<u32>,
}

/// `[CEG]2-` (§4.17): each note has its own marks, length, and tie; the chord has its own
/// length (the two multiply) and tie.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Chord {
    pub span: Span,
    pub notes: Vec<ChordNote>,
    pub length: Length,
    pub tie: Option<Tie>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChordNote {
    /// Decorations written inside the chord before this note: `[!1!C!3!E]`.
    pub decorations: Vec<Decoration>,
    pub note: Note,
}

/// A bar line (§4.8): its characters as written, of `| [ ] :`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BarLine {
    pub span: Span,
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
    pub span: Span,
    /// 2 to 9 when `q` is not written (its default is known only up to `(9`); any from 2
    /// when it is.
    pub p: u32,
    pub q: Option<u32>,
    pub r: Option<u32>,
}

/// `{...}` (§4.12).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Grace {
    pub span: Span,
    /// `{/...}`
    pub acciaccatura: bool,
    pub items: Vec<GraceItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GraceItem {
    Note(Note),
    Chord(Chord),
    BrokenRhythm(BrokenRhythm),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BrokenRhythm {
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
    pub span: Span,
    pub mark: Mark,
    /// The letter (or `.` or `~`) it was written with, when not as `!name!`.
    pub shorthand: Option<char>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
    pub span: Span,
    /// One of `^ _ < > @` for an annotation (§4.19); `None` for a chord symbol (§4.18).
    pub placement: Option<char>,
    /// The text, without the placement character.
    pub text: String,
    /// The letter `U:` gave this text, when written with one.
    pub shorthand: Option<char>,
}
