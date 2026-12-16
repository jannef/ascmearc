# The app icon

"The ember" (#2294; the design and its four proposals are history in
`docs/design/app-icon.md`): Fyrbeorg's crater up close, the flanks running out of the frame, lava
down the face, a short plume to the top left, drawn as a dense mosaic of the game's own glyphs.

**One generator, no committed picture.** `crates/ascmearc-icon` draws the icon from
`assets/icon.toml` with the bundled JuliaMono, at any size and in each platform's shape.
Everything that shows the icon calls it: the window and the Dock at run time, the Windows
resource at build time, `cargo xtask icon`, the web build, the macOS bundle, the Linux desktop
entry. No PNG, `.ico`, or `.icns` of it is in the repository (generated artifacts are made at
build or run time). The crate knows nothing of the game: it depends on `fontdue`, `png`,
`serde`, and `toml`, takes the font as bytes or as a font fontdue already parsed, which it borrows
(`Generator::built_in_with`), and embeds the data file's text (`SPEC`).

## How a picture is made

`Generator::render(size, shape)`, the same bytes every time:

1. **The painting** (`paint.rs`): a pure function of a place in the square gives a material
   (sky, smoke, rock, lava, the crater's mouth), its colour, how dense it is, how much it glows,
   and the sky behind it. The cone is a rim with two flanks; the crater a glowing wedge under
   the rim; the lava streams that waver down the face; the plume the nearest blob of a path,
   fire-coloured where it leaves the crater and grey beyond; the fire washes the sky about it
   and lights the rock near it. Its speckle is a hash of lattice points: no randomness.
2. **The mosaic** (`mosaic.rs`): the painting sampled once a cell on a glyph grid chosen for
   the output size (`[[grid]]`; a cell is twice as high as wide). A cell is one glyph in the
   painting's colour on a darker background of the same colour, picked from its material's ramp
   by density (`[ramps]`). The cell just outside a flank holds its stroke (`/`, `\`) on the
   sky's own background; in the coarse grids a block (`◢`, `◣`) in the rock's colour. Every
   grid is drawn with the same 16 × 32 px cell and scaled afterwards, so a glyph is always the
   font's own shape.
3. **The finish** (`finish.rs`): the canvas is area-averaged to the output size, what glows is
   blurred and added back (`[glow]`; the game's bloom, in small), and the picture is cut to its
   shape with a faint light rim inside the edge, so a dark square keeps its shape on a dark
   Dock or taskbar. All arithmetic is in linear light.

**What changes as the icon shrinks** (`[view]`), by rule and not by hand: below 128 px the view
closes in on the crater (1.6 times at 16 px) and the crater, the lava, and the plume are drawn
fatter, and a cell's background keeps more of its colour (about a fifth from 128 px up, three
quarters at 16 px: the fewer the cells, the more each is a pixel); at 32 px and below the lava
is left out; grids of at most 16 across use the blocks and one and a half times the glow (the
small sizes read as an ember, design D); grids under 40 across have no stars. The 16 px mark is generated like the rest.

| Output | Glyphs across |
|---|---|
| 512 and up | 64 |
| 256 | 40 |
| 128 | 28 |
| 64 | 20 |
| 48 | 16 |
| 32 | 12 |
| 24 | 10 |
| below 24 | 8 |

**The numbers are the icon's own** (`assets/icon.toml`, each commented there): the
composition, the palette (the game's volcano, lava, and smoke colours), the ramps, the grids,
the glow, the shape. They are not yet tied to the title scene's Fyrbeorg (#2289); when that
lands the two can share one painting. The file is not game content: it sits beside the content directories
(`assets/data/` is the content loader's, which refuses a file no loader reads), the crate
embeds it, and no mod reaches it.

## The shape, by platform

`Shape`:

| Shape | Where | What |
|---|---|---|
| `Rounded` | Windows, Linux, the favicons | the rounded square to the picture's edges (corner radius 22.4 % of the side), transparent corners |
| `Mac` | the `.icns`, the Dock at run time | the same square at 824/1024 of the picture, centred in a transparent margin: macOS does not mask an app's icon |
| `Square` | the web's `apple-touch-icon` | the full square, opaque, no rim: iOS rounds it itself, and transparent corners turn black |

## Where it is shown

- **At run time** (`crates/ascmearc-app/src/desktop.rs::icons`, `ascmearc_host::Window`):
  the client draws the icon at startup and hands the host its pixels (`Window::icons`, the
  engine's own `Icon` type: it knows no generator). The host gives winit the window's icon
  (`with_window_icon`): on X11 the 256 px picture; on Windows the 32 px one for the title bar
  and the 48 px one for the taskbar (`with_taskbar_icon`). On macOS a window has no icon: the
  host sets the application's (`crates/ascmearc-host/src/dock.rs`, `NSApplication.applicationIconImage`, the 512 px
  picture in its margin), so a `cargo install`ed binary has its icon in the Dock and the app
  switcher while it runs. A game started from an app bundle sets nothing: the system shows the
  bundle's own `.icns`. The icon is drawn in the font the client already parsed
  (`Client::font`), not a second copy, so it costs only its drawing, once, before the window
  opens: about 10 ms on macOS (the Dock's 512 px picture), 3 ms on Linux (256 px), under 1 ms
  on Windows (32 and 48 px), measured on an M-series Mac in release; reading the font again
  would add about 25 ms (`cargo test --release -p ascmearc-icon -- --ignored --nocapture`
  prints them). A capture's run (no window) draws none.
  `crates/ascmearc-host/src/dock.rs` is the engine's one `unsafe` block (AppKit marks the setter unsafe): the
  engine's manifest restates the workspace lints with `unsafe_code = "deny"` so that this one
  function can allow it.
- **Linux** (`Window::app_id`, `crates/ascmearc/src/desktop_entry.rs`,
  `crates/ascmearc-icon/src/linux.rs`): Wayland has no window icon, so a desktop shows the one a desktop
  entry names for the window's app id. The window's app id (and X11's `WM_CLASS`) is
  `ascmearc`. `ascmearc --install-desktop-entry` writes `applications/ascmearc.desktop`
  (`Exec` is the game that ran the command, `Icon=ascmearc`, `StartupWMClass=ascmearc`) and
  `icons/hicolor/<size>x<size>/apps/ascmearc.png` (16 to 512 px) under `$XDG_DATA_HOME`
  (default `~/.local/share`), then runs `update-desktop-database` and `gtk-update-icon-cache`
  if they are there; `--uninstall-desktop-entry` removes exactly those files. Elsewhere both
  say there is nothing to do. The release tarball ships the same tree as `share/`
  (`Exec=ascmearc`), for a packager.
- **Windows** (`crates/ascmearc-app/build.rs`): building on Windows for Windows, the build script
  draws `OUT_DIR/ascmearc.ico` (16, 24, 32, 48 as bitmaps, 256 as a PNG) and embeds it as the
  `.exe`'s icon resource with `winresource` (which runs the Windows SDK's `rc.exe`). Its build
  dependencies are in a `cfg(windows)` table, which Cargo matches against the host, as the
  script's own `cfg(windows)` is: no other host compiles them, and a cross build from another
  system gets no resource (and no failure).
- **The macOS bundle** (`cargo xtask mac-app`, `release/Info.plist.in`): `AppIcon.icns` in
  `Contents/Resources` (written by the crate's own `icns`: 16 and 32 px as packed ARGB, the
  rest as PNGs, each for the slots it fills at 1x and 2x) and `CFBundleIconFile`.
- **The web build** (`cargo xtask web`, `web/index.html`): `favicon.ico`, `favicon-32.png`,
  `favicon-192.png`, and `apple-touch-icon.png` (180 px) written into the site and linked from
  the page's head.

## Looking at it

`cargo xtask icon [--out DIR]` writes `target/icon/`: `icon-<size>.png` (1024 to 16),
`sheet.png` (every size on one picture, the small ones also enlarged), `AppIcon.icns`,
`ascmearc.ico`, `web/` (the page's icons), and `linux/share/` (the desktop entry and the
`hicolor` icons, as the release tarball ships them). After changing `icon.toml` or the crate,
read `sheet.png`: the small sizes are where a change goes wrong first.

`cargo xtask mac-app [--version V] [--out DIR]` assembles `Ascmearc.app` around
`target/release/ascmearc` as the Release workflow ships it; `sips -g pixelWidth
Ascmearc.app/Contents/Resources/AppIcon.icns` and `iconutil -c iconset` read the icon back.

## Tests

`cargo test -p ascmearc-icon`: the data file parses and a wrong one is refused; the painting's
materials are where the composition puts them; every size shows a bright crater over the cone;
each shape's corners and margin; the picture is the same every time; the PNG reads back, the
`.ico`'s directory and the `.icns`'s slots are as their formats say; the desktop entry's lines.
`cargo test -p ascmearc-app`: the window's icons; `cargo test -p ascmearc`: installing and uninstalling the desktop entry
under a temporary directory (never the home directory). `cargo test -p xtask`: the page's icons
are the ones its head links.
