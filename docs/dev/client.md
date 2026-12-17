# The client, its host, and the seam between them

Developer notes for the app crate's architecture: the client, and the hand-rolled winit + wgpu
engine that hosts it (#2227). **The game is the client on the engine** ("The crates"): the
`ascmearc` binary, the web build, the captures, and the goldens. The client is
frontend-agnostic and a library of its own; the engine knows nothing of the game.

## The shape

```
host (the engine's)                          client (the game: screens, input, saves, ...)
  window, keyboard, GPU, shaders
  ── InputEvent[] , dt ─────────────────────▶ Client::frame
  ◀───────────────────────────── Frame ──────
  puts the Frame on the screen
```

- **The client** (`crates/ascmearc/src/client.rs`) is the game as a host sees it: `Client::new`
  starts it, and then one call a frame, `Client::frame(input, dt) -> Frame`. Those two are its
  whole life ("The client's life", below). It is plain Rust state (the run, the screen
  stack, the settings, the input mode, the saves) that names no window and no GPU ("Inside the
  client").
- **The seam** (`crates/ascmearc-engine/src/`, the crate `ascmearc_engine`, which the client
  crate re-exports as `crate::frontend`) is the two types that cross: `frontend::InputEvent`
  (what happened at the window) and `frontend::Frame` (what to show and do). The crate has no
  dependencies: it names nothing but `std` and itself (no `ascmearc-core`, no other crate),
  and the compiler keeps it so.
- **The host** (`crates/ascmearc-host/src/`, "The engine's host") does three things a
  frame: it translates the window's events (the keys, the surface's size, a request to close)
  into `InputEvent`s, calls `Client::frame`, and gives the `Frame` to the renderer
  (`crates/ascmearc-render/src/`, "The engine's renderer"), which owns everything of
  the GPU: the textures, the pipelines, the shaders, bloom. It names nothing of the client's
  but the seam, and reads nothing of the client's state.

**Where the seam types live, and why.** Both the client and the engine must name
`Frame` and `InputEvent`, and the engine may depend on neither core nor the client. So the types
belong to the engine's seam crate (`ascmearc-engine`), and the client and every host depend on
it for them; the client names it `crate::frontend` (`lib.rs`: `pub use ascmearc_engine as
frontend;`). The key list's macro (`key_codes!`) is `#[macro_export]`ed, so it is
`ascmearc_engine::key_codes!`.

**The engine's crates** (#3530; `docs/design/engine-crates.md`). The engine is five crates and
has no features: what a target lacks, its target tables leave out.

| Crate | What | Depends on |
|---|---|---|
| `ascmearc-engine` | the seam | nothing |
| `ascmearc-pump` | the loop every host shares: `App`, `Exit`, `Pump`, and off the web `interrupt` | the seam; `ctrlc`, `signal-hook` (not wasm32) |
| `ascmearc-render` | the wgpu renderer and its WGSL | the seam, `wgpu` |
| `ascmearc-audio` | the mixer (every target), and off the web the desktop's output, its devices, and `sound::Sound` | the seam, `libm`; `rtrb`, `cpal` (not wasm32) |
| `ascmearc-host` | the window, the capture, the page | the four above, `winit` |

The game's binary (`ascmearc-app`) depends on `ascmearc-host`; the terminal (`ascmearc-tui`) on
the seam and `ascmearc-audio`, so it cannot name winit or wgpu; the web's audio module
(`ascmearc-worklet`) and xtask on the seam and `ascmearc-audio`, which for wasm32 is the mixer
alone.

## Input

`frontend::InputEvent` is `Key(KeyInput)`, `FocusLost`, `Resized { size, scale }`,
`SurfaceLost`, `CloseRequested`, `Gpu(GpuInfo)` (the adapter's name and kind, sent when the
host has its graphics, and again after it made them anew), `FillMeasured(Option<f32>)` (the
answer to `Frame::measure_fill`; both are the graphics quality's, `docs/dev/settings.md` "The
graphics quality"), `ExposureEasing(bool)` (eye adaptation's exposure started or stopped easing
on the GPU, for the frame pace: `wait` below, "Eye adaptation"), or the sound's news, `AudioOpened { rate }`, `AudioClosed`, and `AudioStopped` ("The
desktop's output": news, not requests; the client ignores them until it makes sound, but for
`AudioStopped`, which it tells the player once).
`KeyInput` has the physical key (`KeyCode`), the logical key (`Key`: the character typed, or
one of the named keys the client tells apart), pressed or released, the text typed, and whether
it is a repeat. The game reads the keyboard only, so there is no pointer event; one is added
when something reads it.

- **`Resized` is how the client learns the surface**: its size in framebuffer pixels and the
  display's scale factor, sent with the first frame's input and again whenever either changes.
  The client keeps the last one (`Client::surface`) and lays the console out by it
  (`Rendering::layout`, the first step of `Client::frame`). Until the first one nothing is laid
  out, and no atlas exists: the font is rasterized for the scale, so the atlas is built by the
  first layout, not at startup. The host reads its own window each tick and sends the
  event when the size or scale it last sent differs (`crates/ascmearc-pump/src/pump.rs`; a capture's run is told
  the size and scale of the flags, once).
- **A host draws nothing before the first `Resized` has arrived** (the contract is written in
  `crates/ascmearc-engine/src/layers.rs`). The frames before it are of a client that has laid
  nothing out (a cell size of zero, consoles of one transparent cell); a host takes what they
  carry and shows none of them (`Pump::may_draw`); in the game the first `Resized` goes with
  the first frame.
- **`SurfaceLost` asks for everything again.** A host that lost what the frames gave it (a lost
  WebGL or WebGPU context, a lost device, a surface made anew with new textures) sends it, and
  the next frame carries every "only when it changed" payload, changed or not: `Client::frame`
  hands a `resend` flag to the steps that pack them (`Rendering::layout` rasterizes the atlas
  again, since the client keeps no copy; `Rendering::compose`, `glow::compose`, and
  `free_glyph::compose` send what they hold). The engine's host sends it for a lost device or
  surface ("The engine's host").
- **`CloseRequested` is the host asking to end**, and the host ends nothing by itself: the
  window's close button (and whatever else a host has for it) becomes this event, the client
  runs the frame as any other, saves the run, and answers in the same frame with `Frame::quit`,
  on which the host ends the process. So there is one way out, the client's, and the save on
  exit needs no hook into the host's shutdown.

- **`KeyCode`'s names are in the players' settings files** (`KeyBinding::to_text` writes the
  `Debug` name: `"ArrowUp"`, `"Numpad8"`), so a variant is never renamed. The list is the W3C
  `code` list, the same names winit uses, kept once in the macro
  `frontend::input::key_codes!`: the enum is made from it, and so is the host's table from
  winit's keys (`host/keys.rs`), which a test holds to the same name for every key.
- **The client reads no window's input.** `Client::frame` puts the frame's key events into
  its `input::FrameInput` (`Client::keys`), which `input::route_keys`, their one reader, takes;
  `--keys`' presses wait in `Client::startup_keys` and are put there, before the host's, in
  the frame `--keys-after-frames` names (0 by default, the first). The held keys are `input::Held` (`Client::held`;
  `Mods::held` reads it), updated from the
  frame's events before any is routed, and emptied when the frame lost the keyboard: the
  modifiers a press is read with are those held at the end of its frame.

## The frame

`frontend::Frame` grows a field in the change that makes the host read it from there, never
before. It has now:

| Field | What the host's renderer does with it |
|---|---|
| `atlas` | the glyph atlas's bitmaps (`Atlas`: the 1:1 one, the supersampled one, and the slots' distance field, "Morphing" below), **when it changed**: new textures, which the console layers and the free-glyph layer then read |
| `anims` | the console shader's animation table (`GridAnims`), **when it changed**: both console layers' uniform |
| `map`, `ui` | a `Console` each: the shader parameters (`ConsoleParams`, every frame: they hold the time), and the cells **when they changed** (`Cells`: the four per-cell textures' bytes, and the shiny cells) |
| `light` | the game's light on the map **when it changed**, about once a turn (`Light`; #2544): the flags' texture (the cells in sight, the walls, the noticed creatures' cells; the saturation; in blue and alpha the cell's field light, the level a field's `light` range is tested against, `FIELD_LIGHT_SCALE`, `field_light_bytes`: the client sends its steady light, `docs/dev/rendering.md` "The content's own fields") and, when they changed, its cells (`LightCells`: the base light, each cell's reach and share of the table's lights, and the sky's light and the ease's start where there are any). The renderer makes the light the map is drawn with from it on the GPU (the compose pass, `crates/ascmearc-render/src/compose.rs`; `docs/dev/rendering.md` "Visual lighting") |
| `light_params` | the frame's part of the light, every frame (`LightParams`): the mode (`LightMode`: flat, basic, or dynamic; the map is drawn with that mode's pipelines), the table of point lights with their fades and flicker (at most `MAX_LIGHTS`, 96: first the `reached` ones, at most the light slots, then the client's own free lights), the spells' darkening, slow eyes, the running ease, the cloud shadows, and the creature shadows. The renderer composes the light again only when this or `light` changed, or while `LightParams::moves` (a flicker, the clouds, an ease) and the time is another |
| `solid` | the map's solid cells **when they changed** (`Solid`, #3418: a byte a cell, the map console's grid and `SOLID_MARGIN` cells round it): the renderer makes the solid field from them, how shut in each point of the map is (`crates/ascmearc-render/src/solid.rs`), which the map console's ambient occlusion reads (`ConsoleParams::occlusion`, 0 off; `docs/dev/rendering.md` "Shadowed corners"), with the air and what casts shadows on the floor (`Solid::casts`, `Solid::creatures`, `Solid::creature_glyphs`: the drop shadows and the glyphs' shadows from the sky, `ConsoleParams::drop`, "Drop shadows", "Shadows shaped by the glyph") |
| `burn` | the map console's burn mask (`Burn`, #2400, #2421; `crates/ascmearc-render/src/burn.wgsl`): its parameters every frame (`BurnParams`: on or off, the field's place and texel size in pixels, the time, the front's noise `fray` and `grain`, the stages' seconds `scorch`, `flame`, `cooling`, and `ash`, and their colours: up to `BURN_TINTS` scorching `tints`, `heat`, `charcoal`, `glow`, `embers`), and **when it changed** the field (`BurnField`: `Rgba32Float` texels, the colour shown once burnt away and the moment the place catches). A map pixel reads the moment between the texels' centres (bilinear, by hand), puts it off either way by up to `fray` seconds by a value noise of pieces about `grain` pixels across, and picks its own stage from the time since: before `scorch` the cell as it is; then the cell's lit colours tinted (its glyph sinking in); then, in place of the cell and unlit, flames, char, and ash crumbling away (a second noise) into the field's colour. Outside the field, with the mask off (the default; the shader branches on it first, so every other scene draws as without it), and on the UI console it draws nothing. A moment must be finite. That is its scene mode (`BurnMode::Scene`), the death scene's (`docs/dev/rendering.md` "The death scene"). Its map mode (`BurnMode::Map`, a run's fire on the ground: `docs/dev/rendering.md` "Fire transitions") takes a field of `MapTexel`s, a texel a map console cell (`BurnField::map`: the moments it catches and burns out, its look plus 1, 0 far from the fire, -1 beside it, and its span), a table of `BURN_LOOKS` `BurnLook`s (the char light and heavy, a soot share, the paint, the hot colour, the flame, the glow), the noise's anchor `level`, and `settle`, `flare`, `warmth`, `edge`; a pixel of a cell far from the fire returns after one texture load, one in it is drawn toward the look's colours before the light and gives off light after it. The client sends one or the other: the death scene's under it, the run's fire otherwise; GPU tests in `crates/ascmearc-render/src/burn_tests.rs` |
| `glow` | the glow layer (`Glow`): the shader parameters every frame (`GlowParams`), and **when they changed** the quads (`GlowVertex`, four a glowing glyph: the instance as packed for the shader, its colour with it) and the glowing glyphs' atlas (`GlowAtlas`: `Rgba8Unorm` texels). Drawn twice from the same quads, the halos under the free glyphs and the glints over them |
| `particles` | the particle layer (`Particles`, "Particles" below): the shader parameters every frame (`ParticleParams`), and **when they changed** the kinds table (`KindRow`), the emitter list (`EmitterRow`), and the cell mask (`CellMask`). The client packs them in `render/particles.rs` (`MapPresentation::pack_particles`; `docs/dev/rendering.md` "Particles") |
| `glyphs` | the free-glyph layer (`FreeGlyphs`): the shader parameters every frame (`FreeGlyphParams`), `split` (how many glyphs are of the first part: the particles of the layer `over` are drawn after them), and **when they changed** the glyphs (`GlyphInstance`, one a glyph: its quad's unturned rectangle, its turn as a cosine and sine, what it draws, its curve, and the point whose light it takes; 148 bytes, #2535, #2543, #2554, #2544), and with them the rows of their looks (`GlyphLook`, #2587) and the sky mask (a `Bitmap`: the cells a glyph pushed under the sky may show in; the title scene's clouds, cut by the land's silhouette in a mask of a cell a pixel, `docs/dev/rendering.md` "The title scene") |
| `post.bloom` | bloom: the scene is drawn into an HDR texture that bloom brings to the screen and so to the output (`crates/ascmearc-render/src/bloom.rs`, `crates/ascmearc-render/src/screen.rs`) |
| `post.tints` | the tint overlays over the map, drawn in order (later over earlier): each its clip, its colour, and its `falloff`, `None` for the same opacity everywhere, or a shape (`Falloff`: the opacity times `mix(ends[0], ends[1], s)`, `s` rising smoothly from 0 at the ellipse `inner × radius` about `center` to 1 at the ellipse `radius`; a vignette, the side a blow came from, a flash about a blast). `Tint::opacity` is the CPU reference `tint.wgsl` keeps to. Each is one blended triangle with its own uniform. The client sends one flat tint, the running fades merged (`render/post.rs::compose`), or none |
| `post.frosts` | frosted glass over rectangles, drawn in order over the tints and under the UI console (`Frost`: its `clip`; its `sigma`, the blur in cell heights of the map, as bloom's sigmas; its `tint`, linear RGB over the blur, the alpha how much). Everything below the UI under the clip is shown blurred, the tints included; the UI over it stays crisp ("Frosted glass" below). The client sends one under each glass panel over the title scene (`ui/frosted.rs`, #2299; `docs/dev/rendering.md` "The title scene") |
| `post.warp` | a displacement of the picture under the UI console, in the screen pass (`Warp`, #2258; "The draw order" below): its `clip`, outside which nothing moves; its `sway` (`Sway`: `amplitude` across and down in pixels, `phase` in radians, `wavelength` in pixels, `d = (a₀ sin(phase + k y), a₁ cos(phase + k x))` from the clip's corner with `k` 2π over the wavelength, or 0 with none: the clip moves as one); and up to `MAX_RINGS` (4) `rings` (`Ring`: `center`, `radius`, half `width`, `strength`; at a distance `r`, `strength (1 − t²)²` pixels outward for `t = (r − radius) / width` within ±1). A pixel shows the picture at `p − d`, read between pixels and kept half a pixel inside the clip (`Warp::source`); where `d` is 0, the pixel itself. `Warp::displacement` is the CPU reference `bloom.wgsl` keeps to. The client animates it (the engine keeps nothing of it): the world's sway and the blasts' pressure rings (`MapPresentation::pack_warp`; `docs/dev/rendering.md` "The world sways", "Shock ripple"). `None` draws as without it, to the byte; GPU tests in `crates/ascmearc-render/src/warp_tests.rs` |
| `quit` | ends the host's loop, and so the process (`host::Exit`): the player quit (the main menu's Quit, `screens::Chosen::quit`; the pause menu's, `SaveCommand::SaveAndQuit`) or the host sent `CloseRequested`. The client has saved by then |
| `capture` | `--capture`: asked once, in the frame to save; the host draws that frame, writes the PNG, and exits (`crates/ascmearc-host/src/headless.rs`). The client counts the frames to it |
| `audio` | not the renderer's: the window host forwards it to its sound output, if it has one ("The desktop's output"); the client sends the default (silence) until it makes sound |
| `measure_fill` | asks the host to measure how fast its GPU blends particles (the renderer's fill probe, "The engine's renderer"); it answers in a later frame's input with `InputEvent::FillMeasured`. Asked once, when the game picks the graphics quality (`client/quality.rs`) |
| `wait` | not the renderer's: how long the window's and the page's hosts may let pass before the next frame if nothing happens (`crates/ascmearc-pump/src/pump.rs::Pump::rest`, at most `MAX_WAIT`, 100 ms; a frame due within `EARLY`, 2 ms, is made now, so a page's animation frame that comes a few microseconds short of a one-refresh wait is not skipped). The host counts it from where the last tick was due, not from when it came (`Pump::frame`, `Pump::wait`; #2617): a tick late (a timer wakes after its deadline) or early (within `EARLY`) makes the next wait that much shorter or longer, so a timer's lateness does not add up until a tick slips past a display refresh and its frame is shown twice (counted from each tick, a 60 Hz window at 60 doubled about one frame in 75 with up to 0.5 ms of lateness, simulated); one off by half the wait or more (a stall), or brought by input or a wake, starts the schedule again; input, a resize, or the system's redraw brings it at once, and the host with no window ignores it. Zero, the default, is a frame as soon as the display takes one. The client asks for one so that a window draws at the frame pace the graphics quality takes, not at the display's rate (`Client::wait`; `assets/data/pace.toml`: at most `frames`, 40, 40, or 60 a second, while anything moves, and `still`, 20, while nothing does; #2538, #2574). Over a run, a frame of the one or the other from the frame's start, where the host counts the wait from (`client/pace.rs::Motion::moves`): a frame moves when it sends anything the host does not hold already (a payload sent only on change, a layer's parameters but its clock), when a tint fades or there is a warp (`MapPresentation::pack_tints` says which tints fade), or when what the host holds moves with the time on the GPU (a console cell with an animation table entry, or with haze while haze is drawn; a free glyph on a curve or with a look; glints with motion on; particle emitters; the burn mask; the exposure while the host says it eases, `InputEvent::ExposureEasing`, after a flash for about 1.2 s). Only on a frame none of that holds are the free glyphs, when a producer pushed them anew, compared with the last such frame's, so a frame that moves anyway compares and copies no list (the first still frame after one that moved is drawn at `frames` once more when a producer pushed its glyphs anew; the run's producers of what stands still keep theirs, so it is at `still`). So a slide, a missile, a fade, the settle, flicker, glyph animation, or particles keep the pace up while they run, and a still dungeon (reduced effects, or nothing lit that flickers, no particles, nothing animated in view) is drawn at `still`; the first frame of a change comes at once on its input, and a change that starts by itself waits at most a `still` frame. On a still screen, until the scene's next moment (`MapPresentation::still_for`): the title scene behind the menus, and the death scene once its burn is over (`title_scene::frame_rate`, `docs/dev/rendering.md` "The title scene"; with no scene, as long as the host lets it). Never during the burn, under a tint or a warp but over a run, while a sound waits to start, while a fill measure is out (#2479), or over a run without `pace.toml` |

That is everything the renderer needs: nothing is read past the frame. The rule for what
crosses: **the frame carries data ready for the GPU, as the shaders take it** (per-cell byte
grids, vertex lists, uniform values, bitmaps), in framebuffer pixels and linear colour, so an
engine needs no font rasteriser, no palette, no content, and no rule of the game to draw it.

**The quad layers** (`crates/ascmearc-engine/src/quads.rs`). The free glyphs cross as a
list of `#[repr(C)]` instances, one a glyph (`GlyphInstance`), which the renderer writes field
after field into one instance buffer (`crates/ascmearc-render/src/bytes.rs::glyph_instances`, held against the
pipeline's attributes by a test) and draws six vertices an instance, in one draw for each part
of `split`; `free_glyph.wgsl`'s vertex shader makes the quad's corners (the triangles `0 1 2`
and `0 2 3`, clockwise from the top left) from the rectangle and the turn, with the same
operations in the same order as glam's rotate, which the client made them with before, so the
glyphs draw to the pixel as they did when they crossed as four corner vertices (#2535: on the
title, some 15,000 dabs, a send was 7.7 MB and 1.4 ms of writing; it is 1.9 MB and 0.07 ms).
A glyph on a **curve** (`GlyphInstance::curve`: `CURVE_WAVE`, a bob, or `CURVE_PULSE`, a
heartbeat, with its rate, amount, and phase; #2543) is animated by the vertex shader from the
frame's visual time (`crates/ascmearc-render/src/anim.wgsl`, joined before it and the console), which moves and
scales its cell as the client did and drops `GLYPH_CRISP` while the curve has it off its rest:
its instance is the same while it only animates, so the client sends no glyphs for an altar
that pulses or a creature that bobs in place (`crates/ascmearc-render/src/curve_tests.rs` holds the drawing to
the glyph placed by hand). A glyph with a **look** (#2587: the flags `GLYPH_BREATH`, the unaware
mark's breath; `GLYPH_SWAY`, its bands' borders swaying; `GLYPH_SHIMMER`; `GLYPH_CYCLE`) names a
row of `FreeGlyphs::looks` (`GlyphLook`, 112 bytes, sent with the instances; the row is
`GlyphInstance::glyph[2]`'s bits above the band count), a storage table the vertex shader reads:
it makes the glyph's colours, its bands' drift, and its atlas slot from the row and the visual
time (`free_glyph.wgsl::looked_colours`; `crates/ascmearc-render/src/look_tests.rs`). The colours in the instance
and the row are unlit: the breath goes from the one to the other, a shimmer toward the row's
tint, and the light then lights what they made, as below. Only glyphs with a look take a row;
no instance grows for it.
A glyph **lit by the map's light** (`GLYPH_LIT`; #2544) carries its unlit colour and bands,
the point whose light it takes and its home (`GlyphInstance::light`, in the map console's
cells), and its readability floor (`GlyphInstance::shade`); the vertex shader lights them there
(after its look, if it has one) as the console lights a map glyph
(`free_glyph.wgsl::lit_colours`: `lighting.wgsl::light_at`
and `shade`, the home's light where the point is not lit, the floor times
`FreeGlyphParams::keep`, the darkened view's share). `GLYPH_LIGHT` (a burning missile) is only
darkened by `keep`; `GLYPH_GLOW` then keeps the colours at most 1 and multiplies them by the
glow's gain (`post::emissive`). So a creature's instance is the same while the light under it
flickers (`crates/ascmearc-render/src/lit_glyph_tests.rs`); the client's `FreeGlyph::resolved` is the same on
the CPU, for the death scene's sheet (a glyph with a look held first, `FreeGlyph::held`).
The glow crosses as a list of vertices, four a quad (corners clockwise from the top left; the
host makes the indices), as one interleaved buffer the renderer uploads as it is. An empty
list draws nothing. The client's producers
keep what they last sent (`free_glyph::Sent`, the glow's instances) and send the glows again
only when they differ, and the free glyphs whenever any was pushed anew: a scene that was not
painted again keeps its glyphs (`FreeGlyphs::keep`; the title's dabs and the death scene's
between their moments), and a frame of kept glyphs only sends none. A run's producers of what
stands still (the creatures and `pulse` terrain, `ui/glyphs.rs`; the sensed marks; the line of
fire) make their glyphs every frame and keep the last frame's when they are the same
(`FreeGlyphs::renew` with the producer's `free_glyph::Own`, forgotten when the map's layers
change hands; #2587): with what only animates in the shader, a scene where nothing moves and
the light holds sends no glyphs. Nothing else compares the glyphs (#2536): glyphs pushed anew
cross, and the renderer writes them whole. A diff of the
bytes was tried and dropped: a title or death scene repaint changes 80 to 98 % of its dabs,
scattered over the list, so the one span from the first changed to the last is about the whole
buffer, and a play frame's glyphs are tens. The particles are no quads: the client sends rows
(`render/particles.rs`, "Particles" below), and the engine draws each particle from them.

**Particles** (`crates/ascmearc-engine/src/particles.rs`; the design is
`docs/design/particles.md`, #2268). Three things cross, none of them a particle: a table of
**kinds** (`KindRow`, 240 bytes: how one sort of particle is born, moves, and looks, its colours
linear and through the palette, its glyphs atlas slots), a list of **emitters** (`EmitterRow`,
80 bytes: one placed source, with its seed, its span of time, its tint, its flags, and its
`down`, which turns every movement of its particles from the source and by its length scales
it: the emitter's unit, `[0, 1]` upright in level cells), and the **cell mask** (`CellMask`:
16 bits a cell, where particles may spawn and show). Every particle
is a pure function of its two rows, its place in its emitter (`Instance`: a time slot, and for
a follow-up its path down the `then` chain), and the frame's visual time; nothing is kept from
frame to frame, and an idle frame carries the parameters alone. The same file has that
function in plain Rust, **the reference**: `evaluate` (one particle), `draws` (the instanced
draws a list of emitters makes: one for each run of one kind and layer, at each level of the
kind's chain; fields form runs too, each field given the cells of the run's first and none
larger joining it, so the title's tiles are one draw), `instance` (the instance a draw's index names), and `alive` (every particle of a
moment). The engine's shader computes the same, and a test on a real device holds the two
together ("Tests"). The random numbers are one 32-bit integer hash both sides compute exactly
(`mix`, `draw`; each draw of a particle has a number of its own, `DRAW_*`, fixed for good).
What the reference leaves to the frame, and so to the shader alone: the mask, a field's
`where` and light, the light, the glow, and a spell's darkening.

**What changes rarely crosses only when it changed** (`crates/ascmearc-engine/src/layers.rs`): those fields are
`Option`s, and `None` means "as it was". The client knows what changed (a console's `dirty`
flag, the light's, a newly built atlas, the animation table's revision), so nothing is
compared or copied to find out. The host therefore keeps what it was last given, and must take
what every frame carries, in order, even a frame it does not draw. The bytes are moved, never
copied: the client packs them into the frame, and the host takes them out of it into its
textures (`Renderer::take`). What a frame costs: `cargo xtask bench-frames`.

**The atlas is bitmaps and nothing else**: the slots drawn pixel for pixel, the same slots
supersampled, and their distance field. A slot is a rectangle of a bitmap that a cell
names by number; where the slots are (the slot size, the slots per row, the supersampling, the
distance field's slot size) is in each layer's shader parameters. The frame says nothing of fonts or characters, so
whatever the client draws into a slot is the client's business (the owner, #2227: ASCII only,
a tileset maybe someday, and nothing is built for one). The client's half is
`render/atlas.rs::GlyphAtlas`: the font size, the cell size, each character's slot, and the
bitmaps of a newly built atlas until the frame takes them (`take_bitmaps`); it keeps no copy of
what the host has.

**Morphing** (#2280). A free glyph can be drawn as a shape between two glyphs
(`frontend::GLYPH_MORPH`; `GlyphInstance::morph` is the second slot and the blend `t`, 0 to 1).
Coverage cannot make such a shape (two coverages blended are a cross-fade), so the atlas has a
third bitmap, `Atlas::sdf`: for every texel, the **signed distance** to the edge of its slot's
ink. The shader (`free_glyph.wgsl::morphed`) reads both glyphs' distances, blends them
(`mix(dA, dB, t)`), and draws ink where the blend is inside, the edge one framebuffer pixel
wide whatever the glyph's scale or turn; so strokes that overlap or lie near each other flow
from the one glyph into the other. The colour is the vertex's: the client blends it.

- *The encoding* (`crates/ascmearc-engine/src/layers.rs`): one byte a texel, `(SDF_EDGE - b / 255) × SDF_RANGE`
  slot widths, positive outside the ink: three quarters of a cell width outside and a quarter
  inside, in steps of 1/255, clamped. A slot is measured alone. The slots are as many a row as
  the atlas's, each `FreeGlyphParams::sdf_cell` texels, `sdf_scale` texels a pixel.
- *The hulls* (#3600, `Atlas::hull`, `render/hull.rs`): a fourth bitmap in the field's layout,
  the distance to the convex hull of each slot's ink, encoded as the field, made with it; the
  renderer packs both into one texture (red the ink's, green the hull's), and the shadows'
  profiles read it (`docs/dev/rendering.md` "Shadows shaped by the glyph").
- *Only the free glyphs bind it* (`crates/ascmearc-render/src/sdf.wgsl::sdf_outside`, joined before
  `free_glyph.wgsl`): the console layers read no distance field (the glyph normals that did
  were removed, the owner, 2026-12-02; binding 11 of the console layout is left empty).
- *Shape light on both layers* (#2293): one function, `crates/ascmearc-render/src/shape.wgsl::shape_gain`, joined
  into the console and the free glyphs, lights a lit object's glyph from its sides, and a
  wall's from its open sides (in basic light a wall's faces take their open neighbours' light
  instead, `lighting.wgsl::wall_light`). The console takes the sides from its light textures per cell
  (`lighting.wgsl::light_sides`), its numbers from `ConsoleParams` (`shape_lean`,
  `shape_tilt`; the tilt 0 on the UI), which cells are objects from the fg texel's alpha
  (`frontend::TILTED_ALPHA`, else 255), and which are walls, and which neighbours solid, from
  the light flags it already binds (`is_wall`: `LIT`, `OPAQUE`, and `BLOCKS`; a neighbour with
  `BLOCKS` is solid): no new data. A free glyph flagged
  `frontend::GLYPH_SHAPED` carries only its tilt and its turn in its instance
  (`GlyphInstance::tilt`); the free-glyph pipeline binds the map's light, its flags, the lights'
  modulation, the table, and the reach too (bindings 9 to 13, `light_table.wgsl` and `lighting.wgsl` joined before
  `free_glyph.wgsl`), and its vertex shader
  reads the sides at the centre of the glyph's rectangle at rest, before its curve moves it
  (`lighting.wgsl::light_sides_at`: the cells' `light_sides` weighed bilinearly between their
  centres), from where `FreeGlyphParams::grid_origin` and `grid_cell` put the glyph on the
  map's cells, at `shape_lean` (#2554). So an instance stays the same while the light under it
  changes, and the client works out no sides. Shape light reads no distance field.
- *How it is made* (`render/sdf.rs`): from the supersampled coverage, by an exact Euclidean
  distance transform (Felzenszwalb and Huttenlocher's, linear in the texels), a partly covered
  texel seeded with its coverage's distance from one half. A slot is at most 48 texels tall
  (`sdf::ROWS`): small fonts get the supersampled atlas's two texels a pixel, larger ones fewer
  (the supersampled coverage averaged down first), so the field is about 1.5 MB and some 30 ms
  at every font size (measured, release build, the game's 1550 glyphs, two runs: 18 to 24 ms
  at 14 px, 30 to 36 ms at 18 px, 33 ms at 36 px, 43 ms at 72 px, 56 to 68 ms at 108 px, where
  the supersampled atlas is 53 MB and its field 1.5 MB; uncapped it was 860 ms there). At small
  sizes that is several times what rasterizing the two coverage bitmaps takes (5 ms at 18 px).
  It is made in `GlyphAtlas::take_bitmaps`, when a frame takes the atlas, so an atlas built
  and never sent (the tests') costs nothing more. The web build is 11 kB larger for it (4 kB
  gzipped).
- *The ends are the glyphs themselves.* Within `MORPH_SETTLE` (0.12) of either end the shader
  blends the nearer glyph's own coverage with the shape, so at `t` 0 a morphing glyph is drawn
  exactly as one that does not morph and at 1 exactly as the second glyph (a GPU test holds
  both to the byte), and the coarser field never shows as a pop. The client goes further and
  sends a morph at or past an end as a plain glyph (`free_glyph::glyph_instances`).
- *The swell.* Halfway, the shape is drawn `MORPH_SWELL` (0.025 cell widths) thicker, falling to
  nothing at the ends. Blended distances thin a stroke away where the other glyph has nothing
  near (two strokes far apart do not travel: one thins out and the other grows), and the swell
  keeps the shape's weight through the middle.
- *What does not morph* costs a branch: a glyph without the flag takes the path it took, its
  coverage read by the same function (the goldens are unchanged).
- *The client's side*: a `FreeGlyph` with `morph: Some(Morph { into, t })`
  (`render/free_glyph.rs`). A seen death uses it (`ui/dying.rs`, docs/dev/rendering.md "A death that morphs"); `--morph AB` (dev,
  `ui/morph_demo.rs`, docs/dev/cli.md) shows one beside the player.

**The glowing glyphs' atlas is split the same way.** The client's half is
`render/glyph_glow.rs::GlyphGlow` (which glyph is in which slot, the slot's size, what it was
rasterized for); the texels cross in `Frame::glow` when the atlas is made. It is made when a
map has a cell height to make it for, never at startup: before that it has no texels, and the
host's texture is one empty texel.

**Shader types stay with the host.** `frontend::ConsoleParams` and `GridAnim` are plain
`#[repr(C)]` structs of numbers and arrays; the renderer packs them into the bytes its shaders'
uniforms take (`crates/ascmearc-render/src/bytes.rs`, held to the shader structs by a test); so
are `FreeGlyphParams` and `GlowParams` (the glow shader's `top`, which tells its two passes
apart, is the host's own and not in the frame).

## The client's life

Two calls, and nothing of the client runs anywhere else.

**`Client::new(args, start)`** starts it with what the binary loaded before there was a client
(`startup.rs::prepare`, the same on the desktop and on a page: "The crates"; `client::Start`: the content, the settings and the keys with their store, and the run of a
command line that skips the menu; a failure there ends the process with a message and no
window), in this order: the font, the effect switches, and the visual clock (`Rendering::new`); the screens the command line asks for (`Client::start`: the main menu,
`--screen`), then `--fire`, `--look`, and `--keys` (the keys wait as the first
frame's presses); then the warnings held since the start are logged
(`logging::log_early_warnings`).

**`Client::frame(input, dt)`**, in this order:

1. the input is taken (keys, the surface, `SurfaceLost`, `CloseRequested`);
2. the frame begins: visual time advances and the effect switches are made what the settings
   ask for now (`Rendering::begin_frame`; `--reduced-effects` forces them off), the layers
   that are pushed anew every frame (the free glyphs, the glows) are emptied
   (`MapPresentation::begin`), and the client's queues are emptied;
3. `Rendering::layout`, once the surface is known;
4. **a run, a step a frame** (#3603, `Client::run_on`): a run under way (`World::run_pending`)
   takes its next step (`Game::go_on`), so each is shown with its map, light, sound, and
   messages; a key pressed this frame, a held key's repeat too, stops it after the step it took
   instead (`Game::halt`), and the frame's presses are taken from `Client::keys`, so that key
   does nothing else (a key held on past the run's start stops it there, the owner's call). The pace is the frame's: a step moves the map, so the frame pace is the
   graphics quality's `frames` (`wait` below). `apply_queued` takes only a run's first step
   (`Game::begin`, `World::start`; docs/dev/time.md "A run shown step by step") and halts it at
   once for a press behind it in the same frame; a run is recorded once it is over, a halted one
   with its `steps`. Closing with a run under way halts it before the save, and the autosave waits
   for its end; the web's save as the page is hidden takes a halted copy (`Game::settled_world`);
5. the input (`Client::input`, `crates/ascmearc/src/client/steps.rs`): a keymap the browser's
   file picker delivered is taken (`controls_screen::receive_keymap`), the keys are routed to
   the screens or to play (`input::route_keys`), and a menu's choice is applied
   (`screens::apply_choice`: a run started, resumed, or left; `mods::apply`: the Mods screen's
   Apply). What they ask of the run and of the saves waits in the client's queues;
6. what the input asked, as plain calls on the client's own state: a changed setting's
   language is shown (`settings::apply_language`), the frame's actions are applied to the run
   (`game::apply_queued`), the save commands are acted on (`save::Saving::commands`: Save and
   quit, the dev snapshots), and the autosave writes if it is due (`Saving::autosave`); then
   the screens follow the run (`Client::follow`: the open ones read it again,
   `screens::refresh`; then what it opens,
   in this order: the story as a run begins, the dialogue, what was identified, the death
   screen, an encounter's question, a parting's, the level-up screen; and the message line
   waits at `--more--`, `more::wait`);
7. the presentation reads the result: the map's (`MapPresentation::present`,
   `crates/ascmearc/src/ui/presentation.rs`: a run is shown on the map grid, lit, and its
   glows and free glyphs pushed), then the UI's draw (`Client::draw`: `ui::draw` writes the UI
   console); and the layers are packed (the light, `glow::compose`, `free_glyph::compose`,
   `Rendering::compose`);
8. the frame ends: if it is the last one (the player quit, or `CloseRequested`), the run is
   saved unless the quit command saved it (`Saving::on_quit`; on the web the page is then
   reloaded, since a page whose host ended would stand frozen), and a change in the settings
   or the keys is written (`settings::Persisted::persist`);
9. the `Frame` is given, with `quit` if this was the last.

**What saves outside a frame.** The web build saves when the page is hidden or closed, and a
hidden page runs no frames: the page's start (`page.rs`) keeps the client in an
`Rc<RefCell<_>>` shared by the host and a `visibilitychange`/`pagehide` listener, which calls
`Client::on_page_hidden` between frames, and that saves the run as it stands (`storage.rs`,
`docs/dev/saves.md`). The page's events never come inside a frame, so the listener's borrow
is free. The listener, the reload, and the keymap's file picker are
`web-sys`, the client's own, and no host's business.

**How the process ends.** On `Frame::quit`, after the frame that saved: the player's quit, the
window's close button, and Ctrl+C in a terminal (SIGINT; Ctrl+C or Ctrl+Break in a Windows
console). Ctrl+C, SIGTERM, and SIGHUP (the terminal that started the game closed) reach the
client as `CloseRequested`: the host's handler (`crates/ascmearc-pump/src/interrupt.rs`)
raises a flag that the loop sends, and the exit code is the signal's (129, 130, 143). macOS's Quit menu item, which ends winit's loop with no
tick, gets the client one last frame as the loop ends, and so saves too. These end it without
a frame that answers ("The engine's host", "How it ends"):
- the capture's own exit, once its PNG is written (`crates/ascmearc-host/src/headless.rs`); a
  capture's store is read-only and never writes;
- a second Ctrl+C, which ends the process at once for a client that does not answer the
  first; the run keeps its last autosave.

**Logging.** The client writes its log lines with `tracing`'s macros (`warn!`, `error!`).
Where they go is the host's (`crates/ascmearc-host/src/log.rs`: `host::log::install`,
which the binary calls): it prints them and, on desktop, also writes them into the
run's log file, which the client names (`crates/ascmearc/src/logging.rs`:
`create_log_file`, the crash reports, the early warnings; `docs/dev/releases.md`).

## Inside the client

**The client is plain Rust state and plain calls.** `Client::new(args, start)` and
`Client::frame(input, dt)` take nothing else, and the client's modules name no window, no GPU,
and nothing of the engine but the seam (`crate::frontend`).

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
and what the rendering keeps (`Client::rendering`, "The rendering's state", below). Each
step over them is a plain function or method that `Client::frame` calls with the fields
it needs (`game::apply_queued`, `Saving::commands`, `Saving::autosave`,
`Saving::on_quit`, `settings::apply_language`, `Persisted::persist`, `Rendering::layout`,
`Rendering::compose`; the input's, the screens', and the UI's draw are the methods of
`crates/ascmearc/src/client/steps.rs`), and what a step remembers from frame to frame is a
field of the state it belongs to.

**The rendering's state** (`crates/ascmearc/src/render/mod.rs`: `Rendering`). One
field of the client with what the rendering keeps beside the consoles and the map's layers:
where the console sits (`ConsoleLayout`), the glyph atlas (`GlyphAtlas`) and its font, the
animation table (`AnimTable`), the visual clock (`VisualTime`), and the effect switches
(`Effects`) with what the settings make beside them (the light mode, the creature shadows, and
the corner shadows). Its three steps are methods: `Rendering::begin_frame` advances the clock and
makes the switches what the settings ask for; `Rendering::layout` fits the UI console to the
surface and builds the atlas and the table; `Rendering::compose` packs both consoles, the
atlas, and the table for the frame. What the layout and the packing remember (what was last
laid out for, the settings and the table last packed) are its private fields. Everything else
reads it by reference: the map's steps through `presentation::Shared` (those with the UI
console), the UI's draw the layout's number.

**The client's own small types.** Vectors are `glam`'s (`Vec2`, `UVec2`, `IVec2`,
`Vec3`, `Vec4`). The colour is the client's own
(`crates/ascmearc/src/render/color.rs`: `LinearRgba`, linear RGB with alpha, made from
content's sRGB bytes by the sRGB transfer function), and so is the rectangle (`crates/ascmearc/src/render/rect.rs`: `Rect`, a clip or a
glyph's ink).

**Structs of borrows.** `ui::Screens` (the screen stack with what
opening a screen reads) and `input::Gameplay` (what a press in play reads and writes) are
plain structs of references to the client's fields, built for
the one call that needs them (`steps.rs`'s `screens!` is a macro so that each borrow is of a
field, and the rest of the client stays free beside it).
`ui::Shown` is the same for the UI's draw: the client's state it shows, and two values (the
map's level origin, by which the look cursor is placed, and the layout's number,
`ConsoleLayout::generation`: only `Rendering::layout` writes the layout, and it counts each
write).

**What a step decides, it returns.** `screens::apply_choice` returns a `screens::Chosen` (quit,
the run left, the run started or resumed), and `Client::apply_choice` makes the run the
client's, and takes the last picture of a run that was left off the map
(`MapPresentation::leave_run`: the map grid and the motion).

**The queues** (`crates/ascmearc/src/client/queue.rs`). `PlayerAction`, `SaveCommand`, and
`MenuChoice` are `Queue<T>`s of the client, a `Vec` each: `Client::frame` empties them as the frame begins
(`Client::begin`), the input writes them, and whatever reads one reads this frame's and nothing
older. Several steps may read the same one: the actions are applied by `apply_queued` and
counted by the screens that open on the frame's action (`screens::converse`,
`screens::show_identified`); the menu's choices are read by `screens::apply_choice` and
`mods::apply`.

**The map's presentation** (`crates/ascmearc/src/ui/presentation.rs`).
`MapPresentation` is one field of the client, `Client::map`, with everything that shows a
run on the map: the map grid, the motion, the missiles, the spell effects, the bursts, the
sound markers, the screen tints, the visual light with the transient and
spell lights, the free glyphs, the glows, and the glowing glyphs' atlas. Its 23 steps (the last `--morph`'s demo) are
plain functions of their modules; `MapPresentation::present` calls
them in a fixed order, only while there is a run. What a step remembers is a
field of `presentation::Memory`. The map's steps borrow the client's fields
(`&self.settings`, `&self.mode`, `&self.overlays`, the run), and of the rendering's state
what `presentation::Shared` names. Three of those are watched for change: `present` looks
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

## Change

What is redrawn, recomposed, or uploaded only when something changed has to learn that it did,
and a field of a struct does not say so by itself. What does is
`crates/ascmearc/src/client/watch.rs`, three small types:

- **`Revision`**: one state of one watched piece, a number from one counter of the process. No
  two states have the same one, of the same piece or of two, so a piece replaced by another (a
  new run after the last) never looks unchanged.
- **`Tracked<T>`**: a value and its revision. Reading it is free; **borrowing it mutably
  (`DerefMut`) gives it a new revision**, whether or not the borrower changes anything. So a writer that may leave the value as it was reads first and
  writes on a difference (`input::route_keys` hands the screens copies of the settings and the
  keys and assigns them only if a press changed them). `Tracked::made` is the revision it was
  made with: it says which value this is, for the readers that ask whether it is new (a new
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
- **A step that runs only while there is a run looks only then**: each of the screens that
  follow the run returns before its look when there is none, and the
  first frame of a run is its first look.
- **Assign through the tracker**: `**settings = new` keeps the piece and gives it a new
  revision; `*settings = new.into()` would make another piece.
- **`Tracked` has no `Clone` and no `PartialEq`** on purpose: `settings.clone()` and
  `new != **settings` are the value's.

Watched this way: the run, the settings, the keys, and the content; the screen stack, the
input mode, and the developer overlays (the UI's draw, the map's
draw, and the parting's dialog look at them; the light's pack looks at the run). The packing looks at the animation table with a `Seen` of
`AnimTable::revision` (`Rendering::compose`), and the UI's draw compares
`ConsoleLayout::generation`.
The glyph atlas keeps its own number (`GlyphAtlas::revision`, #2237): what reads it stores the
number with what it built, which is the same idea by hand.

`render/` is the client's half of rendering and the engine's `renderer/` the host's: no
pipeline, texture, or shader is in `render/`. The tests that check a
constant copied between Rust and a shader stay with the Rust constant, in `render/`, and read
the shader's source from the engine (`render::shader_source`).

The hard rules are unchanged and the seam leans on them: the presentation reads the perception
snapshot only; `dt` advances visual time and nothing else, so no outcome depends on the frame
rate; menus keep their fixed keys (the seam carries keys, not commands).

## The engine's renderer

`crates/ascmearc-render/src/` (the crate `ascmearc-render`) draws `Frame`s with wgpu.
By itself it draws into whatever texture view it is given, and knows no window, no winit, and
no surface: `crates/ascmearc-render/src/gpu.rs` has the device with no window (`Gpu::headless`) and `Offscreen`,
a texture read back as RGBA bytes; the window and its surface are the host's ("The engine's
host").

- **wgpu is pinned exactly** (`=31.0.1`, with `std`, `wgsl`, `dx12`, `metal`, `vulkan`, and
  `fragile-send-sync-non-atomic-wasm`; on wasm32 `std` and `webgpu`): its pictures are the goldens,
  so an upgrade is a deliberate task. `naga`, a dev-dependency, is the same version, for the
  shader tests.
- **A host's three calls**: `Renderer::new(gpu, format)` compiles the shaders and builds every
  pipeline, once; `Renderer::take(frame)` for every frame of the client, in order, drawn or
  not, takes what the frame carries into the textures and buffers; `Renderer::draw(target,
  size)` draws what was last taken. What a frame carries only when it changed is kept
  (`crates/ascmearc-render/src/store.rs`): a texture is written in place, or made anew when its size changed
  (and the bind groups that name it with it); the free glyphs' instance buffer and the glow's
  vertex buffer grow, and the free glyphs' shrinks to fit again when its use stays at most a
  quarter of its size for 300 frames (`store.rs::SHRINK_AFTER`: the title's ~14,500 dabs
  against a run's tens, #3335; a copy on the GPU, so a frame that sends no list keeps its
  glyphs); the glow alone has an index buffer. A uniform keeps the bytes it was last
  given and skips a write of the same bytes (`store.rs::Uniform`): most parameters are the same
  from frame to frame.
- **The shaders are plain WGSL** (`crates/ascmearc-render/src/console.wgsl` and the files beside it), embedded
  with `include_str!` and joined in Rust (`crates/ascmearc-render/src/shaders.rs`): there is no import, a module
  is its parts one after another (`frame.wgsl`, `fullscreen.wgsl`, `light_table.wgsl`, `lighting.wgsl`,
  `shape.wgsl`, `burn.wgsl`, `anim.wgsl`, then `console.wgsl`). The constants a shader shares with the client's Rust are held to it by the
  client's tests (`render::shader_source`, `docs/dev/rendering.md`).
- **Two vertex shaders of our own**: `fullscreen` (one triangle over the screen, from the
  vertex index: the consoles, the tint, bloom's passes) and each quad layer's `vertex`, which
  puts framebuffer pixels into clip space with `clip_from_pixels` and the screen's size.
- **The bind group layouts are fixed** (`crates/ascmearc-render/src/pipelines.rs`): group 0 is the frame's
  (`FrameParams`: the screen's size and the visual time), group 1 the layer's, its parameters at
  binding 0 and its textures after them. Each entry is visible only to the shader stages that
  read it (on Metal every stage an entry is visible to is one more binding call at every bind
  group set), and `shaders.rs`'s tests hold each layout to its shaders' uses, read by naga.
  The uniforms are packed by
  hand as WGSL lays them out (`crates/ascmearc-render/src/bytes.rs`: the seam's types are plain `std`, and
  the crate has no `unsafe` but the Dock icon's one AppKit call, `crates/ascmearc-host/src/dock.rs`, so nothing is
  cast), and a test holds each one's size against its
  struct in the shader.
- **The pipelines are built once**, twenty-eight of them: the five layers' (console, glow,
  particles, free glyphs, tint), each for the output's format and for the HDR one, and the lit
  three (the map's console, the free glyphs, the particles) again with `lighting.wgsl`'s
  pipeline constant `REAL_LIGHTS` set, for dynamic light (`Pipelines::console_dynamic`,
  `Pipelines::glyphs_dynamic`, `Pipelines::particles_dynamic`: switching the mode is choosing
  the other pipeline, nothing is compiled) and the map's console once more with `FLAT_LIGHT`
  (`Pipelines::console_flat`, the lowest graphics quality); the compose pass's two
  (`modulate` and `compose`, `compose_light.wgsl`, each with a layout of its own); bloom's six (`bright`;
  `blur`, run five times: across and down for each halo, and once of no reach to take the
  overbright part to a quarter of the size; the exposure's `reduce` and `adapt`, this one
  into a full-float texel (`pipelines::EXPOSURE_FORMAT`); the screen
  pass, `composite`; and `present`); the frost's (`frost.wgsl`); and the UI console at one
  sample into the HDR screen. No
  shader cache of our own.
- **The draw order**: the map console, the glow's halos, the particles of the layer `under`,
  the free glyphs' first part (`FreeGlyphs::split`: the creatures, the marks, the missiles),
  the particles of the layer `over`, the rest of the free glyphs (the standing flames, the
  spell effects' own glyphs), the
  glow's glints (the same quads, `top` set), the frame's tints in order, the frosts in order,
  the UI console; one pass, each layer over the last with straight alpha. With `Post::bloom`
  the pass goes into an `Rgba16Float` texture, all but the UI console; bloom's passes and its
  screen pass make the screen of it (`crates/ascmearc-render/src/screen.rs`, another `Rgba16Float` texture); with
  frosts and no bloom the pass resolves into the screen itself. With `Post::warp` the screen
  pass reads the scene (and bloom's halos) where the warp moves it; with a warp and no bloom
  the scene goes into a texture of its own (`crates/ascmearc-render/src/warp.rs`) and bloom's `composite` makes
  the screen of it alone, with no halos (one black texel) and an exposure of exactly 1, so the
  pass runs whether or not bloom is on, and only while a warp is set: with none, no pass and
  no texture is added and every path is as before. The frosts are drawn over the
  screen, the UI console over them (one sample a pixel: a triangle over the screen gains
  nothing from more), and `present` copies it to the output. The UI is out of the scene so that nothing that reads the scene (the exposure, the
  halos) dims or lights it (#2257; the engine review on #2258); it is blended into a half-float
  screen as it was into the scene, so a frame with nothing glowing is the same to the byte
  (blended into the 8-bit output instead, it was 1 in 255 off at its antialiased edges).
  Without bloom or frosts, everything goes straight into the output in the one pass, as before
  (no screen is made: this path is the one reduced effects take, to the byte). No
  tonemapping and no depth buffer. The scene's pass has the samples a pixel the frame's
  `Multisampling` asks (four by default; the setting, `docs/dev/settings.md` "Multisampling"),
  the most the adapter offers that is no more (`Renderer::info`, `Gpu::multisampling`); a change
  builds the scene's pipelines again (`Pipelines::resample`, their layouts and shaders kept) and
  its target at the next draw, and with one sample the pass draws straight into its target: the
  shaders still run once a pixel, but a quad off the pixel grid (a lightning bolt's turned
  segments, a rain drop sheared along its fall) gets its edge pixels in part, and without it the
  bolt's segments showed gaps where they meet.
- **Particles** (`crates/ascmearc-render/src/particles.rs`, `particles.wgsl`). The kinds and the emitters are
  two read-only storage buffers, the mask an `Rg8Uint` texture; there is **no vertex buffer
  and no instance buffer**. A particle is an instance of one quad (a strip of four vertices):
  `crates/ascmearc-render/src/particles.rs` makes the frame's draws from the rows when they change (the seam's
  `draws`), and each is one instanced draw whose own numbers (`Draw`: the run's first row, the
  cells of each of its emitters, the slots, the level, the counts) are a row of a third
  storage buffer; draw `d` is vertices `4d` to `4d + 3`, and the shader reads its row by the
  vertex number, so the bind group is set once for each of the two layers, not once a draw
  (#2541: the title's 1383 particle draws, each re-setting the group, were most of its
  encoding). The vertex shader's `mote` is the reference's `evaluate`, line for line (change both
  together; the test holds them): it finds its emitter and slot from the instance number,
  walks the `then` chain, and computes the particle; one that is not alive is a quad of no
  size off the screen. Then the vertex stage alone reads the mask at the particle's middle and
  lights it once there (`lighting.wgsl`'s `light_at` and `shade`, the map console's own, so
  there is no second copy of the lighting: a glowing kind is a light itself, a `lit` one is
  shaded and kept within display white, any other is drawn as written; a spell's darkening
  dims all but the spell's own). The fragment stage reads the smooth atlas, and for a `clip`
  kind the mask again at each pixel. **It holds no limit of its own**: the buffers are as
  large as the lists handed to it, rounded up, and made anew (with the bind group) when a list
  outgrows them; the budgets are the client's, from `assets/data/particles/limits.toml`. A
  list past the device's largest storage buffer is cut at its end and logged once. Measured
  with `particle_stress` (an ignored test of `crates/ascmearc-render/src/particle_tests.rs`; `docs/perf.md`).
- **The fill probe** (`crates/ascmearc-render/src/fill_probe.rs`): how fast the GPU blends particles, for the
  client's first graphics quality. A frame with `measure_fill` starts it (`Renderer::take`), and
  a host steps it once a tick, drawn or not (`Renderer::fill_measured`, handed to
  `Pump::fill_measured`); it answers within 3 s, never holding a frame back. It draws the real
  particle pipeline offscreen at 1280 by 720 in the scene's format at the scene's samples a pixel
  (started again when they change),
  batches of `k` layers each covering the target once, timed by the clock as the CPU sees the GPU
  finish each (the queue's `on_submitted_work_done`: on the desktop a thread of the probe's
  polls the device every 250 µs without waiting in it, since a waiting poll holds the lock a
  frame's present takes; the page is told in a browser), queued back to back so the GPU never
  idles between them. `k` grows until a batch takes 8 ms (two batches of two layers over 250 ms
  end it there), about 400 ms warm the GPU up, and the median of 12 timed batches (24 when they
  spread) over the pixels drawn is the answer, in nanoseconds a pixel. The first batch of each
  step only warms: a frame the host queued since the last step may sit before it, and its time
  would count the frame's work. Not the GPU's own timer: an Apple M5 Pro's end-of-pass
  timestamps read 0 in wgpu 30.
- **Bloom** (`crates/ascmearc-render/src/bloom.rs`, `bloom.wgsl`). What the scene has over `BLOOM_THRESHOLD` (1: display white), in its own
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
  and changed no pixel of the golden entries' pictures by more than 1 in 255 (measured then
  with the parity tool, since removed). At a quarter of the
  size the wide blur keeps its whole reach up to a cell of `BLOOM_FULL_REACH_CELL` (80 px):
  at half the size it was cut short from 40 px, an edge to its halo at taller cells.
  Two and not one (#2255): one Gaussian of a third of a cell at 0.25 washed a wide grey band
  about the lightning bolt (the owner: "the blur is really strong"); a thin line lights the
  wide halo only faintly, its light spread thin, so the bolt keeps a crisp core with a close
  glow, while a broad glow (a fireball) fills it and gets its soft surround, as a chain of
  ever smaller targets would give. What is still over 1 is clamped channel by channel (there
  is no tonemapping): a hue-keeping roll-off was tried (#2255) and turned the
  fireball's yellow-white core a pastel orange, and the bolt's core is white in its data
  (`effects.toml`, its first band). A colour within display range is not changed at all: a
  frame with nothing overbright is the same picture with bloom and without (tested). The
  numbers are the look, and the owner reviews it (the goldens hold it). It is the costliest
  thing in a frame (`docs/perf.md`).
- **The LOS mask** (`crates/ascmearc-render/src/sight.wgsl`; #2544, `docs/design/gpu-visual-light.md` §9 slice
  2; the owner: only cells in sight get the visual effects, applied after anything that blurs):
  a map cell is in sight where the map's light flags (`Frame::light`, with its one-cell
  margin) have `LIT` (1) or `MARKED` (32: out of sight, but a running spell effect or a burning
  missile was seen over it this frame, `render/lighting.rs::VisualLight::mark`). Bloom's halos
  are added in the screen pass only over the cells in sight and off the map console's clip
  (`halo_shown`: a third bind group, `pipelines::SIGHT_ENTRIES`, the map console's place
  and the flags), read where the warp moves the picture; a hard edge, last. The console draws
  no glow byte and no heat haze over a cell out of sight, and the glow layer no halo or glint
  over one. A map without light (a 1×1 flags texture: the UI, a frame before the first light)
  is masked nowhere. GPU tests in `crates/ascmearc-render/src/sight_tests.rs`.
- **Eye adaptation** (`crates/ascmearc-render/src/exposure.rs`; #2257, the owner's idea): when something very
  bright appears (a lightning bolt, a fireball), the rest of the screen dims hard and briefly,
  as eyes adapt, so the flash pops against a dark world, and the world comes back as the eyes
  recover. Pushed hard on the owner's word (#2263: "i don't see any difference really", then
  "push the effect hard"). It is on with `Post::bloom` and off with it (reduced effects turn
  bloom off), with no setting and no seam field of its own.
  - *Measured* on the GPU, with no readback of the measure: bloom's quarter-size overbright part is averaged
    down a sixteenth a pass (`reduce`) to at most `REDUCED` texels a side, which `adapt` reads
    whole: the screen's mean of what is over 1, its brightest channel. At 1280x720 (the
    capture's default size) the arena's braziers and glints are about 0.00009 (0.00003 to
    0.00012 over the golden entries at 960x540); the lightning bolt's peak is about 0.0013 for
    a few frames, then flickers lower for a quarter of a second; the fireball holds 0.001 to
    0.0015 for about 0.2 s. A flash on a larger share of the screen (a smaller window) measures
    more.
  - *The target* is exactly 1 up to `EXPOSURE_FLOOR` (0.0005: no glint, gem, or brazier dims
    anything), then falls by `EXPOSURE_STRENGTH` (900) for each unit over it, never below
    `EXPOSURE_MIN` (0.3). The spells' own `darken` (`effects.toml`, 0.65 and 0.7) stacks with
    it.
  - *Smoothed* in a pair of one-texel `Rgba32Float` textures (`adapt` draws this frame's from
    the last; the screen pass reads it; it is copied over the last after; full floats, since
    in half floats a slow step near 1 rounds to no step and the exposure stuck short of 1), by
    the visual time between two drawn frames (`Renderer::draw`, from `ConsoleParams::time`; at
    most `MAX_DT`, as the host's): towards a darker target with the time constant `ATTACK`
    (20 ms: 95 % in 60 ms, so the bolt's brief peak dims nearly all the way), back with
    `RELEASE` (200 ms: fast at first and easing into 1, two thirds in 200 ms, 95 % in 600 ms),
    and exactly its target once within `EXPOSURE_SNAP`. As drawn at 60 frames a second at
    1280x720, the rest of the screen is at about 0.39 at the bolt's peak (67 ms), 0.58 at
    0.15 s, 0.71 at 0.3 s, 0.94 at 0.6 s, and 0.99 at 1 s; the fireball's at about 0.32 at
    its brightest (0.15 s), 0.56 at 0.3 s, 0.91 at 0.6 s. With no time between two frames
    (the first drawn, bloom's targets made anew, bloom turned on again, a frozen clock) it is
    its target at once, so a capture shows the adapted picture: `--capture` draws only the
    captured frame (`host::Draw::Captured`), so even an unfrozen capture shows the target, not
    the smoothed state; `ASCMEARC_DRAW_EVERY_FRAME=1` draws every frame and shows it.
  - *Told* to the client while it eases (`crates/ascmearc-render/src/exposure_watch.rs`, #2617), since no frame
    shows it and the frame pace would otherwise draw a still run's recovery at `still`: after
    a frame drawn with bloom its exposure texel is copied into a 16-byte buffer and mapped, and
    the host's tick (`Renderer::exposure_easing`, handed to `Pump::exposure_easing`) reads it
    once the GPU is done (a non-waiting poll on the desktop, the page's promise in a browser),
    one reading out at a time, never waited for. It eases while two readings in a row differ;
    held at its target it is exactly that each frame (`EXPOSURE_SNAP`), 1 or a steady dip, so
    neither counts. The host sends `InputEvent::ExposureEasing` when that changes, and `false`
    at once on a frame without bloom; the host with no window sends nothing.
  - *Applied* in the screen pass to what does not glow (`exposure::scene_factor`): a scene
    pixel up to white is multiplied by the exposure, one over white by less and less of it up
    to `EXPOSURE_KNEE` (0.25) over, past that not at all; the halos are added after, undimmed.
    So the bolt and the fireball's white-hot core keep their full brightness against the
    darkened rest, rather than the whole picture dimming with them; the fireball's darker
    orange and red bands are within display range and dim with the world. What is still over
    1 is clamped as before. A frame with nothing overbright has an exposure of exactly 1: the
    same picture as without adaptation.
  - *Cost*: `reduce` (three passes at 2560x1440) and `adapt` are small after the first;
    the UI's own screen and `present` are two full-size passes more. 2560x1440 on the M5 Pro,
    bloom on, on a busy machine: 0.53 to 0.71 ms at a 24 px cell, 0.70 to 0.78 at 32 (0.40 and
    0.42 before).
- **Frosted glass** (`crates/ascmearc-render/src/frost.rs`, `frost.wgsl`; #2299: a menu panel over the title
  scene). For each of `Post::frosts`, in order, over
  the screen as it stands (the scene, the tints, the frosts before it; never the UI): the screen
  taken to half its size (bloom's `blur` with no reach, each texel the mean of four), blurred
  across and down with bloom's `blur` at the frost's `sigma` (`bloom::blur_size` at the tight
  halo's scale, so the same reach and cap), into two half-size `Rgba16Float` targets (made with
  the first frost, and again with the screen); then one blended triangle lays `mix(blur, tint.rgb, tint.a)` over the screen
  inside the clip and leaves the rest untouched, as the tint does (no scissor, so a clip off
  the screen is no error). Each frost has its own uniforms, kept for the most a frame has had,
  as the tints'. The whole half-size screen is blurred, cheap for a menu. The blur's taps reach
  past the clip, so what is beyond the edge bleeds in. The client gives the panel's UI cells a
  clear background to let it show; opaque ones cover it. With bloom on, a frame with a frost is
  the same to the byte outside the clip as without it (the tests' and the title's); with bloom
  off its scene is blended into the screen's half floats instead of the 8-bit output, so outside
  the clip it may differ by a rounding step at blended edges (at most 2 in 255 on the title).
- **A lost device** loses the renderer and all it was given. `Gpu::lost` says so; the host
  makes a new `Gpu` and a new `Renderer`, sends the client `InputEvent::SurfaceLost`, and the
  next frame carries everything again (tested in `crates/ascmearc-host/src/headless.rs`: a device destroyed
  mid-run is made anew, the client is told `SurfaceLost` once, and its whole frame draws the
  same picture on the new device).

## The engine's host

`crates/ascmearc-host/src/` (the crate `ascmearc-host`) is the window, the keyboard, and the
way out, on the loop every host shares (`crates/ascmearc-pump/src/`, the crate `ascmearc-pump`):
the `ascmearc` binary (`ascmearc-app`) is the client on it ("The crates"). This section is the
desktop's host; the same crate built for wasm32 is the page's ("The engine's web host").

- **The client is an `App`** to it (`host::App`, `ascmearc-pump`'s trait, which the host
  re-exports, so the engine names
  nothing of the client): one method, `frame(&mut self, input: &[InputEvent], dt: f32) ->
  Frame`. The binary wraps its `Client` in one (`Hosted`, `crates/ascmearc-app/src/desktop.rs`).
- **Two loops.** `ascmearc_host::run_window(app, window)` opens a winit window (its title, its inner
  size in points or in framebuffer pixels, and, if the binary has one to give, the scale
  factor the client is told in place of the display's: the game's `--scale`) with a wgpu
  surface on it and runs until a frame
  says `quit` (`crates/ascmearc-host/src/window.rs`). The window also takes the app's
  icon as pixels (`Window::icons`, `host::Icon`: the title bar's and the taskbar's on Windows,
  the window's on X11, and on macOS the Dock's, `crates/ascmearc-host/src/dock.rs`) and the name a Linux desktop
  knows it by (`Window::app_id`: Wayland's app id, X11's `WM_CLASS`); the engine draws no icon
  itself, the game hands it its own (`docs/dev/icon.md`). `ascmearc_host::run_headless(app, size,
  scale, draw)` has no window, no winit, and no surface: it tells the client the size and scale
  once, and the frame that asks for a capture is drawn into an `Offscreen` and saved as a PNG
  with no alpha, which ends the run (`crates/ascmearc-host/src/headless.rs`). It draws no other frame (`Draw::Captured`) unless
  asked to draw them all (`Draw::Every`, for the frame benchmark: tested to give the same run
  and picture). The binary chooses by its command line (`desktop.rs`); a capture asked of the windowed loop is an error, and a client that says it will
  ask for one (`host::App::captures`) is refused before any window opens. Both return how the run ended
  (`host::Exit`: quit, a signal's exit code, captured), which the binary returns from `main`.
- **What the two share has no platform in it** and is tested with none:
  `crates/ascmearc-pump/src/pump.rs` (the input waiting for the next frame, the frame's
  time, when a frame may be drawn, when it is over),
  `crates/ascmearc-host/src/keys.rs` and `crates/ascmearc-host/src/events.rs`
  (winit's keys and window events as the seam's), and
  `crates/ascmearc-pump/src/interrupt.rs` (the signals). The window's loop and the
  page's also draw alike (`crates/ascmearc-host/src/surface.rs`: the device, the
  surface, the renderer, and one frame put on the screen).
- **winit is pinned exactly** (`=0.30.13`, with `rwh_06`, `x11`, `wayland`, and
  `wayland-csd-adwaita`), as wgpu is: the keys' names and the window's events are its own.
  Beside it the host has `ctrlc` (no feature: SIGTERM and SIGHUP are `signal-hook`'s) and
  `tracing-subscriber` (`registry`, `env-filter`).
- **A tick is a frame** (`window.rs::Host::tick`, when winit has handed over every event it
  had, and when the system asks for a redraw): the signals are looked at, a lost device is
  made anew, the window's size and scale are read, the client's frame is asked for, the
  renderer takes it, and it is drawn. The surface waits for the display (wgpu's Fifo present mode),
  which paces the loop; a tick that drew nothing (a hidden or minimized window, a surface with
  no texture to give) waits `IDLE` (33 ms) for the next, so the client of a hidden window
  still runs, and no CPU is burnt. After a frame that asks to wait (`Frame::wait`, a still
  screen) the loop waits until then (winit's `WaitUntil`), and a tick before it with
  nothing for the client makes no frame (`Pump::rest`); a key, a resize, the window uncovered,
  or the system's redraw (`Pump::wake`) brings the next at once.
- **The surface's size is read, not listened for**: each tick reads the window's inner size
  (framebuffer pixels) and scale factor, the pump tells the client when either is new
  (`Resized`), and the surface is configured for that size when it draws. A size with a zero
  side (a minimized window) is not told and not drawn; the client keeps the last.
- **Nothing is drawn before the first `Resized` was delivered** (`Pump::may_draw`): a frame
  the client made before it was given a size is taken by the renderer and not shown. With a
  window that is no frame at all, since the size is read before the first frame is asked for.
  A frame that says `quit` is not drawn either.
- **Keys** cross as winit gives them, field by field (the physical key by its name, the
  logical key, the state, the text, the repeat); the presses
  winit makes up when a window gains the keyboard are dropped, and a
  window that loses the keyboard is a `FocusLost`. winit's `KeyCode` is non-exhaustive, so
  the table (`keys.rs::key_code`) cannot be held to it by the compiler:
  a test holds every name of `key_codes!` to the winit key of that name.
- **Time** is the wall clock between two ticks, at most 0.25 s (`pump.rs::MAX_DT`: a stall
  would otherwise skip animations); the first frame's is 0.
- **Closing.** The window's close button, Ctrl+C in a terminal, and SIGTERM and SIGHUP (Unix;
  SIGHUP: the terminal the game was started from closed) are each a `CloseRequested`, and the
  loop ends only on `Frame::quit`. The signals' handlers raise a flag that the next tick reads
  (the loop never sleeps longer than `MAX_WAIT`); the run then ends with the signal's exit code
  (129, 130, 143), and a second SIGINT or SIGTERM ends the process at once with it. A second
  SIGHUP does not: a hangup can send two (the terminal's, then the shell's), and the run must
  still save. **macOS's Quit menu item (Cmd+Q) saves here**: it ends winit's loop with no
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
  pipe and is never joined), so there is no join to hang in.
- **The log** is the binary's to install, once, before a loop: `host::log::install(file)`
  sends every `tracing` and `log` line to stderr and, without colours, into the file it is
  given, which the client made (`logging::create_log_file`); `info` and above, wgpu's and
  naga's chatter off, `RUST_LOG` to choose otherwise.

## The engine's web host

The same `ascmearc-host` built for wasm32 is the host of a page
(`crates/ascmearc-host/src/web.rs`): `ascmearc_host::run_web(app, canvas_id)` runs the same `App`
on a `<canvas>` of the page with WebGPU. The web build runs the client on it
(`cargo xtask web`: "The crates").

- **It is winit's web backend**, not event listeners of our own. It names the browser's keys as it names
  the desktop's: the keys cross through the same `keys.rs` table, under the same test, and the
  window's events through the same `events.rs`. Its web backend also does what listeners of
  ours would have to: the canvas's size in device pixels (a `ResizeObserver`), the page's
  `devicePixelRatio`, text and dead keys, and the page's ways of leaving.
- **What each target builds.** `window.rs`, `headless.rs`, the pump's `interrupt.rs` (ctrlc and
  signal-hook), the log's file and stderr, and the capture's `image` are the desktop's; `web.rs`
  and `web_sound.rs` are wasm32's; `pump.rs`, `keys.rs`, `events.rs`, and `surface.rs` are
  both's. The dependencies are split the same way in the crates' `Cargo.toml`s (target tables),
  with no feature to turn on. For wasm32 the host adds `wasm-bindgen`, `wasm-bindgen-futures`,
  `web-sys` (the canvas by its id), `web-time` (the clock: `std::time::Instant` panics in a
  browser), `tracing-wasm`, and `console_error_panic_hook`, and wgpu's `webgpu` feature: one
  backend, no WebGL, and no naga in the page (WebGPU takes the WGSL as it is).
- **The page owns the canvas**: it lays it out (CSS) and gives it the keyboard
  (`canvas.focus()`), as `web/index.html` does today. The host never sizes or styles it. Each
  tick reads the canvas's size in device pixels and the scale factor from winit; the client
  is told when either is new (`Resized`), and the canvas's drawing buffer is made that size
  when the frame is drawn (the surface's configuration).
- **A tick is an animation frame.** Each tick asks winit for a redraw, which is the browser's
  `requestAnimationFrame`: the display's pace, and no frame at all while the page is hidden.
  After a frame that asks to wait (`Frame::wait`) the animation frames make none until then
  or until something comes for the client (`Pump::rest`); the canvas keeps the last picture.
  A hidden page's client does not run; what it must save, it saves on
  its own page-hide hook ("The client's life"). Time is `web-time`'s clock between two ticks,
  clamped as everywhere (`pump.rs::MAX_DT`), so the first frame after a hidden hour is 0.25 s.
- **Nothing blocks.** `run_web` returns once the loop is set going (winit's `spawn_app`, which throws no
  exception for control flow, so the page catches none). The adapter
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
  the browser's console, and a panic's message with them.
- **The sound** is the page's script's: the host forwards each frame's sound to it and tells
  the client when it runs (`crates/ascmearc-host/src/web_sound.rs`, "The web's output"). The
  `web-host` example makes none, so `audio.js`, which the module imports, is copied beside its
  page (`cargo xtask engine-web`) and never called.

**The first page** is the `web-host` example
(`crates/ascmearc-host/examples/web-host.rs`, its page
`crates/ascmearc-host/examples/web-host.html`): a stand-in client of four coloured cells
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

## The terminal host

`crates/ascmearc-tui` (#3384; the design and its slices: `docs/design/tui-client.md`) runs the
client in a terminal with crossterm. `src/main.rs` is the game's side, as `desktop.rs` is
the window's (`Args`, `locate`, the log into the log file only, `prepare`, `Prepared::start`,
with `reduced_effects` on, and the client as an `App`); `src/host/` names only the seam, the
engine's `sound`, the shared loop (`ascmearc-pump`), and crossterm, never the client, the engine's `host`, or its renderer (a source test in
`host/mod.rs` keeps it so). Built: slices 1 to 3.

- **Characters by slot**: the atlas carries each slot's character (`frontend::Atlas::chars`,
  filled by `render/atlas.rs::rasterize`'s loop); a cell is `chars[slot]`. No font is loaded
  and no bitmap read. The GPU hosts ignore `chars`. One the terminal would not draw a column
  wide, and under `--ascii` every one past ASCII, goes through the fallback table
  (`host/chars.rs`: the game's characters to the nearest ASCII, `?` for the rest).
- **The picture** (`host/compose.rs`), back to front, as the frame's layers lie: the map
  console, each cell on the terminal cell nearest to it (the camera's slide snaps), inside its
  clip; the free glyphs at least ¾ of a cell high (creatures, missiles, pulsing terrain; the
  dabs and marks dropped) on the cell under their centre, at rest (a morph past half is its
  second glyph), over the cell's background by their alpha; the tints and the frosts' tints
  (no blur) at each cell's centre; the UI console over all, its background over what is under
  it by its alpha. Every GPU effect is dropped: glow, particles, bloom, the burn, the warp,
  occlusion, the air, the highlights, glyph animation.
- **Flat light** (`host/light.rs`): a lit cell's light is its base and sky light times the
  spells' darkening and slow eyes, plus each table light its reach names at the cell's centre
  (colour × fade × the darkening unless bright × eyes × falloff × the cell's share); steady,
  with no flicker, clouds, shadows, ease, or free lights. The colour under it is the client's
  own CPU shading, `shade` in `crates/ascmearc-shade` (a crate of its own both use, never the
  seam), with the terrain floor less the dimming; a cell not lit (remembered) is darkened with
  the view. A lit free glyph is shaded at its light point with its own floor.
- **Size**: the host tells the client a surface of the terminal's columns and rows in the
  client's own cell (`ConsoleParams::cell_size`, a guessed 8×16 until the first frame says it),
  so the UI console is the terminal's grid from the second frame on (`host/mod.rs::surface`).
- **The shared loop** (`ascmearc_pump::Pump`, as the window's: its time, its drift
  correction, nothing drawn before the first `Resized`): the terminal's events come from a
  reader thread (crossterm's read spins without end on a terminal that hung up, which would keep
  the loop from seeing SIGHUP), waited on for the rest of the frame's `wait` (`Pump::rest`) as
  the timeout; the terminal's size is measured each turn of the loop (the kitty reader below
  sees no resize).
- **Keys** (`host/keys.rs`): one key a frame, with its modifiers pressed before it and all let
  go at the next frame (the client reads the modifiers held at a frame's end); characters by
  their US key; the numpad told apart only with the kitty protocol, asked for where the terminal
  supports it, with every key as an escape code (Ghostty sends a numpad digit as a plain digit
  otherwise), the alternate keys (a shifted key's character), and the associated text; with
  Num Lock off the numpad is still the numpad's keys (`Numpad7` with Home's meaning, as in a
  window). crossterm 0.29 reads no associated text, so with the kitty protocol the reader thread
  reads the bytes itself (`host/keys.rs::kitty`): a key whose text differs from it is the
  character typed, with no Alt (Option+2 is `@` on a Finnish Mac, AltGr+7 `{` on a PC); any
  other is the key with its modifiers (Alt+Num8 runs). Without the protocol crossterm reads the
  keys. A plain terminal's numpad sends Home, PageUp, End, and PageDown with Num Lock
  off: those are default diagonals for every client (`settings/bindings.rs`).
- **Output** (`host/screen.rs`): only the cells that changed since the last frame, in one
  synchronized update, a cursor move per run and a colour code only when it changes; a resize
  clears and writes all.
- **Stderr** (Unix): while the alternate screen is up, fd 2 points at the run's log file (one
  file and offset with the log; `/dev/null` with none), so nothing written there (ALSA with no
  device, a library) lands on the picture; leaving points it back at the terminal
  (`host/mod.rs::enter`, `restore`; rustix's `dup2_stderr`, no `unsafe`).
- **Leaving**: raw mode, the alternate screen, the hidden cursor, the kitty flags, and stderr are
  undone on quit, on an error, and on a panic (a hook that restores, then the default one, whose
  message so reaches the terminal). SIGTERM,
  SIGHUP (a closed terminal, a dropped SSH), and SIGINT from outside are `CloseRequested`, so
  the run is saved; the exit code is 128 + the signal (the shared `interrupt.rs`, "The engine's
  host"), and a terminal that can no longer be read is a hangup's (129). A second SIGTERM or
  SIGINT ends the process at once, the terminal not restored, as a `kill -9` would. Ctrl+C in
  raw mode is a key.
- **Sound**: the window host's (`crates/ascmearc-audio/src/sound.rs`, "The desktop's
  output"), from `ascmearc-audio` and never `ascmearc-host`: `host::run` starts it with
  the client's maker and stream makers (none with `--no-audio`), and `host::run` puts its news
  into each frame's input and forwards each frame's sound, never hushed for focus. No device is
  silence and log lines, never a stop. **No sound over SSH, by design** (the owner,
  2026-12-15): a terminal carries no audio, so the game sounds on the machine it runs on.

## The engine's mixer

`crates/ascmearc-audio/src/`, the crate `ascmearc-audio`: for wasm32 the mixer alone (it brings
`libm` and nothing else, no platform and **no synthesiser**: the engine never knows a sound). It mixes the buffers of a sound set with the plays the seam carries
(`crates/ascmearc-engine/src/audio.rs`), and **opens no device and starts no thread**: the set-up thread and the
desktop's device are the next sections' ("The desktop's output"). The game gives the host its
maker, sends its set, and plays the interface's sounds (docs/dev/audio.md "In the game"). The design is `docs/design/audio.md` (§2 the threads, the seam, and the cache; §6 the mixer and its
channels) and `docs/design/music.md` §11.3 (what the mixer will need for music); this section is
what is built.

```
game's thread (the host)     set-up thread (audio/setup.rs)       audio thread (the callback)
  frontend::Audio ─▶ Feed ─── Command: levels, hush, speakers, plays, stop ─▶ Mixer::command
                             renders with the BufferMaker ─ Supply<B, S> ─▶ Mixer::supply
                             frees ◀──────────────────────── Garbage<B, S> ── Mixer::garbage, let_go
                             renders the missed ◀─────────── u32 ───────── Mixer::misses
                                                                           Mixer::process(&mut [f32])
```

- **The seam** (`crates/ascmearc-engine/src/audio.rs`, std-only as all of it). `Audio`: the levels every frame
  (`AudioParams`, with the **Speakers** setting, `Speakers`), the mixer's numbers when they
  change (`MixParams`: the mix file's, in seconds and linear gains; `spares` is the mix file's
  `[duck].spares`), the **sound set** once (`SoundSet { kind, bytes: Arc<[u8]> }`, bytes the
  engine does not read), the frame's `Play`s, and `stop`. **No sample crosses.** A `Play` names
  a buffer by its number in the set's order, and carries seconds, a linear gain, a pan, and a
  `width`. The `BufferMaker` trait (`load`, `begin`, `step` → `Step<Buffer>`) is what the game
  will give the host to render the set's buffers on its set-up thread; a `Buffer` is planar,
  one or two channels and a last plane for the LFE feed if it has one. `BUSES` is 7: the five
  categories of effects (`BUS_INTERFACE`, `BUS_WORLD`, `BUS_COMBAT`, `BUS_MAGIC`, `BUS_ALERTS`)
  and `BUS_MUSIC` and `BUS_AMBIENCE`, so that music adds no bus later. The mixer treats all
  seven alike.
- **The feed** (`feed.rs`, the host's thread) only forwards: the mixer's numbers when
  they come, the levels, the hush (`mute_unfocused` and the window's focus), and the speakers
  when they change, a stop, and the plays, as the plain values they are. It reads no sample,
  holds no buffer, frees nothing, and does not know the rate. What must arrive and finds the
  ring full is sent at the next frame, in order; a play is dropped (and those behind it), since
  a late sound is never played late. An output keeps one feed across its mixers: it keeps the
  last numbers that came (the client sends them only when they change), and `Feed::reopened`,
  when the output makes a new mixer, sends them again with the levels, the hush, and the
  speakers. The sound set is not the feed's: the host moves it to the set-up thread.
- **The mixer** (`mix.rs`), `Mixer<B, S>` over any buffer handle `B: Deref<Target = [f32]>`
  (the desktop's is `Arc<[f32]>`, whose other reference the set-up thread keeps; the web's
  worklet's is `&'static [f32]`, a place of its fixed memory, "The web's output") and any stream handle `S: Stream` (the
  desktop's, and the default, is `Box<dyn Stream>`, `callback::Streamed`). `Mixer::new(rate, channels)` refuses a rate
  outside `RATES` (8 000 to 768 000 Hz, every rate hardware offers) or no channels, and makes
  all the memory it will ever use; after that nothing in it allocates, frees, locks, or logs.
  It plays nothing until it has its numbers (`Command::Mix`): no number of the mix is written
  in code, only the ceilings (`VOICES_MAX` 64, `TABLE` 4096 buffers, a look-ahead of 10 ms,
  times of 10 s, `GAIN_MAX` 16). A finite time or gain past its ceiling is held at it (a time
  of the mix file that is not finite, or not above zero, is none); a command that makes no
  sense (a bus that does not exist, a number of a play or a level that is not finite, a buffer
  of a shape no rendering has) does nothing and is counted (`Counts`).
- **A play's path**: its buffer's planes through a 2×2 matrix of its gain, pan, and width
  onto its bus's left and right, and its feed times the gain and `√½` onto the bus's third
  channel (a stream's front onto the left and right, and its rears, if it has them, onto the
  bus's rear plane, each times its slot's gain); each bus `× its level × ducking` into the sum; the sum `× master × the focus fade ×
  the speakers' fade`, through the layout and the limiter, to the device. **Pan** is
  constant-power, `cos` and `sin` of `(pan + 1) π / 4` by libm, each side computed from its own
  end so that a pan and its mirror are the same numbers swapped: the ends are exactly 1 and 0,
  the middle `√½` in both ears. **A stereo buffer** is placed by the mid-and-side matrix of
  `docs/design/audio.md` §6.2 (`a = (1 + width) / 2`, `b = (1 − width) / 2`); a centred stereo
  buffer whose ears are the same samples comes out as the mono buffer of them, to the bit, at
  width 1 and at width 0.
- **The device's channels** (`layout.rs`, its table the home of the mapping). Inside
  there are five channels (`INNER`): left, right, the feed, and the **rear plane**, a left and
  a right that only a stream with rears writes (music's hall, #2452; docs/dev/music.md "The
  hall"). A `Layout` is a `Kind` (mono, stereo, 2.1, quad, 5.0, 5.1, 7.0, 7.1: the owner's
  table, `docs/design/audio.md` §6.7) and the slots of its ears, its subwoofer, and its pairs
  of surrounds. It folds the five into what the device plays (the feed added to the ears where
  the kind has no subwoofer; the rear plane into the surrounds, both pairs × √½ on 7.x, or,
  where there are none, into the ear of its side × √½, ITU-R BS.775's −3 dB; the mean of the
  ears for mono) and writes those into the device's slots, **exact zeros in every slot it does
  not name** (a centre, the heights). A rear sample of exactly zero adds nothing to an ear, so
  with nothing on the rear plane every layout's ears are the bits they were with three
  channels. The device's own layout is what its system says its channels are (`Speaker`, the
  surrounds' sides as the system labels them, `Layout::from_positions`: the slots where the
  system puts the speakers, the n-th left surround paired with the n-th right; heights silent;
  no positions, or a layout the table does not know, is plain stereo on the first two), else the count's guess in the
  standard order (`Layout::guess`: 1 mono, 2 stereo, 3 2.1, 4 quad, 5 5.0, 6 5.1, 8 7.1, any
  other count plain stereo); `Mixer::for_device` takes it. The Speakers setting overrides it
  with a kind in the standard order, and a setting that needs more channels than the device
  has falls back to the device's own. A new layout is taken between a fade out and a fade in
  of `smooth` each, once the limiter holds nothing but silence, so nothing of the old layout
  comes out in the new one's channels and nothing clicks. A device whose count changes is a
  new mixer ("The desktop's output").
- **Time is the frame count** (`Mixer::clock`). Every level is a `Ramp` (`crates/ascmearc-audio/src/ramp.rs`: a
  straight line, a closed formula of the frames left, so it lands exactly and stays), every
  duck a formula of the frame's number, and the limiter is stepped once a frame; nothing reads
  a block's length. So **a mix is the same bits in any cut into blocks**, and since every time
  of the mix file and of a play becomes frames at the device's rate, the same seconds at every
  rate. The arithmetic is plain IEEE in a fixed order and the only transcendental calls are
  libm's `cos` and `sin` (`crates/ascmearc-audio/src/maths_tests.rs` reads the crate's sources and refuses any
  other, and the platform's float maths), so a mix is the same bits on every platform: a test
  holds two mixes' hashes, the same natively and as wasm32.
- **The pool** (`pool.rs`). `decide` is the rule of §6.1 as a pure function of plain
  numbers: a newcomer finds room unless its group sounds `instances` times or the pool is at
  its limit; then the lowest priority among the group's (or all) gives way, then the quietest,
  then the oldest; a newcomer under every candidate is dropped. The voice that gives way fades
  over `steal_fade` and is never cut; while it fades it holds a place (the pool has twice its
  ceiling of them) and is not counted. One told to go before its delay ran out never sounds.
- **Ducking** (`duck.rs`): from the frame a play with a `duck` under 1 starts, the
  buses other than its own and those `spares` names go down to it over `duck_attack` and back
  over `duck_release`. A bus is held at the lowest of the running ducks (at most 8; one more is
  not begun, and its play still sounds), each a line down and a line up, so overlapping ducks
  never click.
- **The limiter** (`limiter.rs`, its definition at the top of the file): look-ahead, on
  the layout's channels (the feed folded in where it has no channel), every channel by one
  gain, so a peak in the feed alone lowers both ears. The gain a frame needs, the least of
  those over the look-ahead, a release of the full scale over `limiter_release`, and the mean
  over the look-ahead, which makes the attack a straight line that arrives exactly as the peak
  goes out. Its gains are whole parts of 2³⁰ and its sum exact, so nothing drifts: no sample
  leaves over the ceiling whatever comes in (a NaN is silence), and a signal within the
  ceiling leaves bit for bit, `limiter_lookahead` later (`Mixer::latency`). New limiter
  numbers (a mix file loaded again) start it from silence: a look-ahead's worth of sound is
  not played.
- **The buffer table**: `TABLE` places, a buffer's number its place. `Supply::Buffer` fills
  an empty place; `Supply::Forget` marks a held one forgotten, after which it starts no play
  and leaves once no voice reads it. **Nothing leaves without its name, and nothing is dropped
  in the callback**: `Mixer::garbage` hands each item ready to leave to the output's sink
  (`Garbage::Refused` for a buffer it did not take, `Garbage::Buffer` for a forgotten one),
  and an item the sink gives back (its ring is full) stays, unplayable, and is offered again
  first; the work is the items, not the table. `Mixer::let_go` hands back everything it holds,
  one item a call, for the callback state's `Drop` when a device closes. A play of a buffer
  the table does not hold plays nothing and is counted; its number is reported once
  (`Mixer::misses`: a bit per place, cleared when a buffer comes, and when the output's ring
  refuses the report).

- **The stream slots** (`slots.rs`; `docs/design/music.md` §11.3): music now, ambience
  later. The seam's `Stream` (`render` frames and say whether more is to come, `set` a
  control, `mark` where it has got to, and `rears`, whether its frames are four samples, the
  front's two and a rear pair's, rather than two; for its whole life), `Mark`, `StreamMaker`, and the frame's
  `Audio::streams` (`StreamCommand`: `Load`, `Play`, `Gain`, `Set`, `Stop`, `Forget`, plain data,
  so `Frame` keeps its derives) are `crates/ascmearc-engine/src/audio.rs`'s; the desktop's set-up thread acts on
  the commands ("The desktop's output", the streams). The mixer has `STREAMS` (8) slots of **two places**
  each, taken through the supply door in each slot's order: `Supply::Start { slot, serial,
  stream, bus, gain, fade }`, `Gain`, `Set`, `Stop`. A place is a stream, its serial, its bus,
  its own gain (a `Ramp`, so a fade of seconds is straight and per sample), and its state; the
  bus's level is the settings', on top. A start fades in over its `fade`, and the slot's
  current stream fades out over the same `fade` in the other place. **A third start** for a
  slot whose places are both taken sends the older over `steal_fade` at once and is given back
  by `Mixer::supply`: the output keeps it and offers it first at each block, before anything
  behind it, until a place is free. A stream whose `render` says it has ended is not asked
  again. Each stream leaves through the garbage door as `Garbage::Stream { slot, serial, left,
  stream }`, `left` being `Left::Leaving` (faded out after a replace or a stop), `Ended`,
  `Current` (sounding when `let_go` took it), or `Refused` (a slot or bus it has not, a gain or
  fade that is no number or is negative; kept with the refused buffers, so `can_supply` covers it). Streams are
  rendered a mixer's piece at a time into a scratch made with the slots (four samples a frame
  at most), onto their bus's left and right and, with rears, its rear plane (a stream has no
  feed); a start before the mixer's numbers is kept and
  sounds once they come (they may come in the same block). Tests: `stream_tests.rs`, the
  no-allocation test's stream script, and `crates/ascmearc-worklet/src/mixed_tests.rs`, which
  ties the mixer with a piece's stream to `render` (design §15.4's mixed reference).

**What an output must do** (the desktop's does it, "The desktop's output"; the web's worklet
does it with no rings, "The web's output"): own a `Mixer` in its callback and one `Feed` on the host's thread for the output's
whole life, calling `Feed::reopened` whenever it makes a new mixer; between blocks take
supplies from the set-up thread's ring only while `Mixer::can_supply`, offering first the one
`supply` last gave back and stopping at any it gives back, then every command from the host's
ring (so a play whose buffer came in the same block finds it); call `process`; then `garbage`
and `misses` into their rings to the set-up thread, the garbage ring sized from the constants,
`TABLE + REFUSALS + 2 × STREAMS + 1` (all the mixer can hold, and the start the output keeps),
not from a number of its own; and in the callback state's `Drop`, the kept start and then
`let_go` until `None`, onto the garbage ring (a stream that did not fit would be forgotten,
never freed there).

## The desktop's output

The set-up thread, the callback's state, and the host's handle, `ascmearc-audio`'s off the
web (`rtrb` for the rings; plain Rust over any `audio::system::System`, so the tests run it on
a fake device), and cpal's devices (cpal, and on macOS `objc2-core-audio`; on Linux it needs
ALSA's headers, `libasound2-dev`). Every native build of `ascmearc-audio` has them (the game,
the terminal, xtask, and the worklet's tests), so every Linux job that builds the workspace
installs the headers: CI's `Linux (fmt, clippy, test)`, `Linux (wiki, smoke,
golden)`, and the release configuration, and the release workflow's Linux build. The design is `docs/design/audio.md` §2.3, §2.6, and §6.5;
this is what is built. **Nothing audio runs on the game's thread**: it forwards, and that is
all.

- **The host's handle** (`output.rs`, `Output`): `Output::start(system, maker,
  streams)` starts the set-up thread, `audio-setup`, with the game's `BufferMaker` and its
  stream makers (`(kind, Box<dyn StreamMaker>)`). Each frame `Output::frame(&audio, focused)`
  sends the mixer's numbers, the sound set, and the frame's stream commands to the set-up
  thread's channel (unbounded: a send never blocks) and the rest to the open mixer's command
  ring through the `Feed` (with no device, the feed keeps the numbers and the plays are
  dropped). `Output::news` reads the set-up thread's news with `try_recv`: `News::Opened`
  (the rate, and the new mixer's command ring: the feed is `reopened`) becomes
  `InputEvent::AudioOpened { rate }`, `News::Closed` `InputEvent::AudioClosed` (each also a
  line for the host's log: "audio device open: 48000 Hz, 2 channel(s)", "audio device
  closed"), `News::Stopped` `InputEvent::AudioStopped` ("A panic" below), and a log line goes to the host's log. `Output::stop` (and its `Drop`) sends `Stop` and waits for the
  thread one wake at the most; one that has not answered (a system call that hangs) is left
  behind.
- **The window host** (`ascmearc-audio`'s `sound.rs`, shared with the terminal host):
  `host::App::sound` (default `None`) is asked once for a maker, and then
  `host::App::streams` (default none) for the stream makers; given a maker, the host starts an
  `Output` on `audio::device::Cpal`. Each tick the news go into the next frame's input
  (`Pump::event`), `Frame::audio` is forwarded with whether the window has the keyboard (the
  hush of `mute_unfocused`), and the teardown stops it. The headless host ignores
  `Frame::audio`; the web host forwards it to the page's sound ("The web's output") but for its stream
  commands: it asks no `App::streams`, and `Audio::streams` is dropped there (music on the web
  is M6, `docs/design/music.md`). The game gives a maker, and the music's stream maker
  (`audio/makers.rs`'s `MusicMaker`, kind `MUSIC`), unless `--no-audio` (docs/dev/audio.md "In
  the game", docs/dev/music.md "The title's music").
- **The set-up thread** (`crates/ascmearc-audio/src/setup.rs`, `Setup::run`). It opens nothing until the first
  `MixParams`, whose `wake` (the mix file's `[setup].wake`, held within `WAKE`, 0.01 to 1 s),
  `cache_mb` (the limits', at most `CACHE_MB_MAX`), and `resume_fade` (the mix file's
  `[music].resume_fade`) it reads; the mixer reads none of them. Then
  it sleeps on its channel until a message or the wake, and at each wake empties the current
  mixer's garbage and misses rings and the closed mixers' garbage rings, and asks the system for
  its default output. While it has work it takes its messages between two `BufferMaker::step`s
  (`try_recv`), so a message waits a step at the most. `Made` counts the maker's calls.
- **The cache** is a table of `TABLE` slots by buffer number: the rendering at the held rate
  (`Arc<[f32]>`, the set-up thread's reference) and whether a buffer under the number is in the
  mixer (`out`). The set is rendered in its order until the cap (`cache_mb` megabytes at
  48 000 Hz, scaled with the rate, every plane counted) is passed: the rendering that does not
  fit is dropped and the in-order pass ends. A buffer a play missed (the misses ring) is
  rendered first, forgetting from the end of the order to make room. A rendering larger than
  the whole cap is never kept, forgets nothing, and is not tried again for the set (one line
  for the log); the in-order pass goes on past it. A forget of a buffer the
  mixer holds goes on the supply ring as `Supply::Forget` and the reference waits as
  `returning` until the garbage ring brings the mixer's back; **a buffer is handed over under a
  number only when the one before it has come back**, and the set-up thread's reference is
  always the last, so nothing is freed on the audio thread. A rendering the mixer refuses is
  not offered again for that set. A new sound set (compared by its bytes) forgets everything.
- **Opening** (`Setup::open`): `System::config` gives the default output's name and
  configuration; the mixer is `Mixer::for_device` with the configuration's layout
  (`Config::layout`: the system's positions, else the count); four rings are made (commands
  `COMMANDS`, supplies two a table place, garbage `TABLE + REFUSALS + 2 × STREAMS + 1`, misses `MISSES`) with
  the `Callback` (`crates/ascmearc-audio/src/callback.rs`) on the audio thread's ends; `System::open` starts the
  stream with an error hook that sends `ToSetup::Error(generation)`. **At the same rate the
  cache is kept** and every held buffer is handed to the new mixer in the set's order,
  rendering nothing; at another rate the held renderings are dropped (the closed mixers'
  references are kept with their rings) and the set is rendered again. No device, or none at a
  rate the mixer takes, is `no sound: ...` in the log once, and the next wake tries again.
- **Closing** (`Setup::close`): the stream is dropped (the system drops the `Callback`, whose
  `Drop` lets the mixer go of everything onto the garbage ring), and its garbage ring, its
  supply ring, and a reference to every buffer the mixer held are kept as a `Closing` until
  the audio side's end of the garbage ring is gone and empty; then they are dropped, here. At
  the thread's end a `Closing` whose audio side has not let go is leaked, never freed there.
- **A panic** ends the sound for the run, and the game goes on (#3242). The mixer's is caught
  in `Callback::fill` (and `fill_with`): that block and every one after are silence, the mixer
  is asked nothing more, the callback's `Drop` hands nothing back, and `Callback::lost` is set;
  the set-up thread sees it at its next wake, closes the device, logs an error line, and ends
  with `News::Stopped`. The set-up thread's own is caught around `Setup::run` (`Output::start`),
  which sends an error line and `News::Stopped`. Those lines and "the sound has stopped" reach
  the host as `Line::Error` and the log at the error level (#3251), just after the panic hook's
  own error line with the panic's message. Caught in the callback, a mixer's panic no longer
  aborts the process on macOS (CoreAudio's callback is a C frame that a panic must not cross).
  Nothing restarts: a panic that came once would come again, and the maker and the stream
  makers went with the thread. The client tells the player once on the message line, in the
  first frame with a run (`ui/sound.toml`'s `stopped`; `Sound::tell_stopped`). The panic hook
  still writes a report for each, and tells the player a problem was reported
  (`docs/dev/releases.md`). The tests: the callback's in
  `tests/audio_output.rs` (a stream that panics), the set-up thread's there (a maker that
  panics), the mixer's to `AudioStopped` in `tests/audio_streams.rs`, and the client's in
  `client/sound_tests.rs`.
- **The streams** (`crates/ascmearc-audio/src/streaming.rs`, `Streaming`; `docs/design/music.md` §11.2, §11.6).
  `Load` gives a piece's bytes to the maker of its `kind`, `Forget` lets it go. A piece is
  built for the open rate a `StreamMaker::build` step at a time, one piece to its end, before
  any step of a buffer: first the piece a slot waits for, then every other loaded one. **Each
  slot's order is kept**: a command waits only behind an earlier one for its slot (a `Play`
  whose piece is not built, a slot to resume); a `Stop` takes what waits for its slot with it
  and is passed on. A `Play` becomes `Supply::Start` with the next serial (the box from
  `StreamMaker::play`, from the piece's start or from the `Play`'s own `at`, a `Mark` in the
  maker's terms: a performance joined in the middle, docs/dev/music.md "A piece placed in the
  world", which is also where a stream that never reached a closed device resumes); `Gain`,
  `Set`, and `Stop` go as they are; every supply goes onto the
  supply ring before the buffers. Commands with a slot past `STREAMS`, a bus past `BUSES`, or
  a number that is not finite, or a negative gain or time, do nothing. **The shadow** of each
  slot (the piece, its current serial, bus, last gain, controls up to 64, whether it plays) is
  updated when a supply is made. A stream back from the garbage ring is read for its name and
  dropped here: `Ended` or `Refused` with the current serial silences the shadow, `Current`
  (its device closed) gives the shadow its `Mark`. **Streams out and not back** are capped at
  `streaming::OUT` (`REFUSALS + 2 × STREAMS + 1`), so the garbage ring always takes all the
  audio side hands back; a start past it waits. **A device that closes**: the supplies not
  yet on its ring are dropped, and each slot that plays is to resume; once a device is open
  and the closed ones' garbage is all back, each is started again (`play(piece,
  Some(mark))`, or from the start if its stream never reached the mixer) with its bus, gain,
  and controls and a fade in of the mix file's `[music].resume_fade` (0.25 s, in
  `MixParams`, given to `Streaming::mix`), its piece built first at a new rate, before any
  buffer. At the same rate the makers keep their builds: nothing is built again. **A `Play`
  for a slot still to resume** takes the resume's place: the old piece is not started again,
  nor built first for it (#2398's review). At the thread's end, the supply and garbage rings of a
  `Closing` whose audio side has not let go are leaked with its references, so a start on the
  one, or a stream the mixer hands to the other when it lets go, is never freed by that side. Tests: `crates/ascmearc-audio/src/streaming_tests.rs` (one thread) and
  `tests/audio_streams.rs` (the fake device of `tests/support/audio_fake.rs`, shared with
  `tests/audio_output.rs`).
- **Rendered ahead** (`crates/ascmearc-audio/src/ahead.rs`, #2451; below).
- **Noticing a change**: the error hook (a generation's error closes and reopens at once),
  and at each wake `System::default_output`: a different name, or a default configuration of
  another rate or channel count, reopens.
- **cpal** (`crates/ascmearc-audio/src/device/mod.rs`, `Cpal`): the default host's default output at its default
  configuration; a rate outside 8 000 to 768 000 Hz opens the nearest listed one inside
  (`system::nearest`). The block is `system::block_frames` (about 5 ms, a power of two) where
  the backend reports a range, else the backend's own (also after a stream with the chosen
  block failed to build). Samples of another format than `f32` are converted from a scratch
  (`Callback::fill_with`). The error hook fires for every error but an underrun and a refused
  real-time priority. On ALSA `default_output` compares the name alone while a stream is open:
  asking for a configuration opens the device.
- **Where the speakers are** (`crates/ascmearc-audio/src/device/positions.rs`): on macOS CoreAudio's preferred
  channel layout of the default output device, read by two property calls (the engine's
  second `unsafe`, beside `crates/ascmearc-host/src/dock.rs`) into words that safe code reads (`positions::parse`:
  channel descriptions, a bitmap, or the mono and stereo tags; another named tag says
  nothing). WASAPI's channel mask and ALSA's channel maps are not read yet: there the count
  guesses.

### Rendered ahead

The music is rendered ahead of the audio clock (#2451, the owner's design of 2026-12-02), so the
audio thread only reads it. With the mix file's `[music.ahead].lead` above 0 (`MixParams::ahead`,
`RenderAhead`; 300 ms, raised from 75 ms when a busy Mac left the ring dry for up to 140 ms at a time, #2468), `Streaming::stream` wraps every stream a maker gives in a
`Reader` (`Ahead::wrap`), and a thread of the set-up thread's, **`audio-ahead`**, renders the
stream into a lock-free ring (`rtrb`, as the other rings). A lead of 0 renders on the audio
thread as before; the web always does (its worklet has no threads).

```
set-up thread                 audio-ahead (+ the maker's band)          audio thread
  maker.play ─▶ Ahead::wrap ─ the stream ─▶ renders 5 ms batches ─ ring ─▶ Reader::render
             ◀── primed ────┘               marks, end ◀─────────────────── controls ring ◀─ set
  Reader dropped (garbage) ─▶ ring abandoned: the stream dropped here
```

- **The audio thread only reads**: `Reader::render` copies frames out of the ring; it never
  waits, locks, allocates, or frees. Everything the mixer does to a stream is unchanged and on
  the audio thread, over what comes out of the ring: the slot's gain and fades, a stop, the bus
  and master levels, so they are heard at once.
- **Filled `lead` deep** (at least the mixer's piece and a batch, at most 0.5 s), a batch (5 ms
  of frames) at a time, the stream least ahead first; the thread naps until the first wants a
  batch again (1 to 5 ms), and with no stream at all sleeps till one comes. **A start is primed**: `wrap` waits until the ring holds the lead
  (at most a second), so a stream is handed to the mixer with its lead already made.
- **A `Play` is a new stream** with a ring of its own; the one it replaces fades out of what it
  had rendered. A ring goes with its reader, which leaves by the garbage ring and is dropped on
  the set-up thread; the render thread then sees the ring abandoned and drops the stream. So
  nothing of a stream is ever discarded half-heard, re-rendered, or freed on the audio thread.
- **A stream with rears** (`Stream::rears`: music's hall, #2452) is carried as it renders,
  four samples a frame, in a ring twice a stereo one's; the `Reader` says it has rears too.
  The hall is the stream's own, rendered with its notes on the render thread, so it is ahead
  with them and costs the audio thread nothing; the mixer only places the rear plane
  (docs/dev/music.md "The hall").
- **A control** (`Stream::set`: music's mono) goes into a small ring (64) to the render thread
  and is the stream's from its next batch, a lead after it was set. The controls a `Play` or a
  resume comes with are given to the stream before it is wrapped, so they hold from its first
  frame.
- **A dry ring** (the render thread starved of a core): the reader plays that block silent and
  takes nothing, so the music goes on from where it was; the blocks and their frames are
  counted (`Ahead::dry`), and the set-up thread logs the totals ("music rendered ahead ran
  dry: ...") at most once a second.
- **The end**: once the stream says it has no more, the render thread records the frames it
  had made, and the reader says so too once it has read them.
- **The mark** is the audio's, not the render's: each batch's mark is kept while it is in the
  ring, and `Reader::mark` is the one of the batch the last frame heard was in, so a resume
  after a device change begins at most a batch (5 ms) earlier than it was heard.
- **Threads for the voices**: the makers are told how many a stream may use
  (`StreamMaker::threads`: the cores less `spare_cores` (2), at most `most_threads` (8), at least
  1; 1 with no lead, so a stream on the audio thread never waits for one); the music's maker
  renders each stream's voices on as many of them as its piece costs budgets, on a band when
  that is more than one (docs/dev/music.md "Rendered ahead").
- **Their priority** (#2468, `crates/ascmearc-audio/src/priority.rs`): the render thread and the band's helpers
  (`StreamMaker::threads`' `start`, `Band::with_start`) call `priority::raise` first, which on
  macOS puts them in the user-interactive QoS class: a thread left at the default class runs
  late and on the efficiency cores when the machine is busy, and later still when the app is
  not the active one (its window lost the focus; App Nap's timer coalescing), and the ring ran
  dry. Elsewhere it does nothing. `cargo xtask music --bench-ahead --lead MS --qos CLASS`
  counts the dry blocks at a lead and class (docs/dev/cli.md).
- `Ahead`'s drop ends the render thread and waits for it. A render thread that cannot be
  started, or is gone, leaves the streams on the audio thread, with a line: the makers are told
  1 thread first and the stream is made (again) for it, so the audio thread never holds one
  made for a band (until the mixer's numbers come again and a render thread is tried anew).

Tests: `crates/ascmearc-audio/src/ahead_tests.rs` (a reader plays its stream to the bit in any cut into blocks and
at three leads, primed; a dry ring is silence, counted exactly, and nothing is skipped, the
render held by the stream's gate, not the clock; the end;
a control a lead later, on a batch; the mark of the batch heard; a stream whose reader is gone
is dropped on the render thread, which ends with its handle; the render thread is raised before
it renders); `crates/ascmearc-audio/src/priority.rs` (the class set and read back on macOS, nothing elsewhere);
`crates/ascmearc-audio/src/streaming_tests.rs` (the
makers told their threads, only when rendering ahead, on each change); `tests/audio_streams.rs`
(on the fake device, through the real set-up thread and callback under `assert_no_alloc`: a
piece rendered ahead mixes the very samples the audio thread would have, its render stalled
once between a batch rendered and the batch in the ring (#2515), and a device change
resumes it from the batch heard, behind the render; every stream dropped on the set-up or the
render thread); `tests/audio_no_alloc.rs` (the callback with readers starting, running dry,
ending, given a control, and stopped allocates and frees nothing; the streams' gate, not the
clock, holds the render thread back until a ring has run dry).

**What it saves the audio thread**: docs/dev/music.md "Rendered ahead" has the measurement
(`cargo xtask music --bench-ahead`).

**What each backend does when the device changes** (§6.5 asks it written down; from cpal
0.18's own documentation and changelog, and on macOS by the run below):

| Backend | The open device lost or reconfigured | The system's default output changed |
|---|---|---|
| CoreAudio (macOS) | a rate change is `StreamInvalidated`, a lost device `DeviceNotAvailable`: the hook | a stream on the default device follows it and reports `DeviceChanged`: the hook (the new device's rate or channels may differ); the wake sees it too |
| WASAPI (Windows) | `DeviceNotAvailable`: the hook | not reported (cpal 0.18.2): seen at the wake |
| ALSA (PipeWire, PulseAudio) | `DeviceNotAvailable`: the hook | the sound server moves the `default` PCM itself; the wake compares the name |

On macOS (2026-12-02) the built-in speakers open at 48 000 Hz, two channels, and CoreAudio
gives their two channels no positions (plain stereo, as the count would). Hearing a tone,
headphones in and out, a changed rate, a device of other channels, and the latency by loopback
are the owner's to try by hand: no sound may be made on the machine at night.

## The web's output

The page's sound: the desktop's output moved into the browser (docs/design/audio.md §6.6). A
dedicated **worker** is the set-up thread and an **`AudioWorklet`** is the audio thread, running
**the same mixer**, compiled to wasm; no sample is made, mixed, or read on the page's thread,
and no node graph places or folds anything.

```
page's thread (the host)          worker (audio.wasm, 1)            AudioWorklet (audio.wasm, 2)
  Feed ─ wire words ─────────────────────────── the node's port ───▶ Mixer::command
  the sound set's bytes ────────▶ Worker: renders in steps
                                   pieces of 64 KiB, transferred ─▶ Region: a place, adopt
  a piece's packed bytes ───────▶ Builds: times it in steps
  stream commands as words ─────▶  its timed score, 64 KiB pieces ▶ Tunes: kept, checked
                                   then the commands behind it ───▶ a Play made a stream (handler)
                                  ◀─ heard: freed, refused, no room, missed, silent (news)
                                                                     process(): 128 frames, planar
```

- **The module** is `crates/ascmearc-worklet`: the engine's mixer (`ascmearc-audio`, which for
  wasm32 is the mixer alone) and the synthesiser as one `cdylib`, `audio.wasm`, not run through wasm-bindgen. It
  exports plain C functions (`layout`, `allocations`, `worker_*`, `worklet_*`, in `src/lib.rs`)
  and **imports only its memory** (`build.rs`: `--import-memory` with a first size of `BASE_PAGES`, 32 pages),
  which `cargo xtask web` checks in the built file (`xtask/src/wasm_check.rs::only_memory`,
  with the scripts' `BASE_PAGES`). It holds `ascmearc-music` too (not the score's parser: a
  piece crosses packed). Its global allocator is the system's counted (`src/counting.rs`): the
  `allocations` export, and the worker's measure of a stream. Its size is below.
- **Its scripts** (`crates/ascmearc-worklet/js/`, copied beside the page by `cargo xtask web`):
  `audio.js`, the page's side; `audio-worker.js`; `audio-processor.js`, the worklet's processor.
- **The host's side** (`crates/ascmearc-host/src/web_sound.rs`, built for every wasm32 host): `audio.js` imported by wasm-bindgen as a raw module (`./audio.js`). A
  client that makes sound (`App::sound` gives a maker; on a page it is only a yes) has its
  frame's sound forwarded: the commands through the desktop's `Feed`, written as words
  (`crates/ascmearc-audio/src/wire.rs`, a tag and its fields, a number by its bits; read back in the worklet, a
  command cut short or a tag unknown ends the batch), and the sound set's bytes once. The
  context is made with the first `MixParams` (their `cache_mb` sizes the worklet's region and
  `music_kib` its music's room), so a client whose sound is off makes none. **The streams**: the
  host keeps the kinds of the client's stream makers (`App::streams`; the makers themselves are
  not used on a page) and, once the context runs, forwards each `Load` of one of those kinds
  with its bytes and the other stream commands as words (`wire::write_stream`), in the frame's
  order; before that they are dropped (the client sends none before `AudioOpened`). Until the context runs the feed is refused: the numbers
  and the levels wait and plays are dropped. `AudioOpened` (the context's rate) is sent once it
  runs with its mixer. There is no `AudioClosed` and no reopening: a context keeps its rate for
  its life and the browser follows a new device under it.
- **The page's side** (`audio.js`): `start(canvas, cacheMb, musicKib)` makes a plain
  `AudioContext` (the browser's rate), and `connect` the rest on any `BaseAudioContext` (the tests' offline ones
  too): the module compiled with `WebAssembly.compileStreaming`, the processor's script added,
  the destination set to its `maxChannelCount` with `channelCountMode = "explicit"` and
  `channelInterpretation = "discrete"`, the worker started with the module (it answers the
  worklet's pages, `layout`), and the node made with one output of that count and the module in
  its `processorOptions` (where a browser will not clone a `Module` to the worklet, the file's
  bytes, compiled there). A `MessageChannel` gives the worker and the worklet a port each; where
  a port cannot be handed to the worklet's scope, the page relays the worker's messages and the
  worklet's news, each buffer transferred both times, in order. `sync` (either road: the node's
  port, or the worker's, answered once the worker has sent all its work) is answered by the
  worklet with the frames it has rendered and its module's `allocations()`: the tests wait on it.
  `load` and `streams` post a piece's bytes and stream words to the worker.
- **Autoplay.** The context starts suspended. `resume()` is called inside a gesture's own
  handler, from capturing listeners on the canvas for `keydown`, `pointerdown`, `pointerup`,
  and `touchend`, which stay until the context is `running` and come back when it is
  `suspended` or `interrupted` while the page is shown. A hidden page suspends the context (the
  web's "mute when unfocused": the hush is never sent) and a shown one resumes it. The context's
  state is on `document.documentElement.dataset.audio`, for the smoke test.
- **The worker** (`src/worker.rs`, `Worker`) renders with `ascmearc_sfx::set::Maker`, the
  code the desktop's set-up thread runs through the game's maker, in runs of steps of at most
  4 ms between which it takes its messages, and keeps nothing: each buffer is copied out in
  pieces of 64 KiB, transferred, and dropped. Its cache follows the desktop's rules ("The
  desktop's output") over numbers and sizes only: the set's order until the cap
  (`ascmearc_audio::cache_bytes`, the same formula), a missed buffer first, forgetting from the end of the
  order to make room, a buffer sent under a number only once the one before it has come back,
  and what the worklet holds counted until it says it let it go. A new set forgets everything.
  The region's places are first fit, so the bytes counted free may lie in stretches each too
  short: when the worklet has no place for a missed buffer ("no room"), the worker forgets the
  next buffer from the end of the order and renders and sends the missed one again once that one
  is freed, until it is placed or nothing is left to forget.
- **The worker's music** (`src/builds.rs`, `Builds`; docs/design/music.md §11.4) comes before
  the buffers: the desktop's set-up thread's part for streams (`crates/ascmearc-audio/src/streaming.rs`) without the
  shadow, since a page has no reopening. A `Load` of kind 1 (the client's `MUSIC`) is a request (`ascmearc_music::requested`: the Music quality, then the
  packed piece; docs/dev/music.md "Section players"), and keeps both; each piece is timed at that quality for the context's rate in `ascmearc_music::TimedBuilder`'s steps
  (the piece a slot's `Play` waits for first), what a stream of it takes is measured by making
  one with the counted allocator, and its timed score is sent in pieces of 64 KiB and dropped.
  **A stream past a third of `STREAM_ROOM`** has its piece built again a tier lower, down to
  Low, which every shipped piece fits at every rate: a page plays the highest tier that fits
  whatever Music quality was asked (a line says so), never silence for want of room (the
  owner, 2026-12-02).
  The stream commands keep each slot's order: a `Play` waits for its piece to be sent, and a
  `Gain` or `Set` behind it waits too; a `Stop` takes what waits for its slot with it and goes
  at once; a `Play` of a piece not loaded (or not built) is dropped with a line. They go on the
  road the buffers go by, behind the piece, so the worklet never hears of a piece before it has
  it (the design's reason for the hop: one road, one order).
- **The worklet** (`src/worklet.rs`, `Worklet`; its script `audio-processor.js`) is made in
  the processor's constructor: the memory made there with the module's first size and a maximum
  of `layout`'s pages (the region, `cache_bytes` at the context's rate, the music's room, and
  `SPARE_BYTES`, which a test holds over what the worklet makes at four rates and channel
  counts), `worklet_init` (which makes the music's room in the allocator and gives it back, so
  the music's later allocations come from it), then the memory grown to its maximum, so that
  nothing can grow it again: an allocation the allocator cannot serve is a trap, not a pause.
  The mixer is `Mixer<&'static [f32], Tune>`: a buffer's handle is a slice of a **place** in the `Region` (`src/region.rs`: first fit, a place
  written only while pending, read only once adopted, freed when the mixer hands it back; the
  region's two raw views are the crate's only `unsafe` but its exports). Between two quanta the
  script hands it what came, in order (a place, the pieces, the adoption; a forget; the
  commands); `process()` mixes 128 frames, writes them planar for the script to copy into the
  output's channels, and frees the places the mixer let go of. It makes no object and returns a
  constant; only a quantum with news for the worker posts a message. Nothing it calls after
  `worklet_init` allocates (`the_worklet_allocates_nothing_after_it_is_made`) but the music's
  handlers below, and nothing in `process()`.
- **The worklet's music** (`src/tunes.rs`, `Tunes`): a piece's timed score arrives as a buffer
  does (begun with its length and a stream's measured need, its bytes, then checked whole by
  `TimedScore::new` and kept as an `Arc<[u8]>`, in place of one under its number). A `Play` is made
  into a stream **in the message handler**: an idle stream of the same piece is started again
  in place (`MusicStream::reset`, or `reset_at` for a `Play` with a mark: no allocation, a scan
  of the notes of the part the mark is in), else a new one is made (its player allocated
  there); it then joins `Gain`, `Set`, and `Stop` as the mixer's supplies, in order, offered
  before each quantum, and one the mixer gives back (a start whose slot's two places are taken)
  waits and is offered first. A stream the mixer hands back in `process()` is put among the
  idle ones (a push within room made for `TUNES`), never dropped there; idle streams are dropped
  in a handler when their room is wanted. **The room is counted, not tried**: every piece's
  bytes and every stream's need are counted against `tunes::room` (`music_kib` and
  `STREAM_ROOM`, 24 MiB: three streams of a piece's exact peak, every section player and the death music's harps' delay lines counted), and a piece or a stream past it is refused:
  the worker hears `silent` and logs a line, and nothing traps. A piece forgotten (or built
  again) while it sounds is freed when its last stream is. The design's stricter form (every
  slot's two places with their pools made at start, and a new piece started in place) needs a
  player that can take another piece's patches without allocating, which the synthesiser does
  not have; making a stream in the handler, between two quanta, is the step short of it.
- **The channels** are §6.7's, written by the mixer in wasm: the layout is the destination's
  count's guess (`Layout::guess`, as on the desktop: 1 mono, 2 stereo, 3 2.1, 4 quad, 5 5.0, 6
  5.1, 8 7.1, any other count plain stereo on the first two), the Speakers setting overrides it
  through the same command, and every other channel is exact zeros; a piece with a hall puts
  its rears in the surrounds or folds them into the ears, as on the desktop (the worklet's
  `Tune` says it has rears, and the mixer is the same code).
- **No worklet, no sound**: a browser without `AudioWorklet` (or a module that cannot be made,
  or a mixer that fails) logs one `no sound: ...` line at `info` and the game is silent.

**Tests.** `crates/ascmearc-worklet/src/music_tests.rs`, natively, over the shipped pieces
packed as the game packs them: the worker's build and the worklet's stream mix the desktop
mixer's samples to the bit (the fixture past its loop's turn at 48 kHz, at 44.1 kHz on six
channels, and the *Vorspiel* at 96 kHz); a `Play` waits for its piece and a `Stop` takes what
waits; no allocation in `process()` while streams start, are replaced, wait for a place, ramp,
stop, and come back; a piece played again is started in place with no allocation, and a
forgotten one is kept while its stream sounds; idle streams are dropped for room; no room is
silence and a line; the shipped pieces' streams fit a third of `STREAM_ROOM` at 8 to 768 kHz at the Music quality's Auto, and up to 96 kHz at Max; every quality asked for (Auto, each tier, Max) plays, never silent, for the *Vorspiel*, the death music, and the tavern set at 44.1, 48, 96, and 192 kHz, and Max at 768 kHz comes down a tier and plays (`every_quality_asked_for_plays_on_the_web`).
`crates/ascmearc-worklet/src/tests.rs`, natively: the web's path (the worker's
renderings copied in pieces into the worklet's region, adopted, the commands as words, quanta of
128 frames, planar) mixes the desktop's samples to the bit at 44.1, 48, and 96 kHz on two and
six channels; six channels carry the ears and the feed and exact zeros elsewhere; a forgotten
buffer's place is freed and the worker hears it; a miss is reported once; no place is "no
room"; the region's places; the cache's cap and a miss making room from the end, also when the
free bytes lie in stretches each too short; the memory's
pages; no allocation after the worklet is made. `crates/ascmearc-audio/src/wire_tests.rs`: every command reads back
as written, a number by its bits, a command cut short is not done. In the browser, `cargo xtask
web-smoke` ("`cargo xtask` commands in detail" in docs/dev/cli.md), which also plays the music
fixture through the worker and the worklet in an offline context against the desktop mixer's
hash, with the module's `allocations()` unchanged over the render.

**What each browser does** (§6.6 asks it written down). Chromium (Chrome for Testing 148,
headless, macOS, 2026-12-02): a `WebAssembly.Module` passes to the worklet in
`processorOptions` and a `MessagePort` to its scope, so neither fallback is taken; a key
pressed by the user resumes the context, and Escape's keydown does not; the context's worklet
answers messages before an offline context renders. Safari and Firefox, and what a browser
reports and does when its output device changes its channel count under a running context, are
the owner's to try by hand (the PR lists them).

**What it weighs** (2026-12-02, after `wasm-opt`): `audio.wasm` 322 kB, 118 kB gzipped (462 kB as
built). The music (M6) added 114 kB, 48 kB gzipped (from 208 kB, 70 kB gzipped): `ascmearc-music`
and the score's exact time it builds with. The game's `ascmearc_bg.wasm` did not grow measurably
for the host's side of it (20.26 MB, 6.58 MB gzipped).

## The crates

**The client is a library; the game is a binary on it.**

- **`crates/ascmearc` is the client, a library on the engine's seam alone.**
  (`crates/ascmearc/src/lib.rs`): every module private, with a public face of what a binary
  needs and no more: `Args`, `file_command`, `locate`, `prepare`, `Prepared::start`, `Client`
  (its `frame`), `create_log_file`, and the seam (`frontend`). It depends on `ascmearc-engine`,
  the seam alone, so no winit, wgpu, or sound device is in its tree (#3384): a host of another
  kind builds on it without them.
- **`crates/ascmearc-app` is the game**: its binary, still named `ascmearc`
  (`crates/ascmearc-app/src/main.rs`, the desktop's start in `crates/ascmearc-app/src/desktop.rs`,
  the page's in `crates/ascmearc-app/src/page.rs`), is the client on the engine's host: the
  package depends on `ascmearc-host` (with no feature: on the desktop the window, the capture,
  and the sound device; on wasm32 the page and its sound), and draws the `.exe`'s icon on Windows (`crates/ascmearc-app/build.rs`).
  Its `showcase`, `font-subset`, and `packed-music` features are the client's.
  `cargo run -p ascmearc-app`, `cargo dev`, `cargo install --git https://github.com/jannef/ascmearc
  --locked ascmearc-app`, the release build, and the web build are that binary.
- **`crates/ascmearc-tui` is the game in a terminal** ("The terminal host"): the same client on
  a host of character cells, with the engine's seam and `ascmearc-audio` alone (no
  `ascmearc-host` or `ascmearc-render`, so no winit or wgpu in `cargo tree -p ascmearc-tui`); `cargo dev-tui` runs it with the test world.
- **The start is the library's** (`crates/ascmearc/src/startup.rs`), so the desktop and the
  page cannot drift: `file_command` (the flags that print and exit: `--paths`, `--move-data`,
  the keymap's two), `locate` (the folders, the log file's name and the crash reports' hook),
  `prepare` (the settings, the content, the language check, the run of a command line that
  skips the menu; a failure is logged as an error through the host's log, so it reaches the
  log file and the page's console, and is `Failed`), and `Prepared::start` (the
  graveyard, the UI's words, `Client::new`). The binary installs its host's log between
  `locate` and `prepare`, since both `prepare` (a resumed run's turn, #2333) and the client's
  start log.
- **The desktop's `main`** (`desktop.rs`) is the start above, with
  `host::log::install(create_log_file())` after `locate`, and then `ascmearc_host::run_headless` if the command line
  has `--capture`, else `ascmearc_host::run_window`; the host's `Exit` is its exit code.
- **A capture never opens a window**: `run_headless` has no winit in it ("The engine's
  host"), and the binary chooses it whenever `--capture` is given (`Client::captures`), which
  `run_window` refuses before it opens anything. Everything else opens a window, so no test,
  script, or agent runs the game without `--capture`; xtask refuses to
  (`xtask/src/main.rs::run_game`).
- **`--window` and `--scale`** in a window: `--window` alone is in points of the display's
  scale; with `--scale S` the window is that many points of scale `S` (so `--scale 1` is exact
  pixels), and the client is told `S` whatever the display (`Window::scale`).
- **A capture's run** waits for no display, only for the GPU: each turn of the headless loop
  submits what the frame uploaded, drawn or not, and waits for the turn before's work, so the
  loop is never more than a frame ahead of the GPU and holds no more memory at the end of a
  long run than early on (#3295: it grew by about 160 MB a second). It draws only the
  frame it captures (`ASCMEARC_DRAW_EVERY_FRAME=1`, dev only and read by `desktop.rs`, has it
  draw them all, `host::Draw::Every`: `cargo xtask bench-frames` sets it). So a capture
  without `--freeze-time` is taken with the visual clock barely moved, however many frames it
  waits; every golden entry freezes time.
- **GPU memory on the Mac is mostly Metal's own** (#3290, measured on Mac, release, the hub,
  1280×720 in a window): `MTLDevice.currentAllocatedSize` (what Metal counts as the resources
  we made) is about 75 MB, about 11 MB of it fixed (the atlases are 3.6 MB of that) and the
  rest about 70 B a pixel (the scene's targets, bloom, the drawables). The process holds about
  165 MB more as "owned unmapped (graphics)" and about 44 MB as "IOAccelerator (graphics)" in
  `vmmap -summary`, nearly the same at any window size. None of it is ours: Metal keeps about
  85 MB for drawing (from the first render encoder) and 56.5 MB for copies (from the first blit
  encoder; every `queue.write_*` is a copy) while they are used, and frees both about 0.4 s after
  they stop. It also keeps about 2.2 MB for each command buffer with work in it, and wgpu ends
  each render pass in a command buffer of its own (in wgpu-core's render pass), so each of a
  frame's ~16 passes costs about 2.2 MB. A plain Metal program shows the same numbers. The
  attribution, its numbers, and what could still shrink are in `docs/dev/optimizations.md`
  "Metal's fixed GPU memory".
- **On the web** the same binary built for wasm32 is the game's page
  (`crates/ascmearc-app/src/page.rs`; wasm-bindgen calls a binary's `main` as the module
  is initialised, so there is no `cdylib` and no export of our own). Its start is
  `host::log::install()` (the console, and a panic's message there), `Args::from_env`
  (no command line: the defaults), `locate`, `prepare`, `Prepared::start`, and `ascmearc_host::run_web`
  with the client boxed and the page's canvas (`ascmearc-canvas`), which returns once the loop
  is set going. The log is installed before `locate` here: there is no log file to name
  first, and a panic of the start should reach the console. A start that fails logs why to the console and panics,
  so the module's `init()` rejects and the page tells the player
  that the game could not start. `file_command`, `create_log_file`, `run_headless`, and
  `run_window` are the desktop's (`desktop.rs` is not built for wasm32). Everything else of
  the web is the client's own and came with the library: the saves and the settings in
  localStorage (`storage.rs`), the save when the page is hidden ("The client's life"), the
  reload on Quit, and the keymap's file picker.
- **`cargo xtask web`** builds it (`xtask/src/main.rs`): the `web` profile, no test world, the
  `font-subset` and `packed-music` features, wasm-bindgen, `wasm-opt`, the table check and the test-world check,
  and the page (`web/index.html`) into `target/web/`, with the sound's module and scripts
  (`xtask/src/web_audio.rs`, "The web's output"). **`cargo xtask web-smoke <chrome>`**
  plays it (`xtask/web-smoke.mjs`: creation, five turns, the save in localStorage, a reload
  and Quit both resumed, the sound running after the first keys; `--lang fi` too) in headless
  Chromium, muted, and then tests the sound on a page of its own (`xtask/web-audio-smoke.mjs`). CI's `wasm32 check` job runs clippy
  (`-D warnings`) for wasm32 on the client and core (the page's start, `page.rs`, and the rest of the web-only code), on the web's audio module alone (its synth, sfx, and music without the features core adds), and on the engine's web-host example (`examples/web-host.rs`, wasm32 only) on a PR that touches the build; `Release configuration` checks the `font-subset` feature; its `web` and `web-smoke` jobs build and play it
  on pushes to `main`, and the `Release` workflow publishes it.

**What it weighs and costs** (2026-12-01, macOS, an M5 Pro; the method of #2227's step 0, whose
numbers are the game on Bevy 0.20, the engine it ran on until then):

| | now | on Bevy (step 0) |
|---|---|---|
| Clean dev build, `cargo build -p ascmearc` | 90 s, 716 s of CPU | 135 to 155 s, 1607 to 1722 s of CPU |
| Clean release build | 84 s, 364 s of CPU | 119 to 205 s, 887 to 1005 s of CPU |
| Clean dev build of the CLI (core, no window) | 71 s, 465 s of CPU | 71 to 81 s, 453 to 476 s of CPU |
| Release binary | 43.5 MB (35.7 MB after `strip`) | 103.8 MB (72.2 MB) |
| Packages, the whole workspace, every target | 322 | 459 |
| Packages, the game alone (`cargo tree -e normal`, this host) | 150 | 293 |
| `ascmearc_bg.wasm` after `wasm-opt` | 18.2 MB, 5.83 MB gzipped, 4.09 MB brotli | 31.3 MB, 9.72 MB, 6.33 MB |

Most of what is left of the build is `ascmearc-core` and the content: the CLI alone, with no
window at all, takes four fifths of the game's time. The engine's host and renderer are 0.7 MB
of the page ("The engine's web host").

**What a frame costs** (`cargo xtask bench-frames`, 2560x1440, an M5 Pro on Metal, 2026-12-01;
the method of `docs/perf.md`, with every frame drawn; the better of two runs at a load average
of 10 to 20): hub 0.76 ms, steady 0.75 ms, vast 0.75 ms, glow 0.82 ms, g-off 0.76 ms, where
the game on Bevy had 0.98, 0.95, 0.98, 1.04, and 1.02 ms. The frame is bound by the GPU, and
bloom is the largest thing in it: with the Glow setting off the hub's frame was 0.52 ms. What
the client and the uploads cost is small beside it: a capture's run that draws nothing does
the hub's frame in 0.13 ms and the steady one in 0.02 ms. All of it is far inside the budget
(16.7 ms).

## History

Until December 2026 the game was a Bevy 0.20 app. #2227 replaced Bevy with the engine in
steps that each kept the game working: the seam and the host's shape; the consoles, the
atlas, the light, the free glyphs, and the glow through the frame; the frame's edges (startup,
saving, closing, logging); the client's state out of Bevy's world, area by area; the client as
a library, with a second package (`ascmearc-canary`) that ran it on the engine beside the Bevy
build; the switch of the `ascmearc` binary to the engine (#2264), with the goldens remade for
the engine's bloom; and the deletion of the Bevy host. The pull requests under #2227 are the
record; this file describes what is there now.

## Tests

- `ascmearc-audio`'s mixer ("The engine's mixer"), with no device.
  `tests/audio_no_alloc.rs`: a script of every path a callback has (buffers mono, stereo, and
  with a feed, taken and refused; a full pool, giving way, ducks past the table; misses
  reported, and refused by their ring; forgotten buffers handed back, and refused by the
  garbage ring; levels, numbers, the focus, and the speakers changed; the limiter at work;
  `let_go`) under `assert_no_alloc`, on devices of 1, 2, 3, and 6 channels.
  `mix_tests.rs`: a play is its buffer to the bit, a look-ahead later; a delay to the
  sample at three rates; the pan's ends exact and its mirror bit-equal; the stereo matrix and
  the feed; a centred stereo buffer of one signal is the mono buffer to the bit; a level arrives
  in the same 20 ms at seven rates from 8 000 to 768 000 Hz and four block sizes; a voice
  giving way, a stop, the focus fade, and a duck move in lines of their own length; garbage and
  `let_go` by name, kept when the ring is full; a miss reported once; **the mix is the same bits
  in any cut into blocks**, and two mixes' hashes are written down (every platform's).
  `layout_tests.rs`: a test per layout of the owner's table (mono, stereo, 2.1, quad,
  5.0, 5.1, 7.0, 7.1, heights, no positions, layouts the table does not know), each on the
  device the system describes and on the count alone, every slot against a mix written by hand
  and the rest exact zeros, with nothing on the rear plane and with a stream's rears on it
  (the surrounds, both pairs on 7.x, or folded into the ears); the system's order of the
  speakers followed, the surrounds' sides too; the layout of each count and setting, at 1 to 8
  and 12 channels; an empty rear plane leaves every layout's ears to the bit, a `−0` ear
  included; the rear plane under its stream's gain and its bus's level; a peak in the feed or
  on the rear plane lowers the ears; a change
  of speakers faded, silent while the limiter empties, and clean from its first frame. `pool_tests.rs`: the rule case by case, and against the design's
  sentence written out the slow way, in any order of the voices. `limiter_tests.rs`:
  properties over any input, NaN and infinities among it (nothing over the ceiling, nothing
  that is no number, it lets go and passes bits again; the gain is the definition's, frame for
  frame; under the ceiling is bit for bit); the attack's line and the release's time; three
  channels by one gain. `duck_tests.rs`: overlapping ducks never jump (a property).
  `maths_tests.rs`: only libm's `cos` and `sin`, and no platform maths, in the crate.
  `ramp_tests.rs`, `feed_tests.rs`.
- `ascmearc-audio`'s desktop output ("The desktop's output"), on a fake device:
  `tests/audio_output.rs` runs the real set-up thread, rings, callback, and mixer on a fake
  `System` whose audio thread mixes each block under `assert_no_alloc` (and gives the callback
  back to be dropped where the stream is closed, as cpal does): every buffer arrives in the
  set's order and a sound plays to its end with no frame sent, equal to the same mixer on one
  thread; a device of another rate (48 000 → 44 100 → 96 000 → 8 000 → 384 000 → 768 000 Hz)
  renders the set again, noticed by the stream's error and by the wake in turn; a changed
  default with no error is opened at the next look at it; a change of channels between every pair of 1, 2, 3,
  and 6, both ways, at the same rate renders nothing, plays the kept buffers, and has exact
  zeros in the slots the new layout does not name from its first block; a Speakers change
  reopens nothing; past the cache's cap a missed buffer is rendered and the last of the order
  forgotten, the same at 768 000 Hz as at 48 000; a buffer larger than the whole cache is not
  kept and forgets nothing; no device is silence and one line; a rate
  outside the range opens the nearest listed; the callback's state dropped on a third thread
  hands everything back. A test waits on what the threads did, never on the clock: the fake
  counts the set-up thread's looks at the default output (and its asks for a configuration), and
  "after three wakes" is three looks more (#2931). The two that are timed, a message taken within
  a step of a ten-second rendering and a hung set-up thread holding the host one wake, are
  `#[ignore]`d: run them with `--ignored` after changing the set-up thread (as `audio_streams.rs`'
  stop within a step). `system_tests.rs`: the nearest configuration, the
  block of about 5 ms, the positions before the count. On macOS only:
  `device/positions_tests.rs`, CoreAudio's labels, bitmaps, and tags read as speakers.
- `crates/ascmearc-render/src/shaders.rs`, with no GPU: every shader module parses and
  validates with naga and has its entry points; each uniform packed by hand has the shader
  struct's members field by field, by name and offset, and its size; the bloom threshold is the shader's. `crates/ascmearc-render/src/bytes.rs`: the instances' and vertices' lengths,
  a free glyph's fields where the pipeline's attributes read them, the quads' indices, the
  console parameters' padding. `crates/ascmearc-render/src/bloom.rs`: the blurs' sizes, their
  whole reach up to a tall cell, the tight halo tighter than the wide one and the two faint;
  the exposure's measure reduced to a few texels. `crates/ascmearc-render/src/exposure.rs`: the target is 1 for
  little overbright (a brazier's), the bolt's and the fireball's peaks at about the floor, and
  never under `EXPOSURE_MIN`; what glows keeps its brightness (`scene_factor`); the curve at 60
  and at 20 frames a second (nine tenths of the dip in 50 ms, two thirds of the way back in
  200 ms and fast at first, most of it by 600 ms, exactly 1 by 1.25 s); no time is the target
  at once, and a stall one step. `crates/ascmearc-render/src/shaders.rs` holds its constants against
  `bloom.wgsl`'s.
- `crates/ascmearc-render/src/reference_tests.rs`, with no GPU: the particle reference. The hash is
  the one written down (fixed values) and its draws are uniform; a continuous emitter is a pure
  function of time and has always been emitting (the warm start); a draw's slots hold every
  live particle; a particle keeps its glyph, birth, and life over its life; a burst shows its
  count and ends; a life is drawn from its range and one number is exact; the alpha curve; the
  colour stops and a tint; a turned emitter; `down`'s length as the emitter's unit (every
  displacement from the source scaled by it, to the bit for a power of two, through a chain;
  glyph, colour, life, scale, and the lean of the unit `down` unchanged); gravity and drag's closed forms;
  `orbit` (a quarter turn in a quarter of `1 / orbit`, on screen, either way, none at 0); `shade` (one
  factor on every channel, fixed for the life, nothing else moved); `stagger` (births spread
  over it, each life from its own birth); `density` (the slots kept at 0.4 among those kept at
  0.7, and a dropped parent has no children); a follow-up is born where and when its parent
  dies, child 0 the same particle at any count; the firework's chain level by level, the
  instance index's path, and the cut at `chain_depth`; runs of emitters and fields as draws;
  `follow = false` (born before, during, and after a slide); a trail and its easing;
  `lean`; a steady beat's own phase.
- `crates/ascmearc-render/src/particle_tests.rs`, on a real device: **the reference test**
  (twelve kinds that between them use every field of a row, sixteen emitters of every sort,
  one of them turned and half again as large by its `down`, three starts and eight moments
  each: what `mote` computes for every instance of every draw,
  written to float textures by the test's own stages, `particles_probe.wgsl`, against
  `evaluate`: the place within a thousandth of a cell, the opacity, colour, and scale within a
  thousandth, the glyph exact; a value may be one step of the float time from the
  reference's, which after twelve minutes shows in a fast fade); the shader's constants are
  the seam's; a particle is drawn over its cell, at its scale, and not before its birth, after
  its death, or of a kind past the table; the mask (unseen, marked, outside it, two bits);
  `clip` cuts at a cell's edge; the two layers about the free glyphs' first part; a lit
  particle is shaded, a glowing or unlit one is not, and a spell's darkening dims all but its
  own; a field spawns where its mask and its field light allow, and tests the field light, not the light drawn; the lists grow, and what a frame
  does not carry stays; a chain is drawn level by level and cut at its depth. Two ignored
  tests there are tools, run by name: `particle_stress` (the measurement in `docs/perf.md`)
  and `particle_demo` (with `ASCMEARC_PARTICLE_DEMO=DIR`, sixty frames of a made-up scene as
  PNGs, to look at the pipeline while nothing in the game draws through it).
- `crates/ascmearc-render/src/tests.rs`, on a real device with no window. Every engine test
  that draws a frame is `#[ignore]`d: CI runs none (2026-12-05), and `cargo test -p
  ascmearc-render -p ascmearc-host --lib -- --ignored --skip particle_stress` runs them by hand (`docs/dev/golden.md` "Renderer
  tests"); with no adapter at all they pass and say so on stderr, unless
  `ASCMEARC_GPU_TESTS=required`. Every engine test that draws (these and `crates/ascmearc-host/src/headless.rs`'s) takes the one device in `crates/ascmearc-render/src/test_gpu.rs`,
  made once and taken in turn: lavapipe crashed the test binary with devices made and dropped
  on several threads at once. The lost-device test makes and destroys its own devices while it
  holds that turn, so they too are made one test at a time. A console is drawn cell by cell from the top
  left; the layers lie in order (free glyphs over the map, the tint over both and clipped, the
  UI over the tint); tints are drawn in the frame's order, one renderer given new tints the
  next frame draws the new ones, and a frame with none after them shows none; a shaped tint is `Tint::opacity` on every pixel within one step, with bloom and
  without; a morph's ends are its two glyphs to the byte, crisp or not, and halfway
  it is a stroke between theirs, not both faded; what a frame does not carry stays as it was, and an empty quad list draws
  nothing; bloom changes nothing unless something is overbright, and then lights its
  neighbours; a bright flash dims the rest at once with no time between frames (the flash
  itself undimmed), and dark frames a sixtieth of a second apart bring it back, slowly and
  steadily, to exactly the picture without it; read back, the exposure eases from the first dark
  frame after a held flash until it is exactly 1 again (told once each way, after 70 to 86
  frames at 60 a second; a held dip is not easing), a new flash's dip eases too, and a frame
  without bloom stops it at once; bloom turned off in a dip and on again starts with no dip; the exposure's
  measure, averaged down by `reduce` (at 260x140 and at an odd 65x37), dims a white screen by
  the target of the true overbright mean (within 4 % of the mean); the UI is
  drawn over bloom untouched (neither dimmed nor lit, and the
  picture without bloom when nothing glows); a frost over a flat colour is the colour with its
  tint over it, and outside its clip the picture without it (one renderer given another frost
  the next frame draws that one, given none the picture without); a frost blurs an edge inside
  its clip and leaves it sharp outside, and on a screen of an odd width does not shift it; the UI over a frost is drawn as it was, the frost showing
  where its cells are clear; a frost partly or wholly off the screen, empty, or turned inside
  out draws what of it is on the screen and nothing else (each of these with bloom and
  without); a warp (`crates/ascmearc-render/src/warp_tests.rs`, with bloom and without) that moves nothing draws
  the picture without one to the byte, and a frame with none after one with a warp the same; a
  sway of a whole pixel moves the picture inside the clip a column; a waver and rings read the
  picture where `Warp::source` says, every pixel within one step of the CPU's bilinear read,
  and the pixels nothing moves (outside the clip too) to the byte; the UI over a warp is drawn
  as it was; a warp drawn at another size is what a new renderer draws; a new renderer draws a whole frame as the old one did; a resize reallocates (one
  renderer drawn at two sizes, with bloom and a frost and without, and given cells and light of
  a new size mid-run, draws what a new renderer draws; a screen made anew for bloom alone takes
  the frosts' targets with it).
- `ascmearc-pump` and `ascmearc-host`, with no window (no test opens one): `pump.rs`: a stall is 0.25 s
  at most; nothing may be drawn before a frame was given the first `Resized`; the surface is
  told when its size or scale is new and never with a zero side; events reach the next frame
  in order and once; a request to close ends nothing until a frame says `quit`, and after that
  the client is never called again; an exit that waits for no frame still asks the client to
  close; the next frame is due a wait after the last was due (a late tick shortens the next
  wait, an early one lengthens it, a stall, input, or a wake starts again); simulated for 20 s
  at 60, 40, and 20 frames a second on 60 and 120 Hz displays, a window whose timer is up to
  0.5 ms late shows every frame for the same number of refreshes (counted from each tick it
  doubles some), and a page whose animation frames are up to 0.5 ms off keeps its pace. `keys.rs`: every key of `key_codes!` is the winit key of the same name; a key with no
  name is `Unidentified`; the logical keys; a press crosses with its text, state, and repeat.
  `events.rs`: the close button is a `CloseRequested`, a lost keyboard a `FocusLost`, in
  order, and what the client does not read is no event. `interrupt.rs`: a signal is told
  once, with its exit code; raised for real in a child process, SIGHUP reaches the client as
  `CloseRequested` and a second does not end the process, while a second SIGTERM does. `headless.rs`: a capture is saved with no alpha into a directory
  it makes; and, on a real device as the renderer's tests are, the frame that asks for a
  capture ends the run with its PNG, after one `Resized`, and a run that draws every frame
  is the same run with the same picture.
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
  the client, and is not saved over (through the pause menu's keys); a menu's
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
- The binary's `desktop.rs`: the window is `--window` in points, or with `--scale` in
  pixels of that scale, which the client is then told. Nothing in `cargo test` runs the
  binary; `cargo xtask smoke` and `cargo xtask golden` are its checks, with no window, and
  `cargo xtask web-smoke` its page's (wasm32, in a browser).
- The screens' text snapshots and tests (`docs/dev/screens.md`) run a `Client` with no host
  (`client/testing.rs`): they give it their presses (`Client::key`) and hold modifiers in its
  `input::Held`.
