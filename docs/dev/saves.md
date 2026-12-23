# Saves, storage, and file locations

The rules are `spec/06-content.md` "Saves, permadeath, the graveyard".

## Storage and file locations

- Every persistent file goes through a `storage.rs` `Backend` (native files with atomic writes,
  or the browser's `localStorage` under `ascmearc/<name>`), never `std::fs` directly. Failed
  writes are messages, never panics; unavailable storage is no saving plus a warning.
- `crates/ascmearc/src/paths.rs` is the one place that decides where files live; never call
  `ProjectDirs` elsewhere. `--paths` prints the locations and why; `--move-data` moves them.
- On the web a hidden tab runs no frames, so the page saves the run when it is hidden
  (`storage::web::hook_page_hide`); `cargo xtask web-smoke` checks a reload resumes there.

## Pinned to the version

**Saves are pinned to the exact game version that wrote them** (#840). `save::decode` reads
`magic` and `game_version` first and refuses another version whatever follows: those two fields
keep their place in every version. Then it refuses other mods, another content fingerprint, and
other generators, before reading the state. **Nothing carries a save across versions: no format
number, no id maps, no lenient reads, no `#[serde(default)]` in saved state.** A state naming
something the content lacks is refused by `World::from_state`, never dropped or mapped.

Between releases every development build shares the version, so the fingerprint and the decoder
refuse what a build cannot read; saves are not promised across development builds. A change to
`WorldState`, a new field, or adding or reordering terrain, creatures, objects, slots, skills,
statuses, and the like invalidates development saves of the version: say so in the PR. A
release's version bump retires the last release's saves (`merging.md`).

Replays are not pinned: they play in any build and compare state hashes step by step
(`cli.md` "Replay files").

## The format

Postcard, gzipped (`ascmearc-simulation/src/save.rs`). It writes every field in order with no name
and is not self-describing, so a type reads back only what it wrote. Every saved type keeps to:

- **No field is left out when written** (no `skip_serializing_if`), but for what the state hash
  leaves out, skipped only while hashing. `#[serde(skip)]` is fine.
- **No shape read by looking at the data**: no `#[serde(flatten)]`, untagged or internally tagged
  enum, or `deserialize_any`.
- **A custom `Serialize` writes the shape its `Deserialize` reads.**
- **Text is read owned**, through a bounded scratch; a longer text is damage.
- **Counts are checked by the bytes, never trusted**: a damaged or crafted count, an actor id
  beyond any run, or a grid beyond any level is `Corrupt`, never an allocation or a panic.

The format is canonical (every map a `BTreeMap`), so the state hash is FNV-1a over the state's
postcard bytes. A state that cannot be encoded writes nothing and keeps the save already there.

## Memory after a load

The decode leaves the heap as a world built in place would: no temporary collection freed after
the read (the actors are read straight into their store), and every list read into room for its
count only.

## One save per character

Every character has a save id (`brakka-1`) and its files `saves/<id>.sav` and the summary
`saves/<id>.toml`, so the Characters list reads no save. Every way of saving writes the current
character's files only. **An unreadable save is renamed `<id>.sav.bad` when resuming it fails,
never deleted**; another version's save is left as it is, listed but not playable. Captures and
replays never write saves (`SaveStore::read_only`).

**Permadeath**: `screens::on_end` deletes that character's files and no other's, and
`SaveStore::save_run` never writes a dead run. A run that ended by an ending is over the same
way: the client's seams read `World::run_over()`, never `death()` alone.

## The graveyard

`graveyard.toml` in the config folder: a `[[fallen]]` table a death, a `[[departed]]` table an
ending, **appended, never rewritten** (`crates/ascmearc/src/graveyard.rs`). **This file is the
one deliberate exception to version pinning**: its reader ignores unknown fields, defaults
missing ones, and skips an entry it cannot read; a field is never renamed or re-meant. **The
departed are never buried** nor named on a statue: a loss stands on a burial ground's plinth, a
victory on Cēaptūn's pedestals (`world.md`). The core never reads the file: the run is given
its dead as it begins, kept in the state, and left out of the state hash, so a replay verifies
under any graveyard. The run's score is a pure function of its state
(`ascmearc-simulation/src/perception/score.rs`).
