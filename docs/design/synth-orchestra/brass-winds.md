# Ascmearc — the synthesiser's brass and woodwinds

Part of #2304. The owner, 2026-12-02: "fix each category" of the orchestra's instruments in
`crates/ascmearc-synth`, before M4b writes the *Vorspiel*'s real patches. This file is the
brass and the woodwinds' part; the strings and the percussion have files of their own beside
it. Built in the PR that adds it: the code documents itself (`brass.rs`, `breath.rs`,
`formant.rs`, `winds.rs`), and this file keeps the reasons.

## What the two families need that the vocabulary had not

| Family | What makes it itself | What a layer could do before |
|---|---|---|
| Brass (horns, trumpets, trombones, tubas, Wagner tubas) | its tone brightens as it gets louder (the spectrum's top rises with the level: soft is dark and round, loud is brassy); the lip finds the note from a little below it; a breathy start | a low-pass fixed per patch, so a *pp* and a *ff* were the same colour at two levels; a pitch move, but only one written for every note |
| Woodwinds (flute, clarinet, oboe, bassoon, English horn) | a body of fixed resonances, the formants, that do not move with the note: an oboe's or a cor anglais's nasal peaks near 1 and 3 kHz, a bassoon's lower; air or reed noise mixed into the tone | a low-pass and a high-pass, nothing resonant in the middle of the band; noise only as a layer of its own |

## The four fields

All on a layer, each left out by default, so every sound and patch written before renders to
the same bits (the golden hashes of `golden_tests.rs`, `tests/form.rs`, the player's, and the
game's sounds held by `ascmearc-simulation` are unchanged).

| Field | Form | Range | What it does |
|---|---|---|---|
| `bright` | octaves a dB | 0 to 0.5 | the low-pass's corner is times `2^(bright × dynamic)`; needs `lowpass` |
| `scoop` | `{ semitones, over }` | −12 to 12; 0.0005 to 1 s | the pitch starts that far off and arrives as `semitones × (1 − t/over)²` |
| `breath` | `{ level, centre, q, onset }` | −60 to 0 dB; 20 Hz to 20 kHz; 0.5 to 16 (1); `onset = { level, fall }`: −60 to 12 dB, 0.0005 to 1 s | band-passed white noise added to the wave before the envelope |
| `formants` | up to 3 `{ freq, gain, q }` | 20 Hz to 20 kHz; −24 to 24 dB; 0.5 to 16 | peaking filters after the low-pass and high-pass |

The authors' list is `assets/data/sounds/README.toml`; the ranges' one home is `check.rs` (`check::range`).

### Brightness follows the note's dynamic

**What the dynamic is.** The note's own gain in dB: its dynamic mark, its accent, and the gain
ramp a hairpin over a held note becomes (`player.rs`, `Values::dynamic`). Not the patch's
`level`, which balances patches against each other and says nothing of how hard the player
blows, and not the channel's lanes, which are the mix's automation (a fade at the loop's turn
must not darken a horn). The defaults' loudest marks are 0 dB (`fff`, music §6.2), so a patch
writes its low-pass as its loudest note sounds, and with `bright = 0.07` a *pp* (−18 dB) is
1.26 octaves darker: a 2.4 kHz corner at *ff* is 1 kHz at *pp*. The corner is held to the
vocabulary's 20 Hz to 20 kHz.

**Why the low-pass, and why octaves a dB.** A brass instrument's spectral centroid rises
roughly in proportion to its level in dB over its dynamic range; a corner moved by a constant
number of octaves for each dB is that straight line in the units the ear reads, one number to
tune. A second shape (a curve, a knee) was not added: nothing yet asks for it.

**Smooth, and the same at every rate.** The dynamic reaches the voice as the player's other
control values do: computed on the 32-sample grid and drawn straight between, so a hairpin's
corner glides and never steps. The corner is a closed function of the time and the dynamic;
the filter is the layers' own state-variable filter, whose corner is in hertz at every rate.
At 0 dB the stage is the plain low-pass to the bit (tested), so a sound, whose layers are
always at 0 dB, is unchanged, and so is the patch level measured at the root note's 0 dB.

**Cost.** The coefficients (a `tan`) are worked only when the corner moves, and the scale (an
`exp2`) only when the dynamic does: a note with no hairpin and a fixed corner works each once.

### The scoop

The lip's approach to the note: `semitones × (1 − t/over)²`, fastest at the start, arriving
with no corner and exactly at `over`. A closed formula of the time since the layer began, so
the same pitch curve at every rate and at a resumed note's age. It multiplies the pitched
layer's ratio, with the note's transposition and its pitch ramps; a noise's clock is not
scooped. The pitch's reach with its scoop is checked like a vibrato's (`check.rs`).

### The breath: inside the layer, not a layer of its own

**The decision.** The breath is a per-layer stage, not a second layer, and `patch_layers` stays
2. A woodwind or brass patch then has its tone and its air in one layer and the second layer
free (a second partial, an octave, a reed buzz).

**Why not raise `patch_layers`.** A noise layer costs a whole layer: its own envelope, its
oscillator's noise, its filter pair, its stages, its place in the voice. Raising the limit to
3 would raise every voice's worst case and the pool's memory for every patch, used or not, and
the breath would still need its envelope written to match the tone's by hand. Inside the
layer it costs a draw, one filter tick, and a few multiplications a sample, and it follows the
tone's envelope by construction: it swells and dies with the note.

**What it is.** The noises' white (the same power in every hertz at every rate, `noise.rs`)
through a band-pass at `centre`, normalised so its peak is 0 dB at any Q, times `level`, added
to the wave before the envelope, so it goes through the layer's low-pass (and its `bright`)
and its formants with the tone: the air sounds through the same body. The **onset** is a gain
that starts at its own level and reaches the steady one as `(1 − t/fall)²`: the chiff of a
flute's attack, a brass player's breathy start. A pitched layer's own noise generator is never
drawn, so the breath takes its stream: no seed changes for any existing sound.

### Formants

Up to three bells in a row after the low-pass and the high-pass: the state-variable filter's
bell (Simper's `m` terms, `A = 10^(gain/40)`, `k = 1/(Q·A)`, `out = x + k(A² − 1)·v1`), exactly
`gain` dB at `freq` at every rate (the bilinear transform's warping is aimed at the centre)
and 0 dB far from it; a negative gain is a dip. Fixed in hertz whatever note plays (music
§9.2: "a patch's formant does not move with its note"). Held inline in the layer
(`[Option<Formant>; 6]`: a mute adds up to three), so a layer is still cloned and a voice made
without allocating; the files write a list, and a fourth is refused.

## Starting points for M4b

Numbers by ear, in the tests as `horn()`, `oboe()`, `flute()` (`winds_tests.rs`), not as
content: M4b writes the real patches in `assets/data/sounds/music.toml`.

| Instrument | Tone | The new fields |
|---|---|---|
| Horn | saw, low-pass 2.4 kHz, Q 1.1 | `bright` 0.07, `scoop` −0.7 st over 50 ms, breath −40 dB at 1.5 kHz with an onset of −14 dB falling over 50 ms, a bell's warmth at 450 Hz +4 dB |
| Trumpet, trombone, tuba | as the horn, the corner and the formant by register | `bright` 0.05 to 0.09; a tuba's scoop longer |
| Oboe, cor anglais | saw, low-pass 6 kHz | formants 1.1 kHz +10 dB Q 5, 2.9 kHz +7 dB Q 6, a dip at 350 Hz; breath −36 dB at 3 kHz |
| Bassoon | saw, low-pass 3 kHz | formants near 500 Hz and 1.15 kHz |
| Clarinet | pulse at half duty (odd partials), low-pass 3 kHz | a formant near 1.5 kHz; breath −40 dB |
| Flute | sine with a quiet triangle | breath −22 dB at 2.5 kHz Q 0.6, an onset of −10 dB over 60 ms |

## What holds it

`winds_tests.rs`: golden hashes of the horn (*pp*, *ff*, and a swell), the oboe, and the
flute at 44.1, 48, and 96 kHz through the player; their loudness within 0.1 dB and brightness
within 0.3 dB of 48 kHz's at 44.1, 96, and 192 kHz; the brightness rising with every dynamic
step and under a hairpin; the corner's octaves exact; the bright stage at 0 dB the plain
low-pass to the bit; the scoop's curve and a scooped note's pitch; each formant's gain at its
frequency within 0.05 dB and flat far from it, at four rates; the breath's power within 0.1 dB
across rates near its centre (0.5 dB over its whole skirt, where the bilinear transform bends
near half a slow rate); the onset; the checks; the files' form. `tests/no_alloc_winds.rs`:
a voice and the note player with every field, under `assert_no_alloc`, at 8, 48, and 768 kHz.
`tests/pool_cost.rs`: the pool's cost with every field, below.

**What the pool costs.** `the_full_pool_of_brass_and_winds_costs`: 80 voices of the planning
patch with every field at once (three formants, two breaths, `bright` under a gain ramp that
moves the dynamic every sample, the worst case: a `tan` and an `exp2` a sample) against the
planning patch alone, run alternately in release on an Apple M-series core busy with other
builds: the planning patch 40 to 63 ns a voice-sample, with every field 63 to 78 ns, the
formants the dearest part. A patch uses one or two of the fields, not all; a quiet machine's
numbers are for M4b's measurement of the real patches (music §9.4).

The sound set's bytes carry the four fields (`set.rs`, `KIND` 3).
