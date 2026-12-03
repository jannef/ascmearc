// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Messages and phrases rendered in any language.
//!
//! A program says a [`Msg`]: a template id and typed arguments by role, where a thing or a
//! creature is a [`Phrase`] (a head word, its modifiers, a count, an owner) and not yet a string.
//! It keeps the message as it is (in a log, a save) and renders it later: a [`Language`] renders
//! it from its template files with its [`Morphology`] (`en`, `fi`, or the data-declared
//! `generic`), its [`Lexicon`] of words, and its [`Register`]s (dialects of function words),
//! falling back along a chain of languages and then to the message id. Rendering is total: a
//! string for every message, no panic on anything a translator writes, and no state of the
//! program's, so wording can never feed back into it.
//!
//! The crate is plain Rust: no I/O (the files come as `&str`), no features. Ascmearc's game
//! layer (its message log, its line ids, its data files' layout) is the game's own.

pub mod lang;
pub mod lexicon;
pub mod message;
pub mod morphology;
pub mod phrase;
pub mod register;
pub mod render;
pub mod template;

#[cfg(test)]
mod nested_tests;
#[cfg(test)]
mod proptests;

pub use lang::{LangError, LangFile};
pub use lexicon::{Layered, LexWord, Lexicon, MapLexicon, NoLexicon};
pub use message::{Arg, MessageId, Msg, Role};
pub use morphology::{Conj, FormError, Morphology, ParseError, en, fi, generic};
pub use phrase::{Gender, Modifier, Note, Person, Phrase, Word};
pub use register::{Register, Registers};
pub use render::{Keys, LABEL_FORM, Language, RenderError, render_chain, written_key};
pub use template::{Line, Segment, Template, Templates};
