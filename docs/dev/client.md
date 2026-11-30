# The client, its host, and the seam between them

Developer notes for the app crate's architecture while Bevy is being replaced by a hand-rolled
winit + wgpu engine (#2227). The engine is built beside Bevy; a second package,
`ascmearc-canary`, will host the same client on it; the Bevy version is deleted when the owner
is happy with the other. **Step 1, which this file tracks, makes the client frontend-agnostic
while it still runs on Bevy, with no change in behaviour or look.**

## The shape

```
host (Bevy today, the engine later)          client (the game: screens, input, saves, ...)
  window, keyboard, GPU, shaders
  ── InputEvent[] , dt ─────────────────────▶ Client::frame
  ◀───────────────────────────── Frame ──────
  puts the Frame on the screen
```

- **The client** (`crates/ascmearc/src/client.rs`) is the game as a host sees it: `Client::new`
  starts it, and then one call a frame, `Client::frame(input, dt) -> Frame`. Those two are its
  whole life ("The client's life", below). It ends as plain Rust state (the run, the screen
  stack, the settings, the input mode, the saves) with no Bevy in it.
- **The seam** (`crates/ascmearc/src/frontend/`) is the two types that cross:
  `frontend::InputEvent` (what happened at the window) and `frontend::Frame` (what to show and
  do). The module names nothing but `std` and itself: no Bevy, no `ascmearc-core`, no other
  crate, nothing else of this crate. A test in `frontend/mod.rs` reads its sources and lets
  every path start only at `std`, `core`, `self`, `super` inside the module, its submodules, or
  its own macros.
- **The host** (`crates/ascmearc/src/host.rs`, Bevy's) does three things a frame: `collect`
  translates Bevy's keyboard messages, the surface's size, and a request to close the window
  into `InputEvent`s, `drive` calls `Client::frame`, and the present systems show the `Frame`
  (the resource `host::Presented`).
  Everything the host owns is under `host/`: the camera, the console quads, their material, and
  the atlas textures (`crates/ascmearc/src/host/consoles.rs`), the free-glyph layer
  (`crates/ascmearc/src/host/free_glyphs.rs`), the glow layer
  (`crates/ascmearc/src/host/glow.rs`), bloom and the tint overlay
  (`crates/ascmearc/src/host/post.rs`), the offscreen target and the screenshot of `--capture`
  (`crates/ascmearc/src/host/capture.rs`), the log's plugin
  (`crates/ascmearc/src/host/log.rs`), and the shaders beside them
  (`crates/ascmearc/src/host/console.wesl` and the other `.wesl` files). It names nothing of
  the client's but the seam, and **no host system reads a client resource**.

**Where the seam types live, and why.** Both the client and the future engine must name
`Frame` and `InputEvent`, and the engine may depend on neither core nor the client. So the types
belong to the engine: `frontend/` moves, as it is, into `ascmearc-engine` when that crate is
made, and the client depends on the engine for them. Until then they are a module of this
crate that keeps the engine's rule (no dependency but `std`), which is what makes the move a
file move. They are not a crate of their own yet: a crate for two types that have one user is
the kind of thing the move would only have to undo.

## Input

`frontend::InputEvent` is `Key(KeyInput)`, `FocusLost`, `Resized { size, scale }`,
`SurfaceLost`, or `CloseRequested`.
`KeyInput` has the physical key (`KeyCode`), the logical key (`Key`: the character typed, or
one of the named keys the client tells apart), pressed or released, the text typed, and whether
it is a repeat. The game reads the keyboard only, so there is no pointer event; one is added
when something reads it.

- **`Resized` is how the client learns the surface**: its size in framebuffer pixels and the
  display's scale factor, sent with the first frame's input and again whenever either changes.
  The client keeps the last one (`Client::surface`) and lays the console out by it
  (`render::layout`, the first step of `Client::frame`). Until the first one nothing is laid
  out, and no atlas exists: the font is rasterized for the scale, so the atlas is built by the
  first layout, not at startup. The Bevy host reads its own window each frame and sends the
  event when the size it last sent differs (`host.rs::surface`; in `--capture` mode the size
  and scale of the flags, once).
- **A host draws nothing before the first `Resized` has arrived** (the contract is written in
  `crates/ascmearc/src/frontend/layers.rs`). The frames before it are of a client that has laid
  nothing out (a cell size of zero, consoles of one transparent cell); a host takes what they
  carry and shows none of them. The Bevy host's camera is spawned asleep (`is_active: false`,
  `host/consoles.rs::setup`) and `host.rs::collect` wakes it in the frame it sends the first
  `Resized`, which in the real app is the first frame.
- **`SurfaceLost` asks for everything again.** A host that lost what the frames gave it (a lost
  WebGL or WebGPU context, a lost device, a surface made anew with new textures) sends it, and
  the next frame carries every "only when it changed" payload, changed or not: `Client::frame`
  hands a `resend` flag to the steps that pack them (`render::layout` rasterizes the atlas
  again, since the client keeps no copy; `render::compose`, `glow::compose`, and
  `free_glyph::compose` send what they hold). The Bevy host never sends it (Bevy does not tell
  an app of a lost device); the engine's host will.
- **`CloseRequested` is the host asking to end**, and the host ends nothing by itself: the
  window's close button (and whatever else a host has for it) becomes this event, the client
  runs the frame as any other, saves the run, and answers in the same frame with `Frame::quit`,
  on which the host ends the process. So there is one way out, the client's, and the save on
  exit needs no hook into the host's shutdown. The Bevy host turns off Bevy's own closing
  (the window plugin's `close_when_requested`, `main.rs`) and passes `WindowCloseRequested` on
  (`host.rs::collect`).

- **`KeyCode`'s names are in the players' settings files** (`KeyBinding::to_text` writes the
  `Debug` name: `"ArrowUp"`, `"Numpad8"`), so a variant is never renamed. The list is the W3C
  `code` list, the same names winit and Bevy use, kept once in the macro
  `frontend::input::key_codes!`: the enum is made from it, and so is the Bevy host's table
  (`host.rs::key_code`), an exhaustive match, so a Bevy that gains a key fails to compile there.
- **The client reads no Bevy input.** `Client::frame` puts the frame's key events into
  `input::FrameInput`, which `input::route_keys`, their one reader, takes; `--keys` writes
  there too at startup. The held keys are `input::Held` (`Mods::held` reads it), updated from the
  frame's events before any is routed, and emptied when the frame lost the keyboard: the
  modifiers a press is read with are those held at the end of its frame, as they were with
  Bevy's `ButtonInput`.

## The frame

`frontend::Frame` grows a field in the change that makes the host read it from there, never
before. It has now:

| Field | What the host does with it |
|---|---|
| `atlas` | the glyph atlas's two bitmaps (`Atlas`: the 1:1 one and the supersampled one), **when it changed**: two new textures, which the console materials (and the free-glyph material) then read (`host/consoles.rs::AtlasTextures`) |
| `anims` | the console shader's animation table (`GridAnims`), **when it changed**: both console materials' uniform |
| `map`, `ui` | a `Console` each: the shader parameters (`ConsoleParams`, every frame: they hold the time), and the cells **when they changed** (`Cells`: the four per-cell textures' bytes) |
| `light` | the map's visual light **when it changed** (`Light`: the light texture's and the flag texture's bytes) |
| `glow` | the glow layer (`Glow`): the shader parameters every frame (`GlowParams`), and **when they changed** the quads (`GlowVertex`, four a glowing glyph: the instance as packed for the shader, its colour with it) and the glowing glyphs' atlas (`GlowAtlas`: `Rgba8Unorm` texels). Drawn twice from the same quads, the halos under the free glyphs and the glints over them (`host/glow.rs`) |
| `glyphs` | the free-glyph layer (`FreeGlyphs`): the shader parameters every frame (`FreeGlyphParams`), and **when they changed** the quads (`GlyphVertex`, four a glyph) and the sky mask (a `Bitmap`: the cells rain may fall in) (`host/free_glyphs.rs`) |
| `post.bloom` | bloom and the HDR target on the camera (`host/post.rs::sync_camera`) |
| `post.tint` | the tint overlay over the map: its clip and colour (`host/post.rs::update_overlay`; the client composes it, `render/post.rs::compose`) |
| `quit` | ends the process (`host.rs::drive` writes `AppExit`): the player quit (the client's systems ask through `client::HostRequests`) or the host sent `CloseRequested`. The client has saved by then |
| `capture` | `--capture`: asked once, in the frame to save; the host takes the screenshot, writes the PNG, and exits (`host/capture.rs`). The client counts the frames to it |

That is everything the renderer needs: nothing is read past the frame. The rule for what
crosses: **the frame carries data ready for the GPU, as the shaders take it** (per-cell byte
grids, vertex lists, uniform values, bitmaps), in framebuffer pixels and linear colour, so an
engine needs no font rasteriser, no palette, no content, and no rule of the game to draw it.

**The quad layers** (`crates/ascmearc/src/frontend/quads.rs`). The free glyphs and the glow
cross as lists of `#[repr(C)]` vertices, four a quad (corners clockwise from the top left; the
host makes the indices), as one interleaved buffer an engine can upload as it is; the Bevy host
splits them into its mesh attributes. An empty list draws nothing (Bevy's mesh may not be empty,
so its host draws one quad of no size: a host's quirk, not the frame's). The client's producers
keep what they last sent (`free_glyph::Sent`, the glow's instances) and send the quads again
only when the glyphs or glows differ.

**What changes rarely crosses only when it changed** (`frontend/layers.rs`): those fields are
`Option`s, and `None` means "as it was". The client knows what changed (a console's `dirty`
flag, the light's, a newly built atlas, the animation table's change tick), so nothing is
compared or copied to find out. The host therefore keeps what it was last given, and must take
what every frame carries, in order, even a frame it does not draw. The bytes are moved, never
copied: the client packs them into the frame, and the host takes them out of it into its
textures (`present` empties those fields of `host::Presented`). A frame costs what the upload
did before the seam (`cargo xtask bench-frames`).

**The atlas is two bitmaps and nothing else.** A slot is a rectangle of a bitmap that a cell
names by number; where the slots are (the slot size, the slots per row, the supersampling)
is in each layer's shader parameters. The frame says nothing of fonts or characters, so
whatever the client draws into a slot is the client's business (the owner, #2227: ASCII only,
a tileset maybe someday, and nothing is built for one). The client's half is
`render/atlas.rs::GlyphAtlas`: the font size, the cell size, each character's slot, and the
bitmaps of a newly built atlas until the frame takes them (`take_bitmaps`); it keeps no copy of
what the host has.

**The glowing glyphs' atlas is split the same way.** The client's half is
`render/glyph_glow.rs::GlyphGlow` (which glyph is in which slot, the slot's size, what it was
rasterized for); the texels cross in `Frame::glow` when the atlas is made. It is made when a
map has a cell height to make it for, never at startup: before that it has no texels, and the
host's texture is one empty texel.

**Shader types stay with the host.** `frontend::ConsoleParams` and `GridAnim` are plain
`#[repr(C)]` structs of numbers and arrays; the Bevy host converts them into its own
`ShaderType` structs (`host/consoles.rs`), which lay the uniform out for `console.wesl`; so
are `FreeGlyphParams` and `GlowParams` (the glow shader's `top`, which tells its two passes
apart, is the host's own and not in the frame).

## The client's life

Two calls, and nothing of the client runs anywhere else: Bevy's `Startup`, `PreUpdate`,
`PostUpdate`, and `Last` hold host systems only (the camera and the meshes, the present systems,
the capture).

**`Client::new(args)`** starts it, in this order: the font, the effect switches, and the visual
clock (`render::start`); the screens the command line asks for (`ui::start`: the main menu,
`--screen`); `--fire`, `--look`, and `--keys` (`input::start`; the keys wait as the first
frame's presses); then the warnings found before there was a log are logged
(`logging::log_early_warnings`).

**`Client::frame(input, dt)`**, in this order:

1. the input is taken (keys, the surface, `SurfaceLost`, `CloseRequested`) and visual time
   advances;
2. the frame begins (`render::begin_frame`): the layers that are pushed anew every frame (the
   free glyphs, the glows) are emptied, and the effect switches are made what the settings
   ask for now (`--reduced-effects` forces them off);
3. `render::layout`, once the surface is known;
4. the frame's systems (`ClientFrame`): input is routed, the simulation applies what it
   asked, the presentation reads the result;
5. the frame ends: if it is the last one (the player quit, or `CloseRequested`), the run is
   saved unless the quit command saved it (`save::on_quit`; on the web the page is then
   reloaded, since a page whose host ended would stand frozen), and a change in the settings
   or the keys is written (`settings::persist`);
6. the layers are packed (`render::compose`, `glow::compose`, `free_glyph::compose`) and the
   `Frame` is given, with `quit` if this was the last.

**What saves outside a frame.** The web build saves when the page is hidden or closed, and a
hidden page runs no frames: after each turn `save.rs::web_hooks::park_run` (a `ClientFrame`
system) parks a copy of the state, and a `visibilitychange`/`pagehide` listener writes it
(`storage.rs`, `docs/dev/saves.md`). The listener, the reload, and the keymap's file picker are
`web-sys`, the client's own, and no host's business.

**How the process ends.** On `Frame::quit`, after the frame that saved: the player's quit, the
window's close button, and Ctrl+C in a terminal (SIGINT; Ctrl+C or Ctrl+Break in a Windows
console). Ctrl+C reaches the client as `CloseRequested` because Bevy's `TerminalCtrlCHandlerPlugin`
is off (`crates/ascmearc/src/main.rs`): the host's handler (`crates/ascmearc/src/host/interrupt.rs`)
raises a flag that `collect` sends, and the exit code stays 130. These end it without a frame
that answers, and none of them saved on `main` before the client's `quit` either:
- the capture's own exit, once its PNG is written or its wait timed out (`host/capture.rs`); a
  capture's store is read-only and never writes;
- a second Ctrl+C, which ends the process at once (exit code 130, Bevy's `gracefully_exit`) for
  a client that does not answer the first;
- a renderer that failed: Bevy writes `AppExit` itself when its render thread panicked or wgpu
  reported an error (in `bevy_render`: the pipelined renderer, and the default `RenderErrorHandler`). It writes
  it after the frame's schedule, while the frame is extracted for rendering, and winit ends at
  the end of that update, so no frame of the client runs after it; the run keeps its last
  autosave;
- macOS's Quit menu item, which ends winit's loop with no update ("What the later steps must
  deal with", Closing).

Bevy's window plugin writes no exit: `close_when_requested` is off, so no window is despawned,
and its exit condition is `DontExit`.

**Logging.** The client writes its log lines with `tracing`'s macros (`warn!`, `error!`), never
through Bevy's prelude. Where they go is the host's: the Bevy host's `LogPlugin`
(`crates/ascmearc/src/host/log.rs`) prints them and, on desktop, also writes them into the
run's log file, which the client names (`crates/ascmearc/src/logging.rs`:
`create_log_file`, the crash reports, the early warnings; `docs/dev/releases.md`). The engine's
host will install its own `tracing` subscriber on the same file.

## In transition

`Client::new` and `Client::frame` take one more parameter today: `legacy: &mut World`, the Bevy
world that still holds most of the client's state as resources (which the client's plugins put
there: `main.rs` adds the host's plugin after them, since it starts the client). Its systems are
the schedule
`client::ClientFrame`, which `Client::frame` runs and nothing else does: input is routed, the
simulation applies what it asked (`game::SimSet`), the presentation reads the result. A new
client system is added to `ClientFrame`, never to Bevy's `Update`. What has moved out of the
world is a field of `Client` (so far the capture's frame count, the surface, and
`--reduced-effects`).

Some systems are not in the schedule: `Client::new` and `Client::frame` call them themselves,
as the methods they will become (Bevy's `run_system_cached`, which keeps their change ticks and
`Local`s between frames). The start's three (the screens, `--fire`/`--look`, `--keys`);
`render::layout` before the schedule, with the surface as its input; and after it
`save::on_quit`, `settings::persist`, and the three that pack the frame's layers:
`render::compose` (the consoles, the atlas, the light), `glow::compose`, and
`free_glyph::compose`.

One thing of Bevy's schedules is still under the client: its three message types
(`PlayerAction`, `SaveCommand`, `MenuChoice`) are Bevy messages, whose buffers Bevy swaps in
`First`. They become plain queues in step 5a.

`render/` is the client's half of rendering and `host/` the host's: no material, mesh, shader
type, or camera is left in `render/`, and the shader files are beside the host's materials
(Bevy names an embedded file by the source file that embeds it). The tests that check a
constant copied between Rust and a shader stay with the Rust constant, in `render/`, and read
the shader's source from `host/`.

The hard rules are unchanged and the seam leans on them: the presentation reads the perception
snapshot only; `dt` advances visual time and nothing else, so no outcome depends on the frame
rate; menus keep their fixed keys (the seam carries keys, not commands).

## The plan

Each step is one PR that keeps the game working, the screen snapshots and goldens unchanged,
and CI green.

1. **The seam, input, and the host's shape** (this step; #2227). `frontend/`, `Client`,
   `host.rs`; every client system that ran in `Update` runs in `ClientFrame` under
   `Client::frame`; the client reads `InputEvent`s; the frame carries post, quit, and
   capture.
2. **The consoles, the atlas, and the light through the frame** (done). `GlyphAtlas` split
   into the client's half (metrics, glyph slots, the bitmaps as bytes) and the host's (the
   textures); the frame carries the atlas bitmaps, the UI and map consoles as byte grids with
   their `ConsoleParams`, the animation table, and the visual light's texels and flags, each
   but the parameters only when it changed. `layout` is the client's, fed by
   `InputEvent::Resized`. Where it left the plan as first written: the atlas is not shared
   with a revision but moved once (the client keeps no copy, as the Bevy textures kept none);
   the atlas is first built by the first layout, since the scale arrives with the first
   frame; and the console shader's file stays in `render/` until step 3.
3. **The free glyphs and the circles through the frame** (done). The frame carries the
   free-glyph vertices, the circle instances as packed for the shader, the glyph-glow atlas, and
   the school colours; the host builds the meshes from them. No host system reads a client
   resource: `render/` is the client's producers, and the materials, meshes, shaders, and camera
   are under `host/`. Also here: `InputEvent::SurfaceLost`, and the rule that a host draws
   nothing before the first `Resized`. Where it left the plan as first written: the vertices
   cross interleaved, one `#[repr(C)]` struct a vertex, not as the Bevy mesh's separate
   attribute lists (an engine uploads them as they are); the school colours are part of the
   circle shader's parameters, not a field of their own (since #2240, which cut the rings and
   left the circle layer the glow layer, each glow's colour rides in its vertices); the sky
   mask of the rain crosses too (the free-glyph shader reads it); and an empty layer is an
   empty list, the one invisible quad being Bevy's need.
4. **The frame's edges** (done; "The client's life"). What ran outside `Client::frame` is
   a step of it or of `Client::new`: the startup systems, the effect switches, the buffers'
   clears, `settings::persist`, and the save on exit (`InputEvent::CloseRequested`, answered by
   `Frame::quit`). The client logs through `tracing` rather than Bevy's prelude macros. The web
   hooks (page hide, reload on exit, the keymap file picker) are `web-sys` and stay the
   client's. Where it left the plan as first written: the save on exit and the web's reload
   follow the client's own `quit`, not Bevy's `AppExit`, so an exit the client did not ask
   for no longer saves; Ctrl+C in a terminal, which Bevy's own handler turned into an
   `AppExit`, became a `CloseRequested` for that (the exits that remain are listed in "How the
   process ends"); `capture.rs`
   is wholly Bevy's screenshot and moved under `host/` rather than into the client; `logging.rs`
   lost its Bevy half to `host/log.rs`; and the glyph atlas got a revision number, the first of
   step 5's, for #2237.
5. **Inside the client: resources become fields, systems become methods.** By area, a PR
   each, the tests' behaviour untouched: (a) the run, the saves, the settings and their
   messages (`PlayerAction`, `SaveCommand`, `MenuChoice` become plain queues); (b) input and
   the screens (`route_keys`, `Screens`, `ScreenStack`, `InputMode`; the screen snapshot harness
   moves from a Bevy `App` to a `Client`); (c) the map's presentation (motion, effects,
   missiles, spells, shadows, lighting, the glyph emitters); (d) the UI's draw. The last one
   removes `ClientFrame`, the `legacy` parameter, and the client's Bevy imports (the math
   types come from `glam`, the colour type becomes the client's own).
6. **The crates.** The client becomes a library crate with no Bevy; `crates/ascmearc` keeps
   `main.rs`, the host, and the shaders. `frontend/` moves into `ascmearc-engine` when it
   exists, and `ascmearc-canary` is the client on the engine.

What the later steps must deal with, found while doing the first:

- **Change detection.** 38 `is_changed()`/`is_added()` reads in 17 files decide what is
  redrawn, recomposited, and uploaded. Fields of one struct have none: step 5 gives each
  watched piece of state a revision counter (or a dirty flag) and must keep every skip, or the
  frame cost moves (`cargo xtask bench-frames` before and after). The first is
  `GlyphAtlas::revision`: whatever names the atlas's slots (the free glyphs' quads) keeps the
  number it read them at, since a rebuilt atlas may have every glyph elsewhere at the same cell
  size (#2237).
- **Closing.** The engine's host sends `CloseRequested` for winit's `CloseRequested` and for
  Ctrl+C in a terminal, and ends on `Frame::quit`. A quit that gives no frame a chance (macOS's Quit menu item ends winit's
  loop at once) saves nothing today either; the autosave and its turn count are what cover it.
- **The atlas is on both sides.** The client lays out by the cell size and names glyphs by
  slot; the host needs the pixels. Hence its split in step 2, and the same for the glyph-glow
  atlas in step 3 (both done).
- **Shader types in client code** (done in steps 2 and 3). `ConsoleParams`, the animation
  table, and the circle and free-glyph parameters derived Bevy's `ShaderType`, and the circle and
  free-glyph producers packed Bevy mesh attributes. The frame carries plain `#[repr(C)]` values;
  the host keeps the derives.
- **A lost device.** `InputEvent::SurfaceLost` makes the client send everything again; the
  engine's host must send it when wgpu reports a lost device or the browser a lost context, and
  must make its textures anew from that frame.
- **Bloom is Bevy's.** The engine has to reproduce Bevy's bloom (its downsample and upsample
  chain on an HDR target, additive, threshold 1, no tonemapping) closely enough for the
  goldens, or the goldens are remade deliberately at the switch.
- **Time.** The host passes Bevy's `Time` delta, which is clamped (a long stall is at most
  0.25 s). The engine's host must clamp alike, or a stall skips animations.
- **The tests' apps.** Four test harnesses (`ui/screens.rs`, `ui/screen_snapshots.rs`) build a
  Bevy `App` from the client's systems; they follow the systems in step 5b.

## Tests

- `frontend/mod.rs`: the seam names nothing but `std` and itself (an allow list of path roots).
- `client.rs`: the client starts from the command line (the clock, the effects, the first
  screen, `--keys`); a frame begins with the pushed layers empty and the settings' effects; a
  changed setting is written in its frame, and the frame asked to close saves the run and says
  `quit`; a frame takes its input, advances visual time, and gives each request once;
  frozen time stands still; the capture is asked for once, in its frame; a frame carries the
  atlas, the table, and the cells when they changed (the first size, a new scale) and only the
  parameters when nothing did; after `SurfaceLost` the next frame carries every payload again,
  the same bytes, and the one after it none.
- `render/free_glyph.rs`, `render/glow.rs`: the quads' vertices; each layer's payloads cross
  when they changed, again when asked, and again when the atlas was rebuilt, though its cells
  are as large as before (#2237); the glow atlas is made only once there is a cell height.
- `host.rs`: keys keep their names across the seam; a press crosses with its text; the surface
  is the capture's or the window's; the camera sleeps until the first `Resized` is sent; a
  window asked to close is a `CloseRequested`.
- `host/free_glyphs.rs`, `host/glow.rs`: the frame's vertices as Bevy meshes (four vertices
  and two triangles a quad; an empty layer is one quad of no size).
- The screens' text snapshots and tests (`docs/dev/screens.md`) write their presses into
  `input::FrameInput` and hold modifiers in `input::Held`.
