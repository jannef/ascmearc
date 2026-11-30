# The client, its host, and the seam between them

Developer notes for the app crate's architecture while Bevy is being replaced by a hand-rolled
winit + wgpu engine (#2227). The engine is built beside Bevy; a second package,
`ascmearc-canary`, hosts the same client on it ("The crates and the canary"); the Bevy version
is deleted when the owner is happy with the other. The client is frontend-agnostic and a
library of its own, and runs on both hosts with the same behaviour and, but for bloom, the
same look.

## The shape

```
host (Bevy's, or the engine's)               client (the game: screens, input, saves, ...)
  window, keyboard, GPU, shaders
  ── InputEvent[] , dt ─────────────────────▶ Client::frame
  ◀───────────────────────────── Frame ──────
  puts the Frame on the screen
```

- **The client** (`crates/ascmearc/src/client.rs`) is the game as a host sees it: `Client::new`
  starts it, and then one call a frame, `Client::frame(input, dt) -> Frame`. Those two are its
  whole life ("The client's life", below). It is plain Rust state (the run, the screen
  stack, the settings, the input mode, the saves) with no Bevy in it ("Inside the client").
- **The seam** (`crates/ascmearc-engine/src/frontend/`, the module `ascmearc_engine::frontend`,
  which the client crate re-exports as `crate::frontend`) is the two types that cross:
  `frontend::InputEvent` (what happened at the window) and `frontend::Frame` (what to show and
  do). The module names nothing but `std` and itself: no Bevy, no `ascmearc-core`, no other
  crate, nothing else of the engine. A test in `frontend/mod.rs` reads its sources and lets
  every path start only at `std`, `core`, `self`, `super` inside the module, its submodules, or
  its own macros. The rule is the module's, not the crate's: the engine's own code, beside it,
  may use winit and wgpu.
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
belong to the engine: `frontend/` moved, as it was, into `ascmearc-engine`, and the client
depends on the engine for them. It stays a module of the engine (not the crate's root) so that
the std-only rule, and its test, cover the seam and nothing else of the engine; and the client
names it `crate::frontend` (`lib.rs`: `pub use ascmearc_engine::frontend;`), so no path in the
client changed with the move. The key list's macro (`key_codes!`) is `#[macro_export]`ed for the
Bevy host's table, so it is also `ascmearc_engine::key_codes!`.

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
  (`Rendering::layout`, the first step of `Client::frame`). Until the first one nothing is laid
  out, and no atlas exists: the font is rasterized for the scale, so the atlas is built by the
  first layout, not at startup. The Bevy host reads its own window each frame and sends the
  event when the size it last sent differs (`host.rs::surface`; in `--capture` mode the size
  and scale of the flags, once).
- **A host draws nothing before the first `Resized` has arrived** (the contract is written in
  `crates/ascmearc-engine/src/frontend/layers.rs`). The frames before it are of a client that has laid
  nothing out (a cell size of zero, consoles of one transparent cell); a host takes what they
  carry and shows none of them. The Bevy host's camera is spawned asleep (`is_active: false`,
  `host/consoles.rs::setup`) and `host.rs::collect` wakes it in the frame it sends the first
  `Resized`, which in the real app is the first frame.
- **`SurfaceLost` asks for everything again.** A host that lost what the frames gave it (a lost
  WebGL or WebGPU context, a lost device, a surface made anew with new textures) sends it, and
  the next frame carries every "only when it changed" payload, changed or not: `Client::frame`
  hands a `resend` flag to the steps that pack them (`Rendering::layout` rasterizes the atlas
  again, since the client keeps no copy; `Rendering::compose`, `glow::compose`, and
  `free_glyph::compose` send what they hold). The Bevy host never sends it (Bevy does not tell
  an app of a lost device); the engine's host does ("The engine's host").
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
  its `input::FrameInput` (`Client::keys`), which `input::route_keys`, their one reader, takes;
  `--keys` writes there too at startup. The held keys are `input::Held` (`Client::held`;
  `Mods::held` reads it), updated from the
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
| `quit` | ends the process (`host.rs::drive` writes `AppExit`): the player quit (the main menu's Quit, `screens::Chosen::quit`; the pause menu's, `SaveCommand::SaveAndQuit`) or the host sent `CloseRequested`. The client has saved by then |
| `capture` | `--capture`: asked once, in the frame to save; the host takes the screenshot, writes the PNG, and exits (`host/capture.rs`). The client counts the frames to it |

That is everything the renderer needs: nothing is read past the frame. The rule for what
crosses: **the frame carries data ready for the GPU, as the shaders take it** (per-cell byte
grids, vertex lists, uniform values, bitmaps), in framebuffer pixels and linear colour, so an
engine needs no font rasteriser, no palette, no content, and no rule of the game to draw it.

**The quad layers** (`crates/ascmearc-engine/src/frontend/quads.rs`). The free glyphs and the glow
cross as lists of `#[repr(C)]` vertices, four a quad (corners clockwise from the top left; the
host makes the indices), as one interleaved buffer an engine can upload as it is; the Bevy host
splits them into its mesh attributes. An empty list draws nothing (Bevy's mesh may not be empty,
so its host draws one quad of no size: a host's quirk, not the frame's). The client's producers
keep what they last sent (`free_glyph::Sent`, the glow's instances) and send the quads again
only when the glyphs or glows differ.

**What changes rarely crosses only when it changed** (`frontend/layers.rs`): those fields are
`Option`s, and `None` means "as it was". The client knows what changed (a console's `dirty`
flag, the light's, a newly built atlas, the animation table's revision), so nothing is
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

**`Client::new(args, start)`** starts it with what the binary loaded before there was a client
(`startup.rs::prepare`, the same for both hosts: "The crates and the canary"; `client::Start`: the content, the settings and the keys with their store, and the run of a
command line that skips the menu; a failure there ends the process with a message and no
window), in this order: the font, the effect switches, and the visual clock (`Rendering::new`); the screens the command line asks for (`Client::start`: the main menu,
`--screen`), then `--fire`, `--look`, and `--keys` (the keys wait as the first
frame's presses); then the warnings found before there was a log are logged
(`logging::log_early_warnings`).

**`Client::frame(input, dt)`**, in this order:

1. the input is taken (keys, the surface, `SurfaceLost`, `CloseRequested`);
2. the frame begins: visual time advances and the effect switches are made what the settings
   ask for now (`Rendering::begin_frame`; `--reduced-effects` forces them off), the layers
   that are pushed anew every frame (the free glyphs, the glows) are emptied
   (`MapPresentation::begin`), and the client's queues are emptied;
3. `Rendering::layout`, once the surface is known;
4. the input (`Client::input`, `crates/ascmearc/src/client/steps.rs`): a keymap the browser's
   file picker delivered is taken (`controls_screen::receive_keymap`), the keys are routed to
   the screens or to play (`input::route_keys`), and a menu's choice is applied
   (`screens::apply_choice`: a run started, resumed, or left; `mods::apply`: the Mods screen's
   Apply). What they ask of the run and of the saves waits in the client's queues;
5. what the input asked, as plain calls on the client's own state: a changed setting's
   language is shown (`settings::apply_language`), the frame's actions are applied to the run
   (`game::apply_queued`), the save commands are acted on (`save::Saving::commands`: Save and
   quit, the dev snapshots), the autosave writes if it is due (`Saving::autosave`), and on the
   web the run is parked for the page's listeners (`Saving::park`); then the screens follow the
   run (`Client::follow`: the open ones read it again, `screens::refresh`; then what it opens,
   in this order: the story as a run begins, the dialogue, what was identified, the death
   screen, an encounter's question, a parting's, the level-up screen; and the message line
   waits at `--more--`, `more::wait`);
6. the presentation reads the result: the map's (`MapPresentation::present`,
   `crates/ascmearc/src/ui/presentation.rs`: a run is shown on the map grid, lit, and its
   glows and free glyphs pushed), then the UI's draw (`Client::draw`: `ui::draw` writes the UI
   console); and the layers are packed (the light, `glow::compose`, `free_glyph::compose`,
   `Rendering::compose`);
7. the frame ends: if it is the last one (the player quit, or `CloseRequested`), the run is
   saved unless the quit command saved it (`Saving::on_quit`; on the web the page is then
   reloaded, since a page whose host ended would stand frozen), and a change in the settings
   or the keys is written (`settings::Persisted::persist`);
8. the `Frame` is given, with `quit` if this was the last.

**What saves outside a frame.** The web build saves when the page is hidden or closed, and a
hidden page runs no frames: after each turn `save::Saving::park` (step 5 of the frame) parks
a copy of the state, and a `visibilitychange`/`pagehide` listener writes it (`storage.rs`,
`docs/dev/saves.md`; `Saving::new` installs the listeners when the client starts). The listener, the reload, and the keymap's file picker are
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
- macOS's Quit menu item, which ends winit's loop with no update (the engine's host saves
  there: "The engine's host", Closing; "What the later steps must
  deal with", Closing).

Bevy's window plugin writes no exit: `close_when_requested` is off, so no window is despawned,
and its exit condition is `DontExit`.

**Logging.** The client writes its log lines with `tracing`'s macros (`warn!`, `error!`), never
through Bevy's prelude. Where they go is the host's: the Bevy host's `LogPlugin`
(`crates/ascmearc/src/host/log.rs`) prints them and, on desktop, also writes them into the
run's log file, which the client names (`crates/ascmearc/src/logging.rs`:
`create_log_file`, the crash reports, the early warnings; `docs/dev/releases.md`). The engine's
host has the same for its binary to call, with the file the client made
(`crates/ascmearc-engine/src/host/log.rs`: `host::log::install`).

## Inside the client

**The client is plain Rust state and plain calls, and names nothing of Bevy** (step 5, done).
`Client::new(args, start)` and `Client::frame(input, dt)` take no world; no client type is a
Bevy resource, no client step a Bevy system, and none of its modules imports Bevy. A test
(`client.rs`: `the_client_names_nothing_of_bevy`) reads every source file of the crate and
fails on a `bevy::` or `bevy_` path in code outside the host's modules, which it lists
(`main.rs`, `host.rs`, `host/`): a new module is the client's unless it is added there. Since
step 6 the compiler holds it too: the client is the package's library, which `ascmearc-canary`
builds with no Bevy to name ("The crates and the canary").

**The fields of `Client`**: the command line (`Args`), the capture's frame count, the surface,
and `--reduced-effects`; the content (`GameContent`), the run (`Game`, there only while a run
is in progress), the saves' store (`SaveStore`) and what saving remembers from frame to frame
(`save::Saving`), the settings, the keys, their store, what was last looked at to be written
(`settings::Persisted`), and the three queues; the frame's keys and the held ones
(`input::FrameInput`, `input::Held`), the input mode (`InputMode`), the last target, the
developer overlays (`DevOverlays`), the screen stack (`ScreenStack`), the graveyard's store,
and what the screens that follow the run remember of it; the map's presentation
(`Client::map`, "The map's presentation", below); the UI console
(`render::console::Console`) and what the UI's draw remembers of what it drew (`ui::Drawn`);
and what the rendering keeps (`Client::rendering`, "The rendering's state", below). What was
a system over them is a plain function or method that `Client::frame` calls with the fields
it needs (`game::apply_queued`, `Saving::commands`, `Saving::autosave`, `Saving::park`,
`Saving::on_quit`, `settings::apply_language`, `Persisted::persist`, `Rendering::layout`,
`Rendering::compose`; the input's, the screens', and the UI's draw are the methods of
`crates/ascmearc/src/client/steps.rs`), and what was a system's `Local` is a field of the
state it belongs to.

**The rendering's state** (`crates/ascmearc/src/render/mod.rs`: `Rendering`, step 5e). One
field of the client with what the rendering keeps beside the consoles and the map's layers:
where the console sits (`ConsoleLayout`), the glyph atlas (`GlyphAtlas`) and its font, the
animation table (`AnimTable`), the visual clock (`VisualTime`), and the effect switches
(`Effects`). Its three steps are methods: `Rendering::begin_frame` advances the clock and
makes the switches what the settings ask for; `Rendering::layout` fits the UI console to the
surface and builds the atlas and the table; `Rendering::compose` packs both consoles, the
atlas, and the table for the frame. What the layout and the packing remember (what was last
laid out for, the settings and the table last packed) are its private fields. Everything else
reads it by reference: the map's steps through `presentation::Shared` (those six with the UI
console), the UI's draw the layout's number.

**The client's own small types** (step 5e). Vectors are `glam`'s (`Vec2`, `UVec2`, `IVec2`,
`Vec3`, `Vec4`): the crate Bevy's own math is made of, at the version Bevy has, so the tree
has one copy and the numbers are the same. The colour is the client's own
(`crates/ascmearc/src/render/color.rs`: `LinearRgba`, linear RGB with alpha, made from
content's sRGB bytes by the sRGB transfer function, bit for bit what Bevy's colour type
gave), and so is the rectangle (`crates/ascmearc/src/render/rect.rs`: `Rect`, a clip or a
glyph's ink).

**A system parameter became a struct of borrows.** `ui::Screens` (the screen stack with what
opening a screen reads) and `input::Gameplay` (what a press in play reads and writes) were
Bevy `SystemParam`s; they are plain structs of references to the client's fields, built for
the one call that needs them (`steps.rs`'s `screens!` is a macro so that each borrow is of a
field, and the rest of the client stays free beside it). Their bodies did not change.
`ui::Shown` is the same for the UI's draw: the client's state it shows, and two values (the
map's level origin, by which the look cursor is placed, and the layout's number,
`ConsoleLayout::generation`, where the system asked Bevy whether the layout had changed: only
`Rendering::layout` writes the layout, and it counts each write).

**What a system did later, the function returns.** `screens::apply_choice` started and ended
runs through Bevy's `Commands`, applied after it; it now returns a `screens::Chosen` (quit,
the run left, the run started or resumed), and `Client::apply_choice` makes the run the
client's, and takes the last picture of a run that was left off the map
(`MapPresentation::leave_run`: the map grid and the motion).

**The queues** (`crates/ascmearc/src/client/queue.rs`). `PlayerAction`, `SaveCommand`, and
`MenuChoice` were Bevy messages, whose buffers Bevy swapped in its `First` schedule. They are
`Queue<T>`s of the client, a `Vec` each: `Client::frame` empties them as the frame begins
(`Client::begin`), the input writes them, and whatever reads one reads this frame's and nothing
older. Several steps may read the same one: the actions are applied by `apply_queued` and
counted by the screens that open on the frame's action (`screens::converse`,
`screens::show_identified`); the menu's choices are read by `screens::apply_choice` and
`mods::apply`.

**The map's presentation** (`crates/ascmearc/src/ui/presentation.rs`, step 5c).
`MapPresentation` is one field of the client, `Client::map`, with everything that shows a
run on the map: the map grid, the motion, the missiles, the spell effects, the bursts, the
sound markers, the screen tints, the visual light with the shadows and the transient and
spell lights, the free glyphs, the glows, and the glowing glyphs' atlas. Its 21 systems are
plain functions of their modules, with the bodies they had; `MapPresentation::present` calls
them in the order their schedule chained them (where the schedule left two unordered, in the
order they were added), only while there is a run. What a system kept in a `Local` is a
field of `presentation::Memory`. The map's steps borrow the client's fields
(`&self.settings`, `&self.mode`, `&self.overlays`, the run), and of the rendering's state
what `presentation::Shared` names. Three of those were asked `is_changed()`: `present` looks
once a frame at the layout's `generation`, the animation table's revision
(`AnimTable::revision`, another for every table built), and the effect switches' value, and
hands the answers to the steps that asked (the map's draw, the motion, the spell glow's
colours).

**The tests of the input and the screens run a client and no host** (`ui/screens.rs`): a
`Client` made without one (`crates/ascmearc/src/client/testing.rs`: `Client::for_test`, and
what a test reads of it and sets in it; the font is parsed once for all of them), taken
through the steps the test names (`Client::begin`, `Client::route_keys`,
`Client::apply_choice`, and then what it adds: `Client::apply_actions`, `Client::on_death`,
...). The screen snapshots (`ui/screen_snapshots.rs`) run the same client through
`Client::input`, `Client::follow`, and `Client::draw`, and read the client's UI console
(`Client::console`; the map's presentation is not run, so the map's origin is where it
starts). The client's own tests (`client.rs`) call `Client::frame`.

**What the Bevy host still holds of the client**: the client itself (`host::Hosted`, a
resource of the host's), and a copy of the command line (`host::CommandLine`, for the
capture's size and scale). `host.rs::drive` calls `Client::frame(&input, dt)`.

## Change

What is redrawn, recomposed, or uploaded only when something changed has to learn that it did,
and a field of a struct has no Bevy change detection. The replacement is
`crates/ascmearc/src/client/watch.rs`, three small types:

- **`Revision`**: one state of one watched piece, a number from one counter of the process. No
  two states have the same one, of the same piece or of two, so a piece replaced by another (a
  new run after the last) never looks unchanged.
- **`Tracked<T>`**: a value and its revision. Reading it is free; **borrowing it mutably
  (`DerefMut`) gives it a new revision**, whether or not the borrower changes anything, which
  is what Bevy's `ResMut` did. So a writer that may leave the value as it was reads first and
  writes on a difference (`input::route_keys` hands the screens copies of the settings and the
  keys and assigns them only if a press changed them). `Tracked::made` is the revision it was
  made with: it says which value this is, for the readers that asked Bevy `is_added()` (a new
  run).
- **`Seen`**: what one reader saw of one piece when it last looked. `seen.changed(x.revision())`
  says whether the piece is at another revision and notes it; the first look always is.
  `changed_since_first` is the same with a first look that finds nothing changed (the settings
  as they were loaded are not written back; the first atlas is built from the first content).

The rules, which keep every skip where it was:

- **A reader looks once each time it runs, first thing**, before anything can return early:
  that is "changed since this system last ran". A look behind an early return leaves the
  change to a later run, which then redraws for nothing; two looks in one run make the second
  one blind.
- **A reader keeps one `Seen` for each piece it watches**, a field of its own state
  (`settings::Persisted`, `Client::language`, `steps::Follow` for the screens that follow the
  run, `more::Waited`, `presentation::Memory`, `Rendering`).
- **A step that ran only while there was a run looks only then**: the screens that follow the
  run were gated on it (`run_if`), so each returns before its look when there is none, and the
  first frame of a run is its first look.
- **Assign through the tracker**: `**settings = new` keeps the piece and gives it a new
  revision; `*settings = new.into()` would make another piece.
- **`Tracked` has no `Clone` and no `PartialEq`** on purpose: `settings.clone()` and
  `new != **settings` are the value's.

Watched this way since step 5a: the run, the settings, the keys, and the content; since step
5b the screen stack, the input mode, and the developer overlays (the UI's draw, the map's
draw, and the parting's dialog look at them); since step 5c the shadows
(`Tracked<Shadows>`, given a new revision only when they differ, as `set_if_neq` did; the
light's composite looks at them). A piece that moves becomes a `Tracked<T>` field and its
readers get a `Seen`. No read of Bevy's `is_changed()` is left: the last, the packing's of
the animation table, is a `Seen` of `AnimTable::revision` since step 5e
(`Rendering::compose`), and the UI's draw, which asked of the layout, compares
`ConsoleLayout::generation` since 5d.
The glyph atlas keeps its own number (`GlyphAtlas::revision`, #2237): what reads it stores the
number with what it built, which is the same idea by hand.

`render/` is the client's half of rendering and `host/` the host's: no material, mesh, shader
type, or camera is left in `render/`, and the shader files are beside the host's materials
(Bevy names an embedded file by the source file that embeds it). The tests that check a
constant copied between Rust and a shader stay with the Rust constant, in `render/`, and read
the shader's source from `host/` and the engine's port of it (`render::shader_sources`).

The hard rules are unchanged and the seam leans on them: the presentation reads the perception
snapshot only; `dt` advances visual time and nothing else, so no outcome depends on the frame
rate; menus keep their fixed keys (the seam carries keys, not commands).

## The engine's renderer

`crates/ascmearc-engine/src/renderer/` draws `Frame`s with wgpu: the first piece of the engine
beside the seam. It is behind the crate's `renderer` feature, off by default, so the Bevy client
(which depends on the crate for the seam alone) does not compile it; the crate's tests,
examples, and `clippy --all-targets` have it on through a dev-dependency of the crate on itself.
By itself it draws into whatever texture view it is given, and knows no window, no winit, and
no surface: `renderer/gpu.rs` has the device with no window (`Gpu::headless`) and `Offscreen`,
a texture read back as RGBA bytes; the window and its surface are the host's ("The engine's
host").

- **wgpu is exactly Bevy's** (`=30.0.1`, with the features `bevy_render` asks of it: `wgsl`,
  `dx12`, `metal`, `vulkan`, `fragile-send-sync-non-atomic-wasm`), so every tree has one copy and
  one build of it. A feature more (wgpu's own `std`, which Bevy leaves off) would build wgpu
  and all of Bevy above it twice, once for `cargo test --workspace` and once for `cargo dev`.
  `naga`, a dev-dependency, is the same one, for the shader tests.
- **A host's three calls**: `Renderer::new(gpu, format)` compiles the shaders and builds every
  pipeline, once; `Renderer::take(frame)` for every frame of the client, in order, drawn or
  not, takes what the frame carries into the textures and buffers; `Renderer::draw(target,
  size)` draws what was last taken. What a frame carries only when it changed is kept
  (`renderer/store.rs`): a texture is written in place, or made anew when its size changed
  (and the bind groups that name it with it); a quad layer's vertex buffer grows; the two quad
  layers share one index buffer.
- **The shaders are plain WGSL** (`renderer/console.wgsl` and the files beside it), embedded
  with `include_str!` and joined in Rust (`renderer/shaders.rs`): there is no import, a module
  is its parts one after another (`frame.wgsl`, `fullscreen.wgsl`, `lighting.wgsl`, then
  `console.wgsl`). `console`, `lighting`, `free_glyph`, `glow`, and `tint` are ports of the
  Bevy host's WESL: the same uniforms and the same fragment code word for word, Bevy's imports
  gone, the material's bind group written `@group(1)`. **Until the Bevy host is deleted a
  change to one is made to both**: a test holds every constant, function, and struct of the
  WESL against the WGSL, and the client's constant tests read both
  (`render::shader_sources`).
- **Two vertex shaders of our own**: `fullscreen` (one triangle over the screen, from the
  vertex index: the consoles, the tint, bloom's passes) and each quad layer's `vertex`, which
  puts framebuffer pixels into clip space with `clip_from_pixels` and the screen's size.
- **The bind group layouts are fixed** (`renderer/pipelines.rs`): group 0 is the frame's
  (`FrameParams`: the screen's size and the visual time), group 1 the layer's, its parameters at
  binding 0 and its textures at the numbers the Bevy materials had. The uniforms are packed by
  hand as WGSL lays them out (`renderer/bytes.rs`: the seam's types are plain `std`, and
  `unsafe` is forbidden, so nothing is cast), and a test holds each one's size against its
  struct in the shader.
- **The pipelines are built once**, fifteen of them: the four layers' (console, glow, free
  glyphs, tint), each for the output's format and for the HDR one; bloom's six (`bright`;
  `blur`, run five times: across and down for each halo, and once of no reach to take the
  overbright part to a quarter of the size; the exposure's `reduce` and `adapt`; the screen
  pass, `composite`; and `present`); and the UI console at one sample into the HDR screen. No
  shader cache of our own.
- **The draw order is the Bevy host's**: the map console, the glow's halos, the free glyphs, the
  glow's glints (the same quads, `top` set), the tint when the frame has one, the UI console;
  one pass, each layer over the last with straight alpha. With `Post::bloom` the pass goes into
  an `Rgba16Float` texture, all but the UI console; bloom's passes and its screen pass make the
  screen of it (another `Rgba16Float` texture), the UI console is drawn over that (one sample a
  pixel: a triangle over the screen gains nothing from more), and `present` copies it to the
  output. The UI is out of the scene so that nothing that reads the scene (the exposure, the
  halos) dims or lights it (#2257; the engine review on #2258); it is blended into a half-float
  screen as it was into the scene, so a frame with nothing glowing is the same to the byte
  (blended into the 8-bit output instead, it was 1 in 255 off at its antialiased edges).
  Without bloom, everything goes straight into the output in the one pass, as before. No
  tonemapping and no depth buffer. The scene's pass has four samples a pixel
  (`pipelines::SAMPLES`), as the Bevy host's camera has by default: the shaders still run once a
  pixel, but a quad off the pixel grid (a lightning bolt's turned segments, slanting rain) gets
  its edge pixels in part, and without it the bolt's segments showed gaps where they meet.
- **Bloom is the engine's own** (`renderer/bloom.rs`, `bloom.wgsl`; the owner, #2227: it need
  not match Bevy's). What the scene has over `BLOOM_THRESHOLD` (1: display white), in its own
  hue, is taken at half the size (each texel the mean of its four pixels, each thresholded
  first: a glyph's stroke is a pixel wide and would average away), and blurred twice, each a
  Gaussian across and then down reaching `BLOOM_REACH` sigmas (at most `BLOOM_MAX_REACH`
  texels): a **tight halo** of sigma `BLOOM_SIGMA` (0.14 of a cell's height) at half the size,
  added back times `BLOOM_GAIN`, and a **wide halo** of sigma `BLOOM_WIDE_SIGMA` (0.8) times
  `BLOOM_WIDE_GAIN`, blurred at a quarter of the size (the half-size part taken down by one
  linear-filtered sample a texel) and filtered up in the composite. Each blur takes its taps in
  pairs, one linear-filtered sample between two texels weighted as the Gaussian weighs them.
  Both cut the cost (#2259; 2560x1440, Apple M5 Pro, a renderer's `draw` with bloom on: 1.11
  to 0.40 ms at a 24 px cell, 1.35 to 0.42 ms at 32, 1.71 to 0.51 ms at 64; bloom off is 0.16)
  and change no pixel of the parity tool's pictures by more than 1 in 255. At a quarter of the
  size the wide blur keeps its whole reach up to a cell of `BLOOM_FULL_REACH_CELL` (80 px):
  at half the size it was cut short from 40 px, an edge to its halo at taller cells.
  Two and not one (#2255): one Gaussian of a third of a cell at 0.25 washed a wide grey band
  about the lightning bolt (the owner: "the blur is really strong"); a thin line lights the
  wide halo only faintly, its light spread thin, so the bolt keeps a crisp core with a close
  glow, while a broad glow (a fireball) fills it and gets its soft surround, as Bevy's chain of
  ever smaller targets does. What is still over 1 is clamped channel by channel, as Bevy's
  output with no tonemapping does: a hue-keeping roll-off was tried (#2255) and turned the
  fireball's yellow-white core a pastel orange, and the bolt's core is white in its data
  (`effects.toml`, its first band). A colour within display range is not changed at all: a
  frame with nothing overbright is the same picture with bloom and without (tested). The
  numbers are the look, and the owner reviews it; the goldens are remade for it at the switch,
  not before.
- **Eye adaptation** (`renderer/exposure.rs`; #2257, the owner's idea): when something very
  bright appears (a lightning bolt, a fireball), the rest of the screen dims a little and
  briefly, as eyes adapt, so the flash does not wash it out. It is on with `Post::bloom` and
  off with it (reduced effects turn bloom off), with no setting and no seam field of its own.
  - *Measured* on the GPU, with no readback: bloom's quarter-size overbright part is averaged
    down a sixteenth a pass (`reduce`) to at most `REDUCED` texels a side, which `adapt` reads
    whole: the screen's mean of what is over 1, its brightest channel. A glint, a gem, or a
    brazier is about 0.0001 (the parity tool's entries: 0.00003 to 0.00012); the lightning
    bolt and the fireball about 0.003.
  - *The target* is exactly 1 up to `EXPOSURE_FLOOR` (0.0005), then falls by
    `EXPOSURE_STRENGTH` (60) for each unit over it, never below `EXPOSURE_MIN` (0.75): about
    0.85 for the bolt and 0.87 for the fireball at their peaks. Kept small because those
    spells already darken the rest of the map on their own (`darken` in `effects.toml`, to
    0.65 and 0.7), and the two stack.
  - *Smoothed* in a pair of one-texel textures (`adapt` draws this frame's from the last; the
    screen pass reads it; it is copied over the last after), by the visual time between two
    drawn frames (`Renderer::draw`, from `ConsoleParams::time`; at most `MAX_DT`, as the
    host's): towards a darker target with the time constant `ATTACK` (30 ms: most of the way
    in under 100 ms), back with `RELEASE` (150 ms: most of the way in half a second), and
    exactly its target once within `EXPOSURE_SNAP` (the state is half floats). With no time
    between two frames (the first drawn, bloom's targets made anew, bloom turned on again, a
    frozen clock) it is its target at once, so a `--freeze-time` capture shows the adapted picture.
  - *Applied* in the screen pass, before the halos: the scene times the exposure. What is over
    1 is still clamped: the bolt's core stays white, and the fireball's shows a little more of
    its hue. A frame with nothing overbright is exactly 1, the same picture as before (the
    parity tool's seven byte-identical entries stay so).
  - *Cost*: `reduce` (three passes at 2560x1440) and `adapt` are small after the first;
    the UI's own screen and `present` are two full-size passes more. 2560x1440 on the M5 Pro,
    bloom on, on a busy machine: 0.53 to 0.71 ms at a 24 px cell, 0.70 to 0.78 at 32 (0.40 and
    0.42 before).
- **A lost device** loses the renderer and all it was given. `Gpu::lost` says so; the host
  makes a new `Gpu` and a new `Renderer`, sends the client `InputEvent::SurfaceLost`, and the
  next frame carries everything again (tested: a new renderer given a whole frame draws the
  same picture).

## The engine's host

`crates/ascmearc-engine/src/host/` is the window, the keyboard, the loop, and the way out:
what Bevy is to the client today. It is behind the crate's `host` feature (which turns on
`renderer`), off by default, so the Bevy build compiles none of it. `ascmearc-canary` is the
client on it ("The crates and the canary"). This section is the desktop's host; the same feature built for wasm32 is the page's
("The engine's web host").

- **The client is an `App`** to it (`host::App`, the engine's own trait, so the engine names
  nothing of the client): one method, `frame(&mut self, input: &[InputEvent], dt: f32) ->
  Frame`. The binary wraps its `Client` in one (`ascmearc-canary`'s `Hosted`).
- **Two loops.** `host::run_window(app, window)` opens a winit window (its title, its inner
  size in points or in framebuffer pixels, and, if the binary has one to give, the scale
  factor the client is told in place of the display's: the game's `--scale`) with a wgpu
  surface on it and runs until a frame
  says `quit` (`crates/ascmearc-engine/src/host/window.rs`). `host::run_headless(app, size,
  scale)` has no window, no winit, and no surface: it tells the client the size and scale
  once, and the frame that asks for a capture is drawn into an `Offscreen` and saved as a PNG
  with no alpha, which ends the run (`crates/ascmearc-engine/src/host/headless.rs`; the Bevy
  host's capture opens no window either). The binary chooses by its command line, as `main.rs`
  does today; a capture asked of the windowed loop is an error, and a client that says it will
  ask for one (`host::App::captures`) is refused before any window opens. Both return how the run ended
  (`host::Exit`: quit, a signal's exit code, captured), which the binary returns from `main`.
- **What the two share has no platform in it** and is tested with none:
  `crates/ascmearc-engine/src/host/pump.rs` (the input waiting for the next frame, the frame's
  time, when a frame may be drawn, when it is over),
  `crates/ascmearc-engine/src/host/keys.rs` and `crates/ascmearc-engine/src/host/events.rs`
  (winit's keys and window events as the seam's), and
  `crates/ascmearc-engine/src/host/interrupt.rs` (the signals). The window's loop and the
  page's also draw alike (`crates/ascmearc-engine/src/host/surface.rs`: the device, the
  surface, the renderer, and one frame put on the screen).
- **winit is exactly Bevy's** (`=0.30.13`, with the features the workspace's Bevy asks of it:
  `rwh_06`, `x11`, `wayland`, `wayland-csd-adwaita`), as wgpu is and for the same reason; so
  are `ctrlc` (no feature) and `tracing-subscriber` (`registry`, `env-filter`). ctrlc's
  `termination` feature would build it, and all of Bevy above it, twice: SIGTERM is
  `signal-hook`'s, the one crate the host adds to the tree (with its registry). Its registry
  turns on errno's default features, which Bevy's tree leaves off: errno alone is built once
  more for the trees with the host (rustix above it already differs between the plain build
  and the test tree, which turns on its `default` through insta's tempfile).
- **A tick is a frame** (`window.rs::Host::tick`, when winit has handed over every event it
  had, and when the system asks for a redraw): the signals are looked at, a lost device is
  made anew, the window's size and scale are read, the client's frame is asked for, the
  renderer takes it, and it is drawn. The surface waits for the display (wgpu's Fifo present mode),
  which paces the loop; a tick that drew nothing (a hidden or minimized window, a surface with
  no texture to give) waits `IDLE` (33 ms) for the next, so the client of a hidden window
  still runs, and no CPU is burnt.
- **The surface's size is read, not listened for**: each tick reads the window's inner size
  (framebuffer pixels) and scale factor, the pump tells the client when either is new
  (`Resized`), and the surface is configured for that size when it draws. A size with a zero
  side (a minimized window) is not told and not drawn; the client keeps the last.
- **Nothing is drawn before the first `Resized` was delivered** (`Pump::may_draw`): a frame
  the client made before it was given a size is taken by the renderer and not shown. With a
  window that is no frame at all, since the size is read before the first frame is asked for.
  A frame that says `quit` is not drawn either.
- **Keys** cross as winit gives them, field by field (the physical key by its name, the
  logical key, the state, the text, the repeat), as they did through `bevy_winit`; the presses
  winit makes up when a window gains the keyboard are dropped, as Bevy dropped them, and a
  window that loses the keyboard is a `FocusLost`. winit's `KeyCode` is non-exhaustive, so
  the table (`keys.rs::key_code`) cannot be held to it by the compiler as the Bevy host's is:
  a test holds every name of `key_codes!` to the winit key of that name, and a test in the
  client's `host.rs` holds the two hosts' tables to each other.
- **Time** is the wall clock between two ticks, at most 0.25 s (`pump.rs::MAX_DT`), as Bevy's
  `Time` clamps; the first frame's is 0.
- **Closing.** The window's close button, Ctrl+C in a terminal, and SIGTERM (Unix) are each a
  `CloseRequested`, and the loop ends only on `Frame::quit`. The signals' handlers raise a flag
  that the next tick reads (the loop never sleeps longer than `IDLE`); the run then ends with
  the signal's exit code (130, 143), and a second signal of the same kind ends the process at
  once with it. **macOS's Quit menu item (Cmd+Q) saves here**: it ends winit's loop with no
  tick to come and the process inside it, but winit still calls the handler's `exiting`, where
  the client is given its last frame with a `CloseRequested` (`Pump::last_frame`). The same
  last frame follows a failure of the host's own (no window, no adapter, a capture asked of
  the window), which `run_window` returns as its error.
- **Losing the graphics.** A lost device (`Gpu::lost`) or a lost surface
  (wgpu gives no texture and says the surface is lost) takes the renderer and all it was given: the device, the
  surface, and the renderer are made anew, and the client is sent `SurfaceLost`. A surface that
  is only outdated or suboptimal is configured again and loses nothing, so the client is not
  asked for anything.
- **The surface is sRGB**: the surface's own sRGB format where it has one, else an sRGB view
  of its first format; the renderer is built for that format. The frame's colours are linear.
- **The exit is in order, and waits for nothing.** When the loop ends, the host drops the
  renderer, the surface, and the device, then the window, on the thread that made them
  (`Host::teardown`), and `run_window` returns. The host starts no thread (ctrlc's waits on a
  pipe and is never joined), so there is no join to hang in, which is what kept the Bevy
  host alive after a quit on macOS (#2227: its render thread's).
- **The log** is the binary's to install, once, before a loop: `host::log::install(file)`
  sends every `tracing` and `log` line to stderr and, without colours, into the file it is
  given, which the client made (`logging::create_log_file`); `info` and above, wgpu's and
  naga's chatter off, `RUST_LOG` to choose otherwise, as Bevy's `LogPlugin` had it.

**The first window** is the `host-frames` example
(`crates/ascmearc-engine/examples/host-frames.rs`): a stand-in client that shows a recording of
the game's frames ("The parity tool") or an empty frame, prints every `InputEvent` it is
given, and quits on Escape or when asked to close. It opens a window, so it is for a person at
the machine: no test, script, or agent runs it.

## The engine's web host

The same `host` feature built for wasm32 is the host of a page
(`crates/ascmearc-engine/src/host/web.rs`): `host::run_web(app, canvas_id)` runs the same `App`
on a `<canvas>` of the page with WebGPU. The canary's web build runs the client on it
(`cargo xtask web --canary`: "The crates and the canary"); the web build that is published is
the Bevy one until the switch (`cargo xtask web`), and compiles none of this.

- **It is winit's web backend**, not event listeners of our own. winit is already in the web
  build (Bevy's), so nothing is added to the tree, and it names the browser's keys as it names
  the desktop's: the keys cross through the same `keys.rs` table, under the same test, and the
  window's events through the same `events.rs`. Its web backend also does what listeners of
  ours would have to: the canvas's size in device pixels (a `ResizeObserver`), the page's
  `devicePixelRatio`, text and dead keys, and the page's ways of leaving.
- **What each target builds.** `window.rs`, `headless.rs`, `interrupt.rs` (ctrlc and
  signal-hook), the log's file and stderr, and the capture's `image` are the desktop's; `web.rs`
  is wasm32's; `pump.rs`, `keys.rs`, `events.rs`, and `surface.rs` are both's. The crates are
  split the same way in the engine's `Cargo.toml` (target tables), so `--features host` is
  the one switch on every target. For wasm32 it adds `wasm-bindgen`, `wasm-bindgen-futures`,
  `web-sys` (the canvas by its id), `web-time` (the clock: `std::time::Instant` panics in a
  browser), `tracing-wasm`, and `console_error_panic_hook`, each a crate the Bevy web build
  already has at that version, and wgpu's `webgpu` feature, as Bevy's `webgpu` has it: one
  backend, no WebGL, and no naga in the page (WebGPU takes the WGSL as it is).
- **The page owns the canvas**: it lays it out (CSS) and gives it the keyboard
  (`canvas.focus()`), as `web/index.html` does today. The host never sizes or styles it. Each
  tick reads the canvas's size in device pixels and the scale factor from winit; the client
  is told when either is new (`Resized`), and the canvas's drawing buffer is made that size
  when the frame is drawn (the surface's configuration).
- **A tick is an animation frame.** Each tick asks winit for a redraw, which is the browser's
  `requestAnimationFrame`: the display's pace, and no frame at all while the page is hidden.
  A hidden page's client does not run, as on the Bevy host; what it must save, it saves on
  its own page-hide hook ("The client's life"). Time is `web-time`'s clock between two ticks,
  clamped as everywhere (`pump.rs::MAX_DT`), so the first frame after a hidden hour is 0.25 s.
- **Nothing blocks.** `run_web` returns once the loop is set going (winit's `spawn_app`; no
  exception thrown for control flow, which the Bevy build's page has to catch). The adapter
  and the device are the browser's promises: a task of the page's awaits them
  (`Gpu::adapter`, `Gpu::request`; the waiting `Gpu::adapter_for`, `Gpu::on`, and
  `Gpu::headless` are not built for wasm32) while the loop asks for no frame, and asks for a
  tick when the graphics are there. So the client's first frame comes when there is a device
  to take it, and nothing is drawn before the first `Resized` was delivered (`Pump::may_draw`,
  as with a window).
- **Events.** `keydown`/`keyup` on the canvas are `Key`s; `blur` is a `FocusLost`, and so is
  the page being hidden (`visibilitychange`, winit's `Occluded`: no key's release will come);
  a lost device is a `SurfaceLost`; a page being left is a `CloseRequested`.
- **Leaving.** A `pagehide` that is not into the back-forward cache ends winit's loop with no
  tick to come; winit still calls the handler's `exiting`, where the client is given its last
  frame with a `CloseRequested` (`Pump::last_frame`), as for macOS's Quit. A page put into
  the back-forward cache may come back as it was, so its client is told nothing, and goes on
  when it does. Both are beside the client's own page-hide save, which stays (a hidden tab
  is not left, and gets neither). A client that says `quit` ends the loop; the client reloads
  the page itself (`save.rs`), since a page cannot close.
- **Losing the graphics.** The browser's `device.lost` raises `Gpu::lost`, as a lost device
  does on the desktop: the loop stops asking for frames, a new surface, adapter, device,
  and renderer are awaited, and the next frame is sent `SurfaceLost`. No
  adapter or no device (a browser without WebGPU) is logged as an error and ends the loop, the
  client given its last frame; the page is the one to say so to the player.
- **The log** on a page is `host::log::install()` (no file): every `tracing` and `log` line to
  the browser's console, and a panic's message with them, as Bevy's `LogPlugin` did there.

**The first page** is the `web-host` example
(`crates/ascmearc-engine/examples/web-host.rs`, its page
`crates/ascmearc-engine/examples/web-host.html`): a stand-in client of four coloured cells
over the whole canvas that logs every `InputEvent` and turns its colours on a key. `cargo
xtask engine-web` builds it into `target/engine-web/` as the game's web build is built (the
`web` profile, wasm-bindgen, wasm-opt) and prints its size: 774 kB as built, 721 kB after
wasm-opt, 295 kB gzipped (2026-11-30), which is what the host and the renderer cost a page
before any client. `cargo xtask engine-web-smoke <chrome>` loads it in headless Chromium
(`xtask/engine-web-smoke.mjs`, on the server and Chromium handling it shares with the game's
web smoke test, `xtask/web-driver.mjs`) and checks, by the example's log and by the colours of
single pixels of the page: the first `Resized` in device pixels at a device pixel ratio of 2,
and the cells drawn; a key pressed and released, and the cells turned; a new viewport as a
`Resized`; `blur` and a hidden page as a `FocusLost` each; the page's device destroyed as a
`SurfaceLost` and the same picture from a new device; a `pagehide` and `pageshow` of the
back-forward cache as nothing, and the frames going on; `pagehide` as a `CloseRequested`; and
no error in the console. CI's `web-smoke` job runs it on pushes to `main`, non-blocking.

## The crates and the canary

**The client is a library; each host is a binary on it** (step 6 of the plan).

- **`crates/ascmearc` is two targets.** Its library (`crates/ascmearc/src/lib.rs`) is the
  client: every module but the Bevy host's, private, with a public face of what a binary
  needs and no more: `Args`, `file_command`, `prepare`, `Prepared::start`, `Client` (its
  `frame`), `create_log_file`, and the seam (`frontend`). Its binary
  (`crates/ascmearc/src/main.rs`, with `host.rs` and `host/`) is the Bevy host, behind the
  package's `bevy` feature, which is the optional Bevy dependency and is on by default: `cargo
  run -p ascmearc`, `cargo dev`, the release build, and the web build are what they were. No
  file moved, so no path in the docs, the snapshots, or the tools changed.
- **The start is shared** (`crates/ascmearc/src/startup.rs`), so the two binaries cannot
  drift: `file_command` (the flags that print and exit: `--paths`, `--move-data`, the keymap's
  two), `prepare` (the folders, the log file's name and the crash reports' hook, the settings,
  the content, the language check, the run of a command line that skips the menu; a failure
  is told on stderr and is `Failed`), and `Prepared::start` (the graveyard, the UI's words,
  `Client::new`). The binary installs its host's log between the last two, since the client's
  start logs.
- **`crates/ascmearc-canary`** (package and binary `ascmearc-canary`,
  `crates/ascmearc-canary/src/main.rs`, the desktop's start in
  `crates/ascmearc-canary/src/desktop.rs`) is the client on the engine's host: it depends on
  the library with `default-features = false` and on `ascmearc-engine` with `host`, and so
  builds no Bevy: `cargo tree -p ascmearc-canary` names no `bevy` crate. It is a package, not
  a feature of the game's, so that `cargo install --git https://github.com/jannef/ascmearc
  --locked ascmearc-canary` builds it alone, beside an installed `ascmearc` (the owner,
  #2227). Its `main` is the start above, `host::log::install(create_log_file())`, and then
  `host::run_headless` if the command line has `--capture`, else `host::run_window`; the
  host's `Exit` is its exit code. Same command line, same folders: the saves, the settings,
  the logs, and the crash reports are the Bevy build's (`--portable DIR` keeps them apart).
  Its features are the game's: the test world is opt-in (`showcase`; `cargo dev-canary ARGS`
  is `cargo run -p ascmearc-canary --features showcase -- ARGS`).
- **A capture never opens a window**: `run_headless` has no winit in it ("The engine's
  host"), and the binary chooses it whenever `--capture` is given (`Client::captures`), which
  `run_window` refuses before it opens anything. Everything else opens a window, so no test,
  script, or agent runs the canary without `--capture`; xtask refuses to
  (`xtask/src/main.rs::run_build`). Its `--help` and `--version` name it (`Args::from_env_named`).
- **`--window` and `--scale`** in a window are as on the Bevy host: `--window` alone is in
  points of the display's scale; with `--scale S` the window is that many points of scale
  `S` (so `--scale 1` is exact pixels), and the client is told `S` whatever the display
  (`Window::scale`).
- **What differs from the Bevy binary**: `--capture` runs unpaced (the engine's headless loop
  waits for no display, so `ASCMEARC_UNPACED` means nothing to it); the frames are not
  recorded (`record-frames` is the Bevy host's); and bloom is the engine's own ("The engine's
  renderer").
- **On the web** the same binary built for wasm32 is the game's page
  (`crates/ascmearc-canary/src/page.rs`; wasm-bindgen calls a binary's `main` as the module
  is initialised, so there is no `cdylib` and no export of our own). Its start is the Bevy web
  build's: `host::log::install()` (the console, and a panic's message there), `Args::from_env`
  (no command line: the defaults), `prepare`, `Prepared::start`, and `host::run_web` with the
  client boxed and the page's canvas (`ascmearc-canvas`), which returns once the loop is set
  going. The log is installed before `prepare` here, not after it: there is no log file to
  name first, and a panic of the start should reach the console. A start that fails panics,
  so the module's `init()` rejects and the page tells the player
  that the game could not start. `file_command`, `create_log_file`, `run_headless`, and
  `run_window` are the desktop's (`desktop.rs` is not built for wasm32). Everything else of
  the web is the client's own and came with the library: the saves and the settings in
  localStorage (`storage.rs`), the save when the page is hidden ("The client's life"), the
  reload on Quit, and the keymap's file picker.
- **`cargo xtask web --canary`** builds it as `cargo xtask web` builds the Bevy one (the same
  code in `xtask/src/main.rs`, told which package): the `web` profile, no test world, the
  package's `font-subset` feature (the game's, passed through), wasm-bindgen, `wasm-opt`,
  the table check and the test-world check, and the very same page (`web/index.html`: the
  module is `ascmearc.js` in both sites, so the page needs no word of which host it has).
  The site is `target/canary-web/`. **`cargo xtask web-smoke --canary <chrome>`** plays it
  with the game's own script, unchanged (`xtask/web-smoke.mjs`: creation, five turns, the
  save in localStorage, a reload and Quit both resumed; `--lang fi` too), in headless
  Chromium, and writes `target/xtask/canary-web-smoke.png`. CI's `wasm32 check` job checks
  the page's start (`page.rs`) on every PR; its `web-smoke` job builds and plays it on pushes
  to `main`, last and non-blocking as the rest of that job. Nothing
  publishes it: Pages and the releases carry the Bevy build until the switch.

**What the page weighs** (`ascmearc_bg.wasm`, 2026-11-30, the same commit, both with the font
subset):

| | canary | Bevy |
|---|---|---|
| As wasm-bindgen leaves it | 19.0 MB | 35.3 MB |
| After `wasm-opt -Oz` | 18.1 MB | 31.0 MB |
| ...gzipped (`gzip -9`) | 5.8 MB | 9.6 MB |

The engine's host and renderer alone are 0.7 MB of it ("The engine's web host"); the rest is
the client, `ascmearc-core`, and the content.

**What it costs to build** (2026-11-30, macOS, an M5 Pro under other builds' load; fresh
target directories; the method of #2227's step 0):

| | `ascmearc-canary` | `ascmearc` (Bevy) |
|---|---|---|
| Clean dev build | 79 s, 663 s of CPU | 124 s, 1630 s of CPU |
| Clean release build | 94 s, 370 s of CPU (as `cargo install --path`) | 110 s, 896 s of CPU |
| Release binary | 43.5 MB | 103.1 MB |
| ...after `strip` | 35.7 MB | 71.8 MB |
| Packages (`cargo tree -e normal`, this host) | 190 | 399 |

Most of what is left of the canary's build is `ascmearc-core` and the content (the CLI
alone, with no window at all, was 71 s at step 0).

## The parity tool

`cargo xtask parity [NAME...]` (`xtask/src/parity.rs`) draws the same frames with both
renderers and says how the pictures differ, for every golden entry or the ones named:

1. the game captures the entry as `cargo xtask golden --local` does, in a build with the
   `record-frames` feature and `ASCMEARC_RECORD_FRAMES` naming a file: the Bevy host
   (`crates/ascmearc/src/host/record.rs`) then appends every frame it is given, before its
   present systems empty it, as bytes (`crates/ascmearc-engine/src/record.rs`, the crate's
   `record` feature: a dev format with no version, read by the build that wrote it; a frame
   field added to the seam fails to compile there until it is recorded). No release build has
   the feature;
2. `ascmearc-engine`'s `render-frames` example gives a new `Renderer` every recorded frame in
   order, draws the one that asked for the capture into an `Offscreen`, and saves it;
3. the two pictures are compared: per channel the largest and the mean difference, and the
   share of pixels further apart than the entry's golden tolerance.

It is a report, not a check (it fails only when a picture could not be made), and both
pictures come from the same machine's GPU, so it means the same on macOS as on Linux. The
pictures and a diff are left in `target/xtask/parity/`; look at them. It opens no window.

**`cargo xtask parity --canary [NAME...]`** compares the two binaries instead: the game
captures the entry (no recording), then `ascmearc-canary` captures it with the very same
flags (`NAME.canary.png`), and the pictures are compared as above. Where the plain tool holds
the renderer to the same frames, this one holds the whole canary (its start, its host with no
window, the frames its own client made) to the whole game. It
gives the plain tool's table to the digit (2026-11-30, macOS, Metal): the same seven entries
byte for byte, and the other nine apart only in bloom's halos (0.14 to 0.95 % of the pixels
over a tolerance of 2, 2.6 % in `spell-lightning`). CI's `screens` job runs it for two
entries on lavapipe as a report that cannot fail the job. A capture without `--freeze-time`
is not comparable: the canary's headless loop is unpaced, so its visual clock has barely moved
by the captured frame, where the Bevy host's has run a sixtieth of a second a frame.

**Where it stands** (2026-11-30, macOS, Metal, the 16 golden entries at 960x540): the seven
entries with nothing overbright (`overworld-noon`, `main-menu`, `darkness-chamber`,
`courtyard-noon`, `courtyard-full-moon`, `forest-heavy-rain`, `spell-still`) are the same
picture byte for byte. The other nine differ in bloom, which is the engine's
own: since the two halos (#2255) at most 0.002 to 0.15 % of the pixels over a tolerance of 2
(a mean difference under 0.04 a channel). `spell-fireball` and `spell-lightning` differ by the
eye adaptation too (#2257), which Bevy has not: 4.1 % and 9.6 % of the pixels over 2, a mean
of 0.31 and 0.54 a channel at most (1.1 % and 2.9 %, 0.08 and 0.19, with the halos alone).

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
5. **Inside the client: resources become fields, systems become methods** (done; "Inside
   the client"). By area, a PR each, the tests' behaviour untouched: (a) the run, the saves,
   the settings and their messages; (b) input and the screens; (c) the map's presentation
   (motion, effects, missiles, spells, shadows, lighting, the glyph emitters); (d) the UI's
   draw (it emptied and removed `ClientFrame` when it merged after 5c); (e) the layout and
   the packing, with which the bridge, the `legacy` parameter, and the client's Bevy imports
   went. Each step's paragraph below is what it did then, so 5a to 5d speak of a bridge and a
   legacy world that 5e removed.

   **5e** (done; "Inside the client": "The rendering's state"). The layout, the atlas, the
   font, the animation table, the visual clock, and the effect switches are one field of
   `Client` (`render::Rendering`), and `render::layout`, `render::compose`, `render::start`,
   and `render::begin_frame` are its methods. `Client::new` and `Client::frame` take no
   world; the bridge (its file in `client/`), `RenderPlugin`, and the `Resource` derives of `Tracked`,
   `Console`, `MapGrid`, `GlyphAtlas`, `Font`, `AnimTable`, `ConsoleLayout`, `VisualTime`,
   the effect switches, and `Args` are gone; the last `is_changed()` is a `Seen`; the
   vectors are `glam`'s and the colour and the rectangle the client's own; and a test holds
   every module but the host's to naming nothing of Bevy. Where it left the plan as first
   written: `glam` became a dependency of the crate by name (it was Bevy's, at the same
   version: nothing new is built); the host keeps its own copy of the command line
   (`host::CommandLine`), since `Args` is no resource; the font is behind an `Arc`, so the
   tests' clients share one parsed font; and the effect switches are assigned every frame,
   not only when they differ, since nothing asks whether the assignment happened.

   **5a** (done; "Inside the client", "Change"). The content, the run, the saves, the settings,
   and the keys are fields of `Client`; `PlayerAction`, `SaveCommand`, and `MenuChoice` are
   plain queues; the systems over them are plain calls in `Client::frame`; and the state's
   readers watch revisions (`client/watch.rs`) where they asked Bevy. `game.rs` and `save.rs`
   import no Bevy (two `Resource` derives are the bridge's). Where it left the plan as first
   written: the client's schedule is two, `ClientInput` and `ClientFrame`, with the client's
   own steps between them, since a method cannot run in the middle of a schedule; the systems
   of 5b to 5d read the moved state through a bridge that lends it to the legacy world while
   they run, so their signatures changed type (`Res<Tracked<Game>>`) but not their bodies;
   `screens::apply_choice`, which reads `MenuChoice`, starts and ends runs, and is all screen
   stack, stays a system until 5b, as does `mods::apply`; the save commands and the autosave
   now run before the presentation, where their order to it was left open before (a snapshot
   loaded with F9 is drawn in its frame); the save on exit and the settings' write come after
   the layers are packed, not before, which changes nothing they write; and the graveyard's
   store stays a resource until the screens, its only readers, move.
   **5c** (done; "Inside the client": "The map's presentation"). The map's presentation is
   `Client::map` (`ui/presentation.rs::MapPresentation`): its state is fields, its 21 systems
   are plain functions called in their chain's order, their `Local`s are
   `presentation::Memory`, and `glow::compose` and `free_glyph::compose` are plain calls too.
   `ClientFrame` holds the UI's draw alone; `UiPlugin` adds nothing else, and the plugins of
   the free glyphs, the glow, the lighting, and the post-processing are gone with the
   `Resource` derives of what they held. The screens' `leave_run` is `MapPresentation::leave_run`,
   called by `Client::apply_choice`. Where it left the plan as first written: the layout, the
   atlas, the font, the animation table, the clock, the effect switches, and the UI console
   stay in the legacy world, since the layout and `render::compose` write them and the UI's
   draw reads two of them, and the map's steps borrow them by reference; `render::compose`
   stays a system (it packs the UI console too), taking the spell effects' dimming as its
   input and no longer packing the light; the map grid is lent to the legacy world for the
   UI's draw and `render::compose`, one more line in the bridge, not one fewer; and the
   bridge is still crossed twice a frame, though the systems between its crossings are now
   three (the layout, the UI's draw, `render::compose`).
   **5b** (done; "Inside the client", "The client's life"). The keys of the frame and the held
   ones, the input mode, the last target, the developer overlays, the screen stack, the
   graveyard's store, the startup notice (`Start::notice`), and the command line are fields of
   `Client`; `route_keys`, `apply_choice`, `mods::apply`, `receive_keymap`, the start's three,
   and the nine steps by which the screens follow the run (`refresh` to `more::wait`) are
   plain functions that `Client::input`, `Client::follow`, and `Client::start` call
   (`client/steps.rs`). `ClientInput`, `InputPlugin`, `HostRequests`, `StartupNotice`, and the
   `Resource` derives of `Queue`, `SaveStore`, `SettingsStore`, `GraveyardStore`, `InputMode`,
   `ScreenStack`, `DevOverlays`, and `LastTarget` are gone, with the lending of the queues and
   the stores; `input.rs`, `mods.rs`, `ui/more.rs`, `ui/encounter.rs`, and `ui/parting.rs`
   import no Bevy. The tests of the input and the screens run a `Client` and no Bevy `App`.
   Where it left the plan as first written: the screens that follow the run were systems of
   the presentation's schedule, ordered before the UI's draw and against nothing of the map's;
   they are now a step of their own between the frame's actions and the presentation
   (`Client::follow`), in the order they were chained; the input mode, the developer overlays,
   and the screen stack are still lent, since the map's draw (5c) and the UI's draw (5d) read
   them, and those two systems' reads of them changed type (`Res<Tracked<InputMode>>`, a
   `Seen` where they asked `is_changed()`) though they are not this step's; `leave_run` still
   takes the legacy world, for the map grid and the motion (5c); the `Args` resource stays for
   the UI's draw and the host, beside the client's own copy; and the layout is lent to alone,
   so the bridge is still crossed twice a frame.
   **5d** (done; "Inside the client"). The UI console and what the UI's draw remembers are
   fields of `Client`, and `ui::draw` is a plain function that `Client::draw` calls after the
   map's presentation, with a struct of borrows (`ui::Shown`); the keys and the screen stack
   are no longer lent; the `Args` resource has no reader in the client; and the screen
   snapshots run with no Bevy world. Where it left the plan as first written: it was built
   beside 5c and merged after it, so the merge did what neither could alone: `ClientFrame`
   and `UiPlugin` went, with the lending of the run, the input mode, and the developer
   overlays, whose last readers were the map's steps and the UI's draw; the console is a
   field but still lent, since the layout and the packing read it as a resource (the map's
   steps borrow it from the field, `presentation::Shared`); the draw reads the map's level
   origin from `Client::map` and is told the layout's number as a value, since the layout is
   not the client's yet; and the bridge is crossed twice a frame, as before.
6. **The crates** (done, the web too; "The crates and the canary"). The client is a
   library with no Bevy; `crates/ascmearc` keeps `main.rs`, the host, and the shaders as its
   binary. `frontend/` had already moved into `ascmearc-engine` (pulled forward, so the
   engine could be written beside the client), and `ascmearc-canary` is the client on the
   engine. Where it left the plan as first written: the library is a target of the same
   package and not a crate of its own, with Bevy an optional dependency that the package's
   default feature turns on, since that moves no file (the docs' paths, the snapshots, and
   `xtask`'s source walks stay as they are) and Cargo builds the library without Bevy for the
   canary all the same; the start moved out of `main.rs` into the library (`startup.rs`),
   so both binaries share it; the engine's window took a scale to tell the client (`--scale`
   in a window). The canary's web build followed (`cargo xtask web --canary`), with nothing
   new in the client or the engine: a page start in the canary and a flag in xtask.

What the later steps must deal with, found while doing the first:

- **Change detection.** 38 `is_changed()`/`is_added()` reads in 17 files decided what is
  redrawn, recomposited, and uploaded. Fields of one struct have none: each watched piece of
  state gets a revision ("Change"; 5a did the run, the settings, the keys, and the content,
  and 14 reads of Bevy's are left) and every skip must be kept, or the frame cost moves (`cargo
  xtask bench-frames` before and after). The first was `GlyphAtlas::revision`: whatever names
  the atlas's slots (the free glyphs' quads) keeps the number it read them at, since a rebuilt
  atlas may have every glyph elsewhere at the same cell size (#2237).
- **Closing** (done in the engine's host). It sends `CloseRequested` for winit's
  `CloseRequested`, for Ctrl+C in a terminal, and for SIGTERM, and ends on `Frame::quit`. A
  quit that gives no frame a chance (macOS's Quit menu item ends winit's loop at once) saves
  nothing on the Bevy host, where the autosave and its turn count are what cover it; the
  engine's host gives the client its last frame as the loop ends ("The engine's host").
- **The atlas is on both sides.** The client lays out by the cell size and names glyphs by
  slot; the host needs the pixels. Hence its split in step 2, and the same for the glyph-glow
  atlas in step 3 (both done).
- **Shader types in client code** (done in steps 2 and 3). `ConsoleParams`, the animation
  table, and the circle and free-glyph parameters derived Bevy's `ShaderType`, and the circle and
  free-glyph producers packed Bevy mesh attributes. The frame carries plain `#[repr(C)]` values;
  the host keeps the derives.
- **A lost device.** `InputEvent::SurfaceLost` makes the client send everything again; the
  engine's host sends it when wgpu reports a lost device (`Gpu::lost`) or a lost surface, with
  its renderer made anew for that frame ("The engine's host"); the web host does for the
  browser's lost device ("The engine's web host").
- **Bloom is Bevy's.** The engine has its own (the owner, #2227: it need not match), and the
  goldens are remade deliberately at the switch ("The engine's renderer").
- **Time.** The host passes Bevy's `Time` delta, which is clamped (a long stall is at most
  0.25 s). The engine's host clamps alike (`pump.rs::MAX_DT`), or a stall would skip
  animations.
- **The tests' apps** (done in step 5b). The test harnesses that built a Bevy `App` from the
  client's systems (`ui/screens.rs`, `ui/screen_snapshots.rs`) run a `Client`, and since
  step 5d the snapshots' has no world either.

## Tests

- `ascmearc-engine`'s `frontend/mod.rs`: the seam names nothing but `std` and itself (an allow list of path roots).
- `ascmearc-engine`'s `renderer/shaders.rs`, with no GPU: every shader module parses and
  validates with naga and has its entry points; each uniform packed by hand has the shader
  struct's members field by field, by name and offset, and its size; the ports have every constant, function, and struct of the Bevy host's
  WESL; the bloom threshold is the shader's. `renderer/bytes.rs`: the vertices' lengths, the
  quads' indices, the console parameters' padding. `renderer/bloom.rs`: the blurs' sizes, their
  whole reach up to a tall cell, the tight halo tighter than the wide one and the two faint;
  the exposure's measure reduced to a few texels. `renderer/exposure.rs`: the target is 1 for
  little overbright and never under `EXPOSURE_MIN`; the curve at 60 and at 20 frames a second
  (most of the dip in under 100 ms, most of the way back in half a second, exactly 1 by three
  quarters); no time is the target at once, and a stall one step. `renderer/shaders.rs` holds
  its constants against `bloom.wgsl`'s.
- `ascmearc-engine`'s `renderer/tests.rs`, on a real device with no window: in CI on Mesa's
  software Vulkan (lavapipe), where `ASCMEARC_GPU_TESTS=required` makes a missing adapter fail
  them; elsewhere, with no adapter at all, they pass and say so on stderr. Every engine test
  that draws (these and `host/headless.rs`'s) takes the one device in `renderer/test_gpu.rs`,
  made once and taken in turn: lavapipe crashed the test binary with devices made and dropped
  on several threads at once. A console is drawn cell by cell from the top
  left; the layers lie in order (free glyphs over the map, the tint over both and clipped, the
  UI over the tint); what a frame does not carry stays as it was, and an empty quad list draws
  nothing; bloom changes nothing unless something is overbright, and then lights its
  neighbours; a bright flash dims the rest at once with no time between frames, and dark
  frames a sixtieth of a second apart bring it back, slowly and steadily, to exactly the
  picture without it; bloom turned off in a dip and on again starts with no dip; the exposure's
  measure, averaged down by `reduce` (at 260x140 and at an odd 65x37), dims a white screen by
  the target of the true overbright mean, within the 8-bit readback; the UI is
  drawn over bloom untouched (neither dimmed nor lit, and the
  picture without bloom when nothing glows); a new renderer draws a whole frame as the old one did; a resize reallocates (one
  renderer drawn at two sizes, with bloom and without, and given cells and light of a new size
  mid-run, draws what a new renderer draws).
- `ascmearc-engine`'s `record.rs`: a recording reads back as it was written; a cut one is an
  error.
- `ascmearc-engine`'s `host/`, with no window (no test opens one): `pump.rs`: a stall is 0.25 s
  at most; nothing may be drawn before a frame was given the first `Resized`; the surface is
  told when its size or scale is new and never with a zero side; events reach the next frame
  in order and once; a request to close ends nothing until a frame says `quit`, and after that
  the client is never called again; an exit that waits for no frame still asks the client to
  close. `keys.rs`: every key of `key_codes!` is the winit key of the same name; a key with no
  name is `Unidentified`; the logical keys; a press crosses with its text, state, and repeat.
  `events.rs`: the close button is a `CloseRequested`, a lost keyboard a `FocusLost`, in
  order, and what the client does not read is no event. `interrupt.rs`: a signal is told
  once, with its exit code. `headless.rs`: a capture is saved with no alpha into a directory
  it makes; and, on a real device as the renderer's tests are, the frame that asks for a
  capture ends the run with its PNG, after one `Resized`.
- The engine's web host has no test in `cargo test` (it is wasm32's, and needs a browser):
  `cargo xtask engine-web-smoke` is its check ("The engine's web host").
- `client/watch.rs`: a mutable borrow is a new revision and a read is not; a new value is
  never taken for the old one; the first look can count as seen.
- `client.rs`: the client starts from the command line (the clock, the effects, the first
  screen, `--keys`; `--fire` and `--look` as the run's mode); a frame begins with the
  pushed layers empty and the settings' effects; a changed setting or key is written in its
  frame and nothing is written when neither changed; a run is autosaved in its first frame and
  once, and the frame asked to close saves it and says `quit`; the actions the input asked for
  are applied in their frame, once, and give the run a new revision; Save and quit saves, ends
  the client, and is not saved over (through the pause menu's keys); no module of the
  client names a path of Bevy's (every source file but the host's is read); a menu's
  choice starts a run and leaves it in its frame, and the map goes with it
  (`Client::map`); a frame takes its
  input, advances visual time, and gives each request once (the main menu's Quit);
  frozen time stands still; the capture is asked for once, in its frame; a frame carries the
  atlas, the table, and the cells when they changed (the first size, a new scale) and only the
  parameters when nothing did; after `SurfaceLost` the next frame carries every payload again,
  the same bytes, and the one after it none.
- `render/color.rs`, `render/rect.rs`: sRGB bytes as linear light; a rectangle's corners
  are sorted.
- `render/free_glyph.rs`, `render/glow.rs`: the quads' vertices; each layer's payloads cross
  when they changed, again when asked, and again when the atlas was rebuilt, though its cells
  are as large as before (#2237); the glow atlas is made only once there is a cell height.
- `ascmearc-canary`'s `desktop.rs`: the window is `--window` in points, or with `--scale` in
  pixels of that scale, which the client is then told. Nothing in `cargo test` runs the
  binary; `cargo xtask parity --canary` is its check, with no window, and `cargo xtask
  web-smoke --canary` its page's (wasm32, in a browser).
- `host.rs`: keys keep their names across the seam, and the engine's host's table gives the
  same key for every name; a press crosses with its text; the surface
  is the capture's or the window's; the camera sleeps until the first `Resized` is sent; a
  window asked to close is a `CloseRequested`.
- `host/free_glyphs.rs`, `host/glow.rs`: the frame's vertices as Bevy meshes (four vertices
  and two triangles a quad; an empty layer is one quad of no size).
- The screens' text snapshots and tests (`docs/dev/screens.md`) run a `Client` with no host
  (`client/testing.rs`): they give it their presses (`Client::key`) and hold modifiers in its
  `input::Held`.
