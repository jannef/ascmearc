// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Finnish nominal inflection: nouns and adjectives by their Kotus class, with consonant
//! gradation, vowel harmony, and the plural stems, into the fourteen cases, singular and plural,
//! with or without a possessive suffix.
//!
//! A word is written with its class from Kotus's *Nykysuomen sanalista* (1–49, the numbering
//! every Finnish dictionary uses) and, where it gradates, the gradation letter (A–M):
//! `miekka/9*A`. A `|` joins the parts of a compound, of which the last inflects
//! (`pitkä|miekka/9*A`); several words agree (`pitkä/10 miekka/9*A`). The forms are computed when
//! asked, from small tables: no dictionary, no data files, no dependencies, and no I/O.
//!
//! ```
//! use ascmearc_fi::{Case, Number, Possessive, Word, numeral};
//!
//! let sword = Word::parse("pitkä/10 miekka/9*A").unwrap();
//! assert_eq!(
//!     sword.inflect(Case::Adessive, Number::Singular, None).as_deref(),
//!     Some("pitkällä miekalla")
//! );
//! assert_eq!(
//!     sword.inflect(Case::Genitive, Number::Plural, Some(Possessive::Third)).as_deref(),
//!     Some("pitkien miekkojensa")
//! );
//! // A foreign name with no class takes the endings by its last letter.
//! let name = Word::name("Bran");
//! assert_eq!(name.inflect(Case::Illative, Number::Singular, None).as_deref(), Some("Braniin"));
//! assert_eq!(numeral(3, Case::Illative).as_deref(), Some("kolmeen"));
//! // A word that does not fit its class is refused with the reason.
//! let refused = Word::parse("karhu/9").unwrap_err();
//! assert_eq!(refused.to_string(), "class 9 (kala) takes a word ending in a or ä");
//! ```
//!
//! Not inflected: classes 31 (`kaksi`), 36 (`sisin`), 37 (`vasen`), 45 (`kahdeksas`), 46
//! (`tuhat`), which [`Word::parse`] refuses as "not implemented"; Kotus's compound types 50 and 51
//! are no class here, as a compound is written with `|` or as agreeing words. Where Kotus allows
//! several plurals (classes 2, 4, 6, 11, 13, 14) one of them is given. The module judges a word's
//! shape, not its meaning: a word that fits its class inflects by it. So `aika` and `poika`, which
//! Kotus lists under D, are written with L (`aika/9*L`: `ajan`), as `taika/9*D` is `taian`. Nothing
//! here panics on any input.

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(missing_docs)]

#[macro_use]
extern crate alloc;

mod case;
mod classes;
mod inflect;
mod numeral;
mod word;

#[cfg(test)]
mod tests;

/// The README's quick start, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeQuickStart;

pub use case::{Case, Number, Possessive};
pub use inflect::Harmony;
pub use numeral::{numeral, ordinal, plural_numeral};
pub use word::{ParseError, Word};
