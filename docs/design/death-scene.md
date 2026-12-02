# The death scene: the world turns to a paper map and burns away into the night

Design note for #2391, built with it. What is built is described in `docs/dev/rendering.md`
"The death scene"; this file records what was asked, what was considered, and why. Since built:
the paper's grain and the fire are drawn in the title's sub-cell dabs, and the ash is shorter
and lets the night through (#2399, #2408); the cells under the fire below are as first built.

## 1. What was asked

The owner, 2026-12-02: *"death screen should also have frosted panel. once player dies, the
world behind should start falling apart or something, perhaps losing colour, 'turning to paper
map' and then burning away. all of course in the art style of our game (we kinda transition
from our arbitrary screen where we die to something similar to title screen over time). big
ask, but you can do it"*

So: the death screen's panel is frosted glass, as the main menu's is (#2299); and behind it the
place where the run ended loses its colour, becomes an old drawn map, and burns away (later
asks: from where the player died outwards, charring ahead of the flames, over the whole
window), and what is left behind it is a night like the title's (#2289).

## 2. What the player sees

From the moment the death screen opens (times are the shipped data's, `[death]` in
`assets/data/title.toml`):

| Seconds | What happens |
|---|---|
| 0 to 0.6 | The world as it was: the last blow lands, the dying glyph sinks. The status bar and the message line are gone: only the epitaph's panel is over the world, frosted |
| 0.6 | The world stands still: the water stops, the rain stops, nothing moves any more |
| 0.6 to 3.5 | Its colour drains away to grey, the light's colour with it |
| 3 to 7.5 | It turns into a map drawn on parchment: the glyphs become ink, faint where they were dim (what is only remembered), with a touch of their own colour left as on a hand-coloured map; the floor becomes parchment, mottled and browned towards the sheet's edges; what was never seen is bare parchment. The parchment is mottled and browned at the edges and in blotches. The change comes up in large soft patches, a little earlier in some than others |
| 8 on | The map burns as real paper burns: the fire starts where the player died and spreads outwards from there, a ragged ring, and a second fire is lit on the window's edge 2.5 s later and runs inwards to meet it, until the whole window has burned. A band of charring runs ahead of the flames: the paper browns, then darkens to scorched black, the ink sinking into it, and only then catches; on the fire's edge each cell is a flame glyph flickering 9 times a second, glowing (it blooms), that cools to char, then lies as ash for 2.5 s, fading, while flakes of it lift off; then the night shows. Embers rise from the edge. Where the paper is gone, the night shows: the sky, the moon, the mountains, the fire mountain, the town's lights, the clouds, the ash |
| when all has burned | The title's night, behind the epitaph. Leaving for the main menu changes nothing behind the menu: it is the same painting |

## 3. How it is drawn

**A sheet of what the player saw.** When the death screen has been open `settle` seconds, the
run's own presentation draws one last frame, and the map grid's cells, the visual light at
each cell (the readability floor baked in), and the free glyphs on it (the creatures, the
dying) are copied: the *sheet*. Everything after is drawn from the sheet, so the scene is the
perception snapshot's and nothing else: what was in sight, what was remembered (already dimmed
by the map's draw), and nothing that was never seen. No rule reads any of it.

**The title's layers.** The night is the title scene itself (`ui/title_scene.rs`), drawn on the
map's layers on the title's grid (the UI's cells and one more on every side), with a *cover*
over it: the death scene's cells where the paper still is, and its light. The sheet is placed on
that grid where the map viewport was (the run's map grid has the UI's cells, so it lands on
whole cells). So the death scene is one more owner of the map's layers (`MapPresentation::take`,
`Layers::Death`), and at its end the picture is exactly the title's: leaving to the main menu
changes nothing behind the menu.

**Every cell has a moment.** Each cell of the sheet has a time it catches fire, as real paper
burns (the owner: "make the animation speed match the speed of real paper burning"). The window
is a sheet of A3 paper, 42 cm wide (`sheet_width`), and a flame front spreads over flat paper at
about 1 to 2 cm a second: `spread` is 1.5 cm/s. The front starts at the cell where the player
died (the perception's viewer; the owner: the burn starts at the @ and spreads outwards) at
`burn` (8 s), and a second front from a place on the window's edge (`edge_fires` 1, lit
`edge_fire` 2.5 s later, at least `edge_far` 0.6 of the farthest distance from the death, chosen
by where in the level the death was); a cell catches when the nearer front reaches it, made
ragged by value noise of `ragged` 1.5 cm. Ahead of the front is a band of charring `scorch`
0.8 cm wide (a few mm to a cm on real paper; 0.53 s at 1.5 cm/s), brown to scorched black
through `scorched`; behind it the flame rim, `flame_band` 0.4 cm (0.27 s); then ash for `ash`
2.5 s, flakes of it lifting off (`ash_flakes`); then a hole. The total follows from the
geometry: with the death in the middle of a 16:9 window the farthest corner is about 24 cm
away, some 16 s at 1.5 cm/s, less where the edge's front meets it; `burn_most` (40 s) bounds
it, speeding the fronts up if a window's shape would take longer. Flames change their glyph
`flicker` 9 times a second, as real flames flicker at several hertz. The sheet is the whole
window (the title's grid): the rows the message line and the status bar had are blank paper, so
no night shows before the fire (the owner saw strips of it there in the first build). The turn to paper
is offset by low noise (`patchy`): a strong, fine-grained offset made the turn a mosaic of
cells, so it is kept small and coarse.

**The night does not bleed into the paper.** The shader eases light between cell centres, so a
hole beside a sheet lit at full would glow white along the edge. The night's cells next to the
paper are marked walls in the light grid (`VisualLight::show`'s `walls`), which take their own
light flat and are left out of their neighbours' easing.

**Paper is cells, the night is the title's.** A cell of paper is the map grid's cell, recoloured
on the CPU (ink on parchment, `ink`, `parchment`, `hue`, `faint`), under a light that eases from
the run's to the parchment's tone as it turns. The mottling (`grain`), the browned edges and
blotches (`stain`), and the browning ahead of the fire are in the light, not in the cells'
backgrounds: the shader eases the light from cell to cell, so they are soft, where a cell's own
colour would show as blocks (the first captures did). A burning cell is a flame glyph
(`flame_glyphs`, `flame` from hot to cooling, over `char`) with the cell glow byte (`glow`), so
bloom picks it up, and the cells about it take `heat` as light. A hole is the title's white cell
under the night's wash. The title's dabs (free glyphs) are drawn only over holes, so the paper
covers the painting; its particles show only over holes too (the particle mask: holes `seen`
and `sky`, paper `sky` only), and the embers (`embers`, a kind of `data/particles/death.toml`
whose `over` is `sky`) show over both.

**Colour drain** is the light's saturation going to 0 (the shader's own desaturation, so the
light's colour drains too), and the sheet's free glyphs' colours on the CPU.

## 4. Choices made

- **The status bar and the message line go when the death screen opens.** The title has no
  HUD, and the night is meant to fill the window by the end; the epitaph says what killed the
  character. Hiding them at the moment the death screen opens is a cut that goes with the
  screen; fading them would need the UI console's cells drawn over time, for little.
- **The world stands still after `settle`.** The sheet is a copy, so the water, flicker, rain
  and the like stop when it is taken. Particles of a run cannot be kept: they live in the run's
  level cells, and the layers now hold the title's grid. Death stopping the world reads as
  meant, and keeping the run live while its light is recoloured would mean recompositing the
  run's light every frame and fighting the run's own skips.
- **The data lives in `title.toml`'s `[death]`**: the death scene ends in the title's night and
  uses its frost, so it is one scene file; without `[death]` the death screen stands over the
  run as before (frosted).
- **Reduced effects** (the `motion` switch off): no transition; the sheet is taken at once and
  shown at the moment `still` (the paper map, before any fire), still: a static picture under
  an opaque panel (`distortion` off). `flicker` off stills the flames, `particles` off drops
  the embers and the night's particles, `glow` off drops the bloom.
- **No engine change.** Everything is the client's layers: map cells and their glow byte, the
  visual light, free glyphs, the particle mask and rows, and the frost that #2387 added.

## 5. Considered and not done

- **A full-screen colour pass** (sepia as a post effect): would grade the night and the frost as
  well, and the paper look is per cell anyway (ink strength from the glyph's brightness, what
  was never seen bare). Not needed.
- **Burning holes as a shader mask** with sub-cell edges: the cell grid with a flame glyph on
  the edge is the game's look; a smooth edge would not be.
- **Keeping the run's particles** through the paper phase: they are in the run's level cells.

## 6. Cost

Per frame while it runs: the title scene's (its dabs pushed again, and covered), plus a walk
over the title's grid at `RATE` moments a second writing each cell and its light; the light
and the grid cross to the host at those moments only. The sheet is copied once. After the
burn the cover is empty and only the title scene is drawn.

## 7. What changes

- The death screen's text snapshots: no message line (nor status bar).
- No golden: no golden entry shows the death screen.
