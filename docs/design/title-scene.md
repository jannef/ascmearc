# The title scene: a night skyline behind the main menu, painted in glyphs

Design note with a working prototype in the same PR (the owner asked for both at once). What is
built is described in `docs/dev/rendering.md` "The title scene"; this file records what was
considered and why.

## 1. What was asked

**First** (the owner, 2026-12-01): *"could we perhaps have colored cells, ascii graphics and
particle effects in main menu behind the 'menu window' layer. ... goal would be to use the best
tools we have available in the engine, but keep it on brand with what we are doing."*

The first prototype read "on brand" as "one of the game's own screens": the Ascmearc by night
as the overworld map draws it, from above, in the terrain's own glyphs. The owner looked at it
at several sizes and found the 2560×1440 scale-1 capture the best of them, because more and
smaller symbols make a smoother image, but was not sold:

> *"i kinda want a skyline with the volcano and ceaptun, kinda like impressionist painting made
> from ascii art. we could have night sky including clouds procedurally generated/animated"*
>
> *"i want a skyline for the title screen, not a top-down view of the crater."*
>
> *"we want to use all our sweet engine effects to pimp the title screen."*
>
> *"glyph readability is not an issue in main menu background."* (and: no engine changes for
> this if the client can scale the background by itself)

So the scene is now a **side view**: sky above, a horizon, the land in silhouette. Nothing of
the map view is left. And its medium is still the game's (glyphs, the game's palette, light,
glow, particles), but used as a painter uses paint.

## 2. The picture

The Ascmearc by night, seen from the south across Grægsæ, west on the left:

- **Grægweall**, the western wall, on the left: a far range of sharp peaks, snow on the side
  turned to the moon.
- **The moon** over it, a little past half, with its shine about it; stars that twinkle.
- **Cēaptūn** on the shore: a huddle of roofs and a spire, hand-drawn in the data a glyph a dab,
  with warm windows, some dark (a house asleep). Each lit window lays a broken streak on the
  water.
- **Fyrbeorg**, the fire mountain, on the right, on Rēcbeorgas: a dark cone against its own
  glow, a bite out of its top, two streams of lava down its face, a plume of smoke carried east,
  sparks and embers. Now and then it **flares**.
- **Clouds** in two layers drifting east, lit silver on the side turned to the moon and orange
  from below where they pass the fire. Far behind Grægweall, **sheet lightning** now and then,
  silent.
- **Grægsæ** along the bottom: the picture stands on its head in it, broken by ripples, and
  glitters.
- **Ash** falls over all of it.

The middle of the window is the menu's, so the composition keeps it empty: the moon at 20 %
across, the town at 30 %, the fire at 80 %.

## 3. The technique: an impressionist painting made of glyphs

**Dabs.** The painting is made of *dabs*: single glyphs much smaller than the UI's (about 200
across the window at any size, where the UI has some 116 columns at 1280×720), on a loose
lattice whose rows are closer than the glyphs are tall, so they overlap as brush marks do. No
dab is a cell: each strays from its place, and has its own size and turn.

**Broken colour.** No dab has exactly its neighbour's colour: each shifts red, green, and blue
by its own share (`[brush] color`). A hillside is not one blue but many, and the eye mixes
them, which is what the impressionists did with paint.

**Tone from the choice and number of marks.** Every glyph list in the data runs from light
marks to heavy ones, and the tone of a place picks along it: a ridge's body from `:` to `#`, a
cloud from `-` to `≋`. Tone is also *how many*: at a cloud's edge one place in five has a dab,
in its heart every place has.

**Strokes with a direction.** Marks follow the form they paint: the sky's strokes lie along slow
eddies and in rings about the moon; a cloud's strokes lie along its edge (a little flatter than
the edge runs); a steep crest is drawn with `/` where it climbs and `\` where it falls; lava
runs in `|` and `!`; water in `_ - ~ =`.

**A wash under the dabs.** A painter lays a ground first. Under the dabs lies a smooth wash: the
sky from the horizon's colour up to the zenith's, the air each light lights (the moon's shine,
the fire's glow), the clouds' veil, the dark of the land. It is what makes the picture read
from a distance; the dabs are what make it a painting close up.

**Light.** The lights are the game's kind of thing: a place, a colour, a reach. A cloud dab is
lit on the side turned to each light (the way the cloud thickens at the dab says which side
that is), and light shines through where the cloud is thin. What glows is over white and
blooms: the moon, the brightest stars, the windows, the lava, the sparks.

## 4. The engine's effects, and which are used

Everything is the client's and the data's: nothing is new in the engine.

| Effect | Use |
|---|---|
| Free glyphs: scale, turn | the whole painting: dabs at a small scale, strokes turned along the form |
| Free glyphs' sky mask (`GLYPH_SKY`) | the clouds, cut pixel by pixel behind the land's silhouette |
| Visual light, eased from cell to cell by the shader | the wash under the dabs |
| Bloom | the moon, bright stars, windows, lava, sparks and embers, a flash |
| Eye adaptation | nothing asks for it: it follows from how much of the screen is over white. The lightning lights its cloud well over white and blooms, but in the captures the rest of the picture is not visibly dimmed: thin glyphs cover too little of the screen to pass its floor. A stronger `[[flash]]` in the data would; left as tuning for the owner's eye |
| Particles, as kinds in data | `title_ash` (a field over everything), `title_plume`, `title_sparks`, `title_embers` (emitters at the crater): `data/particles/title.toml`. Rows the engine draws (#2268, #2295), as a run's are: lit by the scene's lights through the rows' tint, scaled to the span through the rows' `down` |
| Flash light | the `[[flash]]`es light the clouds and the air |

**Not used, and why:**

- **Heat haze** and the **animation table** (`wave`, `flow`, `shimmer`, `cycle`): they are the
  console shader's, for cells of the atlas's size. The dabs are free glyphs, so the water's
  glitter and the lava's waver are computed for each dab instead. (Friction: see §9.)
- **Glyph morphing** (#2288): not merged when this was built. Cēaptūn's windows and the stars
  are where it would go.
- **The glow layer's halos**: they mark a buffed creature or an altar, a sign with a meaning in
  play, and they are sized for a glyph of the UI. Bloom gives the scene its halos.
- **The tint overlay**: one flat colour over the view; the wash does its work smoothly.

## 5. Finer grain than the UI, with no engine change

The console grids draw each glyph at the atlas's cell size and nothing else (the shader reads
the atlas texel for texel), so a second, finer grid behind the menu is not possible in the
client. Free glyphs are: they take a scale. So the background is scaled apart from the menu by
drawing all of it as free glyphs:

- `canvas.columns` (200) dabs across the window, the dab's size kept within `canvas.scale`
  (0.45 to 0.9 of a UI cell). At 1280×720 that is some 15 000 glyphs where the UI has 3 700
  cells; at 2560×1440, 26 000.
- The glyphs are read from the atlas's 2× copy with linear filtering, so at about half size
  they are a little soft and thin. That suits dabs; it would not suit text.

## 6. The art is data

`assets/data/title.toml` is the scene; a mod may replace it, and without it the menu stands on
black as before. Its header documents every field. In short: `[canvas]` and `[brush]` (the
dabs), `[sky]`, `[stars]`, `[moon]`, `[[light]]`s, `[[cloud]]` layers, `[[flash]]`es,
`[[ridge]]`s back to front with their `[[ridge.peak]]`s and `[[ridge.lava]]`, `[[feature]]`s
(hand-drawn rows, a character a dab, with `ink` for the lit ones), `[water]`, `[calm]`, and the
particles' `[[field]]`s and `[[emitter]]`s.

Code holds only the machinery: the noise, the lattice, the lighting of a dab, and writing the
layers.

**Measures.** A place across is a share of the window's width. A height is measured up from the
window's bottom in *spans*, and so is every size; a span is the window's width, or
`canvas.widest` (1.78) window heights if that is less.

## 7. Window sizes, reduced effects, the menu

- **Any window is filled.** The skyline is anchored to the bottom and keeps its shape; a taller
  window has more sky, a wider one a longer horizon (places spread, sizes do not stretch). In
  a narrow, tall window the moon can stand behind the menu's window; nothing else is lost.
- **Reduced effects leave a still painting.** Each switch stills its own part:

  | Switch | Off |
  |---|---|
  | `motion` | the clouds stand where they were at time 0; no flashes |
  | `flicker` | stars, windows, and lava do not waver; the fire does not breathe |
  | `glyph_animation` | the water does not glitter |
  | `particles` | no ash, smoke, sparks, or embers |
  | `glow` | no bloom: nothing is brighter than white |

- **Behind the menu's window.** The window is opaque (`PANEL_BG` with its frame), so no text
  lies on the painting. `[calm]` keeps half of the light at the window's middle, easing to all
  of it 36 columns and 14 rows out. The legal notice on the bottom row stands on a plate of the
  panel's colour. The scene shows whenever there is no run, so it stays behind the screens
  opened from the main menu too, all of which are opaque panels.
- **Deterministic.** Everything is a function of the scene, the window, and visual time, so
  `--freeze-time` draws the same picture every run (the `main-menu` golden is one frame at 1 s).
  No flash comes in the first seconds.

## 8. Cost

Measured: the whole of `Client::frame` at the main menu (the input, the scene, the UI's draw,
the packing for the host; release, 600 frames at 1/60 s each, a temporary test not kept; the
machine was under heavy load from other builds, so these are upper bounds):

| Window (scale 1) | UI cells | Glyphs a frame | Mean a frame | First frame | The map view before |
|---|---|---|---|---|---|
| 1280×720 | 3 712 | 15 400 | 0.54 to 0.57 ms | 9 to 12 ms | 0.18 to 0.28 ms |
| 2560×1440 | 15 080 | 25 400 | 1.1 to 1.4 ms | 14 to 15 ms | 0.6 to 1.3 ms |
| 3840×2160 | 34 202 | 55 700 | 2.5 to 3.2 ms | 24 to 42 ms | 1.3 ms |

Two runs, at load averages of 40 to 60; the worst single frames were 1.6 to 2 ms at 1280×720
and 2 to 10 ms at 2560×1440, the high ones being the machine's. So about twice the map view's
cost on the client at 1280×720 and at 4K, about the same at 2560×1440, for four times the
glyphs.

By construction:

- **The painting** is made once per layout (`Painting::new`): the first frame above.
- **Each frame** walks the dabs once: a still dab is a multiply and a push; a cloud dab is its
  place on the wind and two or three lights. The dabs are painted again twenty times a second
  and the wash ten (#2258 round 4); between two the same dabs are pushed again.
- **The glyphs cross to the host whole when they were painted again** (four vertices a glyph,
  so one frame in three at 60 frames a second), because the free-glyph layer is one list. This
  is the scene's main cost and is not in the figures above where the host uploads it (§9).
- **The particles** are the engine's: their rows cross when the wash is made, nothing else.
- **The GPU** draws one console pass, the free glyphs, and bloom, as for a run.

## 9. Friction (things the engine could make cheaper or possible; none was changed)

1. **A console grid's cell is the atlas's cell.** A finer grid for a background needs either a
   console that samples the atlas scaled, or a second atlas at another size. The client-only
   answer (free glyphs at a small scale) works but is why the next point matters.
2. **The free-glyph layer is one list, sent whole when anything in it changed.** A scene with
   15 000 to 56 000 still glyphs and a few hundred moving ones re-sends all of them every
   frame. A retained batch (sent once, drawn until replaced), or a per-batch offset (a cloud
   layer is one translation), would make the scene nearly free on the CPU.
3. **Heat haze and the animation table are the console shader's only.** Free glyphs cannot
   shimmer in the heat over the crater, or wave as water does.
4. **The smooth atlas has no mip levels**, so glyphs drawn under half size alias. Fine for
   dabs; a limit on how small they can go.
5. **Eye adaptation cannot be asked for or held off**: it follows from how much of the screen is
   over white. The scene's steady glows have to stay under its floor, by tuning.
6. **Particles are placed in UI cells.** The scene scales a kind's motion to the span through
   its rows' `down` (longer than 1: the engine's turn is linear, so it stretches every
   displacement), and its sizes by the dab in the kinds table it sends. That leans on `down`
   being a linear map, which the engine does not promise; a layer-wide `ParticleParams::scale`
   (#2258 round 4, item 6) would say it outright.

## 10. What changes

- The `main-menu` golden changes (the painting is behind the menu). Its reference is made by
  CI's golden run after the owner approves the look, not in the PR.
- No text snapshot changes: the scene is not on the UI console.
- No new setting, flag, or key.

## 11. Open questions

1. **A second scene?** The file is one scene. Scenes by campaign, by the season, or by the
   moon's real phase in the last save would be a list and a rule to pick; not built.
2. **The title itself** stays `A S C M E A R C` in the panel.
3. **Should the scene stay behind Settings and the other screens**, or only the main menu? It
   stays, for continuity; cutting it to the main menu is a one-line condition.
4. **Morphing** (#2288) for the windows and stars, once it is in.
