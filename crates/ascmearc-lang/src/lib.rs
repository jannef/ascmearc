// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Messages and phrases rendered in any language.
//!
//! A program says a [`Msg`]: a template id and typed arguments by role, where a thing or a
//! creature is a [`Phrase`] (a head word, its modifiers, a count, an owner) and not yet a string.
//! It keeps the message as it is (in a log, a save) and renders it later: a [`Language`] renders
//! it from its template files with its [`Morphology`] (`en`, `fi`, the data-declared `generic`,
//! or a program's own, [`Morphologies`]), its [`Lexicon`] of words, and its [`Register`]s
//! (dialects of function words), falling back along a chain of languages and then to the message
//! id. Rendering is total: a string for every message, no panic on anything a translator writes,
//! and no state of the program's, so wording can never feed back into it.
//!
//! A template picks its wording by a feature of an argument (`by = "target.number"`, `by =
//! "actor.person"`); a count's `number` is its CLDR plural category (`zero`, `one`, `two`, `few`,
//! `many`, `other`) under the language's [`PluralRules`], which `lang.toml` writes in CLDR's own
//! rule syntax ([`plural`]), so a language with more than two plural forms says each.
//!
//! The crate is plain Rust with no I/O: the files come as `&str`. Ascmearc's game layer (its
//! message log, its line ids, its data files' layout) is the game's own.
//!
//! # Features
//!
//! Both are on by default.
//!
//! - `serde`: the serde derives. [`Phrase`], [`Arg`], [`MessageId`], and [`Role`] serialize and
//!   deserialize (a program keeps its messages in its saves); [`LangFile`], [`GenericSpec`],
//!   [`PluralRules`] (from a table of category to condition), and [`Template`] deserialize from
//!   any format serde reads.
//! - `toml` (with `serde`): the readers of the TOML files: [`lang::parse`], [`Templates::parse`],
//!   [`MapLexicon::parse`], [`en::Plurals::add`], [`Language::from_toml`],
//!   [`Language::add_templates`], and [`Language::add_lexicon`].
//!
//! Without them the crate is the message model, the morphologies, and the renderer alone (and
//! `ascmearc-fi`, its one dependency): a program builds its languages in code
//! ([`LangFile::new`], [`Language::from_file`], [`Language::define`], [`MapLexicon::insert`]) or
//! reads them in a format of its own.
//!
//! # Growing without a break
//!
//! The public structs a program reads but the crate builds or reads ([`Phrase`], [`LexWord`],
//! [`LangFile`], [`GenericSpec`]) and the enums that will gain a kind ([`Arg`], [`Word`],
//! [`Modifier`], [`Note`], [`Person`], [`Gender`], [`Segment`], [`Template`], and every error)
//! are `#[non_exhaustive]`: a program builds them with their constructors and matches them with
//! a wildcard arm. [`Category`] is CLDR's closed set of six and stays exhaustive. [`Morphology`]
//! and [`Lexicon`] are traits a program implements; nothing is sealed.

pub mod lang;
pub mod lexicon;
pub mod message;
pub mod morphology;
pub mod phrase;
pub mod plural;
pub mod register;
pub mod render;
pub mod template;

#[cfg(all(test, feature = "toml"))]
mod nested_tests;
#[cfg(all(test, feature = "toml"))]
mod proptests;

pub use lang::{LangError, LangFile};
pub use lexicon::{FiWord, Layered, LexWord, Lexicon, MapLexicon, NoLexicon};
pub use message::{Arg, MessageId, Msg, Role};
pub use morphology::generic::GenericSpec;
pub use morphology::{Conj, FormError, Morphologies, Morphology, ParseError, en, fi, generic};
pub use phrase::{Gender, Modifier, Note, Person, Phrase, Word};
pub use plural::{Category, PluralRuleError, PluralRules};
pub use register::{Register, Registers};
pub use render::{
    FLAVOUR_ROLE, KEY_ROLE, Keys, LABEL_FORM, Language, RenderError, render_chain, written_key,
};
pub use template::{Line, Segment, Template, Templates};
