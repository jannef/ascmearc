# Merging playbook

How feature branches land on `main` without spending their budget on conflicts. Read the
sections your job needs before opening a PR.

## When to merge main

- **Branches need not be up to date to merge** (the owner, 2026-12-22: "just accept main breaking
  sometimes"; requiring it cost every waiting PR a CI run per merge). Merge main into a branch only
  for a conflict. Whoever merges looks at `main`'s CI after; a red `main` is fixed before anything
  else merges.
- **Conflicts**: resolve, push at once, and let CI check it.
- **The full check list** (CLAUDE.md "Verification") runs once, before the PR opens.
- **Keep PRs small**: one feature per PR.

## CI on a pull request

On a pull request, clippy, rustdoc, and the tests run only for the crates the
PR changes and every workspace crate that depends on them (`.github/scripts/affected-crates.sh`;
CI's `What changed` job logs the set). `cargo fmt` stays workspace-wide; the orphan-snapshot
check looks only under the crates tested.

The tests run in three jobs side by side: `Core tests (only world)` and `Core tests (all but
world)`, two halves of ascmearc-core's by one name filter and its `--skip`, and `Lints and the
other crates' tests`. The required `Linux (fmt, clippy, test)` only joins them: it fails unless
each passed (core's may be skipped when the PR cannot affect core), then runs the orphan check over
the snapshots all three read. When one half outgrows the other, change the filter in `ci.yml`.

- A change to `Cargo.lock`, the root `Cargo.toml`, `rust-toolchain.toml`, `clippy.toml`,
  `.cargo/`, `.github/`, or `crates/workspace-hack/` runs everything.
- `docs/dev/cli.md` counts as `ascmearc-core` (its tests read it), `wiki/` as `xtask` (the worked
  examples), and the renderer's sources as `ascmearc` too (its tests hold the shaders to the Rust
  constants). A renamed file counts at both its places.
- Other prose (`docs/`, `spec/`, `ops/`, Markdown at the root) runs none of them; any other
  file outside the crates (`assets/`, `mods/`, `tests/`, ...) runs everything.

The other jobs, and some steps of `Linux (wiki, smoke, golden)`, run only when the PR touches
what they read (the release configuration and the smoke tests: what they alone check): each is a file pattern in the `What changed` job of `.github/workflows/ci.yml`,
the one list. A skipped job counts as passing. The vast level, docs-check, hygiene, and language
checks run on every PR that builds. A run on `main` takes the whole
workspace and every job (the web build and its smoke test there only), so a break the
filter missed shows there. One gap is accepted (the owner, 2026-12-22): shared data that names something only the test
world has (a unique, for example) passes on a PR and first fails on `main`, in the release configuration;
if that happens too often, #3980 has the fix, to refuse it at load. Not every commit on `main` gets one: a run finishes, only the newest
commit waits, and those between are `cancelled`. A red `main` is seen within two runs; the merge
that did it is among the commits since the last run that finished green. When a crate starts reading a file outside itself and its dependencies,
add it to the script's `read_by` list; when a job starts reading more, widen its pattern.

## The integrator's merge

- `ops/agents/queue.sh`: one line per open PR: mergeable state, each required job's CI, the
  `Review` comment, captures, age. Conflicting PRs get no CI until someone resolves them.
- `ops/agents/merge-check.sh PR` is the check before every merge: it waits for the required
  checks, works out the squash locally (`git merge-tree` onto `origin/main`), and fails on a
  failing check, a conflict, a file list that differs from the PR's, a file only a merge commit
  changed, a **revert** (below), a code PR without a `Review` comment, or a draft. What each merge
  commit on the branch changed by hand is printed as a warning: read it, a resolution that dropped
  main's work fails nothing. It warns of the files `main`
  changed since the branch did: read those as merged. `--merge` squash-merges the head it checked; `--no-wait` reads CI as it
  stands; `--local REF [--onto MAIN]` runs the merge-tree, scope, merge-commit, and revert checks without
  GitHub. `--help` lists the rest.
- A fix made only inside a merge commit's conflict resolution fails the scope check. Only the
  integrator lets it through, when scope is the sole `FAIL` and the file's diff has been read:
  `merge-check.sh --merge --allow-merge-only <PATH> "<REASON>" PR`. A finisher reports it instead.
- A revert is a file or hunk that sets back what main changed after the branch
  last changed that file itself, by a commit or by hand in a merge (a merge git made alone is
  neither). What the branch had of main by then is its own to change, as a deliberate deletion is
  (#3681). When main changed none of the files since, the check says it judged nothing. A revert failure is read,
  never overridden: a deliberate revert says so in the PR, and the integrator merges it by hand.

## The false-conflict trick

`main` takes squash merges, so a branch that already contains another PR's commits sees that
PR's whole diff again as a conflict. When main's squash commit `S` has the same tree as a commit
`C` on your branch (`git diff C S --stat` is empty, or nearly):

```sh
git merge -s ours S            # "we already have this": a merge commit with our tree
git merge origin/main          # the real merge, now only the newer commits
```

Afterwards `git diff origin/main --stat` may show only your own changes.

## Generated files: never hand-merge

Take one side and regenerate; never resolve hunks in these by hand:

| File | Regenerate with |
|---|---|
| `wiki/src/generated/*.md` | not committed; `cargo xtask wiki` writes them |
| insta snapshots | take `main`'s (`git checkout --theirs -- <path>`), then `INSTA_UPDATE=always cargo test -p <crate>`, then read the diff |
| `THIRD_PARTY_LICENSES.html` | either side, then `cargo xtask licenses` once `Cargo.lock` is settled |
| `Cargo.lock` | `main`'s, then `cargo build --workspace` re-resolves your additions |
| `tests/golden/*.png` | `main`'s; refreshing them can wait (`golden.md`) |

**Reading an insta diff.** The showcase dump snapshots have their state hash redacted, so a
change there is a real change in what the player sees. A mapgen snapshot is a map: a different
placement means the generator drew differently; accept it only when you can say why, and say it
in the PR. A snapshot you cannot explain is a bug until proven otherwise. Never accept a snapshot
to make a test pass.

**Orphan snapshots.** CI fails on a committed `.snap` no test reads
(`.github/scripts/orphan-snapshots.sh`). Delete it (or `cargo insta test --unreferenced=delete`).

## One build of ascmearc-core

Cargo resolves features per command, and a crate whose features differ anywhere below it is
built again. ascmearc-core is built once for the everyday commands (`COMMANDS` in
`xtask/src/one_build.rs`) because the trees below it are kept equal (it has no features of its
own; the test world's `showcase` feature is `ascmearc-assets`'):

- the workspace's `flate2` (default features) carries what the game's tree adds;
- `crates/workspace-hack` (no code; a dependency of the binaries, xtask, the client, and
  ascmearc-core's tests) pins the rest the whole workspace's tree adds, the proc macros' host
  crates as build dependencies;
- `[profile.dev.build-override] debug = false`, so a host crate the game also uses at runtime is
  built alike in every tree.

`cargo xtask hygiene` checks it from Cargo's unit graph and names the features that differ (a
dependency update moves them): put them into `crates/workspace-hack/Cargo.toml`. CI checks Linux
alone; the Mac's tree has differences of its own, so run it there too.

## Hot registries: insert by group, never append

Two PRs that both append at the end of a list conflict every time; two that insert at different
places merge cleanly.

- **New entries go where they belong** (alphabetically, or by the list's group), never at the
  end: `Action` and its `VERBS` table (`action/text.rs`), `ActionKind::ALL` and
  `data/actions.toml`, `KeyCommand` and `REBINDABLE` (`settings/keys.rs`), the dump layers
  (`dump/layer.rs`), the settings rows, the `Content` fields and load steps, the `mod` lists, the
  wiki's `TOPICS` and `TABLES` and `wiki/src/SUMMARY.md`, `tests/golden/manifest/*.toml`,
  single-file data tables, and the numbered data directories (`data/status/`, `data/terrain/`,
  `data/factions/`, `data/room_effects/`, `data/talents/`: a new `NNN-id.toml` takes a free
  number by its group, never the last).
- **Fixed-size arrays become slices** when a feature would grow them (`&[Kind]`, never
  `[Kind; 23]`).
- **Never reorder what exists** in a list whose order is observable: the content fingerprint's
  id lists (ids are indices in saves), the stats (display order), the slots (screen order), the
  weapon skills and styles (saved by index), `REBINDABLE` (the controls screen's order), the
  wiki's page and table order. Moving an entry is a deliberate change: say so in the PR.
- **Content that churns is a directory**, one file per entity (`assets/data/creatures/`,
  `objects/`, `materials/`, `affixes/`). Never put two unrelated entities in one file. A table's
  ids are indices in path order; ids moving after a new file are the release's save bump's
  business, not the PR's.
- **A feature's dispatch lives in its own module**: one match arm in `World::player_acts`
  calling `self.feature(..)` in `world/<group>/feature.rs`, one line in each other hot file, and
  its own tests file.
- **`world/` is one folder per subsystem**: `world/mod.rs` declares the groups; each folder's
  `mod.rs` lists its modules, then its test modules inside one `cfg_if!` block, each sorted by
  name. A new module is one `mod feature;` line, its tests one `mod feature_tests;` line in the
  block. The `cfg_if!` is a local macro named after the `cfg-if` crate's because rustfmt follows
  `mod` declarations inside a macro of that name only.
- **Visibility in `world/`**: an item starts at `pub(super)` and widens to `pub(in crate::world)`
  when another folder uses it (`pub(crate)` only for code outside `world/`); `super::` reaches
  only its own folder.
- **Creature roster PRs** change data only: a new kind is its own file in `assets/data/traits/`
  (only when something uses it); `assets/data/plurals.toml` is
  alphabetical; test fixtures take their factions from the shipped data, so a new faction or
  creature edits no test.

## One home per fact

A fact written in several places drifts, and makes every feature PR edit four to six files. So
each kind of fact has **one home**; everywhere else links to it.

| Kind of fact | Its one home | Never in |
|---|---|---|
| What a module, type, or function does; its fields; what it calls | the code: `//!` on the module, `///` on the item | `docs/dev/` |
| Rules and intent in the game's terms | `spec/` | `docs/dev/`; code comments beyond a link |
| Numbers (`content.md` "Tuning numbers live in data") | the data under `assets/`, never a Rust `const`; its comments name keys, not values | prose anywhere, `//!` included; the wiki's generated tables show them |
| Explanation for players, exact numbers | `wiki/` (generated tables, `xtask/src/wiki/`) | `docs/dev/` |
| Invariants spanning modules, chokepoints, extension recipes | one line in the area's `docs/dev/` file and on the chokepoint's own `///` | |
| Owner rulings and decisions the code cannot show | `docs/dev/`, one line with the date or issue | |
| Commands, flags, dump layers, action text, replay files, how-tos | `cli.md`, this playbook, `golden.md`, `releases.md` | CLAUDE.md and `spec/13-development.md` link |
| How agents work | CLAUDE.md (short), this playbook, `ops/agents/rules.md` | |
| History: what was tried, slices, "so far" | git, PRs, issues; `optimizations.md` for rejected performance ideas only | `docs/dev/`, `spec/` |

- **A PR edits the home of each fact it changes**, and turns a copy it comes across into a link.
  Most PRs change no doc.
- **The homes state what is true now**, not its history: no "since #N", "was X, now Y", "no
  longer", or "until #N". An issue link belongs where the reason matters, at most one a section.
- `spec/` names no module, function, issue, or history (the owner, 2026-11-14).
- Each `docs/dev/` file stays under 400 lines; `cargo xtask hygiene` checks it.

## The save format: pinned to the version

A save loads only in the exact game version that wrote it (`saves.md`); another version's is
listed, never loaded. The workspace version is the pin, so a PR that renames, removes, or merges
an id adds **no** load-time mapping, alias, or lenient read, and no `#[serde(default)]` on a new
field of saved state. A PR that changes `WorldState` or the content fingerprint (any new id in an
indexed table) says "saves change": development builds share a version, and a save a build
cannot read is renamed `<id>.sav.bad`, never lost. The release that bumps the version touches no
test file: fixture summaries say `@VERSION@`, the screen snapshots `[version]`.

## Random streams: every rule draws by its own key

There is no shared gameplay stream. Every rule draws from a stream keyed by what it decides, so a
draw added to one rule never moves another's rolls, and unrelated replays and snapshots stay as
they were. The scheme is `rng.rs`'s module docs; the rules:

- **A moment's draw** is `draw!(self, "<rule>/<decision>/<actor key>")` in a `World` method:
  distinct decisions take distinct labels; several dice of one decision share one. An actor is
  named by its `Actor::key`, never its `ActorId` (a creation counter that renumbers).
- **A one-shot decision of an entity** (its drops, its grade, a trader's wares) is
  `Rng::stream(seed, "<rule>/<key>")`, keyed by something unique by construction.
- **A kept stream of a subsystem** is sequential and kept in the state; add one only when the
  rolls must continue across the run in order.
- **Unique and stable.** A key names *what* is decided, never how many things came before it. A
  PR that adds or changes keys says why each is unique and stable.
- **Every label is written at its site** (`grep 'draw!(' crates/ascmearc-core/src` lists them);
  a new one-shot or kept stream joins the table at the top of `rng.rs` in the same PR.

**The state hash** (`World::state_hash`) hashes the postcard encoding of `WorldState`, so it also
depends on postcard's and `rand_chacha`'s serde formats: a dependency bump that changes either
changes every replay's hashes with no rule change. Such a bump says so and re-creates the test
replays (`cargo dev-cli replay --create`, then `--verify`).

## Design documents

A design that needs the owner's approval before anyone builds it is a **draft PR that adds
`docs/design/<topic>.md`** and changes nothing else (CI then skips the build).

- The owner reviews it in the PR; each revision is a commit.
- **Merging the PR approves the design.** Then split it into issues, each linking its section.
- **The PR that finishes building it deletes it**: its rules and decisions move to their one home
  first (`spec/`, the area's `docs/dev/` file, or the code's doc comment).
  `docs/design/README.md` lists the unbuilt designs.

## Agents

Roles, briefs, and models: `ops/agents/README.md`; what every brief shares:
`ops/agents/rules.md`, the one copy.
