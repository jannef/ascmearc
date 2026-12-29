# CLAUDE.md — working on Ascmearc

Ascmearc is a GPU-rendered ASCII roguelike in Rust, on its own small wgpu engine. **`specification.md` is the design
document** for what to build (an index over `spec/`); this file is about *how* to work on it, and
`docs/dev/` holds the notes per subsystem (index: `docs/dev/README.md`). Each kind of fact has one
home and the others link to it (`docs/dev/merging.md` "One home per fact").

## Toolchain

Rust is pinned in `rust-toolchain.toml`; cargo is in `~/.cargo/bin` (in a fresh shell, `source
~/.cargo/env`, or `~/.cargo/env.fish` in fish).

## Commands

| Task | Command |
|---|---|
| Build everything | `cargo build --workspace` |
| Run the game | `cargo dev` (with the test world; plain `cargo run -p ascmearc-app` is the release build). **It opens a window unless `--capture` is given** |
| Run the headless CLI | `cargo dev-cli --help` (with the test world) |
| Tests | `cargo test --workspace` |
| Lint | `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Rustdoc (its links resolve; private items too, the docs are the developers') | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items` |
| WASM check | `cargo clippy -p ascmearc -p ascmearc-app -p ascmearc-simulation --target wasm32-unknown-unknown -- -D warnings`, then `cargo clippy -p ascmearc-worklet --target wasm32-unknown-unknown -- -D warnings` alone (CI's `wasm32 check`) |
| Dependency audit | `cargo deny --all-features check` |
| Screenshot smoke test | `cargo xtask smoke` |
| Balance probes (a local report, never in CI) | `cargo run --release -p xtask -- balance` (`--seeds N`, `--only TEXT`, `--strict`; `docs/dev/balance.md`) |
| Train a cave style's weights | `cargo run --release -p xtask -- style ID` (`--gens N`; `xtask/src/style.rs`) |
| Short GIF for a PR | `cargo xtask clip --scenario arena --actions "effect:fireball@30,14" -o target/x.gif` (`--strip N`: a PNG of N frames too; `--keep-frames DIR`) |
| Pictures on a PR | `cargo xtask pr-assets push <BRANCH or PR> FILE... [--table BEFORE AFTER]` prints the markdown; `prune` (`--yes`) deletes merged PRs' branches (`docs/dev/golden.md`) |
| Web build | `cargo xtask web` (without the test world; "Releases, web build, logs") |
| Release configuration | `cargo build -p ascmearc-app -p ascmearc-cli` (the plain build: the test world, the `showcase` feature, is opt-in) |
| The app icon's files | `cargo xtask icon` (into `target/icon/`: read `sheet.png` after changing `assets/icon.toml`; `cargo xtask mac-app` for the macOS bundle; `crates/ascmearc-icon/src/lib.rs`) |
| Check the docs' code paths | `cargo xtask docs-check` |
| No conflict markers or backup files | `cargo xtask hygiene` |
| Check the language files | `cargo xtask lang` (`--stamp CODE` writes the `of` hashes; `--forms fi [WORD...]` prints Finnish forms for review, `--suggest fi <kotus.xml>` Kotus classes; `docs/dev/localization.md`) |
| Third-party notices | `cargo xtask licenses`. **Run it after changing dependencies** |
| The libraries' minimum Rust | `cargo xtask msrv` (each `MIT OR Apache-2.0` crate on its `rust-version`; `--install`; `docs/dev/releases.md` "Minimum Rust versions") |
| The libraries without `std` | `cargo xtask no-std` (`--install` adds the `thumbv7em-none-eabihf` target; `docs/dev/releases.md`) |
| Player wiki tables | `cargo xtask wiki`, `--build`, `--check-links` (`docs/dev/wiki.md`) |
| Render sounds | `cargo xtask sfx [ID...]` (WAVs into `target/sfx/`; `--sheet`, `--board`, `--check`, `--map`, `--from PATH`; `docs/dev/cli.md`) |
| Listen to finished sound, mark its faults, trace what made them | `cargo scope FILE...`, `--piece ID`, `--hidden` (a window on the desktop, for the owner; `--picture PNG` and `--trace` open none; `docs/dev/cli.md`) |
| Golden screenshots | `cargo xtask golden` (a local tool, not in CI; authoritative on Linux with lavapipe only), `--local`, `--update` (`docs/dev/golden.md`) |
| Benchmarks, web and window smoke tests, the engine's web host, fuzzing the ABC parser | `docs/dev/cli.md` |

Each row in detail: `docs/dev/cli.md` "`cargo xtask` commands in detail".

**The CLI reference is `docs/dev/cli.md`**: every game flag (`--scenario` names, `--screen`
names, the capture and dev flags), `ascmearc-cli`'s commands, the replay format, the dump layers,
and the action text syntax. Read it before scripting a run; add to it when you add a flag, a
screen, a scenario, a dump layer, or an action. For example:

- `cargo dev --scenario showcase --scale 1 --freeze-time 1 --capture target/shot.png`
  starts a run, renders it offscreen, and exits.
- `cargo dev-cli dump --scenario showcase --actions "move:N wait" --layers view,fov,memory` prints
  the simulation as text; `replay --create` and `replay --verify` check determinism.
- Action text is whitespace-separated `verb:args` words: `move:N open:E pickup:a fire:12,5 wait*10`.

## Architecture

```
crates/ascmearc-fi     plain Rust, no dependency: Finnish nominal inflection by Kotus class, a typed API (Word, Case, Number, Possessive); lang's `fi` uses it (docs/dev/localization.md)
crates/ascmearc-floors plain Rust, no dependency: positions and grids, and the pure part of the map generators, rooms pushed apart, corridors, loops, caves and their styles, noise, grid searches (docs/dev/mapgen.md)
crates/ascmearc-lang   plain Rust below core: the message model, templates, renderer, morphology (docs/dev/localization.md)
crates/ascmearc-score  plain Rust, no dependency, no floats: scores, ABC 2.1 text to an event list, and its MIDI export (docs/dev/music.md; sfx's music loader and xtask use it)
crates/ascmearc-music  plain Rust between score and synth: a piece packed, timed for a rate, and walked into the player (docs/dev/music.md; used by sfx, the client's audio, the worklet, and xtask)
crates/ascmearc-neural plain Rust, only `libm`: small neural networks for sound made as it is heard, the same bits everywhere (its crate docs)
crates/ascmearc-synth  plain Rust, only `libm`: the synthesiser, a sound as numbers in and samples out, the same bits everywhere (docs/design/audio.md; sfx loads the sound files into its types, xtask renders them)
crates/ascmearc-sfx    the game's side of a sound on the synth: its place in the mix (category, priority, ...), the sound files' and the music's loaders, the event map, and the sound set the host's set-up thread renders (docs/dev/audio.md)
crates/ascmearc-simulation plain Rust, no engine, deterministic simulation; takes its content as input
crates/ascmearc-assets the content under assets/ embedded for the binaries (#1587)
crates/ascmearc-cli    headless dev tool on top of core (no engine, no window)
crates/ascmearc-icon   the app icon's one generator (its crate docs): nothing of the game
crates/ascmearc-engine the engine's seam: what the client and a host share, std alone, no dependency (docs/dev/client.md)
crates/ascmearc-pump   the engine's loop every host shares: `App`, `Exit`, the frame's time and input, the signals
crates/ascmearc-render the engine's wgpu renderer and its WGSL shaders
crates/ascmearc-audio  the engine's sound: the mixer (alone for wasm32), and off the web the desktop's output on cpal
crates/ascmearc-host   the engine's host: the winit window, the capture, the page (on the four above)
crates/ascmearc-worklet the web's audio module, `audio.wasm`: the engine's mixer and the synth for the page's worker and AudioWorklet (docs/dev/client.md "The web's output")
crates/ascmearc        the client, a library on the engine's seam alone (input, UI, effects, saves, what to draw): no window, no GPU
crates/ascmearc-app    the game: the client on the engine's host (window or canvas, wgpu, the sound device), its binary `ascmearc`
crates/ascmearc-tui    the game in a terminal: the client on a host of character cells (crossterm), no window, no GPU (docs/dev/client.md "The terminal host")
crates/workspace-hack no code: pins features so every member shares one ascmearc-simulation build (docs/dev/merging.md)
crates/ascmearc-scope  a developer's window on finished sound: listen, compare tracks, mark faults, trace what made them (its crate docs); in no release
xtask                 dev tasks: captures, goldens, web build, wiki, docs-check, generators, benchmarks
assets                fonts, data definitions, vaults, campaigns (each a world: levels, scenarios, ...), the icon's numbers
```

`docs/dev/` holds only what the code cannot say: invariants that span modules, the chokepoints
a change must go through, owner decisions, and how-tos (index in `docs/dev/README.md`; nothing
about one subsystem goes in this file). Read the area file your task touches. **Edit a doc only
when a rule, chokepoint, decision, or command changes, never to describe code you wrote** (that
goes in the module's `//!` or the item's `///`) and never to record what a PR did (that is the
PR). Most PRs change no doc. Each file stays under 400 lines; `cargo xtask hygiene` checks it.
`docs/dev/merging.md` is the merging playbook.

Hard rules:
- `ascmearc-simulation` never depends on the engine, a window, or the GPU, never reads wall-clock time, and never does
  platform I/O inside the rules. Iteration order in core must be deterministic (no `HashMap`
  iteration).
- Rendering, UI, and dumps read the per-turn **perception snapshot**, never ground truth; only drawing
  the causes of effects on seen cells may read the true level.
  Every realistic effect on a seen cell shows, whatever its cause; a leak is only an unseen thing
  drawn, named, or a hidden number shown (`spec/04-perception.md` "The perception snapshot").
  The only other exception is an explicit dev "reveal" mode.
- Gameplay outcomes never depend on frame rate, animation, or visual randomness.
- Player text lives in `assets/lang/` (messages, UI text, lines of data), never as English in
  code; text no language translates carries a `// lang: <kind>` mark, which `cargo xtask lang
  --check` enforces (`docs/dev/localization.md` "Language-neutral text"). Finnish is complete:
  English a PR adds or rewords is translated into `assets/lang/fi/` in the same PR (CI runs
  `cargo xtask lang --check --strict fi`; the showcase stays English).
- Only play-context (gameplay) commands are rebindable: a `KeyCommand` in `input::Context::Play`,
  rebindable in Controls and listed by `?`. The keys of menus, menu lists (rows named by letters
  and digits, paging, confirm and cancel inside lists), screens, info pages, prompts, dialogs,
  text fields, and the targeting mode are FIXED, never rebindable (owner, 2026-10-26: "do not
  fucking make menus rebindable. that just gets too messy"; "at least menu lists like that. it
  just won't work"). New ones are plain fixed keys in their screen or input-mode code, named in
  the screen's hint line; add no `KeyCommand` or `Context` entry for them.
  The back-style ones (`Back`, `TextBack`, `MoreSkip`, `PrevPage`,
  `PrevTarget`, unbound) stay exactly as they are (owner, #644).
- Abilities (racial, class, skill, weapon skill and style, item; #156) register in
  `ascmearc_simulation::ability`, the one registry, and are used from the one abilities menu (`a`):
  never a default key of their own (an ability's own `KeyCommand` stays unbound by default,
  `settings/keys.rs::UNBOUND`, and Controls lists it last, `ABILITY_KEYS`). Basic commands keep their keys (`docs/dev/screens.md`).
- Keep modules small with clear responsibilities. No speculative abstractions, no premature
  optimization.

## Wiki

`wiki/` is the player wiki (rules and world facts for players, not developer notes), published at
https://ascmearc.com/wiki/. Facts that live in data, and exact numbers the game keeps vague, are
generated tables (`xtask/src/wiki/`). How it is built and laid out: `docs/dev/wiki.md`.

**Wiki prose is written for players** (#1172): plain words, short sentences and paragraphs, the
question a player would ask answered first; no developer terms (modules, fields, ids the player
never sees) and no padded register (stacked hedges, empty summaries, a heading that restates the
page). The numbers stay exact.

**Tables a human can read** (#1586): a short plain introduction above each big table, at most 5
columns where practical, no code in cells (`docs/dev/wiki.md` "Tables").

**The game is vague, the wiki is accurate** (the owner, 2026-10-20): in the game, hidden numbers
stay hidden and effects are told in words (the perception rules above are unchanged), but the
wiki states the truth exactly. The game is open source, so the truth is one look at the sources
away, and the wiki is also where facts are inspected during development.

**Wiki prose links its terms once per section** (the owner, #1609): new or edited wiki prose
links each mechanic or keyword at its first mention in a section to the section that explains it
(`wiki/TERMS.md`, the term map, says where; generated tables anchor every row,
`status-list.md#status-staggered`), and not again in that section; CI checks the links
(`cargo xtask wiki --check-links`).

**Worked examples are tested**: the `> **Example: ...**` boxes are checked by `cargo test -p
xtask`; a tuning change that moves one fails there: fix the box (`docs/dev/wiki.md`).

**A PR that changes gameplay mechanics or world facts updates the wiki in the same PR**: edit the
page, and generate a table in `xtask/src/wiki/` if the fact lives in data. Run `cargo xtask wiki`
after changing content.

## Verification

A successful compile does not verify anything visual. Before opening a PR:
1. `cargo fmt`, clippy with `-D warnings` and the tests **of what you changed** (the crate, in core the
   modules; CI runs the whole suite: the owner, 2026-12-22), `cargo xtask
   docs-check` (every code path named in CLAUDE.md, `spec/`, and `docs/dev/` exists: run it after
   moving a file), and `cargo xtask hygiene` (no conflict markers or backup files committed); `cargo xtask wiki --check-links` when `wiki/` or `xtask/src/wiki/` changed.
2. Simulation changes: add or update unit, property, or snapshot tests in `ascmearc-simulation` (its
   shared helpers, `crate::test_support`: the built-in content, `world`, `run`, the message readers)
   (`insta` snapshots live in `crates/ascmearc-simulation/src/snapshots/`, `src/dump/snapshots/`,
   `src/mapgen/snapshots/`, and `src/mapgen/local/snapshots/`, the screens' in
   `crates/ascmearc/src/ui/snapshots/`; review with `cargo insta review` or `INSTA_UPDATE=always`,
   and read the diff). Look at the result with `cargo dev-cli dump` (or `gen` for a generated
   level), and check determinism with `replay --create` then `replay --verify`.
3. Rendering changes: capture a screenshot with `--capture` and **look at it** (read the PNG).
   UI changes (screens, prompts, the message line, the status bar): add or update a case in
   `crates/ascmearc/src/ui/screen_snapshots.rs` and read the text diff.
   Renderer changes: run the engine's drawing tests, which CI skips (`cargo test -p
   ascmearc-render -p ascmearc-host --lib -- --ignored --skip particle_stress`, `docs/dev/golden.md` "Renderer tests"); `cargo xtask
   golden` (`--local` on macOS) is a local tool for checking a visual change by hand, not a CI
   check. Golden images are updated deliberately, never to make a failing check pass.
4. Note in the PR what you verified and how.

## Workflow

- Work is tracked in GitHub issues under milestones (and Housekeeping); use the `gh` CLI.
- One branch and PR per issue (or a tight group of related issues); reference issues with
  `Closes #N`. CI must be green before a squash merge into `main`.
- CI runs on Linux only (`.github/workflows/ci.yml`): Linux (fmt, clippy, rustdoc, test, orphan
  snapshots; the music `--check` in shares; on a PR, clippy, rustdoc, and tests only for the crates it changes and their dependents:
  `docs/dev/merging.md` "CI on a pull request"); Linux (docs-check, hygiene, lang, wiki `--check-links`, smoke, the window smoke test; the job keeps "golden" in its name, a required check's, though CI runs no goldens); wasm32;
  the release configuration (on `main`, and on a PR only for what it alone checks); cargo-deny and the licences; the web build on pushes to `main`,
  then the web smoke test on it and on the engine's web host (non-blocking for now); the abcjs oracle's `--check` (non-blocking). macOS is not run in Actions: a change that
  can behave differently there (windows, files, sound, the GPU) is checked on a Mac before its PR.
- `main` is branch-protected: PRs only, linear history, and every CI job but the web build, the web
  smoke test, and the abcjs oracle must pass (branches need not be up to date).
- **Keep PRs small**: one feature per PR. Merging, hot files, generated files, and saves:
  `docs/dev/merging.md`.
- **Design documents** pending the owner's approval are draft PRs that touch only
  `docs/design/<topic>.md`; merging the PR approves the design.

## Golden screenshots

**Do not add a golden screenshot unless you are certain nothing else can check the change.**
Goldens are reserved for what only the GPU produces: lighting regimes, sun, moon and weather,
glow and heat haze, animated water, blood tint, spell effects, a missile in flight, and one
overlay over a run (#56's guard; #301). Check the cheaper tools first:
- a screen, list, dialog, prompt, message line, or status bar → a **text snapshot**: a case in
  `crates/ascmearc/src/ui/screen_snapshots.rs` (the UI console as text, `insta`; docs/dev/screens.md);
- what is on the map, who is where, what happened → a core test, an `insta` snapshot, or a
  `cargo dev-cli dump`;
- a one-off visual check → `--capture`, looked at, and noted in the PR (not kept).

A PR that adds a golden says in its description why none of these can see the change; reviewers
and the integrator refuse one that doesn't. When in doubt, don't add one.

Goldens are a local tool for visual changes, not a CI check (the owner, 2026-12-05). The
manifest, the compare, why references are made with Mesa lavapipe only (on macOS the check is
advisory: use `--local`), and how to update them are in `docs/dev/golden.md`.

## Releases, web build, logs

Cutting a release (tag `v*` on a green `main`; the `Release` workflow builds every platform and
the web build, plain builds and so without the test world), the web build's setup and
size tuning, GitHub Pages, and the desktop logs and crash reports are in `docs/dev/releases.md`.
Nothing on the web build's startup path may touch `std::fs`; after changing the web build run
`cargo xtask web-smoke` and read the screenshot.
