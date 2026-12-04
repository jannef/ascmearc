//! The tree as text, for the corpus's expectations and for reading.
//!
//! The notation is deliberately not ABC: an expectation written in it by hand says what the
//! standard means by a piece of ABC, not the ABC again. A sharp is `s.`, an octave is a
//! signed number, a length is `*3/2`, and every construct has its name. Spans are not in it;
//! they have their own tests.

use core::fmt::Write;

use super::ast::*;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// The whole file, one line a field, directive, or line of music.
pub fn dump(file: &AbcFile) -> String {
    let mut out = String::new();
    // A strict file says nothing of it, so the strict cases' trees read as before.
    if file.reading == Reading::Loose {
        out.push_str("loose\n");
    }
    if !file.header.is_empty() {
        out.push_str("file-header\n");
        header_lines(&mut out, &file.header);
    }
    for section in &file.sections {
        match section {
            Section::Tune(tune) => {
                // A tune read otherwise than its file says (`I:abc-version`, §3.1.17).
                out.push_str(match (tune.reading, file.reading) {
                    (Reading::Loose, Reading::Strict) => "tune loose\n",
                    (Reading::Strict, Reading::Loose) => "tune strict\n",
                    _ => "tune\n",
                });
                header_lines(&mut out, &tune.header);
                if !tune.body.is_empty() {
                    out.push_str("body\n");
                }
                for line in &tune.body {
                    out.push_str("  ");
                    match line {
                        BodyLine::Field(f) => field(&mut out, f),
                        BodyLine::Directive(d) => directive(&mut out, d),
                        BodyLine::Music(music) => {
                            out.push_str("music:");
                            for element in &music.elements {
                                out.push(' ');
                                self::element(&mut out, element);
                            }
                            if music.continues {
                                out.push_str(" continues");
                            }
                        }
                    }
                    out.push('\n');
                }
            }
            Section::FreeText { lines, .. } => {
                out.push_str("free-text\n");
                for line in lines {
                    out.push_str("  ");
                    match line {
                        TextLine::Text(text) => {
                            let _ = write!(out, "text \"{text}\"");
                        }
                        TextLine::Directive(d) => directive(&mut out, d),
                    }
                    out.push('\n');
                }
            }
            Section::Defaults { lines, .. } => {
                out.push_str("defaults\n");
                header_lines(&mut out, lines);
            }
        }
    }
    // No line ends in a space (an empty `w:` would), so that an expectation survives an
    // editor that trims them.
    out.lines()
        .flat_map(|line| [line.trim_end(), "\n"])
        .collect()
}

fn header_lines(out: &mut String, lines: &[HeaderLine]) {
    for line in lines {
        out.push_str("  ");
        match line {
            HeaderLine::Field(f) => field(out, f),
            HeaderLine::Directive(d) => directive(out, d),
        }
        out.push('\n');
    }
}

fn directive(out: &mut String, d: &Directive) {
    out.push_str("%%: ");
    directive_value(out, &d.value);
}

fn directive_value(out: &mut String, value: &DirectiveValue) {
    let _ = write!(out, "{} ", value.name);
    let _ = match &value.args {
        DirectiveArgs::Text(text) => write!(out, "\"{text}\""),
        DirectiveArgs::Unknown(text) => write!(out, "unknown \"{text}\""),
        DirectiveArgs::Linebreak(symbols) => {
            let words: Vec<&str> = symbols
                .iter()
                .map(|s| match s {
                    LinebreakSymbol::Eol => "eol",
                    LinebreakSymbol::Dollar => "dollar",
                    LinebreakSymbol::Bang => "bang",
                })
                .collect();
            write!(out, "[{}]", words.join(" "))
        }
        DirectiveArgs::DecorationDialect(c) => write!(out, "'{c}'"),
        DirectiveArgs::Score(tokens) => {
            let words: Vec<String> = tokens
                .iter()
                .map(|t| match t {
                    ScoreToken::Voice(id) => format!("voice({id})"),
                    ScoreToken::Bracket(c) => c.to_string(),
                    ScoreToken::Bar => "bar".to_string(),
                    ScoreToken::Float => "float".to_string(),
                })
                .collect();
            write!(out, "{}", words.join(" "))
        }
        DirectiveArgs::MidiVoice {
            id,
            instrument,
            bank,
        } => {
            out.push_str("voice");
            if let Some(id) = id {
                let _ = write!(out, " id={id}");
            }
            if let Some(n) = instrument {
                let _ = write!(out, " instrument={n}");
            }
            if let Some(n) = bank {
                let _ = write!(out, " bank={n}");
            }
            Ok(())
        }
        DirectiveArgs::MidiChordProgram(n) => write!(out, "chordprog {n}"),
        DirectiveArgs::PropagateAccidentals(p) => write!(out, "{p:?}"),
        DirectiveArgs::WriteoutAccidentals(w) => write!(out, "{w:?}"),
        DirectiveArgs::Length { number, unit } => write!(out, "length {number} {unit}"),
        DirectiveArgs::Logical(on) => write!(out, "{on}"),
        DirectiveArgs::Integer(n) => write!(out, "integer {n}"),
        DirectiveArgs::Number(n) => write!(out, "number {n}"),
        DirectiveArgs::Font { name, size } => {
            write!(out, "font {name} size={}", size.as_deref().unwrap_or("-"))
        }
        DirectiveArgs::TextBlock(lines) => write!(out, "block {lines:?}"),
        DirectiveArgs::WriteFields { fields, on } => write!(out, "{fields} {on}"),
    };
}

fn field(out: &mut String, f: &Field) {
    if f.inline {
        out.push('[');
    }
    let _ = write!(out, "{}: ", f.letter);
    let _ = match &f.value {
        FieldValue::Text(text) => write!(out, "\"{text}\""),
        FieldValue::Reference(Some(n)) => write!(out, "{n}"),
        FieldValue::Reference(None) => write!(out, "-"),
        FieldValue::Meter(Meter::None) => write!(out, "none"),
        FieldValue::Meter(Meter::Common) => write!(out, "common"),
        FieldValue::Meter(Meter::Cut) => write!(out, "cut"),
        FieldValue::Meter(Meter::Fraction {
            numerator,
            parenthesised,
            denominator,
        }) => {
            let paren = if *parenthesised { " parenthesised" } else { "" };
            write!(out, "{numerator:?} over {denominator}{paren}")
        }
        FieldValue::UnitLength(l) => write!(out, "{} over {}", l.num, l.den),
        FieldValue::Tempo(tempo) => {
            match &tempo.rate {
                TempoRate::None => out.push_str("text-only"),
                TempoRate::Beats { beats, bpm } => {
                    let beats: Vec<String> = beats
                        .iter()
                        .map(|b| format!("{}/{}", b.num, b.den))
                        .collect();
                    let _ = write!(out, "beats=[{}] bpm={bpm}", beats.join(" "));
                }
                TempoRate::UnitLengths { letter, count, bpm } => {
                    let letter = if *letter { "C" } else { "" };
                    let count = count.map_or(String::new(), |c| c.to_string());
                    let _ = write!(out, "unit-lengths={letter}{count} bpm={bpm}");
                }
            }
            if let Some(text) = &tempo.before {
                let _ = write!(out, " before=\"{text}\"");
            }
            if let Some(text) = &tempo.after {
                let _ = write!(out, " after=\"{text}\"");
            }
            Ok(())
        }
        FieldValue::PartOrder(items) => {
            out.push_str("order");
            part_items(out, items);
            Ok(())
        }
        FieldValue::PartLabel(label) => write!(out, "label \"{label}\""),
        FieldValue::Key(key) => {
            key_signature(out, &key.signature);
            properties(out, &key.properties);
            Ok(())
        }
        FieldValue::Instruction(value) => {
            directive_value(out, value);
            Ok(())
        }
        FieldValue::Macro(m) => {
            let kind = if m.transposing { " transposing" } else { "" };
            write!(out, "\"{}\" = \"{}\"{kind}", m.target, m.replacement)
        }
        FieldValue::UserSymbol(u) => match &u.definition {
            UserDefinition::Decoration(name) => write!(out, "{} = dec({name})", u.symbol),
            UserDefinition::Text(text) => write!(out, "{} = text \"{text}\"", u.symbol),
            UserDefinition::Nil => write!(out, "{} = nil", u.symbol),
        },
        FieldValue::Voice(voice) => {
            let _ = write!(out, "id={}", voice.id);
            properties(out, &voice.properties);
            Ok(())
        }
        FieldValue::Lyrics(tokens) => {
            let words: Vec<String> = tokens
                .iter()
                .map(|t| match t {
                    LyricToken::Syllable { text, hyphen } => {
                        format!("\"{text}\"{}", if *hyphen { "-" } else { "" })
                    }
                    LyricToken::Hold => "hold".to_string(),
                    LyricToken::Skip => "skip".to_string(),
                    LyricToken::Bar => "bar".to_string(),
                })
                .collect();
            write!(out, "{}", words.join(" "))
        }
        FieldValue::Symbols(tokens) => {
            for (i, token) in tokens.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                match token {
                    SymbolToken::Decoration(d) => decoration(out, d),
                    SymbolToken::Text(t) => text_mark(out, t),
                    SymbolToken::Skip => out.push_str("skip"),
                    SymbolToken::Bar => out.push_str("bar"),
                }
            }
            Ok(())
        }
    };
    if f.inline {
        out.push(']');
    }
}

fn part_items(out: &mut String, items: &[PartItem]) {
    for item in items {
        out.push(' ');
        let repeat = match item {
            PartItem::Part { name, repeat } => {
                out.push(*name);
                repeat
            }
            PartItem::Group { items, repeat } => {
                out.push('(');
                part_items(out, items);
                out.push_str(" )");
                repeat
            }
        };
        if let Some(n) = repeat {
            let _ = write!(out, "*{n}");
        }
    }
}

fn accidental(a: Accidental) -> &'static str {
    match a {
        Accidental::DoubleFlat => "ff.",
        Accidental::Flat => "f.",
        Accidental::Natural => "n.",
        Accidental::Sharp => "s.",
        Accidental::DoubleSharp => "ss.",
    }
}

fn key_signature(out: &mut String, signature: &KeySignature) {
    match signature {
        KeySignature::Empty => out.push_str("empty"),
        KeySignature::None => out.push_str("none"),
        KeySignature::HighlandNoSignature => out.push_str("HP"),
        KeySignature::Highland => out.push_str("Hp"),
        KeySignature::Tonal {
            tonic,
            accidental: sign,
            mode,
            explicit,
            accidentals,
        } => {
            out.push(*tonic);
            match sign {
                Some(KeyAccidental::Sharp) => out.push_str(" sharp"),
                Some(KeyAccidental::Flat) => out.push_str(" flat"),
                None => {}
            }
            if let Some(mode) = mode {
                let _ = write!(out, " {mode:?}");
            }
            if *explicit {
                out.push_str(" explicit");
            }
            for note in accidentals {
                let _ = write!(out, " {}{}", accidental(note.accidental), note.letter);
            }
        }
    }
}

fn properties(out: &mut String, properties: &[Property]) {
    for p in properties {
        out.push(' ');
        let _ = match p {
            Property::Clef(clef) => {
                let _ = match &clef.name {
                    ClefName::Other(name) => write!(out, "clef(other \"{name}\""),
                    name => write!(out, "clef({name:?}"),
                };
                if let Some(line) = clef.line {
                    let _ = write!(out, " line={line}");
                }
                if clef.octave != 0 {
                    let _ = write!(out, " octave={:+}", clef.octave);
                }
                write!(out, ")")
            }
            Property::Middle(pitch) => write!(out, "middle({pitch})"),
            Property::Transpose(n) => write!(out, "transpose({n:+})"),
            Property::Octave(n) => write!(out, "octave({n:+})"),
            Property::StaffLines(n) => write!(out, "stafflines({n})"),
            Property::Name(name) => write!(out, "name(\"{name}\")"),
            Property::Subname(name) => write!(out, "subname(\"{name}\")"),
            Property::StemUp(up) => write!(out, "stem({})", if *up { "up" } else { "down" }),
            Property::Other { key, value: None } => write!(out, "other({key})"),
            Property::Other {
                key,
                value: Some(value),
            } => write!(out, "other({key}=\"{value}\")"),
        };
    }
}

fn length(out: &mut String, l: Length) {
    if l == Length::default() {
        return;
    }
    out.push('*');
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
    if n.octave != 0 {
        let _ = write!(out, "{:+}", n.octave);
    }
    length(out, n.length);
    tie(out, n.tie);
}

fn chord(out: &mut String, c: &Chord) {
    out.push_str("chord[");
    for (i, n) in c.notes.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        for d in &n.decorations {
            decoration(out, d);
            out.push(' ');
        }
        note(out, &n.note);
    }
    out.push(']');
    length(out, c.length);
    tie(out, c.tie);
}

fn decoration(out: &mut String, d: &Decoration) {
    match &d.mark {
        Mark::Staccato => out.push_str("staccato"),
        Mark::Named(name) => {
            let _ = write!(out, "dec({name})");
        }
    }
    if let (Mark::Named(_), Some(c)) = (&d.mark, d.shorthand) {
        let _ = write!(out, "@{c}");
    }
}

fn text_mark(out: &mut String, t: &TextMark) {
    let _ = match t.placement {
        Some(p) => write!(out, "ann{p}\"{}\"", t.text),
        None => write!(out, "sym\"{}\"", t.text),
    };
    if let Some(c) = t.shorthand {
        let _ = write!(out, "@{c}");
    }
}

fn broken(out: &mut String, b: &BrokenRhythm) {
    for _ in 0..b.count {
        out.push(if b.dots_first { '>' } else { '<' });
    }
}

fn element(out: &mut String, element: &Element) {
    let _ = match element {
        Element::Note(n) => {
            note(out, n);
            Ok(())
        }
        Element::Rest(r) => {
            out.push_str(if r.visible { "rest" } else { "xrest" });
            length(out, r.length);
            Ok(())
        }
        Element::BarRest(r) => {
            out.push_str(if r.visible { "bars" } else { "xbars" });
            match r.bars {
                Some(n) => write!(out, "({n})"),
                None => Ok(()),
            }
        }
        Element::Chord(c) => {
            chord(out, c);
            Ok(())
        }
        Element::Bar(bar) => write!(
            out,
            "{}({})",
            if bar.dotted { "dbar" } else { "bar" },
            bar.shape
        ),
        Element::Ending(ending) => {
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
            let passes = passes.join(",");
            if ending.bracket {
                write!(out, "ending[{passes}]")
            } else {
                write!(out, "ending({passes})")
            }
        }
        Element::Tuplet(t) => {
            let _ = write!(out, "tuplet({}", t.p);
            if t.q.is_some() || t.r.is_some() {
                let number = |n: Option<u32>| n.map_or(String::new(), |n| n.to_string());
                let _ = write!(out, ":{}:{}", number(t.q), number(t.r));
            }
            write!(out, ")")
        }
        Element::SlurStart { dotted, .. } => write!(out, "{}slur(", if *dotted { "d" } else { "" }),
        Element::SlurEnd { dotted, .. } => write!(out, "{}slur)", if *dotted { "d" } else { "" }),
        Element::Grace(g) => {
            out.push_str(if g.acciaccatura {
                "acciaccatura{"
            } else {
                "grace{"
            });
            for (i, item) in g.items.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                match item {
                    GraceItem::Note(n) => note(out, n),
                    GraceItem::Chord(c) => chord(out, c),
                    GraceItem::BrokenRhythm(b) => broken(out, b),
                }
            }
            write!(out, "}}")
        }
        Element::Decoration(d) => {
            decoration(out, d);
            Ok(())
        }
        Element::Text(t) => {
            text_mark(out, t);
            Ok(())
        }
        Element::BrokenRhythm(b) => {
            broken(out, b);
            Ok(())
        }
        Element::InlineField(f) => {
            field(out, f);
            Ok(())
        }
        Element::Overlay { count, .. } => write!(out, "overlay({count})"),
        Element::Space { .. } => write!(out, "_"),
        Element::BeamJoin { .. } => write!(out, "`"),
        Element::Spacer { .. } => write!(out, "y"),
        Element::LineBreak { symbol, .. } => write!(out, "break({symbol})"),
        Element::Reserved { symbol, .. } => write!(out, "reserved({symbol})"),
    };
}
