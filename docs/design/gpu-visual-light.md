# GPU visual light: the GPU renders core's light into the picture

**Built; this file is history** (#2544: slices 1 and 2 in #3353 and before it, slices 3 to 8
together in one PR, as the owner asked on 2026-12-12: "the end state in one PR", no second light
path). What is current is `docs/dev/rendering.md` "Visual lighting" and "Dynamic light", and
`docs/dev/client.md` (`Frame::light`, `Frame::light_params`); the numbers are in
`docs/dev/optimizations.md`.

**As built, where it differs from the text below:**

- **One PR, one path.** The compose pass does all of §9's slices 3 to 8 at once; the CPU
  composite, `modulation.rs`, `shadows.rs`, the CPU cloud noise, `would_repeat`, and
  `LightInputs` are deleted. `rising_light.rs` keeps only the per-turn bookkeeping (§5).
- **UV is folded on the CPU** when the light is packed (`UV_TINT`), so everything on the GPU is
  red, green, and blue; a UV light's hue drift turns its folded colour.
- **The modulation has its own target** (`light_mods`, one texel a light, a first draw of the
  pass), not a row of the light texture (the review's finding 3), and both modes read it.
- **Walls take the table's lights in the compose pass in both modes** (reach and share on wall
  cells too), so torch-lit walls flicker (the review's finding 2).
- **Moving lights and the spell effects' lights are free lights**: no reach or share is packed
  for them per frame (§5 kept `transient_cells` on the CPU). The GPU lights every lit cell they
  have a straight way to past the walls the player knows, times what a shadowed room keeps (a
  byte in the reach texture). So an unknown cell stops nothing (before, a light in an unknown
  cell lit nothing unless a spell had marked the cell open), and `SpellLights::open` is gone.
- **The sky layer is the sun's by day and the brighter moon's by night**; the other moon's
  light is in the base light and casts no creature shadow (the review's finding 6).
- **The time is in the compose pass's own parameters**, written only on a frame that composes
  (the frame's uniform is the vertex stages').
- **No creature-shadow switch** (the review's finding 10): `Settings::creature_shadows` is off
  with reduced effects and at the lowest quality, nothing else.
- **The lowest quality** is `LightMode::Flat`: a third pipeline of the map's console
  (`FLAT_LIGHT`), the compose pass still making the per-cell light once a turn; "unlit" was not
  built.
- **The death sheet** takes the snapshot's steady light (`VisualLight::sample`), with no
  flicker, creature shadows, or lights of the client's own (the review's finding 7).


## 0. What was asked

The owner, 2026-12-03: "core's gameplay light is the simple CPU model that is strictly required
for LOS. GPU does everything that is required to render that into visual representation." His
follow-ups on #2544, which this design keeps as given:

- the GPU starts from core's perceived per-cell light, sent when it changes (about once a turn),
  and adds the visuals on top; it does not recompute light spread;
- flicker noise is GPU-only, any 32-bit hash will do;
- gameplay light stays tested in core; the visual side gets engine GPU tests and fixed-time
  captures;
- core's light is a mask at every quality level: only cells in LOS get visual light and effects,
  applied after anything that blurs; the lowest quality level draws no visual light at all;
- light sources whose light reaches seen cells may be sent to the GPU, even around a corner
  (the one exception to the snapshot rule); only noticed creatures cast shadows;
- 2026-12-07: "we want correct visuals in each case": creature shadows for **every** light,
  short-lived ones included, chosen on measured cost; "i am kinda leaning on just doing GPU stuff
  on GPU"; "in reduced effects mode, there is no creature shadows"; the light slots a number in
  data ("perhaps we bump the slots to 64"); the lowest quality "b if it's just as cheap".

**What exists to build on.** Dynamic light (#2243, #2354–#2356; `render/light_sources.rs`,
`lighting.wgsl::sources_at`) already sends the perceived point sources (position, falloff,
colour) and per cell a reach bit per light and a share, and sums them on the GPU, with 2D wall
shadows. This design makes that the one way light reaches the GPU, in both modes: basic light is
the same data summed at cell centres instead of per pixel.

## 1. The baseline (main, before any slice)

**Method.** Main @ `f631a3772` (no change to `render/`, `renderer/`, or `ui/presentation.rs`
between it and `eb654b4de`), release with the test world, frame pointers
(`-C force-frame-pointers=yes`), line tables, with the throwaway instruments below compiled in but off (each a check of an
environment variable). On Linux, a hardware GPU, offscreen (`--capture`,
`ASCMEARC_DRAW_EVERY_FRAME=1`, so every frame is drawn), 1920x1080, scale 1, no audio, under the
measurement lock. **Per-frame CPU** is measured: the process's user + system CPU of a run of
1010 frames less that of a run of 10, over 1000, five rounds of every scene in turn (median and
range). **Bytes** are measured: a temporary instrument (not committed) in `Renderer::take` printed
the light's bytes each time a frame carried light, over 1000 frames. **Shares** are measured by
`perf record -m 64 --call-graph fp` over 2010 frames; a share times the frame's CPU is computed.

Scenes: **hub**, the showcase's torch-lit room (four flickering torches,
`--scenario showcase`); **dusk**, the market square of Cēaptūn at 17:30 in clear weather (lamps
and torches, open sky: a replay of `ceaptun` with `skip:9h weather:clear skip:30m`). Each in
basic light, dynamic light (`--lighting dynamic`), and with the Flicker switch off (`steady`,
`[effects] flicker = false`).

Scene **fight**: the arena with a fireball flying in (`effect:fireball@20,10>30,14`, a replay).
Offscreen runs are unpaced (about 2,500 frames a second), so 1000 frames cover well under a
second of visual time: the numbers are per frame, not per second.

| Scene, mode | CPU per frame, ms (measured: median [range], 5 runs) | Light upload per frame (measured) | Light work's share of the CPU (measured, perf) → ms (computed) |
|---|---|---|---|
| hub, basic | 0.359 [0.341–0.375] | 173 KB, every frame | `lighting::update` 17.1 % + `take_texels` 7.0 % → 0.086 |
| hub, dynamic | 0.371 [0.344–0.395] | 243 KB, every frame | |
| hub, flicker off | 0.185 [0.162–0.197] | 0.2 KB (1 upload in 1010 frames) | |
| hub, dynamic, flicker off | 0.216 [0.179–0.230] | | |
| dusk, basic | 0.448 [0.422–0.511] | 173 KB, every frame | 30.0 % + 5.9 % → 0.161 |
| dusk, dynamic | 0.483 [0.478–0.495] | 243 KB, every frame | |
| dusk, flicker off | 0.198 [0.100–0.200] | 0.5 KB (3 uploads in 1010 frames) | |
| dusk, dynamic, flicker off | 0.223 [0.161–0.244] | | |
| fight, basic | 0.390 [0.367–0.418] | not measured (the composite runs every frame while a spell is live) | 21.5 % + 8.1 % → 0.115 |
| fight, dynamic | 0.428 [0.415–0.436] | | |
| fight, flicker off | 0.373 [0.366–0.380] | | |
| fight, dynamic, flicker off | 0.431 [0.427–0.458] | | |

**What it says.** In a still scene the flicker alone costs 0.17 ms (hub) to 0.25 ms (dusk) of
CPU a frame (measured: flicker on less off) and 173 KB (basic) or 243 KB (dynamic) of upload a
frame (measured); with it off the light is sent once. In a fight the spell keeps the composite
live, flicker or not (fight, flicker off: 0.373 ms). That per-frame work, and nothing else, is
what this design moves.

**The GPU side** (lavapipe, Mesa's software GPU, as the weakest GPU at hand: its work is CPU work;
3 runs, 100 frames, flicker off, ms a frame, measured): hub basic 39.1 wall / 646 CPU, dynamic
38.6 / 628; dusk basic 50.8 [45.2–53.7] / 656, dynamic 60.0 [45.5–62.1] / 682. Dynamic light's
per-pixel light and wall trace is not measurable in the hub (4 lights) and costs about 4 % of
lavapipe's CPU at the dusk square (13 lights), its wall time within the runs' spread. No
integrated GPU or browser was measured.

## 2. Today's CPU visual light, piece by piece, and where it goes

Today `lighting::update` (`render/lighting.rs`) runs `VisualLight::composite_with` whenever its
skip test (`would_repeat`) fails: with a flickering source in view, every frame. It rebuilds the
whole grid from the snapshot (base light, every source's contributions) and folds the per-frame
pieces in, then `take_texels` packs the two textures (`Rgba32Float` light, `Rgba8Uint` flags)
and the host uploads them. After this design the client packs the snapshot's light **once per
turn** (when `Game` or `Shadows` changes, or the grid moves), and every piece that moves with
time runs on the GPU.

| Piece | Today (file) | Per turn or per frame today | After: on the GPU | What the client sends instead |
|---|---|---|---|---|
| Base light (ambient, bounce) and the sources' contributions | `lighting.rs` `composite_with` | every composite | Summed per cell by the compose pass (§3) | Per turn: base light per cell; the point sources (at most the slots in data, default 64, §8) with reach bits and share per cell, as dynamic light sends them today (`light_sources.rs` `Collector`), now in basic light too |
| Hue tint and intensity (flicker, dips) | `modulation.rs` `modulation`, `hue_tint`, `noise`, `dip` | every frame with an unstable source | A WGSL port in the compose pass, per light, from the frame's visual time (`FrameParams::time`, exists); any 32-bit hash | Per turn: each light's key and its preset's `stability` (`content/light.rs` `Stability`) in the light table |
| The intensity gain after shading | `lighting.rs` (`gains`, `gain_byte` in flags green) | every frame | Computed in the compose pass as today (drawn-light-weighted mean), written to the light texture's alpha | Nothing |
| Saturation (darkvision's greying) | light texture alpha | every composite | Read from the flags' green byte, which gain leaves | Per turn, in the flags |
| Creature shadows | `shadows.rs` (`Shadows::compute`, shadowcast twice per creature and source; the snapshot's sources only) | per turn (`shadows::update`) | A trace in the compose pass and in dynamic light's per-pixel walk, for every light, short-lived ones included (§4) | Per turn: a `CASTER` bit in the flags on each noticed creature's cell; the sky's shadow step in a uniform |
| Sun and moons | core's contributions; `lighting.rs` | every composite | The sun's light summed in the compose pass, so clouds can scale it | Per turn: the sun's light per cell (only under the open sky; 1×1 otherwise) |
| Cloud shadows | `clouds.rs` `Clouds::shade`, recomposited 10 times a second | 10 Hz while they show | Ported to the compose pass (value noise of the level position and time) | Per turn: on or off, the level's scale and wind; the `motion` switch |
| Darkvision (glow, saturation) | `lighting.rs` `darkvision` | every composite | Stays per turn on the CPU (§5) | Per turn: its glow folded into the base light, its saturation in the flags |
| Rising light | `rising_light.rs` `Easing` | every frame for 0.12 s after a rise | The ease's curve per frame in the compose pass | Per turn: per cell the share the rise starts from (`Rgba8Unorm`, 1×1 when nothing rises) and the visual time it starts; `Easing` keeps its per-turn bookkeeping on the CPU |
| Spells' flashes and their fade | `lighting.rs` (`flash_share`, `flash_bounce`) | every frame while a flash fades | Flash sources are lights of the table with a fade slot, never darkened; their bounce light (part of the base light today) is a layer of its own, scaled by the slowest fade, as now | Per turn: the flash bounce per cell (1×1 when there is none). Per frame while a spell plays: the fades (a few floats) |
| Spells' darkening, slow eyes | `SpellLights::keep`, `LightInputs::eyes` | every frame while they run | Factors in the compose pass and the console's `dim` (exists) | Per frame while they run: two floats |
| Moving lights (missiles, spell effects) | `lighting.rs` `transient_cells`, `Transients`, `SpellLights` | every frame while one moves | Lights of the table, summed like the others, and shadowed by creatures like the others (§4) | Per frame while one moves: its place in the table, and the reach and share of the cells it lights (§5) |
| UV light's violet | `UV_TINT` | every composite | In the compose pass (dynamic light has `uv_tint` already) | Nothing new |
| Field light (particles' light range) | flags blue and alpha | every composite | Unchanged: steady per turn by definition | Per turn, in the flags, as today |
| The upload | `take_texels`, `Renderer::take` | every frame with flicker | The compose pass writes the light texture on the GPU | Per turn: the textures above; per frame: uniforms only |

## 3. The shape after

**Per turn** the client packs, from the perception snapshot only (`PerceptionView`), what today's
composite computes without time: base light (with darkvision's glow, the lights past the cap,
and the walls' flat light), the flags (with saturation in green), the light table and each
cell's reach and share, the sun's light, the flashes' bounce, the ease's start, and the
creatures' `CASTER` bits. Sent in `Frame::light` when it
changes, as now.

**Per frame** the client sends a few uniforms: the flashes' fades, the spells' darkening, slow
eyes, and a moving light's place. Visual time is in the frame uniform already.

**On the GPU**, one new pass before the scene pass, the **compose pass**: one fullscreen-triangle
draw into the grid-sized light texture (today a CPU-written texture, then a render target too),
per cell: base + sun · cloud(cell, t) + bounce · fade(t) + Σ over its reach bits of the light's modulation(t) ·
fade · colour · falloff at the centre · share · creature shadow (§4), eased, times the
darkening and the eyes; alpha the gain. Every shader that reads the light texture today (the console, wall and shape light,
the particles, the glow, the free glyphs) reads it unchanged. In dynamic light the pass leaves
the point lights out of the texture, as now; `sources_at` multiplies each light by its
modulation, which the pass writes to one extra row of the texture (one texel per light), so it is
computed once a frame, not per pixel. The pass is skipped when nothing in it moves (no unstable
light, no clouds, no ease, no live spell, the uniforms' bytes the same): a still scene costs
nothing.

**Bytes per turn** (computed from the measured grid, 8673 cells at 1920x1080): base light 16,
flags 4, reach and share 16 bytes a cell at 64 slots (8 at 32), about 312 KB (243 KB at 32
slots, which is what dynamic light uploads every frame today); the sun's layer (`Rgba16Float`, 69 KB), the flashes' bounce (69 KB), and the ease's
start (`Rgba8Unorm`, 35 KB) only on turns that have them. Per frame: under 0.2 KB of uniforms,
plus the reach and share (139 KB at 64 slots) on frames a moving light moves.

**What it adds**: one shader (`compose_light.wgsl`), one pipeline, three per-turn layers (each
1×1 when unused), one pass and draw when something moves (encoding today is about 0.35 ms for 14 passes in play, #2537: about 0.025 ms
a pass, computed), the light texture gaining `RENDER_ATTACHMENT` and one row, the light table's
stability fields (about 24 bytes a light), and the uniforms above. What it removes: the
per-frame composite, `would_repeat` and `LightInputs::still`, and the per-frame upload.

**Look changes, called out** (each slice shows them with captures at several `--freeze-time`
values):

1. Flicker follows a new hash: the same amounts, speeds, and dips (data unchanged), another
   pattern (the owner allowed it).
2. Cloud shadows drift smoothly instead of in 10 steps a second.
3. Creature shadows are traced (a straight walk from the light) instead of shadowcast: the
   same `KEEP` and `REACH`, a slightly different outline; and short-lived lights now cast them
   too (today none does, §4).
4. Past the light slots on the grid (64 by default, §8) the rest are steady (no flicker); today
   both modes flicker all of them.
5. Darkvision measures the snapshot's light without the flashes' fade and the ease: during a
   flash or a 0.12 s ease, darkvision's glow is a little brighter than today.

## 4. Creature shadows, for every light

**Today.** `shadows.rs` shadowcasts each perceived source twice per noticed creature in its
light, once per turn, and keeps per source the cells behind the creature with the share they
keep (`KEEP` 0.4 next to it, all again at `REACH` 3.5 cells). Basic light scales each source's
contribution by its own keep; dynamic light folds the keeps into its one share per cell.

**What the test shows** (the hub with a rat summoned between its four torches, `goto:13,13
summon:rat@7,16`; the captures are on the PR):

- **Both paths draw one shadow per light.** The CPU computes four distinct shadows of the rat,
  one per torch, each pointing away from its torch: (8,17) from the torch at (3,12), (6,17) from
  (11,12), (8,15)–(9,15) from (3,19), (5,15)–(6,15) from (11,19) (measured: the `Shadows` of
  that turn, printed by the prototype). Basic light draws each source's keep on its own; dynamic
  light merges them into one share per cell, which makes each cell's centre exactly what basic
  light draws, so it shows the same four.
- **They are hard to see in that room**: each takes 56–60 % of one torch's light on cells that
  four torches light past full, so after the exposure's knee a shadow is a few levels of 255
  (measured against the same capture without the rat: 16 pixels of the room darker by 3 levels
  or more; amplified eight times on the PR it shows as a faint X). That is the tuning (`KEEP`, the light's strength), not the model.
- **A creature carrying a light hides its own shadows**: a kobold (`assets/data/creatures/
  kobold.toml`, `light = "torch"`) in the same place lights its surroundings itself, and a
  creature never shades its own light, so its shadows vanish.
- **Short-lived lights cast none today.** `Shadows::compute` reads the snapshot's sources; a
  missile's light, a spell effect's light, and a fireball's burst (`Transients`, `SpellLights`)
  are in no snapshot. With the prototype of option (a) below, the burst throws the rat's shadow
  away from it (capture on the PR); without it, none.

**The options for every light** (the owner, 2026-12-07: correct visuals in each case, chosen on
measured cost):

| | How | Measured cost | Correct for short-lived lights |
|---|---|---|---|
| (a) CPU, on events | `Shadows::compute` again whenever a short-lived light appears, moves, or ends; a fireball in flight moves every frame, so it runs every frame while one flies | Measured (prototype, `Instant` around each call, 400 frames): a full recompute 22 µs in the hub (4 lights, 1 creature), 87 µs at dusk (14, 7), 105 µs in the fight (11, 10); the fireball's own shadows 16.5 µs a frame (max 25.5). While it flies: about 0.12 ms of CPU a frame (computed), and the reach and share re-sent every frame, 69 KB at 32 slots or 139 KB at 64 (computed) | Yes, exact shadowcast |
| (b/c) GPU trace | A `CASTER` bit in the flags; the walk dynamic light already does per pixel against walls (`lighting.wgsl::shadowed`, #2354–#2356) multiplies by `keep(distance behind the caster)` at each caster cell it crosses. In basic light the compose pass walks once per cell and light; in dynamic light the per-pixel walk does it | Measured proxy: dynamic light's per-pixel trace against walls costs nothing measurable on the hardware GPU and, on lavapipe, nothing in the hub and about 4 % of its CPU at dusk (§1). The creature test adds a flag test per step of the same walk, no steps (computed). In basic light the walk runs per cell, 8673 of them, instead of per pixel, 2.07 million: about 240 times fewer (computed). No per-frame CPU or upload | Yes, every light in the table alike |

**Recommendation: the GPU trace (b/c), for every light**, as the owner leans ("doing GPU stuff on
GPU") and the 2026-12-03 rule says. The measured cost does not argue against it: option (a) spends about 0.12 ms of CPU and
69–139 KB of upload a frame in a fight with one fireball in flight, and more with every
creature and light; the trace costs nothing measurable on the hardware GPU and about 4 % on lavapipe
in the busiest scene, as dynamic light already does today. Not measured: an integrated GPU and
the web. Reduced effects and the lowest quality draw no creature shadows at all, so a weak
machine has a way out. It removes `shadows.rs` and its per-turn
shadowcasts, puts the short-lived lights' shadows where the others are, and needs one flag bit.
In basic light it is one walk per cell and light in the compose pass (8673 cells; at most
`REACH` past each caster matters); in dynamic light it adds one flag test per step of a walk that
already runs.

What it changes: a traced outline instead of a shadowcast one (look change 3); a caster off the
grid's one-cell margin shades nothing on screen; the sun's and moons' shadow lines become a walk
from each cell toward the sky emitter (its step and length a uniform, from
`Emitter::shadow_steps(CREATURE_HEIGHT)`), one sky direction a frame: the sun by day, the
brighter moon by night.

**Reduced effects.** Reduced effects is a setting (`Settings::reduced_effects`, `--reduced-effects`),
not a graphics quality: `Settings::effective_effects` turns every `EffectSwitches` field off
but blood and the spell glow (`settings/mod.rs`). Creature shadows get a switch of their own
there, off under reduced effects as the others are. With the GPU trace the client then sets no
`CASTER` bits and a uniform tells the walk to skip the test; with option (a) `Shadows::compute`
is not called. Either way nothing runs.

## 5. What stays on the CPU, and why

| Stays | Why |
|---|---|
| Packing the snapshot's light per turn (base light, flags, the light table, reach and share) | It is core's perceived light, sent when it changes, as the owner asked; the GPU never recomputes the spread |
| Darkvision | Per turn, a function of the snapshot's light with no time in it |
| `Easing`'s bookkeeping (which cells rose, the level, the turn) | Per turn; the GPU does only the curve |
| A moving light's reach and share (`transient_cells`) | Only while a missile or a spell effect moves (well under a second a cast); a GPU walk would need the unknown cells and the effects' `open` cells as new flags. Revisit only if a profile of a fight shows it |
| The title's wash and the death scene's light (`VisualLight::show`) | Their own light models (#2545 items 4 and 5, "stays"); they go through the compose pass with an empty table |
| The light the death sheet takes (`render/death.rs` `Sheet::take`, `VisualLight::sample`) | Taken once, when the player dies: the steady per-turn light without flicker; no GPU readback |
| `keep()` for the glow and altar halos (`ui/spell_glow.rs`, `ui/altar_halo.rs`) | It is the spells' darkening and the eyes, the client's own numbers, already uniforms |

## 6. The CPU readers of today's light

| Reader | Where | After |
|---|---|---|
| Free glyphs lit on the CPU (`glyphs::lit`: `VisualLight::sample` + `lighting::shade`, floor × `keep`) | `ui/glyphs.rs`, `ui/dying.rs`, `ui/missiles.rs` | Lit in `free_glyph.wgsl`'s vertex shader from the light texture, as #2554 moved shape light's sides: the instance carries its unlit colour, its floor, and its home cell (about 12 bytes more); its instance stays the same while the light flickers |
| Shape light's sides | `lighting.wgsl::light_sides_at` | On the GPU already (#2554) |
| Darkvision | `lighting.rs` | Per turn (§5) |
| Rising light | `rising_light.rs` | Per turn on the CPU, the curve on the GPU (§2) |
| The death sheet | `render/death.rs` | The steady per-turn light (§5) |
| The death scene's night (`ui/death_burn.rs`, `shade` of the title's wash) | | Unchanged: the title's own light |
| Dumps and the CLI | `ascmearc-cli` | None reads the visual light (they read core's) |
| Tests | `lighting.rs`, `light_sources_tests.rs`, `shadows.rs` | Packing tests stay in the client (the packed light is the perceived light; shadows; clouds only on the sun's light); time and maths move to engine GPU tests that read the composed texture back (`renderer/tests.rs`, `#[ignore]`d as the drawing tests are) and to fixed-time captures |

## 7. What must hold, and how

| Rule | How it holds |
|---|---|
| The perception rule | The client packs only from `PerceptionView`; sources come from `light_sources()`, which holds sources whose light reaches seen cells (the owner's exception); shadow casters from `view.actors()` (noticed creatures), as today |
| Gameplay never reads it | All of it is in the client and the engine; core is not touched |
| `--freeze-time` captures reproducible | Modulation, clouds, and the ease are pure functions of the frame's visual time and per-turn data; the ease begins at visual time 0 when frozen, as today |
| Effects subtle | The stability data is unchanged; look changes are listed in §3 with captures |
| The look unchanged | §3's list; each slice posts before/after captures at the same settings |
| The web build | WebGPU only on the web (`docs/dev/client.md` "The engine's renderer": wgpu's `webgpu` alone on wasm32); an `Rgba32Float` render target with no blending is core WebGPU; `cargo xtask web-smoke` per slice |
| Dynamic light | Built on, not beside: its light table, reach, and share become the one path; its per-pixel `sources_at` and `shadowed` stay as they are, times the modulation row |
| LOS mask | Slice 2: after bloom, the glow, and the heat haze, a pixel whose map cell is not `LIT` takes none of them; a cell the rules say a spell effect or burning missile was seen over in the dark (`MARKED`, the particles' marks) counts as in sight (built: `docs/dev/client.md` "The LOS mask") |
| Lowest quality | Slice 8 (§8) |
| Reduced effects | No creature shadows (§4): nothing of them runs |

## 8. The light slots, and the lowest quality

**The light slots are a number in data** (the owner: "make the gpu slots adjustable in data …
perhaps we bump the slots to 64"): `slots = 64` at the top of `assets/data/lights.toml`, checked
on load to lie in 1 to 96. The light table becomes a storage buffer of that length (WGSL's
uniform arrays are sized at compile time; the web's WebGPU reads storage buffers in fragment
shaders), and the reach texture `Rgba32Uint`: up to three words of reach bits and one of share.

| | 32 slots (today) | 64 slots |
|---|---|---|
| Light table (computed: 32 bytes a light today, 56 with the stability fields) | 1.8 KB | 3.6 KB |
| Reach and share per cell (computed, 8673 cells) | 8 B, 69 KB | 16 B, 139 KB |
| Per pixel in dynamic light / per cell in the compose pass | four reach reads of 8 B; a loop over the lights present | four reads of 16 B; the same loop: its length is the lights present, not the slots |
| Lights in the measured scenes | hub 4, dusk square 13 (measured) | the same |

So 64 costs 70 KB more per turn's upload and twice the reach texture's reads; the work per
light is unchanged. Past the slots, a light is drawn steady (look change 4).

**The lowest quality** (the owner: "b if it's just as cheap"): seen cells drawn with core's
per-cell light, flat: one light read per pixel, no interpolation, flicker, glow, shape light, or
shadows; dark cells stay dark; remembered greyscale, unseen black. Unlit (every seen cell at its
own colours) skips that one read. Both are one texture load apart per pixel (computed); slice 8
measures both and keeps the flat light unless it is clearly dearer.

## 9. Slices

Each is one PR, measured as "Performance PRs" asks (`ops/agents/rules.md`) where it claims a
saving, with the docs it changes (`docs/dev/rendering.md` "Visual lighting", "Dynamic light").

| # | PR | Gate |
|---|---|---|
| 1 | **Free glyphs lit on the GPU**: `glyphs::lit` moves into `free_glyph.wgsl`; the instance carries unlit colour, floor, and home cell | Captures of the hub, the arena with a missile, and the title the same to the eye (same maths); free-glyph bytes per frame no longer change with flicker; engine test of a lit glyph |
| 2 | **The LOS mask last**: bloom's halos, the glow, and the heat haze stop at the edge of `LIT` cells | Capture of a bright light at the edge of sight: nothing past it; engine test of the mask |
| 3 | **Flicker on the GPU**: the per-turn packing (light table with stability, reach and share in basic light too), the compose pass, gain in the light texture's alpha, saturation in the flags, the modulation row for dynamic light. Clouds, ease, spells, eyes still recomposite on the CPU while live | Hub: no composite and no light upload between turns (measured, both modes); `--freeze-time` captures at 0, 1, 2.5 s the same run to run; flicker captures before/after; web smoke |
| 4 | **Cloud shadows on the GPU**: the sun's layer, the noise in the compose pass | A clear day on the overworld: no light upload between turns (measured); captures and a GIF |
| 5 | **Rising light on the GPU**: the ease's start per turn, its curve in the pass | Opening a door: no composite during the ease (measured); clip before/after |
| 6 | **Spells, flashes, eyes, moving lights**: fades and factors as uniforms, moving lights in the table; `would_repeat`, `LightInputs::still`, and the per-frame composite removed | Arena with four spells: light CPU per frame and bytes before/after (measured); clips |
| 7 | **Creature shadows on the GPU, for every light**: the `CASTER` flag, the trace in the compose pass and in `sources_at`'s walk, the sky's shadow line; the creature-shadow switch off under reduced effects; `shadows.rs` removed | The rat between four torches and under a fireball's burst: captures before/after (every light throws its shadow); the GPU cost per frame on lavapipe and a hardware GPU before/after (measured); per-turn CPU before/after |
| 8 | **The lowest quality draws core's flat light** (§8) | Captures at Low; the frame time against unlit (measured); engine test |

Slices 1 and 2 are independent of the rest and of each other. 3 comes before 4–8; 4 to 8 are
independent of each other after it. Slice 3 also makes the light slots a number in data (§8).

## 10. Questions left for the owner

None blocks building. The owner's 2026-12-07 answers are folded in: §4 (creature shadows on the
GPU, off under reduced effects) and §8 (the slots in data, default 64; the lowest quality on
core's flat light).
