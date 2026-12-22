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
//! The crate is plain Rust with no I/O: the files come as `&str`.
//!
//! # Quick start
//!
//! A message in English and Finnish, the languages and their words built in code (the README
//! reads them from TOML files instead):
//!
//! ```
//! use ascmearc_lang::{
//!     LangFile, Language, LexWord, Line, MapLexicon, MessageId, Morphologies, Msg, Phrase,
//!     Template, written_key,
//! };
//!
//! // The words, by id, in each language: a Finnish word carries its inflection class.
//! let english_words = MapLexicon::default()
//!     .with("sword", LexWord::new("long sword"))
//!     .with("troll", LexWord::new("troll"));
//! let finnish_words = MapLexicon::default()
//!     .with("sword", LexWord::new("pitkä|miekka/9*A"))
//!     .with("troll", LexWord::new("peikko/1*A"));
//!
//! // Two languages, each with the template of one message.
//! let modules = Morphologies::default();
//! let mut english = Language::from_file(&LangFile::new("English", "en", "en"), &modules).unwrap();
//! english.define("loot.take", Template::Line(Line::parse("{who:The} take{who:s} {what:counted}.")));
//! let mut finnish = Language::from_file(&LangFile::new("suomi", "fi", "fi"), &modules).unwrap();
//! finnish.define("loot.take", Template::Line(Line::parse("{who:Nom} ottaa {what:counted_acc}.")));
//!
//! // The message: an id and its arguments by role; no words chosen yet.
//! let msg = Msg::new(MessageId::new("loot.take"))
//!     .role("who", Phrase::id("troll"))
//!     .role("what", Phrase::id("sword").count(3));
//!
//! // `written_key` writes a `{key:…}` placeholder as it is: this program binds no keys.
//! assert_eq!(english.render(&msg, &english_words, &written_key), "The troll takes 3 long swords.");
//! assert_eq!(finnish.render(&msg, &finnish_words, &written_key), "Peikko ottaa kolme pitkämiekkaa.");
//! ```
//!
//! Where to read on: the template syntax and the template files in [`template`]; the forms of
//! English in [`en`], of Finnish in [`fi`], and of a language declared in its `lang.toml` in
//! [`generic`]; the `lang.toml` keys in [`LangFile`]; the plural rules in [`plural`]; dialects in
//! [`register`]. Finnish words alone, without messages, are the `ascmearc-fi` crate's.
//!
//! # Features
//!
//! All three are on by default.
//!
//! - `std`: the standard library; without it the crate is `#![no_std]` and needs only `alloc`.
//! - `serde`: the serde derives. [`Phrase`], [`Arg`], [`MessageId`], and [`Role`] serialize and
//!   deserialize (a program keeps its messages in its saves); [`LangFile`], [`GenericSpec`],
//!   [`PluralRules`] (from a table of category to condition), and [`Template`] deserialize from
//!   any format serde reads.
//! - `toml` (with `serde`): the readers of the TOML files: `lang::parse`, `Templates::parse`,
//!   `MapLexicon::parse`, `en::Plurals::add`, `Language::from_toml`, `Language::add_templates`,
//!   and `Language::add_lexicon`.
//!
//! Without `serde` and `toml` the crate is the message model, the morphologies, and the renderer
//! alone (and `ascmearc-fi`, its one dependency): a program builds its languages in code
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

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(missing_docs)]

#[macro_use]
extern crate alloc;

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

/// The README's quick start, compiled and run as a doctest.
#[cfg(all(doctest, feature = "toml"))]
#[doc = include_str!("../README.md")]
struct ReadmeQuickStart;

pub use lang::{LangError, LangFile};
pub use lexicon::{FiWord, Layered, LexWord, Lexicon, MapLexicon, NoLexicon};
pub use message::{Arg, MessageId, Msg, Role};
pub use morphology::generic::GenericSpec;
pub use morphology::{
    Conj, FormError, Morphologies, Morphology, ParseError, en, fi, generic, has_missing_word,
};
pub use phrase::{Gender, Modifier, Note, Person, Phrase, Word};
pub use plural::{Category, PluralRuleError, PluralRules};
pub use register::{Register, Registers};
pub use render::{
    FLAVOUR_ROLE, KEY_ROLE, Keys, LABEL_FORM, Language, RenderError, render_chain, written_key,
};
pub use template::{Line, Segment, Template, Templates};
