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

- **The client** (`crates/ascmearc/src/client.rs`) is the game as a host sees it: one call a
  frame, `Client::frame(input, dt) -> Frame`. It ends as plain Rust state (the run, the screen
  stack, the settings, the input mode, the saves) with no Bevy in it.
- **The seam** (`crates/ascmearc/src/frontend/`) is the two types that cross:
  `frontend::InputEvent` (what happened at the window) and `frontend::Frame` (what to show and
  do). The module names nothing but `std` and itself: no Bevy, no `ascmearc-core`, no other
  crate, nothing else of this crate. A test in `frontend/mod.rs` reads its sources and lets
  every path start only at `std`, `core`, `self`, `super` inside the module, its submodules, or
  its own macros.
- **The host** (`crates/ascmearc/src/host.rs`, Bevy's) does three things a frame: `collect`
  translates Bevy's keyboard messages into `InputEvent`s, `drive` calls `Client::frame`, and the
  present systems show the `Frame` (the resource `host::Presented`).

**Where the seam types live, and why.** Both the client and the future engine must name
`Frame` and `InputEvent`, and the engine may depend on neither core nor the client. So the types
belong to the engine: `frontend/` moves, as it is, into `ascmearc-engine` when that crate is
made, and the client depends on the engine for them. Until then they are a module of this
crate that keeps the engine's rule (no dependency but `std`), which is what makes the move a
file move. They are not a crate of their own yet: a crate for two types that have one user is
the kind of thing the move would only have to undo.

## Input

`frontend::InputEvent` is `Key(KeyInput)` or `FocusLost`. `KeyInput` has the physical key
(`KeyCode`), the logical key (`Key`: the character typed, or one of the named keys the client
tells apart), pressed or released, the text typed, and whether it is a repeat. The game reads
the keyboard only, so there is no pointer event; one is added when something reads it. The
window's size is still read by the host (`viewport.rs`); it becomes an event in the plan below.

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
| `post.bloom` | bloom and the HDR target on the camera (`render/post.rs::sync_camera`) |
| `post.tint` | the tint overlay over the map: its clip and colour (`render/post.rs::update_overlay`; the client composes it, `post::compose`) |
| `quit` | ends the process (`host.rs::drive` writes `AppExit`); the client's systems ask through `client::HostRequests` |
| `capture` | `--capture`: asked once, in the frame to save; the host takes the screenshot, writes the PNG, and exits (`capture.rs`). The client counts the frames to it |

Everything else the renderer needs (the two consoles, the visual light, the free glyphs, the
circles, the atlases) is still read by the render systems from the client's resources; the plan
moves each across. The rule for what crosses: **the frame carries data ready for the GPU, as the
shaders take it** (per-cell byte grids, vertex lists, uniform values, bitmaps), in framebuffer
pixels and linear colour, so an engine needs no font rasteriser, no palette, no content, and no
rule of the game to draw it.

## In transition

`Client::frame` takes one more parameter today: `legacy: &mut World`, the Bevy world that
still holds most of the client's state as resources. Its systems are the schedule
`client::ClientFrame`, which `Client::frame` runs and nothing else does: input is routed, the
simulation applies what it asked (`game::SimSet`), the presentation reads the result. A new
client system is added to `ClientFrame`, never to Bevy's `Update`. What has moved out of the
world is a field of `Client` (so far the capture's frame count).

Still outside `Client::frame`, in Bevy's own schedules: `Startup` (the first screens, `--fire`,
`--keys`), `PreUpdate` (`render::sync_effects`, `render::layout`, the free-glyph and circle
buffers' `clear`), `PostUpdate` (the uploads and meshes: host work that reads client
resources), `Last` (`settings::persist`, `save::save_on_exit`), and `First`
(`viewport::sync_from_window`).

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
2. **The consoles, the atlas, and the light through the frame.** `GlyphAtlas` splits into the
   client's half (metrics, glyph slots, the bitmaps as bytes) and the host's (the textures); the
   frame carries the atlas bitmaps (shared, with a revision, uploaded when it changes), the UI
   and map consoles as the byte grids `render::upload_cells` builds today with their
   `ConsoleParams` and animation table, and the visual light's texels and flags. `layout`
   becomes the client's, fed by a new resize event (size and scale) that replaces
   `viewport.rs`'s polling.
3. **The free glyphs and the circles through the frame.** The frame carries the free-glyph
   vertices, the circle instances as packed today, the glyph-glow atlas, and the school colours;
   the host builds the meshes from them. After this step no host system reads a client
   resource: `render/` is split into the client's producers and the host's materials, meshes,
   shaders, and camera (under `host/`).
4. **The frame's edges.** What still runs outside `Client::frame` moves into it or into
   `Client::new`: the startup systems, `sync_effects`, the buffers' clears, `settings::persist`,
   and the save on exit (a new close-requested event, answered by `Frame::quit`). The
   client logs through `tracing` rather than Bevy's prelude macros. The web hooks (page hide,
   reload on exit, the keymap file picker) are `web-sys` and stay the client's.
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
  frame cost moves (`cargo xtask bench-frames` before and after).
- **The atlas is on both sides.** The client lays out by the cell size and names glyphs by
  slot; the host needs the pixels. Hence its split in step 2, and the same for the glyph-glow
  atlas in step 3.
- **Shader types in client code.** `ConsoleParams`, the animation table, and the circle and
  free-glyph parameters derive Bevy's `ShaderType`, and the circle and free-glyph producers
  pack Bevy mesh attributes. The frame carries plain `#[repr(C)]` values; the host keeps the
  derives.
- **Bloom is Bevy's.** The engine has to reproduce Bevy's bloom (its downsample and upsample
  chain on an HDR target, additive, threshold 1, no tonemapping) closely enough for the
  goldens, or the goldens are remade deliberately at the switch.
- **Time.** The host passes Bevy's `Time` delta, which is clamped (a long stall is at most
  0.25 s). The engine's host must clamp alike, or a stall skips animations.
- **The tests' apps.** Four test harnesses (`ui/screens.rs`, `ui/screen_snapshots.rs`) build a
  Bevy `App` from the client's systems; they follow the systems in step 5b.

## Tests

- `frontend/mod.rs`: the seam names nothing but `std` and itself (an allow list of path roots).
- `client.rs`: a frame takes its input, advances visual time, and gives each request once;
  frozen time stands still; the capture is asked for once, in its frame.
- `host.rs`: keys keep their names across the seam; a press crosses with its text.
- The screens' text snapshots and tests (`docs/dev/screens.md`) write their presses into
  `input::FrameInput` and hold modifiers in `input::Held`.
