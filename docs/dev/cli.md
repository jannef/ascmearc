# Command-line reference

The reference agents script against: the `cargo xtask` commands, the game's flags, the terminal
client, `ascmearc-cli`, replays, dump layers, and action text. What the interface must do is
`spec/13-development.md`. A new flag, `--screen` name, scenario, dump layer, or action verb is
added here in the same PR, by its group, never at the end; tests fail while one is not written
here as code (a backtick, then the name). An action's rules belong in its own topic file; here
its syntax and a short gloss. Flags, layers, verbs, and dump fields are ids and stay English.

## `cargo xtask` commands in detail

CLAUDE.md's table has one line a command; `--help` on each prints its flags. `target/` is
Cargo's target directory: xtask follows `CARGO_TARGET_DIR` (`xtask/src/main.rs::target_dir`).

- `smoke`: one capture after 60 frames into `target/xtask/smoke.png`, retried once if flat.
- `clip`: runs the game with `--clip` and encodes a looping GIF (`target/xtask/clip.gif`); the same
  command makes the same bytes. `--actions` makes a replay from `--scenario` first; anything
  after `--` goes to the game. `--strip N` adds a PNG of N frames, `--keep-frames DIR` keeps the
  raw frames, `--before-ref REF` records the same clip at REF in its own worktree and target dir
  (`<OUT>.before.gif`; `--side-by-side` adds `<OUT>.compare.gif`). Game path flags are read from
  the directory you run it in, for both runs.
- `tui-capture`: the terminal client's screen as a PNG (`target/xtask/tui.png`); its flags as
  `clip`'s, `--size COLSxROWS` (100x34); "The terminal client" below.
- `pr-assets push <BRANCH | PR> FILE... [--table BEFORE AFTER]` uploads to the orphan branch
  `pr-assets/<branch>` and prints the markdown; `prune [--yes]` deletes merged and closed PRs'
  branches (`golden.md`).
- `web`: `target/web/` without the test world, and `audio.wasm` beside it; prints the sizes; fails
  if the audio module imports anything but its memory (`client.md`).
- The music's bits as WebAssembly with SIMD, as `audio.wasm` is built (CI's `wasm32 check`): `rustup
  target add wasm32-wasip1`, then `CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS=-Ctarget-feature=+simd128
  CARGO_TARGET_WASM32_WASIP1_RUNNER="node $PWD/xtask/wasi.mjs" cargo test --release -p ascmearc-music
  --lib --target wasm32-wasip1 -- the_same_bits`; `-p ascmearc-neural` without the filter.
- Release configuration: `cargo build -p ascmearc-app -p ascmearc-cli`, checked by `cargo test -p
  ascmearc-assets --test release_content` (`campaign.md`).
- `web-smoke [--lang CODE] <chrome>`: headless Chromium through character creation by the page's
  signals (until the save appears), turns taken, a reload and Continue that must resume at turn
  5, then Save and quit and Continue again; then the sound checks of `xtask/web-audio-smoke.mjs`
  (the worklet's mix against the desktop mixer by hash). Fails on logged errors. Writes
  `target/xtask/web-smoke.png` and `.log`. `--lang fi`: read the screenshot for English left
  over and letters drawn as `?`.
- `window-smoke` (Linux; needs `Xvfb`, `xdotool`, `python3`, `libxkbcommon-x11`): the game in a
  real window on a private Xvfb, keys typed, a resize, a close by `WM_DELETE_WINDOW` that must
  save, then a resume and a SIGTERM that must exit 143 with the same one save. Logs in
  `target/xtask/window-smoke/`.
- `engine-web` builds the engine's `web-host` example for wasm32 into `target/engine-web/`;
  `engine-web-smoke <chrome>` drives it in headless Chromium (`client.md` "The engine's web host").
- `lang [--check] [--strict CODE] [--stamp CODE [--restamp]] [--mod DIR]`: checks each language
  and each mod's `lang/` against English; `--forms fi`, `--suggest fi <KOTUS_XML>` are the
  translator's tools (`localization.md`).
- `docs-check`: every code name in an inline code span of CLAUDE.md, `spec/`, and `docs/dev/` must
  be found in `crates/` or `xtask/` (a grep; `IGNORED` lists the exceptions). Run it after moving
  a file.
- `licenses [--check]`: regenerates `THIRD_PARTY_LICENSES.html` with `cargo-about`. **Run it
  after changing dependencies**; keep `about.toml`'s `accepted` in sync with `deny.toml`'s
  `allow`, and CI's `deny` job in step with `xtask/src/licenses.rs`.
- `wiki [--build] [--check-links]`: `wiki/src/generated/*.md` (not committed); `--build` needs
  `cargo install mdbook --locked` (`wiki.md`).
- `golden [--local] [--update]`: a local tool, never CI; authoritative only on Linux lavapipe;
  references are updated deliberately, never to pass (`golden.md`).
- `abc-oracle [--check]`: abcjs's notes for the ABC corpus and the pieces (needs Node.js; run when
  the corpus or the pin changes; `music.md`).
- `music [PIECE.abc...] [--midi] [--dump] [--wav [--dry] [--patches] [--quality Q] [--networks DIR] [--told FILE] [--tell] [--voices | --orchestra] [--bars A-B]] [--sheet]` (the WAV is what
  the game in its window plays in stereo, its networks' singers and players too and its hall folded in, at High with
  no `--quality`; `--patches`: as the web and a slow machine play it; `--dry`: the front alone;
  `--networks DIR`: with that folder's networks, a copy of `assets/music/networks/` with some of its files replaced,
  one missing or unfit refused, and sung by the artists of an `artists.toml` in it, if there is one; `--told FILE`: its voices perform as the file says, `--tell` writes such a file of what they
  perform by themselves (`xtask/src/music_told.rs`); `--voices`: only the voices that sing words, before the hall and the mixer;
  `--orchestra`: likewise all the others (with the same `--bars`, the two add up to the `--dry` piece);
  `--wav` warns of each breath that a voice's limiter holds down, with its bar, as `cargo dev` does in its log;
  `--bars A-B`: from bar A to the end of bar B, as the whole has them; its line ends with
  `once through N frames`), `--check [--bless | --share K/N]` (the golden hashes and the loudness, always of the patches; a share: of some of the pieces, for CI's machines; `--sung`: some bars of the networks alone, in seconds, and with `--bless` written anew), `PIECE.abc --against READING` (proofread it against a second reading of the print:
  `xtask/src/music_compare.rs`; a folder of typed pages: as it is played, `xtask/src/music_pages.rs`), `--bench-ahead`, `--surround`: compile, export, render, and check the pieces into
  `target/music/`; plays nothing (`music.md`).
- `sung [ID...] [--check]`: the singers' scores of `assets/music/sung/`, on the pieces' clock, into
  `target/sung/ID/VOICE.txt` (`xtask/src/music_sung.rs`).
- `fuzz <abc | timed> [--minutes N]`: libFuzzer; needs nightly and `cargo-fuzz`; not in CI.
- `hygiene`: conflict markers, backup files, any `docs/dev/` file over 400 lines, and a
  command that builds an ascmearc-simulation of its own (`merging.md` "One build of
  ascmearc-simulation").
- `msrv [--install]`, `no-std [--install]`: the `MIT OR Apache-2.0` crates on their
  `rust-version` and on `thumbv7em-none-eabihf` (`releases.md`).
- `icon [--out DIR]`: every size, `sheet.png`, `.icns`, `.ico`, the web and Linux icons into
  `target/icon/`; `mac-app` wraps `target/release/ascmearc` in `Ascmearc.app`.
- `sfx [ID...] [--from PATH] [--sheet] [--board] [--check] [--play] [--map] [--muffle HZ]`:
  renders sounds into `target/sfx/` as `<id>.<slot>.wav`, checked as the loader checks them;
  `--play` plays them through the engine's output (what a sound PR's reviewer runs); `--map`
  lists the event map and what no rule answers. Nothing it writes is committed (`audio.md`).
- `balance [--seeds N] [--only TEXT] [--strict]`, `balance duel OLD=NEW...`: local reports, never CI
  (`balance.md`).
- `style ID [--gens N]` (with `cargo run --release -p xtask --`): trains the net of a cave style on
  its example or goals (`xtask/styles/`), writes the weights into `target/style/ID.toml`, and prints
  their score and a map beside those that ship; `--gens 0` only shows what ships. A few minutes on half the
  machine's cores (`xtask/src/style.rs`).
- `bench-frames [WxH]`, `bench-turns [ROW...]`: frame and turn benchmarks in release; budgets and
  rows in `xtask/src/bench.rs` and `docs/perf.md`.
- `voice-bench [NODES]` (with `cargo run --release -p xtask --`): what a voice of `ascmearc-neural`
  costs on one thread, on weights of no meaning (`xtask/src/voice_bench.rs`).

## The scope: `cargo scope`

`cargo scope FILE...` opens a window to listen to WAV files or a folder of them (on a Mac m4a and mp3 too), switch
between them at the same moment, repeat a stretch, and mark faults. **It opens a window and sounds**: for the owner.

- `--piece ID[:BAR]`: a piece of `assets/music/` as `cargo xtask music PIECE.abc --wav --quality high` has it, from a
  bar (`12`, `12@2`). `--networks DIR` after it: by a folder's networks, as there; name the piece twice for a pair.
- `--section FROM-TO[:NAME]`, as often as wanted: a stretch to hear, in seconds (`1.36-1.52:nur`) or a piece's
  bars (`b12-b14`). `--ask TEXT`: the question, at the top. `--key TEXT`: your name for this listening, told by
  "Done: copy for Claude" with what has no word yet. All are in the marks' file, and each mark's section.
- `--hidden`: tracks A, B, ... in an order by chance, named once asked. `--lyrics ID@FROM`: words for a cut of a piece.
- `--marks DIR`: where the marks' files go, else `scope-marks` in the data folder. With no window and no sound:
  `--picture PNG [--keys KEY,...]`, what the window then shows; `--trace`, what a piece's sections were made of.

## The game: `ascmearc`

A plain build (`cargo run -p ascmearc-app`) is the release build, without the test world.
`cargo dev ARGS` and `cargo dev-cli ARGS` (`.cargo/config.toml`) turn on the `showcase` feature;
the tests and xtask turn it on themselves. **`--capture` and `--clip` run with no window;
anything else opens one**, so scripts always give one of them, and xtask refuses to run the game
without. `cargo dev --help` lists every flag and value.

### Scenarios: `--scenario NAME`

The names are the files of `assets/campaigns/*/scenarios/`; each file's comment says where it
starts. Default `showcase` with the test world, else the first campaign's start.

- The Ascmearc: `ascmearc`, `ceaptun`, `holtwic`, `aelfham`, `drytorr`, `wedertorr`,
  `steorratorr`, `lytelscraef`, `cealdhlaw`, `deopgang`, `gimmwic`, `fennmynster`, `fyrdelf`,
  `grundleas`, `rat_king`, `seal_puzzle`, `utgang`, `drake`.
- The test world: `showcase`, `depths`, `far_seal`, `courtyard`, `winter`, `world`, `forest`,
  `arena`, `quarry`, `traps`, `tower_climb`, `castle`, `summoners`, `thieves`, `tower`,
  `quarrel`, `chests`, `hellegeat`, `shrine`, `mausoleum`, `forge`, `spring`, `glow`, `vast`,
  `walk`.

### The run and the character

- `--seed S` (a number, or a word hashed), `--character RACE,CLASS`, `--name NAME`, `--talents
  IDS` (`hardy,weapon_focus:long_blades`) shape the run that `--scenario`, `--new`, `--record`,
  `--capture`, `dump`, and `replay --create` start; alone they do not skip the menu. A class
  closed to the race or its faith is refused. With `--character` or `--name` the character
  starts with its starting kit, else with the scenario's pack.
- `--new` starts a fresh character instead of resuming the last. Without `--scenario`, `--new`,
  `--replay`, `--record`, or `--capture` the game opens on the main menu.

### Content, window, and captures

- `--content-dir assets` reads content from disk; `--mod DIR` (repeatable, last wins) lays a mod
  over it in place of the Mods screen's (`mods.md`). Both work in `ascmearc-cli` too.
- `--window WxH`, `--scale F` (`1` for reproducible captures).
- `--capture out.png` renders offscreen, saves, exits; `--capture-after-frames N`;
  `--freeze-time SECONDS` pins animation time.
- `--clip DIR` records frames offscreen with time stepped, never frozen: frame `n` is at `n /
  --clip-fps` seconds; `--clip-from`, `--clip-to`, `--clip-fps`. `cargo xtask clip` wraps it.
- `--reduced-effects` forces reduced effects; `--no-audio` opens no device and renders no sound;
  `--lighting basic|dynamic` and `--lang CODE` set those for the launch only.
- `--config-dir DIR` keeps `settings.toml` there; captures and replays otherwise use default
  settings and never write the file.

### Screens: `--screen NAME` (dev)

Opens a screen at startup, also under `--capture`. The names are `ui/screens.rs::ScreenName`'s;
those that open by themselves (death, level-up, the end) have none.

- Main menu: `main`, `new-run` (a release build shows the race), `characters` (reads
  `--save-dir`, e.g. `tests/golden/saved-characters`), `graveyard` (reads `--config-dir`),
  `credits`, `mods` (lists `--config-dir`'s `mods/`).
- Creation: `race`, `sign`, `class`, `chargen-talents`, `name`, `summary`.
- Over a run: `pause`, `help`, `inventory`, `equipment`, `equip-item`, `describe`, `character`,
  `skills`, `weapon-skills`, `magic`, `quests`, `talents`, `story`, `messages`, `abilities`,
  `stances`.
- Item lists: `pick-up`, `drop`, `throw`, `eat`, `read`, `identify`, `decipher`, `temper`,
  `whittle`, `salvage`, `make-do`, `cut`, `give`, `scribe`, `rig`; `profession` (the first
  profession's recipes), `craft-pick` (the first wizard; its steps by `--keys`).
- `barter` over a run that stands where a keeper trades; `dialogue` over a run whose last action was talk with topics (a replay ending in `chat:SE`).
- Over the main menu, or the pause menu when a run is named: `settings` (open a page with
  `--keys 3`), `files`, `controls`, `dialog` (the quit dialog).

### Dev flags for captures and replays

- `--fire`: start aiming what is ready, as `t` does. `--look X,Y`: start in look mode there.
- `--keys "KEYS"`: keys pressed at startup after any replay (characters, or `Enter`, `Esc`, `Tab`,
  `Up`, `Down`, `Left`, `Right`), routed in frame 0; `--keys-after-frames N` holds them to frame
  N; `--keys-every-frames N` presses one every N frames.
- `--replay FILE` applies a replay at startup (its scenario, seed, and character win; a hash
  divergence is a warning). `--record FILE` writes every applied action, rewritten after each.
- `--dev`: the dev keys in a release build (always on in debug: F2 reveal map, F3 vision profile,
  F4 light values, F5/F9 snapshots, F6 skip an hour, F7 weather, F8 identify all; fixed keys,
  listed by neither Controls nor `?`) and New run's seed field (without it the seed is random
  and never shown).

### Data, keys, and saves

- `--portable [DIR]`, `--paths`, `--move-data native|portable [DIR] [--dry-run]` (`saves.md`
  "Storage and file locations").
- `--reset-keys`; `--export-keys FILE`, `--import-keys FILE` (the keymap format; they exit).
- `--install-desktop-entry`, `--uninstall-desktop-entry` (Linux, not `ascmearc-tui`; the `ascmearc-icon` crate's docs).
- `--save-dir DIR`: saves in `DIR/saves/<id>.sav`; read-only under `--capture` or `--replay`.

## The terminal client: `ascmearc-tui`

`cargo dev-tui ARGS` (a plain `cargo run -p ascmearc-tui` is the release build) takes the game's
flags, saves, and settings; capture and window flags mean nothing to it. `--ascii` draws only
ASCII. It needs 24-bit colour; SIGTERM and SIGHUP save as the close button does. Its pictures
come from `cargo xtask tui-capture` only (Linux and macOS): it runs the real binary in a real
pseudo-terminal under its own `--portable` dir, decodes the bytes into cells, and draws them in
the game's font, failing on a glyph the font lacks; it takes the screen once nothing is written
for `--quiet` ms (1000) and fails if that never happens within `--timeout` s (60). `--text`
writes the screen and its colours as text; `--check` captures twice and fails unless the PNGs
are the same bytes and the first `@` is drawn in its cell's colours (`cargo xtask tui-capture
--scenario showcase --check -- --freeze-time 1`).

## The headless dev loop: `ascmearc-cli`

No window, no engine. `replay --create` records the `--mod`s given; `replay --verify` and `dump
--replay` refuse a replay whose mods differ.

| Task | Command |
|---|---|
| ASCII dump after actions | `cargo dev-cli dump --scenario showcase --actions "move:N" --layers view,fov` |
| Dump a replay's end | `... dump --replay runs/x.json [--actions "wait"] --format ascii\|json [--state]` |
| Create a replay | `... replay --create --scenario showcase --actions "move:N wait" -o runs/x.json` |
| Verify a replay | `... replay --verify runs/x.json` (the first diverging step on a mismatch) |
| Verify it saved and loaded too | `... replay --verify runs/x.json --explain` (played again with a save and load after every step: the first step that differs, and the parts of the state that do) |
| Print a save as JSON | `... save saves/brakka-1.sav` (this version's saves only) |
| Preview a generated level | `... gen --level depths:3 --seed ascmearc` (`--campaign`, default `showcase`) |
| A local area with given ports | `... gen --level local:25,20 --edge "E:way@17,W:road@30"` |
| Probes | `... content`, `... sweep`, `... loot --level 12 [--source chest]` |

- `dump` and `replay --create` take `--character`, `--name`, `--talents`, and the graveyard's
  dead: `--fallen NAME:RACE[:CLASS][:stone],...` and `--departed
  NAME:RACE:CLASS:ENDING[:SCORE],...`, most recent first, both out of the state hash.
- `dump --lang CODE` says the logged words in that language; English by default, so snapshots
  are English.
- `gen` prints ground truth: `*` a light, `&` a locked door, `S` a secret door, `^` a trap, `⊟` a
  chest, `V` an ore vein, a special room's floor by its letter; a `voronoi` floor's room
  graph, a floor's seal gates (`seal N:`), and a local area's ports (`port SIDE KIND at OFFSET`). `--edge`
  replaces the ports of the sides it names (`SIDE:KIND@OFFSET`, a stream's width after `x`).

### Probes

`content`, `sweep`, and `loot` print stable text (ground truth, dev only) to diff between `main`
and a branch instead of writing a throwaway test: the same content and arguments print the same
bytes (`ascmearc_simulation::probe`). `content` prints the loaded content's `Debug`, for a refactor
that must change nothing. `sweep [--seeds N] [--branches ...] [--areas N] [--area-size WxH]` prints
a line per generated floor ending in a hash of its `Debug`; `sweep --time` prints a table of
generation times instead (compare on one machine, release builds; targets in `mapgen.md`).
`loot` rolls one source of `data/loot_sources.toml` `--rolls` times and counts what it finds.

## Replay files

JSON `{game_version, scenario, seed, character, name, kit, mods, campaigns, content,
steps:[{action, steps, hash}]}`:

- `character` `{race, class, talents}`, left out for the scenario's own; `name`; `kit` true when
  the run started with the character's kit.
- `mods` `[{id, version}]` (content mods only): a replay plays only on the same mods.
- `campaigns` and `content` (the run's campaign's content fingerprint), with `game_version`, name
  the build. In another build a replay is warned about and plays only up to its first diverging
  step; in the same build it plays on.
- `steps` only on a run a key stopped (the game's `--record` alone writes it).
- `hash`: the FNV-1a 64 state hash after the step (`World::state_hash`, over the save's postcard
  bytes), 16 hex digits. A step without one is refused as the file is read; verification reports
  the first diverging step.

Replays are not pinned to a version: the hashes are the check (`saves.md`).

## Dump layers

`--layers` takes a comma-separated list. The layers built from the perception snapshot show only
what the player knows; `truth`, `actors`, `progress`, `rooms`, and `ice` show ground truth and
are **dev-only**. Map layers cover the level in focus; on a chunked level that is a window around
the anchor, headed `window (X0, Y0) to (X1, Y1)`.

- Maps: `view` (what is seen and sensed), `fov` (`*` visible), `memory` (remembered terrain,
  objects, traps), `light` (`0`-`9`), `sound` (heard sounds by letter, upper case when loud; the
  letters are `dump/map.rs`'s), `blood` and `scorch` (`1`-`9`), `below` (on a floor above the
  ground, the storey digit where the ground is seen).
- The player's own: `inventory` (by position and class, with numbers and weights, burden),
  `equipment`, `stats` (bands and words, never hidden scores), `skills`, `weapon_skills`,
  `attacks`, `talents`, `spells`, `recipes`, `abilities` (with why not usable), `traps`,
  `ground` (the ground each known feature stands on), `fire` (burning cells in sight and when
  their neighbours catch), `locations`, `quests`, `messages` (the last ten, in `--lang`'s
  language), `story` (and the epilogue once ended), `companion`, `familiar`.
- Ground truth: `truth` (the map as it is, chests, graves, zones, what walks after the player from out of it), `actors` (every actor's
  numbers, gear, effects, allies, food stages), `progress` (level-up choices, takeable talents,
  quest draws, oaths, laws, piety, craving, stat marks, spell rungs, profane pools, study points),
  `rooms` (special rooms), `ice` (thickness in centimetres).

The ASCII header line holds the turn, the time, level, viewer, `hp`, `mp`, resources held, `dead`,
`ended ID` or `departure ID`, hunger, `dazzled`, allies, a pending encounter, the weather and
snow, the temperature, and the hash.

`--format json` carries the turn, time, level, viewer, messages, heard sounds and music, and,
with `--state`, the whole world state; then the player's own fields (`hp`, `mana`, `resources`,
`defence`, `protection`, `resistances`, `burden`, `alignment`, `faith`, `standing`, `guilds`,
`hunger`, `stance`, `stats`, `skills`, `weapon_skills`, `attacks`, `talents`, `spells`,
`abilities`, `inventory`, `equipment`, `character`, `due`, `quests`, `story`, `epilogue`,
`allies`, `companion`), what they know (seen actors with `health` and `effects`, `room`, `shop`,
`weather`, `known_traps`, `known_hollows`, `known_locations`, `chests`), and what is pending or
over (`parting`, `offered`, `encounter`, `departure`, `ending`, `death`, `score`). `piety` and the
encounter tables come only with `--state`. The fields are `dump/json.rs`'s.

## Action text syntax

Actions are whitespace-separated `verb:args` words; `ACTION*N` repeats one (`wait*10`; N at most
`action::MOST_REPEATS`). Verbs are `action/text.rs`'s `VERBS`; refusals take no time.

- `DIR` = N NE E SE S SW W NW; `X,Y` = a level cell; durations `30s`, `10m`, `2h`, `1d`.
- `LETTERS` = stacks by position: letters for the first 26 (`a` the first) or numbers for any
  (`0,2,30`; mixed, `ac,30`); none means everything. `LETTER` is one (`b` or `27`). Positions are
  where stacks are stored, never the letters a screen's page shows.
- `SLOT` = an id in `assets/data/slots.toml`; `PROFILE` an id in `assets/data/vision.toml`;
  `NAME` a stance (`aggressive`, `neutral`, `defensive`, `coward`, or a martial stance's id).

### Moving, doors, and the level

- `move:DIR`; `run:DIR`; `run:>` and `run:<` to the nearest known stairs; `explore`;
  `run:X,Y` to a cell by the way the player knows (`world.md`).
- `wait` is `search` (one turn); `search:N` up to N turns; `rest` waits an hour.
- `open:DIR`, `close:DIR`, `kick:DIR`, `pick:DIR` (pick a lock), `wedge:DIR`, `listen:DIR`
  (`world.md`).
- `ascend`, `descend`; `depart` ends the run on an ending's place (`campaign.md` "Endings").
- `dig:DIR` digs with the tool ready; `use_tool` uses it (a pipe, a light's next state).
- `vision:PROFILE`; `stance:NAME` (no time).

### Items

- `pickup[:LETTERS]`, `drop[:LETTERS]`. `deal:GIVE:TAKE` barters with the
  keeper beside the player: letters of the pack, then of the goods (the dump's `shop.goods`), each a
  whole stack's one or `b=5` for five; either side may be empty (`deal:b,c=5:a`).
- `equip:SLOT:LETTER`, `remove:SLOT`.
- `eat:LETTER`, `eat:floor:LETTER` (potions and crystals too).
- `read:LETTER`, `read:LETTER:X,Y` (an aimed scroll), `read:LETTER:LETTER` (on a stack); a grimoire
  is studied or deepened.
- `decipher:LETTER`, `scribe:SPELL` (`items.md`); `give:LETTER[:DIR]` (a collar on a kept beast).

### Fighting

- `fire:X,Y` (the readied missile weapon); `throw:LETTER:X,Y`.
- `intimidate:X,Y`, `mark:X,Y` (`character.md`).

### Skills and places

- `disarm:DIR`, `pray`, `drink` (at a spring), `gather:DIR` (herbs), `forage`.
- `heal[:ID[:DIR]]` (a status or disease id; an ally that way); `steal:DIR`, `tame:DIR`,
  `sing:ID` (an id in `data/rules/songs.toml`).

### Crafting

- `craft:ID[:POS,...]`: a recipe with its steps' picks by position, `-` a skipped optional step
  (`craft:dagger:a,-`, `craft:cut:k`, `craft:set:a,k`, `craft:kindle:a,k,4,17`; `items.md`).
- `temper:LETTER`, `whittle:LETTER`, `salvage:LETTER` (`items.md`); `rig:ID:DIR` (a trap,
  `world.md`).

### Abilities and spells: `use:ID`

`use:ID` uses an ability of the abilities menu by id: a talent's, racial, birth sign, class,
weapon, or profession active, or a known spell (anything else). Aimed ones take `:DIR` (upper
case: a lower-case letter is a stack) or `:X,Y`, item ones `:LETTER`: `use:rage`, `use:smite:E`,
`use:volley:12,5`, `use:identify:c`, `use:make_do_and_mend:c`, `use:resume_shape`.

### Talk and allies

- `chat:DIR`; `ask:DIR:TOPIC` (a dialogue topic, `quest-ID`, a service, or `wares`; `creatures.md`).
- `throw_voice:X,Y`; `order:follow`, `order:stay`, `order:hunt:X,Y` (`creatures.md`).
- `encounter:CHOICE` (`ambush`, `bluff`, `evade`, `fight`, `hail`, `hunt`, `pass`) and
  `parting:CHOICE` (`leave`, `betray`) answer what is pending; until then other timed actions
  are refused. So does `keep:N` (from 1), which keeps one of the results a scroll offers.

### Level-ups

- `talent:ID[:CHOICE]` takes a due talent pick; `advance:SKILL` spends a skill roll (a skill, a
  weapon skill or style, or a spell).

### Dev actions

For tests, replays, and captures. None takes game time unless said; each refuses what it cannot
do with a dev message.

- `levelup:auto` spends every due choice; `xp:N` grants experience; `piety:N` sets the score with
  the player's faith; `profess:ID` professes a faith; `weapon:SKILL:N` sets a weapon skill or
  style; `talent:` and `advance:` above do the rest.
- `skip:DURATION` (F6 records `skip:1h`); `weather:KIND` (`clear`, `overcast`, `rain`, `heavy`;
  F7).
- `spawn` (one spawn attempt), `ally:CREATURE[:N[:DURATION]]` (allies beside the player),
  `summon:CREATURE[@X,Y][:N]` (creatures placed as the level would make them; `summon:wolf+skeleton` one of a template; `summon:follower@X,Y`
  starts the Follower's chase).
- `wish:ITEM[:N]`: an item as a level file names it (`dagger:bronze`, `gem:ruby:2`,
  `unique:widowmaker`, `corpse:kobold`), unidentified.
- `meet:ENTRY[:OUTCOME]`: an encounter table's entry met now on the overworld; on the walk, its
  party sets out for the player.
- `effect:ID@X,Y[>X,Y]`: a spell effect shown, with no rules effect.
- `identify[:LETTERS]` (F8 records it), `afflict:STATUS`, `drain:N` (mana spent through
  `World::spend_mana`), `resource:ID`, `infect:DISEASE`, `gift:ID` (a profane gift, or an old
  altar's bargain) and `rescind:ID` (a profane gift).
- `reveal:ID` (a hidden location), `lure:ID` (a lure quest's creature beside the player),
  `quest_done:ID`, `quest_given:ID`, `quest_roll:ID:TARGET` (`creatures.md`).
- `travel:LEVEL` (`travel:steorratorr_tower:5`), `goto:X,Y`: move the player at once, meeting
  nothing on the way.
- `blood:X,Y` (a stain), `freeze:X,Y,R` and `thaw:X,Y,R` (ice), `web:X,Y,R` (webs),
  `zone:KIND@X,Y,R` (`fire`, `fouled`, `rime`, `slick`, `dark`, `smoke`; not on the overworld).
