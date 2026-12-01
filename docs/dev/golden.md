# Golden screenshots: the manifest and the update procedure

Developer notes for the golden-image check (moved from CLAUDE.md, #1505). When a golden may be
added at all, and the cheaper tools to use first, is CLAUDE.md "Golden screenshots"; read that
first. Keep it current with `xtask/src/golden.rs`, as CLAUDE.md says.

`tests/golden/manifest/` is the manifest: `defaults.toml` holds `[defaults]`, and the other
`*.toml` files (one per feature, read in file-name order; entry names are unique across files)
list the entries: a scenario and text `actions` (`move:N*3 open:E`; `*N` repeats) or a `replay` file,
and optional `character` (`human,male,paladin`: the run starts as it, not the scenario's), `kit`
(`true`: the run starts with the character's starting kit), `window`, `scale`, `freeze_time`, `screen` (a `--screen` value: over the run, e.g.
`pause`; or over the main menu, the replay then unused: `main`), `args` (more game flags, e.g.
`["--fire"]`, `["--keys", "h"]`), `tolerance` (per-channel, default 2) and `max_diff_ratio`
(default 0.05% of pixels), and `mask` (rectangles `[x, y, width, height]` in capture pixels left
out of the compare, drawn dark blue in the diff; see "Masks" below). Walks that fight or wait for creatures belong on hand-made levels
(the showcase, the arena, the trap hall): a walk through a generated level breaks whenever the
generator changes.
`cargo xtask golden` builds a replay per entry with `ascmearc-core`, runs the game with
`--replay ... --capture ...`, and compares with `tests/golden/<name>.png`. On a mismatch it writes
`target/xtask/golden/<name>.{actual,diff}.png` (diff: red pixels are over tolerance). Every entry
is tried: a blocked walk (an action that takes no turn and is not free), a failed capture, a
missing reference, or a mismatch is reported and the run goes on; it fails at the end, listing
them all (and any reference that no entry names). An entry that passes near its budget is
reported as drifting, a warning ("Drift" below).

References are produced with **Mesa lavapipe only**, the renderer of the Linux CI job; other GPUs
and drivers rasterize differently, so on macOS `cargo xtask golden` is advisory and `--local` is
the way to look at the captures. The cloud agents' sandbox (`ops/agents/`) has the same lavapipe,
and its captures have matched CI's every time so far, so references are made there. CI compares
and never updates.

Deliberate update procedure (after an intended visual change, e.g. lighting or effects landing),
done by the PR's cloud finisher in the same pass as its merge of `main`:
1. `WGPU_BACKEND=vulkan cargo xtask golden` lists the entries that differ; look at each
   `target/xtask/golden/<name>.{actual,diff}.png` and check the change explains it.
2. `WGPU_BACKEND=vulkan cargo xtask golden --update`, then keep only the references step 1
   flagged and the change explains (`git checkout -- tests/golden/<name>.png` the rest: rewriting
   an unchanged screen may give sub-tolerance noise), and commit them with the merge.
3. Adding an entry (rare; see the warning in CLAUDE.md "Golden screenshots", and never for a screen:
   screens are text snapshots): add it to the feature's manifest file (or a new file); its
   reference is made the same way, in the same PR (CI fails on an entry without a
   reference). Never update references just to make a failing check pass: an unexplained
   difference is a bug to fix.

Without lavapipe (macOS), or when CI disagrees with the sandbox, the references come from CI's
update run: "References from a CI run" below.

## References from a CI run

`cargo xtask golden --from-ci` (`xtask/src/golden_ci.rs`) makes CI's Linux update run do step
2 and shows its result against the branch's references; copying any of it in is a second,
deliberate command.

```sh
cargo xtask golden --from-ci                 # the checked-out branch (pushed first)
cargo xtask golden --from-ci --pr 1234       # that PR's head branch; --ref BRANCH names one
cargo xtask golden --from-ci --run 98765     # a run started already: no new one
cargo xtask golden --from-ci --run 98765 --accept spell-still courtyard-noon
```

- Without `--run` it starts the run (`gh workflow run ci.yml --ref <branch> -f
  update_golden=true`; it warns when the checked-out `HEAD` is not what origin's branch holds,
  since the run renders origin's) and prints its id and URL. It then waits for the run (polling
  every 20 s, at most 90 minutes); `--no-wait` only looks, and says how to come back with `--run`
  if it is not done. A run that failed still uploads what it made: the entries it could not
  capture show as missing.
- It downloads the `golden-references` artifact into `target/xtask/golden/ci/<run>/references/`
  (once: a second command on the same run reads that copy), never into `tests/golden/`, and
  compares every manifest entry's image with the working tree's reference by the entry's own
  `tolerance` and `mask`, as the check does. One line per entry: `same` (no pixel over
  tolerance); `DIFFERS` with the pixels over tolerance, their share and whether it is over the
  entry's budget (whether the check would fail), the largest channel delta, and the rectangle
  they lie in, its diff image written beside the download as `<name>.diff.png`; `SIZE`; `NEW`
  (no reference yet); `MISSING` (the run made none: read its log); `NO ENTRY` (an image no
  entry names). It ends with the `--accept` command for every entry that differs or is new, as
  a suggestion: it copies nothing.
- `--accept NAME...` copies the named entries' images from the run into `tests/golden/`. It
  needs `--run` (the run whose differences were looked at), and refuses the whole list, copying
  nothing, if a name is no entry or its image is the same within tolerance (rewriting an
  unchanged screen only adds noise). Accept only what the change explains, after looking at the
  run's image and the diff of each: an unexplained difference is a bug, never a reference.

## Drift

An entry that passes but uses more than half its pixel budget (`max_diff_ratio`) is printed as
`DRIFT` and listed again at the end, with its `actual` and `diff` images kept; on GitHub Actions
it is also a `::warning` annotation on the run. It never fails the check. A drifting reference is
stale (the `MP 2/2` that sat in three references until #2264, an old version line in `main-menu`
until #2084 crossed the line): refresh it deliberately, by the procedure below, before an
unrelated small change pushes it over the budget. On macOS every entry differs (another
rasterizer), so drift there means nothing.

## Masks

A `mask` is for a region that changes on its own and that a cheaper check already covers, never
to hide a difference no one can explain. The one in use: `main-menu`'s bottom row, the legal
notice with the game's version, which every release changed (#2084, #2185, #2274); its words are
the `main-menu` text snapshot's, the version written `[version]` there. A mask was chosen over a
flag that draws a fixed version in captures: it needs no game code and no new reference, and
the row's text is checked anyway; the glyphs it masks are drawn the same way as the rest of the
menu, which the golden still compares.

## Clips and captures on a PR

What a golden cannot hold, or what the owner should see move (an effect's timing, a flash, an
animation), goes on the PR as a picture: a `--capture` PNG, or a short GIF from `cargo xtask
clip` (docs/dev/cli.md). GIFs play inline in PR comments and descriptions; an MP4 link does not.
Keep a clip short and small: 1 to 2 s at 640×360, under about 1 MB (`--crop` and `--width`
shrink it).

The files go on an orphan branch, `pr-assets/<branch>` (one per PR branch, files at its root,
never merged), in the repository itself, and the PR links their raw URLs.
`cargo xtask pr-assets` (`xtask/src/pr_assets.rs`) does all of it:

```sh
cargo xtask clip --scenario arena --actions "effect:fireball@30,14" -o target/fireball.gif
cargo xtask pr-assets push my-branch target/fireball.gif \
  --table target/glow-before.png target/glow-after.png
gh pr comment 1234 --body-file <the markdown it printed, saved>
```

- **`push <BRANCH | PR> FILE... [--table BEFORE AFTER]...`** uploads the files through the
  GitHub REST API (`gh api`, the git data API: blobs, a tree, a commit, the ref), creating the
  branch when it is missing and adding to it when it is there. It needs no second git
  repository and never touches the worktree's git (the agent sandbox refuses both). A PR number
  (`1234` or `#1234`) stands for that PR's head branch; a `/` in the branch name becomes `-` (a
  slashed name after `pr-assets/` 404s). File names must be letters, digits, `.`, `_` and `-`
  (they go into the URL as they are). It then waits for each
  `https://raw.githubusercontent.com/jannef/ascmearc/refs/heads/pr-assets/<branch>/<file>` to
  answer 200 (the CDN lags a few seconds) and prints the markdown: images and GIFs inline, other
  files as links, and each `--table` pair as a row of a Before/After table, captioned from the
  file names. Pushing a file name that is already there replaces it, but the raw URL may show the
  old file for a few minutes: give a new capture a new name. Two pushes to the same branch at once: the
  one that loses the race reads the new tip and commits again, once, then fails clearly. A
  transient GitHub failure (a 5xx answer, an empty or cut-off one: gh's "unexpected end of JSON
  input") is tried again twice, 2 s then 4 s later, before the push fails; every call is safe to
  repeat.
- **`prune [--merged] [--no-pr] [--yes]`** lists every `pr-assets/*` branch with its PR's state
  (found by the head branch of the same name) and deletes the stale ones with `--yes`: those
  whose PR is merged or closed (only merged with `--merged`; also those with no PR with
  `--no-pr`). A branch with an open PR is always kept, and one whose name `push` never makes
  is skipped and named (delete it by hand). The integrator runs it after merges.

Before and after captures are made at the same settings (scale, window, scenario, turn), so the
pair shows only the change. For a clip, `cargo xtask clip ... --before-ref origin/main` records
the "before" too, at that commit (`docs/dev/cli.md`), into `<OUT>.before.gif` beside `<OUT>`.
