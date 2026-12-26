# Strings: unison and the plucked string

Part of #2304 (owner, 2026-12-02: "just do the strings properly"). Two additions to the
synthesiser (`crates/ascmearc-synth`) for M4b's string patches, before any patch uses them:
**unison**, so that a saw layer is a section and not a single player, and a **plucked string**
(`wave = "pluck"`) for the harp, pizzicato, and the lute. Both are layer fields, so they work in
a sound and in a patch alike. Built in `unison.rs` and `pluck.rs`; the crate's docs and
`assets/data/sounds/README.toml` (the vocabulary's fields and ranges) are the homes of the
current facts, this file is why.

## The rules every addition keeps

| Rule | How |
|---|---|
| The same bits everywhere | `libm` only (`exp2`, `exp`, `sin`, `cos`, `atan`, `sqrt`, `pow`, `floor`, `ceil`, all on the allowlist); no fused multiply-add; every draw from the layer's seeded generator |
| Old sounds unchanged | both fields default to none; a layer without them takes exactly the code path it took before. The golden hashes of the plain waves, the first sounds, and the single notes did not move |
| No allocation in render | a pluck's delay line is sized when its owner is made: a sound's `Voice` allocates it with the voice, as it does an echo's lines; the `Player` allocates one for each plucked voice that may sound at once (`Setup::plucked`) and lends it to the voice, so a note allocates nothing (`tests/no_alloc.rs`) |
| No subnormals | every state of the loop, and every value written back into the line, under 10⁻²⁰ is written as zero |
| The same tone at every rate (#2357: nothing spans a number of samples) | detune in cents; a string's loss in seconds (`ring`) and hertz (`damp`); the burst's brightness in hertz; the burst drawn as a function of the phase, so a faster device draws the same numbers and samples them more finely |
| Sounds and patches | both checked by `validate` and `validate_patch`; a patch's `unison.spread` makes its note two lanes (#2451, `lanes.rs`) |

## Unison

```toml
unison = { voices = 6, detune = 14, spread = 0.5, phase = 1 }
```

| Field | Range | Meaning |
|---|---|---|
| `voices` | 2 to 8 | copies of the layer's oscillator |
| `detune` | 0 to 100 cents | from the lowest copy to the highest, evenly spaced; their mean is the written pitch |
| `spread` | 0 to 1, default 0 | copy `k` panned to `spread × (2k / (voices − 1) − 1)`, the lowest left; not 0: the sound is stereo, a patch's note two lanes |
| `phase` | 0 to 1, default 1 | each copy starts at a share of a cycle drawn from the seed, up to this; 0: all start together |

- **Each copy is the oscillator's own code**: its own phase accumulator, its own band-limiting
  correction (reach and fade) for its own pitch. A copy is bit for bit the wave a layer at its
  pitch would make. Sine, triangle, saw, and pulse (the pulse's duty is shared); not a noise,
  and not a pluck.
- **As loud as one copy**: each copy is times `1/√voices`, since copies at drawn phases and
  other pitches add in power (held to 1 dB for 2, 4, and 8 copies).
- **The copies' pitches are checked** as a vibrato's are: half the detune either side must stay
  inside the pitch range.
- **A spread layer is two lanes** (#2451; `crates/ascmearc-synth/src/lanes.rs`): each copy is
  made once and added into each lane at its pan's gains, and the layer's filters and rough
  stages, which come after the oscillator, run on each lane's own sum with a state of their
  own (a moving corner's coefficients worked once for both). A sound's spread layer is its two
  ears (the same samples as the two renderings, one an ear, it used to be); a patch's is a note
  of two lanes, which the player places on its channel's pan as a stereo image (docs/dev/music.md
  "Stereo sections").
- **Cost**: the oscillator's, times `voices` (below).

## The plucked string

```toml
wave = "pluck"
freq = 196
pluck = { ring = 2.5, damp = 3500, bright = 0.65, lowest = 30 }
```

| Field | Range | Default | Meaning |
|---|---|---|---|
| `ring` | 0.05 to 20 s | 1.5 | seconds a partial far below `damp` takes to fall 60 dB |
| `damp` | 20 to 20000 Hz | 3000 | a partial at this frequency dies twice as fast; higher ones faster still |
| `bright` | 0 to 1 | 0.6 | the burst's top, from 200 Hz (a thumb) to 20 kHz (a quill), on a log scale |
| `lowest` | 20 to 16000 Hz | 20 | the lowest pitch the string is played at; its delay line is sized from it |

The table is optional on a pluck layer (the defaults are a middling string) and refused on any
other wave. The layer's envelope still shapes it: `attack` a millisecond, `hold` as long as the
string may ring, `decay` the damping when it is stopped (a note's end, in a patch).

**The loop** (Karplus and Strong 1983; Jaffe and Smith 1983). A delay line holds one period.
Each sample the value written `delay` samples ago is read, goes through a first-order allpass
(the fraction of a sample the whole samples miss), a one-pole low-pass (the loss that grows with
frequency), and a gain (the loss of every partial), and is written back. What goes round is
the output.

- **In tune at every rate.** The loop's delay is the period, `rate / f`: the whole samples, the
  low-pass's own delay at the fundamental (its phase over its frequency, `atan`), and the
  allpass's fraction, kept between one half and three halves and solved exactly for the
  fundamental (`C = sin(w(1 − d)/2) / sin(w(1 + d)/2)`; Thiran's `(1 − d)/(1 + d)` is a cent
  flat at 3.5 kHz on a 44.1 kHz device). Measured within a quarter of a cent from 41 Hz to
  3.5 kHz at 44.1, 48, 96, and 192 kHz.
- **The loss in seconds and hertz.** The gain each time round is `10^(−3 / (ring × f))`, so the
  fundamental falls 60 dB in `ring` seconds whatever the pitch and the rate (when `damp` is far
  above it; held to 5 %). The low-pass's pole is solved at the device's rate so that a partial
  at `damp` loses exactly as much again each time round as the gain takes: it dies twice as fast
  (held to 8 %). Below and above `damp` the loss follows the one-pole's curve, which is the same
  in hertz at every rate that carries the band. The gain is not raised to give the fundamental
  back what the low-pass takes of it: that would put the loop's gain at DC above 1.
- **The burst** is one period of noise as a function of the phase: `K` values from the layer's
  seed at even phases, drawn straight between, and `K = max(2, ⌈2 × top / f⌉)`, from the pitch
  and `bright` alone. A faster device samples the same burst more finely and draws the same
  numbers. Its mean is taken off and it is scaled to a full-scale sine's RMS, as every wave is.
  So a pluck is drawn from the seed as a noise is: two slots differ.
- **Its range.** A pitch below `lowest` is played at `lowest` (the line holds no more); a sound
  whose pitch could reach below it is refused. A pitch above 0.4 of the rate is played there
  and faded as every pitched wave is (`osc::fade`).
- **Pitch moves** (vibrato, moves, jumps, a note's ramps) retune the loop each sample the pitch
  changes. A change across a whole sample of the line moves the read by a sample: a small
  discontinuity, inaudible under a vibrato's few cents, audible on a jump (which a plucked
  string does not make).
- **A place used again starts clean**: the line is cleared and the burst written when the note
  begins, so a note is the same bits in a fresh player and in a place a note has left
  (`strings_tests.rs`).
- **Unison on a pluck is refused**: each copy would need its own line. A section's pizzicato is
  several notes, or several pluck layers.

**Memory.** A line is `⌈rate / lowest⌉ + 4` samples of `f32`. For a harp with `lowest` 30 Hz:
6.4 kB at 48 kHz, 102 kB at 768 kHz. The player holds, for each plucked voice that may
sound at once (`Setup::plucked`; a timed piece counts its own), the most line any one of its
patches needs; a setup with no pluck holds none. With 80 voices of a 30 Hz harp at once: 0.5 MB
at 48 kHz, 8 MB at 768 kHz. `lowest` is the patch author's knob for that: a lute or a pizzicato section that never goes under 60 Hz holds half.

## What a voice costs

`tests/pool_cost.rs` (release, 80 voices, blocks of 256 frames) measured three patches back to
back on an Apple M5 Pro under other agents' builds (load 20 to 30), so the absolute numbers are
high and noisy; the ratios are what to read:

| Patch | ns a voice-sample at 48 kHz | Against the note voice of §9.4 |
|---|---|---|
| the planning figure's two layers (saw through a moving resonant low-pass, and a pulse) | 50 to 55 | 1 |
| the same, its saw a section of six copies | 67 to 78 | 1.3 to 1.6 |
| a plucked string, one layer | 17 to 23 | 0.35 to 0.45 |

A copy of an oscillator costs about 5 ns; the filters and the control grid do not multiply. A
plucked string is cheaper than a two-layer patch. `music.md` §9.4 carries these rows; its budget
is unchanged, since it is set from the patches a piece uses and none uses these yet: M4b
measures its own patches and sets `[music].budget` from them, by the same rule (half a core on
the slowest machine measured).

## Tests

`src/strings_tests.rs`: a pluck's pitch to a quarter of a cent (eight pitches, four rates) and
a note below `lowest`; its ring and its damping; a section's copies at their pitches, its spread
in the two ears (and the pan's law at half spread), as loud as one copy, together at phase 0; a
section and two plucks as loud and as bright at 44.1 to 192 kHz as at 48; the vocabulary's
refusals; a plucked patch in the player in tune and the same bits in a place used again; and
the golden hashes of four sounds at 44.1, 48, and 96 kHz. `tests/no_alloc.rs`: a voice with
both, and the player with a plucked patch. `tests/form.rs` reads `tests/strings/strings.toml`,
the test sounds `cargo xtask sfx --from crates/ascmearc-synth/tests/strings` renders: a string
section's chord, a harp's arpeggio, a pizzicato chord.
