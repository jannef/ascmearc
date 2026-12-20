//! ABC 2.1 text to a syntax tree: the first stage of text → syntax tree → timeline → score.
//!
//! The reference is *The abc music standard 2.1* (Chris Walshaw, December 2011),
//! <https://abcnotation.com/wiki/abc:standard:v2.1>; every "§" in this module without another
//! name is a section of it. A file that says `%abc-2.1` on its first line is read
//! **strictly** (§12.3); one with no version line, `%abc` alone, or a version of 2.0 or less
//! is read **loosely** (§2.1, §12.2), and so is a tune whose `I:abc-version` is under 2.1
//! ([`ast::Reading`]). The loose reading relaxes a short list of rules, each to a warning
//! (the bars that do not add up, the ties that cannot be joined, `!` as an old line-break,
//! `+name+` decorations, the title's place in the header), and reads everything else as
//! strictly.
//!
//! Each construct of the standard gets one of three answers:
//!
//! - it is read into the tree, to be played or ignored by the stages after this one;
//! - it is **deprecated** (§10): the standard requires a strict reader to accept it and asks
//!   for a warning, so it is read, with a [`Diagnostic`] in [`Parsed::warnings`];
//! - it is an error, with its line, its column, the construct, and the section: what the
//!   standard does not define, what it calls obsolete or disallowed, and what would change
//!   the sound in a way the pipeline does not play yet (`I:abc-include`, the `!D.C.!`
//!   family, a `%%MIDI` line other than the two §11.2 defines).
//!
//! The parser never panics and never loops: it is a scanner over lines with no recursion on
//! the input, every nesting it builds is bounded, and after an error in a line of music it
//! goes on from the next bar line, up to [`MAX_ERRORS`] errors.

pub mod ast;
pub(crate) mod decoration;
mod directive;
mod dump;
mod field;
mod file;
mod macros;
mod music;
// Test code: the round-trip properties and the fuzz target (`cargo fuzz` sets `fuzzing`).
#[cfg(any(test, fuzzing))]
mod print;
mod props;
mod source;
mod state;

#[cfg(test)]
pub(crate) mod corpus_tests;
#[cfg(test)]
pub(crate) mod generate;
#[cfg(test)]
mod loose_tests;
#[cfg(test)]
mod proptests;
#[cfg(test)]
mod tests;

pub use ast::AbcFile;
pub use decoration::is_standard as is_standard_decoration;
pub use dump::dump;
#[cfg(any(test, fuzzing))]
pub use print::print;

use crate::diagnostic::{Diagnostic, Diagnostics, Severity};
use alloc::string::String;
use alloc::vec::Vec;
use ast::Span;
use source::{RawLine, Sink, split_lines};

/// How many errors (and how many warnings) one parse reports: a transcriber fixes
/// a page at a time.
pub const MAX_ERRORS: usize = 20;

/// A file that parsed: its tree, and what the parser warns about (deprecated syntax, a
/// field the standard does not define).
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    /// The syntax tree.
    pub file: AbcFile,
    /// The warnings: deprecated forms, the loose reading's
    /// relaxations, and fields the standard does not define.
    pub warnings: Vec<Diagnostic>,
}

/// The physical lines of a file, the first without its byte order mark (§2.1: a byte order
/// mark at the very start of a file is to be ignored).
fn lines_of(text: &str) -> Vec<RawLine<'_>> {
    const BOM: char = '\u{feff}';
    let mut lines = split_lines(text);
    if let Some(first) = lines.first_mut()
        && let Some(rest) = first.text.strip_prefix(BOM)
    {
        *first = RawLine {
            text: rest,
            start: BOM.len_utf8() as u32,
        };
    }
    lines
}

/// A diagnostic at a place in `text`, with its line and column: for the stages after the
/// parser, which work on the tree and know only spans.
pub(crate) fn diagnostic(
    text: &str,
    severity: Severity,
    span: Span,
    section: &'static str,
    construct: &'static str,
    message: String,
) -> Diagnostic {
    let lines = lines_of(text);
    let mut sink = Sink::new(text, &lines);
    sink.error(span, section, construct, message);
    let mut d = sink.errors.remove(0);
    d.severity = severity;
    d
}

/// Parses the text of an `.abc` file: its tree and warnings, or every error found (up to
/// [`MAX_ERRORS`]), each with its line, column, construct, and section of the standard.
///
/// ```
/// use ascmearc_score::abc::{ast::Section, parse};
///
/// let abc = "X:1\nT:Speed the plough\nM:4/4\nL:1/8\nK:G\nGABc dedB|dedB dedB|\n";
/// let parsed = parse(abc)?;
/// let tunes = parsed.file.sections.iter().filter(|s| matches!(s, Section::Tune(_)));
/// assert_eq!(tunes.count(), 1);
/// assert!(parsed.warnings.is_empty());
///
/// // A file whose first line says 2.1 is read strictly: a tune with no title is refused.
/// let untitled = "%abc-2.1\nX:1\nK:C\nCDEF|\n";
/// let errors = parse(untitled).unwrap_err();
/// let first = errors.first();
/// assert_eq!((first.line(), first.column()), (3, 1));
/// assert_eq!(first.section(), Some("3.1.2"));
/// // "3:1: T: field: a `T:` field must follow `X:` directly, and this is `K:` (ABC 2.1 §3.1.2)"
/// println!("{first}");
///
/// // With no version line the same tune is read loosely, and plays.
/// assert!(parse("X:1\nK:C\nCDEF|\n").is_ok());
/// # Ok::<(), ascmearc_score::Diagnostics>(())
/// ```
pub fn parse(text: &str) -> Result<Parsed, Diagnostics> {
    let lines = lines_of(text);
    let mut sink = Sink::new(text, &lines);
    let file = if u32::try_from(text.len()).is_ok() {
        file::parse(&lines, &mut sink)
    } else {
        // Spans are 32-bit offsets.
        sink.error(
            Span::default(),
            "2.1",
            "file",
            "the file is larger than 4 GiB",
        );
        AbcFile::default()
    };
    if sink.errors.is_empty() {
        Ok(Parsed {
            file,
            warnings: sink.warnings,
        })
    } else {
        Err(Diagnostics {
            truncated: sink.full(),
            errors: sink.errors,
            warnings: sink.warnings,
        })
    }
}

/// Parses the bytes of an `.abc` file, which must be UTF-8 (§3.1.17: the default charset, and
/// the only one read here).
pub fn parse_bytes(bytes: &[u8]) -> Result<Parsed, Diagnostics> {
    match core::str::from_utf8(bytes) {
        Ok(text) => parse(text),
        Err(error) => {
            // The valid part says which line and column the first bad byte is at.
            let valid = core::str::from_utf8(&bytes[..error.valid_up_to()]).unwrap_or("");
            let lines = lines_of(valid);
            let mut sink = Sink::new(valid, &lines);
            let at = valid.len().min(u32::MAX as usize) as u32;
            sink.error(
                Span { start: at, end: at },
                "3.1.17",
                "file",
                "the file is not UTF-8 here: save it as UTF-8",
            );
            Err(Diagnostics {
                errors: sink.errors,
                warnings: Vec::new(),
                truncated: false,
            })
        }
    }
}
