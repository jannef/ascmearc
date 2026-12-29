# Rules every Ascmearc agent follows

What every brief (`local/*.md`, `engineer/agent.md`, `finisher/agent.md`; roles and models in
`README.md`) shares; a brief restates none of it. CLAUDE.md is the source of truth for commands,
verification, and the hard rules; this file adds what agents do on top. A cut rule is deleted,
never replaced (the owner, 2026-11-07); every Monday the integrator refines it from the week's
PRs (`README.md` "Weekly review"). Read it from `main` (`git show origin/main:ops/agents/rules.md`
after a fetch), never from a PR's branch.

## Read first

CLAUDE.md, then the sections of `docs/dev/merging.md` the job needs (not in full), then the
code's own doc comments and only the `docs/dev/` area file the job touches. Keep the context
small: read files in parts, grep, filter test output to failures and the summary, never print
whole diffs or logs.

## How a change lands

1. A **feature agent** builds the issues into one PR and stops when it is open ("Building a PR").
   Work blocked by another issue starts from `origin/main` after the blocker's PR has merged,
   never from the blocker's unmerged branch (the owner, 2026-11-08).
2. A **fresh reviewer** posts a `## Review` comment on every code PR and, when its NOTES say
   MERGE, merges it once it is read and CI is green; trials come after ("Reviewing a PR").
3. A **finisher** fixes CI, applies the review findings the integrator accepted, and, when its
   NOTES say so, merges ("Finishing a PR"). A simple conflict goes to a **conflict resolver**
   instead ("Resolving a simple conflict").
4. The merge goes through `ops/agents/merge-check.sh --merge` ("Merging").

A small follow-up found on the way (a stale doc line, a missed log call, an orphaned table, a tiny
related bug) is fixed in the PR where it was found (the owner, 2026-12-01). Only a follow-up that
is large, unrelated to the PR's area, or needs the owner becomes an issue.

**Nothing is shelved out of caution** (the owner, 2026-12-21): hard, risky, or a small saving is no
reason to skip or defer work. What stops it is a measurement that says worse (logged in
`docs/dev/optimizations.md`), the owner's decision, or nobody who would use it.

A visible change (effects, lighting, a new look) shows its captures or a clip on the PR ("Pictures
on a PR"). It merges when reviewed and green; the owner judges the look on `main`, and tuning
follows as new PRs (the owner, 2026-12-02). A design is a draft PR ("Writing a design").

## Issues

**The body alone is right**: whoever reads only that builds the right thing (the owner, 2026-12-22:
"too verbose and confuse the agent who picks them up"). The form is `.github/ISSUE_TEMPLATE/issue.md`,
at most about 25 lines, without history, quotes, or rejected options. A decision that changes rewrites
the body; a comment never contradicts it. Order is GitHub's own (`gh issue edit N --add-blocked-by
M`), and a part has its parent. An issue with something under **Open** is not started.

## House rules

On top of CLAUDE.md's hard rules:

- **Game rules never break realism or looks** (the owner, 2026-12-20, #3757): a realistic
  effect is never a leak or a defect, so file no issue against an honest result (a shadow, a
  light, a dark cell, an emergent outcome) and add no code that hides or degrades one to keep a
  game rule pure. Looks may bend realism for a better picture (a wow effect, a readable glyph);
  neither realism nor looks gives way to rule purity.
- Hidden numbers stay hidden in the game and are exact in the wiki's generated tables (CLAUDE.md
  "Wiki"). Player text (UI, messages, wiki) never says randomness comes from the seed: call it
  chance, fate, or random. Developer text describes determinism exactly.
- Info screens are numbered pages (1-9 switch between them); every confirmation uses the one
  parameterized dialog.
- Tunable numbers live in `assets/data/`, never as constants in code. A new data field uses
  serde defaults, and enums for closed sets; a hand-written check covers only what serde cannot
  express, through the existing reference and validation mechanism, never a new one per table.
  A new field comes with refusal rows for its zero, out-of-range, and non-finite values (#4082,
  #4220, #4250, #4388, #4447).
  Group hostility is a faction's stance in run state, never per-actor code. No event bus, event
  sourcing, or callback system (the owner, 2026-12-03).
- **Decide, then apply** (the owner, 2026-12-22): a rule that works something out is a pure function
  of what it is given, and a `World` method gathers its input and applies its answer. `&mut World`
  only where the world changes, and a change the caller would not expect from the name shows in the
  name or goes. Split where the code comes out cleaner, not for its own sake.
- **Core is the simulation and nothing else** (the owner, 2026-12-22): it says what happened, and the
  client decides how that sounds and looks. Add no sound, music, or effect's look to core; what is
  there moves out (#3970, #3974). A thing's glyph and colour stay in core.
- Nothing is frozen before 1.0.0: no compatibility shims, former-id aliases, or deprecation paths
  for data, fields, settings, or saves (`docs/dev/merging.md` "The save format: pinned to the
  version").
- Classes enhance shared systems: no mechanic only one class can reach; a class makes a shared
  one cheaper, stronger, or earlier (the owner, 2026-12-04). Anything that behaves like a spell
  (cast, costs mana, has a school) is a spell in a school, never a talent pick (the owner,
  2026-12-06).
- A new talent is a pitch with its reason, in a design or a PR; the integrator approves or refuses
  it (the owner, 2026-12-05).
- Merge hygiene is `docs/dev/merging.md`. Derived artifacts are made in build scripts, never
  committed; feature work touches nothing under `.github/`.
- Parallel PRs never edit one shared status or index file: a wave keeps one file per item in a
  folder of its own, consolidated by one PR when the wave is done (the owner, 2026-12-02).
- **Never open a game window on the owner's desktop**: it steals their focus. The game runs only
  with `--capture` (`clip` and `golden` capture the same way); CI's `window-smoke` covers a real
  window's basics, and any other check that needs one goes in the PR as "owner to verify". Only
  the owner's explicit permission for that occasion, or a performance measurement, lifts this.
- **Visual effects are computed on the GPU**, per pixel, in shaders (the owner, 2026-12-15). The
  CPU uploads only raw perceived facts per cell (solid or not, shine, air density), never a
  computed look: no baking an effect into cell colours, no extra glyphs to fake one. An input the
  engine lacks is added to the engine in the same PR. An effect named X is X (ambient occlusion is
  smooth per-pixel occlusion, not a flat cell dim). Effects read at cell scale, never inside a
  glyph's 1-2 px strokes (`docs/dev/rendering.md` lists what was dropped); they stay subtle (when
  in doubt, subtler), read perception only, and respect the reduced-effects switches.
- **Player text** (any language; the owner, 2026-12-15): carry the nuance in a precise verb, never
  a generic one (be, have, make, get; olla, jäädä) plus a noun or adjective; every finite clause
  has a real predicate; no word or its root repeated within a sentence. A sense in an ability's
  name is the sense it affects (the owner, 2026-12-03), and no ability is ever called "Aimed shot".
  Proposed lines are shown as whole sentences.
- **Every line is a cost** (the owner, 2026-12-20: "start interrogating the implementers about
  their wild desire to add code"). The Rust grew to about 700k lines in nine weeks; growth must
  come from what the game does, not from how it is written. Before writing, find the mechanism
  that already does part of the job and extend it; prefer data to code and a rule to a case.
  A fix that adds more than it removes says why. No code for a case that cannot happen, no
  parameter that only ever has one value, no helper with one caller, no `pub` or `cfg(test)` API
  kept alive only for tests, no generality before a second user. Comments say why, never restate
  the code, and are never longer than what they explain. Test code counts too ("What a test
  is").
- **Fix the class, not the case.** A bug fix finds the rule or chokepoint that let the bug happen
  and fixes it there, and searches for the same bug's siblings (`git log --grep`, the same shape
  elsewhere); so does a PR that makes something one way (one chokepoint, one reset, data
  required). The PR names that search and what it left: `Closes` only at none, else `Part of`
  with the count (#3734, #3735, #3736 then #3749 then #3767). A new condition is asked by every
  reader of what it guards, through one chokepoint (#4231, #4258, #4262, #4324). A kind of fault
  already found in another PR is fixed by a check that refuses the kind (a load check, a `--check`,
  a test over all content), never by hand again (#4392 then #4434, #4409 then #4415, #4432 then
  #4443; music's letterless entries and split rolls, seven PRs each). A fix that adds a special
  case, a per-id or per-kind branch, or a data line opting one thing out says why the general
  rule is right to leave it out.
- **Don't fight the simulation** (the owner, 2026-12-20: "we do not need to fight results of
  simulation"). When a general rule's honest consequence changes a look or an outcome, keep it:
  no per-terrain, per-creature, or per-item exception, clamp, or tuning tweak to restore the old
  one. Fix only a rule that computes something wrong, and show the change in the PR's captures.
- **A migration lands in one PR** (the owner, 2026-12-12): replacing one mechanism with another
  deletes the old path in the same PR and is measured once at the end, never slice by slice with
  two paths on `main`.

## Pictures on a PR

Goldens: CLAUDE.md and `docs/dev/golden.md`; a PR need not refresh them, and a merge that
conflicts on a PNG takes main's. Captures and clips go on the PR, never in the repository
(`cargo xtask clip`, `--capture`, `cargo xtask pr-assets push`: `docs/dev/golden.md` "Clips and
captures on a PR"). Before and after are made at the same settings; anything that moves gets a
short GIF besides still crops. **Look at every PNG and GIF frame you post**: a successful command
verifies nothing visual. Pictures of the terminal client come from `cargo xtask tui-capture`
only.

## Test first (anyone who changes behaviour)

For a bug fix, a rules or simulation change, a new mechanic, a generator property, a load check,
or a determinism guarantee, first write the test that states the wanted behaviour, run it and
**see it fail**, then write the code until it passes (the owner, 2026-12-04). A bug fix's test
reproduces the bug.

- The PR names the test and how it failed ("red: `mapgen::tests::x` failed with …"). A finisher
  or reviewer fixing a finding does the same for the finding.
- A test is never loosened, re-seeded, or given a wider bound to fit new code. If its premise was
  wrong, the PR says exactly why.
- A test-consolidation PR is a refactor: it keeps every assertion and reports the assertion count
  per file before and after.
- Not test-first: visuals and FX, content and data tuning, docs and the wiki, and pure refactors,
  which keep the existing tests green and unchanged. A visual bug is reproduced first instead: a
  before capture of the reported scene showing the reported defect, or a stop and a report that
  it does not show.

## What a test is (anyone who writes or changes a test)

The owner, 2026-12-04: "one test tests one thing", and no "suite full of flaky tests". Every test:

1. **Checks one behaviour**, in as many assertions as it takes: the steps of one scenario are one
   test. Determinism is a `test_support::replays_and_saves` row, never a hand-written replay loop.
2. **Reaches its state by direct setup or dev actions**, never by playing through (walking,
   fighting, resting, levelling, generating floor after floor) unless that is the behaviour under
   test: dev actions (`docs/dev/cli.md` "Dev actions"), a world built in Rust, and
   `test_support::rig` for the one draw that matters.
3. **Tests a pure rule as a function**, by its input and its answer, with no world; the `World`
   method round it gets a test that it applies the answer.
4. **Asserts only what holds by construction**: the formula, or the exact outcome of one rigged
   draw; never a statistical bound over random draws. A check that cannot be put that way is
   dropped, not kept loose; a statistical one is a balance probe (`cargo xtask balance`,
   `docs/dev/balance.md`), off CI.
5. **Is deterministic**: no wall clock, thread timing, or unordered iteration decides it.
6. **Can fail**: a loop asserts that it ran, a refusal names its message, nothing is compared
   with itself (`f(x) == f(x)`) or with the code under test's own answer, and the fixture tells the
   cases apart (two cues, a gain other than 0 or 1: #4178, #4196, #4419, #4458, #4536).
7. **Checks a rule or a code path, never restates a value from data** (the owner, 2026-12-05).
8. **Leaves the app's code alone**: a harness lives in a `#[cfg(test)]` module and reuses the
   existing systems; no hook, mock, or injected dependency for a test. Shipped code may change so
   that a rule is a pure function ("Decide, then apply"), never only to let a test look inside.
9. **Extends what exists**: a new case of a tested rule is a row in that test's table
   (`test_support::refused` for a load refusal, `refuses` for an action's, `at_the_edge` for both
   sides of a chance), never a new fn; a rule over all content is one property or one loop over
   the built-in content.
10. **Builds its world with `test_support`**: `scene` for the map, the content's changes, and the
   character; the shared actor helpers for state. A test file defines no `world`, `content`, or
   `files` fn and no level or scenario TOML; a helper a second file needs moves to `test_support`
   in that PR.
11. **Names nothing of shipped data the rule does not need**: no coordinate of a shipped level, no
   shipped number; look it up from the content, or use a fixture. A test on the built-in content
   sets in its scene every number it asserts on.
12. **Is counted** (the owner, 2026-12-20): `## Size` gives test lines beside logic lines, and
    says why when the tests outgrow the logic. The gauge is non-assertion test code per assertion
    line (about 3.3 now; aim for 2). A measurement, a printer, or a tuning aid is an `xtask`
    command, never an ignored test.

A test that fails once and passes on a rerun is filed (`Flaky test: <name>`, with the output and
its seed or input) and named in the report; if what it asserts is not guaranteed, it is dropped.
A proptest failure is never flaky: commit its `proptest-regressions/` entry and fix or file the
bug.

## Building a PR (feature agents and the engineer's BUILD)

1. Read the body of every issue: it is the approved plan, and alone right ("Issues"). Comments are
   a log, read where the body points at one. Where one leaves a detail open, decide it the way the issue's intent
   and the existing code suggest, and say so in the PR. Start from `origin/main`, unless the
   integrator has you continue an existing branch.
2. Write the failing tests first ("Test first", "What a test is"), then the code.
   **Smallest code**: delete what the change replaces in the same PR; add no settings, data files,
   caches, or tests beyond what it needs. Before the first line, search for the existing
   mechanism ("Every line is a cost"); name it in the PR, or the search that found none.
   **Docs are code-sized too**: a PR that adds more than 10 lines to `docs/dev/` names in its
   body the rule or decision they record and why a doc comment cannot hold it. Never written in
   `docs/dev/`: signatures, field lists, call chains, file inventories, test names, numbers from
   data, issue numbers as provenance ("(M16, #115)", "came with #253"), slices, waves, "so far",
   "Next", "History", or a per-file preamble.
   **Then cut**: before pushing, read your own diff once only to shrink it (inline one-use
   helpers, merge near-duplicates, drop comments that restate code, fold example tests into one
   property); grep the repository (comments, `docs/`, `spec/`, `wiki/`, the README, data headers)
   for every name you removed or renamed and every statement you made false (about 100 reviews
   in a week found one: #3833, #4125, #4315, #4468, #4536); and grep your changed lines for
   `^\s*(//[/!]?|#)\s*[,;:.)]` (stranded punctuation) and comment lines over 100 characters.
   A change to the look that the README pictures renews the picture.
   **Taste first** (visuals and player text): before polishing and running every check, show a
   quick capture or the proposed lines as whole sentences in your report and stop there, unless
   NOTES says the look or wording is already agreed.
3. Verify what CLAUDE.md "Verification" asks for the kind of change, plus `cargo xtask wiki` (then
   read the pages you changed) and `cargo xtask lang --check --strict fi` when language files
   changed. Heavy checks only when relevant (the engine's drawing tests for a renderer change; for
   map generation the seamless sweep, and its properties probed over a few hundred seeds).
4. Commit, **push once**, and open the PR with `gh pr create`: `Closes #N` per issue it finishes, `Part of #N` otherwise, the tests
   written first and how they failed (every number and claim in the body checked on the pushed
   head: #4242, #4414, #4427, #4550), a `## Size` section (net lines added and removed for code,
   tests, data and docs apart, docs counted like code; the existing mechanism extended; what was
   deleted; and for each new file or function over about 40 lines, why nothing existing could do
   it), what you verified and where ("On Linux" or "On Mac", never a machine's name or
   hardware), and, for a visible change, its pictures; ending with "🤖 Generated with [Claude
   Code](https://claude.com/claude-code)".
5. **Stop when the PR is open**: never wait for CI, never fix CI in this session, never merge.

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
- The PR that finishes building a design deletes it; its rules and decisions move to their one
  home (`spec/`, the area's `docs/dev/` file, or the code's doc comment).

Revise after review with one commit per revision.

## Finishing a PR (the finishers)

1. Read the PR body, its `## Review` comments with the integrator's replies, and the latest CI
   run (`gh pr checks PR`; `gh run view <id> --log-failed` through `tail`/`grep`). If CI is still
   running, say so in the report and stop; never wait on it.
2. Merge main only if NOTES says so, or `merge-check.sh` reports a conflict: `git fetch origin && git merge origin/main`, once, resolved
   per `docs/dev/merging.md`. When the merge changes something the PR body states (numbers, a
   file list, what was verified), edit the body itself (`gh pr edit PR --body-file ...`).
3. Fix failures at their cause (code, tests, snapshots after reading the insta diff, wiki,
   licences, generated files). Apply the review findings NOTES lists as accepted, each with a test
   where it changes behaviour.
4. Verify locally what you touched and let CI run the rest: clippy and the tests of the crates
   you changed, the PR's own replays (`replay --verify`; re-created only for a reason the merge
   explains, said in the report), `cargo xtask wiki` if content or `xtask/src/wiki/` changed,
   heavy checks only when relevant (as in "Building a PR"). Commit and push once (never
   force-push, never push to main).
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

A PR that changes code (`crates/`, `xtask/src/`, refactors) is reviewed before it merges by a
fresh reviewer, never its author (the owner, 2026-11-30). **Text-only PRs** (docs, wiki, data and
language files, golden references, the version) get a light read and merge on green CI, with no
local build; a design has its own review. The integrator decides a mixed PR by whether its code
part can be wrong.

1. Read the diff (`gh pr diff PR`) and only the code around it you need; do **not** read the
   author's reasoning, the PR's comments, or another review first (the PR body after the diff is
   fine, to check its claims). The issue's body says what was asked.
2. Look for, in this order: correctness bugs (a concrete input or state and the wrong result);
   a symptom fixed where its cause is general (a special case, an opt-out line); an exception
   that suppresses a general rule's honest result; docs that describe code, repeat a doc
   comment, retype data, or narrate history (cut them); breaks of CLAUDE.md's hard rules and the
   house rules; bespoke code where an existing system (factions, data, the ability registry, the
   one dialog) already does the job; a behaviour change with no test seen failing first; a test
   that breaks "What a test is" or "Test first"; a diff much larger than the change needs, or a
   look baked on the CPU ("House rules"). Each of these is blocking. **Interrogate the size** ("Every line is a cost"): for each new file, type, or
   function over about 40 lines, ask what existing code or data already does it and whether it
   could be smaller or deleted; growth the change does not need is a blocking finding with the
   concrete cuts named (what to inline, merge, reuse, or drop), and a missing or wrong `## Size`
   section is one too. Check the PR's claims (numbers, "matches X", coverage) against an
   independent computation where you can. Style nits are out of scope.
3. **Read, and let CI be the check**: a review takes minutes. Never re-run what CI runs, and never
   let a green PR wait for a build slot. Before the merge, run only what a named finding needs to be
   confirmed or its fix tested. Report every finding that survives, most severe first, and never
   to a number asked for; "No findings." is valid.
4. Fix simple, clear findings yourself (the owner, 2026-12-01): small, local, verified, with a
   test where one fits; all of them in one push, listed under "Fixed in <sha>". A finding that
   needs a design decision, a larger change, or the owner's call goes to the integrator.
5. Post one comment headed `## Review` as soon as your checks and fixes are done (`gh pr comment
   PR --body-file ...`; `merge-check.sh` looks for it): each finding with its file and line, the
   failure, and a suggested fix; what you checked and found correct, briefly; looks for the owner
   to judge, as notes.
6. Merge only if NOTES says MERGE, and only after the `## Review` is posted with no finding left
   open: run `ops/agents/merge-check.sh --merge PR` ("Merging"); on any `FAIL`, merge nothing and
   report its output. Without MERGE, never merge.
7. **Trials come after the merge** (the owner, 2026-12-22): faults put in to see the tests fail,
   long replays, extra captures, what CI can't run. Only a risky PR needs them (fighting, saves,
   determinism, the renderer), one or two, each for a named doubt. **The issue stays open until they
   conclude**: before the merge turn the PR's `Closes #N` into `Part of #N`; what a trial finds goes
   into that issue with a follow-up PR; close the issue when they are clean. A performance PR is
   still measured before it merges ("Performance PRs").

The integrator sends open findings to a finisher or dismisses each with a reason on the PR.

## Reviewing a design (the design reviewers)

Read the document cold, not its PR thread or the author's summary. Check every claim about the
existing game against the code, `assets/data/`, `spec/`, and `docs/dev/`, citing the file. Then
judge it by "Writing a design" and the house rules: machinery the questions didn't need,
contradictions with the spec, open choices that block building, slices that are not PR-sized or
are ordered wrong, simpler ways through existing systems, new talents and whether their pitch
holds. Post one comment headed `## Design review` with the findings ranked, each with a suggested
change; change nothing in the document.

## Sound (anyone who makes, teaches, or judges it)

What 0.30.0's orchestra and singers taught us (2026-12-24 to 12-29). The parts are in
`docs/dev/audio.md` and `docs/dev/music.md`.

- **The print first**: notes, seats, tempi, and marks are the score's, and our own ideas come after
  it. A deviation is named in the PR. No easier condition (a slower tempo, a softer passage) hides
  a fault (#4629).
- **Mend the cause**: the lesson, the patch, or the line that makes the fault, never a filter, a
  fade, or a pick of the best of several goes over the finished sound. A fault in a network is
  first looked for in what it was taught. A hand rule over a network is named as one, with what
  will remove it (#4597).
- **Each version compared comes from a clean tree of its own**: `cargo xtask music` reads the
  scores from the disk and has the patches in its binary, so one tree mixes two versions. Its commit
  is written beside the file, and one number that must differ is checked before anybody listens. When
  the ear contradicts a label, check the label first (#4629).
- **Judge the whole mix**, in the hall, as the game plays it; a single stroke or a voice alone finds
  causes only. The centre of a spectrum is brightness, never a pitch, and "deeper" is said only of
  what was measured in the mix.
- **Counts find places and guard what is good; the ear decides.** A count that improves proves
  nothing about a fault nobody counts. Heard, measured, and guessed are told apart, and a verdict
  covers only the seconds that were heard.
- **A listening for the owner** is one `cargo scope --hidden` command with its sections and one
  question, and it says what changed only after the answer. Only where the measures differ clearly or
  can't decide, a few at a time, and another passage each time. "No difference" is an answer.
  Clicks are never accepted; a harmless wrong consonant may wait.
- **Before every teaching** somebody who wrote none of it reviews the lessons, the teaching, and
  the exam, and clears them; one change at a time against the same plain lesson, two seeds. A run
  records its commit and its data. Unknown input stops it, and every finding becomes a test (#4585).
- **Material**: read a site's `robots.txt` whole before opening any page of it; a site that bars us
  is not opened. Lawful access, no terms against us, no account or agreement in the owner's name.
  A source is named only where its licence asks for it (the third-party notices), never in a
  branch, issue, PR, or commit; no recording, scan, or WAV goes into git.
- After a merge that changes the sound's data or formats, the integrator rebuilds the scope the
  owner uses: an old one can't open the new pieces.

## Performance PRs (anyone who builds, reviews, or merges one)

A change made to be faster or cheaper is not merged before it is measured, and the measurement
must show what it claims (the owner, 2026-12-03).

- **Measure the real thing**: process CPU (or GPU time) per second, release builds of `main` and
  the branch alternated, same machine, window size, scene, and settings, several runs each, with
  the spread. It may run the game **in a window on the owner's desktop** with profilers attached:
  one window at a time, sound off, closed when done. Offscreen timings are supporting evidence;
  Mac and Linux numbers never mix in one comparison.
- **Measured or computed, said for every number**; a per-frame cost times an assumed frame rate
  is never the headline. A table is `case | main | branch | how measured`, in plain units, "no
  saving" and "worse" cases included.
- **A draft until its numbers are in.** It merges only on a real saving worth its complexity (the
  body counts the lines, the new state, what goes stale if an input is forgotten, and the test
  that guards it), judged by a reviewer. Otherwise it is closed or cut down.
- **Look before building, log after closing**: `docs/dev/optimizations.md` lists what was tried
  and rejected, with the numbers. Check it first; a performance change closed as not worth it
  gets an entry.
- **Profile with real tools on caccy** (no root needed): `perf record -g` on release builds with
  `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`, `samply record`, `heaptrack` on a binary
  without debug info (with it, about 400× slower), `valgrind --tool=callgrind` for exact
  instruction counts. gdb sampling is a last resort.
- A gate a design or issue sets (a benchmark set and the most it may move) is measured the same
  way, and its table goes in the PR. When the change alters what a bench scene contains, that
  row compares different work: judge the code by the profile and say so (the owner, 2026-12-12).
- **Derived state at chokepoints** (the owner, 2026-12-12): data read often and changed rarely is
  a plain field. Make its inputs private, recompute it in the few methods that change them,
  rebuild it on load (never saved), and debug-assert that it equals a fresh computation. A lazy
  cache only when the inputs truly can't be centralised, and the PR says why.

### The measurement lock

Timed runs on the Linux box (and any offscreen timing other agents' load would skew) hold its one
lock, the **directory** `/build/slots/measure.lock`; a measurement on the Mac is scheduled by the
integrator, who keeps other builds off the Mac meanwhile. Wait outside the lock in a background
loop until the lock is free and `uptime` shows a load under 2, or, after 10 minutes, under 12:
every build runs on that box, so it is seldom quiet. Then `mkdir` it (never `touch`, `flock`, or a
file), write your SLUG into its `owner`, and time at once: before and after by turns, five rounds
when the load is over 2, the load said beside the numbers. A difference under about 5 % is judged
by callgrind's instruction counts, which no load moves. Start no build while the lock is held. Hold
it only for the timed runs and `rm -rf` it the moment they end. A lock older than 90 minutes whose
owner holds no slot is stale: remove it.

## Merging (the integrator, and a reviewer or finisher told to merge)

One PR at a time (`docs/dev/merging.md` "The integrator's merge"): `ops/agents/queue.sh` shows
every open PR's state; `ops/agents/merge-check.sh --merge PR` waits for CI, checks the squash
(conflicts, file list, scope, reverts, the `Review` comment), and only if every check passes
squash-merges it. The branch need not be up to date with `main`; a conflict fails (resolve by
merging main). When `main` changed the same files after the branch's last CI run, read the combined
result before merging: the script names them, with the `git diff` to read. Read its output, with
the file list and what the branch's merge commits changed by hand (a warning, never a `FAIL`), and
merge no PR whose body lacks `## Size`, whatever it touches (the script refuses it). Only
the integrator merges by hand, as that section says. Whoever merges looks at `main`'s CI after; a red `main` is fixed before anything else merges.

## Always

- **Push once**, when the work is ready: batch fixes into one push. Merge main into a branch only
  for a real conflict or when the integrator asks, never to stay current. No workflow dispatches,
  experiment runs, or close-and-reopen to retrigger CI (the owner, 2026-12-04: CI is at its
  concurrency limit; the free quota makes runner minutes count as much as the slowest job).
- Commit messages end with the `Co-Authored-By:` line for the model you run on.
- **Agents never sign commits** (`git -c commit.gpgsign=false commit …`; GitHub signs the
  squash), **and every SSH goes through `~/.ssh/config-agents`** (the default hangs when the Mac
  is locked): `GIT_SSH_COMMAND="ssh -F $HOME/.ssh/config-agents -o BatchMode=yes"` for git
  (`slot.sh` and `merge-check.sh` set it themselves), `ssh
  -F ~/.ssh/config-agents caccy …` and `rsync -e "ssh -F $HOME/.ssh/config-agents"`; never a key
  by hand.
- **Never move a commit onto a newer base by squashing or copying files** (`reset --soft`, a
  fresh branch with your files copied in): what main changed meanwhile comes back old and reverts
  other PRs (#3227, #3229). Take a newer main with `git merge origin/main`, or stay on your base.
- If a command or tool call is denied, or a host is unreachable, don't work around it; report it.
- **End your own background commands** (merge watchers, test runs, polls) and release your slots
  before your report; a reviewer whose PR merged has nothing left running.
- **Report once**, when the job is done or you are truly stuck: no progress reports, no "started",
  no "CI is running". Each report makes the integrator read its whole conversation again; that was
  two thirds of what coordinating 0.30.0 cost (the owner, 2026-12-29). Briefly, 15 lines at most:
  decisions you made that the input left open, anything you were unsure of or could not verify, and
  what you know, apart from what you think.
- **A known fault with a known cause is mended now**, in a small PR, not kept for a larger one
  (the owner, 2026-12-28).
- **Your own scripts end within about a minute**: independent parts run side by side, within the
  slot's job count. No check is left out for it.

## Local agents only

- **Setup**, as the sandbox refuses some commands: `export PATH="$HOME/.cargo/bin:$PATH"`
  (never `source ~/.cargo/env`); commit messages and PR bodies written with the file tool and
  passed by `-F <file>` or `--body-file <file>` (git mixed with heredocs is refused); a long
  sequence of commands in a script run with `bash <file>`.
- **Never check out anything in `/Users/janne/projects/warlock`** (the main checkout). Build in a
  slot ("Build slots"); an agent that builds nothing may use a worktree of its own,
  `<SCRATCHPAD>/<SLUG>-wt`, removed before its report. The integrator's SCRATCHPAD is shared:
  prefix your files with `<SLUG>-` and never touch another agent's.
- **Never use `git stash`** in a slot or a worktree: the stash is shared by every worktree of a
  repository, so two agents pop each other's diffs (2026-12-15). Commit work in progress to your
  own branch, or copy the files to your scratchpad.
- **GitHub calls only on the Mac** (`gh`, `git push`, `pr-assets`, `gh run download`). Never copy
  a token to another machine.
- **The machines are shared** with other agents: keep load tests and benchmarks short (seconds to
  a minute per run), below the core count, and stopped the moment the numbers are in.
- **Background shells.** Wait on your own work, never the machine's: `run_in_background`, then
  its completion, PID, or output file; never a loop on `pgrep -f <text>` (it matches itself and
  never ends). Before the final report, stop every shell and monitor you started (TaskStop).
- **Purge before the final report**: release your slots and delete your `<SLUG>-` scratch files.

## Build slots (local agents)

Each machine has a fixed set of **build slots**, each a permanent git worktree with its own Cargo
target dir, reused by agent after agent (the owner, 2026-12-03). `ops/agents/slot.sh` runs them:
3 on the Mac in `~/projects/warlock-slots/slot-<n>`, 4 on the Linux box in `/build/slots/slot-<n>`.

- **Anything that runs cargo holds a slot**, one per agent per machine; an agent that only reads
  needs none. Never build outside a slot.
- **On the Linux box first** (the owner, 2026-12-24: the Mac gets too hot): a slot on the Mac is
  for what only macOS can check, or for when the box is down or full.
- **Acquire first**: `ops/agents/slot.sh acquire <SLUG> [BRANCH]`. With a BRANCH it checks out
  `origin/<BRANCH>` if that exists, else a new BRANCH from `origin/main`; without one, a detached
  `origin/main`. It prints `WORKTREE` (work there), `CARGO_TARGET_DIR`, and `CARGO_BUILD_JOBS`:
  give every cargo command both. Don't clean the target: just build. If no slot is free for you it
  exits non-zero: try the other machine, and only when both are full wait, or report. Asking puts you in that machine's line, first come, first
  served: ask with the same command every minute or two, for five minutes' silence loses the place. It empties a target over 40 GB itself, and
  refuses while the disk has under 100 GB free: then stop and report to the integrator; never
  delete anything to make room.
- **Never enter a slot you don't hold** (#3712): each command in it starts with
  `cd "$(ops/agents/slot.sh mine <SLUG>)" &&` (on caccy `bash /build/ascmearc/ops/agents/slot.sh`),
  never a typed slot path.
- **Release before the final report**: `ops/agents/slot.sh release <SLUG>`. It refuses while
  anything is uncommitted or unpushed (push first, or `--discard` work meant to be thrown away),
  resets the worktree (never the target), deletes the branch, and frees the slot.
- **The integrator**, daily and whenever the Mac has under about 60 GB free: `slot.sh status`
  and `trim` on each machine, a free slot's target deleted when still too large (checking
  `status` right before), a gone agent's lock cleared with `slot.sh release <its SLUG>`.
  `slot.sh init N` creates a machine's slots.

## The Linux build box (caccy; local agents)

`caccy` has an NVIDIA GPU and Mesa lavapipe. Every build and test goes there while it is up, and
`golden` (authoritative there), the smoke tests, and measurements. macOS checks stay on the Mac.

- **It is optional**: check `ssh -F ~/.ssh/config-agents -o ConnectTimeout=5 caccy true` first;
  if it fails, work on the Mac without waiting. Never depend on it for a merge.
- **Its login shell is fish** (no heredocs; `; and` or `&&` to chain; `set -x NAME value`). A
  longer sequence is a bash script rsynced to `/build/slots/<SLUG>-run.sh` and run with `bash`;
  long runs go under `nohup`, logging to `/build/slots/<SLUG>-*.log`. Everything stays under
  `/build`, never `~`.
- **Build in a slot there**: `bash /build/ascmearc/ops/agents/slot.sh acquire <SLUG>` (the shared
  clone `/build/ascmearc` stays on `main`).
- **Code goes there in a git bundle**: `git bundle create <SCRATCHPAD>/<SLUG>.bundle
  origin/main..<BRANCH>` on the Mac, copied to `/build/slots/`, then in the slot `git fetch
  /build/slots/<SLUG>.bundle <BRANCH> && git checkout -B <BRANCH> FETCH_HEAD`. Nothing is pushed
  from the box: bring a fix back the same way, or make it on the Mac, and release the box's slot
  with `--discard`.
- **Load and disk**: over about 24 in `uptime`, run only what you need there; don't start a build
  below 100 GB free in `df -h /build`.
- **The GPU**: lavapipe (golden, smoke tests, captures meant to match it) is
  `WGPU_BACKEND=vulkan VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json`; the real GPU for a
  measurement is `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/nvidia_icd.json`.
- **Clean up**: release your slot, delete your `/build/slots/<SLUG>-*` files, leave nothing
  running, and never `pkill -f` a pattern your own ssh command line contains. **Never `sudo`**: a
  missing tool is reported to the integrator, who asks the owner.
