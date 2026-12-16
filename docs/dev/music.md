# Music: scores

The design is `docs/design/music.md` (the plan, §16; the whole pipeline, §1). This file is
what is built of it: the `ascmearc-score` crate, whose first stage reads ABC 2.1 text into a
syntax tree and whose second expands a tune into its Timeline, the notes in the order they are
played (design §5); beside them, the tempo map turns positions into exact seconds and seconds
into samples (design §7.3); and the third performs a Timeline with its performance file into a
Score, the event list (design §6, §7); a Score exports to MIDI files (design §13). The
synthesiser plays notes ("Notes and the player"), and `ascmearc-music` packs a Score, times it
for a rate, and walks it into the player ("The timed score"). The content loads, checks, and
packs every piece of `assets/music/` ("The loader"), and the client plays the piece a cue names
on the desktop: the *Vorspiel* on the title, the death music on the death screen ("The title's
music").

"§" with no other name is a section of *The abc music standard 2.1*
(https://abcnotation.com/wiki/abc:standard:v2.1); "design §" is the design's.

## The crate

**The crate documents itself** (#2448): its README is the quick start (ABC to a `.mid`, a
note's onset in seconds and samples; compiled as doctests through `src/lib.rs`), and its
rustdoc (`cargo doc -p ascmearc-score --features serde --open`, `missing_docs` denied) is the
reference for the stages, the performance file's format, the event list, exact time, and the
exports, with doctests on `abc::parse`, `expand::expand`, `midi::smf`, and `TempoMap`. Its
public docs cite only the ABC standard and the MIDI specifications: never the design, an
issue, a milestone, or the game's paths. This file keeps how the game uses it and the
reasoning behind it.

`crates/ascmearc-score`: plain Rust below `ascmearc-core`, with no dependency by default; its
`serde` feature (off by default: core and xtask turn it on; its one default feature, `std`, is the
standard library, without which it is `#![no_std]` with `alloc`, as are music and synth:
`docs/dev/releases.md` "Without the standard library") brings `serde` and `serde_spanned`
to read the performance file's types from toml, each value with its place (for its tests `proptest`, `insta`, and, to read the corpus's abcjs
files, its list of differences, and the performance files, `serde_json` and `toml`; to read
its MIDI export back, `midi-msg`), no I/O, no
clock, no threads, no `unsafe`, and **no floating-point arithmetic**
(design §14): clippy's float-arithmetic lint is denied for the crate in `src/lib.rs`, and
`src/float_tests.rs` reads the sources, tests included, and fails on a float type named
anywhere or a float literal in the code (`0.5`, `1e3`, `2_f32`: they compare and call methods
with no arithmetic), but in `src/fixed.rs`, whose `Fixed::from_toml` turns a toml number into
16.16 fixed point by one multiply by 65536 and one round, both exact (the round by a cast and its
exact remainder, not `f64::round`, which needs `std`). It builds for
`wasm32-unknown-unknown`. The tests that read a performance file from toml are behind
`serde` (`#[cfg(all(test, feature = "serde"))]` on perform's and midi's test modules), so
`cargo test -p ascmearc-score` alone runs the rest, and the workspace's test run, where core
turns the feature on, runs them all.

**The public API can grow without a break** (#2440). Every struct and enum another program
reads but should not build or match exhaustively is `#[non_exhaustive]`: the syntax tree, the
Timeline, `Score` and its records, `Report` and `Compiled`, the performance file's tables, the
tempo plan's records, `Limits`, and the error enums (`midi::Error`, `TempoError`). A user builds
them with constructors: `Score::new(tempo, length)` then the lists filled in, `Note::new`,
`Channel::new(id, patch)`, `NoteRamp::new`, `ChannelRamp::new`, `Loop::new`;
`TempoPlan::new(length, grid, tempos)` (the grid required: no default holds every time a score can, #2550) with its `with_` methods, `Tempo::new`, `Ramp::new`,
`Fermata::new`; `Sources::new` and `Sources::code`; `Limits::DEFAULT` with its fields set
(under `Limits::CEILING`, 20 000 bars and a million notes: the ceilings' one home, which the
game's limits file and the music crate's `packed::NOTES` read, #2431);
the performance file's `Defaults::standard`, `Performance::voice`, and a `new` for each entry
with keys it cannot do without (`VoiceEntry`, `RampEntry`, `LaneEntry`, `Point`,
`ExpressionEntry`, `LoopTable`). The representations that are the crate's own are private
behind accessors: `Fixed` (`from_raw`, `raw`), `TempoMap` (`grid`, `base`, `segments`, `end`,
and `from_parts` for a map stored elsewhere, the music crate's packed piece), `Segment`
(`new`, `from`, `period`), `Seconds` (`new`, `num`, `den`), `TempoPlan`, and the performance
file's `Spanned<T>` (the crate's own: `new`, `span`, `get_ref`, `into_inner`; read through
`serde_spanned` with `serde`). Inside the crate the fields are `pub(crate)`. `Time` is the
one exact fraction: there is no `Ratio` alias for the fractions that are not positions. A
gate is not one of them: it is a `Share` (`time.rs`: above 0, at most 1; `get`, and `of` a
length), which the settings, an expression's gate in the report, and a voice's gate are typed
as (#2431).

**One diagnostic type** (`src/diagnostic.rs`). Every stage that reads text speaks in a
`Diagnostic`: its `origin()` (`Origin::Score`, `Performance`, or `Defaults`: which text),
`severity()` (`Error` or `Warning`), `span()`, `line()`, `column()` (in characters),
`section()` and `construct()` (the score's, `None` for the other texts), `message()`, and
`in_macro()`; its `Display` is `12:7: tuplet: ... (ABC 2.1 §4.13)` for the score and `3:1:
...` for the others, the file's name written before it by the caller. A refusal is
`Diagnostics`: `errors()` (at least one; `first()`), the `warnings()` found before the stage
stopped, and `truncated()`. `abc::parse` and `parse_bytes`, `expand::expand` and
`parse_and_expand`, and `perform::compile_piece` and `perform` all return it, so a caller
handles one type whichever stage stopped. Both implement `std::error::Error`. The errors of
what has no text, a `TempoPlan` refused by `TempoMap::build` (`TempoError`, which names the
plan's entry) and a score the MIDI export cannot write exactly (`midi::Error`), stay typed
enums of their own: they have no line to name.

| Module (`src/abc/`) | What |
|---|---|
| `mod.rs` | the entry points: `parse(&str)` and `parse_bytes(&[u8])` give `Result<Parsed, Diagnostics>`; `Parsed` is the tree and its warnings; `MAX_ERRORS`; `print`, `dump` |
| `ast.rs` | the tree, `AbcFile`: what was written, with a `Span` (byte offsets) on every node. Nothing is interpreted: a note is a letter, its marks, and a length as written |
| `source.rs` | physical lines (`LF`, `CR LF`, `CR`), `Ch` (a character and the source span it stands for), the `Cursor`, the `Sink` of diagnostics and its line and column arithmetic |
| `file.rs` | the file's structure (§2.2): lines to blocks at the empty lines, blocks to the file header, tunes, free text, and deprecated defaults; a field with its `+:` lines |
| `field.rs` | information fields (§3): which is allowed where, and each value's grammar (`X M L Q P K V U m w s I`) |
| `props.rs` | the clef and voice properties of `K:` and `V:` (§4.6, §7.1) |
| `directive.rs` | stylesheet directives (§11) and `I:` instructions (§3.1.17), one syntax; the dialect switches |
| `music.rs` | a line of music code (§4) to its elements; `s:` lines |
| `macros.rs` | macro expansion (§9) on a line's characters, before it is parsed |
| `decoration.rs` | §4.14's names, each with its answer (played, ignored, refused), and the standard `U:` letters; crate-private, but for `abc::is_standard_decoration` (the xtask music check asks it) |
| `state.rs` | what is in force from line to line: `U:` and `m:` definitions, which character delimits decorations, which typeset a line-break |
| `print.rs` | the tree as canonical ABC 2.1 text |
| `dump.rs` | the tree in the corpus's notation ("The dump", below) |

## What the parser answers

A file whose first line is `%abc-2.1` is read strictly (§12.3); one with no version line, or
an older version, loosely ("The loose reading", below), which relaxes a short list of rules
and reads everything else as strictly. Each construct gets one of three answers (design
§4.1, §4.2):

- **It is read into the tree.** Whether it is then played or ignored is the next stage's;
  what only typesets (beams as `Space`, back quotes, `y`, `$`, chord symbols, annotations,
  lyrics, formatting directives) is in the tree all the same, parsed whole, so its syntax
  errors are errors.
- **It is deprecated (§10): read, with a warning.** `A:`, `E:`, an `H:` that runs on over
  plain lines, `Q:120` and `Q:C=120`, `I:linebreak !`, `I:decoration +` and `+name+` under
  it, `%%continueall`, `%%abc-copyright` and `%%abc-edited-by`, a file's single tune without
  `X:`, and fields between tunes that set defaults. A field letter the standard does not
  define is ignored with a warning too (§3: "should give a non-fatal error message").
- **It is an error**, with line, column, construct, and section: what the standard does not
  define; what it calls obsolete or disallowed (`+CEG+` chords, a backslash continuing a
  field); and what would change the sound and is not played yet, where the text alone shows
  it: `I:abc-include`, a charset other than `utf-8` and `us-ascii`, an `I:abc-version` under
  2.1, the `!D.C.!` family (also as `S` and `O`), `%%MIDI voice ... mute`, and any `%%MIDI`
  line but `voice` and `chordprog`. The refusals that need the notes (broken rhythm between
  unequal notes, nested repeats, a fermata on a bar line) are the expander's ("The
  expander", below).

After an error in a line of music the parser goes on from the next bar line; it reports at
most `MAX_ERRORS` (20) errors and as many warnings, and `Diagnostics::truncated` says it
stopped there.

## The loose reading

The standard (§2.1, §12) reads a file in one of two ways, by its first line. A version of 2.1
or later asks for the strict reading, where an error is told as an error. No version line,
`%abc` with no number, or a version of 2.0 or less asks for the loose reading, which the
standard leaves to each reader's best effort: it is there so that the many old tunes, and
the ones folk-tune sites serve today without a version line, still play. The owner chose to
read such files (#2433, 2026-12-02); before, they were refused at line 1.

**Which reading.** The first line decides for the file (`AbcFile::reading`), and
`I:abc-version` (§3.1.17) for the tunes after it, in a file header or in the deprecated
defaults, or for one tune, in its header (`Tune::reading`): 2.1 strict, 2.0 or less
loose. In a tune's body it may not change the reading (an error: the music before it was
already read). A first line after 2.1 (`%abc-2.2`), or one that starts `%abc` and is not a
version (`%abc-x`), is an error: nothing tells what a later version means; so is an
`I:abc-version` after 2.1. A first line that
does not start `%abc` is the file's first line of content.

**What it relaxes.** Only rules a strict reading needs and a loose one can do without; each
relaxation is a **warning** where the error was, with its line and column, and the music is
read as the warning says:

| Strict | Loose | Where |
|---|---|---|
| a bar that does not add up to its meter (design §5.3) is an error | it plays as written; the bars after it start where it ends. One warning for each written bar, however often it is played | `expand/place.rs` `check_bars` |
| a tie that cannot be joined (to another pitch, to a rest, out of an overlay, or on the last note, design §5.6) is an error | the tie is left out, and both notes keep their lengths | `place.rs` `tie_fault` |
| `!` delimits decorations; an unclosed `!` is an error | §12.2's own advice for the old `!` line-break: a `!` that no second `!` closes before a space, `\|`, `[`, `:`, `]`, or the line's end is a score line-break (ignored, as `$` is) | `abc/music.rs` |
| `+trill+` without `I:decoration +` is an error (§10.2.2) | `+name+` of a name §4.14 lists is that decoration, as under `I:decoration +` | `abc/music.rs` |
| `T:` must follow `X:` directly (§3.1.2) | another field there is read | `abc/file.rs` |

The warnings of the expander are in `Timeline::warnings` (`expand` gives them;
`parse_and_expand` keeps the parser's out, as before), at most `MAX_ERRORS` of them.

**What it does not relax.** Everything else is read as strictly, by design: what would
change the sound and is not played yet (`!D.C.!` and its family, `%%MIDI` but `voice` and
`chordprog`, `I:abc-include`), the expander's refusals of what it cannot place (nested
repeats, an ending no pass reaches, broken rhythm between unequal notes, voices that end
apart), the obsolete `+CEG+` chord (§10.2.3, §12.1.3; `+` around anything but a decoration's
name is still the error), the disallowed backslash continuing a field (§10.3), and the
syntax errors of the grammar. The deprecated forms (§10) give their warnings in a loose file
too. A strict file reads exactly as before: its trees, notes, and errors are unchanged, and
so are the game's pieces, which are all strict (core's `content/music/score_tests.rs` holds
them to it).

**In the tree's dump and the printer.** A file read loosely dumps a first line `loose`; a tune
read otherwise than its file, `tune loose` or `tune strict`. The printer writes `%abc` alone
as the first line of a file read loosely, so that it is read the same way again.

## Decisions where the standard leaves room

Each is held by a corpus case or a test in `src/abc/tests.rs`.

| Question | Decision |
|---|---|
| §4.20 gives an order for what stands before a note (grace notes, chord symbols, annotations and decorations) | the order among those is **not** enforced: the standard's own text puts a chord symbol before a slur's `(`, common practice puts graces after it, and no order changes what a mark attaches to. The order inside a note (accidental, letter, octave, length, tie) is the grammar, and a tie apart from its note is an error (§4.11) |
| A body line that starts with a letter and a colon | a field, except for the letters §3 keeps out of the body "to avoid confusion with note symbols" (`A-G`, `X-Z`, `a-g`, `x-z`): those lines are music code. `X:` and a number is the one exception: an error that says a tune ends with an empty line |
| Inline `[T:...]` | read, though §3's table has no "inline" mark for `T:`: the standard's own English.abc (§13.1) writes `[T:Slows]` |
| Where a file header may stand | directly under the version line (comment lines between do not count, §2.2.5). A block of fields further down is the deprecated "defaults" (§10.5.2): read, with a warning, and in force for the tunes after it. So is a block of directives alone (§3.1.17: "any `I:directive` may instead be written `%%directive`, and vice-versa"), unless it is only typeset text (`%%text`, `%%center`, `%%begintext`, §2.2.3), which is free text |
| A field in free text | an error (§2.2.3: free text holds no fields). Its directives are kept; they set nothing for the tunes, so one that would change how they are read or sound (`linebreak`, `decoration`, `continueall`, `propagate-accidentals`) is an error there |
| Two tunes with one `X:` number | an error (§3.1.1: the number is "unique") |
| A `%` inside quotes | starts a comment, as everywhere (§2.2.5); `\%` is a percent sign. The "never closed" error says so |
| Text strings (§8.2) | kept as written: mnemonics, entities, and `\u` escapes are not decoded, since no stage plays text. In a quoted text a backslash takes the next character with it, so the umlaut `\"a` and the backslash `\\` end no text |
| Macros (§9), which the standard describes as "search and replace" | applied to a line of music code before it is parsed; the newest definition of a target wins; a replacement is not searched again. A quoted string, a decoration, and an inline field are not searched. A target matches whole tokens (`~G3` is not the start of `~G32` or `~G3/2`). A transposing target's `n` takes the note's octave marks with it, and its replacement's own quoted texts, decorations, and inline fields are copied as written (`!trill!` is no notes). A target may hold an `=` (§9.2's `~=a3`): the `=` that ends it is the only one, or the only one with white-space on both sides, and any other definition with several is an error. At most 256 macros are in force, and a line may grow to 65 536 characters |
| `U:` letters (§4.16) | resolved by the parser, which must know them to tell `J` (nothing) from `T` (a trill): a `Decoration` or `TextMark` keeps the letter it was written with in `shorthand` |
| A bar line's shape (§4.8: "quite liberal") | any run of `\|`, `:`, `]`, and a `[` that stands before a `\|`; a lone `:` is an error. So `\|[CEG]`, `\|[1`, and `\|[M:3/4]` are a bar line and what follows |
| Grace notes (§4.12) | notes, chords, broken rhythm, and spaces; nothing else |
| A key (§3.1.14) | a first word that is not a tonic (`A`-`G`), `none`, `HP`, `Hp`, a clef, or a property is an error: `K:g` is a key mistyped, never "no key". After the key, its accidentals, a clef, and properties; any other bare word is an error (`K:A minor major`), so a clef the standard does not name is written `clef=name` (§4.6's "unknown names should be ignored" holds there and for `name=value`). A mode may stand against the tonic (`K:F#Mix`); anything else is set off by white-space (`K:Am7`, `K:Dm=c` are errors) |
| Tuplets (§4.13) | `(p` with `q` left to its default is `(2` to `(9`, as far as the standard gives the default; with `q` written, any `p` from 2 (`(11:8:11`) |
| White-space at a backslash (§6.1.1) | kept where two joined lines meet, before the backslash and at the start of the next half line (also across the fields between), as the beam break it is |
| A tempo's beat (§3.1.8) | a fraction; `Q:1=120` is an error that says `1/1` |
| A formatting directive's value (§11.4) | checked against its kind (length, logical, integer, number, font, text); `%%begintext` needs its `%%endtext` |
| Nesting | a header `P:` nests at most 16 parentheses; nothing else nests, so the parser's stack is flat. A note has at most 16 `/`, and numbers are 32-bit: more is an error at the place |

## The printer

`print` writes a tree back as ABC 2.1: canonical, not the original (comments are gone, a
continued field is one line, `C,',` is `C,`, a clef is `clef=...`). Its contract is the
round trip: `parse(print(tree))` is `tree` again, spans aside, and prints the same. Two
places need care for it: a line of music that would read as a field (`H:|`, a fermata on a
repeat sign) is written indented, as it must have been; and a tuplet before a bar line that
starts with a colon is written with both its colons (`(3::` then `:|`). One
case is outside it: a line that used a macro is printed expanded, under its `m:` field, so
reading it again may expand it twice; the tests skip files that define macros.

## The dump

`dump` writes a tree in a notation that is deliberately not ABC, so that an expectation
typed by hand says what the standard means and not the ABC again.

```
file-header | tune | free-text | defaults     a section; its lines are indented under it
body                                          a tune's header ends here
  K: G Minor clef(Bass line=3 octave=-1)      a field: its letter, then its value in words
  [K: ...]                                    the same, inline
  %%: scale number 0.7                        a directive: name, kind, value
  music: tok tok tok [continues]              a line of music; `continues` for a final backslash
```

| In a line of music | Is |
|---|---|
| `s.c+1*3/2-` | a note: accidental (`ff.` `f.` `n.` `s.` `ss.`), letter as written, octave marks summed (`+1` an apostrophe, `-1` a comma), `*` and the length as written (`*2`, `*/`, `*//`, `*3/2`), tie (`-`, dotted `.-`) |
| `rest*2`, `xrest` | `z2`, `x` |
| `bars(4)`, `bars`, `xbars(2)` | `Z4`, `Z`, `X2` |
| `chord[dec(1) C E*2 G-]*3-` | a chord: each note with its decorations before it, then the chord's length and tie |
| `bar(\|:)`, `dbar(\|)` | a bar line by its shape; dotted |
| `ending[1,3,5-7]`, `ending(2)` | `[1,3,5-7`; `\|2` against its bar line |
| `tuplet(3)`, `tuplet(3:2:4)`, `tuplet(3::2)` | `(3`; `(3:2:4`; `(3::2` |
| `slur(`, `slur)`, `dslur(` | slurs; dotted |
| `grace{a b}`, `acciaccatura{g}` | `{ab}`, `{/g}` |
| `dec(trill)`, `dec(trill)@T`, `staccato` | `!trill!`; the letter `T`; `.` |
| `sym"Am7"`, `ann^"text"`, `ann^"+"@p` | a chord symbol; an annotation and its placement; one written with a `U:` letter |
| `>`, `<<` | broken rhythm |
| `overlay(1)`, `_`, `` ` ``, `y`, `break($)`, `reserved(#)` | `&`; white-space; a back quote; a spacer; a score line-break; a reserved character |

## The corpus

`crates/ascmearc-score/corpus/` (design §15.2), read by `src/abc/corpus_tests.rs`:

| Folder | A case is | Beside it |
|---|---|---|
| `standard/` | `<section>-<rule>.abc`: the standard's own example of a rule, or a minimal one where it gives none, with the sentence it tests in a comment. It parses without a warning | `.ast`: the tree, in the dump's notation |
| `deprecated/` | one file for each deprecated form (design §4.1) | `.ast`, and `.warn`: its warnings |
| `loose/` | a file read loosely ("The loose reading"): one case for each way a file is read so, and for each relaxation | `.ast`, and `.warn` where it warns: the parser's warnings, then the expander's |
| `refused/` | a file that must not parse, or (the expander's refusals) must not expand | `.err`: its errors |

Beside each case of `standard/`, `deprecated/`, and `loose/` the expander adds `.expect`, its
notes, and `.abcjs.json`, abcjs's ("The expander's corpus", below).

**Every expectation is typed by hand from the standard's text**, never pasted from the
parser's output: that is what makes it an oracle and not a snapshot. To add a case, write
the `.abc` with its sentence, write the expectation, then run the test; where they differ,
read the standard again before touching either. Warnings and errors are compared whole
(text, line, column), so a reworded message moves its cases in the same PR.

**The standard's four sample tunes (§13) are not in the corpus whole.** The standard's
text is not ours and not under the crate's licences (`corpus/README.md`: the wiki's CC BY-NC-SA
3.0), so the cases quote only the lines that carry a rule, with their section. The corpus is
test data, left out of the crate's package (`exclude` in its `Cargo.toml`), and the code
cites the standard by section in its own words, never by quotation. Canzonetta.abc would also not parse whole: it has `%%MIDI program`
lines, which the standard does not define and the design refuses
(`refused/11.2-midi-program.abc`).

## Tests

- **The crates stand alone** (#2444): the score, music, synth, language, and Finnish crates'
  tests read fixtures of their own (inline, or in the crate's folder: the corpus, the
  regressions) and nothing outside the crate, so each tests copied out of the repository.
  Their defaults are `Defaults::standard()`, or a text of the same numbers where a test needs
  a text (`perform/tests.rs`'s `DEFAULTS`). `xtask/src/library_tests.rs` fails on a path in a
  library crate that leaves it. The game's pieces are the game's tests':
  - core's `content/music/score_tests.rs`: the game's own scores (`assets/music/`) parse with
    no error and no warning, strictly; the *Vorspiel* has its 37 voices of 136 bars and the
    death music (#2392) its 30 of 23, each with its provenance fields (`C:`, `S:`, `Z:`,
    design §3.3) and `I:propagate-accidentals` (design §4.3);
  - core's `content/music/pieces_tests.rs`: the shipped `defaults.toml` plays the standard's
    dynamics; the *Vorspiel*'s expansion (with its Timeline's snapshot), performance, and
    *sehr zart*; the death music and the tavern's set with their performances; the voice
    count's tables by tail;
  - core's `content/music/tests.rs`: every piece loaded as the game loads it (parse, expand,
    compile, pack, the voices' join, the budget);
  - `xtask/src/abc_oracle.rs`'s test: the pieces against abcjs's notes;
  - `cargo xtask music --check` holds them to more ("The check").
- `corpus_tests.rs`: each case against its hand-written tree, warnings, or errors (a refused
  case by the parser or the expander), and the printer's round trip of every case that
  parses.
- `loose_tests.rs`: which first line and which `I:abc-version` give which reading; each
  relaxation against the strict error it replaces; the warnings bounded and given once for a
  bar or tie played many times; the printer's round trip of a loose file.
- `tests.rs`: spans of every kind of element; columns in characters; errors at their own
  character; the three line ends; the byte order mark; recovery at bar lines; the error limit;
  bytes that are not UTF-8; the bounds; the file header's definitions against a tune's.
- `proptests.rs` (design §15.5), in CI: arbitrary bytes, alone and behind a strict and a
  loose tune header; ABC-shaped noise behind seven headers, two of them loose; corpus files with cuts, repeats, and overwrites; and files from `generate.rs`, a
  grammar that writes every construct. For each: the parser returns, every error and
  warning has a span inside the input and the line and column of that span (counted a
  second, slow way in the test), and what parses survives the printer; generated files
  must parse, and their elements' spans tile their lines. One test feeds inputs of a
  quarter of a megabyte built to be slow if anything rescans. `generate.rs`'s files start
  with `%abc-2.1`, `%abc`, or no version line.
- The modules' own tests: the tables are sorted and complete against §4.14's list, the
  macros' rules, the clefs.

## The expander

`src/expand/` turns a parsed tune into a `Timeline` (design §5.2): its voices, each a list of
items (a note, a chord, a rest) with their times as exact fractions of a whole note
(`src/time.rs`: `Time`, reduced `i64` over `i64`, checked arithmetic, never rounded), the bar
map as played, the score's tempo marks, and what was read and not played. `expand(text, file,
tune, limits)` takes the tree and its text (for the lines and columns of an error);
`parse_and_expand(text, tune, limits)` parses and expands in one. The expander stops at its first
error: its `Diagnostics` hold one.

| Module (`src/expand/`) | What |
|---|---|
| `mod.rs` | the entry points, the tune chosen by its `X:` (or the file's only one), `Limits`, the voices put together, the bounds (design §5.4) |
| `timeline.rs` | the Timeline's types: `Timeline`, `Bar`, `TempoMark`, `TimelineVoice`, `Item`, `ChordNote`, `Grace`, `Mark`, `Pitch` (a MIDI number: ABC's `C` is 60) |
| `key.rs` | key signatures, accidentals and how far they reach (§11.3), transposition |
| `written/` | stage 1: each voice's written music in written bars: `mod.rs` the state, the header, and the fields; `notes.rs` lengths, broken rhythm, tuplets, chords, graces, decorations to marks, and every note's pitch; `bars.rs` bar lines, bar rests, endings, and overlays |
| `unroll.rs` | stage 2: repeats, endings, and parts to the played order of the bars (design §5.5) |
| `place.rs` | stage 3: the played bars laid end to end, ties joined on the played order (design §5.6), and every bar checked to add up (design §5.3) |

Keys and accidentals are read in stage 1, in the written order, not in stage 3 as design §5.1
lists them: a key signature is in force where it is written, an accidental only to its bar's
end, and stage 2 unrolls whole bars. The orders differ only for a field written inside a repeated
section: a `K:` in a first ending does not reach back to the repeat's start on the next pass,
as a printed key change does not (`expand/tests.rs`). The one thing that needs the played order
is a tie's second note, which `place.rs` reads there.

### Decisions where the standard leaves room

Each is held by a corpus case or a test in `src/expand/tests.rs`.

| Question | Decision |
|---|---|
| Which tune plays | the one the caller names by its `X:`; with none named, the file's only tune. A file of several needs a name |
| Music before any `V:` | the first voice the header declares, else a voice `1`. A declared voice with no music is left out |
| Fields in the body | `K:`, `L:`, and `M:` are the current voice's; `Q:` and `P:` are at the voice's time and hold for every voice. `M:` and `P:` stand at a bar line; `K:` and `L:` anywhere. A body `M:` does not change the default `L:`, which the header's meter set |
| A `K:` with no key (`K:clef=bass`) | keeps the key in force. `transpose=`, `octave=`, and a clef's `+8`/`-8` add (design §4.3), each in force until written again; a clef without `+8`/`-8` sets that part back to 0 |
| Accidentals in an overlay | each layer has its own; a bar line clears them all. A grace note reads them and the key, and its own accidental reaches no other note |
| A pitch | sounding pitch, MIDI 0 to 127; a note outside is an error |
| Decorations | on the next note, chord, or rest, but `!crescendo)!` and `!diminuendo)!`, which stand **after** their last note (§4.14: "placed after the last note"). Before a bar line: a dynamic or a hairpin's end goes on to the next note; a fermata is refused (design §4.4); any other is ignored. On a rest only a dynamic, a hairpin's end, and a fermata are kept. What is ignored is counted in the Timeline's `ignored` |
| Broken rhythm | between notes, chords, or rests of one length, tuplets applied; a note in two broken rhythms, and one across a bar line, are refused |
| Tuplets | count notes, chords, and rests, not grace notes; may run over a bar line; must be complete before the music ends |
| Bar rests | `Z4` stands alone in its bar and is four bars, each numbered, so an `M:` between it and its bar line is refused; refused in free meter (there is no bar's length) |
| An overlay (§7.4) | `&` sets the time back to the `n`th bar line before the time point (`&&`: the second); the overlay must fill its bars exactly and ends at the `n`th bar line after it, which is also the main music's bar line when that bar was still open. A repeat sign inside an overlay is refused |
| A short bar (design §5.3) | allowed as the first bar of the tune or of a part (a pickup), and where a repeat sign, a section line, or a jump cuts a bar in two whose halves, in the played order, make one bar; the last bar may be the other half of the first |
| Bar numbers | the written bars of a voice from 1, a pickup bar 0. The bar map is the first voice's; a bar's pass is how many times that written bar has been played |
| Endings | the ending in force runs until the next ending, a section line, a `\|:`, or the first bar after its repeat is over. A section with endings plays as many passes as its highest ending names when that is more than its `:\|` counts: a `:\|` may simply close an ending (§4.10), so `\|: C \|1 D :\|2 E :\|3 F \|]` plays C D C E C F, as abcjs does (`4.10-three-endings`). An ending under no repeat is chosen by its part's playing (§4.10), and so are the endings of a part the order plays more than once that no `\|:` of the part governs, whose `:\|` then goes back nowhere: §4.10's `P:A4` example plays C D C E C F C G, as abcjs does (`4.10-variant-endings-parts`). An ending no pass or playing reaches under that count is refused. A `\|:` with no music after it repeats nothing and is ignored (§4.8's list of bar lines ends with one) |
| Ties | a chord's tie (`[CE]-`) is on every note. A tie reaches a note of the same sounding pitch in the next item of its voice and layer; across a bar line also the same letter and octave written without an accidental, which keeps the first note's pitch. An item whose every note was tied into the one before stays as a `held` item, for its marks |
| Tempo | a later `Q:` at the same place replaces the earlier, and the body's at the start the header's; two voices with different tempos at one time are refused; a `Q:` of text alone sets none |
| Parts | a mark in any voice holds at its written time for every voice, which must have a bar line there. With a header `P:`, the music before the first mark plays once, then the parts in its order (at most `Limits::bars` of them); without one, the parts play as written, and a mark is still where a `:\|` with no `\|:` goes back to |
| A chord note longer than its chord | sounds its own length (§4.17), and may ring on past the piece's `length`, which is where the advances end |

### The timeline's dump

`dump::timeline` (`src/dump.rs`) writes a Timeline for the snapshots and for reading; its
rustdoc shows the notation, line by line.

`dump::notes` is the corpus's `.expect` notation: `voice ID`, then one line a sounding note,
`onset length pitch`, in the voice's order (a file of several tunes gives each under `tune N`;
a case that must not expand holds its one line `error: ...`).

### The expander's corpus

Beside each case of `corpus/standard/` and `corpus/deprecated/`, `.expect` holds its notes, and
`refused/` holds the refusals only the notes show (`.err`): broken rhythm between unequal notes,
nested repeats and repeats across a part, counts that disagree, an ending no pass reaches, a
fermata on a bar line, a bar that does not add up, and each tie that cannot be joined. The
standard's `4.11-tie-*` cases hold each row of design §5.6. A case of the standard's that
does not play (its example breaks a rule of design §5, as `7-voices.abc`'s voices end apart)
expects its error. The tuplet cases of `4.13-tuplet-n-*` and `-p-over-9` fill their bars with
rests or a meter, so they play and their defaults are held by notes.

Every `.expect` is checked by hand against the standard: the new cases were written first and
the expander run after; for the parser's cases the expander's notes were read note by note
against the standard's text and abcjs before they were kept.

### The abcjs oracle

`tools/abc-oracle/` holds `oracle.mjs` and abcjs (MIT, a dev tool, never shipped), pinned to
an exact version in `package-lock.json`; `node_modules` is not committed. `cargo xtask
abc-oracle` (docs/dev/cli.md) runs it over the corpus and the game's pieces and writes each
file's notes as `.abcjs.json`: abcjs's playback sequence (`setUpAudio`, which runs under plain
Node: no DOM shim is needed), each note's onset and length as exact fractions and its MIDI
pitch, voice by voice, and its MIDI file as hex (for design §15.3's MIDI comparison, M2d).
abcjs's times are floats rounded to six decimals; the script turns each into the simplest
fraction within 3e-6. The files are committed, so the Rust test needs no Node; `--check`
fails when one is stale, and runs in CI as the non-blocking job `abc-oracle` (its `npm ci`
needs the network, which must not hold `main` red).

`expand/corpus_tests.rs` compares our notes with abcjs's, voice by voice, and allows exactly
the cases `corpus/differences.toml` lists: each says what differs, which of the two the
standard supports (`ours`, `abcjs`, or `silent`), and why. A listed case that stops differing
fails too. The kinds of difference so far: abcjs plays ornaments and grace notes as notes
(here they are the performance's, design §6.2); it joins ties in the written order (here on
the played order, design §5.6); it plays music the design refuses (bars that do not add up,
voices that end apart, nested repeats); and a handful of its own departures from the
standard (no macros, `|::` played twice, a chord's notes cut to its first's length).
`refused/` is not compared: abcjs has no strict reading and plays what it can of any file.
`loose/` is: abcjs reads every file loosely.
The game's pieces' abcjs notes are kept outside the crate, in `tests/music/abcjs/`, with the
differences allowed them in its own `differences.toml`; `xtask/src/abc_oracle.rs`'s test
compares them the same way (#2444). The *Vorspiel* plays as abcjs plays it, note for note; the
death music too, but for its timpani rolls (`!trill!`), and the tavern's set but for the
estampie's ornament signs, which abcjs plays as notes.

### The expander's tests

- `expand/corpus_tests.rs`: each case's notes against its `.expect`; ours against abcjs's
  but for the listed differences; and an `insta` snapshot on top, the dump of every corpus
  case's Timeline (`src/expand/snapshots/`). The *Vorspiel*'s (37 voices, 136 bars of 6/8,
  102 whole notes, its one tempo, its tied pedal) and its Timeline's snapshot are core's
  `content/music/pieces_tests.rs`.
- `expand/tests.rs`: the decisions above, each with its notes or error by hand.
- `expand/proptests.rs` (design §15.3), over tunes generated valid by construction (1 to 3
  voices, bars filled with notes, rests, chords, tied notes, and triplets, a repeat): every
  bar of every voice adds up to its meter and every item lies inside the piece; transposing
  by `n` moves every pitch by `n` and nothing else; doubling `L:` and halving every length
  changes nothing; the printed tree expands the same (and the corpus's cases too). Over the
  parser's generated files: the expander returns, with a Timeline or an error placed in the
  text.
- `time.rs`'s own tests: reduction, exact arithmetic, overflow as `None`, the order.

## The tempo map

`src/time/tempo.rs` (re-exported from `crate::time`) is design §7.3: `TempoMap::build` takes
a `TempoPlan` of plain values and gives the map, or a `TempoError` naming what in the plan
caused it (`Source`: tempo, ramp, or fermata by index; the next stage turns that into a file
and a line). The plan is the piece's length; its base `tempos` (each a place and a **period**,
seconds a whole note: `period(beat, bpm)`, or `TempoMark::period` for a `Q:`); its `ramps`
(from, to, the period they end on, the step); its fermata stretches and their factor; the
rest after it (the loop's, design §7.4, counted in `T`); and a `grid` that every other time to
be asked (onsets, ends, lane points) sits on. It needs no performance file: the plan is made
from the score's `Q:` and a performance's `[tempo]` tables by `perform/tempo.rs` ("The
performance", below).

The layers, in design §6.3's order: the base tempos, each to the next; each ramp replacing them
over its span with steps `p_0 + (p_1 − p_0)(k + 1)/N`, where `p_0` is the period in force at the
ramp's start without it (a base tempo there, or an earlier ramp's held end), its last step's
tempo holding until the next base tempo (one written at the ramp's very end takes over there)
or ramp; the fermatas multiplying whatever is under their stretches, whose two ends become
boundaries. Two equal stretches are one fermata; others that overlap are refused. Neighbours
with one period are then one segment, so the map is canonical.

The map is `grid` (`D`), `base` (`B`, the lcm of the periods' denominators and the rest's, so a
pass's length is over `D × B` too: design §7.4), the `segments` (each a `from` in `1/D` whole notes and a
`period` in `1/B` seconds), and the `end`. `seconds(t)` is `S(t)`, an integer over `D × B` (a
`Seconds`); `samples(u, rate)` is the one rounding, half up, a floor below zero. The five limits
of §7.3 are constants: `GRID` (2^32, the expander's), `BASE_MAX` (2^48), `SECONDS_MAX` (2^17),
`PERIOD_MIN` and `PERIOD_MAX` (2^-14 and 2^15 s a whole note), and `RATE_MAX` (2^20 Hz, which
`samples` refuses past). They are the bounds of the proof that the `i128` arithmetic cannot
overflow, not tuning, so they are not data. A sixth, `SEGMENTS_MAX` (2^20), guards memory: a
ramp's steps are counted before any is made.

Its tests: `time/tempo_tests.rs` by hand (design §7.3's worked example whole, built from the
*Vorspiel*'s own `Q:` and length, written as rests: `D` = 8, `B` = 351, the ramp's 1009/39 s, the piece's 10681/39
s, the last sample at five rates; a fermata's segments; a fermata inside a ramp; two fermatas
over one stretch; base tempos and ramps; a piece at all five limits at once and one past each,
refused with its cause); `time/tempo_proptests.rs` (design §15.3, §15.4): over small generated
plans, the segments cover the piece, `D` is the grid and `B` exactly the lcm of the periods'
denominators, and every period and `S(t)` equal design §6.3's layers evaluated directly with no
segment list; over plans at the limits, a plan is refused for its length exactly when its
seconds (summed from the plan in big integers) pass 2^17, and every sample number of an
accepted one, at every rate up to 2^20 and below zero, equals one computed in big integers
(`time/big.rs`, a test-only schoolbook implementation sharing no code with `tempo.rs`).

## The performance

`src/perform/` is design §6, the third stage: a Timeline and its performance file to a `Score`
(`src/score.rs`, design §7.1) and the compile's `Report` (`src/report.rs`), the two together a
`Compiled`. It is built in two parts (design §16, M2c): the first
performs everything a score's marks and a performance file say but grace notes and ornaments,
and the second plays those. How many voices a player needs for the score is the player's
question, `ascmearc-music`'s ("The voice count").

| Module | What |
|---|---|
| `perform/mod.rs` | `compile_piece(sources, performance, defaults, limits)`: parse, expand, perform, to a `Compiled`; every error a `Diagnostic` placed in its text (its `origin()`: the `.abc`, the performance, or the defaults, with a line and column); `perform(timeline, tune, performance, defaults, sources, limits)` for a Timeline already made; `tune`; `Sources::new(score, performance, defaults)`, the texts, and `Sources::code(score)`, when the performance and the defaults were built in code; `Sources::score_error` and `Sources::performance_error`, an error of the caller's own placed as the compile's are (core's voice check) |
| `perform/file.rs` | the performance file's types and `defaults.toml`'s, `Deserialize` behind the crate's `serde` feature: every value a `Spanned` (the crate's own, read through `serde_spanned`), so an error names its line; unknown fields are errors. `Exact`: an integer or a fraction string, for every number that reaches time (tempos, the rest, the fermata, the breath, every gate, and every length of `[grace]` and `[ornament]`). The module's documentation is the format's reference, every table and key with its unit and range. It holds the score's settings only: which patch plays a voice, how many of its notes may sound at once, and the hall are the player's (`ascmearc-music`'s `Playback`; "The performance file") |
| `perform/standard.rs` | the crate's own defaults and a performance in code (#2428): `Defaults::standard()`, every field of the mark tables (ABC 2.1 §4.14's dynamics; the rest the plain values below); `VoiceEntry::new(id)` and `Performance::voice(id)`, and a `new` for each entry with keys it needs (`RampEntry`, `LaneEntry`, `Point`, `ExpressionEntry`, `LoopTable`). A value made in code has the place `0..0`, so its error is at line 1, column 1 |
| `perform/settings.rs` | the mark tables merged, each field from the piece's performance or else the defaults, which must give every one (an ornament's fields one by one); every number's range |
| `perform/position.rs` | positions: `"17"`, `"17:4"`, `"17:2+1/2"`, `"12@2"`, `"end"` |
| `perform/notes.rs` | each voice's notes: gains, gates, hairpins, expressions, fermata stretches; the order and the ids |
| `perform/ornaments.rs` | grace notes placed (design §6.2's table), ornaments to steps, the arpeggio's delays, the extended trill's reach: what `notes.rs` turns into notes |
| `perform/lanes.rs` | lanes to channel ramps |
| `perform/tempo.rs` | the tempo map's plan (M2b builds it) and the loop |
| `score.rs` | the events, nothing of ABC: `Score` (`channels`, `notes`, `note_ramps`, `channel_ramps`, `tempo`, `length`, `looped`, `gain`), `Channel`, `Note`, `NoteRamp`, `ChannelRamp`, `Loop`, each with its `new`; `Score::wire`, the NoteOn/NoteOff view (`WireEvent`s); `Score::pass_seconds`. A MIDI importer or a generator makes a `Score` and nothing else, and everything that plays one (`ascmearc-music`'s `pack` and its voice `count`, the export) reads only it (#2429) |
| `report.rs` | what the ABC compile reports beside the events: `Report` (`tune`, `bars`, `spans`, each note's written place indexed by its id, `expressions`, `replaced`, `ignored`, `warnings`), and `Compiled { score, report }`, `compile_piece`'s result, with `Compiled::position(at)`, a time named as the errors name it (`"97:4"`). Read by the dump, the voice check's messages, the export's time signatures, and the loader's warnings |
| `fixed.rs` | `Fixed`, 16.16: gains in dB, pitches in semitones, pans (never a number that reaches time); `Fixed::from_toml`, the crate's one float, and `float_tests`'s one allowed file |

`assets/music/defaults.toml` holds the game's starting numbers of design §6.2 (`[dynamics]`,
`[gate]`, `[time]`, `[grace]`, `[ornament]`); the content loads it ("The loader"), and core's
content tests hold its dynamics to the standard's. The crate ships its own, which its tests
use (a text of the same numbers where a test needs a text), `Defaults::standard()` (`perform/standard.rs`), so that a
program with no file goes from ABC to a `Score` and a `.mid` in a few lines (the example in
`perform/mod.rs`'s documentation; `perform/standard_tests.rs` does it with no file): ABC 2.1
§4.14's velocities read as dB from `mf`, to which core's `content/music/pieces_tests.rs` holds
the game's file, and for the fields the standard leaves open the game's numbers as they stand today (gate
23/25, the articulations', graces', and ornaments' shares). The game keeps reading its own file
and may tune those freely; only the dynamics and `start` are held to the standard.

### Decisions the design leaves open

| Question | Answer |
|---|---|
| Positions | a pass follows the bar (`"12@2:3"`); the fraction after `+` is a share of a beat, above 0 and below 1. A beat counts from the bar's start, a pickup's too, and must fall inside the bar. Where one time is meant (a ramp's ends, the loop's `from`), a bar played more than once must name its pass; a lane point or an expression in such a bar is on every pass |
| A lane in a repeated bar | its points rise in the order written, on their first passes; each pass of the repeat gets them all, so `"1" → 0, "1:2" → -6` over a repeated bar 1 falls on each pass |
| Two points at one position | a step: the curve takes the first on the left and the second from there |
| A note's gate | the shortest of its articulations (staccato, wedge, tenuto, on the note or its chord); else `[gate].slur` when a slur that holds it goes on past the item where it ends (so a tie's second half decides); else an expression's gate; else its voice's `gate`; else `[gate].default` |
| A breath | `!breath!` and the phrase marks cut `[gate].breath` from the end of each note that ends where the marked item starts, in its layer, unless the gate cut more; a cut that leaves no length is refused |
| A hairpin | it runs from its first item's onset to the end of its last; its target is the voice's first dynamic mark after its start, up to its end; with none, it moves `[dynamics].hairpin` and that level holds. As design §6.2 says: a note that starts under it takes the level at its onset as its gain, and only a note **held across** it gets a gain ramp, over the part of the hairpin it sounds through. A note is held across a hairpin when it starts where the hairpin starts or before it and still sounds after (the *Vorspiel*'s horns: the hairpin starts on the held note); a note that starts inside it has no ramp. A voice's hairpins may not overlap, across its layers either, and each must close in its layer |
| A dynamic | is the voice's, from its item's onset, whichever layer writes it; `sfz` and an accent are on their note only |
| An expression | holds from its position until the voice's next dynamic mark or its next expression, whichever is first; two may not start on one voice at one time |
| A fermata | on a note, its own length, ties joined; on a rest, the rest's; on a chord, its first note's |
| A chord's lengths | each note is gated on its own |
| A grace's length | its written length (`{g2}` is 2) times `[grace].length`, or `[grace].acciaccatura` for `{/...}`; a grace chord is one grace note of several pitches. Each grace note sounds its whole length (no gate), at the voice's level where it sounds, with the graced note's expression and no accent |
| Where graces take their time | design §6.2's table. "The note before" is every note of the layer that ends where the graced item starts (a tie's joined note too); its room is its written length less what its own graces took and less the breath when the graced item has one, so that the graces and the breath never together leave it without length; "most of" it is of the shortest such note. With `"on"`, the graced item's notes start after the graces and are that much shorter; "most of" their own note is of the item's shortest, less a breath after it. A note's gate applies to what the graces left it. `[grace].most` is above 0 and **below** 1, so no note is left with no length |
| Graces with nothing to grace | before a rest: refused at the grace. Inside a tied note (`c-{d}c`): refused by the expander, at the grace (§4.12: the two are one note) |
| Notes past the limit | `Limits::notes` (design §5.4) holds for the notes **performed**, graces and ornament steps counted, not only the expander's written ones: past it, the piece is refused at the written note whose ornament or grace crosses it |
| An extended trill on a rest | `!trill(!` or `!trill)!` on a rest is refused by the expander, at the mark (a rest has no ornament; other decorations on a rest are ignored, §4.4) |
| An ornament's neighbours | the scale degrees below and above the note, in the key in force with the bar's accidentals as they stand at the note, transposed with it: the expander keeps them on each `ChordNote` (`lower`, `upper`), and the performance refuses one outside MIDI's 0 to 127 when an ornament sounds it |
| Which ornament | `!trill!` `T`; `!mordent!` `!lowermordent!` `M` (main, lower, main: `[ornament].mordent`); `!pralltriller!` `!uppermordent!` `P` (main, upper, main); `!turn!` and `!invertedturnx!` (upper, main, lower, main: `turn`); `!invertedturn!` and `!turnx!` (lower, main, upper, main: `invertedturn`: a stroke through a turn inverts it, in common practice; ABC 2.1 states no equivalence for the two); `!roll!` `~` (main, upper, main, lower, main). On a chord, each note is ornamented with its own neighbours. Two different ones on one note are refused |
| An ornament's length | it fills the note's **sounding** length, its gate applied, so a staccato trill is a short trill. Its steps are legato, each sounding its whole step; a trill's count is the most whole steps that fit and end on the main note (from `"upper"`, an even count), the rest joining the last; a fixed ornament plays at its step and its last main note holds the rest; a note shorter than the ornament's steps (two for a trill from the upper note) has them shortened alike |
| An ornament's gain | each step takes the voice's level at its own onset (a trill under a hairpin swells with it), with the note's expression; an accent or an sfz is on its first step only |
| An extended trill | `!trill(!` to `!trill)!`, both marks on notes: every note from the first to the last, both included, trills as if marked `T`. It opens and closes in its layer; one inside another is refused |
| An arpeggio | on a chord (on the item or any of its notes): the notes enter `spread` apart, lowest first (unisons as written), each ending where it would have; the spread is shortened so the highest enters before the shortest note ends (at most the shortest's length over the number of notes). On a single note it does nothing |
| A slide | a pitch ramp on the note's first step, from `[ornament].slide.from` semitones to 0 over `over` whole notes, or the step's length if shorter. A `from` of 0 makes no ramp |
| An expression's note count | the written notes it reached: not the graces or an ornament's extra steps |
| Note order | by onset, channel, pitch, then the place written and the length; the id is the index |
| Where a refusal is placed | in the file and line that caused it: a voice with no `[[voice]]` at the score's `V:` field that first names it (its first bar when the score has none); a lane point that takes the grid past 2^32 at the point; the piece's length, grid, or rest at the `[loop]`, or with no loop at the tempo it starts in (the `[tempo]`'s `bpm`, else the score's first `Q:`) |
| Ranges | gains −60 to 12 dB (the piece's trim −24 to 12); an accent's and an sfz's 0 to 24; a hairpin's above 0 to 24; pans −1 to 1, a pan with its lanes too; gates above 0 to 1, exact (`"23/25"`, never `0.92`: a gate reaches time, and 16.16 fixed point would add 2^16 to the grid); `breath` 0 to 1 whole note; `fermata` 1 to 8; `[grace]`'s lengths above 0 to 1 whole note and its `most` above 0 and below 1; `[ornament]`'s steps, spread, and slide length 1/256 to 1 whole note, exact (the floor bounds the notes one ornament makes); `slide.from` −24 to 24 semitones; the loop's rest 0 to 60 s; `players` 1 to 32 ("Section players"); `gm` 0 to 127. Nothing is clamped |

### The score's dump

`dump::score(compiled, name, abc)` (`src/dump.rs`), design §7.5: the score's events and the
compile's report, as one text:

```
score fixture  tune 1  3 bars  length 5/4  5 s  loop from 1:1 rest 4 s  pass 8 s  gain 0.00
grid 100  base 1                                             D and B
tempo   0          period 4          bar 0:1                 each segment of the map
channel 1   B      pan 0.00  gain -3.00  players 4  gm 44
note    #1      1/4        +23/100     ch0   C4     60.0000   -13.00 dB  bar 1:1        @9:6
ramp    #3      gain  1/2        ..73/100     0.00 → 8.92     a note ramp, added to its note
lane    ch1     gain  3/4        ..5/4        0.00 → -60.00  bar 2:1   a channel's lanes, summed
expr    "sehr zart"  at 2  B  gain -4.00  notes 2            each expression, and how many notes it reached
replaced 0 1/4=60                                            a Q: a [tempo] replaced
ignored none
warning none                                                 or the parser's warnings, one a line
```

`Report::warnings` holds the parser's warnings (design §4.1); `compile_piece` fills it, and `perform`,
which starts from a Timeline, leaves it empty.

A ramp's tempo is printed as its segments, one a step, rather than design §7.5's one line.

### The performance's tests

- `perform/tests.rs`, by hand: each with its events typed in as fractions and fixed point
  (the values a line of a hairpin takes at a note's end computed apart, with Python's
  `fractions`): plain notes and the wire view; dynamics, an accent, an sfz; each gate, nested
  slurs, a tie under a slur's end, a breath; a hairpin between two marks, one with none at its
  end, a held note under one, a note sounding into one from before; an expression; lanes summed with a step; a `[tempo]` over two
  `Q:`; a fermata over two voices; design §7.3's worked example from the files (`B` = 351,
  10681/39 s); the loop after a pickup; a chord of unequal notes; the order; a dynamic in an
  overlay; a piece restating a default; the query; the dump (an `insta` snapshot on top). The
  *Vorspiel* with a stand-in performance, the death music with its performance (each timpani
  roll one held note), and the tavern's set are core's `content/music/pieces_tests.rs`.
- `perform/ornament_tests.rs`, by hand, the same way: a grace in each row of design §6.2's
  table (before, first of its voice, after a rest, longer than `most` of the note before,
  shortened alike on its own note), `takes = "on"`, an acciaccatura, grace lengths and a grace
  chord, the gate on what the graces left, a grace after a tie, graces beside a breath, a grace's
  level; a trill, its neighbour in a flat key and after a bar's accidental, one from the upper
  note, one that does not fill its note, one over a gated length; a mordent, a pralltriller, a
  turn, an inverted turn, a roll, a turn on a note shorter than its steps; an extended trill; an
  arpeggio; a slide; an accent on an ornament; graces and a trill together. `ornaments.rs`'s own
  tests check the steps and the arpeggio's delays alone.
- `perform/errors_tests.rs`: every refusal by a fixture that names its file and line.
- `perform/proptests.rs` (design §15.3), over generated scores with marks, ornaments, and
  graces and generated performances: every NoteOn has one NoteOff, later; nothing falls off either end and every
  length is above zero; the lists are sorted and the ids dense; every ramp inside its note; each
  channel's lanes cover the piece; the tempo map covers it and every time is on its grid; the
  queries over a cut of the piece, joined, are the list; transposing moves only pitches; doubling
  `L:` changes nothing; the printed tree performs the same.

## Notes and the player

Design §9 is built in the synthesiser, `crates/ascmearc-synth` (whose own rules hold: `libm`
only, no allocation once made, the same bits everywhere). The timed score and the cursor
drive it ("The timed score").

| Where | What |
|---|---|
| `sound.rs` | `Sound::root`, a key number (60 middle C, 0 to 127); `key("F#3")` reads the files' pitch names (`C-1` to `G9`, a `#` or a `b`); `PatchLimits` (`layers`: 2, ceiling 4) |
| `check.rs` | `validate_patch(sound, limits)`: everything `validate` checks but the layers' `hold` and the whole length; a `root`, one variation, no `jitter`, `limits.layers` layers, and dry and unplaced (no layer `pan`, `echo`, `reverb`, `lfe`: `Problem::NotInPatch`; a `unison.spread` is the patch's own image, "Stereo sections"). A jump may fall as late as a hold of 4 s would reach |
| `note.rs` | `NoteVoice<N>`: the streaming voice's layers (`voice.rs`'s `LayerVoice::note`) over `N` lanes, each lane's band's top and DC blocker, and the tail's fade, all in `f64`; `Note`, a note of one lane or two, chosen when it is made (`note::stereo`); a note's tail in seconds, samples, and whole microseconds (`tail_seconds`, `tail_samples`, `tail_us`, the last the voice count's) |
| `lanes.rs` | the frame of `N` lanes, and `place`: a note's lanes onto the player's two channels |
| `section.rs` | section players ("Section players"): `Players` (the mix's numbers), `soloist` (a patch as one instrument), `width`, `share_db`; who a player is (`Musician`) and how it enters a note (`Entry`) |
| `player.rs` | `Player`, `Setup` and `Patch` (the patch's level in dB is given, not measured: `level.rs` measures it), `Start` (its `players` and its `section`'s seed), the `Tables` trait and its `Ramp` records, `NoTables` and `Player::note` (a note by key, seconds, and gain, with no tables: `level.rs` and the doctest play one), the grid (`GRID`, 32); `NOTES` (128) and `VOICES`, the pool's ceiling (every note a full section: 4 096) |
| `level.rs` | `Level`, a patch's level measured in steps ("The patches' level" below): `Level::new(sound, reference, window)`, then `step` until it gives the level in dB (`measure`, every step at once); `LEVEL_RATE` (48 000 Hz) and `STEP` (4 096 frames). On the set-up thread only: music's build calls it, and so can anyone who builds a `Setup` without music (#2425) |
| `control.rs` | `Pitch::scaled` (a ratio before the speaker's steps snap it), `Envelope::note` and `release_at` |

### Decisions the design leaves open

| What | As built |
|---|---|
| A note's envelope | the rise, held at full, until the note's end (`length / rate` seconds into the note, less the layer's `at`); then the fall from the gain the rise reached. A layer whose `at` is at or after the note's end is silent |
| A move with no `over` | runs for the note's length; a layer with `repeat` keeps one repeat, as in a sound |
| Transposition | a pitched layer's pitch times `2^((pitch − root + pitch ramp) / 12)`, the ratio on the grid; a noise's clock is not moved, and neither are the filters |
| A ramp record | `from` and `to` in samples (a note ramp's of the note's life, a curve's from its pass's origin, below zero in the lead), `start`, `end`, and its `Param` (`Gain`, `Pitch`, `Pan`). The records of one param are one line over the note's life or the pass: before the first its `start`, between two the last begun, after the last its `end`. A note's ramps are one list, sorted by `from`, both params in it; a channel's gain and pan are two |
| A ramp's units | gain in dB and pitch in semitones, added to the note's own; the channel's gain in dB added too; pan −1 to 1. The gain is `exp(dB × ln 10 / 20)` and the ratio `exp2(semitones / 12)` at each grid point, and both are drawn straight between |
| The pan | constant power; 0 is `√½` in both ears, and −1 and 1 are exact silence in the other ear (`cos` of a quarter turn is not quite 0). A note of two lanes is placed as the mixer places a stereo buffer at width 1: its left lane times the left gain and its right lane times the right, a balance; with Mono, its mid, `(L + R) / 2`, times `√½` in both ears (width 0) |
| When a note is let in | on its own sample, as the block renders: `start` holds it (up to `PENDING` times `voices` of them), and the block is rendered in spans between the notes' samples. Who is sounding and who gives way then do not depend on where blocks are cut |
| Stealing | with `voices` sounding, the one whose level is least gives way (its grid gain times its loudest layer's envelope; a note not yet begun is never the least), the oldest of equals; it falls straight to zero over `steal_fade` from the newcomer's sample. The pool has `voices` places for voices sounding and as many for voices falling; a note that finds none free is not played |
| A note started at an age | its oscillators' phases are the turns their opening pitch, at the ratio of its first sample, makes in that time; noise, filters, and the DC blocker start from rest |
| `release_all` | every note's end is now: each layer falls from where it is, and notes not yet begun are let go |

### Tests

`patch_tests.rs` (the pitch names; `validate_patch`'s every refusal; a four-minute drone's
hold); `note_tests.rs` (a note is its sound with the `hold` set to its length, within the
`f32` the sound adds its layers in; a sweep with no `over`; a short note's fall; `release`; a
note at an age against the uninterrupted one); `player_tests.rs` (every key's pitch within a
cent at 48 kHz, by zero crossings, and four other rates; the length and the tail to the
sample, zero at both ends, at eleven rates from 8 000 to 768 000 Hz; a four-minute note; a
gain ramp's level at its ends and at a cut within 0.1 dB; a pitch ramp; a channel's curves
read from each pass's origin, bit for bit; the pan; any cut into blocks gives the same bits,
with voices giving way, at every rate; a reset; the sum's order; the stealing rule; a note of
the lead before its origin; two lanes of a centred section are its one lane, to the bit,
through every stage at three rates; a spread section's ears differ and are together as loud as
the centred one's, a hard-left channel silences its right lane, and Mono hears its mid; and
golden hashes of single notes, one of them two lanes, at 44 100, 48 000, and 96 000 Hz,
`snapshots/ascmearc_synth__player__tests__single_notes_render_to_the_same_bits.snap`; the busy
piece every cut into blocks is held to has a two-lane patch); `section_tests.rs` (a note of
16 players is 16 voices, and a smaller pool plays as many as it has places for; any cut into
blocks gives the same bits with sections, one of them resumed at an age, at three rates; a pass
later is the same bits; a section at 4, 8, and 16 players is as loud as its unison form within
2 dB; a section with no width is the same in both ears, a wide one is not and leans neither
way; each player its own musician, seats even, tunings in range and apart; a player is the
patch with no copies). Every sample the player puts out
in them is checked finite and never subnormal. `tests/no_alloc.rs` holds `start`, `render`,
`set_mono`, `release_all`, and `reset` under `assert_no_alloc` at 8, 48, and 768 kHz, with a
two-lane patch and sections of five players among them.

**What the pool costs** (`tests/pool_cost.rs`, ignored by default; `cargo test -p
ascmearc-synth --release --test pool_cost -- --ignored --nocapture`): 80 voices of a two-layer
patch (a saw through a moving resonant low-pass and a pulse), every one sounding with a gain
ramp and a channel's gain and pan curves, in blocks of 256 frames. The fastest of many short
slices is taken, so a machine busy with other work measures what it does when it is not
interrupted. On an Apple M5 Pro core (release, 2026-12-02, before #2451; "The budget counts
cost" has the measurement after):

| Rate | ns a voice-sample | 80 voices: a core's share | Half a core: voice-samples a second |
|---|---|---|---|
| 48 000 | 40.5 | 16% | 12 340 000 |
| 192 000 | 38.7 | 59% | 12 920 000 |
| 384 000 | 38.7 | 119% | 12 930 000 |
| 768 000 | 38.7 | 237% | 12 940 000 |

So design §10.5's `budget` (half a core) is 12 000 000 voice-samples a second, the starting
number, confirmed: the *Vorspiel*'s 62 voices play as they are up to 192 kHz.
`the_full_pool_of_brass_and_winds_costs` measures the same patch with every brass and woodwind
field at once, its worst case (docs/design/synth-orchestra/brass-winds.md, "What holds it").

The test measures two more patches after that one: the same with its saw a section of six
copies in unison, and a plucked string (docs/design/synth-orchestra/strings.md). Measured back to
back with the first under other builds (load 20 to 30, so read the ratios): a section costs 1.3
to 1.6 times the two-layer patch, a plucked string 0.35 to 0.45 times.

**One lane's speed** (#2459). A frame of lanes, `[f64; N]`, passed by value through a call that
is not inlined goes in integer registers (Rust's ABI for a small array), so every sample paid
moves between the two register files, and the two widths' code changed what the compiler
inlined (a pluck's `tick`, a section's copies, a bank's partials, a breath: each now with two
callers). So the stages filter their lanes in place (`Filter::lanes`, `Bright::lanes`,
`Formants::lanes` take `&mut [f64; N]`), a layer's work is one call that writes its lanes
through memory (`LayerVoice::sample_into`, never inlined; `settled` likewise), and the leaves
are inlined by force (`Loop::tick`, `Copies::lanes`, `Bank::sample`, `BreathVoice::tick`). The
size of a place (the two-lane note's) was not it: boxing the two-lane variant changed nothing.
Measured as #2459 asks, the code before #2451 and this alternated three times on the Apple M5
Pro (release, 48 kHz, ns a voice-sample, load 4 to 10): the planning voice 40.0 to 43.1 before
and 41.2 to 41.6 after, its saw six copies 49.3 to 54.4 and 50.0 to 52.0, a plucked string
14.7 to 15.4 and 15.5 to 16.4 (a pluck, the cheapest voice, still about 5 % over, 0.7 ns). The
bits are unchanged: every golden hash.

### The budget counts cost, not voices

A voice of two 16-partial banks costs nearly four times the planning voice, a string section a
third more, a clarinet half (#2304, the integrator's decision for M4b). So `[music].budget`
(design §10.5, §11.5) is in **planning voices** a second (the voice above, which it was set
from, half a core), and a piece spends it by its **cost**: the voice count's sweep with each
note weighed by its patch's cost (`voices::cost`, over the same closed intervals and
around the turn alike, so it bounds what the player's voices weigh on any sample at any rate
by the count's own argument). The rate a piece is timed at is chosen with `cost × rate ≤
budget` (`timed::choose`), so the budget stays honest at every rate. A budget of `u64::MAX`
turns the hold off (`PlaybackLimits::budget`): no piece that packs costs that much at 768 kHz,
so every piece plays at the device's rate.

- **The cost of a patch** is `ascmearc_synth::cost` (`cost.rs`): in thousandths of the planning
  voice as measured (`UNIT`), a voice's own work and each layer's stages, each at its worst
  (every partial sounding, every unison copy, a moving corner and `bright` working their
  coefficients every sample, a saw's or pulse's pitch moving every sample, as a vibrato or a
  scoop makes it), and for a note of two lanes ("Stereo sections") its second lane and each
  stage's second state; a section's player is `cost::player` (its soloist and `PLAYER`, its
  drift and seat). Integers: a fact of the data, the same on every machine. Each price is
  its stage measured alone; stages overlap in the processor, so their sum is an upper bound,
  and the planning voice itself is priced at 1.410 (#2451 re-based the unit: its moving
  low-pass had been priced as a fixed one, and the planning voice at exactly `UNIT`;
  `cost_tests.rs`).
- **Packed with the piece**: `pack` writes the cost beside the peak (`PackedPiece::costs`);
  `PackedPiece::read` refuses a cost outside the peak times its lightest and its heaviest
  channel's weight, so damaged bytes cannot slip past the budget by more than the patches differ.
- **Calibrated** by `tests/pool_cost.rs` (`--test-threads=1`): `the_stages_cost` measures each
  stage alone, `the_shipped_patches_cost` each patch of the files `PATCHES` names (`PATCHES=$PWD/assets/data/sounds/music.toml:$PWD/assets/data/sounds/organ.toml`:
  the crate's tests read nothing outside it unless told to, #2444) beside the model, which is at or above every one. On an Apple M5 Pro, 18 cores, on a quiet machine (load
  about 3; release, 48 kHz, 2026-12-02, #2451; the planning voice 42.9 ns):

  | Patch | Measured, in planning voices | The model |
  |---|---|---|
  | violins, violas, cellos (five copies spread over two lanes, a vibrato, three formants, a breath, `bright`) | 1.58 to 1.59 | 1.930 |
  | basses (four copies, two lanes) | 1.32 | 1.725 |
  | the other brass (`bright`, a scoop, a breath, a formant) | 0.89 to 0.90 | 1.325 (the scoop's pitch priced as moving all the time) |
  | horn (the brass's stages, its saw two copies) | 1.02 | 1.385 |
  | flute, piccolo | 0.73 to 0.74 | 0.870 |
  | oboe, cor anglais | 0.75 to 0.76 | 1.155 |
  | clarinet, bass clarinet | 0.59 | 0.695 |
  | bassoon (its saw two copies) | 0.80 | 0.830 |
  | harp (a pluck) | 0.41 | 0.490 |
  | timpani (two banks, ten partials) | 2.41 | 2.920 |
  | portative (`organ.toml`: two banks, six partials, a breath; measured alone, load about 14) | 1.14 | 1.880 |

  The stages alone (`the_stages_cost`, the same machine): a sine voice 0.42 of the planning
  voice, each copy 0.055, a partial 0.20, a fixed corner 0.073, a moving one 0.39 and `bright`
  0.33, a formant 0.07, a vibrato on a saw 0.28; a second lane 0.076 for eight spread copies,
  and 0.035 a fixed filter's second state, 0.064 a moving one's, 0.071 `bright`'s.

  The shipped pieces cost 77.735 (the *Vorspiel*, 63 voices) and 109.895 (the death music, 94)
  planning voices: with the budget at 12 000 000 both play as they are up to 96 kHz, and are held
  above (`cargo xtask music --check` prints the table). Re-measured at the same time, the
  pool of planning voices takes 44.1 ns a voice-sample at 48 kHz (43.0 at 768 kHz), so half a
  core is 11 300 000 to 11 600 000: the budget's 12 000 000 stays, with the model's sum of
  stages pricing every patch above what it measures.

### Stereo sections

A string section is one voice a note, its copies in unison, and its channel's pan places it
(design §9.3). With `unison.spread` (#2451) a patch's copies are spread across the section's
own width: the note is **two lanes** (`lanes.rs`), each copy made once and added into each
lane at its pan's gains, the lowest left, and every stage after the oscillator (the filters,
`bright`, the formants) runs on each lane with a state of its own and the coefficients worked
once. The player places the two lanes on the channel's pan as a balance ("Decisions the design
leaves open", the pan), so the section keeps its seat and has a width of its own; Mono hears
its mid. A patch with no spread is one lane, the same bits as before lanes (every golden hash
held: the synthesiser's, the single notes', and the music check's fixture); a sound's spread
layer is the same mechanism, its two lanes its two ears (it used to be rendered twice, once an
ear). The shipped strings spread a little (violins 0.35, violas and cellos 0.3, basses 0.25),
narrow enough that a section does not reach into the seats beside it.

### Section players

A section of the orchestra (#2451) is written in the performance file as `players = N` on its
`[[score.voice]]` (1 to 32; the score's `Channel::players`, packed with the channel): each of its
notes is played by `N` voices, each a player of its own (`section.rs`), rather than one voice of
unison copies.

- **A player** is the patch as one instrument, `section::soloist`: every layer's copies folded
  into one, so one lane, with its own filters and envelope. It sits at its own **seat**, player
  `k` of `n` at `width × (2k / (n − 1) − 1)` from its channel's pan, `width` the patch's widest
  `unison.spread` (the section's width its copies would have had); the seat is added to the pan
  at each grid point.
- **Who a player is** (`Musician`), drawn from its section's seed (the channel's index) and its
  seat, so the same player plays every note alike: a tuning and a slow drift of it, both cents
  on the pitch at each grid point (the drift a sine of the time since the pass's origin, so a
  pass is the pass before it), its vibrato's rate and depth (the patch's, scaled, `Vary`), a
  level, and a brightness (a dynamic offset, which a layer's `bright` follows). **How it enters
  a note** (`Entry`), drawn from the note's seed and the seat: a few milliseconds late (it ends
  with the note; its ramps keep the note's time) and its vibrato's phase. Its noise is its own:
  the note's seed and the seat.
- **As loud as one voice**: each player is `1 / √n` in power (`share_db`), as unison copies are,
  so every tier plays at one level (the music check's tiers are within 0.2 LUFS of each other).
- The numbers are the mix's `[music.players]` (`data/sounds/mix.toml`, held to
  `section::Players`' ranges by the sound loader), packed with the piece and the timed score.

**The Music quality setting** (`docs/dev/settings.md` "Sound") picks how many of a section's
players play: the mix's `[music].quality` gives each **tier** a share of the written players in
thousandths, rising (`[0, 250, 500, 1000]`: Low, Medium, High, Max). A share of 0 is the
**unison form**, one voice a note with its patch's copies, the bits of a piece with no
sections; another is that share of the written players, rounded, at least 2
(`packed::players_at`). `pack` prices each tier (`PackedPiece::costs`: the cost sweep with each note
weighed by `packed::weight`, its players times `cost::player`, the soloist's cost and a player's
own work), and `timed::tier` chooses: **Auto** (the default) the highest tier whose cost fits
the budget at the device's own rate (Max too, when it fits), else the lowest held to the
budget; an explicit tier is held to the budget like any piece (a lower rate when it is past
it), but **Max**, which plays every written player at the device's rate whatever it costs. The
timed score keeps the tier and each channel's players at it; its exact peak counts every player
(`Peak`, each note as many voices as its players), and that peak is the player's pool.

The quality travels with each piece's `Load`: the client sends `ascmearc_music::request`
(the quality's byte, then the packed piece), which the desktop's maker and the web's worker
read back (`requested`); another Music quality stops the music, forgets the pieces, and loads
them again, as another content does ("The title's music"). On the web a stream must fit a third of the worklet's `STREAM_ROOM` (24 MiB for three): the worker builds a piece whose stream would not a tier lower, down to Low, which always fits (the owner, 2026-12-02: the music is never silent for want of room), so a page plays the highest tier that fits at its rate and says so in the Settings help line (docs/dev/client.md "The web's output"). The desktop plays what was asked.

Written sizes (Wagner's orchestra, 16/16/12/12/8): the *Vorspiel* plays its string voices
single (no divisi in the transcription), so Vl1 16, Vl2 16, Br 12, Vc 12, and the basses' two
lines 4 each; the death music divides its seconds (two notes), violas, and cellos (up to four),
so Vl1 16, Vl2 8, Br 3, Vc 3, CB 8 a note. At 48 kHz the *Vorspiel* costs 77.7 (Low), 106.2,
148.0, and 239.1 (Max) planning voices, the death music 109.9, 124.5, 136.2, and 180.5: both
fit the budget at every tier up to 48 kHz, so Auto plays Max there, Medium at 96 kHz, and Low,
held, above (`cargo xtask music --check` prints the table). Max at 96 kHz is past the budget
by about twice; on the measured core that is still under a core ("What the pool costs").

### A plucked patch's memory

A pluck's delay line is sized from its `lowest` (design synth-orchestra/strings.md), and the
player holds the longest any patch needs for each of its places (twice its voices). The harp's
`lowest` is 60 Hz (its lowest note is 69 Hz): at the 192 kHz a piece is timed at most, 3 204
samples a line, 3 MB for 240 places; at the 20 Hz default it would be three times that, and 37 MB
at 768 kHz.

### Rendered ahead

On the desktop the music is not rendered on the audio thread (#2451, the owner's design of
2026-12-02): the engine's set-up thread wraps each stream in a reader of a lock-free ring that
a render thread keeps the mix's `[music.ahead].lead` (300 ms) ahead of what is heard
(docs/dev/client.md "Rendered ahead" has the ring, its priming, a dry ring, the mark, and the
controls), and the stream's voices are rendered there on several threads. The web renders on
its worklet as before, one thread, with the same code.

- **Groups** (`crates/ascmearc-synth/src/crew.rs`, `player.rs`): a player's places are kept in a
  fixed number of groups, place `p` in group `p % groups` (the places a pool fills first are
  the low ones, so every group gets its share). Between two notes' samples the player lets
  notes in and voices go, as ever, and hands a `Crew` the span to render in every group; then it
  adds each place's samples of the span into its sums **in the order the voices started**. A
  player of one group renders straight into the sums (the code as it was); one of more writes
  each place's samples apart (`Group`'s `sums`, 4 KiB a place) and the player adds them: the
  very additions, a silent frame adding a zero, which changes no sum (a sum begun at `+0` is
  never `−0`). So a piece is the same bits for any number of groups and whoever renders them.
- **Crews**: `InTurn(n)` renders the groups one after another on the caller's thread (`InTurn(1)`
  is every player's unless it is given another: the offline rendering, the web, and a stream
  on the audio thread). `ascmearc_music::Band` (`crates/ascmearc-music/src/band.rs`) is the
  desktop's: `threads − 1` helper threads, each sent its fixed group (group `k`, helper `k`)
  over a channel at each span and waited for, the first group rendered by the caller; an idle
  group is not sent. A band is a handle shared by every stream made with it, so the helpers are
  a fixed number. A helper, and the caller waiting for the groups, spins 50 µs for its next
  message before it sleeps (a span's groups follow each other within microseconds while a
  stream renders; a sleeping thread takes tens of them to wake), **but not between two
  blocks**: once a stream has rendered its block it tells its crew to rest (`Crew::rest`), and
  until the next span a helper sleeps at once (the next block is a millisecond or more off; a
  spin after every block was most of a band's cost, "Measured" below). It waits on its
  helpers, so it is only for a stream rendered ahead: the engine tells the makers their threads
  (`StreamMaker::threads`) only when it renders ahead.
- **How many threads**: the host's are the cores less `[music.ahead].spare_cores` (2), at most
  `most_threads` (8), at least 1 (`crates/ascmearc-audio/src/streaming.rs`); the render thread renders the first
  group itself, so `threads` counts it. **A stream uses as many of them as its piece costs
  budgets** (`TimedBuilder::budgets`: the tier's cost at the rate it is timed at over `[music].budget`,
  rounded up), at most the host's: a piece within the budget (every built-in piece at every
  tier up to 48 kHz) is rendered on the render thread alone, Max at 96 kHz on two. A thread
  more than the work needs only spins: the *Vorspiel* at Max on 8 threads cost 42 % of a core
  against 18 % on 1 ("Measured").
- **The maker** (`crates/ascmearc/src/audio/makers.rs`) renders a stream of one thread in turn
  (`InTurn(1)`), and makes the band of the host's threads when a stream first needs more than
  one, each such stream on a handle of it limited to its piece's budgets (`Band::limited`; the
  helpers it does not use sleep). The band is made with the host's `start`
  (`Band::with_start`), so its helpers run at the render thread's priority (docs/dev/client.md
  "Their priority").
- **The budget is unchanged**: `[music].budget` is still half a core of the planning voice, and
  Auto still chooses by it at the device's rate, so the tiers a device plays are what they
  were; the threads are headroom under it (Max at 96 kHz, past the budget by about twice, is
  spread over them).
- **Measured** (`cargo xtask music --bench-ahead`, 2026-12-02, the owner's Apple M5 Pro, 18
  cores): the *Vorspiel* at Max (173 voices at its peak) from the middle of its first pass at
  48 kHz, blocks of 256 frames (5.3 ms) begun on the audio clock for 20 to 30 s. **The audio
  thread's block**: 880 to 1 035 µs on average (1.3 to 1.7 ms at the 99th percentile, 3.7 ms at
  most) rendered on it, against 3.8 to 4.8 µs (6 to 12 µs at the 99th percentile) read from the
  ring: about 220 times less. **How fast a band renders it**, as fast as it can: 5.8× real time
  on 1 thread, 11.1× on 2, 20.5× on 4, 24.7× on 8. **Starved**: with twenty busy loops on the 18
  cores (load 42), 30 s on 1, 4, and 8 threads each ran dry **0** blocks. The music check's
  goldens rendered by bands of 1, 2, and 8 threads are the hash file's, to the bit
  (`--threads`), in 116, 94, and 68 s against 206 s for the first run (with its build).
  **What a band costs** (#2471, the process's CPU over 6 s while it renders ahead, the bench's
  `--threads N` band): Max at 48 kHz 18 % of a core on 1 thread, 18 % on 2, 42 % on 8; Low 5,
  11, 29 %; a dev build (its workspace crates at `opt-level` 1) Max 24, 27, 59 %. The threads
  past what the piece needs spin between its spans, so a stream takes only its budgets' worth
  ("How many threads").
  **One group costs what it did**: `tests/pool_cost.rs` at 48 kHz, main and this code
  alternated twice, ns a voice-sample: the planning voice 40.0, 40.8 against 40.3, 40.1; six
  copies 50.4, 50.1 against 48.9, 49.1; a pluck 15.0, 15.0 against 15.2, 15.3.
- **Tests**: `player_tests.rs` `groups_do_not_matter` (the busy piece, its notes giving way and
  as sections of five, some finding no place, at 8 to 96 kHz in 2, 3, 8 groups, a group a
  place, and more groups than places, in any cut into blocks: one group's bits);
  `band_tests.rs` (a band of 1, 2, 3, and 8 threads plays a single thread's stream to the bit
  at every tier, over the loop's turn, from a mark, at a held rate, and two streams sharing a
  band); the synthesiser's no-allocation test renders three groups in turn; and
  `cargo xtask music --check --threads N` renders every golden with a band.

### The hall

Music on surround speakers as a multichannel classical recording has it (#2452): the
orchestra stays in front, the stereo stream it always was, and the rear speakers carry the
hall. Music only; the effects never write the rears.

- **Opt-in through data**: a piece's performance says `hall = true` in its `[play]`
  (`Playback::hall`), and the mix's `[music.hall]` (`data/sounds/mix.toml`) gives the room, in a
  sound's room's numbers and ranges (`size`, `decay`, `damp`, `mix`, `width`; `Hall::check`,
  and the sound loader holds the mix to them). The loader gives `pack` the mix's hall
  (`PlaybackLimits::hall`), and `pack` plays it in a piece that asks; a piece that asks for a hall the
  mix has not is refused (`Refusal::NoHall`), a load error at its `hall` line. The hall travels with the piece (`PlaybackLimits::hall`: packed after the players' numbers, a
  byte and five `f64`) and in the timed score's header. The *Vorspiel* and the death music have
  it; the tavern set has none (its organ is placed in the world, #2457).
- **The hall** (`ascmearc_synth::Hall`, `space.rs`) is a sound's wide room: two
  Schroeder/Moorer rooms of the room's two sets of lengths, fed the front's mid, each rear
  taking its own room's answer (and, under `width` 1, some of the other's), the answer alone
  with nothing of the dry sound, flushed under the filters' `TINY`. So the rears are the late
  answer of the hall, decorrelated from each other and not a copy of the front. At the shipped
  `size` 2.5 its first answer comes 63 ms after the sound, and `damp` 5 kHz darkens it.
- **The stream** (`MusicStream`): a piece with a hall has **rears**, four samples a frame (the
  front's left and right, then the hall's), the hall run at the timed rate before a hold repeats
  the frame. **The front is the bits of the piece without a hall** (`render` is the front; the
  music check's front lines did not move). A piece with no loop ends after the hall's tail
  (`Hall::tail`: its longest path and its `decay`); a reset clears the hall; a stream resumed
  from a mark starts its hall from silence, which fills within its first answer.
- **Where it runs, and why there**: in the stream, on whatever thread renders the stream, not
  in the mixer. The engine never knows a sound (its maths is `cos` and `sin` alone, and its
  mixer holds no delay line), and the hall is the synthesiser's room. Rendered ahead, the hall is
  rendered with its notes on the render thread and the ring carries the rear pair, four
  samples a frame, its memory twice a stereo ring's (docs/dev/client.md "Rendered ahead"); the
  audio thread only copies it out. On the web it renders on the worklet with the rest of the
  stream, its lines in the stream's own room.
- **What it costs**: `the_hall_costs` in `tests/pool_cost.rs` (ignored; run as the pool's
  measurement is): 16 to 17 ns a sample at 48 and 192 kHz on the Apple M5 Pro (release,
  2026-12-02, load about 15), under half the planning voice, once a stream; the budget does
  not price it: against `budget`'s 12 000 000 voice-samples a second that is under 0.2% at a
  timed rate of 48 kHz and under 1% at 192 kHz, far less than a tier's step.
- **The speakers** (docs/dev/client.md "The engine's mixer", `crates/ascmearc-audio/src/layout.rs`' table): the
  rear plane goes to the surrounds on quad and 5.x, to both pairs × √½ on 7.x, and where there
  are none (stereo, 2.1, mono) it is folded into the ear of its side × √½ (−3 dB). So **on
  stereo a piece with a hall is its front and the hall folded in**, the one stereo change, and
  intended; a piece without a hall, and every effect, is the bits it was. The first 60 s of the
  *Vorspiel* (`cargo xtask music --surround`, 48 kHz, Max): the front −28.3 LUFS, the rears
  −36.3 LUFS (8.1 dB under it), the stereo fold −27.9 LUFS (0.4 LU up); the rears correlate
  −0.03 with each other and −0.05 and 0.13 with their side's front.
- **Tests**: `hall_tests.rs` (the front is the piece without a hall to the bit at three rates;
  the rears the same in any cut into blocks and repeated under a hold; a reset; a piece with no
  loop ending after the hall's tail; the hall packed and timed, a damaged one refused; golden
  hashes of the front and the rears at three rates); `space_tests.rs` (the hall is the wide
  room's answer to the bit, its rears apart and falling in their decay, quiet by its tail,
  cleared to new, its numbers' ranges); the no-allocation tests with a hall, held too; the
  engine's layout and ring tests (docs/dev/client.md); and the music check's `hall` lines.

## The export

`src/midi/` is design §13: `midi::smf(&Score, bars)` and `midi::clip(&Score, bars)` give the
bytes of a Standard MIDI File (format 1) and of a MIDI 2.0 Clip File (`.midi2`), or an `Error`
that names its place as the dump does. `bars` is the bar map (`Report::bars` for a compiled
piece): the time signatures come from it, and the places are named by it; a score made without
bars passes `&[]`, and gets no time signatures. Pure functions; `cargo xtask music --midi` writes the files to
`target/music/` (`docs/dev/cli.md`). Never read by the game, never committed.

| Module (`src/midi/`) | What |
|---|---|
| `mod.rs` | `Error`; the clock; the conductor's tempos and meters; a channel's controls and a note's ramps, stepped each 1/32 note; a ramped note's peak |
| `level.rs` | dB to velocities and volumes by `v = max × 10^(dB / 40)`, the standard's §4.14 velocities' curve and General MIDI's volume curve, in integers (a table of `2^(−2^−i)`); pans |
| `smf.rs` | the `.mid`: a conductor's track and a track a voice; lanes (spare channels) |
| `clip.rs` | the Clip File, each message's layout with its section of M2-116-U and M2-104-UM |

**Exact time.** Ticks a quarter note are the least common multiple of the denominator of every
time in the file (notes, ramp steps, tempo segments, bars, the end), in quarter notes. Past
what the header holds (a `.mid`'s 15 bits, a Clip File's 16) the export is refused, naming
the note or the place: a time is never rounded. Only a tempo is: a Set Tempo is whole
microseconds (a `.mid`) or tens of nanoseconds (a Clip File) a quarter note, rounded to the
nearest, halves up.

**What each format holds**, beyond design §13.1's table:

| Question | Answer |
|---|---|
| Levels | a note's velocity from its gain; a channel's volume (controller 7) from its gain, the piece's trim, and its gain lane; both by the curve above. A level above 0 dB is held at the format's top |
| A note's gain ramp that rises | the volume cannot rise past its full value, so the note's velocity carries the ramps' peak and the ramp is told as a volume falling from it: the sum is the note's level at every step |
| Pan | −1 to 1 as 0 to 127, 64 the centre (a `.mid`); 0 to 2^32 − 1, 2^31 the centre (a Clip File) |
| Meters | a time signature where the bars as played change it: a bar's length as played (so a pickup is a short bar) over its meter's denominator, or the smallest power of two above it that makes the count whole, at most 2^7; free meter, none |
| The loop | not exported: the file is one pass |
| `.mid` channels | each voice its own, in order, channel 10 skipped; a voice takes a **spare channel** for a unison (two of its notes of one pitch at once) and for a note with ramps of its own while another of its notes sounds; the moved note says why in a text event |
| `.mid` ports | a port is 16 channels (15, channel 10 skipped): past 15 in all, the voices fill port 0 in order, then port 1, and so on, each voice's track whole on one port and named by a MIDI Port meta event (`FF 21 01 pp`, RP-019); a file of one port has none. A voice of more than 15 channels, or more than 128 ports, is refused. The *Vorspiel*, of 37 voices, takes three |
| `.mid` pitch ramps | the spare channel's pitch bend, its range (RPN 0) the ramps' most in whole semitones, at least 2 |
| Clip File channels | a voice is a group and a channel, in order (256 in all) |
| Clip File notes | a pitch off the grid, and a unison's second note, carry the attribute Pitch 7.9 (rounded to 1/512 semitone) on the lowest note number free on the channel |
| Clip File ramps | Registered Per-Note Controllers: Volume (#7) and Pitch 7.25 (#3, the absolute pitch, exact: 16.16 shifted by 9), each set back at the note's end, as both persist on the note number. Not per-note pitch bend, whose range would need setting |
| Clip File layout | the header's Delta Clockstamp and DCTPQ; the tempo and time signature after Start of Clip (M2-116-U §7.1.1, §7.1.2), not in the header; a Delta Clockstamp before every message, of 0 for simultaneous ones; a gap past 2^20 ticks as full Delta Clockstamps each with a NOOP |

The specifications' text (M2-116-U v1.0, M2-104-UM v1.1.2) was read; their bit figures did
not extract as text, so each message's bit layout is as the specification's prose and three
open implementations that agree give it (AM_MIDI2.0Lib, cmidi2, ktmidi).

### The export's tests

- `midi/smf_tests.rs`: the round trip of design §15.3. `midi-msg` (MIT; `midly`'s Unlicense is
  not on `deny.toml`'s list) reads the `.mid` back: every note at its exact tick, of its length
  and pitch, on its voice's track; each tempo segment at its tick, its microseconds within
  half of one of the exact period's. By hand: a file's bytes; velocities; a unison's and a
  ramped note's spare channel; a lane; voices over two ports, and 37 (the *Vorspiel*'s count) over three; a pickup and a meter change; each refusal with its place.
- `midi/abcjs_tests.rs`: abcjs's MIDI (kept in each case's `.abcjs.json`) against ours, both
  read by `midi-msg`, for every corpus case with no mark and no grace note and not in
  `differences.toml`, performed with every gate at 1: the same notes, voice by voice. abcjs
  counts 480 ticks a quarter note, so a time off that grid must be within less than one of its
  ticks, and every other equal; two tuplet cases where abcjs's summed rounding drifts are held
  to the same pitches in order and every time within less than four of its ticks (`DRIFT`;
  they drift by up to three), and must still drift.
- `midi/clip_tests.rs`: a Clip File's words typed from the specifications; its content (read
  by `midi/read.rs`'s reader, written from the specifications apart from the writer) equal to
  the `.mid`'s; Pitch 7.9 for a unison and a quarter tone; the per-note controllers; a long gap;
  a regression snapshot of a two-voice piece. Our code reading our code: not an oracle until
  another reader of Clip Files exists (design §13.2).
- `midi/proptests.rs`: the generated pieces of the performance's properties (graces and
  ornaments among them) export to both, read back, and agree, with pitch ramps added too; or are
  refused for the clock, which is checked apart from the writer (the lcm of a subset of the
  file's times passes the limit). At least nine in ten of a fixed run export to each format.
- `midi/level.rs`: the curve against values worked out in 80-digit decimal arithmetic.

## The timed score

`crates/ascmearc-music` is design §10: between the score crate and the synthesiser, plain data
and plain functions with no thread, no ring, and no clock (M3b). It depends on the two and on
nothing else, forbids `unsafe`, and holds to the synthesiser's float rule (its `clippy.toml`
is the synth's list; it calls no `libm` function: the only float operations are IEEE 754's
own).

**The crate documents itself** (#2449): its README is the quick start (ABC to samples through
`pack`, `TimedScore::build`, and `MusicStream::render`; the whole piece with `render`), compiled
as doctests through `src/lib.rs`; the crate-level docs have the same quick start, the words it
uses (voice, lead, pass, turn, hold, mark, tier, budget, hall), and the modules; and
`examples/wav.rs` writes a tune in two voices to a WAV file with `std` alone (`[[example]]` with
`test = true`, so `cargo test` runs its test, which writes the file to the temporary
directory). Its rustdoc (`cargo doc -p ascmearc-music --features serde --open`, `missing_docs`
denied) cites no design section, issue, or game path, and says nothing of the game's threads
and seams: the engine seam's side (the controls as numbers, a `Mark` as two words) is
`ascmearc_sfx::music` (`docs/dev/audio.md`). The design's section numbers stay here.

| Module | What |
|---|---|
| `lib.rs` | `Error`, what went wrong by kind: `Damaged` bytes, an `UnsupportedRate`, a piece `OverBudget` at every rate it may be timed at, or an `Invalid` value or call (#2441) |
| `packed.rs` | `pack(score, playback, patches, limits)`: a `Score`, its `Playback`, the sounds its channels name, and the numbers (`PlaybackLimits`: `voices`, `budget`, `least_rate`, `steal_fade`, the patches' `reference` and `window`, the tiers' `quality` and the `players` numbers) to bytes, each tier's cost with them (`players_at`, `weight`), and the note ramps and lanes as `Ramp`s (what each moves a `RampParam`, one byte in both formats: 0 the gain, 1 the pitch, 2 the pan, the player's `Param` in order; `packed::KIND` 6 since #2431, when a lane's pan was 1), as plain integers (times in `1/D`, values in 16.16); `PackedPiece::read`, the one reader, which checks everything the timing and the player rely on (made of `reading.rs`'s bounded steps, which the build takes one at a time) |
| `clock.rs` | a piece's exact time at a rate: `N(t)` summed once at each segment's start, `at(t) = samples(S(t) − S(from))` (the score crate's one rounding), the tempo cuts inside a line; `Origins`, the loop's `O_0`, carry, `q`, `r`, `Q`, and the turn |
| `timed.rs` | `TimedScore<B: AsRef<[u8]>>`, the timed score's bytes (the layout is in the module's documentation), its reader `TimedScore::new` and the player's `Tables` over it; `TimedBuilder`, which makes it in steps (`Progress`), and `TimedScore::build`; `timed_size` (and `PackedPiece::timed_size`, for a piece read already), the one home of its size; `choose`, the rate and the hold (`TimedScore::rate_divisor`; `loop_start` and `loop_length`, where the loop begins and a pass's samples); `Quality` and `tier`, the tier, rate, and hold a quality asks; `request` and `requested`, a `Load`'s bytes ("Section players") |
| `cursor.rs` | `Cursor` (the crate's own), the walk and the turn; `Mark` (`Part`, frames, rate) |
| `stream.rs` | `MusicStream`: the cursor and a `Player`; `new`, `at` (a mark), `reset`, `render` (with the hold), `set_mono`, `set_pan`, `set_muffle`, `mark` |
| `render.rs` | `render(packed, (rate, quality), blocks, frames)`: the whole chain on one thread, what `cargo xtask music --wav` writes and every golden hash holds |
| `voices.rs` | the voice count (design §9.4, "The voice count"): `count(score, tails_us)`, the most notes that sound at once, for the piece and each channel, and where each is first reached; `cost`, the same weighed; `dump`, its text |

### Decisions the design leaves open

| What | As built |
|---|---|
| What the packed bytes hold | everything the build needs: the Score's tempo map, loop, channels, notes, ramps, and lanes; the patches (as a list of sounds, `ascmearc_synth::bank`); the loader's voice count; and `PlaybackLimits`, the numbers of `limits.toml` and the mix's `[music]` that timing and playing take. So `TimedScore::build(packed, rate)` takes nothing else |
| How the patches are stored (#2426) | the packed piece and the timed score hold them as the synth's list of sounds (`ascmearc_synth::bank`: `write` and `read`), which begins with its own version, `bank::KIND`; not as the effects' sound set (`ascmearc_sfx::set`, the game's crate, #2427), whose mix loudness and muffled renderings are the game's. So a bump of the sound set's `KIND` leaves `packed::KIND` and `timed::KIND` alone (`ascmearc-sfx`'s `set_tests.rs` holds that the set holds the list as it is); a change to a sound's fields bumps `bank::KIND`, which both formats carry inside them (2 since the game's mixer fields left the synthesiser's `Sound`, #2427: a patch carries no `category`). The bytes are made at load and never saved |
| The voice check at pack | `pack` counts the voices once (`fit`: `voices::count`, each channel's tail in whole microseconds, rounded up) and refuses a piece past `voices`; the loader runs no count of its own, and only places the refusal at its bar (core's `content/music/voices.rs`). The tail is the synthesiser's `tail_us` (`note.rs`, beside `tail_seconds`), the rounding's one home (#2431) |
| A note's gain | its own, its channel's, and the piece's trim, added in fixed point. A channel's pan is in its pan curve (its value plus the lane's; a channel with no pan lane gets one flat record) |
| **The bounds of a value** (M3a's review) | `PackedPiece::read` refuses a note whose gain, a note ramp's gain, or a gain lane's value is outside −240 to 60 dB (`packed::GAIN`); a pitch outside 0 to 127, a pitch ramp's outside ±48 semitones, a pan outside ±1. At the floor the gains a voice multiplies are 10⁻⁴¹, so no product is near a subnormal (an `f64` is normal to 10⁻³⁰⁸). `TimedScore::new` holds a timed score's records to the same ranges |
| A note's seed | the synth's slot seed of its patch's `seed` (or `id`) and the note's id |
| The patches' level | the synth's `level::Level` (#2425; the build only steps it): the root note, one second, rendered by a one-voice `Player` at 48 000 Hz, measured by the synth's running momentary measure over the two ears (`window`), and `reference − loudness` (held to the player's ±96 dB; 0 for silence). A centred note is √½ in each ear, which reads 3 dB under one channel |
| The exact peak | the voices on samples, half-open, `[O + at, O + at + length + tail)`: the lead and the first two passes as placed, and two passes at each turn's length (`q`, and `q + 1`); an end frees its place before a start on the same sample takes it: each sweep merges two passes' starts, which are in order already, with a heap of the ends sounding. A build past the pool fails |
| The steps | every step is bounded, so a piece at the notes' limit (a million) builds in steps under a millisecond (#2378's review; the ignored `the_longest_step_of_a_build_at_the_notes_limit` measures it: about 0.2 ms the longest, 37 ms in all, in a release build on an M-series Mac). `TimedBuilder::new` only checks the rate and keeps the packed bytes as given (`TimedBuilder<P: AsRef<[u8]>>`, so an `Arc<[u8]>` is not copied); the reading (`reading.rs`, the one reader `PackedPiece::read` runs to the end) parses each table 4 096 records a step and then checks them in the same order, so a damaged piece is refused with the same reason; then the rate and the hold are chosen (a piece with no rate in its budget is refused by that step), the tempo map summed, and the tables' sizes counted 4 096 a step; the timed score's bytes are zeroed a megabyte a step and each table written straight into its place: the notes and their ramps 4 096 records a step, a channel's curves 4 096 lines a step, a patch's measuring 4 096 frames a step (rendering, then measuring), the peak 4 096 voices a step; the last step writes the header, the levels, and the patches, and reads back only the layout (`TimedScore::new`'s full check is for bytes from elsewhere; a test holds that it passes every build) |
| How the cursor hands the player notes | in pieces of 64 frames, within which a compiled piece starts at most twice its pool (a voice lives at least its 7 ms tail, 56 samples at 8 kHz), well within what the player holds of notes not yet begun |
| A note whose sample rounds past the next origin | started before the turn, in order: the turn waits for the pass's last note |
| A resume (`MusicStream::at`) | the place is `samples(frames / rate)` at the new rate into the mark's part; the notes of that part whose life (length and tail) spans it are started at their age, on a player reset to that sample (`Player::reset_at`). A later pass starts as a piece with no lead (origin 0, carry `Q`); the tails of the pass before are not restarted |
| `reset` | the same piece again from its start. Putting another piece into the same place (design §10.3's `reset(timed)`, for the worklet) would replace the player's patches, which allocates. The worklet (M6) starts an idle stream of the same piece again with `reset` and makes a new stream for another piece in its message handler, never in `process()` (`docs/dev/client.md` "The web's output") |
| Damaged timed bytes | `TimedScore::new` checks the counts against the length, every index against its table, and every value against its range; a record asked for by an index past its table reads as a flat zero |

### The timed score's tests

`timed_tests.rs`: sample-exact placement by `O_k + at` (the pickup's lead, passes 0 to 2, the
first sound on the sample after the note's, at five rates to 768 kHz); tempo changes, tuplets,
and a fermata against a second implementation of `S(t)` at eleven rates; design §7.3's
ritardando's last sample at five rates; rates agree within half a sample; `timed_size` equal to
every build; a lane cut at the ritardando's steps; patch levels the same at every rate; the gain
bound; damaged bytes; design §7.3's bound (a piece at every limit times at 8, 48, and 768 kHz,
and one past each limit is refused by `PackedPiece::read`); and `choose` against design §11.5's table.
`stream_tests.rs`: the first pass is the second and the third (a lane to −60 dB, a pan lane, a hairpin to the end); the lead
played once; a tail across a whole turn is the only difference between pass 0 and 1, and across
a turn that is not whole each voice of pass 1 is pass 2's; blocks do not matter (generated cuts,
a hold of 1 and 3, cuts on the turn); a hold is repetition (2, 3, 4, 10); the turn does not drift
(a million passes against the closed form, and a carry of 0 that would); each pass of a piece
begins on `samples(S(from) + k × L)`; a piece with no loop ends after its last tail; a resume at
another rate and one in the lead; mono; a reset; and golden hashes at three rates
(`snapshots/ascmearc_music__stream__tests__short_fixtures_render_to_the_same_bits.snap`).
`proptests.rs`: over generated pieces (pickups, slurs, three tails, loops) at every rate the
loader's count is at least the exact peak, a pool of exactly the peak plays the bits of a pool
of 128, the player of that pool holds after each note is let in every voice the timed score
places there, and one of a voice fewer holds fewer wherever the peak holds with every life a
sample shorter (a voice is let go once its last sample is made): somebody gives way. Over
three passes, whose count equals the build's when they hold a turn of each length. It is
counted, not listened for: a voice that gives way may have nothing left to hear (its last
sample, exactly zero, #2384; a tail past its envelope whose residue changes no bit, #2389);
arbitrary bytes, and packed pieces and timed
scores with bytes changed, are refused or play clean. `tests/no_alloc.rs`: `render`, `set`, and
`reset` under `assert_no_alloc` at 8, 48, and 192 kHz, and under a hold of 3.
The mixed reference (design §15.4) is tested outside this crate, so that music's tests link no
GPL crate (#2432): `crates/ascmearc-worklet/src/mixed_tests.rs`, in the crate that already puts
the engine's mixer and the music together (both regular dependencies, so a change to either
runs it), has the engine's mixer with the mix file's numbers, every gain at 1 before the first
block, and a piece's stream in a slot, wrapped in the seam's `Stream` as the client's maker
wraps it; from the limiter's look-ahead on its output is `render`'s samples as numbers at three
rates, and the stream, which ends, comes back through the garbage door as ended. The slots
themselves are the engine's (`docs/dev/client.md`, "The engine's mixer").

`cargo xtask music --wav [--rate HZ] [--seconds S]` writes `target/music/<stem>.wav`
(`docs/dev/cli.md`); it never plays a sound.

### The voice count

`ascmearc-music`'s `src/voices.rs` is design §9.4's count: a function of a `Score` and its
channels' tails, which `pack` holds a piece to its pool and each voice to its own with
(`fit`, "The performance file"). It is the player's question (how many note voices the piece needs at any
rate), so it lives with the player's crate, not with the score's (#2430). A tail is given in
whole microseconds, rounded up from the patch's longest `decay` plus the 5 ms (the synth's `tail_us`; a
longer tail only makes the count more generous), so every point is an integer over
`D × B × 10^6` and the count compares `i128`s.

- A note counts over the closed interval `[S(onset) − g, S(end) + tail + g]`, `g` =
  `GUARD_US` (250 µs, 1/4000 s). At one point every start is counted before any end: two notes
  that only meet are two voices.
- A looped piece is counted on the lead and passes 0 and 1 of the body. A pass no longer than
  the longest tail and `2g` is a `CountError::ShortPass` (so a tail reaches at most the next
  pass); then the stretch from pass 1's start to pass 2's holds every count the piece ever
  reaches.
- `cost` is the same sweep with each note weighed by its channel ("The budget counts cost, not
  voices").
- `dump` writes `voices  peak N at bar B (limit L)  most ID n` and a line a channel.

The check is `fit` (`src/playback.rs`), which `pack` runs: a voice's own `voices` in its
range (1 to 128, `playback::VOICES`), the count, the piece's peak against the pool
(`PlaybackLimits::voices`, the game's `limits.toml` `voices`), then each voice's against its own
`voices`; each refusal a `Refusal` naming the entry, the channel, and the count with its
moments. The game places it (`crates/ascmearc-core/src/content/music/voices.rs`, `place`) as
the compile's own errors are (the score crate's `Sources::score_error` and
`Sources::performance_error`, and `Compiled::position` for the bar), at the note whose onset
first reaches the peak: "bar 1:3: 3 notes sound at once, the limit is 2 (A holds 2)", with ",
pass 2" when that is under the first pass's tails; a channel's: "bar 1:3: voice A sounds 2
notes at once, its [[play.voice]].voices is 1"; the short pass at the `[score.loop]`; a
`voices` out of its range at its value.

Tests: music's `src/voices_tests.rs` by hand (closed intervals and the guard to the
microsecond, a chord, a tail under the next note and across the turn, a lead, the short pass,
the cost, the dump, a tutti of 40 voices whose count the player reaches; the *Vorspiel*'s peak
at seven tails, which is design §9.4's table, and the death music's are core's
`content/music/pieces_tests.rs`); `src/voices_proptests.rs` over generated pieces (gates near 1, loops with
and without a lead, tails from nothing to longer than a bar): the count equals a brute force
over six passes, is at least the player's peak at seven rates from 8 000 to 768 000 Hz (the
notes placed on samples as design §10.1 places them, half-open, the tail rounded up), never
falls when a tail grows, and bounds each channel's. Its regression file holds a case that a
zero guard fails at 8 000 Hz. Music's `src/playback_tests.rs` holds `fit`'s and `pack`'s
refusals; core's `content/music/voices_tests.rs` each voice refusal placed, with its line and
column.

## The loader

`crates/ascmearc-core/src/content/music/` (design §3.2, §9.4; M4a) loads `music/` with the
content, right after the sounds, whose patches it plays. Presentation only: no rule reads it and
it is not in the content fingerprint (`the_rules_never_read_a_piece`). Integers only: it makes
no sample. `Content::music()` is `Pieces`: each `MusicPiece` (its id, its `packed` bytes as an
`Arc<[u8]>`, its `timed_size`, its `peak`), the limits, the scores' warnings, and the cues
(`Pieces::cues`; `Pieces::cue(place)` is the piece a place plays and its index).

| Module | What |
|---|---|
| `load.rs` | the folder: the files paired by stem, each piece compiled, its halves joined, packed (its patches found and its voices counted by `pack`), and its size held; every error naming its file, and its line where it has one; or a piece packed at build time taken ("Packed at build time"), and `prepack`, which packs them |
| `file.rs` | `PerformanceFile`, a piece's `.toml`: its `[score]` and `[play]` halves, and `PerformanceFile::join` ("The performance file"); `cargo xtask music` reads a piece with it too |
| `voices.rs` | `place`: `pack`'s voice refusals placed in the piece's texts ("The voice count") |
| `cues.rs` | `music/cues.toml` (design §12.1): `[[cue]]`s of a `place` (`Place`: `"title"`, there is no run; `"death"`, the death screen is open) and a `piece`; a place at most once, and unknown fields and places refused; or of a `performer` (a creature type), its `instrument` (a terrain), its `loudness` (a noise's, 1 to 300), and a `piece` (`Performer`, #2457: "A piece placed in the world"), a creature type once, its creature and terrain found once they are loaded (`Pieces::resolve`, from `Content::load`); a content without them (the campaign left out, or a typo) loads, and the performer plays nowhere, with a warning (`Pieces::warnings`). Optional: with no cue nothing plays |
| `limits.rs` | `music/limits.toml`, `MusicLimits`: `voices`, `channels`, `patch_layers`, `notes`, `bars`, `piece_kib`, `music_kib`, each 1 or more and under its ceiling in the code, whose home is the crate that enforces it (#2431): the synthesiser's `player::NOTES` (128), music's `packed::CHANNELS`, the synthesiser's `PatchLimits::CEILING`, the score's `expand::Limits::CEILING` for `notes` and `bars` (a million, 20 000), and this loader's own 65 536 and 131 072 for the sizes it holds |

**The files.** The walk (`content/walk.rs`) takes `.toml` everywhere and `.abc` directly under
`music/` alone (`content::is_content_file`, which a mod's folder is read by too). A piece is
`music/<id>.abc` with `music/<id>.toml`; one without the other fails the load, naming the one
that is alone. `limits.toml` and `defaults.toml` are the folder's own, required once there is a
piece; `README.toml` is for authors; `cues.toml` says which piece plays where; a score named
`limits`, `defaults`, `cues`, or `README`, and any folder under `music/`, fail the load.

**The checks, in order**, each refusal a test in `content/music/tests.rs`:

1. Every patch (`Sounds::patches`: the sounds of category `music`, which the sound loader keeps
   apart; docs/dev/audio.md) is checked by `validate_patch` with `patch_layers`, whether a piece
   names it or not: the error names its sound file.
2. The performance file is read as a `PerformanceFile` (`toml` errors with their line, an
   unknown field in either half among them), then `compile_piece(sources, score half,
   defaults, limits)` (`Limits` with `bars` and `notes` from `limits.toml`): its first error
   is placed in the file it names (`.abc`, `.toml`, or `defaults.toml`) with its line and column.
3. The join ("The performance file"), at the reference's line in the `.toml`.
4. The score's voices against `channels`, at the `.abc`.
5. `ascmearc_music::pack` with the `[play]` half, every patch (`Sounds::patches`), and `PlaybackLimits`:
   `voices` from the limits; `budget`, `least_rate`, and `reference` from the mix file's
   `[music]` (`data/sounds/mix.toml`, held to their ranges by the sound loader,
   `content/sound/mix.rs`); `quality` and `players` from `[music]` and `[music.players]`
   ("Section players"); `steal_fade` from its `[voices]`; `window`, the longest of its
   `[loudness].window`; `hall`, its `[music.hall]` ("The hall"). (`PlaybackLimits::DEFAULT` holds the
   same numbers, with no hall, for the music crate's own tests and `cargo xtask music`.) Its
   refusals, placed: a voice whose `patch` is no patch at that `patch = ` (line and column),
   saying whether it names a sound that is not of category `music` or nothing; the voice check
   at the note in the `.abc` ("bar 1:2: 3 notes sound at once, the limit is 2", or a voice past
   its own `[[play.voice]].voices`; "The voice count"); a hall the mix has not at its `hall`.
6. The packed bytes read once (`PackedPiece::read`, beside `pack`'s own read-back): its `peak`, and
   its `PackedPiece::timed_size` against `piece_kib` (at the `.abc`).
7. The cues: each names a piece of the folder (refused at `cues.toml`, naming the place and
   the piece), and the pieces they name, each once, together against `music_kib` (at
   `limits.toml`): those are what the audio side may hold at once (design §10.1). A piece no
   cue names loads and is checked, and is never sent.

**Warnings** (design §4.1) never stop a piece: `Pieces::warnings` holds each as
`music/<id>.abc:line:column: ...` (a performer whose creature or instrument is not found:
`music/cues.toml: ...`), and the game writes them to its log at start-up
(`startup::prepare`). `cargo xtask music --check` is where a built-in piece's warning fails.

**What ships.** `fixture.abc` and `.toml`, a few bars of our own on two voices, looped; the
Vorspiel and the death music (#2392) with their performances (M4b: each voice's patch, pan,
gain, and General MIDI program; the Vorspiel's "sehr zart" at bar 113, its sinking turn from
bar 125 with a ritardando and lanes, design §12.2; the death music's printed words, each read in
its file's header). `data/sounds/music.toml` holds the orchestra's patches (the strings as
sections, the harp a pluck, the brass and woodwinds with their stages, the timpani two banks of
partials) and the fixture's `sine`. With them the Vorspiel's peak is 63 and the death music's
94 (its closing chord under the tails of bar 21), under `voices = 120`, the rule's number for
94 (design §9.4). The tavern's set (#2457), `tavern_set`: three medieval pieces in one tune
(the Robertsbridge estampie, a saltarello of Add. 29987, "Sumer is icumen in"; `assets/music/README.md`),
looped from bar 1 on `data/sounds/organ.toml`'s `portative`, a patch in a file of its own (a
patch may stand in any sounds file): peak 6, 11.28 planning voices. The organist plays it
("A piece placed in the world").

### Packed at build time

The embedded content's pieces can be compiled, checked, and packed once, at build time (#3370):
ascmearc-assets' `packed-music` feature makes its build script (`crates/ascmearc-assets/packed_music.rs`)
run `music::prepack` over `assets/music/` (the test world's too with `showcase`): the loader
above, every check made, giving each piece as a `Prepacked`, its `MusicPiece` and warnings with
`key`, a 64-bit FNV-1a hash of every text it was packed from (its `.abc` and `.toml`,
`defaults.toml`, `limits.toml`, and every file of the sounds' table, the patches and the mix).
The script writes the bytes into `OUT_DIR` and `ascmearc_assets::files()` hands them to the load
(`ContentFiles::insert_prepacked`). For each piece the loader takes the one whose `key` is the
hash of the texts it is loading the piece from, as it is; any other piece (a mod's file, or one
under the sounds, a content directory's, a test's edit) is compiled at load as above. The
checks that read every piece (the patches, the cues, `music_kib`) run at load either way.

- **An error** fails the build with the load's message, its file and line
  (`error: music/x.abc: 9: ...`), since it is the same code.
- **Off by default**: the build script then builds ascmearc-core a second time, for the host
  (docs/dev/merging.md "One build of ascmearc-core"). The game's `packed-music` feature forwards
  it; `cargo xtask web` turns it on. Without it the load compiles every piece, as a mod's.
- **Tests**: `content/music/prepack_tests.rs` (a piece packed ahead is taken, a changed score or
  sound file is compiled again, the build's refusal is the load's), and ascmearc-assets'
  `the_music_packed_at_build_time_is_the_loads`, run with `cargo test -p ascmearc-assets
  --features packed-music` (the embedded pieces equal a load-time pack of the same files).

### The performance file

A piece's `.toml` has two halves, each a top-level table read by its own crate's types (#2529),
as an application composes its libraries' settings at its root: `[score]`, the score crate's
`Performance` ("The performance"), and `[play]`, the music crate's `Playback`
(`src/playback.rs`: `hall`, and a `[[play.voice]]` of `id`, `patch`, and `voices` for each voice
of the score). The schema is core's, `PerformanceFile` (`content/music/file.rs`): both halves
`Spanned`, unknown fields refused in each, no flattening and no second pass. The layout, the
names `[score]` and `[play]`, the join, and TOML itself are the game's to change; the crates'
contract is their types and their own checks. `assets/music/README.toml` is the authors'
reference to every key.

| Check | Where |
|---|---|
| Score's own fields (ranges, dynamics, tempo, the loop inside the piece), and a `[[score.voice]]` for each voice of the score | `ascmearc-score`, `compile_piece` |
| The join: every `[[play.voice]]` names a voice of the score, once, and every voice of the score has one; each refusal at the reference (an entry at its `id`, a voice with none at its `[[score.voice]]`'s `id`) | core, `PerformanceFile::join` |
| Playback's own fields (`voices` in range), and the piece fits its playback: each voice's patch among the patches given and a patch, its counted notes (with the patch's tail) within its `voices`, a hall asked for given | `ascmearc-music`, `pack` (`fit` for the count), each refusal a `Refusal` |
| Game policy: the score's voices within `channels`, the pool within `limits.toml`'s `voices` (given to `pack` as `PlaybackLimits::voices`), the size within `piece_kib` and `music_kib` | core, the loader |

Core places each refusal in its file (`load.rs`, and `voices.rs` for the count's); the score
crate's messages name its own keys (`[[voice]].gain`, `[loop]`), the line saying where in the
file they are.

### The check

`cargo xtask music --check` (`xtask/src/music_check.rs`, design §15.6) loads the built-in
pieces as the game does and fails on a construct a built-in score may not hold (design §3.4:
annotations, chord symbols, lyrics, free text, the formatting and application directives, the
fields that are not played, symbol lines, the decorations for the hand or unknown), a score's
warning, `voices` under the rule, a device rate with no rate within the budget, or a golden hash
that moved (`--threads N`: each golden rendered by a band of `N` threads, "Rendered ahead",
which must give the same hashes). The golden hashes are in `tests/music/hashes.txt`: each looped piece's stream
(`ascmearc_music::render`: its lead, a pass, and 5 s of the next) at its lowest tier, the
unison form, at 44.1, 48, and 96 kHz, and at each tier above it 30 s of a stream resumed in the
middle of its first pass at 48 kHz ("Section players"); a piece with a hall adds a `hall` line
of its rears beside each lowest-tier one, its front's lines being what they are without a hall
("The hall"),
with its loudness and peak beside each hash (the peak the loudest sample, written as the exact `f32`: no platform's logarithm, #2451), so a changed hash comes with a readable reason.
`--bless` writes them, deliberately: a PR that moves one says why and posts the WAV. A
release build; about a minute. CI runs it in its second Linux job (`Linux (wiki, smoke,
golden)`, design §15.6) whenever xtask is among the crates a pull request reaches, and on every
push: the hashes made on macOS must come out the same there.

**What it costs.** Loading the built-in content with the two pieces took 7 to 40 ms more than
without them (a test build, `opt-level` as the workspace's dev profile, on an Apple M-series
core under other builds; 98 ms without): almost all of it the Vorspiel's compile and its
voice count (`pack`'s). Design §17's fallback (compile on first use in
test builds) is not needed at that.

## The title's music

The client's side (design §12.3, M5): `crates/ascmearc/src/audio/music.rs`, a small state
machine `Sound::frame` reads once a frame, which **sends stream commands and holds nothing that
sounds**. The game's thread does nothing else for music: no timing, building, rendering, or
freeing (`docs/dev/client.md` "The desktop's output" has the set-up thread's side).

- **The maker** (`audio/makers.rs`, `MusicMaker`, kind `MUSIC`): given to the host by
  `App::streams` (`main.rs`'s `Hosted`, from `Client::streams` and `Sound::streams`), unless
  `--no-audio`. It reads each `Load` as a request (`ascmearc_music::requested`: the Music quality and the packed piece, "Section players") and keeps the packed bytes as an `Arc<[u8]>`; `open` drops what was
  built for another rate; `build` is `ascmearc_music::TimedBuilder`'s steps (`TimedScore::shared` then puts
  the timed score in an `Arc` without reading it again); `play` is a `MusicStream` over the
  shared bytes, from the start or at a `Mark`, its voices rendered by the maker's band when the
  host gave it threads ("Rendered ahead"); `forget` lets a piece go. It
  keeps a reference to each timed score while its piece is loaded, so a stream that leaves
  never frees one.
- **The place** (`music::place`, from `Client::audio`): the title while there is no run (the
  main menu and every screen over it: Settings, Controls, Characters, the new run's screens);
  death while the death screen is open over the run that ended (`wagner_death`, from bar 1, then
  its performance's loop from bar 16); none in a run, which has no place cue yet (a piece
  placed in the world plays there in a slot of its own: "A piece placed in the world"). The
  death screen leads to the main menu, where the title's piece takes over.
- **The commands**, in slot 0 on the music bus at a gain of 1 (the level is the Music row's,
  the bus gain, and `[music].reference`, the patches' level):

  | When | Sent |
  |---|---|
  | a device has opened, once a content | `Load` of each piece a cue names (its index among the content's pieces is its number), at the Music quality |
  | the place's cue has held for `[music].start_delay` (1 s), the row above 0, the sound on | `Play` with `fade_in`, then `Set` of `MONO` (0 or 1) |
  | the place is left (a run begins or is continued, the player dies, the death screen is left) | `Stop` with `fade_out` (2 s); the new place's piece after `start_delay` |
  | the place is entered again | `Play` again after `start_delay`: from bar 1 |
  | the Music row reaches 0, or the sound is switched off | `Stop` with `mute_fade` (0.1 s) |
  | the row is raised from 0, or the sound switched on again | `Play` after `start_delay`, counted from the last muted frame: from bar 1 |
  | the Speakers go to or from Mono while it plays | `Set` |
  | another content (the Mods screen's Apply), with a device open | `Stop`, `Forget` of the old pieces, then `Load` of the new |
  | another Music quality ("Section players"), with a device open | the same: `Stop`, `Forget`, and `Load` of each piece at the new quality; its place's piece plays again from bar 1 once the place has held `start_delay` |
  | `AudioClosed`, then `AudioOpened` | nothing: the host resumes the piece at the same beat |

  In a capture and with frozen visual time nothing plays (the pieces are still loaded); no
  maker is given with `--no-audio`, so nothing is sent. The Music row plays no beep
  (`Ui::volume`): it is heard in the music itself.
- **The web** (M6) plays the same commands: its host keeps the makers' kinds and forwards each
  `Load` and the other stream commands to the audio module's worker, which builds each piece in
  steps and passes the commands on to the worklet behind it, where the mixer's stream slots play
  it (`docs/dev/client.md` "The web's output").

Tested in `audio/music_tests.rs` (the commands at each step above, the death screen's
included; the maker builds the shipped *Vorspiel* in steps, plays the offline rendering's bits
from bar 1, and resumes at another rate from a mark) and `client/sound_tests.rs` (the whole
client from the main menu to a run and back, and from a run through a death to the main
menu).

## A piece placed in the world

The tavern's organist (#2457, the owner's rules; the organist and his `portative_organ` are
#2394's): a performer plays a piece on a loop on its own clock from the level's start, whether
or not anyone hears it, and the music sounds when the player **hears the performer through the
perception system**, from the instrument, nearer louder and muffled through walls and doors by
the effects' own law, the Music row still scaling it. Presentation only: no rule reads it.

- **The cue** (`music/cues.toml`, "The loader"): `performer = "organist"`, `instrument =
  "portative_organ"`, `loudness = 150`, `piece = "tavern_set"`. Its piece is loaded with the
  places' pieces and counts against `music_kib` as they do.
- **Heard** (`crates/ascmearc-core/src/perception/played.rs`, `PerceptionView::played`): each
  turn, every actor of a performer's creature type on the player's level who is **playing**
  (alive, going about his routine, `Mind::is_calm`, able to act, not `Effects::helpless`:
  asleep, flat-footed, or held where he stands, #2489, and beside or on his instrument's terrain)
  is a noise of the cue's `loudness` at the instrument, carried by `noise::propagate` as any
  noise (round corners, through doors' `muffle`, never through solid walls) and heard at the
  stage `noise::steady` gives it (the hearing check's terms with the middle roll of 2d12, no
  draw: `docs/dev/hearing.md` "The hearing check"). A `Played` is the piece, the instrument's
  cell, that `Volume`, and whether the player sees the instrument; the
  loudest first. It makes no noise anyone else hears, wakes no one, gives no message, and stops
  no rest (`the_organ_is_no_news_and_changes_nothing`: the same run with the cue removed plays
  to the same state hash). Killed, gone off his post (no organ beside him), out of his
  routine (fighting, fleeing, looking for a noise), or unable to act, he plays nothing. Only the
  actors in focus on the player's level are walked (`WorldState::in_focus`). In Cēaptūn the loudness
  carries to every open cell of the inn and a few steps out onto the lane; the wall torches
  either side of the inn's door are transparent terrain, so sound passes them as an open
  cell, and the shut door muffles only when they are walled up
  (`world/campaigns/organist_tests.rs`).
- **The clock**: the client's, from the first frame it shows the level in this run (a new run,
  a loaded save, or a level entered for the first time begins it; one left and entered again
  keeps it). Nothing of the run's time: a turn is no fixed time, and the music is heard in
  real time.
- **Played** (`crates/ascmearc/src/audio/music.rs`, `Placed`; `Sound::turn` reads the shown
  turn's `played`, the loudest): in **slot 1** on the music bus, while the shown turn's
  perception has it, in a run and not on the death screen. Begun with a `Play` whose `at` is
  the seconds since the level's start (a `Mark` of the first part at 1 000 000 frames a
  second, which `MusicStream::at` folds into the pass that time falls in: `Origins::pass_of`, the
  cursor's own origins in closed form), so the player joins the performance where it has got
  to; faded in over `[music.placed].fade` (0.5 s), then `Set` of `MONO`, `PAN`, and `MUFFLE`.
  Stopped over `fade` when it is no longer heard, over `mute_fade` when the Music row reaches 0;
  heard again, it is joined again at the clock. Captures and frozen visual time play nothing.
- **Placed** by the effects' law (`audio/world.rs`'s `placing`, which the director's sounds
  use): the pan `[place].pan_width` at `[place].pan_cells` to a side (none with Mono); seen,
  `[place].distance_db` quieter a cell away, at most `distance_max`, unmuffled; heard and not
  seen, its volume's `[heard.*].gain` and `lowpass`. The gain moves as the slot's `Gain` over
  `[music.placed].glide` (0.25 s); the pan and the muffle are the stream's own controls (the
  mixer is untouched: a stream on a bus has no pan there, and #2452 changes the mixer's
  stream path): `ascmearc_sfx::music::PAN` and `MUFFLE`, applied by
  `ascmearc_synth::place::Placer` after the piece's frames, to their front only (the rears of a
  piece with a hall, #2452, are left as they are: `Placer::process_frames`). The balance is a
  layer's pan law
  (constant power, 1 in both ears in the middle, a side exact silence in the other ear) gliding
  per sample over 50 ms a swing; the muffle is the muffled sound's two-pole low-pass with no
  peak (a heard sound's rendering, `Voice::muffled`), its corner moving an eighth of an octave
  a millisecond, the filter coming on at its top (0.45 of the rate) and let go once it is back
  there. A stream never placed (or placed in the middle, unmuffled, and settled) is not
  touched: the same bits as before (every golden hash). A muffled sound effect is made as loud
  again after its low-pass; the live muffle cannot be, so a muffled piece is that much quieter
  than the heard gain alone (the highs it loses).
- **Priority**: the title's cue never plays in a run (its place is the title, which is no
  run); a place's cue and a placed piece play side by side in slots 0 and 1 (a run has no place
  cue yet); the death screen stops the placed piece over its fade as the death music begins
  in slot 0.
- **The web** is the same commands: the `Play`'s mark crosses in its words
  (`ascmearc_audio::wire`), and the worklet starts its stream there (`Tunes::tune`, an idle one by
  `MusicStream::reset_at`). The set's stream fits a third of `STREAM_ROOM` at every tier
  (`every_quality_asked_for_plays_on_the_web`); the placed piece and the death music are at
  most two streams at once, three while one fades.

Tested in `audio/placed_tests.rs` (the commands: the `Play` at the clock, the place's gain,
pan, and muffle, their changes, Mono, the stop, the death screen, the Music row, a capture; and
a run in Cēaptūn whose slot 1 plays exactly while perception hears the organist, joined in the
middle, muffled as its volume says; stopped when he falls asleep),
`world/campaigns/organist_tests.rs` (heard in the inn and not from far, as `propagate` carries it, a shut door against an open one, stopped by his death,
his leaving the organ, his level, and his routine, and while he cannot act, no news), `content/music/tests.rs` (the
cue's refusals), `ascmearc-music`'s `placed_tests.rs` (a mark past the first part is its pass's
mark, to the bit; `pass_of` against the cursor's turns; the balance, the muffle, and a stream
never placed untouched), and `ascmearc-synth`'s `place_tests.rs` (the placer's law and glide).

## Fuzzing

`cargo xtask fuzz abc [--minutes N]` (`xtask/src/fuzz.rs`) runs libFuzzer on
`crates/ascmearc-score/fuzz` (`fuzz_targets/parse.rs`: the parser returns, its diagnostics
are placed, and what parses survives the printer), seeded with the corpus. `cargo xtask fuzz
timed` runs it on `crates/ascmearc-music/fuzz` (`fuzz_targets/timed.rs`: `Timed::build` over
arbitrary bytes, a first byte picking the rate, returns; what it accepts has `timed_size`'s
size, reads back, and plays clean), seeded with three small pieces packed. It needs a
nightly toolchain and `cargo-fuzz`, so CI does not run it: a PR that touches the crate runs
it for ten minutes and posts its output on the PR (design §15.5). A crash it finds becomes a
case of the crate's own (in the corpus folder it belongs to, or
`crates/ascmearc-music/regressions/` with a test) with its fix. The fuzz package is its own workspace: nothing of it
is in the game's lock file, licence report, or builds.
