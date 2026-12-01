# Rendering, visual lighting, and effects

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/03-rendering.md. Keep it current with the code, as CLAUDE.md says.

Stairs and locations (terrain with `stairs`) under a pile: `ui/mod.rs::draw_map` draws the
terrain's glyph in the top object's colour (remembered cells dimmed as any), and the dump's
`view`/`memory` layers (`dump/map.rs::perceived_glyph`) show the stairs' glyph; a known trap still wins
over both (#983).

**Features and their ground** (#2191). A terrain with `ground` in `data/terrain/` is a
*feature* (an altar, a sconce, an open door, stairs, a chest, furniture): it has no `bg` of its
own and is drawn, glyph and `fg`, over the background of the plain ground its cell stands on.
A cell knows that ground (`crate::ground`, `ascmearc-core/src/ground.rs`):

- **Where it is kept.** `LevelState::ground` (and `LevelTemplate::ground`) holds a ground
  terrain by position, sparsely; `LevelState::floor` is the level's floor, the ground of every
  feature and door with no entry (a level file's `ground`, a generated dungeon level's palette
  floor, a local area's own ground); with neither, a feature stands on its terrain's own
  default (`TerrainDef::ground`, what the data names: `floor` for the dungeon's fittings).
  `LevelState::ground_at` reads them in that order (`ground::under`); on plain ground
  (`TerrainDef::is_ground`: walkable, transparent, no feature, door, stairs, or light) it is
  the terrain itself, which is what a disguised mimic's chest shows.
- **Who writes it.** A level file or a vault names it (`docs/dev/content.md`); every terrain
  change goes through `ground::keep`: in play `World::set_terrain`, in the generators
  `Canvas::set` and the local `Land::set`. Its one rule: a feature or a door laid on plain
  ground stands on that ground (no entry when it is the level's floor); every other change
  leaves the entry alone, so a door opened, shut, kicked in, or burnt, an altar spent or
  consecrated, a web spun and a creature stoned on planks all keep the planks. A feature that
  burns away with no `leaves` of its own (a web, furniture; docs/dev/fire.md) becomes that
  ground (#2196). A closed door
  has a `bg` of its own and still keeps the ground for the open door it becomes. A stamped
  vault's features stand on what the vault names, else on their own default as in a hand-made
  level (`ground::stamp`).
- **What the player knows.** The view never reads it from the level for a cell out of sight:
  `Perception::remember` writes the ground of each feature seen into
  `LevelState::ground_memory` (as terrain goes into `memory`), and `PerceptionView::ground`
  gives the ground now for a cell in sight, the remembered one otherwise.
  `PerceptionView::bg(p, terrain)` is the cell's background, the one thing `draw_map` asks:
  the terrain's `bg`, or under a feature its ground's; remembered cells dim it as any. From a
  tower, `BelowCell::ground` and the level below's `ground_memory` do the same for the cell
  far below (`PerceptionView::below_bg`, `docs/dev/towers.md`). The dev reveal overlay reads
  ground truth (`LevelState::bg_at`).
- **Checks.** `world/levels/ground_tests.rs` (the rule across terrain changes, memory, the loader's
  refusals), the `ground` dump layer (`docs/dev/cli.md`), and a capture of a plank-floored
  room (Cēaptūn's Mynster).

**The client and its host** (#2227): the renderer draws nothing but the
`Frame` the client hands its host each frame (`frontend::Frame`). The glyph atlas, the two
consoles, the visual light, the free glyphs' and the glow's quads, and the post settings come
from it: the client packs them (`Rendering::compose`, the last step of `Client::frame`) and
the engine's renderer puts them into its textures and buffers (`Renderer::take`,
`crates/ascmearc-engine/src/renderer/`). This file is the client's half and the look; the seam
and the renderer (pipelines, bloom, the WGSL files it names here) are in `docs/dev/client.md`.

Rendering is three layers, bottom to top, all positioned in framebuffer pixels:
1. **Map grid** (`render/grid.rs`): a `Console` (`render/console.rs`) drawn by one triangle over the screen with the
   console shader (the engine's `console.wgsl`). Each fragment finds its cell from its framebuffer
   position and reads glyph coverage from the 1:1 font atlas (`render/atlas.rs`) with integer
   texel addressing, so still glyphs are pixel-exact. The grid is one cell larger than the map
   viewport and drawn behind a clip rect with a whole-pixel sub-cell offset (smooth camera). A
   per-cell `Rgba8Uint` texture (table entry, phase byte) drives in-cell animation (`wave`,
   `flow`, `shimmer`, `cycle`) evaluated in the shader from a uniform table (`render/anim.rs`).
   Water (`render/water.rs`): running water's flow (direction and speed, `water::flow_byte`)
   rides in the glyph texture's spare third byte, and the shader scrolls the glyph pattern
   downstream (cells with the same flow line up; a direction or speed change along a stream shows
   a seam). Glints are hashed from the level position (`ConsoleParams::level_origin`), so they
   stay put while the camera scrolls.
2. **Free-glyph layer** (`render/free_glyph.rs`; drawn by the engine's
   `free_glyph.wgsl`): producers push `FreeGlyph`s (pixel position, color/alpha, scale) each
   frame; `free_glyph::compose` packs them as the frame's quads (`Frame::glyphs`,
   `docs/dev/client.md`), which the host draws from one vertex buffer, one draw call.
   Glyphs at rest read the 1:1 atlas; moving, scaled, slanted, or turned ones sample a
   supersampled (2×, linear) atlas whose slots are exactly 2× the 1:1 slots. Creatures,
   particles, missiles, the aiming line's dots, and `pulse` terrain live here.
   **Colour bands** (#463): `FreeGlyphs::push_banded` draws a glyph in up to four horizontal
   bands (`free_glyph::Bands`: the glyph's colour first, then `more`, a `count`, and a `drift`).
   The vertex's glyph data is `[slot, flags, count, drift bits]` and the other three colours are
   flat vertex attributes, so plain glyphs cost nothing more in the shader than a branch. The
   bands lie over the rows a capital letter covers (`GlyphAtlas::cap`, the params' `ink`), band
   k's middle at k + ½ band heights, with a soft border (`SEAM`, 0.35 of a band) between
   neighbours; `drift` (band heights) moves the borders, clamped so the top and bottom bands
   always stay. `ui/glyphs.rs` uses it for a creature whose `Shape::bands()` has two or more
   colours (a composite animated thing, `docs/dev/animated.md`): each band is palette-mapped,
   lit, and glows as the glyph does, and the drift is a slow sway (`band_drift`: ±0.3 band, 7 s,
   the creature's own phase), 0 without glyph animation (reduced effects). A sliding creature is
   banded too: it is always on this layer.
   **The unaware mark** (#687, Stalker's eye; `docs/dev/surprise.md`): for a creature whose
   `SeenActor::unaware` is set (the snapshot sets it only for a player with the talent),
   `ui/glyphs.rs` mixes its colour, and each band's, toward `UNAWARE_TINT` (`#8a96a8`, a cool
   slate) with `unaware_tint(fg, mix)` before the palette and the light. `unaware_mix` breathes
   between 0.15 and 0.35 over 6 s (`anim::breathe`, CPU only, no shader mirror; the creature's
   own phase) with glyph animation on, and stands at 0.25 without it (reduced effects): still
   information, no motion. Tuned against the darkvision fade (less than it), with captures
   beside an aware creature of the same type.
   **The ally mark** (#838; `docs/dev/allies.md`): for a creature whose `SeenActor::ally` is
   set, `ui/glyphs.rs::ally_mark` pushes a free glyph before the creature's (so it draws under
   it): `ALLY_MARK_GLYPH` (`_`) scaled by `ALLY_MARK_SCALE` (0.8, so neighbours' lines never
   join), dropped `ALLY_MARK_DROP` (0.1 cell heights) below the cell to clear the baseline, in
   `ALLY_MARK` (`#8fc096`, a muted sage, through the palette) at `ALLY_MARK_ALPHA` (0.85), lit
   with `ACTOR_FLOOR` at the creature's sliding position. The creature's colour is left alone
   (it tells the type; a tint would read as another creature, and the unaware mark already
   tints). Still: no switch needs to stop it, so reduced effects show the same mark.
   **The flinch** (#2258, design idea 8; `ui/flinch.rs`): a creature a blow lands on
   (a perceived `Event::Attacked` whose strike is `Strike::Hit`; a miss, a blow soaked or resisted
   to nothing, and an intent do nothing) blinks pale and leans away from the blow, from the
   moment the blow lands on screen (`ui/blows.rs`, below: the lunge's contact, the missile's
   arrival; nothing before). `Motion` keeps
   the running `Flinch`es beside its lunges (one a creature, the turn's last blow; shown only
   while it stands where it was struck) and completes them with them on new input;
   `ui/glyphs.rs` mixes the colour, and each band's, `PALE` (0.8) toward white with
   `flinch::paled` after the unaware mark and before the palette and the light, held a moment
   and then eased out to none over `PALE_SECONDS` (220 ms, a smooth step: still 0.4 at 110 ms),
   and moves the glyph and its ally mark by the lean: `LEAN` (0.14 cell widths on both axes,
   about 1.5 px at scale 1) away from the attacker, out over the first `LEAN_OUT` (30 %) of
   `LEAN_SECONDS` (120 ms), eased back over the rest. The flinch lasts `FLINCH_SECONDS`, the
   longer of the two. Behind `motion` (off with reduced effects). With frozen visual time the
   last turn's flinches began at visual time 0, so `--freeze-time T` shows their moment `T`
   seconds in (the goldens' 1 s: over). Tuned with `cargo xtask clip` of the arena after
   `wait*4` (two kobolds bitten) at scale 1, frame by frame at 60 fps: the owner found the first
   blink (0.4 over 70 ms) unreadable; a cubic ease-out fade at 0.8 was gone in 70 ms too, a
   linear one ended abruptly.
   **Zones** (`docs/dev/spells.md` "Zones"): `ui/zone_tint.rs` leans a cell's background toward the
   kind's colour in `draw_map`, after blood, for what `PerceptionView::zone_at` shows, on seen and
   remembered cells alike. Still: no particles, no animation, so reduced effects show the same. A
   fire zone's light is an ordinary point source and flickers by its preset (`arrow_fire`).
   **Spell glow** (#2173; between the map grid and the free glyphs): the one sign on the map that an actor is buffed or hexed is its glyph glowing and
   glinting in the colour of its first effect's school. Spell circles, the turning rings and
   polygon once drawn about every buffed or hexed actor, are gone (the owner, 2026-11-26: "remove
   the spell circles effects ... cut it out from being an integral part of spells"; the glow is
   what remains), and so is their renderer (#2240, the owner: "cut the rings, keep the glow"). `ui/spell_glow.rs::emit` (in the map chain after `lighting::update`) builds,
   when `Game` changes, the list of glowing actors from the snapshot (the player's
   `own_effects`, a seen creature's `effects_of`, through `Content::spell_glow()`,
   `data/spell_glow.toml`: each buff and hex spell's status, its school, the schools' colours),
   feeds it to `ui/glow_fades.rs::Tracks` (the fades, below; per kind, buffs and hexes, the school
   of the first such effect), and each frame pushes a `GlowInstance` per actor (its `Motion`
   position; its colour: the buffs' school's while they show, else the hexes', at the strength of
   the more faded in; `VisualLight::keep`, its glyph and its id as a seed) into
   `render::glow::Glows` (emptied as each frame begins, like `FreeGlyphs`: `MapPresentation::begin`, `ui/presentation.rs`).
   The school colours are palette-mapped in `ui/spell_glow.rs` when the settings or the effects
   change. The glow is presentation only:
   it sheds no light (core has no rule about it; the status's own `light`, Lit's or a fire
   cloak's, is separate), and it is not in the content fingerprint.

   **Altar halo** (#2194; `docs/design/prayer.md` §6.1): a living altar's glyph has the same
   halo, in its glow light's colour, so its side (hallowed gold, old grey, unhallowed red) or its
   church reads at a glance up close, where the cast light is drowned by the player's lantern and
   the terrain's own `glow` blooms every altar gold alike. `ui/altar_halo.rs::emit` (after
   `spell_glow::emit`) takes, when `Game` changes, `PerceptionView::altar_glows` (the altars in
   sight with a record, each with `Content::altar_glow`: its church's light, else its kind's),
   and each frame pushes a `GlowInstance` per altar with `own` set, in the light's hue at full
   brightness (`tint`, linear) at the strength `ALTAR_HALO` (0.7 of a spell glow's). An own halo
   has no glints. Its halo reaches farther than a spell glow's
   (`OWN_HALO_REACH` in `glow.wgsl`: the atlas's blur to the power 0.6, since `_` is a thin glyph
   and its plain halo hardly shows) and lies at half strength over the glyph's own ink
   (`OWN_HALO_CORE` 0.5: the layer lies over the map grid's glyph rather than under a free one;
   cut out whole, the 2× atlas outline and the 1× map glyph part by a pixel and leave a dark
   seam), and only over what the player sees (`show_at`). A **spent** altar, an altar
   **without a record** (a prop: the water garden's, so the `water-garden` golden keeps its
   look), and a **remembered** one have no halo (out of sight the glow is not seen; nothing fades
   in or out). It does not pulse: the terrain's `pulse` stays the glyph's own. Not behind a
   switch: it is information, like the spell glow's halo. Tests: `altar_halo.rs` (the hue),
   `world/classes/consecrate_tests.rs` (`altar_glows` before and after Consecrate, none for a
   spent or record-less altar).

   **The glow layer** (`render/glow.rs`; drawn by the engine's `glow.wgsl`):
   `glow::compose` packs the frame's quads (`Frame::glow`), which the host draws as
   one quad per instance, the glyph's square (`⌈h⌉ + 1` either way of its centre), the
   instance packed into flat vertex values (`frontend::GlowVertex`: the map cell, the darkening,
   whether the halo is an own one; the colour and strength; the glyph's slot and seed, the
   time, motion). One draw under the free glyphs
   for the halos, one over them for the glints (below): the glints lie on the glyph the free
   glyphs draw, the halo under it.

   **Fades** (`ui/glow_fades.rs`): one `Track` per actor and kind, fed each turn's schools
   (`update`) and read each frame (`settle`, then `shown`). A glow that begins fades in over
   `FADE` (0.5 s), one that ends fades out as long (its actor stays in the list, in its last
   school's colour), and a fade that turns goes on from where it stood. An actor no longer seen,
   a level change, or the `spell_glow` switch going off drops the tracks at once. Without
   animation (`motion` off, reduced effects, or frozen visual time: `animate = motion &&
   !frozen`) every kind is whole and a going one is dropped.

   **Centring**: `emit` centres an instance on its actor's glyph's ink (`atlas::ink_box`: the
   glyph's outline box placed as `rasterize` places it, on the baseline at `ascent.round()`), not
   on the cell's middle.

   **The halo and the glints** (#786): the actor's glyph's halo (`GLYPH_HALO_ALPHA` 0.6 × its
   green, in its glow's colour; under the glyph, which the free-glyph layer
   draws over it, and only over what the player sees, `show_at`). The halo and glints come from
   `render/glyph_glow.rs::GlyphGlow`: each glyph a glowing actor shows, rasterised from the map
   font at `Glows::glyph_px` into 2× square slots a cell height wide (ink centred), padded for
   the halo and the rays with an empty one-texel border, one `Rgba8Unorm` texture sampled
   linearly: red the coverage, green the halo (blurred by `GLOW_SIGMA` 0.053 cell heights, ×
   1.5), blue and alpha two glints (`glint_points`; each a point of `GLINT_SIGMA` 0.03 cell
   heights with four rays `GLINT_RAY` 0.2 long, `sparkle`); built with `@`, grown when a glowing
   actor shows a glyph it lacks (at most `MAX_GLYPHS`), and rebuilt when the font size or the
   cell height changes; its texels cross in the frame when it is made (`Glow::atlas`). A **glint** is the atlas's blue or alpha × `glint(phase, period)`, the top
   of a sine sharpened (`GLINT_SHARP` 24), periods `GLINT_PERIODS` 5.3 and 7.1 s, on
   `glint_phase(seed, g)` (the actor's id, so two actors are never in step), in the glow's colour
   most of the way to white (`GLINT_WHITE` 0.75) and, with `glow` on, overbright × 2.5 so it
   blooms (`Glows::bloom`); only with `motion` on. The glints are drawn by a **second pass**
   over the free-glyph layer: the same quads with `params.top` 1. The glyph's slot and the seed ride in the first of
   `GlowVertex::glyph` (`pack_glyph`), with the time and the motion switch, not in the uniform,
   so the layer's uniform need not change every frame. The halo shows with reduced effects too
   (information: reduced effects stills it, the glints gone, as `motion` off does); the
   `spell_glow` switch turns it off. With `glow` on the school colours are
   `post::emissive` by `ui/spell_glow.rs::GLOW_EMISSIVE` (0.1). Check with `--scenario glow`
   captures; there is no golden of it (the owner: "do not create golden screen shot out of this
   particle effect. it's not worth"). Frame cost: `cargo xtask bench-frames`' `glow` row
   (`xtask/src/bench_glow.rs`: fifty glowing actors, `docs/perf.md`).
3. **UI console**: the same console material over the whole window; unwritten cells are
   transparent.

**The title scene** (`docs/design/title-scene.md`; `assets/data/title.toml`, whose header has
every field): while there is no run, the map's layers are free, and the painting behind the
main menu and the screens opened from it is drawn on them: a night skyline seen from the side
(Grægweall under the moon, Cēaptūn's lights on the shore, Fyrbeorg smoking in the east), made
of small glyphs as a painter lays dabs. `Client::frame` calls
`MapPresentation::present_title` in place of `present`; nothing is new in the engine.
- **The data** is loaded and checked by the core (`ascmearc-core/src/content/title.rs`,
  `Content::title`, `TitleScene`: every particle kind exists and has a `rate`, a feature stands
  on a ridge there is, glyph lists are not empty, every number is in its range). Its glyphs
  are in `Content::glyphs`, so the atlas has them. Presentation only, not in the content
  fingerprint; without the file there is no scene and the menu stands on black. Its particle
  kinds are in `data/particles/title.toml`.
- **Measures** (`title::Easel`): a place across is a share of the window's width; a height is
  measured up from the window's bottom in spans (the width, or `canvas.widest` window heights
  if that is less), and so is every size. The skyline keeps its shape at the bottom of any
  window and the sky takes the rest.
- **Dabs, not cells.** The console grids draw glyphs at the atlas's cell size only, so the
  painting is free glyphs at a small scale (`canvas.scale`, about `canvas.columns` across the
  window: some 15 000 at 1280x720 where the UI has 3 700 cells), on a loose lattice
  (`canvas.pitch`, under 1: they overlap). Each strays from its place and has its own size,
  turn, and shift of colour (`[brush]`). Tone is which glyph (the lists in the data run from
  light marks to heavy) and how many (a cloud's edge has few dabs, its heart all of them).
- **The painting is made once for a window** (`render/title/`, `Painting::new`, pure): the
  ridges' crests from noise with their peaks and lava (`land.rs`), the features' rows a dab a
  character, the water mirroring what is over it with a streak under every lit window and the
  moon, the stars, the moon, the sky's strokes along slow eddies and in rings about the moon,
  and each cloud layer's dabs in the cloud's own space (`sky.rs`: noise with a threshold that
  repeats across after a window and a little more).
- **A frame only moves and lights it** (`Painting::draw`, pure in the time): each cloud dab's
  place on its layer's wind (the dabs travel whole, so a cloud drifts as one painted mass and
  nothing boils) and its colour under the `[[light]]`s on the side turned to each; a star's
  twinkle and the moon behind a cloud; a window's and the lava's waver; the water's glitter;
  the fire's breath; and the `[[flash]]`es (sheet lightning, a flare of the fire), which light
  the clouds and the air. A flash strong enough blooms, and the engine's eye adaptation dims
  the rest for its moment.
- **The wash** under the dabs (the sky from horizon to zenith, the air each light lights, the
  clouds' veil, the land's dark) is the visual light on white map cells (`Painting::wash`,
  `VisualLight::show`), which the shader eases from cell to cell: smooth where a cell's own
  background would step. `MapPresentation::dim` is 1 under the scene, so the light has no
  readability floor. It is made again `WASH_RATE` (10) times a second of visual time while
  anything moves.
- **The layers are written** by `ui/title_scene.rs::present`: the painting when the layout, the
  effect switches, or the content changed; the wash then and at its rate; each frame the dabs
  and the particles as free glyphs. Particles: the `[[field]]`s' (on the UI grid's cells and
  `FIELD_MARGIN` beyond) and the `[[emitter]]`s', through `particles::ambient`, lit by the
  scene's lights (`Painting::light_at`) unless the kind glows or says `lit = false`. Here a
  kind's `scale` is against a dab and its cell is 1/120 of a span, so a plume is as tall
  against its mountain at any window size.
- **A run takes the layers back**: `MapPresentation::take` forgets the other side's state when
  the layers change hands.
- **Switches**: `motion` stills the clouds and the flashes, `flicker` the stars, the windows,
  the lava, and the fire's breath, `glyph_animation` the water's glitter, `particles` the ash,
  smoke, sparks, and embers, `glow` the bloom; reduced effects leave a still painting.
  Everything that moves is a function of visual time, so `--freeze-time` draws the same
  picture every run (the `main-menu` golden).
- **The menu over it**: the menu's panel is opaque, `[calm]` dims the painting behind it, and
  the legal notice on the bottom row stands on a plate of the panel's colour (`menu.rs`).
- **Not there for free glyphs** (the engine's, so not used here): the heat haze and the
  animation table (`wave`, `flow`, `shimmer`) are the console shader's, on cells of the
  atlas's size; the scene's glitter and waver are computed on the CPU instead.
- Tune with `--content-dir assets --screen main --capture` at several `--freeze-time`s and
  window sizes (no rebuild for a data edit), and `cargo xtask clip` with no scenario, which
  starts at the menu. Tests: `content/title.rs` (the shipped scene, refusals, the
  fingerprint), `render/title/tests.rs` (any size painted and the same every time, the grain
  at small windows, still without motion, the skyline at the bottom, the flashes).

**The font** (`render/atlas.rs`): JuliaMono Medium (`assets/fonts/JuliaMono-Medium.ttf`, 3.3 MB,
about 11 000 glyphs), rasterized by fontdue into the atlases. The atlas holds printable ASCII,
the content's glyphs, and the fixed `GLYPH_RANGES` (Latin-1 and Latin Extended-A and -B, so
every Old English letter: ā ǣ ȳ æ þ ð ƿ, #1816); any other character draws as `?`, and text
fields refuse it (`atlas::draws`). Two tests in `render/atlas.rs` keep text from drawing `?`:
`every_content_string_draws` (every string in every TOML file under `assets/`, so every
language's text under `assets/lang/`, where the player's words live: `docs/dev/localization.md`) and
`every_ui_string_draws` (the string literals of `crates/ascmearc/src` and
`crates/ascmearc-core/src` outside comments and test modules); a character either fails is
added to `GLYPH_RANGES` (and `SAFETY_RANGES`), or the text changes. ascmearc-assets embeds it (`FONT`). The web build embeds a
**subset** instead (#1719): the Cargo feature `font-subset` (of `crates/ascmearc`, forwarded to
ascmearc-assets; `cargo xtask web` turns it on, native builds keep the whole font) makes
ascmearc-assets' build script cut the font down (`crates/ascmearc-assets/font_subset.rs`, pure
Rust: the fontations project's skera crate, an optional build dependency that only this feature
builds) into its `OUT_DIR`, about 200 kB, and `FONT` is that. Nothing is committed and there is
no command: the build script reruns when the font or any file under `crates/` or `assets/`
changes (`cargo:rerun-if-changed`), so the subset always matches the sources. It keeps every
character written in the text files under `crates/` and `assets/` (Rust, TOML, Markdown,
snapshots, shaders) plus a fixed **safety set**, the atlas's `GLYPH_RANGES` again
(`SAFETY_RANGES`: Latin-1 and Latin Extended-A and -B, so typed names keep working, Greek, general
punctuation, arrows, mathematical operators, box drawing, blocks, geometric shapes,
miscellaneous symbols): change the two lists together. It drops hinting and OpenType layout
(fontdue reads neither) and the family names: JuliaMono's licence reserves its name, so the
modified copy keeps only the copyright and licence records. The test
`the_subset_draws_what_the_full_font_draws` (`render/atlas.rs`) checks that the subset rasterizes
every atlas character exactly as the whole font does; it checks something only with the feature
on: `cargo test -p ascmearc --features font-subset the_subset`.

**Visual lighting** (`render/lighting.rs` + the engine's `lighting.wgsl`, joined before
`console.wgsl`): every frame `lighting::update` composites the perceived light for the map grid's
cells plus a one-cell margin, from `PerceptionView::base_light` (ambient plus gameplay bounce light,
steady, never shadowed by creatures) and `light_sources()` contributions, less creature shadows,
and folds in UV (violet tint) and the darkvision fade. It skips the frame (no composite, no
upload) when the composite would repeat the last one (#785): `Game` and `Shadows` unchanged
(change detection), no transient or spell light live now or in the last composite, the same
origin, size, and flicker switch, and either no flickering source lit the grid or the visual time
is the same (`VisualLight::would_repeat`; `--freeze-time`, flicker off, idle frames). A new input
of the composite must become one of these conditions, or the map keeps stale light. Gameplay light lives in
`ascmearc-core/src/light/` (`mod.rs`: falloff and the wall-face rule; `cache.rs`: per-source shadow
masks, kept for every level visited, so a terrain change on any level calls `terrain_changed`
(#1518; ice, transparent to transparent, writes directly), a `hollow` preset's leaving out its own cell, and the player's carried light from
`WorldState::carried_light`, `world/items/lamp.rs`: a lantern ready in the Tool slot, by its object's
`light` and the stack's mode, hooded its `hooded` preset; `bounce.rs`: one weak
bounce; `sun.rs`: sunlight; `moon.rs`: moonlight and `Sky`) and is combined in `perception/lighting.rs`;
Σ contributions + base light == `light(p)` is a tested invariant. **Creature shadows**
(`render/shadows.rs`, visual only): each visible creature shades every perceived source that
lights its cell, except one on its own cell (its carried light). The source is shadowcast
(`fov::compute_fov`) over the perceived terrain with and without the creature's cell as an extra
occluder; contribution cells only the first reaches keep `shadows::keep` of that source's light
(`KEEP` 0.4 right behind the creature, back to all of it at `REACH` 3.5 cells), so colored shadows
come from per-source attenuation. The sun and the moons are directional: `shadows::sky_shade`
walks `Emitter::shadow_steps(CREATURE_HEIGHT)` from the creature instead. `shadows::update` recomputes the `Shadows` only when
`Game` changes (once per turn), not per frame; darkvision still measures the unshaded light (else
its glow would brighten shadows). **Light stability** (`render/modulation.rs`; presets'
`stability.{intensity,hue,dips}` in `lights.toml`, absent = steady): each source's `Modulation`
is a pure function of its key, preset, and `VisualTime` (steady with the `flicker` effect off).
Its hue `tint` multiplies the source's contributions on the CPU (exact; drawn light =
Σ tinted contributions · shadow keep + base light, while darkvision still measures the perceived
light); its intensity `gain` becomes the per-cell brightness gain (drawn-light-weighted mean,
base light = 1) applied after shading. Subtle by design, felt more than noticed, never a strobe:
the shipped presets keep `amount` and `depth` at most 0.25 each and `degrees` at most 30 (the
loader asks only finite numbers and a dip no longer than its slot). Tune with captures at several
`--freeze-time` values; the crystals, fungus, runes, and altar must stay constant. Two textures on the map material:
`light` (`Rgba32Float`: rgb light, 1.0 = fully lit, and saturation) and `light_flags`
(`Rgba8Uint`: lit/opaque/occupied flags, intensity gain byte; the glow layer reads the flags
too). The shader
interpolates light per pixel between cell centers, never across opaque, unseen, or remembered
cells (walls are lit flat by their wall-face light); then exposure (readability floor, soft
overbright knee plus a faint glow in the light's hue), desaturation, gain. Unlit cells (remembered
terrain, the UI console's 1×1 textures) are drawn as they are. Free glyphs are lit on the CPU by
`VisualLight::sample` + `lighting::shade`, which mirror the shader — change both together.
Constants copied between Rust and a `.wgsl` file (the grid animation kinds and table size, the
water's glint and flow, the light flags and floors, the glow's glints, `CRISP`, the
depth blur's `BLUR_MAX`) are
checked by a `shader_constants_match` test in each Rust module, which reads the shader with
`include_str!` (`render::shader_source`) and `render::shader_const` (#1561): a one-sided edit fails `cargo test`.

Effects, each off with its own switch (`particles`, `glow`, `distortion`,
`screen_fades`, `screen_shake`, `weather`) and all off with reduced effects (but `blood` and
`spell_glow`, which reduced effects leaves as set):
- **Particles** are data (#2268, `docs/design/particles.md`; the fields are in
  `assets/data/particles/README.toml`): a **kind** (`[[particle]]` in `assets/data/particles/`,
  one file a family: `ParticleKind`) says how one sort of particle is born, moves, and looks, and
  a **placement** (`Placement`: `[[terrain.particles]]`, a creature's, an object's, a spell
  effect's, a weather's, or a `[[placement]]` of its own beside the kinds) names a kind and says
  when it is emitted (`on`, a `ParticleTrigger`), on which cells (`where`, a `field` only),
  under which conditions (`when`), in what colour (`tint`), and how much of it (`density`). The
  core loads and checks them (`ascmearc-core/src/content/particles/`, `Content::particles`): the
  shapes (`shape.rs`: `[x, y]` on a place or a motion, `[min, max]` a random range elsewhere, a
  single `life` exact, `scale` a number or `{ from, to }`), every number's range and the
  rules between fields (`kind.rs`; `fade_in`, `fade_out`, and `opacity` become the one alpha
  curve there, `ParticleKind::alpha`, four points), the masks (`mask.rs`: the built-in bits and
  up to eight `[[mask]]` of the content's), the triggers a host may have and the emission each
  needs (`placement.rs`), `then` chains (`chain.rs`: a cycle is refused naming it, a placed
  kind's chain is at most `chain_depth` steps and its whole tree within `emitter`), a field
  kind's slots and reach (`reach.rs`, against `field_slots` and `margin`), and the limits file
  (`limits.rs`: `[limits]` in `data/particles/limits.toml`, every number required and under its
  ceiling; kinds are checked against the file, never against a number in the code, and content
  with a kind must have it). Nothing is clamped at draw time: a value out of its range is a load
  error naming the file. The kind `missile_puff` is one the game places itself
  (`content/required.rs`).
  **The engine's pipeline is built and draws nothing yet**: the seam's kinds, emitters, and cell
  mask (`Frame::particles`), the reference (`frontend/particles.rs::evaluate`), and the shader
  that computes the same on the GPU are in `docs/dev/client.md` ("The frame", "The engine's
  renderer"); the client sends no emitter, and the free glyphs are split where the layer `over`
  will go (`FreeGlyphs::split`, before the standing flames and the spell effects' glyphs).
  **What draws them is still the CPU** (`render/particles.rs`), until the kinds move to that
  pipeline step by step (the design's §10): stateless, a pure function of visual time and a seed via
  a visual-only SplitMix RNG (continuous kinds: one particle per `1/rate` slot; bursts: `count`
  particles per event). It draws what the inline emitters these kinds replaced could say (the
  module's header lists the fields) and a placement's `tint`; the rest of the vocabulary
  (`jitter`, `stagger`, `ring`, `radial`, `drag`, `orbit`, `shade`, `pick`, `scale` over the
  life, `lean = "turn"`, `follow`, `lit`, `over`, `clip`, `layer`, `then`, `density`, `when`,
  content masks, and the triggers `creatures` and `cast`) loads and is checked but draws nothing
  yet. `ui/effects.rs` emits them from perception (visible cells, seen creatures,
  `Outcome.events`) onto the free-glyph layer, below creatures; non-glowing ones are lit like
  free glyphs (`VisualLight::sample` + `lighting::shade`). `obstacle` placements (foam) run like
  ambient ones on visible running water whose flow runs into a known cell that is not running
  water, turned so their `y` points downstream (`particles::Source::down`).
- **Glow and heat haze** run in `console.wgsl` from two spare bytes of the per-cell animation
  texture (`CellFx`, written by `ui/effects.rs::draw_cell_fx`): haze moves where glyph coverage is
  sampled (backgrounds and light stay put); after lighting, colors are clamped to 1 (overbright
  light alone never blooms) and glowing glyphs are multiplied past 1. Free glyphs do the same
  through their HDR vertex color (`post::in_range`, `post::emissive`).
- **Depth blur** (the wizards' towers, `docs/design/wizard-tower.md` §6): a cell drawn as seen
  from `storey` storeys up (a tower floor's window view of the ground; `ui/mod.rs::draw_map`
  for each cell it draws through `below_cell`) gets `Console::set_blur(x, y, storey)`, reset by `put` and `clear` as the effects are, clamped to
  `console::BLUR_MAX`. The byte rides in the glyph texture's spare fourth byte. `console.wgsl`
  reads the glyph's coverage as a nine-tap tent (center, four taps at half the radius, four
  diagonal at the full radius; four taps on one ring showed small glyphs as ghosts) of radius
  `blur × ConsoleParams::blur_px`, each tap clipped to the cell (no bleeding into neighbours), and
  pulls the foreground toward the background by `BLUR_PULL` per step; background and light stay
  put. `blur_px` is `BLUR_CELLS` (0.06) cell widths while `distortion` is on, else 0 (and always 0
  on the UI console): storey 1 is barely there, storey 6 a third of a cell, washed about halfway.
  Animated `flow` water keeps its own coverage (unblurred, still pulled); free glyphs are never
  blurred.
- **Post** (`render/post.rs`; the host's half is the engine's `renderer/bloom.rs` and
  `tint.wgsl`): with `glow` on the scene is drawn into an HDR texture and bloomed (what is over
  display white, threshold 1, as two faint halos added back; no tonemapping), so only glowing
  glyphs bloom; with `glow` off the scene goes straight to the output,
  pixel-identical to no effects (`docs/dev/client.md` "The engine's renderer"). `ScreenTints` draws a fading color over the map viewport:
  the level-change fade, and `flash()` for hit-style events.
- **Rain** (`ui/rain.rs`, the `weather` switch): the weather's placements (`[[rain.particles]]`
  in `data/weather.toml`, each `on = "field"` with the masks of the cells it spawns on in
  `where`: drops on `sky`, splashes on `sky` and `ground`, rings on `sky` and `still_water`; the
  kinds are in `data/particles/weather.toml`) run as continuous emitters on every visible cell
  of the grid under the open sky that has the placement's masks (plus `BELOW` rows; a field that
  asks for cells not under the sky spawns nothing until the engine draws fields): not roofed, and not a building's wall or door (a solid opaque cell or a
  door beside a roofed cell the player has seen; freestanding walls and trees still get drops),
  keyed by level position; a particle is drawn only while its middle is over a cell it rains on,
  at most `MAX_PARTICLES` a frame. Rain glyphs are pushed with `FreeGlyphs::push_under_sky`: the
  free-glyph shader clips them pixel by pixel against `FreeGlyphs::sky` (`SkyMask`, an `R8Unorm`
  texel a cell, the same cells, its origin following the camera's slide each frame), so a streak
  falling across a cell boundary never shows over a roof or a wall (#1691). Drops are `│` sheared along their velocity (`FreeGlyph::slant`, pixels
  across per pixel down, applied in `free_glyph::glyph_vertices`) (a kind with `lean = "shear"`) and faint (the kind's `opacity`).
- **Spell effects**: `Event::Spell { effect, origin, shape:
  SpellShape::{Burst { center, radius }, Bolt { path }}, cells }` in `ascmearc-core/src/action.rs`
  (traps emit it; `perceive_events` cuts it with `world/magic/spell.rs::perceive_spell` to the cells the
  player sees or has in line of sight). Data: `data/effects.toml` (`content/effect.rs`,
  `EffectDef`, `Content::effects()`/`effect(id)`; presentation only, not in the fingerprint; a
  test plays the same run with changed looks and checks the hashes). The dev action
  `effect:ID@X,Y[>X,Y]` (`World::show_effect`, `Spent::NoTime`) makes one for captures; because it
  takes no turn, `ui/spells.rs` reads each outcome once by `Game::applied`, not by the turn. The
  model is pure in `render/spells.rs` (`Timeline` travel/impact/linger, `strength`, `burst_heat`
  with `burst_distance` measured on screen, `bolt_strokes` (turned `━` strokes about a cell wide,
  a slow wander plus jitter, forks only into `open` cells), `ray_strokes`/`ray_line`/`ray_share`/
  `ray_tail` (a ray, a bolt with a `head`: straight from the origin's center to the end's, not
  through the path's cell centers; each stroke fades over `tail` seconds after the head passed
  it; `ui/spells.rs::ray` draws the shaft, then the head turned along the line; its `impact`
  particles start as the head passes each cell; a jagged bolt with a `tail`, Magic missile's,
  stays jagged but fades the same way behind its front, `bolt_trail`, without flashing its whole
  line, its light at its front), `darken_curve`, `shake_offset`);
  `ui/spells.rs` (`Spells`) starts casts (one after another; frozen time: all at visual time 0, so
  `--freeze-time T` shows T s after), writes `render::lighting::SpellLights` (lights, `dim`, and
  the cells seen, which spell light passes even when unknown), and draws glyphs and particles last
  (on top, unlit, undimmed). **Standing flames**: a terrain with `flames` (a burning web) is drawn
  each frame by `ui/flames.rs` as a burst's cell of that effect (`spells::burst_cell`) on every
  visible cell of it, its heat flickering with visual time (still with `motion` off), just
  before the spells. **Darkening** happens where the light is made: `VisualLight` scales
  everything but spell light by `SpellLights::keep()` (`(1 − dim)^2.2`, so `darken.amount` is how
  much darker it looks), free glyphs scale their floor (`glyphs::lit`) and emissive particles and
  burning missiles their color (`glyphs::darkened`) by `VisualLight::keep()`, and the map shader
  gets `ConsoleParams::dim` for its floor and unlit (remembered) cells. **Shake**:
  `Spells::shake` (whole physical pixels) is added to the camera in `draw_map_layer` before
  `camera_split`, so the grid, free glyphs, and light move together and the viewport edges never
  gap. `motion` off: a still flash (`Timeline::still`); `screen_fades` off: no darkening;
  `screen_shake` off: no shake. Tune with `--content-dir` and captures across freeze times (e.g.
  `effect:fireball@30,14` and `effect:lightning_bolt@21,17>58,17` in the arena, 0.03 to 0.6 s; a ray, `effect:frost_ray@21,17>35,11`; a trailing bolt, `effect:magic_missile@21,17>32,15`, 0.08 to 0.4 s).

`ui/` decides what is drawn from the perception snapshot: `ui/mod.rs` (UI console, map grid in
base colors, the status bar: `status_segments`, a HUD of the character's status from the `PerceptionView` alone, segments two spaces apart, the conditions from `conditions` (which the character screen lists in full), its developer segments only with the dev keys, #1666; the date, moon, weather, and temperature are the pause menu's, `ui/almanac.rs`), `ui/spell_glow.rs` (the spell glow), `ui/glyphs.rs` (free glyphs), `ui/motion.rs`
(slides from `Outcome.events`, one per creature along all the steps it took that turn; lunges;
flinches, `ui/flinch.rs`; camera easing; new input completes running motion), `ui/effects.rs` (particles, bursts, glow and haze,
fades), `ui/blows.rs` (when a turn's blow lands on
screen: a melee blow at its lunge's contact, `motion::LUNGE_CONTACT`; a shot or a throw when its
missile reaches the target, `missiles::reaches`; anything else at once; what an effect answering
a blow starts from), `ui/rain.rs` (rain), `ui/spells.rs` (spell effects), `ui/sounds.rs` (heard-sound markers), `ui/look.rs` (look mode), `ui/dev.rs` (dev overlays: reveal map, the one reader of
ground truth, and light values).
Animation curves live in `render/anim.rs` (water: `render/water.rs`, test-only mirrors of the
shader) and are mirrored in `console.wgsl` — change both together. Everything animated is a function of `VisualTime`. Effects are deliberately subtle (the
bar: sparse, short-lived particles, gentle bloom, barely perceptible distortion, short fades;
the one exception is spell effects, dramatic but short); judge
changes by capturing several `--freeze-time` values, at `--scale 1` and `--window 2560x1440
--scale 2`.
