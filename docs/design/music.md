# Ascmearc — Music: scores to our synth, the *Vorspiel* on the title

Design for #2304 (the epic), following #2303 (sourcing, format, pipeline) and
`docs/design/audio.md` (the synthesiser; its §15 sketched music, its §10 is the plan this one
interleaves with). Written against `origin/main` at 282da6243. Nothing here is implemented;
§16 cuts it into small PRs.

**The goal** (the owner, 2026-12-01, #2304): "push it all the way to 86A: Vorspiel playing on
the title screen without my input." That is the prelude to Wagner's *Das Rheingold* (WWV 86A),
transcribed by us from an old public-domain score into ABC, compiled, and played by our own
synthesiser behind the main menu.

**The bar** (the owner, the same day): "i want the synth/midi engine and the whole pipeline to
be flawless", and "i preapprove the entire workstream". So every stage has an oracle that is
not itself (§15), and every pipeline PR has two independent reviewers (§16).

**The rule of threads** (the owner, on this document's first draft, which fed a sequencer from
the game's frame): "why are you running anything audio related on game thread". So: **nothing
of the music runs on the game's thread.** No sequencing, no timing, no rendering, no measuring,
no building, and no freeing. The game's thread reads the score's text when the content loads
(text to integers, as it reads every other content file), and afterwards only says what should
play: play, fade, stop, gain, mono. A slow frame, a level being made, a save being written, or
a hidden browser tab cannot touch a note (§10, §11).

**No question is open.** The owner delegated the approvals; the integrator approves this
document by merging it. Every choice below is made, with its reason; §18 lists where it
departs from #2303's direction and from audio §15's sketch.

**What exists today**, so that the rest is read against it:

| Thing | State on `main` |
|---|---|
| `crates/ascmearc-synth` | on `main` (audio PR 1, #2302, c082ac4da): the oscillators and noises (`osc.rs`, `noise.rs`), pitch and envelope (`control.rs`), the streaming `Voice` and `render` (`voice.rs`), the validation of what exists (`check.rs`), `libm` only. Used by nothing. The filter, crush and drive, the sum, loudness, and variations are audio PR 2 |
| the seam, `crates/ascmearc-engine/src/frontend/` | `Frame` (`Clone, Debug, Default, PartialEq`) and `InputEvent`, std-only by a test that lists every file of the folder; no audio field yet (audio PR 4) |
| an audio device, an audio thread | none (audio PR 5) |
| `[audio]` settings, `--no-audio` | none (audio PR 6) |
| the title | `ui/menu.rs::MainMenu` over an empty map; the painted scene is PR #2289, still open (not on `main`). Music needs "there is no run", not the painting |
| the content walker | `content/walk.rs` takes `.toml` files only |
| `assets/music/rheingold_vorspiel.abc` | being transcribed in parallel, with a provenance header (§3.3) |

## Contents

1. The shape
2. The decisions, at a glance
3. Crates and files
4. The score: ABC 2.1, whole and strict
5. From text to a timeline
6. The performance file
7. The event list
8. The pattern query
9. The synthesiser's part: patches, notes, the player
10. The timed score, the cursor, and the stream
11. The seam, the threads, the mixer, and the web
12. The title
13. Export: MIDI 2.0 Clip File and `.mid`; MNX later
14. The maths: integers above, `libm` below
15. Verification: how we know it is flawless
16. The plan, in small PRs
17. Costs and risks
18. Departures, and what is left out
19. References

## 1. The shape

```
assets/music/x.abc ──parse──▶ AST ──expand──▶ Timeline ─┐
        (ABC 2.1, text)      (spans)   (keys, ties,      ├─perform──▶ Score ──▶ Pattern
assets/music/x.toml ─────────────────── repeats done)    │          (events,    "events in [a, b)"
        (the performance)  ─────────────────────────────┘           exact time)       │
                                                                                       │
  game's thread:    loads the text above with the content; then only says play, fade, stop     │
        │ the piece as bytes, once                                                             ▼
  set-up thread:    Timed score: every event's sample number at the device's rate, exact, immutable
  (web: a worker)        │ handed over once (an Arc in a ring; on the web, bytes over a port)
  audio thread:     Cursor: an index walking the timed score, the loop's turn inside it
  (web: a worklet)       │ starts notes on their samples
                    Player: note voices of ascmearc-synth → stereo
                         │ a stream on the music bus
                    mixer → limiter → device
```

Six things, each with one owner:

| Thing | What it is | Owner | Where |
|---|---|---|---|
| **Score** (the text) | the notes as the old edition prints them | data | `assets/music/<piece>.abc` |
| **Performance** | how our synth plays that score: who plays which voice, how loud a *p* is, the swells, the loop | data | `assets/music/<piece>.toml` |
| **Patch** | an instrument: a sound of the synth's vocabulary, held for a note | data | `assets/data/sounds/music.toml` |
| **Event list** | the compiled piece: notes with ids, exact musical time, ramps, a tempo map | made at load, never stored | memory |
| **Timed score** | the event list for one device rate: sample numbers, nothing left to compute. Immutable | made off the game's thread and off the audio thread when a device opens | shared, read-only |
| **Stream** | the piece sounding: a cursor over the timed score and the player it drives; fills stereo blocks | made by the host from the piece's bytes, mixed by the engine | lives where the audio is made |

The rule that shapes all of it is the synthesiser's own (audio §4.1): **everything is a
function of time.** Musical time becomes sample numbers by exact integer arithmetic, once,
before the piece plays; the audio thread walks those numbers with an index; a note's sound is a
closed formula of the time since it began, and a channel's gain of the time since its pass
began. Nothing is fed, so nothing can be fed late. A piece rendered twice, on any machine,
with the audio cut into any blocks, is the same bits (§15).

Music never feeds the simulation and the simulation never waits for it. Without a device,
in a capture, in a replay, and in `cargo dev-cli`, nothing changes.

## 2. The decisions, at a glance

| # | Decision | Why |
|---|---|---|
| 1 | Sources are public domain, transcribed by us from an old score. The provenance is fields of the ABC file, and the check command refuses a built-in piece without them (§3.3) | #2303: a grabbed MIDI file is someone's sequencing. A rule that is checked is kept |
| 2 | Music is text: `.abc` and `.toml` under `assets/music/`. Compiled when the content loads. Nothing compiled is committed | #2303; the build-time-artifacts rule |
| 3 | ABC **2.1, strict**, the whole standard: what sounds is played, what only typesets is parsed and ignored, what is not yet played is refused with line and column. The standard's deprecated forms are read, with a warning, as it requires of a strict reader (§4) | #2303. Strict because the standard says a 2.1 file is; a file is 2.1 by its first line |
| 4 | abcjs is the reference where the standard is silent or volatile. It is used as a **test oracle** (a pinned version, a script, committed expectations), never linked (§15.2) | a reference nobody runs is an opinion |
| 5 | Three stages with a format-neutral middle: AST → **Timeline** → **Score** (§5). MNX later is a second front end onto the Timeline | the performance layer and everything after it never see ABC |
| 6 | The event list is ours, modelled on MIDI 2.0's note model: note ids, per-note pitch and gain ramps, 32-bit fixed-point values. **A note is stored whole** (onset and length); NoteOn and NoteOff are a view of it (§7) | a whole note makes "every NoteOn has its NoteOff" true by construction, and lets a voice know its length when it starts, so it stays a closed formula |
| 7 | Musical time is exact rationals of a whole note. The tempo map is piecewise constant in **seconds a whole note**, over one common denominator; a ritardando is steps whose lengths rise in a straight line. The arithmetic fits 128 bits by a bound the loader checks (§7.3) | every event's sample number is integer arithmetic, the same on every machine, and it provably cannot overflow |
| 8 | The compiler does no floating-point arithmetic at all, enforced by a lint (§14) | the surest way to be bit-exact is to have no bits to disagree about |
| 9 | The pattern query "events whose onset is in [a, b)" is kept as the interface for generative patterns, which will be asked on a sequencer thread of the audio side, never on the game's. A compiled score is not asked: it is walked (§8) | #2303; a compiled score has nothing to decide while it plays |
| 10 | **Nothing of the music runs on the game's thread.** The compiled piece is made into an immutable **timed score** for the device's rate on a set-up thread; the **audio thread walks it with an index cursor**, the loop's turn inside the cursor. Only commands cross: play, fade, stop, gain, mono. There is no look-ahead, no feeding, and so no underrun (§10) | the owner's rule. A stalled game cannot touch a note, and there is no schedule to test |
| 11 | The engine gets no synthesiser and no score. A piece crosses the seam once, as bytes; the host builds the stream from them with a maker the game registered, off both threads, and the mixer adds it to a bus (§11) | the engine stays ignorant of the game and the vocabulary, as audio §2.1 wants; the seam stays std-only; `Frame` keeps its derives |
| 12 | Two new crates, one grown, and a small module for the web: `ascmearc-score` (text → events), `ascmearc-music` (events → the timed score, the cursor, the stream), `ascmearc-synth` grows note voices and the player, and `ascmearc-worklet` is the last two as a wasm module (§3) | each has one job and one kind of test |
| 13 | A patch is a sound with a `root`. A note is that sound transposed and held (§9) | audio §15: there is no second vocabulary |
| 14 | Voice limits are **checked at load**: a piece that would ever need more voices than the limit is refused, with the bar. The limit is a safety budget set from the shipped pieces' measured peak and a stated headroom; 32 is provisional until the *Vorspiel* is measured (§9.4) | a compiled piece never steals a voice, so what was written is what plays, and the audio thread's worst block is known |
| 15 | The *Vorspiel* loops whole: its last bars sink back into the depths, a breath of silence, and bar 1 again (§12.2) | bar 1 is the drone rising out of nothing; the loop ends where the piece begins |
| 16 | The music plays while there is no run. It starts when the device opens (on the web, the first key), and fades when a run begins (§12) | "without my input" |
| 17 | A Music row joins the three volume rows; two buses (`music`, `ambience`) join the five (§11.3, §12.4) | audio §13, question 8 |
| 18 | The web plays the same cursor and player in an **`AudioWorklet`**: a small wasm module of the synth and the cursor alone, the timed score built in a worker and posted to it as bytes (§11.4) | the page's thread is the game's thread there. No shared memory, so it runs on GitHub Pages |
| 19 | The device is opened at **whatever rate the system gives**, and everything is timed for it. No rate is asked for and there is no resampler. A device or a rate that changes while a piece plays resumes it at the same beat (§11.5, §11.6) | the owner: "just make it work with any rate OS requests, and make it work if somebody changes it mid-flight" |
| 20 | Export is a MIDI 2.0 Clip File writer and a `.mid` writer, pure functions to bytes; the `.mid` is what an independent reader checks today (§13) | #2303; no maintained tool that reads Clip Files could be confirmed |
| 21 | Each pipeline PR has two independent reviewers, one on a different model (§16) | the owner's bar |

## 3. Crates and files

### 3.1 Crates

```
crates/ascmearc-score   NEW. Plain Rust below core, as ascmearc-lang and ascmearc-synth are. No
                        dependency (`serde` behind a feature, for the performance file's types).
                        No I/O, no clock, no threads, no floats (§14), `#![forbid(unsafe_code)]`.
    abc/        the lexer and the parser: ABC 2.1 text → an AST, every node with its span
    expand/     AST → Timeline: macros, keys, accidentals, lengths, ties, tuplets, repeats, parts,
                voices, overlays
    perform/    the performance file's types, its validation against the Timeline, and its
                application: Timeline → Score
    score.rs    the event list: Score, Note, Ramp, Channel, the fixed-point values
    time.rs     Time (a rational of a whole note), the bar map, the tempo map
    pattern.rs  the query trait, for generative patterns later (§8)
    dump.rs     the text form of a Timeline and of a Score, for snapshots and for reading
    midi/       the Clip File writer and the `.mid` writer: Score → bytes

crates/ascmearc-synth   (on `main` since #2302) GROWS:
    note.rs     a note voice: a patch transposed, held for a length, with gain and pitch ramps
    player.rs   the instrument: notes started on their samples, stereo blocks out; a fixed pool
                of note voices of fixed size; no allocation after it is made

crates/ascmearc-music   NEW. Between the two. Depends on ascmearc-score and ascmearc-synth, and
                        on nothing else: no ring, no thread, no clock. `#![forbid(unsafe_code)]`.
    pack.rs     a piece (the Score, its patches, its limits) ⇄ bytes: what crosses the seam
    timed.rs    bytes + a rate → the timed score: every sample number, by §7.3's arithmetic
    cursor.rs   the index that walks a timed score; the loop's turn
    stream.rs   the cursor and the Player together: `render`, and the commands it takes
    render.rs   the whole chain run to a buffer on one thread: the reference every golden holds

crates/ascmearc-worklet NEW, wasm only. A `cdylib` of ascmearc-music with plain exports and no
                        imports: the module the web's worker and worklet both load (§11.4).

crates/ascmearc-core    content/music.rs: loads `assets/music/`, compiles each piece, checks it
                        against the sounds (every patch exists and has a root; the voice limit),
                        blames the file. Integers only: it makes no sample. Presentation only:
                        not in the content fingerprint.
crates/ascmearc         audio/music.rs: which piece plays now (the cues) and the commands for it.
                        It holds no stream, no cursor, and no clock.
crates/ascmearc-engine  frontend/audio.rs gains `Stream`, `StreamMaker`, and the stream commands;
                        audio/setup.rs is the set-up thread; audio/mix.rs gains stream slots and
                        two buses; audio/web.rs gains the worker and the worklet node.
xtask                   music: renders, dumps, exports, checks; abc-oracle: the abcjs differential.
```

**Why `ascmearc-score` is a crate.** Core must compile a piece to load it (a mod's wrong note
is a load error naming its file and line, in the game and in `cargo dev-cli` alike). xtask must
compile one with no window. A fuzzer must reach the parser with nothing else linked. And it is
the one crate that can promise "no floating point", which is a promise about a whole crate.

**Why the timed score is not in it.** The timed score is in samples and names the player;
the parser's users (core, the fuzzer) want no synth. So it is a third crate, small, that names
both sides. It is plain data and plain functions: the threads and the rings are the engine's.

**Why the player is in the synth.** It is what the synth is to music: a multitimbral
instrument that takes timed notes, and it needs the voice's internals.

**Why the worklet module is a crate.** A `cdylib` target on `ascmearc-music` would build in
every configuration. A crate of its own is built only by `cargo xtask web`, holds the only
`unsafe` of the music (the exports' pointers), and is some two hundred lines.

### 3.2 Files

```
assets/music/
  README.toml              this document's tables of the performance file, as the sounds' README
  limits.toml              what a piece may ask for (§9.4)
  defaults.toml            the performance every piece starts from: dynamics, gates, ornaments (§6.2)
  cues.toml                which piece plays where (§12.1)
  rheingold_vorspiel.abc   the score
  rheingold_vorspiel.toml  its performance: the same stem
assets/data/sounds/music.toml   the patches: `[[sound]]` entries of category "music"
assets/data/sounds/mix.toml     gains a `[music]` table (§10.5, §11.3)
```

- **The transcription's path is adopted as it is**: `assets/music/rheingold_vorspiel.abc`.
  Audio §15's sketch said `assets/data/music/`; music is not a data definition table, and a
  folder of its own lets its files have two extensions without touching `data/`'s walker.
- `ascmearc_core::content`'s `CONTENT_DIRS` and the embedding build script gain `music`, and
  in that folder the walker takes `.abc` beside `.toml` (`content/walk.rs` takes only `.toml`
  today: M4a changes it, for that folder alone). A mod replaces a file whole, as everywhere
  (`docs/dev/mods.md`).
- The loader pairs the files by stem. A `.toml` with no `.abc` (or the reverse) fails the
  load, naming the one that is alone. A piece's id is its stem.

### 3.3 Provenance is checked

The score's own fields carry where it came from, and `cargo xtask music --check` refuses a
built-in piece that lacks one:

| Field (ABC §3.1) | Must say |
|---|---|
| `C:` | the composer, and the year of death |
| `S:` | the edition transcribed from: publisher, year, plate or IMSLP number |
| `Z:` | that we transcribed it, when, and the licence of the transcription (the repository's) |
| `N:` | anything a reader needs: what was reduced, which staves were merged |

The check also refuses an `S:` year later than 1928. It cannot prove nobody pasted a
converted MIDI file; it makes the claim explicit, in the file, next to the notes, where a
reviewer reads it. The transcription PR (§16, M4b) states it too.

## 4. The score: ABC 2.1, whole and strict

The standard is *abc:standard:v2.1* (Walshaw, 2011; §19). Section numbers below are its.

### 4.1 Strict, and only 2.1

- A file must begin `%abc-2.1` (§2.1). The standard reads such a file strictly (§12.3) and
  so do we: an error is an error, never a guess.
- A file with no version line, or a lower one, is refused at line 1: "not an ABC 2.1 file".
  So is a tune whose header says `I:abc-version` under 2.1 (§3.1.17 of the standard lets one
  tune declare another version). The standard's loose reading (§12.2) is a different reader,
  for old tunebooks, and is not built (§18).
- **Outdated syntax (§10) gets what the standard gives it**, by its three kinds:

  | Kind (§10) | The standard | We |
  |---|---|---|
  | **deprecated** | "must be supported by conforming abc software under strict interpretation", and "should issue a warning" | read it, play it, and give a **warning** with line and column that names the form and what to write instead |
  | **obsolete**, **disallowed** | no guarantee of support; "should issue a (preferably non-fatal) error message" under strict interpretation | an **error**, by name. The parser carries on to its other errors (§4.5); the load fails |

  The forms, each with a corpus case (§15.2):

  | § | Form | Kind | Read as |
  |---|---|---|---|
  | 10.1 | `A:` | deprecated | area: ignored as metadata |
  | 10.1 | `E:` | deprecated | elemskip: ignored |
  | 10.1 | an `H:` that runs over several lines until the next field | deprecated | one history field: ignored |
  | 10.1 | `Q:120`, `Q:C=120` | deprecated | played: 120 unit note lengths a minute |
  | 10.2.1, 12.1.1 | `I:linebreak !` | deprecated | `!` is then a score line break (ignored), and `I:decoration +` is switched on with it, as the standard says |
  | 10.2.2, 12.1.2 | `I:decoration +`, and `+trill+` under it | deprecated | each `+name+` is the `!name!` decoration (`+plus+` for `!+!`); a `!name!` under it is an error, as the standard says. `I:decoration !` switches back |
  | 10.2.3, 12.1.3 | `+CEG+` chords | obsolete | an error. (§10.2.3 says "deprecated" and §12.1.3 "obsolete" with no directive to enable it; the later, more exact section is followed, and a `+` with no `I:decoration +` has no other reading) |
  | 10.3 | `\` joining lines as a general continuation | disallowed | an error. `\` at the end of a music line only suppresses a line break |
  | 10.4 | `%%continueall true` | deprecated | as `I:linebreak !`, which replaces it |
  | 10.4 | `%%abc-copyright`, `%%abc-edited-by` | deprecated | ignored as metadata |
  | 10.5.1 | one tune in the file and no `X:` | deprecated | tune 1 |
  | 10.5.2 | fields between tunes that set defaults for the tunes after | deprecated | applied to the tunes after |
  | 10.7.1 | `&` as a voice overlay inside `w:` and `s:` | deprecated in the text, "disallowed" in its heading | lyrics and symbol lines are matched to notes without regard to overlays, as the section says to do instead; an `&` in an `s:` line is an error, and in `w:` a letter |

- **A warning is not an error for a mod and is one for us.** The loader gives a piece's
  warnings with its file, once, in the log, and the piece plays. `cargo xtask music --check`
  fails a **built-in** piece with any warning: our own transcriptions are written in 2.1's
  recommended forms. That is a rule about our files, not a reading of the standard.

### 4.2 Three answers, and never a fourth

Every construct of the standard gets exactly one:

| Answer | Meaning |
|---|---|
| **Played** | it changes what sounds, and it does |
| **Ignored** | it only typesets, or is metadata: parsed fully (so its syntax errors are still errors), kept in the AST, and listed once in the dump's "ignored" summary |
| **Refused** | it would change what sounds and is not played yet: an error with line and column that says so. Never silently dropped |

"Refused" is the staging valve, not a resting place: the table's last column says which PR
moves each row to "played". There is no fourth answer: a construct the parser does not know
is a syntax error.

| § | Construct | Answer | Notes |
|---|---|---|---|
| 2.2 | file header, tune header, tune body; `X:` first, `T:` second, `K:` last; many tunes in a file | played | the performance names the tune by its `X:` (default: the only one) |
| 2.2.3 | free text, typeset text | ignored | |
| 2.2.5, 2.2.6 | comments `%`, remarks `[r:…]`, line continuation `\` | played (as syntax) | |
| 2.3 | embedded abc in other documents | n/a | we read `.abc` files only |
| 3.1.6 | `M:` meter, `C`, `C\|`, `none`, complex `(2+3+2)/8`, changes in the body; no `M:` at all | played | sets bar lengths (§5.3) and the beat of cues. No `M:` is free meter, as `M:none` (§3.1.6: "When there is no `M:` field defined, free meter is assumed") |
| 3.1.7 | `L:` unit note length; the default from the meter (under 0.75: 1/16, else 1/8) | played | |
| 3.1.8 | `Q:` tempo, every 2.1 form; a text-only `Q:"Andante"` | played; text-only is ignored | the performance may override (§6.3). `Q:120` and `Q:C=120` are deprecated: played, with a warning (§4.1) |
| 3.1.9 | `P:` parts: the order in the header (`A3`, `(AB)2`, dots), the marks in the body | played | bounded expansion (§5.4) |
| 3.1.14 | `K:` key: tonic, mode (three letters, any case), modifying accidentals, `exp`, `none`, `HP`, `Hp`; clef on the same line | played | |
| 3.1.x | `B: C: D: F: G: H: N: O: R: S: T: W: Z:` | ignored | `C: S: Z: N:` are read by the provenance check. `A:`, `E:`, and a many-line `H:` are deprecated: ignored, with a warning (§4.1) |
| 3.1.17 | `I:abc-charset` | played (as syntax) | `utf-8` and `us-ascii` are read, as the standard requires of every reader; a file that says `us-ascii` and holds a byte above 127 is an error. The `iso-8859` sets are optional in the standard and are **refused** by name |
| 3.1.17 | `I:abc-version`, `I:abc-creator` | played (as syntax); ignored | a version under 2.1 refuses the file or the tune (§4.1) |
| 3.1.17 | `I:linebreak` (`$`, `!`, `<EOL>`, `<none>`), `I:decoration` (`!`, `+`) | played (as syntax) | they change how the text is read, and it is read so. `I:linebreak !` and `I:decoration +` are deprecated: read, with a warning (§4.1) |
| 3.1.17 | `I:abc-include` | **refused** | until a piece needs it |
| 3.2, 3.3 | inline fields `[K:…]`, field continuation `+:` | played | |
| 4.1, 4.2 | pitches, octave marks, accidentals `^ = _ ^^ __` | played | scope: §4.3 below |
| 4.3, 4.4 | lengths, fractions, `/` shorthands, broken rhythm `>` `>>` `>>>` and mirrors | played | broken rhythm between unequal notes is undefined by the standard: **refused** |
| 4.5 | rests `z x`, bar rests `Z X` with counts | played | |
| 4.6 | clefs; `transpose=`, `octave=`; `middle=`, `stafflines=` | `transpose`, `octave`, and a clef's `+8`/`-8` played; the rest ignored | volatile in the standard: §4.3 |
| 4.7 | beams (spacing between notes) | ignored | |
| 4.8–4.10 | bar lines of any shape, repeats `\|: :\| ::`, `\|::` and `::\|` (three times, and so on), a `:\|` with no `\|:` before it, first and second endings, variant endings with lists and ranges `[1,3,5-7` | played | §5.5; bounded expansion |
| 4.11 | ties `-`, slurs `()`, dotted forms; into, out of, and between chords | played | a tie joins notes, after the repeats are unrolled (§5.6); a slur is a mark the performance turns into a gate (§6.2) |
| 4.12 | grace notes `{…}`, acciaccatura `{/…}` | played | their length is the software's by the standard: the performance's (§6.2) |
| 4.13 | tuplets `(p:q:r`, every default | played | compound time is the standard's list (6/8, 9/8, 12/8): §4.3 |
| 4.14 | decorations on notes, chords, notes inside chords, rests, and bar lines: see §4.4 | by kind | |
| 4.15 | symbol lines `s:` | played | its decorations land on its notes |
| 4.16 | redefinable symbols `U:` | played | |
| 4.17 | chords `[CEG]`, unisons, lengths inside and outside, notes of different lengths in one chord | played | each note sounds its own length; the chord advances by its first note's, as the standard says (§5.2) |
| 4.18 | chord symbols `"Am7"` | ignored | the standard defines no playback for them; a made-up accompaniment is not in any old score |
| 4.19 | annotations `"^text"` | ignored | |
| 5 | lyrics `w:` `W:` | ignored | aligned and checked, not sung |
| 6.1 | typesetting: line breaks, `y` spacing | ignored | |
| 7 | voices `V:`, their properties, inline `[V:…]`, voice overlay `&` (and `&&`) | played | a voice with no `[[voice]]` in the performance fails the load (§6.1) |
| 9 | macros `m:`, static and transposing | played | expanded before parsing; a span inside an expansion points at the use and names the macro |
| 11.1 | `%%score`, `%%staves` | ignored | parsed; a voice it names must exist |
| 11.2 | `%%MIDI voice … instrument= bank=`, `%%MIDI chordprog` | ignored | the performance file is the one home of who plays what, and a program number is a name for a timbre, not a note |
| 11.2 | `%%MIDI voice … mute` | **refused** | it silences a voice, so it changes what sounds: by the three answers it cannot be ignored. A voice is left out by leaving it out of the score. Any other `%%MIDI` line is refused too: the standard defines none, and it could only mean "sound different" |
| 11.3 | `%%propagate-accidentals`, `%%writeout-accidentals` | played; ignored | §4.3 |
| 11.4, 11.5 | formatting and application directives | ignored | an unknown `%%` directive is ignored, as the standard asks |

### 4.3 Where the standard is silent or volatile

Each has a decision, a test in the corpus, and a line in the abcjs comparison (§15.2).

| Question | Decision |
|---|---|
| How far an accidental reaches | `%%propagate-accidentals` as §11.3 defines it, default `pitch` (every octave, to the bar's end). **A built-in piece must state the directive** (the check command refuses one that does not), so no built-in note depends on a default the standard marks volatile |
| An accidental on a tied note across a bar line | the tied note keeps its pitch; the accidental does not carry into the new bar for other notes |
| `transpose=` and `octave=` together; a clef's `+8` | they add. All three move what sounds. `middle=` moves nothing (the standard says so) |
| Which tempo a `Q:` with several beat lengths means | their sum, as §3.1.8's example says |
| The `!D.C.!` family and repeats | §4.4 |
| A bar that does not fill its meter | §5.3 |
| A key's modifying accidentals: `K:D =c` against `K:D =C` | the letter's case places the accidental on the staff, for typesetting. For playback it applies to that note name in **every octave**, as abcjs does. A corpus case holds both spellings to the same notes |
| Which meters are compound, for `(5`, `(7`, `(9` | the standard's list, read as a list: 6/8, 9/8, and 12/8 give three, **every other meter two, 3/8 included**. What abcjs does with 3/8 and with 6/4 is recorded by the corpus (§15.2). **A built-in piece must write `q` in full** (`(5:3:5`) wherever the default depends on the meter; the check command refuses one that does not, so no built-in note rests on this |
| A `:\|` with no `\|:` before it | §5.5: the standard's own rule |
| Nested or overlapping repeats; an ending that no pass ever reaches | refused, with both places named |
| A tie whose next note is not the same pitch; a tie into a rest; an enharmonic tie; a tie across an overlay | §5.6 |
| `P:` with `V:` (the standard: volatile) | a part mark applies to every voice at that moment; a voice with music under a part the others lack is refused |

### 4.4 Decorations (§4.14)

| Decoration | Answer | What the performance does with it (§6.2) |
|---|---|---|
| `!pppp!` … `!ffff!`, `!sfz!` | played | a gain |
| `!crescendo(!` `!<(!` … `!diminuendo)!` `!>)!` | played | a gain ramp between the marks around it |
| `.` staccato, `!tenuto!`, `!wedge!`, `!>!` `!accent!` `!emphasis!` `L` | played | a gate; a gain bump |
| `!fermata!` `H`, `!invertedfermata!` on a note, a chord, or a rest | played | time is stretched under it, for every voice (§6.3). On a rest it stretches the rest |
| `!fermata!` on a bar line | **refused** until a piece needs one | it is a pause *between* two moments: time added where the score has none. Nothing else inserts time, and the rule (how long, and what a held note does across it) is decided against the first score that has one |
| a dynamic on a rest or a bar line | played | the voice's dynamic from there on |
| any other decoration on a rest or a bar line | ignored | nothing to articulate or ornament. Listed in the dump's summary |
| `!breath!`, the phrase marks | played | a short gap before the next note |
| `!trill!` `T`, `!trill(!` `!trill)!`, `!lowermordent!` `!mordent!` `M`, `!uppermordent!` `!pralltriller!` `P`, `!roll!` `~`, `!turn!` `!turnx!` `!invertedturn!` `!invertedturnx!`, `!arpeggio!`, `!slide!` | played | notes |
| `!segno!` `S`, `!coda!` `O`, `!D.S.!`, `!D.C.!`, `!dacoda!`, `!dacapo!`, `!fine!` | **refused** until a piece needs one (after M2) | the standard names them and defines no reading (are repeats taken again? where does "al fine" come from?). The reading is decided with the first score that has one, against that score |
| `!0!`–`!5!`, `!upbow!` `u`, `!downbow!` `v`, `!open!`, `!thumb!`, `!snap!`, `!+!` `!plus!` | ignored | fingering and bowing: how a hand does it, not what sounds (a later patch may read `!snap!`, `!+!`) |
| an unknown `!name!` | ignored | the standard: "should be ignored". Listed in the dump's summary, so a typo is seen |

### 4.5 Errors

Every error is `file:line:column`, the construct, and what to write instead where there is
one answer. Columns count characters, not bytes. An error inside a macro's expansion, a
repeat's second pass, or a part's third playing points at the **written** place and says
which pass. The parser recovers at the next bar line and reports up to 20 errors at once, so
a transcriber fixes a page at a time; the compiler stops at its first. **Warnings** (§4.1's
deprecated forms, and nothing else) have the same shape and never stop anything.

## 5. From text to a timeline

### 5.1 The stages

| Stage | In → out | What it settles |
|---|---|---|
| `abc::parse` | text → AST | syntax. Every node has a span. Nothing is interpreted: a note is a letter, marks, and a length as written |
| `expand` | AST → **Timeline** | meaning that is local to ABC, **in this order**: (1) macros and `U:`; (2) for each voice, the written music: unit lengths, broken rhythm, tuplets, chords, bar rests, overlays into layers; (3) repeats, endings, and parts **unrolled** into the played order (§5.5); (4) on the played order: key and accidentals, transposition, and then **ties joined** (§5.6). A tie before `:\|` has a different partner on each pass, so ties can only be joined after the unrolling |
| `perform` | Timeline + performance → **Score** | meaning that is ours: channels and patches, dynamics to gain, marks to gates, ornaments to notes, graces, fermatas, lanes, tempo, the loop |

### 5.2 The Timeline

Format-neutral: nothing in it is ABC's. An MNX importer (§13.3) will produce it too.

```rust
pub struct Timeline {
    pub voices: Vec<TimelineVoice>,   // in the order the score names them
    pub bars: Vec<Bar>,               // the bar map, unrolled: number as written, pass, start, meter
    pub tempo: Vec<TempoMark>,        // the score's own Q:, at their times
    pub length: Time,
}
pub struct TimelineVoice { pub id: String, pub name: String, pub items: Vec<Item> }
pub struct Item {
    pub at: Time,
    pub length: Time,                 // the advance: how far the voice moves on. Before any gate
    pub notes: Vec<ChordNote>,        // empty: a rest. Several: a chord
    pub marks: Marks,                 // on the whole item: dynamics, articulations, ornaments,
                                      // slur and hairpin ends
    pub graces: Vec<Grace>,
    pub span: Span,                   // where it was written
}
pub struct ChordNote {
    pub pitch: Pitch,
    pub length: Time,                 // this note's own; ties already joined into it (§5.6)
    pub marks: Marks,                 // on this note alone: `[!accent!CE]`
    pub span: Span,
}
```

A chord is not one length with several pitches. The standard (§4.17) lets a chord's notes
differ in length ("the chord duration is that of the first note", and playback "should not
have any difficulty"), ties each note on its own (§4.11: `[C-E]` ties the C, `[CE]-` both), and
puts decorations on single notes of a chord (§4.14). So each note of an item has its own
length and marks, and `Item::length` is the first note's: the advance. A plain note is an
item of one.

### 5.3 Bars must add up

For every voice, the lengths in a bar must sum to its meter. The compiler refuses a bar that
does not ("bar 44, voice Hn3: 5/8 of music in a 6/8 bar"), with three exceptions the standard's
own practice needs: the first bar of a tune or a part (a pickup), a bar cut by a repeat or
section line whose two halves together are whole, and anything in free meter: under `M:none`,
and in a tune with no `M:` at all, which the standard reads as free meter (§3.1.6). A
**built-in** piece must have an `M:` (the check command), so ours are always proofread. In a
chord of unequal notes it is the advance that is summed. All voices must end at the same time. This is the transcriber's best proofreader: a dropped dot in bar
97 of a horn part is found at load, not by ear in bar 110.

### 5.4 Bounded

`P:(A99)99` is nine thousand playings. The unrolled piece may hold at most `bars` bars and
`notes` notes (`limits.toml`, §9.4); past either the compiler stops with the count. Rational
arithmetic is checked: a length whose denominator overflows is an error at its note, not a
wrapped number. Every time of a piece must sit on one grid: the least common multiple of all
their denominators may not pass 2^32 (§7.3 says why).

### 5.5 Repeats, unrolled

- **A `:|` with no `|:` before it** goes back to the latest of: the start of the tune, a
  part's mark (`P:`), a double bar (`||`, `|]`, `[|`), or the end of the repeat before it.
  This is the standard's own recommendation to players (§4.8), and §4.9 notes that "in many
  abc files the `|:` may not be present"; it is one rule with one answer, so a strict reader
  can follow it. The same start serves a `[1` … `:|` `[2` whose `|:` is missing.
- `|::` … `::|` is played three times, `|:::` four, and so on (§4.8). Where the two ends
  disagree on the count the piece is refused, with both places.
- `::`, `:|:`, and `:||:` are one thing. Bar lines of any other shape are read liberally, as
  the standard asks: a run of `|`, `[`, `]`, and `:` is a bar line, and its colons say which.
- An ending `[N` is played on pass `N` of its section; with `P:` parts, on the part's `N`th
  playing (§4.10). An ending no pass reaches (a `[3` in a section played twice) is refused:
  it is a typing mistake, never music.
- **Refused**: a `|:` inside an open `|:` … `:|` (nested), and a repeat that crosses a part
  mark (overlapping). The standard defines neither.
- Voices need not repeat alike in the text, but after unrolling all must have the same
  length (§5.3).

### 5.6 Ties, joined on the played order

A tie belongs to **one note** (in a chord, to the notes it is written on) and is joined after
the unrolling, to the next item of the same voice and layer as it is *played*:

| Case | Rule |
|---|---|
| the next item has a note of the same sounding pitch | the two become one note: the lengths add; the marks are the first's. A dynamic on the second still sets the voice's dynamic for what follows |
| the next item has no such note (another pitch, or the repeat's other ending leads elsewhere) | an error at the tie, naming the pass: "bar 16, pass 2: the tie on d has no d to reach" |
| the next item is a rest or a bar rest | an error at the tie |
| an enharmonic tie, `^c-_d` | joined. Pitch here is what sounds, in equal temperament, and old scores do tie across a change of key signature. The dump's summary counts them, so a slip is seen |
| across a bar line | joined; the accidental does not carry to the bar's other notes (§4.3) |
| across a repeat or into an ending | by the played order: the last note before `:\|` reaches the first note after `\|:` on the pass that goes back, and the note after the `:\|` on the pass that goes on. Each is checked on its own pass |
| across an overlay `&` | within a layer. Layer `n` of one bar runs on into layer `n` of the next; a tie out of a layer the next bar does not have is an error. A tie never crosses from one layer to another |
| a tie on the piece's last note | an error |
| a chain `c-c-c` | joined left to right into one note |

Each row is a corpus case with its line in the abcjs comparison (§15.2), and where abcjs
does otherwise the difference is a line of `differences.toml`.

## 6. The performance file

ABC is a score format. It does not say which patch plays a voice, how loud *piano* is on
our synth, how a swell is shaped, or where a loop turns. The performance file says exactly
those, and nothing the score already says.

### 6.1 The file

```toml
# assets/music/rheingold_vorspiel.toml
[piece]
tune = 1                 # the X: number in the .abc; may be left out when there is one
gain = 0.0               # dB trim after the loudness reference (§10.5)

[tempo]                  # optional: replaces every Q: of the score (§6.3)
beat = "3/8"
bpm = 60                 # an integer or a fraction "121/2": never a decimal. Tuned by ear in M4b

[[tempo.ramp]]           # a ritardando, compiled into steps (§7.3)
from = "125"
to = "137"
bpm = 52                 # the tempo the ramp ends on, and holds after
step = "1/8"             # must divide the ramp's span

[[voice]]                # one for each V: of the score, by its id
id = "Cb"
patch = "contrabass"     # a sound id of assets/data/sounds/
pan = -0.2               # −1 left to 1 right
gain = -3.0              # dB
voices = 2               # the most of its notes sounding at once, tails included (§9.4)
gm = 44                  # General MIDI program, for the export only (§13)

[[voice]]
id = "Hn1"
patch = "horn"
pan = 0.15
gate = 1.0               # this voice's default gate, over [gate].default

[[lane]]                 # automation, keyed by bar and beat
voices = ["Hn1", "Hn2", "Vn1"]     # or "all"
param = "gain"
points = [
  { at = "125", value = 0.0 },     # dB, on top of everything else
  { at = "134", value = -60.0 },
]

[loop]
from = "1"
rest = 4                 # seconds of silence before the turn: an integer or a fraction "7/2"
```

- **Positions** are `"bar"`, `"bar:beat"`, or `"bar:beat+fraction"` (`"17"`, `"17:4"`,
  `"17:2+1/2"`), and `"end"`. Bars are numbered **as the score is written**: the first whole
  bar is 1, a pickup is 0. A bar played more than once takes `@pass` (`"12@2"`); without it
  a position in a repeated bar means every pass. A beat is the meter's denominator (in 6/8,
  1 to 6).
- **Validated against the score**, all at load, each error naming the performance file's
  line: every `[[voice]]` id is a voice of the score and every voice of the score has one;
  every position's bar exists and its beat is inside that bar's meter; a lane's points rise
  in time; a ramp's `from` is before its `to`, its `step` divides its span, and no two ramps
  overlap; the loop's `from` is a bar line.
- **Numbers that reach time are exact**: `bpm`, `rest`, and `[time].fermata` are integers or
  fraction strings (`"7/2"`), and a decimal there is an error ("write 121/2, not 60.5").
  Every other number (a gain, a pan) is a toml number turned into fixed point by the one
  function of §14.
- **The loop** (§7.4) runs from `from` to the end of the piece, then `rest` seconds of
  silence, then `from` again. The rest is in **seconds**, not in note lengths: after a
  ritardando "two bars" would be an argument about which tempo, and a silence has none.
  There is no `to`: bars after a loop's end would never be heard, so the piece ends where
  its score ends.
- **Validated against the sounds**, in core: every `patch` exists, has a `root` (§9.1), and
  is of category `music`.
- Unknown fields are errors. Every number has a range in `README.toml`; one outside it fails
  the load. Nothing is clamped.

### 6.2 `defaults.toml`: what a mark means

The same tables, for every piece; a piece's own file may restate any of them. All starting
numbers, tuned by ear in M4b.

| Table | Fields | Default | Meaning |
|---|---|---|---|
| `[dynamics]` | `pppp` … `ffff` | −25, −25, −18, −13, −9, −6, −3.3, −1, 0, 0 dB | a mark's gain. The defaults are the velocity table of the standard's §4.14 (30, 45, 60, 75, 90, 105, 120, 127) read as `40 log10(v / 127)` |
| | `start` | `"mf"` | before any mark: the standard's default |
| | `sfz` | +6 dB on its note, then back | |
| | `accent` | +3 dB on its note | |
| | `hairpin` | 6 dB | a hairpin with no mark at its far end moves this far. One between two marks joins them |
| `[gate]` | `default` | 0.92 | the share of a note's written length that sounds |
| | `slur` | 1.0 | inside a slur, all but the last note |
| | `tenuto` | 1.0 | |
| | `staccato` | 0.5 | |
| | `wedge` | 0.25 | |
| | `breath` | 1/16 | whole notes cut from the end of the note before the mark |
| `[time]` | `fermata` | 2 | a note or rest under one lasts this many times its length, and so does that stretch of every voice (§6.3). An integer or a fraction |
| `[grace]` | `length` | 1/32 | each grace note, in whole notes |
| | `acciaccatura` | 1/64 | |
| | `takes` | `"before"` | the time comes off the note before; `"on"`: off its own note. The rules below say when "before" cannot be |
| | `most` | 1/2 | the largest share of a note that graces may take from it |
| `[ornament]` | `trill` | `{ step = "1/32", from = "main" }` | alternates with the next scale degree above, for the note's length |
| | `mordent`, `pralltriller` | `{ step = "1/32" }` | main, neighbour, main |
| | `turn`, `invertedturn` | `{ step = "1/16" }` | four notes around the main |
| | `roll` | `{ step = "1/16" }` | the Irish roll: main, upper, main, lower, main |
| | `arpeggio` | `{ spread = "1/32" }` | a chord's notes enter this far apart, low to high |
| | `slide` | `{ from = -2, over = "1/32" }` | a pitch ramp into the note, from so many semitones |

- Ornament neighbours are **scale degrees of the key in force**, with the bar's accidentals:
  a trill on G in E-flat major reaches A-flat.
- **A dynamic belongs to its voice.** A hairpin becomes per-note gains for notes that start
  under it, and a **note ramp** for a note held across it: a horn's long note swells.
- Every ornament and grace is expanded into notes of the event list, with the span of the
  note it decorates. Nothing after the compiler knows what a trill is.
- **Where graces take their time.** With `takes = "before"`, the time comes off the item
  before, in the same voice and layer, as played. It comes off the graced note itself
  (`"on"`) instead when there is nothing to take it from:

  | Case | Then |
  |---|---|
  | the graced note is the first of the piece or of its voice | `"on"` |
  | the item before is a rest | `"on"`: a rest is not shortened, so the silence written is the silence heard |
  | the graces are longer than `most` of the note before | `"on"` |
  | the note before is tied into the graced note (`c-{d}c`) | refused at the grace: the two are one note, and a grace in the middle of a note is not a thing |
  | `"on"`, and the graces are longer than `most` of their own note | the graces are shortened alike, exactly, so that together they take `most` of it |

  So no note is ever left with no length (§15.3's "every length is above zero"), and each
  row is a hand fixture.
- **An ornament that does not fill its note.** A trill, mordent, turn, or roll is made of
  whole `step`s. A trill fills the note with as many whole steps as fit, and **what is left
  joins the last step, which is always the main note**: a trill never ends on its neighbour
  and never has a short last step. An ornament of fixed length (a mordent, a turn, a roll)
  is played at its `step` and the main note holds what remains; if the note is shorter than
  the ornament's steps, the steps are shortened alike to fill it exactly.

### 6.3 What the performance may not do

It may not add, remove, or move a note of the score, or change a pitch. Tempo is the one
thing both layers can say; the performance wins, because the score's `Q:` is the edition's
and the performance's is ours. A different arrangement is a different `.abc`.

**The tempo map is built in three layers, in this order** (§7.3 has the arithmetic):

1. **The base.** The score's `Q:` marks, each from its place to the next. If the performance
   has a `[tempo]`, it replaces **all** of them: the piece has that one tempo, and the
   score's later `Q:` changes are dropped with the first (the dump lists them as replaced).
   A piece with neither is refused: the standard gives no default tempo.
2. **The ramps.** Each `[[tempo.ramp]]` replaces the base over its span with its steps, and
   its last tempo holds from its end until the next base mark or ramp.
3. **The fermatas, multiplied on top.** A fermata is the score's mark, not a tempo of the
   score's, so it survives a `[tempo]`. Over the stretch of its note or rest, whatever the
   first two layers say is slowed by `[time].fermata`. Inside a ramp it slows those steps;
   the stretch's two ends become entries of the map.

Two voices may hold fermatas at once only over **the same stretch** (the same start and the
same end): then it is one fermata. Stretches that overlap otherwise (a long note's under a
short note's) are refused, naming both notes: the score is asking for two different pauses
at one moment, and a conductor would have to choose.

**Not in the first build**, with where each goes when a piece needs it: per-note synth
effects (chip arpeggios, duty changes) are lanes on patch parameters, refused until the
player plays them; drums are either ABC's `clef=perc` with a map in the performance or rows
in the performance file, compiled to the same list, decided with the first piece that has
drums (our own power metal); echo is audio §14's.

## 7. The event list

### 7.1 The types

```rust
pub struct Score {
    pub channels: Vec<Channel>,   // one a voice: patch id, pan, gain, voice cap, name
    pub notes: Vec<Note>,         // sorted by (onset, channel, pitch, id)
    pub note_ramps: Vec<NoteRamp>,     // sorted by (note, from)
    pub channel_ramps: Vec<ChannelRamp>, // sorted by (channel, param, from)
    pub tempo: TempoMap,          // §7.3
    pub bars: Vec<Bar>,
    pub length: Time,
    pub looped: Option<Loop>,     // §7.4: from, and the rest in exact seconds
}
pub struct Note {
    pub id: NoteId,        // u32: its place in the order above, so ids are stable and dense
    pub channel: u16,
    pub onset: Time,
    pub length: Time,      // sounding: after the gate. Always above zero
    pub pitch: Fixed,      // semitones, 60 = middle C, 16.16 fixed point
    pub gain: Fixed,       // dB, 16.16 fixed point: dynamics, accents
    pub span: Span,        // the written note it came from
}
pub struct NoteRamp    { pub note: NoteId, pub param: NoteParam,  pub from: Time, pub to: Time, pub start: Fixed, pub end: Fixed }
pub struct ChannelRamp { pub channel: u16, pub param: ChanParam, pub from: Time, pub to: Time, pub start: Fixed, pub end: Fixed }
pub enum NoteParam { Gain, Pitch }      // dB; semitones. Added to the note's own
pub enum ChanParam { Gain, Pan }        // dB; −1 to 1
```

**What is MIDI 2.0's** (§19; the PR that writes the exporter checks each against the
specification's text): a note has an identity that later messages address; pitch and
loudness are high-resolution numbers, not 7-bit steps; a note carries its own pitch and its
own controllers, so two notes on one channel bend apart; a channel has controllers of its
own. **What is not**: a note is one record with a length, not two messages; time is a
rational of a whole note, not ticks; values are in the units the synth uses (dB, semitones),
not 32-bit shares of an unstated range; and identity is an id, not "channel and note
number", so a unison (`[CC]`, two horns on one staff) is two notes with no trick.

**NoteOn and NoteOff are a view.** `Score::wire()` yields `NoteOn`, `NoteOff`, the ramps,
`Tempo`, and `Loop` in time order: #2303's event names, for the exporter, the dump, and the
tests that speak of them. The list itself stores whole notes, because:

- "every NoteOn has its NoteOff, after it" cannot be false of a record with a positive
  length (it is still tested, on the view);
- a voice that knows its length when it starts is a closed formula of time (audio §4.1), and
  needs no message to end;
- the polyphony of every moment is a sum over intervals, so the voice limit is checked at
  load (§9.4).

**A channel's control is a function of the position, not a state.** A channel's gain (and
its pan) at a position of the score is: the voice's own `gain`, plus every lane on it. A
lane is a curve over the **whole** piece: before its first point it has its first point's
value, between points a straight line, after its last point its last point's value. So "what
is this channel's gain at bar 1" has an answer that does not depend on what was played
before, and the loop's turn (§7.4) has nothing to forget.

### 7.2 Time

`Time` is a reduced fraction of a **whole note**, `i64` over `i64`, with checked arithmetic.
ABC's lengths are fractions of a whole note already, tuplets bring 3, 5, 7, and 9 into the
denominator, and nothing is ever rounded to a tick. The *Vorspiel* is 136 bars of 6/8: 102
whole notes exactly.

### 7.3 The tempo map: exact seconds, and the proof that they fit

**The representation.** A tempo is kept as its **period**: seconds a whole note, a fraction.
`Q:3/8=60` is 60 beats of 3/8 a minute: 8/3 seconds a whole note. The tempo map is a list of
segments, each a stretch of the score with one period:

```rust
pub struct TempoMap {
    pub grid: u64,              // D: every time of the piece is a whole number of 1/D whole notes
    pub base: u64,              // B: every period of the piece is a whole number of 1/B seconds
    pub segments: Vec<Segment>, // in order, covering the piece, no gaps
}
pub struct Segment { pub from: u64, pub period: u64 }   // from: in 1/D; period: in 1/B seconds
```

Both denominators are **one number for the whole piece** (the least common multiple of the
ones written), so no sum ever has to find a common denominator. The second at which a
position `t = n / D` falls is

```
S(t) = N(t) / (D × B)        N(t) = Σ over the segments before t:  ticks_in_segment × period
```

an integer over a constant. The sample it falls on, at a rate, is

```
sample(t) = floor( (2 × N(t) × rate + D × B) / (2 × D × B) )        round half up, in u128
```

**A ritardando is steps whose periods rise in a straight line.** `[[tempo.ramp]]` from one
tempo to another over `N` steps (`N` = its span / its `step`, a whole number) gives step
`k = 0 … N − 1` the period

```
p_k = p_0 + (p_1 − p_0) × (k + 1) / N
```

where `p_0` is the period in force before the ramp and `p_1` the period of the `bpm` it
names. The last step has the new tempo, and it holds after. It is the *length of a beat*
that grows evenly, not the number of beats a minute that falls evenly:

- every `p_k`'s denominator divides `den(p_0) × den(p_1) × N`. It does not depend on `k`, so
  the common denominator `B` stays small;
- the ramp's whole length is an arithmetic series, `step × (N × p_0 + (p_1 − p_0) × (N + 1) / 2)`,
  which a reviewer checks with a pencil;
- to the ear the two are the same gesture. A player does not slow down by a formula.

Reading the *tempo* (beats a minute) off a straight line was the first draft's rule, and it
is wrong for this purpose: each step's period is then `60 / bpm_k` with a different
denominator for every `k`, and their sum is a harmonic series. For the example below it has
a 492-bit denominator, measured. So was a fixed-point bpm: the same series.

**The worked example**, a hand fixture of §15.3 and §15.4. 6/8, `Q:3/8=60`; from bar 125 to
the end of bar 136 a ramp to 52, `step = "1/8"`:

| | |
|---|---|
| `p_0`, `p_1` | 8/3 and 40/13 seconds a whole note |
| `N` | 12 bars × 6 eighths = 72 |
| `p_k` | `8/3 + (16/39) × (k + 1) / 72` |
| `B` | 351 (it must divide 3 × 13 × 72 = 2808): 9 bits |
| `D` | 8 |
| bars 1 to 124 | 93 whole notes × 8/3 = 248 s |
| the ramp | `1/8 × (72 × 8/3 + 16/39 × 73/2)` = 1009/39 s (25.87 s; at a steady 60 it is 24 s, at 52 it is 27.69 s) |
| the piece | 10681/39 s (4 min 33.87 s) |
| its last sample | 12 077 746 at 44 100 Hz; 13 145 846 at 48 000; 26 291 692 at 96 000 |

**The bound.** Four numbers are limited, and the loader **refuses** a piece past any of
them, naming what pushed it over ("the tempo ramp at bar 125 takes the periods' common
denominator past 2^48: use a rounder tempo or a coarser step"):

| Quantity | Limit | Is |
|---|---|---|
| `D`, the grid | ≤ 2^32 | the lcm of the denominators of every onset, end, ramp end, lane point, and segment boundary. Tuplets of 3, 5, 7, 9, and 11 inside 1/1024 notes are 2^10 × 3465, under 2^22 |
| `B`, the periods' base | ≤ 2^48 | the lcm of every segment's period denominator, ramp steps and fermatas included |
| `T`, the piece's seconds (one pass with its rest) | ≤ 2^17 s | 36 hours |
| `rate` | ≤ 2^20 Hz | 1 048 576: above every device there is |

The largest number the formula above forms is its numerator:

```
2 × N(t) × rate + D × B   <   2 × (T × D × B) × rate + D × B   ≤   2^(1 + 17 + 32 + 48 + 20) + 2^80   <   2^119
```

since `N(t) = S(t) × D × B ≤ T × D × B`. It is under 2^128 with nine bits to spare, **for
every piece the loader accepts**, so the arithmetic cannot overflow and is not "checked" in
the sense of hoping. It is done in `u128` with checked operations all the same, and a
property test builds pieces at all four limits at once and compares each sample number with
a big-integer implementation that shares no code (§15.4). The *Vorspiel* at 96 kHz uses
about 40 of the bits (`D` 4, `B` 9, `T` 9, the rate 17, and one).

- **One tempo map a piece, one clock.** Every voice, ramp, and loop reads it. There is no
  second notion of time until the device's sample counter.
- **A tempo is a function of the position.** A segment says what the tempo *is* over a
  stretch, never "change by". So the tempo at any position does not depend on what was
  played before it.
- **A fermata** is the segments under its stretch with their periods multiplied by
  `[time].fermata` (§6.3): its two ends are segment boundaries, and its factor's denominator
  joins `B`.
- **Tempos are written exactly** (§6.1): an integer or a fraction, never a decimal, so `p`
  has the denominator its author sees.

### 7.4 The loop

```rust
pub struct Loop { pub from: Time, pub rest: Ratio }   // rest: seconds
```

A looped piece is played as **the lead, then the body again and again**:

```
0 ──── lead ──── from ───────────── body ───────────── end ── rest ──┐
                   ▲                                                  │
                   └──────────────────────────────────────────────────┘
```

| Part | Is | Played |
|---|---|---|
| the **lead** | everything before `from`: a pickup bar, an introduction | once |
| the **body** | from `from` to the end of the piece | on every pass |
| the **rest** | `rest` seconds of silence after the body (tails ring into it) | on every pass |

- **A pickup.** If the score has a pickup bar and the loop's `from` is bar 1, the pickup is
  the lead: heard once, before the first pass, and not again. To hear it on every pass, the
  loop starts at it: `from = "0"`. With `from` at the piece's start there is no lead.
- **The pass's length is an exact number of seconds that belongs to the looped score**:
  `L = S(end) − S(from) + rest`, a fraction over `D × B × den(rest)`. The tempo map is not
  handed to anything beside the loop: both are fields of the one `Score`, and `L` is
  computed from them once. `den(rest)` is folded into `B`, so §7.3's bound covers it.
- **The tempo across the turn** needs no rule, because a tempo is a function of the position
  (§7.3): every pass reads the same segments over the same stretch. A ramp or a fermata may
  lie anywhere, across `from` included.
- **A channel's controls across the turn** need no rule either, for the same reason (§7.1):
  each pass's notes read the curve at their own positions, and the curve at `from` is what
  it is. **A lane that fades a channel to −60 dB by the end leaves it at its opening value
  on the next pass**, because the opening value is the lane's first point, not "wherever it
  was". The timed score still writes that value down as an explicit first segment of every
  pass, and the cursor goes back to it at every turn (§10.2), and the test compares the
  first pass with the second (§15.4).
- **Nothing may sound across `from`** when there is a lead: a note or a note ramp that
  begins before `from` and ends after it is refused, with the note. It would sound on the
  first pass and be missing from every other.
- **Tails cross the turn.** A note's release may ring through the rest and under the next
  pass's first notes. The voice check counts them there (§9.4). A pass shorter than the
  longest tail of its piece is refused (a tail would ring under its own next pass's tail).
- **A loop does not drift.** Pass `k` of the body begins at sample
  `O_k = round((S(from) + k × L) × rate)`, each from zero, never by adding a rounded length
  (§10.2 has how, without a number that grows).

### 7.5 The dump

`dump::score` writes the list as text, one event a line, stable and diffable: the `insta`
snapshots hold it, `cargo xtask music --dump` prints it, and it is what a reviewer reads when
a performance changes.

```
score rheingold_vorspiel  tune 1  136 bars  length 102  loop from 0 rest 4 s  pass 10837/39 s
tempo   0        3/8 = 60        period 8/3
tempo   93       ramp 72 × 1/8   period 8/3 → 40/13
channel 0 Cb     contrabass  pan -0.20  gain -3.00  voices 2  peak 1
note    #0       0        +102     ch0  Eb1   27.0000  -21.00 dB   bar 1:1    @14:3
note    #1       3        +99      ch1  Bb1   34.0000  -18.00 dB   bar 5:1    @21:3
ramp    ch4 gain 93       ..99     0.00 → -60.00                   bar 125:1
voices  peak 27 at bar 97:4 (limit 32)
ignored 3× chord symbol, 12× fingering
warning none
```

(The numbers are illustrative.) A second form, `dump::timeline`, shows the stage before the
performance, for the parser's and the expander's snapshots.

## 8. The pattern query

```rust
pub trait Pattern {
    /// Every event whose onset is in [from, to), in order, added to `out`.
    fn query(&self, from: Time, to: Time, out: &mut Events);
}
```

**A compiled score is not asked. It is walked** (§10.2): everything it will ever play is
known when it is loaded, so there is no question to put to it while it plays, and the audio
thread reads its timed form with an index.

The trait is kept for what does have something to decide late: **generative patterns**,
later. They answer the query from a function and a seed (presentation randomness: never
core's). Combinators (layer, transpose, crossfade, seeded variation) take patterns and are
patterns. None is built now.

- **Onsets, half-open.** An event is answered by exactly the span its onset falls in. So the
  answers over any cut of a stretch into spans, joined, are the answer over the whole
  stretch, each event once. A compiled `Score` implements the trait too (two binary searches
  and a copy), for the dump, the exporter, and this property's test (§15.3); it is not how a
  score is played.
- **A query may allocate, so it is never asked on the audio thread; and it is never asked on
  the game's thread.** When generative patterns come they run on a **sequencer thread of the
  audio side**, owned by the engine's audio module beside the set-up thread (§11.2): it asks
  a little ahead of the audio clock and hands the audio thread timed notes over a ring. How
  far ahead, and what an empty ring does, are that design's questions; they concern a thread
  whose only work is this, not a game frame. Nothing in this document's plan needs it.

## 9. The synthesiser's part

All in `crates/ascmearc-synth`, under its rules: `libm` only, no allocation once made, the
same bits everywhere.

### 9.1 A patch is a sound with a root

The sound vocabulary (audio §3.1) gains one optional field and one category:

| Field | Type | Meaning |
|---|---|---|
| `root` | a pitch name, `"A4"` (C-1 to G9) | the note this sound is written at. A sound with a `root` can be a patch |
| `category = "music"` | | its bus (§11.3) |

A patch must have every pitched layer's `freq` written for its `root`, `variations = 1`, and
no `jitter`. A sound without `root` named as a patch fails the load.

### 9.2 A note

`NoteVoice::new(patch, rate, seed, pitch, length)` is the streaming `Voice` with three
differences:

- **Transposed.** Every pitched layer's frequency (its moves and jumps with it) is times
  `2^((pitch − root) / 12)`, by `libm::exp2`. Twelve-tone equal temperament, A4 = 440 Hz
  (`limits.toml`'s `a4`). `pit` still snaps. Noise layers' clocks and all filters stay where
  they are written: a patch's formant does not move with its note.
- **Held.** A layer's `hold` is replaced by "until the note's length has passed": the
  envelope rises over `attack`, holds, and from the note's end falls over `decay` from
  wherever it was (a note shorter than the attack falls from the gain it reached). It is
  still a closed formula of the time since the note began. A move with no `over` then runs
  for the note's length; a patch that wants a fixed sweep writes `over`.
- **Expressed.** A note takes gain ramps (dB) and pitch ramps (semitones) in samples, added
  to its own, and reads its channel's curves (§10.2).

**A patch is validated as a patch, not as a sound.** The synth's `validate` holds a sound to
`hold ≤ 4 s` (`check.rs`, `range::HOLD`) and to the limits' `length` (10 s at the ceiling),
and both would refuse the four-minute drone of the *Vorspiel*. So the synth gains
`validate_patch(sound, limits)`: everything `validate` checks **except** `hold` and the
whole length, which a note replaces, and with the patch's own rules (a `root`, one variation,
no jitter, at most `patch_layers` layers). `NoteVoice::new` takes only a sound that passed
it, and never calls `validate`. A note's length has its own bound, §7.3's `T`.

A note voice's tail is its longest layer's `decay` and the 5 ms of audio §4.4; its first and
last samples are zero.

### 9.3 The player

```rust
pub struct Player { /* a fixed pool of NoteVoices, the patches; no heap of its own */ }
impl Player {
    pub fn new(setup: &Setup, rate: u32) -> Result<Player, Error>;
    /// A note begins `offset` frames into the next block rendered.
    pub fn start(&mut self, note: &Start, offset: u32);
    pub fn render(&mut self, out: &mut [f32]);       // stereo, interleaved
    pub fn release_all(&mut self);                   // every note into its tail
}
pub struct Start<'a> {
    pub patch: u16, pub seed: u64, pub length: u64, pub pitch: f64, pub gain_db: f64,
    pub age: u64,                      // samples of its life already past: 0 but on a resume (§11.6)
    pub ramps: &'a [Ramp],             // its own; in samples of its own life
    pub channel: Curves<'a>,           // its channel's gain and pan over its pass (§10.2)
    pub origin: u64,                   // its pass's first sample: where its curves and its grid count from
}
```

The player has no queue and no clock of events: the cursor (§10.2) calls `start` for the
notes that begin in a block, then `render` for that block.

- **A note starts on its sample** whatever block it falls in.
- **Control values on a fixed grid.** Ramps and channel curves are computed (in dB, then
  `libm::exp`) at every 32nd sample **counted from the note's pass origin**, and drawn
  straight between. The grid is anchored to a sample number, not to a block, so any cut into
  blocks gives the same samples: the synth's own property (#2302), kept. It is anchored to
  the pass, not to the stream's first sample, so every pass of a loop computes the very same
  numbers.
- **A voice reads its channel as a function of the time since its pass began**, to the end
  of its own life. A tail that rings past the turn keeps the gain its pass ended with; the
  new pass's notes read the curve from its start. A channel has no state that a note could
  inherit.
- **Voices are summed in the order they started**, which is the score's order. The sum of
  floats depends on its order, and the order must not depend on which pool slot happened to
  be free.
- **Pan** is constant-power (audio §6.2); a patch is mono, a channel places it.
- **A patch's level** is a number the player is **given** in `Setup`, not one it measures.
  It is measured once when the piece is built (§10.1), on the set-up thread: the patch's
  root note, one second long, rendered **at 48 000 Hz whatever the device's rate**, measured
  as audio §4.6 measures a sound, and scaled to the reference. So patches are balanced before
  the performance mixes them, a patch edit does not unmix a piece, and the balance is the
  same at every rate.
- **The pool** is `voices` note voices (`limits.toml`), each of a fixed size (a patch has at
  most `patch_layers` layers, and a voice holds its layers inline). The player allocates
  nothing after `new`, and on the web nothing at all after the module starts (§11.4). A note
  for which there is no free voice makes the quietest oldest note give way over audio's
  `steal_fade`. For a compiled piece that never happens (§9.4); the rule exists for
  generative patterns and is tested on its own.
- `render` allocates nothing, frees nothing, locks nothing, and does a bounded amount of
  work for each sample (tested under `assert_no_alloc`, §15.4).

### 9.4 Limits, and the voice check

```toml
# assets/music/limits.toml: each number required, each under a ceiling in the code
[limits]
voices = 32         # note voices sounding at once (128). Provisional: see below
channels = 32       # voices of one score (64)
patch_layers = 2    # layers of a sound used as a patch (4)
notes = 200000      # notes of one unrolled piece (1000000)
bars = 4000         # bars of one unrolled piece (20000)
piece_kib = 8192    # a piece's timed score (65536): what the web module's memory must hold
a4 = 440.0          # Hz
```

**The loader counts the voices.** For each piece, core computes the most notes that ever
sound at once, in all and for each channel, and a piece that passes `voices`, or a channel
that passes its own, **fails the load**: "bar 97, beat 4: 35 notes sound, the limit is 32
(Vn1 holds 6)". So a piece that loads never steals, on any machine, and thinning the canon
to fit is a transcriber's choice made in the score, not an accident of the mixer.

The count is exact about seconds and deliberately generous by one sample, so that it holds
at every rate:

- a note counts over `[S(onset) − g, S(end) + tail + g]`, a closed interval in exact
  seconds, where `tail` is its patch's longest `decay` plus the 5 ms, and the guard `g` is
  1/8000 s: one sample at the lowest rate music plays at (§11.5);
- **the player's interval is half-open in samples**: a voice occupies samples
  `[a, a + length + tail_samples)` and its slot is free for a note that starts on the very
  sample it ends. Rounding puts `a` within half a sample of `S(onset) × rate` and the end
  within a sample and a half of `(S(end) + tail) × rate`. Both are inside `g` at any rate of
  8 000 Hz or more. So **the loader's count is at least the player's peak at every rate**,
  by an argument of two lines, and usually equal to it;
- **across the turn**: the count is taken around the loop. The tails of a pass are counted
  under the first notes of the next (and the lead's under the body's first pass);
- **and it is checked again where it matters**: when the timed score is built for the
  device's real rate (§10.1), the exact peak in samples is computed, and a build whose peak
  passes the pool fails, with the piece silent and the fact logged. By the argument above
  that cannot happen. It is there so that the argument is not the only thing holding.

There is **no spare voice above the limit**. A pool one larger than the count would turn a
counting mistake into silence about it. The count's guard already covers the one-sample
case, and the build-time check reports what the guard did not cover, loudly.

**Why there is a limit, and why 32 for now.** The limit is a **safety budget**. It is not a
style (the music is not asked to sound like a five-channel console), and it is not what a
processor can do. It exists so that three things are known before a note plays:

1. the pool is memory of a fixed size, made before the audio thread ever sees it;
2. the audio thread's **worst block** is a known amount of work, measured once with every
   voice sounding, and no piece can exceed it;
3. a piece that asks for more (ours, or a mod's) is told so at load, with the bar, instead
   of dropping a horn on some player's machine.

What a voice costs (estimated from audio §11's "some tens of nanoseconds a sample" a layer;
M3a measures): a two-layer voice is about 60 ns a sample, with its control grid and pan.

| Voices | A core's share at 48 kHz | Of a 256-frame block's 5.3 ms | At 192 kHz, a core's share |
|---|---|---|---|
| 1 | 0.3% | 15 µs | 1.2% |
| 32 | 9% | 0.5 ms | 37% |
| 64 | 18% | 1.0 ms | 74% |
| 128 | 37% | 2.0 ms | 148%: more than a core |

Memory is nothing: a voice is about a kilobyte, so 128 are 128 kB. So 64 is cheap at the
common rates, and 128 fits the reference machine at 48 kHz with little left for a slower
one. **The code's ceiling is therefore 128** (it was 64): a ceiling is a guard against a
typing mistake, and the estimate does not justify refusing a mod that wants more than 64.

**The number itself is set from what the shipped pieces need, not chosen.** `cargo xtask
music --check` prints each built-in piece's measured peak (the loader's count: release tails
and the loop's turn included). `voices` is then **the largest peak, plus a quarter, rounded
up to a multiple of 4**; the headroom is for a transcription's later corrections and for
mods, not for stealing, which does not exist. The check fails when a built-in piece's peak
leaves less than that headroom, so the number follows the music. **32 is a provisional
starting value** until M4b compiles the whole *Vorspiel* and the rule gives the real one:
the prelude at its fullest has eight horns, the low drone and its fifth, and wave figures in
the strings and the woodwind, which reduced to one line an instrument group and counted with
tails is estimated at about thirty. M3a measures what a full pool costs on the desktop and
M6a in the worklet; if the measured cost of the rule's number is more than a quarter of a
block on the slowest machine measured (at 192 kHz, where a voice costs four times as much,
half a block), the reduction thins. That is the only way the number
goes down.

## 10. The timed score, the cursor, and the stream

`crates/ascmearc-music`: plain data and plain functions. It has no thread, no ring, and no
clock; §11 says which thread calls what.

| Step | Function | Runs on | How often |
|---|---|---|---|
| pack | a `Score`, its patches, the limits → bytes | where the content loads | once a piece |
| time | bytes + a rate → the **timed score** | the set-up thread (web: the worker) | once a piece for each rate a device has |
| walk | the **cursor** over the timed score, driving the player | the audio thread (web: the worklet) | every block |

### 10.1 The timed score

```rust
/// A piece at one sample rate. Immutable. Shared as `Arc<Timed>`; on the web, bytes in place.
pub struct Timed { bytes: /* Arc<[u8]>, or &'static [u8] in the worklet */ }
```

`Timed::build(packed, rate)` does all the arithmetic there is: §7.3's sample numbers, the
fixed-point values turned into `f64` (an exact conversion), the patches' levels measured
(§9.3), the exact voice peak (§9.4). After it, **nothing about the piece is computed again**.
What it holds, as flat records of integers and floats with no pointers:

| Table | A record | Order |
|---|---|---|
| the header | the rate; where the body begins in each table; the lead's length in samples; the pass's length as a whole number of samples `q` and a remainder `r` over `2Q` (§10.2) | |
| notes | `at` (signed samples from `from`: the lead's are negative), `length`, the channel, pitch, gain, the seed, its ramps' range | by `at`, then id |
| note ramps | from, to (samples of the note's life), start, end, the param | by note |
| channel curves | for each channel and param, straight segments that **cover the whole pass** from the lead's first sample to the pass's last, first value and last value in each | by channel, param, time |
| patches | the validated sound, its `root`, its level | |

- **One column of times.** Every event's sample is `at = round((S(t) − S(from)) × rate)`,
  measured from the loop's `from` (for a piece with no loop, from its start). A pass plays
  the records with `at ≥ 0`; the lead is the records with `at < 0`, played once. So every
  pass of the body is the *same numbers*, and there is no second table for "the first time".
- **A curve's first segment of the body starts at `at = 0` with the channel's value at
  `from`** (§7.1): the explicit value every pass begins from.
- **It is bytes** so that the same thing is an `Arc` on the desktop and a block of the
  worklet's memory on the web (§11.4), read by the same code. Fields are read from the bytes
  by `from_le_bytes`: no `unsafe`, and no layout for two compilers to disagree about.
  A reader given damaged bytes finds lengths that do not add up and plays nothing; it cannot
  read outside its slice.
- **Its size is known at load**: a count of records times their sizes. Core refuses a piece
  whose timed score would pass `piece_kib` (§9.4), so the web module's fixed memory is never
  short.
- **Building is not quick and does not need to be**: unpacking, some hundreds of thousands
  of 128-bit divisions, and a second of sound for each patch. Tens of milliseconds, on a
  thread where nothing waits for it.

### 10.2 The cursor

```rust
pub struct Cursor {
    position: u64,      // samples rendered since the stream began
    origin: u64,        // the current pass's first sample, O_k
    carry: u128,        // the remainder that makes O_k exact
    note: u32,          // the next note record
    lead: bool,         // still before the first pass
}
```

Each block of `n` frames: start every note whose sample `origin + at` falls in
`[position, position + n)`, at its offset in the block; render; `position += n`. When the
pass's last sample is inside the block, the cursor **turns** there, in the middle of the
block if that is where it falls, and carries on with the next pass's first notes in the same
block.

- **It allocates nothing, asks nothing, and waits for nothing.** A few integers, an index
  that moves forward, and a comparison for each note that begins. The work in a block is
  bounded by the notes that begin in it, which the voice limit bounds.
- **The turn.** `note` goes back to the first record with `at ≥ 0`, and the origin moves on:

  ```
  origin += q;  carry += 2 × r;  if carry ≥ 2Q { carry −= 2Q; origin += 1 }
  ```

  where `Q` is the common denominator, the pass's exact length is `L × rate = P / Q`
  samples with `q = P div Q` and `r = P mod Q`, and the lead is `S(from) × rate = A / Q`. This
  is `O_k = floor((2 × (A + k × P) + Q) / 2Q)`, round half up, computed one pass at a time: the same integer for every `k`, by induction, and no number in it grows with `k`. A
  title left on for a year is as exact on its last pass as on its second. The test compares
  it with the closed form in big integers over a million passes (§15.4).
- **Every pass starts every channel from the same explicit value.** A note started in pass
  `k` is handed its channel's curves and the pass's origin (§9.3); the curves' first body
  segment is the value at `from`. No gain, pan, or ramp position of pass `k − 1` is read by
  pass `k`: there is no variable in the cursor or the player where one could be kept.
- **Placement.** An event of the lead or of a piece with no loop is within **half a sample**
  of its exact time. An event of a later pass is within **one sample** (the origin's
  rounding and its own). In exchange, every pass is the same samples (below).
- **What "the same" means, exactly.** Passes of the body are bit for bit equal to each other
  wherever the same voices sound: always, when no tail crosses the turn (the *Vorspiel*: the
  turn is silence); and from the second pass on, when tails do cross and the pass is a whole
  number of samples. When the pass is not a whole number of samples and a tail crosses, a
  tail may sit one sample earlier or later under the next pass: each voice is still the same
  samples, and their sum differs in the last bit. §15.4 tests each case as stated.

### 10.3 The stream

```rust
pub struct MusicStream { timed: Arc<Timed>, cursor: Cursor, player: Player, mono: bool }
```

It is the seam's `Stream` (§11.1): `render` is the cursor's block; `set` takes the one
control music has, mono (every pan read as 0; a switch between two blocks, under the slot's
20 ms gain smoothing).

- **It is made whole, off the audio thread** (the pool allocated, the `Arc` cloned), and
  handed over in one piece. The audio thread never builds, grows, or drops any part of it.
- **It leaves whole.** When it is stopped or replaced, the audio thread puts the box on the
  garbage ring (§11.2). The `Arc`'s last reference is never the audio thread's to drop: the
  maker that built the timed score holds one for as long as the piece is loaded, and the box
  is freed by the set-up thread.
- **Starting somewhere else.** `MusicStream::at(timed, position)` makes a stream whose
  cursor is already at a sample of the piece, with the notes that would be sounding there
  already started at their true age (§11.6). It is a scan of the notes, done where the
  stream is made.

### 10.4 What is gone

The first draft fed the player from the game's frame: a `Sequencer` asked the pattern a
second ahead and pushed timed commands through a ring, and when the ring ran dry the music
paused. All of that is removed, not moved: the look-ahead, the `feed` call, the command
ring, the `Horizon`, and the underrun pause with its fade. A compiled piece has nothing to
decide late, so it has nothing to schedule, and a thing that is not scheduled cannot be late.

### 10.5 Loudness, and the `[music]` numbers

A stream cannot be normalised as it plays. `cargo xtask music` measures a piece's whole
rendering as BS.1770 integrated loudness and reports what `[piece].gain` would bring it to
`[music].reference` (−23 LUFS to start: 5 under the effects'); the transcriber writes that
number. `--check` fails a built-in piece more than 1 LU from the reference, or whose peak
passes `[music].ceiling`.

```toml
# assets/data/sounds/mix.toml gains
[music]
reference = -23.0   # LUFS, integrated over the piece
ceiling = -6.0      # dBFS
fade_in = 0.0       # seconds: a piece that begins from silence needs none
fade_out = 2.0      # seconds when its place is left
start_delay = 1.0   # seconds of the place before it begins
resume_fade = 0.25  # seconds of fade in after a device change (§11.6)
streams = 4         # stream slots in the mixer (8)
```

Nothing here is a schedule: there is no look-ahead, no chunk, and no budget of the page's or
the game's thread, because music spends none.

### 10.6 The offline rendering

`ascmearc_music::render(packed, rate, blocks) -> Vec<f32>` builds the timed score and runs
the **real** cursor and player on one thread, with the block sizes it is given. It is what
`cargo xtask music` writes to WAV, what every golden hash holds, and what the block property
varies (§15.4). There is no second implementation of playback for tests to disagree with,
and there is no schedule for a test to vary: the block sizes are the only input the device
adds.

## 11. The seam, the threads, the mixer, and the web

### 11.1 The seam

Audio §2.4's `Audio` (audio PR 4) gains one field of plain data, and the seam two traits
that never ride in a frame:

```rust
// frontend/audio.rs: std only, as all the seam

/// A thing that sounds. Made by a `StreamMaker`; lives where the audio is made.
pub trait Stream: Send {
    /// The next frames, stereo and interleaved, at the device's rate. On the audio thread:
    /// it allocates nothing, frees nothing, locks nothing, and does no I/O.
    fn render(&mut self, out: &mut [f32]);
    /// A control of its maker's own (music: 0 is mono). On the audio thread, between blocks.
    fn set(&mut self, control: u16, value: f32);
    /// Where it has got to, in its maker's own terms. Never called on the audio thread.
    fn mark(&self) -> u64;
}

/// Builds streams from pieces. Registered with the host by the game; lives on the set-up
/// thread and is called nowhere else.
pub trait StreamMaker: Send {
    fn load(&mut self, piece: u32, bytes: &[u8]) -> Result<(), String>;
    fn open(&mut self, rate: u32) -> Result<(), String>;   // (re)time every piece it holds
    fn play(&mut self, piece: u32, resume: Option<u64>) -> Option<Box<dyn Stream>>;
    fn forget(&mut self, piece: u32);
}

/// client → host, in `Audio::streams`. Plain data: `Frame` keeps its derives.
#[derive(Clone, Debug, PartialEq)]
pub enum StreamCommand {
    Load   { piece: u32, kind: u16, bytes: Arc<[u8]> },   // once a piece; `kind` names the maker
    Play   { slot: u8, piece: u32, bus: u8, gain: f32, fade: f32 },
    Gain   { slot: u8, gain: f32, over: f32 },            // a straight ramp, in seconds
    Set    { slot: u8, control: u16, value: f32 },
    Stop   { slot: u8, fade: f32 },
    Forget { piece: u32 },
}
pub struct Audio { /* … */ pub streams: Vec<StreamCommand> }
```

- **Only commands and one block of bytes cross.** No stream, no box, no closure, and no
  `Arc` of a live thing rides in a `Frame`: `Frame` is `Clone, Debug, Default, PartialEq`
  (`frontend/frame.rs`), a boxed stream is none of those, and a stream's home is not the
  game's thread anyway. `Arc<[u8]>` is all four; two `Load`s are equal when their bytes are,
  which a test may ask and a frame loop never does. `Load` is sent once a piece, when the
  content is ready, and costs the game's thread one reference count.
- **The engine learns "a stream", "a maker", and bytes it does not read**: not a note, a
  patch, a score, or the synth. Audio §2.5 expected phase 2 to put the synth in the engine
  and send it "sound rows"; this keeps §2.1's better rule (the engine gets no synthesiser)
  and still runs the voices where the audio is made.
- **Makers are given to the host when it starts**, not through the seam's frames:
  `host::window::run` takes a list of `(kind, Box<dyn StreamMaker>)` from the game's binary,
  and `host::web::run` a list of `(kind, the module's URL)` (§11.4). `ascmearc-music`
  implements the trait; the headless host takes none and ignores the field.
- **The seam's std-only test** lists every file of `frontend/` (`SOURCES`, and a check that
  no file on disk is missing from it), so `audio.rs` joins that list in audio PR 4, and M3c
  adds `std::sync::Arc` use under the roots it already allows. Nothing else of the test
  changes.
- **The engine trusts nothing**, as audio §2.4 says: a command that names a slot, a piece,
  or a kind it does not have, or carries a number that is not finite, does nothing.

### 11.2 The threads

| Thread | Does | Never |
|---|---|---|
| **the game's** (on the web, the page's) | reads the score's text when the content loads; packs each piece to bytes then; each frame, puts at most a handful of `StreamCommand`s in the frame | times, sequences, renders, measures, builds, or frees anything of the music |
| **the set-up thread** (`audio-setup`, the engine's; on the web, a worker) | owns the makers. Builds timed scores and streams; opens and closes the device; sends streams and their commands to the audio thread; frees what comes back | runs while the audio thread waits for it: nothing ever waits for it |
| **the audio thread** (cpal's callback; on the web, the worklet) | takes what the rings hold, walks the cursors, mixes | allocates, frees, locks, logs, or blocks |

```
game's thread ──StreamCommands in the frame──▶ host ──a channel──▶ set-up thread
                                                                      │  ▲
                                             the stream ring (rtrb) ──┘  └── the garbage ring (rtrb)
                                                                      ▼  │
                                                                   audio thread
```

- **The host forwards and forgets.** After a frame it moves the frame's `StreamCommand`s
  into a channel (`std::sync::mpsc`) to the set-up thread. That is the whole of the game
  thread's part in music while it plays: a few small values a frame, and usually none.
- **Every stream command goes by the set-up thread, in order.** It turns `Play` into
  `Start { slot, stream: Box<dyn Stream>, bus, gain, fade }` (asking the maker for the box),
  passes `Gain`, `Set`, and `Stop` on as they are, and pushes each into **the stream ring**,
  whose only producer it is. So a `Stop` cannot overtake the `Play` before it, and a `Play`
  that arrives before its piece is built simply waits its turn there. Audio's own command
  ring (buffers and plays, from the host) is untouched; the callback drains both.
- **A fade or a stop takes effect within one block of being sent** by the set-up thread,
  which sleeps on its channel and wakes when a command arrives: no polling, no frame.
- **The garbage ring.** A stream that is stopped (after its fade) or replaced is put on the
  garbage ring by the audio thread: a pointer moved, nothing freed. The set-up thread wakes
  at least every 250 ms, takes what is there, and drops it. Dropping a stream frees its pool
  and releases its `Arc<Timed>`; the maker holds another reference while the piece is
  loaded, so even that drop is a count going down. `Forget` frees the timed score itself, on
  the set-up thread.
- **If the game stalls**, the music plays on: nothing it needs comes from the game. If the
  set-up thread stalls, the music plays on too, and only a *change* (a fade, a new piece)
  waits. Nothing can make the audio thread wait.
- **Sound effects.** Audio §2.5 renders effect buffers on the game's thread, time-sliced.
  The owner's rule reads on that too, and the set-up thread is the natural place for it; that
  is audio's document to amend, and this one only makes sure the thread exists (§18).

### 11.3 What the mixer needs (for audio PR 4, and M3c)

| Need | Why | Who builds it |
|---|---|---|
| The bus count is one constant, and it is 7: the five, `music`, `ambience` | audio §15. Ducking's "the other buses" then covers music with no new rule; `alerts` still comes through | PR 4 writes `BUSES` as a constant; M3c raises it |
| `streams` slots (`mix.toml`, 4): a box, a bus, a gain with a ramp, a state | music now; ambience and a crossfade between two pieces later | M3c |
| A stereo scratch block of fixed size, made when the device opens; a callback's block larger than it is rendered in pieces | a stream fills stereo; nothing may be allocated in the callback | M3c |
| Gains ramp **per sample**, straight, over seconds (not only the 20 ms smoothing of a slider) | a two-second fade-out and, later, an equal-power crossfade | M3c |
| A stream's gain is its own; the bus's gain is the settings'; both smoothed | the Music row moves the bus, the fades move the slot | M3c |
| A stream started in a slot that is in use replaces it: the old one fades over the new one's `fade`, then goes to the garbage ring | one piece to another | M3c |
| The mixer's `Drop` puts every stream it still holds on the garbage ring | a device that closes lets go of its streams by the same door as a stop (§11.6) | M3d |
| The pool of 24 buffer voices is untouched; music's voices are the player's, inside the stream | a burst of effects can never steal a horn, nor the reverse | by construction |
| The limiter's numbers measured again with music under the effects | audio §15: with music always there it acts more | M5, noted in the PR |
| `assert_no_alloc` over a callback with a stream starting, replaced, fading, stopping | audio §8.3's test, grown | M3c |

The mixer needs nothing for long sustains or slow swells: those are inside the stream. That
is the point of the trait.

### 11.4 The web: a worklet

On the web the game's thread is the page's thread, so the rule says the same thing there:
**no sample of music is made on the page's thread, and none is scheduled from it.** The
cursor and the player run in an `AudioWorklet`, on the browser's audio thread; the timed
score is built in a worker. The first draft's chunks scheduled from the page are gone.

```
page's thread (the game)      a dedicated worker               the worklet (audio thread)
  the client, the host          music.wasm, instance 1            music.wasm, instance 2
  │ Load: the piece's bytes ──▶ unpack, time for the context's
  │                             rate, measure the patches
  │                             the timed score's bytes ── a port, in pieces ──▶ into its fixed memory
  │ Play, Set, Stop ──────────── the node's port ───────────────────────────▶ the cursor, the player
  │ Gain, fades: ramps on the slot's GainNode                                  process(): 128 frames
```

**One module, loaded twice.** `crates/ascmearc-worklet` is `ascmearc-music` and
`ascmearc-synth` as a wasm `cdylib`: no parser's entry point, no client, no engine.
`cargo xtask web` builds it (`wasm32-unknown-unknown`, release) beside the game's wasm and
writes it to the site as `music.wasm`, with two small hand-written script files: the
worker's and the worklet processor's.

- **Plain exports, no imports, no glue.** The module is not run through wasm-bindgen: it
  exports a dozen C functions (below) and **imports nothing**, which a test of `xtask web`
  checks in the built file's import section. So it needs no `TextDecoder`, no `fetch`, and
  nothing else a worklet's scope may lack, and the same file instantiates in a worker and in
  a worklet.
- **Nothing is fetched in the worklet.** The page fetches `music.wasm` once and compiles it
  (`WebAssembly.compileStreaming`, which the browser does off the page's thread), and posts
  the compiled `WebAssembly.Module` to the worker and, in the node's `processorOptions`, to
  the worklet. Each instantiates it. If a browser will not pass a `Module` to a worklet, the
  page posts the file's bytes instead and the worklet compiles them **while the context is
  still suspended**, before any sound exists to disturb; M6b checks which browsers need
  that.
- **The worklet's memory is fixed.** The module is linked with its maximum memory equal to
  its initial memory, sized for the player's pool, a block of output, and an arena of
  `piece_kib` (§9.4) for the timed score. `memory.grow` cannot succeed, so the audio thread
  can never be made to wait for one. Everything the instance will ever own it makes at
  instantiation, before the node is connected.
- **The worker builds; the worklet only receives.** The worker's instance runs
  `Timed::build` for `AudioContext.sampleRate` (tens of milliseconds, on a thread where
  nothing waits) and posts the timed score's bytes to the worklet over a `MessagePort` that
  joins the two directly: the page creates a `MessageChannel` and gives each an end, so the
  bytes never visit the page. They are posted in pieces of 64 KiB, each transferred, not
  copied, and the worklet copies each into its arena in its message handler: a bounded few
  microseconds of the audio thread a piece, never one long copy between two blocks.
- **Commands** are small messages from the page on the node's port: `play` (with the mono
  flag), `set`, `stop`. The handler calls the matching export; the change is heard from the
  next block of 128 frames. A page that is busy sends them late and changes nothing else.
- **Fades and gain are the browser's.** The node feeds the slot's `GainNode`, which feeds
  the music bus's (audio §6.6's graph). `Gain` and the fades of `Play` and `Stop` are
  `linearRampToValueAtTime` on that node: ramps on the audio thread, exact whatever the page
  is doing. They are the web's form of the mixer's per-sample ramps (§11.3), not the
  stream's business.

| Export | Called in | Does |
|---|---|---|
| `scratch(len) → ptr` | both | where incoming bytes are to be written |
| `build(len, rate) → len`, `built() → ptr` | the worker | a packed piece → the timed score's bytes, or 0 and an error code |
| `adopt(len) → ok` | the worklet | the arena now holds a timed score of this length: check its tables add up |
| `play(mono)`, `set(control, value)`, `stop()` | the worklet | the stream's commands |
| `render(frames) → ptr` | the worklet, in `process` | the next frames, in a fixed buffer |
| `mark() → position` | the worklet | where the cursor is |
| `allocations() → count` | the worklet | how many times the allocator has been called: the smoke test reads it before and after (§15.6) |

**The first gesture.** A browser starts an `AudioContext` suspended and lets it run only
after the player acts (audio §6.6, audio PR 9: a listener of the host's own calls `resume()`
inside the page's first `keydown` or `pointerdown`). Music adds nothing to that:

1. at start, with the context still suspended, the host calls
   `audioWorklet.addModule` for the processor's script, starts the worker, compiles
   `music.wasm`, and creates the node. None of it needs a gesture;
2. the first key resumes the context; `AudioOpened { rate }` arrives, as for the effects;
3. the client sends `Load` and, after `start_delay`, `Play` (§12.3); the worker builds; the
   worklet adopts and plays. The piece begins at bar 1, a second or so after the first key.

No extra prompt is added, and no sound is attempted before the gesture.

**What the worklet shares with audio PR 9's web output, and what it does not.**

| Shared with the effects (audio §6.6, PR 9) | Music's own (M6b) |
|---|---|
| the one `AudioContext` and its rate; `AudioOpened` | the `AudioWorkletNode`, as one more source into the graph |
| the resume on the first gesture | the worker, and the port between it and the worklet |
| the bus `GainNode`s, the master, the compressor as limiter | the slot's `GainNode` and its ramps |
| a hidden page suspends the context, a shown one resumes it | the module and its two scripts |
| the web smoke test's page and script | its music checks (§15.6) |

Effects stay as audio §6.6 has them: buffers played by the browser's own nodes. PR 9 needs
no worklet and M6b changes none of PR 9's code paths; it adds a node to PR 9's graph.

- **A hidden page.** Audio §6.6 suspends the context while the page is hidden. The worklet's
  `process` is then not called, the cursor does not move, and the piece carries on from the
  same sample when the page is shown. A page that is visible but starved (the browser
  throttling its frames, a long frame of the game) does not touch the music at all: the
  audio thread is not the page's.
- **No worklet, no music.** `AudioWorklet` needs a secure context (the site is served over
  https) and a browser of the last several years. Where it is missing, the host logs one
  line and plays no music; the effects are unaffected. There is no fallback that renders on
  the page's thread.
- **No shared memory.** Nothing here needs `SharedArrayBuffer` or the headers GitHub Pages
  cannot send.

### 11.5 The rate: whatever the system gives

(The owner, on this design: "just make it work with any rate OS requests, and make it work
if somebody changes it mid-flight".)

- **We ask for no rate.** The desktop opens the device at **the system's default output
  configuration** (cpal's default output config), whatever its rate; the web makes a plain
  `new AudioContext()` and takes the browser's. Audio §6.5's "48 kHz if the device offers
  it" is replaced by this, for the effects as well: a preferred rate is one more thing that
  can differ between the machine we test and the machine that plays.
- **Everything is timed for that rate**: the timed score is built for it (§10.1), and a
  voice is a formula of time that takes the rate as a number. **There is no resampler**, of
  ours or asked of the system.
- **Music plays at any rate from 8 000 Hz to 1 048 576 Hz** (2^20, §7.3's bound). The lower
  end is the voice count's guard (§9.4). A device outside that range (none is known) gets
  the effects and no music, with a line in the log.
- **The rate does not change the piece**: every onset is within a sample of the same second
  at every rate, the patches are balanced at a fixed 48 kHz (§9.3), and the oscillators are
  band-limited to the rate they run at (audio §4.2). What changes is the bits, so **the
  golden hashes are held at three fixed rates** (44 100, 48 000, 96 000 Hz), and the
  properties that must hold at *every* rate are tested across 8 to 192 kHz (§15.4).
- **Cost scales with the rate**: a voice's work is by the sample, so a 96 kHz device doubles
  §9.4's table and a 192 kHz device quadruples it (32 voices: about 37% of a core). M3a
  measures the full pool at 192 kHz as well as at 48, and §9.4's rule holds the shipped
  `voices` to half a block there.

### 11.6 A device or a rate that changes while a piece plays

Headphones go in, the default output changes, someone changes the rate in the system's
settings, a Bluetooth headset switches profile. The piece carries on **at the same beat**:

1. **The device is lost or changed.** The host sends the client `AudioClosed` (audio §2.4).
   The set-up thread stops the old device's callback and drops it. Dropping the mixer puts
   every stream it holds on the garbage ring (§11.3); the set-up thread takes them off.
2. **Each playing stream is asked where it was**: `mark()`, now that it is off the audio
   thread. For music the mark is the cursor's position in the pass, in samples of the old
   rate.
3. **The default device is opened** at the configuration the system now gives.
   `AudioOpened { rate }` goes to the client.
4. **Every piece is timed again** for the new rate: `StreamMaker::open(rate)`, on the set-up
   thread, from the packed bytes it kept. The old timed scores are dropped there, once the
   old streams are.
5. **Each slot that was playing is started again from its mark**, `play(piece, Some(mark))`,
   with its bus, gain, and controls as they were, and a fade in of `resume_fade` (0.25 s).

- **The same beat.** A position `x` in samples of the old rate is the second `x / old` of
  the pass, and the position of the score at that second is found by walking the tempo map
  backwards, exactly (§7.3). The new stream begins at that position of the score: the same
  bar and beat. In samples of the new rate that is `round(x × new / old)`, and a test holds
  the two routes to the same answer.
- **The notes that were sounding sound again.** `MusicStream::at` (§10.3) starts every note
  that spans the position at its true age: the four-minute drone comes back as a drone three
  minutes in, not as a fresh attack. Its envelope, pitch, and ramps are formulas of its age
  and are exact; a filter and a noise source have a memory that is gone and start from rest,
  and the fade in covers the moment they take to settle. So the resumed sound is the piece
  from that beat, not the same bits as an uninterrupted rendering, and the tests claim the
  first and not the second.
- **The gap is silence, and no music is skipped.** While no device is open nothing renders;
  the piece resumes where it stopped, not where a clock says it would have been.
- **The client does nothing.** It sees `AudioClosed` and `AudioOpened` and sends no stream
  command for either: the set-up thread kept the pieces' bytes and each slot's state. A
  game that is in the middle of a long frame when the headphones go in loses nothing.
- **A reopening that fails** (no device at all) leaves the slots remembered and silent; the
  next device that opens resumes them.
- **The web.** An `AudioContext` keeps its rate for its whole life, and the browser itself
  follows a change of output device underneath it. So the web has no reopening, and steps 1
  to 5 are the desktop's.

## 12. The title

### 12.1 Cues

```toml
# assets/music/cues.toml
[[cue]]
place = "title"                 # there is no run: the main menu and every screen over it
piece = "rheingold_vorspiel"
```

One place exists at first. Places during a run (a region, a danger shown in the snapshot)
come with the music for them and read only what the player perceives, as audio §5 and §15
say. A cue's piece must exist.

### 12.2 The loop: sink, breathe, begin again

The prelude has no ending of its own: in the theatre its last bar runs into the first scene.
Three ways to turn it were weighed:

| Way | Verdict |
|---|---|
| Cycle the last wave figure | never rests: a title screen held at the climax for an hour. Against "effects are subtle" |
| Play to the last bar, cut or fade, start again | a hole where the full orchestra was |
| **The last bars sink back into the depths, then silence, then bar 1** | chosen |

How it is written, all in the performance file (§6.1), no code for it:

- from about bar 125 a lane fades the upper voices out, the highest first, over the last
  twelve bars (some twenty-five seconds), with a slight ritardando (§7.3's example); the
  drone and its fifth go last, to nothing, in the final bars;
- `[loop]`: from bar 1, and `rest`, four seconds of silence;
- bar 1 is the low E-flat alone, entering from nothing, as the piece is meant to begin.

So the join is silence on both sides: no voice sounds across it and there is no seam to
hide. **And the upper voices come back**: the lane that took them to −60 dB has its first
point's value, 0 dB, at bar 1 of every pass (§7.4). The piece is heard whole each time,
about four and a half minutes a pass. The exact bars and times are M4b's, tuned by ear
against the score; the shape is this section's.

A drone held unbroken across the turn was considered and left out: it needs a note that
never ends, or two notes of one pitch crossfaded with their phases agreed, and each is a
special case in the event model for one bar of one piece.

### 12.3 Start, stop, and what stops it

`audio/music.rs` in the client is a small state machine read once a frame. **It sends
commands and holds nothing that sounds**: no stream, no cursor, no position.

| When | The client sends |
|---|---|
| the content is ready and a device is open (`AudioOpened`) | `Load` for each piece a cue names, once |
| music is on (§12.4) and the cue's place has held for `start_delay` | `Play { slot 0, the piece, the music bus, fade_in }`, then `Set { mono }` as the setting says. The piece begins at bar 1 |
| the place is left (a run begins or is continued) | `Stop` with `fade_out` |
| the place is entered again (save and quit, a death, back to the menu) | `Play` again, after `start_delay`: from bar 1 |
| the Music row reaches 0, or sound is switched off | `Stop` with a short fade: a silent piece costs nothing |
| the mono setting changes | `Set { mono }` |
| `AudioClosed`, then `AudioOpened` | nothing: the host resumes the piece at the same beat (§11.6) |
| the window loses focus with `mute_unfocused` | nothing: the host fades the master (audio §2.4); the piece plays on unheard |

- **Settings, Controls, Characters, the new-run screens** are over the menu with no run: the
  music plays through them. It fades when the run starts.
- **A long frame changes nothing that is heard.** The only thing the game's thread can delay
  is a *decision*: the fade at a run's start begins when the frame that starts the run ends.
- **The web**: `AudioOpened` arrives with the page's first key or click (§11.4), and the
  piece begins then, from bar 1. No extra prompt is added.
- **`--no-audio`** (audio PR 6), a capture, a clip, the headless host, and frozen visual
  time: no `AudioOpened` ever arrives, so no command is sent, no set-up thread is started,
  and nothing plays. Pieces are still compiled with the content, since a broken file must
  fail everywhere.
- **Reduced audio** does not touch music: it is about bursts. **Mono** is a command (the
  `Set` above), not a property of the piece: the stream reads every pan as 0.

### 12.4 The Music row

`[audio]` gains `music = 100` (percent, as the other rows; audio §7). The row sits under
Alerts. Its level against the effects is `[music].reference`, not the row's default, so
"100" means "as mixed".

| Id | English | Finnish |
|---|---|---|
| `audio_music` | Music | Musiikki |
| `audio_music_help` | Music played by the game's own synthesiser. | Pelin oman syntetisaattorin soittama musiikki. |

Changing the row is heard at once in the music itself, so it plays no beep. The settings
screen's text snapshots take the row in both languages.

## 13. Export: MIDI 2.0 Clip File and `.mid`; MNX later

A dev tool and a test oracle. Never read by the game; nothing it writes is committed.

### 13.1 The writers

`ascmearc_score::midi::clip(&Score) -> Vec<u8>` and `::smf(&Score) -> Result<Vec<u8>, Error>`:
pure functions, no I/O. `cargo xtask music --midi` writes both to `target/music/`.

| Ours | In the Clip File (MIDI 2.0) | In the `.mid` (SMF 1.0, format 1) |
|---|---|---|
| a channel | a group and channel (256 in all) | a track and channel, skipping channel 10; more than 15 fails with the count |
| a note | Note On and Note Off, 16-bit velocity from its gain; a pitch off the twelve-tone grid as the note's pitch attribute | Note On and Note Off, 7-bit velocity; a pitch off the grid fails with the note |
| a unison on one channel | two notes kept apart as the specification provides for per-note control | the second is moved to a spare channel, and the fact is in the file's text |
| a note's gain ramp, pitch ramp | per-note controllers, per-note pitch bend | channel volume and channel pitch bend, on a channel of its own if the channel has other notes then |
| a channel's gain, pan | controllers 7 and 10, 32-bit | controllers 7 and 10, 7-bit, a step each 1/32 note |
| the tempo map, the meters | tempo and time signature messages, one for each segment | Set Tempo and Time Signature meta events. A Set Tempo is whole microseconds a quarter note, so a segment's period is rounded there, and the reader's check of the tempo map allows that rounding and nothing more |
| time | the file's ticks per quarter note | the same |
| `gm` of the voice | Program Change | Program Change |

**Ticks are exact.** The division is the least common multiple of every time's denominator
in the piece (against a quarter note). If that passes what the format's header can hold, the
export fails and names the note that forced it; it never rounds a note's time, because a
rounded export is no oracle.

The Clip File's layout (its header, its clock messages, the tempo's unit) and MIDI 2.0's
message fields are written from the specifications' text by the PR that builds the writer
(M2c), which names the sections; they could not be re-read for this document (§19).

### 13.2 What the export is for

- **Proofreading a transcription**: the `.mid` opens in any notation program or sequencer
  beside the old score.
- **An oracle for the compiler** (§15.3): an independent reader turns our `.mid` back into
  notes, and they must be the event list; and abcjs's own MIDI of the same ABC, through the
  same reader, must agree with it on every onset, length, and pitch.

The `.mid` is the one checked today. No maintained tool that reads Clip Files could be
confirmed, so the Clip File writer is held only by **our own** reading of it: a reader
written from the specification inside the test, and equality of content with the `.mid`.
That is our code checking our code, and §15.1 does not count it as an oracle. It becomes one
when a second implementation exists.

### 13.3 MNX

MNX (W3C, a draft, §19) is a second front end when it settles: `mnx::parse` → the same
**Timeline** (§5.2). Nothing after the Timeline changes, which is why the Timeline holds
nothing of ABC's. Not built now; no piece needs it.

## 14. The maths: integers above, `libm` below

| Crate | Rule | Enforced by |
|---|---|---|
| `ascmearc-score` | **no floating-point arithmetic.** Time is rationals, values are 16.16 fixed point. One function turns a toml number into fixed point (one IEEE multiply and a round: exact everywhere) and is the only place a float is named. Numbers that reach time are never floats at all (§6.1) | `#![deny(clippy::float_arithmetic)]` for the crate, allowed on that one function; a test reads the sources for `f32` and `f64` outside it |
| `ascmearc-music`'s `timed.rs` | **sample numbers in integers** (§7.3); floats appear only as values copied into the records | the same lint on that module |
| `ascmearc-synth`, the rest of `ascmearc-music` | every transcendental is `libm`'s; no `mul_add`; plain IEEE arithmetic in a fixed order (audio §4.7) | the allowlist below |

**The allowlist** (audio PR 2 sets it up for the synth, #2304; M3a and M3b extend it to the
new code). Two guards, because each catches what the other cannot:

1. **clippy `disallowed-methods`**, in a `clippy.toml` in each of these crates' folders, so
   that the rest of the workspace keeps using std's maths for pictures. **Clippy reads one
   file only: the first it finds walking up from the crate.** A crate's own file therefore
   *replaces* the workspace's, it does not add to it, and each must repeat the root's keys
   (`allow-unwrap-in-tests = true`, `allow-expect-in-tests = true`) beside its list. A test
   in xtask reads every `clippy.toml` of the workspace and fails when one lacks a key the
   root has. The list: `f32` and `f64`'s `sin cos tan asin acos atan atan2 sinh cosh tanh
   asinh acosh atanh exp exp2 exp_m1 ln ln_1p log log2 log10 powf powi cbrt hypot mul_add
   sin_cos`. What stays allowed is what IEEE 754 defines exactly: `+ − × ÷`, `sqrt`, `abs`,
   `floor`, `ceil`, `round`, `trunc`, `min`, `max`, `clamp`, comparisons, casts.
2. **A test that reads the sources**, as the seam's does: every call of `libm::` names a
   function on a short list in the test, and no line names a disallowed method through a
   path clippy does not see (`f64::sin` as a function value, a macro). The list starts as
   what the synth on `main` calls today, read from its sources: `atan ceil cos exp exp2 floor
   log2 pow round sin sqrt`. (`pow` is in `control.rs`, `Envelope::new`, and the first draft's list
   missed it.) A new function joins the list in the PR that needs it, where a reviewer sees
   it. The synth's *tests* may use std's maths as an independent check of `libm`'s (they do
   today: `powf` in `control_tests.rs`), so both guards read the code outside the test
   modules.

## 15. Verification: how we know it is flawless

"Flawless" is a claim, and a claim needs someone other than the claimant. So each stage is
held by **an oracle that is not our own code**: the standard's text, another implementation,
arithmetic done by hand, or a property that must hold for every input. A snapshot is not an
oracle: it proves a thing has not *changed*, never that it was *right*. Snapshots are used
here only on top of something that was shown right another way.

### 15.1 The table

| Stage | The oracle | What it proves | What it cannot |
|---|---|---|---|
| Parser | the conformance corpus (§15.2), each case from a sentence of the standard | we read the standard's own examples as the standard says | that the standard's sentence was read rightly by whoever wrote the expectation: hence abcjs |
| Parser, expander | abcjs, differentially (§15.2) | another implementation, written by others over fifteen years, hears the same notes at the same times | anything abcjs does not play; anything both get wrong the same way |
| Expander, performance | fixtures with the expected events **written by hand** (§15.3) | the arithmetic of lengths, tuplets, ties, repeats, gates, ramps | scale: they are small |
| Compiler | properties over generated scores (§15.3) | the invariants hold for every input, not the ones we thought of | that the right notes come out |
| Compiler | the `.mid` read back by an independent reader; abcjs's MIDI through the same reader | the event list says what a third party's parser reads from it | the performance layer's meaning (abcjs has none) |
| Parser, compiler | fuzzing (§15.5) | no input panics, hangs, or overflows; every error has a place | correctness of accepted input |
| Timed score | sample numbers computed by hand, and by a second, slow implementation in big integers (§15.4) | every event lands on its exact sample at every rate, and the arithmetic fits at the limits | |
| Cursor | block and loop properties; the turn against its closed form (§15.4) | the device's block size cannot change a sample; a pass is its neighbour; no drift | |
| Player, note voices | definitions measured on the output (§15.4) | a note's pitch, length, level, and ramps are what the record said | timbre: that is the ear's |
| Audio thread | `assert_no_alloc`, which catches a free as well | the callback allocates and frees nothing, on every path, a device change included | locks and I/O: those are held by review and by the code having none to call |
| Threads | a test with the game's thread stopped (§15.4) | the music does not need the game | |
| Mixer | limiter and gain properties (§15.4) | no sample passes the ceiling; a quiet signal passes unchanged; a fade is the ramp asked for | |
| End to end | golden hashes of the *Vorspiel*, on macOS, Linux, and in the browser's worklet (§15.6) | the whole chain is one function with one answer on every platform | that the answer is beautiful |
| The transcription | bars that add up (§5.3), the voice check (§9.4), the `.mid` beside the old score, the owner's and the integrator's ears on the WAV | the notes are Wagner's | |
| Everything | two independent reviewers, one on another model (§16) | what a test's author did not think to test | |

Not in this table, because it is our code reading our code: the Clip File's read-back
(§13.2). It is a regression test and is called one.

### 15.2 The parser: a corpus and abcjs

**The corpus**, `crates/ascmearc-score/corpus/`:

- `standard/`: one small file for each rule of the standard that changes what sounds, named
  by its section (`4.13-tuplet-defaults.abc`, `4.10-variant-ending-list.abc`), holding the
  standard's own example where it gives one and a minimal one of ours where it does not,
  with the sentence it tests in a comment. The standard's four sample tunes (§13 of it) are
  added whole if their terms allow, which M1 checks and records. Among them, by name,
  because a review found them missing: `4.8-repeat-no-start.abc`, `4.8-repeat-three-times.abc`
  (`|::` … `::|`), `4.11-tie-*.abc` for each row of §5.6, `4.13-tuplet-n-3-8.abc` and
  `-6-4.abc`, `4.17-chord-unequal.abc`, `4.17-chord-tie-one.abc` (`[C-E]` against `[CE]-`),
  `3.1.14-key-modifier-case.abc`, `3.1.6-no-meter.abc`.
- `deprecated/`: one file for each deprecated form of §4.1's table, with the notes it must
  give **and** the warning it must give (text, line, column).
- `refused/`: one file for each "refused" row of §4.2 and §4.4 and each obsolete or
  disallowed form of §4.1, with the error it must give (text, line, column).
- `ours/`: the pieces we ship, and regressions.

Each case has an **expectation written by hand** beside it (`.expect`: for each voice, the
onsets, lengths, and pitches as fractions and note names). The Rust tests compare our
Timeline with it. This runs in CI: it is plain files.

**abcjs, differentially.** `tools/abc-oracle/` holds a Node script with abcjs pinned to an
exact version in its lockfile (MIT, a dev tool, never shipped). For each corpus file it asks
abcjs for its playback sequence (each note's start and end in whole notes, its pitch) and
its MIDI, and writes them normalised as `<case>.abcjs.json`, **committed**.

| Command | Does | Runs |
|---|---|---|
| a Rust test | compares our Timeline with each committed `.abcjs.json` | CI, every PR: it needs no Node |
| `cargo xtask abc-oracle` | regenerates the `.abcjs.json` files with Node | by hand, when the corpus or the pin changes |
| `cargo xtask abc-oracle --check` | regenerates to a scratch folder and fails if a committed file is stale | by hand, and a non-blocking CI job (Node on the runner is cheap, but a network install must not hold `main` red) |

**Where we differ from abcjs is written down**: `corpus/differences.toml` lists, case by
case, each difference, which of the two the standard supports, and its sentence. The test
allows exactly the listed differences. So "abcjs is the reference for the standard's
ambiguities" has a precise meaning: on a question the standard leaves open we do what abcjs
does, and where the standard speaks and abcjs departs, the departure is a reviewed line, not
a silent choice. Which of abcjs's entry points run under plain Node is checked by the PR
that writes the script (M2a); if none does, the script runs them under a DOM shim, which
changes nothing above.

### 15.3 The compiler

- **By hand.** About forty fixtures of a few bars, each with its full expected event list
  typed into the test as fractions: every length form, each tuplet default, ties across bars
  and repeats and each other row of §5.6, each ending form, a repeat with no start, parts,
  overlays, a chord of unequal notes, each gate, a hairpin between marks and open-ended, a
  grace in each case of §6.2's table, each ornament and one that does not fill its note, a
  lane, the loop with a lead and its rest; and for the tempo map: a fermata's segments, a
  fermata inside a ramp, two fermatas over one stretch, a `[tempo]` over a score with two
  `Q:` marks, and **§7.3's worked example whole**: `B = 351`, the ramp's 1009/39 seconds,
  the piece's 10681/39.
- **Properties** (`proptest`, over generated ASTs and performances, so they are valid by
  construction, and over generated text):

  | Property | Proves |
  |---|---|
  | every `NoteOn` of the wire view has exactly one `NoteOff`, later, with its id | no stuck note, no orphan |
  | no event is before 0 or after the piece's length; every length is above zero | nothing falls off either end |
  | in every bar, every voice's advances sum to the bar's meter (§5.3's exceptions aside) | the expander loses and invents no time |
  | the lists are sorted and ids are dense | the timed score's order is sound |
  | the queries over any cut of [0, length) into spans, joined, equal the list | the pattern interface (§8) |
  | the tempo map's segments cover the piece with no gap and no overlap; `D` and `B` divide as they claim | §7.3's representation |
  | a channel's curve has a value at every position, and the same value whichever point one walks from | §7.1: controls are functions |
  | every ramp lies inside its note; every lane inside the piece | no control with nothing to control |
  | compile(print(ast)) = compile(ast), with a printer of the AST | the parser and the printer agree, so spans and syntax round-trip |
  | transposing every note of the input by `n` moves every event's pitch by `n` and changes nothing else | key and accidental logic has no hidden state |
  | doubling `L:` and halving every length changes nothing | length arithmetic |
  | unpack(pack(piece)) = piece; unpack of any bytes returns, with an error or a piece | what crosses the seam (§10) |
- **The `.mid` round trip.** Our export, read by an independent Standard MIDI File reader
  (the `midly` crate as a dev-dependency if `cargo deny` accepts its licence; otherwise the
  Node script's reader), gives back exactly the event list's onsets, lengths, and pitches,
  and its tempo map to the microsecond the format keeps (§13.1).
- **abcjs's MIDI.** For the corpus cases with no performance-layer marks, abcjs's MIDI file
  through the same reader equals ours through it, note for note.
- **Snapshots** (`insta`) of `dump::timeline` and `dump::score` for the corpus and for the
  *Vorspiel*, on top of all that: a change to the compiler shows as a diff a reviewer reads.

### 15.4 The timed score, the cursor, the player, the mixer

"Three rates" below is 44 100, 48 000, and 96 000 Hz; "every rate" is generated rates from
8 000 to 192 000 Hz, with 8 000, 11 025, 22 050, 88 200, 176 400, and 192 000 always among
them.

| Test | How | Proves |
|---|---|---|
| **Sample-exact placement** | fixtures with tempo changes, tuplets, a fermata, and **§7.3's ramp**, at three rates: each note's first non-zero sample is at the index computed **by hand** in the test (the ramp's last sample is 12 077 746, 13 145 846, and 26 291 692), and, over generated scores at every rate, at the index a second implementation gives (plain big-integer fractions, no tempo-map code shared) | §7.3 is what the code does |
| **The bound** | generated pieces with `D`, `B`, `T`, and the rate each at its limit, alone and all together: every sample number equals the big-integer one, and no checked operation fails. Pieces one past each limit: refused at load, with the limit named | §7.3's bound is real, and the loader's refusal is where it says |
| **Rates agree** | the same piece at every rate: every onset is within one sample period of the same second | no rate has its own tempo |
| **Blocks do not matter** | `render` (§10.6) with generated block sizes from 1 to 4096 frames, cuts that fall on the turn among them: the same bits as one block | the grid of §9.3; the callback's size is not an input |
| **The first pass is the second** | a looped fixture with **a lane that fades a channel to −60 dB by the end**, silence across the turn, `from` at the start: the samples of pass 0, pass 1, and pass 2 are equal bit for bit, at three rates, and the faded channel's first note is as loud in pass 1 as in pass 0. The same with a pan lane, a hairpin held across the end, and a ramp across the turn | §7.4: nothing of a pass survives into the next. Comparing pass 1 with pass 2 alone would pass with both silent; this compares with pass 0 |
| **A lead** | a fixture with a pickup and `from` at bar 1: pass 0 holds the pickup and the others do not; from `from` on, pass 0 equals pass 1 once the pickup's tail has ended; pass 1 equals pass 2 | §7.4's lead |
| **Tails across the turn** | a fixture whose last note rings under the next pass, with a pass of a whole number of samples: pass 1 equals pass 2 bit for bit, and pass 0 differs from them by exactly that tail's voice (rendered alone, added in the player's order). With a pass that is not whole: each voice of pass 1, rendered alone, equals that voice of pass 2 | §10.2's "the same", each case |
| **The turn does not drift** | the cursor's origin for pass `k`, `k` up to a million, against the closed form in big integers, for generated pass lengths; the first sample of each pass is that origin | no drift, no gap, no overlap, no growing number |
| **No allocation** | `MusicStream::render`, and the mixer's callback around it, under `assert_no_alloc`, over a script that takes every path: notes starting and ending inside a block, the turn inside a block, a voice giving way, every ramp, `set`, a stop's fade, a stream replaced, the garbage ring full | the audio thread's first rule, and that it frees nothing either |
| **A note is what was asked** | a sine patch: its pitch by a tuned filter bank is `440 × 2^((p − 69) / 12)` within a hundredth of a semitone for every key; its length to the sample; a gain ramp's level at its ends within 0.1 dB; first and last samples zero. A four-minute note of a patch whose `hold` is 0.1 s plays, and `validate_patch` passes it where `validate` would not | §9.2 |
| **The voice check** | generated pieces, loops with tails across the turn among them, at every rate: the loader's count is **at least** the peak the player reaches, and equal to the build-time exact peak or one above it; a piece that passes never steals. A note that ends on the sample another begins: counted as two by the loader, one voice freed and reused by the player | §9.4's promise, as it can be kept |
| **Patch levels do not depend on the rate** | the level given for each patch is the same number whatever rate the piece is built for | §9.3 |
| **The game's thread is not needed** | a harness with the real set-up thread, rings, and mixer, and a fake device pulling blocks: a piece is started, then the thread that sends frames is **blocked for ten seconds**. The output over those seconds equals `render`'s, bit for bit. Then a `Stop` is sent: the fade begins within one block of the set-up thread receiving it | the owner's rule, as a test |
| **A device change resumes at the same beat** | the same harness: mid-piece (in a held note, in a ramp, in the rest, and one sample before the turn) the fake device is closed and one of **another rate** opened (48 000 → 44 100, 44 100 → 96 000, 48 000 → 8 000). The new stream's first note onset falls on the sample its bar and beat give at the new rate, counted from the resumed position; the position by `round(x × new / old)` and by the tempo map backwards agree; the held note is sounding, at its true age, within 0.5 dB of the uninterrupted rendering once `resume_fade` has passed; the output rises over `resume_fade` with no step larger than the ramp allows | §11.6 |
| **…with no allocation, and by the garbage ring** | the same test under `assert_no_alloc` on the fake audio thread through the close, the reopening, and the resume; every old stream box is taken **from the garbage ring** by the set-up thread (counted), and the old `Arc<Timed>`'s reference count falls to zero there and nowhere else (a drop probe records the thread) | the audio thread never frees a score, a device change included |
| **The mixer** | properties over generated input with a stream in it: no output sample passes the limiter's ceiling; a sum under the ceiling comes out bit for bit, delayed; a stream's fade is the ramp asked for, sample by sample; a replaced stream's box comes back through the garbage ring; commands keep their order (a `Stop` sent after a `Play` never acts before it) | §11.2, §11.3; audio §6.4 |
| **Finite** | every sample of every test above is finite | no path to a NaN (audio §4.8) |

### 15.5 Fuzzing

- **In CI**: `proptest` over **bytes** (arbitrary, and corpus files with mutations) and over
  **generated ABC** (a grammar that covers every construct of §4.2). For every input,
  `parse` and `compile` return; an error's or a warning's line and column are inside the
  input; an accepted input satisfies §15.3's properties; and the work is bounded (§5.4's
  limits are reached before a second passes).
- **By hand, longer**: a `cargo fuzz` target for `parse`, for `compile`, and for
  `Timed::build` over arbitrary bytes, seeded with the corpus, run by
  `cargo xtask fuzz abc --minutes N`. It needs a nightly toolchain, so it is a dev command
  and not a CI job; each pipeline PR that touches the score crate or the packed form runs it
  for ten minutes and **posts its output on the PR** (the executions, the coverage, the
  corpus's size), not a sentence that it ran. A crash becomes a file in `corpus/ours/` with
  its fix.
- The performance file's loader and the two MIDI writers get the same treatment with
  generated scores: every accepted piece exports, and every export reads back.

### 15.6 End to end

- **The golden.** `cargo xtask music --check` renders the *Vorspiel* whole, one pass and the
  turn into the second, at 44 100, 48 000, and 96 000 Hz, and compares a hash of the
  samples' bits with the one in the repository; with it an `insta` snapshot of what the
  numbers say (length, integrated loudness, peak, the voice peak, the loudness of each ten
  seconds), so a changed hash comes with a readable reason. It is a release build and takes
  some tens of seconds, so it runs in CI's second Linux job, beside `sfx --check`.
- **Three platforms.** The hash is compared on macOS (the developer's check), on Linux (CI),
  and in the browser, below. §14 is why they agree; this is the test that they do.
- **The worklet renders the golden.** `cargo xtask web-smoke` runs the real module, worker,
  and worklet processor in an `OfflineAudioContext` at 48 000 Hz (a worklet runs in one as
  in a live context): the first thirty seconds of the piece come out of the *worklet*, are
  hashed in the page, and must equal the golden's hash over the same samples. So the web's
  whole path (the bytes posted, the worker's build, the arena, the cursor in wasm) is held
  to the desktop's bits, not just the synth.
- **The worklet allocates nothing while it plays**: `allocations()` read after the node is
  made and again after the thirty seconds is the same number.
- **The first gesture, live.** In a real context the smoke test presses a key and reads:
  the context is running, the worklet's `mark()` is moving, no error is in the console. Then
  it blocks the page's thread for two seconds in a loop and reads `mark()` again: it has
  moved by two seconds of samples, within a block.
- **Updated deliberately**, as the picture goldens are: a PR that moves the hash says what
  changed and why, and posts the WAV.
- **By ear.** `cargo xtask music` writes the WAV and joins it to the sound board of audio
  §8.4; the PR links it as audio §8.5 says. No test hears whether it is music.

### 15.7 What is not proven

Named, so that nobody reads the table above as more than it is: that the old edition was
read rightly where it is hard to read (two readers and the `.mid` beside the score); that
the patches sound like an orchestra (they are meant to sound like ours); browsers other
than Chromium (tried by hand in M6b, as audio PR 9 does); real devices changing under a real
system (§15.4's harness has a fake device; M3d tries headphones and a rate change by hand on
macOS and says so); and the audio thread's freedom from locks and I/O, which no tool here
measures and which rests on the code under it having none.

## 16. The plan, in small PRs

The epic's five steps (#2304), each cut to PRs with one check apiece. Audio's PRs are
`docs/design/audio.md` §10's, by number; PR 1 is merged (#2302).

**What audio must land first, and two changes to its plan.**

- Audio PR 3 is two things: core's loader for `assets/data/sounds/`, and the twelve tuned
  sounds the owner listens to. Music needs the first and not the second. So **PR 3 is cut in
  two: 3a, the loader, limits, and mix file; 3b, the twelve**. 3a is on the path below; 3b
  is not.
- Audio PR 5 opens the device **at the system's default configuration** (§11.5), not at a
  preferred 48 kHz, and PR 9 makes a plain `AudioContext`.

| PR | What | Needs | How it is verified |
|---|---|---|---|
| **M1** | **The ABC parser.** `crates/ascmearc-score` with `abc/`: lexer, parser, AST with spans, every construct of the standard, the deprecated forms read with their warnings and the obsolete ones refused (§4.1), errors and warnings with line and column, recovery at bar lines. `corpus/standard/`, `corpus/deprecated/`, and `corpus/refused/` begun. Used by nothing | nothing | the corpus's syntax cases; the printer round trip; byte and grammar fuzzing in CI; `cargo fuzz` ten minutes, **its output posted on the PR**; the float lint and its test |
| **M2a** | **Expand.** AST → Timeline (§5), in §5.1's order; `time.rs`; `dump::timeline`; bars that add up; repeats and ties (§5.5, §5.6); the bounds. `tools/abc-oracle/`, `cargo xtask abc-oracle`, the committed abcjs expectations, `differences.toml` | M1 | the hand-written expectations; the abcjs differential; §15.3's properties that speak of the Timeline; snapshots. The *Vorspiel*'s ABC, as far as it is transcribed, must compile to a Timeline |
| **M2b** | **Perform.** The performance file's types and validation; `defaults.toml`'s meaning; Timeline → Score; the tempo map and its bound (§7.3); the loop (§7.4); the voice count as a function of a Score and the patches' tails; the pattern query; `dump::score` | M2a | the forty hand fixtures, §7.3's worked example among them; all of §15.3's properties; each validation error by a fixture that names its line |
| **M2c** | **Export.** `midi/`: the `.mid` writer and the Clip File writer, written from the specifications with the sections named; `cargo xtask music --midi --dump` | M2b | the `.mid` round trip through an independent reader; abcjs's MIDI against ours; the Clip File's regression test; exports fuzzed |
| **M3a** | **Notes and the player.** `ascmearc-synth`: `root`, `validate_patch`, `note.rs`, `player.rs`, the control grid, starting a note at an age; the allowlist extended and the per-crate `clippy.toml` with the root's keys | audio 2 | §15.4's "a note is what was asked", blocks, finite; the stealing rule; golden hashes of single notes; **`assert_no_alloc`'s output posted on the PR**; the full pool's cost measured at 48 and 192 kHz and written in the PR |
| **M3b** | **The timed score, the cursor, the stream.** `crates/ascmearc-music`: `pack`, `Timed::build`, the cursor and its turn, `MusicStream`, `render`; `cargo xtask music` to WAV. No thread and no ring | M2b, M3a | sample-exact placement and the bound; rates agree; blocks; the three loop tests and the turn's drift test; the voice check; golden hashes of short fixtures at three rates; `Timed::build` fuzzed |
| **M3c** | **Streams in the mixer.** The seam's `Stream`, `StreamMaker`, `StreamCommand`; stream slots, seven buses, per-sample ramps in `audio/mix.rs`. No device, no thread: the mixer is driven by a test | audio 4 | the mixer's properties with a stream; `assert_no_alloc`; the seam's std-only test with `audio.rs` in its list; `Frame`'s derives unchanged |
| **M3d** | **The set-up thread.** `audio/setup.rs`: the makers, the channel from the host, the stream ring and the garbage ring, the device opened and closed from it, the resume after a device change (§11.6) | audio 5, M3b, M3c | §15.4's "the game's thread is not needed" and both device-change tests, on a fake device; headphones and a rate change tried by hand on macOS, noted in the PR; `cargo xtask licenses`, `cargo deny` |
| **M4a** | **The loader.** Core's `content/music.rs`: `music` in `CONTENT_DIRS` and the embedding build script; `walk.rs` taking `.abc` in that folder; pairing by stem; the cross-checks against the sounds; the voice check; `piece_kib`; warnings to the log. `assets/music/` with `README.toml`, `defaults.toml`, `limits.toml`, and **one small fixture piece** of a few bars | audio 3a, M2b | each refusal by a fixture that names its file and line; the presentation-determinism test with the music files changed; `docs/dev/music.md` begins; `content.md`, `mods.md` |
| **M4b** | **The *Vorspiel*.** The transcription finished, its performance, the patches in `assets/data/sounds/music.toml`; the golden hash; `cargo xtask music --check` in CI; **`voices` set by §9.4's rule from the measured peak** | M4a, M2c, M3b | provenance fields; bars add up; no warning; the measured peak and the number it gives, in the PR; the `.mid` beside the old score, by two readers; **the WAV on the PR, heard by the integrator**; the loudness check |
| **M5** | **The title.** `audio/music.rs` in the client; `cues.toml`; the commands of §12.3; the makers given to the host; the Music row in English and Finnish; `[music]` in `mix.toml`; the limiter measured again | audio 6 (the client's audio start-up, `[audio]`, the rows, `--no-audio`), M3d, M4b | a test drives the client through title → run → title and reads the stream commands; the settings snapshots; `cargo xtask lang --check --strict fi`; `bench-frames` before and after, which must show **no difference**: the game's thread does nothing for music; **heard on macOS from a cold start with no key pressed**, noted in the PR. The goal is met here |
| **M6a** | **The music module.** `crates/ascmearc-worklet`: the exports, the fixed memory, the counting allocator; built by `cargo xtask web`; the check that it imports nothing | M3b | the module run under a wasm interpreter in a Rust test (`wasmi` as a dev-dependency of xtask, if `cargo deny` accepts it; otherwise in the smoke test's browser): thirty seconds rendered through the exports equal the golden; `allocations()` does not move; the file's size printed |
| **M6b** | **The web host.** The worker, the worklet node, the ports, and the commands in `audio/web.rs`; the two script files; the web smoke test's checks | audio 9, M5, M6a | §15.6's worklet checks: the golden from the worklet, no allocation, the first gesture, the page blocked for two seconds; the full pool's cost measured in the worklet; the wasm's size before and after; Safari and Firefox by hand; `docs/dev/releases.md` |
| later | MNX; the `!D.C.!` family; a fermata on a bar line; generative patterns, their sequencer thread, and combinators; ambience; drums; places during a run; effect buffers rendered on the set-up thread (audio's) | | each with the piece that needs it |

**The critical path**, with what can run side by side:

```
audio:  1 ✓ ─▶ 2 ──┬─▶ 3a ──────────────▶ M4a ─┐
                   ├─▶ 4 ──▶ M3c ─┐             │
                   │    └──▶ 5 ───┴▶ M3d ──┐    │        6 ──┐      9 ──┐
                   └─▶ M3a ──┐             │    ▼            ▼          ▼
music:  M1 ──▶ M2a ──▶ M2b ──┴▶ M3b ───────┴──▶ M4b ───────▶ M5 ──────▶ M6b
                         └──▶ M2c ──────────────┘   M3b ──▶ M6a ────────┘
```

M1, M2a, and M2b need nothing of audio and start now, beside audio 2. The transcription is
written beside them and is M2a's largest test before it is M4b's content.

**Review.** Each pipeline PR (M1 to M6b, and audio 2, 4, and 5 for the parts music stands
on) gets **two independent reviewers before it merges: one on Opus and one on Fable**. Each
is given the PR's code and this document, never the author's summary or the other's review,
and each posts its own Review on the PR. Findings are fixed or answered there. A finding the
tests should have caught adds the test. **What a reviewer is asked to believe is on the PR,
not described there**: M1's and M3b's fuzzing output, M3a's and M3c's `assert_no_alloc` run,
M3a's and M6b's cost measurements, M4b's voice peak. The integrator merges after both, and
reads the squash's file list against `main` first, as for every merge.

`docs/dev/music.md` (new, from M4a), `docs/dev/audio.md`, `client.md`, `settings.md`,
`content.md`, `mods.md`, `cli.md` (`cargo xtask music`, `abc-oracle`, `fuzz`), `releases.md`
(the web build's second module), and `merging.md`'s crate list are written in the PRs that
change what they describe; `spec/` gains its bullet and the wiki's settings page its row with
M5. `xtask/src/docs_check.rs`'s crate list gains the new crates with them.

## 17. Costs and risks

Estimates; the PR named measures each.

**Code.** The score crate about 4500 lines (the parser 1700 with the deprecated forms,
expand 1200, perform 900, the rest 700) and at least as much in tests and corpus; the
synth's notes and player 700; the music crate 900 (pack 200, timed 300, cursor and stream
250, render 150); the worklet module 200 and its two scripts 150; the mixer's streams 250;
the set-up thread 350; core's loader 300; the client 150; the web host 250; xtask 600; the
Node script 150.

**Dependencies.** `rtrb` (audio brings it; music uses it only in the engine). Dev only:
`midly` and `wasmi`, each if its licence passes `cargo deny`; abcjs through npm, pinned,
outside the Rust build and outside every shipped artifact. Nothing is added to the game for
MIDI, for ABC, or for rationals.

**Threads.** One is added: the engine's set-up thread, started when the first device opens
and asleep but for a wake every 250 ms and the moments a piece is built or a command passes.
On the web, one worker, idle after each build.

**Compile time at load** (M2b measures). A piece is some tens of thousands of notes: parsing
and compiling it should take a few milliseconds in a release build, and packing it less.
This is the one cost music puts on the thread that loads content, and it is paid before the
first frame. Core's tests load the content often; if a debug build's compile of the
*Vorspiel* shows in the test suite's time, the loader compiles a piece when it is first
asked for and only checks the files' pairing at load in test builds. Decided by the
measurement.

**The game's thread, each frame.** Nothing: no call into music unless a command is being
sent, and a command is a small value pushed into a vector. M5's `bench-frames` holds it to
no measurable difference.

**The set-up thread** (M3b measures). Building the *Vorspiel*'s timed score: some tens of
milliseconds, once a rate. It delays the first note by that much, inside `start_delay`.

**The audio thread** (M3a measures). §9.4's table: about 60 ns a sample a voice, so 32
voices at 48 kHz are near 90 ms of work a second, under a tenth of one core, and about half
a millisecond of a 256-frame block's 5.3. The cursor adds a comparison a note. If the
measurement is twice that, it is still far inside the block; if it is ten times, the
reduction thins (§9.4). At 192 kHz it is four times as much (§11.5).

**The worklet** (M6b measures). The same work in wasm, in blocks of 128 frames (2.7 ms at
48 kHz): estimated at 0.3 to 0.5 ms a block at the fullest bars. The page's thread spends
nothing.

**Memory.** A piece's packed bytes and its timed score are a few megabytes each; the stream
holds no audio. On the web the module's fixed memory is `piece_kib` and about a megabyte.

**The web build.** A second wasm file, `music.wasm`: estimated at 100 to 200 kB before
compression (the synth and the cursor, no parser reachable from its exports). M6a prints it.

**Risks.**

| Risk | What is done about it |
|---|---|
| The standard is larger than it looks, and M1 grows | "refused" lets M1 land with the whole syntax and M2a with what sounds; the *Vorspiel* needs a small part (voices, ties, tuplets, dynamics, hairpins, no repeats), and that part is first |
| abcjs does not run headless | a DOM shim in the script; the committed expectations keep CI free of Node either way |
| abcjs and the standard disagree more than expected | `differences.toml` is the place; each line is a decision a reviewer sees. Many lines would say the corpus is doing its job |
| Our patches make the prelude sound thin or harsh | M4b is where it is heard, before any game code; patches are data, and the performance mixes them. NES and SNES character is the brief (audio §13, question 9), not an orchestra |
| The transcription has wrong notes | bars that add up, two readers against the old edition with the `.mid`, and it is text: a fix is a one-line diff |
| A browser will not take a compiled module, or its worklet scope lacks something | the module imports nothing and its scripts use only `WebAssembly` and the port; the bytes are posted instead of the `Module` (§11.4). If a browser has no `AudioWorklet`, it has no music and says so |
| The worklet's block of 128 frames is too short for a full pool on a slow machine | M6b measures it; §9.4's rule then lowers the number for every platform, because the piece must be the same piece everywhere |
| cpal drops a device's callback on a thread we did not expect | M3d checks each backend; the mixer's `Drop` only moves pointers onto a ring, so it is safe on any thread, the audio thread included |
| The set-up thread is one more thing that can deadlock | it holds no lock: one channel in, two rings, and the makers it alone touches |
| A bit-exact hash differs on some target | as audio §11: then the claim is wrong there and the PR says so; the fallback is the hash on the tested targets and the snapshot's numbers within a tolerance elsewhere |
| The Clip File cannot be checked by anyone else's tool | the `.mid` carries the oracle's weight today (§13.2) |
| Music is tiring on the title | it has its own row, at 0 it stops, and the piece spends most of its length quiet |

## 18. Departures, and what is left out

**From #2303's direction and the brief for this document.** Each keeps the intent.

| The direction | This design | Why |
|---|---|---|
| events `NoteOn`, `NoteOff`, `NoteRamp`, `ChannelRamp`, `Tempo`, `Loop` | notes stored **whole**; those six are the wire view (§7.1). Tempo and the loop are records of the score, not events in the list | invariants by construction, a voice that knows its length, and a voice limit checked at load |
| a sequencer with a look-ahead of about 100 ms on a non-audio thread, feeding the player timed events | **no sequencer for a compiled score.** It is timed once, off the audio thread, and the audio thread walks it with an index (§10). The look-ahead sequencer is kept for generative patterns, on a thread of the audio side (§8) | the owner's rule: nothing audio-related on the game's thread. A compiled score decides nothing late, so a schedule would only be a way to be late |
| (underruns were not specified) | there is no underrun: nothing is fed (§10.4) | |
| time as exact fractions, a tempo map | and the tempo map is **piecewise constant in seconds a whole note**, ramps compiled to steps of evenly growing length, with a proven bound (§7.3) | it keeps sample numbers in integer arithmetic that provably fits; a true ramp needs a logarithm, and a ramp of beats a minute overflows |
| "parse ABC 2.1 completely" | completely and **strictly**: a file is 2.1 by its first line. The deprecated forms are read with a warning, as the standard requires; the obsolete and disallowed ones are errors (§4.1) | the standard's own rule for a 2.1 file |
| | the standard's **loose** reading (its §12.2, for files with no version or an old one) is **not built**; such a file is refused | the standard says such files "should be interpreted loosely" and that loose readings "may differ from one abc program to another". Our files are written now, in 2.1; a reader that guesses is the opposite of the bar |
| | `+CEG+` chords are an error, though §10.2.3 calls them deprecated | §12.1.3 calls them obsolete and gives no directive to enable them; the standard contradicts itself, and the reading that does not make `+` mean two things is taken (§4.1) |
| | a `us-ascii` or `utf-8` file is read; the `iso-8859` character sets are refused | the standard requires the first two of every reader and makes the rest optional |
| "anything not yet played refused" | and chord symbols are **ignored**, not refused (§4.2) | the standard defines no playback for them; they add no note of the score |
| MIDI 2.0 Clip File export as the oracle, `.mid` as fallback | both written; the `.mid` is the checked oracle **today** (§13.2) | no second implementation that reads Clip Files could be confirmed |
| the epic's M1 to M5 | the same five, cut into M1, M2a–c, M3a–d, M4a–b, M5, and M6a–b for the web | one check a PR |
| audio PRs 2, 4, 5, part of 6, 9 | and **3a**, the loader half of PR 3 (§16) | patches are sounds, and core must load them |

**From `docs/design/audio.md`.**

| Audio's design or sketch | This design | Why |
|---|---|---|
| §15: a tracker-like toml: patterns, an order list, rows | ABC and a performance file | #2303: the owner's direction; a score is transcribed from a score |
| §15: `assets/data/music/` | `assets/music/` | §3.2 |
| §2.5, §15: phase 2 puts the synth in the engine; the seam carries sound rows | the seam carries a piece's bytes and commands; a maker the game registers builds the stream; the engine has no synth (§11.1) | audio §2.1's own rule, kept |
| §2.5, §15: on the web, an `AudioWorklet` with a module of the synth alone | **kept**, and specified: the module, the worker that builds, the ports, the fixed memory, the first gesture (§11.4) | the first draft of this document departed from it with chunks scheduled from the page; the owner's rule brings it back |
| §2.3: "No thread of the game's is added" | one is: the engine's set-up thread (§11.2) | something must build a timed score and free a stream, and it may be neither the game's thread nor the audio thread |
| §2.3: garbage "goes back to the host's thread to be freed" | streams go back to the set-up thread | freeing a stream is audio work; the host's thread is the game's |
| §6.5: the device is opened at 48 kHz if it offers it | at the system's default configuration, whatever its rate (§11.5) | the owner: "just make it work with any rate OS requests" |
| §2.4: after `AudioOpened` the client sends its buffers again | for streams the client sends nothing again: the host resumes the piece at the same beat (§11.6) | "make it work if somebody changes it mid-flight", without the game's thread |
| §2.5: effect buffers are rendered on the game's thread, time-sliced | **not changed here.** The owner's rule covers it as well, and the set-up thread this design adds is where that rendering can go | it is audio's document to amend; named here so that it is not lost |
| §15: a track changes on a pattern boundary or by crossfade | one piece, one place, a fade out; transitions come with a second place | nothing to change between yet. The slots and ramps for a crossfade are there (§11.3) |
| §15: a track's loudness measured over its loop, under the effects | kept (§10.5) | |
| §15: a note plays a patch transposed with its hold stretched | kept, and made exact (§9.2) | |

**Left out, on purpose**: a second notation, a tracker view, live tempo control, MIDI input,
MIDI files as a source (never: #2303), recorded audio (never: audio §12), a resampler
(never: §11.5), reverb (audio §14's echo is the place), tunings other than equal
temperament, lyrics sung, a fallback that renders music on the page's thread, and any music
that reads the world instead of the perception snapshot.

## 19. References

| What | Where | Used for |
|---|---|---|
| The ABC music standard 2.1 (Chris Walshaw, December 2011) | https://abcnotation.com/wiki/abc:standard:v2.1 | §4, §5, §6.2: read in full for this document; section numbers and quoted rules are its. Its §4.6, §4.18, §7, and §11 are marked volatile by the standard itself. Its §10 and §12 were read again for §4.1 |
| abcjs (Paul Rosen, Gregory Dyke; MIT) | https://github.com/paulrosen/abcjs, https://docs.abcjs.net/ | §15.2: the differential oracle. Its playback sequence gives each note's start and end in whole notes; `synth.getMidiFile` gives a MIDI file. Headless use is checked in M2a |
| Universal MIDI Packet (UMP) Format and MIDI 2.0 Protocol, M2-104-UM, v1.1.2 (MIDI Association, June 2023) | https://midi.org/universal-midi-packet-ump-and-midi-2-0-protocol-specification/ | §7.1's note model, §13.1's messages. The PDF is behind the Association's free sign-in and was not re-read for this document: the fields in §13.1 are from memory of it and are verified, with section numbers, by M2c |
| MIDI Clip File Specification, M2-116-U, v1.0 (MIDI Association, June 2023) | https://midi.org/midi-clip-file-specification-smf-midi-2-0/ | §13.1: the same caveat, the same PR |
| Standard MIDI Files 1.0 (MIDI Association) | the Association's specifications page, https://midi.org/specs | §13.1's `.mid` |
| MNX (W3C Music Notation Community Group, draft) | https://w3c.github.io/mnx/ | §13.3 |
| ITU-R BS.1770 (loudness) | as audio §4.6 | §10.5 |
| Web Audio API (W3C Recommendation): `AudioWorklet`, `AudioWorkletProcessor`, `OfflineAudioContext` | https://www.w3.org/TR/webaudio/ | §11.4, §15.6. What each browser's worklet scope offers, and whether it accepts a posted `WebAssembly.Module`, is not taken from memory: M6b checks it in the browsers named |
| "A Tale of Two Clocks" (Chris Wilson, 2013), the look-ahead scheduler | https://web.dev/articles/audio-scheduling | the pattern the first draft used, and this one does not (§10.4); it is the starting point for §8's sequencer thread when generative patterns come |
| TidalCycles and Strudel: patterns as functions of time | https://tidalcycles.org/, https://strudel.cc/ | §8's query |
| `docs/design/audio.md` | this repository | the synthesiser, the mixer, the seam, the settings, the plan this interleaves with |
| #2303, #2304, #2297 | the issue tracker | the owner's direction, the epic, the research |
