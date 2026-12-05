# Rules every Ascmearc agent follows

The shared part of the agent briefs, local (`local/*.md`) and cloud (`engineer/agent.md`,
`finisher/agent.md`); the roles, their models, and their launchers are in `README.md`. Each brief
keeps only its role, its spawn fields, and its environment (paths, credentials, what the sandbox
has), and sends the agent here for the rest. Change a rule here, once; a brief restates none of
it. CLAUDE.md stays the source of truth for commands, verification, and the project's hard rules;
this file adds what agents must do on top of it. When a rule is cut, delete it: don't write a
replacement rule in its place (the owner, 2026-11-07). Agents read this file from `main` (`git
fetch origin && git show origin/main:ops/agents/rules.md`), never from a PR's branch, which may
hold an older copy.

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
4. The merge goes through `ops/agents/merge-check.sh --merge` ("Merging"); then `main`'s CI is
   checked, and a red `main` is fixed before anything else.

A small follow-up that a review or an agent finds on the way (a stale doc line, a missed log
call, an orphaned table, a tiny related bug) is fixed in the PR where it was found, not filed as
an issue or a PR of its own (the owner, 2026-12-01: "small follow-ups can be put to same pr").
Only a follow-up that is large, unrelated to the PR's area, or needs the owner becomes an issue.

A visible change (anything the owner judges by eye: effects, lighting, a new look) shows its
captures or a clip on the PR ("Pictures on a PR"), and the owner approves the look there: such a
PR merges only after that approval. A design that needs approval first is a draft PR that adds
`docs/design/<topic>.md` and touches nothing else (`docs/dev/merging.md` "Design documents").

## House rules

- `ascmearc-core` stays deterministic and free of the engine (no window, no GPU); presentation
  reads the perception snapshot only. Hidden numbers stay hidden **in the game**: never show a
  modifier, a roll, a to-hit, a creature's stats, hit points, speed, or Protection/resistance
  numbers the player couldn't know. **The wiki states them exactly** (CLAUDE.md, "The game is
  vague, the wiki is accurate"): put the true numbers in its generated tables.
- Player text lives in `assets/lang/`, never as English in code; English a PR adds or rewords is
  translated into `assets/lang/fi/` in the same PR (CLAUDE.md hard rules,
  `docs/dev/localization.md`).
- Player text (UI strings, messages, wiki) never says randomness comes from the seed: call it
  chance, fate, or random. Developer text (CLAUDE.md, spec, `docs/dev/`, comments) describes
  determinism exactly.
- Only play-context commands are rebindable `KeyCommand`s; keys of menus, menu lists, screens,
  prompts, and targeting are fixed (plain keys in the screen code, named in its hint line; no new
  `KeyCommand`/`Context`; owner 2026-10-26); abilities go into the one abilities menu (#156),
  never a key of their own; info screens are numbered pages; every confirmation uses the one
  parameterized dialog.
- Agents add no talents unless the owner asks for one.
- Merge hygiene (`docs/dev/merging.md`): insert new registry entries alphabetically or by group,
  never at the end; one file per new content entry in the content directories; a feature's
  dispatch in its own module with one line in the hot files; never hand-merge generated files or
  PNGs; saves are pinned to the game version (no format number, no load-time id maps); keep the
  PR as small as the issues and their small follow-ups ("How a change lands") allow. Feature work
  doesn't touch README or anything under `.github/`.
- A PR that changes mechanics or world facts updates the fact's one home (`docs/dev/merging.md`
  "One home per fact"): its spec section, its `docs/dev/` topic, and the wiki (generated tables
  come from data via `xtask/src/wiki/`; add a table module when the fact lives in data), in the
  same PR.
- **Never open a game window on the owner's desktop**: it steals their focus. `cargo dev` (or the
  game binary) runs only with `--capture`, which renders offscreen and exits; `cargo xtask clip`
  and `cargo xtask golden` capture the same way. CI's window smoke test (`cargo xtask
  window-smoke`, Linux only, on an Xvfb of its own) covers a window's keys, a resize, the close
  button, and SIGTERM; any other check that needs a real window (macOS's app menu and Dock, a
  real GPU) goes in the PR as "owner to verify". Only the owner's explicit permission,
  given for that occasion, lifts this.
- **The FX team** (eye-candy effects, #2258) uses the engine and never changes it: an FX agent
  edits the client (`crates/ascmearc/`, its render and UI code, data), never
  `crates/ascmearc-engine`. An effect that needs a new shader input, pass, or frame field is a
  friction report to the integrator, not a workaround; an independent evaluator decides the
  engine change ("Evaluating FX friction"), and a non-FX agent makes it in its own PR. Effects
  stay subtle, read perception only, and respect the reduced-effects switches.

## Golden screenshots

CI compares every entry in `tests/golden/manifest/*.toml` with `tests/golden/<name>.png` on Linux
(lavapipe) and fails on any mismatch (CLAUDE.md "Golden screenshots", `docs/dev/golden.md`).

- **Do not add golden entries** unless nothing else can see the change. Goldens are reserved for
  what only the GPU produces (lighting, sky, weather, glow, water, blood tint, spell effects). A
  new or changed screen, list, dialog, prompt, message line, or status bar gets a case in
  `crates/ascmearc/src/ui/screen_snapshots.rs` (a text snapshot; read its diff). Map state gets
  core tests and dumps. A one-off look is a capture or clip on the PR. If you are certain only a
  golden can show your change, say why in the PR.
- **A feature agent makes no references** and starts no update run: it greps the manifest for the
  entries its change touches and names them in the PR and its report. The PR's finisher (or a
  golden regenerator) makes the references on lavapipe, keeping only the images the change
  explains: in the cloud sandbox, or from CI's Linux update run ("Golden references from a CI
  run").
- An unexplained difference is a bug to fix, never a reference to update. If a merge conflicts on
  a PNG, take main's version and regenerate; never hand-merge an image. A `DRIFT` warning
  (`docs/dev/golden.md` "Drift") never fails the check, but say so in the report.

### Golden references from a CI run

For an agent without lavapipe (macOS). `cargo xtask golden --from-ci` does the steps below but
the looking and the choosing (`--no-wait` to start the run and stop; `--run RUN` to compare it
later; `--accept NAME...` to copy in; `docs/dev/golden.md` "References from a CI run"). Trigger the run once on the pushed branch (`gh workflow
run ci.yml --ref <BRANCH> -f update_golden=true`) unless GOLDEN_RUN gives one; don't wait on it:
report its run id and stop if it isn't done. Then `gh run download <RUN> -n golden-references -D
<scratch>/<SLUG>-golden` (never straight into `tests/golden`), and compare each image with the
branch's reference with a tolerance (per-channel 2; re-rendering an unchanged screen gives noise).
Look at every image that differs beyond that, check that exactly the entries the PR named differ,
and copy in only the images the change explains. An entry without a reference, or a reference no
entry names, is fixed in the manifest or the files. Report each kept image and why, and each
unexplained difference.

## Pictures on a PR

Captures and clips go on the PR, never in the repository: `cargo xtask clip` for a GIF (`--strip
N`, `--keep-frames DIR`), `--capture` for a PNG (the game's capture and dev flags, such as
`--keys` and `--keys-after-frames`, are in `docs/dev/cli.md`), and `cargo xtask pr-assets push`
to upload them and print the markdown (`docs/dev/golden.md` "Clips and captures on a PR"; the raw
URLs use the `refs/heads/` form). Before and after are made at the same settings. Anything that
moves (effects, animation, timing) gets a short GIF besides still crops. **Look at every PNG and
GIF frame you post**: a successful command verifies nothing visual.

## Test first (anyone who changes behaviour)

Develop test-first (the owner, 2026-12-04): for a bug fix, a rules or simulation change, a new
mechanic, a generator property, a load check, or a determinism guarantee, first write the test
that states the wanted behaviour, run it and **see it fail**, then write the code until it
passes. A bug fix's test reproduces the bug.

- The PR names the test and how it failed before the fix ("red: `mapgen::tests::x` failed with
  …"). A finisher or reviewer fixing a finding does the same for the finding.
- A test is never loosened, re-seeded, or given a wider bound to fit new code. If its premise was
  wrong, the PR says exactly why.
- Not test-first: visuals and FX (the owner: "testing visuals is not worth"; captures and goldens
  show them), content and text-only data, docs and the wiki, and pure refactors, which keep the
  existing tests green and unchanged.

## What a test is (anyone who writes or changes a test)

The owner, 2026-12-04 (#2931): "one test tests one thing", and no "suite full of flaky tests".
Every test:

1. **Checks one behaviour.** A scripted run that asserts a quest's lines, its sides, its pay, and
   its replay is four tests. Determinism is its own short replay `--create`/`--verify`.
2. **Reaches its state by direct setup or dev actions**, never by playing through (walking,
   fighting, resting, levelling, generating floor after floor) unless that is the behaviour under
   test: `travel:`, `quest_given:`, `summon:`, `wish:`, `xp:`, `afflict:`, ... (`docs/dev/cli.md`
   "Dev actions"), a world built in Rust, and `test_support::rig` for the one draw that matters.
3. **Asserts only what holds by construction**: no statistical or threshold bounds over random
   draws ("over 2000 seeds the share is 30–70 %", "survival raises the chance"). Assert the
   formula (call the chance function, compare with the computed value) or the exact outcome of
   one rigged draw. A check that cannot be put that way is dropped, not kept loose. A
   statistical check ("a kobold beats a rat 7 times in 10") is a balance probe instead
   (`cargo xtask balance`, `docs/dev/balance.md`), off CI, never a test.
4. **Is deterministic**: no wall clock, thread timing, or unordered iteration decides it.
5. **Checks a rule or a code path, never restates a value from data** (the owner, 2026-12-05):
   no `assert_eq!(content.creature("darkling").dex, 16)`. A tuning or content change needs no
   test of its numbers.

A property that holds for every input (a proptest that it never panics or round-trips, every
hand-made level loading) is by construction. A short suite is a consequence of these, not the
goal.

## Building a PR (feature agents and the engineer's BUILD)

1. Read every issue in full with its comments (`gh issue view N --comments`): the issue bodies
   are the approved plan. Where one leaves a detail open, decide it the way the issue's intent
   and the existing code suggest, and say so in the PR. Start from `origin/main`, unless the
   integrator has you continue an existing branch.
2. Write the failing tests first ("Test first"; each one as "What a test is" says), then the code.
3. Verify per CLAUDE.md "Verification": `cargo fmt --all`, `cargo clippy --workspace
   --all-targets -- -D warnings`, `cargo test --workspace`, `cargo xtask docs-check`, `cargo
   xtask hygiene`, `cargo xtask wiki` (then read the pages you changed; `--check-links` when the
   wiki changed), `cargo xtask lang --check --strict fi` when language files changed; core tests
   for the new rules (unit, property, or snapshot; read insta diffs before accepting); a replay
   that exercises the feature, created and verified with `cargo dev-cli replay --create/--verify`,
   and a `dump` that shows it; for anything visible, captures at `--scale 1`, and **look at the
   PNGs**.
4. Commit, push, and open the PR with `gh pr create`: `Closes #N` per issue, the tests written
   first and how they failed, what you verified and how, the golden entries your change alters, and, when the change is visible, its pictures
   ("Pictures on a PR"), ending with "🤖 Generated with [Claude Code](https://claude.com/claude-code)".
5. **Stop when the PR is open**: never wait for CI (`gh pr checks --watch` is out), never fix CI
   in this session, and never merge the PR. Don't merge main into the branch again unless the
   integrator asks.

## Finishing a PR (the finishers)

1. Read the PR body (`gh pr view PR`) and its `## Review` comments with the integrator's replies.
   Read the CI result of the branch's latest run (`gh pr checks PR`; `gh run view <id>
   --log-failed` piped through `tail`/`grep`). Fix failures at their cause (code, tests,
   snapshots after reading the insta diff, wiki, licenses, generated files). Apply the review
   findings NOTES lists as accepted, each with a test where it changes behaviour. If CI is still
   running, say so in the report and stop; never wait on it.
2. Merge main only if NOTES says so: `git fetch origin && git merge origin/main`, once. Follow
   `docs/dev/merging.md`: keep both sides of registry insertions; take main's side of generated
   files and PNGs and regenerate them; resolve insta snapshot conflicts by regenerating and
   reading the diff. When the merge changes something the PR body states (numbers, timings, a
   file list, what was verified), edit the body itself (`gh pr edit PR --body-file ...`), not
   only a comment: reviewers check the body's claims, and the squash commit is made from it.
3. **Push as soon as the merge conflicts are potentially fixed**: after resolving them and a
   quick compile (`cargo check --workspace --all-targets`, or only what the conflict touched),
   commit and push at once. Do not run clippy, tests, replays, or goldens before that push, and do
   not re-merge main just before pushing. If CI fails, it fails. Then keep verifying in the
   session and push each follow-up fix as soon as it is made: the PR's own replays with `cargo
   dev-cli replay --verify` (CI doesn't run them; re-created with `replay --create` if hashes
   moved for a reason the merge explains; say so), and after a merge with conflicts in code,
   snapshots, or registries, or a fix of your own, `cargo clippy --workspace --all-targets -- -D
   warnings` and `cargo test --workspace`, plus `cargo xtask wiki` if content or
   `xtask/src/wiki/` was touched. Once CI is green, stop the in-session checks.
4. Commit, push the branch (a normal push: never force-push, never push to main).
5. Merge only if NOTES says MERGE: once the review's accepted findings are pushed, run
   `ops/agents/merge-check.sh --merge PR` ("Merging"). Its own watch on CI is the one wait a
   finisher makes (the exception to step 1). If it reports any `FAIL`, merge nothing, by hand or
   otherwise: report its output. After a merge, check `main`'s CI; a red `main` goes in the report
   first. Without MERGE, stop once CI is green or the checks are done.
6. Report briefly: what failed and how you fixed it, which review findings you applied, which
   golden references you kept and why, unexplained differences, anything unverified, the merge's
   conflicts, and the merge (or why not).

## Resolving a simple conflict (the conflict resolver)

For a conflict the integrator judged simple: registry lists, docs paragraphs where both sides
stay, generated files and snapshots taken from one side. `git fetch origin && git merge
origin/main` once on the PR's branch; resolve per `docs/dev/merging.md` (both sides of registry
insertions; generated files from main, then regenerated; the false-conflict trick when a squash
already in the branch conflicts); commit and push at once. A conflicting PNG: take main's and
name its manifest entries in the report; their references go to a golden regenerator or a cloud
finisher with NOTES "goldens only" (you have no lavapipe). Run no clippy, tests, replays, or
goldens: CI is the check. If a conflict turns out to be real code (both sides changed the same
logic), push nothing and report it: it goes to a full finisher.

## Reviewing a PR (the reviewers)

A code PR is reviewed before it is merged (the owner, 2026-11-30): a fresh reviewer, never the
agent that wrote it, reads the diff. **Required** for PRs that change code: anything under
`crates/` or `xtask/src/`, the engine, and refactors. **Skipped** for PRs that change only docs,
the wiki, design documents (they get "Reviewing a design" when the integrator asks), data and
language files, golden references, or the version. The integrator decides a mixed PR by whether
its code part can be wrong.

1. Read the PR's diff (`gh pr diff PR`) and only the code around it that you need; do **not**
   read the author's reasoning, the PR's comments, or another review first (the PR body after
   the diff is fine, to check its claims). The issue (`gh issue view N --comments`) says what
   was asked.
2. Look for, in this order: correctness bugs (a concrete input or state and the wrong result);
   breaks of CLAUDE.md's hard rules (core determinism and no engine in core, the perception
   rule, no English in code, fixed menu keys, abilities in the one registry); breaks of the house
   rules above and the owner's standing directions (numbers in data, group hostility through
   factions, no save shims); needless complexity, bespoke code where an existing system
   (factions, data, the ability registry, one parameterized dialog) already does the job; missing
   tests for new rules; a behaviour change with no test named as seen failing first ("Test
   first"); a test that breaks "What a test is" (several behaviours, a play-through, a statistical
   bound); an existing test loosened, re-seeded, or given a wider bound in the same PR without a
   stated reason that holds. Check what the PR claims (numbers, "matches X", test coverage) against
   an independent computation where you can. Style nits are out of scope.
3. Verify each finding before reporting it (read the code, run a test, a `dev-cli dump`, a
   capture, or a script of your own). Report only what survives, ranked most severe first; an
   empty review is a valid result.
4. Fix simple, clear findings yourself (the owner, 2026-12-01: "reviewers can do simple fixes i
   guess"): a small, local change whose fix is plain, verified by you, with a test where one fits.
   Push them as normal commits on the PR's branch and list each in the `## Review` comment under
   "Fixed in <sha>". Only a finding that needs a design decision, a larger change, or the owner's
   call goes to the integrator, for a finisher or the owner.
5. Post one comment headed `## Review` as soon as your checks and fixes are done, before anything else (a
   session that hits its budget first loses the whole review; `gh pr comment PR --body-file ...`;
   `merge-check.sh` looks for it): the findings, each with its file and line, the failure, and a suggested fix; what you
   checked and found correct, briefly; looks the owner should judge, as notes, not defects; or
   "No findings." Never merge.
6. The integrator sends the findings left open to a finisher (or the author's follow-up) to fix,
   or dismisses one with a reason in a reply on the PR. A PR that needs review merges only after
   its `## Review` comment and the fixes.

## Reviewing a design (the design reviewers)

A design PR (`docs/design/<topic>.md`) is read cold, before the owner or the integrator approves
it. Read the document, not its PR thread or the author's summary. Check every claim it makes about
the existing game against the code, the data, `spec/`, and the `docs/dev/` topics (a function
that does not exist, a number that differs from `assets/data/`, a system it re-invents): cite
the file for each. Then judge the design: contradictions with the spec and the house rules,
choices it leaves open that block building, slices that are not PR-sized or are ordered wrong,
simpler ways through existing systems. Post one comment headed `## Design review` with the
findings ranked, each with a suggested change; change nothing in the document.

## Evaluating FX friction (the FX friction evaluator)

An independent agent, never one of the FX team. Input: the friction reports the integrator
collected (in NOTES or an issue). For each: reproduce the friction in the engine's code (what an
FX agent could not do, and why), then decide the smallest clean engine change that removes it,
whether it is worth the engine's added surface, and whether one change covers several reports.
Read `docs/dev/client.md` and the engine's code; change nothing. Report (or post on the named
issue): per report, the verdict (engine change, client-side pattern, or not worth it), the
change, the files it touches, and the order of the PRs.

## Research (the researcher)

Read-only web research for a question the integrator asks (a score edition, a file format's
specification, a crate, an algorithm). Quote the source for every fact: the URL and the passage.
For anything the project might use (code, data, scores, samples, fonts), verify its licence from
the source itself and say whether it is compatible with GPL-3.0-only and public-domain-only rules
where they apply (#2304: public domain only, never grabbed MIDI files). Say what you could not
confirm. Change no files in the repository.

## Performance PRs (anyone who builds, reviews, or merges one)

A change made to be faster or cheaper is not merged before it is measured, and the measurement
must show what it claims (owner, 2026-12-03, after a table that showed savings nobody measured).

- **Measure the real thing.** The headline is measured: process CPU (or GPU time) per second, on
  a release build of `main` and of the branch, the same machine, window size, scene, and settings,
  several runs each, with the spread. Performance measurements may run the game **in a window on
  the owner's desktop** and attach profilers (`top -pid`, `ps -o %cpu`, `sample <pid>`): one window
  at a time, sound off, closed when done. Offscreen timings are supporting evidence, not the result.
- **Measured or computed, said for every number.** A per-frame cost times an assumed frame rate is
  a computation, not a saving; label it so, and never put it in the headline. No column whose
  meaning needs explaining: a table is `case | main | branch | how measured`, in plain units.
- **Say plainly what it does**, including "no saving" and "worse" cases: a cheaper frame drawn as
  often, a saving only on some displays or settings, a per-frame cost that rose.
- **No merge without a real saving** that is worth the added complexity (the PR body counts the
  lines, the new state, what goes stale if an input is forgotten, and the test that guards it). A
  perf PR stays a draft until its numbers are in; a reviewer judges them, and the integrator merges
  only when they show the claim. If they don't, the PR is closed or cut down, not merged on hope.
- **Look before building, log after closing.** `docs/dev/optimizations.md` lists what was tried and
  rejected, with the numbers: check it before proposing a performance change. A performance PR or
  issue closed as not worth it gets an entry there.

## Merging (the integrator, and a finisher told to merge)

One PR at a time (`docs/dev/merging.md` "The integrator's merge"):

1. `ops/agents/queue.sh` shows every open PR's state; a conflicting one goes to a conflict
   resolver or a finisher.
2. `ops/agents/merge-check.sh --merge PR` waits for CI, checks the squash (conflicts, the file
   list, scope, reverts, the `Review` comment, the mergeable state), and squash-merges only if
   every check passes. Read its output, the squash's file list included, before trusting it. Its
   known quirks are in `docs/dev/merging.md` "The integrator's merge". Only the integrator ever
   merges by hand, and only as that section says; a finisher whose `merge-check.sh` fails
   reports instead.
3. After the merge, check `main`'s CI; a red `main` is fixed before anything else.

## Always

- Commit messages end with the `Co-Authored-By:` line for the model you run on (the spawn
  message may override).
- If a command or tool call is denied, or a host is unreachable, don't work around it; report it.
- A test that fails once and passes on a rerun is filed as an issue (`gh issue create`, titled
  `Flaky test: <name>`) with the failure's output and its seed or input, and named in the report;
  never only called "flaky". A proptest failure is never flaky: commit its regression file (the
  `proptest-regressions/` entry) and fix or file the bug it found.
- Report briefly: decisions you made that the input left open, anything you were unsure of or
  could not verify. Then stop.

## Local agents only

- **Setup.** The worktree sandbox refuses some commands, so:
  - put cargo on the path with `export PATH="$HOME/.cargo/bin:$PATH"` (a command that starts with
    `source ~/.cargo/env` is refused), or call `/Users/janne/.cargo/bin/cargo`;
  - write a commit message or PR body with the file tool and pass it with `git commit -F <file>`
    or `--body-file <file>` (compound commands that mix git with heredocs are refused);
  - put a long sequence of commands in a script and run it with `bash <file>` (shell functions
    are refused in some worktrees).
- **Build in a slot** ("Build slots" below): anything that runs cargo takes one first. Never work
  in `/Users/janne/projects/warlock` itself (the main checkout). The integrator's scratchpad
  (SCRATCHPAD) is shared: prefix your files with `<SLUG>-`, and never touch another agent's.
- On macOS `cargo xtask golden` is advisory: use `--local` to look at captures.
- **Purge before the final report**: release your slot and delete your `<SLUG>-` scratch files.
- **Background shells.** Wait on your own work, never on the machine's: start a long command
  with `run_in_background` and wait for its own completion, or poll its own output file. Never
  loop on `pgrep -f "cargo test --workspace"` or similar: other agents' builds keep such a loop
  alive for hours, and `pgrep -f <text>` also matches the waiting loop's own command line, so it
  never ends (2026-12-03: one agent left 25 such loops). Wait on a PID or an output file. Before the final report, stop every background shell and monitor you started
  (TaskStop) so none outlives you.

## Build slots (local agents)

Each machine has a fixed set of **build slots**: a permanent git worktree with its own Cargo target
dir, reused by agent after agent (the owner, 2026-12-03; per-agent worktrees and target dirs had
left 41 GB of forgotten builds). Disk is bounded by the slot count, and a build reuses whatever
the previous agent built. `ops/agents/slot.sh` runs them; the slots live in
`~/projects/warlock-slots/slot-<n>` on the Mac (worktrees of `/Users/janne/projects/warlock`) and
`/build/slots/slot-<n>` on the Linux build box (worktrees of `/build/ascmearc`), 4 on each.

- **At most 4 agents build Rust per machine** (the owner, 2026-12-03): anything that runs cargo
  holds a slot, one slot per agent. An agent that only reads (an auditor, a reviewer that runs
  nothing) needs none. Never build outside a slot.
- **Acquire first**: `ops/agents/slot.sh acquire <SLUG> [BRANCH]`. With a BRANCH it checks out
  `origin/<BRANCH>` if that exists (a PR's branch), else a new BRANCH from `origin/main`; without
  one, a detached `origin/main`. It prints `WORKTREE` (work there), and `CARGO_TARGET_DIR` and
  `CARGO_BUILD_JOBS` (4 on the Mac, 6 on the box): give every cargo command both. Don't clean the
  target or refresh it: just build. If every slot is busy it exits non-zero: wait a few minutes
  and retry, or report; never fall back to a worktree of your own.
- **Release before the final report**: `ops/agents/slot.sh release <SLUG>`. It refuses while
  anything is uncommitted or a commit is not on origin; push first, or pass `--discard` when the
  work is meant to be thrown away. It resets and cleans the worktree (never the target), deletes
  the branch it checked out, and frees the slot.
- **The integrator, at least once a day**, runs `slot.sh status` on each machine (lock owner and
  age, branch, target and incremental sizes) and `slot.sh trim` (deletes the free slots'
  `incremental/` data and names a target still over 40 GB, `--max-gb N`). A lock whose agent is
  gone is cleared with `slot.sh release <its SLUG>`, `--discard` once what it holds is judged
  worthless. `slot.sh init 4` creates a machine's slots (it skips those that exist).

## The Linux build box (caccy; local agents)

`caccy` is a Linux machine (Arch, 24 threads, 31 GB RAM, an NVIDIA GPU and Mesa lavapipe) that
takes the heavy work off the Mac: `cargo build --workspace`, `cargo test --workspace`, clippy,
`cargo xtask golden` (Linux with lavapipe, as CI: authoritative), `cargo xtask smoke`, the window
smoke test under its own Xvfb, the web smoke test, and performance measurements on a real GPU
(`--capture`, `cargo xtask clip`, timings), so no game window opens on the owner's Mac. Checks
that need macOS stay on the Mac, and CLAUDE.md "Workflow" still asks for the full local check
on macOS before a PR (a cloud agent's PR runs it on Linux instead).

- **It is optional**: the owner may shut it down or stop its SSH at any time. Before using it,
  check `ssh -o ConnectTimeout=5 caccy true`; if that fails, do the work in a Mac slot (or in
  the cloud), and don't wait for the box. If it drops in the middle of a job, rerun the
  work elsewhere, and on your next use of the box release your slot there. Never depend on it for
  a merge.
- **Reach it** with `ssh caccy '<command>'`. Its login shell is **fish**: no heredocs, `; and`
  or `&&` to chain, `set -x NAME value` to export. A longer sequence goes in a bash script,
  copied next to your slot and run there: `rsync <SCRATCHPAD>/<SLUG>-run.sh
  caccy:/build/slots/<SLUG>-run.sh`, then `ssh caccy 'bash /build/slots/<SLUG>-run.sh'` (piped
  into `bash -s`, its output was lost); delete it when done.
- **Build in a slot there** ("Build slots"): `ssh caccy 'bash
  /build/ascmearc/ops/agents/slot.sh acquire <SLUG> <BRANCH>'` (the script from the shared clone
  `/build/ascmearc`, whose checkout stays on `main` and nobody works in), and release it the same
  way. Everything
  stays on the box's build disk, never under `~` (`/home` is nearly full).
- **Get your code there through GitHub**: push your branch from the Mac; `acquire` fetches it.
  The box can push too (`gh` and an SSH key are set up), so a fix made there can be pushed from
  there. A Mac slot and a box slot are separate: release each one you took.
- **Load**: if `uptime` shows a load over about 24, run only what you need there and keep the
  rest light.
- **Long runs under `nohup`**, writing to a log beside your slot (`/build/slots/<SLUG>-*.log`),
  and check the log: an SSH connection can drop in the middle of a run and take a foreground job
  with it.
- **In a PR, name the platform, not the machine**: "On Linux" and "On Mac" (owner,
  2026-12-03: "we don't need specifics in the prs"), never the box's name or its hardware.
- **Disk**: a target dir after `cargo build --workspace`, `cargo test --workspace`, goldens, and
  smoke takes about 30 GB; `/build` holds about 1.7 TB. Check `df -h /build` before starting a
  build and don't start below 100 GB free.
- **Pick the GPU explicitly**: the box has two Vulkan devices and wgpu's default may take either.
  For `cargo xtask golden`, the smoke tests, and any capture meant to match CI, use lavapipe:
  `WGPU_BACKEND=vulkan VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json`. For a measurement
  on the real GPU, `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/nvidia_icd.json`.
- **Clean up before the final report**: release your slot and delete your
  `/build/slots/<SLUG>-*` files. Leave nothing running: wait on your own commands,
  never on a `pgrep -f` loop, and never `pkill -f` a pattern your own ssh command line contains
  (it kills your session).
- **Never `sudo`**. A missing package or tool is reported to the integrator, who asks the owner.
