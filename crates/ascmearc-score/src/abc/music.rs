//! Music code (§4): one logical line of it to its elements.
//!
//! The parser is a hand-written scanner with one character of decision and at most two of
//! look-ahead. It nests nowhere (a chord holds notes, a grace group holds notes and chords),
//! so its stack is flat whatever the input.

use super::ast::{
    Accidental, BarLine, BarRest, BrokenRhythm, Chord, ChordNote, Decoration, Element, Ending,
    Field, Grace, GraceItem, Length, Mark, Note, Rest, Span, SymbolToken, TextMark, Tie, Tuplet,
    UserDefinition,
};
use super::decoration::{Support, answer, is_standard};
use super::field;
use super::source::{Ch, Cursor, Sink, text_of};
use super::state::{Place, State};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// An error was reported to the sink; the caller recovers.
pub(crate) struct Reported;

type Parsed<T> = Result<T, Reported>;

/// The longest run of `/` after a note: `A////////////////` is a 65536th of the unit.
const MAX_SLASHES: u8 = 16;

/// What, before a second `!`, tells that a loose reading's `!` starts no decoration (§12.2): a
/// space, or a bar line's characters.
pub(crate) const ENDS_A_BANG: &[char] = &[' ', '\t', '|', '[', ':', ']'];

/// The elements of one line of music code. Errors go to the sink; after one the parser goes
/// on from the next bar line. `joined` says the line before ended in a
/// backslash, and `continues` that this one does: the white-space where two such lines meet
/// is kept (§6.1.1 allows it before the backslash or at the start of the next line).
pub(crate) fn parse_line(
    chars: &[Ch],
    eol: u32,
    joined: bool,
    continues: bool,
    st: &mut State,
    sink: &mut Sink<'_>,
) -> Vec<Element> {
    let mut parser = Parser {
        cur: Cursor::new(chars, eol),
        st,
        sink,
        bar_end: None,
    };
    let mut elements = Vec::new();
    while !parser.cur.at_end() && !parser.sink.full() {
        let from = parser.cur.pos;
        match parser.element(elements.is_empty() && !joined) {
            Ok(Some(element)) => elements.push(element),
            Ok(None) => {}
            Err(Reported) => parser.recover(from),
        }
    }
    // White-space at the end of a line is nothing (§8).
    if !continues && matches!(elements.last(), Some(Element::Space { .. })) {
        elements.pop();
    }
    elements
}

/// The tokens of an `s:` line (§4.15): decorations, chord symbols and annotations, `*`, `|`.
pub(crate) fn parse_symbol_line(
    chars: &[Ch],
    eol: u32,
    st: &mut State,
    sink: &mut Sink<'_>,
) -> Option<Vec<SymbolToken>> {
    let mut parser = Parser {
        cur: Cursor::new(chars, eol),
        st,
        sink,
        bar_end: None,
    };
    let mut tokens = Vec::new();
    loop {
        parser.cur.skip_spaces();
        let from = parser.cur.pos;
        let Some(c) = parser.cur.peek() else {
            return Some(tokens);
        };
        let token = match c {
            '*' => {
                parser.cur.bump();
                SymbolToken::Skip
            }
            '|' => {
                parser.cur.bump();
                SymbolToken::Bar
            }
            '"' => SymbolToken::Text(parser.text_mark().ok()?),
            c if c == parser.st.decoration_delimiter() => {
                SymbolToken::Decoration(parser.decoration().ok()?)
            }
            _ => {
                parser.cur.bump();
                parser.error(
                    from,
                    "4.15",
                    "symbol line",
                    format!(
                        "`{c}` is not part of a symbol line: it holds `!...!` decorations, \
                         `\"...\"` texts, `*`, and `|`"
                    ),
                );
                return None;
            }
        };
        tokens.push(token);
    }
}

/// A quoted text cut into its placement and the rest (§4.19).
pub(crate) fn text_mark(span: Span, text: &str, shorthand: Option<char>) -> TextMark {
    let placement = text.chars().next().filter(|c| "^_<>@".contains(*c));
    TextMark {
        span,
        placement,
        text: text[placement.map_or(0, char::len_utf8)..].to_string(),
        shorthand,
    }
}

struct Parser<'a, 'b, 's> {
    cur: Cursor<'a>,
    st: &'b mut State,
    sink: &'b mut Sink<'s>,
    /// Where the last bar line ended: a number there is its ending (`|1`, §4.9).
    bar_end: Option<usize>,
}

fn is_note_start(c: char) -> bool {
    matches!(c, 'A'..='G' | 'a'..='g' | '^' | '=' | '_')
}

impl Parser<'_, '_, '_> {
    /// Reports an error over the characters from `from` to the cursor.
    fn error(
        &mut self,
        from: usize,
        section: &'static str,
        construct: &'static str,
        message: impl Into<String>,
    ) -> Reported {
        let span = self.cur.span_from(from);
        let in_macro = self
            .st
            .macros()
            .get(self.cur.macro_at(from) as usize)
            .map(|m| m.target.clone());
        self.sink
            .error_in(span, in_macro, section, construct, message);
        Reported
    }

    /// After an error: on to the next bar line, past at least one character.
    fn recover(&mut self, from: usize) {
        if self.cur.pos <= from {
            self.cur.bump();
        }
        self.cur.take_until(|c| c == '|');
    }

    fn element(&mut self, first: bool) -> Parsed<Option<Element>> {
        let from = self.cur.pos;
        let Some(c) = self.cur.peek() else {
            return Ok(None);
        };
        let next = self.cur.peek_at(1);
        let element = match c {
            ' ' | '\t' => {
                self.cur.skip_spaces();
                if first {
                    return Ok(None);
                }
                Element::Space {
                    span: self.cur.span_from(from),
                }
            }
            // §4.7: back quotes are for people reading the text; programs ignore them.
            '`' => {
                self.cur.bump();
                Element::BeamJoin {
                    span: self.cur.span_from(from),
                }
            }
            c if is_note_start(c) => Element::Note(self.note()?),
            'z' | 'x' => {
                self.cur.bump();
                let length = self.length()?;
                Element::Rest(Rest {
                    span: self.cur.span_from(from),
                    visible: c == 'z',
                    length,
                })
            }
            'Z' | 'X' => {
                self.cur.bump();
                let bars = self.number("4.5", "bar rest")?;
                if bars == Some(0) {
                    return Err(self.error(from, "4.5", "bar rest", "a rest of no bars"));
                }
                Element::BarRest(BarRest {
                    span: self.cur.span_from(from),
                    visible: c == 'Z',
                    bars,
                })
            }
            'y' => {
                self.cur.bump();
                Element::Spacer {
                    span: self.cur.span_from(from),
                }
            }
            '[' => match (next, self.cur.peek_at(2)) {
                (Some('|'), _) => self.bar(from, false)?,
                (Some(d), _) if d.is_ascii_digit() => {
                    self.cur.bump();
                    self.ending(from, true)?
                }
                (Some(letter), Some(':')) if letter.is_ascii_alphabetic() => {
                    Element::InlineField(self.inline_field()?)
                }
                _ => Element::Chord(self.chord()?),
            },
            '|' | ':' => self.bar(from, false)?,
            '.' if next == Some('|') || (next == Some('[') && self.cur.peek_at(2) == Some('|')) => {
                self.cur.bump();
                self.bar(from, true)?
            }
            '.' if next == Some('(') || next == Some(')') => {
                self.cur.bump();
                self.cur.bump();
                let span = self.cur.span_from(from);
                if next == Some('(') {
                    Element::SlurStart { span, dotted: true }
                } else {
                    Element::SlurEnd { span, dotted: true }
                }
            }
            '.' => {
                self.cur.bump();
                Element::Decoration(Decoration {
                    span: self.cur.span_from(from),
                    mark: Mark::Staccato,
                    shorthand: Some('.'),
                })
            }
            '(' if next.is_some_and(|d| d.is_ascii_digit()) => self.tuplet()?,
            '(' => {
                self.cur.bump();
                Element::SlurStart {
                    span: self.cur.span_from(from),
                    dotted: false,
                }
            }
            ')' => {
                self.cur.bump();
                Element::SlurEnd {
                    span: self.cur.span_from(from),
                    dotted: false,
                }
            }
            '{' => Element::Grace(self.grace()?),
            '"' => Element::Text(self.text_mark()?),
            '>' | '<' => Element::BrokenRhythm(self.broken()?),
            '&' => {
                while self.cur.eat('&') {}
                Element::Overlay {
                    span: self.cur.span_from(from),
                    count: (self.cur.pos - from) as u32,
                }
            }
            '$' if self.st.dollar_breaks => {
                self.cur.bump();
                Element::LineBreak {
                    span: self.cur.span_from(from),
                    symbol: '$',
                }
            }
            '!' if self.st.bang_breaks => {
                self.cur.bump();
                Element::LineBreak {
                    span: self.cur.span_from(from),
                    symbol: '!',
                }
            }
            // §12.2's advice for a loose reading, where `!` may be an old line-break: a `!`
            // that no second `!` closes before a space, a bar line, or the line's end is one.
            '!' if self.st.loose() && !self.st.plus_decorations && !self.bang_closes() => {
                self.cur.bump();
                let span = self.cur.span_from(from);
                self.sink.warning(
                    span,
                    "12.2",
                    "line-break",
                    "read loosely, a `!` that no second `!` closes before a space, a bar line, \
                     or the line's end is a score line-break (`$` in ABC 2.1), not a decoration",
                );
                Element::LineBreak { span, symbol: '!' }
            }
            c if c == self.st.decoration_delimiter() => Element::Decoration(self.decoration()?),
            // A loose reading takes `+name+`, of a name §4.14 lists, for the decoration, as
            // the deprecated `I:decoration +` would (§10, §12.1.2).
            '+' if self.st.loose() && self.plus_decoration_ahead() => {
                let decoration = self.decoration()?;
                self.sink.warning(
                    decoration.span,
                    "12.1.2",
                    "decoration",
                    "read loosely, `+name+` is the decoration `!name!`: write `!name!`, or \
                     `I:decoration +` in the header",
                );
                Element::Decoration(decoration)
            }
            '!' => {
                self.cur.bump();
                return Err(self.error(
                    from,
                    "12.1.2",
                    "decoration",
                    "under `I:decoration +` a decoration is written `+...+`, and `!...!` is \
                     an error",
                ));
            }
            '+' => {
                self.cur.bump();
                return Err(self.error(
                    from,
                    "10.2.2",
                    "decoration",
                    "`+` delimits nothing in ABC 2.1: a decoration is `!trill!` (`+trill+` \
                     only under the deprecated `I:decoration +`), and a chord is `[CEG]` \
                     (`+CEG+` is obsolete, §12.1.3)",
                ));
            }
            // §8.1: a reserved character is ignored within and between note groups.
            '#' | '*' | ';' | '?' | '@' => {
                self.cur.bump();
                Element::Reserved {
                    span: self.cur.span_from(from),
                    symbol: c,
                }
            }
            '~' | 'H'..='W' | 'h'..='w' => self.shorthand()?,
            d if d.is_ascii_digit() && self.bar_end == Some(from) => self.ending(from, false)?,
            _ => {
                self.cur.bump();
                return Err(self.unexpected(from, c));
            }
        };
        Ok(Some(element))
    }

    /// The error for a character that starts nothing where it stands.
    fn unexpected(&mut self, from: usize, c: char) -> Reported {
        match c {
            '-' => self.error(
                from,
                "4.11",
                "tie",
                "a tie `-` must stand directly after its note or chord",
            ),
            ']' => self.error(from, "4.17", "chord", "`]` closes nothing"),
            '}' => self.error(from, "4.12", "grace notes", "`}` closes nothing"),
            '\\' => self.error(
                from,
                "6.1.1",
                "line continuation",
                "a backslash continues a line of music only as its last character",
            ),
            '$' => self.error(
                from,
                "6.1.1",
                "line-break",
                "`$` is not a line-break here: the `linebreak` instruction in force leaves it out",
            ),
            ',' | '\'' => self.error(
                from,
                "4.1",
                "note",
                format!("an octave mark `{c}` must stand directly after its note"),
            ),
            '/' => self.error(
                from,
                "4.3",
                "note length",
                "a length is `2`, `/`, `//`, `/4`, or `3/2`, directly after its note",
            ),
            d if d.is_ascii_digit() => self.error(
                from,
                "4.3",
                "note length",
                format!(
                    "the number `{d}` belongs to nothing: a length stands directly after its \
                     note, and an ending is `[{d}`, or `|{d}` against the bar line"
                ),
            ),
            _ => self.error(
                from,
                "8.1",
                "music code",
                format!("`{}` is not music code", c.escape_default()),
            ),
        }
    }

    /// A run of digits; too many is an error in `section`.
    fn number(&mut self, section: &'static str, construct: &'static str) -> Parsed<Option<u32>> {
        let from = self.cur.pos;
        self.cur
            .number()
            .map_err(|_| self.error(from, section, construct, "the number is too large"))
    }

    fn note(&mut self) -> Parsed<Note> {
        let from = self.cur.pos;
        let accidental = match self.cur.peek() {
            Some('^') => {
                self.cur.bump();
                Some(if self.cur.eat('^') {
                    Accidental::DoubleSharp
                } else {
                    Accidental::Sharp
                })
            }
            Some('_') => {
                self.cur.bump();
                Some(if self.cur.eat('_') {
                    Accidental::DoubleFlat
                } else {
                    Accidental::Flat
                })
            }
            Some('=') => {
                self.cur.bump();
                Some(Accidental::Natural)
            }
            _ => None,
        };
        let letter = match self.cur.peek() {
            Some(c @ ('A'..='G' | 'a'..='g')) => {
                self.cur.bump();
                c
            }
            _ => {
                return Err(self.error(
                    from,
                    "4.2",
                    "accidental",
                    "an accidental must stand directly before its note",
                ));
            }
        };
        let mut octave = 0i32;
        loop {
            match self.cur.peek() {
                Some('\'') => octave = octave.saturating_add(1),
                Some(',') => octave = octave.saturating_sub(1),
                _ => break,
            }
            self.cur.bump();
        }
        let length = self.length()?;
        let tie = self.tie();
        Ok(Note {
            span: self.cur.span_from(from),
            accidental,
            letter,
            octave,
            length,
            tie,
        })
    }

    fn length(&mut self) -> Parsed<Length> {
        const WHAT: &str = "note length";
        let from = self.cur.pos;
        let numerator = self.number("4.3", WHAT)?;
        if numerator == Some(0) {
            return Err(self.error(from, "4.3", WHAT, "a length of zero"));
        }
        let mut slashes = 0u8;
        while self.cur.eat('/') {
            slashes += 1;
            if slashes > MAX_SLASHES {
                return Err(self.error(from, "4.3", WHAT, "the note is too short to read"));
            }
        }
        let mut denominator = None;
        if slashes > 0 {
            denominator = self.number("4.3", WHAT)?;
            if denominator.is_some() && slashes > 1 {
                return Err(self.error(
                    from,
                    "4.3",
                    WHAT,
                    "write one `/` before a number (`/4`), or slashes alone (`//`)",
                ));
            }
            if denominator == Some(0) {
                return Err(self.error(from, "4.3", WHAT, "a length divided by zero"));
            }
        }
        Ok(Length {
            numerator,
            slashes,
            denominator,
        })
    }

    fn tie(&mut self) -> Option<Tie> {
        if self.cur.eat('-') {
            Some(Tie { dotted: false })
        } else if self.cur.peek() == Some('.') && self.cur.peek_at(1) == Some('-') {
            self.cur.bump();
            self.cur.bump();
            Some(Tie { dotted: true })
        } else {
            None
        }
    }

    /// A bar line (§4.8): read liberally, as any run of `|`, `[`, `]`, and `:`. A `[`
    /// belongs to it only before a `|`, so
    /// that `|[CEG]`, `|[1`, and `|[M:3/4]` stay a bar line and what follows it.
    fn bar(&mut self, from: usize, dotted: bool) -> Parsed<Element> {
        let shape_from = self.cur.pos;
        loop {
            match self.cur.peek() {
                Some('|' | ':' | ']') => {}
                Some('[') if self.cur.peek_at(1) == Some('|') => {}
                _ => break,
            }
            self.cur.bump();
        }
        let shape: String = self.cur.chars[shape_from..self.cur.pos]
            .iter()
            .map(|ch| ch.c)
            .collect();
        let colons_only = shape.chars().all(|c| c == ':');
        if !shape.contains('|') && !(colons_only && shape.len() >= 2) {
            return Err(self.error(
                from,
                "4.8",
                "bar line",
                format!("`{shape}` is not a bar line: a repeat is `|:`, `:|`, or `::`"),
            ));
        }
        self.bar_end = Some(self.cur.pos);
        Ok(Element::Bar(BarLine {
            span: self.cur.span_from(from),
            shape,
            dotted,
        }))
    }

    /// The numbers of an ending (§4.10): numbers and ranges with no space among them, as
    /// `1,3,5-7`. The cursor is at the first digit.
    fn ending(&mut self, from: usize, bracket: bool) -> Parsed<Element> {
        const WHAT: &str = "variant ending";
        let mut passes = Vec::new();
        loop {
            let first = self.number("4.10", WHAT)?;
            let digit_after = self.cur.peek_at(1).is_some_and(|d| d.is_ascii_digit());
            let last = if self.cur.peek() == Some('-') && digit_after {
                self.cur.bump();
                self.number("4.10", WHAT)?
            } else {
                first
            };
            match (first, last) {
                (Some(a), Some(b)) if a >= 1 && a <= b => passes.push((a, b)),
                _ => {
                    return Err(self.error(
                        from,
                        "4.10",
                        WHAT,
                        "an ending's numbers start at 1, and a range rises: `[1,3,5-7`",
                    ));
                }
            }
            let digit_after = self.cur.peek_at(1).is_some_and(|d| d.is_ascii_digit());
            if self.cur.peek() == Some(',') && digit_after {
                self.cur.bump();
            } else {
                break;
            }
        }
        Ok(Element::Ending(Ending {
            span: self.cur.span_from(from),
            bracket,
            passes,
        }))
    }

    fn tuplet(&mut self) -> Parsed<Element> {
        const WHAT: &str = "tuplet";
        let from = self.cur.pos;
        self.cur.bump();
        let p = self.number("4.13", WHAT)?;
        let (mut q, mut r) = (None, None);
        if self.cur.eat(':') {
            q = self.number("4.13", WHAT)?;
            if self.cur.eat(':') {
                r = self.number("4.13", WHAT)?;
            }
        }
        // §4.13: q has a default for p from 2 to 9; `(p:q:r` with q written takes any p.
        let p = match (p, q) {
            (Some(p @ 2..=9), _) => p,
            (Some(p), Some(_)) if p >= 2 => p,
            _ => {
                return Err(self.error(
                    from,
                    "4.13",
                    WHAT,
                    "a tuplet is `(2` to `(9`; more is written `(p:q:r`",
                ));
            }
        };
        if q == Some(0) || r == Some(0) {
            return Err(self.error(from, "4.13", WHAT, "a tuplet of or over no notes"));
        }
        Ok(Element::Tuplet(Tuplet {
            span: self.cur.span_from(from),
            p,
            q,
            r,
        }))
    }

    fn broken(&mut self) -> Parsed<BrokenRhythm> {
        let from = self.cur.pos;
        let Some(sign) = self.cur.bump() else {
            return Err(Reported);
        };
        while self.cur.eat(sign) {}
        let count = self.cur.pos - from;
        if count > 3 {
            return Err(self.error(
                from,
                "4.4",
                "broken rhythm",
                format!("at most three `{sign}`: `{sign}{sign}{sign}` is triple dotted"),
            ));
        }
        Ok(BrokenRhythm {
            span: self.cur.span_from(from),
            dots_first: sign == '>',
            count: count as u8,
        })
    }

    fn grace(&mut self) -> Parsed<Grace> {
        const WHAT: &str = "grace notes";
        let from = self.cur.pos;
        self.cur.bump();
        let acciaccatura = self.cur.eat('/');
        let mut items = Vec::new();
        loop {
            let at = self.cur.pos;
            match self.cur.peek() {
                None => return Err(self.error(from, "4.12", WHAT, "`{` is never closed")),
                Some('}') => {
                    self.cur.bump();
                    break;
                }
                Some(' ' | '\t') => {
                    self.cur.bump();
                }
                Some(c) if is_note_start(c) => items.push(GraceItem::Note(self.note()?)),
                Some('[') => items.push(GraceItem::Chord(self.chord()?)),
                Some('>' | '<') => items.push(GraceItem::BrokenRhythm(self.broken()?)),
                Some(c) => {
                    self.cur.bump();
                    return Err(self.error(
                        at,
                        "4.12",
                        WHAT,
                        format!(
                            "`{}` cannot stand among grace notes: they are notes, chords, \
                             and broken rhythm",
                            c.escape_default()
                        ),
                    ));
                }
            }
        }
        if items.is_empty() {
            return Err(self.error(from, "4.12", WHAT, "`{}` holds no note"));
        }
        Ok(Grace {
            span: self.cur.span_from(from),
            acciaccatura,
            items,
        })
    }

    fn chord(&mut self) -> Parsed<Chord> {
        const WHAT: &str = "chord";
        let from = self.cur.pos;
        self.cur.bump();
        let mut notes = Vec::new();
        let mut decorations = Vec::new();
        loop {
            let at = self.cur.pos;
            match self.cur.peek() {
                None => return Err(self.error(from, "4.17", WHAT, "`[` is never closed")),
                Some(']') => {
                    self.cur.bump();
                    break;
                }
                Some(' ' | '\t') => {
                    self.cur.bump();
                    return Err(self.error(at, "4.17", WHAT, "no spaces within a chord: `[CEG]`"));
                }
                Some(c) if is_note_start(c) => notes.push(ChordNote {
                    decorations: core::mem::take(&mut decorations),
                    note: self.note()?,
                }),
                Some('.') => {
                    self.cur.bump();
                    decorations.push(Decoration {
                        span: self.cur.span_from(at),
                        mark: Mark::Staccato,
                        shorthand: Some('.'),
                    });
                }
                Some(c) if c == self.st.decoration_delimiter() => {
                    decorations.push(self.decoration()?);
                }
                Some('~' | 'H'..='W' | 'h'..='w') => match self.shorthand()? {
                    Element::Decoration(decoration) => decorations.push(decoration),
                    _ => {
                        return Err(self.error(
                            at,
                            "4.20",
                            WHAT,
                            "a text stands before the chord, not inside it",
                        ));
                    }
                },
                Some(c) => {
                    self.cur.bump();
                    return Err(self.error(
                        at,
                        "4.17",
                        WHAT,
                        format!(
                            "`{}` cannot stand in a chord: it holds notes, each with its \
                             accidental, decorations, length, and tie",
                            c.escape_default()
                        ),
                    ));
                }
            }
        }
        if notes.is_empty() {
            return Err(self.error(from, "4.17", WHAT, "a chord of no notes"));
        }
        if !decorations.is_empty() {
            return Err(self.error(
                from,
                "4.17",
                WHAT,
                "a decoration in a chord stands before a note of it",
            ));
        }
        let length = self.length()?;
        let tie = self.tie();
        Ok(Chord {
            span: self.cur.span_from(from),
            notes,
            length,
            tie,
        })
    }

    /// `!name!`, or `+name+` under `I:decoration +`. §4.14: a name holds no space and no `[`,
    /// `]`, `|`, or `:`.
    fn decoration(&mut self) -> Parsed<Decoration> {
        const WHAT: &str = "decoration";
        let from = self.cur.pos;
        let Some(delimiter) = self.cur.bump() else {
            return Err(Reported);
        };
        let name = self
            .cur
            .take_until(|c| c == delimiter || matches!(c, ' ' | '\t' | '[' | ']' | '|' | ':'));
        let name: String = name.iter().map(|ch| ch.c).collect();
        if !self.cur.eat(delimiter) {
            return Err(self.error(
                from,
                "4.14",
                WHAT,
                format!(
                    "`{delimiter}{name}` is not closed: a decoration is \
                     `{delimiter}name{delimiter}`, and a name holds no space, `[`, `]`, `|`, \
                     or `:`"
                ),
            ));
        }
        if name.is_empty() {
            return Err(self.error(from, "4.14", WHAT, "a decoration with no name"));
        }
        self.refuse_unplayed(from, &name)?;
        Ok(Decoration {
            span: self.cur.span_from(from),
            mark: Mark::Named(name),
            shorthand: None,
        })
    }

    /// Whether the `!` at the cursor is closed by another before a space, a bar line's
    /// characters, or the line's end (§12.2).
    fn bang_closes(&self) -> bool {
        self.cur.chars[self.cur.pos + 1..]
            .iter()
            .map(|ch| ch.c)
            .find(|c| *c == '!' || ENDS_A_BANG.contains(c))
            == Some('!')
    }

    /// Whether the `+` at the cursor starts `+name+` of a name §4.14 lists.
    fn plus_decoration_ahead(&self) -> bool {
        let rest = &self.cur.chars[self.cur.pos + 1..];
        let Some(end) = rest.iter().position(|ch| ch.c == '+') else {
            return false;
        };
        let name: String = rest[..end].iter().map(|ch| ch.c).collect();
        !name.is_empty() && is_standard(&name)
    }

    /// The decorations that would change what sounds and are not played yet.
    fn refuse_unplayed(&mut self, from: usize, name: &str) -> Parsed<()> {
        if answer(name) == Support::Refused {
            return Err(self.error(
                from,
                "4.14",
                "decoration",
                format!(
                    "`!{name}!` is not played yet: the standard names it and defines no \
                     reading, so the repeat it asks for must be written out"
                ),
            ));
        }
        Ok(())
    }

    /// A letter (or `~`) that `U:` gives a meaning (§4.16).
    fn shorthand(&mut self) -> Parsed<Element> {
        let from = self.cur.pos;
        let Some(symbol) = self.cur.bump() else {
            return Err(Reported);
        };
        let span = self.cur.span_from(from);
        match self.st.symbol(symbol).cloned() {
            None => Err(self.error(
                from,
                "4.16",
                "redefinable symbol",
                format!("`{symbol}` means nothing here: no `U:` field defines it"),
            )),
            Some(UserDefinition::Text(text)) => {
                Ok(Element::Text(text_mark(span, &text, Some(symbol))))
            }
            Some(UserDefinition::Decoration(name)) => {
                self.refuse_unplayed(from, &name)?;
                Ok(Element::Decoration(Decoration {
                    span,
                    mark: Mark::Named(name),
                    shorthand: Some(symbol),
                }))
            }
            Some(UserDefinition::Nil) => Err(Reported),
        }
    }

    fn text_mark(&mut self) -> Parsed<TextMark> {
        let from = self.cur.pos;
        self.cur.bump();
        let text = text_of(self.cur.take_text());
        if !self.cur.eat('"') {
            return Err(self.error(
                from,
                "4.18",
                "chord symbol or annotation",
                "the `\"` is never closed on this line (a `%` starts a comment even inside \
                 quotes: write `\\%`)",
            ));
        }
        Ok(text_mark(self.cur.span_from(from), &text, None))
    }

    /// `[K:...]` (§3.2): no space may come between the bracket, the field's letter, and the
    /// colon.
    fn inline_field(&mut self) -> Parsed<Field> {
        let from = self.cur.pos;
        self.cur.bump();
        let Some(letter) = self.cur.bump() else {
            return Err(Reported);
        };
        self.cur.bump();
        let value = self.cur.take_until(|c| c == ']');
        if !self.cur.eat(']') {
            return Err(self.error(
                from,
                "3.2",
                "inline field",
                format!("`[{letter}:` is never closed with `]`"),
            ));
        }
        let span = self.cur.span_from(from);
        let end = value.last().map_or(span.end, |ch| ch.end);
        let value = field::parse_value(letter, value, span, end, Place::Inline, self.st, self.sink)
            .ok_or(Reported)?;
        Ok(Field {
            span,
            letter,
            inline: true,
            value,
        })
    }
}
