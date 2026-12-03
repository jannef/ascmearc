# Merging playbook

How feature branches land on `main` without eating their budget in conflicts (#185: merging cost
a fifth of the October wave's tokens, nearly all of it mechanical). Read it before opening a PR
and again when the integrator says your PR is next.

## When to merge main, and what to run after

- **Merge when green.** A PR is squash-merged as soon as its CI is green, without merging `main`
  first: `main`'s protection does not require branches to be up to date. After each merge,
  `main`'s CI is checked, and a red `main` is fixed before anything else.
- **Conflicts**: resolve, push at once, and let CI check it.
- **The full check list** (CLAUDE.md "Verification") runs once, before the PR opens.
- **Keep PRs small**: one feature per PR. Small PRs merge in minutes and conflict less.

## CI on a pull request

On a pull request, the `Linux (fmt, clippy, test)` job runs clippy and the tests only for the
crates the PR can affect: the crates whose files it changes, and every workspace crate that
depends on them (`.github/scripts/affected-crates.sh`, from `cargo metadata`; CI's `What changed`
job computes the set and logs it). `cargo fmt` stays workspace-wide, and the orphan-snapshot check
looks only under the crates tested. The rest of the set:

- A change to `Cargo.lock`, the root `Cargo.toml`, `rust-toolchain.toml`, `clippy.toml`,
  `.cargo/`, `.github/`, or `crates/workspace-hack/` runs everything.
- `docs/dev/cli.md` counts as `ascmearc-core` (its tests read it), `wiki/` as `xtask` (the worked
  examples).
- Other prose (`docs/`, `spec/`, `ops/`, Markdown at the root) runs no clippy or tests; any other
  file outside the crates (`assets/`, `mods/`, `tests/`, ...) runs everything.

The other jobs, and some steps of `Linux (wiki, smoke, golden)`, run on a pull request only when
it touches what they read: the `What changed` job's flags, each a file pattern in
`.github/workflows/ci.yml`. A skipped job counts as passing.

| Job or step | Runs on a PR that touches |
|---|---|
| `wasm32 check`, `Release configuration` (`build`) | `crates/`, `assets/`, `.cargo/`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `THIRD_PARTY_LICENSES.html`, `NOTICE*` (the build scripts embed the content and the notices) |
| `cargo-deny` (`deny`) | any `Cargo.toml`, `Cargo.lock`, `deny.toml`, `about.toml`, `about.hbs`, `THIRD_PARTY_LICENSES.html`, `rust-toolchain.toml`, `.cargo/` |
| The smoke tests and the goldens (`smoke`) | what `build` reads but the CLI's and the worklet's crates, `xtask/` but `xtask/src/wiki/`, `tests/golden/` |
| The wiki's generation and links (`wiki`) | what `build` reads but the client, engine, icon, CLI, and worklet crates; `wiki/`, `xtask/` |
| `abcjs oracle` (`abc`) | `tools/abc-oracle/`, `crates/ascmearc-score/` (the corpus and its notes), `assets/music/`, `tests/music/abcjs/` (the game's pieces' notes), `xtask/src/abc_oracle.rs`, `xtask/src/main.rs` |

The vast level, docs-check, hygiene, and language checks run on every PR that builds; the music
check runs when `xtask` is among the crates tested. A PR that touches `.github/`, or more files
than the API lists, runs everything.

A push to `main` and a manual run (`workflow_dispatch`) run the whole workspace and every job, so
a break the filter missed shows on `main`'s CI after the merge. When a crate starts reading a file
outside its directory, add it to the script's `read_by` list; when a job starts reading more, widen
its pattern in `ci.yml`.

## The integrator's merge

Two scripts in `ops/agents/` (bash, `gh`, `git`, `jq`) do what the integrator once did by hand:

- `ops/agents/queue.sh`: one line per open PR, with its branch, mergeable state, the CI of each
  required job (`test+ golden~ wasm x`), whether a `Review` comment is there (`old` when commits
  came after it), whether captures were posted from `pr-assets/`, and its age. Conflicting PRs
  are listed again below the table: they get no CI until someone resolves them.
- `ops/agents/merge-check.sh PR` is the check before every merge. It waits for the required
  checks, then works out the squash locally (`git merge-tree` onto `origin/main`) and fails on:
  a failing required check; a conflict; a squash file list that differs from the PR's
  (`pulls/N/files`); a file only a merge commit changed, which no commit of the branch's own
  touched; a **revert**: a file the squash sets back to an older version of main's, a hunk of a
  main commit since the branch forked that the squash undoes, or a deleted file that main
  changed since the fork; a code PR (`crates/`, `xtask/src/`) without a `Review` comment
  (`ops/agents/rules.md` "Reviewing a PR"); a draft, or a mergeable state other than clean,
  unstable, or behind. `--merge` then squash-merges, pinned to the head commit it checked, and
  pulls `main`; `--no-wait` reads CI as it stands. Without `--no-wait` it first waits for the
  required checks to appear, which GitHub creates a little after a push (up to
  `MERGE_CHECK_APPEAR_TIMEOUT` seconds, default 300), then watches them. `--local REF [--onto
  MAIN]` runs the merge-tree, scope, and revert checks on a local commit, without GitHub.

Its scope check fails on a fix made only inside a merge commit's conflict resolution (a
finisher's or a conflict resolver's merge of main, such as a field a merged test literal now
needs: #2288). Only the integrator lets such a file through, and only when scope is the sole
`FAIL` in the output (it prints every failure) and the flagged file's diff has been read and the
resolution is right: `merge-check.sh --merge --allow-merge-only <PATH> "<REASON>" PR` (once per
file) passes that file with the reason printed beside it and in the verdict, and warns about a
path that needed no allowing. A finisher reports the failure instead.

The revert checks exist because #1799 was squash-merged from a branch whose merge of main kept
stale files: it silently reverted #1796 and #1797, which shipped lost in two releases until #1857
restored them. `merge-check.sh --local <#1799's head> --onto <its squash's parent>` flags exactly
the files that squash reverted. A failure is read, not overridden: a deliberate revert or
deletion says so in the PR, and the integrator merges it by hand.

## The false-conflict trick

`main` takes squash merges, so a branch that already contains another PR's commits (a stack, or
a branch that pulled from a sibling) sees that PR's whole diff again as a conflict although its
tree already matches. When main's squash commit `S` has the same tree as a commit `C` on your
branch (`git diff C S --stat` is empty, or nearly), record a merge without taking anything:

```sh
git merge -s ours S            # "we already have this": a merge commit with our tree
git merge origin/main          # the real merge, now only the newer commits
```

Check `git diff origin/main --stat` afterwards: only your own changes may remain.

## Generated files: never hand-merge

Take one side and regenerate; never resolve hunks in these by hand:

| File | Regenerate with |
|---|---|
| `wiki/src/generated/*.md` | not committed any more (`.gitignore`); `cargo xtask wiki` writes them |
| insta snapshots (`crates/ascmearc-core/src/snapshots/`, `src/mapgen/snapshots/`, `src/mapgen/local/snapshots/`) | take `main`'s (`git checkout --theirs -- <path>` while merging main), then `INSTA_UPDATE=always cargo test -p ascmearc-core`, then read the diff (below) |
| `assets/campaigns/showcase/levels/vast.toml` | take either side, `cargo xtask gen-vast` (`--check` must pass) |
| `THIRD_PARTY_LICENSES.html` | take either side, `cargo xtask licenses` after `Cargo.lock` is settled |
| `Cargo.lock` | take `main`'s, then `cargo build --workspace` re-resolves your additions |
| `tests/golden/*.png` | take `main`'s, then `WGPU_BACKEND=vulkan cargo xtask golden --update` in the cloud sandbox (lavapipe, as CI; `docs/dev/golden.md`), never on macOS |

**Reading an insta diff.** `INSTA_UPDATE=always cargo test -p ascmearc-core` rewrites the `.snap`
files in place (`cargo insta review` walks them one by one); then `git diff` them. The showcase
dump snapshots have their state hash redacted, so a change there is a real change in what the
player sees: a glyph, a message, a light value. A mapgen snapshot is a map: a different room,
corridor, or vault placement means the generator drew differently (a new random draw before an
old one, a changed pick by index); accept it only when you can say why, and say it in the PR. A
snapshot you cannot explain is a bug until proven otherwise. Never accept a snapshot to make a
test pass.

**Orphan snapshots.** A renamed or removed snapshot test leaves its `.snap` file behind. CI fails
on one (#1537): its test run records every snapshot file a test reads
(`INSTA_SNAPSHOT_REFERENCES_FILE`), and `.github/scripts/orphan-snapshots.sh` rejects a committed
`.snap` not among them. Delete the orphan (or `cargo insta test --unreferenced=delete`).

## One build of ascmearc-core

Cargo resolves features per command, so `cargo test --workspace`, `cargo dev`, `cargo dev-cli`,
and `cargo xtask` each see their own tree. A crate whose features differ anywhere below it gets
another fingerprint, so before #1572 ascmearc-core (300k lines) was built once per tree: twice in a CI job, and again on every switch between the tests, the CLI,
and xtask after an edit to core. Three things keep the trees equal below ascmearc-core (it has no
features of its own: the test world's `showcase` feature is `ascmearc-assets`', #1587):

- the workspace's `flate2` (default features) carries what the game's tree adds;
- `crates/workspace-hack` (no code; a dependency of `ascmearc-cli` and xtask) pins the rest the
  game's tree and the tests' dev-dependencies add below ascmearc-core, the proc macros' host
  crates (`syn` 3, and `syn` 2 with `extra-traits` and `visit-mut`) as build dependencies;
- `[profile.dev.build-override] debug = false`: without it, Cargo builds a host crate the game
  also uses at runtime (`unicode-ident`) with debug info, and without it in a tree that does not.

After a dependency update, check it: after `cargo test --workspace --no-run`, each of
`cargo build -p xtask`, `-p ascmearc-cli --features showcase`, and `-p ascmearc --features
showcase` compiles no ascmearc-core. Where one does, compare the trees: `cargo tree -p <member> -e normal,build -f '{p} {f}'`, or, for
everything Cargo hashes (features, profile, host or target), `RUSTC_BOOTSTRAP=1 cargo build -p
<member> --unit-graph -Z unstable-options`; the difference goes into
`crates/workspace-hack/Cargo.toml`. Release builds are other trees by design; a build without
the `showcase` feature (the plain `cargo build`, the release configuration, the web build)
changes only `ascmearc-assets` and the binaries above it.

## Hot registries: insert by group, never append

Every list a feature extends is edited by every feature. Two PRs that both append at the end
conflict every time; two that insert at different places merge cleanly. So:

- **New entries go where they belong** (alphabetically, or by the group the list is in), never at
  the end: `Action` and its replay text syntax (`action/mod.rs`: the enum; `action/text.rs`: the
  `VERBS` table and `Display`), `ActionKind::ALL` and `data/actions.toml`, `KeyCommand` and `REBINDABLE`
  (`settings/keys.rs`: the controls screen shows that order, so a new command goes next to its
  group), the dump layers (`dump/layer.rs`, `dump/mod.rs::layer_rows`), the settings rows (`ui/settings_screen.rs`), the
  `Content` fields and `Content::load` steps, the `mod` lists (`world/<group>/mod.rs`: below),
  the wiki's `mod` and `TOPICS` lists (`xtask/src/wiki/mod.rs`), each wiki topic's `TABLES`,
  and `wiki/src/SUMMARY.md` (pages by topic), `tests/golden/manifest/*.toml` (the feature's own file), the content fingerprint
  groups, and single-file data tables (`data/slots.toml`, `stats.rs`, `data/weapon_skills.toml`,
  `data/actions.toml`, ...), and the numbered table directories (`data/status/`,
  `data/terrain/`, `data/factions/`, `data/room_effects/`, `data/talents/trees/` and
  `systems/`: `NNN-id.toml`, a new file takes a free number where it belongs).
- **Fixed-size arrays become slices** when a feature would grow them: `pub const ALL: &[Kind] =
  &[...]`, never `[Kind; 23]`, so two PRs adding an entry do not both edit the length.
- **Never reorder what exists** in a list whose order is observable: the content fingerprint's
  id lists (terrain, creatures, levels, lights, dungeon branches, objects, equipment slots,
  skills, room effects, weapon skills, statuses, diseases, traps, shops: ids are indices in
  saves), the stats (`stats!`: display order), the slots (screen order), the weapon skills and
  styles (saved by index), the controls screen's binding order (`REBINDABLE`), the wiki's page
  and table order. Moving an existing entry is a deliberate change: say so in the PR.
- **Content that churns is a directory**, one file per entity: `assets/data/creatures/`,
  `objects/`, `materials/`, `affixes/` (`docs/dev/content.md`). A new creature is a new file; a
  renamed id is a renamed file; never put two unrelated entities in one file; the affix settings
  (`[rarity]`, `[magic]`, `[rare]`, `[names]`) live only in `data/affixes.toml`. A table's ids are
  indices in path order, so two PRs adding files both change the ids after theirs: that is the
  per-release save bump's business, not the PR's.
- **A feature's dispatch lives in its own module**: one match arm in `world/mod.rs::player_acts`
  calling `self.feature(..)` in `world/<group>/feature.rs`, one line each in the other hot files
  (`action/mod.rs`, `content/mod.rs`, `dump/mod.rs`, `input/play.rs`, `settings/keys.rs`), and its own tests
  file (`world/<group>/feature_tests.rs`).
- **`world/` is one folder per subsystem** (#1497, #1496): `world/mod.rs` declares the groups,
  each under a comment naming it and its `docs/dev/` topics (`turn`, `levels`, `combat`,
  `health`, `magic`, `creatures`, `allies`, `character`, `classes`, `skills`, `items`, `crafting`,
  `fixtures`, `people`, `campaigns`), and each folder's `mod.rs` lists its modules, then its test
  modules inside one `cfg_if! { if #[cfg(test)] { ... } }` block, each list sorted by name. A new
  module is one line, `mod feature;` in its folder's list, and its tests one line, `mod
  feature_tests;` in the folder's `cfg_if!` block (no `#[cfg(test)]` of its own: the block gives
  it). Pick the folder of the feature's `docs/dev/` topic; a test of a campaign's places end to end
  goes in `campaigns/`. The `cfg_if!` is a local macro (defined in `world/mod.rs`, before the
  folders) shaped and named after the `cfg-if` crate's because rustfmt follows `mod` declarations
  inside `cfg_if!` and no other macro: under any other name `cargo fmt` would skip the test files.
- **Visibility in `world/`**: an item starts at `pub(super)`, its folder only, and is widened to
  `pub(in crate::world)` when another folder uses it (`pub(crate)` only for what code outside
  `world/` reads); a folder's module is `pub(in crate::world) mod` the same way. A module names
  the root's items as `crate::world::World` and another folder's as
  `crate::world::combat::fight::...`; `super::` reaches only its own folder.
- **Docs follow the same rule**: a feature edits its own `docs/dev/<topic>.md` (a new topic file
  adds its line to `docs/dev/README.md`, in its group) and, when it changes a rule or the intent,
  the `spec/` bullet that states it (next to the related ones; a new creature, object, or spell
  edits nothing there); `docs/dev/cli.md` for a new
  flag, `--screen` name, scenario, dump layer, or action (by its group); CLAUDE.md only for a new
  command; the wiki gets its page and tables; `README.md` is not touched by feature work.

## One home per fact

A fact written in several places drifts: the copies come to disagree, and no merge conflict
says so. It also makes every feature PR edit four to six files, which then become the hot files
of the next merge. So each kind of fact has **one home**; everywhere else links to it
(`spec/12-character.md` "Professions and crafting", `docs/dev/crafting.md` "Making a recipe")
instead of restating it.

| Kind of fact | Its one home | Elsewhere |
|---|---|---|
| The rules and the design intent: what the game does and why, in the game's terms | `spec/`, the area file's bullet | link the file and its heading |
| Numbers kept in data, and every tuning number (`docs/dev/content.md` "Tuning numbers live in data") | the data file under `assets/` (the rule's own, a one-system rules file in `data/rules/`, else `data/rules/tuning.toml`), never a Rust `const` | the wiki's generated tables show them (`xtask/src/wiki/`); never retyped in prose |
| Modules, functions, invariants, tests | `docs/dev/<topic>.md` | link the topic and its heading |
| Flags, `--scenario` and `--screen` names, dump layers, action text, replay files | `docs/dev/cli.md` | CLAUDE.md and `spec/13-development.md` link |
| Explanation for players | `wiki/` | |
| Why it was decided, and when it changed | git log, PRs, issues, `docs/design/` | the homes above state the current fact only |
| How agents work | CLAUDE.md (short), this playbook, `ops/agents/rules.md` (the briefs' shared rules) | each brief links `rules.md` |

- **A PR edits the home of each fact it changes**, and turns any copy of that fact it comes
  across into a link. The existing copies are folded into links as their topics are next
  touched, not in a sweep.
- **The homes state what is true now**, not its history: no "since #N", "was X, now Y", "no
  longer", or "until #N". An issue link belongs where the reason matters (at most one per
  section is a good guide); the history itself lives in the PRs and issues.
- **A built design is history.** Once its issues are closed, a `docs/design/` file gets a
  header line naming the spec sections and `docs/dev/` topics that now describe it (see
  "Design documents" below), and agents read those instead.
- `spec/` names no module, function, issue, or history (the owner, 2026-11-14): it states the
  rules and the intent in the game's terms, and `docs/dev/` names the code that builds them.

## Roster and content PRs and hot docs

Creature roster PRs edit only their own `docs/dev/creatures/<tribe>.md`; never
`docs/dev/creatures.md` (the stable index) or the design document, which lists no creatures or
factions (the tag list is the one in `assets/data/creatures/README.toml`). Other hot spots seen in the
roster wave, and what to do in each:
- `assets/data/factions/`: a new faction takes a free `NNN-` number by its group, never the last.
- test fixtures and the factions list: `world/{equip,magic,object,read}_tests.rs` take their
  at-peace factions from `world/creatures/fixture_factions.rs::peaceful_factions()` (the shipped
  `factions/` without its grudges), so a new faction edits none of them. `world/magic/mana_tests.rs`
  keeps the shipped `status/` and replaces only the few statuses it needs
  (`status_text()`), so a creature's rider status needs no fixture edit.
- the creatures README tag list: add a tag's line by group, only when something uses the tag.
- `assets/data/plurals.toml`: insert alphabetically.
- `xtask/src/wiki/mod.rs` test rows that list creatures use `row_has(page, start, fragments)`:
  assert the stable parts of a row, never the whole list, so a creature edits no assertion.

## The save format: pinned to the version

A save is pinned to the game version that wrote it (#840, `docs/dev/saves.md`): another
version's save is listed, never loaded. There is no format number: the workspace version, which
the release bumps, is the pin, and nothing carries a save across it. So a feature PR that
renames, removes, or merges an id (a talent, a story line, an affix tier) adds **no** load-time
mapping, `merged` table, or lenient read for old saves; `#[serde(default)]` on a new field is
fine. Feature PRs that change `WorldState` or the content fingerprint (any new id in an indexed
table) say "saves change" in the PR: development builds share a version, so their saves are not
promised across builds, and a save a build cannot read is renamed `<id>.sav.bad`, never lost.
The release that bumps the workspace version touches no test file: the fixture summaries under
`tests/golden/saved-characters/saves/` say `@VERSION@` (all but Osric's, another version's on
purpose), and the screen snapshots write the version `[version]` (#1532).

## Random streams: every rule draws by its own key

There is no shared gameplay stream (#1662). Every rule that rolls in play draws from a stream of
its own, keyed by what it decides, so a draw added to or taken from one rule never moves
another's rolls: the replays, insta snapshots, and golden walks of unrelated features stay as
they were, and PRs in flight no longer conflict over them. The scheme is `rng.rs`'s module docs
("Keys"); the rules:

- **A moment's draw** is `draw!(self, "<rule>/<decision>/<actor key>")` in a `World` method
  (`crate::rng::draw`): the label names the rule and whom it concerns, and the key is the label,
  the second of game time, and how many draws of that label the second has seen
  (`<label>@<second>#<n>`, counted by `WorldState::draws`, a `rng::Draws`). Several dice of one
  decision (a check and the degrees it inflicts) come from the one stream; distinct decisions
  take distinct labels, so no rule's draw counts against another's. An actor is named by its
  `Actor::key` (`self.state.actors.key(id)`, `player` for the player), never its `ActorId`
  (`rng.rs`, "Actor keys": the id is the global creation counter, which renumbers every later
  creature when one more or fewer is made earlier).
- **A one-shot decision of an entity** (what a creature drops as it dies, its grade as it is
  made, a trader's wares) is `Rng::stream(seed, "<rule>/<actor key>")`, or a constructor in
  `rng.rs` when the stream is shared by several callers (`Rng::grade`, `Rng::court`). Its key
  must be unique by construction: the entity's key, a level's id, a quest's id.
- **A kept stream of a subsystem** (`training`, `levels`, `ruin`, `encounters`, a level's
  `spawn/<level id>`) is sequential within that subsystem and kept in the state; only its own
  draws move it. Add no new kept stream unless the rolls must continue across the run in order.
- **Unique and stable.** A key names *what* is decided, never how many things came before it:
  level id, cell, actor key, the moment, an attempt number. Two decisions never share a key
  (include enough context, or let `draw!`'s counter settle repeats in one second). A PR that adds
  or changes keys says why each is unique and stable.
- **Every label is written at its site**, so `grep 'draw!(' crates/ascmearc-core/src` lists them
  all; the table at the top of `rng.rs` lists the one-shot and kept streams. Add a new one-shot
  or kept stream to that table in the same PR, in its group.
- **The guard**: `WorldState` has no shared stream to draw from, so a new draw must name a key;
  `Rng::stream` in a `World` method is reviewed for the uniqueness and stability above.

## Random streams: every rule draws by its own key

There is no shared gameplay stream (#1662). Every rule that rolls in play draws from a stream of
its own, keyed by what it decides, so a draw added to or taken from one rule never moves
another's rolls: the replays, insta snapshots, and golden walks of unrelated features stay as
they were, and PRs in flight no longer conflict over them. The scheme is `rng.rs`'s module docs
("Keys"); the rules:

- **A moment's draw** is `draw!(self, "<rule>/<decision>/<actor key>")` in a `World` method
  (`crate::rng::draw`): the label names the rule and whom it concerns, and the key is the label,
  the second of game time, and how many draws of that label the second has seen
  (`<label>@<second>#<n>`, counted by `WorldState::draws`, a `rng::Draws`). Several dice of one
  decision (a check and the degrees it inflicts) come from the one stream; distinct decisions
  take distinct labels, so no rule's draw counts against another's. An actor is named by its
  `Actor::key` (`self.state.actors.key(id)`, `player` for the player), never its `ActorId`
  (`rng.rs`, "Actor keys": the id is the global creation counter, which renumbers every later
  creature when one more or fewer is made earlier).
- **A one-shot decision of an entity** (what a creature drops as it dies, its grade as it is
  made, a trader's wares) is `Rng::stream(seed, "<rule>/<actor key>")`, or a constructor in
  `rng.rs` when the stream is shared by several callers (`Rng::grade`, `Rng::court`). Its key
  must be unique by construction: the entity's key, a level's id, a quest's id.
- **A kept stream of a subsystem** (`training`, `levels`, `ruin`, `encounters`, a level's
  `spawn/<level id>`) is sequential within that subsystem and kept in the state; only its own
  draws move it. Add no new kept stream unless the rolls must continue across the run in order.
- **Unique and stable.** A key names *what* is decided, never how many things came before it:
  level id, cell, actor key, the moment, an attempt number. Two decisions never share a key
  (include enough context, or let `draw!`'s counter settle repeats in one second). A PR that adds
  or changes keys says why each is unique and stable.
- **Every label is written at its site**, so `grep 'draw!(' crates/ascmearc-core/src` lists them
  all; the table at the top of `rng.rs` lists the one-shot and kept streams. Add a new one-shot
  or kept stream to that table in the same PR, in its group.
- **The guard**: `WorldState` has no shared stream to draw from, so a new draw must name a key;
  `Rng::stream` in a `World` method is reviewed for the uniqueness and stability above.

**The state hash's format.** `World::state_hash` (`world/turn/hash.rs`) is FNV-1a over the
`serde_json` encoding of `WorldState`, streamed into the hasher. It therefore also depends on
`serde_json`'s output and on `rand_chacha`'s serde format for every kept stream (`rng.rs`): a
dependency bump that changes either changes every replay's recorded hashes with no rule change.
Such a bump says so in its PR and re-creates the test replays (`cargo dev-cli replay --create`,
then `--verify`); old replay files then warn on load, as any divergence does.

## Design documents

A design that needs the owner's approval before anyone builds it (a feature too large for an
issue body, or one with many choices to review) is a **draft PR that adds
`docs/design/<topic>.md`** and changes nothing else.

- The owner reviews it in the PR: line comments, suggested changes, a review with questions.
  Answer by revising the document; each revision is a commit, so the owner can see what changed
  since their last read.
- **Merging the PR approves the design.** Then split it into implementation issues, each linking
  to the section it implements. When a feature lands, its `spec/` bullets and `docs/dev/` topic
  describe it, and the design document stays as the record of why.
- **When its last implementation issue closes**, the design gets one header line under its
  title, and is otherwise left as approved: "**Built; this file is history.** Current behaviour
  is in `spec/<area>.md` "Heading" and `docs/dev/<topic>.md`." Agents read those, not the design; a number
  in a built design may since have moved. `docs/design/README.md` lists the built and the
  unbuilt designs; the slices' progress is the issues', not the README's.
- CI's `changes` job sees a PR that touches only `docs/design/` and skips the build. The
  required checks report as skipped, which counts as passing. Touching any other file builds as
  usual, so keep design PRs to their document.
- A document can be any length (issue and Discussion bodies stop at 65,536 characters). Prefer
  tables to prose.

## Agents and context

The agents' roles, their briefs (`ops/agents/local/` for local subagents, so they survive a wiped
`/tmp`; `ops/agents/engineer/` and `finisher/` in the cloud), and their models are in
`ops/agents/README.md`; what every brief shares is in `ops/agents/rules.md`, the one copy. A
feature agent stops when its PR is open: it never waits for CI and is never resumed. A code PR is
reviewed by a fresh reviewer before it merges (`ops/agents/rules.md` "Reviewing a PR"). Agents keep contexts small: read files in parts, grep, filter test output.
