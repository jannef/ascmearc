//! The tree written back as ABC 2.1.
//!
//! The text is canonical, not the original: comments are gone, a field's continuation lines
//! are one line, `C,',` is `C,`, a clef is always `clef=...`. What it promises is the round
//! trip the tests hold it to: `parse(print(tree))` is `tree` again, spans aside.
//!
//! One thing it cannot give back: a line that used a macro (§9) is printed as its expansion,
//! with the `m:` field still above it, so reading it again may expand it a second time.

use core::fmt::Write;

use super::ast::*;
use super::music::ENDS_A_BANG;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// The dialect switches the text depends on (§12.1.2): which character delimits a decoration.
#[derive(Clone, Copy)]
struct Dialect {
    plus: bool,
    bang_breaks: bool,
}

impl Dialect {
    fn delimiter(self) -> char {
        if self.plus { '+' } else { '!' }
    }

    /// Follows a directive the way the parser's state does (`directive::parse`).
    fn apply(&mut self, value: &DirectiveValue) {
        match &value.args {
            DirectiveArgs::Linebreak(symbols) => {
                self.bang_breaks = symbols.contains(&LinebreakSymbol::Bang);
                self.plus |= self.bang_breaks;
            }
            DirectiveArgs::DecorationDialect(c) => self.plus = *c == '+',
            DirectiveArgs::Logical(true) if value.name == "continueall" => {
                self.bang_breaks = true;
                self.plus = true;
            }
            _ => {}
        }
    }
}

/// The file as ABC 2.1 text: under `%abc-2.1`, or `%abc` alone for a file read loosely
/// (§2.1), so that it is read the same way again.
pub fn print(file: &AbcFile) -> String {
    let mut out = String::from(match file.reading {
        Reading::Strict => "%abc-2.1\n",
        Reading::Loose => "%abc\n",
    });
    let mut defaults = Dialect {
        plus: false,
        bang_breaks: false,
    };
    header_lines(&mut out, &file.header, &mut defaults);
    for section in &file.sections {
        out.push('\n');
        match section {
            Section::Tune(tune) => {
                let mut dialect = defaults;
                header_lines(&mut out, &tune.header, &mut dialect);
                for line in &tune.body {
                    match line {
                        BodyLine::Field(f) => field_line(&mut out, f, &mut dialect),
                        BodyLine::Directive(d) => directive_line(&mut out, d, &mut dialect),
                        BodyLine::Music(music) => {
                            let start = out.len();
                            elements(&mut out, &music.elements, dialect);
                            // A line of music that would read as a field (`H:|`: a fermata
                            // on a repeat sign) can only have been written indented, and
                            // is again. The white-space is no part of the tree.
                            let bytes = &out.as_bytes()[start..];
                            let like_field = bytes.len() >= 2
                                && bytes[1] == b':'
                                && bytes[0].is_ascii_alphabetic()
                                && !matches!(
                                    bytes[0],
                                    b'A'..=b'G' | b'X'..=b'Z' | b'a'..=b'g' | b'x'..=b'z'
                                );
                            if like_field {
                                out.insert(start, ' ');
                            }
                            if music.continues {
                                out.push('\\');
                            }
                            out.push('\n');
                        }
                    }
                }
            }
            Section::FreeText { lines, .. } => {
                // A directive in free text sets nothing for the tunes (§2.2.2).
                let mut scratch = defaults;
                for line in lines {
                    match line {
                        TextLine::Text(text) => {
                            out.push_str(text);
                            out.push('\n');
                        }
                        TextLine::Directive(d) => directive_line(&mut out, d, &mut scratch),
                    }
                }
            }
            Section::Defaults { lines, .. } => header_lines(&mut out, lines, &mut defaults),
        }
    }
    out
}

fn header_lines(out: &mut String, lines: &[HeaderLine], dialect: &mut Dialect) {
    for line in lines {
        match line {
            HeaderLine::Field(f) => field_line(out, f, dialect),
            HeaderLine::Directive(d) => directive_line(out, d, dialect),
        }
    }
}

fn field_line(out: &mut String, f: &Field, dialect: &mut Dialect) {
    field(out, f, dialect);
    out.push('\n');
}

fn directive_line(out: &mut String, d: &Directive, dialect: &mut Dialect) {
    if let DirectiveArgs::TextBlock(lines) = &d.value.args {
        out.push_str("%%begintext\n");
        for line in lines {
            // The reader strips one `%%` from a line that has it.
            if line.starts_with("%%") {
                out.push_str("%%");
            }
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("%%endtext\n");
        return;
    }
    out.push_str("%%");
    directive_value(out, &d.value);
    out.push('\n');
    dialect.apply(&d.value);
}

fn directive_value(out: &mut String, value: &DirectiveValue) {
    let mut args = String::new();
    let a = &mut args;
    match &value.args {
        DirectiveArgs::Text(text) | DirectiveArgs::Unknown(text) => a.push_str(text),
        DirectiveArgs::Linebreak(symbols) => {
            let words: Vec<&str> = symbols
                .iter()
                .map(|s| match s {
                    LinebreakSymbol::Eol => "<EOL>",
                    LinebreakSymbol::Dollar => "$",
                    LinebreakSymbol::Bang => "!",
                })
                .collect();
            a.push_str(&if words.is_empty() {
                "<none>".to_string()
            } else {
                words.join(" ")
            });
        }
        DirectiveArgs::DecorationDialect(c) => a.push(*c),
        DirectiveArgs::Score(tokens) => {
            let words: Vec<String> = tokens
                .iter()
                .map(|t| match t {
                    ScoreToken::Voice(id) => id.clone(),
                    ScoreToken::Bracket(c) => c.to_string(),
                    ScoreToken::Bar => "|".to_string(),
                    ScoreToken::Float => "*".to_string(),
                })
                .collect();
            a.push_str(&words.join(" "));
        }
        DirectiveArgs::MidiVoice {
            id,
            instrument,
            bank,
        } => {
            a.push_str("voice");
            if let Some(id) = id {
                let _ = write!(a, " {id}");
            }
            if let Some(n) = instrument {
                let _ = write!(a, " instrument={n}");
            }
            if let Some(n) = bank {
                let _ = write!(a, " bank={n}");
            }
        }
        DirectiveArgs::MidiChordProgram(n) => {
            let _ = write!(a, "chordprog {n}");
        }
        DirectiveArgs::PropagateAccidentals(p) => a.push_str(match p {
            Propagate::Not => "not",
            Propagate::Octave => "octave",
            Propagate::Pitch => "pitch",
        }),
        DirectiveArgs::WriteoutAccidentals(w) => a.push_str(match w {
            Writeout::None => "none",
            Writeout::Added => "added",
            Writeout::All => "all",
        }),
        DirectiveArgs::Length { number, unit } => {
            let _ = write!(a, "{number}{unit}");
        }
        DirectiveArgs::Logical(on) => {
            let _ = write!(a, "{on}");
        }
        DirectiveArgs::Integer(n) => {
            let _ = write!(a, "{n}");
        }
        DirectiveArgs::Number(n) => a.push_str(n),
        DirectiveArgs::Font { name, size } => {
            a.push_str(name);
            if let Some(size) = size {
                let _ = write!(a, " {size}");
            }
        }
        DirectiveArgs::WriteFields { fields, on } => {
            let _ = write!(a, "{fields} {on}");
        }
        // Printed by `directive_line`; an `I:` field never holds one.
        DirectiveArgs::TextBlock(_) => {}
    }
    out.push_str(&value.name);
    if !args.is_empty() {
        out.push(' ');
        out.push_str(&args);
    }
}

/// `K:...`, or `[K:...]` for an inline field.
fn field(out: &mut String, f: &Field, dialect: &mut Dialect) {
    if f.inline {
        out.push('[');
    }
    out.push(f.letter);
    out.push(':');
    match &f.value {
        FieldValue::Text(text) | FieldValue::PartLabel(text) => out.push_str(text),
        FieldValue::Reference(number) => {
            if let Some(n) = number {
                let _ = write!(out, "{n}");
            }
        }
        FieldValue::Meter(meter) => match meter {
            Meter::None => out.push_str("none"),
            Meter::Common => out.push('C'),
            Meter::Cut => out.push_str("C|"),
            Meter::Fraction {
                numerator,
                parenthesised,
                denominator,
            } => {
                let sum: Vec<String> = numerator.iter().map(u32::to_string).collect();
                let sum = sum.join("+");
                let _ = if *parenthesised {
                    write!(out, "({sum})/{denominator}")
                } else {
                    write!(out, "{sum}/{denominator}")
                };
            }
        },
        FieldValue::UnitLength(l) => {
            let _ = write!(out, "{}/{}", l.num, l.den);
        }
        FieldValue::Tempo(tempo) => {
            let mut parts = Vec::new();
            if let Some(text) = &tempo.before {
                parts.push(format!("\"{text}\""));
            }
            match &tempo.rate {
                TempoRate::None => {}
                TempoRate::Beats { beats, bpm } => {
                    let beats: Vec<String> = beats
                        .iter()
                        .map(|b| format!("{}/{}", b.num, b.den))
                        .collect();
                    parts.push(format!("{}={bpm}", beats.join(" ")));
                }
                TempoRate::UnitLengths { letter, count, bpm } => {
                    let count = count.map_or(String::new(), |c| c.to_string());
                    parts.push(if *letter {
                        format!("C{count}={bpm}")
                    } else {
                        bpm.to_string()
                    });
                }
            }
            if let Some(text) = &tempo.after {
                parts.push(format!("\"{text}\""));
            }
            out.push_str(&parts.join(" "));
        }
        FieldValue::PartOrder(items) => part_items(out, items),
        FieldValue::Key(key) => {
            let mut words = Vec::new();
            let signature = key_signature(&key.signature);
            if !signature.is_empty() {
                words.push(signature);
            }
            words.extend(key.properties.iter().map(property));
            out.push_str(&words.join(" "));
        }
        FieldValue::Instruction(value) => {
            directive_value(out, value);
            dialect.apply(value);
        }
        FieldValue::Macro(m) => {
            let _ = write!(out, "{} = {}", m.target, m.replacement);
        }
        FieldValue::UserSymbol(u) => {
            let d = dialect.delimiter();
            let _ = match &u.definition {
                UserDefinition::Decoration(name) => write!(out, "{} = {d}{name}{d}", u.symbol),
                UserDefinition::Text(text) => write!(out, "{} = \"{text}\"", u.symbol),
                UserDefinition::Nil => write!(out, "{} = {d}nil{d}", u.symbol),
            };
        }
        FieldValue::Voice(voice) => {
            out.push_str(&voice.id);
            for p in &voice.properties {
                out.push(' ');
                out.push_str(&property(p));
            }
        }
        FieldValue::Lyrics(tokens) => {
            let mut glue = false;
            for (i, token) in tokens.iter().enumerate() {
                if i > 0 && !glue {
                    out.push(' ');
                }
                glue = false;
                match token {
                    LyricToken::Syllable { text, hyphen } => {
                        out.push_str(text);
                        if *hyphen {
                            out.push('-');
                            glue = true;
                        }
                    }
                    LyricToken::Hold => out.push('_'),
                    LyricToken::Skip => out.push('*'),
                    LyricToken::Bar => out.push('|'),
                }
            }
        }
        FieldValue::Symbols(tokens) => {
            for (i, token) in tokens.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                match token {
                    SymbolToken::Decoration(d) => decoration(out, d, *dialect),
                    SymbolToken::Text(t) => text_mark(out, t),
                    SymbolToken::Skip => out.push('*'),
                    SymbolToken::Bar => out.push('|'),
                }
            }
        }
    }
    if f.inline {
        out.push(']');
    }
}

fn part_items(out: &mut String, items: &[PartItem]) {
    for item in items {
        let repeat = match item {
            PartItem::Part { name, repeat } => {
                out.push(*name);
                repeat
            }
            PartItem::Group { items, repeat } => {
                out.push('(');
                part_items(out, items);
                out.push(')');
                repeat
            }
        };
        if let Some(n) = repeat {
            let _ = write!(out, "{n}");
        }
    }
}

fn accidental(a: Accidental) -> &'static str {
    match a {
        Accidental::DoubleFlat => "__",
        Accidental::Flat => "_",
        Accidental::Natural => "=",
        Accidental::Sharp => "^",
        Accidental::DoubleSharp => "^^",
    }
}

fn key_signature(signature: &KeySignature) -> String {
    match signature {
        KeySignature::Empty => String::new(),
        KeySignature::None => "none".to_string(),
        KeySignature::HighlandNoSignature => "HP".to_string(),
        KeySignature::Highland => "Hp".to_string(),
        KeySignature::Tonal {
            tonic,
            accidental: sign,
            mode,
            explicit,
            accidentals,
        } => {
            let mut s = String::from(*tonic);
            match sign {
                Some(KeyAccidental::Sharp) => s.push('#'),
                Some(KeyAccidental::Flat) => s.push('b'),
                None => {}
            }
            if let Some(mode) = mode {
                s.push_str(match mode {
                    Mode::Major => " maj",
                    Mode::Minor => "m",
                    Mode::Ionian => " ion",
                    Mode::Aeolian => " aeo",
                    Mode::Mixolydian => " mix",
                    Mode::Dorian => " dor",
                    Mode::Phrygian => " phr",
                    Mode::Lydian => " lyd",
                    Mode::Locrian => " loc",
                });
            }
            if *explicit {
                s.push_str(" exp");
            }
            for note in accidentals {
                let _ = write!(s, " {}{}", accidental(note.accidental), note.letter);
            }
            s
        }
    }
}

/// A property's value, quoted where the reader would otherwise cut it.
fn quoted(value: &str) -> String {
    if value.is_empty() || value.contains([' ', '\t']) {
        format!("\"{value}\"")
    } else {
        value.to_string()
    }
}

fn property(p: &Property) -> String {
    match p {
        Property::Clef(clef) => {
            let name = match &clef.name {
                ClefName::Treble => "treble",
                ClefName::Alto => "alto",
                ClefName::Tenor => "tenor",
                ClefName::Bass => "bass",
                ClefName::Perc => "perc",
                ClefName::None => "none",
                ClefName::Other(name) => return format!("clef={}", quoted(name)),
            };
            let line = clef.line.map_or(String::new(), |l| l.to_string());
            let octave = match clef.octave {
                0 => "",
                o if o > 0 => "+8",
                _ => "-8",
            };
            format!("clef={name}{line}{octave}")
        }
        Property::Middle(pitch) => format!("middle={pitch}"),
        Property::Transpose(n) => format!("transpose={n}"),
        Property::Octave(n) => format!("octave={n}"),
        Property::StaffLines(n) => format!("stafflines={n}"),
        Property::Name(name) => format!("name={}", quoted(name)),
        Property::Subname(name) => format!("subname={}", quoted(name)),
        Property::StemUp(up) => format!("stem={}", if *up { "up" } else { "down" }),
        Property::Other { key, value: None } => key.clone(),
        Property::Other {
            key,
            value: Some(value),
        } => format!("{key}={}", quoted(value)),
    }
}

fn length(out: &mut String, l: Length) {
    if let Some(n) = l.numerator {
        let _ = write!(out, "{n}");
    }
    for _ in 0..l.slashes {
        out.push('/');
    }
    if let Some(d) = l.denominator {
        let _ = write!(out, "{d}");
    }
}

fn tie(out: &mut String, tie: Option<Tie>) {
    match tie {
        Some(Tie { dotted: true }) => out.push_str(".-"),
        Some(Tie { dotted: false }) => out.push('-'),
        None => {}
    }
}

fn note(out: &mut String, n: &Note) {
    if let Some(a) = n.accidental {
        out.push_str(accidental(a));
    }
    out.push(n.letter);
    for _ in 0..n.octave.unsigned_abs() {
        out.push(if n.octave > 0 { '\'' } else { ',' });
    }
    length(out, n.length);
    tie(out, n.tie);
}

fn chord(out: &mut String, c: &Chord, dialect: Dialect) {
    out.push('[');
    for n in &c.notes {
        for d in &n.decorations {
            decoration(out, d, dialect);
        }
        note(out, &n.note);
    }
    out.push(']');
    length(out, c.length);
    tie(out, c.tie);
}

fn decoration(out: &mut String, d: &Decoration, dialect: Dialect) {
    match (&d.mark, d.shorthand) {
        (_, Some(c)) => out.push(c),
        (Mark::Staccato, None) => out.push('.'),
        (Mark::Named(name), None) => {
            let delimiter = dialect.delimiter();
            let _ = write!(out, "{delimiter}{name}{delimiter}");
        }
    }
}

fn text_mark(out: &mut String, t: &TextMark) {
    match t.shorthand {
        Some(c) => out.push(c),
        None => {
            out.push('"');
            out.extend(t.placement);
            out.push_str(&t.text);
            out.push('"');
        }
    }
}

fn broken(out: &mut String, b: &BrokenRhythm) {
    for _ in 0..b.count {
        out.push(if b.dots_first { '>' } else { '<' });
    }
}

fn elements(out: &mut String, elements: &[Element], mut dialect: Dialect) {
    // Where the last `!` read loosely as a line-break is (§12.2).
    let mut lone_bang = None;
    for (i, element) in elements.iter().enumerate() {
        match element {
            Element::Note(n) => note(out, n),
            Element::Rest(r) => {
                out.push(if r.visible { 'z' } else { 'x' });
                length(out, r.length);
            }
            Element::BarRest(r) => {
                out.push(if r.visible { 'Z' } else { 'X' });
                if let Some(n) = r.bars {
                    let _ = write!(out, "{n}");
                }
            }
            Element::Chord(c) => chord(out, c, dialect),
            Element::Bar(bar) => {
                if bar.dotted {
                    out.push('.');
                }
                out.push_str(&bar.shape);
            }
            Element::Ending(ending) => {
                if ending.bracket {
                    out.push('[');
                }
                let passes: Vec<String> = ending
                    .passes
                    .iter()
                    .map(|(a, b)| {
                        if a == b {
                            a.to_string()
                        } else {
                            format!("{a}-{b}")
                        }
                    })
                    .collect();
                out.push_str(&passes.join(","));
            }
            Element::Tuplet(t) => {
                // `(3`, `(3:2`, `(3:2:4`, `(3::2`. Before a bar line that starts with a
                // colon both colons are written (`(3::` then `:|`), or the tuplet would
                // read the bar line's colon as its own.
                let colon_next = matches!(
                    elements.get(i + 1),
                    Some(Element::Bar(bar)) if !bar.dotted && bar.shape.starts_with(':')
                );
                let _ = write!(out, "({}", t.p);
                if t.q.is_some() || t.r.is_some() || colon_next {
                    out.push(':');
                    if let Some(q) = t.q {
                        let _ = write!(out, "{q}");
                    }
                    if t.r.is_some() || colon_next {
                        out.push(':');
                    }
                    if let Some(r) = t.r {
                        let _ = write!(out, "{r}");
                    }
                }
            }
            Element::SlurStart { dotted, .. } => out.push_str(if *dotted { ".(" } else { "(" }),
            Element::SlurEnd { dotted, .. } => out.push_str(if *dotted { ".)" } else { ")" }),
            Element::Grace(g) => {
                out.push('{');
                if g.acciaccatura {
                    out.push('/');
                }
                let mut after_broken = false;
                for item in &g.items {
                    let is_broken = matches!(item, GraceItem::BrokenRhythm(_));
                    if is_broken && after_broken {
                        // Two marks side by side would read as one longer mark.
                        out.push(' ');
                    }
                    after_broken = is_broken;
                    match item {
                        GraceItem::Note(n) => note(out, n),
                        GraceItem::Chord(c) => chord(out, c, dialect),
                        GraceItem::BrokenRhythm(b) => broken(out, b),
                    }
                }
                out.push('}');
            }
            Element::Decoration(d) => {
                // `!trill!` would close such a `!` with its own. Only `+trill+` can have
                // stood there.
                let open = lone_bang.is_some_and(|at| !out[at..].contains(ENDS_A_BANG));
                let plus = dialect.plus || open;
                decoration(out, d, Dialect { plus, ..dialect });
            }
            Element::Text(t) => text_mark(out, t),
            Element::BrokenRhythm(b) => broken(out, b),
            Element::InlineField(f) => field(out, f, &mut dialect),
            Element::Overlay { count, .. } => {
                for _ in 0..*count {
                    out.push('&');
                }
            }
            Element::Space { .. } => out.push(' '),
            Element::BeamJoin { .. } => out.push('`'),
            Element::Spacer { .. } => out.push('y'),
            Element::LineBreak { symbol, .. } | Element::Reserved { symbol, .. } => {
                if *symbol == '!' && !dialect.bang_breaks {
                    lone_bang = Some(out.len());
                }
                out.push(*symbol);
            }
        }
    }
}
