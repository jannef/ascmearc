# Animated free glyphs: motion the GPU works out every frame

Design for #2533 (draft, for the owner's approval). Nothing here is built. The engine's free
glyphs (`crates/ascmearc-engine/src/renderer/free_glyph.wgsl`, `frontend/quads.rs`) are
described in `docs/dev/client.md`; the title scene in `docs/dev/rendering.md` "The title scene".

## 1. What was asked

The owner, 2026-12-03: a generic engine capability so free glyphs move on their own, worked out
in the free-glyph shader's vertex stage every rendered frame (option 2, chosen over keyframe
interpolation): the client uploads each glyph once with its base values and its motion, and the
GPU evaluates the motion at the frame's time. Review and design first, then the engine change;
the title port and the first game uses are follow-ups.

Why: the title scene paints its dabs on the CPU 20 times a second (`DAB_RATE`) and its wash 10
times (`WASH_RATE`, `crates/ascmearc/src/ui/title_scene.rs`), so between two dab moments the
picture stands still for one or more frames, and every dab moment re-sends every quad.

## 2. What moves on the title today

Investigated in `render/title/` (`mod.rs` `Painting::draw`, `paint.rs`, `sky.rs`, `heavens.rs`,
`water.rs`, `features.rs`, `land.rs`) and `ui/title_scene.rs::present`. Every formula below is
the code's. `t` is visual time in seconds (`VisualTime`, frozen by `--freeze-time`), sampled at
the dab moment `floor(20 t) / 20`; `td` is `t` with the `motion` switch on, else 0.

**A lattice dab** (`Dab`: the sky's strokes, the stars, the moon, the land, lava, the features'
lit windows, the water):

| Property | Over time |
|---|---|
| place, glyph, scale, turn | constant |
| colour | `(base + warm · S(t)) · (1 − w · B(t))` |
| alpha | constant; a star's and the moon's (`veiled`) times `1 − 0.8 · max over cloud layers of veil(at, td)` |

- `S(t) = 1 + amount · sin(2π t / period)`, the first breathing light's swell (the fire's: 0.14
  every 7 s), with `flicker` on; else 1 (`Painting::swell`). `warm` is the part of the dab's
  colour that light lays on it (`Tint::warm`).
- `B(t) = 0.5 + 0.5 · sin(2π (t · rate + phase))` while the dab's switch is on (`Waver::Flicker`:
  `flicker`; `Waver::Glitter`: `glyph_animation`), else 0. Depth `w` and rate: stars
  `twinkle · (0.3–1)` (0.6 shipped) at one beat in 1.5–6 s; lava `flicker · (0.4–1)` at
  0.25–0.75 Hz; lit windows `ink.flicker · (0.3–1)` at 0.3–1.5 Hz; water `glitter · (0.3–1)` at
  one beat a `period`.
- `veil(at, td)` is the layer's cloud noise (2 octaves, `Layer::veil`) at
  `(at.x + lead − wind · td, at.y)`.

**A cloud's dab** (`Puff`):

| Property | Over time |
|---|---|
| place across | `rem(home.x + wind · td, period) − lead`; down: `home.y` |
| glyph, scale, turn, alpha | constant |
| colour | `calm(at) · hue · [mix(color, shade, 0.85 cover²) + Σ lamps L · near(at) · (clamp(0.45 − 2.2 · inward·dir(at → lamp), 0, 1.4) + 0.5 (1 − cover)) · lit]` |

- The lamps are the scene's lights (the breathing one's colour times `S(t)`) and the flashes on
  at `t` (none with `motion` off; `sky::flash`). `near` is `(1 − q)² / (1 + 10 q)` for a light
  (`land::falloff`) and `(1 − q)²` for a flash, `q = d² / reach²`.
- `calm(at) = keep + (1 − keep) · smooth(|at − window / 2| / (reach · cell))`, the dimming behind
  the menu's window; for a lattice dab it is baked into its colour, since a lattice dab never
  moves.
- A cloud's dab more than a dab off the window is not drawn (`Painting::draw`). It is drawn only
  over the open sky (`under_sky`, the sky mask, per pixel in the fragment stage).

**Then, for every mark** (`title_scene::present`): the colour is clamped to 1 without `glow`;
shape light reads the light's sides at the mark's centre from the wash (`FreeGlyph::shaped`,
`Leans::at`, tilt 0.6 from `assets/data/shape_light.toml`); and under the death scene's cover the
alpha is multiplied by `Cover::night_at(centre)` (a cell's night share, nearest cell), the mark
dropped where that is 0.

**What does not change over time on the title**: no mark changes its glyph, its scale, or its
turn, and nothing sways. "Glitter" is a brightness beat, like a star's twinkle.

**The death scene's own dabs** (`render/death/dabs.rs`) are a staged timeline per dab (scorching,
flame changing glyph `flicker` times a second, char, ash), keyed to each dab's moment on the
front. They are not periodic motion and are out of scope: they stay painted on the CPU while
the sheet burns (a transient of seconds, drawn every frame already). Only the cover's effect on
the title's dabs comes into this design.

### Does it fit drift, flicker, twinkle?

- **Drift**: the clouds drift in a straight line and wrap: `velocity` and a wrap period, not a
  sway. Fits with a wrap.
- **Flicker**: a sine beat of depth `w` fits, but the colour beaten is `base + warm · S(t)`: a
  second colour scaled by a frame-wide pulse. Fits with a **warm colour and a channel**.
- **Twinkle by morph**: the title does not use it. It is for the night sky in the game (§10).
- **What drift brings with it**: a drifting cloud's colour, its shape light, and (under the
  death scene) its fade all depend on where it is now. This is the extra term: **light at the
  glyph's place**, read in the vertex stage at its moved centre, from three sources: a few
  lamps (lit with a facing), a coarse field of fades and dims a cell at a time, and the light
  grid for shape light. Nothing else is needed.

## 3. Can the vertex stage read light and cover on every backend?

Yes, with nothing new asked of any backend.

- **Backends shipped**: native wgpu 30.0.1 with `dx12`, `metal`, `vulkan` and no WebGL
  (`crates/ascmearc-engine/Cargo.toml`); the web build is WebGPU only, wgpu's `webgpu` feature,
  no WebGL, and the browser takes the WGSL as it is (`docs/dev/client.md`, `docs/dev/releases.md`
  "Web build"). The device asks for the default limits (`renderer/gpu.rs`, `Gpu::request`: no
  `required_limits`), which are WebGPU's.
- **Texture reads in the vertex stage**: `textureLoad` (no sampler, no derivatives) is allowed in
  every stage on WebGPU and all three native backends. The particles' vertex stage already does
  it (`particles.wgsl`, `mask_at` in `vertex`).
- **Storage buffers in the vertex stage**: read-only storage is allowed in the vertex stage in
  core WebGPU (8 per stage by default); the particles' vertex stage already reads two
  (`kinds`, `emitters`, `var<storage, read>`, through `mote`). WebGPU's compatibility mode may
  allow none in the vertex stage; the web build asks for no such mode, and the particles would
  break there first.
- **Pipeline-overridable constants**: already used (`REAL_LIGHTS` in `lighting.wgsl`, set per
  pipeline in `pipelines.rs`), on every backend and on the web.
- **Binding counts**: the free-glyph group has 4 textures and 1 sampler today
  (`pipelines.rs`, `glyphs_layout`); this design adds 3 textures and 1 storage buffer, within
  WebGPU's 16 sampled textures and 8 storage buffers a stage.

The light grid (`light_values`, `light_flags`) is a texel a cell, read with `textureLoad` in
`lighting.wgsl`; the cover is not a GPU texture today (it is the client's `Cover`, per cell), so it
comes in through the new field texture (§4.3). The burn mask (`burn.wgsl`) is not read: turning
its moments into a night share would copy the death scene's stage logic into a second shader.

## 4. The design

### 4.1 The motion record

One record per free glyph, in a read-only storage buffer parallel to the quads: glyph `i` (quad
`i`, vertices `4i` to `4i + 3`) reads record `i`, found from `@builtin(vertex_index) / 4`. The
quads stay as they are (128 bytes a vertex, `bytes.rs` `GLYPH_VERTEX`), written for time 0.

`GlyphMotion` (`frontend/quads.rs`), 112 bytes, in vec4s for the storage layout:

| Field | Type | Unit, range | Meaning |
|---|---|---|---|
| `centre` | 2 × f32 | px | the glyph's centre at time 0, where the quad is: what drift moves and where light is read |
| `velocity` | 2 × f32 | px/s | drift |
| `wrap_from` | 2 × f32 | px | where each axis's wrap begins |
| `wrap` | 2 × f32 | px, ≥ 0 | each axis's wrap period; 0: no wrap |
| `warm` | 3 × f32 | linear RGB, ≥ 0 | added to the colour times `channels[channel]` |
| `depth` | f32 | 0–1 | the share of the light lost at the flicker's low point |
| `rate`, `phase` | 2 × f32 | Hz ≥ 0; cycles 0–1 | the flicker's beat |
| `twinkle_rate`, `twinkle_phase` | 2 × f32 | Hz ≥ 0; cycles 0–1 | the twinkle's beat |
| `inward` | 2 × f32 | length ≤ 1 | the facing: the way the glyph's body thickens (the lamps light the side turned to them) |
| `through` | f32 | ≥ 0 | lamp light taken whatever the facing |
| `duty` | f32 | 0–1 | the share of a twinkle's beat spent turning to the other glyph and back |
| `lamp_tint` | 3 × f32 | linear RGB, ≥ 0 | what the lamps' light is multiplied by on this glyph (0: lamps off) |
| `terms` | u32 | bits | `DRIFT`, `FLICKER`, `NOISE` (the flicker's wave), `TWINKLE`, `LAMPS`, `SIDES`; the channel (2 bits); the gate of drift, flicker, and twinkle (3 bits each) |
| `fields` | u32 | bits | which field channels fade its alpha (4 bits) and dim its colour (4 bits) |
| `into` | u32 | atlas slot | the twinkle's other glyph |

A record whose `terms` and `fields` are 0 is **no motion**.

### 4.2 The frame's part

`FreeGlyphParams` (the uniform the renderer already writes every frame, `bytes.rs` `glyphs`)
gains what all glyphs share this frame:

- `gates: u32`: 8 bits the client sets from its switches; a term whose gate bit is off is
  evaluated as at time 0 (drift: no move; flicker: no beat; twinkle: no morph).
- `channels: [f32; 4]`: frame-wide values the client sets (the title's swell `S(t)`, worked out
  on the CPU as today).
- `lamps: [Lamp; 8]` and `lamp_count`: each a place (px), a reach (px), a colour (linear, already
  times its swell or its flash's strength), and a skirt `k` (`near = (1 − q)² / (1 + k q)`: 10
  for the title's lights, 0 for a flash). The client writes them every frame (≤ 8 × 32 bytes).
- `facing: [f32; 3]`: the facing curve `a, b, c` in `clamp(a − b · inward·dir, 0, c)` (the
  title's 0.45, 2.2, 1.4).
- `brightest: f32`: the colour's cap after motion (1 without bloom, as `title_scene` caps it now).
- The field's first cell corner and cell size (px), and the light grid's mapping (the console's
  origin and cell in px, its level origin) and `lean` (`shape_light.toml`'s `lean`) for `SIDES`.

### 4.3 The field

`FreeGlyphs::field`: an `Rgba8Unorm` texture, a texel a cell of a grid the client places, sent
when it changes (as the sky mask is, `FreeGlyphs::sky`; kept by `store.rs` `Texels`). Four
scalars 0–1 a cell; a glyph's `fields` bits say which multiply its alpha and which its colour.
Read at the glyph's moved centre, bilinear between cell centres by hand (`textureLoad` ×4: no
filtering needed). One texel of 1s when the client sends none.

The title's channels: 0, the death cover's night share (alpha, every dab under a cover); 1, a
star's veil `1 − 0.8 · max veil` (alpha, the stars and the moon), written at the wash's moments;
2, `calm` (colour, the clouds' dabs), written once a layout.

### 4.4 Evaluation in the vertex stage

For a glyph with motion, at `time` (`frame.time`, the frame's visual time) and with the record
`m`:

1. **Place.** `d = velocity · time` (0 when `DRIFT` is off or its gate is); per axis with a wrap,
   `p = wrap_from + rem(centre − wrap_from + d, wrap)`, else `p = centre + d`. The corners move by
   `p − centre`. A glyph with drift drops `CRISP` (the client sets no `CRISP` on one).
2. **Colour.** `rgb = color.rgb + warm · channels[channel]`;
   with `LAMPS`, `rgb += lamp_tint · Σ lamps L · near(p) · (clamp(a − b · inward·dir(p → L), 0, c) + through)`;
   `rgb ·=` each dim channel of the field at `p`;
   with `FLICKER` and its gate on, `rgb ·= 1 − depth · beat`, `beat = 0.5 + 0.5 · sin(2π(rate · time + phase))`,
   or with `NOISE` a value noise in time (0 to 1: a 32-bit hash of the record's `phase` and the
   beat's whole number, eased between); then `rgb = min(rgb, brightest)`.
   **Alpha**: `color.a ·` each fade channel of the field at `p`.
3. **Twinkle** (§4.5).
4. **Shape light.** With `SIDES` (the glyph flagged `SHAPED`), the sides are worked out at `p`
   from the light grid as `frontend::light_sides_at` does on the CPU: `light_sides`
   (`lighting.wgsl`, the console's own function, joined into the free-glyph module) for the four
   cells about `p`, mixed bilinearly. The tilt stays the vertex's.

The title's marks come out exactly as §2's formulas: a lattice dab's colour is
`(base + warm · S)(1 − w · B)` with `S` in channel 0; a cloud's dab's is its body times its hue,
plus the lamps through `lamp_tint = hue · lit` and `through = 0.5 (1 − cover)`, times `calm` from
the field. The CPU's formulas stay for the wash, the emitters' tints, and the channels and lamps.

### 4.5 Twinkle through the morph

`u = fract(twinkle_rate · time + twinkle_phase)`; the blend is `sin²(π u / duty)` while
`u < duty`, else 0. While the blend is above 0 the vertex stage sets `MORPH` in the glyph's flags
and writes `into` and the blend to the morph; at 0 it leaves the flag clear, so the glyph is
drawn by the plain path. So the glyph turns into `into` and back once a beat, spending `1 − duty`
of it as itself, and the fragment stage (`morphed`, `MORPH_SWELL`, `MORPH_SETTLE`) is unchanged.
A glyph the client already morphs takes no twinkle (refused in debug builds).

### 4.6 The permutation, and what stays bit-identical

- `free_glyph.wgsl` gains `override MOTION: bool = false`. The renderer builds the free-glyph
  pipelines twice (still and moving), each plain and HDR, as the console's are for
  `REAL_LIGHTS` (`pipelines.rs` `scene_with`). No second shader.
- With `MOTION` off the vertex stage is today's: it copies its inputs. With it on, a glyph whose
  record is no motion returns before reading anything else, with the same copies. The fragment
  stage is untouched in both (`MORPH`, the sky mask, the bands, shape light, bloom after it).
- The frame draws the moving pipelines when it has any record with motion, else the still ones.
  So every frame without motion (all of a run today, and every golden) is drawn by the same
  arithmetic as before: the engine change alters no golden.
- New bindings in the free-glyph group: the records (storage, `VERTEX`), the field (texels),
  and the light grid's two textures at `lighting.wgsl`'s own numbers (9 and 10), the same
  textures the console binds. The layout is shared by both permutations, so the records'
  buffer is always bound: one record of zeros while there are none.

### 4.7 The API

Engine (`frontend/quads.rs`): `GlyphMotion` and its flag constants; `FreeGlyphs::motion:
Option<Vec<GlyphMotion>>`, sent with `vertices` whenever they are, one a quad (an empty vec: no
motion); `FreeGlyphs::field: Option<Field>`; the new `FreeGlyphParams` fields.

Client (`render/free_glyph.rs`): `FreeGlyph` gains `motion: Option<Motion>`, `None` for every
glyph pushed today:

```rust
pub struct Motion {
    pub drift: Option<Drift>,     // velocity (px/s), wrap per axis (from, period), gate
    pub flicker: Option<Flicker>, // depth, rate, phase, wave (Sine | Noise), gate
    pub warm: Option<(LinearRgb, u8)>, // the colour a channel scales, and the channel
    pub twinkle: Option<Twinkle>, // into: char, rate, phase, duty, gate
    pub lamps: Option<Facing>,    // inward, through, tint
    pub live_sides: bool,         // shape light from the light where it is now
    pub fade: u8, pub dim: u8,    // field channel masks
}
```

`compose` writes the record beside the quad (the atlas slot of `twinkle.into` as a morph's is
found) and the centre from the glyph's place, scale, and cell. Gates are the client's: it maps
its switches to the 8 bits each frame (§4.9).

### 4.8 Retained upload

Nothing new: the quads and records are compared and re-sent only when they changed
(`free_glyph::compose`'s `Sent`; the renderer keeps them in `store.rs` `Growing`, which now holds
the records too, `STORAGE` usage). When the records' buffer grows, the free-glyph bind group is
made again, as it is when a texture is made anew. Per frame only `FreeGlyphParams` is written
(already true; it grows by about 350 bytes, most of it the lamps).

The title then sends its dabs once a layout or switch change, not 20 times a second.

### 4.9 Frame pacing and the switches

**Pacing.** Today `title_scene::still_for` lets the host wait until the next dab moment
(`Frame::wait`, at most `host::pump::MAX_WAIT`, 100 ms), at `frames` a second (30 in
`assets/data/title.toml`) rounded up to a multiple of 20. With moving dabs the title is no longer
still between moments: the port makes `still_for` round to the wash's moments (10 a second), so
every wash moment is a frame and the frames are evenly spaced, at `frames` a second at least.
Raising `frames` (towards the display's rate) is the port's follow-up: the CPU cost per frame is
then the particles' and the uniform, the GPU's the vertex work below. With every gate off and no
channel moving, nothing changes between wash moments, as now.

**Switches.** The engine knows none; the client sets the gates:

| Term | Gate |
|---|---|
| drift | `motion`, and off under "Reduce motion sickness" (`view_motion`), as #2533 asks |
| flicker (stars, lava, windows) | `flicker` |
| flicker (the water's glitter) | `glyph_animation` |
| twinkle | `glyph_animation` |

Drift and sway are the motion that moves large parts of the screen, so they go under "Reduce
motion sickness"; flicker and twinkle stay on under it. Note: today that setting does not still
the clouds (only `motion` does, `settings/mod.rs` `effective_effects`); the port changes that.
Reduced effects turns every switch off: a still painting, as now.

### 4.10 Perception

Visual only. The GPU evaluates presentation values the client chose; nothing reaches the core,
and the time is visual time, so `--freeze-time` captures are the same every run. In the game the
client gives motion only to glyphs it draws from the perception snapshot (as every free glyph
is); a motion never reveals anything the snapshot does not hold.

## 5. Cost per glyph

- **Bytes.** A glyph is 4 vertices of 128 bytes (512); its record adds 112, once. The title has
  10 000 to 20 000 dabs at 1280×720 (`render/title/tests.rs` asserts more than 8 000; the lattice
  is about 225 × 88 places) and up to about three times that in a large window with small cells
  (the same test bounds it). Today it re-sends 5 to 10 MB of quads 20 times a second; after, 6 to
  12 MB once.
- **Vertex work**, per vertex (the quads are indexed, so 4 vertices a glyph): drift a few
  multiply-adds and a floor; flicker one `sin`; lamps about 20 operations each (5 lamps on the
  title, clouds only); the field 4 loads; `SIDES` 4 calls of `light_sides`, each 5 loads of
  flags and 5 of light, about 40 loads. For 20 000 shaped dabs that is about 3 million texel
  loads a frame, far less than the console's per-pixel lighting of the same window. The engine
  PR measures it on the shipped title (before and after, frame time on the owner's Mac and on
  lavapipe); if `SIDES` costs too much, the fallback is a per-cell sides texture the client
  writes at the wash's moments (4 loads instead of 40).
- **Off-screen dabs.** The clouds' dabs off the window are drawn (clipped, no fragments): one
  wrap period is about 1.5 windows wide, so about a third of the clouds' quads cover nothing.

## 6. GPU tests

In the engine, on the shared device (`renderer/test_gpu.rs`), in the style of `burn_tests.rs`:

1. Still glyphs are unchanged: the same glyphs drawn with no records, and with records of no
   motion through the moving pipeline, give the same bytes.
2. Drift: a glyph is at `centre + velocity · time` within half a pixel, and wraps at its period;
   with its gate off it is at its centre.
3. Continuity: two frames 1/240 s apart differ by no more than the motion allows (place by
   `velocity / 240` plus a pixel; colour by the flicker's slope).
4. Flicker: at the beat's low point the colour is `(1 − depth)` of the base, at its high point
   the base, within 1/255; the warm colour follows its channel.
5. Twinkle drives the morph: at a blend of 0 the glyph matches the plain glyph to the byte; at
   the beat's peak it matches `into` drawn plainly; between, it differs from both.
6. The field and the lamps: a fade channel of 0 hides the glyph; a glyph facing a lamp is lit
   more than one turned from it.
7. `SIDES`: a moving glyph's shape light at a place equals a still glyph's given the CPU's
   `light_sides_at` there, within 1/255.

Plus `bytes.rs` layout tests for `GlyphMotion` and the grown `FreeGlyphParams`, and
`shaders.rs`'s uniform-layout test.

## 7. Slices

1. **Engine** (this design's PR to build; independent review): the record, the field, the
   params, the permutation, the bindings, `compose`'s records, the GPU tests,
   `docs/dev/client.md`. No producer uses it; no golden changes.
2. **Title port** (follow-up issue): the dabs as records, the wash's channels and lamps and
   field per frame, the cover as field channel 0, `still_for` on the wash's moments, the gates.
   Alters the `main-menu` golden (`tests/golden/manifest/screens.toml`: the title behind the
   menu; float differences between the CPU's and the GPU's `sin`); captures and a clip on the PR.
3. **Title frame cap** (follow-up): raise `frames`, measured.
4. **First game uses** (follow-ups): a torch or candle's flicker (the `NOISE` wave) and a night
   sky's twinkle. Each brief first checks what exists: a torch on a wall is a console cell, and
   the console's animation table (`GridAnim`: `wave`, `shimmer`, `cycle`, `flow`) already
   animates cells on the GPU; free-glyph motion is for glyphs on the free layer.

## 8. Risks

- **Float drift with time.** `sin(2π(rate · time))` in f32 loses precision as visual time grows
  (after 10 hours, about 0.01 of a beat at 1 Hz). The CPU's formulas have the same limit today.
  If it shows, the client sends a time base with the params and the shader evaluates
  `time − base`.
- **Bilinear field instead of per-point values**: the stars' veil is read from cells (about 20 px
  tall; the clouds' coarse noise is about 45 px at its finest at 1280×720) and the cover from
  cells eased between centres instead of stepped. Both are small changes of look, shown on the
  port's PR for the owner.
- **Vertex cost of `SIDES`** (§5): measured before the port merges.
- **The web**: covered by the particles' precedent (§3), but the web smoke test is not blocking
  in CI; the port's PR runs `cargo xtask web-smoke` and looks at the title.
- **Records out of step with quads**: one a quad, sent together; `compose` builds both from the
  same glyphs, and a length mismatch is refused by the renderer (debug assert, the layer drawn
  still).

## 9. Considered and not chosen

- **Keyframe interpolation** (the CPU paints moments and the GPU eases between them): the
  owner chose evaluation on the GPU.
- **The record as more vertex attributes**: four copies a glyph (448 bytes instead of 112) and a
  new vertex layout for every glyph, moving or not.
- **The clouds' noise on the GPU** (veil and cover worked out per glyph): it copies the title's
  noise into the engine; the field keeps the engine generic.
- **The light grid for the clouds' colour**: on the title the light grid holds the wash (the
  sky's colour), not the lamps' light on a cloud, and a scalar light has no facing.
- **A sway term**: neither the title nor the first game uses need one (no speculative fields);
  added with the use that does.
