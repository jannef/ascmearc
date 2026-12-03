# ascmearc-score

Music written as [ABC](https://abcnotation.com/) text, compiled to the notes a synthesiser
plays, and exported as MIDI files. It reads *The abc music standard 2.1*: a file whose first
line is `%abc-2.1` is held to it **strictly**, and anything it does not define is an error
with its line, column, and section of the standard. A file that names no version, or an older
one, is read **loosely**, as the standard asks: bars that do not add up play as written, ties
that cannot be joined are dropped, `!` may be the old line-break, `+name+` decorations are
read, and a field may come before the title, each with a warning instead of an error.

- Plain Rust with no dependency by default: no I/O, no clock, no threads, no `unsafe`.
- **No floating point.** Time is exact fractions of a whole note and values are fixed point,
  so a piece compiles to the same events on every machine; the one rounding of time is seconds to a
  sample.
- Repeats, variant endings, parts, overlays, tuplets, grace notes, ornaments, dynamics, and
  hairpins are played, and ties are joined across them.
- A **performance** says how a piece is played (how loud each dynamic is, how much of a note
  sounds, each voice's pan and gain, tempo ramps, the loop): built in code, or read from TOML
  with the `serde` feature. The crate has its own defaults, so plain ABC plays as it is.
- Exports a Standard MIDI File (`.mid`) and a MIDI 2.0 Clip File (`.midi2`), exact to the tick.
- One error type for every stage, each error placed in its text.

## Quick start

```toml
[dependencies]
ascmearc-score = { git = "https://github.com/jannef/ascmearc" }
```

### ABC to a `.mid`

```rust
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{Sources, compile_piece};

let abc = "X:1\nT:Scale\nM:4/4\nL:1/8\nQ:1/4=120\nK:D\n|: DEFG ABcd :|\n";
let performance = Performance::default().voice("1"); // the tune's one voice, as written
let compiled =
    compile_piece(&Sources::code(abc), &performance, &Defaults::standard(), &Limits::DEFAULT)?;
let mid: Vec<u8> = ascmearc_score::midi::smf(&compiled.score, &compiled.report.bars)?;
assert!(mid.starts_with(b"MThd"));
// std::fs::write("scale.mid", &mid)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

An error is a `Diagnostic` whose `Display` reads `12:7: tuplet: ... (ABC 2.1 §4.13)`: the
line and column, the construct, what is wrong, and the section of the standard.

### The notes, in seconds and samples

The score holds whole notes: each note's onset and length are exact fractions of a whole note
from the start, its pitch in semitones (60 is middle C), its gain in dB. Its tempo map turns a
position into exact seconds, and `samples` rounds those to a sample at any rate:

```rust
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::time::samples;

let abc = "X:1\nM:3/4\nL:1/4\nQ:1/4=90\nK:G\nG2 B|d3|]\n";
let compiled = compile_piece(
    &Sources::code(abc),
    &Performance::default().voice("1"),
    &Defaults::standard(),
    &Limits::DEFAULT,
)?;
let score = &compiled.score;
for note in &score.notes {
    let start = score.tempo.seconds_at(note.onset).expect("inside the piece");
    let at = samples(start, 48_000).expect("a sample");
    println!("{} at sample {at}, pitch {}, {} dB", note.onset, note.pitch, note.gain);
}
// The d starts after a bar of three beats at 90 a minute: two seconds in.
let d = &score.notes[2];
assert_eq!(samples(score.tempo.seconds_at(d.onset).unwrap(), 48_000), Some(96_000));
# Ok::<(), Box<dyn std::error::Error>>(())
```

The crate's documentation has the rest: the stages one at a time (`abc::parse`,
`expand::expand`, `perform`), the performance's TOML format (`perform::file`), the event list
(`score`), exact time (`time`), and the exports (`midi`). Build it with
`cargo doc -p ascmearc-score --features serde --open`.

## License

Copyright © 2026 Janne Lê Forsell.

Licensed under either of the Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
or the MIT License ([`LICENSE-MIT`](LICENSE-MIT)), at your option. Unlike most of
[Ascmearc](https://github.com/jannef/ascmearc), the roguelike it was written for, which is
under the GNU General Public License, this crate may be used under these permissive terms on
its own. Keep the license files and [`NOTICE`](NOTICE), the attribution notice the Apache
License asks redistributions to carry, with the crate.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this crate by you, as defined in the Apache License, Version 2.0, shall be dual licensed as above,
without any additional terms or conditions.

## Rust version

The oldest Rust this crate builds on, and its tests too, is the `rust-version` in its
`Cargo.toml`.

## Test data

`corpus/`, the conformance corpus the tests read, quotes the examples and rules of *The abc
music standard 2.1* (Chris Walshaw, <https://abcnotation.com/wiki/abc:standard:v2.1>), whose
text is not under this crate's licenses (`corpus/README.md`). It is test data only: the crate's
package leaves it out (`exclude` in `Cargo.toml`), so the packaged crate's corpus tests fail
without it. The code cites the standard by section (`ABC 2.1 §4.13`) in its own words.

Some tests also read scores and a defaults file from the rest of the Ascmearc repository,
outside this crate, which are under the GNU General Public License; the snapshot of one of
those scores' timelines is left out of the package with the corpus's.
