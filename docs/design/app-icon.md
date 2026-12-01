# The app icon: Fyrbeorg as a glyph mosaic

**Built; this file is history.** The owner picked D, "the ember"; the icon as it is now, its
generator, its numbers, and where each platform gets it are in `docs/dev/icon.md`.

Design note for the owner to pick from (#2294, step 1). Nothing is wired into the game: the
pictures in the PR were made by a throwaway generator that is not in the tree. Step 2 (§6)
builds the real one after the pick.

**The owner's brief** (2026-12-01): there is no app icon anywhere. *"Reuse the stuff from the
title screen once that lands. It could be stylized ascii art volcano with some smoke."* *"I
would imagine the icons would be rendered with very dense glyphs and it becomes kinda pixelart
made out of glyphs."* And, of the title screen and so of the icon: a side view, not a map.

So every proposal is the same thing seen four ways: **Fyrbeorg in side view, a cone rising from
the horizon with a glowing crater and a smoke plume, drawn as a dense grid of small glyphs in
which each glyph is a coloured pixel with a texture.**

## 1. How a picture is made

The same three steps for every proposal and every size.

1. **A small painting, in numbers.** A function of a place in the square gives a material and a
   colour: night sky, smoke, rock, lava, the crater's mouth, ground, the moon, a town's light.
   The cone is a silhouette with concave flanks and a notch for the crater; lava runs down the
   face in one to three streams; the plume is a line of blobs from the crater along a path,
   hot where it leaves the crater and grey farther out; the fire lays its colour on the air
   about it (the title scene's `wash`) and lights the rock near it.
2. **A glyph grid chosen for the output size.** The painting is sampled on a grid of cells, each
   twice as high as wide, as the game's are. A cell becomes one JuliaMono glyph in the
   painting's colour on a darker background of the same colour. The glyph is picked by what is
   there:
   - *how bright* (a density ramp: rock `. : - = + * # %`, smoke `. : ° o O 8 @`, lava `~ ≈ #`,
     sky ` . · : ∴`, ground `. " ♠ ♣`);
   - *which way the silhouette runs* (a flank's edge is `/` or `\` on the sky's own background,
     so the stroke is the outline; in the coarse grids `◢` and `◣`, whose slope is exactly a
     cell's diagonal).
3. **Glow.** What glows (the crater, the lava, the hot foot of the plume, the moon) is blurred
   and added back, as the game's bloom does.

The grid per size, and what else changes as the icon shrinks:

| Output | Glyphs across | A cell, px | Reads as |
|---|---|---|---|
| 1024 (and 512) | 64 | 16 × 32 | ASCII art up close: every glyph legible |
| 256 | 40 | 6.4 × 12.8 | textured: glyphs seen as grain |
| 128 (the Dock at 2x) | 28 | 4.6 × 9.1 | grain |
| 64 | 20 | 3.2 × 6.4 | pixel art; the glyphs shape the edges |
| 48 | 16 | 3 × 6 | pixel art |
| 32 | 12 | 2.7 × 5.3 | pixel art |
| 24 (Windows taskbar) | 10 | 2.4 × 4.8 | a mark |
| 16 (title bar, tab, favicon) | 8 | 2 × 4 | a mark |

Below 128 px three things change by a rule, not by hand: the view **moves closer to the crater**
(up to 1.75 times at 16 px), the crater, lava, and plume are drawn **fatter**, and a cell keeps
**more of its colour in its background** (a third at 1024, four fifths at 16: the fewer the
cells, the more each is a pixel). Lava streams are dropped at 32 px and below, where they only
blur the cone.

**The palette is the game's own**: the rock from `volcano` (`#d4553a`), `mountains`, and `hills`;
the lava from `lava` and its shimmer (`#ff7020`, `#ffd060`); the fire's light from the title
scene's two lights (`#ff6c2a`, `#d8502a`); the smoke from `title_plume`'s colours; the moon the
pale purple of `sky.toml`'s; the ground from `forest`; the town's light from `town`.

## 2. The proposals

All four on a dark rounded square (§4). They differ in composition, in where the smoke goes, and
in the rock's glyphs.

**A. The ash wind.** The cone right of the middle on a strip of dark wood, the plume drawn off
west in a long widening trail over the top left, Cēaptūn's light a single `#` in the bottom
left corner. The title scene's sentence ("far to the east, Fyrbeorg smokes") in one square. The
most of a *scene*; the widest plume.

**B. The column.** The cone in the middle, symmetric, the smoke straight up into a spreading
head. The rock is drawn in the game's own mountain glyph, `▲` (with `^` and `∧` where darker),
so up close it is unmistakably the game's map. The calmest; the dark head of the plume is the
weakest part at mid sizes, where it greys the top of the square.

**C. Moonrise.** The cone left of the middle, the cold moon in the top right clear of the smoke,
the plume off to the top left. The only one with a second colour: cold against warm, as the
title scene's night is. The moon costs the cone some room, and at 32 px and below it is a pale
corner that reads as a second plume.

**D. The ember.** Close on the crater: the flanks run out of the frame, three streams of lava
down the face, a short plume to the top left. No ground, no town. The most of a *mark*: the
cone fills the square, so it is the brightest and the clearest in the Dock and the taskbar.

## 3. What the small sizes show

Looked at in the sheets and in the two mocks (a macOS Dock at 2x, a Windows 11 taskbar dark and
light, and a 16 px row):

- **At 64 px and up** the four are four different pictures.
- **At 48 and 32 px** the cone, the bright crater, and the plume's direction survive. A and C
  keep a hint of their trails, B its column.
- **At 24 and 16 px** all four are nearly the same mark: a red cone with a yellow top on a dark
  square, a few pale pixels of smoke above it. That is as much as 16 px holds, and it is the
  volcano. So the pick is really about 64 px and up; the small sizes follow.
- **A dark square on a dark Dock or taskbar** loses its edge. A faint light rim (one pixel at
  small sizes) is drawn inside the square's edge so its shape stays.
- The glow is halved in the coarse grids: at full strength it turned the cone into a blob.

## 4. The shape, by platform

| Platform | Shape |
|---|---|
| macOS (`.icns`, the Dock icon set at run time) | the rounded square at 824 of 1024 px, centred, transparent margin around it, corner radius 22.4 % of the body's side. macOS does not mask an app's icon: the file carries the shape |
| Windows (`.ico`: 16, 24, 32, 48, 256) | the same rounded square, full-bleed (no margin: Windows draws icons edge to edge and a margin would shrink it) |
| Linux (the window icon) | as Windows |
| Web: `favicon` (16, 32, 48) | as Windows |
| Web: `apple-touch-icon` (180) | a **full square, no rounding and no transparency**: iOS rounds it itself, and transparent corners turn black |

## 5. One source with the title scene

The title scene is being reworked into a side-view skyline (PR #2289: Fyrbeorg, its crater,
lava, and plume, a night sky). The icon should be that scene's Fyrbeorg, not a second drawing of
it, so the two cannot drift apart:

- the skyline's own functions (the cone's silhouette, the crater, the lava, the plume's path and
  colours, the sky and the fire's wash) are what step 1 above calls the painting. They are pure
  functions of a place and a time; the icon calls them at a **fixed time** in a **square window
  about the crater**;
- the scene's data file gains an `[icon]` table: where the window's middle is, how much of the
  scene it spans, how close the small sizes stand, the grid per size, and which of the scene's
  parts it leaves out (ash, clouds, stars beyond a few, the menu's calm);
- the glyph ramps and the palette are the scene's;
- the icon's plume is the scene's plume frozen at one moment, drawn as cells instead of
  particles (a particle a cell wide is the same thing at this scale).

Until #2289's rework lands, the pictures here stand in for it: the same vocabulary and palette,
from a painting written for the icon alone. If the rework lands first, step 2 starts from its
functions; if the icon is wanted first, step 2 puts the painting where the skyline can adopt it.
What changes in the icon when the scene changes is then a deliberate look at regenerated
pictures, not a surprise.

## 6. Build plan (step 2, after the pick; from #2294)

1. **The generator**, a `cargo xtask icon` (or a build script behind a feature, as the subset
   font is): the painting, the mosaic, the glow, with `fontdue` on the bundled JuliaMono as the
   game rasterises it. It writes the PNG set, `AppIcon.icns`, the `.ico`, and the web icons.
   Generated at build time, never committed.
2. **The window icon at run time** (Windows, X11): winit's `set_window_icon` in the engine's
   host, from the 32 and 48 px pictures embedded in the binary.
3. **The macOS Dock icon for an unbundled binary** (`cargo install`): set
   `NSApplication.applicationIconImage` at startup (objc2, macOS only), from the 1024 px picture
   with its margin.
4. **The macOS release `.app`**: `AppIcon.icns` in `Contents/Resources` and `CFBundleIconFile`
   in `release/Info.plist.in` (`.github/workflows/release.yml`).
5. **The Windows `.exe`**: the `.ico` embedded as a resource by a build script.
6. **The web build**: `favicon` links and an `apple-touch-icon` in `web/index.html`, the files
   written by `cargo xtask web`.
7. **Linux beyond X11** (Wayland takes the icon from a desktop file by app id) stays out of
   scope for the tarball, as the issue says.

## 7. Recommendation

**D, the ember**, for the icon: it is the one that still looks like itself in the Dock, and it
is the brightest of the four on a dark bar. **A, the ash wind**, if the icon should be the
title scene in small: it is the better picture at 256 px and up, and the weaker one at Dock
size, where its ground strip and long plume take room from the cone.

A cross is possible and cheap, since the parts are independent: D's close view with B's `▲`
rock (the game's own mountain glyph), or D with C's moon.

## 8. Open questions

1. Which of A to D, or which cross.
2. Is the 16 px mark acceptable as it is (a red cone, a yellow top, a wisp), or should the
   smallest sizes be a hand-set grid instead of the rule in §1?
3. Should the icon follow the title scene automatically when the scene's data changes (§5), or
   be pinned to its own copy of the numbers and moved by hand?
