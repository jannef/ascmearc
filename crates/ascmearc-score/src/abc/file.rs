//! The file's structure (§2.2): lines to blocks, blocks to the file header, tunes, and text.

use super::ast::{
    AbcFile, BodyLine, Directive, DirectiveArgs, DirectiveValue, Field, FieldValue, HeaderLine,
    MusicLine, Reading, Section, Span, TextLine, Tune,
};
use super::directive;
use super::field::{self, is_string_type};
use super::macros;
use super::music;
use super::source::{Ch, NO_MACRO, RawLine, Sink, chars_of};
use super::state::{Place, State};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// The version line of a file read strictly (§2.1).
const VERSION_LINE: &str = "%abc-2.1";

/// How the first line says the file is read (§2.1, §12), and whether it is a version line
/// (which the file's content then starts after). A version line starts `%abc`; a version
/// number may follow it after a `-`. 2.1 is read strictly; no version line, `%abc` alone, and
/// 2.0 or less loosely; a later version, or anything else after `%abc`, is an error.
fn identification(first: &str) -> Result<(Reading, bool), String> {
    let Some(rest) = first.strip_prefix("%abc") else {
        return Ok((Reading::Loose, false));
    };
    if rest.is_empty() {
        return Ok((Reading::Loose, true));
    }
    match rest.strip_prefix('-').and_then(directive::version) {
        Some((2, 1)) => Ok((Reading::Strict, true)),
        Some(v) if v < (2, 1) => Ok((Reading::Loose, true)),
        Some(_) => Err(format!(
            "`{first}` is a version after ABC 2.1, the one read here: write `{VERSION_LINE}`"
        )),
        None => Err(format!(
            "`{first}` is not a version line: write `{VERSION_LINE}` to have the file read \
             strictly, or `%abc` alone to have it read loosely"
        )),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// `%%...`
    Directive,
    /// A letter and a colon at the start of the line (§3).
    Field(char),
    /// `+:` (§3.3).
    Continuation,
    /// Anything else: music code in a tune body, prose outside one.
    Other,
}

/// A line with something on it: comments are gone (§2.2.5), and so is white-space at its end
/// (§8).
#[derive(Clone, Debug)]
struct Line<'a> {
    kind: Kind,
    /// The line without its comment. For a directive, without the `%%` too.
    content: &'a str,
    /// Where `content` starts.
    start: u32,
    /// The whole line's place.
    span: Span,
    /// The lines between `%%begintext` and `%%endtext` (§11.4.5).
    block: Option<Vec<String>>,
}

/// The text before the first `%` that no backslash escapes (§2.2.5: `\%` writes a percent
/// sign), and whether there was a comment.
fn strip_comment(text: &str) -> (&str, bool) {
    let bytes = text.as_bytes();
    let comment =
        (0..bytes.len()).find(|i| bytes[*i] == b'%' && (*i == 0 || bytes[i - 1] != b'\\'));
    match comment {
        Some(i) => (&text[..i], true),
        None => (text, false),
    }
}

fn trim_end(text: &str) -> &str {
    text.trim_end_matches([' ', '\t'])
}

fn is_field(text: &str) -> Option<char> {
    let bytes = text.as_bytes();
    (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        .then(|| bytes[0] as char)
}

/// The lines after the version line, cut into blocks at the empty lines (§2.2.4). A line that
/// is only a comment is as if it were not there, and ends no block.
fn blocks<'a>(lines: &[RawLine<'a>], sink: &mut Sink<'_>) -> Vec<Vec<Line<'a>>> {
    let mut blocks = Vec::new();
    let mut block: Vec<Line<'a>> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let raw = lines[i];
        i += 1;
        let span = Span {
            start: raw.start,
            end: raw.end(),
        };
        if let Some(rest) = raw.text.strip_prefix("%%") {
            let content = trim_end(strip_comment(rest).0);
            let mut line = Line {
                kind: Kind::Directive,
                content,
                start: raw.start + 2,
                span,
                block: None,
            };
            if content == "begintext" || content.starts_with("begintext ") {
                let mut text = Vec::new();
                let end = lines[i..]
                    .iter()
                    .position(|l| trim_end(l.text) == "%%endtext");
                let Some(end) = end else {
                    sink.error(
                        span,
                        "11.4.5",
                        "directive",
                        "`%%begintext` has no `%%endtext` after it",
                    );
                    return blocks;
                };
                for inner in &lines[i..i + end] {
                    let inner = inner.text.strip_prefix("%%").unwrap_or(inner.text);
                    text.push(trim_end(inner).to_string());
                }
                line.span.end = lines[i + end].end();
                i += end + 1;
                line.block = Some(text);
            }
            block.push(line);
            continue;
        }
        let (content, had_comment) = strip_comment(raw.text);
        let content = trim_end(content);
        if content.is_empty() {
            if !had_comment && !block.is_empty() {
                blocks.push(core::mem::take(&mut block));
            }
            continue;
        }
        let kind = if content.starts_with("+:") {
            Kind::Continuation
        } else if let Some(letter) = is_field(content) {
            Kind::Field(letter)
        } else {
            Kind::Other
        };
        block.push(Line {
            kind,
            content,
            start: raw.start,
            span,
            block: None,
        });
    }
    if !block.is_empty() {
        blocks.push(block);
    }
    blocks
}

/// A parsed line of a block, before it is known whether a header or a body takes it.
enum Item {
    Field(Field),
    Directive(Directive),
    Music(MusicLine),
}

/// Reads the lines of one block in order.
struct Reader<'a, 'b, 's> {
    lines: &'b [Line<'a>],
    /// Lines a field took as its continuation.
    taken: Vec<bool>,
    /// The last line of music ended in a backslash: the next one joins it (§6.1.1), also
    /// across the fields and directives between.
    joined: bool,
    st: &'b mut State,
    sink: &'b mut Sink<'s>,
}

impl Reader<'_, '_, '_> {
    /// The field at line `i` with every `+:` line that continues it (§3.3: comments and
    /// stylesheet directives may stand between the continuations), and, for the
    /// deprecated multi-line `H:` (§10.1), the plain lines under it.
    fn field(&mut self, i: usize, letter: char, place: Place) -> Option<Field> {
        let line = &self.lines[i];
        let mut chars: Vec<Ch> = chars_of(&line.content[2..], line.start + 2);
        let mut span = line.span;
        let mut end = line.start + line.content.len() as u32;
        let mut j = i + 1;
        while let Some(next) = self.lines.get(j) {
            let old_history = letter == 'H' && place != Place::Body && next.kind == Kind::Other;
            j += 1;
            if next.kind == Kind::Directive {
                // It stays where it is; a `+:` may still follow it.
                continue;
            }
            if next.kind != Kind::Continuation && !old_history {
                break;
            }
            if old_history {
                self.sink.warning(
                    next.span,
                    "10.1",
                    "H: field",
                    "a history that runs on without `+:` is deprecated: start the line with \
                     `+:`",
                );
            }
            let skip = if old_history { 0 } else { 2 };
            if is_string_type(letter) {
                chars.push(Ch {
                    c: ' ',
                    at: end,
                    end,
                    mac: NO_MACRO,
                });
            }
            chars.extend(chars_of(&next.content[skip..], next.start + skip as u32));
            end = next.start + next.content.len() as u32;
            self.taken[j - 1] = true;
            span.end = next.span.end;
        }
        let value = field::parse_value(letter, &chars, span, end, place, self.st, self.sink)?;
        Some(Field {
            span,
            letter,
            inline: false,
            value,
        })
    }

    fn directive(&mut self, i: usize, place: Place) -> Option<Directive> {
        let line = &self.lines[i];
        let value = match &line.block {
            Some(text) => DirectiveValue {
                name: "begintext".to_string(),
                args: DirectiveArgs::TextBlock(text.clone()),
            },
            None => {
                let chars = chars_of(line.content, line.start);
                let end = line.start + line.content.len() as u32;
                directive::parse_chars(&chars, end, place, self.st, self.sink)?
            }
        };
        Some(Directive {
            span: line.span,
            value,
        })
    }

    /// A line of music code (§4), macros expanded first (§9).
    fn music(&mut self, i: usize) -> MusicLine {
        let line = &self.lines[i];
        let continues = line.content.ends_with('\\');
        let code = line.content.strip_suffix('\\').unwrap_or(line.content);
        let end = line.start + code.len() as u32;
        if continues && i + 1 == self.lines.len() {
            // §6.1.1: no backslash may continue a line into an empty line.
            self.sink.error(
                Span {
                    start: end,
                    end: end + 1,
                },
                "6.1.1",
                "line continuation",
                "a backslash must not be the last thing before an empty line or the end of \
                 the file",
            );
        }
        let mut chars = chars_of(code, line.start);
        if !self.st.macros().is_empty() {
            let bang = !self.st.bang_breaks && !self.st.plus_decorations;
            match macros::expand(&chars, self.st.macros(), bang, self.st.plus_decorations) {
                Some(expanded) => chars = expanded,
                None => {
                    self.sink.error(
                        line.span,
                        "9",
                        "macro",
                        format!(
                            "the line is longer than {} characters once its macros are \
                             replaced",
                            macros::MAX_EXPANDED
                        ),
                    );
                    chars.clear();
                }
            }
        }
        let elements = music::parse_line(&chars, end, self.joined, continues, self.st, self.sink);
        self.joined = continues;
        MusicLine {
            span: line.span,
            elements,
            continues,
        }
    }
}

/// The letters whose `X:` look in a tune body is music code (§3: the body allows no field
/// letter `A-G`, `X-Z`, `a-g`, or `x-z`, which would be taken for notes, rests, and spacers).
fn is_note_letter(letter: char) -> bool {
    matches!(letter, 'A'..='G' | 'X'..='Z' | 'a'..='g' | 'x'..='z')
}

/// A header block: the file header, or deprecated defaults between tunes.
fn header(lines: &[Line<'_>], st: &mut State, sink: &mut Sink<'_>) -> Vec<HeaderLine> {
    let mut reader = Reader {
        lines,
        taken: vec![false; lines.len()],
        joined: false,
        st,
        sink,
    };
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if reader.taken[i] || reader.sink.full() {
            continue;
        }
        match line.kind {
            Kind::Field(letter) => {
                out.extend(
                    reader
                        .field(i, letter, Place::FileHeader)
                        .map(HeaderLine::Field),
                );
            }
            Kind::Directive => {
                out.extend(
                    reader
                        .directive(i, Place::FileHeader)
                        .map(HeaderLine::Directive),
                );
            }
            Kind::Continuation => stray_continuation(line, reader.sink),
            Kind::Other => reader.sink.error(
                line.span,
                "2.2.2",
                "file header",
                "a file header holds information fields and stylesheet directives only",
            ),
        }
    }
    out
}

fn stray_continuation(line: &Line<'_>, sink: &mut Sink<'_>) {
    sink.error(
        line.span,
        "3.3",
        "field continuation",
        "`+:` continues the field above it, and there is none",
    );
}

/// One tune (§2.2.1): the header up to its `K:`, then the body.
fn tune(lines: &[Line<'_>], st: &mut State, sink: &mut Sink<'_>) -> Tune {
    let span = Span {
        start: lines[0].span.start,
        end: lines[lines.len() - 1].span.end,
    };
    let mut reader = Reader {
        lines,
        taken: vec![false; lines.len()],
        joined: false,
        st,
        sink,
    };
    let mut header = Vec::new();
    let mut body = Vec::new();
    let mut place = Place::TuneHeader;
    // What the header has so far, for the order rules: how many fields, an `X:`, a `K:`.
    let (mut fields, mut has_x, mut has_k) = (0usize, false, false);
    for (i, line) in lines.iter().enumerate() {
        if reader.taken[i] || reader.sink.full() {
            continue;
        }
        let in_header = place == Place::TuneHeader;
        let item = match line.kind {
            Kind::Directive => reader.directive(i, place).map(Item::Directive),
            Kind::Continuation => {
                stray_continuation(line, reader.sink);
                None
            }
            Kind::Field(letter) if place == Place::TuneHeader => {
                // §2.2.1: X first, T second, K last. §3.1.1: one X.
                if letter == 'X' && has_x {
                    reader.sink.error(
                        line.span,
                        "3.1.1",
                        "X: field",
                        "a second `X:` in one tune: a new tune starts after an empty line",
                    );
                } else if letter == 'X' && fields > 0 {
                    reader.sink.error(
                        line.span,
                        "3.1.1",
                        "X: field",
                        "`X:` is the first field of a tune",
                    );
                } else if fields == 1 && has_x && letter != 'T' {
                    let message =
                        format!("a `T:` field must follow `X:` directly, and this is `{letter}:`");
                    if reader.st.loose() {
                        reader.sink.warning(
                            line.span,
                            "3.1.2",
                            "T: field",
                            format!("{message}: read loosely, the tune is read all the same"),
                        );
                    } else {
                        reader.sink.error(line.span, "3.1.2", "T: field", message);
                    }
                }
                fields += 1;
                has_x |= letter == 'X';
                let field = reader.field(i, letter, place);
                if letter == 'K' {
                    has_k = true;
                    place = Place::Body;
                }
                field.map(Item::Field)
            }
            Kind::Field('X') if line.content[2..].trim().bytes().all(|b| b.is_ascii_digit()) => {
                reader.sink.error(
                    line.span,
                    "2.2.1",
                    "X: field",
                    "`X:` inside a tune body: a new tune starts after an empty line",
                );
                None
            }
            Kind::Field(letter) if !is_note_letter(letter) => {
                reader.field(i, letter, place).map(Item::Field)
            }
            Kind::Field(_) | Kind::Other if place == Place::Body => {
                Some(Item::Music(reader.music(i)))
            }
            Kind::Field(_) | Kind::Other => {
                reader.sink.error(
                    line.span,
                    "2.2.1",
                    "tune header",
                    "music code before the `K:` field: the tune header ends with `K:`",
                );
                // Read on as the body, so the page's other errors are found too.
                place = Place::Body;
                Some(Item::Music(reader.music(i)))
            }
        };
        match item {
            None => {}
            Some(Item::Field(field)) if in_header => header.push(HeaderLine::Field(field)),
            Some(Item::Directive(directive)) if in_header => {
                header.push(HeaderLine::Directive(directive));
            }
            Some(Item::Field(field)) => body.push(BodyLine::Field(field)),
            Some(Item::Directive(directive)) => body.push(BodyLine::Directive(directive)),
            Some(Item::Music(music)) => body.push(BodyLine::Music(music)),
        }
    }
    if !has_k && !reader.sink.full() {
        reader.sink.error(
            lines[0].span,
            "3.1.14",
            "K: field",
            "the tune has no `K:` field: every tune has one, and it ends the header",
        );
    }
    Tune {
        span,
        header,
        body,
        reading: reader.st.reading,
    }
}

/// The whole file. `lines` are its physical lines; errors and warnings go to the sink.
pub(crate) fn parse(lines: &[RawLine<'_>], sink: &mut Sink<'_>) -> AbcFile {
    let mut file = AbcFile::default();
    let first = lines.first().map_or("", |line| trim_end(line.text));
    let (reading, skip) = match identification(first) {
        Ok((reading, version_line)) => (reading, usize::from(version_line)),
        Err(message) => {
            let end = lines.first().map_or(0, RawLine::end);
            let start = lines.first().map_or(0, |line| line.start);
            sink.error(Span { start, end }, "2.1", "file identification", message);
            return file;
        }
    };
    file.reading = reading;
    let lines = &lines[skip..];
    let blocks = blocks(lines, sink);
    let mut defaults = State::default();
    defaults.reading = reading;
    // The tunes without an `X:` (§10.5.1), and the reference numbers used (§3.1.1).
    let mut unnumbered = Vec::new();
    let mut numbers = alloc::collections::BTreeSet::new();
    let mut tunes = 0;
    for (index, block) in blocks.iter().enumerate() {
        if sink.full() {
            break;
        }
        let span = Span {
            start: block[0].span.start,
            end: block[block.len() - 1].span.end,
        };
        let first_plain = block.iter().find(|line| line.kind != Kind::Directive);
        let starts_with_field = first_plain.is_some_and(|line| matches!(line.kind, Kind::Field(_)));
        let has = |letter| block.iter().any(|line| line.kind == Kind::Field(letter));
        let numbered = first_plain.is_some_and(|line| line.kind == Kind::Field('X'));
        // §2.2.2: the file header comes straight after the version line (or at the top of
        // a file that has none).
        let directly_under = index == 0 && comments_only(lines, span.start);
        // §3.1.17: an `I:` directive and its `%%` form are interchangeable, so
        // a block of directives sets defaults as the same block of `I:` fields does. Only
        // typeset text (§2.2.3) is free text with no prose around it.
        let sets_defaults =
            first_plain.is_none() && block.iter().any(|line| !is_typeset_text(line));
        if numbered || (starts_with_field && has('K')) {
            let mut st = defaults.clone();
            let tune = tune(block, &mut st, sink);
            tunes += 1;
            if !numbered {
                unnumbered.push(span);
            }
            let number = tune.header.iter().find_map(|line| match line {
                HeaderLine::Field(Field {
                    value: FieldValue::Reference(Some(n)),
                    ..
                }) => Some(*n),
                _ => None,
            });
            if let Some(n) = number
                && !numbers.insert(n)
            {
                sink.error(
                    block[0].span,
                    "3.1.1",
                    "X: field",
                    format!("a second tune with the reference number {n}"),
                );
            }
            file.sections.push(Section::Tune(tune));
        } else if starts_with_field || (first_plain.is_none() && (directly_under || sets_defaults))
        {
            let header = header(block, &mut defaults, sink);
            if directly_under {
                file.header = header;
            } else {
                let what = if starts_with_field {
                    "fields"
                } else {
                    "directives"
                };
                sink.warning(
                    span,
                    "10.5.2",
                    "file header",
                    format!(
                        "{what} between tunes that set defaults for the tunes after them are \
                         deprecated: the file header stands directly under the first line"
                    ),
                );
                file.sections.push(Section::Defaults {
                    span,
                    lines: header,
                });
            }
        } else {
            file.sections.push(free_text(block, span, &defaults, sink));
        }
    }
    if tunes > 1 {
        for span in unnumbered {
            sink.error(
                span,
                "10.5.1",
                "tune header",
                "a tune must start with an `X:` field (only a file's single tune may leave \
                 it out, and that is deprecated)",
            );
        }
    } else if let Some(span) = unnumbered.first() {
        sink.warning(
            *span,
            "10.5.1",
            "tune header",
            "a tune without an `X:` field is deprecated: start it with `X:1`",
        );
    }
    file
}

/// Whether every line before the offset is a comment (so the block at the offset stands
/// directly under the version line). `lines` start after the version line.
fn comments_only(lines: &[RawLine<'_>], offset: u32) -> bool {
    lines
        .iter()
        .take_while(|line| line.start < offset)
        .all(|line| {
            let (content, had_comment) = strip_comment(line.text);
            had_comment && trim_end(content).is_empty() && !line.text.starts_with("%%")
        })
}

/// Whether a directive line is typeset text (§11.4.5: `%%text`, `%%center`, `%%begintext`).
fn is_typeset_text(line: &Line<'_>) -> bool {
    let name = line.content.split([' ', '\t']).next().unwrap_or("");
    line.kind == Kind::Directive && (line.block.is_some() || matches!(name, "text" | "center"))
}

/// The directives that change how the tunes after them are read or sound. In free text they
/// would set nothing (only a file header or a block of directives does), so there they are
/// errors and not settings silently lost.
const SETTING_DIRECTIVES: &[&str] = &[
    "continueall",
    "decoration",
    "linebreak",
    "propagate-accidentals",
];

/// Free text and typeset text (§2.2.3): prose is not kept, directives are, and a field is an
/// error (free text may hold anything but information fields).
fn free_text(lines: &[Line<'_>], span: Span, defaults: &State, sink: &mut Sink<'_>) -> Section {
    // A directive here sets nothing for the tunes: only a file header does (§2.2.2).
    let mut st = defaults.clone();
    let mut reader = Reader {
        lines,
        taken: vec![false; lines.len()],
        joined: false,
        st: &mut st,
        sink,
    };
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let name = line.content.split([' ', '\t']).next().unwrap_or("");
        match line.kind {
            Kind::Directive if SETTING_DIRECTIVES.contains(&name) => reader.sink.error(
                line.span,
                "2.2.3",
                "free text",
                format!(
                    "`%%{name}` in free text sets nothing for the tunes: write it in the file \
                     header or in a tune's header"
                ),
            ),
            Kind::Directive => out.extend(
                reader
                    .directive(i, Place::FileHeader)
                    .map(TextLine::Directive),
            ),
            Kind::Field(_) | Kind::Continuation => reader.sink.error(
                line.span,
                "2.2.3",
                "free text",
                "an information field in free text: a tune starts with `X:` after an empty \
                 line, and free text holds no fields",
            ),
            Kind::Other => out.push(TextLine::Text(line.content.to_string())),
        }
    }
    Section::FreeText { span, lines: out }
}
