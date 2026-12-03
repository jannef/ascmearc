//! What every stage says about its input: one [`Diagnostic`] for an error or a warning, in the
//! score's ABC text, a performance file, or the defaults, with its place, and [`Diagnostics`],
//! the list a stage refuses its input with. The parser ([`crate::abc::parse`]), the expander
//! ([`crate::expand::expand`]), and the compile ([`crate::perform::compile_piece`]) all speak in
//! them, so a caller handles one error type whichever stage stopped.

use core::fmt;

use crate::abc::MAX_ERRORS;
use crate::abc::ast::Span;
use alloc::string::String;
use alloc::vec::Vec;

/// Which text a [`Diagnostic`] is about.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    /// The score's ABC text.
    Score,
    /// The piece's performance file.
    Performance,
    /// The defaults every performance starts from.
    Defaults,
}

/// Whether a [`Diagnostic`] refuses its input or only warns about it.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Severity {
    /// The input is refused.
    Error,
    /// The input is read and played: a deprecated form (ABC 2.1 §10), or a rule a loosely read
    /// file relaxes.
    Warning,
}

/// An error or a warning: in which text, where, about which construct, and what to do. Its
/// [`Display`](fmt::Display) is `12:7: tuplet: ... (ABC 2.1 §4.13)` for the score and
/// `3:1: ...` for the other texts; the caller writes the file's name before it.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub(crate) origin: Origin,
    pub(crate) severity: Severity,
    pub(crate) span: Span,
    pub(crate) line: u32,
    pub(crate) column: u32,
    pub(crate) section: &'static str,
    pub(crate) construct: &'static str,
    pub(crate) message: String,
    pub(crate) in_macro: Option<String>,
}

impl Diagnostic {
    /// Which text it is about.
    pub fn origin(&self) -> Origin {
        self.origin
    }

    /// Whether it refuses its input or only warns.
    pub fn severity(&self) -> Severity {
        self.severity
    }

    /// The place in its text, in bytes. A diagnostic of the compile's is placed at a point
    /// (`start == end`).
    pub fn span(&self) -> Span {
        self.span
    }

    /// The line, from 1.
    pub fn line(&self) -> u32 {
        self.line
    }

    /// The column, from 1, in characters (not bytes).
    pub fn column(&self) -> u32 {
        self.column
    }

    /// The section of the ABC 2.1 standard that rules on it, as `"4.13"`: the score's
    /// diagnostics have one, the performance's and the defaults' none.
    pub fn section(&self) -> Option<&'static str> {
        (!self.section.is_empty()).then_some(self.section)
    }

    /// The construct of the score it is about: `"tuplet"`, `"K: field"`. As
    /// [`section`](Diagnostic::section).
    pub fn construct(&self) -> Option<&'static str> {
        (!self.construct.is_empty()).then_some(self.construct)
    }

    /// What is wrong, and what to do.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The target of the macro whose replacement holds the fault (ABC 2.1 §9). The place is
    /// the macro's use.
    pub fn in_macro(&self) -> Option<&str> {
        self.in_macro.as_deref()
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: ", self.line, self.column)?;
        if self.origin != Origin::Score {
            return f.write_str(&self.message);
        }
        write!(f, "{}: {}", self.construct, self.message)?;
        if let Some(target) = &self.in_macro {
            write!(f, ", in the replacement of the macro `{target}`")?;
        }
        write!(f, " (ABC 2.1 §{})", self.section)
    }
}

impl core::error::Error for Diagnostic {}

/// Input a stage refused: its errors in the order found, at least one and (from the parser) at
/// most [`MAX_ERRORS`], and the warnings found before it stopped.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostics {
    pub(crate) errors: Vec<Diagnostic>,
    pub(crate) warnings: Vec<Diagnostic>,
    pub(crate) truncated: bool,
}

impl Diagnostics {
    /// The one error of a stage that stops at its first.
    pub(crate) fn one(error: Diagnostic) -> Diagnostics {
        Diagnostics {
            errors: vec![error],
            warnings: Vec::new(),
            truncated: false,
        }
    }

    /// At least one.
    pub fn errors(&self) -> &[Diagnostic] {
        &self.errors
    }

    /// The first error: the one to show when there is room for one.
    pub fn first(&self) -> &Diagnostic {
        &self.errors[0]
    }

    /// The warnings found before the stage stopped.
    pub fn warnings(&self) -> &[Diagnostic] {
        &self.warnings
    }

    /// The parser stopped at [`MAX_ERRORS`]: the rest of the file was not read, and may hold
    /// more.
    pub fn truncated(&self) -> bool {
        self.truncated
    }

    /// The errors themselves, in the order found.
    pub fn into_errors(self) -> Vec<Diagnostic> {
        self.errors
    }
}

impl fmt::Display for Diagnostics {
    /// The errors, a line each.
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

impl core::error::Error for Diagnostics {}
