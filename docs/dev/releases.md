# Releases, the web build, and logs

Developer notes for cutting a release, the web build and GitHub Pages, and the desktop logs and
crash reports (moved from CLAUDE.md, #1505). Keep it current with `.github/workflows/`,
`xtask/src/`, and `crates/ascmearc/src/logging.rs`, as CLAUDE.md says.


**Cut a release.** Make sure `main` is green and README's install command names the new tag (`--tag vX.Y.Z`; the wiki introduction's is generated from the workspace version, `xtask/src/wiki/install.rs`, so the workspace version must be the tag's), then tag and push the tag (for example
`v0.1.0`); the `Release` workflow does the rest. It builds Linux x86_64 (`.tar.gz`), Windows
x86_64 (`.zip`), macOS arm64 (`.zip` with an unsigned `Ascmearc.app` plus the bare binary; see
`release/`) and the web build (`.zip` to serve from any static host) and attaches them, with
generated notes, to a GitHub Release; `v0.x` tags are published as pre-releases. Run the workflow
by hand (Actions > Release > Run workflow) to get the archives as workflow artifacts without
publishing. Releases are the only place macOS and Windows runners are used. Every release
artifact is a plain build: the test world (the `showcase` feature, off by default) is never
in a release, and the workflow checks it (docs/dev/campaign.md, "The test world in release
builds").

**Licensing.** The project is GPL-3.0-only (`LICENSE`) with additional terms under the
license's section 7(b) (`NOTICE`: the author attribution kept in the material, and in the
Appropriate Legal Notices of works based on the game; a work that only uses a crate need not
show it), but for five libraries under `MIT OR Apache-2.0` (`ascmearc-fi`, `-lang`, `-music`, `-score`,
`-synth`: their own `license` in `Cargo.toml`, `LICENSE-MIT`, `LICENSE-APACHE`, and
`NOTICE-LIBRARIES`; README "Two licenses"). Every workspace member carries exact copies of its
license files and a `README.md` with its copyright, so a crate copied out of the repository
keeps them, and its root source file starts with a comment pointing at them. `cargo xtask
hygiene` checks it (`xtask/src/licence_files.rs`): a copy that differs from the root's or is
missing, a permissive crate with the GPL's `LICENSE` or missing from `NOTICE-LIBRARIES`, and a
permissive crate with a dependency or build dependency on a GPL member (a dev-dependency may be
one: `ascmearc-music`'s tests use `ascmearc-engine`, and the score and music tests read the
game's scores under `assets/music/`). After editing a root file, copy it again (`cp NOTICE
<crate>/`, `cp NOTICE-LIBRARIES <crate>/NOTICE`). The game shows the notices on its Credits
screen (`docs/dev/screens.md`, `ui/credits_screen.rs`), with the font's license and the
third-party notices; the release archives carry `LICENSE`, `NOTICE`, `NOTICE-LIBRARIES`,
`LICENSE-MIT`, `LICENSE-APACHE`, `THIRD_PARTY_LICENSES.html`, and `JuliaMono-OFL.txt`
(`.github/workflows/release.yml`, "Package"; the Pages site carries the same five licence files).

**Minimum Rust versions** (#2446). The game is built only with the pinned toolchain
(`rust-toolchain.toml`; the workspace's `rust-version`, which every other member inherits). The
five libraries declare their own `rust-version`, the oldest Rust they were measured to build on:

| Crate | `rust-version` | What sets it |
|---|---|---|
| `ascmearc-fi` | 1.85 | edition 2024 |
| `ascmearc-lang`, `-score` | 1.88 | `let` chains |
| `ascmearc-synth` | 1.88 | `let` chains, `as_chunks` on slices (and 1.87's `is_multiple_of`) |
| `ascmearc-music` | 1.88 | `let` chains |

`ascmearc-music` was at 1.99 while it named `ascmearc-score` through the workspace's entry with
`default-features = false`, which Cargo before 1.99 refuses when the workspace's entry leaves
default features on. Since #2445 it names score and synth as path dependencies without their
default features (the next paragraph), which Cargo 1.88 accepts: `cargo xtask msrv` builds it
there.

How it was measured (2026-12): each library as a path dependency of a package outside the
workspace, with the workspace's `Cargo.lock`: 1.87 fails (`let` chains, `as_chunks`), 1.88
builds, `ascmearc-fi` builds on 1.85. Every normal dependency's own `rust-version` is 1.85 or
older. The tests, in a copy of the workspace with the manifest change above: all five crates'
tests pass on 1.88 (synth's and music's golden hashes included); `proptest` 1.12, a
dev-dependency of all five, needs 1.88, so `ascmearc-fi`'s tests need more than its library.

**Updating `Cargo.lock`**: the resolver (`resolver = "3"`) prefers the versions that build on
the lowest `rust-version` in the workspace, the libraries' 1.85, so a plain `cargo update` holds
back or downgrades what only the game uses (`wgpu`, `image`, ...). Update with
`CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=allow cargo update`, then run `cargo xtask msrv`.

What keeps the numbers honest:

- clippy's `incompatible_msrv` (in clippy's `all` group, so CI's `-D warnings`) refuses a standard
  library item newer than the crate's `rust-version`, on the pinned toolchain. It does not see
  language features (`let` chains), manifest syntax, or a dependency's own `rust-version`.
- `cargo xtask msrv` (`docs/dev/cli.md`) builds each library on its declared toolchain and sees
  all of those. It is not in CI; run it after raising a dependency of a library in `Cargo.lock`,
  after using a language feature newer than a library's version, and after changing a library's
  manifest. A library whose code needs a newer Rust raises its `rust-version`, and the table above
  with it.
- `cargo test -p xtask` fails when a `MIT OR Apache-2.0` crate declares the workspace's
  `rust-version`, so a new library (or one that went back to `rust-version.workspace = true`)
  gets a measured version.

**Without the standard library** (#2445). The five libraries are `#![no_std]` with `alloc`
unless their default `std` feature is on (`#![cfg_attr(not(feature = "std"), no_std)]` and
`extern crate alloc` in each `src/lib.rs`): their code names `core::` and `alloc::`, never
`std::`, and their errors implement `core::error::Error`. What needs `std` sits behind it:
`ascmearc-music`'s `band` (threads); `TimedScore::shared` needs atomic pointers (`Arc`'s own
condition), not `std`. Each library's `std` turns on its dependencies' (`serde?/std`,
`toml?/std`, the sibling crates'), and it names its siblings and `serde`/`toml` without their
default features (`ascmearc-fi`'s workspace entry, path dependencies, version entries): the
workspace's entries keep their defaults, so the game's builds turn `std` on everywhere and their
feature sets are unchanged but for `std` itself and `serde`'s `alloc`. `Fixed::from_toml` rounds
without `f64::round` (a cast and its exact remainder; a property test holds it to
`f64::round`). `cargo xtask no-std` (`docs/dev/cli.md`) builds each library with no default
features, and with every feature but `std`, for `thumbv7em-none-eabihf`, a target with no
`std` at all (on `wasm32-unknown-unknown` a dependency that needs `std` would still build).
Everything but `ascmearc-lang`'s `toml` builds for `thumbv6m-none-eabi` too, which has no
atomics (`toml` needs `Arc`). CI's `wasm32 check` job runs clippy on the same two passes
(`.github/workflows/ci.yml`, without building xtask: keep its crate and feature lists in step).
`cargo test -p xtask` fails when a library lacks the default `std` feature or the `no_std` line.

**The app icon in a release** (`docs/dev/icon.md`): no icon file is committed, each is drawn
where it is needed. The Windows `.exe` embeds its `.ico` at build time (`crates/ascmearc-app/build.rs`,
on the Windows runner). The macOS job runs `cargo xtask mac-app --version V --out DIR`, which
assembles `Ascmearc.app` with `AppIcon.icns` in `Contents/Resources` (`CFBundleIconFile` in
`release/Info.plist.in`); run it locally after `cargo build --release -p ascmearc-app` to look at
the bundle in Finder. The Linux job runs `cargo xtask icon` and ships its `linux/share/` as
the tarball's `share/` (a desktop entry with `Exec=ascmearc` and the `hicolor` icons, for a
packager); a player runs `ascmearc --install-desktop-entry` instead (`release/README.txt`
says so), which Wayland desktops need to show the icon at all. The web build's favicons are
written by `cargo xtask web`.

**Web build** (wasm32 + WebGPU; all content is embedded, nothing on the startup path may touch
`std::fs`): one-time setup is `rustup target add wasm32-unknown-unknown` and
`cargo install wasm-bindgen-cli --version <X> --locked`, where `<X>` is the `wasm-bindgen` version
in `Cargo.lock` (the CLI must match exactly; `cargo xtask web` checks it and prints the command).
Then `cargo xtask web` builds `target/web/` without the test world (the plain default;
it fails if the wasm embeds it) with the size-tuned `[profile.web]` (opt-level `s`, fat LTO,
1 codegen unit, `panic = "abort"`), with the cut-down font (the `font-subset` feature: the
build script of ascmearc-assets subsets JuliaMono to the characters the game uses, 3.1 MB less;
docs/dev/rendering.md "The font") and the music packed at build time (the `packed-music`
feature: the build script compiles and packs `assets/music/`, so the page's content load
compiles no piece; docs/dev/music.md "Packed at build time"), and then runs binaryen's `wasm-opt -Oz` (`brew install binaryen`;
locally optional with a warning, required on CI, which installs a pinned binaryen 133 release — not Ubuntu's older apt package, whose `wasm-opt` exported the wrong table as `__wbindgen_externrefs` so the page could not start; `cargo xtask web` now checks that table, `xtask/src/wasm_check.rs`). Sizes (`ascmearc_bg.wasm`): 45.9 MB raw / 10.1 MB gzip / 5.9 MB brotli
before, 20.8 MB / 6.8 MB / 4.6 MB after; by v0.18.0 30.4 MB / 9.8 MB / 6.6 MB, and 27.3 MB /
8.4 MB / 5.4 MB with the font subset (#1719; Cloudflare Pages takes at most 25 MiB a file). Do not give wasm-opt `-all`: it emits compact imports
that Chromium rejects. After changing the web build run `cargo xtask web-smoke` and read the
screenshot (the Playwright Chromium under `~/Library/Caches/ms-playwright` works with
`--use-angle=metal`). The output is `target/web/` (`index.html` from `web/`, `ascmearc.js`,
`ascmearc_bg.wasm`, the sound's `audio.wasm` with `audio.js`, `audio-worker.js`, and
`audio-processor.js` (docs/dev/client.md "The web's output"), and the page's icons, `favicon.ico`, `favicon-32.png`, `favicon-192.png`,
`apple-touch-icon.png`, drawn by `xtask/src/icon.rs`). Serve it with `python3 -m http.server --directory target/web 8080` and open
http://localhost:8080 in a WebGPU browser. CI builds it on pushes to `main` (artifact
`ascmearc-web`), and the `web-smoke` job then plays it (#2234): `xtask/web-smoke.mjs` in the
runner's Google Chrome, WebGPU on SwiftShader (the runner has no GPU), the same command
`cargo xtask web-smoke` runs (the script serves the build itself, `node:http`), without building xtask. It is
non-blocking for now (`continue-on-error`, not a required check; never on PRs) and uploads the
screenshot, the browser's log, Chromium's own output (`web-smoke-chromium.log`), and the
script's output as the artifact `web-smoke`. The same
job then builds and drives the engine's web host (`cargo xtask engine-web`, then
`xtask/engine-web-smoke.mjs`; docs/dev/cli.md), whether or not the game's run passed, and
uploads its files in the same artifact. There is no command line on the web, so `cli.rs` uses the defaults.

**The web build is the client on the engine's web host** (docs/dev/client.md "The crates",
with its sizes: 18.1 MB, 5.8 MB gzipped; the sizes above, up to v0.25, are of the build on the
engine the game used before, #2227).

**GitHub Pages** (https://ascmearc.com/): the `web` job of the `Release` workflow also
uploads `target/web` plus `LICENSE`, `NOTICE`, `NOTICE-LIBRARIES`, `LICENSE-MIT`, and
`LICENSE-APACHE` as the Pages artifact, and the `pages` job (`environment:
github-pages`) deploys it on every `v*` tag; a manual run deploys only with the `publish_pages`
input ticked. The page is `web/index.html` (inline, no external requests, relative asset paths so
it works under any path), and states the version it is for (header, tab title, loading message, footer); every `v*` tag redeploys it, so it always names the latest release: top bar with links, the canvas in `#stage` (the page's CSS sizes it to that container, and the engine's web host draws at the size it is given), fullscreen on `#stage`, a hint footer.
`cargo xtask web` replaces `@VERSION@` in the page with the workspace version (as
`release/Info.plist.in` does in the macOS bundle). Keep the canvas id `ascmearc-canvas` (the page's
start names it, `crates/ascmearc-app/src/page.rs`).

**Logs and crash reports** (desktop only): each run writes `ascmearc-<UTC>.log` (last 5 kept) in
`<data dir>/ascmearc/logs` (macOS `~/Library/Application Support/ascmearc/logs`, Linux
`~/.local/share/ascmearc/logs`, Windows `%LOCALAPPDATA%\ascmearc\data\logs`). A panic writes
`crash-<UTC>.txt` (version, OS, backtrace, last log lines; last 10 kept; a second one in the same
second is `crash-<UTC>-2.txt`) next to them and prints
its path. Every panic is also an error line in the log, with its message and its thread. A panic
on a thread that catches its own and goes on (the surface's terrain worker, the music's helpers;
#3232) is only that line. The sound's panics (the set-up thread's, the mixer's on the audio
device's thread) are caught as well, but end the sound for the run (#3242; `docs/dev/client.md`
"The desktop's output"), so they still write a report, titled a problem report, and the player is
told "a problem was reported", not that the game crashed (#3251). The hook knows them by thread
(`survives_with_report`): `audio-setup`, cpal's `cpal_alsa_out` and `cpal_wasapi_out`, and an
unnamed thread (CoreAudio's on macOS). `ASCMEARC_CRASH_TEST=1 cargo run -p ascmearc-app` triggers a deliberate panic to test this.
Code: `crates/ascmearc/src/logging.rs` (the files, the crash report); the lines are written with
`tracing` and put into the file by the host (`crates/ascmearc-engine/src/host/log.rs`;
`docs/dev/client.md` "The client's life").
