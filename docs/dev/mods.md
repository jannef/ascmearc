# Mods

Desktop modding; the player's guide is `wiki/src/mods.md`.

## Rules

- **A mod is a folder of whole files** laid over the content: `mod.toml` (`name`, `description`,
  `version`, the exact `game_version`) and files at the paths they have under `assets/`. The same
  path replaces the game's file whole; a new path adds one. There is no per-field merge and no
  way to delete a game file: a mod that changes one field of a dungeon, generator, land, or
  limits file ships the whole file. Particles, sounds, and music are files like any other.
- Mods are data, never code. Every `.toml` under the folder is content, and so is a score
  directly under `music/` (`content::is_content_file`); other files are left alone. A symbolic link to a folder or in a
  content file's place is refused.
- **A language file merges by id** instead: a mod's file under `lang/` holds only the entries it
  changes or adds. A language's `lang.toml` is one table and is replaced whole. A mod adds a
  language with `lang/<code>/` files.

## Chokepoints

- The overlay (`ascmearc-assets/src/mods.rs`, `ContentFiles::overlay`) lays mods in order, the
  last winning. The core reads no folder: it loads the merged `ContentFiles`, so every loader
  check runs on the merged set, and an error in a mod's file names it as `mods/<id>/<path>`
  (`ContentFiles::blame`).
- Every loader of a language file reads through `ContentFiles::in_dir`, which gives each layer
  before the file, so the merge by id holds.

## Presentation and saves

No rule reads a mod's text (`lang/`), looks (`data/looks/`), sounds (`data/sounds/`), or music
(`music/`). A mod with nothing else (all `lang/`: a **text mod**) changes how the game reads, looks,
or sounds, never what a save means, so saves, replays, and the fingerprint use
`Content::content_mods` (every other mod). It is told by its paths, never by a flag in `mod.toml`,
so a mod cannot claim to be harmless while it changes a rule. The fingerprint's digest leaves those
files out of a content mod too, so they can change without breaking its saves. A save or replay made
with other content mods is refused (`SaveError::OtherMods`, `Replay::check_mods`).

## The game

Not in the web build. The mods folder is `mods/` in the config folder. `--mod DIR` makes any
fault fatal; a mod from the settings that is missing or fails the load starts the game without
mods, the main menu saying why. The Mods screen's Apply swaps the content only when it loads,
and only from the main menu, where no run holds the old content.

## The example and test mods

- `mods/` holds only the mods players see, `pride_month` (the owner, 2026-11-21). It replaces
  five Cēaptūn creature types with only their `fg` changed: **when a change to those five files'
  other fields lands, copy it into the mod's files too.**
- The test mods live under `tests/mods/` and are not shipped: `creaky_doors` (a text mod
  rewording four door lines) and `tiny_language` (a language `xx`). When a door line they hold
  is renamed or removed, change it there too.
