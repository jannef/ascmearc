# The engine as crates: no engine features (crate split, step 2)

**Approved** by the owner (2026-12-16: "go with recommendations in split step 2"), for #3530. Step 1 (#3531) split the client library
(`ascmearc`) from the game's binary (`ascmearc-app`); the terminal client (#3384) then showed
what a host with no window needs of the engine. This splits `ascmearc-engine`'s features into
crates, so no engine feature is left and the compiler, not a source test, keeps a host to the
parts it uses. No behaviour change in the split itself (§6, PR A).

## 1. Today

One crate, `crates/ascmearc-engine`, with six features (`Cargo.toml`): `renderer`, `host`
(implies `renderer`), `audio`, `audio-output`, `audio-device`, `audio-web` (implies `host`).
What each user turns on, from `cargo tree -f '{p} [{f}]'` on `main`:

| Root | Engine features it builds |
|---|---|
| `ascmearc` (the client, alone) | none |
| `ascmearc-worklet` (alone) | `audio` |
| `ascmearc-tui`, `xtask` | `audio`, `audio-output`, `audio-device` |
| `ascmearc-app` (desktop), the workspace | all but `audio-web` |
| `ascmearc-app` (wasm32) | `host`, `audio-web` |
| the engine's own tests (its dev-dependency on itself) | `audio-output`, `host`, `renderer` |

The ties between the parts (`grep crate::` in `src/`):

| Part | Lines (code / tests) | Uses |
|---|---|---|
| `frontend/` (the seam) | 2,982 / 0 | `std` only (a source test, `frontend/mod.rs`, keeps it so) |
| `renderer/` + its WGSL | 5,701 / 5,680 | the seam's public items only |
| `audio/` (mixer, output, devices) + `sound.rs` | 5,754 + 86 / 5,316 | the seam; the output uses the mixer's `pub(super)` items (`mix::BLOCK`, `slots::Start`) |
| `host/` | 2,548 / in-file | the seam; the renderer's public `Gpu`, `Renderer`, `Offscreen`, `OFFSCREEN_FORMAT`; `audio::{Feed, wire}` (`web_sound.rs`); `sound::Sound`; in tests `renderer::test_gpu::shared` and `renderer::tests::frame` |
| `host/pump.rs`, `host/interrupt.rs`, `App`, `Exit` | 597 + 107 + 124 | the seam; `ctrlc`, `signal-hook` |
| `reference_tests.rs` | 0 / 1,274 | the seam's particle reference; the renderer's particle tests use its rows |

The costs of features:

- **The client is compiled once per engine variant.** A crate's build is keyed by its
  dependencies' features, so after a change to the client or anything under it, `cargo dev`,
  `cargo dev-tui`, and `cargo test -p ascmearc` each compile their own copy of the client
  (77,700 lines outside tests) and of the engine (computed from Cargo's rules and the table
  above; not measured). The workspace build and CI build one.
- **The terminal cannot reach the shared loop.** `pump` and `interrupt` sit in `host`, which is
  winit and wgpu, so `ascmearc-tui` keeps its own loop, `MAX_DT`, `MAX_WAIT`, and signal flags
  (`crates/ascmearc-tui/src/host/mod.rs`, `host/signals.rs`); #3540 had to move `Sound` out of
  `host` into `sound.rs`, behind `cfg(any(feature = "host", feature = "audio-device"))`.
- **Two source tests stand in for the compiler**: the seam's `std`-only test
  (`frontend/mod.rs`) and the terminal's "names no `ascmearc_engine::host` or `renderer`" test
  (`crates/ascmearc-tui/src/host/mod.rs`).

## 2. The crates

Five crates from one. All keep the path layout `crates/<name>/src/`, the files moved whole
(`git mv`), so rename detection follows them.

| Crate | What goes in it | Its dependencies |
|---|---|---|
| **`ascmearc-engine`** (the seam) | today's `frontend/`, flattened: its `lib.rs` is `frontend/mod.rs` (`ascmearc_engine::Frame`); the client keeps `pub use ascmearc_engine as frontend`, so its 203 `frontend::` paths stay | none |
| **`ascmearc-pump`** (the loop every host shares) | `App`, `Exit`, `pump.rs` (`Pump`, `MAX_DT`, `MAX_WAIT`, `EARLY`), `interrupt.rs` | the seam; not wasm32: `ctrlc`; unix: `signal-hook` |
| **`ascmearc-render`** | `renderer/` with its WGSL, the shader validation (`naga`, dev), and `reference_tests.rs` (it tests the seam's public `particles::evaluate`, and the renderer's particle tests use its rows) | the seam, `wgpu` (pinned, per target as now), `tracing`; wasm32: `web-time` |
| **`ascmearc-audio`** | `audio/` (the mixer everywhere; the output, `priority`, and `device/` not on wasm32) and `sound.rs` (the desktop hosts' `Sound`, not on wasm32); `tests/audio_*.rs` | the seam, `libm`; not wasm32: `rtrb`, `cpal`, `tracing`; macOS: `objc2-core-audio` |
| **`ascmearc-host`** (window, capture, page) | `window.rs`, `headless.rs`, `surface.rs`, `keys.rs`, `events.rs`, `log.rs`, `dock.rs`, `web.rs`, `web_sound.rs`; `examples/web-host.*` | the seam, pump, render, audio; `winit`, `tracing-subscriber`; not wasm32: `image`; macOS: `objc2*`; wasm32: `wasm-bindgen*`, `web-sys`, `tracing-wasm`, `console_error_panic_hook`, `web-time` |

Why not more:

- **The mixer and the desktop output stay one crate.** The output uses the mixer's
  `pub(super)` items; a crate between them would widen them to `pub`. The web needs no
  feature for it: the output and devices are `cfg(not(target_arch = "wasm32"))`, so the
  worklet (wasm32) builds the mixer alone, as it does now.
- **The pump is its own crate, not part of the seam**, because the interrupt needs `ctrlc`
  and `signal-hook` and the seam has no dependencies.
- **`audio-web` goes**: `web_sound.rs` is always built for wasm32 and runs when the client's
  `App::sound` gives a maker, which is what the feature's users do now.

```
                     ascmearc-engine (the seam, no dependencies)
            ┌──────────────┬──────┴─────────┬──────────────────┐
     ascmearc-pump   ascmearc-render   ascmearc-audio          │
            └──────────────┼────────────────┘                  │
                     ascmearc-host                             │
                           │                                   │
 ascmearc-app ─────────────┘        ascmearc (client) ─────────┘
 ascmearc-tui → engine, audio, pump (PR B)
 ascmearc-worklet, xtask → engine, audio
```

**Features left in the engine's crates: none.** Only target tables (`wasm32`, `unix`,
`macos`, `windows`) remain, as the platforms need. `ascmearc-app` depends on `ascmearc-host`
with no features and needs no target table of its own for the engine.

**Lints.** Today's whole engine restates the workspace lints with `unsafe_code = "deny"` for
three files. After the split only `ascmearc-host` (`dock.rs`) and `ascmearc-audio`
(`device/positions.rs`, `priority.rs`) restate them; the seam, the pump, and the renderer take
`[lints] workspace = true`, so `unsafe_code` is `forbid` there.

**The tests across crates** (no production code changes for them):

- The renderer's `test_gpu` (58 lines: the one shared headless device and its
  `ASCMEARC_GPU_TESTS=required` rule) becomes `pub mod test_gpu` of `ascmearc-render`, so the
  host's capture tests share it instead of copying it.
- `renderer::tests::frame` (about 30 lines, a frame with a 4×2 atlas) is copied into
  `headless.rs`'s tests.
- The two source tests of §1 are deleted: a crate with no dependencies can name only `std`,
  and `ascmearc-tui` does not depend on `ascmearc-host` or `ascmearc-render`.

## 3. Licences

All five stay **GPL-3.0-only** (the workspace's `license`), as the engine is today; each carries
`LICENSE`, `NOTICE`, and a `README.md` (`xtask/src/licence_files.rs`, checked by `cargo xtask
hygiene`). The five `MIT OR Apache-2.0` libraries (`fi`, `lang`, `score`, `music`, `synth`) depend
on no engine crate, so nothing changes for them: `cargo xtask msrv` and `cargo xtask no-std` pick
crates by that licence and see the same five. The third-party graph is the same packages, so
`cargo deny` and `cargo xtask licenses` (THIRD_PARTY_LICENSES) change by nothing but the five
workspace names.

## 4. The web build and `ascmearc-worklet`

- The page: `ascmearc-app` on wasm32 depends on `ascmearc-host`, which on wasm32 builds
  `web.rs`, `web_sound.rs`, the renderer with WebGPU, the pump without the interrupt, and the
  mixer. `cargo xtask web` is unchanged.
- The worklet depends on `ascmearc-engine` and `ascmearc-audio`; for wasm32 it gets the mixer
  only (the target table above), so `audio.wasm` is the same code. CI still lints it alone (its
  reason is synth, sfx, and music's `serde`, not the engine).
- **The engine's web-host example** (`examples/web-host.rs`, to `ascmearc-host`): with
  `web_sound.rs` always built, the module imports `./audio.js`, so `cargo xtask engine-web`
  (`xtask/src/engine_web.rs`) copies `crates/ascmearc-worklet/js/audio.js` into `target/engine-web` beside the example's
  page. The example makes no sound, so the script is loaded and never called.

## 5. What the terminal client reuses

After PR A, `ascmearc-tui` depends on `ascmearc-engine` (the seam), `ascmearc-audio` (`Sound`),
and `ascmearc-shade`; `cargo tree -p ascmearc-tui` has no winit or wgpu, by construction.

PR B moves it onto the shared loop, deleting its own:

| The terminal's own (today) | Replaced by |
|---|---|
| `MAX_DT`, `MAX_WAIT` copies and the `wait`/`last` timing in `run_entered` | `ascmearc_pump::Pump` (`frame`, `rest`, `resized`, `key`, `close_requested`, `may_draw`): the same drift correction (#2617) and "draw nothing before the first `Resized`" rule as the window |
| `host/signals.rs` (SIGTERM, SIGHUP, SIGINT via `signal-hook`) | `ascmearc_pump::interrupt::Interrupt`, with **SIGHUP added** for every host (question 1) |
| its exit code arithmetic | `Exit::code` |
| the client as a closure | `App` for the client, as `crates/ascmearc-app/src/desktop.rs` does |

Kept as the terminal's: raw mode and its restore, the key reader thread, the "terminal gone"
exit (129), and its file-only log (`main.rs`). One difference it takes on: a second signal of a
kind ends the process at once (`interrupt.rs`), without restoring the terminal, as a `kill -9`
would. It needs a signal from outside twice, since Ctrl+C in raw mode is a key. SIGHUP is the
exception (as built): a hangup can deliver two (the terminal's, then the shell's), so a second
one never ends the process before the client has saved.

## 6. The migration

| PR | What | Size | Checks |
|---|---|---|---|
| **A: the split** (one PR: "A migration lands in one PR") | the five crates, the moves, every engine feature deleted, `crate::frontend::` → `ascmearc_engine::` (89 places) and `crate::{renderer, audio, sound}` → the crates (about 20), `audio-web`'s gates removed, the users' `Cargo.toml`s, the two source tests deleted, `test_gpu` public, the docs and the CI line (§7) | about 29,000 lines renamed whole; about 300 to 500 edited (guessed) | green CI; on Linux and Mac `cargo build --workspace`, the full test run, the engine's drawing tests (`-p ascmearc-render`), `cargo xtask web` + `web-smoke`, `engine-web`, a capture looked at; measured once at the end (§8) |
| **B: the terminal on the shared loop** (#3384's follow-up) | §5's table; test first: the Interrupt's SIGHUP flag, and the terminal drawing nothing before its first `Resized` | about −80 lines in the terminal, +5 in `interrupt.rs` (guessed) | the terminal's tests; a run in a terminal by the owner (it needs a real terminal). **Built**: SIGTERM, SIGHUP, and a closed terminal checked in a pseudo-terminal (exit 143, 129, 129, saved); the test first is the real SIGHUP in a child process |

No open PR touches `crates/ascmearc-engine` today (`gh pr list`); PR A lands best between the
renderer PRs of the GPU visual redo, since it moves every renderer file. A branch made before it
takes it with `git merge origin/main`: the moved files are renames, which Git follows.

## 7. Checks and commands that change

| Where | Today | After |
|---|---|---|
| CI `wasm32 check` (`.github/workflows/ci.yml`) | `--package ascmearc-engine --features host --example web-host` | `--package ascmearc-host --example web-host` (PR A edits this one line under `.github/`) |
| The engine's drawing tests (CLAUDE.md "Verification", `docs/dev/golden.md`) | `cargo test -p ascmearc-engine --lib -- --ignored --skip particle_stress` | `cargo test -p ascmearc-render --lib -- --ignored --skip particle_stress`, and `-p ascmearc-host` for the capture loop's |
| `xtask/src/docs_check.rs` `CRATES` | `ascmearc_engine` | and `ascmearc_pump`, `ascmearc_render`, `ascmearc_audio`, `ascmearc_host` |
| `xtask/src/engine_web.rs` | `--package ascmearc-engine --features host` | `--package ascmearc-host`; copies `audio.js` (§4) |
| xtask's own dependency | `ascmearc-engine` with `audio-device` | `ascmearc-audio` (and the seam) |
| `msrv`, `no-std`, `deny`, licences, `affected-crates.sh` | | unchanged (§3; the PR set comes from `cargo metadata`) |
| Docs | | CLAUDE.md "Architecture" (one line per crate), `docs/dev/client.md` ("The shape", "The crates", the host's and renderer's paths), `docs/design/tui-client.md` §2's note, `README.md`'s engine line, the agent briefs' "`crates/ascmearc-engine`"; `cargo xtask docs-check` finds the rest |

## 8. Compile time and size

| What | Expected | How known |
|---|---|---|
| An edit under the client, then `cargo dev`, `cargo dev-tui`, `cargo test -p ascmearc` | the client compiled once instead of up to three times | computed (Cargo's rules, §1's table) |
| Its saving per extra command | 20 to 40 s of a dev build | guessed |
| Clean workspace build | the same, a few seconds less: render, audio, and host compile side by side instead of one crate in series | guessed |
| `cargo test -p ascmearc-worklet` alone | a little more: natively it now builds the output and `cpal` | computed (the target table) |
| Release binary, `ascmearc_bg.wasm` | the same within about 0.5 %: the same code, and thin LTO (release) or fat LTO (web) inlines across crates | guessed; PR A measures both, before and after |
| Third-party packages | the same | computed (`cargo tree`) |

## Decided (the owner, 2026-12-16: the recommendations)

1. **SIGHUP for every host, the window included**, in PR B: the shared interrupt gains SIGHUP,
   so a window game started from a terminal saves when that terminal closes, as the terminal
   client does.
2. **The seam keeps the name `ascmearc-engine`**; the five crates together are "the engine".
3. **It lands in 0.29.1**, between the renderer PRs of the GPU visual redo.
4. **PR A's one line under `.github/`** (§7: the wasm32 web-host clippy becomes `--package
   ascmearc-host --example web-host`) is approved with this design.
