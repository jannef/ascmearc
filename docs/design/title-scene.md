# The title scene: the Ascmearc by night, behind the main menu

Design note with a working prototype in the same PR (the owner asked for both at once). What is
built is described in `docs/dev/rendering.md` "The title scene"; this file records what was
considered and why.

**The owner's request** (2026-12-01): *"could we perhaps have colored cells, ascii graphics and
particle effects in main menu behind the 'menu window' layer. ... goal would be to use the best
tools we have available in the engine, but keep it on brand with what we are doing."* With three
pictures for mood only: a mountain under layered clouds, a glowing mosaic of cells behind a
title, a volcano with an ash plume and a hazy sun.

"On brand" is read strictly: glyphs and cells are the medium (no pixel art, no painted look, no
big-letter logo), the palette and the light are the game's own, the place is one of the world's
own, and what moves moves as little as the game's effects do. The test: it must look like one of
the game's own screens with the menu open over it.

## 1. Three concepts

**A. Fyrbeorg smokes: the march by night, as the overworld map.** The campaign's first line is
"The pass opens on the Ascmearc. Far to the east, Fyrbeorg smokes", and its description "where
the ash falls and no road leads home". The scene is that sentence, drawn as the game draws its
overworld: the western wall, Grægweall, down the left edge with the road from Beorggeat coming
out of it; Cēaptūn at the crossroads, a town's one warm light; woods, plains, and the two rivers
under a cold moon; and on the right Fyrbeorg, the fire mountain, on its ash downs, glowing, its
smoke drawn off west on the wind, its light on the land about it. Ash falls on all of it. Cloud
shadows cross the land slowly.

**B. Beorggeat, snowed shut: a camp in the pass.** A local-scale scene: crags and pines, snow
coming down, a fire with its real flicker and embers, a traveller's `@` beside it. Intimate, and
the fire's light is the game's best single effect. But a camp is a small thing: at any window
larger than a laptop's it is a dot in a field of crags, the fire must stand off-centre (the menu
covers the middle), and nothing in it says *this* world rather than any roguelike's.

**C. Under Līctūn: a crypt hall.** Dungeon scale: bone walls, sarcophagi, candles, a violet rune.
The dungeon is where most of the game is played, so it is the most familiar screen; but a room
has walls, and a room that fills any window is a different room at every size, and it is the
least particular to this campaign.

**A is chosen.** It is the only one that is a picture of *the Ascmearc*: its landmark, its
tagline, its map. It uses every tool asked for (coloured cells, glyphs, particles, light, glow)
without inventing a look: every glyph and colour in it is a terrain of `data/terrain/` drawn the
way the overworld draws it. It has a natural composition for a window with a menu in its middle:
a wall at one edge, a fire at the other, a road between them. And it fills any window honestly,
because a map has no edges: a larger window shows more land.

## 2. How it is built

The scene is drawn on the **map's own layers**, which stand empty while there is no run, by the
same shaders with nothing new in the engine. The menu's window is the UI console over it, as the
pause menu is over a run.

| Layer | What the scene puts there |
|---|---|
| Map grid cells | the land: each cell a terrain's glyph, foreground, and background, with the terrain's own in-cell animation (lakes wave, rivers flow), glow byte (Fyrbeorg's `▲` and the lava bloom), and haze (over the lava) |
| Cell backgrounds | each light's **wash**: its colour laid on the backgrounds of the cells about it, less farther out. The land's own backgrounds are nearly black and would show no light; this is the glow in the smoke and the air, and what makes the right of the picture warm |
| Visual light | per cell, interpolated by the shader: the night's own (cold, dim, the land's colours mostly greyed, as darkvision greys them), less the drifting **cloud shadows**, plus the lights (Fyrbeorg's, wide and narrow; Cēaptūn's), which show colours whole and swell slowly; all of it dimmer behind the menu's window |
| Free glyphs | the particles, lit by that light as a run's are |
| Bloom | what glows: the fire mountain, the lava, the sparks |

**Particles are kinds in data** (`data/particles/title.toml`), placed by the scene's file, and
drawn today by the CPU path as every other kind is; when the engine's particle pipeline draws
kinds (#2268), these move with the rest:

- `title_ash`: the ash. A field of every cell, about one fleck to eight cells, sinking on the
  wind for five to eight seconds, lit by the ground it passes over: grey under the moon, orange
  near the fire. Within the limits' `field_slots` and `margin`.
- `title_plume`: Fyrbeorg's smoke, five emitters at the crater, a long trail west that widens
  and fades. `lit = false`: its own colours, red from the fire below and then grey (the night
  would hide it).
- `title_sparks`: a few glowing sparks at the crater.
- and whatever the scene's terrains emit themselves: `volcano_smoke` on each `volcano` cell,
  `lava_sparks` on the lava.

**Not used, on purpose.** The glow layer's halos (they mark a buffed creature or an altar: a
sign with a meaning in play). Eye adaptation (it answers a flash; nothing here flashes). The
tint overlay (one flat colour over the view; the wash does its work cell by cell). Free glyphs
that turn or grow (nothing on a map does).

## 3. The art is data

`assets/data/title.toml` is the scene; a mod may replace it, and without it the menu stands on
black as before. Its header documents every field. In short:

- **the ground**: noise in two numbers a cell (how high, how wooded), sorted into terrain by
  `[[ground]]` rules; `[[rise]]`s lift or sink it about a place (the western wall, the ash
  downs, the sea);
- **courses**: a `[[course]]` is a river or a road, a line through places, turned a little by
  the land's folds;
- **features**: a `[[feature]]` is a small hand-drawn map with a legend, as a vault is: Fyrbeorg
  with its lava, the town;
- **lights**, the night (`ambient`, `saturation`), `[clouds]`, and `[calm]` (the dimming behind
  the menu);
- **particles**: a `[[field]]` of a kind on cells, an `[[emitter]]` of a kind at a place.

Code holds only the machinery: the noise, the falloff, and writing the layers.

## 4. Behind the menu's window

- The window is opaque (`PANEL_BG` with its frame), so no text ever lies on the scene.
- `[calm]` keeps 55 % of the light at the window's middle, easing to all of it 36 columns and 14
  rows out: the land right about the window is the darkest on screen, so the frame stands
  clear.
- The scene is a night: the land's glyphs are drawn at about a fifth to a third of their
  colours, greyed. The only bright things are small and far from the middle.
- The legal notice on the bottom row had no background; it now stands on a plate of the panel's
  colour, one cell wider than the text either side.
- The composition keeps the middle empty: the fire at 86 % across and 28 % down, the town at
  15 % and 74 %.

The scene shows whenever there is no run, so it stays behind the screens opened from the main
menu too (Settings, Controls, Characters, New run), all of which are opaque panels.

## 5. Reduced effects: a still scene

Each switch stills its own part, and reduced effects turns them all off:

| Switch | Off |
|---|---|
| `glyph_animation` | the water stands still |
| `motion` | the clouds stand where they were at time 0 |
| `flicker` | the lights do not swell |
| `particles` | no ash, no smoke, no sparks |
| `glow`, `distortion` | no bloom, no haze |

What is left is a still, lit map: the same land, the same warm side and cold side. Nothing in
the scene is information, so nothing needs to survive the switches.

Everything that moves is a function of visual time alone, so `--freeze-time` draws the same
picture every run (the `main-menu` golden is one frame at 1 s).

## 6. Window sizes

The window is never stretched and never letterboxed:

- **Places are shares of the window** (the fire at `[0.86, 0.28]`), so the composition keeps its
  shape at any size and aspect.
- **Sizes are cells**: a rise's reach, a course's width, the noise's grain, a feature's rows. A
  larger window shows *more land*, with the same wall, the same mountain, the same folds; a
  light's reach alone is a share of the width (with a least), so the glow still fills its side.
- The grid is the UI console's cells and one more on every side, under a clip of the whole
  window, so the strips left over where the window is not a whole number of cells are land too.
- The land is made again when the window, the font size, or the scale changes. It is a pure
  function of the scene and the window, so a size always gives the same land.

Checked at 640×360, 1280×720, and 2560×1440 at scale 1, and at 2560×1440 at scale 2.

## 7. Cost

Measured: the whole of `Client::frame` at the main menu (the input, the scene, the UI's draw,
the packing for the host; release, an M5 Pro, 600 frames at 1/60 s each, a temporary test not
kept):

| Window (scale 1) | Cells | Mean a frame | Worst frame |
|---|---|---|---|
| 1280×720 | 4 012 | 0.18 ms | 0.30 ms |
| 2560×1440 | 15 678 | 0.59 ms | 0.99 ms |
| 3840×2160 | 35 100 | 1.29 ms | 2.14 ms |

The worst frames are the ones that make the light again. By construction:

- **The land** (the cells) is made once per layout: nothing per frame, and the map console is
  sent only then.
- **The light** is made again ten times a second while anything in it moves (the clouds drift a
  twentieth of a cell between two), not every frame: a few noise samples a cell. With `motion`
  and `flicker` off, once.
- **The particles** are the only per-frame work: one pass over the field's cells (about 3 800 at
  1280×720, 16 000 at 2560×1440) with a few hundred to two thousand glyphs alive, on the CPU
  path every particle takes today.
- **The GPU** draws what it draws for a run: one console pass, the free glyphs, bloom.

## 8. What changes

- The `main-menu` golden changes (the land is behind the menu). Its reference is made by CI's
  golden run after the owner approves the look, not in the PR.
- No text snapshot changes: the scene is not on the UI console, and the notice's plate is
  background only.
- No new setting, flag, or key.

## 9. Open questions

1. **A second scene?** The file is one scene. Different scenes by campaign, or by the season of
   the last save, would be a list and a rule to pick; not built.
2. **The title itself** stays `A S C M E A R C` in the panel. A larger title drawn in cells was
   not attempted: it is the "big-letter logo" this design avoids.
3. **Should the scene stay behind Settings and the other screens**, or only the main menu? It
   stays, for continuity; cutting it to the main menu is a one-line condition.
