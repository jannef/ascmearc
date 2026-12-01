//! Information fields (§3): a letter, a place, and a value to its tree.

use super::ast::{
    Accidental, FieldValue, Fraction, Key, KeyAccidental, KeyNote, KeySignature, LyricToken,
    MacroDef, Meter, Mode, PartItem, Span, Tempo, TempoRate, UserDefinition, UserSymbol, Voice,
};
use super::directive;
use super::music;
use super::props;
use super::source::{Ch, Cursor, Sink, text_of};
use super::state::{Place, State};

/// How deep the parentheses of a header `P:` may nest. The tree is walked by recursion
/// everywhere after the parser, so its depth is bounded here.
const MAX_PART_DEPTH: usize = 16;

/// How many macros may be in force at once. Each is tried at each character of a line of
/// music, so the count bounds the work.
const MAX_MACROS: usize = 256;

/// The fields the standard defines (§3's table), and the deprecated `E:` (§10.1).
const DEFINED: &str = "ABCDEFGHIKLMmNOPQRrSsTUVWwXZ";

/// Whether a field's value is a text string (§3's table, the "type" column), which decides how
/// a `+:` line joins it (§3.3: with a space).
pub(crate) fn is_string_type(letter: char) -> bool {
    !"IKLMmPQsUVX".contains(letter)
}

/// Whether §3's table allows the field at the place. A letter the standard does not define
/// is allowed anywhere, to be ignored.
fn allowed(letter: char, place: Place) -> bool {
    if !DEFINED.contains(letter) {
        return true;
    }
    match place {
        Place::FileHeader => "ABCDEFGHILMmNORrSUZ".contains(letter),
        Place::TuneHeader => !"sw".contains(letter),
        Place::Body => "IKLMmNPQRrsTUVWw".contains(letter),
        // The table's "inline" column, and `T`: the standard's own English.abc (§13.1)
        // writes `[T:Slows]`, so a reader of the standard's examples must take it.
        Place::Inline => "IKLMmNPQRrTUV".contains(letter),
    }
}

/// Parses a field's value. `value` is what follows the colon; `span` is the whole field.
/// `None` when an error was reported.
pub(crate) fn parse_value(
    letter: char,
    value: &[Ch],
    span: Span,
    eol: u32,
    place: Place,
    st: &mut State,
    sink: &mut Sink<'_>,
) -> Option<FieldValue> {
    if !allowed(letter, place) {
        let wher = match place {
            Place::FileHeader => "the file header",
            Place::TuneHeader => "the tune header",
            Place::Body => "the tune body",
            Place::Inline => "an inline field",
        };
        sink.error(
            span,
            "3",
            "information field",
            format!("`{letter}:` is not allowed in {wher}"),
        );
        return None;
    }
    // White-space at a line's end is nothing (§8), also where a `+:` line that adds nothing
    // left some.
    let kept = value
        .iter()
        .rposition(|ch| ch.c != ' ' && ch.c != '\t')
        .map_or(0, |last| last + 1);
    let value = &value[..kept];
    let mut cur = Cursor::new(value, eol);
    cur.skip_spaces();
    let mut f = Fields {
        cur,
        sink,
        span,
        section: "3",
        what: "information field",
    };
    let value = match letter {
        'X' => f.with("3.1.1", "X: field").reference()?,
        'M' => f.with("3.1.6", "M: field").meter()?,
        'L' => f.with("3.1.7", "L: field").unit_length()?,
        'Q' => f.with("3.1.8", "Q: field").tempo()?,
        'P' if place == Place::TuneHeader => f.with("3.1.9", "P: field").part_order()?,
        'P' => {
            let label = text_of(f.cur.rest());
            if label.is_empty() {
                return f
                    .with("3.1.9", "P: field")
                    .fail("a part needs a name: `P:A`");
            }
            FieldValue::PartLabel(label)
        }
        'K' => f.with("3.1.14", "K: field").key()?,
        'V' => f.with("7", "V: field").voice()?,
        'U' => {
            let symbol = f.with("4.16", "U: field").user_symbol(st)?;
            st.define(symbol.symbol, symbol.definition.clone());
            FieldValue::UserSymbol(symbol)
        }
        'm' => {
            let def = f.with("9", "m: field").macro_def()?;
            if st.macros().len() >= MAX_MACROS {
                return f.fail(format!("more than {MAX_MACROS} macros"));
            }
            st.add_macro(def.clone());
            FieldValue::Macro(def)
        }
        'w' => f.with("5.1", "w: field").lyrics()?,
        's' => {
            let rest = f.cur.rest();
            FieldValue::Symbols(music::parse_symbol_line(rest, eol, st, f.sink)?)
        }
        'I' => FieldValue::Instruction(directive::parse(&mut f.cur, place, st, f.sink)?),
        _ => {
            let text = text_of(f.cur.rest());
            // §10.3: the backslash as a general continuation is disallowed.
            if text.ends_with('\\') && !text.ends_with("\\\\") {
                return f
                    .with("10.3", "field continuation")
                    .fail("a backslash does not continue a field: start the next line with `+:`");
            }
            match letter {
                'A' => f.sink.warning(
                    span,
                    "10.1",
                    "A: field",
                    "`A:` is deprecated: write the area in the `O:` field",
                ),
                'E' => f.sink.warning(
                    span,
                    "10.1",
                    "E: field",
                    "`E:` (abc2mtex's note spacing) is deprecated and ignored",
                ),
                c if !DEFINED.contains(c) => f.sink.warning(
                    span,
                    "3",
                    "information field",
                    format!("the standard defines no `{c}:` field: it is ignored"),
                ),
                _ => {}
            }
            FieldValue::Text(text)
        }
    };
    Some(value)
}

/// The cursor over a field's value and the errors' common parts.
struct Fields<'a, 'b, 's> {
    cur: Cursor<'a>,
    sink: &'b mut Sink<'s>,
    span: Span,
    section: &'static str,
    what: &'static str,
}

impl Fields<'_, '_, '_> {
    fn with(&mut self, section: &'static str, what: &'static str) -> &mut Self {
        self.section = section;
        self.what = what;
        self
    }

    /// Reports an error at the cursor (or over the whole field at its end); always `None`.
    fn fail<T>(&mut self, message: impl Into<String>) -> Option<T> {
        let span = if self.cur.at_end() {
            self.span
        } else {
            self.cur.here()
        };
        self.sink.error(span, self.section, self.what, message);
        None
    }

    /// Reports an error at a place; always `None`.
    fn fail_at<T>(&mut self, span: Span, message: impl Into<String>) -> Option<T> {
        self.sink.error(span, self.section, self.what, message);
        None
    }

    fn number(&mut self) -> Option<Option<u32>> {
        match self.cur.number() {
            Ok(n) => Some(n),
            Err(span) => {
                self.sink
                    .error(span, self.section, self.what, "the number is too large");
                None
            }
        }
    }

    /// A number of at least one.
    fn positive(&mut self, what: &str) -> Option<u32> {
        match self.number()? {
            Some(n) if n >= 1 => Some(n),
            Some(_) => self.fail(format!("{what} of zero")),
            None => self.fail(format!("{what} is a number")),
        }
    }

    fn end(&mut self) -> Option<()> {
        self.cur.skip_spaces();
        match self.cur.peek() {
            None => Some(()),
            Some(c) => self.fail(format!("`{}` is not expected here", c.escape_default())),
        }
    }

    fn reference(&mut self) -> Option<FieldValue> {
        let number = match self.number()? {
            Some(0) => return self.fail("a reference number is a positive integer"),
            number => number,
        };
        self.end()?;
        Some(FieldValue::Reference(number))
    }

    fn meter(&mut self) -> Option<FieldValue> {
        let word = text_of(&self.cur.chars[self.cur.pos..]);
        let meter = match word.trim_end() {
            "none" => Some(Meter::None),
            "C" => Some(Meter::Common),
            "C|" => Some(Meter::Cut),
            _ => None,
        };
        if let Some(meter) = meter {
            return Some(FieldValue::Meter(meter));
        }
        let parenthesised = self.cur.eat('(');
        let mut numerator = Vec::new();
        loop {
            self.cur.skip_spaces();
            numerator.push(self.positive("a meter's numerator")?);
            self.cur.skip_spaces();
            if !self.cur.eat('+') {
                break;
            }
        }
        if parenthesised && !self.cur.eat(')') {
            return self.fail("the `(` of the meter is never closed");
        }
        self.cur.skip_spaces();
        if !self.cur.eat('/') {
            return self.fail("a meter is `6/8`, `(2+3+2)/8`, `C`, `C|`, or `none`");
        }
        self.cur.skip_spaces();
        let denominator = self.positive("a meter's denominator")?;
        self.end()?;
        Some(FieldValue::Meter(Meter::Fraction {
            numerator,
            parenthesised,
            denominator,
        }))
    }

    fn unit_length(&mut self) -> Option<FieldValue> {
        let num = self.positive("a unit note length")?;
        let den = if self.cur.eat('/') {
            self.positive("a unit note length")?
        } else {
            1
        };
        self.end()?;
        Some(FieldValue::UnitLength(Fraction { num, den }))
    }

    fn quoted(&mut self) -> Option<Option<String>> {
        if !self.cur.eat('"') {
            return Some(None);
        }
        let text = text_of(self.cur.take_text());
        if !self.cur.eat('"') {
            return self.fail("the `\"` is never closed");
        }
        self.cur.skip_spaces();
        Some(Some(text))
    }

    fn tempo(&mut self) -> Option<FieldValue> {
        let before = self.quoted()?;
        let rate = match self.cur.peek() {
            None | Some('"') => TempoRate::None,
            Some('C') => {
                // §10.1: `Q:C=120`, and the older `Q:C3=40`.
                self.cur.bump();
                let count = match self.number()? {
                    Some(0) => return self.fail("a beat of no unit lengths"),
                    count => count,
                };
                TempoRate::UnitLengths {
                    letter: true,
                    count,
                    bpm: self.bpm()?,
                }
            }
            _ => {
                let first = self.positive("a tempo")?;
                if self.cur.peek() == Some('/') {
                    let mut beats = Vec::new();
                    let mut num = first;
                    loop {
                        self.cur.bump();
                        let den = self.positive("a beat's length")?;
                        beats.push(Fraction { num, den });
                        self.cur.skip_spaces();
                        if !self.cur.peek().is_some_and(|c| c.is_ascii_digit()) {
                            break;
                        }
                        num = self.positive("a beat's length")?;
                        if self.cur.peek() != Some('/') {
                            return self.fail("a beat is a fraction of a whole note: `1/4`");
                        }
                    }
                    if beats.len() > 4 {
                        return self.fail("at most four beats in a tempo");
                    }
                    TempoRate::Beats {
                        beats,
                        bpm: self.bpm()?,
                    }
                } else {
                    self.cur.skip_spaces();
                    if self.cur.peek() == Some('=') {
                        return self.fail(format!(
                            "a beat is a fraction of a whole note: write `{first}/1`"
                        ));
                    }
                    // §10.1: `Q:120`.
                    TempoRate::UnitLengths {
                        letter: false,
                        count: None,
                        bpm: first,
                    }
                }
            }
        };
        self.cur.skip_spaces();
        let after = self.quoted()?;
        self.end()?;
        if before.is_none() && after.is_none() && rate == TempoRate::None {
            return self.fail("a tempo is `1/4=120`, with or without a text in quotes");
        }
        if matches!(rate, TempoRate::UnitLengths { .. }) {
            self.sink.warning(
                self.span,
                "10.1",
                "Q: field",
                "a tempo in unit note lengths a minute (`Q:120`, `Q:C=120`) is deprecated: \
                 write the beat, `Q:1/4=120`",
            );
        }
        Some(FieldValue::Tempo(Tempo {
            before,
            rate,
            after,
        }))
    }

    /// `= 120`
    fn bpm(&mut self) -> Option<u32> {
        self.cur.skip_spaces();
        if !self.cur.eat('=') {
            return self.fail("a tempo needs `=` and the beats a minute: `1/4=120`");
        }
        self.cur.skip_spaces();
        self.positive("a tempo")
    }

    /// A header `P:` (§3.1.9): letters, counts, parentheses, and dots that mean nothing.
    fn part_order(&mut self) -> Option<FieldValue> {
        let mut stack: Vec<Vec<PartItem>> = vec![Vec::new()];
        while let Some(c) = self.cur.peek() {
            match c {
                '.' | ' ' | '\t' => {
                    self.cur.bump();
                }
                '(' => {
                    if stack.len() > MAX_PART_DEPTH {
                        return self.fail(format!(
                            "parts nest deeper than {MAX_PART_DEPTH} parentheses"
                        ));
                    }
                    self.cur.bump();
                    stack.push(Vec::new());
                }
                ')' => {
                    if stack.len() < 2 {
                        return self.fail("`)` closes nothing");
                    }
                    let close = self.cur.here();
                    self.cur.bump();
                    let repeat = self.repeat()?;
                    let items = stack.pop()?;
                    if items.is_empty() {
                        return self.fail_at(close, "`()` holds no part");
                    }
                    stack.last_mut()?.push(PartItem::Group { items, repeat });
                }
                name if name.is_ascii_alphabetic() => {
                    self.cur.bump();
                    let repeat = self.repeat()?;
                    stack.last_mut()?.push(PartItem::Part { name, repeat });
                }
                other => {
                    return self.fail(format!(
                        "`{}` is not part of a part order: `P:(AB)3.C2`",
                        other.escape_default()
                    ));
                }
            }
        }
        if stack.len() != 1 {
            return self.fail("a `(` of the part order is never closed");
        }
        let items = stack.pop()?;
        if items.is_empty() {
            return self.fail("a part order names at least one part: `P:AB`");
        }
        Some(FieldValue::PartOrder(items))
    }

    fn repeat(&mut self) -> Option<Option<u32>> {
        match self.number()? {
            Some(0) => self.fail("a part played no times"),
            repeat => Some(repeat),
        }
    }

    fn key(&mut self) -> Option<FieldValue> {
        let signature = self.key_signature()?;
        let properties = props::parse(&mut self.cur, self.sink, "4.6", "K: field", true)?;
        Some(FieldValue::Key(Key {
            signature,
            properties,
        }))
    }

    /// The alphabetic word at the cursor, not consumed.
    fn word(&self) -> String {
        self.cur.chars[self.cur.pos..]
            .iter()
            .map(|ch| ch.c)
            .take_while(char::is_ascii_alphabetic)
            .collect()
    }

    fn key_signature(&mut self) -> Option<KeySignature> {
        let word = self.word();
        let ends = |f: &Self, len: usize| f.cur.peek_at(len).is_none_or(|c| c == ' ' || c == '\t');
        match word.as_str() {
            "HP" | "Hp" | "none" if ends(self, word.len()) => {
                self.cur.pos += word.len();
                return Some(match word.as_str() {
                    "HP" => KeySignature::HighlandNoSignature,
                    "Hp" => KeySignature::Highland,
                    _ => KeySignature::None,
                });
            }
            _ => {}
        }
        let tonic = match self.cur.peek() {
            Some(c @ 'A'..='G') => c,
            _ => {
                // No key written: what follows is a clef and properties (§3.1.14, §4.6). A
                // word that is neither is a key mistyped (`K:g`), and never "no key".
                let token: &[Ch] = self.cur.chars[self.cur.pos..]
                    .split(|ch| ch.c == ' ' || ch.c == '\t')
                    .next()
                    .unwrap_or(&[]);
                let text = text_of(token);
                if text.is_empty() || text.contains('=') || props::is_clef_spec(&text) {
                    return Some(KeySignature::Empty);
                }
                let span = self.cur.span_of(self.cur.pos, self.cur.pos + token.len());
                self.sink.error(
                    span,
                    self.section,
                    self.what,
                    format!(
                        "`{text}` is not a key: a key's tonic is a capital letter `A`-`G` \
                         (`K:G`, `K:Bb minor`); a field without one is empty, `none`, `HP`, \
                         `Hp`, or a clef"
                    ),
                );
                return None;
            }
        };
        self.cur.bump();
        let accidental = match self.cur.peek() {
            Some('#') => Some(KeyAccidental::Sharp),
            Some('b') => Some(KeyAccidental::Flat),
            _ => None,
        };
        if accidental.is_some() {
            self.cur.bump();
        }
        let mut mode = None;
        let mut explicit = false;
        // A mode word, then `exp`: each at most once, and neither when the word is a clef or
        // a property (`K:D bass`, `K:D m=C`). A word against the tonic is its mode
        // (`K:Dm`, `K:F#Mix`).
        for round in 0..2 {
            let before = self.cur.pos;
            self.cur.skip_spaces();
            let glued = round == 0 && self.cur.pos == before;
            let word = self.word();
            let lower = word.to_ascii_lowercase();
            // The whole token, to its white-space: one with `=` is a property.
            let token_has_equals = self.cur.chars[self.cur.pos..]
                .iter()
                .take_while(|ch| ch.c != ' ' && ch.c != '\t')
                .any(|ch| ch.c == '=');
            if word.is_empty() || (!glued && (token_has_equals || props::is_clef(&word))) {
                self.cur.pos = before;
                break;
            }
            if lower == "exp" && !explicit {
                explicit = true;
            } else if mode.is_some() || explicit {
                // Not a second mode: the properties read it (a stray word is an error there).
                self.cur.pos = before;
                break;
            } else {
                mode = Some(match lower.as_str() {
                    "m" => Mode::Minor,
                    _ => match lower.get(..3) {
                        Some("maj") => Mode::Major,
                        Some("min") => Mode::Minor,
                        Some("ion") => Mode::Ionian,
                        Some("aeo") => Mode::Aeolian,
                        Some("mix") => Mode::Mixolydian,
                        Some("dor") => Mode::Dorian,
                        Some("phr") => Mode::Phrygian,
                        Some("lyd") => Mode::Lydian,
                        Some("loc") => Mode::Locrian,
                        _ => {
                            return self.fail(format!(
                                "`{word}` is not a mode: major, minor (`m`), ionian, aeolian, \
                                 mixolydian, dorian, phrygian, lydian, locrian, or `exp`"
                            ));
                        }
                    },
                });
            }
            self.cur.pos += word.len();
        }
        // White-space separates the key from what follows it: `K:Am7` and `K:Dm=c` are no
        // key and property.
        if self.cur.peek().is_some_and(|c| c != ' ' && c != '\t') {
            let token = text_of(
                self.cur.chars[self.cur.pos..]
                    .split(|ch| ch.c == ' ' || ch.c == '\t')
                    .next()
                    .unwrap_or(&[]),
            );
            return self.fail(format!(
                "`{token}` stands against the key: white-space separates the key from its \
                 accidentals, clef, and properties (`K:Dm =c`, `K:D m=c`)"
            ));
        }
        let mut accidentals = Vec::new();
        loop {
            self.cur.skip_spaces();
            let accidental = match (self.cur.peek(), self.cur.peek_at(1)) {
                (Some('^'), Some('^')) => Accidental::DoubleSharp,
                (Some('_'), Some('_')) => Accidental::DoubleFlat,
                (Some('^'), _) => Accidental::Sharp,
                (Some('_'), _) => Accidental::Flat,
                (Some('='), _) => Accidental::Natural,
                _ => break,
            };
            self.cur.bump();
            if matches!(accidental, Accidental::DoubleSharp | Accidental::DoubleFlat) {
                self.cur.bump();
            }
            match self.cur.peek() {
                Some(letter @ ('A'..='G' | 'a'..='g')) => {
                    self.cur.bump();
                    accidentals.push(KeyNote { accidental, letter });
                }
                _ => return self.fail("an accidental of a key is followed by its note: `^f`"),
            }
        }
        Some(KeySignature::Tonal {
            tonic,
            accidental,
            mode,
            explicit,
            accidentals,
        })
    }

    fn voice(&mut self) -> Option<FieldValue> {
        let id = text_of(self.cur.take_until(|c| c == ' ' || c == '\t'));
        if id.is_empty() {
            return self.fail("a voice needs an ID: `V:1`");
        }
        let properties = props::parse(&mut self.cur, self.sink, "7.1", "V: field", false)?;
        Some(FieldValue::Voice(Voice { id, properties }))
    }

    /// `U: T = !trill!` (§4.16).
    fn user_symbol(&mut self, st: &State) -> Option<UserSymbol> {
        let symbol = match self.cur.peek() {
            Some(c @ ('~' | 'H'..='W' | 'h'..='w')) => c,
            _ => return self.fail("`U:` defines `~` or a letter of `H-W` and `h-w`"),
        };
        self.cur.bump();
        self.cur.skip_spaces();
        if !self.cur.eat('=') {
            return self.fail("`U:` is `U: T = !trill!`");
        }
        self.cur.skip_spaces();
        let delimiter = st.decoration_delimiter();
        let at = self.cur.here();
        let definition = match self.cur.bump() {
            Some('"') => {
                let text = text_of(self.cur.take_text());
                if !self.cur.eat('"') {
                    return self.fail("the `\"` is never closed");
                }
                UserDefinition::Text(text)
            }
            Some(c) if c == delimiter => {
                let name = text_of(
                    self.cur
                        .take_until(|c| c == delimiter || " \t[]|:".contains(c)),
                );
                if !self.cur.eat(delimiter) || name.is_empty() {
                    return self.fail(format!(
                        "a decoration is `{delimiter}name{delimiter}`, and a name holds no \
                         space, `[`, `]`, `|`, or `:`"
                    ));
                }
                // §4.16: `!nil!` and `!none!` de-assign (neither is a decoration of §4.14).
                if name == "nil" || name == "none" {
                    UserDefinition::Nil
                } else {
                    UserDefinition::Decoration(name)
                }
            }
            other => {
                let message = format!(
                    "`U:` gives a letter a decoration `{delimiter}name{delimiter}` or a text \
                     `\"^text\"`"
                );
                // At the character that starts neither; over the field when there is none.
                return match other {
                    Some(_) => self.fail_at(at, message),
                    None => self.fail(message),
                };
            }
        };
        self.end()?;
        Some(UserSymbol { symbol, definition })
    }

    /// `m: ~G3 = G{A}G{F}G` (§9).
    fn macro_def(&mut self) -> Option<MacroDef> {
        let text = text_of(self.cur.rest());
        // A target may hold an `=` of its own (§9.2: "~=a3"). The one that ends it is the
        // only `=`, or the only one with white-space on both sides; otherwise it is not known.
        let chars: Vec<char> = text.chars().collect();
        let blank = |i: Option<usize>| {
            i.and_then(|i| chars.get(i))
                .is_some_and(|c| *c == ' ' || *c == '\t')
        };
        let equals: Vec<usize> = (0..chars.len()).filter(|i| chars[*i] == '=').collect();
        let spaced: Vec<usize> = equals
            .iter()
            .copied()
            .filter(|i| blank(i.checked_sub(1)) && blank(Some(i + 1)))
            .collect();
        let split = match (equals.as_slice(), spaced.as_slice()) {
            ([], _) => return self.fail("a macro is `m: target = replacement`"),
            ([only], _) | (_, [only]) => *only,
            _ => {
                return self.fail(
                    "which `=` ends the target is not clear: put white-space on both sides of \
                     that one (`m: ~=a3 = =a{b}=a`)",
                );
            }
        };
        let target: String = chars[..split].iter().collect();
        let replacement: String = chars[split + 1..].iter().collect();
        let (target, replacement) = (target.trim(), replacement.trim());
        let target_len = target.chars().count();
        if target.is_empty() || target_len > 31 {
            return self.fail("a macro's target is 1 to 31 characters");
        }
        if replacement.chars().count() > 200 {
            return self.fail("a macro's replacement is at most 200 characters");
        }
        let transposing = target.contains('n');
        if transposing {
            // §9.2: the target "must conclude with the letter 'n', followed by a number
            // which specifies the note length"; §9.1: a static target "may not include the
            // letter 'n'". So one `n`, and after it only a length.
            let tail = target.rsplit('n').next().unwrap_or("");
            let one = target.matches('n').count() == 1;
            if !one || !tail.chars().all(|c| c.is_ascii_digit() || c == '/') {
                return self.fail(
                    "a target with `n` is a transposing macro: one `n`, then only the \
                     note's length (`~n3`)",
                );
            }
        }
        Some(MacroDef {
            target: target.to_string(),
            replacement: replacement.to_string(),
            transposing,
        })
    }

    /// `w:` (§5.1): syllables and the symbols that align them.
    fn lyrics(&mut self) -> Option<FieldValue> {
        let mut tokens = Vec::new();
        let mut text = String::new();
        let mut before = ' ';
        let flush = |text: &mut String, tokens: &mut Vec<LyricToken>| {
            if !text.is_empty() {
                tokens.push(LyricToken::Syllable {
                    text: std::mem::take(text),
                    hyphen: false,
                });
            }
        };
        while let Some(c) = self.cur.bump() {
            let previous = std::mem::replace(&mut before, c);
            match c {
                ' ' | '\t' => flush(&mut text, &mut tokens),
                // "\-" appears as a hyphen and breaks no syllable; any other backslash is
                // the text string's own (§8.2).
                '\\' => {
                    text.push(c);
                    if let Some(next) = self.cur.bump() {
                        text.push(next);
                    }
                }
                // "if `-` is preceded by a space or another hyphen, the `-` is regarded as a
                // separate syllable": then the text is empty.
                '-' => {
                    if previous == '_' {
                        let hyphen = self.cur.span_of(self.cur.pos - 1, self.cur.pos);
                        return self
                            .fail_at(hyphen, "next to an underscore the hyphen comes first: `-_`");
                    }
                    tokens.push(LyricToken::Syllable {
                        text: std::mem::take(&mut text),
                        hyphen: true,
                    });
                }
                '_' => {
                    flush(&mut text, &mut tokens);
                    tokens.push(LyricToken::Hold);
                }
                '*' => {
                    flush(&mut text, &mut tokens);
                    tokens.push(LyricToken::Skip);
                }
                '|' => {
                    flush(&mut text, &mut tokens);
                    tokens.push(LyricToken::Bar);
                }
                _ => text.push(c),
            }
        }
        flush(&mut text, &mut tokens);
        Some(FieldValue::Lyrics(tokens))
    }
}
