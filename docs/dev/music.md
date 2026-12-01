# Music: scores

The design is `docs/design/music.md` (the plan, §16; the whole pipeline, §1). This file is
what is built of it: the `ascmearc-score` crate, whose first stage reads ABC 2.1 text into a
syntax tree. Nothing uses the crate yet.

"§" with no other name is a section of *The abc music standard 2.1*
(https://abcnotation.com/wiki/abc:standard:v2.1); "design §" is the design's.

## The crate

`crates/ascmearc-score`: plain Rust below `ascmearc-core`, no dependency (`proptest` for its
tests), no I/O, no clock, no threads, no `unsafe`, and **no floating-point arithmetic**
(design §14): clippy's float-arithmetic lint is denied for the crate in `src/lib.rs`, and
`src/float_tests.rs` reads the sources, tests included, and fails on a float type named
anywhere or a float literal in the code (`0.5`, `1e3`, `2_f32`: they compare and call methods
with no arithmetic). It builds for `wasm32-unknown-unknown`.

| Module (`src/abc/`) | What |
|---|---|
| `mod.rs` | the entry points: `parse(&str)` and `parse_bytes(&[u8])` give `Result<Parsed, ParseErrors>`; `Parsed` is the tree and its warnings; `print`, `dump` |
| `ast.rs` | the tree, `AbcFile`: what was written, with a `Span` (byte offsets) on every node. Nothing is interpreted: a note is a letter, its marks, and a length as written |
| `error.rs` | `Diagnostic` (span, line, column in characters, the standard's section, the construct, the message, the macro it came out of), `ParseErrors`, `MAX_ERRORS` |
| `source.rs` | physical lines (`LF`, `CR LF`, `CR`), `Ch` (a character and the source span it stands for), the `Cursor`, the `Sink` of diagnostics and its line and column arithmetic |
| `file.rs` | the file's structure (§2.2): lines to blocks at the empty lines, blocks to the file header, tunes, free text, and deprecated defaults; a field with its `+:` lines |
| `field.rs` | information fields (§3): which is allowed where, and each value's grammar (`X M L Q P K V U m w s I`) |
| `props.rs` | the clef and voice properties of `K:` and `V:` (§4.6, §7.1) |
| `directive.rs` | stylesheet directives (§11) and `I:` instructions (§3.1.17), one syntax; the dialect switches |
| `music.rs` | a line of music code (§4) to its elements; `s:` lines |
| `macros.rs` | macro expansion (§9) on a line's characters, before it is parsed |
| `decoration.rs` | §4.14's names, each with its answer (played, ignored, refused), and the standard `U:` letters |
| `state.rs` | what is in force from line to line: `U:` and `m:` definitions, which character delimits decorations, which typeset a line-break |
| `print.rs` | the tree as canonical ABC 2.1 text |
| `dump.rs` | the tree in the corpus's notation ("The dump", below) |

## What the parser answers

The reading is strict (§12.3) and only of files whose first line is `%abc-2.1`. Each
construct gets one of three answers (design §4.1, §4.2):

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
  unequal notes, nested repeats, a fermata on a bar line) are the next stage's.

After an error in a line of music the parser goes on from the next bar line; it reports at
most `MAX_ERRORS` (20) errors and as many warnings, and `ParseErrors::truncated` says it
stopped there.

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
| `refused/` | a file that must not parse | `.err`: its errors |

**Every expectation is typed by hand from the standard's text**, never pasted from the
parser's output: that is what makes it an oracle and not a snapshot. To add a case, write
the `.abc` with its sentence, write the expectation, then run the test; where they differ,
read the standard again before touching either. Warnings and errors are compared whole
(text, line, column), so a reworded message moves its cases in the same PR. The next stage
adds each case's notes (`.expect`) beside these files.

**The standard's four sample tunes (§13) are not in the corpus whole.** The standard's page
states no licence or terms for its text, so "their terms allow" (design §15.2) could not be
shown; the cases quote the lines that carry a rule, with their section, as the standard is
quoted everywhere else. Canzonetta.abc would also not parse whole: it has `%%MIDI program`
lines, which the standard does not define and the design refuses
(`refused/11.2-midi-program.abc`).

## Tests

- `builtin_tests.rs`: the game's own scores (`assets/music/`) parse with no error and no
  warning; the *Vorspiel* has its 37 voices of 136 bars, its provenance fields (`C:`, `S:`,
  `Z:`, design §3.3), and `I:propagate-accidentals` (design §4.3). It stands in for `cargo
  xtask music --check` until that exists (design §16, M4b).
- `corpus_tests.rs`: each case against its hand-written tree, warnings, or errors, and the
  printer's round trip of every case that parses.
- `tests.rs`: spans of every kind of element; columns in characters; errors at their own
  character; the three line ends; the byte order mark; recovery at bar lines; the error limit;
  bytes that are not UTF-8; the bounds; the file header's definitions against a tune's.
- `proptests.rs` (design §15.5), in CI: arbitrary bytes; ABC-shaped noise behind five
  headers; corpus files with cuts, repeats, and overwrites; and files from `generate.rs`, a
  grammar that writes every construct. For each: the parser returns, every error and
  warning has a span inside the input and the line and column of that span (counted a
  second, slow way in the test), and what parses survives the printer; generated files
  must parse, and their elements' spans tile their lines. One test feeds inputs of a
  quarter of a megabyte built to be slow if anything rescans.
- The modules' own tests: the tables are sorted and complete against §4.14's list, the
  macros' rules, the clefs.

## Fuzzing

`cargo xtask fuzz abc [--minutes N]` (`xtask/src/fuzz.rs`) runs libFuzzer on
`crates/ascmearc-score/fuzz` (`fuzz_targets/parse.rs`: the parser returns, its diagnostics
are placed, and what parses survives the printer), seeded with the corpus. It needs a
nightly toolchain and `cargo-fuzz`, so CI does not run it: a PR that touches the crate runs
it for ten minutes and posts its output on the PR (design §15.5). A crash it finds becomes a
case in `corpus/ours/` with its fix. The fuzz package is its own workspace: nothing of it
is in the game's lock file, licence report, or builds.
