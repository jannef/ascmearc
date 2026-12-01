//! What the parser says about a file: errors and warnings, each with its place.

use std::fmt;

use super::ast::Span;

/// How many errors (and how many warnings) one parse reports (design §4.5): a transcriber fixes
/// a page at a time.
pub const MAX_ERRORS: usize = 20;

/// An error or a warning: where, about which construct, and what to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// The place in the source, in bytes.
    pub span: Span,
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1, in characters (not bytes).
    pub column: u32,
    /// The section of the ABC 2.1 standard that rules on it, as `"4.13"`.
    pub section: &'static str,
    /// The construct: `"tuplet"`, `"K: field"`.
    pub construct: &'static str,
    pub message: String,
    /// The target of the macro whose replacement holds the fault (§9). The place is the
    /// macro's use.
    pub in_macro: Option<String>,
}

impl fmt::Display for Diagnostic {
    /// `12:7: tuplet: ... (ABC 2.1 §4.13)`. The caller writes the file's name before it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            self.line, self.column, self.construct, self.message
        )?;
        if let Some(target) = &self.in_macro {
            write!(f, ", in the replacement of the macro `{target}`")?;
        }
        write!(f, " (ABC 2.1 §{})", self.section)
    }
}

/// A file that is not ABC 2.1: its errors in the order found, at least one and at most
/// [`MAX_ERRORS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseErrors {
    pub errors: Vec<Diagnostic>,
    /// The warnings found before the parser stopped.
    pub warnings: Vec<Diagnostic>,
    /// The parser stopped at [`MAX_ERRORS`]: the rest of the file was not read, and may hold
    /// more.
    pub truncated: bool,
}

impl fmt::Display for ParseErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, error) in self.errors.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "{error}")?;
        }
        if self.truncated {
            write!(
                f,
                "\n(the parser stopped at {MAX_ERRORS} errors: there may be more)"
            )?;
        }
        Ok(())
    }
}

impl std::error::Error for ParseErrors {}
