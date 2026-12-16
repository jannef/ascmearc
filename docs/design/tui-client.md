# The terminal client: a fourth host on the engine's seam

**Approved** by the owner (2026-12-15) for #3384; amended the same day (the owner, on #3384): the
atlas names its slots' characters, so the terminal recognises no glyph (§4), and the host builds
on the seam alone, with no engine `host` module (§2). The game played in a terminal: the same client crate and core, the same
saves and settings, drawn as character cells with 24-bit colour. A first-class local client
(the owner, 2026-12-12), kept ready for the server (#3385) but not shaped by it. It is also a
test of the seam (`docs/dev/client.md` "The shape"): whatever a terminal cannot read from
`frontend::Frame` is a place where the seam assumes a GPU.

## 1. What crosses the seam today, and what a terminal can use

Read from `crates/ascmearc-engine/src/frontend/` on `main` (`frame.rs`, `layers.rs`,
`quads.rs`, `particles.rs`, `input.rs`, `audio.rs`).

| `Frame` field | What it is | In a terminal |
|---|---|---|
| `ui`, `map` (`Console`, `Cells`) | per cell: atlas **slot** (`glyphs`), sRGB fg and bg with alpha, anim entry, shiny cells; `ConsoleParams` in pixels (origin, cell size, clip, `dim`) | **kept**: the core of the picture. A cell names a slot; the atlas names the slot's character (§4) |
| `atlas` | three bitmaps (crisp, supersampled, SDF) and `chars`, each slot's character | `chars` only (§4) |
| `light`, `light_params` | per cell: flags (`LIT`, saturation), base light (`Rgba32Float`), reach bits and shares; the table of point lights; `LightMode` | **kept**: the terminal shades each cell itself from these, flat (§4); the GPU composes it today (`renderer/compose_light.wgsl`) |
| `glyphs` (`FreeGlyphs`) | quads in framebuffer pixels: **creatures**, missiles, pulsing terrain, the title's paint dabs; slot, linear colour, bands, curve, look, morph, `GLYPH_LIT` point | **snapped**: a glyph of at least ¾ of a cell's height lands on the map cell under its centre, at rest (no curve, look, turn, morph past half: the nearer glyph); smaller ones (dabs, marks) dropped |
| `anims` (`GridAnims`) | the console shader's animation table | dropped: cells drawn as at rest |
| `solid` (#3418) | solid cells for the ambient-occlusion field | dropped |
| air field (#3420, in flight) | air density per cell for the fog | dropped |
| `Cells::shiny` | painted highlights | dropped |
| `glow`, `particles`, `burn`, `post.bloom`, `post.warp` | halos and glints, particle rows evaluated in the shader, the burn mask, bloom, displacement | dropped (all per-pixel GPU work) |
| `post.tints` | flat or shaped colour overlays over the map | **kept**: blended over each map cell's colours at its centre (`Tint::opacity` is already a CPU reference) |
| `post.frosts` | frosted glass under the title's panels | **kept as its tint only**: the clip's cells blended with `Frost::tint`, no blur |
| `audio` | the mixer's commands | **kept**: forwarded to `audio::Output` with cpal, as the window host does (§6) |
| `quit`, `wait` | end the loop; how long to rest | **kept** |
| `capture`, `measure_fill`, `multisampling` | GPU or PNG requests | ignored (never asked: §5) |

**GPU-only** (a terminal cannot use as it crosses): the composed light (a pass on the GPU);
every effect layer; exposure and eye adaptation (`renderer/exposure.rs`). The light is worked
around inside the terminal host (§4). The atlas once named its glyphs by slot alone; it now
carries each slot's character (`Atlas::chars`, the owner's amendment), which the GPU hosts
ignore. Everything else is plain data a CPU reads, some with a CPU
reference in the frontend already (`PointLight::falloff`, `Tint::opacity`).

**Input** (`frontend::InputEvent`): `Key(KeyInput)` carries a physical `KeyCode`, a logical
`Key`, pressed or released, text, repeat. `Resized { size, scale }` is in framebuffer pixels;
the client divides by its atlas cell (`render/mod.rs::Rendering::layout`). Modifiers are not in
the event: the client reads the *physical modifier keys held at the end of the frame*
(`input.rs::Held`, `Mods::held`).

**Awkward for a terminal** (none needs a seam change, §5): no key-up and no physical key; the
numpad is the default diagonal movement (`settings/bindings.rs`) and a plain terminal sends the
numpad as digits; modifiers come with each key, not as held keys; `Resized` is in pixels of a
cell the host does not know; the engine's log writes to stderr, which is the screen;
`host::sound::Sound` is private to the engine's host (built: it moved to the engine's own
`sound`, which `audio-device` compiles without the window).

## 2. Seam changes: the atlas's characters

One field (the owner's amendment): `frontend::Atlas::chars`, one character a slot, filled by the
loop that rasterizes the atlas (`crates/ascmearc/src/render/atlas.rs::rasterize`) and sent with
the bitmaps. Otherwise the terminal is a renderer of its own: it reads the same `Frame` the GPU
renderer reads and makes its own picture from it, simply (§4). It builds on the seam alone:
the engine's `host` feature is winit and wgpu, and since the crate split (#3531) the client
crate no longer pulls it, so the terminal keeps its own small loop (the frame's `wait` as the
poll's timeout, `dt` capped as `pump::MAX_DT` is) and its own signal flags (`signal-hook`) in
place of `host::{pump, interrupt}`. The sound (§6) takes the engine's `audio-device` feature,
which has no window in it. (Since #3530 the engine has no features: the terminal depends on the seam and
`ascmearc-audio`, and `docs/design/engine-crates.md` PR B moves it onto `ascmearc-pump`.)

## 3. The crate

`crates/ascmearc-tui`, a binary `ascmearc-tui`, GPL like the game. Two parts:

- `src/main.rs`: the game's side, as `crates/ascmearc/src/desktop.rs` is: `Args::from_env`,
  `ascmearc::prepare`, `Prepared::start` → `Client`. It alone names `ascmearc`.
- `src/host/`: the terminal host. It names only `ascmearc_engine::frontend` (and the engine's
  `audio` from slice 3), crossterm, and `signal-hook`, never the client, the engine's `host`,
  or its renderer: so the host is a real test of the seam (a source test keeps it so, and
  `cargo tree -p ascmearc-tui` has no winit or wgpu).

**Terminal library: crossterm 0.29, MIT**, `default-features = false, features = ["events"]`.
The integrator's count: 18 crates on Linux, 16 already in `Cargo.lock` (through winit and
wgpu); new are `mio` (MIT) and `signal-hook-mio` (MIT OR Apache-2.0), both on `deny.toml`'s
allow list, and `cargo deny --all-features check` checks them in CI. Why these features: `events`
is the key and resize reader (it is what needs `mio`); raw mode, the alternate screen,
cursor moves, colours, and synchronized output are in the base crate. Left out: `bracketed-paste`
(no paste in the game), `derive-more`, and `windows` (§9, 2). No widget library (no ratatui):
the client draws its own cells. `unicode-width` (MIT OR Apache-2.0, already in the lock) tells
which characters are one column wide.

The crate joins `crates/workspace-hack` like the other binaries, and `cargo xtask licenses`
is run when it lands.

## 4. Output, per cell

Each frame the host keeps what the frame carries "only when it changed" (cells, light, the
atlas's characters), then composes a grid the size of the terminal, back to front:

1. **Map console**: cell `(c, r)` at terminal column `round((origin.x + c·cell.x) / cell.x)`
   (so the camera's sub-cell slide snaps), inside `clip`. Colour: fg and bg from sRGB to
   linear; if the light flags say `LIT`, `shade(colour, light, TERRAIN_FLOOR · (1 − dim))`
   with the cell's flat light; else `colour · (1 − dim)` (remembered cells darken with the
   view, as `console.wgsl` does). The flat light at the cell, the terminal's own simple shading
   (the Low-quality look; it need not match the GPU pixel for pixel, and nothing tests it
   against the compose pass): base (+ sky) times `keep · eyes`, plus each reached table
   light's colour × fade × (`keep` unless bright) × `eyes` × `falloff(centre)` × the cell's
   share; steady. Free lights (missiles, spells) are not in a cell's reach and are dropped.
   `shade` is colour × light with the readability floor and the cell's saturation; clamped to
   1, then sRGB. A few lines in `host/light.rs`.
   **One shading, not two** (the owner): if this turns out to be the same math as the
   client's own CPU `shade` (`crates/ascmearc/src/render/lighting.rs`), it is not duplicated and
   not put in the engine's seam: it moves into a small shared crate both depend on.
2. **Free glyphs** (§1's rule) over it, in list order: a `GLYPH_LIT` glyph shaded at its light
   point with its own floor (`GlyphInstance::shade`), as `FreeGlyph::resolved` does; its alpha
   blended over the cell's background.
3. **Tints and frosts** over the map cells.
4. **UI console**: a cell with alpha 255 replaces what is under it; alpha 0 shows it.

**Characters: named by the atlas.** A cell's character is `atlas.chars[slot]`: the client
fills `chars` in the same loop that draws each slot, so the two cannot disagree, and the host
loads no font and matches no bitmap. A slot past the end (none, before the first atlas) is a
space. A character `unicode-width` does not call one column wide, and every character when
`--ascii` is given, goes through the **fallback table** (slice 2): a `const` table in the crate
of the game's non-ASCII glyphs to ASCII, `?` for the rest. By default the terminal's font is
trusted.

**Redraw only what changed.** The host keeps the last grid it wrote (character, fg, bg) and
writes, inside one synchronized update (`BeginSynchronizedUpdate`), only the changed cells: a
cursor move per run of changed cells, a colour code only when it differs from the last one
written, one `flush` a frame. A resize clears and writes all.

**Colour**: 24-bit (`38;2` / `48;2`). A 256-colour fallback is a later slice (§7).

## 5. The loop and input

**Size.** The host sends `Resized { size: cols·w × rows·h, scale: 1 }`, starting from a guessed
cell of 8×16; each frame it reads the UI console's `cell_size` and `grid_size` from
`ConsoleParams`, and if the grid is not the terminal's, sends `Resized` again with the real
cell. That converges in one frame and follows a font-size change; no seam change.

**Pacing**: the host's own loop (§2): `crossterm::event::poll` with the frame's `wait` (at most
100 ms, so a signal's flag is read) as the timeout, a frame at once when a key comes. No `Gpu` event is sent (so no quality detection writes the shared
settings file) and no `FillMeasured` is ever asked. The TUI starts the client with
`reduced_effects` on: nothing it would draw is lost, and the client stops packing particles,
glows, and dabs and paces at `still`.

**Keys.** crossterm's `KeyEvent` → `KeyInput`:

| Terminal gives | Host sends |
|---|---|
| a character `c` | `Key::Character(c)`, text `c`, the `KeyCode` of `c` on a US layout (`k` → `KeyK`, `.` → `Period`) |
| arrows, Enter, Esc, Tab, Backspace, F1-F12, Home, End, PageUp, PageDown, Delete | the named `Key` and `KeyCode` |
| keypad keys (kitty keyboard protocol only) | `Numpad0`-`Numpad9`, `NumpadDecimal`, `NumpadEnter`, ... |
| Ctrl, Alt, Shift with a key | `ControlLeft`/`AltLeft`/`ShiftLeft` pressed with it; released, with the key, at the start of the next frame (the client reads modifiers held at the end of a frame). A frame carries one key; the next waits a frame |
| no release (plain terminals) | the release made with the next frame; a repeat (`kind: Repeat`, kitty) is `repeat: true` |
| a release | dropped: the host asks for no event types, so the kitty protocol reports none |
| resize | §5 "Size" |

The kitty protocol (`PushKeyboardEnhancementFlags`) is asked for when
`supports_keyboard_enhancement` says yes (kitty, WezTerm, foot, Ghostty, recent iTerm2) and
popped on exit. Ctrl+C in raw mode is a key, as in the window. SIGTERM and SIGHUP (a closed
terminal, a dropped SSH) become `CloseRequested`, so the run is saved, and so does SIGINT from outside: the crate's own
`signal-hook` flags (`host/signals.rs`); the exit code is the shells' 128 + the signal.

**Rebinding.** Nothing changes in the rules: the host only translates keys; play commands stay
rebindable in Controls, menus and screens keep their fixed keys. The one gap is diagonal
movement without the kitty protocol, closed by new default diagonals (§9, 1).

**Leaving the terminal as it was**: raw mode, the alternate screen, a hidden cursor, and the
keyboard flags are undone on `Frame::quit`, on a panic (a hook that restores, then the default
hook), and on an error. Logs go to the log file only (the crate installs its own subscriber
without the stderr layer that `host::log::install` adds).

## 6. Sound

On by default where a device opens, as in the window: the host starts
`audio::Output::start(Cpal::new(), client.sound(), client.streams())` and forwards
`Frame::audio`, about 40 lines as in `host/sound.rs`. `--no-audio` (an existing flag) opens
nothing. Focus is unknown in a terminal, so the sound is never hushed for it.
**No sound over SSH, by design** (the owner, 2026-12-15): a terminal carries no audio, so the
game sounds on the machine it runs on; no companion program, no forwarding.

## 7. Dropped on purpose

Every GPU effect (§1 table): glow, bloom, particles (rain and snow included), burn and the death
scene's burn, warp and sway, heat haze, depth blur, ambient occlusion, fog, shiny highlights,
shape light, flicker, cloud and creature shadows, eased light, eye adaptation; glyph animation
(waves, flow, cycles, shimmer, bobs, breath); sub-cell motion (slides snap to cells); the
title's painted landscape dabs; the ally underline mark and other sub-cell marks. Pointer input
(the game has none). Windows (§9, 2).

## 8. Slices

| # | PR | Holds |
|---|---|---|
| 1 | `ascmearc-tui`: the host and the UI | crate, crossterm, raw mode and restore, loop, size handshake, keys (with Home/PageUp/End/PageDown as default diagonals, §9), the atlas's characters (§2), the UI console only, diff output; title, menus, character creation playable; `docs/dev/client.md` "The terminal host", `docs/dev/cli.md` |
| 2 | the map | map console with the flat shading, free glyphs snapped, tints, frosts, the fallback table and `--ascii`. **Built**: the shading was the same math as the client's, so `shade` moved into `crates/ascmearc-shade`, which both use |
| 3 | sound | `audio::Output` forwarding. **Built**: the window host's `Sound` moved to the engine's `sound` (`audio-device`, no window), which both hosts use |

Tests: the key table, the size handshake, the composition order, the shading, the atlas's
characters (each slot's is the one drawn in it), and the diff are pure functions with unit tests; no terminal in CI. A `cargo
dev-tui` alias (`.cargo/config.toml`, with the test world) is added with slice 1. Each slice is
checked by hand in a terminal on Mac and Linux and noted in its PR.

## 9. The owner's decisions (2026-12-15)

1. **Diagonals in a plain terminal.** Without the kitty protocol a terminal sends the numpad as
   digits (NumLock on) or as Home, PageUp, End, PageDown (NumLock off). Home/PageUp/End/PageDown
   become default diagonals for every client (unbound in play today; NetHack's NumLock-off
   numpad); the numpad stays a default too, and menus keep their own fixed keys.
2. **Windows later.** macOS and Linux first; Windows as a later PR with crossterm's `windows`
   feature (`crossterm_winapi`, `winapi`, MIT/Apache) on its target only.
3. **Text in the terminal's own font**; the atlas names each slot's character, so the game's
   font has no part in the terminal (§4; amended the same day: no glyph recognition).
4. **Shared code**: the terminal's shading shares the client's CPU `shade` through a small
   shared crate if the math is the same, never through the engine's seam (§4).
