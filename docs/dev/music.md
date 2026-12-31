# Music

The design is `docs/design/music.md`. The crates document themselves: `ascmearc-score` (ABC 2.1
to a syntax tree, a Timeline, a Score, the tempo map, and MIDI export), `ascmearc-music` (a
Score packed, timed for a rate, and walked into the player), and `ascmearc-synth` (the player);
`cargo doc -p <crate> --features serde --open`. This file keeps the rules the game holds them
to, the decisions where the standard or the design leaves room, and the game's side.

"§" with no other name is a section of *The abc music standard 2.1*
(https://abcnotation.com/wiki/abc:standard:v2.1); "design §" is the design's.

## Rules

- **Public domain only, our own transcription; never a grabbed MIDI file** (owner, 2026-12-01,
  #2303): only original compositions and public-domain works, transcribed by us from an old
  printed score, never from a modern edition, a MIDI or MusicXML file, or anyone else's
  transcription, not even to check a note. Each score records its source in its `C:`, `S:`, and
  `Z:` fields, and `cargo xtask music --check` refuses a built-in piece without them
  (`assets/music/README.md` "The rule", with its one exception).
- **The crates' public docs cite only the ABC standard and the MIDI specifications** (#2448,
  #2449): never the design, an issue, or the game's paths. The engine seam's side of music is
  `ascmearc_sfx::music` (`docs/dev/audio.md`).
- **Nothing audio on the game's thread**: the client sends stream commands and holds nothing
  that sounds ("The title's music").
- **Presentation only**: no rule reads a piece, and music is not in the content fingerprint.
- **The same bits everywhere**: the score crate does no floating-point arithmetic, and every
  stage after it holds to the synthesiser's float rule; a time is never rounded but once, to a
  sample.

## The loose reading

A file whose first line is `%abc-2.1` (or a later `I:abc-version` of 2.1) is read strictly; one
with no version line, `%abc` alone, or a version of 2.0 or less is read **loosely**, which the
standard leaves to each reader: it is there so the old tunes, and the ones folk-tune sites serve
without a version line, still play. The owner chose to read such files (#2433, 2026-12-02). A
version after 2.1 is an error: nothing tells what it means. `I:abc-version` in a tune's body may
not change the reading.

Each relaxation is a **warning** where the error was, and the music is read as it says:

| Strict | Loose |
|---|---|
| a bar that does not add up to its meter is an error | it plays as written; one warning per written bar |
| a tie that cannot be joined is an error | the tie is left out, both notes keep their lengths |
| an unclosed `!` is an error | a `!` no second `!` closes before a space, bar line, or line end is a line-break (§12.2) |
| `+trill+` without `I:decoration +` is an error | `+name+` of a §4.14 name is that decoration |
| `T:` must follow `X:` directly | another field there is read |

**Nothing else is relaxed**: what would change the sound and is not played (`!D.C.!` and its
family, `%%MIDI` but `voice` and `chordprog`, `I:abc-include`), the expander's refusals, the
obsolete `+CEG+` chord, the backslash continuing a field, and the grammar. The game's pieces are
all strict. The printer writes `%abc` as the first line of a loose file, so it reads the same
again.

## Decisions where the standard leaves room

Each is held by a corpus case or a test of the parser.

| Question | Decision |
|---|---|
| §4.20's order before a note (graces, chord symbols, annotations, decorations) | **not** enforced: the standard's own text breaks it and no order changes what a mark attaches to. The order inside a note (accidental, letter, octave, length, tie) is the grammar; a tie apart from its note is an error |
| A body line starting with a letter and a colon | a field, but for the letters §3 keeps out of the body (`A-G`, `X-Z`, `a-g`, `x-z`), which are music. `X:` with a number is an error that says a tune ends with an empty line |
| Inline `[T:...]` | read: the standard's own English.abc writes it |
| Where a file header may stand | directly under the version line. A block of fields further down is the deprecated defaults (§10.5.2), read with a warning; so is a block of directives alone, unless it is only typeset text, which is free text |
| A field in free text | an error; a directive there that would change how tunes read or sound is an error |
| Two tunes with one `X:` number | an error |
| A `%` inside quotes | starts a comment, as everywhere; `\%` is a percent sign |
| Text strings (§8.2) | kept as written, not decoded: no stage plays text. A backslash takes the next character with it |
| Macros (§9) | applied to a line of music before it is parsed; the newest definition wins; a replacement is not searched again; quoted strings, decorations, and inline fields are not searched. A target matches whole tokens; a transposing target's `n` takes the note's octave marks. At most 256 macros, a line at most 65 536 characters |
| `U:` letters | resolved by the parser; a mark keeps the letter it was written with |
| A bar line's shape (§4.8) | any run of `\|`, `:`, `]`, and a `[` before a `\|`; a lone `:` is an error |
| Grace notes | notes, chords, broken rhythm, and spaces; nothing else |
| A key (§3.1.14) | a first word that is not a tonic, `none`, `HP`, `Hp`, a clef, or a property is an error (`K:g` is a typo, never "no key"); any other bare word after it is an error, so an unnamed clef is written `clef=name`. A mode may stand against the tonic (`K:F#Mix`); anything else is set off by white-space |
| Tuplets | `(p` alone is `(2` to `(9`; with `q` written, any `p` from 2 |
| White-space at a backslash | kept where the joined lines meet, as the beam break it is |
| A tempo's beat | a fraction; `Q:1=120` is an error that says `1/1` |
| A formatting directive's value | checked against its kind; `%%begintext` needs its `%%endtext` |
| Nesting | a header `P:` nests at most 16 parentheses; a note has at most 16 `/`; numbers are 32-bit |

## The corpus

`crates/ascmearc-score/corpus/` holds `standard/` (the standard's example of each rule, with the
sentence it tests), `deprecated/`, `loose/`, and `refused/`, each case with its expected tree,
notes, warnings, or errors, and abcjs's notes.

- **Every expectation is typed by hand from the standard's text**, never pasted from the
  output: that makes it an oracle, not a snapshot. To add a case, write the `.abc` with its
  sentence, write the expectation, then run the test; where they differ, read the standard
  again before touching either. Messages are compared whole, so a reworded message moves its
  cases in the same PR.
- **The standard's text is not ours** (CC BY-NC-SA 3.0): the cases quote only the lines that
  carry a rule, the code cites the standard by section in its own words, and the corpus is left
  out of the crate's package.

## The expander

Keys and accidentals are read in the written order: a key signature is in force where it is
written, an accidental to its bar's end, so a `K:` in a first ending does not reach back to the
repeat's start on the next pass, as a printed key change does not. Ties are joined on the
played order.

### Decisions where the standard leaves room

Each is held by a corpus case or a test of the expander.

| Question | Decision |
|---|---|
| Which tune plays | the one named by its `X:`; with none named, the file's only tune |
| Music before any `V:` | the header's first voice, else a voice `1`; a declared voice with no music is left out |
| Fields in the body | `K:`, `L:`, `M:` are the voice's; `Q:` and `P:` hold for every voice. `M:` and `P:` stand at a bar line. A body `M:` does not change the default `L:` |
| A `K:` with no key | keeps the key; `transpose=`, `octave=`, and a clef's `+8`/`-8` add, each until written again |
| Accidentals in an overlay | each layer its own; a bar line clears all. A grace's accidental reaches no other note |
| A pitch | sounding, MIDI 0 to 127; outside is an error |
| Decorations | on the next note, chord, or rest, but a hairpin's end, which stands after its last note. Before a bar line a dynamic or hairpin end goes on, a fermata is refused, any other ignored. On a rest only a dynamic, a hairpin's end, and a fermata are kept |
| Broken rhythm | between items of one length; a note in two, or across a bar line, is refused |
| Tuplets | count notes, chords, rests, not graces; may cross a bar line; must be complete |
| Bar rests | `Z4` stands alone in its bar and is four bars; refused in free meter |
| An overlay (§7.4) | `&` goes back to the `n`th bar line before; it must fill its bars exactly. A repeat sign inside is refused |
| A short bar | a pickup, or where a repeat sign, section line, or jump cuts a bar whose halves make one in the played order; the last may be the first's other half |
| Bar numbers | the written bars from 1, a pickup 0; the bar map is the first voice's |
| Endings | run to the next ending, a section line, a `\|:`, or the end of the repeat. A section plays as many passes as its highest ending names (`\|: C \|1 D :\|2 E :\|3 F \|]` plays C D C E C F, as abcjs does); an ending under no repeat is chosen by its part's playing. An ending no pass reaches is refused; a `\|:` with no music after it is ignored |
| Ties | a chord's tie is on every note; a tie reaches the same sounding pitch in the next item, across a bar line also the same letter written without an accidental |
| Tempo | a later `Q:` at the same place replaces the earlier; two voices with different tempos at one time are refused; a `Q:` of text alone sets none |
| Parts | a mark holds for every voice, which must have a bar line there; with a header `P:` the music before the first mark plays once, then the order |
| A chord note longer than its chord | sounds its own length, and may ring past the piece's end |

### The abcjs oracle

`tools/abc-oracle/` runs abcjs (MIT, a dev tool, never shipped, pinned exactly) over the corpus
and the game's pieces; `cargo xtask abc-oracle` writes each file's notes and MIDI as
`.abcjs.json`, committed so the Rust tests need no Node (`--check` fails on a stale one, a
non-blocking CI job). Our notes are compared with abcjs's, voice by voice, and may differ only
where `corpus/differences.toml` (or, for the game's pieces, `tests/music/abcjs/differences.toml`)
lists the case with what differs, which of the two the standard supports, and why; a listed case
that stops differing fails too. `refused/` is not compared: abcjs plays what it can of any file.

## The performance

A Timeline and its performance file make a Score. The format of the file is the score crate's
`perform::file` rustdoc; the game's starting numbers are `assets/music/defaults.toml`, tuned freely.

### The album

The pieces are mastered as one record (owner, 2026-12-25), heard under the game's effects and often
on small speakers. `cargo xtask music --check` holds each to these, at its lowest tier, over a pass,
the rest, and 5 s of the next; the quiet stretch is what a listener takes for silence.

| Target | A piece | Why |
|---|---|---|
| Loudness, integrated | −22 LUFS ± 1.5; a performer's in the world −24 ± 1.5 | 4 LU under the effects' reference, between what Sony asks of a whole game at home (−24) and on a handheld (−18) |
| Quiet | under −32 LUFS (short-term) for 8 s at a stretch at most, the rest at the turn counted | 10 LU under the piece, 14 under an effect: about the least a laptop in a lived-in room gives |
| Range (EBU Tech 3342) | 15 LU at most | a concert recording has 20 and more; a climax still stands 14 LU over a hush |
| Peak | −2 dBFS at most | the mixer's limiter holds −1 and never meets the music alone |

**The ways to them, in this order**: the piece's trim; the marks' map (a piece may restate
`[dynamics]`); a `[[lane]]` on `"all"` over a hushed passage, which leaves its balance alone; a lane on
the tune where a softer map let the accompaniment up to it, measured on the parts rendered alone.
Never a compressor: it costs on every frame and pumps. Climaxes stay, hushes come up. Tone, room and
width are one because the patches, the seats and the hall are.

### Decisions the design leaves open

| Question | Answer |
|---|---|
| Positions | a pass follows the bar (`"12@2:3"`); `+` adds a share of a beat. Where one time is meant (a ramp's ends, the loop), a bar played more than once names its pass; a lane point or expression there is on every pass |
| Two lane points at one position | a step |
| A note's gate | the shortest of its articulations; else `[gate].slur` under a slur that goes on; else an expression's; else its voice's; else `[gate].default` |
| A breath | cuts `[gate].breath` from each note ending where the marked item starts, unless the gate cut more; a cut that leaves nothing is refused |
| A hairpin | from its first item's onset to its last's end; its target the voice's next dynamic up to its end, else `[dynamics].hairpin`, as for one whose next note has a dynamic that lies the other way (a crescendo, then a sudden `p`). With no dynamic to reach it is its phrase's own: after the voice's next rest longer than a quarter the last dynamic holds again, unless a hairpin the other way begins there, and it goes past neither the loudest mark nor the softest; one the other way right after it ends where it began. In a row without a rest or a dynamic they add up: 12 dB from the last one warns. A note that starts under it takes the level at its onset; only a note **held across** it gets a gain ramp. Hairpins of a voice may not overlap |
| Words | of two `w:` lines under one line of music the last is sung, the others are printed |
| A dynamic | the voice's from its onset; `sfz` and an accent on their note only |
| An expression | holds to the voice's next dynamic or expression. Its gain is laid on the finished sound: a network is told the score's marks, hairpins, and accents alone (the score owns loudness) |
| A fermata | on a note its own length, on a rest the rest's, on a chord its first note's |
| A grace | its written length times `[grace].length` (or `acciaccatura`), its whole length, at the voice's level, with no accent. It takes its time from the note before per design §6.2, never leaving it without length (`[grace].most` below 1); before a rest or inside a tied note it is refused |
| Notes past the limit | `Limits::notes` counts the notes **performed**, graces and ornament steps included |
| An ornament's neighbours | the scale degrees below and above in the key and the bar's accidentals, transposed with the note |
| Which ornament | `T` trill; `M` main, lower, main; `P` main, upper, main; `!turn!` upper, main, lower, main; `!invertedturn!` and `!turnx!` the inverse (a stroke through a turn inverts it); `~` roll. Two on one note are refused |
| An ornament's length and gain | it fills the note's **sounding** length (a staccato trill is short); each step at the voice's level at its onset; an accent on the first step only |
| An extended trill | every note from `!trill(!` to `!trill)!` trills; on a rest it is refused |
| An arpeggio | the notes enter `spread` apart, lowest first, each ending where it would; shortened so the highest enters before the shortest ends |
| A slide | a pitch ramp from `[ornament].slide.from` to 0 on the first step |
| Note order | by onset, channel, pitch, then place written and length; the id is the index |
| Where a refusal is placed | in the file and line that caused it |
| Ranges | every number has one, in the format's rustdoc; a gate is exact (`"23/25"`, never `0.92`), since it reaches time. Nothing is clamped |

## The player

### Decisions the design leaves open

| What | As built |
|---|---|
| A note's envelope | the rise, held until the note's end, then the fall from where it reached |
| A move with no `over` | runs for the note's length |
| Transposition | a pitched layer's pitch by `2^((pitch − root + ramp) / 12)`; noise and filters are not moved |
| A ramp record | one line per param over the note's life or the pass: before the first its `start`, between two the last begun, after the last its `end` |
| A ramp's units | gain in dB and pitch in semitones, added; pan −1 to 1; worked at each grid point and drawn straight between |
| The pan | constant power; −1 and 1 are exact silence in the other ear. A two-lane note is placed as a balance; Mono hears its mid |
| When a note is let in | on its own sample, so who sounds and who gives way do not depend on where blocks are cut |
| Stealing | the least loud gives way (a note not begun never), the oldest of equals, over `steal_fade`; a note that finds no place is not played |
| A note started at an age | its oscillators' phases as if it had played; noise and filters from rest |

### The budget

The budget counts **cost, not voices** (#2304, the integrator's decision): `[music].budget` is
in planning voices a second (half a core of the planning voice), and a piece spends it by its
cost, the voice count's sweep with each note weighed by its patch's cost
(`ascmearc_synth::cost`, integers, each stage priced at its worst, so the sum bounds the real
cost). The rate a piece is timed at keeps cost × rate within the budget. The model is
calibrated by `crates/ascmearc-synth/tests/pool_cost.rs` (ignored; run in release with
`--ignored --nocapture`): it must price every shipped patch at or above what it measures.

### Stereo sections

With `unison.spread` a patch's copies are spread across the section's own width: the note is
two lanes, each copy made once and added into each lane, every later stage run per lane. A patch
with no spread is one lane, the same bits as before lanes.

### Section players

`players = N` on a `[[score.voice]]` plays each note by `N` voices, each a player of its own at
its own seat, with a tuning, drift, vibrato, and level drawn from the section's seed and seat,
and entering each note a little late. Each is `1 / √n` in power, so every tier plays at one
level. The mix's `[music].quality` gives each tier (Low, Medium, High, Max) a share of the
written players; a share of 0 is the unison form. **Auto** plays the highest tier that fits the
budget at the device's rate; an explicit tier is held to the budget, except **Max**, which plays
every player at the device's rate whatever it costs. For networks see
`artists.toml`, `[all]`.

### Rendered ahead

On the desktop the music is not rendered on the audio thread (owner's design, 2026-12-02,
#2451): a render thread keeps a ring `[music.ahead].lead` ahead of what is heard
(`docs/dev/client.md` "Rendered ahead"), and a stream's voices are rendered there by a `Band`
of threads. The web's worker does the same on one thread.

- **The bits do not depend on the threads**: a player's places are kept in fixed groups, and
  the samples are summed in the order the voices started, so a piece is the same bits for any
  number of groups and whoever renders them.
- **A stream uses as many threads as its piece costs budgets**, at most the host's (cores less
  `spare_cores`, and those that make what networks play, `most_workers`); one more only spins.
- **The budget is unchanged**: the threads are headroom under it, not more of it.
- `cargo xtask music --bench-ahead` measures it; `--check --threads N` renders every golden with
  a band of `N`, which must give the same hashes.

### The hall

Music on surround speakers as a classical recording has it (#2452): the orchestra stays in
front, the stream it always was, and the rear speakers carry the hall. **Music only; the
effects never write the rears.**

- **Opt-in**: a piece says `hall = true` in its `[play]`; the mix's `[music.hall]` gives the
  room. A piece asking for a hall the mix has not is a load error.
- **The front is the bits of the piece without a hall**; the rears are the hall's late answer
  alone, decorrelated from each other.
- **It runs in the stream**, on whatever renders the stream, never in the mixer: the engine
  never knows a sound.
- **Where there are no rears** (stereo, 2.1, mono) it folds into its side's ear at −3 dB: the
  one stereo change, intended.

## The timed score

### Decisions the design leaves open

| What | As built |
|---|---|
| What the packed bytes hold | everything the build needs: the tempo map, loop, channels, notes, ramps, lanes, the patches, the voice count, and `PlaybackLimits`, so `TimedScore::build(packed, rate)` takes nothing else. The breaths of a voice of a network (`[[voice]].network`) stand apart: the synth's tables, voice count, and cost hold nothing of them (`ascmearc_music::networks`). The bytes are made at load and never saved |
| How the patches are stored (#2426) | as the synthesiser's list of sounds, which carries its own version, not as the game's sound set: a change to the sound set leaves the music formats alone |
| The voice check | `pack` counts the voices once and refuses a piece past the pool; the loader only places the refusal. The tail's rounding has one home, the synthesiser's |
| A note's gain | its own, its channel's, and the piece's trim, added in fixed point |
| The bounds of a value | `PackedPiece::read` refuses gains outside −240 to 60 dB, pitches outside 0 to 127, pitch ramps past ±48, pans past ±1, so no product nears a subnormal; `TimedScore::new` holds a timed score to the same |
| A note's seed | the synth's slot seed of its patch and the note's id; a network's breath, of its voice, its beat, and its line, never of the network or its place |
| The patches' level | the root note, one second, measured at 48 kHz, as `reference − loudness` |
| The exact peak | the voices on samples, half-open; an end frees its place before a start on the same sample |
| The steps | every step of a build is bounded, so a piece at the notes' limit builds in steps under a millisecond; a damaged piece is refused with the same reason whole or in steps |
| A note rounding past the next origin | started before the turn |
| A resume | the notes whose life spans the place start at their age; the tails of the pass before are not restarted |
| `reset` | the same piece again; another piece is a new stream |
| Damaged timed bytes | every count, index, and value checked; a record past its table reads as zero |

**The voice count** belongs to the player's crate, not the score's (#2430): a note counts over
the closed interval of its onset to its end and tail, widened by a guard, every start before any
end at one point, so it is at least the player's exact peak at any rate.

## The export

`cargo xtask music --midi` writes a Standard MIDI File of each piece to
`target/music/` (never read by the game, never committed). **A time is never rounded**: ticks a
quarter note are the lcm of every time's denominator, and past what the header holds the export
is refused, naming the place; only a tempo is rounded. What the formats cannot say: a level above
0 dB is held at the top; a rising gain ramp puts the peak in the velocity and the ramp as falling
volume; the loop is not exported; a unison or a note with its own ramps takes a spare channel
(the moved note says why in a text event); a pitch off the twelve-tone grid is refused.

## The loader

`crates/ascmearc-sfx/src/files/music/` loads `assets/music/` after the sounds, whose music-category
patches it plays; the client loads both at start, beside the content
(`crates/ascmearc/src/audio/files.rs`), and the simulation reads neither. A piece is `<id>.abc` with
`<id>.toml`; one without the other, a folder, or a score named as one of the folder's own files
fails the load. `limits.toml` and `defaults.toml` are required once there is a piece; `cues.toml`
says which piece plays where: a `place` or a `performer`, each once. Pieces a cue names with `+` are
a programme: one stream of scenes over the seams of `seams.toml` (`ascmearc_music::scenes`).
`assets/music/README.toml` is the authors' reference to every key.

**The checks, in order**, each refusal naming its file and, where it has one, its line: every
patch, named or not; the performance file and the compile; the join of its halves; the score's
voices against `channels`; `pack` (each voice's patch, the voice check, a hall); the piece's
timed size against `piece_kib`; the cues, each naming a piece; and all the pieces together
against `music_kib`, for the audio side may come to hold them all: a level may name any (but
a troupe's, whose scenes its programme counts), and none is let go in a run; but of a programme it
holds two scenes at once, so its two largest neighbours count, and `piece_kib` is a scene's. Every limit's ceiling lives in the crate that enforces it.

**Warnings** never stop a piece: the game logs them at start-up, and `cargo xtask music
--check` fails a built-in piece on one. A cue whose creature is not loaded, or does not `perform`,
plays nowhere, with a warning.

### Packed at build time

With ascmearc-assets' `packed-music` feature (#3370; on for `cargo xtask web`), its build script
runs the loader over the embedded pieces and stores each packed piece with a hash of every text
it was made from. At load a piece is taken as packed only when that hash matches the texts being
loaded; any other (a mod's, an edit) is compiled at load. The checks that read every piece run
at load either way. An error fails the build with the load's message. Off by default: it builds
the loader and the crates below it a second time, for the host.

### The orchestra

`assets/music/orchestra.toml` says once, for every piece, who plays or sings a voice of a score, by its `V:` id: patch,
network, seat, balance, players. An id means one thing in all pieces; a score with a voice the file doesn't know names
it itself (`Orchestra::perform`, `crates/ascmearc-sfx/src/files/music/orchestra.rs`). How loud a passage is stands in
the score, never here. A piece may still say where it differs; those entries are to go (#4595): add none.

### The performance file

A piece's `.toml` has two halves, each read and checked by its own crate's types (#2529): `[score]`, the score crate's
`Performance`, and `[play]`, the music crate's `Playback`. `ascmearc-sfx` joins them (`PerformanceFile`): an entry in
either names a voice of the score, once, and each voice is in the orchestra or in both halves. The loader holds the
game's own policy: `channels`, the pool, the sizes.

### The check

`cargo xtask music --check` (`xtask/src/music_check.rs`; CI's `Music check` jobs, a `--share` each) loads the built-in pieces as
the game does and fails on what a built-in score may not hold (design §3.4: annotations, chord symbols, words
no voice sings, free text, unplayed fields, unknown decorations), a voice that sings and has no `patch` for
where there are no networks, a voice that never sounds, a warning, missing provenance, `voices` under the
rule, a device rate with no rate in the budget, a piece off "The album"'s targets, or a golden hash that
moved. The hashes (`tests/music/hashes.txt`: each piece on its patches, at every tier and three rates) stand beside
loudness and peak, so a changed one has a readable reason; macOS and Linux must agree. `sung.txt` holds some bars of
the networks, to the bit on Linux only (`--sung`: these alone). `--bless` writes both, deliberately: a PR that moves one says why and gives the figures; no sound goes into git.

## The title's music, and the death screen's

`crates/ascmearc/src/audio/music.rs`, read once a frame, **sends stream commands and holds nothing
that sounds**: no timing, building, rendering, or freeing on the game's thread
(`docs/dev/client.md` "The desktop's output"). The title and the death screen are the two places
of `cues.toml`, from bar 1 each time; its module docs say when each command goes. The Music row
plays no beep: it is heard in the music. The web sends the same commands to its worker.

## The levels' music

A dungeon, a floor of it, a hand-made level, or a region of the overworld names a list of pieces
(`music`, `assets/data/dungeons.toml`), and `crates/ascmearc/src/audio/levels.rs` decides from the
list, the clock, and what was left (its module docs are the rules).

- **The simulation does nothing with the names**: the client's load checks them, no run holds them.
- **Real time only**: rest and travel shorten no silence and no fade.
- **A boss's list** (`audio/bosses.rs`) plays over it, a performer silences it; it then rises.
- **At most two level pieces sound**, a third waits; on the web's one worker, one.

## A piece placed in the world

The tavern's organist (#2457, the owner's rules): a performer plays a piece on a loop **on its own clock from the
level's start**, whether or not anyone hears it. The player joins it where it has got to, on **hearing the
performer through the perception system**: from the instrument, nearer louder and muffled through walls and doors
by the effects' own law, the Music row still scaling it.

- **The cue**: core knows no piece. A creature type that `performs` names its instrument and
  loudness in its own file; the client finds the piece by the performer's type in `cues.toml`,
  and a performer with no cue is silent.
- **Heard**: each turn, a performer who is **playing** (alive, calm, going about his routine, able
  to act, beside his instrument) is a noise of his `loudness` at the instrument, carried by
  `noise::propagate` and heard at the stage `noise::steady` gives it, with no draw
  (`PerceptionView::played`). It is no noise anyone else hears: it wakes no one, gives no message,
  stops no rest, and changes no state hash.
- **A troupe** (the star boys, #4632): one cue shares a piece's voices out among several performers.
  Its parts keep one beat (`ascmearc_engine::Together`), each is heard from its performer's cell, and one who isn't
  heard is silent. It begins at a scene the client draws by chance: no turn, state, or replay knows it.
- **The clock** is the client's, from the first frame it shows the level in this run: a turn is no fixed time.
- **Played** in slot 1 on the music bus beside a place's cue in slot 0, placed by the effects'
  law: pan, distance, and muffle as a heard sound's, the pan and muffle being the stream's own
  controls, never the mixer's. A stream never placed is untouched, the same bits. The death
  screen stops it as the death music begins.

## Fuzzing

`cargo xtask fuzz abc [--minutes N]` fuzzes the ABC parser and `cargo xtask fuzz timed` the timed
score's build, each seeded from its crate. They need nightly and `cargo-fuzz`, so CI does not run
them: **a PR that touches the crate runs its target for ten minutes and posts the output on the
PR**. A crash found becomes a case of the crate's own (its corpus, or
`crates/ascmearc-music/regressions/`) with its fix. The fuzz packages are their own workspaces.
