# The synthesiser's orchestra: percussion

Part of #2304, for M4b's real patches (the owner, 2026-12-02: "fix each category" of the
orchestra's instruments in `crates/ascmearc-synth`). This file is the percussion's: what the
synthesiser lacked for the struck metals, what was added (a layer's bank of **partials**), and
how each instrument of the section is made with it and with what was there before. The strings
and the winds have their own files beside this one. The vocabulary's fields are listed for the
data's authors in `assets/data/sounds/README.toml`; the code is `crates/ascmearc-synth/src/partials.rs`.

## 1. What was missing

Every pitched wave the synthesiser had is harmonic: a sine, a triangle, a saw, a pulse, each a
fundamental and its whole multiples. The struck metals are not. A bell, a gong, a cymbal, an
anvil, a triangle, a glockenspiel's bar ring at frequencies that are no whole multiples of one
another (a free steel bar's bending modes stand at 1, 2.756, 5.404, 8.933), and each mode dies
at its own pace: the high ones first, so a strike is bright and its ring mellows. The short
shift register (`lfsr_short`) buzzes metallically, but at one fixed spectrum, unpitched in
the musical sense, and with one envelope.

Three ways to an inharmonic tone were weighed:

| | A bank of partials | FM (two operators) | Ring modulation |
|---|---|---|---|
| What it is | N waves at free ratios of the pitch, each with its own level and fall | a carrier's phase moved by a modulator at a ratio, by an index | two waves multiplied: their sum and difference |
| Inharmonic ratios | exactly as written | sidebands at c ± k·m, set by one ratio | two partials per pair of waves |
| Each mode's own fall | yes: the mark of a real bell | no: one index envelope moves them all | no |
| Tuning a mode (an anvil's F, a bell's tierce) | write its ratio | solve for c:m and the index | awkward |
| Above the band | each partial dropped by its own frequency, the same at every rate | sidebands reach past Nyquist and fold back, differently at each rate | the sum can fold |
| Cost a sample | one wave a sounding partial, a multiplication for its fall | two sines | two waves |

**The bank was chosen.** It is the only one that gives each mode its own decay, it tunes a
mode by writing its number, and it can keep the promise every wave keeps (§3): the same tone at
every rate, nothing folded back. FM's sidebands cannot be dropped one by one, so a bright FM
bell on a 44.1 kHz device folds tones a 96 kHz device does not; it would also be a second way to
make what the bank already makes. Ring modulation is a bank of two-partial pairs with less
control. A bank of **pulses** at inharmonic ratios is the drum machines' cymbal (six squares,
each one's harmonics filling the spectrum in), so the bank's partials are the layer's own wave:
sines for modal bells and bars, squares for cymbals, triangles for a softer wash.

## 2. The vocabulary: `partials`

A layer's `partials` is a list of up to **16** (`MAX_PARTIALS`, held inline so a voice never
allocates), each:

| Field | Meaning | Range | Default |
|---|---|---|---|
| `ratio` | times the layer's pitch | 0.1 to 32 | required |
| `level` | dB against the bank's other partials | −60 to 0 | 0 |
| `attack` | seconds of a straight rise from silence, from the layer's start | 0 to 4 | 0 |
| `decay` | seconds to fall 60 dB, from the layer's start | 0.01 to 30 | none: it falls only with the layer |

```toml
[[sound.layer]]
wave = "sine"
freq = 698.456            # F5
attack = 0.0005
hold = 1.5
decay = 1.0
partials = [
    { ratio = 1.0, decay = 2.5 },
    { ratio = 2.756, level = -3, decay = 1.8 },
    { ratio = 5.404, level = -6, decay = 1.1 },
]
```

- **Empty is off**: a layer without `partials` is the one wave, to the bit as before. A bank of
  one partial at ratio 1 and level 0 that never falls is the plain wave to the bit too
  (`partials_tests.rs`), so the bank is a strict extension of the wave.
- **Only a pitched wave** (`sine`, `triangle`, `saw`, `square`, `pulse`) takes partials; a
  noise has no pitch to take a ratio of. A pulse's `duty` is every partial's.
- **The pitch moves them together.** A partial's frequency is its ratio times the layer's pitch
  at that moment: the `freq` move, the jumps, the vibrato, `pit`, a slot's `jitter.pitch`, and a
  note's transposition and pitch ramps move every partial as one. A gong whose pitch slides is a
  `freq` move under its partials.
- **Times stretch with a slot.** `jitter.time` stretches each partial's `attack` and `decay`
  as it does every other time, and the check holds them in range at both ends (as `jumps.at` is
  held).
- **Under the layer's envelope.** The partials' falls shape the ring inside the layer's
  envelope, which multiplies them all. A metal's layer frames the ring: a quick attack, a
  `hold` as long as the ring is wanted, a fall to cut it. The layer's own `decay` is at most 4 s
  and the sound's length at most `limits.toml`'s; a partial's `decay` may be longer (to 30 s),
  which is a slow fall the layer's end cuts.
- **The bank has a sine's loudness.** The written levels are scaled together so their powers
  add to one full-scale sine's, as every wave has, so turning a sine layer into a bank does not
  change its weight in the sound.

The sound set's byte format carries a layer's partials after its `pan` (format 3,
`set.rs`).

## 3. How it is rendered, and what holds

Each partial is the layer's wave (`osc.rs`, band-limited as the plain waves are) on a phase
accumulator of its own, started at its ratio of the turns the layer's pitch has made by its
first sample, so a note started at an age has every partial where it would be.

- **Above 16 kHz is dropped, at every rate.** A partial fades in a straight line from 16 to
  17 kHz by its frequency in hertz, not by a share of the rate. The vocabulary's top pitch is
  16 kHz, so a pitched wave's fundamental never reaches the fade; a partial at ratio 25 of a
  1 kHz pitch does, and is the same silence at 44.1 kHz (where it would fold back to 19.1 kHz)
  as at 192 kHz (which could carry it). Below 44.1 kHz the oscillators' own fade near
  half the rate silences what a slower device cannot carry. Tested: a partial at 25 kHz leaves
  nothing at its fold-back frequencies at 44.1 and 48 kHz, one at 18 kHz nothing at any rate,
  one at 15 kHz all of itself.
- **The fall is one multiplication a sample.** A partial's gain is multiplied every sample by
  `10^(−3 / (decay · rate))`, worked out once; it starts at the formula's value at the layer's
  first sample, so it is the formula `10^(−3t / decay)` at every sample to the rounding of the
  products. The measured fall over a second of a 2 s decay is 30 dB to 0.05 dB at 44.1, 48, 96
  and 192 kHz.
- **No subnormals.** A gain that falls below −200 dB is set to exactly 0 and its partial is
  passed over from then on: no state decays into the subnormals, and a long ring costs only the
  partials still sounding.
- **Bit-exact everywhere.** `libm`'s `pow`, `sqrt`, `floor`, and `sin` only (all already on the
  allowlist), the arithmetic, and integer phases: the same bits on macOS, Linux, and wasm.
- **Rate-independent.** The examples' banks render with the same loudness (0.2 dB) and
  brightness (2 %) at 44.1, 48, 88.2, 96, and 192 kHz against 48 kHz; a bank of squares below
  48 kHz is held to the half decibel and 8 % every stepped wave is (`rate_tests.rs`).

**Cost.** A sounding partial is one wave and three multiplications a sample; a dead one is a
comparison. A bank of 16 sines is about 16 sine layers' work while all ring, and falls as they
die; a voice without partials pays one `Option` check. Measured (release, an Apple M-series
core, `tests/pool_cost.rs`'s 80 voices with both layers made banks of 16 partials falling over
30 s): 174 ns a voice-sample at 48 kHz against the plain patch's 46, nearly four times. The
voice check and `[music].budget` (`docs/design/music.md` §9.4) count voices, not partials, so
M4b's patches with banks are measured against that budget when they are written. Every
`LayerVoice` grows by the bank's 16 × 56 bytes, inline, whether it uses one or not (no
allocation, `tests/no_alloc.rs`): 3.6 kB more in a note voice of four layers.

## 4. The section

Each instrument below is an example in `crates/ascmearc-synth/tests/percussion/percussion.toml`,
rendered to the same bits at 44.1, 48 and 96 kHz by `tests/percussion.rs` and by `cargo xtask
sfx --from` for review. They are starting numbers judged by their spectra; the patches M4b
writes are tuned by ear. As patches they keep within the patch rules (`docs/design/music.md`
§9.1): mono, dry, at most `patch_layers` layers, so a patch is the example's one or two main
layers with a `root`.

- **Cymbals** (crash, suspended): a bank of eight squares at the drum machines' clangorous
  ratios (1, 1.483, 1.8, 2.546, 2.63, 3.897, and two above), through a high-pass at about
  3 kHz, each falling over 1 to 3.5 s; a white noise high-passed at 6 kHz under it for the
  wash, and a 25 ms tick of noise for the stick. A ride is the same, shorter and with the tick
  louder; a roll is the bank under a tremolo.
- **Tam-tam and gong**: sixteen sine partials, dense and low (on 58 Hz, ratios 1 to 12.9,
  not harmonic), the upper ones with `attack`s rising from 0.15 to 1.4 s: the **bloom**, the
  tam-tam's swell after the stroke, as energy climbs into the upper modes. Over them a
  triangle bank that swells later still, a slow pink wash, and the soft beater's thud. A tuned
  gong (an opera gong) is a smaller bank under a `freq` move: its pitch slides after the stroke.
- **Triangle**: a bright, nearly harmonic bank (a bent rod: 1, 2.03, 3.11, 4.27, ...) on
  1.24 kHz with long falls. A **roll** is a tremolo of about 14 Hz over the held ring: the beater
  keeps the ring up and makes it flutter.
- **Bells and bars**: a glockenspiel is a steel bar's three bending modes (1, 2.756, 5.404),
  the upper two short. A church bell is the bell founders' partials on its prime (the hum an
  octave below, the minor-third tierce at 1.2 that makes a bell sound like one, the quint, the
  nominal at 2, and the upper ones), the prime doubled 0.4 % apart so the ring beats slowly.
  Tubular bells and the celesta are the same kind of bank with their own ratios.
- **Anvils** (Das Rheingold's eighteen, in F in three sizes): a struck block's bending modes
  (the bar's 1, 2.756, 5.404, 8.933, 13.34) with two twisting modes between (3.93, 7.15), the
  highest a ping gone in hundredths of a second, and a 12 ms click of noise for the hammer. Each
  size is the same bank on F4, F5, or F6; the ratio-1 partial is the anvil's written F, to a
  hundredth of a cent (`tests/percussion.rs`). The example `nibelheim_anvils` is a bar of the
  dotted smithing rhythm on the three sizes, one layer a stroke. The pieces' patches
  (`assets/data/sounds/music.toml`) differ by more than the octave: the larger, the more modes, the longer their
  ring, a blow of the block below the note, and a duller knock. Their players are `apart`: three anvils that begin
  on one sample are one stroke, 9.5 dB louder, not three smiths.
- **Timpani**: a sine bank of the kettledrum's near-harmonic modes (1, 1.50, 1.98, 2.44, 2.94,
  3.43, which the air in the kettle pulls into a pitch), the quickly damped (0,1) mode under them
  at 0.62, a `freq` move settling the pitch from a little sharp over 150 ms as the struck head
  slackens, and a low brown noise's thump for the mallet. The pitch drop and the thump were
  there before; the modes are the bank's.
- **Bass drum**: unchanged vocabulary, and enough: a sine falling from 72 to 46 Hz in 180 ms,
  a low brown noise's thump, a short noise for the beater. No partials.
- **What is only struck** says so: `struck = true` on a layer. A note's length holds a layer at full, and partials
  fall under that by themselves; a noise has nothing that does, so a hammer's click would hiss to the note's end. A
  struck layer falls by its own `hold` and `decay`: the anvils' clicks, the cymbals' hiss. A roll's noise is held.
- **Snare and the small drums** are noise through filters with a pitched layer, as the
  sound effects already make them; nothing was missing.

## 5. Tests

`crates/ascmearc-synth/src/partials_tests.rs`:

- each partial at its ratio of the pitch, to 0.01 %, for the bar's and the bell's ratios, at
  44.1, 48 and 96 kHz; the partials follow the pitch;
- each partial at its level, and the bank at a sine's power;
- each partial's fall, 60 dB in its `decay`, at four rates; its `attack` a straight rise;
- above 16 kHz dropped at every rate, nothing folded back;
- a bank of one partial is the plain wave to the bit, for every pitched wave, at three rates;
- a fall stops at exactly 0 and nothing goes subnormal, at 8, 48 and 768 kHz;
- the checks (a noise's bank, too many partials, each range, a slot's jitter stretching a
  partial out of range, a patch's bank), and the partials crossing the seam's byte format.

`crates/ascmearc-synth/tests/percussion.rs`: the examples read and are accepted; render to the
same bits at 44.1, 48 and 96 kHz (an `insta` snapshot of hashes and numbers); their banks are
the same sounds at every rate; the anvils are in F in three octaves; the anvil's and the
glockenspiel's rendered partials ring where their ratios put them, to 0.1 %.

`crates/ascmearc-synth/tests/no_alloc.rs`: a voice of every pitched wave as a 16-partial bank,
and a note player of a bank patch, allocate nothing.

Every existing sound renders to the same bits: the default is off, and the golden snapshots
are unchanged.

## 6. Left out

- **FM and ring modulation**: §1. A bank covers what they would make here, and keeps the rate
  promise; either can be added later as its own field if a patch needs it.
- **More than 16 partials** in a layer: a sound has up to five layers (a patch two), and a bank
  of squares fills a spectrum densely with few. Raised only if an instrument shows it needs to.
- **A partial's own pitch glide** (a gong's modes do not all slide alike): the layer's `freq`
  move slides them together, which is what is heard first; a per-partial glide waits for a
  patch that needs it.
- **Generated (seeded) partial sets**: every partial is written. A data author can write
  sixteen numbers; a seeded cluster would hide them.
