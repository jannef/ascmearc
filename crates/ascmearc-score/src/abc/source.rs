//! The text under the parser: physical lines, characters that remember where they were written,
//! a cursor over them, and the diagnostics' sink.

use super::MAX_ERRORS;
use super::ast::Span;
use crate::diagnostic::{Diagnostic, Origin, Severity};
use alloc::string::String;
use alloc::vec::Vec;

/// A character of a logical line and the source text it stands for.
///
/// A logical line is not always a slice of the file: a field continued with `+:` (§3.3) is
/// several pieces, and a macro's replacement (§9) is text nobody wrote there. So each character
/// carries its own span; a replacement's characters all carry the span of the macro's use.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ch {
    pub c: char,
    pub at: u32,
    pub end: u32,
    /// Index of the macro whose replacement this is, or `NO_MACRO`.
    pub mac: u16,
}

pub(crate) const NO_MACRO: u16 = u16::MAX;

/// `text[start..]`'s characters, each with its place.
pub(crate) fn chars_of(text: &str, start: u32) -> Vec<Ch> {
    text.char_indices()
        .map(|(i, c)| Ch {
            c,
            at: start + i as u32,
            end: start + (i + c.len_utf8()) as u32,
            mac: NO_MACRO,
        })
        .collect()
}

/// The text of some characters.
pub(crate) fn text_of(chars: &[Ch]) -> String {
    chars.iter().map(|ch| ch.c).collect()
}

/// A cursor over a logical line.
pub(crate) struct Cursor<'a> {
    pub chars: &'a [Ch],
    pub pos: usize,
    /// Where the line ends in the source: the place of an "unexpected end" error.
    eol: u32,
}

impl<'a> Cursor<'a> {
    pub fn new(chars: &'a [Ch], eol: u32) -> Self {
        Cursor { chars, pos: 0, eol }
    }

    pub fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).map(|ch| ch.c)
    }

    pub fn peek_at(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.pos + ahead).map(|ch| ch.c)
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }

    pub fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    pub fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    pub fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t')) {
            self.pos += 1;
        }
    }

    /// The span of the characters from index `from` up to the cursor; at least the cursor's
    /// own place when there are none.
    pub fn span_from(&self, from: usize) -> Span {
        self.span_of(from, self.pos)
    }

    pub fn span_of(&self, from: usize, to: usize) -> Span {
        if from >= to || from >= self.chars.len() {
            let here = self.chars.get(from).map_or(self.eol, |ch| ch.at);
            return Span {
                start: here,
                end: here,
            };
        }
        let start = self.chars[from].at;
        let end = self.chars[to - 1].end.max(start);
        Span { start, end }
    }

    /// The span of the one character under the cursor (empty at the end of the line).
    pub fn here(&self) -> Span {
        self.span_of(self.pos, self.pos + 1)
    }

    /// The macro the character at `index` came out of.
    pub fn macro_at(&self, index: usize) -> u16 {
        self.chars.get(index).map_or(NO_MACRO, |ch| ch.mac)
    }

    /// A run of ASCII digits as a number: `Ok(None)` when there is no digit, `Err` with the
    /// run's span when it does not fit.
    pub fn number(&mut self) -> Result<Option<u32>, Span> {
        let from = self.pos;
        let mut value: Option<u32> = None;
        let mut overflow = false;
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            self.pos += 1;
            let next = value
                .unwrap_or(0)
                .checked_mul(10)
                .and_then(|v| v.checked_add(d));
            match next {
                Some(v) => value = Some(v),
                None => overflow = true,
            }
        }
        if overflow {
            Err(self.span_from(from))
        } else {
            Ok(value)
        }
    }

    /// The characters up to (not including) the first for which `stop` holds, or to the end.
    pub fn take_until(&mut self, stop: impl Fn(char) -> bool) -> &'a [Ch] {
        let from = self.pos;
        while self.peek().is_some_and(|c| !stop(c)) {
            self.pos += 1;
        }
        &self.chars[from..self.pos]
    }

    /// A quoted text's characters, from after its opening `"` up to (not including) the `"`
    /// that closes it, or to the end. A backslash takes the next character with it (§8.2: the
    /// umlaut is written `\"a`, and `\\` is a backslash), and the text is kept as written.
    pub fn take_text(&mut self) -> &'a [Ch] {
        let from = self.pos;
        while let Some(c) = self.peek() {
            if c == '"' {
                break;
            }
            self.pos += 1;
            if c == '\\' && !self.at_end() {
                self.pos += 1;
            }
        }
        &self.chars[from..self.pos]
    }

    /// Everything left.
    pub fn rest(&mut self) -> &'a [Ch] {
        let from = self.pos;
        self.pos = self.chars.len();
        &self.chars[from..]
    }
}

/// A physical line: its text without the line end, and where it starts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RawLine<'a> {
    pub text: &'a str,
    pub start: u32,
}

impl RawLine<'_> {
    pub fn end(&self) -> u32 {
        self.start + self.text.len() as u32
    }
}

/// The file cut at `LF`, `CR LF`, and `CR` (§8: all three end a line).
pub(crate) fn split_lines(text: &str) -> Vec<RawLine<'_>> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let step = match bytes[i] {
            b'\n' => 1,
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => 2,
            b'\r' => 1,
            _ => 0,
        };
        if step == 0 {
            i += 1;
            continue;
        }
        lines.push(RawLine {
            text: &text[start..i],
            start: start as u32,
        });
        i += step;
        start = i;
    }
    if start < bytes.len() {
        lines.push(RawLine {
            text: &text[start..],
            start: start as u32,
        });
    }
    lines
}

/// Where the diagnostics go, and what turns a span into a line and a column.
pub(crate) struct Sink<'a> {
    text: &'a str,
    line_starts: Vec<u32>,
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
    /// The first character outside ASCII, once looked for.
    non_ascii: Option<Option<Span>>,
}

impl<'a> Sink<'a> {
    pub fn new(text: &'a str, lines: &[RawLine<'_>]) -> Self {
        let mut line_starts: Vec<u32> = lines.iter().map(|l| l.start).collect();
        // A place after the last line end is on a line of its own, with nothing on it.
        if text.ends_with(['\n', '\r']) {
            line_starts.push(text.len().min(u32::MAX as usize) as u32);
        }
        Sink {
            text,
            line_starts,
            errors: Vec::new(),
            warnings: Vec::new(),
            non_ascii: None,
        }
    }

    /// The first character of the file that is not ASCII (a byte order mark at its start
    /// aside), for `I:abc-charset us-ascii`. Found once.
    pub fn first_non_ascii(&mut self) -> Option<Span> {
        let text = self.text;
        *self.non_ascii.get_or_insert_with(|| {
            text.char_indices()
                .find(|(i, c)| !c.is_ascii() && !(*i == 0 && *c == '\u{feff}'))
                .map(|(i, c)| Span {
                    start: i as u32,
                    end: (i + c.len_utf8()) as u32,
                })
        })
    }

    /// No more errors are taken: the parser stops.
    pub fn full(&self) -> bool {
        self.errors.len() >= MAX_ERRORS
    }

    pub fn error(
        &mut self,
        span: Span,
        section: &'static str,
        construct: &'static str,
        message: impl Into<String>,
    ) {
        self.error_in(span, None, section, construct, message);
    }

    /// An error at a place that may have come out of a macro's replacement.
    pub fn error_in(
        &mut self,
        span: Span,
        mac: Option<String>,
        section: &'static str,
        construct: &'static str,
        message: impl Into<String>,
    ) {
        if self.full() {
            return;
        }
        let diagnostic = self.diagnostic(
            Severity::Error,
            span,
            section,
            construct,
            message.into(),
            mac,
        );
        self.errors.push(diagnostic);
    }

    pub fn warning(
        &mut self,
        span: Span,
        section: &'static str,
        construct: &'static str,
        message: impl Into<String>,
    ) {
        // Warnings are bounded as errors are: a file of ten thousand deprecated lines says so
        // a page at a time.
        if self.warnings.len() < MAX_ERRORS {
            let diagnostic = self.diagnostic(
                Severity::Warning,
                span,
                section,
                construct,
                message.into(),
                None,
            );
            self.warnings.push(diagnostic);
        }
    }

    fn diagnostic(
        &self,
        severity: Severity,
        span: Span,
        section: &'static str,
        construct: &'static str,
        message: String,
        in_macro: Option<String>,
    ) -> Diagnostic {
        let (line, column) = self.line_column(span.start);
        Diagnostic {
            origin: Origin::Score,
            severity,
            span,
            line,
            column,
            section,
            construct,
            message,
            in_macro,
        }
    }

    /// Line and column of a byte offset, both from 1; the column counts characters.
    pub fn line_column(&self, offset: u32) -> (u32, u32) {
        let index = self
            .line_starts
            .partition_point(|start| *start <= offset)
            .saturating_sub(1);
        let start = self.line_starts.get(index).copied().unwrap_or(0);
        let upto = (offset as usize).min(self.text.len());
        let column = self
            .text
            .get(start as usize..upto)
            .map_or(0, |s| s.chars().count());
        (index as u32 + 1, column as u32 + 1)
    }
}
