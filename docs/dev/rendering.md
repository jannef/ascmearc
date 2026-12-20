# Rendering, visual lighting, and effects

Developer notes for working on this part of Ascmearc; the
rules it implements are in spec/03-rendering.md.

Stairs and locations (terrain with `stairs`) under a pile: `ui/mod.rs::draw_map` draws the
terrain's glyph in the top object's colour (remembered cells dimmed as any), and the dump's
`view`/`memory` layers (`dump/map.rs::perceived_glyph`) show the stairs' glyph; a known trap still wins
over both (#983).

**Terrain memory** (#3269; `world/turn/terrain.rs`). A level's terrain and what the player
remembers of it are one type, `Terrain`, whose fields nothing outside that file reaches: the
cells are read through its read-only `Deref` to the grid, and changed only through its named
writers. The memory is a bit per cell seen (`seen.rs`, saved as run lengths) and the cells seen
whose terrain changed since, each with what is remembered there; elsewhere the player remembers
the terrain as it is. Every rule's change goes through `LevelState::put_terrain`, whose
`Terrain::change` keeps what a seen cell was remembered as (a door opened out of sight stays
shut on the map) until the cell is seen again. Terrain as it is made (`Terrain::generated`,
`world`, `load_made`) is unseen; a chunk stored takes its memory with it (`store`, `unstore`);
the graves alone write decoration the memory follows (`decorate`). `PerceptionView::cell` reads
`Terrain::remembered` for a cell out of sight.

**Ground tint** (#3147; `ui/ground_tint.rs`). A terrain with a `tint` in its data (0, the
default, to `MAX_TINT`, 0.2) has its colours varied faintly from cell to cell so a wide field of it
(grass, marsh, reeds, water) reads as texture, not flat: `draw_map` lightens or darkens the
terrain's own `fg` and its `bg` by up to that share and leans them a little warmer or cooler (red
up and blue down, or the reverse, by half that), by two values at the cell's position, each a smooth
value noise over patches of 5 cells with 35 % of the cell's own hash. A feature's background is
varied as its ground's (`PerceptionView::ground`); an object's, trap's, chest band's, or seal
mark's glyph colour is not. It is a pure function of the level position, which on a world-sized
level is the world position, so a cell keeps its colours across frames, saves, and chunk edges;
remembered cells are varied first and dimmed as any. Glyph animation (water's swell and glints)
runs on the varied colours. Not an effect: no switch turns it off, as `variants` glyphs.

**Shadowed corners** (#3418; ambient occlusion, per pixel in the shader): the floor is darker
right where it meets solid terrain (not walkable and not transparent: walls, closed doors,
trees; not an object that stands in the open, a standing stone or a boulder, whose cell shows
its ground, #3623), darkest in a room's inner corner, falling off within about a third of a cell,
so a room has depth without a glyph changing.

- **The input**: the map's solid cells, a byte a cell over the console's grid and
  `SOLID_MARGIN` (2) cells round it (`frontend::Solid`, `Frame::solid`), made by `draw_map`
  into `MapGrid::solid` and sent only when it changed. A cell is solid as the player perceives
  it: a cell seen by its shown terrain (the fire's), one remembered by its remembered terrain,
  and, seen or not, one the snapshot names (`PerceptionView::near_solid`: the solid cells not
  seen within `SHADE_REACH`, 2, of an open cell seen, from the true map, spec/04-perception.md
  "The perception snapshot"; an object standing in the open is none there either), so seen floor
  shades by a wall the player has not seen; any other
  unknown cell is open. Nothing is drawn on an unseen cell. When the death scene takes its
  sheet, and when the run is left (`MapPresentation::leave_run`: death, quit, load),
  `MapGrid::forget_run` drops the field with the switches drawn from it (corner shadows, wall
  edges, drop shadows, the air, the snow) and sends the empty field, so the burn and the title
  draw as on a fresh start (#3608).
- **The solid field** (the engine's, `crates/ascmearc-render/src/solid.rs`, `solid.wgsl`): from the mask, one
  draw before the scene's pass, only when the mask or the cell size changed: 8 × 8 texels a cell
  (`Rgba8Unorm`), red the share of the solid under a round Gaussian of `SPREAD` (0.3) cell widths
  about it, exact over each cell's box (two error functions), so 0.5 at a straight wall's face,
  0.75 in an inner corner, 0.25 at an outer one; green the air's density there ("Air that
  glows", below). The mask carries a second byte a cell for it (`Solid::air`), so it is sent
  when corner shadows or the fog is on. Anything that wants to know how shut in a point of the map
  is can read it (contact shadows under creatures, mist pooling along walls, snow drifting into
  corners); the particles do, to keep off the walls ("Off the walls", below).
- **The shade** (`console.wgsl`'s `occlusion_at`, `lighting.wgsl`'s `light_kept`): an open
  pixel reads the field between texels and keeps `1 − occlusion · share` of the grid's light
  (the ambient and the sky; in basic light, where the grid holds them, the point lights too)
  and of the readability floor, so the floor does not lift the contact shade back up; dynamic
  light's point sources (torches, lanterns, spells) are added past it (as much as shows over
  the grid's light, `adapted`), as an engine shades only the ambient term. A solid cell takes none. Remembered cells keep as much of their dimmed
  colour, so the lit and remembered looks stay apart. `occlusion` is the client's `OCCLUSION`,
  0.9 (`ConsoleParams::occlusion`, 0 off): 45 % at a wall's face, 67 % in a corner.
- **Switches**: never on the overworld, where a cell is a journey. On at Medium and Max, off at
  Low (flat light) and with reduced effects (`Settings::corner_shadows`); no switch of its own.
- **Tests**: `crates/ascmearc-render/src/solid_tests.rs` (a half beside a wall fading within a cell, a corner more
  than a straight wall; GPU), `perception/near_solid_tests.rs` (a wall not seen within two
  cells in the snapshot, one seen or further off not), `ui::tests::corner_shadows_send_the_solid_cells_the_player_perceives`.

**Drop shadows** (#3519, #3600; contact shadows, a quad a thing on the GPU, shaped by the glyph):
the floor right under a creature, an item, or a fixture is darker in the shape of its glyph, set
a little down, so what stands on the floor sits on it.

- **The input**: the solid mask's casts and creatures, sent with it while the corner shadows
  are on (`Solid::casts`, `Solid::creatures`, `Solid::creature_glyphs`; the cells are
  `Rgba16Uint`). `casts` (`render/casts.rs`, made in `draw_map`) has `CAST_DROP` on a cell seen
  that holds an item, a chest, or a fixture: a feature that stands up on its ground
  (`TerrainDef::stands_up`: a statue, a brazier, a table, a tree, a fence, a bush; an altar, an
  open door, stairs, a rune, a web, or fungus lie flat and cast none); its glyph is the one the grid draws there. `creatures`
  (`ui::place_creature_shadows`, every frame, sent only when it changed) marks where each
  creature in the snapshot's `actors` (noticed ones only: an unnoticed or unseen creature casts
  none) is drawn now, sliding and lunging included: the cell its glyph is nearest and its place
  in it, a nibble each way in sixteenths of a cell (`frontend::creature_byte`), and its glyph's
  atlas slot, so the shadow moves with the glyph, not a cell a turn.
- **The shade** (`sky_shadow.wgsl`'s `drop_vertex` and `drop_fragment`, into the shadow buffer
  with the sky's shadows: "Shadows shaped by the glyph" below): a quad a thing covers its cell
  set `DROP_SHIFT` (0.06 cells) down and `DROP_SPREAD` (0.12 cells) about, so it shows as a soft
  rim under the ink, never as a second copy of a thin stroke; each pixel reads the
  thing's ink once from the distance field (`Atlas::sdf`), soft over `DROP_SPREAD` either side of
  its edge, and the buffer keeps the most any thing casts there; after the light an open lit
  pixel keeps `1 − drop · depth` of its colour (`drop` is the client's `DROP`, 0.5,
  `ConsoleParams::drop`, 0 off), so the shadow shows in an overbright room too, where a share of
  the ambient light kept before the light's cap would not (the corner shadows' way). The ink of
  a thing standing on the grid keeps its colour; a creature is a free glyph, drawn over the
  grid. Remembered cells take none, nor does anything set in a wall.
- **Beside the creature shadows** ("Per frame" below): those are cast shadows, a noticed
  creature taking a share of each point light whose way to a cell passes it, on the side away
  from the light; these are contact shadows under everything standing, whatever the lights.
  Both stay.
- **Switches**: those of the corner shadows (never on the overworld; off at Low and with reduced
  effects).
- **Tests**: `crates/ascmearc-render/src/cast_tests.rs` (`a_drop_shadow_lies_under_the_glyphs_ink`;
  GPU), `ui::tests::drop_shadows_send_what_stands_on_the_floor_in_sight`.

**Wall edges** (#3523; per pixel in the shader, from the solid cells): a wall has a clear edge
where it meets the floor, so the corner shadows beside it read as depth: inside the wall's own
cell, along its sides toward open cells in sight, a thin dark contact line on the cell's edge
and a lighter rim just within it.

- **The input**: the corner shadows' solid cells and the LOS mask; nothing of its own.
- **The edge** (`console.wgsl`'s `edge_at`): a solid pixel's distance to the nearest of the
  eight neighbours open and in sight, by its box (an outer corner rounds, an inner one meets),
  in cell widths; the line a Gaussian of `EDGE_WIDTH` (0.07) on the edge, `EDGE_LINE` (−0.7),
  and the rim one `EDGE_INSET` (0.16) in, `EDGE_RIM` (+1.0). A solid cell with no solid
  neighbour on a side (a lone tree, a pillar) takes none: the edge belongs to a wall's run.
- **The shade**: after the light, a lit wall's ground keeps `1 + edge` of its colour (its ink
  keeps its own), so a dark wall stays dark. A wall's side toward cells not in sight, and
  remembered cells, take none.
- **Switches**: those of the corner shadows.
- **Tests**: `crates/ascmearc-render/src/solid_tests.rs` (dark on a wall's edge, lighter just within, as it was in
  its middle; none round a lone solid cell; GPU).

**Snow on the ground** (#3544; per pixel in the map shader, from the snow the player perceives):
a cell with snow is white in light and blue-white in shade, patchy while thin, whole from a few
centimetres; the ground's glyph pales as the snow buries it, to a faint trace; what stands in the
snow keeps its glyph with a little snow on top; what the player acts on or finds the way by keeps
its glyph; either turns dark where it is too pale for the snow; and a creature standing on snow
takes a dark outline.

- **The input** (`ui/snow.rs`, made in `draw_map`; `Console::set_snow`, `frontend::Cells::snow`,
  an `Rg8Uint` texture beside the console's, binding 19): two bytes a cell, the depth
  (`PerceptionView::snow`, in 2 mm) and what it does to the glyph: 255 left as it is (an object,
  a trap, a door or a gate, stairs, a feature flat on its ground the player walks onto, such as an
  altar: `snow::left_whole`), 0 it stands out of the snow (a wall, or a feature that stands up,
  `TerrainDef::stands_up`: a tree, a bush, a stone, a fence), else how deep the snow buries
  it, 254 at its terrain's `snow_hides` cm (`data/terrain/`: grass at 3, furrows at 6 to 7, crops
  and tall grass deeper, roads at 30). Empty with no snow; the UI console's is.
- **The look** (`console.wgsl`'s `snow_white`, before the light): the background drawn toward
  `[snow] color` in full light and `[snow] shade` in shade (by the cell's light), a little uneven
  (value noise); below `SNOW_WHOLE` (4 cm) only where a noise of patches a cell or two across lies
  under the depth, so thin snow lies in patches with the ground between. A buried glyph's colour
  goes toward the shade colour, keeping `SNOW_TRACE` (0.3) of its own at the deepest, so
  farmland, grass, and a road still read apart. A standing glyph's topmost ink (none of it within
  a third of a cell above) goes toward the snow's colour. Remembered cells take the snow dimmed as
  remembered terrain is.
- **Creatures on snow** (`free_glyph.wgsl`'s `on_snow`, read once a glyph in the vertex stage): an
  `IN_LIGHT` free glyph whose cell has snow takes a dark outline `SNOW_OUTLINE` (0.09) cell widths
  wide round its ink, from the atlas's distance field, so the player and other creatures read on
  the white.
- **Pale glyphs on snow** (`console.wgsl`, #3596): a glyph the snow does not bury (byte 255: a
  location on the overworld map, stairs, an object; byte 0: what stands in it, such as the
  overworld's mountains, `snow = 100` in `data/terrain/`) whose luminance passes
  `SNOW_CONTRAST` (0.4) of the snow's under it turns dark in its own hue, to `SNOW_INK` (0.12) of
  the snow's, so a way in or a peak reads on the white, lit or remembered; a darker glyph (a
  tree) keeps its colour. Doors and gates stand in walls, which hold no snow.
- **Opaque cells with snow** (the overworld's mountains, `snow = 100` on a terrain that blocks
  sight): no shape light's wall light (`wall_light`) on them, so the snow under them is lit as
  the snowy ground about them, white, not a dim box with lit faces. Building walls hold no snow
  and keep it; what stands on a cell (a tree, a crag) is no wall cell to the light at all.
- **Char and blood** stay on the CPU: on a cell with either, the background is the snow's colour
  under them and the shader draws no snow there.
- **Not here**: the terminal host draws none of it; core's snow depth and its rules are
  unchanged (`docs/dev/sky.md` "Snow").

**Features and their ground** (#2191). A terrain with `ground` in `data/terrain/` is a
*feature* (an altar, a sconce, an open door, stairs, a chest, furniture, and everything that
stands on its cell in the open: a tree in every phase of its year, a bush, a pine, a spruce, a
dead or charred tree, a crag, reeds, a fence and its gate, a standing stone, a boulder): it has
no `bg` of its own and is drawn, glyph and `fg`, over the background of the plain ground its
cell stands on, and holds that ground's snow (`snow::share`). **The one rule** (#3626): every
terrain is exactly one of plain ground (`TerrainDef::is_ground`), a feature on its `ground`, or
a declared `form` (`content::Form`: `wall`, `liquid`, `glow`, `land`, `air`), and only plain
ground and a form own a background. The loader enforces it (`content/load_world.rs`'s
`ground_features`): it refuses a terrain that is none of the three (anything solid, opaque, lit,
a door, or stairs that names neither a `ground` nor a `form`), plain ground with a `height`
unless `roofed` (the roof's height), a feature with a `bg` or a `form`, and plain ground with a
`form`. So a new tree, bush, or outcrop cannot be given a box of its own: it loads only with its
`ground`, or by calling itself a wall. A feature's shadow is its glyph's by default. **What
stands up** (`TerrainDef::stands_up`): a feature nobody walks onto, or one with a height of its
own (a bush, reeds); a feature flat on its ground (an altar, a rune, an open door) and one
walked onto under a roof (cellar stairs, whose height is the roof's) do not. The snow's cap
(`snow::left_whole`), the drop shadows and the least glyph shadow (`render/casts.rs`), and the
objects in the open of the light and the shade (`cell_flags`, `draw_map`'s solid cells,
`near_solid`) all ask it and nothing else.
A cell knows that ground (`crate::ground`, `ascmearc-core/src/ground.rs`):

- **Where it is kept.** `LevelState::ground` (and `LevelTemplate::ground`) holds a ground
  terrain by position, sparsely; `ChunkRecord::floor` is the level's floor, the ground of every
  feature and door with no entry (a level file's `ground`, a generated dungeon level's palette
  floor, a local area's own ground); with neither, a feature stands on its terrain's own
  default (`TerrainDef::ground`, what the data names: `floor` for the dungeon's fittings).
  `LevelState::ground_at` reads them in that order (`ground::under`); on plain ground
  (`TerrainDef::is_ground`: walkable, transparent, no feature, door, stairs, or light) it is
  the terrain itself, which is what a disguised mimic's chest shows.
- **Who writes it.** A level file or a vault names it (`docs/dev/content.md`), and a feature
  it names none for stands on the plain ground beside it in the map (`ground::beside`, #3623:
  a standing stone on Cēaptūn's grass, not the planks its houses' furniture stands on); every terrain
  change goes through `ground::keep`: in play `World::set_terrain`, in the generators
  `Canvas::set` and the local `Land::set`. Its one rule: a feature or a door laid on plain
  ground stands on that ground (no entry when it is the level's floor); every other change
  leaves the entry alone, so a door opened, shut, kicked in, or burnt, an altar spent or
  consecrated, a web spun and a creature stoned on planks all keep the planks. A feature that
  burns away with no `leaves` of its own (a web, furniture; docs/dev/fire.md) becomes that
  ground (#2196). A closed door
  has a `bg` of its own and still keeps the ground for the open door it becomes. A stamped
  vault's features stand on what the vault names or lies beside them in it, else on their own
  default as in a hand-made level (`ground::stamp`).
- **What the player knows.** The view never reads it from the level for a cell out of sight:
  `Perception::remember` writes the ground of each feature seen into
  `LevelState::ground_memory` (as terrain goes into the level's terrain memory,
`world/turn/terrain.rs`), and `PerceptionView::ground`
  gives the ground now for a cell in sight, the remembered one otherwise.
  `PerceptionView::bg(p, terrain)` is the cell's background, the one thing `draw_map` asks:
  the terrain's `bg`, or under a feature its ground's; remembered cells dim it as any. An object
  that stands in the open is a feature (#3623: standing stones, boulders, columns, gravestones,
  candlesticks, sarcophagi, a makeshift anvil), never a terrain with a `bg` of its own, which
  drew a dark box on the grass. One that stops light (a standing stone, a boulder) is still no
  wall to the drawing: its light flags are `LIT | OCCUPIED | BLOCKS`, not `OPAQUE`
  (`render/lighting.rs::cell_flags`), so its ground takes the sky's and the smoothed light of
  the ground about it, shadows still stop at it, and it is no solid cell to the shadowed
  corners and wall edges (`draw_map`). A wall torch, a solid feature that sheds light (`wall_sconce`,
  #2508), is set in a wall: it is drawn over the `bg` of a
  wall beside it the player sees or remembers, else its ground's (`ground::wall_beside`: a
  wall is solid terrain that is neither a feature nor a door; the wall line through the cell
  first, west and east before north and south, then the first of west, east, north, south), so
  it sits in stone, timber, or granite as its wall does. From a
  tower, `BelowCell::ground` and the level below's `ground_memory` do the same for the cell
  far below (`PerceptionView::below_bg`, `docs/dev/towers.md`). The dev reveal overlay reads
  ground truth (`LevelState::bg_at`), the wall beside a wall torch too.
- **Checks.** `world/levels/ground_tests.rs` (the rule across terrain changes, memory, the loader's
  refusals, a wall torch's wall, a standing stone on its grass by a wall too, and every object
  of a built-in level or vault on the ground beside it), `content/torch_placement_tests.rs` (no torch stand, `sconce`,
  in a built-in level's or vault's wall line: wall or door on two opposite sides makes it a
  `wall_sconce`), the `ground` dump layer (`docs/dev/cli.md`), and a capture of a plank-floored
  room (Cēaptūn's Mynster).

**The client and its host** (#2227): the renderer draws nothing but the
`Frame` the client hands its host each frame (`frontend::Frame`). The glyph atlas, the two
consoles, the visual light, the free glyphs' and the glow's quads, and the post settings come
from it: the client packs them (`Rendering::compose`, the last step of `Client::frame`) and
the engine's renderer puts them into its textures and buffers (`Renderer::take`,
`crates/ascmearc-render/src/`). This file is the client's half and the look; the seam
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
   `free_glyph.wgsl`): producers push `FreeGlyph`s (pixel position, color/alpha, scale, turn,
   and the optional bands, sky clip, and morph below) each frame, made with
   `FreeGlyph::upright(pos, ch, color)` and only the fields that differ written over it;
   `free_glyph::compose` packs them as the frame's glyphs, an instance each
   (`Frame::glyphs`, `docs/dev/client.md`), which the host draws from one instance buffer,
   the shader making each glyph's quad.
   Glyphs at rest read the 1:1 atlas; moving, scaled, or turned ones sample a
   supersampled (2×, linear) atlas whose slots are exactly 2× the 1:1 slots. Creatures,
   particles, missiles, the aiming line's dots, and `pulse` terrain live here.
   **Curves** (#2543): a glyph that moves or grows in place by its animation (a creature's
   `wave`, a `pulse`: the water-garden altar's heartbeat) carries it as `curve:
   Some(anim::Curve)` (made by `Curve::of` with the glyph's phase), and the engine's vertex
   shader moves and scales its cell from the frame's visual time (`anim.wgsl`, the curves the
   console shares), drawing it crisp at rest and smooth off it, exactly as the CPU placed it
   before. So the glyph is the same `FreeGlyph` every frame while it only animates, and
   `compose` sends nothing for it. What changes a glyph's colours or its glyph with the time is
   its **look** (#2587; `free_glyph::Look`): the unaware mark's breath (its far colours), its
   bands' sway, a `shimmer` (its tint) or a `cycle` (its frames), which the shader evaluates
   too, before it lights the glyph: the look's colours are unlit, as the glyph's are, and the
   light (#2544) lights what the look made (`docs/dev/client.md`, "The quad layers"). So a scene where nothing
   moves and the light holds is the same glyphs every frame, and its producers keep them
   (`FreeGlyphs::renew`). A picture that keeps the glyphs (the death scene's sheet) holds each
   where its curve and its look had it (`FreeGlyph::held`).
   **Morphs** (#2280): a glyph with `morph: Some(Morph { into, t })` draws the shape
   between the glyph and another, `t` of the way (0 the glyph exactly, 1 the other), from the
   atlas's signed distance field: strokes flow from one glyph into the other where a blend of
   coverage would only cross-fade. The caller moves it and blends its colour. How the field is
   made, what it costs, and how the shader draws from it: `docs/dev/client.md`, "Morphing".
   A seen death uses it ("A death that morphs", below); `--morph AB` (dev) shows one.
   The console shader binds the same field (#2293), so map and UI glyphs can be read as
   distances too; nothing draws with it there yet.
   **Colour bands** (#463): a glyph's `bands` draw it in up to four horizontal
   bands (`free_glyph::Bands`: the glyph's colour first, then `more`, a `count`, and a `drift`).
   The vertex's glyph data is `[slot, flags, count, drift bits]` and the other three colours are
   flat vertex attributes, so plain glyphs cost nothing more in the shader than a branch. The
   bands lie over the rows a capital letter covers (`GlyphAtlas::cap`, the params' `ink`), band
   k's middle at k + ½ band heights, with a soft border (`SEAM`, 0.35 of a band) between
   neighbours; `drift` (band heights) moves the borders, clamped so the top and bottom bands
   always stay. `ui/glyphs.rs` uses it for a creature whose `Shape::bands()` has two or more
   colours (a composite animated thing, `docs/dev/animated.md`): each band is palette-mapped,
   lit, and glows as the glyph does, and the borders sway slowly (the look's `sway`, the
   shader's: ±0.3 band, 7 s, the creature's own phase, `free_glyph::SWAY_AMOUNT`, `SWAY_PERIOD`),
   still without glyph animation (reduced effects). A sliding creature is
   banded too: it is always on this layer.
   **The unaware mark** (#687, Stalker's eye; `docs/dev/surprise.md`): for a creature whose
   `SeenActor::unaware` is set (the snapshot sets it only for a player with the talent),
   `ui/glyphs.rs` mixes its colour, and each band's, toward `UNAWARE_TINT` (`#8a96a8`, a cool
   slate) with `unaware_tint(fg, mix)` before the palette and the light. The mix breathes
   between 0.15 and 0.35 over 6 s (`anim::breathe` in the shader, `free_glyph::BREATH_PERIOD`;
   the creature's own phase) with glyph animation on: the glyph carries its colours at 0.15 and,
   in its look, at 0.35, both unlit, and the shader goes between the two in linear light and then
   lights the result (#2587; before, the
   mix itself moved, in sRGB: the same at both ends, within a step or two between). It stands
   at 0.25 without glyph animation (reduced effects): still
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
   **A death that morphs** (#2258, design idea 9, reworked on the owner's word on #2271;
   `ui/dying.rs`): a creature seen dying becomes its corpse. The snapshot no longer has a dead
   creature, so `Dying` remembers each seen creature's glyph and colour (its first band's, for a
   composite), where it stood, and the objects under it as the last turn showed them; a
   perceived `Event::Died` of one of them (never the player) starts a `Fade` where it died,
   when the blow that killed it lands on screen (`blows::killing_blow`, `blows::death_lands`;
   the glyph whole and still until then; `ui/blows.rs`, below), pushed under the living
   creatures (after the sensed marks). Where the map will draw the top of a pile on that cell
   (not a trap, a chest, stairs, or an air cell), the glyph morphs into that top object's glyph
   (the corpse, or a drop, or what lay there before; `FreeGlyph::morph`, docs/dev/client.md
   "Morphing") over `MORPH_SECONDS` (200 ms, smoothstep-eased), along a quadratic Bézier from
   the cell back to it through `SLUMP` (0.3 cells sideways away from the killing blow's
   attacker, 0.36 down: halfway it is half of that out), leaning by up to `TILT` (0.3 rad) the
   same way; its colour blends from the creature's to the object's (both palette-mapped, in
   linear), lit from `ACTOR_FLOOR` to the map's `TERRAIN_FLOOR`, so at t = 1 it is the object
   as the map draws it. The whole pile there is held back until the morph ends
   (`Dying::left`, `MapKey::left`, `ui/mod.rs::shown_top`, one stack each), so the morph lands on
   a clear cell and the map takes over in the same frame (the morph is not drawn at t = 1). With nothing to become, the glyph
   sinks `SINK` (0.09 cell heights, eased out) and its alpha falls as (1 - t)² over
   `FADE_SECONDS` (250 ms); what the death left (the stacks on its cell beyond those under it
   the turn before) is held back only until the blow lands, and a creature that died elsewhere
   than it stood holds nothing. A creature not seen the turn before (a run loaded or replayed
   onto its death) just vanishes. Until a morph or fade is done its cell is the dying glyph's
   (`Dying::cells`, `MapKey::dying`): where the map would draw only bare terrain there (no
   object shown, trap, chest, or stairs), the terrain's glyph gives way and does not animate, as
   under a living creature, so no floor `·` shows under the glyph. Behind `motion` (off with reduced effects: the corpse at
   once); a level change ends them all. With frozen visual time the last turn's began at visual
   time 0, so `--freeze-time T` shows their moment `T` seconds in (the goldens' 1 s: over).
   Tuned with `cargo xtask clip --scenario arena --actions "wait*6" --to 1 --size 960x540
   --crop 360,180,240,140 -- --keys "Esc s" --keys-after-frames 1` (the archer's shot kills a
   giant rat, which becomes its corpse), frame by frame with `--keep-frames`: the morph reads
   as the `r` keeling over into the `%`; the owner found the plain fade too slight ("does it
   really?").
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
   the more faded in; the light's keep (`Moment::keep`), its glyph and its id as a seed) into
   `render::glow::Glows` (emptied as each frame begins, like `FreeGlyphs`: `MapPresentation::begin`, `ui/presentation.rs`).
   The school colours are palette-mapped in `ui/spell_glow.rs` when the settings or the effects
   change. The glow is presentation only:
   it sheds no light (core has no rule about it; the status's own `light`, Lit's or a fire
   cloak's, is separate), and it is not in the content fingerprint.

   **Altar halo** (#2194): a living altar's glyph has the same
   halo, in its glow light's colour, so its faith (each its own colour) or an old altar's grey
   reads at a glance up close, where the cast light is drowned by the player's lantern and
   the terrain's own `glow` blooms every altar gold alike. `ui/altar_halo.rs::emit` (after
   `spell_glow::emit`) takes, when `Game` changes, `PerceptionView::altar_glows` (the altars in
   sight with a record, each with `Content::altar_glow`: its church's light, else its kind's),
   and each frame pushes a `GlowInstance` per altar with `own` set, in the light's hue at full
   brightness (`tint`, linear) at the strength `ALTAR_HALO` (0.4 of a spell glow's: at 0.7 an old
   altar's pale grey about the thin gold `_` read as a hard grey slab in a dark room, #3476). An
   own halo has no glints. Its halo reaches farther than a spell glow's
   (`OWN_HALO_REACH` in `glow.wgsl`: the atlas's blur to the power 0.6, since `_` is a thin glyph
   and its plain halo hardly shows) and lies at half strength over the glyph's own ink
   (`OWN_HALO_CORE` 0.5: the layer lies over the map grid's glyph rather than under a free one;
   cut out whole, the 2× atlas outline and the 1× map glyph part by a pixel and leave a dark
   seam), and only over what the player sees (`show_at`). A **spent** altar, an altar
   **without a record** (a prop: the water garden's, so the `water-garden` golden keeps its
   look), a **remembered** one, and one **under another glyph** (a creature on it, something
   lying on it: the lighting's `OCCUPIED`, `altar_halo.rs::shown`; #3476: the halo of a `_` no
   one sees was a smear about the other glyph) have no halo (out of sight the glow is not seen;
   nothing fades in or out). It does not pulse: the terrain's `pulse` stays the glyph's own. Not behind a
   switch: it is information, like the spell glow's halo. Tests: `altar_halo.rs` (the hue; none under another glyph),
   `world/classes/consecrate_tests.rs` (`altar_glows` before and after Consecrate, none for a
   spent or record-less altar).

   **The glow layer** (`render/glow.rs`; drawn by the engine's `glow.wgsl`):
   `glow::compose` packs the frame's quads (`Frame::glow`), which the host draws as
   one quad per instance, the glyph's square (`⌈h⌉ + 1` either way of its centre), the
   instance packed into flat vertex values (`frontend::GlowVertex`: the map cell, the darkening,
   whether the halo is an own one; the colour and strength; the glyph's slot and seed). One
   draw under the free glyphs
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
   over the free-glyph layer: the same quads with `params.top` 1. The glyph's slot and the seed ride in
   `GlowVertex::glyph` (`pack_glyph`); the time and the motion switch are the uniform's
   (`GlowParams::time`, `motion`), so the quads cross only when the glows change (#2542). The halo shows with reduced effects too
   (information: reduced effects stills it, the glints gone, as `motion` off does); the
   `spell_glow` switch turns it off. With `glow` on the school colours are
   `post::emissive` by `ui/spell_glow.rs::GLOW_EMISSIVE` (0.1). Check with `--scenario glow`
   captures; there is no golden of it (the owner: "do not create golden screen shot out of this
   particle effect. it's not worth"). Frame cost: `cargo xtask bench-frames`' `glow` row
   (`xtask/src/bench_glow.rs`: fifty glowing actors, `docs/perf.md`).
3. **UI console**: the same console material over the whole window; unwritten cells are
   transparent.

**The title scene** (`assets/data/title.toml`, whose header has
every field): while there is no run, the map's layers are free, and the painting behind the
main menu and the screens opened from it is drawn on them: a night skyline seen from the side
(Grægweall under the moon, Cēaptūn's lights on the shore, Fyrbeorg smoking in the east), made
of small glyphs as a painter lays dabs. `Client::frame` calls
`MapPresentation::present_title` in place of `present`; nothing is new in the engine.
- **The data** is loaded and checked by the core (`ascmearc-core/src/content/title.rs`,
  `Content::title`, `TitleScene`, deserialized as it is written: every particle kind exists and
  has a `rate`, a feature stands on a ridge there is, glyph lists are not empty, every number
  is in its range, the ranges in `check`). Its glyphs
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
  ridges' crests from noise with their peaks and lava (`land.rs`), the lattice's dabs and the
  wash under them (`paint.rs`), the features' rows a dab a character (`features.rs`), the water
  mirroring what is over it with a streak under every lit window and the moon (`water.rs`), the
  stars, the moon, and the sky's strokes along slow eddies and in rings about the moon
  (`heavens.rs`), and each cloud layer's dabs in the cloud's own space (`sky.rs`: noise with a
  threshold that repeats across after a window and a little more); the measures are
  `easel.rs`.
- **A frame only moves and lights it** (`Painting::draw`, pure in the time): each cloud dab's
  place on its layer's wind (the dabs travel whole, so a cloud drifts as one painted mass and
  nothing boils) and its colour under the `[[light]]`s on the side turned to each; a star's
  twinkle and the moon behind a cloud; a window's and the lava's waver; the water's glitter;
  the fire's breath; and the `[[flash]]`es (sheet lightning, a flare of the fire), which light
  the clouds and the air, and bloom where they are over white.
- **The wash** under the dabs (the sky from horizon to zenith, the air each light lights, the
  clouds' veil, the land's dark) is the visual light on white map cells (`Painting::wash`,
  `VisualLight::show`), which the shader eases from cell to cell: smooth where a cell's own
  background would step. `MapPresentation::dim` is 1 under the scene, so the light has no
  readability floor. It is made again `[pace] wash` (10) times a second of visual time while
  anything moves.
- **The land hides the clouds pixel by pixel**: a cloud's dab is drawn under the sky
  (`FreeGlyph::under_sky`), and the free-glyph layer's sky mask (`Painting::sky`, a cell
  a pixel up to 2048 across, open above the skyline) cuts it where it drifts behind a crest, so
  no dab pops as its middle crosses the land's edge.
- **The layers are written** by `ui/title_scene.rs::present`: the painting, the sky mask, and
  the particles' cell mask (every cell `seen`) when the layout, the effect switches, or the
  content changed; the wash and the particles' emitters then and at `[pace] wash`; the dabs
  then and at the graphics quality's `dabs` (`title.toml`'s `[pace.dabs]`: 20, 40, 60 a second; between two the same dabs are kept, `FreeGlyphs::keep`, and the
  free-glyph layer does not cross, as the death scene's own glyphs between its moments). So a window draws the scene at the frame pace's `frames`
  (`data/pace.toml`, which a run follows too: 40, 40, 60 a second), not at the display's rate (`title_scene::frame_rate`, `still_for`,
  `Frame::wait`: `docs/dev/client.md` "The frame"), behind the menus and behind the death
  screen once its burn is over: rounded up to a whole number of frames a dab moment (30 with
  dabs 20 draws 40), so the frames are evenly spaced and every dab moment is one of them;
  with nothing in the scene moving (reduced effects) at the frame pace's `still` (20). The levels
  were set by measuring the title's main-thread cost at each pace (#2538). Only the
  particles move between two (the sparks, the quickest, cross about 2 of their cells a second,
  a cell a 120th of the scene's span). **Particles** are the engine's, as a run's: the
  `[[field]]`s are field rows over the grid and the mask's margin, in tiles of `TILE` cells
  (a field's tiles are one draw, `docs/dev/client.md` "The engine's renderer"),
  and the `[[emitter]]`s point rows, all of the layer `over` (over every dab). A lit kind is
  lit by its rows' tint, the scene's lights there (`Painting::light_at`), and the title's
  kinds table drops `KIND_LIT` (`title_scene::kinds`): the visual light here is the wash. Here
  a kind's `scale` is against a dab (the same function scales the table's sizes by
  `Easel::scale`) and its motion is in cells 1/120 of a span across: every row's `down` is
  that long (`[0, span / 120 / cell]`): `down`'s length is the emitter's unit
  (`EmitterRow::down`, held by the engine's reference tests), so every displacement is
  stretched by it and a plume is as tall against its mountain at any window size. The title's
  particles are not darkened (`ParticleParams::dim` 0).
- **A run takes the layers back**: `MapPresentation::take` forgets the other side's state when
  the layers change hands (the map's key, the particles' cell mask, the light's last pack,
  the sky mask). The title scene is dropped then, its painting and the buffers it fills
  (`title_scene::Memory`, about 4.6 MB at 1280×720), and the room the free glyphs and the
  emitter rows took for its dabs and tiles is let go (`FreeGlyphs::release`, `Emitters::release`), so a run holds
  none of the scene (#3293). Every way back to the title (death, save and quit, a run left
  any other way) paints it anew in its first frame, as a change of hands always did; the
  title's music follows the run, not the picture (`audio/music.rs::place`).
- **Switches**: `motion` stills the clouds and the flashes, `flicker` the stars, the windows,
  the lava, and the fire's breath, `glyph_animation` the water's glitter, `particles` the ash,
  smoke, sparks, and embers, `glow` the bloom; reduced effects leave a still painting.
  Everything that moves is a function of visual time, so `--freeze-time` draws the same
  picture every run (the `main-menu` golden).
- **The menu over it**: `[calm]` dims the painting behind the menu's panel, and the legal
  notice on the bottom row stands on a plate of the panel's colour (`menu.rs`). The panel is
  frosted glass (#2299, `ui/frosted.rs`): the main menu's, every screen's the title opens
  (#2473: Characters, Graveyard, New run and character creation, Settings and Files,
  Controls, Credits, Mods, and the one dialog), and the death screen's `Panel`s are glass
  (`Panel::glaze` right after `Panel::new`, `Console::glaze`); a new screen reachable from the
  title glazes its panel too. While no run is being played
  (there is none, or the death screen is open over it: #2391) and the `distortion` effect is
  on, `Rendering::compose` packs their cells of the panel's background clear (a cell
  of another background, or under a later panel, stays opaque), and each becomes a
  `Post::frosts` entry over its cells with `[frost]`'s `sigma`, `tint` (through the palette, as
  a background), and `opacity`. Over a run being played (the pause menu and the screens it opens), with `distortion` off (reduced
  effects), or with no `[frost]`, the panel is opaque as before. Its text and frame stay crisp over the blur.
- **Not there for free glyphs** (the engine's, so not used here): the heat haze and the
  animation table (`wave`, `flow`, `shimmer`) are the console shader's, on cells of the
  atlas's size; the scene's glitter and waver are computed on the CPU instead.
- Tune with `--content-dir assets --screen main --capture` at several `--freeze-time`s and
  window sizes (no rebuild for a data edit), and `cargo xtask clip` with no scenario, which
  starts at the menu. Tests: `content/title.rs` (the shipped scene, refusals, the
  fingerprint), `render/title/tests.rs` (any size painted and the same every time, the grain
  at small windows, still without motion, the skyline at the bottom, the flashes).

**The death scene** (#2391; `[death]` in `assets/data/title.toml`,
whose header has every field): behind the death screen the world where the run ended drains of
colour, turns to an old map drawn on parchment, and burns away, from where the player died
outwards, into the title scene's night. `Client::frame` calls `MapPresentation::present_death` while the death screen is
open; the UI draws no message line or status bar under it (`ui::draw`). Its one engine
feature is the map console's burn mask (`Frame::burn`, below).
- **The sheet** (`render/death.rs`, pure): for `settle` seconds the run is presented as it is;
  then its last frame is copied, `Sheet::take`: the map grid's cells in the viewport, the
  light at each (`VisualLight::sample`: the snapshot's steady light, without the flicker, the
  creature shadows, and the client's own lights that the GPU adds, which are never read back;
  the readability floor baked in, a cell the run
  did not light fully lit), and the free glyphs over them, lit by that light
(`FreeGlyph::resolved`), placed on the title's grid (the run's
  map cells are the UI's). The sheet is the whole of the title's grid: its cells off the
  viewport (where the message line and the status bar were) are blank, so they turn to bare
  parchment and only the fire shows the night. Only what the map showed, so only the
  perception snapshot's (the fire's start is the perception's viewer). Each
  cell gets its paper (ink by its glyph's brightness with `hue` of its colour, uneven by
  `ink_vary`, the parchment a little browner under a bright background), its light's tone (the
  mottling `grain`, the browned edges and blotches darkest at the very edge, `edge_dark`, and a
  tone wandering between warm and cool, `warmth`: in the light so the shader eases them from
  cell to cell), when it turns (low noise, `patchy`), and when it catches. The burn runs as real paper burns: the
  window is a sheet `sheet_width` cm wide (42, A3), and the flame front spreads over it at
  `spread` cm a second (1.5, flat paper's speed) from the cell where the player died, lit at
  `burn`, and from `edge_fires` fires lit on the window's edge `edge_fire` seconds later (at
  places at least `edge_far` of the farthest distance from the death, chosen by where in the
  level it was); a place catches when the nearest front reaches it, made ragged by noise of
  `ragged` cm and, within a cell, `fray` cm (`Front`: a cell at its middle, a dab at its own
  place). If that would take longer than `burn_most` seconds, the fronts are sped up to
  end within it. The bands are in cm too: the charring `scorch` ahead of the front, the
  flame rim `flame_band` behind it, and the char `char_band` behind that, so in seconds they
  are the band over the front's speed (`Sheet::scorching`, `Sheet::burning`,
  `Sheet::charring`); then the ash lies `ash` seconds.
- **The dabs** (`render/death/dabs.rs`, #2399, #2408): the paper's grain and the fire are drawn
  as the title paints, in free glyphs smaller than a cell on the title's loose lattice (its
  `Easel` and `[brush]`, so the same size and stray as the night's dabs), each with its own
  moment on the front, sorted by it. Before the fire a dab may be a mark of the grain: a
  crease along one of `creases` folds (`crease_glyphs`, a dark side and a light one), a spot
  of foxing where its noise is high (`fox_glyphs`, more towards the rim), or a fibre
  (`fibre_glyphs`, `fibre` of them, turned any way), its colour the paper's under it shaded;
  and each inked cell's glyph is drawn again a little larger and faint, the ink `bleed`ing
  into the paper. All of it comes in as its cell turns and goes as the charring darkens it.
  On the fire every dab is, in turn: a mark of scorching (`scorch_glyphs`, light to heavy,
  coming in at its own share of the band, browner and denser as the flames near, `heat` at
  the very front); a flame (`flame_glyphs` changing `flicker` times a second, each at its own
  beat, `flame` hot to cooling, brighter than its colour by `glow` so bloom takes it, leaping
  a little above its place; `flame_dabs` of them to a dab of the lattice, on average: past
  one, more dabs set about each lattice point, its own place and moment, that show only as
  flames, so the flames are denser than the paper's other dabs, #2606); char (`char_glyphs`, `smoulder` of them still glowing); and, for
  `ash_dabs` of them, a flake of ash (`ash_glyphs`, `ash_color`) fading and drifting up.
- **A moment** (`Sheet::look`): the light's saturation falls over `drain`; the cell eases to
  its paper and its light to its tone over `paper`. The fire on it is the burn mask's, pixel
  by pixel (below), so the cell stays that paper until it has caught all over (`holds`: its
  latest neighbour's moment, frayed late: the mask's front reaches a pixel between the cells'
  middles); then it is burnt (`Look::Burnt`): the night's white cell under the char's colour
  as light (with `heat` while it burns), walled off from the paper beside it like the night,
  and under the ash the night comes up through it (its light eases into the night's wash, and
  the night's dabs fade in over it); then it is a hole. Off the sheet (the light's margin
  outside the window, or everywhere when the map showed nothing to take) the night comes up
  over `night`.
- **On the layers** (`ui/death_scene.rs`): the title scene is drawn as behind the menu
  (`title_scene::present`) under a `Cover` worked out at `RATE` (20) moments a second: its light
  is the paper's where the sheet is and the night's wash times how much of it shows elsewhere,
  and the night's cells beside the paper are walls (`VisualLight::show`'s `walls`), so neither
  light eases into the other; its dabs show only over holes. Then the paper's cells are written
  on the grid, the particle mask is set (holes `seen` and `sky`, paper `sky`: the night's
  particles only over holes, the embers anywhere), the embers' and the ash's rows (`embers` and
  `ash_flakes`, kinds of `data/particles/death.toml` whose `over` is `sky`, from `embers_share`
  of the burning cells while each burns and `ash_share` of the ash cells while each lies as
  ash), and the sheet's free glyphs (`Sheet::marks`: the bled ink, the grain, the creatures
  drained, inked, and gone when their cell catches, and the fire's dabs; none brighter than
  white with `glow` off). `Layers::Death` owns the map's layers; `MapPresentation::dim` and the
  particle kinds table treat it as the title. Once all is burnt the picture is the title
  scene's, so leaving for the main menu changes nothing behind it. When the window is resized
  (the layout's generation changes) the sheet is taken again: the run is presented once more
  for the new layout and copied onto the new grid, the scene's clock running on.
- **The burn mask** (#2400, #2421; `ui/death_burn.rs`; the engine's `Frame::burn`,
  `docs/dev/client.md` "The frame"): every stage of the fire is drawn finer than a cell, so
  no edge follows the cells. Its field is a texel a cell of the sheet: the moment the cell
  catches (`Sheet::catches`), and the night shown once a pixel has burnt away, the wash there
  as the console shades a night cell (`shade` of white, no floor; made again when the wash
  is). The map console reads the moment between the cells' centres, so the front moves
  smoothly through each cell, and frays it either way by up to `fray` cm's worth
  (`Sheet::fraying`) by a noise of pieces `pieces` cm across (`Sheet::piece`). From that
  moment each pixel picks its stage (`Sheet::stages`, as `Sheet::look`'s burnt cells have
  them): within `scorch` ahead of the front the paper under it chars (its lit colours
  through `scorched` over the parchment, the ink sinking into it, `heat` only at the very
  front); then the flames' `flame_band`, glowing with `heat` and dying to embers; the char's
  `char_band`; and the ash, easing into the night and crumbling away into it within `ash`
  seconds, each pixel at its own moment (a second noise of the same pieces); the last pixel
  has by `Sheet::burnt`. The fire's dabs are drawn over it. The time is the scene's, every
  frame. Off under a run and the title, and with `motion` off.
- **Time**: the seconds since the death screen opened (from visual time 0 under
  `--freeze-time`, so a capture at `T` shows moment `T`). Switches: `motion` off takes the sheet
  at once and shows the still moment `still` (the paper map); `flicker` stills the flames;
  `particles` drops the embers; `distortion` off keeps the panel opaque (`ui/frosted.rs`).
- Tune with `--content-dir assets --replay <a death> --freeze-time T --capture` and `cargo
  xtask clip --replay <a death> --to 20 --fps 10` (a death: `cargo dev-cli replay --create
  --scenario ceaptun --actions "afflict:bleeding*16 afflict:poisoned*8 wait*40"`). Tests:
  `render/death/tests.rs` (the sheet's place, the floor, drain and paper, the fire's order and
  its end, the char and the ash, the dabs finer than the cells, the grain, determinism, the
  burn mask's field and stages), `ui/death_scene.rs` (the moments, the cover), `ui/death_burn.rs` (the
  field, when it is sent, off without motion), `content/title.rs`; the mask itself on a GPU,
  the engine's `crates/ascmearc-render/src/burn_tests.rs`.

**Fire transitions** (#2463; `assets/data/fire_look.toml`,
whose header has every field, `content/fire_look.rs`): fire on the ground (docs/dev/fire.md)
plays out finer than a cell, a little behind the game, by the burn mask's map mode
(`BurnMode::Map`; `Frame::burn`, `docs/dev/client.md` "The frame"). Display only, from the
perception only: core's fire is unchanged and no rule reads any of it.
- **The field** (`ui/fire_burn.rs`, `Fire::update`, made again whenever a turn has been
  applied): each burning cell in sight (`PerceptionView::blazes`) catches at core's `lit` and
  burns out at `lit` plus its terrain's `burns`; a cell in sight waiting beside it to catch
  (`PerceptionView::catches`, core's own moment, by the weather: docs/dev/fire.md) is its
  next, caught at that moment when a burning neighbour in the field lasts until then (so its
  scorching shows ahead of the front; one the fire will not reach stays out); a cell in sight
  beside a burning one that does not burn and has no char yet is soot from the burning
  terrain's clear-weather `catch` after it caught (a wall's face lighter: `soot`, `soot_wall`,
  about the soot a burn-out leaves, which takes over); a cell whose fire went out in sight stays while its embers cool, or while a cell
  around it still burns or cools (#2499: the mask reads its burn-out between it and them, so
  it would otherwise leave mid-burn). The cells beside the
  field hold moments `fill` later than their latest neighbour's. Each cell's span is worked out
  as the mask reads the moments (between the centres, frayed): its hold, when every pixel of it
  has caught, and its release, when the first burns out, never before the hold, and never
  sooner than `apart` before its own burn-out (#2602: a tree beside grass, which burns out five
  times sooner, burns on as a burning tree, its pixels by the grass lying painted, dark, until
  then, not drawn burnt out under a flat front for most of its burn).
- **The clock**: a turn's fire plays over `catch_up` real seconds from where the shown time
  stood, then stands until the next turn; a turn more than `jump` behind (a rest, a level
  entered) plays only its last `replay` seconds. A level entered, or first seen, starts with
  the clock at the game's time. Under `--freeze-time` it never moves.
- **The hand-off**: by the clock, a burning cell is drawn (`draw_map`'s `MapKey::fire`, the
  glow and haze of `effects::draw_cell_fx`) as the terrain it was until its hold, as its
  burning terrain until its release, then as what the fire leaves; the mask paints what lies
  between. A cell whose hold and release are less than two `settle`s apart (grass and webs,
  whose front is about as wide as they burn) stays painted throughout, so no burning look
  comes and goes a cell at a time. Standing flames (`ui/flames.rs`) show only on burning
  cells outside the field (`Fire::flames`). The fire's light and its embers' particles follow core
  at once, as before.
- **The mask, per pixel** (`crates/ascmearc-render/src/burn.wgsl`'s `burn_map`): one texture load for a cell
  far from the fire. In the fire the pixel's moments are read between the texels' centres and
  frayed either way by up to `fray` (noise pieces `grain` cells across, fixed to the level);
  `scorch` before it catches its colours are drawn toward the fire damage type's char (light,
  then heavy) before the light, the glyph sinking in, the front giving off `warmth` of the
  burning terrain's glyph colour (fading over `flare` behind it); caught, it is painted the
  burning terrain's background, lit as its cell, its flames drawn over it as dabs (below; the
  look's flame is left black, so the mask paints none, #2604), until the hold, then thinning to `body` (the burning terrain shows through: no standing
  flames on a cell in the field, whose glyphs would show the cells); painted again from
  `settle` before the release, giving off `embers` of the glyph colour over the
  `settle` before its own burn-out, then cooling over `cooling` (over the paint, dark, until
  its cell's release, then over what the fire left). Soot scorches to its share and stops. Where the fire meets a cell beside it that
  does not burn (or soot), the edge wanders either side of the cells' line by up to `edge`
  cells, one noise deciding where for the pixels on both sides: the fire overhangs that cell
  there, and elsewhere the burning cell's own pixels show that cell (its background, its ink as
  at its nearest pixel, its soot) from their scorching until their paint has gone, so the fire
  stays in its cells on average, no edge follows the cells, and nothing is left at the end.
  Soot and the cells beside the fire meet the same way. No line between cells shows as a
  straight edge late in a burn either (#2499): a pixel's burn-out never reads a cell outside
  the fire (soot's and the cells beside's moments are later than every fire around them: they
  count as burning out with the pixel's cell), and is read at a place moved by a noise up to
  `edge` cells (at most half), so where two neighbours burn out far apart (grass beside a slow
  bush) the burn-out wanders instead of creeping straight across; no neighbour is read more than
  `apart` later than the cell the place moved to (#2602), so the grass by a tree burns out with
  the grass instead of halfway to the tree's burn-out, a front left in the burnt ground; and as each cell thins and
  gives way at its own hold and release, the more painted of two burning cells overhangs the
  other by a noise's depth from none to `edge` (at most half a cell; #2507: a noise of pieces smaller
  than the edge's, stretched and eased, never flat, so its inner side wanders across the whole
  depth and bites as the fire's edge does), a cell outside the fire counting as painted while the cell
  is thinned, so on the line both sides are mostly painted alike (`burn_painted`).
  The looks (`Fire::table`, through the palette): a table of eight, one per burning terrain
  (six shipped) and soot's two.
- **The flames' dabs** (`ui/fire_dabs.rs`, #2604): the flames are small flame glyphs
  (`dab_glyphs`, `dab_size` of a cell), `dabs` to a burning cell on average (about 1.5 times the
  death scene's flames' at a window about 100 cells across), each at its own place in the cell
  (fixed to the level), drawn as free glyphs over the paint, under the spells, as the death
  scene draws its fire's flames. Each reads the field and the clock as the mask's pixel at its
  place does (`Fire::flaming`, `Fire::texel`, `Fire::now`): its moments between the cells'
  middles (a neighbour that is not fire burning out with the cell, none read more than `apart`
  later), frayed by up to `fray` (a noise of pieces `grain` cells across); it comes in as its
  place catches, at `flame` opacity, thins to `body` from its cell's hold and comes back from
  `settle` before its release (each dab at its own moment within `settle`), and dies down over
  the `settle` before its own burn-out. Its colour is the burning terrain's flames' effect's at
  the standing flames' heat, flickering (`flames.rs`), blooming by the effect's `glow`; it
  changes its glyph, leap, and sway `dab_flicker` times a second, each at its own beat.
- **Switches**: `motion` off, or no file: no field and no clock, cells change whole at the
  turn's end as before (and the standing flames show). `glow` off: no heat at the front, no
  embers, and the dabs do not bloom (the colours stay). `flicker` off stills the dabs (the mask
  never flickers).
- **Cost**: the field is made once a turn and laid on the grid's cells when it or the view
  changes (a texel a console cell); the mask is off with no fire in the field, and a pixel far
  from it costs one texture load. A caught pixel skips the burn-out's warp and noises while
  none of the nine texels about its cell can burn out within `settle` and `fray`
  (`burn_out_at`), and the overhang's noise while no neighbour is more painted
  (`burn_painted`): `BURN_SKIP`, which changes no pixel (#2507; `burn_tests.rs` draws a burn
  with it and without). The dabs are worked out on the CPU every frame, only for the burning cells
  in the field on the grid (about 0.2 to 0.5 ms a frame more than the painted flame for the
  benchmark's radius-8 grass fire at 1280x720 on Mac, measured offscreen; `cargo xtask
  bench-frames`' `fire` row).
- Tune with `cargo xtask clip --scenario courtyard --actions "zone:fire@14,5,0" --to 5 --
  --keys "s s s s s s s s" --keys-after-frames 15 --keys-every-frames 15` (a wait every half
  second; no rebuild for a data edit with `--content-dir assets`). Tests: `ui/fire_burn_tests.rs`
  (the field from a blaze, the hand-off, the clock and its jump, the texels, off without
  motion, a burnt-out cell cooling and staying while a neighbour burns, no standing flames in
  the field), `ui/fire_dabs_tests.rs` (the dabs of a caught cell, the same each time and still
  without flicker, none without motion, each only between its moments),
  `content/fire_look.rs`, and the mask on
  a GPU in the engine's `crates/ascmearc-render/src/burn_tests.rs`.

**The font** (`render/atlas.rs`): JuliaMono Medium (`assets/fonts/JuliaMono-Medium.ttf`, 3.3 MB,
about 11 000 glyphs), rasterized by fontdue into the atlases. The atlas holds printable ASCII,
the content's glyphs, and the fixed `GLYPH_RANGES` (Latin-1 and Latin Extended-A and -B, so
every Old English letter: ā ǣ ȳ æ þ ð ƿ, #1816); any other character draws as `?`, and text
fields refuse it (`atlas::draws`). Two tests in `render/atlas.rs` keep text from drawing `?`:
`every_content_string_draws` (every string in every TOML file under `assets/`, so every
language's text under `assets/lang/`, where the player's words live: `docs/dev/localization.md`) and
`every_ui_string_draws` (the string literals of `crates/ascmearc/src` and
`crates/ascmearc-core/src` outside comments and test modules); a character either fails is
added to `GLYPH_RANGES` (and `SAFETY_RANGES`), or the text changes. ascmearc-assets embeds it (`FONT`).
**Only the outlines in use are loaded** (#3289): fontdue expands the outline of every glyph a font
file's character map names when it loads it (the whole of JuliaMono: 39 MB of heap), so
`atlas::Font::of` gives it a copy of the file whose map holds only the atlas's characters
(`glyph_set` with the content's glyphs; `render/font_file.rs`: the file's bytes as they are, a new
`cmap` table appended and the table directory pointed at it). Every other table is the same, so
each glyph draws exactly as from the whole file (`the_font_draws_what_the_whole_file_draws`), and
the copy is dropped once loaded. fontdue would also load every glyph the substitution table
(GSUB) names, whatever the map says (about 1 000 more, 4.7 MB of heap); the game draws by
character, never by glyph index, so it loads with `load_substitutions: false` (`atlas::settings`,
#3330; `the_font_loads_no_glyph_beyond_its_characters`), as the icon's own load does. The client makes it at its start for the content, and again when
the atlas is rebuilt for other characters (the Mods screen's Apply), so a mod's glyph outside
`GLYPH_RANGES` draws as itself (`a_content_glyph_outside_the_subset_draws`). The app icon is drawn
in this font too: its glyphs are all in `GLYPH_RANGES`
(`the_icon_draws_the_same_in_the_clients_font`). Text fields ask `atlas::draws`, which reads the
character map alone. The web build embeds a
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
on: `cargo test -p ascmearc --features font-subset the_subset`. Should a character of the atlas be
outside the subset (a mod's glyph; the web build loads no mods), a native build with the feature
draws it from the whole font, mapped the same way (`atlas::source`); desktop builds embed the
whole font and need no subset, since only the outlines in use are loaded.

**Visual lighting** (#2544; `render/lighting.rs`, and the engine's `crates/ascmearc-render/src/compose.rs` with
`compose_light.wgsl`, `light_table.wgsl`, and `lighting.wgsl`): the game's light is the simple
CPU model the rules need (below), and **the GPU makes everything visual from it**. There is one
light path, and nothing of it runs on the CPU per frame but a few numbers.
**Per turn** (when `Game` changes, the grid moves, or a setting a pack reads does:
`lighting::update`) `VisualLight::pack` packs the perceived light of the map grid's cells plus a
one-cell margin, from the perception snapshot only: the **base light** (`PerceptionView::base_light`,
ambient plus sky light; with the moons', darkvision's glow, and the lights past the light
slots), the **flags** (which cells are in sight, walls, where a noticed creature stands; the
saturation; the field light), the **light table** (the snapshot's point sources, at most
`slots` of `assets/data/lights.toml`, 64: place, falloff, colour, key, and the preset's stability)
with each cell's **reach** (a bit a light, where the game lets it reach the cell) and **share**
(the perceived contributions over the falloff at the cell's centre, so the GPU's steady sum there
is the game's light, before what shows of the lights over the day's, below:
`the_packed_light_is_the_perceived_light`), the **sky's light** apart (the
sun's, or by night the brighter moon's; on an open cell in sight the game shades from it, the
light that would reach it, marked for the GPU to shade: "Sun and moon shadows" below), and, where
light rose, the share it **eases** in from. It is sent in `Frame::light` when it changed (the
flags alone when only the LOS mask's marks did), about once a turn.
**Per frame** the client sends `Frame::light_params` (`VisualLight::params`): the table with
each light's fade (a spell's flash by its visual fade, a source held back until its missile
arrives at 0) and, after the table's, the client's own **free lights** (a burning missile in
flight, the spell effects' lights: no reach names them, they light every lit cell they have a
straight way to past the walls the player knows, times what a shadowed room keeps; the light
slots cap the table only, so these take the room past it up to `MAX_LIGHTS`, 96, and a full
table never puts them out, `a_full_table_leaves_room_for_the_frames_own_lights`), the spells'
darkening and slow eyes (two numbers), the running ease, the cloud shadows' scale, and the
creature shadows' numbers. **On the GPU** the compose pass draws two triangles before the scene,
only on a frame where something in it changed (the light or the parameters given anew, or the
visual time while `LightParams::moves`: a light flickers, the clouds drift, light eases in; a
still scene makes nothing, `a_still_light_is_made_once_and_a_moving_one_every_frame`): `modulate`
writes each light's flicker now (one texel a light: its hue's tint times its fade, the darkening,
and the eyes; its intensity in alpha), and `compose` writes the light texture, one texel a cell:
base + sky · clouds + Σ over the cell's reach of a light's colour ·
falloff at the centre · share · modulation · what the creatures in its way keep · what shows,
all of that eased. **What shows** (`light_table.wgsl`'s `adapted`, #3643): eyes take in the
light the day already gives, so a table's light adds `(1 − luma(steady))²` of itself over the
cell's steady light (base and sky): nearly all of it in the dark, about half at dusk, a faint
warmth at an overcast noon, none in full light. Added whole, a brazier at noon doubled the
daylight and washed snow out to white blobs. The game's light is unchanged (it decides what is
seen): only what is drawn takes the lights in; then the bright lights (a flash, a spell's own, which
the darkening leaves alone and which never ease); alpha is the intensity gain (the mean of the
lights' intensities weighed by the light they draw, base light = 1), applied after shading so a
flicker reads the same in dim and in overbright light. Walls take the table's lights here in
both modes, flat, so a torch-lit wall flickers with its torch. Every shader that lights by the
map reads that texture (`lighting.wgsl`: the console, the free glyphs, the particles), the
saturation from the flags. **Light that eases** (`render/rising_light.rs`, design `fx-eye-candy`
4.2; behind `motion`): where a lit cell's steady snapshot light (base light and sources, without
flashes) grows, a channel at a time, the pass draws it rising to its new value over
`EASE_SECONDS` (0.12 s, ease-out) from the share `Easing` kept (the bookkeeping is per turn, on
the CPU: which cells rose, from what); a channel that falls takes its value at once, so easing
only ever draws a cell darker than its light, never lighter (#2243's rule). Cells only now lit,
and every cell after a level change or a hand-over of the layers, show their light at once. A new
turn finishes a running ease at once, as it does motion, so a carried light walked with a key
held is never left dimmed ahead; the turn's own rise then eases. The ease is kept by level
position, so it follows the moving grid. With frozen time it begins at visual time 0. **Slow eyes**
(`ui/slow_eyes.rs`, design `fx-eye-candy` 4.1, visual only): when the steady light on the
player's cell (the snapshot's, less the spells' flashes) changes at least fourfold between two
turns (a level change too), the view starts up to 15 % darker on screen (`DARK`, into the
dark) or 8 % brighter (`BRIGHT`, into the light) and eases back over 1.5 s or 0.4 s, at full
strength from a sixteenfold change. It is `LightParams::eyes`, a linear factor on every drawn
light, spell light included; below 1 it also scales `Moment::keep()` and `ConsoleParams::dim`
(the floor and the unlit cells, as the spells' darkening), above 1 never, so a dark cell never
looks lit. Behind `screen_fades`; frozen, it began at visual time 0.
**Sun and moon shadows** (#3563; per cell in the compose pass, `compose_light.wgsl`'s
`sky_hidden` and `sky_shaded`, visual only): the game says which cells the terrain shades from
the sky's light (`Sunlight::compute`, `docs/dev/sky.md`), whole cells, from causes hidden or not;
the GPU draws how. **The input**: in the sky layer, on each open (unroofed) transparent cell in
sight that the game shades (never one in magical darkness, which darkvision may see), the light
that would reach it (the body's light as the eye
perceives it, times what a shadowed room keeps) with alpha 1; and in `LightParams::sky`
(`SkyShadow`) the body's shadow line (a step a cell along its longer axis), its height above the
horizon, and its apparent diameter (`sun_diameter`, or the moon's `MoonDef::diameter`, from
`sky.toml`). **The penumbra**: walking the shadow line through the marked cells gives a cell's
shadow's length `L` (steps from its caster to its tip) and its distance `s` from the caster; the
share of the disc hidden is `clamp(0.5 + (atan(L·tan h / s) − h) / disc)`, so a shadow is sharp
at its foot and softens over its last cells, the more the longer it is (about 0.08·L cells at
7°, 0.02·L at 53°); the sunlit cells just past a tip take their share too, and a shadow that ends
on a wall or out of sight keeps its depth. Sideways the disc blurs less than a cell, so nothing
does it there beyond the bilinear light between cells. **The depth**: a beam at height `h`
lights the ground by `sin h` against the sky's diffuse light (`DIFFUSE`, 0.1), so a shadow
keeps `DIFFUSE / (sin h + DIFFUSE)` of the light (45 % at 7°, 11 % at 53°), as grey under the
sky's blue base light: a winter shadow is a pale blue-grey, a summer noon's hard and dark. The
same holds for the moon by night. Flat light marks no cell, drawing the game's light as it is;
the drawn light is then lighter than the game's in a shadow (`the_packed_light_is_the_perceived_light`
leaves the marked cells out). Tests: `compose_tests::the_terrains_shadows_are_soft_at_the_tip_and_weaker_under_a_low_sun`
(GPU), `lighting::tests::the_cells_the_game_shades_from_the_sun_are_marked_for_the_gpu`,
`lighting::tests::a_darkness_zone_under_the_sun_is_not_marked_as_the_terrains_shadow`.
**Shadows shaped by the glyph** (#3600; `sky_shadow.wgsl` and `crates/ascmearc-render/src/sky_shadows.rs`, two
passes before the scene's; visual only): a thing with a shape casts its glyph's shadow, not its
cell's. A terrain's `shadow` (`content::ShadowShape`, `data/terrain/README.toml`) says how:
`box` (the default; walls, rock, closed doors, windows, what is set in a wall) keeps the game's
whole-cell shadow above; `glyph` (the default for a feature on its `ground`; trees, bushes,
reeds, statues, tables, columns, standing stones, boulders, crags) casts its glyph's ink. The ink
is the thing's **footprint** on the ground, stood
straight up `height` cells tall; its shadow is that footprint swept along the ground away from
the sun or the moon, `height` times the shadow of a cell-tall caster long (`cot h`:
`LightParams::sky`'s `step` and `length`). Nothing rises above the glyph on screen. Outside
the glyph the sweep of a hollow glyph is that of its whole width (a `U`'s shadow past its cell
is a block's); a thin footprint casts a thin shadow (an `I` with the sun behind it), as it is.

- **The input** (raw facts): `Solid::casts` per cell, `render/casts.rs`: the terrain's `height`
  in quarter cells, what stands up (`TerrainDef::stands_up`) at least a cell tall (a fence, its gate,
  and a leafless tree too, which have no height in the game), a cell seen or remembered, or
  out of sight where its shadow falls on open ground seen (the snapshot's hidden casters, their
  glyph in `Solid::creature_glyphs`, as the grid draws none there), with the corner
  shadows (never on the overworld). Only the cell's terrain glyph casts (a fixture, a tree, a
  stone): a creature, an item, and a chest cast none from the sky for now (the owner,
  2026-12-17), only their drop shadows; a creature takes the fixtures' shadows. All of it off at
  Low and with reduced effects (`LightParams::shadows`).
- **The profiles** (`profile`): for each atlas slot, the footprint cut into `STRIPS` (32) strips
  across the sun's way on the ground, and where each strip's ink starts and ends along it (red,
  green), read from the smooth atlas. An `Rg16Float` texture of 32 × slots, baked again only
  when the sun's way turns past `STEP_DEGREES` (2.5°) or the atlas changes.
- **The quads** (`shadow_vertex`, `shadow_fragment`): one flat quad an instance, an instance a
  cell of the solid cells (its grid's glyph), empty where nothing casts; each
  covers its caster's cell swept by the shadow, and `PENUMBRA_MOST` round it. A pixel finds its
  strip and how far along it lies, and its shade is the strips under the penumbra's width
  averaged by how much of it each covers, each shading from its ink's start to its end plus the
  shadow's length. Things side by side cast one shadow (#3630): where a caster's neighbour (any of
  the eight, abreast or staggered) half a cell or more across the shadow casts too, the caster's outermost strip
  with ink on that side runs on over the font's margin to its cell's side and past it for the
  penumbra's width, so no pale seam shows between their inks and no two half penumbras meet at
  their cells' edge in a faint stripe; the vertex stage finds the outer strips and the
  neighbours (`casts`, `inked_strips`). A thing alone keeps its ink's width: nothing is tuned to a
  font's margins. The penumbra is `PENUMBRA` (0.02 cells) at the caster's middle, wider by
  `SPREAD` (0.05) a cell along it, at most 0.2. It takes from the grid's light there, each
  channel's, what the compose pass would take on a cell the game shades whole: the compose pass
  writes that part of each cell's light apart (`compose_sky`: the sky's light, less the grey
  `DIFFUSE / (sin h + DIFFUSE)` of it a shadow keeps, under the clouds, eased and scaled as the
  steady light), and the shadow takes its share of the cell's composed light, both read between
  the cells with the grid's own weights (`grid_weights` in `light_table.wgsl`, which
  `grid_light_at` and `sources_at` use too): weighed apart, the share and the light it darkens
  ramped the shadow's depth across a cell beside a tree's or a game-shaded cell (#3630). So a full shadow is as deep and as blue as the terrain's, under a cloud too;
  the console and the free glyphs scale the grid's light by it before dynamic light's point
  sources are added, so a torch's light in it stays (`light_kept`). A wall's cell takes none.
  The ink of a thing standing on a cell (`Solid::casts`' height; its distance field,
  `ink_level`) is one surface (#3628): it reads the shadow once, at its cell's middle averaged
  over its cell's width across (`INK_WIDE`), and takes that share all over its ink, so neither a
  shadow's edge nor its top cuts the glyph in a lit and a dark part, and a shadow sweeping over
  it as the sun turns darkens it gradually; and none of a shadow lower than it there, the
  shadow's height at its middle measured from each strip's ink's end, as the coverage is, its
  top leaving it over `TOP_SOFT` (a quarter cell of height): a caster's own ink none of its own
  shadow, a column's top none of a boulder's beside it. Ahead of the caster and across, its quad
  reaches over the whole of a thing whose ink the shadow reaches; behind it, the penumbra only.
- **The shadow buffer** (`Rgba8Unorm`, the target's size, cleared to 1, a min blend): the share
  of the light each pixel keeps of the sky's shadows, each channel's (red, green, blue), and what
  the ground keeps under the drop shadows (alpha).
- **What takes them**: the map console reads the buffer once a pixel and scales the grid's light
  by its red, green, and blue before the point sources are added and before the light shades the
  colours, the ground's and the ink's alike, so
  a shadow on overbright snow is as deep as the game's own; the drop shadows' alpha darkens the
  open ground after the light (`console.wgsl`, `sky_shadows`). A creature, a free glyph, scales
  its grid light by the red, green, and blue at its light's point in its vertex shader
  (`glyph_light`, `sky_kept`). The death scene's sheet, lit on the CPU, takes none. In basic light a glyph
  that casts its own shape on a solid cell (a leafy tree) keeps its cell's light on its ink,
  not a wall's faces (`wall_light`), whose dim body between the faces would mark it.
- **The game's marks**: a cell the game shades from the sky is marked whole only if a box caster
  known to the player shades it by the game's rule, or a glyph caster off the grid the GPU draws
  (it finds none there, so the shadow would pop in on scrolling), or no known caster does (a cause
  not seen) (`casts::shaded_whole`, with `Setup::glyph_shadows`); a cell only glyphs on the grid shade
  keeps the sky's light, which their shapes then take. Open doors, runes, and the like have no
  height and cast nothing.
- **Cost**: a profile bake when the sun turns 2.5° (`32 × slots` texels); a frame, a quad a
  caster and a few reads of the profiles a shadow's pixel, and one read of the buffer a console
  pixel. Measured (Mac, release, 2560 × 1440, Cēaptūn at 17:00 in June, `bench-frames`' method,
  best of three): main 1.06, this 1.17 ms a frame at scale 1; main 1.23, this 1.34 ms at scale 2.
  Reading a standing thing's shadow once over its cell's width (#3628) costs, the same way in
  three alternated rounds: 1.17 to 1.19 ms before, 1.22 to 1.23 after at scale 1; 1.42 to 1.44
  before, 1.52 to 1.54 after at scale 2.
  The console's fragment stage binds 16 sampled textures, the default limit of WebGPU and
  WebGL2 (the 16th, the sun's light a shadow takes, for shape light's sides): the
  distance field and the sky layer it reads in the vertex stage only. Another texture there
  needs one of these moved to the vertex stage or packed into another.
- **Tests**: `cast_tests` (a glyph's shadow down one side of the cells above it; one at 45° with
  no gaps; a hollow `U`'s as whole as its box's past its cell; a drop shadow under the ink;
  two things side by side casting one shadow across their margins, and without a seam where the
  penumbra is wide; a thing alone keeping its ink's width with the sun off noon, and one with a neighbour on one
  side only on the other; staggered things casting one shadow; a full shadow
  even up to the edge of a caster's game-shaded cell; GPU), `lighting::tests::a_shadow_only_glyphs_cast_is_left_to_the_gpu_and_a_walls_stays_whole`.

**Cloud shadows** (`render/clouds.rs`, #2290; `docs/design/fx-eye-candy.md` 4.3,
visual only): under the open sky (the overworld and every outdoor level, never a dungeon), with
the sun up, in clear weather, and with the `weather` switch on, `clouds::shadows` gives the
level's scale and the compose pass (`cloud`) the share of the sky's light a cell keeps: two
octaves of value noise of the level position carried east-south-east by the wind with the visual
time (standing with `motion` off), over about half the map, at most 25 % of the sun's direct
light taken at a patch's heart (the ambient's and the lamps' light stays, so a cell darkens by
less). They drift smoothly, a frame at a time. On the overworld, where a cell is a journey,
patches are some twelve cells across and drift about a cell every three seconds; on an outdoor
level, where a cell is a few paces, some thirty-six across at about 0.7 cells a second (#2258).
Only the sky's layer is scaled, so a patch shows only where the sun lights a cell the player
sees: never on remembered cells, in the shade, or by night. Gameplay light lives in
`ascmearc-core/src/light/` (`mod.rs`: falloff and the wall-face rule; `cache.rs`: per-source shadow
masks, kept for every level visited, so a terrain change on any level calls `terrain_changed`
(#1518; ice, transparent to transparent, writes directly), a `hollow` preset's leaving out its own cell, and the player's carried light from
`WorldState::carried_light`, `world/items/lamp.rs`: a lantern ready in the Tool slot, by its object's
`light` and the stack's mode, hooded its `hooded` preset; `area.rs`: the rectangle the sun's and the
moons' light is found on; `sun.rs`: sunlight; `moon.rs`: moonlight and `Sky`) and is combined in `perception/lighting.rs`;
Σ contributions + base light == `light(p)` is a tested invariant. **Creature shadows**
(visual only; `render/light_sources.rs` has the numbers, `light_table.wgsl::light_way` the
walk): each creature **the player has noticed** (the snapshot's actors, never the world's: an
unnoticed creature must not show through its shadow) is flagged `CASTER` on its cell, and
shades **every point light** behind it, the table's and the client's own (a missile's, a
fireball's burst) alike: along the straight way from the light to a cell's centre (to the pixel,
in dynamic light), each caster cell crossed past the light's own cell (a creature never shades
the light it carries) keeps `KEEP` (0.4) of the light right behind it, back to all of it at
`REACH` (3.5 cells), so colored shadows come from per-light attenuation. The sun's and the moon's
shadow of a creature is its glyph's ("Shadows shaped by the glyph" above). With reduced effects,
and at the lowest graphics quality, no cell is flagged and the walk skips the test
(`Settings::creature_shadows`). Darkvision measures the snapshot's light, unshaded.
**Light stability** (presets' `stability.{intensity,hue,dips}` in `lights.toml`, absent =
steady; `compose_light.wgsl::modulate`): each light's modulation is a pure function of its key,
its stability, and the frame's visual time (steady with the `flicker` effect off), from a 32-bit
hash: smooth intensity noise within ±`amount`, a hue turned within ±`degrees` with its luminance
kept (`hue_tint`: the two weaker channels against the strongest, as a flame burns hotter or
cooler), and a dip about once every `every` seconds. Subtle by design, felt more than noticed,
never a strobe: the shipped presets keep `amount` and `depth` at most 0.25 each and `degrees` at
most 30 (the loader asks only finite numbers and a dip no longer than its slot). The lights past
the light slots are drawn steady. Tune with captures at several `--freeze-time` values (the same
picture every run); the crystals, fungus, runes, and altar must stay constant.

**Dynamic light** (#2243; the `lighting` setting, `settings/lighting.rs`, basic by default and
with reduced effects; `--lighting`): the same packed light and the same table (`LightMode`,
`Settings::light_mode`), but on open cells the compose pass leaves the table's lights out of the
light texture and `lighting.wgsl`'s `sources_at` sums them per pixel with the gameplay falloff
from each light's position (fractional for a moving light), times its modulation texel and
what shows of it over the grid's light kept there (`adapted`, over the light the ambient
occlusion and the glyphs' sky shadows leave, so a torch shows alike in a glyph's shadow and in
one the game shades whole). A light
lights only the lit cells its bit in the cell's reach names (the cells it reaches in the game),
weighed between cells by `grid_light_at`'s bilinear weights, so a cell the game calls dark never
looks lit and a light's reach ends as softly as basic light does. **2D shadows**: a light adds to
a pixel only if the straight way from the light to it crosses no wall the player knows (`BLOCKS`
in the cell flags, seen or remembered; `light_way` in `light_table.wgsl`, a walk over the cells
the segment crosses, at most `MAX_STEPS`), so shadows have sharp edges along walls and pillars
inside the cells the game lights, where basic light steps from cell to cell; the same walk takes
the creatures' shadows, per pixel. A light set in a wall shines from its face (the walls the way
leaves first stop nothing), and light passes between two walls touching at a corner only. The way
is sharper than the game's line of sight, so a cell's centre may be in such a shadow though the
game lights it: there dynamic light is darker than basic light, never brighter. A glyph's ink and
its background take the same light: there are no per-pixel glyph normals (an earlier version
leaned each stroke toward the lights from the atlas's distance field; the owner dropped it,
2026-12-02). The two modes agree at every open cell's centre while every light is steady and
nothing shades it; a flicker's intensity is folded into the light per pixel here, and a gain
after shading in basic light. **Flat light** (`LightMode::Flat`, the lowest graphics quality;
`lighting.wgsl`'s `FLAT_LIGHT`): a pixel takes its own cell's light as it is, one read, nothing
between cells; the client then sends no flicker, clouds, ease, creature shadows, or lights of
its own, and no shape light, so what is drawn is the game's light per cell, steady. The
textures on the map material: `light` (`Rgba32Float`, the compose pass's target: rgb light,
1.0 = fully lit, and the intensity gain), `light_flags` (`Rgba8Uint`: the flags, the saturation,
the field light; the glow layer and the LOS mask read the flags too), `light_reach`
(`Rgba32Uint`), `light_mods` (`Rgba16Float`, one texel a light), and the table, a storage
buffer. The shader
interpolates light per pixel between cell centers, never across opaque, unseen, or remembered
cells (walls are lit flat by their wall-face light); then exposure (readability floor, soft
overbright knee plus a faint glow in the light's hue), desaturation, gain. Unlit cells (remembered
terrain, the UI console's 1×1 textures) are drawn as they are. Free glyphs are lit by the same
functions in `free_glyph.wgsl`'s vertex shader (`GLYPH_LIT`, `docs/dev/client.md` "The quad
layers"; #2544), so a creature's glyph is pushed the same while the torches flicker; the death
scene's sheet lights them on the CPU (`FreeGlyph::resolved`: `VisualLight::sample`, the
snapshot's steady light without what the GPU adds, and `shade` (`crates/ascmearc-shade`), which mirrors the
shader's shading — change both together). The title's wash and the death scene's light
(`VisualLight::show`) are the base light of a light with no table.
Constants copied between Rust and a `.wgsl` file (the grid animation kinds and table size, the
water's glint and flow, the light flags and floors, the glow's glints, `CRISP`, the
depth blur's `BLUR_MAX`) are
checked by a `shader_constants_match` test in each Rust module, which reads the shader with
`include_str!` (`render::shader_source`) and `render::shader_const` (#1561): a one-sided edit fails `cargo test`.

**Shape light** (#2293; `assets/data/shape_light.toml`, `content/shape_light.rs`): a lit
**object** lit from its sides, the half toward a brighter side a touch brighter, and a **wall**
lit toward open space, in both lighting modes and with reduced effects too (it is lighting, not
an effect). **Objects** take all four sides: the creatures and the player, a cell's top item,
a trap, a chest, and a terrain that is a feature (`ground` in its data: doors open, stairs,
altars, braziers, furniture); `draw_map` marks their cells (`Console::tilt`, sent as the fg
alpha `frontend::TILTED_ALPHA`, which the shader reads as `TILTED_ALPHA`). **Walls** (an
unmarked cell in sight whose terrain stops light: `lighting.wgsl::is_wall`, the light flags
`LIT`, `OPAQUE`, and `BLOCKS`; walls, closed doors, trees, mountains) are lit by the
open space beside them. **In basic light** each face takes its own neighbour's light
(`lighting.wgsl::wall_light`, the owner, 2026-12-02: "make walls read as 3D"): a face toward
a lit open neighbour (`is_open`: in sight, not opaque) takes that neighbour's light, colour and
all, as the neighbour has it at the shared edge right there (`grid_light_at`, read between the
cells along the edge, so a row's band runs on from tile to tile and into the floor beside it).
Into the wall it lights a `[face] band` of the cell fully, then falls off to none over `fall`
cells with an eased curve (`wall_face`: smoothstep, flat at both ends, so no kink or step shows;
band + fall at most 1, so a tile's face has ended where the next tile's begins). The body (where
no face reaches, and the faces toward walls, the unknown, and floor out of sight) takes no
light, so it is drawn at the readability floor (`TERRAIN_FLOOR`), about as dim as a remembered
wall (`ui::remembered`). A wall with no open side beside a diagonal open cell (a room's inner
corner) takes that cell's light at their shared corner, falling off along both axes, so the
bands of the two walls beside it meet without a step. Faces join softly: their weights as a
union, `1 − (1 − a)(1 − b)`, their light weighed by them. The glyph and its background both.
So a wall between a bright hall and
a dark corridor shows the hall's colour on the hall's side only, the corridor's dim light on the
other, and nothing of the hall through the wall; a straight wall by a room is lit on its one
face to the room, the same from tile to tile (no seams); an outer corner on its two open faces,
a free-standing pillar on all four. A wall torch set in its wall (the light flag `IN_WALL`:
`PerceptionView::wall_of`, the wall its background is from) is an object whose cell is lit by
its own light at full strength: its background takes `wall_light` as its wall's does and its
glyph keeps the flat light, so the cell reads as its wall with a bright flame, not as a brighter
box in the wall line (#2508). It reads only the neighbours' light and flags the console
already binds, and is on with the scene's tilt above 0. **In dynamic light** walls take the
tilt toward their open sides instead: a side whose neighbour is solid (`BLOCKS`, seen or
remembered) counts as the cell itself (`light_sides`'s `open_only`), because the point lights
are not in the grid's light of the floor beside a wall. The title's and the death scene's dark cells are opaque but block nothing
(`VisualLight::show`), so they take none. Other surfaces (floors, water, grass, roads: terrain
that lets light through, without `ground`) take none: each tile lit apart made a sawtooth, its
seams lit. Free-standing terrain glyphs (`ui/glyphs.rs`) tilt only when they are features.
The light around a glyph is its cell's **sides**
(`lighting.wgsl::light_sides`): for the left, right, upper, and lower neighbour, how much
brighter its light (luma) is than the cell's, never below 0 (a side not lit counts as the cell
itself), halved, over the cell's own over `lean` (the share at which a side lights its half
fully), at most 1; one set a cell, so a glyph is lit by one set whole, and none in even light.
The brightness leaves out the sun's light a shadow would take (the compose pass's `taken`,
`compose_sky`, bound at 21): it comes from the sky, never from the next cell, so a thing in a
shadow beside a sunlit cell is lit alike on both sides (#3633: a boulder at January noon dark on
one side, lit on the other). Test: `shape_tests::a_sunlit_cell_beside_an_object_in_shadow_lights_neither_half`.
`shape.wgsl::shape_gain` then scales the lit ink by `1 + tilt · (|across| · lit)`, at least 0,
where `across` is where the pixel lies in its cell (−1 to 1 from the middle to either edge) and
each half's `lit` is its own side less what the far side has more (`near − max(far − near,
0)`, across and down): by one light the near half is brighter and the far half darker; between
two alike, both outer halves brighter and the middle as it was. A whole-glyph tilt, because at
the font's sizes a stroke is a pixel or two wide, too thin to light by its own shape (a first
version beveled each stroke from the distance field; the owner, 2026-12-02, saw no difference
from it, and it cost the scenes full of dabs up to 0.5 ms a frame: it was removed). It applies
last, over the lit colour, its hue kept and its brightest channel held at 1 (`shape_lit`: shape
light alone blooms nothing); a glyph already past 1 (a glowing one) is left as it is. The
console reads the sides on an object's or a wall's ink only. Remembered (unlit) cells take
none. In dynamic light the sides are the grid's alone: the point lights are not in it (a wall's
own light has them, the floor beside it not), so by a point light dynamic light tilts little or
nothing. **The same on the free glyphs**: `shape_gain` is joined into
`free_glyph.wgsl` too, and a free glyph made with `FreeGlyph::shaped` carries its tilt and its
turn in its instance; the shader turns the pixel's place into the screen's directions. The
sides are the host's (#2554): the free-glyph vertex shader reads them from the map's light
textures at the centre of the glyph at rest (`lighting.wgsl::light_sides_at`: the cells'
`light_sides` weighed bilinearly between their centres, so at a cell's centre exactly what the
console gives that cell, and between cells a smooth passage), so a glyph's instance stays the
same while the light under it changes (the title's wash, a flicker under a creature), and the
client works out no sides.
The creatures and the player, the features among the terrain that outgrows its cell
(`ui/glyphs.rs`), the dying glyphs and their morphs (`ui/dying.rs`) take the `[tilt]` table's
`map`, so a creature's shading never switches as it moves; the title scene's painted glyphs
(`ui/title_scene.rs`, the light from its wash) its `title`; the death scene's dabs
(`ui/death_scene.rs`) its `death` (`MapPresentation::shape_light` picks the console's by who
draws on the map's layers; the death scene's paper map marks no cell). Particles, the UI,
missiles, and the spell effects' glyphs take none. With a scene's tilt 0, nothing of it is
computed: the console and the free glyphs draw exactly as without it. Tests:
`crates/ascmearc-render/src/shape_tests.rs` (the half toward the light, a surface untouched, a wall lit on its
faces to open space only, a wall showing each side its own light, two lights, even light, a free glyph lit as its cell, a free glyph between cells), `crates/ascmearc-render/src/lit_glyph_tests.rs` (a free glyph lit at its point, at home, darkened, glowing, banded, by dynamic light's sources), `ui/title_scene.rs` (the shaped dabs the same under another light).

**Painted highlights** (#3419; `shape.wgsl`'s `sheen_way`, `sheen_spots`, `sheen_spot`;
`ui/shine.rs`): a few small bright points on the ink of a lit shiny glyph where it catches the
light, placed the way a miniature painter places the highlights of non-metallic metal, sliding
round the glyph as the light moves. Drawn on the GPU: for the map's glyphs by a draw of their
own over the console's, a quad for each shiny cell (`console.wgsl`'s `sheen_vertex`), and by
the free glyphs for a shaped glyph in the light (the creatures, the features that outgrow their
cell); the CPU sends raw facts only.

- **The inputs** are the thing's `shine`, 0 (cloth, fur, earth, the default) to 1 (polished
  metal, gems), and its `facets`, how many separate surfaces of it catch the light (1, the
  default, smooth; a few for ice and knapped stone; many for scales, mail, and cut gems): two
  moddable numbers in data, on materials, terrain, and creatures. The map's are a list of its
  shiny cells (`Cells::shiny`: each its column, row, shine, and facets; a matte cell is not in
  it), made from what `draw_map` wrote for the visible cells (`Console::set_shine`): the top
  object's (its main part's material's), a known trap's none, else the terrain's; `clear_glyph`
  takes them away with the
  glyph. For a free glyph they are the third and fourth parts of its instance's `tilt`
  (`FreeGlyph::shiny`): a creature's own type's (an animated thing's material's; never what it
  wears), a feature's terrain's, a dying glyph's none. Whatever gives off light has none, by
  one rule (`shine::emitters`, `of_terrain`, `of_actor`): what stands on a seen point light's
  cell (a sconce, a lit lantern, a creature carrying a light) and a glowing terrain or creature.
- **The lights** (`sheen_way`, #3524) are the light table's (the snapshot's point lights,
  already on the GPU for the map's light) and the sun or the moon: of the lights that light the
  thing's cell (the cell's reach bits; a free light where its way past the walls is clear), the
  three strongest there by colour and falloff, and the sky where the cell is under the open sky
  out of the terrain's shadow (its way the sky shadows' step, backwards; how much the sky's
  light on the cell, the compose pass's `light_sky`, read at binding 20). Each paints its own
  spots, facing where it stands; never a sum of ways (two lights across a thing would cancel)
  and never the brightness around the cell (which flips beside a light and in a creature's
  shadow: the first shader version's fault). Their flicker is left out, so two lights alike do
  not trade places from frame to frame. How much each gives (its share of full light, full from
  `full`) scales its spots, so they fade out toward a light's reach. A level's even light comes
  from no point, so it paints none.
- **The places** (`sheen_spots`). Each of 4 × 8 places in the cell with ink near it (the atlas's
  distance field) is moved onto the ink's edge and scores by how squarely the edge faces the
  light, by what the edge is there (the edge's own line, a little way along it each way, leaves
  the ink alike both ways on a bend, more or one way only at an end or a corner, and not at all
  on a straight run, which counts for a tenth), and by a broad lobe toward the light's side of
  the cell (the cell read as a rounded boss, Blinn-Phong). A thing takes as many spots as it has
  facets (at most 6), the best place first, each next one the best left a set distance from
  those taken, each light taking as many (at most 8 in all, so the chain devil's 8 count).
  **Smooth** (1): one spot a light; on a bend it is a gleam, long along the edge and
  clipped to the ink, so it follows the curve (the gold `$`); at an end or a corner a small
  round point (a `Z`'s); never a smear along a straight stroke. **Faceted**: each place faces
  its own way (the boss's turned by the place's hash) and the edge counts for less, so the
  spots scatter over the lit side, smaller the more facets there are, and which places catch
  changes as the light moves; never a sparkle in time.
- **How shine paints**: a spot is always small (radius 0.13 to 0.1 cell widths, less for a
  faceted thing); a shinier thing's are brighter by the shine's square (0.15 to 3 times the
  light; the ink kept within 1 but for `rise` past its own brightness, so pale steel and ice
  still gleam while a floor of shiny ice blooms little), so a middling shine is dimmer, not broader (after Phong 1975 and
  Blinn 1977: a sharper lobe is narrower and brighter; Walter et al. 2007). Each spot after the
  brightest is three quarters as bright and a little smaller. A spot is added to the ink
  (white, a little of the ink's hue), times the cell's light, so it flickers with the torches
  and is gone in the dark.
- **Stars**: above shine 0.8 a map object's spots each take a small four-pointed star, thin
  arms along the cell's axes over the background too, faint on polished steel and full from
  0.95 (gold, silver, cut gems); each later spot's is shorter, so a cut gem shows several of
  different sizes, the brightest facet's the largest. On objects only (marked for shape
  light), never terrain or creatures.
- **Where it runs**: the spots are found once a glyph, in a vertex stage, never per pixel. The
  map's highlights are a draw of their own right over the console's: an instance for each
  shiny cell, whose vertex stage finds the cell's spots and gives the quad no area when the
  cell is out of sight, unlit, or caught by no light; its fragment stage only adds the
  spots up over the glyph's ink (and the stars over the background), drawn over what the
  console drew, all of it where a spot is bright and none where there is none (the spots go to
  the fragment stage as half floats, a word each). So the console's
  own shader has nothing of highlights in it and a matte cell costs nothing: a first version
  inside the console's fragment shader slowed every pixel of the map, shiny or not (measured,
  `docs/dev/optimizations.md`). None in flat light (the lowest quality) nor on flowing water; a
  waving glyph's move with it, a cycling glyph's are its frame's, and a glyph blurred by depth
  takes them on its blurred ink; where the map burns
  (`burn.wgsl`) they fade with its ink and are gone where it has burnt away. A free glyph finds its
  spots in its own vertex shader (the light's way turned into the glyph's own frame, so a
  turned glyph is lit from the right side); none on a morph. The numbers are data:
  `[highlights]` in `assets/data/shape_light.toml` (`content/shape_light.rs`'s `Highlights`),
  sent in the light table's head (`LightParams::sheen`, `SheenLook` in `light_table.wgsl`).
- **Switches**: an effect, with `glow` above the lowest graphics quality (`light_fx` in
  `MapPresentation::present`, as the air's glow), so off with reduced effects: without it every
  shine is 0. Perception only: the snapshot's cells, items, creatures, and light sources.
- **Tests**: `crates/ascmearc-render/src/shape_tests.rs` (in even light a shiny bar gains on the side toward a
  light on its left, and on the other toward one on its right; a faceted bar takes more points
  than a smooth one; a turned free glyph is lit on the side toward the light; a burnt-away
  cell takes none), `ui/shine.rs`
  (a light's own cell is matte).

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
  ceiling, `[limits.detect]` too (the first launch's pick of the graphics quality, `docs/dev/settings.md`);
  kinds are checked against the file, never against a number in the code, and content
  with a kind must have it). Nothing is clamped at draw time: a value out of its range is a load
  error naming the file. The kind `missile_puff` is one the game places itself
  (`content/required.rs`).
  **The engine draws them** (`docs/dev/client.md` "The frame", "The engine's renderer"): every
  particle is computed on the GPU from a kind's row, an emitter's row, and the frame's visual
  time, a pure function with a 32-bit hash for its randomness (continuous kinds: one particle
  per `1/rate` slot; bursts: `count` particles per event), so the same picture at any frame rate
  and with time frozen. The client evaluates none; it sends rows, and only when they change:
  - **The kinds table** (`render/particles.rs::kind_rows`): every kind as a `KindRow`, its
    colours through the palette and its glyphs as atlas slots; sent when the content, the
    palette, or the atlas changed (`MapPresentation::pack_particles`).
  - **The emitters** (`render/particles.rs`: `Placer` makes a placement's `EmitterRow`, `Row`
    says the rest, `Emitters` is the frame's list). Each step of the presentation places its
    own from perception: `ui/effects.rs::emit` the `ambient` ones on visible cells, objects in
    sight on top of their piles, and seen creatures (a sliding creature's row carries its one
    move, `Motion::slide`, and the engine eases the particles along it; a lunge is not carried),
    the `obstacle` ones (foam) on visible running water whose flow runs into a known cell that
    is not running water, turned downstream (`Row::turned`), and a burst for each perceived
    event (`Bursts`: `step`, `toggle`, `break`, `attack`; kept until its kind's whole `then`
    chain has lived out, `particles::lasts`); `ui/missiles.rs` a burning missile's `flight`
    trail (`Row::trail`, eased as the missile is) and the puff where a missile ends;
    `ui/spells.rs::emitters` a projectile's trail and an `impact` or `linger` burst for each
    cell, at the moment the effect reaches it, undimmed by the spell's own darkening;
    `ui/gathering.rs` the `cast` placements (gathering mana, `data/particles/mana.toml`,
    `docs/design/fx-eye-candy.md` 4.15: five half-opacity specks drawn into a caster the player
    sees over a quarter second), a burst as the cast's effect begins, tinted by the spell's school
    (`data/spell_glow.toml`), for each perceived `Event::Spell` whose `cast` the core filled (a
    spell cast with the caster's own mana, the player's or a creature's, seen cast: below);
    `ui/rain.rs` the weather's fields; `ui/creature_particles.rs` the `creatures` placements
    (a `[[placement]]` of its own: on every creature in sight whose type has its `tag`, breath in
    the cold, `data/particles/breath.toml`, on the `breathing` tag), while its `when` holds
    (`ui/particle_when.rs`: the sun, the weather, the air's temperature where the player stands,
    the level's kind, and `within` cells of the player, all from the snapshot). A source whose
    conditions start to hold on the same level starts now, one with no answer from the turn
    before warm; one whose conditions stop holding stops emitting and its row is kept until its
    particles have lived out (the design's §9.4). A continuous emitter starts warm (its span begins at
    negative infinity: the sconce round the corner is already burning). A placement's `tint`
    goes through the palette by itself and multiplies the kind's colours in the engine.
    `compose` sends the list when it differs from the last one placed, sorted by layer, then
    kind: on an idle frame only the shader's parameters cross.
  - **The cell mask** (`ui/particle_mask.rs`): 16 bits a cell over the map grid and the limits
    file's `margin` round it, from a closure that says what is known of a cell (so a scene that
    is no run can feed it): `seen`, `sky` (the rain rule), `ground`, `still_water`, `roofed`,
    the content's `[[mask]]`s by terrain, and `marked` on the cells out of sight a running
    spell effect or a burning missile was seen over (their particles show there). A kind shows
    only `over` cells with its masks, so nothing shows where the player does not see.
  - **Off the walls** (#3522; per pixel in the shader, `particles.wgsl`'s `off_walls`): a
    particle is not drawn over a solid cell. On one, a pixel keeps `1 − smoothstep(0.5, 0.75,
    share)` of it, `share` the solid field's red ("Shadowed corners"), so it fades out within
    about a fifth of a cell of the face; on an open cell all of it. It rides on the solid cells,
    so it is on where they are sent (corner shadows or the fog on, never on the overworld); with
    them off the client sends a mask solid nowhere (`render/mod.rs`), so no wall of before cuts
    a particle. Test: `particle_tests.rs`'s `a_particle_is_not_drawn_over_a_wall` (GPU).
  - **The budget** (`render/particle_budget.rs`, the design's §4.4): the limits file's frame
    numbers scaled by the player's graphics quality (`settings.graphics_quality`;
    `docs/dev/settings.md` "The graphics quality") and `then` chains cut at its depth, a row's
    instances and fill estimated when the list is made (a kind's share and a `where`'s cells
    once a list, `Costs`, however many rows share them: the title's ash is a thousand field
    rows); over it, the ambient terrain emitters
    give way, the farthest from the player first, and a field that alone does not fit is not
    drawn (logged once).
  - **The content's own fields** (`ui/fields.rs`, the `particles` switch): each `[[placement]]`
    with `on = "field"` whose `when` holds (its `level`, `sun`, `weather`, and `temperature`
    read from the perception snapshot; its `light` tested by the engine cell by cell against
    the cell's field light; `within` not read: a field's sources are every cell) is one field row over what is in sight, as a
    weather's: the ash falling on the overworld (`data/particles/ash.toml`, `ash_fall` on `sky`
    cells, by day and night in any weather), the drips (`data/particles/drips.toml`, `drip`
    on `still_water` cells of a dungeon level: a drop falls half a cell, and its `then`,
    `drip_ring`, spreads where it lands; the one built-in chain), fireflies on outdoor levels
    (`data/particles/fireflies.toml`, `firefly` on `sky` cells of the content's `meadow` mask,
    grass and bushes, on a clear night at 10 °C or more, and only over cells with some light:
    they glow, so they bloom, but light nothing), and motes in the light
    (`data/particles/motes.toml`, `docs/design/fx-eye-candy.md` 4.11: faint specks of dust
    drifting for three or four seconds over `roofed` `ground` cells whose field light is at least
    1.1, and on a dungeon's `ground` only at 2.1, the pool about a brazier, above a carried
    light's). The field light (`render/lighting.rs`, the light flag texture's two last bytes) is
    the brightest channel of the snapshot's steady light, the same in basic and dynamic light: no
    spell flash, spell light, burning missile, flicker, cloud or creature shadow,
    spell darkening, or eyes' adjustment, and taken before rising light eases. So a field's
    specks never pop in or out with a flash or a flicker; they change only when the turn's light
    does.
  Lighting is the engine's: a lit particle is shaded once at its middle with the map's own
  functions and kept within display white, a glowing one is a light itself. Not drawn yet, though
  loaded and checked: the `when` of a placement written on a host and `when.light` on a
  `creatures` or `cast` placement (the design's §10, PR 9, each with its effect).
  The free-glyph layer's sky mask (`FreeGlyphs::sky`), which the rain no longer uses, clips the
  title scene's clouds ("The land hides the clouds pixel by pixel", above).
- **Glow and heat haze** run in `console.wgsl` from two spare bytes of the per-cell animation
  texture (`CellFx`, written by `ui/effects.rs::draw_cell_fx`): haze moves where glyph coverage is
  sampled (backgrounds and light stay put); after lighting, colors are clamped to 1 (overbright
  light alone never blooms) and glowing glyphs are multiplied past 1. Free glyphs do the same
  through their HDR vertex color (`post::in_range`, `post::emissive`). Neither glow nor haze,
  nor bloom's halos or the glow layer's, shows over a cell out of sight: the LOS mask
  (`docs/dev/client.md` "The LOS mask"), which also lets them over the cells a running spell
  effect or a burning missile was seen over in the dark (`lighting::MARKED`, from the
  particles' marks).
- **Air that glows** (#3420; a fog, per pixel on the GPU; `ui/air_glow.rs` the density, numbers
  in `data/air_glow.toml`, `content/air_glow.rs`; the `glow` switch, and not at the lowest graphics
  quality, nor on the overworld, where a cell is a journey): where the air holds smoke, gas, or
  falling snow (only what is airborne: a dusty floor's dust lies on the floor, #3562), it dims
  what lies in it and glows with the point lights' light that reaches it.
  - **The input** (`air_glow::of_view`, made when the map is drawn, from perception only): a
    byte a cell over the solid mask's cells (the grid and `SOLID_MARGIN`), sent with the solid
    cells (`Solid::air`, `MapGrid::air`; empty, and the fog off, while the air is clear
    everywhere). Each cell in sight gets the densest of its zone's air (`[zone]`: smoke, fouled,
    fire), the falling snow's under the open sky (`[snow]` by weather, while
    `PerceptionView::snows`; the rain rule's `sky` bit, `particle_mask::masks`), and the air of a
    terrain on it or within its `reach` (`[[terrain]]`: a fire's smoke over burning terrain, a
    brazier's; a burning cell's terrain by the fire's clock, as the map
    draws it), thinning evenly with the distance to none one cell past the reach; that air goes
    only through the cells in sight that are not solid (walkable or see-through), by its shortest
    way (a step 1 straight, √2 diagonal, never between two solid cells that meet at a corner), so
    a wall stops it and holds none (#3480); 0 on cells out of sight.
  - **Soft across cells** (the solid field's green, `solid.wgsl`): the cells' air under a
    Gaussian of `AIR_SPREAD` (0.6) cell widths, over the open cells only and divided by their
    weight, so a cloud's edge fades over about a cell, the air keeps its density up to a wall's
    face, and a cell two away counts only when the cell between is open, nor across a corner where
    two walls meet: none passes a wall. The Gaussian is centred up to `AIR_WAVER` (0.3) cell
    widths off the point by a value noise over the level (`air_shift`; the field's
    `level_origin` in `bytes::solid`, so it stays with the level as the camera scrolls), so an edge
    wavers and never shows its cells' outline (#3562) while the air inside keeps its density.
    At 0.45 without the noise, a patch of air kept its cells' outline: its edge rose within
    about 13 px at 11 px cells, half a cell's height.
  - **The fog** (`console.wgsl`'s `air_at`, `through_air`): on a lit open pixel in air of density
    `d`, the colour (the ground and the glyph alike, after the light) becomes `colour ·
    e^(−dim·d) + color · p / (1 + max p) · glow · d`, `p` the point lights' light reaching the
    pixel (`lighting.wgsl`'s `sources_at`, in basic light too: their colour, flicker, falloff,
    fade, and 2D shadows; a spell's flash lights the air while it fades), each light's kept
    `e^(−dim·d·r)` at `r` cells from it, so the glow fades with the distance from the light as
    through a fog's depth rather than lighting a zone evenly (#3562), eased toward its most
    by its brightest channel so the air on a fire's own cell glows without burning white. The
    sun, the moons, and the ambient light no air, so a lit day stays clear (only dimmed in
    falling snow). A solid cell and a cell out of sight take none. The free glyphs (creatures,
    objects, flagged `GLYPH_LIT`) take the same, read once at the glyph's point in the vertex
    shader (`free_glyph.wgsl`'s `glyph_air`), the whole glyph at once.
  - **Perception**: smoke hides the cells inside it (`docs/dev/spells.md` "Zones"), so a cloud
    fogs only the cells the player sees: in it, the ones beside them; from outside, the cloud's
    cells keep the zone's tint alone. Purely visual: core sight and smoke's sight-blocking are
    the rules'.
  - **Switches and tiers**: Max and Medium the same; Low none (flat light); reduced effects
    none. The look's numbers (`dim`, `glow`, `color`) reach the shaders as
    `ConsoleParams::air_dim`, `air_glow`, and `air_color`, and the same in `FreeGlyphParams`.
  - **Tests**: `ui/air_glow.rs` (the density), `ui::tests::the_fog_sends_the_air_on_the_cells_in_sight`,
    `content/air_glow.rs` (the file's checks), `crates/ascmearc-render/src/solid_tests.rs`
    (`the_air_is_soft_across_cells_keeps_to_a_walls_face_and_stops_there`,
    `the_air_never_slips_between_two_walls_that_meet_at_a_corner`; GPU),
    `crates/ascmearc-render/src/lit_glyph_tests.rs` (`air_dims_the_ground_and_a_lit_glyph_and_the_grids_light_lights_none_of_it`,
    `the_airs_glow_fades_with_the_distance_from_the_light`; GPU).
  - A light shaft (#3421) would be the same density with its own light: the air on the cells a
    beam crosses, times that beam's light.
- **Rooms you can feel** (`ui/room_fx.rs`, after `draw_cell_fx`): over the visible cells of a
  special room the player knows (`PerceptionView::room`), an effect's `haze` (percent of the full
  haze: a hot room's) goes into the cells' haze byte, under the `distortion` switch, and its
  `glint` (a cold hall's frost) gives one bare floor cell in `anim::ROOM_GLINT_ONE_IN`, picked by
  the level position, a table entry of its own (`AnimTable::room`: kind 0, still, with the
  water's glint at that strength; none without glyph animation). A glint is the light on the
  cell times its strength, so a cell in the dark never glints.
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
- **Post** (`render/post.rs`; the host's half is the engine's `crates/ascmearc-render/src/bloom.rs` and
  `tint.wgsl`): with `glow` on the scene is drawn into an HDR texture and bloomed (what is over
  display white, threshold 1, as two faint halos added back; no tonemapping), so only glowing
  glyphs bloom; with `glow` off the scene goes straight to the output,
  pixel-identical to no effects (`docs/dev/client.md` "The engine's renderer"). `ScreenTints` draws a fading color over the map viewport:
  the level-change fade, and `flash()` for hit-style events; the running ones are merged into
  one flat tint. Over a run, `ui/vignette.rs` sends two kinds of shaped black tint after it
  (`docs/design/fx-eye-candy.md` 4.19): the **vignette**, the view's corners 7 percent darker,
  clear inside half the ellipse through them; and a **hard blow's shadow** (a critical, or a hit
  on a turn that took 15 percent of the player's hit points), centred past the view's edge on
  the blow's side, 22 percent at its darkest, landing with the blow (`ui/blows.rs`) and fading
  over 0.15 s. Both only darken, and both are behind `screen_fades`. The engine takes several tints a frame, each flat or shaped (`Post::tints`,
  `docs/dev/client.md` "The frame"), and frosted glass over rectangles (`Post::frosts`: what is
  under the UI console shown blurred, with a tint over the blur, the UI crisp over it;
  `docs/dev/client.md` "The engine's renderer"), which the title's menu uses ("The title
  scene"). It also takes a warp (`Post::warp`, `docs/dev/client.md` "The frame"): the picture
  under the UI read displaced inside a clip, by a sway of the whole clip (as one, or as a
  travelling wave) and up to four rings pushing along their radius, in a screen pass that runs
  with `glow` on or off while a warp is set. The client writes it over the map viewport,
  over a run only, when something moves (`MapPresentation::pack_warp`; else `None`, and no
  pass): the world's sway and the blasts' pressure rings, below.
- **The world sways** (`ui/sway.rs`, `docs/design/fx-eye-candy.md` 4.20; numbers in
  `data/sway.toml`, `content::ViewSway`): while the player has one of the `[reel]` statuses
  (`own_effects`) the whole view moves as one around a slow ellipse (`Sway` with no
  wavelength); while the cell under them, as they see it, is `swim` terrain (deep water) a
  travelling wave moves rows and columns apart (`[water]`'s wavelength). A pixel or two. Each
  state eases in and out (a smoothstep over its `ease`, from wherever it was, `Fade`); under
  water wins over the reel, which counts only as far as the water is not in, and the stronger
  shows weakened by the other, so one passes into the other through stillness. Read from the
  perception snapshot when the run changes; visual time for the rest (frozen: a state the last
  turn began starts at 0). It moves the whole view, so it can cause motion sickness: behind
  `distortion` **and** `view_motion` (off with Reduce motion sickness, `docs/dev/settings.md`).
- **Shock ripple** (`Spells::rings`, `docs/design/fx-eye-candy.md` 4.17): a burst effect with a
  `ripple` (`data/effects.toml`: fireball, shatter) sends a ring (`Ring`) out from its center at
  its impact, to `reach` cells past its edge over `seconds`, its push `pixels` as it sets out
  and fading linearly to none; a cell's mean size is the unit, so the ring is round on screen.
  Only perceived casts that play animated (`motion`); behind `distortion`. A local effect, not
  in `view_motion`.
- **Rain** (`ui/rain.rs`, the `weather` switch): the weather's placements (`[[rain.particles]]`
  in `data/weather.toml`, each `on = "field"` with the masks of the cells it spawns on in
  `where`: drops on `sky`, splashes on `sky` and `ground`, rings on `sky` and `still_water`; the
  kinds are in `data/particles/weather.toml`) are one emitter row each, a **field** over what is in sight of the
  map grid and the mask's margin round it (`Row::field`, `particle_mask::Mask::sight`: the engine walks every cell of a field each frame, so it is no larger than what can spawn): the engine spawns the kind on every
  cell of the rectangle that has the placement's mask bits, keyed by the cell's level position
  (the rain stays put while the camera scrolls). The `sky` bit is the rain rule
  (`ui/particle_mask.rs::masks`): in sight, not roofed, and not a building's wall or door (a
  solid opaque cell or a door beside a roofed cell the player has seen; freestanding walls and
  trees still get drops). A drop's kind shows only `over = ["sky"]` and has `clip`: the
  particle shader drops one whose middle is not over such a cell and cuts the rest pixel by
  pixel at the cell's edge, so a streak falling across a cell boundary never shows over a roof
  or a wall (#1691). Drops are `│` sheared along their velocity (a kind with `lean = "shear"`)
  and faint (the kind's `opacity`). There is no cap of the rain's own: the density is the
  data's, the limits the budget's.
- **Spell effects**: `Event::Spell { effect, origin, shape:
  SpellShape::{Burst { center, radius }, Bolt { path }}, cells, cast }` in `ascmearc-core/src/action.rs`
  (traps emit it; `perceive_events` cuts it with `world/magic/spell.rs::perceive_spell` to the cells the
  player sees or has in line of sight). `cast` (`SpellCast { by, school }`) is set by
  `spell.rs::mark_cast` on the first effect from the caster's cell of a cast with the caster's
  own mana (`cast.rs::cast_spell`, `creature_cast.rs::creature_casts`), and kept only when the
  caster is the player or one the player sees there; everything else is `None`. Data: `data/effects.toml` (`content/effect.rs`,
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
  the cells seen, which spell light passes even when unknown), draws its glyphs last
  (on top, unlit, undimmed), and places its particles' emitters (`emitters`: the layer under those glyphs, undimmed, `EMITTER_UNDIMMED`). **Embers** (`ui/embers.rs`, design `fx-eye-candy` 4.7):
  an effect with an `afterglow` (Fireball's, Blaze's, Fire breath's, the Phoenix's) leaves, from
  the start of its linger, the bare ground it was seen burning glowing: each such cell's ground
  glyph drawn again in the afterglow's colour, unlit and a little emissive, under the effect's own
  glyphs, covering it by `embers::heat` (1 at the linger's start, a smooth step down to 0 over `seconds`,
  each cell up to 40 % sooner by a hash of the cell); and with its `light`, a spell light of that
  colour at the average heat (`embers::light_share`, `ember_lights`: a burst's radius from its
  center, a bolt's every other seen cell). Only visible, bare (no creature, object, trap, or
  chest), stain-holding, unanimated ground glows, and the light lands only on visible cells, so a
  dark cell never looks lit. Behind `glow`; with `motion` off the effect is a still flash and leaves
  none. **Standing flames**: a terrain with `flames` (a burning web) is drawn
  each frame by `ui/flames.rs` as a burst's cell of that effect (`spells::burst_cell`) on every
  visible cell of it, its heat flickering with visual time (still with `motion` off), just
  before the spells. **Darkening** happens where the light is made: the compose pass scales
  everything but the bright lights by `LightParams::keep` (`SpellLights::keep()`: `(1 − dim)^2.2`, so `darken.amount` is how
  much darker it looks), free glyphs scale their floor and burning missiles their color by
  `Moment::keep()` (`FreeGlyphParams::keep`, in `free_glyph.wgsl`), the particle shader does the same from `ParticleParams::dim`, and the map shader
  gets `ConsoleParams::dim` for its floor and unlit (remembered) cells. **Shake**:
  `Spells::shake` (whole physical pixels) is added to the camera in `draw_map_layer` before
  `camera_split`, so the grid, free glyphs, and light move together and the viewport edges never
  gap. `motion` off: a still flash (`Timeline::still`); `screen_fades` off: no darkening;
  `screen_shake` or `view_motion` off (Reduce motion sickness): no shake. **Flash fade** (#2281): a spell's flash (`SeenLight::is_flash`,
the rules' light until the player's next action, docs/dev/spells.md "Flash") is drawn by its
visual fade: `Spells` keeps a `FlashTiming` per outcome (on as the first effect of the turn
strikes, as `darken` does: a bolt from its start, a burst at its impact; full until the last is
done striking, `linger_start`; an outcome whose flash has no effect on screen, its spell unseen,
strikes at once, and one a no-time action kept goes on fading as it was, by the snapshot's flash
keys), and `SpellLights::flash` gives each flash preset's share,
`render/spells.rs::flash_share(t, hold, fade)` with the preset's `fade` (`data/lights.toml`;
quadratic ease-out, 0 = no fade). `VisualLight` draws a flash source's contributions times its
share, measures them so for darkvision (a faded flash looks as the cell did before it), and adds
them with the spell light, out of the darkening. It never changes which cells are lit: a cell
the snapshot shows stays at its floor at worst, a dark one stays dark. Light does not bounce
(#3373), so no glow of a flash lingers in the base light until the player acts. `motion` off: no fade, the rules' light steady. **Afterimage** (`ui/afterimage.rs`, design
`fx-eye-candy` 4.10): a jagged bolt with an `afterimage` (Lightning bolt's, Spark's) leaves, from
its end, the strokes of its last shape (`spells::trace`: its last flicker slot, no forks, on the
cells seen) drawn still in the afterimage's dark colour at its `opacity`, fading out over its
`seconds` (`afterimage::fade`, a smooth step); it only darkens. Behind `screen_fades`; with
`motion` off the bolt is a still flash and leaves none. Tune with `--content-dir` and captures across freeze times (e.g.
  `effect:fireball@30,14` and `effect:lightning_bolt@21,17>58,17` in the arena, 0.03 to 0.6 s; a ray, `effect:frost_ray@21,17>35,11`; a trailing bolt, `effect:magic_missile@21,17>32,15`, 0.08 to 0.4 s).

`ui/` decides what is drawn from the perception snapshot: `ui/mod.rs` (UI console, map grid in
base colors, the status bar: `status_segments`, a HUD of the character's status from the `PerceptionView` alone, segments two spaces apart, the conditions from `conditions` (which the character screen lists in full), its developer segments only with the dev keys, #1666; the date, moon, weather, and temperature are the pause menu's, `ui/almanac.rs`), `ui/spell_glow.rs` (the spell glow), `ui/glyphs.rs` (free glyphs), `ui/motion.rs`
(slides from `Outcome.events`, one per creature along all the steps it took that turn; lunges;
flinches, `ui/flinch.rs`; camera easing; new input completes running motion), `ui/effects.rs` (the particles' emitters, bursts, glow and haze,
fades), `ui/dying.rs` (a seen death's glyph morphing into its corpse), `ui/blows.rs` (when a turn's blow lands on
screen: a melee blow at its lunge's contact, `motion::LUNGE_CONTACT`; a shot or a throw when its
missile reaches the target, `missiles::reaches`; anything else at once; what an effect answering
a blow starts from), `ui/rain.rs` (the weather's particle fields), `ui/particle_mask.rs` (the particles' cell mask), `ui/spells.rs` (spell effects), `ui/settle.rs` (text that settles: the last step of the UI's draw, every frame; a new message line, or the status bar's hit points or mana when they change, start 15 percent brighter and settle to their colour over 0.3 s; `motion`), `ui/sounds.rs` (heard-sound markers), `ui/look.rs` (look mode), `ui/dev.rs` (dev overlays: reveal map, the one reader of
ground truth, and light values).
Animation curves live in `render/anim.rs` (water: `render/water.rs`, test-only mirrors of the
shader) and are mirrored in `console.wgsl` and, for the curves the console and the free glyphs
share (`wave_offset`, `pulse_scale`), the engine's `anim.wgsl` — change both together
(`anim.rs`'s `shader_constants_match` and `the_shaders_curves_are_these`). Everything animated is a function of `VisualTime`. Effects are deliberately subtle (the
bar: sparse, short-lived particles, gentle bloom, barely perceptible distortion, short fades;
the one exception is spell effects, dramatic but short); judge
changes by capturing several `--freeze-time` values, at `--scale 1` and `--window 2560x1440
--scale 2`.
