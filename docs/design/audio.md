# Ascmearc — Sound as data, made by our own synthesiser

Design for #2297, written against `origin/main` at e847397a7 (the game on its own engine).
Nothing here is implemented; §10 cuts it into small PRs. **Approved by the owner on
2026-12-01**, with the answers recorded in §13.

**The owner's request** (2026-12-01, binding): "implement audio that is purely data. basically
our own synthesizer that produces appropriate 'terminal inspired' sound effects. Like it's
noticeably a lightning bolt, but also a system beep", and "start the audio design with a
research into best practices. i want a correct and pure implementation".

**The evidence** is the research pass in the first comment of #2297 (the sfxr family read as
code, the DSP literature, real-time audio practice, the web's constraints). This document
takes its recommendations and says where it departs from them (§12). Where the research
marked something unverified, the PR that builds it verifies it against the primary source,
and this document says so at the place.

**The house precedent** is `docs/design/particles.md`: a fixed vocabulary of numbers in toml,
no scripting, interpreted by code that knows nothing of the game, checked at load with
errors that name the file, its limits in data, a reference the tests hold it to, and a player
setting. Sound follows it point for point.

**The owner's standing rules that shape it**: effects are subtle; every number is data;
presentation reads only what the player perceives; the game never relies on sound alone;
nothing is frozen before 1.0.0 (the vocabulary, the files' format, and the golden hashes may
all change, with no shims for the old ones).

**Scope.** One-shot sound effects: the synthesiser, the sound files, the map from perceived
events to sounds, the mixer, the two outputs (desktop, web), the settings, the tests, a
first set of twelve sounds, and the plan. **Out of scope now**: music and continuous ambience
(rain, a burning brazier), which are **planned** as synth tracks made of the same sounds
(§15, a sketch that leaves room for them, not a commitment). **Out of scope**: speech, and
recorded audio of any kind. "Purely data" is taken to mean
that the repository never holds a sample: every sound is numbers in toml.

## Contents

1. The shape
2. Architecture: crates, the data flow, threads, the seam
3. The vocabulary
4. How a sound is rendered, and what "correct" means
5. The event map: what plays, when, where, how loud
6. The mixer and the two outputs
7. Settings and accessibility
8. Testing, and how the owner reviews a sound
9. The first sound set
10. The plan, in small PRs
11. Costs and risks
12. Where this departs from the research, and what is left out
13. The owner's answers
14. Planned: four more effects
15. Planned: ambience and music

## 1. The shape

Four things, each with one owner:

| Thing | What it is | Who owns it | Where it lives |
|---|---|---|---|
| **Sound** | how one sound is made: up to four layers of numbers, and how it behaves in the mix | data | `assets/data/sounds/*.toml` |
| **Rule** | which perceived happening plays which sound | data | `assets/data/sounds/map.toml` |
| **Buffer** | one rendering of a sound: mono samples at the device's rate | the client makes it, the engine holds it | crosses the seam once |
| **Play** | "that buffer, now, this loud, this far left" | the client, from the perception snapshot | crosses the seam when it happens |

The synthesiser knows sounds only: numbers in, samples out, a pure function of the sound,
the sample rate, and a seed. The engine knows buffers and plays only: it knows no sound
definition, no rule, no event of the game. The client is the only place that knows both the
game and the sounds, and it reads the game through the perception snapshot alone.

Sound never feeds the simulation, and the simulation never waits for sound. A machine with
no audio device, a capture, a replay, and `cargo dev-cli` behave exactly as today.

## 2. Architecture

### 2.1 Crates and modules

```
crates/ascmearc-synth   NEW. Plain Rust below core, as ascmearc-lang is. Depends on `libm`
                        (and `serde` behind a feature, for the types' toml form). The
                        vocabulary's types and their validation, the renderer, the loudness
                        measure, the statistics the tests read. No I/O, no clock, no threads,
                        `#![forbid(unsafe_code)]`.
crates/ascmearc-core    content/sound.rs: loads `assets/data/sounds/` with the rest of the
                        content, validates it (the synth's checks, the cross-references),
                        blames the file. Presentation only: no rule reads it and it is not in
                        the content fingerprint, as effects.toml and the particles are not.
crates/ascmearc         audio/: the director (perception → plays), the buffer cache, the
                        settings' gains. The only code that knows both sides.
crates/ascmearc-engine  frontend/audio.rs: the seam's audio types (std only, as all the seam).
                        audio/: the mixer (plain Rust, no platform), the desktop output (cpal),
                        the web output (Web Audio). Behind a new `audio` feature.
xtask                   sfx: renders the sounds to WAV, sheets, and a sound board for review.
```

**Why a crate of its own for the synthesiser.** Core must name the vocabulary to load it
(a mod's mistake must be a load error that names the mod's file, in the game and in
`cargo dev-cli` alike), and core may not depend on the engine. `xtask` must render sounds
with no window and no GPU. And if phase 2 (§2.5) is ever built, the web's audio thread needs
a module with the synthesiser and nothing else in it. One small crate below core serves all
three. One type per thing: core reads the files straight into the synth's types (their
`serde` feature), so there is no second copy of the vocabulary to drift.

**Why the engine gets no synthesiser.** In phase 1 the seam carries rendered samples. That
is the audio twin of the seam's rule for pictures ("the frame carries data ready for the GPU,
as the shaders take it"): the frame carries data ready for the device, as the device takes
it. The engine stays ignorant of the game and of the vocabulary both.

### 2.2 The data flow

```
core ── Outcome.events, PerceptionView (sounds(), the message log) ──▶ client
                                                                        │
  audio/director.rs   pure: what the player perceived this turn, the presentation's own
                      times, the rules, the mix numbers, the settings
                      → requests { sound, when, pan, gain, muffle, slot }
  audio/schedule.rs   holds each request until its moment on the visual clock
  audio/cache.rs      (sound, slot, muffle, rate) → a rendered buffer; renders the missing
                      ones a little each frame with ascmearc-synth
                                                                        │
                       Frame::audio { params, new buffers, plays } ─────▼
engine  audio/mix.rs  voice pool, buses, ducking, limiter (desktop)
        audio/device.rs  cpal's callback ◀── rtrb queue ── the host's thread
        audio/web.rs     AudioBufferSourceNode → GainNode → StereoPannerNode → bus → master
```

- **Seen happenings** are the turn's perceived events (`Outcome.events`, already cut by core
  to what the player perceived). Each plays at the moment its animation shows it (§5.3).
- **Heard happenings** are `PerceptionView::sounds()`: the kind, a rough place, and one of
  three volumes, for sources the player does not see. Never who made them, never the exact
  loudness: the director reads what the `◌` marker reads and nothing more.
- **The interface's own** (a refused key, a menu row, a screen opening) come from the client.

### 2.3 Threads

| | Desktop | Web |
|---|---|---|
| The game's thread | the director, the schedule, rendering buffers (time-sliced, §2.5) | the same, on the page's main thread |
| The audio thread | cpal's callback: the mixer over buffers it was handed. It allocates nothing, locks nothing, logs nothing, and frees nothing | the browser's own: it mixes the nodes the page made. No code of ours runs there |
| Between them | two lock-free single-producer queues (`rtrb`): commands in (a buffer handed over, a play, the gains), garbage out (a forgotten buffer's memory goes back to the host's thread to be freed) | Web Audio calls |

No thread of the game's is added. A stalled game thread (a long frame, a save) cannot
glitch a sound that is already playing on either platform: the desktop callback needs only
its buffers, and the browser's audio thread needs nothing from the page.

### 2.4 The seam addition

`crates/ascmearc-engine/src/frontend/audio.rs`, under the seam's std-only rule and its test.

```rust
// client → host, a field of Frame
pub struct Audio {
    pub params: AudioParams,     // every frame
    pub mix: Option<MixParams>,  // when it changed: the mixer's numbers (§6), from the mix file
    pub buffers: Vec<Buffer>,    // rendered since the last frame; moved, never copied
    pub forget: Vec<u32>,        // buffer ids the client dropped from its cache
    pub plays: Vec<Play>,        // sounds that start within this frame
    pub stop: bool,              // fade every voice out now (the run was left)
}
pub struct AudioParams { pub master: f32, pub buses: [f32; BUSES], pub mute_unfocused: bool }
pub struct Buffer { pub id: u32, pub samples: Vec<f32> }   // mono, at the device's rate
pub struct Play {
    pub buffer: u32,
    pub delay: f32,          // seconds after this frame, under one frame long
    pub gain: f32,           // linear
    pub pan: f32,            // −1 left to 1 right
    pub bus: u8,             // the category
    pub priority: u8,
    pub group: u32,          // the sound: what `instances` counts
    pub instances: u8,       // the most of this group at once
    pub duck: f32,           // linear gain the other buses are held at while it starts
}

// host → client, two new InputEvents
AudioOpened { rate: u32 }    // a device is open at this rate and holds no buffers
AudioClosed                  // there is none (now)
```

- **The client learns the rate from the host**, as it learns the surface from `Resized`.
  Until `AudioOpened` arrives it renders nothing and sends nothing. A device opened anew
  (the headphones pulled, the default device changed, a page's context made) sends it again,
  and the client sends its buffers again as they are needed: the audio twin of `SurfaceLost`.
- **Linear gains and plain numbers cross**, so the engine needs no decibel, no category
  name, and no setting. Mono is the client's (it sends `pan = 0`), and so is every rule of §5.
- **The engine trusts nothing**: a play that names no buffer it holds, or carries a number
  that is not finite, plays nothing.
- **Focus is the host's.** The seam has no "focus gained" event and gains none: the client
  says `mute_unfocused`, and the host, which knows its window, fades the master out and in.
- The headless host (captures, the frame benchmark) ignores the field and sends no
  `AudioOpened`, so a capture's client never renders a buffer.

### 2.5 Phase 1 and phase 2

**Phase 1 (this design): every play is a buffer rendered beforehand.** The cache key is the
sound, its variation slot (§3.4), its muffle class (§5.4), and the device's rate. The
real-time side only adds samples together, so it is safe by construction, and a whole
buffer is known before it plays, so its loudness is measured exactly (§4.6).

*Rendering is time-sliced on the game's thread*: a queue of buffers to make, worked on for
at most `render_ms` (2 ms, the mix file) a frame, in blocks; a buffer that is half made
carries on next frame. The same code runs on the desktop and on the web, where there is no
second thread to give it to. The queue is filled when the device opens: the interface's
sounds first (the menu needs them), then every sound a rule names. A play whose buffer is
not ready is finished on the spot if what is left fits the frame's budget, and otherwise is
not played: **a late sound is dropped, never played late, and never paid for with a
hitch**. §11 estimates the queue at a few seconds of background work after start.

**Phase 2 (specified in outline, not built): streaming voices.** Only continuous sounds need
it: a sound with no end cannot be a buffer. The renderer is written from the first PR as a
streaming `Voice` that fills blocks and allocates nothing (phase 1's `render` is a loop over
it), so phase 2 moves that same voice: on the desktop into cpal's callback, on the web into
an `AudioWorklet` that loads a module of the synth crate alone (no shared memory, so it works
on GitHub Pages, which cannot send the headers threads need). The seam would then carry
sound rows instead of samples for those sounds. It is built only when the owner approves a
sound that needs it, as the particles' CPU path is. Ambience and music (§15) are the planned
first users of it.

## 3. The vocabulary

A file under `assets/data/sounds/` holds `[[sound]]` entries; one file a family
(`interface.toml`, `world.toml`, `combat.toml`, `magic.toml`); a mod replaces a file whole.
`README.toml` there carries this section's tables, as the particles' does.

**Units.** Seconds, hertz, decibels, semitones. Nothing is in samples, so nothing depends on
the device's rate. A share is 0 to 1.

**One shape, one meaning** (the particles' rule):

- A number is exactly that number.
- **A move**, on the fields marked *move* below: `{ from, to }` or `{ from, to, over }`. The
  value goes from `from` to `to` in `over` seconds and then holds `to`; `over` left out is
  the layer's whole length. A value in hertz moves by equal ratios (a straight line in
  octaves); `duty` moves in a straight line. A move is the only way a value changes, so a
  value is always between its two ends: there is no slide that can run away, and no limit
  for one to hit.
- A table with names is an optional part with its own numbers (`vibrato`, `tremolo`,
  `jitter`); a list of tables is a short sequence (`jumps`).

**Nothing is clamped.** Every number has a range; one outside it fails the load. Where
numbers combine (a pitch with its jumps, its vibrato, and the sound's jitter), the loader
checks the extremes they can reach, not samples of them.

### 3.1 A sound

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `id` | text | | required | its name in rules and reports |
| `category` | `"interface"`, `"world"`, `"combat"`, `"magic"`, `"alerts"` | | required | its bus, and through it the volume row that governs it (§6.2, §7) |
| `priority` | integer | 0 to 9 | 5 | who gives way when voices or a turn's room run out (§5.5, §6.1) |
| `instances` | integer | 1 to 8 | 2 | the most of it sounding at once |
| `cooldown` | seconds | 0 to 10 | 0.05 | the least time between two starts of it |
| `spatial` | boolean | | `true` | whether its place pans and quietens it (§5.4). `false` for the interface |
| `gain` | dB | −24 to 6 | 0 | a trim after the loudness is made equal (§4.6): judgement, by ear |
| `duck` | dB | 0 to 12 | 0 | how far the other categories are turned down while it starts (§6.3) |
| `variations` | integer | 1 to 8 | 1 | how many different renderings of it are kept (§3.4) |
| `jitter` | table | | none | how the renderings differ (§3.4) |
| `layer` | 1 to 4 `[[sound.layer]]` | | required | what is heard, added together |

A sound's length is its longest layer's end. It is at most the limits' `length` (4 s).

### 3.2 A layer

One oscillator, shaped by one envelope, through one filter pair, then made rough on purpose
if asked. In that order; §4 has the reasons.

**The oscillator.**

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `wave` | see below | | required | the waveform |
| `freq` | Hz, *move* | 20 to 16000 | required for a pitched wave and the two `lfsr` | a pitched wave's pitch. A noise's **clock**: new values a second, each held until the next. A `white`, `pink`, or `brown` without it is full-band noise |
| `duty` | share, *move* | 0.05 to 0.95 | 0.5 | `pulse` only: the share of each cycle spent high |
| `pit` | boolean | | `false` | the pitch is that of a PC speaker: 1 193 182 Hz over a whole divisor, the nearest one. A slide then moves in the speaker's steps, fine below, coarse above |
| `jumps` | list of `{ at, semitones }` | up to 4; `at` rising, inside the layer; ±48 | none | from `at` seconds on, the pitch is `semitones` away from `freq` (not from the jump before) |
| `vibrato` | `{ depth, rate, after }` | semitones 0 to 12; Hz 0.1 to 40; s 0 to 4 | none | the pitch swings ±`depth`, `rate` times a second, starting level `after` seconds in |
| `repeat` | Hz | 1 to 60 | none | the layer's moves and jumps start over this many times a second (an alarm, an arc's rattle). The envelope does not. A move's `over` is then at most one repeat, and is one repeat when left out |

`wave` is one of:

| `wave` | What | Level |
|---|---|---|
| `sine` | a sine | all the pitched waves but `pulse` have the loudness of a sine at full scale (the same RMS), so changing a layer's wave does not change its weight in the sound |
| `triangle` | a triangle | as above |
| `saw` | a rising sawtooth | as above |
| `square` | a pulse at half duty. Shorthand: the loader makes it a `pulse` before anything else sees it, and refuses a `duty` beside it | as a sine |
| `pulse` | a pulse of `duty`, its DC taken off | the same height at every duty, so a thin pulse is thinner and quieter, as on the hardware |
| `white` | noise with the same power at every frequency | as a sine, and the same per hertz at every device rate (§4.2) |
| `pink` | noise falling 3 dB an octave | as a sine |
| `brown` | noise falling 6 dB an octave | as a sine |
| `lfsr` | the NES's 15-bit shift register, 32 767 steps long: a hiss with grain | as a square |
| `lfsr_short` | the same register in short mode, 93 steps long: a metallic, pitched buzz | as a square |

**The envelope.** A layer's length is `attack + hold + decay`. Its gain is 0 at its first
moment and 0 at its last, always.

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `at` | seconds | 0 to 4 | 0 | when the layer starts, after the sound does |
| `attack` | seconds | 0.0005 to 2 | 0.002 | a straight rise from silence to full |
| `hold` | seconds | 0 to 4 | 0 | at full |
| `decay` | seconds | 0.002 to 4 | 0.1 | the fall to silence |
| `curve` | `"exp"` or `"linear"` | | `"exp"` | the fall's shape. `"exp"` drops fast and trails off (60 dB down, then exactly zero at the end); `"linear"` is a straight line: the hard edge of a beep |
| `tremolo` | `{ depth, rate }` | share 0 to 1; Hz 0.5 to 60 | none | the gain dips by `depth`, `rate` times a second, starting at full |
| `level` | dB | −40 to 0 | 0 | the layer against the sound's other layers. Applied where the layers are added, after the layer's filter and its rough stage, which therefore work on it at full scale whatever its weight |

The least `attack` and `decay` are the vocabulary's guard against clicks. They are ranges,
checked at load, not a hidden rule that lengthens what was written: `decay = 0.001` is
refused, not quietly made 2 ms.

**The filter.** Two-pole (12 dB an octave) each.

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `lowpass` | Hz, *move* | 20 to 20000 | none | lets through what is below it |
| `resonance` | Q | 0.5 to 8 | 0.707 (exactly 1/√2) | the low-pass's peak at its corner. 0.707 has none; 8 rings. Needs `lowpass` |
| `highpass` | Hz, *move* | 20 to 20000 | none | lets through what is above it |

**Rough on purpose.** After the filter, so that the clean signal is made first and the dirt is
a choice (§4.5).

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `crush_rate` | Hz, *move* | 100 to 20000 | none | the layer is sampled this many times a second and held between: the fold-over of an old sound chip |
| `crush_bits` | integer | 1 to 16 | none | the layer is rounded to this many bits. Silence stays silence |
| `drive` | dB | 1 to 24 | none | pushed this hard into a soft curve (§4.5): thicker and flatter, and duller. At any setting the layer is 1 dB down at 7 kHz and 3 dB at 12 kHz on a 48 kHz device, and has the same loss an octave higher on a 96 kHz one (§4.5). Never a hard clip |

That is the whole vocabulary: a sound's `id` and 10 fields, a layer's 20. §14 says where
four more effects would go when a sound needs them.

### 3.3 In toml

```toml
# assets/data/sounds/interface.toml
[[sound]]
id = "beep"
category = "interface"
spatial = false
priority = 8
instances = 1
cooldown = 0.12

[[sound.layer]]
wave = "square"
freq = 880
pit = true          # divisor 1356: 879.9 Hz
attack = 0.002
hold = 0.07
decay = 0.03
curve = "linear"
lowpass = 6000
```

Unknown fields are errors, as everywhere in the content.

### 3.4 Variation

A sound heard twenty times a minute must not be the same twenty times, and may not cost a
rendering each time. So a sound keeps `variations` renderings, its **slots**, and each play
takes one.

| `jitter` field | Range | What differs between slots |
|---|---|---|
| `pitch` | 0 to 12 semitones | every layer's `freq`, together, up or down by up to this |
| `time` | 0 to 0.5 | every time of the sound (`at`, the envelopes, `over`, the jumps' `at`, a vibrato's `after`), together, longer or shorter by up to this share. Rates are not times: `repeat`, and a vibrato's and a tremolo's `rate`, stay as written |
| `filter` | 0 to 12 semitones | every `lowpass` and `highpass`, together |
| `gain` | 0 to 6 dB | each **play** is up to this much quieter; applied in the mix, so it costs no slot |

- Slot `k` of a sound is rendered with a seed that is a hash of the sound's id and `k`. The
  seed gives its jitter draws and its noise. Slot 0 has no jitter: it is the sound as
  written, and the one the golden tests hold (§8.1).
- A sound with `variations` above 1 must have something to vary (a `jitter` of pitch, time,
  or filter, or a noise layer): otherwise the load fails with "every rendering would be the
  same". And a `jitter` must have something to move: its `pitch` needs a layer with `freq`,
  its `filter` a layer with a filter, and all three need `variations` above 1.
- **The jitter is checked at its ends** ("Nothing is clamped"): the load fails if any number,
  with the jitter at either end of its range, leaves its own range, and the error names the
  number and the jitter. (A layer with the least `attack`, 0.0005 s, in a sound whose
  `jitter.time` is 0.1 is refused: a slot could make it 0.00045 s.) A slot's draw then lies
  between two ends that were both accepted.
- **Which slot a play takes** is a hash of the turn's number, the event's place in the turn,
  and the sound's id; if that is the slot the sound last played, the next one. It is never
  core's random numbers, so sound cannot move the simulation and a replay sounds the same.

### 3.5 Limits and mix numbers: data

Two more files in the folder, each required, each number required, each checked against a
ceiling in the code so a typing mistake cannot ask for gigabytes (the particles' limits file
is the model). Every number in this document that is not a range of the vocabulary is in one
of them, and all are provisional until the PR that builds their part measures.

```toml
# assets/data/sounds/limits.toml: what the content may ask for
[limits]
sounds = 256        # sounds in the content (1024)
layers = 4          # layers of one sound (8)
length = 4.0        # seconds of one sound (10)
variations = 8      # slots of one sound (16)
cache_mb = 32       # rendered buffers kept; the least lately played go first (256)
```

```toml
# assets/data/sounds/mix.toml: how it is put together (§4.6, §5, §6)
[loudness]
reference = -18.0   # LUFS every rendering is brought to, before its `gain`
ceiling = -6.0      # dBFS no rendering's peak passes
window = [0.1, 0.4] # seconds: the shortest and longest stretch loudness is measured over

[voices]
count = 24          # sounds at once (64)
steal_fade = 0.008  # seconds a voice that gives way takes to go
render_ms = 2.0     # the game thread's rendering budget a frame

[turn]
plays = 8           # sounds one turn may start
stagger = 0.03      # seconds between two that fall on the same moment

[place]             # §5.4
pan_width = 0.6     # the farthest left or right a sound is put
pan_cells = 20      # cells to the side at which it is that far
distance_db = 0.5   # dB quieter for each cell away
distance_max = 12.0 # and at most this much

[heard.loud]        # §5.4: the three volumes core gives an unseen sound
gain = -3.0
[heard.clear]
gain = -8.0
lowpass = 3000
[heard.faint]
gain = -14.0
lowpass = 1200

[duck]
attack = 0.01
release = 0.4

[limiter]
ceiling = -1.0      # dBFS
lookahead = 0.0015  # seconds
release = 0.08

[reduced]           # §7: the reduced audio setting
priority = 7        # only sounds of at least this priority
plays = 2           # a turn's cap
```

## 4. How a sound is rendered, and what "correct" means

`ascmearc_synth::render(sound, rate, seed) -> Vec<f32>` and the streaming `Voice` under it.
Sample `n` is the moment `t = n / rate`. This section is the specification the tests of §8
hold the code to.

### 4.1 Time, not state

**Every value that changes is computed from `t`, never stepped from the sample before.** A
move's value, the envelope's gain, a jump, the vibrato's and the tremolo's swing are each a
closed formula of the time since the layer began. Control values are computed in `f64`,
samples in `f32`. So:

- the device's rate changes how finely a sound is drawn and nothing else: the same sound at
  44.1 kHz and at 48 kHz has the same length to the sample-period and the same pitch at
  every moment (tested, §8.2);
- there is no division by a stage's length (the sfxr family's `0/0` at an empty stage): a
  stage is found by comparing `t` with the stage's bounds, and the only stages that divide,
  `attack` and `decay`, cannot be zero;
- nothing drifts: there is no accumulated rounding in a slide.

The one thing that is stepped is the oscillator's phase: a 32-bit fixed-point accumulator,
advanced each sample by `freq / rate`. Its pitch is exact to a 2⁻³² share of the rate (no
integer periods, sfxr's quantised pitch), and it wraps by overflow with no branch.

### 4.2 Oscillators: band-limited

A naive square or saw has steps, and a step holds every frequency: those above half the rate
fold back as tones that were never written (aliasing). All the pitched waves are made
band-limited:

- **`saw`, `pulse`**: PolyBLEP (Välimäki and Huovilainen, 2007): the naive wave with a
  two-sample polynomial correction at each step, placed by where in the sample the step
  falls. A pulse is two corrections a cycle, one at each edge; its mean, `2 × duty − 1`, is
  taken off so a thin pulse carries no DC.
- **`triangle`**: the same idea one integral up (PolyBLAMP: the correction of a corner). Not
  an integrated square, which would need a leak that depends on the rate.
- **`sine`**: `libm::sin` of the phase.
- A pitched wave whose pitch nears half the rate fades out between 0.40 and 0.45 of the rate
  and is silent above. With the vocabulary's 16 kHz top and a 44.1 kHz device this never
  happens; it is the definition for a device slower than the game expects, not a clamp of
  the data.

**Noise** is drawn from a generator seeded for the layer (xorshift, from the slot's seed and
the layer's number): never the system's, never core's.

- `white`: a new value each sample, scaled so its power **per hertz** is the same at every
  rate (a higher rate would otherwise spread the same power thinner over the band that is
  heard, and a noise layer would sit lower against a tone at 48 kHz than at 44.1 kHz).
- `pink`, `brown`: white through first-order sections whose corners are fixed in hertz and
  whose coefficients are computed for the rate, so the slope is the same at every rate
  (3 dB and 6 dB an octave, within 1 dB from 40 Hz to 16 kHz: tested).
- `lfsr`, `lfsr_short`: the NES's 15-bit register (feedback from bits 0 and 1; in short mode
  bits 0 and 6), one shift for each tick of the clock `freq`, its output bit as ±1. The
  register is seeded non-zero.
- **A clocked noise is a stepped wave**, and its steps are band-limited the same way as a
  pulse's. The clean form is the default; the folded-over form is `crush_rate`, asked for.

### 4.3 The filter: stable under a moving corner

The topology-preserving (zero-delay-feedback) state-variable filter in the trapezoidal form
(Simper, Cytomic, 2013; Zavalishin, *The Art of VA Filter Design*). With `g = tan(π f / rate)`
and `k = 1 / Q`:

```
a1 = 1 / (1 + g (g + k));  a2 = g a1;  a3 = g a2
v3 = x − s2;  v1 = a1 s1 + a2 v3;  v2 = s2 + a2 s1 + a3 v3
s1 = 2 v1 − s1;  s2 = 2 v2 − s2
low = v2;  high = x − k v1 − v2
```

(Checked against the paper: they are its page 6, "Algorithm: bounded scaling terms", line
for line, with `ic1eq` and `ic2eq` for `s1` and `s2`.) Unlike the textbook biquad it stays
stable while its corner moves every sample, which a `lowpass` move does: with no input, one
step of it never lengthens the state `(s1, s2)`, whatever `g` is, so no sequence of corners
can pump it (`filter.rs` has the argument, and a test). The corner used is the smaller of the
written one and 0.45 of the rate: a low-pass above what the rate can carry passes all the
rate can carry. `Q` is at least 0.5 by the vocabulary. `g` is computed with `libm::tan`. The
`highpass` is a second such filter after the first, at `Q` 0.707.

### 4.4 The envelope and the end

- The gain is a straight rise over `attack`, 1 through `hold`, and over `decay` either a
  straight fall or `(e^(−6.9 u) − e^(−6.9)) / (1 − e^(−6.9))` for `u` from 0 to 1: an
  exponential fall of 60 dB that reaches exactly zero at the end. Both are zero at the
  layer's first and last moment.
- `tremolo` multiplies by `1 − depth × (1 − cos(2π rate t)) / 2`: full at the start, smooth.
- The filters and the DC blocker ring a little past the envelope's end. A rendering is the
  sound's length and 5 ms more, and its last 5 ms are faded by a raised cosine, so **the
  first and the last sample of every buffer are exactly zero**. A voice that starts or runs
  out therefore never clicks, and the mixer needs no fade-in.
- No subnormal numbers are left to slow the processor: a filter's state under 10⁻²⁰ is set
  to zero, and a voice ends with its buffer. The processor's flush-to-zero flag is not
  touched (in Rust that is undefined behaviour).

### 4.5 Rough on purpose, after the clean signal

- `crush_rate`: the layer's value is taken at each tick of a clock at that rate and held.
  It is deliberately naive: the fold-over is the sound. It comes after the band-limited
  oscillator and the filter, so the only aliasing in a rendering is the one a sound asked
  for. (This is sfxr's and bfxr's "bit crush", by its right name.)
- `crush_bits`: `round(x × L) / L` with `L = 2^(bits − 1)`. Zero is a level, so a layer that
  has faded to silence is silent, and adds no DC.
- `drive`: `s(g x)` with `g` the gain in dB and `s` a cubic soft clip: `u − 4u³/27` up to
  `|u| = 3/2`, and ±1 beyond. Like a `tanh` its slope is one at zero and it levels off
  smoothly at ±1; unlike one it is a polynomial, and so is its antiderivative. That lets the
  stage be made **with less aliasing than the curve alone has**, and without one more
  transcendental function to keep bit-exact: each sample is the curve's mean over the
  straight line from the sample before (first-order antiderivative anti-aliasing: Parker,
  Zavalishin, and Le Bivic, DAFx-16). A curve applied sample by sample folds its new
  harmonics back, the one kind of dirt nothing asked for. The mean is a low-pass one sample
  wide, so each harmonic is smaller when it folds, by `sinc(F / rate)` for one at `F`.
  **The aliasing is reduced, not removed: 6 to 15 dB less folds back in all, by the note.**
  A sine pushed 24 dB at 44.1 kHz has all that folds back 15 dB under its fundamental
  through the curve alone and 25 dB through the drive at 3.1 kHz; 11 and 25 dB at 7 kHz; 24
  and 30 dB at 1245 Hz (`rough.rs` has the table; tested).
  **The price**: where the curve is straight that mean is the mean of two samples, so a
  driven layer is half a sample late and loses its top by `cos(π f / rate)`, at any setting:
  1 dB at 7 kHz, 3 dB at 12 kHz, 12 dB at 20 kHz on a 48 kHz device. **The loss follows the
  rate**: a 96 kHz device has the same loss an octave up (1 dB at 14 kHz, 3 dB at 24 kHz,
  so 2 dB at 20 kHz), and a 44.1 kHz one has 17 dB at 20 kHz (tested). Thicker and duller
  is what a drive is for, but how much duller is not the same at every rate. No layer and no
  sound is ever hard-clipped.

**What the rough stages are given.** A full-band noise is the one wave whose size follows
the device's rate: the same power in every hertz (§4.2) is twice the power at 96 kHz, all
the surplus above 20 kHz. §4.6's low-pass takes that off a layer that is only filtered. A
hold or a curve is not linear: given the surplus, it makes something heard of it. The same
crushed white noise was 2.9 dB louder at 96 kHz than at 48 kHz and 5.9 dB at 192 kHz, and a
driven one up to 3.8 dB quieter at 192 kHz. So on a device that carries more than the band
(a rate above 40 kHz), **a full-band noise on its way into `crush_rate` or `drive` goes
through that same low-pass at 20 kHz first, on its own**, and those stages are given the
same noise at every rate. Tested at 44.1, 48, 88.2, 96, and 192 kHz: a crushed white noise,
a crushed pink one, and the crack of §9.2's `hit` are as loud within 0.3 dB, and that crack
against its thock within 0.4 dB. What of such a noise passes those stages unchanged then
meets the sound's low-pass as well: 6 dB down at 20 kHz instead of 3, and at most 0.2 dB
down at 16 kHz. `crush_bits` needs no band limit first: its error is the same size whatever
it rounds.

**What still follows the rate**, after that:

| What | How much | Why |
|---|---|---|
| A driven layer's top | the loss above. A layer driven after a low-pass (§9.2's two uses) has nothing there to lose. A driven full-band noise, which fills the top, shows it most: it keeps 1 to 2 dB more between 8 and 16 kHz on a 96 kHz device than on a 48 kHz one, and reads 0.5 to 1.2 dB louder as its layer makes it (tested: held to 1.5 dB) | the two samples of the mean are the device's |
| What a rough stage folds back | a hold and a rounding make new sound above half the rate. A slower device folds it back; a faster one carries it, and §4.6's low-pass takes it off. A noise crushed at 9 kHz has up to 1 dB less between 8 and 16 kHz, and 3 to 6 dB less between 16 and 20 kHz (some 20 dB under the layer), at 96 or 192 kHz than at 48 kHz. A white noise rounded to 1 bit is 0.8 dB quieter at 192 kHz than at 48 kHz, and within 0.2 dB at 4 bits (both tested) | "deliberately naive": the fold-over is the device's |

**Planned: `drive` at twice the rate.** First-order antiderivative anti-aliasing is usually
run at twice the rate, and that is the planned remedy for both of the drive's debts, the
top it takes and what it still folds back. **It is not built** (decided on #2312): §9.2's
two uses of `drive` follow a low-pass at 1200 Hz and one that ends at 1400 Hz, and lose
nothing that is heard, so it waits for the first bright driven layer.

- The stage runs at twice the device's rate, the mean kept.
- On a 48 kHz device the top's loss falls from 12 dB to 2 dB at 20 kHz and from 3 dB to
  0.7 dB at 12 kHz, and less folds back (a 5 kHz sine pushed 24 dB: 26 dB under its
  fundamental now, 42 dB then).
- The difference between two rates narrows to a quarter: 2.0 dB against 0.5 dB at 20 kHz
  between a 48 and a 96 kHz device. Narrower, not none.
- It costs an up-sampling and a down-sampling half-band filter for each driven layer: a
  fixed state, so the voice still allocates nothing, with a delay of their own and
  coefficients to keep bit-exact.
- **It is to be designed together with the band limit above.** The up-sampling filter can
  be that band limit, and the design then also says what a `crush_rate` is given, and
  whether a hold's and a rounding's fold-over should be the same at every rate too.

### 4.6 The sound: sum, DC, loudness

1. The layers are added, each at its `at`, times its `level`.
2. **The band's top**: on a device that carries more than what is heard (a rate above
   40 kHz), the sum goes through a low-pass at 20 kHz (eighth-order Butterworth: 48 dB an
   octave above). Without it the same sound is another sound at another rate: white noise
   has the same power in every hertz, so a 96 kHz device makes twice as much of it as a
   48 kHz one, all the surplus where nobody hears it, and step 4 would then measure it 3 dB
   louder and turn the whole sound down by as much. With it, a full-band noise that is only
   filtered is as loud at every rate that carries the band (within 0.1 dB at 44.1, 48,
   88.2, 96, and 192 kHz: tested). **The low-pass is not quite the same filter at every
   rate**: every rate is within 0.1 dB of the others up to 16 kHz, and above that a faster
   device keeps less, by up to 1.4 dB (at 19 kHz: 0.1 dB down at 48 kHz, 1.5 dB at
   192 kHz). Its corner is held to 0.45 of the rate, as every corner is (§4.3), and the
   transform bends the axis towards half the rate, which makes the knee sharper there.
   On a 44.1 kHz device that corner is 19 845 Hz: 3 dB down there and 6.3 dB at 20 kHz. (A
   rate just above 40 kHz, which no device opens at, would have its corner at 18 kHz.) The
   layers that are not only filtered are §4.5's: a full-band noise goes through the same
   low-pass before a `crush_rate` or a `drive`, and what those stages still owe the rate is
   listed there.
3. **A DC blocker**, always: a one-pole high-pass at 30 Hz, its coefficient computed for the
   rate. It lets go of a steady offset with a time constant of 5.3 ms, so a rendering of a
   second has no mean to speak of (tested). A buffer cannot be *exactly* without one, though:
   what the blocker still holds when the buffer ends stays in. The mean is at most the
   layers' peak (and what the band's top can make of it, 3.5 times) times 5.3 ms and twice
   the tail, over the buffer's length (tested, over generated sounds): nothing for a long
   sound, and for a 20 ms thud of low noise only that a thud is a thud.
4. **Loudness is made equal.** Peak-normalising, as the sfxr family does, makes a click and a
   drone equally "loud" on paper and wildly unequal to the ear. Each rendering is measured
   as ITU-R BS.1770-5 measures momentary loudness (K-weighting, then the mean square over a
   sliding window) and scaled so its loudest window sits at the mix file's `reference`.
   **The weighting at the device's rate**: the standard prints its two filters' coefficients
   for 48 kHz only and asks other rates for "the same frequency response". At 48 kHz the
   filters are the standard's tables, digit for digit; at any other rate they are fitted to
   the tables' response (`loudness.rs`), within 0.03 dB from 8 kHz up and 0.001 dB from
   32 kHz up. (Only moving each filter's corner to the new rate, the usual way, is 0.29 dB
   off at 8 kHz.) The window is 400 ms, or the sound's length when that is shorter, and
   never under 100 ms: a 20 ms tick measured over 100 ms reads quieter and so is turned up,
   which is roughly what the ear's own integration asks. This rule for short sounds is
   judgement, not a standard; `gain` is the trim for what it gets wrong.
5. If the scaled rendering's peak passes the mix file's `ceiling`, it is scaled down to it.
   (Its loudness is then under the reference by as much: a sound that is mostly one peak,
   such as a crack of noise, sits where its peak lets it, and `gain` is its trim.)
6. The sound's `gain` is applied.

A rendering that is silent (a mod's layer at a clock so low nothing happens) stays silent:
its scale is 0, not a division by its loudness. Silent is a loudest window under 120 dB
below full scale (a mean square of 10⁻¹²). It is reported once in the log, and
`cargo xtask sfx --check` fails on a built-in one.

Phase 1 knows the whole buffer, so steps 4 and 5 are exact. That is one of the reasons for
phase 1.

### 4.7 Bit-exact everywhere

The same sound, rate, and seed give the same bits on macOS, Linux, Windows, and in the
browser. What that takes:

- every transcendental function is `libm`'s pure-Rust one, never the platform's, whose last
  bits differ. Which ones is a short list (`sin`, `cos`, `tan`, `atan`, `exp`, `exp2`, `pow`,
  `log2`, `log10`, and `sqrt`, `floor`, `ceil`, `round`), and both halves are enforced: clippy
  refuses the standard library's own float maths in the crate (`disallowed-methods`), and a
  test refuses a `libm` function that is not on the list (the crate's docs have the table);
- no `mul_add` (a fused multiply-add is exact where the two-step form rounds twice, and is
  not on every target), by the same lint;
- plain IEEE arithmetic in a fixed order: no parallel sums, no "fast math";
- the phase is an integer; the seeds are hashes of ids, not of memory addresses or orders
  of a map.

So a rendering has one right answer, and a test can hold a hash of it (§8.1).

### 4.8 No path to a NaN

The properties the synthesiser guarantees for **every** sound the loader accepts, at every
rate from 8 kHz to 192 kHz and every seed, and which §8.2 tests with generated sounds:
every sample is finite; the first and the last are zero; the buffer's length is the sound's
length and 5 ms, to the sample; the peak is at most the ceiling times the `gain` (to a
sample's rounding); the mean is within the bound of §4.6; no sample is a subnormal; the same
inputs give the same bits. The places a NaN could come from are closed by
construction: no division by a length that can be zero, no square root or logarithm of a
value that can be negative or zero (loudness's logarithm is taken only above the silence
floor), `tan` only below a quarter turn, no unbounded waveform (bfxr's `tan` wave is not in
the vocabulary), and a filter that cannot blow up.

## 5. The event map

### 5.1 Rules

`assets/data/sounds/map.toml` is a list of rules. One file for the whole soundscape, not a
field on each terrain, creature, and spell: the hot content files stay untouched, the whole
map reads top to bottom, and one rule can cover a class (every fire spell) where a field
would be copied.

```toml
[[on]]
event = "spell"
effect = ["fireball", "blaze", "dragon_fire"]   # any of these
phase = "impact"
sound = "fire"

[[on]]
event = "spell"
effect = "lightning_bolt"
phase = "impact"
play = [
  { sound = "lightning_crack" },
  { sound = "thunder_roll", delay = 0.08, delay_per_cell = 0.02 },
]
```

- `event` is a trigger of §5.2; the other fields are its **selectors**, and all must match.
  A selector may be a list: any one of its values matches.
- `sound = "x"` is short for `play = [{ sound = "x" }]`. A `play` entry: `sound`, `delay`
  (seconds, 0 to 2), `delay_per_cell` (seconds for each cell between the player and the
  place, 0 to 0.1: thunder after lightning), `gain` (dB, −24 to 0).
- **The rule with the most selectors wins**; two rules with the same selectors for one
  trigger fail the load, both named. A happening no rule matches is silent, and that is not
  an error: `cargo xtask sfx --map` lists what is and is not covered.
- Every selector's value is checked against the content at load (an effect id, a damage
  type, a terrain or its tag, a creature tag, a trap, a status, a message id, a heard kind),
  and every sound id exists.

### 5.2 The triggers

Everything below is something the player already sees happen or is already told. That is
what makes "never rely on sound alone" hold by construction, and what keeps hidden things
hidden: there is no trigger that reads the world.

| `event` | What the director reads | Selectors |
|---|---|---|
| `step` | `Event::ActorMoved` | `who` (`"player"`, `"other"`), `terrain` (the cell stepped onto: an id or a tag), `creature` (a tag of the mover as the player perceives it) |
| `door` | `DoorOpened`, `DoorClosed`, `DoorKicked`, `DoorBroken` | `act` (`"open"`, `"close"`, `"kick"`, `"break"`), `terrain` |
| `break` | `ChestBroken`, `WallBroken` | `what` (`"chest"`, `"wall"`) |
| `attack` | `Event::Attacked` | `kind` (melee, ranged, thrown, spell), `strike` (`"hit"`, `"critical"`, `"missed"`, `"soaked"`, `"resisted"`: core's `Strike`), `damage` (a damage type), `target` (`"player"`, `"other"`), `creature` (the attacker's tag) |
| `launch` | `Event::Missile` | none at first |
| `death` | `Event::Died` | `who`, `creature` |
| `spell` | `Event::Spell` | `effect` (an id of `effects.toml`; the event carries nothing else of the spell), `shape` (burst, bolt), `phase` (`"cast"`, `"impact"`, `"linger"`) |
| `trap` | `Event::TrapSprung` | `trap` |
| `status` | `Event::Status` of the player's own | `status`, `began` |
| `level` | `Event::LevelChanged` | none |
| `fall` | `Event::FellThroughIce` | none |
| `message` | a line new in the message log this turn, by its message id | `id` |
| `heard` | `PerceptionView::sounds()` | `kind` (a `SoundKind`'s name), `volume` (faint, clear, loud) |
| `ui` | the client's own interface | `act`: `"refused"` (a key that did nothing, an action the game refused), `"move"` (a list's cursor), `"choose"`, `"back"`, `"open"` (a screen), `"more"` |

- `message` is the catch-all the classic roguelikes use (NetHack, Angband, and Crawl map
  messages to sounds): what has no event of its own but is told, such as picking something
  up, takes its sound from its line. It reads ids, never the words, so it works in every
  language.
- The `ui` acts are raised at the interface's choke points (the screen stack, the menu
  helper, the router's "nothing took this key"), not by each screen.
- **`"refused"` is the system beep**, and the heart of the terminal character: the game
  beeps at you as a terminal does.

**The one gap in core.** A sound whose source the player sees is deliberately not in
`PerceptionView::sounds()` ("the player sees what happens"). For most kinds the seen
happening has an event (a step, a door, a blow, a spell). A creature's cry does not (a
howl, a roar, a hiss, a wail, a song, a cackle): the dragon that roars out of sight is
heard, and the one that roars in front of the player would be silent. Closing it takes one
addition to the snapshot: the turn's sounds from sources the player **sees**, with the kind
and the exact cell (both of which the player perceives). It reveals nothing new. It is PR 10
of the plan, approved (question 3 of §13); until it lands seen cries are silent.

### 5.3 When: the presentation's own times

**The director computes no time of its own.** Each play's moment is asked of the module that
animates the happening, so sound and picture cannot drift apart:

| Happening | Its moment |
|---|---|
| a melee blow | the lunge's contact (`ui/blows.rs::lands`) |
| a shot's or a throw's blow, a missile's end | when the missile reaches the cell (`ui/missiles.rs`) |
| a launch | when that missile starts (a turn's missiles fly one after another) |
| a spell's `cast`, `impact`, `linger` | the starts of its timeline's phases (`render/spells.rs`'s `Timeline`); a turn's casts run one after another, and so do their sounds |
| a death | when the blow that caused it lands |
| a level change | with its fade |
| everything else, and every heard sound | when the turn is shown |

- The moments are on the **visual clock**. The schedule holds a request until the frame its
  moment falls in and sends it with the remainder as `delay`, so the engine starts it to the
  sample.
- **New input completes a running turn**, as it completes its motion: what is still waiting
  in the schedule is dropped, except the `alerts` category.
- With the `motion` switch off (or reduced effects) an effect is a still flash and its
  sounds all fall on the turn's start, staggered as below.
- **Turns that are not shown are not heard**: a run or a rest passes many turns in a frame,
  and only the turn the map ends on sounds (and any `alerts` on the way).
- With frozen visual time and in a capture nothing plays.

### 5.4 Where and how loud

For a `spatial` sound, from its cell and the player's:

- **Pan**: `clamp(dx / pan_cells, −1, 1) × pan_width`, `dx` in cells to the right of the
  player. The player is the listener, not the screen's middle, so the pan does not swing
  while the camera eases. At most 0.6: nothing is ever in one ear only.
- **A seen happening** is `distance_db` quieter for each cell away, at most `distance_max`.
  It is not filtered: the player sees it, there is no wall between.
- **A heard sound** takes the gain and the low-pass of its volume (`[heard.faint]`,
  `[heard.clear]`, `[heard.loud]`). Core has already carried the noise round corners and
  through doors and summed it into those three steps; the director uses the step and
  nothing finer, and the rough place, never the true one. Fainter is duller as well as
  quieter, which is what distance and doors do to a sound.
- **The low-pass is rendered, not mixed.** A muffled sound is a buffer of its own: the same
  sound with the synth's own filter over the whole of it (the **muffle class**: none, clear,
  faint). So the mixer does arithmetic only (§6), the desktop and the browser give the same
  samples, and no second filter exists to be kept equal to the first. It costs two more
  buffers for each sound a `heard` rule names.
- A `spatial = false` sound has no pan and no distance.

### 5.5 Bursts

A turn can hold forty events. Left alone that is a machine gun, then a wall of noise.

1. **Cooldown.** A sound that started less than its `cooldown` ago does not start again.
2. **Merging.** Plays of one sound that fall within `stagger` of each other in one turn are
   one play, at the loudest one's gain and place.
3. **Stagger.** Different sounds that fall on the same moment are spread `stagger` (30 ms)
   apart, in the order of their events: the ear hears a quick sequence where it would
   otherwise hear a smear.
4. **The turn's cap.** At most `plays` (8) starts a turn: the highest priorities, then the
   earliest.
5. **Instances and voices** are the mixer's (§6.1).

All five are in the director, a pure function, so a test gives it a turn and reads the list.

## 6. The mixer and the two outputs

### 6.1 Voices

A fixed pool of `count` voices (24), made when the device opens and never grown. A voice is
a buffer, a position in it (negative while its `delay` runs), two gains, a bus, a priority.
When a play arrives and its group is at its `instances`, or the pool is full, a voice gives
way: among the group's (or all), the lowest priority, then the quietest, then the oldest. If
the newcomer's priority is under every candidate's, the newcomer is dropped instead. The
voice that gives way fades over `steal_fade` (8 ms), never cut. `stop` fades them all.

### 6.2 Buses and levels

`voice × its gain × its pan → its category's bus × the bus's gain → the sum × master →
limiter → the device`.

- **Pan** is constant-power: with `θ = (pan + 1) π / 4`, left is `cos θ` and right `sin θ`.
- **Five buses, three rows.** The five categories stay five buses inside the mixer, but the
  player sets three volume rows (§7, question 8):

  | Row | Buses it sets |
  |---|---|
  | Interface | `interface` |
  | Game | `world`, `combat`, `magic` |
  | Alerts | `alerts` |

  The client turns the rows into the five bus gains; the seam and the mixer know only
  buses. Five are kept because ducking (§6.3) holds *the other* buses down, so a thunderclap
  (magic) quietens the world and the fighting without touching an alert, and because a row
  can be split later without touching a sound file. Ambience and music (§15) would add a
  bus each; music would bring its own row.
- The five bus gains and the master come from the settings each frame and are smoothed over
  20 ms, so a slider never zips or clicks.
- **Headroom.** Every rendering sits at the same loudness with its peak under −6 dBFS, and
  the master's default is well under full (§7), so several sounds add up without reaching
  the limiter. It is a guard, not a part of the sound.

### 6.3 Ducking

A play with a `duck` holds the other buses at that gain: down over `attack` (10 ms), back
over `release` (0.4 s) after it starts. A thunderclap makes room for itself and the mix does
not have to be loud to make it big. Off with reduced audio.

### 6.4 The limiter

A look-ahead peak limiter on the stereo sum, both channels by the same gain: the signal is
delayed `lookahead` (1.5 ms), the gain needed to keep the peaks of that window under
`ceiling` (−1 dBFS) is reached by the time the peak comes out and let go over `release`
(80 ms). A signal that never reaches the ceiling comes out bit for bit as it went in,
1.5 ms later. After it, as the last line, the sample is held within ±1: by construction
that never acts, and a test holds that it does not.

### 6.5 The desktop output

`cpal` (CoreAudio, WASAPI, ALSA and through it PipeWire and PulseAudio), behind the engine's
`audio` feature.

- The stream is opened at 48 kHz if the device offers it, else 44.1 kHz, else the device's
  own rate; stereo; 32-bit float where offered (16-bit integer converted in the callback);
  a fixed buffer of 256 frames where the backend allows (ALSA's default can be very large).
- **The callback** takes the commands waiting in the queue, mixes its block, and returns. It
  holds every rule of real-time audio: no allocation and no free (a buffer handed over is a
  `Box` it puts into a table of fixed size; a forgotten one is sent back out through the
  garbage queue for the host's thread to free), no lock, no I/O, no log line, no work whose
  length depends on anything but the block. A test runs it under `assert_no_alloc` (§8.3).
- **No device is not an error**: a machine or a CI runner without one logs a line once, the
  client never gets `AudioOpened`, and the game is silent. A device that fails later
  (unplugged) is closed and the default one opened, with a new `AudioOpened`.
- **Latency.** A play waits for the frame's end (up to one frame), the callback's next block
  (5 ms), the limiter (1.5 ms), and the system's own output (some 5 to 15 ms): 15 to 35 ms.
  The picture of the same frame is itself one or two refreshes away, so they land together.
  The PR that builds the output measures it (a loopback recording, noted in the PR).

### 6.6 The web output

No worklet, no shared memory, no cpal (its web backend runs its callback on the page's main
thread, where a long frame is an underrun). The browser mixes:

```
AudioBufferSourceNode → GainNode → StereoPannerNode → the bus's GainNode
    → the master GainNode → DynamicsCompressorNode → destination
```

- A buffer becomes an `AudioBuffer` of one channel at the context's rate
  (`AudioContext.sampleRate`, which the client was told in `AudioOpened`: never assumed).
- A play is a source node started at `currentTime + delay`: the browser's audio thread
  starts it to the sample, whatever the page's frames are doing.
- **The pool's bookkeeping is shared** with the desktop: the same plain-Rust decision of
  who gives way (§6.1), kept by end times; giving way is a gain ramp and a `stop()`.
- Bus gains, the master, and ducking are `GainNode` ramps. The limiter is the browser's
  compressor set as a limiter. It is not the desktop's limiter sample for sample, and with
  the headroom above it rarely acts: the two platforms' mixes are the same below the
  ceiling and differ only in how an overload is caught.
- **Autoplay.** A browser starts an `AudioContext` suspended and lets it run only after the
  player has acted. The web host makes the context at start, and `resume()`s it inside the
  page's first `keydown` or `pointerdown`: a listener of the host's own on the canvas, for
  this alone (some browsers want the call made inside the gesture's handler; winit delivers
  the key a moment later). `AudioOpened` is sent when the context is running. The game's
  first key is in the main menu, so sound is there before a run begins.
- A hidden page suspends the context and a shown one resumes it; that is the web's "mute
  when unfocused" and is not a setting there.
- It adds `web-sys` features to the engine's wasm table (`AudioContext`, `AudioBuffer`,
  `AudioBufferSourceNode`, `GainNode`, `StereoPannerNode`, `DynamicsCompressorNode`, and
  their bases) and nothing else to the page. Nothing on the startup path touches a file.

## 7. Settings and accessibility

`settings.toml` gains one table. Changes apply live and are written at once, as every
setting.

```toml
[audio]
sound = true           # off: nothing is rendered and nothing plays
master = 60            # percent, 0 to 100, in steps of 10
interface = 100        # each row against the master (§6.2 maps the rows to the buses)
game = 100
alerts = 100
mute_unfocused = true  # desktop: silent while the window is not the active one
mono = false           # the same in both ears: every pan is 0
reduced = false        # reduced audio (below)
```

- **Defaults are modest**: the master at 60 % is 9 dB under full, on top of the headroom of
  §6.2. Percent is turned into gain as `(percent / 100)²`, which the ear hears as an even
  slider; 0 is silence.
- **Reduced audio** is for players whom bursts of sound tire or startle: only sounds of
  priority `[reduced].priority` and up, at most `[reduced].plays` a turn, no ducking, no
  stagger runs. It is not part of the reduced-effects preset (that one is about motion on
  the screen); the two are set apart, as `blood` is.
- **Mono** matters to players with hearing in one ear: place carries no information the map
  does not already show, so nothing is lost.
- **Changing a volume plays the beep** at the new level, so the row answers the hand.
- The rows sit in the settings screen under a "Sound" heading and are changed as the font
  size row is (left and right); their keys are the screen's fixed keys. No command is
  added, so nothing is rebindable and nothing new takes a key.
- `--no-audio` (a launch without sound, whatever the file says) joins the flags in
  `docs/dev/cli.md`.

**Never sound alone.** Every trigger of §5.2 is something the player is shown or told
already, so a player with the sound off, or who cannot hear it, misses no information. The
`◌` markers and the "You hear…" lines stay exactly as they are and stay on whatever the
sound settings say.

**The text**, English and Finnish, in `assets/lang/*/ui/settings_screen.toml` (the screen
cuts a help line longer than its panel; the screen snapshots check both languages):

| Id | English | Finnish |
|---|---|---|
| `sound_heading` | Sound | Ääni |
| `audio_sound` | Sound effects | Äänitehosteet |
| `audio_sound_help` | Synthesised sounds for what you see and hear. | Syntetisoidut äänet sille, mitä näet ja kuulet. |
| `audio_master` | Volume | Äänenvoimakkuus |
| `audio_master_help` | How loud everything is. | Kaikkien äänten voimakkuus. |
| `audio_percent` | {percent:bare} % | {percent:bare} % |
| `audio_interface` | Interface | Käyttöliittymä |
| `audio_interface_help` | Beeps of menus and of keys that do nothing. | Valikoiden ja turhien näppäinten piippaukset. |
| `audio_game` | Game | Peli |
| `audio_game_help` | Steps, doors, blows, spells, and what you hear from out of sight. | Askeleet, ovet, iskut, loitsut ja näkymättömistä kuuluvat äänet. |
| `audio_alerts` | Alerts | Hälytykset |
| `audio_alerts_help` | What you should not miss; these also play in reduced audio. | Äänet, joita ei pidä ohittaa; kuuluvat myös kevyissä äänissä. |
| `audio_mute_unfocused` | Mute in background | Mykistä taustalla |
| `audio_mute_unfocused_help` | Silent while another window is active. | Hiljaa, kun toinen ikkuna on aktiivinen. |
| `audio_mono` | Mono | Mono |
| `audio_mono_help` | The same sound in both ears; nothing is placed left or right. | Sama ääni molemmissa korvissa; mitään ei sijoiteta sivuille. |
| `audio_reduced` | Reduced audio | Kevyet äänet |
| `audio_reduced_help` | Only the most important sounds, and no bursts of them. | Vain tärkeimmät äänet, ei äänirypäitä. |

Three rows, as the owner chose (question 8); a "Music" row joins them if music is made
(§15). ("Kevyet äänet" follows "Kevyet tehosteet", the reduced-effects row.) The sound ids, the
category ids, and the file's keys are not words and are not translated.

## 8. Testing, and how the owner reviews a sound

### 8.1 Golden renders

For every built-in sound, slot 0 at 48 kHz:

- **a hash** of the samples' bits. §4.7 makes it the same on every platform, so one number
  in the repository holds the rendering on the developer's Mac, on CI's Linux, and in the
  browser (the web smoke test logs one sound's hash and the script compares it);
- **an `insta` snapshot of what the numbers say**: length, peak, RMS, loudness, zero
  crossings, spectral centroid, DC. When a hash changes, the snapshot's diff says how the
  sound changed ("the centroid fell 400 Hz: it got duller"), so a reviewer reads a change
  instead of trusting a new hash.

They are updated as the picture goldens are: deliberately, with the change named in the PR,
never to make a failing check pass. They are cheap (text, milliseconds), so unlike a picture
golden every sound has one.

### 8.2 The synthesiser's own tests

- **Aliasing.** A `saw` and a `square` at 3.1 kHz and at 7 kHz, at 44.1 kHz: the energy at
  each frequency that is not a harmonic, measured there (Goertzel), is under a threshold and
  far under the naive oscillator's, which the test also builds, to show the measure works.
- **Rate independence.** Every built-in sound at 44.1, 48, and 96 kHz: the same length to a
  sample-period, loudness within 0.2 dB, spectral centroid within 2 %. A full-band noise
  through `crush_rate` within 0.3 dB up to 192 kHz; one through `drive` within 1.5 dB, the
  drive's own debt (§4.5).
- **Properties** (`proptest`, sounds generated over the whole vocabulary, rates from 8 to
  192 kHz): §4.8's list. And for the loader: every sound it accepts renders; one number
  outside its range is refused with the field named.
- **Each part against its definition**: a pitch at a moment of a move, the envelope's
  values at its corners, the filter's response at its corner and an octave either side, the
  noise slopes, the LFSR's two period lengths (32 767 and 93), `pit`'s divisors, the
  limiter's guarantee (§6.4) over generated input.
- `fundsp` is read as a second opinion while writing (its Simper filters and PolyBLEP); it
  is not a dependency, not even of the tests.

### 8.3 The mixer and the director

- The mixer's callback under **`assert_no_alloc`**, over a script of commands that takes
  every path: buffers in and out, a full pool, giving way, ducking, the limiter working.
- The pool's decisions as plain unit tests: who gives way, the dropped newcomer, the fade.
- **The director** is a pure function: a core test world plays a scripted turn, the director
  turns it into requests, and an `insta` snapshot holds the list (sound, time, pan, gain,
  muffle). One case each for a melee exchange, a volley, a fireball among a crowd (the
  burst rules), a heard patrol behind a door, a run of twenty steps, and reduced audio.
- **No leak**: a test plays the same turn twice, once with an unseen creature acting where
  the player can neither see nor hear it and once without it, and the two request lists are
  equal. And the determinism test that exists for looks (the same run with changed
  presentation data, the same hashes) gains the sound files.
- The settings screen's rows are text snapshots in both languages.

### 8.4 `cargo xtask sfx`

| Command | What it does |
|---|---|
| `cargo xtask sfx [ID...]` | renders the named sounds (or all), every slot, to `target/sfx/`: WAV, mono, 32-bit float (the rendering's own bits, so a file's hash is the rendering's; the browsers and the system players take it). `--from PATH` reads another folder or file of sounds, `--rate HZ` renders at another rate |
| `--sheet` | a PNG for each: the waveform, the spectrogram, and the numbers of §8.1 |
| `--board` | one self-contained `target/sfx/sounds.html`: every sound with a play button, its sheet, and its slots; with `--against REF` a second column of the same sounds as rendered at that commit |
| `--play ID` | plays one through the engine's output (desktop) |
| `--check` | what CI runs: every built-in sound is accepted and renders in every slot at 44.1 and 48 kHz, none is silent, and each rendering keeps §4.8's promises. (The hashes and the snapshots are `cargo test`'s.) |
| `--map` | the event map as a table: each trigger, its rule, its sounds, and what has none |

The WAV writer is forty lines and the spectrogram's transform a small one of xtask's own:
no dependency is added for either.

### 8.5 How the owner reviews a sound on a PR

The owner's rule for pictures (captures posted on the PR, no merge until approved there)
needs an equal for sound. What GitHub does and does not do, checked on 2026-12-01:

- **A WAV or MP3 link to a repository file does not play in the page.** The raw host serves
  it with the right type but as an attachment (`content-disposition: attachment`, measured
  on public files): a click downloads it. It then plays with one keypress in Finder.
- **GitHub plays a video inline only when it was dropped into the comment box** in the
  browser (an upload to its attachment store, which has no API). A video on a branch is a
  link, as `docs/dev/golden.md` already notes of MP4. So turning each sound into an MP4 or
  WebM with a still buys nothing for a comment an agent posts, and would add ffmpeg to the
  tools. Not proposed.
- **Pictures do show inline**, as today.

So a sound PR posts, with `cargo xtask pr-assets push` as it stands (it already uploads any
file and prints links for what is not a picture):

1. **the sheets inline**, before and after side by side (`--table`): the shape of the change
   at a glance, without leaving the page;
2. **the sound board as one link**: `sounds.html`, downloaded and opened, plays every changed
   sound, before and after, from one page. This is the way to listen;
3. the WAVs as links, for a sound to be opened on its own;
4. and the line `gh pr checkout N && cargo xtask sfx --play ID` for hearing it through the
   game's own output, which is the last word.

The first sound PR tries the board on the owner's machine and settles this section by what
actually happened. No page of the merged sounds is made on the game's site (question 6).

## 9. The first sound set

### 9.1 The terminal character

The brief is a sound that is plainly the thing ("noticeably a lightning bolt") and plainly a
machine ("but also a system beep"). The means, all in the vocabulary:

- **The speaker's voice.** The PC speaker and the terminal bell are a square wave from a
  timer chip (the 8253's 1 193 182 Hz over a whole number): one voice, on or off, and pitches
  that step. `wave = "square"` with `pit = true` and a `linear` envelope with short, hard
  edges is that voice. Every sound in the set has it somewhere: it is the set's signature.
- **The console's noise.** The NES's shift register: `lfsr` for hiss with grain,
  `lfsr_short` for the metallic buzz no natural noise has.
- **The converter's teeth.** `crush_rate` and `crush_bits`: the fold-over and the stair-steps
  of cheap digital sound, added to a clean layer.
- **A small palette.** Few layers, few waves, short lengths. PICO-8 and TIC-80 show that a
  tiny vocabulary gives a strong identity; twelve sounds from five waves is the same bet.

**The recipe for "the thing, and a beep"**: one layer says what it is with noise (the crack,
the whoosh, the thud: shaped as the real thing is shaped in time), and one layer says it
again as the speaker would (a square chirp along the same gesture). The first makes it
recognisable; the second makes it ours.

**How much machine.** The dial between "a lightning bolt" and "a system beep" is the level
of the speaker's layer. The default aims at **NES and SNES character** (the owner, question
9): the console's voice is plain in every sound, but it is a game's sound, not a bare PC
speaker. The PR that tunes the lightning posts it at three settings of the dial around that
aim, and the owner picks by ear there; the rest of the set follows the pick.

**Subtle.** The set is short and quiet: nothing but thunder is over half a second, the
player's own steps are the quietest sound in the game, and the mix sits well under full.

### 9.2 The twelve

Every number below is a starting point to be tuned by ear in the PR that adds it; none is a
decision. They are here to show that the vocabulary says what is needed, and each field of
§3 is used by at least one of them.

**1. `beep`** — the system beep: a key that did nothing, an action refused. One square at the
speaker's 880 Hz, 100 ms, hard edges. (Its toml is §3.3.)

**2. `tick`** — a menu's cursor moving: the shortest thing that is still a tone.

```toml
[[sound]]
id = "tick"
category = "interface"
spatial = false
priority = 3
instances = 1
cooldown = 0.03
gain = -6

[[sound.layer]]
wave = "square"
freq = 1760
pit = true
attack = 0.001
hold = 0.006
decay = 0.012
curve = "linear"
lowpass = 5000
```

**3. `step`** — a footfall: a soft thud of filtered noise with a speck of grain. Four slots,
so a walk is not one sound repeated.

```toml
[[sound]]
id = "step"
category = "world"
priority = 2
cooldown = 0.08
gain = -8
variations = 4
jitter = { filter = 4, time = 0.15, gain = 2 }

[[sound.layer]]
wave = "pink"
attack = 0.002
decay = 0.04
lowpass = { from = 900, to = 250 }

[[sound.layer]]
wave = "lfsr_short"
freq = 700
decay = 0.015
level = -14
lowpass = 2000
```

**4. `door`** — a door opening or closing: a low knock from the speaker and a short creak.

```toml
[[sound]]
id = "door"
category = "world"
priority = 4
variations = 3
jitter = { pitch = 2, time = 0.1 }

[[sound.layer]]                 # the knock
wave = "square"
freq = { from = 110, to = 70 }
pit = true
decay = 0.06
lowpass = 600

[[sound.layer]]                 # the creak
wave = "pulse"
duty = { from = 0.2, to = 0.4 }
freq = { from = 180, to = 240 }
vibrato = { depth = 0.6, rate = 18, after = 0 }
at = 0.03
attack = 0.02
decay = 0.09
level = -10
lowpass = 1800
crush_rate = 6000
```

**5. `hit`** — a blow landing: a crack of noise and a falling thock.

```toml
[[sound]]
id = "hit"
category = "combat"
priority = 6
instances = 3
variations = 4
jitter = { pitch = 3, filter = 3, gain = 2 }

[[sound.layer]]
wave = "white"
attack = 0.0005
decay = 0.045
highpass = 400
crush_rate = 9000

[[sound.layer]]
wave = "square"
freq = { from = 190, to = 80, over = 0.03 }
pit = true
decay = 0.05
level = -4
lowpass = 1200
drive = 6
```

**6. `miss`** — a swing through air: noise through a low-pass that opens and shuts.

```toml
[[sound]]
id = "miss"
category = "combat"
priority = 4
gain = -5
variations = 3
jitter = { filter = 4, time = 0.2 }

[[sound.layer]]
wave = "white"
attack = 0.035
decay = 0.07
lowpass = { from = 500, to = 3200 }
resonance = 2.0
highpass = 300
```

**7. `lightning_crack`** — the owner's example. Three layers: the crack (what makes it
lightning), the speaker's falling chirp, rattling (what makes it a beep), and the register's
crackle after it.

```toml
[[sound]]
id = "lightning_crack"
category = "magic"
priority = 8
instances = 2
duck = 4
variations = 3
jitter = { pitch = 2, time = 0.1 }

[[sound.layer]]                 # the crack
wave = "white"
attack = 0.0006                 # not the least, 0.0005: `jitter.time` shortens it (§3.4)
decay = 0.06
highpass = 2000

[[sound.layer]]                 # the arc, as the speaker says it
wave = "square"
freq = { from = 2400, to = 300 }
pit = true
repeat = 25
attack = 0.001
hold = 0.05
decay = 0.16
level = -5
lowpass = 7000

[[sound.layer]]                 # the crackle
wave = "lfsr_short"
freq = { from = 6000, to = 1500 }
at = 0.02
decay = 0.22
tremolo = { depth = 0.8, rate = 31 }
level = -9
highpass = 800
crush_bits = 4
```

**8. `thunder_roll`** — what follows, later the farther the bolt was (the rule of §5.1 delays
it by distance): a long low rumble that wavers, dulled as old hardware would dull it.
(After Farnell's thunder, *Designing Sound*, practical 17: a crack, then a roll.)

```toml
[[sound]]
id = "thunder_roll"
category = "magic"
priority = 5
instances = 1
cooldown = 0.5
variations = 3
jitter = { filter = 3, time = 0.2 }

[[sound.layer]]
wave = "brown"
attack = 0.05
hold = 0.2
decay = 1.1
lowpass = { from = 320, to = 80 }
tremolo = { depth = 0.5, rate = 7 }
crush_rate = 4000

[[sound.layer]]
wave = "triangle"
freq = { from = 62, to = 41 }
attack = 0.08
decay = 0.9
level = -8
```

**9. `fire`** — a fire spell landing: a whoomp that opens, and a crackle that lingers.

```toml
[[sound]]
id = "fire"
category = "magic"
priority = 7
duck = 3
variations = 3
jitter = { filter = 3, time = 0.15 }

[[sound.layer]]                 # the whoomp
wave = "brown"
attack = 0.02
hold = 0.05
decay = 0.3
lowpass = { from = 200, to = 1400, over = 0.08 }
drive = 4

[[sound.layer]]                 # the speaker's rising growl
wave = "square"
freq = { from = 70, to = 140, over = 0.1 }
pit = true
attack = 0.01
decay = 0.18
level = -8
lowpass = 900

[[sound.layer]]                 # the crackle
wave = "lfsr"
freq = 3000
at = 0.05
decay = 0.45
tremolo = { depth = 0.9, rate = 23 }
level = -12
highpass = 1200
```

**10. `frost`** — a frost spell: thin, glassy, climbing in steps, with a breath of hiss.

```toml
[[sound]]
id = "frost"
category = "magic"
priority = 7
variations = 3
jitter = { pitch = 1, time = 0.1 }

[[sound.layer]]                 # the tinkle
wave = "pulse"
duty = 0.12
freq = 2637
pit = true
jumps = [{ at = 0.04, semitones = 7 }, { at = 0.08, semitones = 12 }, { at = 0.12, semitones = 19 }]
attack = 0.001
hold = 0.12
decay = 0.2
highpass = 1500
crush_bits = 5

[[sound.layer]]                 # the glass
wave = "sine"
freq = { from = 3200, to = 4800 }
vibrato = { depth = 0.3, rate = 9, after = 0.05 }
decay = 0.25
level = -10

[[sound.layer]]                 # the breath
wave = "white"
attack = 0.03
decay = 0.15
level = -14
highpass = 6000
```

**11. `pickup`** — picking something up: two notes, a fourth apart, the oldest sound in games.

```toml
[[sound]]
id = "pickup"
category = "world"
spatial = false
priority = 4
instances = 1
gain = -3

[[sound.layer]]
wave = "pulse"
duty = 0.25
freq = 988
pit = true
jumps = [{ at = 0.045, semitones = 5 }]
attack = 0.001
hold = 0.05
decay = 0.1
lowpass = 6000
```

**12. `descend`** — a level change: a slow fall of three notes that closes up as it goes.

```toml
[[sound]]
id = "descend"
category = "alerts"
spatial = false
priority = 9
instances = 1

[[sound.layer]]
wave = "square"
freq = 330
pit = true
jumps = [{ at = 0.12, semitones = -5 }, { at = 0.24, semitones = -12 }]
attack = 0.004
hold = 0.3
decay = 0.2
lowpass = { from = 3000, to = 400 }

[[sound.layer]]
wave = "saw"
freq = { from = 82, to = 55 }
attack = 0.05
decay = 0.45
level = -10
lowpass = 500
```

### 9.3 The first rules

| Trigger | Sound |
|---|---|
| `ui`, `act = "refused"` | `beep` |
| `ui`, `act = "move"` | `tick` |
| `step`, `who = "other"` | `step` |
| `step`, `who = "player"` | `step` at −6 dB (question 2) |
| `door`, `act = "open"` and `"close"` | `door` |
| `attack`, `strike = ["hit", "critical"]` | `hit` |
| `attack`, `strike = "missed"` | `miss` |
| `spell`, `effect = ["fireball", "blaze", "dragon_fire"]`, `phase = "impact"` | `fire` |
| `spell`, `effect = ["frost_ray", "frost_burst"]`, `phase = "impact"` | `frost` |
| `spell`, `effect = "lightning_bolt"`, `phase = "impact"` | `lightning_crack`, then `thunder_roll` by distance |
| `message`, the pick-up line's id | `pickup` |
| `level` | `descend` |
| `heard`, `kind = "footsteps"` | `step` (muffled by its volume) |
| `heard`, `kind = "door_opened"` and `"door_closed"` | `door` |
| `heard`, `kind = "fighting"` | `hit` |
| `heard`, `kind = "thunder"` | `thunder_roll` |

The effect ids and the strikes above are the content's and core's as of this commit; the
pick-up line's id is looked up by the PR that writes the rule. Everything else is silent at first. The set grows by
content PRs, each a few sounds and their rules, each reviewed by ear.

## 10. The plan, in small PRs

Each is one step with its own check, and the game is as it was after each until PR 6, where
the first sound is heard.

| PR | What | How it is verified |
|---|---|---|
| 1 | **The oscillators.** `crates/ascmearc-synth`: the vocabulary's types for a layer's oscillator and envelope, moves, jumps, vibrato, `repeat`, `pit`; PolyBLEP and PolyBLAMP; the noises and the LFSR; the streaming `Voice` and `render`. Used by nothing | the aliasing test; rate independence; the properties; each part against its definition (§8.2); golden hashes of plain waves. `cargo xtask licenses` for `libm` as a direct dependency |
| 2 | **The rest of a sound.** The filter (equations checked against Simper's paper, page named), crush, drive, the sum, the DC blocker, the loudness measure (its coefficients checked against BS.1770 at 48 kHz), variations and jitter, the whole validation. `cargo xtask sfx` with WAV, `--sheet`, `--board`, `--check` | the filter's response; loudness of reference signals against the standard's stated values; the full property test; the loader's refusals, each naming its field |
| 3 | **Sounds in data.** Core's loader for `assets/data/sounds/` (the files, the limits, the mix file, `README.toml`), file blame, not in the fingerprint; the twelve sounds, tuned; their golden hashes and snapshots | **the owner listens**: the sheets and the sound board on the PR (§8.5), which also settles how sound PRs are reviewed. The presentation-determinism test with the sound files changed. `docs/dev/audio.md` begins; `content.md`, `mods.md` |
| 4 | **The mixer and the seam.** `frontend/audio.rs`; the engine's `audio/mix.rs`: the pool, giving way, buses, ducking, the limiter. No device; used by nothing | `assert_no_alloc` over the scripted callback; the pool's unit tests; the limiter's property; the seam's std-only test covers the new file |
| 5 | **The desktop output.** `cpal` and `rtrb` behind the engine's `audio` feature; the queues; `AudioOpened` and `AudioClosed`; no device is silence; `cargo xtask sfx --play`. CI's Linux jobs install ALSA's headers | a tone heard on macOS; the latency measured by loopback and written in the PR; a run with no device (CI) logs one line and goes on; `cargo xtask licenses`, `cargo deny` |
| 6 | **The client's cache and the interface's sounds.** `audio/cache.rs` with time-sliced rendering; the `ui` trigger; the `[audio]` settings, their rows, English and Finnish; `--no-audio`. **The first sound in the game: the beep** | the settings screen's text snapshots; `cargo xtask lang --check --strict fi`; a test that a slow render never passes its frame budget and a late play is dropped; `bench-frames` before and after, sound on and off |
| 7 | **The event map.** `map.toml`, its validation, `cargo xtask sfx --map`; the director and the schedule for the seen triggers, their times from the presentation; the burst rules | the director's snapshots (§8.3); the no-leak test; a clip with the PR for the picture, and the checkout line for the sound |
| 8 | **Heard sounds and spells.** The `heard` trigger, the muffle classes, pan and distance, ducking, `delay_per_cell` | snapshots of a patrol behind a door at three volumes; lightning at 3 and at 20 cells |
| 9 | **The web output.** `audio/web.rs`, the resume on the first gesture, the `web-sys` features | `cargo xtask web-smoke` extended: the context is running after the first key, a sound's hash logged in the page equals the golden, no error in the console; the wasm's size before and after |
| 10 | **Seen cries** (approved, question 3): the snapshot's sounds from seen sources; rules and sounds for the cries | a core test that the list holds only sources the player sees; the no-leak test again |
| 11… | **Sounds**, a few a PR: the rest of the spell effects, traps, deaths, statuses, the creature tags | each by ear on its PR; `--map` shows what is left |

`docs/dev/audio.md` (new), `docs/dev/client.md` ("The frame", the hosts), `settings.md`,
`content.md`, `mods.md`, `cli.md`, and `releases.md` are written in the PRs that change what
they describe; the design document (`spec/`) gains its bullets as the player-facing parts
land, and the wiki's settings page its rows.

## 11. Costs and risks

Estimates; the PR named measures each.

**Code.** The synthesiser about 1500 lines with its validation, and as much again in tests;
core's loader 300; the mixer 500; the desktop output 300; the web output 300; the client's
director, schedule, and cache 800; xtask 500. Nothing is removed: this is all new.

**Dependencies.** `libm` (already in the lockfile, now direct), `rtrb`, and `cpal` with what
it brings on each system (CoreAudio's bindings, the `windows` bindings, `alsa`); `assert_no_alloc` for the tests. All are licensed within `deny.toml`'s list
(MIT, Apache-2.0, BSD-2-Clause), to be confirmed by `cargo deny` in the PRs that add them.
No dependency is added for WAV, FFT, or resampling.

**Rendering time** (PR 2 measures). A layer is some tens of nanoseconds a sample, so a second
of a three-layer sound is on the order of 10 ms to render. The first set is twelve sounds,
about thirty slots and a dozen muffled ones, some fifteen seconds of audio in all: about
150 ms of work, spread over about 75 frames at 2 ms each, done a second or two after the
device opens. At the limits (256 sounds) it is minutes of audio, so the queue then renders
by what the rules of the current place can play; that is a later PR's problem and is named
here so nobody is surprised.

**Memory.** A second of mono at 48 kHz is 192 kB. The first set is about 3 MB; the cache's
cap is 32 MB, held once on each side of the seam only for the moment of handing over (the
samples are moved).

**The frame.** The director runs when a turn is shown, over that turn's events; an idle
frame's audio is the three gains. `bench-frames` in PR 6 holds it to nothing measurable.

**The web build.** The synthesiser and the Web Audio calls: estimated under 100 kB of wasm
before compression against the build's 18 MB. PR 9 prints the difference.

**Risks.**

| Risk | What is done about it |
|---|---|
| Linux needs ALSA's development files to build (`libasound2-dev`): CI, the release job, and a player who installs with `cargo install` | the CI jobs and README's install line gain the package in PR 5; the owner accepted asking it of players (question 7) |
| cpal on some backend refuses the fixed buffer or the rate | the output falls back to the device's own and reports it in the log; the mixer is the same at any block size |
| Browsers differ on resuming the context | the resume is made inside the gesture's handler, the strictest reading; the web smoke test covers Chromium; Safari and Firefox are tried by hand in PR 9 and noted |
| The sounds are simply not liked | PR 3 exists to find that out with twelve sounds and no game code yet. The vocabulary is the cheap part to change before 1.0.0 |
| Loudness for very short sounds is judgement | `gain` is the trim; the board plays the set in a row so an uneven one is heard at once |
| A bit-exact hash breaks on some target | then the design's claim is wrong there and the PR says so: the fallback is the hash on the three tested targets and the snapshot's numbers, within a tolerance, elsewhere |
| The time-sliced render makes the first seconds silent for a sound | the interface's sounds are first in the queue; a play that is not ready is dropped, never late |
| Two timelines (the visual clock and the audio device's) drift | a play is sent in the frame it is due with a delay under one frame, so nothing is scheduled far ahead |

## 12. Where this departs from the research, and what is left out

**Departures**, each a simplification the research's own findings point to:

| The research's sketch | This design | Why |
|---|---|---|
| `slide_oct_s`, `slide_accel_oct_s2`, `freq_min_hz`, `freq_max_hz`, `on_limit`, and a sweep field beside each filter and the duty | one shape, the **move** `{ from, to, over }`, on five fields | a slide can run away and needs limits and a rule at the limit; a move cannot. It is the particles' `{ from, to }`, already in the house style, and a pure function of time (§4.1) |
| per-play seeded variation | **slots** (§3.4) | a seed for each play is a rendering for each play. Slots keep the variety and the cache |
| a per-voice low-pass in the mixer | the **muffle class**, rendered (§5.4) | the mixer stays arithmetic; desktop and web give the same samples; there are only three volumes to serve |
| gain from core's propagated loudness | from the snapshot's three-step `Volume` | the exact loudness is not something the player perceives. The director reads what the marker reads |
| an `engine enforces ≥ 1–3 ms ramps` rule | the ranges of `attack` and `decay`, checked at load | no hidden rule: what is written is what plays, or the load fails |
| `punch`, the flanger (`flanger_ms` and its two fields), `noise_clock_hz` as a field of its own | left out, or folded in (`freq` is a noise's clock) | below |
| a render thread, an LRU "pre-warm at level load" | time-sliced on the game's thread, all sounds queued when the device opens | one mechanism for desktop and web; no thread is added |
| `hound`, `rustfft` | forty lines of WAV, a small transform in xtask | not worth two dependencies |

**Left out of the vocabulary**, with the price of each. The owner's answer (question 4):
none now, and the comb, punch, ring modulation, and echo are planned, with their places
kept (§14). The rule for adding, as for particles: a field comes in with the sound that
needs it, as one line of the render with its range, its property test, and its entry in the
tables.

| Candidate | What it gives | What it costs |
|---|---|---|
| A comb (`comb = { delay, mix }`, the delay a *move*) | metal and glass: a door's clang, a ringing blade; the classic flanger sweep | a delay line with interpolation, about 60 lines; its length must be bounded for the streaming voice |
| `punch` | a blow's first instant louder than its body | one line; a second short layer already does it |
| Ring modulation between two layers | bells, robots | layers stop being independent: the render order becomes a graph |
| An echo (a send in the mixer, or a field of a sound) | caves, great halls; core already knows an echoing room | in the mixer it is state that outlives a voice and a second thing to match on the web; in the synth it lengthens every buffer |
| A curve on a move (ease in, ease out) | a slide that hurries or drags | one field and one formula; nothing in the first set wants it |
| Loops and continuous sounds | rain, a fire burning, a hum | phase 2 (§2.5), or a looped buffer with a seam to hide |
| Per-play pitch | free variation beyond the slots | a resampler in the mixer, the first thing there that can alias |

**Never**: recorded samples, a scripting language for sounds, sound that reads the world
instead of the snapshot, a sound that is the only carrier of a fact.

## 13. The owner's answers

The design was approved on **2026-12-01** ("i approve", on the design's PR, #2300) with an
answer to each question. None is open.

1. **Is sound on for a new player?** Yes, at a master of 60 % (§7). The browser keeps it
   silent until the first key in any case.
2. **The player's own footsteps.** On, the quietest sound in the game (§9.3), judged by ear
   in PR 7.
3. **Seen cries** (§5.2). Yes: core's snapshot gains the turn's sounds from sources the
   player sees, as PR 10.
4. **The candidates of §12.** None now, **but planned**: the comb (with the flanger), punch,
   ring modulation, and echo each have a place kept for them (§14). A move's curve stays as
   the rest of §12: it comes with the sound that needs it.
5. **Ambience and music.** Not now, **but planned**: "they will be synth tracks too" (the
   owner: "perhaps we start composing synth powermetal"). §15 sketches how they fit without
   reshaping phase 1.
6. **Reviewing sound on a PR.** As §8.5: the sheets inline, the sound board to download,
   and the checkout line. No page of the merged sounds on the website.
7. **Linux builds need ALSA's development package.** Accepted; the install line says so
   (PR 5).
8. **Volume rows.** Three: interface, game, alerts (§7), with music added later if it is
   made. The five categories stay as mix buses under them (§6.2).
9. **How much machine?** The default aims at **NES/SNES character**; the owner picks by ear
   on the PR that tunes the lightning (§9.1).

## 14. Planned: four more effects

Not in phase 1 (question 4). Each is placed now so that adding it later is one stage of the
render, not a new shape. Where they go, in the render's order:

```
layer: oscillator → comb → envelope (+ punch) → filter → rough (crush, drive)
sound: layers summed (+ ring) → echo → DC blocker → loudness → ceiling → gain
mixer: unchanged
```

| Effect | Where | Fields | Units and ranges (provisional) |
|---|---|---|---|
| **Comb**, and the flanger as a comb whose delay moves | a layer, after the oscillator and before the envelope | `comb = { delay, feedback, mix }` | `delay` ms, a *move*, 0.1 to 20; `feedback` share, −0.95 to 0.95; `mix` share, 0 to 1 |
| **Punch** | a layer's envelope | `punch = { boost, over }` | `boost` dB, 0 to 12; `over` seconds, 0.001 to 0.1: the gain at the attack's top is `boost` higher and falls back to the envelope over `over` |
| **Ring modulation** | the sum of the layers | `ring = { layer, mix }` on a layer | `layer` the index of an *earlier* layer, 1 to 3; `mix` share, 0 to 1: this layer multiplies that one's output instead of being added to it |
| **Echo** | the sound, after the sum and before the DC blocker | `echo = { delay, feedback, mix, lowpass }` | `delay` seconds, 0.02 to 0.5; `feedback` share, 0 to 0.7; `mix` share, 0 to 1; `lowpass` Hz, 500 to 20000 |

**Why adding one later reshapes nothing:**

- **Each is an optional field, and leaving it out renders bit for bit what renders today.**
  No existing sound changes, and no golden hash moves.
- **Each is a pure function of time and a fixed amount of state**, as §4.1 asks. The comb's
  delay line is bounded by its range (20 ms is 960 samples at 48 kHz), so the streaming
  `Voice` makes it when it is made and never allocates after.
- **The comb sits before the envelope**, so the envelope still sets the layer's length and
  its silent ends (§4.4): a ringing comb is cut by the decay that is already there.
- **Ring modulation may name only an earlier layer.** The layers stay a list rendered in
  order, never a graph; the loader refuses a forward or self reference, naming the field.
- **The echo is rendered, not mixed**, as the muffle is (§5.4). It lengthens a sound, so the
  loader counts its tail (to 60 dB down) against the limits' `length`, and the loudness is
  still measured over the whole buffer (§4.6). The mixer stays arithmetic and the web and
  the desktop still play the same samples. A room's echo (core knows an echoing room) would
  be one more class in the cache key beside the muffle class, its numbers in `mix.toml`, and
  a selector for the rules: a new class, not a new mechanism.
- **The vocabulary's tables, the property test, and the rule for adding** (a field comes in
  with the sound that needs it, §12) are the same for all four.

## 15. Planned: ambience and music

**A sketch, not a commitment.** Out of scope now (question 5), but they will come, and they
will be synth tracks too ("perhaps we start composing synth powermetal"). This section says
how they would fit, so that phase 1 is built leaving room and nothing in it must be undone.
They get a design document of their own when the owner asks for them; every number here is
a guess.

**Streaming voices** (phase 2, §2.5). A track has no end, so it cannot be a buffer. Phase 1
already writes the renderer as a streaming `Voice` that allocates nothing; phase 2 runs
those voices where the audio is made (cpal's callback on the desktop, an `AudioWorklet` on
the web), driven by a **sequencer** beside them that starts and stops voices on the audio
clock, to the sample.

**Tracks are made of the same sounds.** A track names sounds of `assets/data/sounds/` as its
**patches**; there is no second vocabulary. A note plays a patch transposed (every pitch of
its layers, moves and jumps included, times the note's ratio; `pit` still snaps) and holds
it for the note's length (the patch's `hold` stretched). A sketch of the format, tracker-like:

```toml
# assets/data/music/descent.toml (a sketch)
[track]
id = "descent"
bus = "music"          # or "ambience"
tempo = 168            # beats a minute
rows = 4               # rows a beat
order = ["intro", "riff", "riff", "chorus"]
loop_from = 1          # the order's entry it returns to

[[pattern]]
id = "riff"
length = 64            # rows

[[pattern.channel]]
patch = "lead_square"  # a sound id
notes = [
  { row = 0, note = "E4", length = 2 },
  { row = 2, note = "G4", length = 2, level = -3 },
]
```

Patterns, an order list, a fixed number of channels, and a patch for each channel of each
pattern: the shape of the trackers the console musicians used. **Ambience** is the same
format at a slow tempo, plus sparse one-shot sounds (a drip, a creak) the director scatters
in time with presentation randomness, which never reaches the simulation. What plays where
is chosen by rules, as §5's are, from what the player perceives (the place, the weather
shown, danger as the snapshot shows it), never from the world.

**Buses and rows.** Two more buses, `music` and `ambience`. The seam's bus array grows by
two and nothing else changes in it; the mixer already sums any number of buses. Music gets
its own row in the settings (question 8); ambience sits under the game row.

**Transitions.** A track changes on a pattern boundary, or at once with an equal-power
crossfade of a few seconds; a short stinger can play over the music for a moment (a level
change). Sound effects duck music and ambience as they duck one another (§6.3), and alerts
always come through.

**Headroom.** Music is continuous, so it sits under the effects: a track's loudness is
measured over its whole loop as integrated loudness (BS.1770 again, in `cargo xtask sfx`)
and brought to its own `reference` in `mix.toml`, a few dB under the effects'. The limiter
is unchanged; with music always present it would act more often, so its numbers are
measured again then.

**The web.** The worklet loads a module of the synth crate alone (no shared memory, so it
works on GitHub Pages) and receives the tracks' data and its commands (start, stop, change,
crossfade, gains) through its message port; the page's thread never makes a sample. The
context is the one the effects already resumed on the first key. A track short enough to
loop could instead be rendered once into an `AudioBuffer` played with `loop = true`, at the
price of memory (a minute of mono at 48 kHz is 11.5 MB).

**What phase 1 keeps for this**, all already in the design: the streaming `Voice` with no
allocation, sounds that are complete patches, buses as indices behind rows, a mixer that
sums buses, and the web context opened and resumed once. Phase 1 adds nothing for music,
and music would take nothing out of phase 1.
