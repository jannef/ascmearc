# Releases, the web build, and logs

## Cutting a release

Make sure `main` is green and README's install command names the new tag (`--tag vX.Y.Z`) and
the package `ascmearc-app` (v0.29.0's is still `ascmearc`, there and in the lines below it; the
wiki's is generated from the workspace version, so the workspace version must be the tag's),
then tag and push the tag (`v0.1.0`). The `Release` workflow builds Linux x86_64, Windows x86_64,
macOS arm64 (an unsigned `Ascmearc.app` plus the bare binary; `release/`), and the web build, and
attaches them to a GitHub Release with generated notes; the desktop archives also hold
the terminal game, `ascmearc-tui`, a bare binary beside `ascmearc` (`cli.md`). `v0.x` tags are
pre-releases. Run the workflow by hand to get the archives as artifacts without publishing.
Releases are the only place macOS and Windows runners are used. **Every release artifact is a
plain build**: the test world (the `showcase` feature) is never in a release, and the workflow
checks it (`campaign.md`).

**The app icon in a release**: no icon file is committed; each is drawn where it is needed (the
`ascmearc-icon` crate's docs). The Windows `.exe` embeds its `.ico` at build time; the macOS job
runs `cargo xtask mac-app --version V --out DIR`; the Linux tarball ships `cargo xtask icon`'s
`linux/share/` for packagers, and a player runs `ascmearc --install-desktop-entry` (Wayland
needs it to show the icon). `cargo xtask web` writes the favicons.

## Licensing

The project is GPL-3.0-only (`LICENSE`) with additional terms under section 7(b) (`NOTICE`), but
for six libraries under `MIT OR Apache-2.0` (`ascmearc-fi`, `-floors`, `-lang`, `-music`,
`-score`, `-synth`: their own `license`, `LICENSE-MIT`, `LICENSE-APACHE`, and
`NOTICE-LIBRARIES`; README "Two licenses"). Every workspace member carries exact copies of its
license files and a `README.md` with its copyright, so a crate copied out keeps them. `cargo xtask
hygiene` checks it (`xtask/src/licence_files.rs`), including that **a permissive crate has no
normal or build dependency on a GPL member** (a dev-dependency may be one). After editing a root
file, copy it again (`cp NOTICE <crate>/`, `cp NOTICE-LIBRARIES <crate>/NOTICE`). The Credits
screen shows the notices; the release archives and the Pages site carry the licence files
(`.github/workflows/release.yml`, "Package").

## Minimum Rust versions

The game builds only with the pinned toolchain (`rust-toolchain.toml`, the workspace's
`rust-version`). The six libraries declare their own `rust-version` in their `Cargo.toml`, the
oldest Rust they were measured to build on; that file is the one home of the number.

- **Updating `Cargo.lock`**: the resolver prefers versions that build on the lowest
  `rust-version` in the workspace, so a plain `cargo update` holds back what only the game uses
  (`wgpu`, `image`). Update with `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=allow cargo update`,
  then run `cargo xtask msrv`.
- clippy's `incompatible_msrv` refuses a standard library item newer than a crate's
  `rust-version`, but not language features, manifest syntax, or a dependency's `rust-version`.
- `cargo xtask msrv` builds each library on its declared toolchain and sees all of those. It is
  not in CI: run it after raising a library's dependency, using a newer language feature in a
  library, or changing a library's manifest. A library that needs a newer Rust raises its
  `rust-version`.
- `cargo test -p xtask` fails when a permissive crate inherits the workspace's `rust-version`, so
  each gets a measured one.
- A library names its siblings as path dependencies without their default features (Cargo older
  than 1.99 refuses `default-features = false` on a workspace entry that keeps them).

## Without the standard library

The six libraries are `#![no_std]` with `alloc` unless their default `std` feature is on: their
code names `core::` and `alloc::`, never `std::`, and their errors implement
`core::error::Error`. What needs `std` sits behind it. Each library's `std` turns on its
dependencies', and it names its siblings, `serde`, and `toml` without their default features, so
the game's builds are unchanged. `cargo xtask no-std` builds each library for
`thumbv7em-none-eabihf`, a target with no `std` at all (`wasm32-unknown-unknown` would hide a
dependency that needs `std`). CI's `wasm32 check` job runs clippy on the same passes: keep its
crate and feature lists in step with the xtask. `cargo test -p xtask` fails when a library lacks
the `std` feature or the `no_std` line.

## The web build

wasm32 + WebGPU; all content is embedded, and **nothing on the startup path may touch
`std::fs`**. One-time setup: `rustup target add wasm32-unknown-unknown` and `cargo install
wasm-bindgen-cli --version <X> --locked`, `<X>` being `Cargo.lock`'s `wasm-bindgen` (they must
match exactly; `cargo xtask web` checks it and prints the command).

`cargo xtask web` builds `target/web/` without the test world (it fails if the wasm embeds it),
with the size-tuned `[profile.web]`, the cut-down font (`font-subset`), the music packed at build
time (`packed-music`), and binaryen's `wasm-opt -Oz` (optional locally, required on CI, which
pins a binaryen release because older ones exported the wrong table; `xtask/src/wasm_check.rs`
checks it). **Never give wasm-opt `-all`**: it emits compact imports Chromium rejects.
Cloudflare Pages takes at most 25 MiB a file.

After changing the web build, run `cargo xtask web-smoke` and read the screenshot (on macOS the
Playwright Chromium works with `--use-angle=metal`). To try it by hand: `python3 -m http.server
--directory target/web 8080` and a WebGPU browser. CI builds it on pushes to `main`, then the
non-blocking `web-smoke` job plays it in Chrome on SwiftShader, and `engine-web-smoke` drives the
engine's web host beside it (`cargo xtask engine-web`, built in the web build's job); each uploads its
screenshots and logs as an artifact of its name. The
web has no command line, so `cli.rs` uses the defaults.

**GitHub Pages** (https://ascmearc.com/): the `Release` workflow's `web` job uploads `target/web`
and the licence files, and its `pages` job deploys them on every `v*` tag (by hand only with
`publish_pages`). The page is `web/index.html`: inline, no external requests, relative paths;
`cargo xtask web` replaces its `@VERSION@`. Keep the canvas id `ascmearc-canvas`
(`crates/ascmearc-app/src/page.rs` names it).

## Logs and crash reports

Desktop only. Each run but a `--capture` or a `--clip` (their lines and panics go to the console
alone) writes `ascmearc-<UTC>.log` (the last few kept) in `<data dir>/ascmearc/logs` (macOS
`~/Library/Application Support/ascmearc/logs`, Linux `~/.local/share/ascmearc/logs`, Windows
`%LOCALAPPDATA%\ascmearc\data\logs`). A panic writes `crash-<UTC>.txt` beside them and prints its
path; every panic is also an error line in the log. A thread that catches its own panic and goes on
(the surface's terrain worker, the music's helpers) leaves only that line. The
sound's panics end the sound for the run and write a report titled a problem report; the player
is told "a problem was reported", not that the game crashed. `ASCMEARC_CRASH_TEST=1 cargo run -p
ascmearc-app` panics on purpose. The files: `crates/ascmearc/src/logging.rs`; the host puts the
`tracing` lines into the file. The release `.exe` on Windows has no console (`windows_subsystem`), so
the log file is the only log there, and a capture tells nothing; a debug build keeps its console.
