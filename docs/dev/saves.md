# Saves, storage, and file locations

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/06-content.md. Keep it current with the code, as CLAUDE.md says.

Storage backends (`crates/ascmearc/src/storage.rs`): `Backend::Dir` (native files, atomic writes) or
`Backend::Browser` (wasm `localStorage`, keys `ascmearc/<name>`, e.g. `ascmearc/saves/brakka-1.sav`,
`ascmearc/saves/brakka-1.toml`, `ascmearc/saves/brakka-1.sav.bad`, `ascmearc/snapshots/brakka-1.sav`,
`ascmearc/settings.toml`; bytes base64). `Backend::list(dir)` names the files in a folder (the
browser's from the keys under `ascmearc/<dir>/`, `storage::files_in`, tested natively).
`SaveStore` and `SettingsStore` hold an `Option<Backend>`; new persistent files go through it, never
`std::fs` directly. On the web a hidden tab runs no frames, so the page saves the run
from its `visibilitychange` (to hidden) and `pagehide` listener (`storage::web::hook_page_hide`):
the page's start (`crates/ascmearc-app/src/page.rs`) shares the client between the host and the
listener, which calls `Client::on_page_hidden` between frames, and that saves the run as it
stands (`save::Saving::on_page_hidden`, `SaveStore::save_run`). Nothing is copied in the frames
ahead of it (until #3368 every turn cloned the whole state for the listener); the encoding, 0.2
to 10 ms natively, is paid once, when the page is hidden; `cargo xtask web-smoke` checks a reload resumes at the turn it left. Every store finds
its default place through `storage::default_backend(Folder, lost)` (the config or data folder
natively, browser storage on the web). Unavailable storage means no saving plus a log warning
naming what is lost; failed writes (quota) are messages, never
panics. A page-hide save that fails is only a warning in the browser console (nothing better can
be done once the page is going), so what can be lost is the turns since the last autosave: at
most `AUTOSAVE_TURNS` (50) turns, or the last change of level (#1591). Only the `web-sys` features in `crates/ascmearc/Cargo.toml` are enabled (size).

**Saves are pinned to the game version that wrote them** (#840; `spec/06-content.md` "Saves, permadeath, the graveyard"). A save (`ascmearc-core/src/save.rs`) is a header and then the state, in postcard (below,
"The format"), gzipped at the fastest level. The header is `magic`, `game_version`
(`ascmearc_core::GAME_VERSION`, the workspace version), `content_fingerprint`, `mapgen_version`
(`mapgen::MAPGEN_VERSION`, the generators' version: `docs/dev/mapgen.md` "The generator's
version"), `mods` (the content mods
the run was played with, `[{id, version}]` in load order; #1731,
docs/dev/mods.md; text mods are never listed, #1892, docs/dev/mods.md "Text mods"), and the
state's `campaign` and `scenario` (whose content fingerprint it carries). `save::decode` reads
`magic` and `game_version` first, alone, and refuses a save whose `game_version` is not this
build's (`SaveError::OtherVersion`), whatever follows: those two fields keep their place in every
version. Then it reads the rest of the header and refuses one made with other mods
(`OtherMods`, saying both sets), then one whose fingerprint differs (`ContentMismatch`), then one
made by other generators (`GeneratorMismatch`: a stored chunk is kept as its differences from
regenerated terrain), all before the state is read; then one whose state does not read, or has
bytes after it (`Corrupt`). Bytes that are not gzip, or whose header is not a save's (another
file, or a save in the JSON of the versions before #3326), are `NotASave`. The state is read
straight into `WorldState`, streamed from the decompressor (no whole save in memory, #3268); a
save whose decompressed bytes run past `MAX_BYTES` (64 MiB; a run of 4,307 squares is 10.3 MB)
is `TooLarge`, so a hostile file cannot exhaust memory. The writer streams into the compressor
the same way (`save::tests::a_save_is_its_header_and_state_in_postcard_gzipped`). The client
says `GeneratorMismatch` and `Corrupt` in the player's words (`save.other_generator` and
`save.damaged` in `assets/lang/`; the decoder's detail goes to the log), the other refusals in
the error's own.
Nothing carries a save across versions: no format number, no id maps, no lenient reads.
`save::try_encode`/`try_encode_state` return `Result` (`SaveError::Unwritable`, #1580): a state
that cannot be serialized writes nothing, so `SaveStore::write` and the web page-hide save keep
the save already there and say why (`encode`/`encode_state` are their panicking `#[cfg(test)]`
forms). A `Grid` reads back only if its cells fill its width and height (`#[serde(try_from =
"RawGrid")]`), a level's `LevelGrid` the same, or, chunked, only if each chunk it holds is a whole
chunk on it (`level_grid.rs`; written with both `cells` and `chunks`, the one it is not `None`), and
a level's terrain reads back only with its cells seen the grid's shape and every cell remembered
as changed a cell seen (`world/turn/terrain.rs`, #1585), so a short grid is `Corrupt` (renamed `.sav.bad`), never a panic on Continue. A state
naming something the content does not have (a talent, a story line, an affix value outside its
tier, ...) is refused by `World::from_state`'s checks, never dropped or mapped.
Saved state carries no `#[serde(default)]`: postcard writes every field and reads every field back, so a default is never used. It stays only on types JSON or TOML also reads (a replay's character spec, `replay.rs`; content data). What a run remembers once and for all lives in `Progress` and is saved with it: the first kills
that paid, the uniques met, and the creature types whose first-sight line was said
(`Progress::sighted`, `world/creatures/first_sight.rs`), and the ratfolk craving's state
(`Progress::stripped`, `Progress::laws`: `craving_gifts` and a surrendered character's base,
`craving_from`; docs/dev/craving.md), and the dwarves' oath kills (`Progress::oath_kills`;
docs/dev/oaths.md). Between two
releases every development build shares the version, so there the content fingerprint and the
decoder are what refuse a save a build cannot read (a renamed `.sav.bad`, as below); saves are
not promised across development builds.

An aristocrat's stipend (`world/classes/stipend.rs`, #1405) is `WorldState::stipend` (`Stipend`: the gold and the finds put by), saved
and hashed; its servant is an actor like any other (its `npc` names its dialogue). The merchant's
stake with Factor Wulfrun (`world/classes/invest.rs`, #1407, #3041) is `WorldState::fund` (`Fund`: `cents`, hundredths of a coin,
and `week`, the last week whose return it took), saved
and hashed; Wulfrun is an actor like any other.

The message log (`WorldState::messages`, `messages.rs`) is saved and hashed as composition
entries, never as text (#1885; `docs/dev/localization.md` "The log"): each `{turn, id, args,
count}`, `passing` neither saved nor hashed. The
few lines said as text, each language-neutral with its reason (a typed name, an error's own
words, a dev line; `docs/dev/localization.md` "Language-neutral text"), are the `literal` entry
with its text (`{"id":"literal","args":{"text":{"text":"…"}}}`). So a changed English word
in `assets/lang/` moves no state hash and loads in any save; a renamed message id, a role added,
or an argument changed does, like any field, under the version pin.

A charmed ally (`world/allies/charm.rs`, `docs/dev/allies.md` "Charmed") saves its charm in its
`Actor::ally`: `AllySource::Charmed { spell, faction }`, the `faction_override` it had (`None` for
none) put back when the charm ends, and `Ally::until`. A save of this build with one
does not load in a build before it (the variant is new), as the version pin already says.

A save holds only the current floor of an endless branch (`docs/dev/mapgen.md`,
`world/levels/endless.rs`): `WorldState::endless` is a count of floors made and the deepest depth by branch, so its size does not grow with depth. A Pit (`world/levels/pit.rs`) is kept the same way: `WorldState::pits` holds a record per Pit by its integer
(`Pit { from, sealed }`: the mouth's level and the warden's death), the
mouth is a `StairsLink` saved with its level as every link is, and the only Pit floor in the
save is the current one. `WorldState::seals_struck` (#2693) holds the marks of the run struck so
far, a sorted set of ids; a level's gates of one open as the player arrives
there (`world/fixtures/seal.rs`), so the levels themselves keep no copy.

The summary beside a save records the version too (`Summary::version`; empty in a summary from
before the pin, which counts as another version). `SavedCharacter::playable` is true when the
summary names this version, or there is no readable summary (the save is tried, and the
envelope decides). The Characters screen lists another version's save with `other version` in
the level column and `Made by version 0.8.0 of the game: it cannot be continued here.` above
its place; Enter does nothing on it, Erase deletes it through the dialog. Continue
(`SaveStore::last_played`, the main menu's Continue row, and a start that skips the menu)
resumes the character played last that is playable; the main menu offers Characters while any
save is listed, Continue only with a playable one. Resuming another version's save
(`Resume::Failed`) leaves it as it is: never renamed `.sav.bad`, still listed. The screen
snapshots' fixture (`tests/golden/saved-characters`) holds Osric, made by 0.8.0 and played
last; the other summaries say `version = "@VERSION@"`, which the tests write as this version
when they copy the fixture (`save::saved_characters_fixture`, #1532), so a release bumps
nothing in it. Read straight from the folder (a `--capture` with `--save-dir`), they list as
another version's.

Replays are not pinned: a replay records its build (`game_version`, the content's `campaigns`,
and its `content` fingerprint), but `replay --verify` and `--replay` play it in any build and
compare the state hashes step by step, which is the check that matters (a replay whose hashes
still match is still good, and the tests' replays live across releases). Another build is said
as a warning naming both builds (`Replay::build_note`), and its replay plays only up to the first
step whose hash differs.

**The format** (#3326): postcard (the `postcard` crate), a compact binary serde format. It writes
every field of a struct in its order with no name, a number as a varint, and every list and map
with its count ahead of it; it is not self-describing, so a type reads back only what it wrote,
field for field. So every type a save holds keeps to these rules:
- **No field is left out when written**: no `skip_serializing_if` or `skip_serializing`, or the
  field after it would be read in its place. The one exception is decoration the state hash
  leaves out (`skip_serializing_if = "crate::unhashed::unhashed"`), skipped only while hashing.
  `save::tests::no_save_type_leaves_a_field_out` reads the sources of `ascmearc-core` and
  `ascmearc-lang` and allows the others only in the files of types no save holds (perception,
  replays, dumps), counted by file. `#[serde(skip)]` (neither written nor read) is fine.
- **No shape read by looking at the data**: no `#[serde(flatten)]`, untagged or internally
  tagged enum, or `deserialize_any`. An enum is written by its variant's index (the default,
  externally tagged). `Dice` and `Roll`, read from TOML as text or a number, read a save's text
  only (`is_human_readable`).
- **A custom `Serialize` writes the shape its `Deserialize` reads**: `LevelGrid` writes `cells`
  and `chunks` both, one `None`, as `RawLevelGrid` reads them; `Seen` writes `RawSeen`.
- **Text is read owned** (`deserialize_string`, as `Ident` and `ActorKey` do): the reader
  streams through a scratch of `SCRATCH` (64 KiB) for each text, so a longer one is damage.
- **Counts are checked by the bytes, never trusted**: a list takes room for at most a MiB of
  items ahead (serde's cautious size hint) and stops at the end of the bytes, so a damaged or
  crafted count is `Corrupt`, never an allocation (`save::tests::a_corrupt_count_is_refused_as_damaged`).
  An actor id must be below `actors::MAX_IDS` (2^24) as it is read, before the store's index
  (4 bytes an id, up to the highest) is sized for it, so an id near `u32::MAX` is `Corrupt`
  instead of a 16 GiB index (#3283; `save::tests::rejects_an_actor_id_beyond_any_runs`);
  `World::from_state` then checks every id against `WorldState::next_actor_id`. A grid's size is
  checked before room is made for it (`level_grid::readable`, #3283): a chunked one (its terrain
  or its cells seen) of at most 2^20 chunks, a dense one of at most 2^26 cells (each cell is at
  least a byte of the state), so a crafted size is `Corrupt`, never a slot per chunk or a bit per
  cell of an absurd grid (`level_grid::tests::refuses_a_grid_beyond_any_worlds`,
  `seen::tests::refuses_a_grid_beyond_any_levels`).

The format is canonical (every map is a `BTreeMap`, a number has one encoding:
`save::tests::the_same_state_gives_the_same_bytes`), so the state hash is FNV-1a over the
state's postcard bytes (`world/turn/hash.rs`, `docs/dev/merging.md` "Random streams"). On a run of
4,307 squares and 16,267 actors (#3326's measurements, Linux, release) a save is 1.56 MB, written
in 39 ms and read in 92 ms, against 1.52 MB, 305 ms, and 199 ms as gzipped JSON; hashing the
state takes 17 ms against 32 ms. `ascmearc-cli save FILE` prints a save as JSON
(`save::to_json`; `docs/dev/cli.md`).

**Memory after a load** (#3292): the decode should leave the heap as a world built in place would,
without holes between live blocks or lists with room to spare. A temporary freed after the read
leaves holes: the actors were once read into a `BTreeMap<ActorId, Actor>` and then moved into
the actor store (#3262), whose nodes (about 13 MB on a run of 16,000 actors) were freed between
blocks still in use. `Actors`' `Deserialize` reads each actor straight into the store instead
(`ById`, `world/turn/actors.rs`). A list is read into room for its count, so an inventory of
one stack has room for one (`save::tests::a_loaded_inventory_has_room_for_its_stacks_only`,
`world::turn::stored::tests::a_stored_chunk_read_back_has_room_for_its_cells_only`). Reading the
maps by position and the chunk records straight from their pairs, instead of collecting a `Vec`
first, took 3.4 MB more heap on the Mac (built by insertion, a B-tree's nodes are half full;
collecting fills them), so those are still collected.

**One save per character** (#218; `save.rs`, `save/characters.rs`): every character has a save id,
a slug of its name and the lowest free number (`characters::fresh_id`: `brakka-1`, then
`brakka-2`; an id is taken while any file of it is left: its save, a kept `.sav.bad`, its summary,
its snapshot), and the files `saves/<id>.sav` (the world, `ascmearc_core::save`) and, beside it,
`saves/<id>.toml` (`save::Summary`: name, race, and class by id, named as the list
shows them by `Summary::race_and_class` (a summary another version wrote with the names shows them
as written), level, place (the level's name as the game says it, `Summary::place_name`; text
another version wrote reads as text), the campaign's name
(`docs/dev/campaign.md`), and when it was last
saved, wall-clock seconds since 1970, shown in UTC by `save::played_text`), so the list of saved
characters (`SaveStore::characters`, the one played last first) reads no save. A save without a
readable summary is listed by its id. The run in progress carries its id (`Game::save_id`, given by
`SaveStore::new_id` when a run starts, `Game::new_run`/`Game::start`, or the id resumed), and every
way of saving writes that character's files only: autosave (also as soon as a run starts or is
resumed, so a new character is listed at once), quitting, closing the window, the web page-hide
save, and the dev snapshots (F5 / F9: `snapshots/<id>.sav`). Continue (`MenuChoice::Continue`)
resumes `SaveStore::last_played`, and so does a start that skips the menu unless `--new`,
`--capture`, `--replay`, or `--record` (replays and recordings always start a fresh run); the
Characters screen resumes one by id (`MenuChoice::Resume`) or deletes it after the dialog
(`MenuChoice::DeleteCharacter` → `SaveStore::delete_character`). An unreadable save is renamed
`<id>.sav.bad` when resuming it fails (never deleted; its summary goes, so the list no longer
shows it) and the main menu opens afresh with the reason. A save that fails as the window closes
(`save::Saving::on_quit`, a step of the client's last frame: `docs/dev/client.md` "The client's life")
is logged with `tracing`'s `error!` (the log file too: a game started from a shortcut has no terminal, #1591). Captures and replays never write: with
`--save-dir` their store is read-only (`SaveStore::read_only`), so a capture can show the list of
the characters in a folder (`tests/golden/saved-characters`, whose saves are placeholders: only the
summaries are read; the screen snapshots' `main-menu-saved` and `characters-screen` read it too). A pre-#218 `run.sav` is left alone: not read, listed, or deleted (its
version is not this one's, and its character has no name).

The envelope lives in `ascmearc-core/src/save.rs`, `Content::fingerprint` in the content. There
is no format number to bump: a release's new workspace version is what retires the saves of the
last (`docs/dev/merging.md`). An incompatible `WorldState` change, or adding or reordering
terrain, creatures, lights, levels, objects, equipment slots, skills, weapon skills (fighting
styles too), statuses, diseases, traps, or dungeon branches, invalidates development saves of
the same version too (affixes are saved by id: adding them does not, removing one a save uses
does); say so in the PR. A new field changes every save, as the format reads fields by their
order.

**Permadeath**: when the player dies, `screens::on_death` deletes that character's files, and no
other character's (`SaveStore::delete_character(&game.save_id)`: its save, summary, and snapshot)
and opens the death screen; `SaveStore::save_run` never writes a dead run (it deletes instead), so
autosave, quitting, and closing the window cannot bring it back, and the web build parks no state
for the page being hidden. A run that ended by an ending (`WorldState::ending`, an
`Ending { turn, time, place, id }` beside `death`, saved and hashed;
`docs/dev/campaign.md` "Endings") is over the same way: these seams read `World::run_over()`
(death or ending), never `death()` alone. `screens::on_ending` (after `on_death` in the frame's
follow) deletes that character's files as `on_death` does and opens the end screen
(`docs/dev/screens.md`); there is no "keep playing".

**The graveyard** (#1137, `crates/ascmearc/src/graveyard.rs`, design `monster-dread.md` §9.5):
`on_death` also appends the character to `graveyard.toml` beside `settings.toml` (the config
folder; portable mode's `ascmearc-data/config`; the web's `localStorage` key
`ascmearc/graveyard.toml`), one `[[fallen]]` table each (`name`, `race`, `class`,
`level`, `xp` (the experience total at death, #1252; 0 in older entries), `cause` (`stone`, a status id, `starved`, a trap's id, a creature's id, ...),
`killer`, `place`, `turn`, `age`, `when`, `version`, `gifts` (the profane gifts held at death by talent id, #1809; left out when none; `cause = "profane"` is a character the thirteenth gift took), `score` (the run's score, `PerceptionView::own_score`, #3238; left out in older entries, which read `None`)), through `Backend::append`: the file is
never rewritten, and the death screen says "Remembered in the graveyard." when the entry went in.
An ending (`on_ending`) appends a **`[[departed]]`** table instead (`graveyard::Departed`: the
`[[fallen]]` fields that apply, `name`, `race`, `class`, `level`, `xp`, `place`,
`turn`, `age`, `when`, `version`, `ending`, the row's id, and `score`), for a victory and a loss alike
(design `first-victory.md` §5.5): **the departed are never buried** (`GraveyardStore::dead` reads
only the fallen) nor named on a petrified statue: those whose row is a loss stand on burial
grounds' plinths instead (`GraveyardStore::departed`, the losses the most recent first with the
row's `record` in the language shown, given to `World::set_graveyard` beside the dead;
docs/dev/graves.md). The Graveyard screen lists the departed whose row's
`outcome` is `loss` among the fallen (`graveyard::losses`), each with the row's `record` line;
winners are kept for their own gallery (#2678), and the end screen says "Remembered in the
graveyard." only for a loss. A reader from before `[[departed]]` cut the file only at
`[[fallen]]`, so a departed table fell into the fallen entry before it, which still reads, and
was ignored (`an_older_reader_ignores_the_departed`).
Captures and replays keep none unless `--config-dir` names one. **This file is the one
deliberate exception to version pinning**: its reader (`graveyard::parse`)
ignores unknown fields, defaults missing ones, and skips an entry it cannot read (each
`[[fallen]]` or `[[departed]]` table is parsed alone, the file cut at both headers,
`graveyard::parse` and `parse_departed`; so half an entry a crashed append left costs only that entry,
#1573; `a_torn_append_skips_only_its_own_entry`); a field is
never renamed or re-meant; no format number, no migration. `a_fixture_written_by_0_11_reads`
pins it, and `the_experience_field_reads_and_defaults` and
`the_score_field_reads_and_an_older_entry_has_none` pin `xp` and `score` beside it. The main
menu's Graveyard screen reads it whole, ordered by `graveyard::by_score` (`graveyard::rank`: the
entries with a `score` first, by it, then `when`; then those without, by `xp`, then `level`,
then `when`; all most first; ties the last written first; `docs/dev/screens.md`).

**The score** (`ascmearc-core/src/perception/score.rs`, design `graveyard-score.md`):
`PerceptionView::own_score` is `None` while the run goes on and, once it has ended, the sum of
five terms whose numbers are `[score]` in `assets/data/experience.toml` and the ending row's
`score` (`endings.toml`'s field reference): `Progress::peak_danger` (the highest
`Content::floor_danger` of an arrival, kept by `World::discover_level`, so a player-scaled area
counts at its danger on arrival) up to `danger_cap`, times `danger`; each unique type in the kill
tally (`Quests::kills`, credited kills only), its level times `unique`; each key of
`Discovered::kills`, its level (a family's least, `Content::family_levels`) times `first_kill`;
each quest record with `completed >= 1`, times `quest`; and the ending row's `score`. A pure
function of the run's state: replays verify. Tests: `world/character/score_tests.rs`. The core never reads it: as a run begins (`Game::start`, New run) the app gives the run
every entry, most recent first (`GraveyardStore::dead` → `World::set_graveyard`), each a
`world::Fallen` with its name, race, class, `petrified` (`cause = "stone"`), and `death`, how and
where they died in the Graveyard screen's words (`graveyard_screen::death_words`, "Killed by a
kobold in Fyrdelf 3, The Ascmearc"); kept in `WorldState::graveyard` so a resumed run sees the
list it began with. Statues are named from the petrified (`docs/dev/mapgen.md`), and the rest
are laid in Līctūn's graves and crypts (`docs/dev/graves.md`; `set_graveyard` lays them again on
the levels made already). The lists (`Graveyard`: the fallen and the departed),
`Statue::name`, `LevelState::graves`, and `LevelState::buried` are left out of the state hash
(`unhashed.rs::unhashed`, skipped while `WorldState::hash` serializes, and
`hash.rs::levels`), so a replay verifies under any graveyard; saves keep them.
`ascmearc-cli --fallen NAME:RACE[:CLASS][:stone],...` gives a dev run one.

**File locations** (`crates/ascmearc/src/paths.rs`, the one place that decides; never call
`ProjectDirs` elsewhere): `paths::init(&args, check_only)` runs first in `main`, before logging,
and `paths::locations()` is what stores, logging, and the Files screen ask (it carries each
folder's `Reason`, shown by `--paths`). Precedence per folder: `--config-dir` / `--save-dir`, then
`--portable [DIR]`, then an `ascmearc-data` folder next to the game (`paths::game_folder`: the
executable's folder; on macOS next to the `.app`, never inside it), then the platform dirs
(`directories`, app name "ascmearc"; macOS `~/Library/Application Support/ascmearc`). Portable
layout `ascmearc-data/{config,data,logs}`; `Locations::prepare` creates it and warns (never
fails) when it is unwritable. `resolve` is pure over `Inputs` and tested without a filesystem; new
files go in the folder `Locations` gives (`saves_dir()` and
`snapshots_dir()`, from `paths::SAVES_DIR` and `SNAPSHOTS_DIR`, which the save store names its files
under). `ascmearc --paths`
prints the report and exits; `ascmearc --move-data native|portable [DIR] [--dry-run]`
(`move_data.rs`: copy, compare, rename, remove; `*.bak-<time>` for conflicts; refuses while a game
holds the shared lock on `logs/.in-use`) moves files between the two layouts. Settings > Files
(`ui/files_screen.rs`, `ScreenName::Files`, `--screen files`) shows the report with Open folder.

**The old name** (`crates/ascmearc/src/old_name.rs`, #1680): the game was called Warlock until
0.18. `paths::init` first moves the old places to the new ones, once: the platform folders (app
name "warlock", each of config, data, and logs; one inside another moves with it), a
`warlock-data` folder next to the game, then `warlock-keys.toml` in the new config folders; on
the web, every `warlock/…` key to `ascmearc/…` (`storage::web::rename_raw`). A place moves only
when the old one exists and the new one is missing or an empty folder, so nothing is overwritten.
Each move is a note logged at startup (`logging::note_early`; a failure is a warning). `plan`,
`plan_keys`, and `browser_moves` are pure and tested without a filesystem.
