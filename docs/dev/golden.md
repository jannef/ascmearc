# Golden screenshots and renderer tests: local checks of visuals

When a golden may be added at all, and the cheaper tools to use first: CLAUDE.md "Golden
screenshots".

**CI runs no goldens** (the owner, 2026-12-05): the golden check and the renderer tests that draw
on lavapipe caught only false positives, and were the slowest part of CI. `cargo xtask golden` is
a local tool for looking at a visual change by hand; a PR need not bring the references up to
date.

## The manifest and the check

`tests/golden/manifest/` holds `defaults.toml` and one `*.toml` per feature, each entry a
scenario with text `actions` or a `replay`, and optional settings (`character`, `kit`, `window`,
`scale`, `freeze_time`, `screen`, `args`, `tolerance`, `max_diff_ratio`, `mask`; the defaults
file and `xtask/src/golden.rs` say what each does). Walks that fight or wait for creatures belong
on hand-made levels (the showcase, the arena, the trap hall): a walk through a generated level
breaks whenever the generator changes.

`cargo xtask golden` builds a replay per entry, runs the game with `--replay ... --capture ...`,
and compares with `tests/golden/<name>.png`, writing `target/xtask/golden/<name>.{actual,diff}.png`
on a mismatch. Every entry is tried; it fails at the end, listing them all.

References are made with **Mesa lavapipe only** (Linux, `WGPU_BACKEND=vulkan`): other GPUs
rasterize differently, so on macOS the check is advisory and `--local` is the way to look at the
captures. To check a visual change (on Linux with lavapipe):

1. `WGPU_BACKEND=vulkan cargo xtask golden`; look at each flagged `actual` and `diff` and check
   the change explains it.
2. `WGPU_BACKEND=vulkan cargo xtask golden --update`, then keep only the references step 1
   flagged and the change explains (`git checkout -- tests/golden/<name>.png` the rest). An
   unexplained difference is a bug to fix, never a reference.
3. A new entry (rare, and never for a screen: screens are text snapshots) goes in the feature's
   manifest file, its reference made the same way.

**Drift**: an entry that passes but uses more than half its pixel budget is printed as `DRIFT`.
It is a stale reference: refresh it deliberately before an unrelated change pushes it over.

**Masks** are for a region that changes on its own and that a cheaper check already covers,
never to hide a difference no one can explain. The one in use is `main-menu`'s version line,
whose words the `main-menu` text snapshot checks.

## Renderer tests

The engine's tests that draw a frame on a GPU device (in `crates/ascmearc-render/src/` and
`crates/ascmearc-host/src/headless.rs`) are `#[ignore]`d, so `cargo test` and CI skip them; the
tests that draw nothing (shaders validated by naga, layouts, the maths) run everywhere. Run the
drawing ones by hand after a renderer change, on the machine's GPU (Metal on macOS; lavapipe with
`WGPU_BACKEND=vulkan` on Linux):

```sh
cargo test -p ascmearc-render -p ascmearc-host --lib -- --ignored --skip particle_stress
```

`particle_stress` is a measurement. Where there is no adapter the drawing tests pass unrun,
saying so; `ASCMEARC_GPU_TESTS=required` makes that a failure.

## Clips and captures on a PR

What a golden cannot hold, or what should be seen moving, goes on the PR as a picture: a
`--capture` PNG, or a short GIF from `cargo xtask clip` (`cli.md`). GIFs play inline; an MP4 link
does not. Keep a clip to 1 to 2 s at 640×360, under about 1 MB (`--crop`, `--width`). Before and
after are made at the same settings; `clip --before-ref origin/main` records the before too.

The files go on an orphan branch per PR branch, `pr-assets/<branch>`, never merged:

```sh
cargo xtask clip --scenario arena --actions "effect:fireball@30,14" -o target/fireball.gif
cargo xtask pr-assets push my-branch target/fireball.gif \
  --table target/glow-before.png target/glow-after.png
gh pr comment 1234 --body-file <the markdown it printed, saved>
```

- `push <BRANCH | PR> FILE... [--table BEFORE AFTER]...` uploads through the GitHub API (no
  second repository, the worktree's git untouched), waits for the raw URLs to answer, and prints
  the markdown. File names are letters, digits, `.`, `_`, and `-`. A file pushed again under the
  same name may show the old one for minutes: give a new capture a new name.
- `prune [--merged] [--no-pr] [--yes]` deletes the branches of merged or closed PRs; one with an
  open PR is always kept. The integrator runs it after merges.
