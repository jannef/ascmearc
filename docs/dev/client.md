# The client, its host, and the seam between them

The game is the client on the engine: the `ascmearc` binary, the web build, the terminal, the
captures, and the goldens. The client is a library that names no window and no GPU; the engine
knows nothing of the game. What each type and function does is in the crates' `//!` and `///`;
this file keeps the rules that span them.

## The crates

| Crate | What | May depend on |
|---|---|---|
| `ascmearc-engine` | the seam: `Frame`, `InputEvent`, the sound's plain types | `std` alone |
| `ascmearc-pump` | the loop every host shares: `App`, `Exit`, the time, the signals | the seam |
| `ascmearc-render` | the wgpu renderer and its WGSL | the seam, `wgpu` |
| `ascmearc-audio` | the mixer (alone for wasm32); off the web the output on cpal | the seam |
| `ascmearc-host` | the window, the capture, the page | the four above, `winit` |
| `ascmearc` | the client: input, screens, saves, what to draw | the seam alone |
| `ascmearc-app` | the game: the client on `ascmearc-host` | |
| `ascmearc-tui` | the game in a terminal ("The terminal host") | the seam, `ascmearc-audio` |

- **The engine has no features**: what a target lacks, its `Cargo.toml` target tables leave
  out.
- **The seam depends on nothing**, so both the client and every host can name `Frame` and
  `InputEvent`; the client re-exports it as `crate::frontend`.
- **The client depends on the seam alone** (#3384): no winit, wgpu, or sound device is in its
  tree, so a host of another kind builds on it. `cargo tree -p ascmearc-tui` has no winit or
  wgpu.
- **The start is the library's** (`crates/ascmearc/src/startup.rs`): the desktop, the page,
  and the terminal call the same `locate`, `prepare`, and `Prepared::start`, so they cannot
  drift. A binary installs its host's log before `prepare`, which logs.
- **A capture never opens a window**: `--capture` runs `run_headless`, which has no winit in
  it; `run_window` refuses a client that will ask for a capture before it opens anything. No
  test, script, or agent runs the game without `--capture` (xtask's `run_game` refuses).

## The seam

```
host (the engine's)                          client (the game)
  window, keyboard, GPU, shaders
  ── InputEvent[] , dt ─────────────────────▶ Client::frame
  ◀───────────────────────────── Frame ──────
  puts the Frame on the screen
```

`Client::new` starts the client and `Client::frame(input, dt)` runs one frame; nothing of the
client runs anywhere else. `dt` advances visual time and nothing else, so no outcome depends on
the frame rate. The seam carries keys, not commands, so menus keep their fixed keys.

### Input

- **`Resized` is how the client learns the surface** (framebuffer pixels and the scale), sent
  with the first frame's input and whenever either changes. The atlas is built by the first
  layout, never at startup: the font is rasterized for the scale.
- **A host draws nothing before the first `Resized` has arrived** (`Pump::may_draw`; the
  contract is in `crates/ascmearc-engine/src/layers.rs`). It still takes those frames.
- **`SurfaceLost` asks for everything again**: a host that lost what the frames gave it (a lost
  device, context, or surface) sends it, and the next frame carries every payload, changed or
  not. The client keeps no copy of the atlas; it rasterizes it again.
- **`CloseRequested` is the host asking to end, and the host ends nothing by itself.** The
  client saves in that frame and answers with `Frame::quit`. One way out, the client's, so the
  save on exit needs no hook into the host's shutdown.
- **`KeyCode`'s names are in the players' settings files**, so a variant is never renamed. The
  list is the W3C `code` list, kept once in `key_codes!`; the host's winit table is made from
  it, and a test holds every name to winit's key of that name.
- **The mouse is told in framebuffer pixels**. `ConsoleLayout::cell_at` alone turns them into a
  cell of the console, and `MapGrid::pos_at` into one of the level: each on the numbers the last
  frame drew by. In plain play what it points at is a mode, `InputMode::Point`, which any key
  ends; a click on the map goes to `Gameplay::click`, through `route_keys`.
- **The client reads no window's input**: the frame's key events go into its
  `input::FrameInput`, whose one reader is `input::route_keys`. The modifiers a press is read
  with are those held at the end of its frame.

### The frame

- **`Frame` grows a field in the change that makes the host read it**, never before.
- **The frame carries data ready for the GPU, as the shaders take it** (byte grids, vertex
  lists, uniform values, bitmaps), in framebuffer pixels and linear colour. An engine needs no
  font rasteriser, no palette, no content, and no rule of the game to draw it.
- **What changes rarely crosses only when it changed**: those fields are `Option`s, `None`
  meaning "as it was". The client knows what changed, so nothing is compared or copied to find
  out. The host keeps what it was last given and must take every frame, in order, even one it
  does not draw. The bytes are moved, never copied (`Renderer::take`).
- **The atlas is bitmaps and nothing else**: the frame says nothing of fonts or characters,
  so what the client draws into a slot is the client's business (the owner, #2227: ASCII only,
  a tileset maybe someday, and nothing is built for one). The terminal host reads each slot's
  character, `Atlas::chars`; the GPU hosts ignore it.
- **Shader types stay with the host**: the seam's parameters are plain structs of numbers,
  packed by the renderer (`crates/ascmearc-render/src/bytes.rs`, held to the WGSL by a test).
- **`Frame::wait` sets the frame pace**: how long a window or page may wait before the next
  frame if nothing happens. The client asks the graphics quality's pace while anything moves
  and the slower `still` pace while nothing does (`assets/data/looks/pace.toml`, `client/pace.rs`).
  Input brings a frame at once. Never a wait during the death scene's burn, under a tint or
  warp over a run, while a sound waits to start, or while a fill measure is out.
  The cost of a frame: `cargo xtask bench-frames`.

### The quad layers

- **What only animates is the shader's**: a free glyph (a `GlyphInstance`) on a curve (a bob,
  a pulse), with a look (the unaware mark's breath, a band's sway, a shimmer, a cycle), or lit
  by the map's light keeps the same instance while it animates or the light under it
  flickers. A scene where nothing moves and the light holds sends no glyphs.
- **Producers keep what they last sent** and push anew only when it differs
  (`FreeGlyphs::renew`, `FreeGlyphs::keep`). Nothing else compares the glyphs: a diff of the
  bytes was tried and dropped, since a title or death repaint changes most of its dabs.

### Morphing

A free glyph can be drawn as a shape between two glyphs (`GLYPH_MORPH`). Coverage cannot make
such a shape, so the atlas has a third bitmap, the signed distance to each slot's ink
(`Atlas::sdf`). Only the free glyphs bind it; the console layers read no distance field (the
glyph normals that did were removed, the owner, 2026-12-02). At either end a morph draws exactly
as the plain glyph, so the coarser field never pops.

### Particles

Three things cross, none of them a particle: the kinds table, the emitter list, and the cell
mask (`crates/ascmearc-engine/src/particles.rs`). **Every particle is a pure function of its
rows, its place in its emitter, and the frame's visual time**: nothing is kept from frame to
frame. The seam's `evaluate` is the reference in plain Rust; the shader's `mote` is the same
function, line for line. Change both together: a test on a real device holds them. The random
numbers are one 32-bit integer hash both sides compute exactly. The renderer holds no limit of
its own: the budgets are the client's (`assets/data/looks/particles/limits.toml`).

## The client's life

`Client::frame` runs, in this order: the input taken; the frame begun (visual time, the effect
switches, the per-frame layers emptied); the layout; a run under way takes one step a frame, an
hour's wait one every `WAIT_STEP` by the clock (`Client::run_on`; a key pressed stops it after that
step, and does nothing else: the owner's call); the input routed and the menu's choice applied; the
actions applied to the run, the saves, the autosave; the screens follow the run; the presentation
and the UI drawn and packed; the frame ended (saved and persisted on the last); the `Frame` given.

- **What saves outside a frame**: a page saves when it is hidden or closed, and a hidden page
  runs no frames, so a page listener calls `Client::on_page_hidden` between frames.
- **How the process ends**: on `Frame::quit`, after the frame that saved. Ctrl+C, SIGTERM, and
  SIGHUP reach the client as `CloseRequested` (`crates/ascmearc-pump/src/interrupt.rs`), with
  the signal's exit code. Only a capture's own exit and a second Ctrl+C end it without a
  frame that answers.
- **The client is plain Rust state and plain calls**: each step is a function of the fields it
  needs, and what a step remembers is a field of the state it belongs to. What a step decides,
  it returns. The screens' tests and snapshots run a `Client` with no host
  (`crates/ascmearc/src/client/testing.rs`).
- **The queues** are emptied as each frame begins: a reader sees this frame's and nothing
  older. `render/` is the client's half of rendering: no pipeline, texture, or shader is in it.

## Change

What is redrawn or uploaded only on a change learns of it from
`crates/ascmearc/src/client/watch.rs`: a `Revision` from one process-wide counter, a
`Tracked<T>` value, and a reader's `Seen`.

- **Borrowing a `Tracked` mutably gives it a new revision**, changed or not: a writer that may
  leave the value as it was reads first and writes on a difference.
- **A reader looks once each time it runs, first thing**, before any early return.
- **A reader keeps one `Seen` for each piece it watches**, a field of its own state.
- **A step that runs only while there is a run looks only then**.
- **The map's steps do not watch the run**: `present` looks once a frame and hands each its
  `Beat` (`crates/ascmearc/src/ui/presentation.rs`).
- **Assign through the tracker**: `**settings = new` keeps the piece; `*settings = new.into()`
  makes another.
- **`Tracked` has no `Clone` and no `PartialEq`**, on purpose.

## The engine's renderer

`ascmearc-render` draws `Frame`s into whatever texture view it is given; the window and its
surface are the host's.

- **wgpu is pinned exactly** (and `naga`, its dev-dependency, at the same version): its
  pictures are the goldens, so an upgrade is a deliberate task.
- **A host's three calls**: `Renderer::new` once; `Renderer::take` for every frame, drawn or
  not; `Renderer::draw` to draw what was last taken.
- **The shaders are plain WGSL**, joined in Rust (`crates/ascmearc-render/src/shaders.rs`):
  no import. A constant copied between Rust and a shader is held by a test beside the Rust
  constant (`render::shader_source`).
- **The pipelines are built once**, all before the second frame or a run's first (the title's
  first waits only for its own: software WebGPU compiles each slowly): switching the light mode
  chooses another pipeline. Each
  bind group entry is visible only to the stages that read it (a test holds the layouts).
- **No unsafe** but the Dock icon's AppKit call (`crates/ascmearc-host/src/dock.rs`), the
  speakers' CoreAudio read, the sound threads' priority on macOS
  (`crates/ascmearc-audio/src/priority.rs`), and the web's audio module
  (`crates/ascmearc-worklet`: its exports and its region's views): the uniforms are packed by hand.
- **The layer order** is in `rendering.md` "The layers".
- **Bloom has no tonemapping**: a colour within display range is unchanged, so a frame with
  nothing overbright is the same picture with bloom and without. Two halos, a tight one and a
  wide one, not one: one wide Gaussian washed a grey band about a bolt (the owner, #2255). The
  numbers are the look, and the owner reviews it.
- **Eye adaptation** (the owner's idea, #2257, pushed hard on the owner's word, #2263): a very
  bright flash dims the rest of the screen hard and briefly, and the halos are added
  undimmed. It is on with bloom, with no setting of its own. A capture shows the adapted picture.
- **The engine's drawing tests are `#[ignore]`d and CI runs none** (2026-12-05): run them with
  `cargo test -p ascmearc-render -p ascmearc-host --lib -- --ignored --skip particle_stress`
  (`golden.md` "Renderer tests").

### The LOS mask

Only cells in sight get the visual effects, applied after anything that blurs (#2544, the
owner): a cell is in sight where the light flags have `LIT`, or `MARKED` (a running spell
effect or a burning missile was seen over it this frame). Bloom's halos, the console's glow and haze,
and the glow layer show nowhere else (`crates/ascmearc-render/src/sight.wgsl`).

## The engine's host

`ascmearc-host` is the window, the keyboard, and the way out, on the shared loop of
`ascmearc-pump`. The client is an `App` to it: one method, `frame`.

- **Two loops**: `run_window` (winit, a surface) and `run_headless` (no winit, no surface).
  What they share has no platform in it and is tested with none (`pump.rs`, `keys.rs`,
  `events.rs`, `interrupt.rs`).
- **winit is pinned exactly**, as wgpu is: the keys' names and the window's events are its own.
- **The surface's size is read each tick, not listened for**; a zero side is not told or drawn.
- **Time is the wall clock between two ticks, at most `MAX_DT`** (a stall would otherwise skip
  animations); the first frame's is 0.
- **Closing**: the close button, Ctrl+C, SIGTERM, and SIGHUP are each a `CloseRequested`, and
  the loop ends only on `Frame::quit`. A second SIGINT or SIGTERM ends the process at once; a
  second SIGHUP does not (a hangup can send two, and the run must still save).
- **macOS's Quit menu item saves**: winit still calls `exiting`, where the client gets a last
  frame with `CloseRequested` (`Pump::last_frame`).
- **The surface is sRGB**; the frame's colours are linear. The host starts no thread, so its
  exit has no join to hang in.
- **A capture's run waits only for the GPU**, never more than a frame ahead of it, and draws
  only the frame it captures (`ASCMEARC_DRAW_EVERY_FRAME=1` draws them all, for
  `bench-frames`). A capture without `--freeze-time` is taken with the visual clock barely
  moved; every golden entry freezes time.

## The engine's web host

The same `ascmearc-host` built for wasm32 runs the `App` on a `<canvas>` with WebGPU
(`run_web`). The web build is the client on it (`cargo xtask web`, `releases.md`).

- **Nothing on the web startup path touches `std::fs`**, and `std::time::Instant` panics in a
  browser: the clock is `web-time`'s. The saves and settings are in localStorage
  (`crates/ascmearc/src/storage.rs`).
- **It is winit's web backend**, not listeners of our own, under the same key table and test.
  One backend, WebGPU: no WebGL, and no naga in the page. No WebGPU ends the loop with an error.
- **The page owns the canvas** (its layout and focus); the host never sizes or styles it.
- **Nothing blocks**: `run_web` returns once the loop is set going.
- **A hidden page's client does not run**; it saves on its own page-hide hook. A page left (not
  into the back-forward cache) gets a last frame with `CloseRequested`. A client that quits
  reloads the page, since a page cannot close.
- After changing the web build run `cargo xtask web-smoke` and read the screenshot; the
  engine's host alone has `cargo xtask engine-web-smoke` (`cli.md`).

## The terminal host

`crates/ascmearc-tui` runs the client in a terminal with crossterm (`cargo dev-tui`).

- **Its host names only the seam, the engine's sound, the shared loop, and crossterm**, never
  the client, `ascmearc-host`, or the renderer; a source test in `host/mod.rs` keeps it so.
- **A cell is its slot's character** (`Atlas::chars`); no font is loaded. A character the
  terminal would not draw a column wide, and under `--ascii` every one past ASCII, goes through
  the fallback table (`host/chars.rs`).
- **Every GPU effect is dropped**: glow, particles, bloom, the burn, the warp, occlusion, the
  air, the highlights, glyph animation. The client starts with reduced effects on.
- **The frame carries facts both hosts read; turning them into colours on the CPU is the
  terminal's own** (the owner, 2026-12-22). Nothing is added to the core, the frame, or the
  client for the terminal alone.
- **Flat light and the snow**, steady (`host/light.rs`, `host/snow.rs`); the shading itself is
  `host/shade.rs`. The snow is gameplay information, so the terminal draws it too,
  flat, as the shader draws it per pixel.
- **The numpad is told apart only with the kitty protocol**; without it, Home, PageUp, End,
  and PageDown are default diagonals for every client (`settings/bindings.rs`).
- **Stderr points at the log file** while the alternate screen is up. Leaving restores the
  terminal on quit, on an error, and on a panic of the host's thread (a helper's, which the
  game survives, only goes to the log). SIGTERM, SIGHUP, and SIGINT from outside are
  `CloseRequested`, and an error gives the client its last frame, so the run is saved. Ctrl+C
  in raw mode is a key. **On Windows** a closed console window ends the process before it can
  save, so the run is as its last autosave left it: holding the process open takes `unsafe`. Nor
  is stderr put aside there: a helper thread's panic is written over the picture. Nobody has
  played it on Windows yet: what is said of it here is read from the code.
- **Sound is the window host's output** (`ascmearc-audio`'s `sound.rs`), never hushed for
  focus. **No sound over SSH, by design** (the owner, 2026-12-15): the game sounds on the
  machine it runs on.

## The engine's mixer

`ascmearc-audio` mixes the buffers of a sound set with the plays the seam carries. The design
is `docs/design/audio.md` §2 and §6.

```
game's thread (the host)     set-up thread (audio/setup.rs)       audio thread (the callback)
  frontend::Audio ─▶ Feed ─── Command: levels, hush, speakers, plays, stop ─▶ Mixer::command
                             renders with the BufferMaker ─ Supply<B, S> ─▶ Mixer::supply
                             frees ◀──────────────────────── Garbage<B, S> ── Mixer::garbage
                             renders the missed ◀─────────── u32 ───────── Mixer::misses
```

- **Nothing audio runs on the game's thread**: it forwards plain values, and that is all. It
  renders nothing, holds no buffer, and frees none (the owner's rule).
- **The engine never knows a sound**: no synthesiser in the mixer. **No sample crosses the
  seam**: a play names a buffer by its number in the set.
- **The mixer opens no device and starts no thread.** `Mixer::new` makes all the memory it will
  ever use; after that nothing in it allocates, frees, locks, or logs
  (`tests/audio_no_alloc.rs`).
- **No number of the mix is written in code**, only the ceilings: the mixer plays nothing until
  `mix.toml`'s numbers come.
- **A mix is the same bits in any cut into blocks and on every platform**: every level is a
  closed formula of the frame count, the arithmetic is plain IEEE in a fixed order, and the only
  transcendental calls are libm's `cos` and `sin` (`maths_tests.rs` refuses any other).
- **Nothing leaves the mixer without its name, and nothing is dropped in the callback**: what
  is ready to leave goes back to the set-up thread on the garbage ring.
- **A late sound is never played late**: a play that finds the ring full is dropped.
- **The device's channels** are the owner's table (`docs/design/audio.md` §6.7, `layout.rs`).

**What an output must do** (the desktop's and the web's worklet both): own a `Mixer` in its
callback and one `Feed` on the host's thread, calling `Feed::reopened` for each new mixer;
between blocks take supplies while `Mixer::can_supply`, then every command; call `process`;
then hand the garbage and the misses back, the garbage ring sized from the constants, not a
number of its own; in the callback state's `Drop`, `let_go` until `None`.

## The desktop's output

The set-up thread, the callback, and the host's handle (`output.rs`). Every native build of
`ascmearc-audio` needs ALSA's headers on Linux (`libasound2-dev`), so every Linux CI job that
builds the workspace installs them.

- **The audio thread is never handed a buffer it would free**: a buffer is handed over under a
  number only when the one before it has come back, and the set-up thread's reference is always
  the last.
- **The set-up thread opens nothing until the first mixer numbers come**; at each wake it empties
  the rings and asks the system for its default output. A different default reopens.
- **Why both the error hook and the wake look** (cpal 0.18's documentation and changelog;
  CoreAudio also by a run, 2026-12-02): a lost device is `DeviceNotAvailable` on every backend
  (on CoreAudio a rate change is `StreamInvalidated`). A changed system default is `DeviceChanged`
  on CoreAudio, not reported on WASAPI (cpal 0.18.2), and on ALSA moved by the sound server under
  `default`: the wake catches the last two by the device's name. macOS's built-in speakers open
  at 48 000 Hz, two channels with no positions.
- **A panic ends the sound for the run, and the game goes on** (#3242): the callback is caught
  and silent, the set-up thread ends with `News::Stopped`, the client tells the player once.
  Nothing restarts: a panic that came once would come again.
- **Each stream slot's order is kept**; a device that closes resumes each playing stream from
  its mark on the next.
- Hearing a tone, headphones in and out, a changed rate, and the latency by loopback are the
  owner's to try by hand: no sound may be made on the machine at night.

### Rendered ahead

The music is rendered ahead of the audio clock (#2451, the owner's design of 2026-12-02). The
`audio-ahead` thread renders each stream into a lock-free ring, `[music.ahead].lead` deep; the web's
worker does the same (below). Whose turn it is (`turns.rs`) and the ring (`ring.rs`) are one code.

- **The audio thread only reads**: `Reader::render` copies frames out of the ring; it never
  waits, locks, allocates, or frees. The gain, fades, stops, and levels stay on the audio
  thread, over what comes out, so they are heard at once. Not so a stream's own controls on the desktop, and a
  troupe's parts anywhere (`ascmearc_engine::Together`): they are rendered in, and a step, a door, or a death is
  heard in them up to the lead late (`[music.ahead].lead`; the web's `tunes.rs` `LEAD`).
- **A start is primed**: a stream reaches the mixer with its lead already made.
- **A stream that begins never silences another**: its long first work is done piece by piece
  (`Stream::ready`) while no other wants a batch; after 2 s it begins without what is missing, with
  a line in the log, and that comes in when it is there: late work is done in the same way
  (`Stream::late_work`). Only the streams' outbox waits for a start (`streaming.rs`), not the set-up
  thread; a `Stop` goes past it, and `InputEvent::AudioStarted` tells the client how late it was.
- **Nothing of a stream is discarded half-heard, re-rendered, or freed on the audio thread**: a
  `Play` is a new stream with its own ring, and an abandoned ring's stream is dropped on the
  render thread.
- **A dry ring is silence**, counted and logged at most once a second; the music goes on from
  where it was.
- **The render threads ask for a higher priority** (`priority::raise`: on macOS the
  user-interactive class), since a default-class thread ran dry when the machine was busy or
  the app not active (#2468). Measure with `cargo xtask music --bench-ahead` (`cli.md`).

## The web's output

The desktop's output moved into the browser (`docs/design/audio.md` §6.6): a worker is the
set-up thread and an `AudioWorklet` the audio thread, running **the same mixer** compiled to
wasm. No sample is made, mixed, or read on the page's thread.

- **The module** is `crates/ascmearc-worklet`, `audio.wasm`, not run through wasm-bindgen. **It
  imports only its memory**, which `cargo xtask web` checks in the built file. Built for speed and
  with SIMD, unlike the game: it needs Chrome 91, Firefox 89, or Safari 16.4, and an older browser
  plays silently, with a line in the log.
- **The worker renders the music, the worklet only plays it**: a second ahead, in batches of 20 ms, a
  message each, and it hears back what was played. Gains, fades, stops, levels, and a performer's
  pan and muffle act in the worklet; only what is in the notes, and mono, comes the second later.
  **A worker slower than the music still makes effects and builds pieces**, a share after each batch;
  a stream that runs dry is a line in the log. **It needs no threads
  and no shared memory**, so any host can serve the page.
- **The worklet allocates nothing after it is made** but the music's handlers between quanta,
  and nothing in `process()`. Its memory is grown to its maximum at once, so an allocation it
  cannot serve is a trap, not a pause; **the room is counted, not tried**, so a stream past it
  is refused with a line. It holds only rings, so every quality fits.
- **Autoplay**: the context starts suspended and is resumed inside a key or pointer gesture's
  own handler; a hidden page suspends it (the web's "mute when unfocused"), so its rings stay full.
- **Chromium** (Chrome for Testing 148, headless, macOS, 2026-12-02): a `WebAssembly.Module`
  passes to the worklet in `processorOptions` and a `MessagePort` to its scope, so neither
  fallback of `crates/ascmearc-worklet/js/audio.js` is taken; a key resumes the context, but
  Escape's keydown does not; the worklet answers messages before an offline context renders.
- **No reopening**: a context keeps its rate for its life. **No worklet, no sound**: one
  `no sound: ...` line and the game is silent.
- `cargo xtask web-smoke` plays the music fixture through the worker and the worklet against
  the desktop mixer's hash. Safari, Firefox, and a device changing its channel count are the
  owner's to try by hand.
