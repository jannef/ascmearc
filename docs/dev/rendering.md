# Rendering, visual lighting, and effects

The rules are in `spec/03-rendering.md`; the seam, the renderer's calls, and the hosts are in
`client.md`. This file keeps what spans the client's `render/` and `ui/` and the engine's WGSL:
what the picture may read, the order of the layers, how effects are made, and what was dropped.

## Perception only

- **Everything drawn reads the perception snapshot**, never ground truth, but for
  the causes of effects on seen cells (below; `spec/04-perception.md` "The perception snapshot")
  and the dev reveal overlay (`ui/dev.rs`).
- **The game's light is the simple CPU model the rules need, and the GPU makes everything
  visual from it.** Core's light serves sight and the rules; the client packs the perceived
  light once a turn (`VisualLight::pack`), and the GPU composes the drawn light from it. What
  the GPU adds (flicker, easing, soft shadows, cloud shadows) is never read back.
- **A light, shade, or shadow from a hidden cause shows as it truly falls.** The game says which cells the
  terrain shades from the sun or a moon, whole cells, from causes seen or not; the GPU draws how
  (`spec/04-perception.md` "The perception snapshot"). Solid cells near seen floor come from
  `PerceptionView::near_solid`, read from the true level when a frame is drawn; a glyph caster
  out of sight whose sky shadow falls on open ground seen, from `PerceptionView::hidden_casters`
  (its glyph and heights only, the glyph in `Solid::cast_glyphs`).
- **Every creature but the invisible casts its shadow**: one not shown casts from
  `PerceptionView::unseen_casters` (where it stands and its glyph), never drawn itself.
- **Looks are the client's** (`data/looks/`): core never reads them, so changing one keeps every
  save and replay valid.
- **Everything animated is a function of visual time** (`VisualTime`): the same picture at any
  frame rate, and `--freeze-time T` draws moment `T` of the last turn every run.
- **A display of a rule is display only**: fire on the ground, snow, sway, and the air change
  nothing core reads.

## The layers

Before the scene's pass, when their inputs change: the compose pass (the light texture), the
solid field (how shut in each point is), and the sky shadows' buffer. Then, bottom to top, in
one pass:

1. **The map console** (`render/grid.rs`): one triangle over the screen; glyphs at rest are
   pixel-exact from the 1:1 atlas. Ground, glyphs, light, corner shadows, wall edges, snow,
   the air, the burn mask, glow and heat haze, depth blur.
2. **The painted highlights**, a draw of their own over the console's (shiny cells only).
3. **The glow's halos** (`render/glow.rs`).
4. **Particles of the layer `under`.**
5. **The free glyphs' first part**: creatures, marks, missiles (`FreeGlyphs::split`).
6. **Particles of the layer `over`.**
7. **The burn mask's flames**, small glyphs made on the GPU from its field, and over them **the
   rest of the free glyphs**: the standing flames, the spell effects' own glyphs (on top, unlit,
   undimmed).
8. **The glow's glints**: the same quads again, over the glyphs.
9. **The tints**, in order; then **the frosts**, in order.
10. **The UI console**, out of the scene, so nothing that reads the scene (the exposure, the
    halos) dims or lights it.

With bloom the scene goes into a half-float texture and the screen pass adds the halos, the
exposure, and the warp; without bloom, frosts, or a warp everything goes straight to the output,
which is the path reduced effects take, to the byte.

## The effects direction

- **Effects are made on the GPU from raw perceived facts**: the CPU sends what the snapshot
  says (a cell's shine, its solid mask, its snow depth, the light table) and the shader draws
  the look. Choose the approach with the smallest code.
- **Effects are deliberately subtle**: sparse, short-lived particles, gentle bloom, barely
  perceptible distortion, short fades. When in doubt, subtler. Spell effects are the one
  exception: dramatic but short. A light's flicker is felt more than noticed, never a strobe;
  the crystals, fungus, runes, and altars stay constant.
- **Effects read at cell scale**, never inside a glyph's one- or two-pixel strokes: shape light
  tilts a whole glyph, never its strokes.
- **An effect named X is X**: ambient occlusion is smooth per-pixel occlusion, not a flat cell
  dim.
- **Each effect has its switch** (`particles`, `glow`, `distortion`, `screen_fades`,
  `screen_shake`, `weather`, `motion`, `flicker`, `glyph_animation`) and reduced effects turn
  them all off but `blood` and `spell_glow`. What is information stays with reduced effects,
  stilled: the spell glow's halo, the altar halo, the unaware and ally marks, shape light.
- **What moves the whole view can cause motion sickness**: it is behind `view_motion` too (off
  with Reduce motion sickness). A local effect (a shock ripple) is not.
- **Never on the overworld, where a cell is a journey**: corner shadows, drop shadows, wall
  edges, the air.
- **Judge a change by captures** at several `--freeze-time` values, at `--scale 1` and at
  `--window 2560x1440 --scale 2`. No golden of a particle effect (the owner: "do not create
  golden screen shot out of this particle effect. it's not worth"); `CLAUDE.md` "Golden
  screenshots".

## Cell facts

- **What the CPU knows about a cell is a cell fact, never a new per-cell texture**
  (`crates/ascmearc-render/src/cell_facts.rs` and its twin `cell_facts.wgsl`): the raw perceived
  facts, read exactly at a cell or its neighbours. A new one is a field of a facts struct, packed
  by its plane's one packing function (or the client's bytes as they are, where they already have
  the GPU's layout) and read through a named accessor in `cell_facts.wgsl`; no other shader
  indexes words or bits. The tests there hold the two sides together.
- **A plane for each grid the client sends** (the console's cells, the map's light, its solid
  cells, the particles' mask): a storage buffer with its size in front, on its own grid.
- **What spreads or blends is a field the GPU makes** from the facts (the light, the solid field,
  the air), a texture read through a sampler.
- **A new per-cell input is a field of a cell fact, never a new binding**, so every stage stays
  within WebGPU's limits (16 sampled textures and 8 storage buffers a stage).

## Light

- **One light path.** Per turn `VisualLight::pack` sends the base light, the flags, the light
  table with each cell's reach and share, and the sky's light; per frame
  `VisualLight::params` sends the fades, the client's own free lights, the darkening, and the
  eyes. The compose pass runs only on a frame where something in it changed.
- **The packed light is the perceived light**: the GPU's steady sum at a cell's centre is the
  game's light there (tested).
- **Easing only ever draws a cell darker than its light, never lighter** (#2243). A flash's
  fade never changes which cells are lit. Light does not bounce (#3373).
- **Dynamic light is never brighter than basic light** (`settings/lighting.rs`): a light lights
  only the cells the game says it reaches, and its 2D shadows stop at walls the player knows.
  The two modes agree at every open cell's centre while every light is steady, but in the shadow
  of a thing with a shape (`shadow` other than `box`): a light shines past its ink
  (`shape.wgsl`'s `ink_kept`), on cells the game leaves without it too, where the player sees
  every cell on the way. The shadow has the sky's edge, joins, and heights, takes at most two
  thirds of the light, and lightens to none at its tip (a flame is wide); a thing not seen keeps
  the whole cells, and nothing of it shows. Creatures, items, and other free glyphs take the
  lamps' light as the game has it, so no letter flickers in thin shadows. Measured on an
  integrated GPU at 1440p, it costs 0.05 to 0.2 ms a frame, most among many lamps and things.
- **Sight ends softly**: ground in sight beside open ground remembered fades into the remembered
  look over the last cell or so (`console.wgsl`'s `whole`), so lamplight shows no staircase of
  cells. Only ground in sight darkens; what stands there keeps its light, as do the ground's
  glyphs but in snow, so what is in sight is still told from what is remembered. Falling snow's
  air fades with it; smoke and gas are things in sight and do not. Walls and cells never seen keep
  the cell's edge, and so does ground the sky or the ambient light alone shows, by day or at dusk:
  what is out of sight beside it is hidden, not too dark.
- **Flat light** (where the graphics quality's `light` is `flat`): each cell's light as the game
  has it, steady.
- **Shape light is lighting, not an effect**: on in both modes and with reduced effects. Walls
  read as 3D, each face lit by its own open neighbour (the owner, 2026-12-02); a lit object is
  tilted toward its brighter side, the whole glyph at once. A side leaves out the sun's light a
  shadow takes: that comes from the sky, never from the next cell, so a thing in shadow beside a
  sunlit cell is lit alike on both sides.
- **Sun and moon shadows**: the game says which cells are shaded; the GPU says by what casts
  whether whole or by a glyph's shape, and whole, its tip hard, where the player knows no cause.
  It draws the penumbra from the disc, widened by the inverse of the direct light the clouds let
  through, and the depth from the body's height. A thing with a shape (`shadow = "glyph"`, the
  default for a feature) casts its glyph's shadow, not its cell's. Plants' shadows
  (`"canopy"`) join their neighbours' into one, a forest's skyline, and a fence's, a wall's, or
  a gate's (`"run"`) the run's beside it into one band, never a plant's (the owner,
  2026-12-21); things and creatures never meld (the owner, 2026-12-20). A creature, an item, and a
  chest cast none from the sky for now, only their drop shadows (the owner, 2026-12-17).
  A drawn shadow's height varies by the ground's fine noise, by its terrain's `height_noise`
  share, so no two trees of a stand cast alike; it may differ from the game's whole cells by
  that much (the owner, 2026-12-21).
- **Particle fields test the field light**, the snapshot's steady light with no flash, flicker,
  or easing, so their specks change only when the turn's light does.
- **The CPU's shading mirrors the shader's**: `crates/ascmearc-tui/src/host/shade.rs` is the one
  CPU shading; change both together.
- **A constant copied between Rust and WGSL** is held by a `shader_constants_match` test in the
  Rust module (`render::shader_source`, `render::shader_const`): a one-sided edit fails
  `cargo test`. Animation curves live in `render/anim.rs` and the engine's `anim.wgsl`.

## The sky

The world's rules for the sun, the moons, and the weather are in `world.md` "The sky". What is
drawn of them:

- **Cloud shadows** (`render/clouds.rs`): under the open sky, with the sun up, in clear weather,
  behind `weather`. Only the sky's share of the light is scaled, so a patch shows only on a
  sunlit cell in sight, never on remembered cells, in the shade, or by night.
- **Rain and snowfall** are particle fields (`ui/rain.rs`) on the `sky` mask bit, the rain rule
  of `ui/particle_mask.rs`: in sight, not roofed, not a building's wall or door. A drop is cut
  at its cell's edge, so a streak never shows over a roof.
- **Snow on the ground** (`ui/snow.rs`): the snapshot's depth a cell and what the snow does to
  its glyph (buried, standing out, or left whole); drawn in the map shader. A glyph too pale
  for the snow turns dark in its own hue; a creature on snow takes a dark outline.
- **Damp ground** after rain or a thaw: the snapshot's damp, worked out from the weather's schedule
  (`weather::damp`), wherever snow would lie; dark patches that dry back to the walls. No switch.
- **Leaves**: a plant shown in its prototype's colour (`ui/cell_colour.rs`); a
  remembered plant of another phase keeps its terrain's colour.

## Features and their ground

Every terrain declares its `form`: plain ground, a feature that lies, stands, or is set in a
wall on the ground it names, or what fills its cell (a wall, a liquid, a glow, land, air). Only
plain ground and what fills its cell own a background, and the loader checks the fields against
the form. So a new tree, bush, or outcrop is drawn over the ground its cell keeps
(`crate::ground`) and cannot be given a box of its own. **What a terrain is** is asked of its
`form` and nothing else: the snow's cap, the drop and glyph shadows, and the light's objects in
the open. Every terrain change goes through `ground::keep`; whatever is put on a cell (an
anvil, a trap, a web, a statue, a pit) asks `ground::bare`. A wall torch is drawn over the
background of its wall (`ground::wall_beside`).

Stairs and locations under a pile are drawn as the stairs' glyph in the top object's colour; a
known trap wins over both (#983).

## The effects, one line each

Each has its module's `//!`; these are the rules that are not plain from the code.

- **Ground noise** (`ui/ground_noise.rs`, `console.wgsl`'s `ground_noise`): generic noise
  fields keyed to the level position, which each terrain's profile in data gives its meaning;
  the shader knows no terrain. Two grounds that look different run into one another raggedly
  where both profiles have `blends`; what is built (floors, paving, doors, wells, all
  under a roof) keeps the grid's edge. Not an effect, no switch; the terminal draws flat colours.
- **Shadowed corners**, **drop shadows**, **wall edges** (`crates/ascmearc-render/src/solid.rs`,
  `render/casts.rs`): from the solid cells as the player perceives them; on at Medium and Max,
  off in flat light and with reduced effects (`Settings::shadows`). Point lights are added whole
  after the occlusion, as an engine shades only the ambient term.
- **Altar halo** (`ui/altar_halo.rs`): a living altar's glyph glows in its light's colour. None
  for an altar spent, without a record, remembered, or under another glyph. Information: no
  switch.
- **The unaware mark** and **the ally mark** (`ui/glyphs.rs`): information, the same with
  reduced effects (the mark's breath stills).
- **The flinch** and **a death that morphs** (`ui/flinch.rs`, `ui/dying.rs`; the morph on the
  owner's word, #2271): from the moment the blow lands on screen (`ui/moments.rs`); behind
  `motion`.
- **What a spell or a death changes** (`ui/held.rs`): the cells, the creatures, and their light
  stay as the last turn drew them until it strikes (`ui/moments.rs`); behind `motion`.
- **Glow and heat haze**: overbright light alone never blooms; only glowing glyphs do. None over
  a cell out of sight (`client.md` "The LOS mask").
- **Air that glows** (`ui/air_glow.rs`, `data/looks/air_glow.toml`): only what is airborne; a wall
  stops it and holds none. A terrain's air out of sight drifts in through cells not seen
  (`PerceptionView::hidden_air`). The sun, the moons, and the ambient light light no air. Behind
  `glow`; none at Low.
- **Depth blur**: cells seen from storeys up; behind
  `distortion`; free glyphs are never blurred.
- **Post** (`render/post.rs`): with `glow` off the scene is pixel-identical to no effects. The
  vignette and a hard blow's shadow only darken; behind `screen_fades`.
- **The world sways** (`ui/sway.rs`, `data/looks/sway.toml`): the whole view, so behind `distortion`
  and `view_motion`.
- **Shock ripple**: a local effect, behind `distortion` only.
- **Spell effects** (`ui/spells.rs`, `data/looks/effects.toml`): dramatic but short; the effect's
  glyphs are drawn last, unlit. Darkening happens where the light is made. Shake is added to the
  camera before the split, so the grid, glyphs, and light move together; behind `screen_shake`
  and `view_motion`. A flash's fade never changes which cells are lit.
- **Zones** (`ui/zone_tint.rs`): still, so reduced effects show the same.

### Spell glow

The one sign on the map that an actor is buffed or hexed is its glyph glowing in its first
effect's school's colour (`ui/spell_glow.rs`, `data/looks/spell_glow.toml`). It sheds no light. The
halo shows with reduced effects; the `spell_glow` switch turns it off.

### Painted highlights

A few small bright points on a lit shiny glyph (`ui/shine.rs`, `[highlights]` in
`data/looks/shape_light.toml`), from two moddable numbers, `shine` and `facets`. Whatever gives off
light has no shine (`shine::emitters`). Never a sparkle in time; stars on objects only. Behind
`glow`.

### Particles

Particles are data (`docs/design/particles.md`; `assets/data/looks/particles/README.toml`). The
loader checks every kind against the limits file, never against a number in code, and nothing is
clamped at draw time. The engine computes each particle; the client sends rows only when they
change. A kind shows only over cells its masks allow, so nothing shows where the player does not
see; no particle is drawn over a solid cell. Over the budget, the farthest ambient emitters give
way first.

## Scenes

### The title scene

The painting behind the menus (`assets/data/looks/title.toml`, whose
header has every field): free glyphs on the map's layers while there is no run. Painted once a
window; a frame only moves and lights it. A run takes the layers back and drops the scene's
buffers (#3293). **A new screen reachable from the title glazes its panel** (`Panel::glaze`,
`ui/frosted.rs`). Tune with `--content-dir assets --screen main --capture` at several
`--freeze-time`s and sizes.

### The death scene

The world where the run ended drains, turns to parchment, and burns away into the night
(`[death]` in `title.toml`). It burns the picture of the run's last frame (`Frame::keep`, then
`Frame::picture`), and nothing else of the run is drawn after that frame: the title scene lies
whole under the picture. The terminal shows the last map in ink on the paper, and no fire.
Tune with `--content-dir assets --replay <a death> --freeze-time T --capture`.

### Fire transitions

Fire on the ground plays out finer than a cell, a little behind the game, by the burn mask's
map mode (`assets/data/looks/fire_look.toml`). Display only, from
the perception only. Tune with
`cargo xtask clip --scenario courtyard --actions "zone:fire@14,5,0" --to 5`.

## The font

- **JuliaMono, and any character outside the atlas draws as `?`**: the atlas holds printable
  ASCII, the content's glyphs, and `GLYPH_RANGES`; text fields refuse the rest (`atlas::draws`).
  Two tests keep every text in `assets/` and every string in the code from drawing `?`: a
  character either fails is added to `GLYPH_RANGES`, or the text changes.
- **Only the outlines in use are loaded** (#3289), and no substitution glyphs: the game draws by
  character, never by glyph index.
- **The web build embeds a subset** (the `font-subset` feature; `cargo xtask web` turns it on):
  made by `crates/ascmearc-assets/font_subset.rs` at build time, never committed. It keeps every
  character written under `crates/` and `assets/` plus the safety set `SAFETY_RANGES`, which is
  `GLYPH_RANGES` again: **change the two lists together.** JuliaMono's licence reserves its
  name, so the subset keeps only the copyright and licence records. Check it with
  `cargo test -p ascmearc --features font-subset the_subset`.
- The app icon is drawn in the same font (`crates/ascmearc-icon/src/lib.rs`).

## What was dropped

Each was built or tried and removed; do not bring one back without the owner.

- **Spell circles**, the rings drawn about every buffed or hexed actor: the glow is what
  remains (the owner, 2026-11-26; "cut the rings, keep the glow", #2240).
- **Per-pixel glyph normals** from the atlas's distance field, leaning each stroke toward the
  lights (the owner, 2026-12-02). The console binds no distance field.
- **A bevel on each stroke** for shape light: the owner saw no difference, and it cost the dab
  scenes up to half a millisecond a frame (2026-12-02). Shape light tilts the whole glyph.
- **A hue-keeping bloom roll-off**: it turned the fireball's white core pastel (#2255). What is
  over white is clamped channel by channel.
- **One wide bloom halo**: it washed a grey band about the bolt (#2255); two halos instead.
- **Highlights inside the console's fragment shader**: it slowed every map pixel, shiny or not
  (`optimizations.md`); they are a draw of their own.
- **A byte diff of the free glyphs**: a repaint changes most of the dabs (`client.md` "The quad
  layers").
