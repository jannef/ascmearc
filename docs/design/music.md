# Ascmearc — Music: scores to our synth, the *Vorspiel* on the title

Design for #2304 (the epic), following #2303 (sourcing, format, pipeline) and
`docs/design/audio.md` (the synthesiser; its §15 sketched music, its §10 is the plan this one
interleaves with). Written against `origin/main` at 4906bde63. Nothing here is implemented;
§16 cuts it into small PRs.

**The goal** (the owner, 2026-12-01, #2304): "push it all the way to 86A: Vorspiel playing on
the title screen without my input." That is the prelude to Wagner's *Das Rheingold* (WWV 86A),
transcribed by us from an old public-domain score into ABC, compiled, and played by our own
synthesiser behind the main menu.

**The bar** (the owner, the same day): "i want the synth/midi engine and the whole pipeline to
be flawless", and "i preapprove the entire workstream". So every stage has an oracle that is
not itself (§15), and every pipeline PR has two independent reviewers (§16).

**No question is open.** The owner delegated the approvals; the integrator approves this
document by merging it. Every choice below is made, with its reason; §18 lists where it
departs from #2303's direction and from audio §15's sketch.

**What exists today**, so that the rest is read against it:

| Thing | State on `main` |
|---|---|
| `crates/ascmearc-synth` | not on `main`: audio PR 1 is open as #2302 (oscillators, envelope, the streaming `Voice`, `render`). The filter, loudness, and validation are audio PR 2 |
| the seam, `crates/ascmearc-engine/src/frontend/` | `Frame` and `InputEvent`, std-only by test; no audio field yet (audio PR 4) |
| an audio device | none (audio PR 5) |
| `[audio]` settings, `--no-audio` | none (audio PR 6) |
| the title | `ui/menu.rs::MainMenu` over an empty map; the painted scene (`ui/title_scene.rs`, `render/title/`) is draft PR #2289. Music needs "there is no run", not the painting |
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
10. The sequencer and the stream
11. The seam, the mixer, and the web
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
                                                                                       ▼
                       game's thread:   Sequencer   asks ~1 s ahead, beats → seconds → samples
                                             │ commands, sample-timed, over a lock-free ring
                       audio thread:      Player    note voices of ascmearc-synth → stereo
                                             │ a stream on the music bus
                                           mixer → limiter → device
```

Five things, each with one owner:

| Thing | What it is | Owner | Where |
|---|---|---|---|
| **Score** (the text) | the notes as the old edition prints them | data | `assets/music/<piece>.abc` |
| **Performance** | how our synth plays that score: who plays which voice, how loud a *p* is, the swells, the loop | data | `assets/music/<piece>.toml` |
| **Patch** | an instrument: a sound of the synth's vocabulary, held for a note | data | `assets/data/sounds/music.toml` |
| **Event list** | the compiled piece: notes with ids, exact musical time, ramps, a tempo map | made at load, never stored | memory |
| **Stream** | the piece sounding: a thing that fills stereo blocks | the client makes it, the engine mixes it | crosses the seam once |

The rule that shapes all of it is the synthesiser's own (audio §4.1): **everything is a
function of time.** The compiled piece answers "what happens between *a* and *b*"; the
sequencer turns musical time into sample numbers with exact arithmetic; a note's sound is a
closed formula of the time since it began. So a piece rendered twice, on any machine, with the
audio cut into any blocks and fed on any schedule, is the same bits (§15).

Music never feeds the simulation and the simulation never waits for it. Without a device,
in a capture, in a replay, and in `cargo dev-cli`, nothing changes.

## 2. The decisions, at a glance

| # | Decision | Why |
|---|---|---|
| 1 | Sources are public domain, transcribed by us from an old score. The provenance is fields of the ABC file, and the check command refuses a built-in piece without them (§3.3) | #2303: a grabbed MIDI file is someone's sequencing. A rule that is checked is kept |
| 2 | Music is text: `.abc` and `.toml` under `assets/music/`. Compiled when the content loads. Nothing compiled is committed | #2303; the build-time-artifacts rule |
| 3 | ABC **2.1, strict**, the whole standard: what sounds is played, what only typesets is parsed and ignored, what is not yet played is refused with line and column (§4) | #2303. Strict because the standard says a 2.1 file is; a file is 2.1 by its first line |
| 4 | abcjs is the reference where the standard is silent or volatile. It is used as a **test oracle** (a pinned version, a script, committed expectations), never linked (§15.2) | a reference nobody runs is an opinion |
| 5 | Three stages with a format-neutral middle: AST → **Timeline** → **Score** (§5). MNX later is a second front end onto the Timeline | the performance layer and everything after it never see ABC |
| 6 | The event list is ours, modelled on MIDI 2.0's note model: note ids, per-note pitch and gain ramps, 32-bit fixed-point values. **A note is stored whole** (onset and length); NoteOn and NoteOff are a view of it (§7) | a whole note makes "every NoteOn has its NoteOff" true by construction, and lets a voice know its length when it starts, so it stays a closed formula |
| 7 | Musical time is exact rationals of a whole note. The tempo map is piecewise constant; a ritardando is compiled into steps (§7.3) | a constant-tempo span is rational seconds; a true tempo ramp is a logarithm. With steps, every event's sample number is integer arithmetic, the same on every machine |
| 8 | The compiler does no floating-point arithmetic at all, enforced by a lint (§14) | the surest way to be bit-exact is to have no bits to disagree about |
| 9 | The pattern query "events whose onset is in [a, b)" is the one interface the sequencer knows (§8) | #2303: compiled scores answer by binary search today, generative patterns the same way later |
| 10 | The sequencer runs on the **game's thread**, once a frame, about **1 s** ahead (data), over a lock-free ring. **An underrun is a pause**: faded, exact, and resumed where it stopped (§10) | no thread is added, desktop and web are one mechanism, and nothing in a compiled score is decided late enough to want 100 ms |
| 11 | The engine gets no synthesiser and no score. The seam gains a `Stream` trait; the client hands the engine a boxed stream, and the mixer adds it to a bus (§11) | the engine stays ignorant of the game and the vocabulary, as audio §2.1 wants, and the seam stays std-only |
| 12 | Two new crates and one grown: `ascmearc-score` (text → events), `ascmearc-music` (events → sample-timed commands, the stream), and `ascmearc-synth` grows note voices and the player (§3) | each has one job and one kind of test |
| 13 | A patch is a sound with a `root`. A note is that sound transposed and held (§9) | audio §15: there is no second vocabulary |
| 14 | Voice limits are **checked at load**: a piece that would ever need more voices than the limit is refused, with the bar (§9.4) | a compiled piece never steals a voice, so what was written is what plays |
| 15 | The *Vorspiel* loops whole: its last bars sink back into the depths, a breath of silence, and bar 1 again (§12.2) | bar 1 is the drone rising out of nothing; the loop ends where the piece begins |
| 16 | The music plays while there is no run. It starts when the device opens (on the web, the first key), and fades when a run begins (§12) | "without my input" |
| 17 | A Music row joins the three volume rows; two buses (`music`, `ambience`) join the five (§11.2, §12.4) | audio §13, question 8 |
| 18 | The web plays the same stream from the page's thread in scheduled chunks, a second ahead. No worklet yet (§11.3) | no second wasm module, no shared memory; the chunks' joins are sample-exact by construction and checked in the browser |
| 19 | Export is a MIDI 2.0 Clip File writer and a `.mid` writer, pure functions to bytes; the `.mid` is what an independent reader checks today (§13) | #2303; no maintained tool that reads Clip Files could be confirmed |
| 20 | Each pipeline PR has two independent reviewers, one on a different model (§16) | the owner's bar |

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
    pattern.rs  the query trait; the compiled score's answer by binary search
    dump.rs     the text form of a Timeline and of a Score, for snapshots and for reading
    midi/       the Clip File writer and the `.mid` writer: Score → bytes

crates/ascmearc-synth   (audio PR 1, #2302) GROWS:
    note.rs     a note voice: a patch transposed, held for a length, with gain and pitch ramps
    player.rs   the instrument: sample-timed commands in, stereo blocks out; a fixed pool of
                note voices; allocation-free

crates/ascmearc-music   NEW. The clockwork between the two. Depends on ascmearc-score,
                        ascmearc-synth, `rtrb`.
    sequencer.rs  a Pattern and a tempo map → the player's commands, in samples, in order
    source.rs     the audio side: the ring's consumer and the Player; the underrun pause
    render.rs     the whole pair run in a loop to a buffer: the reference every golden holds

crates/ascmearc-core    content/music.rs: loads `assets/music/`, compiles each piece, checks it
                        against the sounds (every patch exists and has a root; the voice limit),
                        blames the file. Presentation only: not in the content fingerprint.
crates/ascmearc         audio/music.rs: which piece plays now (the cues), the feeding each frame,
                        start, fade, stop. The seam's `Stream` is a three-line wrapper of
                        ascmearc-music's source.
crates/ascmearc-engine  frontend/audio.rs gains the `Stream` trait and its commands; audio/mix.rs
                        gains stream slots and two buses; audio/web.rs schedules chunks.
xtask                   music: renders, dumps, exports, checks; abc-oracle: the abcjs differential.
```

**Why `ascmearc-score` is a crate.** Core must compile a piece to load it (a mod's wrong note
is a load error naming its file and line, in the game and in `cargo dev-cli` alike). xtask must
compile one with no window. A fuzzer must reach the parser with nothing else linked. And it is
the one crate that can promise "no floating point", which is a promise about a whole crate.

**Why the sequencer is not in it.** The sequencer's output is the player's command type, in
samples; the parser's users (core, the fuzzer) want neither the synth nor a ring. So the
clockwork is a third crate, small, that names both sides.

**Why the player is in the synth.** It is what the synth is to music: a multitimbral
instrument that takes timed notes. It needs the voice's internals, and the web could one day
load "the synth alone" into a worklet (§11.3) with the player in it and no parser.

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
assets/data/sounds/mix.toml     gains a `[music]` table (§10.4, §11.2)
```

- **The transcription's path is adopted as it is**: `assets/music/rheingold_vorspiel.abc`.
  Audio §15's sketch said `assets/data/music/`; music is not a data definition table, and a
  folder of its own lets its files have two extensions without touching `data/`'s walker.
- `ascmearc_core::content`'s `CONTENT_DIRS` and the embedding build script gain `music`, and
  in that folder the walker takes `.abc` beside `.toml`. A mod replaces a file whole, as
  everywhere (`docs/dev/mods.md`).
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
reviewer reads it. The transcription PR (§16, M4) states it too.

## 4. The score: ABC 2.1, whole and strict

The standard is *abc:standard:v2.1* (Walshaw, 2011; §19). Section numbers below are its.

### 4.1 Strict, and only 2.1

- A file must begin `%abc-2.1` (§2.1). The standard reads such a file strictly (§12.3) and
  so do we: an error is an error, never a guess.
- A file with no version line, or a lower one, is refused at line 1: "not an ABC 2.1 file".
  The standard's loose reading (§12.2) exists for old tunebooks; our files are written now.
- **Outdated syntax (§10) is refused**, each form by name ("`+trill+` is ABC 2.0's
  decoration syntax (§10.2.2); write `!trill!`"). §10 is the standard's list of what a 2.1
  file may not say, so refusing it *is* implementing the whole standard.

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
| 3.1.6 | `M:` meter, `C`, `C\|`, `none`, complex `(2+3+2)/8`, changes in the body | played | sets bar lengths (§5.3) and the beat of cues |
| 3.1.7 | `L:` unit note length; the default from the meter (under 0.75: 1/16, else 1/8) | played | |
| 3.1.8 | `Q:` tempo, every 2.1 form; a text-only `Q:"Andante"` | played; text-only is ignored | the performance may override (§6.3). `Q:120` and `Q:C=120` are §10: refused |
| 3.1.9 | `P:` parts: the order in the header (`A3`, `(AB)2`, dots), the marks in the body | played | bounded expansion (§5.4) |
| 3.1.14 | `K:` key: tonic, mode (three letters, any case), modifying accidentals, `exp`, `none`, `HP`, `Hp`; clef on the same line | played | |
| 3.1.x | `A: B: C: D: F: G: H: N: O: R: S: T: W: Z:` | ignored | `C: S: Z: N:` are read by the provenance check |
| 3.1.17 | `I:` instructions: `abc-charset` (utf-8 only; another is refused), `abc-version`, `abc-creator`, `linebreak`, `decoration` | played or ignored by kind | `I:abc-include` is **refused** until a piece needs it |
| 3.2, 3.3 | inline fields `[K:…]`, field continuation `+:` | played | |
| 4.1, 4.2 | pitches, octave marks, accidentals `^ = _ ^^ __` | played | scope: §4.3 below |
| 4.3, 4.4 | lengths, fractions, `/` shorthands, broken rhythm `>` `>>` `>>>` and mirrors | played | broken rhythm between unequal notes is undefined by the standard: **refused** |
| 4.5 | rests `z x`, bar rests `Z X` with counts | played | |
| 4.6 | clefs; `transpose=`, `octave=`; `middle=`, `stafflines=` | `transpose`, `octave`, and a clef's `+8`/`-8` played; the rest ignored | volatile in the standard: §4.3 |
| 4.7 | beams (spacing between notes) | ignored | |
| 4.8–4.10 | bar lines, repeats `\|: :\| ::`, counted repeats, first and second endings, variant endings with lists and ranges `[1,3,5-7` | played | bounded expansion |
| 4.11 | ties `-`, slurs `()`, dotted forms | played | a tie joins notes; a slur is a mark the performance turns into a gate (§6.2) |
| 4.12 | grace notes `{…}`, acciaccatura `{/…}` | played | their length is the software's by the standard: the performance's (§6.2) |
| 4.13 | tuplets `(p:q:r`, every default | played | |
| 4.14 | decorations: see §4.4 | by kind | |
| 4.15 | symbol lines `s:` | played | its decorations land on its notes |
| 4.16 | redefinable symbols `U:` | played | |
| 4.17 | chords `[CEG]`, unisons, lengths inside and outside | played | |
| 4.18 | chord symbols `"Am7"` | ignored | the standard defines no playback for them; a made-up accompaniment is not in any old score |
| 4.19 | annotations `"^text"` | ignored | |
| 5 | lyrics `w:` `W:` | ignored | aligned and checked, not sung |
| 6.1 | typesetting: line breaks, `y` spacing | ignored | |
| 7 | voices `V:`, their properties, inline `[V:…]`, voice overlay `&` (and `&&`) | played | a voice with no `[[voice]]` in the performance fails the load (§6.1) |
| 9 | macros `m:`, static and transposing | played | expanded before parsing; a span inside an expansion points at the use and names the macro |
| 11.1 | `%%score`, `%%staves` | ignored | parsed; a voice it names must exist |
| 11.2 | `%%MIDI voice … instrument= bank= mute`, `%%MIDI chordprog` | ignored | the performance file is the one home of who plays what. Any other `%%MIDI` line is **refused**: the standard defines none, and it could only mean "sound different" |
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
| Nested or overlapping repeats; an ending with no repeat | refused, with both places named |
| `P:` with `V:` (the standard: volatile) | a part mark applies to every voice at that moment; a voice with music under a part the others lack is refused |

### 4.4 Decorations (§4.14)

| Decoration | Answer | What the performance does with it (§6.2) |
|---|---|---|
| `!pppp!` … `!ffff!`, `!sfz!` | played | a gain |
| `!crescendo(!` `!<(!` … `!diminuendo)!` `!>)!` | played | a gain ramp between the marks around it |
| `.` staccato, `!tenuto!`, `!wedge!`, `!>!` `!accent!` `!emphasis!` `L` | played | a gate; a gain bump |
| `!fermata!` `H`, `!invertedfermata!` | played | time is stretched under it |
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
a transcriber fixes a page at a time; the compiler stops at its first.

## 5. From text to a timeline

### 5.1 The stages

| Stage | In → out | What it settles |
|---|---|---|
| `abc::parse` | text → AST | syntax. Every node has a span. Nothing is interpreted: a note is a letter, marks, and a length as written |
| `expand` | AST → **Timeline** | meaning that is local to ABC: macros and `U:`, key and accidentals, unit lengths and broken rhythm, tuplets, ties joined into one note, chords, overlays into voices, repeats, endings and parts unrolled, bar rests, transposition |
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
    pub at: Time, pub length: Time,   // as written: before any gate
    pub pitches: Vec<Pitch>,          // empty: a rest. Several: a chord
    pub marks: Marks,                 // dynamics, articulations, ornaments, slur and hairpin ends
    pub graces: Vec<Grace>,
    pub span: Span,                   // where it was written
}
```

### 5.3 Bars must add up

For every voice, the lengths in a bar must sum to its meter. The compiler refuses a bar that
does not ("bar 44, voice Hn3: 5/8 of music in a 6/8 bar"), with three exceptions the standard's
own practice needs: the first bar of a tune or a part (a pickup), a bar cut by a repeat or
section line whose two halves together are whole, and anything under `M:none`. All voices
must end at the same time. This is the transcriber's best proofreader: a dropped dot in bar
97 of a horn part is found at load, not by ear in bar 110.

### 5.4 Bounded

`P:(A99)99` is nine thousand playings. The unrolled piece may hold at most `bars` bars and
`notes` notes (`limits.toml`, §9.4); past either the compiler stops with the count. Rational
arithmetic is checked: a length whose denominator overflows is an error at its note, not a
wrapped number.

## 6. The performance file

ABC is a score format. It does not say which patch plays a voice, how loud *piano* is on
our synth, how a swell is shaped, or where a loop turns. The performance file says exactly
those, and nothing the score already says.

### 6.1 The file

```toml
# assets/music/rheingold_vorspiel.toml
[piece]
tune = 1                 # the X: number in the .abc; may be left out when there is one
gain = 0.0               # dB trim after the loudness reference (§10.4)

[tempo]                  # optional: replaces the score's Q:
beat = "3/8"
bpm = 60                 # a starting number; tuned by ear in M4

[[tempo.ramp]]           # a ritardando, compiled into steps (§7.3)
from = "125"
to = "137"
bpm = 52
step = "1/8"

[[voice]]                # one for each V: of the score, by its id
id = "Cb"
patch = "contrabass"     # a sound id of assets/data/sounds/
pan = -0.2               # −1 left to 1 right
gain = -3.0              # dB
voices = 2               # the most of its notes sounding at once (§9.4)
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
to = "end"
rest = "3/2"             # whole notes of silence before the turn: two bars of 6/8
```

- **Positions** are `"bar"`, `"bar:beat"`, or `"bar:beat+fraction"` (`"17"`, `"17:4"`,
  `"17:2+1/2"`), and `"end"`. Bars are numbered **as the score is written**: the first whole
  bar is 1, a pickup is 0. A bar played more than once takes `@pass` (`"12@2"`); without it
  a position in a repeated bar means every pass. A beat is the meter's denominator (in 6/8,
  1 to 6).
- **Validated against the score**, all at load, each error naming the performance file's
  line: every `[[voice]]` id is a voice of the score and every voice of the score has one;
  every position's bar exists and its beat is inside that bar's meter; a lane's points rise
  in time; a ramp's `from` is before its `to`; the loop's ends are bar lines.
- **Validated against the sounds**, in core: every `patch` exists, has a `root` (§9.1), and
  is of category `music`.
- Unknown fields are errors. Every number has a range in `README.toml`; one outside it fails
  the load. Nothing is clamped.

### 6.2 `defaults.toml`: what a mark means

The same tables, for every piece; a piece's own file may restate any of them. All starting
numbers, tuned by ear in M4.

| Table | Fields | Default | Meaning |
|---|---|---|---|
| `[dynamics]` | `pppp` … `ffff` | −25, −25, −18, −13, −9, −6, −3.3, −1, 0, 0 dB | a mark's gain. The defaults are ABC §6.2's own velocity table (30, 45, 60, 75, 90, 105, 120, 127) read as `40 log10(v / 127)` |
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
| `[time]` | `fermata` | 2.0 | a note under one lasts this many times its length, and so does that stretch of every voice |
| `[grace]` | `length` | 1/32 | each grace note, in whole notes |
| | `acciaccatura` | 1/64 | |
| | `takes` | `"before"` | the time comes off the note before; `"on"`: off its own note |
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

### 6.3 What the performance may not do

It may not add, remove, or move a note of the score, or change a pitch. Tempo is the one
thing both layers can say; the performance wins, because the score's `Q:` is the edition's
and the performance's is ours. A different arrangement is a different `.abc`.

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
    pub note_ramps: Vec<NoteRamp>,     // sorted by (from, note)
    pub channel_ramps: Vec<ChannelRamp>, // sorted by (from, channel)
    pub tempo: TempoMap,
    pub bars: Vec<Bar>,
    pub length: Time,
    pub looped: Option<Loop>,     // from, to, rest
}
pub struct Note {
    pub id: NoteId,        // u32: its place in the order above, so ids are stable and dense
    pub channel: u16,
    pub onset: Time,
    pub length: Time,      // sounding: after the gate. Always above zero
    pub pitch: Fixed,      // semitones, 60 = middle C, 16.16 fixed point
    pub gain: Fixed,       // dB, 16.16 fixed point: dynamics, accents, the voice's gain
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

### 7.2 Time

`Time` is a reduced fraction of a **whole note**, `i64` over `i64`, with checked arithmetic.
ABC's lengths are fractions of a whole note already, tuplets bring 3, 5, 7, and 9 into the
denominator, and nothing is ever rounded to a tick. The *Vorspiel* is 136 bars of 6/8: 102
whole notes exactly.

### 7.3 The tempo map: exact seconds

A tempo map is a list of `(at: Time, whole_notes_per_minute: Ratio)`, constant between
entries. `Q:3/8=60` is 22.5 whole notes a minute. So the second at which a moment falls is a
**rational number**, a sum of `span × 60 / tempo` over the entries before it, and the sample
it falls on is

```
sample(t, rate) = round_half_even(seconds(t) × rate)        in integers (i128), exactly
```

- **A tempo ramp is steps.** `[[tempo.ramp]]` is compiled into one entry each `step`, the
  tempo of each read off the straight line from the ramp's first tempo to its last. A true
  linear ramp's time is a logarithm; steps of an eighth note are finer than a player's
  rubato and keep every sample number an integer fact, the same on every machine and
  checkable by hand. A fermata is two entries: slower, and back.
- **One tempo map a piece, one clock.** Every voice, ramp, and loop reads it. There is no
  second notion of time until the device's sample counter.
- **A loop does not drift.** Pass `k` of a loop of length `L` seconds begins at
  `round(k × L × rate)`, computed from zero each time, never by adding a rounded length.

### 7.4 The dump

`dump::score` writes the list as text, one event a line, stable and diffable: the `insta`
snapshots hold it, `cargo xtask music --dump` prints it, and it is what a reviewer reads when
a performance changes.

```
score rheingold_vorspiel  tune 1  136 bars  length 102  loop 0..102 rest 3/2
tempo   0        3/8 = 60
channel 0 Cb     contrabass  pan -0.20  gain -3.00  voices 2
note    #0       0        +102     ch0  Eb1   27.0000  -21.00 dB   bar 1:1    @14:3
note    #1       3        +99      ch1  Bb1   34.0000  -18.00 dB   bar 5:1    @21:3
ramp    ch4 gain 93       ..99     0.00 → -60.00                   bar 125:1
ignored 3× chord symbol, 12× fingering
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

`Events` is notes and ramps with their times; a note's id is unique within the pattern.

- **Onsets, half-open.** An event is answered by exactly the span its onset falls in. So
  the answers over any cut of a stretch into spans, joined, are the answer over the whole
  stretch, each event once. That is the property the sequencer rests on (it may ask in any
  pieces it likes) and it is tested as stated (§15.3).
- **A compiled score answers by binary search** over its sorted lists: two searches and a
  copy. A looped score maps the asked span into the loop, pass by pass, and gives each pass's
  notes their own ids (`pass × notes + id`); a note's noise seed comes from its id *without*
  the pass, so every pass sounds the same.
- **Generative patterns later** answer the same query from a function and a seed
  (presentation randomness: never core's). Combinators (layer, transpose, crossfade, seeded
  variation) take patterns and are patterns. None is built now; the trait is all that is
  kept for them, and it costs the compiled score nothing.
- The query may allocate. That is why it is asked off the audio thread (§10).

## 9. The synthesiser's part

All in `crates/ascmearc-synth`, under its rules: `libm` only, no allocation once made, the
same bits everywhere.

### 9.1 A patch is a sound with a root

The sound vocabulary (audio §3.1) gains one optional field and one category:

| Field | Type | Meaning |
|---|---|---|
| `root` | a pitch name, `"A4"` (C-1 to G9) | the note this sound is written at. A sound with a `root` can be a patch |
| `category = "music"` | | its bus (§11.2) |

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
  still a closed formula of the time since the note began. `hold`'s range and the limits'
  `length` do not bind a note: the drone of the *Vorspiel* is one note of four minutes.
  A move with no `over` then runs for the note's length; a patch that wants a fixed sweep
  writes `over`.
- **Expressed.** A note takes gain ramps (dB) and pitch ramps (semitones) in samples, added
  to its own. The channel's ramps are applied by the player.

A note voice's tail is its longest layer's `decay` and the 5 ms of audio §4.4; its first and
last samples are zero.

### 9.3 The player

```rust
pub struct Player { /* a fixed pool of NoteVoices, the channels, a queue of commands */ }
impl Player {
    pub fn new(setup: &Setup, rate: u32) -> Result<Player, Error>;   // allocates; never again
    pub fn push(&mut self, command: Command) -> Result<(), Full>;    // in time order
    pub fn render(&mut self, out: &mut [f32]);                       // stereo, interleaved
    pub fn position(&self) -> u64;                                   // samples rendered
}
pub enum Command {
    NoteOn { id: u64, channel: u16, at: u64, length: u64, pitch: f64, gain_db: f64 },
    NoteRamp { id: u64, param: NoteParam, from: u64, to: u64, start: f64, end: f64 },
    ChannelRamp { channel: u16, param: ChanParam, from: u64, to: u64, start: f64, end: f64 },
    NoteOff { id: u64, at: u64 },   // an early end: a piece stopped, a generative note
    Horizon { at: u64 },            // everything before this sample has been sent
    Reset,                          // let go of every note and forget what is waiting
}
```

- **Times are sample numbers** since the stream began. A note starts on its sample whatever
  block it falls in.
- **Control values on a fixed grid.** Ramps and channel gains are computed (in dB, then
  `libm::exp`) at every 32nd sample **counted from the stream's first**, and drawn straight
  between. The grid is the stream's, not the block's, so any cut into blocks gives the same
  samples: the synth's own property (#2302), kept.
- **Pan** is constant-power (audio §6.2); a patch is mono, a channel places it.
- **A patch's level** is set once, in `Player::new`: its root note, one second long, is
  measured as audio §4.6 measures a sound, and the patch is scaled to the reference. So
  patches are balanced before the performance mixes them, and a patch edit does not unmix a
  piece.
- **The pool** is `voices` note voices (`limits.toml`). A note whose channel is at its
  `voices` or whose pool is full makes the quietest oldest note give way over audio's
  `steal_fade`. For a compiled piece that never happens (§9.4); the rule exists for
  generative patterns and is tested on its own.
- `render` allocates nothing, locks nothing, and does a bounded amount of work for each
  sample (tested under `assert_no_alloc`, §15.4).

### 9.4 Limits, and the voice check

```toml
# assets/music/limits.toml: each number required, each under a ceiling in the code
[limits]
voices = 32         # note voices sounding at once (64)
channels = 32       # voices of one score (64)
patch_layers = 2    # layers of a sound used as a patch (4)
notes = 200000      # notes of one unrolled piece (1000000)
bars = 4000         # bars of one unrolled piece (20000)
ring = 4096         # commands the sequencer may have waiting (65536)
a4 = 440.0          # Hz
```

**The loader counts the voices.** For each piece, core computes the most notes that ever
sound at once, each note counted from its onset to its end plus its patch's tail (in exact
seconds from the tempo map, the tail rounded up), in all and for each channel. A piece that
passes `voices`, or a channel that passes its own, **fails the load**: "bar 97, beat 4: 35
notes sound, the limit is 32 (Vn1 holds 6)". So a piece that loads never steals, on any
machine, and thinning the canon to fit is a transcriber's choice made in the score, not an
accident of the mixer.

**Why 32.** The prelude at its fullest has eight horns, the low drone and its fifth, and
wave figures in the strings and the woodwind over them: reduced to one line an instrument
group and counted with release tails, about thirty. The number is data; M4 settles it by
what the reduction needs and M3a by what a block costs (§17).

## 10. The sequencer and the stream

`crates/ascmearc-music`. Two halves of one thing, with a ring between.

### 10.1 The sequencer (the game's thread)

```rust
pub struct Sequencer { /* the pattern, the tempo map, the rate, how far it has asked */ }
impl Sequencer {
    pub fn new(pattern: Box<dyn Pattern + Send>, tempo: TempoMap, rate: u32) -> Sequencer;
    /// Sends everything up to `ahead` samples past `position` that the ring has room for.
    pub fn feed(&mut self, position: u64, ahead: u64, ring: &mut Producer<Command>);
}
```

Each call: find the musical time of `position + ahead` (the tempo map, backwards, exactly);
query the pattern from where the last call stopped to there; turn each event's times into
sample numbers (§7.3) and its fixed-point values into `f64` (an exact conversion); push the
commands in time order; push `Horizon`. If the ring fills, it stops at the last whole
command, remembers where, and sends the `Horizon` for what it did send: nothing is dropped
and nothing is sent twice.

**It asks about a second ahead**, `[music].lookahead` in `mix.toml`, from the client's frame
(`Client::frame`), on both platforms. Not 100 ms, and not on a thread of its own:

- the look-ahead exists to cover the caller's worst pause. The caller is the game's thread,
  whose worst frames (a level made, a save written) are hundreds of milliseconds;
- a short look-ahead buys late decisions, and a compiled score has none. What must act at
  once (a fade, a stop) acts on the stream's gain in the mixer, not through the ring;
- no thread is added to start, stop, and reason about, and the web has none to add.

The `Sequencer` is `Send` and owns nothing of the frame. If music during play ever shows
pauses under long frames, moving `feed` to a thread changes no other line; that is decided by
measurement then.

### 10.2 The source (the audio thread)

```rust
pub struct Source { /* the ring's consumer, the Player, the pause's fade */ }
impl Source { pub fn render(&mut self, out: &mut [f32]); }
```

Each block: move the waiting commands from the ring to the player (bounded by the ring's
size), then render, **never past the horizon**.

### 10.3 An underrun is a pause

If the audio clock comes within `[music].pause_fade` (20 ms) of the horizon, the source
fades its output to zero over that time and then **stops the player's clock**: it renders
silence and the player renders nothing. When the horizon moves on, the player carries on
from the very sample it stopped at, faded back in.

- Nothing is ever played late, skipped, or out of order. The piece stays in time with
  itself; it is only later than the wall clock.
- It is exact, and so testable (§15.4): the samples after a pause are the samples of the
  unpaused rendering from the same position, times the fade.
- It is the same rule on the desktop and on the web, and the same code.

In normal running the horizon is a second ahead and none of this acts.

### 10.4 Loudness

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
lookahead = 1.0     # seconds the sequencer keeps sent
pause_fade = 0.02   # seconds
fade_out = 2.0      # seconds when its place is left
start_delay = 1.0   # seconds of the place before it begins
web_ahead = 1.0     # seconds of chunks the web keeps scheduled (§11.3)
web_chunk = 4096    # frames
web_ms = 4.0        # the page thread's music budget a frame
```

### 10.5 The offline rendering

`ascmearc_music::render(score, patches, rate, blocks) -> Vec<f32>` runs the **real**
sequencer, ring, and source in a loop on one thread, with the block sizes and the feeding
schedule it is given. It is what `cargo xtask music` writes to WAV, what every golden hash
holds, and what the block and feed properties vary (§15.4). There is no second
implementation of playback for tests to disagree with.

## 11. The seam, the mixer, and the web

### 11.1 The seam

Audio §2.4's `Audio` (audio PR 4) gains one field, and the seam one trait:

```rust
// frontend/audio.rs: std only, as all the seam
pub trait Stream: Send + std::fmt::Debug {
    /// The next frames, stereo and interleaved, at the device's rate. Called where the audio
    /// is made: it allocates nothing, locks nothing, and does no I/O.
    fn render(&mut self, out: &mut [f32]);
}
pub enum StreamCommand {
    Start { slot: u8, stream: Box<dyn Stream>, bus: u8, gain: f32, fade: f32 },
    Gain  { slot: u8, gain: f32, over: f32 },    // a straight ramp, in seconds
    Stop  { slot: u8, fade: f32 },               // fade, then the box goes back to be freed
}
pub struct Audio { /* … */ pub streams: Vec<StreamCommand> }
```

**The engine learns "a stream" and nothing else**: not a note, a patch, a score, or the
synth. Audio §2.5 expected phase 2 to put the synth in the engine and send it "sound rows";
this keeps §2.1's better rule (the engine gets no synthesiser) and still runs the voices
where the audio is made, because the thing that crosses is the voices themselves, boxed. The
seam's std-only test holds as it is.

A stream started in a slot that is in use replaces it: the old one fades over the new one's
`fade`. A box that is finished with goes out through the garbage queue (audio §2.3) and is
freed on the host's thread.

### 11.2 What the mixer needs (for audio PR 4, and M3c)

| Need | Why | Who builds it |
|---|---|---|
| The bus count is one constant, and it is 7: the five, `music`, `ambience` | audio §15. Ducking's "the other buses" then covers music with no new rule; `alerts` still comes through | PR 4 writes `BUSES` as a constant; M3c raises it |
| `streams` slots (`mix.toml`, 4): a box, a bus, a gain with a ramp, a state | music now; ambience and a crossfade between two pieces later | M3c |
| A stereo scratch block of fixed size, made when the device opens; a callback's block larger than it is rendered in pieces | a stream fills stereo; nothing may be allocated in the callback | M3c |
| Gains ramp **per sample**, straight, over seconds (not only the 20 ms smoothing of a slider) | a two-second fade-out and, later, an equal-power crossfade | M3c |
| A stream's gain is its own; the bus's gain is the settings'; both smoothed | the Music row moves the bus, the fades move the slot | M3c |
| The pool of 24 buffer voices is untouched; music's 32 are the player's, inside the stream | a burst of effects can never steal a horn, nor the reverse | by construction |
| The limiter's numbers measured again with music under the effects | audio §15: with music always there it acts more | M5, noted in the PR |
| `assert_no_alloc` over a callback with a stream starting, replaced, fading, stopping | audio §8.3's test, grown | M3c |

The mixer needs nothing for long sustains or slow swells: those are inside the stream. That
is the point of the trait.

### 11.3 The web

No code of ours runs on the browser's audio thread (audio §6.6), and that stays true. The
web host plays a stream **from the page's thread, in chunks, a second ahead**:

- each frame, while less than `web_ahead` is scheduled and the frame's `web_ms` is not
  spent, it calls `render` for one `web_chunk`, copies it into a two-channel `AudioBuffer`,
  and starts an `AudioBufferSourceNode` at the chunk's time, through the slot's `GainNode`
  into the music bus;
- **the chunks join to the sample.** Chunk `n` starts at `(first + n × web_chunk) / rate`
  where `first` is a whole number of frames, so each start is a whole frame and the browser
  has nothing to round. The web smoke test proves it (§15.6);
- a fade or a stop is a ramp on the slot's `GainNode`, on the browser's audio thread: it is
  smooth and on time whatever the page is doing;
- a page stalled for more than the second scheduled goes silent between chunks and carries
  on where it was: the pause of §10.3 again, by the same construction.

**Why not a worklet now.** Audio §15 proposed a second wasm module, of the synth alone, in
an `AudioWorklet`. It is the right home if music must survive long frames *during play* or
if the page thread's share proves too dear (§17 estimates 2 to 4 ms a frame at the fullest
bars). It also means a second build target, a message protocol, wasm-bindgen in a worklet
scope, and a different code path from the desktop's. The title needs none of that: the
menu's frames are short and the stream is a second ahead. The `Stream` trait does not close
the door: the worklet would be a third host of the same `Player`.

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
  twelve bars (some twenty seconds), with a slight ritardando; the drone and its fifth go
  last, to nothing, in the final bars;
- `[loop]`: the whole piece, and `rest`, two bars of silence;
- bar 1 is the low E-flat alone, entering from nothing, as the piece is meant to begin.

So the join is silence on both sides: no voice sounds across it and there is no seam to
hide. The piece is heard whole each time, about four and a half minutes a pass. The exact
bars and times are M4's, tuned by ear against the score; the shape is this section's.

A drone held unbroken across the turn was considered and left out: it needs a note that
never ends, or two notes of one pitch crossfaded with their phases agreed, and each is a
special case in the event model for one bar of one piece.

### 12.3 Start, stop, and what stops it

`audio/music.rs` in the client, a small state machine read once a frame:

| When | What |
|---|---|
| a device is open (`AudioOpened`), music is on (§12.4), and the cue's place has held for `start_delay` | the piece's `Sequencer` and `Source` are made for the device's rate, the first second is fed, and `StreamCommand::Start` is sent. The piece begins at bar 1 |
| every frame after | `feed` |
| the place is left (a run begins or is continued) | `Stop` with `fade_out`; the sequencer is dropped |
| the place is entered again (save and quit, a death, back to the menu) | from bar 1, after `start_delay` |
| the Music row reaches 0, or sound is switched off | `Stop` with a short fade: a silent piece costs nothing |
| `AudioClosed`, then `AudioOpened` | from bar 1: the device's rate may have changed |
| the window loses focus with `mute_unfocused` | the host fades the master (audio §2.4); the piece plays on unheard |

- **Settings, Controls, Characters, the new-run screens** are over the menu with no run: the
  music plays through them. It fades when the run starts.
- **The web**: the browser lets audio start only after the player acts (audio §6.6).
  `AudioOpened` arrives with the page's first key or click, and the piece begins then, from
  bar 1. No extra prompt is added.
- **`--no-audio`** (audio PR 6), a capture, a clip, the headless host, and frozen visual
  time: no `AudioOpened` ever arrives, so nothing is made and nothing plays. Pieces are
  still compiled with the content, since a broken file must fail everywhere.
- **Reduced audio** does not touch music: it is about bursts. **Mono** is a switch of the
  sequencer: it sends every pan as 0.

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
| the tempo map, the meters | tempo and time signature messages | Set Tempo and Time Signature meta events |
| time | the file's ticks per quarter note | the same |
| `gm` of the voice | Program Change | Program Change |

**Ticks are exact.** The division is the least common multiple of every time's denominator
in the piece (against a quarter note). If that passes what the format's header can hold, the
export fails and names the note that forced it; it never rounds, because a rounded export is
no oracle.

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
confirmed, so the Clip File writer is held by its own structural test (it parses back with a
reader written from the specification in the test) and by equality of content with the
`.mid`; it becomes the primary oracle when a second implementation exists.

### 13.3 MNX

MNX (W3C, a draft, §19) is a second front end when it settles: `mnx::parse` → the same
**Timeline** (§5.2). Nothing after the Timeline changes, which is why the Timeline holds
nothing of ABC's. Not built now; no piece needs it.

## 14. The maths: integers above, `libm` below

| Crate | Rule | Enforced by |
|---|---|---|
| `ascmearc-score` | **no floating-point arithmetic.** Time is rationals, values are 16.16 fixed point. One function turns a toml number into fixed point (one IEEE multiply and a round: exact everywhere) and is the only place a float is named | `#![deny(clippy::float_arithmetic)]` for the crate, allowed on that one function; a test reads the sources for `f32` and `f64` outside it |
| `ascmearc-synth`, `ascmearc-music` | every transcendental is `libm`'s; no `mul_add`; plain IEEE arithmetic in a fixed order (audio §4.7) | the allowlist below |

**The allowlist** (audio PR 2 sets it up for the synth, #2304; M3a and M3b extend it to the
new code). Two guards, because each catches what the other cannot:

1. **clippy `disallowed-methods`**, in a `clippy.toml` in each of these crates' folders
   (clippy reads the nearest one, so the rest of the workspace keeps using std's maths for
   pictures): `f32` and `f64`'s `sin cos tan asin acos atan atan2 sinh cosh tanh asinh acosh
   atanh exp exp2 exp_m1 ln ln_1p log log2 log10 powf powi cbrt hypot mul_add sin_cos`.
   What stays allowed is what IEEE 754 defines exactly: `+ − × ÷`, `sqrt`, `abs`, `floor`,
   `ceil`, `round`, `trunc`, `min`, `max`, `clamp`, comparisons, casts.
2. **A test that reads the sources**, as the seam's does: every call of `libm::` names a
   function on a short list in the test (`sin cos tan exp exp2 tanh log10 floor ceil` and
   what PR 2 adds), and no line names a disallowed method through a path clippy does not
   see (`f64::sin` as a function value, a macro). A new function joins the list in the PR
   that needs it, where a reviewer sees it.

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
| Sequencer | sample numbers computed by hand and by a second, slow implementation in big integers (§15.4) | every event lands on its exact sample at every rate | |
| Sequencer, source | block, feed, and pause properties (§15.4) | the ring, the look-ahead, and the device's block size cannot change a sample | |
| Player, note voices | definitions measured on the output (§15.4) | a note's pitch, length, level, and ramps are what the command said | timbre: that is the ear's |
| Audio thread | `assert_no_alloc` | the callback allocates and frees nothing, on every path | locks and I/O: those are held by review and by the code having none to call |
| Mixer | limiter and gain properties (§15.4) | no sample passes the ceiling; a quiet signal passes unchanged; a fade is the ramp asked for | |
| End to end | golden hashes of the *Vorspiel*, on macOS, Linux, and wasm (§15.6) | the whole chain is one function with one answer on every platform | that the answer is beautiful |
| The transcription | bars that add up (§5.3), the voice check (§9.4), the `.mid` beside the old score, the owner's and the integrator's ears on the WAV | the notes are Wagner's | |
| Everything | two independent reviewers, one on another model (§16) | what a test's author did not think to test | |

### 15.2 The parser: a corpus and abcjs

**The corpus**, `crates/ascmearc-score/corpus/`:

- `standard/`: one small file for each rule of the standard that changes what sounds, named
  by its section (`4.13-tuplet-defaults.abc`, `4.10-variant-ending-list.abc`), holding the
  standard's own example where it gives one and a minimal one of ours where it does not,
  with the sentence it tests in a comment. The standard's four sample tunes (§13 of it) are
  added whole if their terms allow, which M1 checks and records.
- `refused/`: one file for each "refused" row of §4.2 and §4.4 and each outdated form of
  §10, with the error it must give (text, line, column).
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

- **By hand.** About thirty fixtures of a few bars, each with its full expected event list
  typed into the test as fractions: every length form, each tuplet default, ties across bars
  and repeats, each ending form, parts, overlays, each gate, a hairpin between marks and
  open-ended, a fermata's tempo entries, a grace of each kind, each ornament, a lane, a
  tempo ramp's steps, the loop with its rest.
- **Properties** (`proptest`, over generated ASTs and performances, so they are valid by
  construction, and over generated text):

  | Property | Proves |
  |---|---|
  | every `NoteOn` of the wire view has exactly one `NoteOff`, later, with its id | no stuck note, no orphan |
  | no event is before 0 or after the piece's length; every length is above zero | nothing falls off either end |
  | in every bar, every voice's written lengths sum to the bar's meter (§5.3's exceptions aside) | the expander loses and invents no time |
  | the lists are sorted and ids are dense | the binary search is sound |
  | the queries over any cut of [0, length) into spans, joined, equal the list | the pattern interface (§8) |
  | a looped pattern's pass `k` is pass 0 shifted by `k` loop lengths | the loop's time mapping |
  | every ramp lies inside its note; every lane inside the piece | no control with nothing to control |
  | compile(print(ast)) = compile(ast), with a printer of the AST | the parser and the printer agree, so spans and syntax round-trip |
  | transposing every note of the input by `n` moves every event's pitch by `n` and changes nothing else | key and accidental logic has no hidden state |
  | doubling `L:` and halving every length changes nothing | length arithmetic |
- **The `.mid` round trip.** Our export, read by an independent Standard MIDI File reader
  (the `midly` crate as a dev-dependency if `cargo deny` accepts its licence; otherwise the
  Node script's reader), gives back exactly the event list's onsets, lengths, pitches, and
  tempo map.
- **abcjs's MIDI.** For the corpus cases with no performance-layer marks, abcjs's MIDI file
  through the same reader equals ours through it, note for note.
- **Snapshots** (`insta`) of `dump::timeline` and `dump::score` for the corpus and for the
  *Vorspiel*, on top of all that: a change to the compiler shows as a diff a reviewer reads.

### 15.4 The sequencer, the player, the mixer

| Test | How | Proves |
|---|---|---|
| **Sample-exact placement** | fixtures with tempo changes, tuplets, and a ramp, at 44 100, 48 000, and 96 000 Hz: each note's first non-zero sample is at the index computed **by hand** in the test, and, over generated scores, at the index a second implementation gives (plain big-integer fractions, no tempo-map code shared) | §7.3 is what the code does |
| **Rates agree** | the same piece at three rates: every onset is within half a sample-period of the same second | no rate has its own tempo |
| **Blocks do not matter** | `render` (§10.5) with generated block sizes from 1 to 4096 frames: the same bits as one block | the grid of §9.3; the callback's size is not an input |
| **Feeding does not matter** | generated feed schedules (how often, how far ahead, a ring of any size from 8 up): the same bits, whenever no pause was forced | the look-ahead and the ring carry events and nothing else |
| **Underrun** | the feeder is stopped mid-piece and started later: the output is the unpaused rendering up to the fade, falls to exact zero over `pause_fade` with no step larger than the fade allows, stays zero, and then is the unpaused rendering from the pause's sample, faded in. Bit for bit | §10.3 |
| **A full ring** | a ring too small for a dense bar: nothing dropped, nothing doubled, the same bits or a pause | back-pressure |
| **The loop joins** | a looped fixture whose loop is a whole number of samples: passes 2 and 3 are equal bit for bit, and the first sample of pass `k` is at `round(k × L × rate)`; for one that is not whole, each pass starts at that index too | no drift, no gap, no overlap |
| **No allocation** | `Player::render` and `Source::render` under `assert_no_alloc`, over a script that takes every path: notes starting and ending inside a block, a voice giving way, every ramp, a pause, a reset | the audio thread's first rule |
| **A note is what was asked** | a sine patch: its pitch by a tuned filter bank is `440 × 2^((p − 69) / 12)` within a hundredth of a semitone for every key; its length to the sample; a gain ramp's level at its ends within 0.1 dB; first and last samples zero | §9.2 |
| **The voice check** | generated pieces: the loader's count equals the peak the player actually reaches, and a piece that passes never steals | §9.4's promise |
| **The mixer** | properties over generated input with a stream in it: no output sample passes the limiter's ceiling; a sum under the ceiling comes out bit for bit, delayed; a stream's fade is the ramp asked for, sample by sample; a replaced stream's box comes back through the garbage queue | §11.2; audio §6.4 |
| **Finite** | every sample of every test above is finite | no path to a NaN (audio §4.8) |

### 15.5 Fuzzing

- **In CI**: `proptest` over **bytes** (arbitrary, and corpus files with mutations) and over
  **generated ABC** (a grammar that covers every construct of §4.2). For every input,
  `parse` and `compile` return; an error's line and column are inside the input; an accepted
  input satisfies §15.3's properties; and the work is bounded (§5.4's limits are reached
  before a second passes).
- **By hand, longer**: a `cargo fuzz` target for `parse` and for `compile`, seeded with the
  corpus, run by `cargo xtask fuzz abc --minutes N`. It needs a nightly toolchain, so it is
  a dev command and not a CI job; each pipeline PR that touches the score crate runs it for
  ten minutes and says so. A crash becomes a file in `corpus/ours/` with its fix.
- The performance file's loader and the two MIDI writers get the same treatment with
  generated scores: every accepted piece exports, and every export reads back.

### 15.6 End to end

- **The golden.** `cargo xtask music --check` renders the *Vorspiel* whole, one pass and the
  turn into the second, at 44 100 and at 48 000 Hz, and compares a hash of the samples' bits
  with the one in the repository; with it an `insta` snapshot of what the numbers say
  (length, integrated loudness, peak, the loudness of each ten seconds), so a changed hash
  comes with a readable reason. It is a release build and takes some tens of seconds, so it
  runs in CI's second Linux job, beside `sfx --check`.
- **Three platforms.** The hash is compared on macOS (the developer's check), on Linux (CI),
  and in the browser: `cargo xtask web-smoke` has the page render the first thirty seconds
  with the same `render` and log the hash, which the script compares with the golden's.
  §14 is why they agree; this is the test that they do.
- **The web's chunks.** The same smoke test plays twenty chunks through an
  `OfflineAudioContext`, scheduled as §11.3 schedules them, and compares the context's
  rendered samples with the stream's own: equal, so the joins are exact in a real browser.
- **Updated deliberately**, as the picture goldens are: a PR that moves the hash says what
  changed and why, and posts the WAV.
- **By ear.** `cargo xtask music` writes the WAV and joins it to the sound board of audio
  §8.4; the PR links it as audio §8.5 says. No test hears whether it is music.

### 15.7 What is not proven

Named, so that nobody reads the table above as more than it is: that the old edition was
read rightly where it is hard to read (two readers and the `.mid` beside the score); that
the patches sound like an orchestra (they are meant to sound like ours); browsers other
than Chromium (tried by hand in M6, as audio PR 9 does); and the audio thread's freedom from
locks and I/O, which no tool here measures and which rests on the code under it having none.

## 16. The plan, in small PRs

The epic's five steps (#2304), each cut to PRs with one check apiece. Audio's PRs are
`docs/design/audio.md` §10's, by number.

**What audio must land first, and one change to its plan.** Audio PR 3 is two things: core's
loader for `assets/data/sounds/`, and the twelve tuned sounds the owner listens to. Music
needs the first and not the second. So **PR 3 is cut in two: 3a, the loader, limits, and mix
file; 3b, the twelve**. 3a is on the path below; 3b is not.

| PR | What | Needs | How it is verified |
|---|---|---|---|
| **M1** | **The ABC parser.** `crates/ascmearc-score` with `abc/`: lexer, parser, AST with spans, every construct of the standard, §10's forms recognised and refused, errors with line and column, recovery at bar lines. `corpus/standard/` and `corpus/refused/` begun. Used by nothing | nothing | the corpus's syntax cases; the printer round trip; byte and grammar fuzzing in CI, `cargo fuzz` ten minutes; the float lint and its test |
| **M2a** | **Expand.** AST → Timeline (§5); `time.rs`; `dump::timeline`; bars that add up; the bounds. `tools/abc-oracle/`, `cargo xtask abc-oracle`, the committed abcjs expectations, `differences.toml` | M1 | the hand-written expectations; the abcjs differential; §15.3's properties that speak of the Timeline; snapshots. The *Vorspiel*'s ABC, as far as it is transcribed, must compile to a Timeline |
| **M2b** | **Perform.** The performance file's types and validation; `defaults.toml`'s meaning; Timeline → Score; the tempo map; the pattern query; `dump::score`; the loop | M2a | the thirty hand fixtures; all of §15.3's properties; each validation error by a fixture that names its line |
| **M2c** | **Export.** `midi/`: the `.mid` writer and the Clip File writer, written from the specifications with the sections named; `cargo xtask music --midi --dump` | M2b | the `.mid` round trip through an independent reader; abcjs's MIDI against ours; the Clip File read back; exports fuzzed |
| **M3a** | **Notes and the player.** `ascmearc-synth`: `root`, `note.rs`, `player.rs`, the control grid, the patch level; the allowlist extended | audio 2 | §15.4's "a note is what was asked", blocks, no allocation, finite; the stealing rule; golden hashes of single notes |
| **M3b** | **The clockwork.** `crates/ascmearc-music`: `Sequencer`, `Source`, the pause, `render`; `rtrb`; `cargo xtask music` to WAV | M2b, M3a | sample-exact placement at three rates; feed, ring, underrun, and loop tests; golden hashes of short fixtures at three rates; `cargo xtask licenses`, `cargo deny` |
| **M3c** | **Streams in the mixer.** The seam's `Stream` and `StreamCommand`; stream slots, seven buses, per-sample ramps in `audio/mix.rs` | audio 4 | the mixer's properties with a stream; `assert_no_alloc`; the seam's std-only test |
| **M4** | **The *Vorspiel*.** `assets/music/`: the transcription finished, its performance, `defaults.toml`, `limits.toml`; the patches in `assets/data/sounds/music.toml`; core's `content/music.rs` with the cross-checks and the voice check; the golden hash; `cargo xtask music --check` in CI | audio 3a, M2c, M3b | provenance fields; bars add up; the voice check; the `.mid` beside the old score, by two readers; **the WAV on the PR, heard by the integrator**; the loudness check; `docs/dev/music.md` begins |
| **M5** | **The title.** `audio/music.rs` in the client; `cues.toml`; start, feed, fade, stop; the Music row in English and Finnish; `[music]` in `mix.toml`; the limiter measured again | audio 5, audio 6 (the client's audio start-up, `[audio]`, the rows, `--no-audio`), M3c, M4 | a test drives the client through title → run → title with a fake device and reads the stream commands; the settings snapshots; `cargo xtask lang --check --strict fi`; `bench-frames` before and after; **heard on macOS from a cold start with no key pressed**, noted in the PR. The goal is met here |
| **M6** | **The web.** Chunk scheduling in `audio/web.rs`; the web smoke test's hash and `OfflineAudioContext` checks | audio 9, M5 | §15.6's two web checks; the page thread's cost measured at the fullest bars; the wasm's size before and after; Safari and Firefox by hand |
| later | MNX; the `!D.C.!` family; generative patterns and combinators; ambience; drums; places during a run; a worklet | | each with the piece that needs it |

**The critical path**, with what can run side by side:

```
audio:  1 ──▶ 2 ──┬─▶ 3a ───────────────────────┐
                  ├─▶ 4 ──▶ 5 ──▶ 6 ─────────────┼──▶ M5 ──▶ (audio 9) ──▶ M6
                  └─▶ M3a ──┐          M3c ◀─ 4  │
music:  M1 ──▶ M2a ──▶ M2b ─┴▶ M3b ──────────────┴▶ M4 ─▶ M5
                         └──▶ M2c ───────────────────┘
```

M1, M2a, and M2b need nothing of audio and start now, beside audio 1 and 2. The
transcription is written beside them and is M2a's largest test before it is M4's content.

**Review.** Each pipeline PR (M1 to M6, and audio 2, 4, and 5 for the parts music stands on)
gets **two independent reviewers before it merges: one on Opus and one on Fable**. Each is
given the PR's code and this document, never the author's summary or the other's review, and
each posts its own Review on the PR. Findings are fixed or answered there. A finding the
tests should have caught adds the test. The integrator merges after both, and reads the
squash's file list against `main` first, as for every merge.

`docs/dev/music.md` (new, from M4), `docs/dev/audio.md`, `client.md`, `settings.md`,
`content.md`, `mods.md`, `cli.md` (`cargo xtask music`, `abc-oracle`, `fuzz`), and
`merging.md`'s crate list are written in the PRs that change what they describe; `spec/`
gains its bullet and the wiki's settings page its row with M5. `xtask/src/docs_check.rs`'s
crate list gains the new crates with them.

## 17. Costs and risks

Estimates; the PR named measures each.

**Code.** The score crate about 4000 lines (the parser 1500, expand 1000, perform 800, the
rest 700) and at least as much in tests and corpus; the synth's notes and player 700; the
music crate 500; the mixer's streams 250; core's loader 300; the client 300; xtask 500; the
Node script 150.

**Dependencies.** `rtrb` (audio brings it too). Dev only: `midly`, if its licence passes
`cargo deny`; abcjs through npm, pinned, outside the Rust build and outside every shipped
artifact. Nothing is added to the game for MIDI, for ABC, or for rationals.

**Compile time at load** (M2b measures). A piece is some tens of thousands of notes: parsing
and compiling it should take a few milliseconds in a release build. Core's tests load the
content often; if a debug build's compile of the *Vorspiel* shows in the test suite's time,
the loader compiles a piece when it is first asked for and only checks the files' pairing at
load in test builds. Decided by the measurement.

**The audio thread** (M3a measures). A layer is some tens of nanoseconds a sample (audio
§11), so 32 two-layer voices at 48 kHz are near 90 ms of work a second: under a tenth of one
core, and about half a millisecond of a 256-frame block's 5.3. If the measurement is twice
that, it is still far inside the block; if it is ten times, the voice limit comes down and
the reduction thins.

**The page's thread** (M6 measures). The same work on the main thread is 2 to 4 ms a frame
at the fullest bars, less in the long quiet opening. On the title that is affordable.
During play it may not be: that is the measurement that would bring the worklet.

**Memory.** The compiled piece is a few megabytes; the stream holds no audio.

**Risks.**

| Risk | What is done about it |
|---|---|
| The standard is larger than it looks, and M1 grows | "refused" lets M1 land with the whole syntax and M2a with what sounds; the *Vorspiel* needs a small part (voices, ties, tuplets, dynamics, hairpins, no repeats), and that part is first |
| abcjs does not run headless | a DOM shim in the script; the committed expectations keep CI free of Node either way |
| abcjs and the standard disagree more than expected | `differences.toml` is the place; each line is a decision a reviewer sees. Many lines would say the corpus is doing its job |
| Our patches make the prelude sound thin or harsh | M4 is where it is heard, before any game code; patches are data, and the performance mixes them. NES and SNES character is the brief (audio §13, question 9), not an orchestra |
| The transcription has wrong notes | bars that add up, two readers against the old edition with the `.mid`, and it is text: a fix is a one-line diff |
| A browser rounds a chunk's start | starts are whole frames by construction; the offline-context test fails if a browser disagrees, and the worklet is then the answer |
| Long frames on the desktop pause the music during play | not on the title. The sequencer moves to a thread without touching the player (§10.1) |
| A bit-exact hash differs on some target | as audio §11: then the claim is wrong there and the PR says so; the fallback is the hash on the tested targets and the snapshot's numbers within a tolerance elsewhere |
| The Clip File cannot be checked by anyone else's tool | the `.mid` carries the oracle's weight today (§13.2) |
| Music is tiring on the title | it has its own row, at 0 it stops, and the piece spends most of its length quiet |

## 18. Departures, and what is left out

**From #2303's direction and the brief for this document.** Each keeps the intent.

| The direction | This design | Why |
|---|---|---|
| events `NoteOn`, `NoteOff`, `NoteRamp`, `ChannelRamp`, `Tempo`, `Loop` | notes stored **whole**; those six are the wire view (§7.1). Tempo and the loop are records of the score, not events in the list | invariants by construction, a voice that knows its length, and a voice limit checked at load |
| a look-ahead of about 100 ms from a non-audio thread | about 1 s, from the game's thread, in data (§10.1) | the look-ahead must cover its caller's worst pause; nothing here is decided late; one mechanism for desktop and web. A thread remains a one-line move |
| (underruns were not specified) | an underrun is an exact, faded pause (§10.3) | the only behaviour that never plays a wrong or late note, and it can be tested to the bit |
| time as exact fractions, a tempo map | and the tempo map is **piecewise constant**, ramps compiled to steps (§7.3) | it keeps sample numbers in integer arithmetic; a true ramp needs a logarithm |
| "parse ABC 2.1 completely" | completely and **strictly**: a file is 2.1 by its first line, and §10's outdated forms are refused (§4.1) | the standard's own rule for a 2.1 file; a loose reader guesses |
| "anything not yet played refused" | and chord symbols are **ignored**, not refused (§4.2) | the standard defines no playback for them; they add no note of the score |
| MIDI 2.0 Clip File export as the oracle, `.mid` as fallback | both written; the `.mid` is the checked oracle **today** (§13.2) | no second implementation that reads Clip Files could be confirmed |
| the epic's M1 to M5 | the same five, cut into M1, M2a–c, M3a–c, M4, M5, and M6 for the web | one check a PR |
| audio PRs 2, 4, 5, part of 6, 9 | and **3a**, the loader half of PR 3 (§16) | patches are sounds, and core must load them |

**From audio §15's sketch** (which called itself a sketch):

| The sketch | This design | Why |
|---|---|---|
| a tracker-like toml: patterns, an order list, rows | ABC and a performance file | #2303: the owner's direction; a score is transcribed from a score |
| `assets/data/music/` | `assets/music/` | §3.2 |
| phase 2 puts the synth in the engine; the seam carries sound rows | the seam carries a boxed `Stream`; the engine has no synth (§11.1) | audio §2.1's own rule, kept |
| the web: an `AudioWorklet` with a module of the synth alone | scheduled chunks from the page's thread; the worklet later if measured (§11.3) | the title does not need it, and it is a second build and a second path |
| a track changes on a pattern boundary or by crossfade | one piece, one place, a fade out; transitions come with a second place | nothing to change between yet. The slots and ramps for a crossfade are there (§11.2) |
| a track's loudness measured over its loop, under the effects | kept (§10.4) | |
| a note plays a patch transposed with its hold stretched | kept, and made exact (§9.2) | |

**Left out, on purpose**: a second notation, a tracker view, live tempo control, MIDI input,
MIDI files as a source (never: #2303), recorded audio (never: audio §12), reverb (audio §14's
echo is the place), tunings other than equal temperament, lyrics sung, and any music that
reads the world instead of the perception snapshot.

## 19. References

| What | Where | Used for |
|---|---|---|
| The ABC music standard 2.1 (Chris Walshaw, December 2011) | https://abcnotation.com/wiki/abc:standard:v2.1 | §4, §5, §6.2: read in full for this document; section numbers and quoted rules are its. Its §4.6, §4.18, §7, and §11 are marked volatile by the standard itself |
| abcjs (Paul Rosen, Gregory Dyke; MIT) | https://github.com/paulrosen/abcjs, https://docs.abcjs.net/ | §15.2: the differential oracle. Its playback sequence gives each note's start and end in whole notes; `synth.getMidiFile` gives a MIDI file. Headless use is checked in M2a |
| Universal MIDI Packet (UMP) Format and MIDI 2.0 Protocol, M2-104-UM, v1.1.2 (MIDI Association, June 2023) | https://midi.org/universal-midi-packet-ump-and-midi-2-0-protocol-specification/ | §7.1's note model, §13.1's messages. The PDF is behind the Association's free sign-in and was not re-read for this document: the fields in §13.1 are from memory of it and are verified, with section numbers, by M2c |
| MIDI Clip File Specification, M2-116-U, v1.0 (MIDI Association, June 2023) | https://midi.org/midi-clip-file-specification-smf-midi-2-0/ | §13.1: the same caveat, the same PR |
| Standard MIDI Files 1.0 (MIDI Association) | the Association's specifications page, https://midi.org/specs | §13.1's `.mid` |
| MNX (W3C Music Notation Community Group, draft) | https://w3c.github.io/mnx/ | §13.3 |
| ITU-R BS.1770 (loudness) | as audio §4.6 | §10.4 |
| "A Tale of Two Clocks" (Chris Wilson, 2013), the look-ahead scheduler | https://web.dev/articles/audio-scheduling | §10: the pattern, with a deeper look-ahead and a pause in place of its drift handling |
| TidalCycles and Strudel: patterns as functions of time | https://tidalcycles.org/, https://strudel.cc/ | §8's query |
| `docs/design/audio.md` | this repository | the synthesiser, the mixer, the seam, the settings, the plan this interleaves with |
| #2303, #2304, #2297 | the issue tracker | the owner's direction, the epic, the research |
