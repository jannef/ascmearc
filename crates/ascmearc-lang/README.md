# ascmearc-lang

Messages and phrases rendered in any language. A program says a message as a template id and
typed arguments, where a thing or a creature is a noun phrase (a word, its adjectives, a count,
an owner), not yet a string. Each language renders it later from its own template files: it puts
the phrase in the form the template asks for, inflects it (Finnish by its Kotus class, with
`ascmearc-fi`), and agrees the verb by the phrase's number, person, or gender. A message kept in
a log renders again in another language when the reader switches.

- Plain Rust with no I/O: every file arrives as a `&str`.
- Rendering is total: a string for every message, never a panic. A template that is missing or
  fails falls back to the next language of a chain, and past its end to the message id.
- English (`en`) and Finnish (`fi`) are modules; any other language declares its forms in its
  `lang.toml` (`generic`), or a program registers a module of its own.
- Plural categories by rules each language writes in CLDR's rule syntax.

## Quick start

```toml
[dependencies]
ascmearc-lang = { git = "https://github.com/jannef/ascmearc" }
```

A language is its `lang.toml`, its template files, and its lexicon of words. Here Finnish reads
all three, and English, built in code, is the fallback:

```rust
use ascmearc_lang::{
    Language, Line, MessageId, Morphologies, Msg, NoLexicon, Phrase, Template, render_chain,
    written_key,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load a language: its `lang.toml`, with the morphology module it names.
    let modules = Morphologies::default();
    let mut finnish = Language::from_toml(
        r#"
        name = "suomi"
        code = "fi"
        morphology = "fi"
        fallback = "en"
        "#,
        &modules,
    )?;

    // Define templates: a file of them, whose ids start with its prefix (`loot.take`). The verb
    // agrees with the number of `who`.
    finnish.add_templates(
        "loot",
        r#"
        [take]
        by = "who.number"
        one = "{who:Nom} ottaa {what:counted_acc}."
        other = "{who:Nom} ottavat {what:counted_acc}."
        "#,
    )?;

    // The language's words: each id is `<kind>:<key>`; a Finnish word carries its Kotus class
    // and gradation letter.
    finnish.add_lexicon("creature", r#"troll = "peikko/1*A""#)?;
    finnish.add_lexicon("item", r#"sword = "pitkä|miekka/9*A""#)?;

    // Render a message: a template id and its arguments by role.
    let take = |who: Phrase, what: Phrase| {
        Msg::new(MessageId::new("loot.take")).role("who", who).role("what", what)
    };
    let troll = Phrase::id("creature:troll");
    let swords = Phrase::id("item:sword").count(3);
    // The words are the language's own here, so the program gives no lexicon of its own;
    // `written_key` leaves a `{key:…}` placeholder as written, as this program binds no keys.
    let line = finnish.render(&take(troll.clone(), swords.clone()), &NoLexicon, &written_key);
    assert_eq!(line, "Peikko ottaa kolme pitkämiekkaa.");
    let line = finnish.render(&take(troll.count(2), swords), &NoLexicon, &written_key);
    assert_eq!(line, "Peikot ottavat kolme pitkämiekkaa.");

    // A message Finnish has no template for falls back to English.
    let mut english = Language::default();
    english.define("loot.none", Template::Line(Line::parse("Nothing here.")));
    let none = Msg::new(MessageId::new("loot.none"));
    let line = render_chain(&[&finnish, &english], &none, &NoLexicon, &written_key);
    assert_eq!(line, "Nothing here.");
    Ok(())
}
```

The crate's documentation goes on from here: the template syntax and the template files
(`template`), the form names of each language (`en`, `fi`, `generic`), the `lang.toml` keys
(`LangFile`), plural rules (`plural`), dialects (`register`), and the features (`serde` and
`toml`, both on by default; without them a program builds its languages in code). Run `cargo doc
-p ascmearc-lang --open` to read it.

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

## Rust version

The oldest Rust this crate builds on is the `rust-version` in its `Cargo.toml` (1.88); its tests
need the same.
