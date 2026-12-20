# ascmearc-fi

Finnish nominal inflection: nouns and adjectives into the fourteen cases, singular and plural,
with or without a possessive suffix, computed from the word and its class. Consonant gradation,
vowel harmony, compounds, agreement between words, foreign names, and the numerals are handled.
No dependency, no dictionary, no data files, no I/O.

A word is written with its inflection class from Kotus's *Nykysuomen sanalista* (1–49, the
numbering Finnish dictionaries use) and, where it gradates, the gradation letter (A–M):
`miekka/9*A` is *miekka*, class 9 (*kala*), gradation A (kk : k). A dictionary such as
Kielitoimiston sanakirja or Wiktionary gives both.

## Quick start

```toml
[dependencies]
ascmearc-fi = { git = "https://github.com/jannef/ascmearc" }
```

```rust
use ascmearc_fi::{Case, Number, Possessive, Word, numeral};

// A word with its class and gradation letter.
let sword = Word::parse("miekka/9*A").unwrap();
assert_eq!(sword.inflect(Case::Inessive, Number::Singular, None).as_deref(), Some("miekassa"));
assert_eq!(sword.inflect(Case::Partitive, Number::Plural, None).as_deref(), Some("miekkoja"));

// A possessive suffix: "with your swords".
let yours = sword.inflect(Case::Adessive, Number::Plural, Some(Possessive::SecondSingular));
assert_eq!(yours.as_deref(), Some("miekoillasi"));

// Several words agree; `|` joins the parts of a compound, of which the last inflects.
let long = Word::parse("pitkä/10 miekka/9*A").unwrap();
assert_eq!(long.inflect(Case::Illative, Number::Singular, None).as_deref(), Some("pitkään miekkaan"));
let compound = Word::parse("pitkä|miekka/9*A").unwrap();
assert_eq!(compound.inflect(Case::Illative, Number::Singular, None).as_deref(), Some("pitkämiekkaan"));

// Every case of a word, in the order of the usual tables.
for case in Case::ALL {
    let form = sword.inflect(case, Number::Plural, None).unwrap();
    println!("{case:?}: {form}");
}

// A foreign name, which has no class: the endings by its last letter.
let name = Word::name("Bran");
assert_eq!(name.inflect(Case::Genitive, Number::Singular, None).as_deref(), Some("Branin"));

// The numerals 0–19 decline too.
assert_eq!(numeral(3, Case::Illative).as_deref(), Some("kolmeen"));

// A word that does not fit its class is refused, with the reason.
let refused = Word::parse("karhu/9").unwrap_err();
assert_eq!(refused.to_string(), "class 9 (kala) takes a word ending in a or ä");
```

The crate's documentation (`cargo doc -p ascmearc-fi --open`) has the rest: the entry syntax and
foreign names (`Word`), the cases and suffixes (`Case`, `Possessive`), the numerals, and what is
not inflected.

## What is not covered

Nominals only: no verbs. Classes 31 (*kaksi*), 36 (*sisin*), 37 (*vasen*), 45 (*kahdeksas*), 46
(*tuhat*) are refused as "not implemented"; Kotus's compound types 50 and 51 are no class here, as
a compound is written with `|` or as agreeing words. Where Kotus allows several plurals (classes 2,
4, 6, 11, 13, 14) one of them is given. The crate judges a word's shape, not its meaning: a word
that fits its class inflects by it.

## Provenance and license

A crate of [Ascmearc](https://github.com/jannef/ascmearc), a roguelike in Rust.

Copyright © 2026 Janne Lê Forsell.

Licensed under either of the Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
or the MIT License ([`LICENSE-MIT`](LICENSE-MIT)), at your option. Unlike most of Ascmearc,
which is under the GNU General Public License, this crate may be used under these permissive
terms on its own. Keep the license files and [`NOTICE`](NOTICE), the attribution notice the
Apache License asks redistributions to carry, with the crate.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this crate by you, as defined in the Apache License, Version 2.0, shall be dual licensed as above,
without any additional terms or conditions.

## Without the standard library

The default `std` feature is the standard library. Without it (`default-features = false`) the
crate is `#![no_std]` and needs only `alloc`, for an embedded target or WebAssembly without
`std`.

## Rust version

The oldest Rust this crate builds on is the `rust-version` in its `Cargo.toml` (1.85, edition
2024's first); its tests need Rust 1.88.

## Test data

`tests/oracle.toml`, the Finnish declension tables the tests compare against, is taken from the
English Wiktionary and is licensed under CC BY-SA 4.0
(<https://creativecommons.org/licenses/by-sa/4.0/>), not under this crate's licenses; each entry
names its page and revision. It is test data only: the crate's package leaves it out, with
`tests/oracle.rs`, the test that reads it (`exclude` in `Cargo.toml`).
