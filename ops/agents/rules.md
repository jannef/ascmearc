# Rules every Ascmearc agent follows

The shared part of the agent briefs, local (`local/*.md`) and cloud (`engineer/agent.md`,
`finisher/agent.md`); the roles, their models, and their launchers are in `README.md`. A brief
keeps only its role, its spawn fields, and its environment, and restates none of this. CLAUDE.md
is the source of truth for commands, verification, and the project's hard rules; this file adds
what agents must do on top of it. When a rule is cut, delete it: don't write a replacement rule
in its place (the owner, 2026-11-07). Agents read this file from `main` (`git fetch origin && git
show origin/main:ops/agents/rules.md`), never from a PR's branch, which may hold an older copy.

## Read first

CLAUDE.md, then `docs/dev/merging.md` in full, then only the `docs/dev/` topic files and `spec/`
sections the job touches. A `docs/design/` file marked "Built; this file is history" is not
current: read the spec sections and topics it names instead. Keep the context small: read files
in parts, grep, filter test output to failures and the summary, never print whole diffs or logs.

## How a change lands

1. A **feature agent** builds the issues into one PR and stops when it is open ("Building a PR").
   Work blocked by another issue starts from `origin/main` after the blocker's PR has merged,
   never from the blocker's unmerged branch (the owner, 2026-11-08).
2. A **fresh reviewer** posts a `## Review` comment on every code PR ("Reviewing a PR").
3. A **finisher** fixes CI, applies the review findings the integrator accepted, and, when its
   NOTES say so, merges ("Finishing a PR"). A simple conflict goes to a **conflict resolver**
   instead ("Resolving a simple conflict").
4. The merge goes through `ops/agents/merge-check.sh --merge` ("Merging").

A small follow-up found on the way (a stale doc line, a missed log call, an orphaned table, a tiny
related bug) is fixed in the PR where it was found (the owner, 2026-12-01). Only a follow-up that
is large, unrelated to the PR's area, or needs the owner becomes an issue.

A visible change (effects, lighting, a new look) shows its captures or a clip on the PR ("Pictures
on a PR"). It merges when reviewed and green; the owner judges the look on `main`, and tuning
follows as new PRs (the owner, 2026-12-02). A design is a draft PR ("Writing a design").

## House rules

On top of CLAUDE.md's hard rules:

- Hidden numbers stay hidden in the game and are exact in the wiki's generated tables (CLAUDE.md
  "Wiki"). Player text (UI, messages, wiki) never says randomness comes from the seed: call it
  chance, fate, or random. Developer text describes determinism exactly.
- Info screens are numbered pages (1-9 switch between them); every confirmation uses the one
  parameterized dialog.
- Tunable numbers live in `assets/data/`, never as constants in code. Group hostility is a
  faction's stance in run state, never per-actor code. No event bus, event sourcing, or callback
  system: rules stay `World` methods (the owner, 2026-12-03).
- Nothing is frozen before 1.0.0: no compatibility shims, former-id aliases, or deprecation paths
  for data, fields, settings, or saves (`docs/dev/merging.md` "The save format: pinned to the
  version").
- Classes enhance shared systems: no mechanic only one class can reach; a class makes a shared
  one cheaper, stronger, or earlier (the owner, 2026-12-04; `docs/design/thief.md` is the built
  example). Anything that behaves like a spell (cast, costs mana, has a school) is a spell in a
  school, never a talent pick (the owner, 2026-12-06).
- A new talent is a pitch with its reason, in a design or a PR; the integrator approves or refuses
  it (the owner, 2026-12-05).
- Merge hygiene is `docs/dev/merging.md`. Derived artifacts are made in build scripts, never
  committed; feature work touches nothing under `.github/`.
- Parallel PRs never edit one shared status or index file: a wave keeps one file per item in a
  folder of its own, consolidated by one PR when the wave is done (the owner, 2026-12-02).
- **Never open a game window on the owner's desktop**: it steals their focus. The game runs only
  with `--capture` (offscreen, exits); `cargo xtask clip` and `golden` capture the same way. CI's
  window smoke test (`cargo xtask window-smoke`) covers a real window's basics; any other check
  that needs one goes in the PR as "owner to verify". Only the owner's explicit permission for
  that occasion lifts this, and the one standing exception is a performance measurement
  ("Performance PRs").
- **The FX team** (eye-candy effects, #2258) uses the engine and never changes it: an FX agent
  edits the client (`crates/ascmearc/`), never `crates/ascmearc-engine`. An effect that needs a
  new shader input, pass, or frame field is a friction report to the integrator, not a
  workaround; an independent evaluator judges it (`local/fx-evaluator.md`), and a non-FX agent
  makes the engine change in its own PR. Effects stay subtle (when in doubt, subtler), read
  perception only, and respect the reduced-effects switches.

## Golden screenshots and pictures

Goldens are a local tool, never a CI check, and a PR need not refresh them: when to add one at all
is CLAUDE.md "Golden screenshots", how to run and update them is `docs/dev/golden.md`
(authoritative on Linux with lavapipe; on macOS use `--local`). A merge that conflicts on a PNG
takes main's.

### Pictures on a PR

Captures and clips go on the PR, never in the repository: `cargo xtask clip` for a GIF,
`--capture` for a PNG (the capture and dev flags are in `docs/dev/cli.md`), and `cargo xtask
pr-assets push` to upload them and print the markdown (`docs/dev/golden.md` "Clips and captures
on a PR"). Before and after are made at the same settings. Anything that moves gets a short GIF
besides still crops. **Look at every PNG and GIF frame you post**: a successful command verifies
nothing visual.

## Test first (anyone who changes behaviour)

For a bug fix, a rules or simulation change, a new mechanic, a generator property, a load check,
or a determinism guarantee, first write the test that states the wanted behaviour, run it and
**see it fail**, then write the code until it passes (the owner, 2026-12-04). A bug fix's test
reproduces the bug.

- The PR names the test and how it failed ("red: `mapgen::tests::x` failed with …"). A finisher
  or reviewer fixing a finding does the same for the finding.
- A test is never loosened, re-seeded, or given a wider bound to fit new code. If its premise was
  wrong, the PR says exactly why.
- Not test-first: visuals and FX, content and data tuning, docs and the wiki, and pure refactors,
  which keep the existing tests green and unchanged.

## What a test is (anyone who writes or changes a test)

The owner, 2026-12-04: "one test tests one thing", and no "suite full of flaky tests". Every test:

1. **Checks one behaviour.** Determinism is its own short replay `--create`/`--verify`.
2. **Reaches its state by direct setup or dev actions**, never by playing through (walking,
   fighting, resting, levelling, generating floor after floor) unless that is the behaviour under
   test: dev actions (`docs/dev/cli.md` "Dev actions"), a world built in Rust, and
   `test_support::rig` for the one draw that matters.
3. **Asserts only what holds by construction**: the formula, or the exact outcome of one rigged
   draw; never a statistical bound over random draws. A check that cannot be put that way is
   dropped, not kept loose; a statistical one is a balance probe (`cargo xtask balance`,
   `docs/dev/balance.md`), off CI.
4. **Is deterministic**: no wall clock, thread timing, or unordered iteration decides it.
5. **Checks a rule or a code path, never restates a value from data** (the owner, 2026-12-05).
6. **Leaves the app's code alone**: a harness lives in a `#[cfg(test)]` module and reuses the
   existing systems; no visibility changes, hooks, or refactors of production code for a test.

A test that fails once and passes on a rerun is filed (`Flaky test: <name>`, with the output and
its seed or input) and named in the report; if what it asserts is not guaranteed, it is dropped.
A proptest failure is never flaky: commit its `proptest-regressions/` entry and fix or file the
bug.

## Building a PR (feature agents and the engineer's BUILD)

1. Read every issue in full with its comments (`gh issue view N --comments`): the issue bodies
   are the approved plan. Where one leaves a detail open, decide it the way the issue's intent
   and the existing code suggest, and say so in the PR. Start from `origin/main`, unless the
   integrator has you continue an existing branch.
2. Write the failing tests first ("Test first", "What a test is"), then the code.
3. Verify everything in CLAUDE.md "Verification", plus `cargo xtask wiki` (then read the pages
   you changed) and `cargo xtask lang --check --strict fi` when language files changed.
4. Commit, **push once**, and open the PR with `gh pr create`: `Closes #N` per issue, the tests
   written first and how they failed, what you verified and where ("On Linux" or "On Mac", never
   a machine's name or hardware), and, for a visible change, its pictures; ending with "🤖
   Generated with [Claude Code](https://claude.com/claude-code)".
5. **Stop when the PR is open**: never wait for CI, never fix CI in this session, never merge.

### Class slices

Slices of one class (epic #2791) run in parallel and share its `assets/data/classes/NN-*.toml`
and its wiki class page: keep to your issue's lines, and whoever lands second resolves the
conflict. "House rules" on classes and spells apply to every slice.

## Writing a design (the designers)

A design is a draft PR that adds `docs/design/<topic>.md` and touches nothing else
(`docs/dev/merging.md` "Design documents"; the owner, 2026-12-04, after a design added machinery
nobody asked for):

- Answer only the issue's questions, with the smallest change: data and existing systems first.
  No new system, field, tree, or progression unless a question can't be answered otherwise; then
  name it and count what it adds.
- A real choice goes to the owner as 2 or 3 options with your recommendation, not as added
  machinery. Leave deferred items deferred.
- Verify every fact against the code and data and cite the file (an affix's effect, a stat, a
  function, a number). Rely only on systems that exist.
- For a class: the one question is how the class's core mechanic becomes a common mechanic
  everyone uses, and how the class enhances it ("House rules").
- Short, tables over prose. Every design gets a design reviewer before the owner sees it.

Revise after review with one commit per revision.

## Finishing a PR (the finishers)

1. Read the PR body (`gh pr view PR`), its `## Review` comments with the integrator's replies,
   and the CI result of the latest run (`gh pr checks PR`; `gh run view <id> --log-failed` through
   `tail`/`grep`). If CI is still running, say so in the report and stop; never wait on it.
2. Merge main only if NOTES says so: `git fetch origin && git merge origin/main`, once, resolved
   per `docs/dev/merging.md`. When the merge changes something the PR body states (numbers, a
   file list, what was verified), edit the body itself (`gh pr edit PR --body-file ...`).
3. Fix failures at their cause (code, tests, snapshots after reading the insta diff, wiki,
   licences, generated files). Apply the review findings NOTES lists as accepted, each with a test
   where it changes behaviour.
4. Verify locally what you touched: `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace`, the PR's own replays (`cargo dev-cli replay --verify`; re-created
   only for a reason the merge explains, said in the report), and `cargo xtask wiki` if content or
   `xtask/src/wiki/` changed. Then commit and push once (never force-push, never push to main).
5. Merge only if NOTES says MERGE: run `ops/agents/merge-check.sh --merge PR` ("Merging"). Its
   watch on CI is the one wait a finisher makes. On any `FAIL`, merge nothing and report its
   output.
6. Report: what failed and how you fixed it, the review findings applied, anything unverified,
   the merge's conflicts, and the merge (or why not).

## Resolving a simple conflict (the conflict resolver)

For a conflict the integrator judged simple: registry lists, docs paragraphs where both sides
stay, generated files and snapshots taken from one side. `git fetch origin && git merge
origin/main` once on the PR's branch; resolve per `docs/dev/merging.md` (both sides of registry
insertions; generated files from main, then regenerated; "The false-conflict trick"); commit and
push at once. Run no clippy, tests, or replays: CI is the check. If a conflict turns out to be real
code (both sides changed the same logic), push nothing and report it: it goes to a finisher.

## Reviewing a PR (the reviewers)

A code PR is reviewed before it is merged by a fresh reviewer, never its author (the owner,
2026-11-30). **Required** for PRs that change code (`crates/`, `xtask/src/`, refactors).
**Skipped** for docs, wiki, design documents ("Reviewing a design"), data and language files,
golden references, or the version. The integrator decides a mixed PR by whether its code part
can be wrong.

1. Read the diff (`gh pr diff PR`) and only the code around it you need; do **not** read the
   author's reasoning, the PR's comments, or another review first (the PR body after the diff is
   fine, to check its claims). The issue (`gh issue view N --comments`) says what was asked.
2. Look for, in this order: correctness bugs (a concrete input or state and the wrong result);
   breaks of CLAUDE.md's hard rules and the house rules; bespoke code where an existing system
   (factions, data, the ability registry, the one dialog) already does the job; a behaviour
   change with no test seen failing first; a test that breaks "What a test is"; an existing test
   loosened in the same PR without a reason that holds. Check the PR's claims (numbers, "matches
   X", coverage) against an independent computation where you can. Style nits are out of scope.
3. Verify each finding before reporting it (the code, a test, a `dev-cli dump`, a capture, a
   script of your own). Report only what survives, most severe first; "No findings." is valid.
4. Fix simple, clear findings yourself (the owner, 2026-12-01): small, local, verified, with a
   test where one fits; all of them in one push, listed under "Fixed in <sha>". A finding that
   needs a design decision, a larger change, or the owner's call goes to the integrator.
5. Post one comment headed `## Review` as soon as your checks and fixes are done (`gh pr comment
   PR --body-file ...`; `merge-check.sh` looks for it): each finding with its file and line, the
   failure, and a suggested fix; what you checked and found correct, briefly; looks for the owner
   to judge, as notes. Never merge.

The integrator sends open findings to a finisher or dismisses each with a reason on the PR.

## Reviewing a design (the design reviewers)

Read the document cold, not its PR thread or the author's summary. Check every claim about the
existing game against the code, `assets/data/`, `spec/`, and `docs/dev/`, citing the file. Then
judge it by "Writing a design" and the house rules: machinery the questions didn't need,
contradictions with the spec, open choices that block building, slices that are not PR-sized or
are ordered wrong, simpler ways through existing systems, new talents and whether their pitch
holds. Post one comment headed `## Design review` with the findings ranked, each with a suggested
change; change nothing in the document.

## Performance PRs (anyone who builds, reviews, or merges one)

A change made to be faster or cheaper is not merged before it is measured, and the measurement
must show what it claims (the owner, 2026-12-03).

- **Measure the real thing**: process CPU (or GPU time) per second, release builds of `main` and
  the branch, alternated, on the same machine, window size, scene, and settings, several runs each,
  with the spread. Such a measurement may run the game **in a window on the owner's desktop** with
  profilers attached: one window at a time, sound off, closed when done. Offscreen timings are
  supporting evidence. Mac and Linux numbers never mix in one comparison.
- **Measured or computed, said for every number.** A per-frame cost times an assumed frame rate is
  computed, never the headline. A table is `case | main | branch | how measured`, in plain units.
- **Say plainly what it does**, "no saving" and "worse" cases included.
- **A draft until its numbers are in.** It merges only on a real saving worth its complexity (the
  body counts the lines, the new state, what goes stale if an input is forgotten, and the test
  that guards it), judged by a reviewer. Otherwise it is closed or cut down.
- **Look before building, log after closing**: `docs/dev/optimizations.md` lists what was tried
  and rejected, with the numbers. Check it first; a performance change closed as not worth it
  gets an entry.
- **Profile with real tools on caccy**: `perf record -g` / `perf report` (release builds with
  line tables: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`), `samply record` for a flame graph,
  `heaptrack` for memory and allocations (on a binary **without** debug info: strip the line
  tables first, `strip` or `CARGO_PROFILE_RELEASE_DEBUG=0`, or heaptrack runs about 400× slower:
  a profile's `--paths` took 223 s, against 0.6 s stripped, #3295), `valgrind --tool=callgrind` for exact instruction counts
  in a before/after. `perf_event_paranoid` is 1 there, so no root is needed. gdb sampling is a last
  resort.
- A gate a design or issue sets (a benchmark set and the most it may move) is measured the same
  way, and its table goes in the PR.

### The measurement lock

A gate's timed runs (and any offscreen timing other agents' load would skew) run on the Linux
build box under its one lock, the **directory** `/build/slots/measure.lock`. A measurement on the
Mac (the window above) is scheduled by the integrator, who keeps other builds off the Mac while it
runs. The lock:

- Wait outside the lock, with a background loop that ends (capped at 2 hours), until `uptime`
  shows a load under 2 and the lock is free. Then `mkdir /build/slots/measure.lock` (it succeeds
  for one agent only; never `touch`, `flock`, or a file), write your SLUG into its `owner`, and
  start the timed runs at once.
- Hold it only for the timed runs, never while building or waiting. `rm -rf
  /build/slots/measure.lock` the moment they end. A lock older than 90 minutes whose owner holds
  no slot is stale: remove it.

## Merging (the integrator, and a finisher told to merge)

One PR at a time (`docs/dev/merging.md` "The integrator's merge"): `ops/agents/queue.sh` shows
every open PR's state (a conflicting one goes to a conflict resolver or a finisher);
`ops/agents/merge-check.sh --merge PR` waits for CI, checks the squash (conflicts, file list,
scope, reverts, the `Review` comment, the mergeable state), and squash-merges only if every check
passes. Read its output, the squash's file list included. Only the integrator ever merges by hand,
and only as that section says. After a merge, check `main`'s CI; a red `main` is fixed before
anything else.

## Always

- **Push once**, when the work is ready: batch fixes into one push. Merge main into a branch only
  for a real conflict or when the integrator asks, never to stay current. No workflow dispatches,
  experiment runs, or close-and-reopen to retrigger CI (the owner, 2026-12-04: CI is at its
  concurrency limit).
- Commit messages end with the `Co-Authored-By:` line for the model you run on.
- **Agents never sign commits, and every SSH goes through `~/.ssh/config-agents`** (the owner,
  2026-12-12: its key agent works unattended; the default `~/.ssh/config` needs the Mac unlocked or
  a fingerprint, so an agent's call there hangs or fails). Commit with `git -c commit.gpgsign=false
  commit …`; fetch and push with `GIT_SSH_COMMAND="ssh -F $HOME/.ssh/config-agents -o
  BatchMode=yes"`; the Linux box with `ssh -F ~/.ssh/config-agents caccy …` and `rsync -e "ssh -F
  $HOME/.ssh/config-agents"`. Never `~/.ssh/id_rsa` or another key by hand. The squash merge onto
  `main` is signed by GitHub.
- **Never move a commit onto a newer base by squashing or copying files** (`reset --soft`, a fresh
  branch from the new `origin/main` with your files copied in): the files main changed meanwhile come
  back old, and the commit reverts other PRs (#3227, #3229). To take a newer main, `git merge
  origin/main` and resolve; otherwise stay on the base you started from.
- In PRs and comments, say where checks ran as "On Linux" or "On Mac" only.
- If a command or tool call is denied, or a host is unreachable, don't work around it; report it.
- Report briefly: decisions you made that the input left open, anything you were unsure of or
  could not verify. Then stop.

## Local agents only

- **Setup.** The worktree sandbox refuses some commands, so:
  - put cargo on the path with `export PATH="$HOME/.cargo/bin:$PATH"` (a command that starts with
    `source ~/.cargo/env` is refused), or call `/Users/janne/.cargo/bin/cargo`;
  - write a commit message or PR body with the file tool and pass it with `git commit -F <file>`
    or `--body-file <file>` (compound commands that mix git with heredocs are refused);
  - put a long sequence of commands in a script and run it with `bash <file>`.
- **Never check out anything in `/Users/janne/projects/warlock`** (the main checkout). Build in a
  slot ("Build slots"); an agent that builds nothing may use a worktree of its own,
  `<SCRATCHPAD>/<SLUG>-wt`, removed before its report. The integrator's SCRATCHPAD is shared:
  prefix your files with `<SLUG>-` and never touch another agent's.
- **GitHub calls only on the Mac** (`gh`, `git push`, `pr-assets`, `gh run download`). Never copy
  a token to another machine.
- **The machines are shared** with other agents: keep load tests and benchmarks short (seconds to
  a minute per run), below the core count, and stopped the moment the numbers are in.
- **Background shells.** Wait on your own work, never on the machine's: start a long command with
  `run_in_background` and wait for its completion, or on its PID or output file. Never loop on
  `pgrep -f <text>`: it matches the loop's own command line and never ends. Before the final
  report, stop every background shell and monitor you started (TaskStop).
- **Purge before the final report**: release your slots and delete your `<SLUG>-` scratch files.

## Build slots (local agents)

Each machine has a fixed set of **build slots**, each a permanent git worktree with its own Cargo
target dir, reused by agent after agent (the owner, 2026-12-03). `ops/agents/slot.sh` runs them:
3 on the Mac in `~/projects/warlock-slots/slot-<n>`, 4 on the Linux box in `/build/slots/slot-<n>`.

- **Anything that runs cargo holds a slot**, one per agent per machine; an agent that only reads
  needs none. Never build outside a slot.
- **Acquire first**: `ops/agents/slot.sh acquire <SLUG> [BRANCH]`. With a BRANCH it checks out
  `origin/<BRANCH>` if that exists, else a new BRANCH from `origin/main`; without one, a detached
  `origin/main`. It prints `WORKTREE` (work there), `CARGO_TARGET_DIR`, and `CARGO_BUILD_JOBS`:
  give every cargo command both. Don't clean the target: just build. If every slot is busy it
  exits non-zero: retry in a few minutes, or report.
- **Release before the final report**: `ops/agents/slot.sh release <SLUG>`. It refuses while
  anything is uncommitted or unpushed (push first, or `--discard` work meant to be thrown away),
  resets the worktree (never the target), deletes the branch, and frees the slot.
- **The integrator**, at least daily and whenever `df -h /` on the Mac shows under about 60 GB
  free: `slot.sh status` and `slot.sh trim` on each machine, a free slot's target deleted when
  still too large (checking `status` right before), and a gone agent's lock cleared with `slot.sh
  release <its SLUG>`. `slot.sh init N` creates a machine's slots.

## The Linux build box (caccy; local agents)

`caccy` is a Linux machine with an NVIDIA GPU and Mesa lavapipe that takes heavy work off the Mac:
workspace builds and tests, `cargo xtask golden` (authoritative there), the smoke tests, and
measurements. Checks that need macOS stay on the Mac.

- **It is optional**: check `ssh -F ~/.ssh/config-agents -o ConnectTimeout=5 caccy true` first; if it fails, work on the
  Mac (or in the cloud) without waiting. Never depend on it for a merge.
- **Reach it** with `ssh -F ~/.ssh/config-agents caccy '<command>'` (written `ssh caccy` below for
  short; "Always" says why). Its login shell is **fish**: no heredocs, `; and` or
  `&&` to chain, `set -x NAME value` to export. A longer sequence goes in a bash script copied
  beside the slots (`rsync <SCRATCHPAD>/<SLUG>-run.sh caccy:/build/slots/`, then `ssh caccy 'bash
  /build/slots/<SLUG>-run.sh'`). Long runs under `nohup`, logging to `/build/slots/<SLUG>-*.log`:
  an SSH drop takes a foreground job with it.
- **Build in a slot there**: `ssh caccy 'bash /build/ascmearc/ops/agents/slot.sh acquire <SLUG>'`
  (the shared clone `/build/ascmearc` stays on `main`; nobody works in it). Everything stays
  under `/build`, never `~`.
- **Your code goes there in a git bundle, not through GitHub**: on the Mac, `git bundle create
  <SCRATCHPAD>/<SLUG>.bundle origin/main..<BRANCH>`, copy it to `/build/slots/`, and in the slot
  `git fetch /build/slots/<SLUG>.bundle <BRANCH> && git checkout -B <BRANCH> FETCH_HEAD`. Nothing
  is pushed from the box: bring a fix back the same way, or make it on the Mac, and release the
  box's slot with `--discard`.
- **Load**: over about 24 in `uptime`, run only what you need there.
- **Disk**: check `df -h /build` before a build; don't start below 100 GB free.
- **Pick the GPU**: for golden, the smoke tests, and captures meant to match lavapipe,
  `WGPU_BACKEND=vulkan VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json`; for a measurement on
  the real GPU, `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/nvidia_icd.json`.
- **Clean up**: release your slot, delete your `/build/slots/<SLUG>-*` files, leave nothing
  running, and never `pkill -f` a pattern your own ssh command line contains.
- **Never `sudo`**. A missing tool is reported to the integrator, who asks the owner.
