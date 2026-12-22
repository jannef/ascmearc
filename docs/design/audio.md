# Ascmearc — Sound as data, made by our own synthesiser

Design for #2297, written against `origin/main` at e847397a7 (the game on its own engine).
It is built but for §10's rows 10 and 11, §14, and §15; §10 cut it into small PRs. **Approved by
the owner on 2026-12-01**, with the answers recorded in §13.

**The owner's request** (2026-12-01, binding): "implement audio that is purely data. basically
our own synthesizer that produces appropriate 'terminal inspired' sound effects. Like it's
noticeably a lightning bolt, but also a system beep", and "start the audio design with a
research into best practices. i want a correct and pure implementation".

**The evidence** is the research pass in the first comment of #2297 (the sfxr family read as
code, the DSP literature, real-time audio practice, the web's constraints). This document
takes its recommendations and says where it departs from them (§12). Where the research
marked something unverified, the PR that builds it verifies it against the primary source,
and this document says so at the place.

**Amended on 2026-12-01, on the owner's rule for all audio**, given on the music design
(#2305): "why are you running anything audio related on game thread". The first version of
this document rendered sound buffers on the game's thread, a little each frame. Now **nothing
audio-related runs on the game's thread**: it sends triggers, and immutable data once. Buffers
are rendered, kept, and freed by a **set-up thread** of the engine's audio side (§2.3, §2.6);
on the web the mixer runs in an `AudioWorklet` and a worker renders (§6.6). The same day's
"just make it work with any rate OS requests, and make it work if somebody changes it
mid-flight" is §6.5. `docs/design/music.md` shares the thread, the rings, and the worklet.
A second review of the amendment (on #2305) then settled the range of rates (8 000 to
768 000 Hz, §6.5), the garbage ring's size and rules (§2.6), how a changed device is noticed
(§6.5), and cut PR 6 in two (§10).

**Amended again on 2026-12-01, for stereo.** The owner: "i think we need stereo sound at
least", then **"target mono, stereo and 2.1 (LFE)"** and **"make it work even if it changes
mid game"**. The same day the owner chose the lightning (#2312: "the b5 is pretty good, we can
go with that"), which needs an echo with its repeats thrown to the sides, a room with a
different reflection for each ear, and a feed for a subwoofer. So:

- **Sounds render in stereo where they ask to**, and every other sound stays mono, bit for
  bit as before: a layer's `pan`, an `echo` with a `spread`, a `reverb` with a `width`, and an
  `lfe` send. The echo and the reverb leave §14's "planned" for the vocabulary (§3.1, §4.9),
  with the numbers of the lightning's prototype (#2312, round 2), and a sound may name its
  `seed`, so the noise the owner picked is the noise that ships.
- **A buffer is one or two channels and the LFE feed if it has one**, planar, the same
  whatever the device's layout; its silent end is cut (§2.4, §2.6, §4.9).
- **The mixer places a stereo play** by its pan and its `width` (one 2×2 matrix), sums a left,
  a right, and an LFE channel, and gives them to **whatever channels the device has**: one,
  two, 2.1, or more, with a Speakers setting where the count says too little (§6.2, §6.7, §7).
  A change of the layout mid-game takes the reopening path of §6.5, and keeps the buffers when
  the rate is the same.
- **The web is unchanged in shape**: its worklet runs the same mixer, so it applies the same
  matrix and the same mapping in wasm (§6.6). No node graph.
- **The tests** add a hash for each channel, a centred stereo sound equal to the mono one bit
  for bit, the spread echo against the mono echo, the mapping at 1, 2, 3, and 6 channels with
  exact zeros, a layout changed mid-flight between each pair, and `assert_no_alloc` at each
  count (§8). The plan gains PR 2b (§10).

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
2. Architecture: crates, the data flow, threads, the seam, the cache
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
14. Planned: three more effects
15. Planned: ambience and music

## 1. The shape

Five things, each with one owner:

| Thing | What it is | Who owns it | Where it lives |
|---|---|---|---|
| **Sound** | how one sound is made: up to five layers of numbers, its space (echo, room), its place in the two ears, and how it behaves in the mix | data | `assets/data/sounds/*.toml` |
| **Rule** | which perceived happening plays which sound | data | `assets/data/sounds/map.toml` |
| **Sound set** | every sound of the content and the numbers a rendering needs, as bytes | the client packs it once, when the content is loaded | crosses the seam once |
| **Buffer** | one rendering of a sound at the device's rate: one channel or two, and an LFE feed if the sound has one (§4.9) | the set-up thread makes it, keeps it, and frees it; the audio thread plays it | never on the game's thread (§2.6) |
| **Play** | "that buffer, now, this loud, this far left, this wide" | the client, from the perception snapshot | crosses the seam when it happens |

The synthesiser knows sounds only: numbers in, samples out, a pure function of the sound,
the sample rate, and a seed. The engine knows buffers and plays only: it knows no sound
definition, no rule, no event of the game, and it gets its buffers from a maker the game
registers with it (§2.4). The client is the only place that knows both the game and the
sounds, and it reads the game through the perception snapshot alone. **The client makes no
sample**: it says what should sound.

Sound never feeds the simulation, and the simulation never waits for sound. A machine with
no audio device, a capture, a replay, and `cargo dev-cli` behave exactly as today.

## 2. Architecture

### 2.1 Crates and modules

```
crates/ascmearc-synth   NEW. Plain Rust below core, as ascmearc-lang is. Depends on `libm`
                        (and `serde` behind a feature, for the types' toml form). The
                        vocabulary's types and their validation, the renderer, the loudness
                        measure, the statistics the tests read. No I/O, no clock, no
                        threads, `#![forbid(unsafe_code)]`.
crates/ascmearc-sfx     (since #2427) the game's side of a sound: its place in the mix
                        (category, priority, instances, cooldown, spatial, duck, the play's
                        jitter of gain) beside the synth's `Sound`, the files' form, and
                        `set.rs`: the sound set as bytes, and "buffer n of this set at this
                        rate". The synth's vocabulary keeps none of the mixer's fields.
crates/ascmearc-core    content/sound.rs: loads `assets/data/sounds/` with the rest of the
                        content, validates it (the synth's checks, the cross-references),
                        blames the file. Presentation only: no rule reads it and it is not in
                        the content fingerprint, as effects.toml and the particles are not.
crates/ascmearc         audio/: the director (perception → plays), the schedule, the sound
                        set packed once, the settings' gains; `makers.rs`, the thin wrappers
                        that give the host its makers. The only code that knows both sides.
                        It renders nothing and holds no buffer.
crates/ascmearc-engine  frontend/audio.rs: the seam's audio types (std only, as all the seam).
                        audio/, behind two new features. `audio`: the mixer and its parts
                        (`mix.rs`, the pool, ducking, the limiter, the ramp): plain Rust, no
                        platform, `libm` for the pan and nothing else. `audio-device` (which
                        turns `audio` on): the set-up thread and the cache (`setup.rs`), the
                        rings (`rtrb`), the desktop output (`cpal`), the web output's side
                        of the page (`web.rs`).
crates/ascmearc-worklet the web's audio side as one wasm module: the engine's mixer (the
                        `audio` feature alone: cpal's wasm backend would bring imports the
                        module may not have) and the synth, with plain exports (§6.6). Music
                        adds its cursor to it.
xtask                   sfx: renders the sounds to WAV, sheets, and a sound board for review.
```

**Why a crate of its own for the synthesiser.** Core must name the vocabulary to load it
(a mod's mistake must be a load error that names the mod's file, in the game and in
`cargo dev-cli` alike), and core may not depend on the engine. `xtask` must render sounds
with no window and no GPU. And the web's worker and worklet (§6.6) need a module with the
synthesiser and no game in it. One small crate below core serves all three. One type per thing: core reads the files straight into the synth's types (their
`serde` feature), so there is no second copy of the vocabulary to drift.

**Why the engine gets no synthesiser.** The engine's set-up thread must render buffers, and
the engine must not know a sound. So the game's binary gives the host a **maker** when it
starts (§2.4): a small object that turns "buffer `n` at this rate" into samples, behind a
trait of the seam. The engine calls it on its set-up thread and sees bytes in and samples
out. It stays ignorant of the game and of the vocabulary both.

### 2.2 The data flow

```
core ── Outcome.events, PerceptionView (sounds(), the message log) ──▶ client
                                                                        │
  audio/director.rs   pure: what the player perceived this turn, the presentation's own
                      times, the rules, the mix numbers, the settings
                      → requests { sound, when, pan, width, gain, muffle, slot }
  audio/schedule.rs   holds each request until its moment on the visual clock
  audio/set.rs        (sound, slot, muffle) → a buffer's number; the sound set as bytes, once
                                                                        │
              Frame::audio { params, the sound set (once), plays } ─────▼
engine  audio/setup.rs   the set-up thread: renders each buffer with the game's maker at the
                         device's rate; owns the cache; opens and closes the device
        audio/mix.rs     voice pool, buses, ducking, limiter, the device's channels (§6.7): the
                         same code on both platforms
        audio/device.rs  cpal's callback ◀── plays: a ring from the host's thread
                                         ◀── buffers: a ring from the set-up thread
        audio/web.rs     a worker (the set-up thread's part) and an AudioWorklet (the mixer)
```

- **Seen happenings** are the turn's perceived events (`Outcome.events`, already cut by core
  to what the player perceived). Each plays at the moment its animation shows it (§5.3).
- **Heard happenings** are `PerceptionView::sounds()`: the kind, a rough place, and one of
  three volumes, for sources the player does not see. Never who made them, never the exact
  loudness: the director reads what the `◌` marker reads and nothing more.
- **The interface's own** (a refused key, a menu row, a screen opening) come from the client.

### 2.3 Threads

**Nothing audio-related runs on the game's thread** (the owner). It decides what should sound
and says so; every sample is made, kept, mixed, and freed elsewhere.

| | Desktop | Web |
|---|---|---|
| **The game's thread** | the director and the schedule: what plays, and when. It sends plays and gains, and once the sound set as bytes. It renders nothing, measures nothing, holds no buffer, and frees none | the same, on the page's thread |
| **The set-up thread** | `audio-setup`, the engine's. Opens and closes the device; renders every buffer with the game's maker; owns the cache; hands buffers to the audio thread and frees what comes back. Music's pieces are built here too (`music.md` §11.2) | a dedicated worker: renders the buffers and posts them to the worklet |
| **The audio thread** | cpal's callback: the mixer over buffers it was handed. It allocates nothing, locks nothing, logs nothing, and frees nothing | an `AudioWorklet`: the same mixer, compiled to wasm (§6.6) |
| **Between them** | four lock-free single-producer rings (`rtrb`): **plays and gains** from the host's thread; **buffers** (and music's streams) from the set-up thread; **garbage** back to the set-up thread; and **misses**, the numbers of buffers asked for and not held, back to it too (§2.6) | messages on ports: plays and gains from the page to the worklet; buffers, and music's streams with their commands, from the worker to the worklet (`music.md` §11.4) |

```
game's thread ── Frame::audio ──▶ host ──── plays, gains: a ring ──────────────▶ audio thread
                                    │                                              ▲    │
                                    └─ the sound set, once: a channel ─▶ set-up thread  │
                                                                          │  buffers: a ring
                                                                          └◀── garbage, misses: rings
```

- **A play goes straight to the audio thread.** The host pushes the frame's plays and gains
  into their ring: a few small values, no samples. A play is a trigger; sending one is all the
  game's thread ever does for a sound.
- **The set-up thread sleeps on its channel** and wakes for a message, and at least every
  `[setup].wake` (0.25 s, §3.5) to empty the garbage ring and to look at the system's
  default device (§6.5). It works **in steps**: one block of a buffer's rendering (4096
  frames at the most, §2.4), or one step of a piece's build (`music.md` §11.1). It takes
  its waiting messages between two steps, so nothing sent to it waits longer than a step:
  under a millisecond. (Taking them only between whole buffers would not do: a buffer may be
  ten seconds of sound, which at 768 kHz is seconds of work, and a fade of the music would
  wait for it.)
- **Neither side can make the other wait.** The host's channel to the set-up thread has no
  bound, so a send never blocks. The host reads what comes back (`AudioOpened`,
  `AudioClosed`, a line for the log) with `try_recv`, once a frame. At exit the host asks
  the set-up thread to stop and waits for it for one wake at the most; a set-up thread that
  has not answered by then (a call into the system's audio that hangs) is left behind, and
  the process ends without it.
- **A stalled game thread** (a long frame, a save) cannot glitch a sound that is playing, and
  cannot delay a buffer being made: neither needs it. A stalled set-up thread delays only
  buffers not yet made. Nothing can make the audio thread wait.
- **One thread is added**, and it is not the game's. It starts when the first device opens;
  a run with no device, a capture, and the headless host never start it.

### 2.4 The seam addition

`crates/ascmearc-engine/src/frontend/audio.rs`, under the seam's std-only rule and its test
(the test lists every file of the folder, so `audio.rs` joins its `SOURCES`).

```rust
// client → host, a field of Frame. Plain data: Frame keeps Clone, Debug, Default, PartialEq
pub struct Audio {
    pub params: AudioParams,       // every frame
    pub mix: Option<MixParams>,    // when it changed: the mixer's numbers (§6), from the mix file,
                                   // and what the host needs of the limits (the cap, the counts)
    pub sounds: Option<SoundSet>,  // once, when the content is loaded (and again if it changes)
    pub plays: Vec<Play>,          // sounds that start within this frame
    pub streams: Vec<StreamCommand>, // music: `music.md` §11.1
    pub stop: bool,                // fade every buffer voice out now (the run was left);
                                   // a stream is stopped by its own command
}
pub struct AudioParams {
    pub master: f32, pub buses: [f32; BUSES], pub mute_unfocused: bool,
    pub speakers: Speakers,  // the Speakers setting (§6.7, §7)
}
pub enum Speakers { Auto, Mono, Stereo, TwoOne, Quad, FiveOne, SevenOne }
/// Every sound, as bytes the host does not read. Immutable; handed over once.
pub struct SoundSet { pub kind: u16, pub bytes: Arc<[u8]> }
pub struct Play {
    pub buffer: u32,         // which buffer of the set: its number in the set's order
    pub delay: f32,          // seconds after this frame, under one frame long
    pub gain: f32,           // linear
    pub pan: f32,            // −1 left to 1 right
    pub width: f32,          // 0 to 1: how much of a stereo buffer's two ears are kept apart
                             // (§6.2). A mono buffer has nothing to widen
    pub bus: u8,             // the category
    pub priority: u8,
    pub group: u32,          // the sound: what `instances` counts
    pub instances: u8,       // the most of this group at once
    pub duck: f32,           // linear gain the other buses are held at while it starts
}

/// Renders buffers. Given to the host by the game when the host starts; lives on the set-up
/// thread (on the web: its code is in the worker's module) and is called nowhere else.
pub trait BufferMaker: Send {
    /// Takes a sound set; says how many buffers it has.
    fn load(&mut self, bytes: &[u8]) -> Result<u32, String>;
    /// Begins buffer `n` of the set at this rate. `false`: the set has no such buffer.
    fn begin(&mut self, buffer: u32, rate: u32) -> bool;
    /// The next step of the buffer begun: at most 4096 frames of rendering, or of the
    /// measuring and scaling that follow it (§4.6). `Done` is the whole buffer.
    fn step(&mut self) -> Step<Buffer>;
}
/// What one step of a maker's work says (music's `StreamMaker` steps too).
pub enum Step<T> { More, Done(T), Failed(String) }
/// One rendering, planar: each channel's frames in turn, then the LFE feed's. Its channels
/// are the sound's (§4.9), never the device's: the mixer places them (§6.2, §6.7).
pub struct Buffer {
    pub channels: u8,        // 1 or 2
    pub lfe: bool,           // a last plane: the feed for a subwoofer
    pub samples: Vec<f32>,   // (channels + lfe) × the frames
}

// host → client, two new InputEvents
AudioOpened { rate: u32 }    // a device is open, at this rate
AudioClosed                  // there is none (now)
```

- **No samples cross the seam, in either direction.** The first version sent rendered
  buffers in the frame; now the frame carries the set once (one `Arc`: a reference count) and
  plays. `Arc<[u8]>` is `Clone`, `Debug`, and `PartialEq`, so `Frame`'s derives stand.
- **A buffer has a number, not a name.** The set lists its buffers in order: for each sound,
  each variation slot (§3.4), each muffle class (§5.4). The client that packed the set has
  the same list, so `(sound, slot, class)` is an index on both sides, and the engine needs no
  key it would have to understand. The order is also the order of rendering: the interface's
  sounds first, then the sounds the rules name.
- **The maker is given to the host when it starts**, with the stream makers of `music.md`
  §11.1: `host::window::run` takes them from the game's binary. `crates/ascmearc`'s
  `audio/makers.rs` wraps `ascmearc_sfx::set` (in the synth until #2427) in the trait: a
  dozen lines. On the web the
  host is given the audio module's address instead (§6.6), and the same `set` code is inside
  it.
- **A maker works in steps**, so that the set-up thread can take a message between two
  (§2.3). A step is bounded by a number of frames, not by a sound: under a millisecond.
- **`AudioOpened` and `AudioClosed` are news, not requests.** The client learns whether
  there is sound (it sends the set after the first `AudioOpened`, and nothing before). It
  does not render for a rate, re-send anything when a device changes, or keep anything per
  device: the host does all of that (§2.6, §6.5).
- **Linear gains and plain numbers cross**, so the engine needs no decibel, no category
  name, and no setting. Mono is the client's (it sends `pan = 0` and `width = 0`), and so is
  every rule of §5. The Speakers setting is the one setting the host reads as a setting,
  because only the host knows the device it describes (§6.7).
- **The engine trusts nothing**: a play that names no buffer it holds, or carries a number
  that is not finite, plays nothing.
- **Focus is the host's.** The seam has no "focus gained" event and gains none: the client
  says `mute_unfocused`, and the host, which knows its window, fades the master out and in.
- The headless host (captures, the frame benchmark) ignores the field and sends no
  `AudioOpened`, so a capture's client never sends a set and no thread is started.

### 2.5 Buffers now, streams with music

**Every effect is a buffer rendered beforehand**, by the set-up thread. A buffer is the
sound, its variation slot (§3.4), and its muffle class (§5.4), at the device's rate. The
audio thread only adds samples together, so it is safe by construction, and a whole buffer is
known before it plays, so its loudness is measured exactly (§4.6).

- **When the device opens and the set is loaded, every buffer is rendered**, in the set's
  order, and handed to the audio thread as it is finished. §11 estimates the first set at
  150 ms of work: on its own thread that is the first 150 ms after the device opens, not
  seventy-five frames.
- **A play whose buffer is not there yet is not played**: a late sound is dropped, never
  played late. The interface's sounds are first in the order, so the menu has them before a
  key can be pressed.
- **No frame pays for a sound.** There is no rendering budget of the frame, because no
  frame renders.

**Streaming voices** are for sounds with no end, which cannot be buffers: music first
(`docs/design/music.md`, which specifies them: a stream made on the set-up thread and played
by the audio thread, and on the web inside the same worklet), ambience later (§15). The
renderer is written from the first PR as a streaming `Voice` that fills blocks and allocates
nothing, and a buffer's rendering is a loop over it.

### 2.6 The cache: where a buffer lives and dies

| | |
|---|---|
| **Made** | by the set-up thread, with the maker, as `Arc<[f32]>` of planes beside its count of channels and its LFE flag (the seam's `Buffer`, §2.4) |
| **Kept** | twice by reference: the set-up thread's table (`buffer number → Arc`), and the mixer's table on the audio thread. The mixer's table has a fixed size, made with the mixer: the ceiling of the limits' `buffers` (§3.5), so any set the loader accepts fits. A voice plays by the mixer's table. **The set-up thread's reference is always the last to go**: it keeps its own until the mixer's has come back |
| **Handed over** | on the buffer ring, a pointer. The audio thread puts it in its table: no allocation. The set-up thread hands over a buffer under a number only when the one it handed over before under that number has come back |
| **Bounded** | by `cache_mb` (`limits.toml`): megabytes at 48 000 Hz, every plane counted (a stereo buffer with an LFE feed is three times its mono length), scaled with the device's rate, so it is a cap on seconds of sound and the same sounds are held at every rate. Rendering in the set's order stops at the cap. A play of a buffer not held is dropped, and the mixer **reports the miss** (below); the set-up thread then renders it, forgetting from the **end** of the order to make room. The first set is a tenth of the cap, so this is a rule for mods |
| **Forgotten** | the set-up thread sends `Forget(n)` on the buffer ring. The audio thread takes the reference out of its table once no voice is reading it, and puts it on the garbage ring |
| **Freed** | by the set-up thread, when it empties the garbage ring and drops its own reference with it. **Never on the audio thread, and never on the game's** |

**The garbage ring** is the only door memory leaves the audio thread by, for the effects'
buffers and for music's streams alike. So it has rules:

| Question | Answer |
|---|---|
| What is on it | owned things only, each with its name: a buffer with its number; a stream with its slot, its serial, and how it left (`music.md` §11.2). Never a bare number |
| Its size | fixed when the mixer is made: the buffer table's size, two for each stream slot at the slots' ceiling, and sixteen more. That is everything the audio side can hold at once: the set-up thread hands over one buffer a number, and the mixer keeps two streams a slot (`music.md` §11.3) |
| Can it be full | not by that count, even if the set-up thread never woke: what the audio side holds, and what it has put on the ring, are together never more than the ring's size. The next row is there so that a mistake in the count cannot become a free on the audio thread |
| If an item cannot be put on it | **it stays where it is**, marked as leaving: it does not sound, it cannot be played, and nothing is taken into its place. It is offered again at the next block. Nothing is ever dropped in place |
| When the device closes | the callback's state (the mixer, and its ends of the rings) has a `Drop`. It calls `Mixer::let_go()` until the mixer holds nothing, moves each thing onto the ring, and lets its ends of the rings go. By the size above everything fits, on whatever thread cpal runs the `Drop`. If something still could not be pushed (the count was wrong): a buffer's reference is simply dropped, which frees nothing, because the set-up thread's is the last; and a stream is **leaked and counted**, never freed on a thread we do not know. A test holds that count at zero |
| How the set-up thread knows it has everything | its end of the ring says when the audio side's end is gone. Until then it keeps every reference of its own. Then it empties the ring, drops its own ends (what the audio thread had not taken from the buffer ring is freed there, on the set-up thread), and only then its table |
| Commands the audio thread never took | they were in the set-up thread's own ring, and are dropped with it as the row above says. For music the set-up thread's shadow of each slot is the truth (`music.md` §11.2) |

**A miss is not garbage.** Plays come from the game's thread at any rate, and a miss is a
number, not memory. So misses have a small ring of their own (64 numbers), and each entry of
the mixer's table has a "reported" bit: a missing buffer is reported once, not once a play.
If that ring is full the report is dropped and the bit left clear, so the next play of that
buffer reports it again. Nothing that must be freed ever waits behind a report.

- **A device or a rate that changes** (§6.5). Buffers are for one rate. When the device
  closes, everything the mixer holds goes out by the garbage ring, as the table says, and
  the cache is emptied. When a device opens, at whatever rate, music is resumed first
  (`music.md` §11.6) and then the whole set is rendered again in order, from the bytes the
  set-up thread kept. **The client does nothing.** A one-shot that was sounding at that
  moment is lost (it is a fraction of a second), and a play that arrives before its buffer
  is ready again is dropped, as at start.
- **A layout that changes and a rate that does not** (headphones out, a 2.1 system in, at
  the same 48 000 Hz) takes the same reopening, with one difference: **the cache is kept**.
  A buffer holds the sound's channels, not the device's (§2.4), so it is still right; the
  set-up thread hands its buffers to the new mixer again, in the set's order, and renders
  nothing. Only a changed rate empties the cache.
- **A new sound set** (the content changed) replaces the old: every buffer is forgotten by
  the path above, and the new set is rendered.
- **On the web** the worker renders and *transfers* each buffer to the worklet, keeping
  nothing; the worklet holds them in a fixed region of its memory, sized by the cap at the
  context's rate, where forgetting frees a place and nothing is ever returned to a system
  (§6.6). There is no ring there: the mixer's handles are places of
  that region (it is generic over them, `music.md` §11.3), and what it lets go is taken by
  the worklet's own code between two blocks.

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
| `seed` | text | | the `id` | the name its slots' seeds are hashed from (§3.4), in place of the `id`: a sound renamed, or tuned from a prototype, keeps the noise the owner picked |
| `echo` | table, below | | none | the sum repeats, each repeat duller (§4.9) |
| `reverb` | table, below | | none | the sum, and its echo, in a small room (§4.9) |
| `lfe` | dB | −24 to 6 | none | a feed for the subwoofer: the sound's low end, below `mix.toml`'s `[lfe].crossover`, at this level against the sound (§4.9, §6.7) |
| `layer` | 1 to 5 `[[sound.layer]]` | | required | what is heard, added together. At most the limits' `layers` |

A sound's length is its longest layer's end and the tails of its echo and its room (§4.9).
It is at most the limits' `length` (8 s).

**The space.** Both are the sound's, after its layers are added; both are rendered into the
buffer (§4.9), never mixed.

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `echo.delay` | seconds | 0.02 to 0.5 | required | the first repeat comes this long after the sound, and each after it as long again |
| `echo.feedback` | share | 0 to 0.7 | required | each repeat after the first is this share of the one before |
| `echo.mix` | share | 0 to 1 | required | the first repeat's share of the sound |
| `echo.lowpass` | Hz | 400 to 20000 | required | each repeat goes through a one-pole low-pass at this corner, so each is duller than the last |
| `echo.spread` | share | −1 to 1 | 0 | how far the repeats are thrown to the sides: odd ones to one side and even ones to the other, a ping-pong. Above 0 the first repeat goes left, below 0 right. Not 0: the sound is stereo |
| `reverb.size` | share | 0.5 to 3 | required | the room's delays, times those of a small room (1: combs of 25 to 37 ms) |
| `reverb.decay` | seconds | 0.1 to 4 | required | the room's answer is 60 dB down after this long |
| `reverb.damp` | Hz | 200 to 20000 | required | what is above this dies faster in the room |
| `reverb.mix` | share | 0 to 2 | required | the room's answer to a click carries this share of the click's energy |
| `reverb.width` | share | 0 to 1 | 0 | 0: one room, the same in both ears. Above 0: a second room of other lengths for the right ear, and each ear hears this much more of its own room than of the other's (1: each its own). Not 0: the sound is stereo |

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

**The place.**

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `pan` | share | −1 to 1 | 0 | where the layer sits in the sound's two ears, −1 left to 1 right, at constant power (§4.9). Not 0: the sound is stereo. Where the sound is in the game is the mixer's (§5.4); this is where the layer is inside the sound |

That is the whole vocabulary: a sound's `id` and 14 fields (and the echo's 5 and the room's
5), a layer's 21. §14 says where three more effects would go when a sound needs them.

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

- Slot `k` of a sound is rendered with a seed that is a hash of the sound's id (or its
  `seed`, when it names one) and `k`. The seed gives its jitter draws and its noise. Slot 0 has no jitter: it is the sound as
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
layers = 5          # layers of one sound (8). Five: the lightning's (§9.2)
length = 8.0        # seconds of one sound, its echo's and room's tails counted (10). The
                    # lightning is 6.0 before its silent end is cut (§4.9)
variations = 8      # slots of one sound (16)
buffers = 2048      # buffers of one set: sounds × their slots × their muffle classes (4096)
cache_mb = 32       # rendered buffers kept, in the set's order, counted at 48 000 Hz and
                    # scaled with the device's rate (256). §2.6
```

```toml
# assets/data/sounds/mix.toml: how it is put together (§4.6, §5, §6)
[loudness]
reference = -18.0   # LUFS every rendering is brought to, before its `gain`
ceiling = -6.0      # dBFS no rendering's peak passes
window = [0.1, 0.4] # seconds: the shortest and longest stretch loudness is measured over
trim = -66.0        # dB under the rendering's peak: the end quieter than this is cut (§4.9)

[lfe]               # §4.9, §6.7
crossover = 120.0   # Hz (40 to 250): what is below it goes to the subwoofer's feed

[voices]
count = 24          # sounds at once (64)
steal_fade = 0.008  # seconds a voice that gives way takes to go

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

[levels]
smooth = 0.02       # seconds a bus's or the master's gain takes to arrive (§6.2)

[duck]
attack = 0.01
release = 0.4
spares = ["alerts"] # the buses a duck never holds down (§6.2, §6.3)

[limiter]
ceiling = -1.0      # dBFS
lookahead = 0.0015  # seconds
release = 0.08

[reduced]           # §7: the reduced audio setting
priority = 7        # only sounds of at least this priority
plays = 2           # a turn's cap

[setup]
wake = 0.25         # seconds between the set-up thread's wakes, and the longest the host
                    # waits for it at exit (§2.3)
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
  polynomial correction at each step, reaching 1/48 000 s either side of it (one sample on a
  48 kHz device, at least one on any, at most half a cycle: §4.5), placed by where between
  two samples the step falls. A pulse is two corrections a cycle, one at each edge; its mean, `2 × duty − 1`, is
  taken off so a thin pulse carries no DC.
- **`triangle`**: the same idea one integral up (PolyBLAMP: the correction of a corner). Not
  an integrated square, which would need a leak that depends on the rate.
- **`sine`**: the synthesiser's one sine (`osc.rs`), for the wave, a bank's partials, and the
  vibrato, tremolo, and a player's drift: a quarter-wave table of `libm::sin` at 1024 steps,
  made at build time and read with a straight line between two points, of a phase in turns
  whose whole table steps wrap (exactly: never a large angle reduced). Off
  `libm::sin` by at most 2.9e-7 (−131 dB), far under hearing, and the same bits everywhere
  (#3568).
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
  layer's first and last moment. The exponential is a table of `libm::exp` at every 256th of
  `u`, made at build time, times the series of `e^−y` to `y⁴` for the rest of the way: off by
  at most 1.2e-10 and still falling everywhere.
- `tremolo` multiplies by `1 − depth × (1 − cos(2π rate t)) / 2`: full at the start, smooth.
- The filters and the DC blocker ring a little past the envelope's end. A rendering is the
  sound's length and 5 ms more, and its last 5 ms are faded by a raised cosine, so **the
  first and the last sample of every buffer are exactly zero**. A voice that starts or runs
  out therefore never clicks, and the mixer needs no fade-in.
- No subnormal numbers are left to slow the processor: a filter's state under 10⁻²⁰ is set
  to zero, a voice writes a sample smaller than 10⁻²⁰ as zero, and a voice ends with its
  buffer. The processor's flush-to-zero flag is not touched (in Rust that is undefined
  behaviour, and wasm has no such flag, so the bits would part). `music.md` §9.3 has the
  whole argument, for voices that sound for minutes; PR 2 tests a filter's ring-down (§8.2).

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
  straight line from the input 1/48 000 s before (first-order antiderivative anti-aliasing: Parker,
  Zavalishin, and Le Bivic, DAFx-16). A curve applied sample by sample folds its new
  harmonics back, the one kind of dirt nothing asked for. The mean is a low-pass 1/48 000 s
  wide, so each harmonic is smaller when it folds, by `sinc(F / 48 000)` for one at `F`.
  **The aliasing is reduced, not removed: 5 to 13 dB less folds back in all, by the note.**
  A sine pushed 24 dB at 44.1 kHz has all that folds back 15 dB under its fundamental
  through the curve alone and 24 dB through the drive at 3.1 kHz; 11 and 23 dB at 7 kHz; 24
  and 29 dB at 1245 Hz (`rough.rs` has the table; tested).
  **The price**: where the curve is straight that mean is the mean of the line's two ends,
  so a driven layer is late by half the line and loses its top by `cos(π f / 48 000)`, at
  any setting: 1 dB at 7 kHz, 3 dB at 12 kHz, 12 dB at 20 kHz. **The line spans a fixed
  time, 1/48 000 s, at every rate** (#2297 PR 3b): the sample before on a 48 kHz device, two
  back on a 96 kHz one, and read between two samples by a cubic elsewhere, so the loss is
  the same on every device (tested: exact where the span is whole samples, within 0.5 dB to
  16 kHz between them). When the line was one sample at every rate, the loss followed the
  rate, and the lightning's driven crack was 26 % brighter and 1 dB louder at 96 kHz. A
  step's PolyBLEP correction (§4.2) spans the same 1/48 000 s, at least one sample, for the
  same reason. Thicker and duller is what a drive is for. No layer and no sound is ever
  hard-clipped.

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
- (The difference between two rates is gone already: the mean spans a fixed time, above.)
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

A sound with an echo, a room, a panned layer, or an LFE feed has more stages between these
steps, and a stereo sound is measured over both ears: §4.9 has the whole order. A sound with
none of them is rendered exactly as this section says.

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
  of a map;
- the same holds outside the synthesiser wherever a sample is made: the mixer's one pair of
  transcendental calls (the pan's `cos` and `sin`, §6.2) is `libm`'s, and the guard that
  reads the sources for anything else covers the engine's `audio/` and the worklet crate as
  it covers the synth (`music.md` §14).

So a rendering has one right answer, and a test can hold a hash of it (§8.1).

### 4.8 No path to a NaN

The properties the synthesiser guarantees for **every** sound the loader accepts, at every
rate from 8 kHz to 768 kHz (§6.5) and every seed, and which §8.2 tests with generated sounds:
every sample of every channel is finite; the first and the last of each are zero; the
buffer's length is the sound's length and 5 ms, to the sample (for a sound with an echo or a
room, at most that: §4.9's trim); the peak is at most the ceiling times the `gain` (to a
sample's rounding; for a stereo sound, of either ear with the LFE feed added); the mean of
each channel is within the bound of §4.6; no sample is a subnormal; the same inputs give the
same bits. The places a NaN could come from are closed by
construction: no division by a length that can be zero, no square root or logarithm of a
value that can be negative or zero (loudness's logarithm is taken only above the silence
floor), `tan` only below a quarter turn, no unbounded waveform (bfxr's `tan` wave is not in
the vocabulary), and a filter that cannot blow up.

### 4.9 Space and stereo

**What makes a sound stereo.** A layer's `pan`, an echo's `spread`, or a room's `width` that
is not 0. Such a sound renders two channels, left and right; every other sound renders one,
**bit for bit as it did before stereo existed**, and its golden hash does not move. An `lfe`
adds a plane of its own to either kind (a mono sound with a feed is one channel and the feed).

**The order**, for the whole sound:

```
layers, each at its pan ─▶ summed into L and R (or the one channel)
  ─▶ echo (spread: two lines)  ─▶ room (width: a second room)
  ─▶ the band's top and the DC blocker, each channel its own  ─▶ the tail's fade
  ─▶ the LFE feed, taken from the mean of L and R, faded by the same fade
  ─▶ loudness and ceiling over the ears, the feed folded in  ─▶ the trim of the silent end
```

(The band's top is audio PR 2's 20 kHz low-pass on the sum, #2312.)

- **A layer's pan** gives it two gains, `√2 cos θ` and `√2 sin θ` with `θ = (pan + 1) π / 4`,
  by `libm`, and exactly 1 and 1 at `pan = 0`: constant power, and a centred layer is the
  same samples in both ears as in a mono sound. Each ear's sum is formed in the layers'
  order, as the mono sum is.
- **The echo** is a delay line of `delay` seconds (whole samples at the rate) with a one-pole
  low-pass at `lowpass` in its feedback: `y[n] = lp(x[n − d] + feedback × y[n − d])`, and the
  sound gains `mix × y`. Its tail, counted in the sound's length, is `delay` times the
  repeats it takes to fall 60 dB under the sound: `1 + ⌈log10(0.001 / mix) / log10(feedback)⌉`
  (one repeat when `feedback` is 0).
- **The spread** cuts that line in two: the first holds the odd repeats and feeds the
  second, which holds the even ones and feeds the first. Their sum is the mono echo, repeat
  for repeat. The odd ones go to one side and the even ones to the other by the pair `near`,
  `far` = `√2 cos φ`, `√2 sin φ` with `φ = (1 − |spread|) π / 4` (both 1 at 0, √2 and 0 at
  1), so the echo's energy over the two ears does not depend on the spread. The line is fed
  the mean of the two ears; the dry sound stays where its layers put it.
- **The room** is Schroeder's and Moorer's: six feedback combs in parallel, each with a
  one-pole low-pass at `damp` in its loop, then three all-passes in series (gain 0.5). The
  combs' delays at `size` 1 are 25.31, 26.94, 28.96, 30.75, 33.81, and 36.67 ms; the
  all-passes' 12.61, 7.73, and 5.10 ms; each times `size`, in whole samples. **A comb's
  feedback is worked out from the delay it really got**, `10^(−3 × delay / decay)`, so the
  room takes `decay` to fall 60 dB at every rate. The answer is scaled by `mix` over the root
  of the combs' summed energy, `Σ 1 / (1 − feedback²)`, and added to the sound; it is fed the
  mean of the two ears. Its tail, counted in the length, is `decay`.
- **The width** adds a second room for the right ear with other lengths in the same
  neighbourhood (combs 26.17, 27.89, 29.53, 31.83, 34.69, 35.93 ms; all-passes 11.93, 8.11,
  4.67 ms), fed the same signal, so the two never agree. Each ear takes `own × √½` of its
  room and `other × √½` of the other's, `own`, `other` the pair above at `width`. At
  `width = 0` there is one room and both ears hear it.
- **The band's top and the DC blocker** run on each channel with their own state.
- **The LFE feed** is the mean of L and R after the DC blocker, through a low-pass at
  `[lfe].crossover` of 24 dB an octave (two second-order Butterworth sections at that corner,
  a Linkwitz-Riley slope, `g` by `libm::tan`), times the sound's `lfe` in dB, and faded by the
  tail's fade, so its first and last samples are zero too. **The ears keep their lows**: the
  feed is added to what a subwoofer plays, not taken out of the speakers (§6.7 folds it back
  where there is no subwoofer).
- **Loudness** (§4.6, steps 3 to 5) is taken over what a listener with no subwoofer hears:
  each ear with the feed added. A stereo rendering's measure is the mean of the two ears'
  K-weighted powers (BS.1770's sum of two channels, less 3.01 dB), so the same samples in
  both ears read what they read as one channel; the ceiling is the larger ear's peak, feed
  added. One scale is applied to every plane.
- **The trim.** An echo's and a room's tails are counted in full, to 60 dB down, and much
  of that is silence: the lightning is 6.0 s of buffer, and 3.2 s of it is above the trim. So after the
  loudness step the rendering is cut 5 ms after the last sample, in any plane, whose size is
  above the peak less `[loudness].trim` (66 dB), and those 5 ms are faded by the same raised
  cosine as the tail (§4.4): the last sample is still exactly zero. The lightning's buffer
  falls from 3.45 MB to 1.86 MB at 48 kHz (measured, PR 2b). Only a sound with an echo or a room is
  trimmed: every other sound's length is its layers' and is left exactly as it was.

**The delay lines are made with the voice.** An echo's two lines and a room's combs and
all-passes are sized from the sound's own numbers at the rate when the `Voice` is made, and
never grow: at 768 kHz the largest (two echo lines of 0.5 s, two rooms at `size` 3) is about
14 MB, on the set-up thread, freed with the voice. So "the voice allocates nothing after it is
made" holds; what changes is that a voice with a space allocates more *when* it is made, and
the no-allocation test holds `render` after `new` as before. A patch (`music.md` §9.1) may
have none of these fields, so music's pool of voices of a fixed size is unchanged.

**Bit-exact, as everything** (§4.7): the pans' and the pair's `cos` and `sin`, the combs'
`pow`, the one-poles' `exp`, the crossover's `tan`, and the echo tail's `log10` are `libm`'s;
PR 2b adds to the allowlist (`music.md` §14) whichever of them is not on it.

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

[[on]]                                  # the form of a list (§9.3 has the rules that ship)
event = "spell"
effect = "lightning_bolt"
phase = "impact"
play = [
  { sound = "lightning" },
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
| `step` | `Event::ActorMoved` | `who` (`"player"`, `"other"`), `terrain` (the cell stepped onto: an id; terrain has no tags, PR 7), `creature` (a tag of the mover as the player perceives it) |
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
| `ui` | the client's own interface | `act`: `"refused"` (a key that did nothing, an action the game refused), `"move"` (a list's cursor), `"choose"`, `"back"`, `"open"` (a screen), `"more"`, `"volume"` (a volume row changed, §7; added in PR 6b) |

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
- **Width** is 1 for every play: a stereo sound is heard as it was rendered, wherever it is
  put. With the Mono setting it is 0, and the pan 0 (§7). A `spatial = false` sound has its
  width too: the interface's sounds may be stereo.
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
  buffers for each slot of each sound a `heard` rule names. (Built in PR 8: a two-pole
  low-pass after the band's top; the muffled rendering is made as loud as any other, so the
  volume's `gain` is the whole of how much quieter it plays.)
- A `spatial = false` sound has no pan and no distance.

### 5.5 Bursts

A turn can hold forty events. Left alone that is a machine gun, then a wall of noise.

1. **Merging.** Plays of one sound that fall within `stagger` of each other in one turn are
   one play, at the loudest one's gain and place.
2. **The turn's cap.** At most `plays` (8) starts a turn: the highest priorities, then the
   earliest.
3. **Stagger.** Different sounds that fall on the same moment are spread `stagger` (30 ms)
   apart, in the order of their events: the ear hears a quick sequence where it would
   otherwise hear a smear. Only the plays the cap kept are spread.
4. **Cooldown.** A sound that started less than its `cooldown` ago does not start again:
   asked by the schedule when a play starts.
5. **Instances and voices** are the mixer's (§6.1).

The first three are in the director, a pure function, so a test gives it a turn and reads the
list.

## 6. The mixer and the two outputs

### 6.1 Voices

A fixed pool of `count` voices (24), made when the device opens and never grown. A voice is
a buffer, a position in it (negative while its `delay` runs), its gains (the 2×2 matrix of
§6.2 and an LFE gain), a bus, a priority.
When a play arrives and its group is at its `instances`, or the pool is full, a voice gives
way: among the group's (or all), the lowest priority, then the quietest, then the oldest. If
the newcomer's priority is under every candidate's, the newcomer is dropped instead. The
voice that gives way fades over `steal_fade` (8 ms), never cut. `stop` fades them all.

### 6.2 Buses and levels

`voice × its gain × its pan and width → its category's bus × the bus's gain → the sum ×
master → the device's channels (§6.7) → limiter → the device`.

Inside, the mixer has **three channels**: left, right, and the LFE feed. Every bus, the sum,
and a stream (`music.md` §11.3, which fills left and right) are those three.

- **Pan** is constant-power: with `θ = (pan + 1) π / 4`, left is `cos θ` and right `sin θ`,
  by `libm` (§4.7). **At `pan = 0` both are one number**, `√½` (the constant, not two calls
  whose last bits may differ), so a centred play is the same in both ears to the bit.
- **A mono buffer** goes to the left by `cos θ` and to the right by `sin θ`, as before.
- **A stereo buffer** is placed by one 2×2 matrix of its pan and its width. It is the
  mid-and-side form (the mid kept, the side times `width`, then the pan) written on the two
  ears, with `a = (1 + width) / 2` and `b = (1 − width) / 2`:

  ```
  left  = cos θ × (a × L + b × R)
  right = sin θ × (b × L + a × R)
  ```

  At `width = 1`, `a` is 1 and `b` is 0: its own left times `cos θ` and its own right times
  `sin θ`, exactly. At 0 both ears hear its mid. **A centred stereo buffer whose two ears
  are the same samples comes out exactly as the mono buffer of those samples**, at width 1
  and at width 0 (`a x + b x` is then `x` to the bit; tested, §8.3). Those are the two widths
  the client sends; the mono setting sends pan 0 and width 0.
- **An LFE feed** is not placed: low notes have no side. It goes to the LFE channel times the
  play's gain and `√½`, the centre's pan gain, so that a centred play keeps the balance of
  ears and feed it was measured with (§4.9).
- **Five buses, three rows.** The five categories stay five buses inside the mixer, but the
  player sets three volume rows (§7, question 8):

  | Row | Buses it sets |
  |---|---|
  | Interface | `interface` |
  | Game | `world`, `combat`, `magic` |
  | Alerts | `alerts` |

  The client turns the rows into the five bus gains; the seam and the mixer know only
  buses. Five are kept because ducking (§6.3) holds *the other* buses down, so a thunderclap
  (magic) quietens the world and the fighting without touching an alert (which buses a duck
  spares is the mix file's `[duck].spares`), and because a row
  can be split later without touching a sound file. Ambience and music (§15) would add a
  bus each; music would bring its own row.
- The five bus gains and the master come from the settings each frame and are smoothed over
  `[levels].smooth` (20 ms), so a slider never zips or clicks.
- **Headroom.** Every rendering sits at the same loudness with its peak under −6 dBFS, and
  the master's default is well under full (§7), so several sounds add up without reaching
  the limiter. It is a guard, not a part of the sound.

### 6.3 Ducking

A play with a `duck` holds the other buses at that gain: down over `attack` (10 ms), back
over `release` (0.4 s) after it starts. A thunderclap makes room for itself and the mix does
not have to be loud to make it big. Off with reduced audio (the client sends no duck then,
PR 8).

### 6.4 The limiter

A look-ahead peak limiter on **what the device will be given** (§6.7: one, two, or three
channels, the feed already folded in where it has no channel of its own), **every channel by
the same gain**, so a peak on one side or in the feed never moves the picture: the signal is
delayed `lookahead` (1.5 ms), the gain needed to keep the peaks of that window under
`ceiling` (−1 dBFS) is reached by the time the peak comes out and let go over `release`
(80 ms). A signal that never reaches the ceiling comes out bit for bit as it went in,
1.5 ms later. After it, as the last line, the sample is held within ±1: by construction
that never acts, and a test holds that it does not.

### 6.5 The desktop output

`cpal` (CoreAudio, WASAPI, ALSA and through it PipeWire and PulseAudio), behind the engine's
`audio-device` feature. **The device is opened, closed, and reopened by the set-up thread**
(§2.3).

- **The rate is whatever the system gives** (the owner: "just make it work with any rate OS
  requests"). The stream is opened at the system's **default output configuration** (cpal's
  default output config): its rate, its channel count (whatever it is: §6.7 says what each
  channel is given), its sample format (16-bit integer converted in the
  callback), and a buffer of about 5 ms where the backend allows a choice: 256 frames at
  48 000 Hz, and the power of two nearest the same time at another rate (4096 at 768 000).
  ALSA's default can be very large. No rate is asked for, and **there is no resampler**,
  ours or the system's: every buffer is rendered for the rate the device has (§2.5), and a
  sound is a formula of time that takes the rate as a number (§4.1). (One thing is ever made
  at another rate than the device's: a piece of music whose voices would cost too much above
  192 kHz is made at a whole fraction of the rate and each frame repeated, with no filter
  and no interpolation: `music.md` §11.5.)
- **Every rate that hardware offers plays: 8 000 Hz to 768 000 Hz.** That is the telephone
  rates of a headset in its call profile, 44 100 and 48 000, the 88 200 to 192 000 of audio
  interfaces, and the 352 800, 384 000, 705 600, and 768 000 of external converters, which
  macOS lists where the hardware has them (`music.md` §11.5 has the table). It is one range
  for the synthesiser (`range::RATE`, which PR 2 lifts from 192 000), the mixer (PR 4), and
  music. Outside it no hardware is known: if the system's default configuration is outside
  it, the set-up thread opens the configuration the device lists that is nearest inside it,
  the one case in which a rate is asked for, and a device that lists none is silence and a
  line in the log.
- **What the rate changes** is the bits and the cost, not the sound: a sound has the same
  length and pitch at every rate (§4.1). Rendering costs by the sample:

  | Device | The first set's rendering | Its memory (the cap) |
  |---|---|---|
  | 48 000 Hz | 0.15 s | 3 MB (32) |
  | 192 000 Hz | 0.6 s | 12 MB (128) |
  | 768 000 Hz | 2.4 s | 48 MB (512) |

  It is the set-up thread's time, and the interface's sounds are first in it. The cap scales
  with the rate (§2.6), so a set that is held whole at 48 000 Hz is held whole at 768 000.
  Mixing a buffer costs additions at any rate. The golden hashes are held at fixed rates
  (§8.1) and the properties across the whole range, 384 000 and 768 000 Hz always among the
  rates tested (§8.2). What a high rate costs **music**, whose voices are made as they
  sound, is `music.md` §9.4's budget.
- **The callback** takes what the rings hold, mixes its block, and returns. It holds every
  rule of real-time audio: no allocation and no free (a buffer handed over is a pointer it
  puts into a table of fixed size; a forgotten one goes out through the garbage ring for the
  set-up thread to free, §2.6), no lock, no I/O, no log line, no work whose length depends on
  anything but the block. A test runs it under `assert_no_alloc` (§8.3).
- **No device is not an error**: a machine or a CI runner without one logs a line once, the
  client never gets `AudioOpened`, and the game is silent.
- **A device or a rate that changes mid-flight** (the owner: "make it work if somebody
  changes it mid-flight"): headphones go in, the default output changes, the rate is changed
  in the system's settings, a Bluetooth headset switches profile. **It is noticed in two
  ways**, because the system reports only one of the two kinds:

  | What happens | How it is seen |
  |---|---|
  | the open device is lost, or its configuration (its rate or its channels) changes under the stream | cpal's error callback. It does one thing: posts a message on the set-up thread's channel |
  | the system's *default* output changes while the old device still works | nothing is reported, and the old stream would play on to the old device. On each wake (`[setup].wake`) the set-up thread asks the system for its default output device and that device's default configuration (its rate and its channel count), and compares them with what is open |

  PR 5 verifies both on each backend and writes what it found (`docs/dev/client.md`, "The desktop's output"): CoreAudio, WASAPI, and ALSA
  under PipeWire and PulseAudio. On ALSA only the default device's name is compared: asking
  ALSA for a configuration opens the device, and there the sound server follows a changed
  default by itself, under the stream, as a browser does.
  Then the set-up thread:
  1. stops the old callback and drops it; everything the mixer held goes out by the garbage
     ring (§2.6); the client is sent `AudioClosed`;
  2. opens the default device at the configuration the system now gives;
  3. sends the client `AudioOpened` with the new rate;
  4. **resumes the music first**: has the pieces that were playing timed again and starts
     each stream at the same beat, with a short fade in (`music.md` §11.6);
  5. then renders the sound set again for that rate, the interface's sounds first, and has
     the other pieces timed. **If the rate is the one it was** (only the channels changed),
     nothing is rendered or timed again: the kept buffers are handed to the new mixer, and
     the music is resumed from its marks with the timed scores it already has (§2.6,
     `music.md` §11.6).

  The game's thread takes no part: it may be in the middle of a long frame for all of it. If
  no device can be opened, the state is kept and the next device that appears resumes it.
- **Latency.** A play waits for the frame's end (up to one frame), the callback's next block
  (5 ms), the limiter (1.5 ms), and the system's own output (some 5 to 15 ms): 15 to 35 ms.
  The picture of the same frame is itself one or two refreshes away, so they land together.
  The PR that builds the output measures it (a loopback recording, noted in the PR).

### 6.6 The web output

On the web the game's thread is the page's thread, so the rule says the same thing there:
**no sample is made or mixed on the page's thread.** The web's audio side is the desktop's,
moved: a **worker** is the set-up thread, and an **`AudioWorklet`** is the audio thread,
running **the same mixer** as the desktop's callback. No cpal (its web backend runs its
callback on the page's thread), and no shared memory.

```
page's thread (the game)        a dedicated worker             the worklet (audio thread)
  the client, the host            audio.wasm, instance 1          audio.wasm, instance 2
  │ the sound set's bytes ──────▶ renders each buffer at the
  │                               context's rate
  │                               samples ── a port, transferred ──▶ into its fixed memory
  │ music's stream commands ────▶ passed on in order ── that port ─▶ (`music.md` §11.4)
  │ plays, gains, stop ─────────── the node's port ───────────────▶ the mixer: pool, buses,
  │                                                                  ducking, limiter
  │                                                                  process(): 128 frames
  └ makes the context, the node, the worker; resumes on the first gesture     │
                                                                             ▼ destination
```

- **One module, loaded twice.** `crates/ascmearc-worklet` is the engine's mixer
  (`audio/mix.rs`, plain Rust: the engine's `audio` feature and no other) and
  `ascmearc-synth` as a wasm `cdylib`, `audio.wasm`, built by `cargo xtask web` beside the
  game's wasm, with two small hand-written scripts: the worker's and the worklet
  processor's. Music adds its cursor and player to the same module (`music.md` §11.4).
- **Plain exports, and one import.** The module is not run through wasm-bindgen. It exports
  a few C functions (`layout`, `init`, `render_begin`, `render_step`, `adopt_buffer`,
  `play`, `params`, `stop`, `process`, and music's) and **imports only its memory**, which a
  test of `xtask web` checks in the built file. So it needs no `TextDecoder`, no `fetch`,
  and nothing else a worklet's scope may lack.
- **The same mixer, over other handles.** The mixer is generic over what it holds
  (`Mixer<B, S>`, `music.md` §11.3). The desktop's holds `Arc<[f32]>` buffers and boxed
  streams; the worklet's holds places of its fixed memory. It is one source compiled twice,
  and the worklet needs no allocator behind it.
- **The worklet's memory is fixed, and made in the worklet.** A `WebAssembly.Memory` that is
  not shared cannot be posted from one thread to another, so each instance's is made by the
  script that uses it. The worker's may grow (the worker allocates as it renders). The
  worklet's is made in the processor's constructor with its maximum equal to its initial
  size: the mixer's tables and pool, a region for buffers (the cap of §2.6 at the context's
  rate), and music's regions. The page count is in the node's `processorOptions`, and comes
  from the module's own `layout(…)`, called in the worker with the limits, which are loaded
  before any audio starts and reach the host with the mixer's numbers. `memory.grow` cannot
  succeed there, so the audio thread can never be made to wait for one, and after `init` the
  module's allocator has no room to give: an allocation in the worklet is a trap, not a
  pause.
- **Nothing is fetched in the worklet.** The page fetches `audio.wasm` and compiles it
  (`WebAssembly.compileStreaming`, off the page's thread), and posts the compiled
  `WebAssembly.Module` to the worker and to the worklet. If a browser will not pass a
  `Module` to a worklet, the page posts the file's bytes and the worklet compiles them while
  the context is still suspended; PR 9 checks which browsers need that.
- **Buffers go from the worker to the worklet directly**, over a `MessagePort` the page
  gives each an end of, so samples never visit the page. Each buffer is transferred, not
  copied, in pieces of 64 KiB; the worklet copies each piece into its region in the message
  handler: a bounded few microseconds of the audio thread a piece.
- **If a browser will not hand a port to a worklet's scope**, the page relays: the worker
  posts to the page and the page posts on to the node's port, each buffer transferred both
  times, in the worker's order. It is the part of this path least sure across browsers, so
  the fallback is named now and PR 9 says which browsers take it. It costs the page's thread
  a message a piece, and still no sample is made or read there.
- **A play is a small message** on the node's port. The worklet starts it `delay` after the
  block in which the message arrives, counted in samples. The page's frames cannot make a
  sound that has started stutter; a busy page can only send a trigger late. (Music's stream
  commands do not take this road: they go by the worker, behind the bytes they need, so
  that they keep their order: `music.md` §11.4.)
- **`sync`, for order across the roads.** A `sync(n)` message, sent down either road, is
  answered by the worklet with `synced(n)` when it reaches it: everything sent before it on
  that road has been done. The tests wait on it before they let an offline context render
  (§10, PR 9; `music.md` §15.6), and the processor counts the frames it rendered before
  what the test was waiting for, which must be none.
- **The mix is the desktop's, sample for sample**: the same pool and giving way (§6.1), the
  same buses and smoothing (§6.2), the same ducking (§6.3), and **our limiter** (§6.4), not
  the browser's compressor. The first version built the mix out of the browser's nodes and
  accepted a different limiter; with the mixer in the worklet there is one mix to test.
  #2307 already found the mixer's hashes equal natively and as wasm32 under Node.
- **The rate** is the context's: a plain `new AudioContext()`, at the browser's rate
  (§6.5's rule and range), told to the client in `AudioOpened`. A context keeps its rate for
  its whole life and the browser follows a change of output device underneath it, so the web
  has no reopening.
- **The channels** are §6.7's, applied by the same mixer in wasm: the same matrix, the same
  mapping, the same linked limiter. No node graph places or folds anything. The worklet's
  node has one output of `destination.maxChannelCount` channels, read when the context is
  made; the destination is set to that count with `channelInterpretation = "discrete"` and
  `channelCountMode = "explicit"`, so the browser passes each channel through as written
  instead of mixing it with its own matrix (whose 5.1-to-stereo fold drops the LFE). The
  layout is chosen from that count and the Speakers setting as on the desktop, and a changed
  setting is a message to the worklet that changes the mapping between two blocks. A device
  the browser switches to underneath the context with another channel count: PR 9 finds out
  what each browser then reports and does, and where it cannot tell, the worklet writes the
  stereo layout (the feed folded in), which every destination plays.
- **Autoplay.** A browser starts an `AudioContext` suspended and lets it run only after the
  player has acted. At start, with the context suspended, the host adds the worklet's
  script, starts the worker, compiles the module, and makes the node: none of it needs a
  gesture. It `resume()`s the context inside a gesture's own handler (some browsers want the
  call made there; winit delivers the key a moment later), from listeners of the host's own
  on the canvas, for this alone:
  - **which events.** `keydown`, `pointerdown`, `pointerup`, and `touchend`. Not every one
    of them is an activation: by the HTML standard a `pointerdown` from a touch or a pen is
    not (its `pointerup` and `touchend` are), and `Escape`'s `keydown` is not;
  - **the listeners stay until the context runs.** A listener that removed itself after its
    first event could spend itself on one that cannot resume. They are taken off when
    `context.state` is `running`;
  - **and they come back.** On `statechange` to `suspended` or to `interrupted` (Safari,
    when another app takes the audio) while the page is shown, the host tries `resume()` and
    puts the listeners back.

  `AudioOpened` is sent when the context is running. The game's first key is in the main
  menu, so sound is there before a run begins.
- A hidden page suspends the context and a shown one resumes it; that is the web's "mute
  when unfocused" and is not a setting there. While it is suspended the worklet is not
  called and every position waits.
- **`process()` makes no object.** Its views over the fixed memory are made once, in the
  constructor; it has no closure and returns a constant. What the browser itself makes on
  the audio thread for each message (the event, a transferred buffer's wrapper) cannot be
  avoided without shared memory; it is kept to pieces of 64 KiB, and the set is posted once,
  when the context starts.
- **No worklet, no sound.** `AudioWorklet` needs a secure context (the site is https) and a
  browser of the last several years. Where it is missing the host logs one line and the game
  is silent, as with no device. There is no fallback that renders or mixes on the page's
  thread.
- It adds `web-sys` features to the engine's wasm table (`AudioContext`, `AudioWorklet`,
  `AudioWorkletNode`, `Worker`, `MessageChannel`, `MessagePort`, and their bases) and one
  more file to the site. Nothing on the startup path touches a file.

### 6.7 Channels: stereo inside, the device's layout outside

The owner's targets are **mono, stereo, 2.1, quad, 5.1, and 7.1, each explicitly**, **working
when the layout changes mid-game** (the owner, 2026-12-01). The device is opened with the
channel count the system gives, as the rate is (§6.5): none is asked for. The mixer's three
channels (§6.2: left, right, the feed) are then written to it by its **layout**, the one place
that knows speakers. The slots are the standard WAVE/SMPTE order (front left, front right,
centre, LFE, the rears, …) unless the system says where its speakers are (below):

| Layout | Channels written | The feed |
|---|---|---|
| **mono** | `(L + R) / 2` in slot 0, and in slot 1 if the device has one | folded in: added |
| **stereo** | `L`, `R` in slots 0 and 1 | folded in: added to each |
| **2.1** | `L`, `R`, `F` in slots 0, 1, 2 | its own channel: the subwoofer is slot 2 |
| **quad** | `L`, `R` in slots 0 and 1; the rears silent | no subwoofer: folded into `L` and `R` |
| **5.0** | as 5.1 with no subwoofer: `L`, `R` in slots 0 and 1; the centre and the rears silent | folded into `L` and `R` |
| **5.1** | `L`, `R` in slots 0 and 1, `F` in slot 3; the centre (2) and the rears silent | its own channel: the subwoofer is slot 3 |
| **7.0** | as 5.0, two more rears silent | folded into `L` and `R` |
| **7.1** | as 5.1, two more rears silent | its own channel, slot 3 |
| **heights** (7.1.4, 5.1.2, …) | the base layout; the heights silent | as the base layout |
| **no positions, or any other** | plain stereo on the first two channels; every other channel silent | folded in |

Every slot the layout does not name is written with **exact zeros**, never left as it was.
The mono fold is the mean, so it never passes the louder ear's peak and a centred sound keeps
its level; what the two ears do not share loses up to 3 dB of it, which is accepted. The feed is
folded in by addition because the ears kept their lows (§4.9): a listener without a
subwoofer hears what the loudness was measured on.

**Which layout.** A channel count does not name a layout (three channels may be 2.1 or left,
right, centre; eight may be 7.1 or a studio interface's outputs), and cpal reports only the
count. So **the system's own word comes first**: where the platform says where each channel's
speaker is (macOS: CoreAudio's preferred channel layout of the device, what Audio MIDI Setup's
"Configure Speakers" sets), the layout is read from those positions, and its slots are where
the system puts the speakers, in whatever order. A device whose channels have no positions (a
pro interface's numbered outputs) and any layout not in the table (3.0, 4.1, 6.1, …) are plain
stereo on the first two channels. Where the system says nothing (WASAPI's channel mask and
ALSA's channel maps are not read yet), the count guesses, in the standard order:

| Device channels | The count's guess |
|---|---|
| 1 | mono |
| 2 | stereo |
| 3 | 2.1 |
| 4 | quad |
| 5 | 5.0 |
| 6 | 5.1 |
| 8 | 7.1 |
| 7, or more than 8 | plain stereo on the first two |

The **Speakers** setting (§7) overrides the device's layout with one of the table's, in the
standard order. A setting that asks for more channels than the device has falls back to the
device's own layout (2.1 on a two-channel device is stereo). The limiter (§6.4) runs on the
layout's one, two, or three channels, before the zeros are placed, so its state does not grow
with the device's count.

**When the layout changes mid-game.**

| What changes | What happens |
|---|---|
| the device's channel count (a 2.1 system plugged in, headphones out) | the reopening of §6.5, noticed the same two ways. The rate is usually the same, and then the buffers are kept (§2.6) and the music resumes with the timed scores it has (`music.md` §11.6): a moment of silence, nothing rendered again |
| the Speakers setting, with the same device | no reopening: the client's next frame carries the setting, and the host sends the mixer its new layout through the plays' ring. The output fades out over `[levels].smooth` (20 ms), the layout changes between two blocks, and it fades in again, so the change does not click |
| the rate and the channels together | the reopening of §6.5 as it is |

**What a sound never knows**: the layout. A buffer is the sound's one or two channels and its
feed, rendered once; the same buffer plays on every layout, so a change of speakers costs no
rendering.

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
mono = false           # the same in both ears: every pan and every width is 0
speakers = "auto"      # "auto", "mono", "stereo", "2.1", "quad", "5.1", "7.1": what is plugged in (§6.7)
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
  does not already show, so nothing is lost. A subwoofer still gets its feed.
- **Speakers** says what is plugged in, where the device's channel count says too little
  (§6.7): `auto` guesses from the count, and is right for nearly everyone. It is the one
  audio setting about the hardware, not the ear: mono speakers are `mono` here, and one ear's
  hearing is the Mono row above. (The row places nothing; the speakers' `mono` folds what was
placed.)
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
| `audio_speakers` | Speakers | Kaiuttimet |
| `audio_speakers_help` | What is plugged in. Auto guesses from the device. | Mitä on kytketty. Automaattinen arvaa laitteesta. |
| `audio_speakers_auto` | Auto | Automaattinen |
| `audio_reduced` | Reduced audio | Kevyet äänet |
| `audio_reduced_help` | Only the most important sounds, and no bursts of them. | Vain tärkeimmät äänet, ei äänirypäitä. |

The Speakers row's other values (`Mono`, `Stereo`, `2.1`, `Quad`, `5.1`, `7.1`) are the same in both
languages: `Mono` is the Mono row's word, and the others are names of layouts, not
words, marked language-neutral in the code. Three volume rows, as the owner chose (question 8); a "Music" row joins them if music is made
(§15). ("Kevyet äänet" follows "Kevyet tehosteet", the reduced-effects row.) The sound ids, the
category ids, and the file's keys are not words and are not translated.

## 8. Testing, and how the owner reviews a sound

### 8.1 Golden renders

For every built-in sound, slot 0 at 48 kHz:

- **a hash** of the samples' bits, **one for each plane** (left, right, the feed), so a
  change to one ear is named as one. §4.7 makes it the same on every platform, so one number
  in the repository holds the rendering on the developer's Mac, on CI's Linux, and in the
  browser (the web smoke test logs one sound's hash and the script compares it);
- **an `insta` snapshot of what the numbers say**, for each plane: length, peak, RMS,
  loudness, zero crossings, spectral centroid, DC; and for a stereo sound the balance of its
  two ears over time. When a hash changes, the snapshot's diff says how the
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
  sample-period (before the trim, for a sound with an echo or a room), loudness within
  0.2 dB, spectral centroid within 2 %, each plane. A full-band noise through `crush_rate`
  within 0.3 dB up to 192 kHz; one through `drive` within 1.5 dB, the drive's own debt (§4.5).
- **Stereo** (§4.9), each at three rates and with generated sounds:
  - **a centred stereo sound is the mono sound, bit for bit**: a sound made stereo only by
    an `lfe`, or by a `pan` of 0 written out, has its one channel (or both ears) equal to the
    same sound without it, and the two ears equal to each other;
  - **the spread echo folds down to the mono echo**: the mean of the two ears, less the dry
    sound, is the mono echo times the pair's mean, `(near + far) / 2`, within 10⁻⁵ of the
    peak; and the echo's energy over both ears is the mono echo's within the overlap of its
    repeats;
  - **a room of width 0 is the mono room** in both ears, bit for bit; at width 1 the two
    ears' rooms differ, and each falls 60 dB in `decay` within a tenth;
  - **the feed** is below the crossover by its slope (24 dB an octave, measured an octave
    and two above), zero at its first and last sample, and the loudness and the ceiling hold
    with it folded into each ear;
  - **the trim**: no sample cut was above the trim's level, the last 5 ms fall by the
    raised cosine to an exact zero, and a sound with no echo and no room is not cut;
  - any cut into blocks gives the same samples in every plane, as for a mono sound.
- **Properties** (`proptest`, sounds generated over the whole vocabulary, rates from 8 to
  768 kHz with 384 000 and 768 000 Hz always among them): §4.8's list. And for the loader:
  every sound it accepts renders; one number outside its range is refused with the field
  named; a rate outside 8 000 to 768 000 Hz is refused.
- **Ring-down.** A low-pass at `resonance` 8 is struck and then fed silence for a minute, at
  48 000 and at 768 000 Hz: its state is exactly zero within a stated number of samples, and
  no sample on the way out is subnormal (§4.4).
- **Each part against its definition**: a pitch at a moment of a move, the envelope's
  values at its corners, the filter's response at its corner and an octave either side, the
  noise slopes, the LFSR's two period lengths (32 767 and 93), `pit`'s divisors, the
  limiter's guarantee (§6.4) over generated input.
- `fundsp` is read as a second opinion while writing (its Simper filters and PolyBLEP); it
  is not a dependency, not even of the tests.

### 8.3 The mixer and the director

- The mixer's callback under **`assert_no_alloc`** (which catches a free as well), over a
  script of commands that takes every path: buffers in and out (mono, stereo, with and
  without a feed), a forget while a voice reads the buffer, a full pool, giving way,
  ducking, the limiter working, a change of layout; **at 1, 2, 3, and 6 device channels**.
- **The matrix** (§6.2): a centred stereo buffer whose ears are the same samples, at width 1,
  comes out bit for bit as the mono buffer of those samples, and the two ears of a centred
  play are equal bits; width 0 gives each ear the mid; the feed is not moved by the pan.
- **The layouts** (§6.7): at 1, 2, 3, and 6 device channels, and 4 and 8 for the guesses,
  under each Speakers value: each slot holds the layout's channel, sample for sample against
  a hand-written mix of the three, and **every other slot is exact zeros**; a setting that
  asks for more than the device has falls back to the count's guess. The limiter acts on all
  of the layout's channels by one gain: a peak in the feed alone lowers both ears.
- **The game's thread is not needed**: the real set-up thread, rings, and mixer with a fake
  device pulling blocks. A set is loaded, and the thread that sends frames is blocked: every
  buffer still arrives, in the set's order, and a sound that was playing plays to its end,
  equal to **the same mixer driven on one thread** with the same play (what comes out of a
  mixer has the mixer's gains and the limiter's delay in it, so it is compared with a
  mixer's output, not with the buffer's samples: `music.md` §15.4).
- **The cache** (§2.6): every buffer the set-up thread made is freed on the set-up thread
  (a drop probe records the thread), by way of the garbage ring (counted); past `cache_mb`
  a missed buffer is rendered and the last of the order forgotten; the cap at 768 000 Hz
  holds the sounds it holds at 48 000.
- **The garbage ring** (§2.6): with the set-up thread stopped, a whole set is forgotten and
  every stream slot filled and stopped: everything fits on the ring. With a ring made too
  small on purpose: an item that cannot be pushed stays, does not sound, is offered again
  the next block, and is never freed where it is. The callback's state dropped on a third
  thread while it holds its most: everything is on the ring, the leaked count is zero, and
  the probe saw no free on that thread. A hundred plays of a missing buffer make one report;
  with the misses' ring full, none, and the next play reports.
- **A device change**: the fake device is closed mid-sound and one of another rate opened
  (48 000 → 44 100 → 96 000 → 8 000 → 384 000 → 768 000). The whole set is rendered again at
  the new rate, each buffer equal to `render` at that rate; nothing is allocated or freed on
  the fake audio thread through it; the client's side of the test sent nothing. **Both ways
  of noticing** (§6.5): the fake device reports an error; and the fake system's default
  changes with no error, and is seen within one wake. A fake system whose default
  configuration is at 1 000 000 Hz: the nearest listed configuration inside the range is
  opened; with none listed, silence and the log's line.
- **A layout that changes mid-flight** (the owner: "make it work even if it changes mid
  game"): the fake device is reopened mid-sound **between each pair of 1, 2, 3, and 6
  channels**, both ways, at the same rate, by both ways of noticing; and once with the rate
  and the channels together. At the same rate no buffer is rendered again (a count of the
  maker's calls) and each the new mixer holds is the kept one; music resumes at the same
  beat (`music.md` §15.4); the new layout's zeros are exact from its first block; nothing is
  allocated or freed on the fake audio thread through it. A Speakers change with the same
  device reopens nothing and changes the layout between two blocks, faded.
- **The set-up thread does not go deaf**: while it renders a ten-second buffer, a message
  sent to it is taken within one step. And at exit, a set-up thread that is made to hang
  holds the host for one wake and no longer.
- The pool's decisions as plain unit tests: who gives way, the dropped newcomer, the fade.
- **The director** is a pure function: a core test world plays a scripted turn, the director
  turns it into requests, and an `insta` snapshot holds the list (sound, time, pan, width,
  gain, muffle). One case each for a melee exchange, a volley, a fireball among a crowd (the
  burst rules), a heard patrol behind a door, a run of twenty steps, and reduced audio.
- **No leak**: a test plays the same turn twice, once with an unseen creature acting where
  the player can neither see nor hear it and once without it, and the two request lists are
  equal. And the determinism test that exists for looks (the same run with changed
  presentation data, the same hashes) gains the sound files.
- The settings screen's rows, the Speakers row among them, are text snapshots in both
  languages.

### 8.4 `cargo xtask sfx`

| Command | What it does |
|---|---|
| `cargo xtask sfx [ID...]` | renders the named sounds (or all), every slot, to `target/sfx/`: WAV, 32-bit float (the rendering's own bits, so a file's hash is the rendering's; the browsers and the system players take it). A mono sound is a one-channel file; a stereo sound is a two-channel file with its feed folded in, as a device with no subwoofer plays it (§6.7), and `--layout 2.1` writes left, right, and the feed as three channels. `--from PATH` reads another folder or file of sounds, `--rate HZ` renders at another rate |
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
  **The lightning is the exception**, by the owner's ear: its speaker's chirp sounded "like
  lazer", and the pick (§9.2's 7) has none.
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
speaker. The PR that tunes the lightning was to post it at three settings of the dial around
that aim; instead the owner heard nine whole lightnings over two rounds (#2312) and picked one
with no speaker in it (§9.2's 7). The dial is set for the rest of the set by the PR that tunes
them (3b), by ear, against that aim.

**Subtle.** The set is short and quiet: nothing but thunder is over half a second, the
player's own steps are the quietest sound in the game, and the mix sits well under full.

### 9.2 The twelve

Every number below is a starting point to be tuned by ear in the PR that adds it; none is a
decision, but the lightning's, which the owner chose by ear. They are here to show that the vocabulary says what is needed, and each field of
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

**7. `lightning`** — the owner's example, and the owner's pick: the prototype's "B5 storm"
(#2312, round 2: "the b5 is pretty good, we can go with that. it's still a little metallic at
the start but that is fine for now"). A fifth of a second of rising static, the crack, its
crackle, a boom a little to the left and a second, lower roll leaving to the right, an echo
whose dull repeats go right, left, right, a room with a different reflection for each ear, and
a feed for a subwoofer. Its numbers are the prototype's file, and its `seed` is the
prototype's, so the noise the owner heard is the noise that ships. The metallic start is a
known item for later tuning; its likely cause is the room's comb flutter on the crack.

```toml
[[sound]]
id = "lightning"
seed = "lightning_b_rolling"    # the noise the owner heard (§3.4)
category = "magic"
priority = 8
instances = 2
duck = 4
gain = -0.69
echo = { delay = 0.29, feedback = 0.33, mix = 0.55, lowpass = 400, spread = -0.7 }
reverb = { size = 2.0, decay = 1.8, damp = 1800, mix = 0.8, width = 1.0 }
lfe = -6

[[sound.layer]]                 # the crack
wave = "white"
at = 0.2
attack = 0.0005
decay = 0.09
drive = 9

[[sound.layer]]                 # the crackle
wave = "white"
freq = { from = 220, to = 40 }
at = 0.21
attack = 0.001
decay = 0.45
highpass = 2500
drive = 18
level = -6

[[sound.layer]]                 # the boom
wave = "brown"
at = 0.23
attack = 0.01
hold = 0.15
decay = 1.4
lowpass = { from = 700, to = 80 }
drive = 6
level = -1
pan = -0.3

[[sound.layer]]                 # the roll: a second, lower wave of it
wave = "brown"
at = 0.6
attack = 0.2
hold = 0.35
decay = 1.0
lowpass = { from = 300, to = 60 }
tremolo = { depth = 0.6, rate = 4.3 }
level = -4
pan = 0.3

[[sound.layer]]                 # the charge: static rising for a fifth of a second
wave = "lfsr"
freq = { from = 700, to = 10000 }
attack = 0.19
decay = 0.01
curve = "linear"
tremolo = { depth = 0.9, rate = 47 }
highpass = { from = 1200, to = 4000 }
level = -10
```

It is 2.15 s of layers, 2.03 s of echo, and 1.8 s of room: 6.0 s counted, 3.23 s kept,
and a buffer of 1.86 MB at 48 kHz after the trim (§4.9). In the prototype its loudest
400 ms read −21.84 LUFS over both ears, as the round's reference did; built on the merged
synthesiser it reads −21.72, because #2312's review band-limits a full-band noise before its
`drive` (§4.5), which changes the crack and the boom from 0.2 s on (the charge before them is
the prototype's to the bit, scaled by the 0.09 dB). It has one slot: the prototype judged one
rendering, and slots are a later tuning.

**8. `thunder_roll`** — thunder heard from out of sight (§9.3): a long low rumble that wavers, dulled as old hardware would dull it.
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
| `ui`, `act = "volume"` | `beep`, on the changed row's bus |
| `step`, `who = "other"` | `step` |
| `step`, `who = "player"` | `step` at −6 dB (question 2) |
| `door`, `act = "open"` and `"close"` | `door` |
| `attack`, `strike = ["hit", "critical"]` | `hit` |
| `attack`, `strike = "missed"` | `miss` |
| `spell`, `effect = ["fireball", "blaze", "dragon_fire"]`, `phase = "impact"` | `fire` |
| `spell`, `effect = ["frost_ray", "frost_burst"]`, `phase = "impact"` | `frost` |
| `spell`, `effect = "lightning_bolt"`, `phase = "impact"` | `lightning`: its own roll is in it, so nothing follows it |
| `message`, the pick-up line's id | `pickup` |
| `level` | `descend` |
| `heard`, `kind = "footsteps"` | `step` (muffled by its volume) |
| `heard`, `kind = "door_opened"` and `"door_closed"` | `door` |
| `heard`, `kind = "fighting"` | `hit` |
| `heard`, `kind = "thunder"` | `thunder_roll` |

The effect ids and the strikes above are the content's and core's as of this commit; the
pick-up line's id is `items.pick_up` (PR 7). Everything else is silent at first. The set grows by
content PRs, each a few sounds and their rules, each reviewed by ear.

## 10. The plan, in small PRs

Each is one step with its own check, and the game is as it was after each until PR 6b, where
the first sound effect is heard. (Music's title piece, `music.md` §16's M5, needs 6a and not
6b, and may be heard first.) PR 3 and PR 6 are each cut in two so that what music stands on
does not wait for the owner's listening to the twelve sounds. Stereo (§4.9, §6.7) is PR 2b in
the synth, and a part of PRs 4, 5, 6a, and 9 each; nothing of it is a PR of its own after
2b, because each of those builds the thing stereo changes.

| PR | What | How it is verified |
|---|---|---|
| 1 | **The oscillators.** `crates/ascmearc-synth`: the vocabulary's types for a layer's oscillator and envelope, moves, jumps, vibrato, `repeat`, `pit`; PolyBLEP and PolyBLAMP; the noises and the LFSR; the streaming `Voice` and `render`. Used by nothing | the aliasing test; rate independence; the properties; each part against its definition (§8.2); golden hashes of plain waves. `cargo xtask licenses` for `libm` as a direct dependency |
| 2 | **The rest of a sound.** The filter (equations checked against Simper's paper, page named), crush, drive, the sum, the DC blocker, the loudness measure (its coefficients checked against BS.1770 at 48 kHz), variations and jitter, the whole validation; no subnormal sample (§4.4); **`range::RATE` lifted to 8 000 to 768 000 Hz** (§6.5); the `libm` allowlist and its two guards (§4.7). `cargo xtask sfx` with WAV, `--sheet`, `--board`, `--check` | the filter's response and its ring-down; loudness of reference signals against the standard's stated values; the full property test, 384 000 and 768 000 Hz always among its rates; the loader's refusals, each naming its field |
| 2b | **Space and stereo.** The layer's `pan`, `echo` with its `spread`, `reverb` with its `width`, the `lfe` send and `[lfe].crossover`, a sound's `seed`; planar renderings of one or two channels and a feed, loudness over the ears with the feed folded in, the trim (§4.9); `limits.layers` 5 and `length` 8; `validate_patch` refuses `pan`, `echo`, `reverb`, and `lfe` in a patch (`music.md` §9.1) if M3a is in first. `cargo xtask sfx` writes stereo and `--layout 2.1`. Needs 2 (the band's top). The prototype of #2312's round 2 is its starting point, its "PROTOTYPE" parts made whole | §8.2's stereo tests at three rates; a sound with none of the fields keeps its golden hash, bit for bit; the properties over generated sounds with the new fields, 384 000 and 768 000 Hz among the rates; the voice's no-allocation test after `new` with the largest delay lines; the allowlist with what the new stages call; the lightning (§9.2) rendered, its sheets and the 2.1 file on the PR, matching the prototype's |
| 3a | **Sounds in data: the loader.** Core's loader for `assets/data/sounds/` (the files, the limits, the mix file, `README.toml`), file blame, not in the fingerprint. A content with no sound in it loads | each refusal by a fixture that names its file; the presentation-determinism test with the sound files changed. `docs/dev/audio.md` begins; `content.md`, `mods.md` |
| 3b | **Sounds in data: the twelve.** The twelve sounds, tuned (the lightning as chosen, §9.2); their golden hashes and snapshots, a hash for each plane. Needs 2b | **the owner listens**: the sheets and the sound board on the PR (§8.5), which also settles how sound PRs are reviewed |
| 4 | **The mixer and the seam** (in flight as #2307, built before this document's amendment: `music.md` §16 lists what it must change). `frontend/audio.rs`: `Audio`, `SoundSet`, `Play`, `BufferMaker`, `Step`; the engine's `audio/mix.rs` behind the `audio` feature, generic over its buffer and stream handles: the buffer table, the pool, giving way, seven buses, ducking, the limiter, garbage with names, the leaving state, `let_go`, the miss reports (§2.6); rates from 8 000 to 768 000 Hz; **stereo**: the seam's `Buffer`, `Play::width`, `Speakers`, planar buffers of one or two channels and a feed, three channels inside, the 2×2 matrix, the layouts and their exact zeros, the limiter on the layout's channels by one gain (§6.2, §6.4, §6.7). `ascmearc_synth::set`: the sound set as bytes. No device and no thread; used by nothing | `assert_no_alloc` over the scripted callback at 1, 2, 3, and 6 channels; the matrix's and the layouts' tests (§8.3); the pool's unit tests; the limiter's property; the set's round trip; the seam's std-only test covers the new file and `Frame` keeps its derives; the source-reading `libm` guard over `src/audio/`; gain smoothing at 384 000 and 768 000 Hz with the rest |
| 5 | **The set-up thread and the desktop output.** `audio/setup.rs`: the thread, the unbounded channel from the host, the maker run in steps, the cache (§2.6), the four rings and the garbage ring's rules, the callback state's `Drop`; `cpal` and `rtrb` behind the engine's `audio-device` feature; the device opened at **the system's default configuration**, its rate and its channel count, closed and reopened by the set-up thread; **both ways of noticing a change** (§6.5), of the rate and of the channels, verified on each backend and written down; a layout changed at the same rate keeps the cache (§2.6); a Speakers change sent to the mixer without a reopening (§6.7); `AudioOpened` and `AudioClosed`; no device is silence; `cargo xtask sfx --play`. CI's Linux jobs install ALSA's headers | §8.3's "the game's thread is not needed", the cache's, the garbage ring's, "the set-up thread does not go deaf", and the device-change tests, the layout changed between each pair of 1, 2, 3, and 6 channels among them, on a fake device; a tone heard on macOS; headphones, a rate change, and a device of another channel count tried by hand there and noted; the latency measured by loopback and written in the PR; a run with no device (CI) logs one line and goes on; `cargo xtask licenses`, `cargo deny` |
| 6a | **The client's audio start-up.** `audio/set.rs` (the set packed once, a buffer's number) and `audio/makers.rs` (the makers given to the host); the `[audio]` settings, their rows (Speakers among them), English and Finnish; `--no-audio`. The client renders nothing. Needs 3a and 5; no sound of 3b's | the settings screen's text snapshots; `cargo xtask lang --check --strict fi`; `bench-frames` before and after, sound on and off, which must show **no difference**: the game's thread does no audio work |
| 6b | **The interface's sounds.** The `ui` trigger; a changed volume plays the beep. **The first sound effect in the game: the beep.** Needs 6a and 3b | a test that a play before its buffer is ready is dropped; a test drives the menu and reads the plays; heard on macOS, noted in the PR |
| 7 | **The event map.** `map.toml`, its validation, `cargo xtask sfx --map`; the director and the schedule for the seen triggers, their times from the presentation; the burst rules | the director's snapshots (§8.3); the no-leak test; a clip with the PR for the picture, and the checkout line for the sound |
| 8 | **Heard sounds and spells.** The `heard` trigger, the muffle classes, pan and distance, ducking, `delay_per_cell` | snapshots of a patrol behind a door at three volumes; lightning at 3 and at 20 cells |
| 9 | **The web output: a worker and a worklet.** `crates/ascmearc-worklet` (the mixer and the synth as `audio.wasm`, plain exports, its memory made in the worklet and fixed), built by `cargo xtask web`; the worker's and the worklet's scripts; `audio/web.rs`: the context at the browser's rate, the node, the ports and the relay for a browser that will not hand one over, `sync`, the resume on a gesture with listeners that stay until the context runs; the node's output at the destination's channel count, `discrete`, and the layouts written in wasm (§6.6); the `web-sys` features | `cargo xtask web-smoke` extended: the context is running after the first key, and after a first key that is no activation and a second that is; a sound played through the **worklet** in an `OfflineAudioContext` equals the desktop mixer's samples for the same play, by hash, **with the buffer adopted and the play armed behind a `sync` before rendering starts** and no frame rendered before it; the page's thread blocked for two seconds while a sound plays, and the sound is whole; a stereo sound with a feed through the worklet at two and six destination channels equals the desktop mixer's at those layouts, by hash; what each browser reports and does when its output device changes its channel count, written down; the module imports only its memory; `process()` makes no object (read in the script); the source-reading `libm` guard over the worklet crate; no error in the console; both wasm files' sizes before and after; Safari and Firefox by hand |
| 10 | **Seen cries** (approved, question 3): the snapshot's sounds from seen sources; rules and sounds for the cries | a core test that the list holds only sources the player sees; the no-leak test again |
| 11… | **Sounds**, a few a PR: the rest of the spell effects, traps, deaths, statuses, the creature tags | each by ear on its PR; `--map` shows what is left |

`docs/dev/audio.md` (new), `docs/dev/client.md` ("The frame", the hosts), `settings.md`,
`content.md`, `mods.md`, `cli.md`, and `releases.md` are written in the PRs that change what
they describe; the design document (`spec/`) gains its bullets as the player-facing parts
land, and the wiki's settings page its rows.

## 11. Costs and risks

Estimates; the PR named measures each.

**Code.** The synthesiser about 1500 lines with its validation, and as much again in tests;
core's loader 300; the mixer 500; the set-up thread and the cache 400; the desktop output
300; the web output 300 and the worklet module 200 with its scripts; the client's director,
schedule, and set 600; xtask 500. Stereo adds some 500 to the synthesiser (the prototype's
space and its stereo voice are 450) and 200 to the mixer (the matrix, the layouts). Nothing is
removed: this is all new.

**Dependencies.** `libm` (already in the lockfile, now direct), `rtrb`, and `cpal` with what
it brings on each system (CoreAudio's bindings, the `windows` bindings, `alsa`); `assert_no_alloc` for the tests. All are licensed within `deny.toml`'s list
(MIT, Apache-2.0, BSD-2-Clause), to be confirmed by `cargo deny` in the PRs that add them.
No dependency is added for WAV, FFT, or resampling.

**Rendering time** (PR 2 measures). A layer is some tens of nanoseconds a sample, so a second
of a three-layer sound is on the order of 10 ms to render. The first set is twelve sounds,
about thirty slots and a dozen muffled ones, some fifteen seconds of audio in all: about
150 ms of work **on the set-up thread**, done 150 ms after the device opens, at no cost to
any frame. At 192 kHz it is four times that, and at 768 kHz sixteen: 2.4 s, the interface's
sounds first (§6.5). At the limits (256 sounds) it is minutes of
audio and more than `cache_mb`: the set's order and the cap (§2.6) decide what is held, and
a missed sound is rendered when it is first asked for. The lightning is the longest of the
set to render: 6 s of two channels, two rooms, and a feed, some tens of milliseconds at
48 kHz (PR 2b measures).

**Memory.** A second of mono at 48 kHz is 192 kB, of stereo 384 kB, and of stereo with a
feed 576 kB. The first set is about 4.5 MB, the trimmed lightning 1.86 MB of it; the cache's
cap is 32 MB. A buffer exists once: the set-up thread and the mixer share it by reference.
Both scale with the device's rate (§6.5's table). On the web the worklet's memory is fixed
when its node is made: the cap at the context's rate and a little, whatever the set uses.

**The frame.** The director runs when a turn is shown, over that turn's events; an idle
frame's audio is the three gains. No frame renders a sample. `bench-frames` in PR 6a holds it
to nothing measurable.

**Threads.** One: the set-up thread, asleep but for a wake every 250 ms (`[setup].wake`), the first moments
after a device opens, and a device change. On the web, one worker.

**The web build.** A second wasm file, `audio.wasm` (the mixer and the synthesiser):
estimated at 100 to 150 kB before compression against the build's 18 MB; the game's own wasm
gains only the calls that make the context, the worker, and the node. PR 9 prints both.

**Risks.**

| Risk | What is done about it |
|---|---|
| Linux needs ALSA's development files to build (`libasound2-dev`): CI, the release job, and a player who installs with `cargo install` | the CI jobs and README's install line gain the package in PR 5; the owner accepted asking it of players (question 7) |
| cpal on some backend refuses the fixed buffer | the output takes the device's own and reports it in the log; the mixer is the same at any block size. No rate is asked for, so none can be refused |
| Browsers differ on resuming the context, and on which events count as a gesture | the resume is made inside the gesture's handler, the strictest reading; the listeners cover the key, the pointer, and the touch, and stay until the context runs (§6.6); the web smoke test covers Chromium; Safari and Firefox are tried by hand in PR 9 and noted |
| The sounds are simply not liked | PR 3b exists to find that out with twelve sounds and no game code yet. The vocabulary is the cheap part to change before 1.0.0 |
| Loudness for very short sounds is judgement | `gain` is the trim; the board plays the set in a row so an uneven one is heard at once |
| A bit-exact hash breaks on some target | then the design's claim is wrong there and the PR says so: the fallback is the hash on the three tested targets and the snapshot's numbers, within a tolerance, elsewhere |
| A sound is asked for before its buffer is rendered | the interface's sounds are first in the order and the whole first set takes 150 ms; a play that is not ready is dropped, never late |
| A browser has no `AudioWorklet`, or will not take a posted module | no worklet: no sound there, and a line in the log; the module's bytes are posted instead of the `Module` (§6.6) |
| cpal drops a device's callback on a thread we did not expect | the callback state's `Drop` only moves pointers onto the garbage ring, which is sized to take everything the audio side can hold; if a push failed all the same it would drop a reference that is not the last, or leak a stream and count it, and never free (§2.6). So it is safe on any thread; PR 5 checks each backend |
| The system does not report a changed default device | the set-up thread compares the default device and its configuration on every wake (§6.5); PR 5 verifies it on each backend. Windows and Linux are not tried by hand (`music.md` §15.7) |
| A browser will not hand a `MessagePort` from a worker to a worklet | the page relays the transferred buffers, in the worker's order (§6.6): still no sample made on the page |
| A device at 384 or 768 kHz | the effects cost set-up time and memory, both scaled and bounded (§6.5); music's voices are held to a budget (`music.md` §9.4). Tested offline and on a fake device; no such converter is on hand |
| Two timelines (the visual clock and the audio device's) drift | a play is sent in the frame it is due with a delay under one frame, so nothing is scheduled far ahead |
| A device's channel count is read as the wrong layout (three channels that are left, right, centre) | the Speakers setting overrides the guess (§6.7); a wrong guess costs a place in the speakers, never a lost sound: every layout carries both ears and the feed |
| A browser's destination changes its channel count under the context, or will not pass channels through as `discrete` | PR 9 checks each browser; the fallback is the stereo layout, which every destination plays (§6.6) |
| The lightning's start is "a little metallic" (the owner) | a known item for later tuning; the likely cause is the room's comb flutter on the crack (§9.2) |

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
| a render thread, an LRU "pre-warm at level load" | a render thread, as the research said (the set-up thread, §2.3); the whole set rendered in a fixed order when the device opens, under a cap | the first version time-sliced the rendering on the game's thread to add no thread; the owner's rule is that the game's thread does no audio work |
| `hound`, `rustfft` | forty lines of WAV, a small transform in xtask | not worth two dependencies |

**Left out of the vocabulary**, with the price of each. The owner's answer (question 4):
none now, and the comb, punch, ring modulation, and echo are planned, with their places
kept (§14). The echo has since come in, with a room, for the lightning the owner chose
(question 12, §4.9): the rule for adding worked as it says. The rule for adding, as for particles: a field comes in with the sound that
needs it, as one line of the render with its range, its property test, and its entry in the
tables.

| Candidate | What it gives | What it costs |
|---|---|---|
| A comb (`comb = { delay, mix }`, the delay a *move*) | metal and glass: a door's clang, a ringing blade; the classic flanger sweep | a delay line with interpolation, about 60 lines; its length must be bounded for the streaming voice |
| `punch` | a blow's first instant louder than its body | one line; a second short layer already does it |
| Ring modulation between two layers | bells, robots | layers stop being independent: the render order becomes a graph |
| A curve on a move (ease in, ease out) | a slide that hurries or drags | one field and one formula; nothing in the first set wants it |
| Loops and continuous sounds | rain, a fire burning, a hum | a streaming voice (§2.5), or a looped buffer with a seam to hide |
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
   reshaping the effects.
6. **Reviewing sound on a PR.** As §8.5: the sheets inline, the sound board to download,
   and the checkout line. No page of the merged sounds on the website.
7. **Linux builds need ALSA's development package.** Accepted; the install line says so
   (PR 5).
8. **Volume rows.** Three: interface, game, alerts (§7), with music added later if it is
   made. The five categories stay as mix buses under them (§6.2).
9. **How much machine?** The default aims at **NES/SNES character**; the owner picks by ear
   on the PR that tunes the lightning (§9.1).

The stereo amendment added three more, given on #2305 and #2312 the same day:

10. **Stereo.** "i think we need stereo sound at least": sounds render in stereo where they
    ask to (§4.9), the mixer places them (§6.2), and nothing of the web is a node graph
    (§6.6).
11. **Layouts.** "target mono, stereo and 2.1 (LFE)", and "make it work even if it changes
    mid game": the device's own channel count, the layouts and the Speakers setting
    (§6.7), a change mid-game as a reopening that keeps the buffers (§2.6, §6.5).
12. **The lightning.** "the b5 is pretty good, we can go with that. it's still a little
    metallic at the start but that is fine for now": the prototype's B5 storm (§9.2), and
    with it the echo and the room in the vocabulary (§3.1, §4.9) and the `seed` that keeps
    its noise.

## 14. Planned: three more effects

Not in the first build (question 4). Each is placed now so that adding it later is one stage of the
render, not a new shape. (The echo was the fourth; it is built with the room, §3.1 and §4.9,
for the lightning.) Where they go, in the render's order:

```
layer: oscillator → comb → envelope (+ punch) → filter → rough (crush, drive) → pan
sound: layers summed (+ ring) → echo → room → band's top, DC blocker → fade → feed
       → loudness → ceiling → gain → trim                                       (§4.9)
mixer: unchanged
```

| Effect | Where | Fields | Units and ranges (provisional) |
|---|---|---|---|
| **Comb**, and the flanger as a comb whose delay moves | a layer, after the oscillator and before the envelope | `comb = { delay, feedback, mix }` | `delay` ms, a *move*, 0.1 to 20; `feedback` share, −0.95 to 0.95; `mix` share, 0 to 1 |
| **Punch** | a layer's envelope | `punch = { boost, over }` | `boost` dB, 0 to 12; `over` seconds, 0.001 to 0.1: the gain at the attack's top is `boost` higher and falls back to the envelope over `over` |
| **Ring modulation** | the sum of the layers | `ring = { layer, mix }` on a layer | `layer` the index of an *earlier* layer, 1 to 4; `mix` share, 0 to 1: this layer multiplies that one's output instead of being added to it. In a stereo sound the product is taken before the pan |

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
- **The echo and the room are rendered, not mixed**, as the muffle is (§5.4), which is how
  they were built (§4.9). A place's echo (core knows an echoing room) would be one more
  class of buffer beside the muffle class (§2.4), its numbers in `mix.toml`, and a selector
  for the rules: a new class, not a new mechanism.
- **The vocabulary's tables, the property test, and the rule for adding** (a field comes in
  with the sound that needs it, §12) are the same for all three.

## 15. Planned: ambience and music

**A sketch, not a commitment.** Out of scope now (question 5), but they will come, and they
will be synth tracks too ("perhaps we start composing synth powermetal"). This section says
how they would fit, so that the effects are built leaving room and nothing in it must be undone.
They get a design document of their own when the owner asks for them; every number here is
a guess.

**Music now has that document: `docs/design/music.md`** (#2304). Where it and this sketch
differ, it wins; its §18 lists the differences (scores in ABC with a performance file, not
tracker rows; `assets/music/`; a piece's bytes and a stream maker across the seam instead of
the synth in the engine). It shares this document's set-up thread (§2.3), rings, worklet
(§6.6), and rule for the rate and for a device that changes (§6.5), and its §16 is why §10
cuts PR 3 into 3a (the loader) and 3b (the twelve sounds) and PR 6 into 6a (the client's
start-up) and 6b (the beep). Ambience is still only this sketch.

**Streaming voices** (§2.5). A track has no end, so it cannot be a buffer. The renderer is
written as a streaming `Voice` that allocates nothing; a track runs those voices where the
audio is made (cpal's callback on the desktop, the worklet on the web), started on their
samples by a cursor over the compiled track (`music.md` §10).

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

**The web.** The worklet of §6.6 already runs the mixer; a track's data is built in the
worker and its commands (start, stop, change, crossfade, gains) arrive through the worker,
behind the data they need (`music.md` §11.4); the page's thread never makes a sample. The context is the one the effects already
resumed on the first key. A track short enough to
loop could instead be rendered once into a buffer the mixer plays in a loop, at the
price of memory (a minute of mono at 48 kHz is 11.5 MB).

**What the effects' design keeps for this**, all already in it: the streaming `Voice` with
no allocation, sounds that are complete patches, buses as indices behind rows, a mixer that
sums buses, the set-up thread and its rings, and the web's worklet and its context resumed
once. Music adds streams to them and takes nothing out.
