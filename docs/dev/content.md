# Content files and levels

The rules are `spec/06-content.md`. Content (`assets/campaigns`, `assets/data`, `assets/vaults`,
`assets/lang`, `assets/music`) is TOML (and ABC scores). A world's own levels, scenarios,
branches, quests, dialogue, and creature types live in its campaign (`campaign.md`).

## Chokepoints

- `ascmearc-simulation` embeds no content: it takes a `ContentFiles` and `Content::load` builds the
  tables. `crates/ascmearc-assets` embeds `assets/` for the binaries (`ascmearc_assets::files()`,
  or `from_dir` for `--content-dir`), so a data edit never rebuilds the core. Core's tests read
  `assets/` from disk and share one parsed copy (`test_support::CONTENT`).
- A table loader reads `ContentFiles::table(name)`: `data/<name>.toml`, then
  `data/<name>/**/*.toml` in path order, then each campaign's in `campaign_order`. Ids are indices
  in that order and feed the fingerprint, so moving entries between files changes ids.
- A loader reads files only through `ContentFiles`' accessors (`get`, `get_optional`, `table`,
  `in_dir`), which count what was read.
- Rules code reads an id the engine names as `content.ids().x`, never the string.
- A legend entry's faction and alignment overrides are read with `Actor::faction` and
  `Actor::nature`, never the creature type's.

## Tuning numbers live in data

**Tuning numbers live in data** (the owner, #1541): a number a designer would tune (a check's
difficulty, a range or reach, a chance, a duration, a to-hit penalty, a multiplier, a floor or
cap that is balance and not an invariant) is never a Rust `const`. It goes in the data file of
its rule when there is one, else in a table of `data/rules/tuning.toml` (`content/tuning.rs`:
one table per rule, every key required, each checked against its bounds at load), and the rule
reads it from `Content`. The wiki's tables read the same value, so they cannot drift.

What stays in Rust is structural: units and scales, array sizes and id ranges, hash constants,
search bounds of an algorithm, the AI's path costs, the coarse-turn stride, sentinels, caps that
are invariants of a format or a rule, and the dev actions' own numbers. No Rust `Default` repeats a
rules file's numbers: the file is required (#3674). Comments name keys, never values.

## Adding one

- **A small rules file** of one system goes in `assets/data/rules/`, one file per system, named
  by it (the owner, #1541): one folder, while two PRs adding a system touch different files. It
  is a type implementing `Rules` (`content/table.rs`; `rules!` for one read as itself) and one
  `rules` line in `content/registry.rs`, which makes its `Content` field, its accessor, and its
  load (the file is required, and a set without it is refused by its name). A field that names
  an entity of a table is a `Ref<T>`, never a `String` checked by hand; it names only what the
  registry lists above the file or names in its id-only first pass (the top of its first `do`
  block). A rules file that is a table, that several systems read, or that lists
  entities others name stays where it is.
- **A new entity in a table that grows** (`assets/data/creatures/`, `objects/`, `materials/`,
  `affixes/`, `talents/`, `classes/`, `uniques/`, `skills/`, `status/`, `terrain/`, `factions/`,
  `room_effects/`, ...) is **one file per entity, named by its id**, so two PRs adding entities
  never touch one file. Where order is saved or shown (statuses, terrain, factions, room effects,
  talent trees and systems), files are `NNN-id.toml` in steps of 10 and a new entry takes a free
  number where it belongs, never the last; classes and background chapters are `NN-id.toml`.
  A family file holds several entries only for variants always edited together.
- Each directory's `README.toml` is comments only: the field reference for authors.
- Every other `data/*.toml` is a single file whose order means something (slots, stats, weapon
  skills, actions): never split it.
- **A new list over creatures, objects, materials, or affixes gets an explicit sort key**:
  nothing visible follows their load order (the wiki's tables, shop stock, loot draws, and "shoots
  arrows" all sort by id or name).
- **A new id the engine names** goes into `content/required.rs`, required while the table or
  feature using it is loaded.
- A field's serde form takes the shared pieces in `content/de.rs` (`OneOrMany`, the plain
  defaults), so no module writes its own.
- A creature type made in code (animated objects, mimics) is a `CreatureSpec` built with
  `..CreatureSpec::default()` and goes through `load_creatures` like a file's.

## The loader's whole-set checks

`Content::load` checks whatever set it is given (built in, `--content-dir`, a test's, or a mod's
overlay), so none depends on the embedded copy:

- **Every file is read**: a file no loader read is an error (`README.toml` excepted), so a
  misnamed file or folder fails the load instead of a feature going quietly off.
- **A duplicate id across files is a `ContentError` naming both** (`Table`, `content/table.rs`), in
  every table and across campaigns.
- A table's settings keys (`[rarity]` in affixes, `[healing]` in statuses, `[ladder]` and
  `[rolls]` in skills, the particle and sound `limits`) are set in exactly one file; a second is
  an error naming both.
- **The ids the engine names** (`content/required.rs`) resolve, while their feature is loaded.
- `data/gear_condition.toml`'s `[kinds]` keys are material groups and its tribes' tags creature
  traits.
- Level and vault legends: a `ground` must be plain ground on a feature or door; `swim` never on
  walkable, solid, or special terrain; running water needs a flow on every cell; a vault's
  `danger` range only on a random vault; loot cell names are item classes or groups; a vault's
  `monsters` refuses the placed creature's own keys; objects lie only on walkable terrain.
- The campaign checks (`campaign.md` "The checks").

## Level files and legends

Level maps are ASCII with a legend (see `assets/campaigns/showcase/levels/hub.toml`). A legend
entry may place:

- a `creature` with `faction`, `alignment`, and `status = ["blessed", "weakened*2"]` overrides,
  `carry`, `wield`, and `wear`;
- `objects = ["dagger", "arrow*12", "gem:ruby*3", "great_sword:bronze"]` (top first), or a
  `[[pile]]` without a legend character;
- in a vault, `loot` (a grade, or a grade among item classes; prefer it to a static pile in a
  generic vault) and `monsters` (the floor's population or tags, a `count`); a vault that
  dangerous should be avoidable and pay better loot;
- a `name` and `note` for the place on its cell, a `ground`, `secret = true` on a door, and a
  `flow` on running water (presentation only: no rule reads it).

A level file may give `arrival`, `below` and `storey` (a floor above the ground, `world.md`), `ground_noise` (0 to 10, default 1: how far the ground colour profiles lean, presentation only), and
a vault file `turns = false`, a `danger = { from, to }` range, and its sizes and doors (`[grow]`, `doors`:
rules 16 and 17 of `assets/vaults/README.toml`). Burial grounds: `world.md`.

## Presentation tables

Sounds (`data/sounds/`), music (`music/`), and the client's looks (`data/looks/`, the particles
and what spell effects look like among them) are files no rule reads, outside the content
fingerprint. The client loads them, a mod's fault stopping its start; core leaves them unread. The
client's files name core's things (`terrain = ["brazier"]`), never the other way round. Music is
compiled at load, so a wrong note fails the load with its file and line. What each checks:
`rendering.md` "Particles", `audio.md`, `music.md` "The loader".

## Words

The small text helpers live once, in `ascmearc_simulation::text` (`capitalized`, `article`,
`and_list`, `or_list`, `number_word`), for core, the app, and the wiki. Lists take the Oxford
comma, the owner's choice for all game text. The wiki writes every percentage through
`xtask/src/wiki/util.rs`.
