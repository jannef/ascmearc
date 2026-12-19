# Campaigns

Developer notes for campaigns, the seam between worlds (#325, design `docs/design/campaign.md`
§3). The rules are in spec/02-worlds.md (campaigns, the showcase, the Ascmearc) and
spec/06-content.md (scenarios, saves). Keep this current with the code, as CLAUDE.md says.

## What is a campaign's

A campaign is a directory `assets/campaigns/<id>/` holding one world: `campaign.toml`,
`levels/` (its overworld and every hand-made level), `scenarios/`, optional `vaults/`, and the
tables `data/dungeons/`, `data/quests/`, `data/dialogue/`, `data/creatures/` (its own,
semi-unique creature types: its people and bosses), `data/uniques/` (its unique items,
`docs/dev/magic-items.md`; the wiki leaves out the test world's), and optionally
`data/world.toml`, the world as one place (`docs/dev/overworld.md` "The world's data"). Everything else under `assets/` is shared
engine data, `assets/data/` (the common creature types, the shopkeeper's dialogue in
`data/dialogue.toml`, the field references `data/quests.toml` and `data/dungeons.toml`, which
hold no entries) and `assets/vaults/`. There are two campaigns: the Ascmearc (`ascmearc`, kind
`campaign`, #332), the first world to play, so far its overworld and its start scenario
(`docs/dev/overworld.md`) and its market town Cēaptūn (#336, below); and the showcase (`kind = "test"`): the test world, with all nine
scenarios, the hub and its levels, the Wildlands, the Depths, the four quests, and the hermit,
gardener, and bard (dialogue and types). With a campaign of kind `campaign` loaded, release
builds' New run lists only its start, and the player wiki describes only it.

`campaign.toml` (`content/campaign.rs::CampaignDef`): `id` (the directory's name, else a
content error), `name` (New run's heading), `description`, `start` (the scenario a new run
starts, one of the campaign's own), `kind`, `campaign` (default) or `test`, and
`lost_and_found` (optional, `{ level, at }`: the named place `at` of hand-made level `level` where
what a quest still needs turns up once a forgotten floor drops it, `world/levels/forgotten.rs`,
#2667; the Ascmearc's is the altar step in Cēaptūn's Mynster; without one, at the player's feet),
and `weather_override` (optional, spans of the calendar that set the sky or the open air in its
runs: docs/dev/sky.md "Weather overrides"; the Ascmearc's early snow of the first winter).

## Loading (`content/campaign.rs`, `content/files.rs`, `content/mod.rs`)

- `ascmearc-assets`' `build.rs` embeds and `ContentFiles::from_dir` reads `assets/campaigns/`
  with the rest (docs/dev/content.md).
- `ContentFiles::campaign_order`: the campaign directories, those of kind `campaign` in path
  order, then the test ones. Every table and directory reads in this order. It is worked out
  when a file is put or removed, not on each read.
- `ContentFiles::table(name)`: `data/<name>.toml`, `data/<name>/**`, then each campaign's
  `data/<name>/**`. `quests`, `dialogue`, and `dungeons` are tables now (`quest::parse`,
  `dialogue::parse`, `Content::load_dungeons`); none has an order that means anything but
  quests' `requires`, which names a quest earlier in the table. `background` too: a campaign's
  chapters (`data/background/`, the Ascmearc's `road`) come after the shared ones in its runs'
  stories, never with a shared chapter's id (docs/dev/background.md). The Ascmearc's `road`
  (seven lines) is the only chapter that names the march's places (Old English names stay out
  of the shared chapters); the showcase's two-line `road` is the tests' (never in a release, and
  never in the wiki, whose tables list the Ascmearc's).
- `ContentFiles::in_dir("levels" | "scenarios" | "vaults")`: the top-level directory, then
  each campaign's.
- Each entry remembers its campaign (`campaign::of_path`): `CreatureDef::campaign`,
  `DungeonDef::campaign`, `QuestDef::campaign`, `Dialogue::campaign`, `Vault::campaign`,
  `ScenarioDef::campaign`, and for hand-made levels `Content::level_campaigns` (read through
  `Content::level_campaign`, which also answers for a branch and its levels).
  `LevelTemplate` carries none: it is also what the generators make.
- Ids are global slugs, unique across every campaign: a level, scenario, vault, dungeon,
  quest, dialogue speaker, or creature type defined twice is a `ContentError` naming both
  files (`content::duplicate_id`). Namespacing, if ever wanted, is a prefix in the slug.
- Creature types: the shared block first, then each campaign's in `campaign_order`, so a
  build without the test world (the `showcase` feature, #331) numbers a real campaign's types
  exactly as a build with it does. Corpse objects follow the creature order.

## The checks (`Content::check_campaigns`, `Content::validate`)

- A campaign's file names its own campaign's or shared levels and creature types, never
  another campaign's: stairs `to`, a scenario's `start_level`, a quest's `level`, `target`
  (reach), kill target (a creature type; a tag must be carried by a shared type or one of the
  campaign's, checked as the quest is read), giver and recipient, a level or vault legend's `creature`, a branch's
  `creatures` and `population` (and a level's `population`), a vault's `dungeons`, and a dialogue's `creature` ("`campaigns/ashland/levels/town.toml`: names level
  `hub`, a level of campaign `showcase`").
- Shared data names shared creature types only (`data/shops.toml`'s `[keeper]`, the shared
  `vaults/`). Any creature, shared or a campaign's, may carry any tag; a tag quest's text
  lists only the types a run of the quest's campaign can meet (`Content::tagged_in`).
- A campaign's `data/plurals.toml` adds words to the one plural dictionary
  (`content/plural.rs`); a word it gives another plural than the shared file is an error.
- Files outside `campaigns/` that campaigns would own (a top-level `levels/`, `scenarios/`, or
  a single `data/quests.toml`) belong to no campaign and are not checked: test fixtures insert
  them on top of the built-in content (the walk of a content directory, `content/walk.rs`,
  reads no top-level `levels/` or `scenarios/`). A scenario there plays in its start level's campaign.
- At most one level of kind `overworld` a campaign (and one outside every campaign).
- `start` is a scenario of the campaign's own.
- `lost_and_found` names a place of a level of the campaign's own.

## A run's campaign

`WorldState::campaign` (saved and hashed; refused by `World::from_state` if it is not the
scenario's) is the scenario's
campaign, `""` for a fixture outside every campaign. `World::campaign`, `World::fingerprint`.

- **Local areas** belong to the campaign's overworld: `Content::overworld_of(campaign)`,
  `Content::local_area(campaign, id)`, `Content::has_level(campaign, id)`, and
  `mapgen::generate(content, (campaign, seed), id, ..)` take it. `cargo dev-cli gen` has
  `--campaign` (default `showcase`).
- **The fingerprint** is `Content::fingerprint_for(campaign)`: the shared groups, the levels
  and branches of that campaign (and of none), and the creature types up to the last the run
  may meet (another campaign's types numbered after them are left out with their corpses, the
  objects after every other). A save of a real campaign therefore loads in a developer build
  that also holds the test world. `save::decode` reads the campaign from the saved state (or
  its scenario's) before comparing.

## New run (`crates/ascmearc/src/ui/new_run_screen.rs::rows_of`)

A release build lists the start scenario of every campaign of kind `campaign` (while there is
none, every campaign's start: the showcase's). A developer build (debug or `--dev`) lists every
scenario of every campaign under its campaign's name, campaigns in content order, the start
first and the rest by id; scenarios outside every campaign last, without a heading.

**One row skips the step** (#341, design §3.5): a release build lists one scenario, the
Ascmearc's start, so `NewRunScreen::skips` (one scenario, and races and classes to create a
character from) is true. `Screens::open_on` then opens the race step over it at once; the New
run screen stays on the stack unseen, so `ScreenStack::draft` reads its pick (the scenario and
the fresh seed) as before, and `ScreenStack::close` closes it too when the step above it closes,
so Esc on the race goes back to the main menu. `--screen race` and the later steps open over it
as usual (`open_startup_screens` skips a screen already on top); `--screen new-run` in a release
build shows the race step. A developer build lists the test world too and shows the screen.
Tests: `new_run_screen.rs` (`skips` in both builds), `screens.rs`
(`a_release_new_run_is_skipped_both_ways`), and `release_content` (one campaign).

## The Characters screen's campaign (#341, design §3.4)

The save summary (`saves/<id>.toml`, `save::Summary`) keeps `campaign`, the run's campaign's
name (`The Ascmearc`; left out when empty, `#[serde(default)]` for summaries written before).
The Characters screen names it beside the place, `In Cēaptūn (The Ascmearc).`, only when more
than one campaign is installed (a developer build, with the test world): a release build has
one. The fixture summaries under `tests/golden/saved-characters/` (the `characters-screen` text
snapshot) carry `The Showcase`, but Osric's, `The Ascmearc` (made by another version,
docs/dev/saves.md).

## The test world's rooms

The showcase is a hand-made world where `@` walks through one room per engine capability, and
the regression scene for the golden screenshots, the replays, and the snapshot tests. The hub
(`levels/hub.toml`, 80×21) and what each room shows:

| Room | Shows |
|---|---|
| Start room | movement, the message line, `?` help; gold and a small pile to pick up |
| Door corridor | opening and closing doors, doors blocking sight; a storeroom with something for every equipment slot, launchers and missiles, a pick-axe, piles of magic arms (identified and not), and a locked pantry of food whose key lies in the storeroom (open with the key, or kick it in) |
| Patrol gallery | creatures moving in and out of view, never shown in memory; a beetle and a quicker bat on parallel lanes, a slower torch-bearing kobold (peaceful by a legend override) circling them, heard behind a closed door; a dark middle a flaming arrow lights |
| Light hall | colored lights, falloff, pillar and creature shadows, steady magical light |
| Darkness chamber | vision types, a UV-only rune, darkvision fade; an amulet seen only by those who see in the dark |
| Water garden | still ponds and running rills (flow, glints, foam), a pulsing altar with a ring before it |
| Effects room | glyph particles, glow, fades, distortion |
| Stairs nook | the stairs down to level 2, the arena, the quarry, the Frost Grotto, and the trap hall, and up to the courtyard and the overworld; a sanctuary; the hermit (topics, quests) |

Beyond the hub, each other file in `levels/` is one feature's scene: the courtyard (sun, moon,
and shadows by the hour, a pond that freezes with the season, the gardener and the bard), the
arena (fighting), the quarry (digging), the Frost Grotto (ice), the trap hall (one trap of each
kind), the buffs and hexes hall, the forge, the shrine, the spring, the summoning hall, the thieves'
hall, the treasure hall, the vast level (generated by `cargo xtask gen-vast`, never hand-edited),
the clearing and the tower top (a two-storey test tower: a floor above the ground, `below =
"clearing"`, `storey = 1`, whose windows show the clearing below; docs/dev/towers.md), and the
overworld (the Wildlands), with the Depths as the generated branch. Each scenario of
`scenarios/` starts in one of them (`docs/dev/cli.md` lists them).

## The test world in release builds (#331, design §4)

Test content never appears in a release. The cargo feature `showcase` holds it, and it is off
by default (#1728): a plain build, `cargo install` included, is a release build, and dev commands
opt in.

- `ascmearc-assets`, the crate that embeds the content (#1587), has `[features] default = []`
  and `showcase = []`; `ascmearc` and `ascmearc-cli` have the same empty default and forward it
  (`showcase = ["ascmearc-assets/showcase"]`); the workspace table takes `ascmearc-assets` with
  `default-features = false`, so each member's own feature decides. `xtask` asks for it
  (`features = ["showcase"]`): the wiki, the goldens, and the benchmarks read the test world.
  `ascmearc-core` has no feature: it embeds nothing, so it is one build with the test world or
  without, and its own tests read all of `assets/` from disk.
- The tests of `ascmearc` and `ascmearc-cli` (the screen snapshots, the CLI's) read the test
  world: both take `ascmearc-assets` again as a dev-dependency with `features = ["showcase"]`.
  A dev-dependency's features reach only a build that compiles the tests (`cargo test`, `clippy
  --all-targets`), so plain `cargo test --workspace` has the test world and `cargo build -p
  ascmearc` has none.
- `ascmearc-assets`' `build.rs` leaves out every file under `campaigns/showcase/` without the
  feature (`CARGO_FEATURE_SHOWCASE`), so such a build embeds no file of the test world, and
  `ascmearc_assets::from_dir` leaves it out too (`--content-dir assets` on a release build).
- By hand, `--features showcase` turns it on; `.cargo/config.toml` has the two aliases,
  `cargo dev` (the game) and `cargo dev-cli` (the CLI), each `cargo run` with the feature. The
  xtask commands that run the game (`smoke`, `golden`, `bench-frames`) pass it themselves;
  `cargo xtask web` does not. The `Release` workflow and `cargo xtask web` build the plain
  default.
- Without a scenario named (`--new`, a bare `--capture`), the game starts
  `Content::default_scenario`: the showcase where it is built in, else the first campaign's
  start. `ascmearc-cli` keeps its default `showcase` and, in a build without the feature, refuses
  it as an unknown scenario (name a scenario, or use `cargo dev-cli`).
- **Guards**: the test `release_content` (an integration test of ascmearc-assets,
  `tests/release_content.rs`, empty when built with the feature: one small harness, #1593)
  checks that `ascmearc_assets::content()` loads and holds no campaign of kind `test` and nothing of one
  (scenario, level, dungeon, quest, dialogue, creature type, vault), so New run lists nothing of
  the test world, also with `--dev`, and that there is one campaign. CI's `release-config` job
  builds the release configuration (the plain `cargo build -p ascmearc-app -p ascmearc-cli`; the
  `wasm32 check` job checks the same for the web), runs
  `cargo test -p ascmearc-assets --test release_content`,
  and expects `ascmearc-cli dump --scenario showcase` to fail with "unknown scenario". The
  `Release` workflow does the last on each platform's binary and checks the game binary holds
  no `campaigns/showcase/campaign.toml` (the key of the embedded file), and `cargo xtask web`
  checks `ascmearc_bg.wasm` the same way.
- A release build holds one campaign, the Ascmearc (#332): New run goes straight to the race
  ("New run" above). Without any campaign it would say "No scenarios are installed." 

## Cēaptūn, the Ascmearc's market town (#336, design §6)

`campaigns/ascmearc/levels/ceaptun.toml` (90×32, `kind = "outdoor"`, `item_level = 1`, no
danger), entered from the overworld's `T` (`to = "ceaptun"`), arriving on the square (its `@`), and,
with no stairs: on the walk it is its square of the surface (`data/world.toml`), walked out of
into the land, and `<` goes up to that cell when no enemy is about (docs/dev/overworld.md, "The
map and the walk"). The map was drawn by a throwaway script and is edited by hand now. Its
`[[shop]]`s (general store, weaponsmith, armourer, provisioner; keepers named in Old English)
lay out `[[pile]]`s of goods each kind buys; the Forge also has an `anvil` (legend `A`, at (35, 5) beside the smith's brazier), the `forge` effect's feature, so Temper is offered beside it and walking into it asks (#975, #1023; free, not the shop's service); the Mynster is a `sanctuary` `[[room]]`. The people
are campaign creature types (`data/creatures/{villager,sister,innkeeper,reeve,mine_factor,guildmaster}.toml`)
and their words are `data/dialogue/ceaptun.toml`: the `villager` type's one-liners and mutters,
and the npcs `hild` (Sister Hild: two topics, the `cure` 60 and `mend` 40 services), `godgifu`
(six rumour topics, each with a `route` from the town, the sixth to Heretogaburg, `docs/dev/npcs.md` "Rumoured ways"; never a reveal), `leofric`, `wulfrun`, and `wat` (Wat One-Eye, the
guildmaster, in the Gildhalle of the south-east corner, `[77, 22, 85, 28]`, its door north on the
lane and the bounty board, a named place on the wall beside it: `docs/dev/guild.md`), each with a proper `name`
(`Dialogue::name`: `World::called`, `Content::speaker_name`/`speaker_called`, look mode and the
dialogue screen through `SeenActor::dialogue`). Their quests are below ("Cēaptūn's quests"); each one
done makes their services 5% cheaper (`data/towns/ceaptun.toml`, docs/dev/npcs.md "Goodwill"). The square's 21
pedestals are the head of the burial chain `ceaptun`, the winners' statues (docs/dev/graves.md,
#3224): every other cell of its rows 11 and 20 either side of the north-south road (columns 45
and 46, #3300), clear of the patrols, the head one (the legend's `Q`, `first = true`) at (44, 11)
beside the north road where it comes onto the square. Below them, the reeve's five cellars
(`ceaptun_cellar_01` to `_05`, #3225), 30 pedestals each, reached by the way down at (63, 27) in
Leofric's house (the legend's `v`, plank floor until the winners outnumber the square's
pedestals, then a roofed `cellar_stairs`); each cellar's own way down opens the same way, and
the fifth has none. The dev
scenario `ceaptun` starts on the square (seed 2, a warrior, 60 gold). Tests:
`world/campaigns/ceaptun_tests.rs` (the way in and out, the shops' goods, everyone at peace, names, the
sanctuary and the services, Godgifu's topics, the view snapshot `ceaptun_start`, a replay),
`world/campaigns/ceaptun_statues_tests.rs` (the winners' statues, docs/dev/graves.md "Tests"),
`ui/look.rs` (Sister Hild's look line), the `dialogue-services` and `dialogue-guild` text
snapshots.

## Cēaptūn's quests (#340; the design's §6.2)

`campaigns/ascmearc/data/quests/{hild,leofric,wulfrun}.toml`, one file a giver, three chains
(three quests each), each quest offered once the one before it is done (so a
giver shows one quest topic at a time): Reeve Leofric's Cealdhlāw chain (`barrow_rats`: kill 5 rats anywhere in Cealdhlāw, 5 skeletal rats for a Beast-friend, a `fallback` variant;
`barrow_heart`: reach `cealdhlaw:4`; `wight`: kill the barrow wight), Sister Hild's Fennmynster
chain (`grave_goods`: bring the `silver_chalice`; `fen_minster`: reach `fennmynster:3`, which
reveals `fennmynster` as it is given; `water_keeps`: bring the `minster_reliquary`), and
Factor Wulfrun's Fyrdelf chain (`lost_shaft`: reach `fyrdelf:2`, which `requires` `barrow_heart`
(Fyrdelf starts at danger 5, so nobody is sent there before danger 4) and has `min_level = 5`
(asked sooner, Wulfrun says her `early` line and gives nothing) and reveals `fyrdelf` as it is given;
`fire_deep`: kill the fire drake, a named monster: its death counts however it came; then
#1435's two deliveries, `gnome_letter`, the shared `sealed_letter` to Headman Peran of Gimmwīc
(`to = "peran"`, paid there with a cut sapphire), and `gnome_reply`, given by Peran once that is
done, the moot's answer carried back to Wulfrun; both in `wulfrun.toml`, since `requires` names
only quests loaded before; the letter reveals nothing: Dēopgang is not hidden and no quest
gates it; the answer reveals `skeul_hir` as given (#1760): the Skeul Hir,
the gnomes' old long stair from Gimmwīc's arrival cave up through a floor of its own
(`skeul_hir:1`, #1840) to Lytelscræf 2, a shortcut home whose two ends stay floor till then,
`docs/dev/overworld.md` "A hidden way with two ends"). Each reach and bring quest has a `where` for the log. The
quest objects are shared objects (`data/objects/{silver_chalice,minster_reliquary}.toml`,
worth 0: never traded). The chalice lies on the barrow chamber's plinth, which Cealdhlāw names
for its second floor (`[[dungeon.levels]] vaults`: certain, once, and never drawn at random); the
reliquary on the sunken crypt's altar, Fennmynster 8; the drake in its hoard, Fyrdelf 12. The
three branches' first levels say their `arrival` lines (`DungeonDef::arrival`, read through
`data_line::arrival` in `travel` with the hand-made levels'). Tests: `world/campaigns/ceaptun_quest_tests.rs`
(one quest a giver at a time, the lost shaft's prerequisite, its level-5 refusal, and its reveal and log, the fen minster's reveal, kills on any Cealdhlāw level, the arrival lines, a
replay), `mapgen/cealdhlaw_tests.rs` (the chamber and its chalice on floor 2 for certain),
`mapgen/fennmynster_tests.rs` (the reliquary on the crypt's altar).

## Holtwīc, the village at the north road's end (#1140)

`campaigns/ascmearc/levels/holtwic.toml` (72×26, `kind = "outdoor"`, `item_level = 1`, no
danger, no shop), entered from the overworld's `V` (18, 17), the cell north of the north road's
last road cell (18, 18), arriving on the lane from the south (its `@`, (30, 24)), and, with no
stairs, its square of the walk like Cēaptūn. Cottages round a green with a well,
hedged fields, the wood (trees, pines, forest floor) on the east; a named place, the hoar-stone
(54, 4). The people are campaign creature types `cottar` (five, on `route`s) and `wise_woman`
(`data/creatures/{cottar,wise_woman}.toml`); their words are `data/dialogue/holtwic.toml`: the
`cottar` type's one-liners and mutters, and the npc `wynflaed` (Gammer Wynflæd, at (54, 13) in
her cottage at the wood's edge: topics `holtwic`, `wood`, `fair_folk`; no service, no quest, no
`route`, no reveal). The dev scenario `holtwic` starts on the lane (seed 3, a warrior).

**Ælfhām** (`aelfham`, `data/dungeons/aelfham.toml`, `docs/dev/mapgen.md`): the Unseelie court's
hall, three cave floors at danger 4 to 6, fey only, its way in the hidden `E` at (25, 13) (forest →
`barrow`, `to = "aelfham:1"`), seven cells from the village. Its third floor stamps the pinned
vault `moss_bower` (`campaigns/ascmearc/vaults/moss_bower.toml`), whose named place **"the moss
bed"** (the vault's `M`, `LevelTemplate::places` of `aelfham:3` once generated) is where the
missing villager stands: a vault cannot place a unique npc (`Vault::new`), so the quest (#1141)
places them there. Nothing reveals the mound yet but the dev `reveal:aelfham`. Its dev scenario
is `aelfham`.

For the quest (#1141): giver npc `wynflaed` (level `holtwic`, (54, 13)), hidden location id
`aelfham` (a quest's `reveals`), the bottom level `aelfham:3`, the place name `the moss bed`.
Tests: `world/campaigns/holtwic_tests.rs` (the way in from Cēaptūn by road and out by the edge, everyone at
peace, the wise-woman's name and topics with no reveal, the hidden mound until `reveal:aelfham`
and the way down, the three floors and the moss bed on the third, the view snapshot
`holtwic_start`, a replay).

**Drȳtorr** (#1784; `docs/dev/towers.md` "Drȳtorr", where the whole tower is): Master Ordgar's
wizard's tower, its way in the hidden `I` at (19, 11) (forest → `tower`, `to = "drytorr"`), at
the wood's western edge north-west of the mound. Wynflæd's escort's `done` ends with a word about
him, and her second quest, `rowan_for_the_wizard` (a delivery of the `rowan_sprig` to npc
`ordgar`, `requires` the escort, 150 experience), reveals it as given; Ordgar then gives
`the_wizards_quarrel` (`data/quests/wynflaed_ordgar.toml`; `docs/dev/towers.md` "The
quarrel"). Tests:
`world/campaigns/drytorr_tests.rs`. Its dev scenario is `drytorr`.

**Wedertorr** (#1786; `docs/dev/towers.md` "Wedertorr", where the whole tower is): Mistress
Ælfswīð's wizard's tower, its way in the hidden `W` at (42, 23) (hills → `tower`, `to =
"wedertorr"`) on Hlāwdūn, east of Cealdhlāw and north of Bānfeld. Ordgar's quarrel reveals it as
given. Tests: `world/campaigns/wedertorr_tests.rs`. Its dev scenario is `wedertorr`.

**Steorratorr** (#1787; `docs/dev/towers.md` "Steorratorr", where the whole tower is): Master
Sigeric's wizard's tower, its way in the hidden `S` at (103, 40) (plains → `tower`, `to =
"steorratorr"`) in Ēastmearc by the shore of Grægsæ. Ordgar's quarrel reveals it as given, with
Wedertorr. Tests: `world/campaigns/steorratorr_tests.rs`. Its dev scenario is `steorratorr`.

## Līctūn, Cēaptūn's churchyard (#1258)

`campaigns/ascmearc/levels/lictun.toml` (52×27, `kind = "outdoor"`, `item_level = 1`, no
danger, no shop), entered from the overworld's `g` (19, 32), beside the south road four cells
out of Cēaptūn (overworld terrain `graveyard`, `†`), arriving on the road outside the gate (its
`@`, (2, 13)), its square of the walk like Cēaptūn. A `drystone_wall` (shared: stone, seen
past, not walked through) with a `gate_open` lych-gate on the road; forty `grave_plot`s in four
rows of ten and ten fixed `gravestone`s by the chapel (each its own legend entry with its
`epitaph`: Cēaptūn's own dead, world-building material); yews (`tree`) in the corners; a little
stone chapel in the middle (a door between two sconces, stools for pews, the altar between two
lamps, a back door onto a flagged path whose end, `v`, is the way down to the crypts), and east of it, against the yard wall, the **mausoleum** (#2759,
`first-victory.md` §5.6): a stone house roofed by its `flagged_floor` (`data/terrain/515-flagged_floor.toml`,
stone flags under a roof), its `door_open` the named place "the mausoleum" with its `note`, a
`wall_sconce` in each corner of its side walls, and nineteen `empty_plinth`s in five rows (4, 4, 3,
4, 4) where those who left by `the_road_home` stand as statues under six mocking
`departed_epitaphs` (en and fi). The
burial ground and its crypts (`lictun_crypt_01` and `lictun_crypt_02`, named "Līctūn crypt 1" and "Līctūn crypt 2"; on to
`lictun_crypt_20`) are
`docs/dev/graves.md`'s. The keeper is the campaign creature type `sexton`
(`data/creatures/sexton.toml`), npc `dudda`, **Old Dudda**, on a `route` round the chapel
(`E32 S10 W32 N10`, clear of every plot, past the mausoleum's door); his words are `data/dialogue/lictun.toml`: greetings,
nine one-liners and five mutters ("grumbles") in the commoner register, no topic, no service, no
quest. No dev scenario: tests and captures walk from the Ascmearc's start (`move:E*6 move:S*4
move:E descend`). Tests: `world/campaigns/lictun_tests.rs` and `lictun_mausoleum_tests.rs` (`docs/dev/graves.md` "Tests"), `ui/look.rs`
(`a_gravestone_reads_its_inscription`).

## The steadings, the Ascmearc's lone farms (#2706)

Four of the design's reserved "farms and hamlets" (`campaign.md` §5.5) are steadings
(`docs/dev/overworld.md`, `mapgen/local/steading.rs`): Hwætestede (12, 19), Æppelstede (30, 36),
Berewīc (52, 29), and Ēastede (46, 44), legend `H`, `A`, `B`, `J` (terrain `steading`, `⌂`).
Each leads into its own square, generated with a farm: a house, one or two outbuildings, a yard,
a garden, an orchard, and fields. **Their people** (#3391) are each legend entry's `folk`
(`content/folk.rs`: a creature type, an optional `npc`, and the part of the farm, `at` =
`house`, `outbuilding`, `yard`, `garden`, `orchard`), placed when the square is made
(`steading::settle`, `docs/dev/overworld.md`): Hwætestede's Ēadwine, Ēadgyth, Cola, and a
`hound`; Æppelstede's Ēadburh, Lēofa, and two `chicken`s; Berewīc's Goda, Brand, and two
`sheep`; Ēastede's Wulfhere, Æbbe, and a `hound`. The people are `cottar`s with npc dialogues
(`data/dialogue/steadings.toml`, the march's commoners' register; Finnish in
`lang/fi/dialogue/steadings.toml`): one-liners, mutters, and topics on the farm and the country
round it, never naming a hidden place. Tests: `mapgen/local/steading_tests.rs` (at home, alike
every time, the load checks), `world/campaigns/steading_folk_tests.rs` (at peace, still at the
farm after a day, the farmer's words). Their names follow the naming rule (§5.8:
wheat, apple, barley, and river steadings put into Old English); Finnish keeps them as names
(`lexicon/place.toml`, `level.ascmearc.legend.<char>`).

## Endings (`content/ending.rs`, `world/levels/depart.rs`; design `first-victory.md` §5, §6)

A run ends by death or by an **ending**: a row of a campaign's `data/endings/` (one file a
place; the field reference is `assets/data/endings.toml`, which holds no entry), read through
`ContentFiles::table("endings")` into `Content::endings` (`EndingDef`; `Content::ending(id)`).
A row has an `id`, a `rank`, an `outcome` (`victory`, `loss`), its place (`level`, a hand-made
level of the campaign, and `at`, a legend's `name` there, resolved to `EndingDef::pos`), its
words (`title`, `ask`, `record`, optional `coda`, and `motives`, the `ask` by the run's motive,
`docs/dev/quests.md` "The errand"; each a line of data `ending:<id>.<field>`,
English as written, a translation's in `assets/lang/<code>/data/ending.toml`; the place's name
is `EndingDef::place`, its `place:` word), and its conditions: `carries` (a `unique:ID`
in the pack or worn), `slain` and `lives` (unique creature types in `Quests::slain`, or not).
**The load checks**: the level is the campaign's and holds exactly one place of that name;
`carries` names a unique item; `slain`/`lives` name unique creatures; ids are unique and
id-shaped; every text is there; a row is a campaign's; at every place the lowest-ranked rows have
no condition, so leaving there always ends the run. No Rust names an ending. A file of the
table may also hold the campaign's one `[errand]` (`content/errand.rs`, read by `ending::parse`
into `Content::errands`): the quest log's first entry (`docs/dev/quests.md` "The errand").

- `World::ending_here()`: the rows of the run's campaign at the player's cell whose conditions
  hold, the highest `rank` first. `PerceptionView::departure` is its first while the run goes
  on: the row the client offers (the client names no ending).
- `Action::Depart` (`depart`; blocked as stairs are, `ActionKind::Stairs`): where
  `ending_here()` is empty, refused with no time ("You see no way up here."), as it is while
  the player is too loaded to move (`can_move`, as stairs); otherwise sets
  `WorldState::ending` (`world::Ending { turn, time, place, id, told }`, shaped like `Death`;
  `told` is the epilogue, `docs/dev/background.md` "The epilogue") and the run is over there, no
  time passing and no creature acting.
- `World::run_over()` (death or ending) is the one test of "is the run still going": `apply`'s
  refusal, the dumps, and the client's seams (`save.rs::save_run` and `park`,
  `ui/parting.rs`, `ui/encounter.rs`, `screens::on_run_start` and `on_level_up`). What means the
  death itself (the death screen, the graveyard's `[[fallen]]`, `on_death`) reads `death()`;
  the client's side of an ending (the dialog `<` asks, `screens::on_ending`, the end screen, the
  `[[departed]]` record) is `docs/dev/screens.md` "Leaving by an ending".
- **The Ascmearc's place is Beorggeat** (`campaigns/ascmearc/data/endings/beorggeat.toml`, `P`
  on the overworld; #2715): `the_road_home` (rank 0, loss, always met), `the_ring_in_exile`
  (rank 1, victory: carries `unique:ducal_ring`, `lives = ["last_duke"]`), `over_beorggeat`
  (rank 2, victory: the ring, `slain = ["last_duke"]`); the exile ranks below the duke slain (the
  owner). Its errand (`data/endings/errand.toml`) is after the same ring. The ring is a quest
  unique (`quest = true`, `docs/dev/magic-items.md` "Unique items"); the last duke
  (`data/creatures/last_duke.toml`: unique, faction `undead`, `immune = ["poison",
  "stiffening"]`, `budge = "never"`, the ring carried) is placed only by `vaults/dukes_hall.toml`,
  pinned on the eighth floor of **Heretogaburg** (`data/dungeons/heretogaburg.toml`: eight
  `castle` floors of 120×48 that climb from the gate, danger `{ base = 26, per_depth = 2 }`, the
  eighth the roof under the open sky in heavy rain, the hall in the castle's plot, #2695; `docs/dev/mapgen.md` "The castle"), whose way in is `K` at (113, 56) on an island in Grægsæ, reached by a road causeway
  from (99, 51), open from the start. Tests: `world/campaigns/ascmearc_tests.rs` (the rows by
  their conditions, the castle's way in and the duke's floor), `world/campaigns/ducal_ring_tests.rs`.
- The showcase's place is the quarry's cart road (`campaigns/showcase/data/endings/quarry.toml`,
  `O` in `levels/quarry.toml`): a loss, and a victory carrying Stonebiter. Tests:
  `content/ending_tests.rs` (the load checks), `world/levels/depart_tests.rs`.

## The wiki (`xtask/src/wiki/order.rs::campaigns`)

The wiki describes the campaigns of kind `campaign` (while there is none, every campaign): the
scenarios table is by campaign, the creatures table lists the shared types and then each
campaign's own under its name, and every creature and dialogue table leaves out the types of
campaigns it does not describe (`order::described`).

## Tests

`content/campaign.rs` (a fixture second campaign, the Ashland, beside the showcase: the
numbering, a run of each, the fingerprint and a save across a build without the test world, the
cross-campaign refusals, the id clashes, one overworld a campaign), `new_run_screen.rs` (the
order in release and developer builds), the `new-run-screen` text snapshot, and
`crates/ascmearc-assets/tests/release_content.rs` (compiled only in the release configuration).

Vaults (#337): `Vault::stamps_on(def, depth)` keeps a campaign's vaults to its own branches, and
to the branches or branch levels its file's `dungeons` names (`vault::VaultFields`, checked by
`Vault::check_dungeons` once the branches are loaded: they must exist and be the vault's own
campaign's; a level file giving `dungeons` is refused). `generate_for` puts the level's list on
the `Canvas` (`Canvas::vaults`), which `vault::shuffled` shuffles, so a branch that no campaign
vault names draws exactly what it did. Tests: `mapgen/cealdhlaw_tests.rs`.

A branch level's `vaults` (#339, docs/dev/mapgen.md) keeps the vaults it names to itself
(`Vault::pinned`, left out of `vault::shuffled`): those may be shared or of the branch's campaign,
never another's (Fyrdelf's cabin and hoard, Fennmynster's sunken crypt, #338; the four lairs'
still-room, robbers' hoard, unhallowed chapel, and captain's hall, #426, `docs/dev/guild.md`).

Hellegeat (`hellegeat`, #1296, `docs/dev/mapgen.md` "The Pits") is the one shared branch:
`data/dungeons/hellegeat.toml`, outside every campaign (`DungeonDef::campaign` `None`), its
population shared fiends, so the cross-campaign checks have nothing to refuse and every
campaign's runs may open its Pits. No campaign's level or quest may name it or its floors. Its
population is in no other area's lists (`Content::fill_generic`), so a campaign's
`stray_pool = "populations"` branches do not gain its fiends.

Grundlēas (`grundleas`, #1010, `docs/dev/mapgen.md`, `world/levels/endless.rs`) is the Ascmearc's
endless branch: an ordinary location (`9` at (52, 52) on the overworld, no `hidden`), 40 cells from
Beorggeat, so no reveal is needed and no one starts beside it. No quest names it: a reach quest
naming an endless branch's level is refused at load, and `Pick::Creatures` lists leave it out. Its
dev scenario is `grundleas`.

Ūtgang (`utgang`, #1117, `docs/dev/mapgen.md` "Ways up", `docs/dev/overworld.md`) is the
Ascmearc's way up: three rooms floors, `below = "fyrdelf:12"`, so its bottom's `>` leads to
Fyrdelf's bottom (which gains a `<` near the drake's hoard) and its top's `<` climbs out to its
hidden way in (`0` at (103, 17)), revealed when the player first climbs out. No quest reveals or
names it; it opens to rolled quests once revealed (`World::branch_open`). Its dev scenario is
`utgang`.

Dēopgang (`deopgang`, #1434, `docs/dev/mapgen.md` "A bottom", `docs/dev/creatures/deep-gnomes.md`)
is the Ascmearc's deepest tier: eleven floors from danger 14 to 24 (four rooms floors of the
gnomes' cut galleries with deep-gnome traders' shops, then seven of caves), ores silver and gold
only (so a miner's finds that are not stone are more often gems), more chests than the shared
odds, and `bottom = "gimmwic"`: its eleventh floor's `>` leads down to Gimmwīc, the deep gnomes'
town, a hand-made level with no danger. Its way in is an ordinary location (`D` at (18, 57), the
south-west corner against Grægweall, no `hidden`): the owner chose no quest gate. The town has
Headman Peran (`peran`, its leader, for the letter quest of #1435), the Glimmering (a sanctuary;
Mother Senara: cure and mend), Kerensa's Stones (`gem_dealer`; identify), Jory's Outfitters
(`outfitter`), and the cutting floor (three anvils; Old Tregear teaches Jewelcraft). Its dev
scenarios are `deopgang` (its first floor) and `gimmwic` (the town). In the garden at the town's
east edge Ysella the Binder (`ysella`, #1446) gives the lure quest `crystal_guardian`
(`docs/dev/quests.md` "Lure quests"): it reveals the town's hidden `meyn_bew`, the crystal portal
beside her, into Meyn Bew (`meynbew`, `docs/dev/mapgen.md` "Meyn Bew"), four rooms floors of
danger 22 to 25 whose fourth holds the crystal hollow and the crystal guardian. Brought home and
bound, the guardian keeps a corner of Kerensa's Stones, and Jewelcraft's Cut and Set checks in
the town get +2.

The dev scenario `drake` (#1099, `docs/dev/creatures.md` "Dragons") starts on `drakes_lair`, a
hand-made Ascmearc level with no stairs: the fire drake in a lava hall like its hoard's, for
replays and captures of a dragon's fight.

Not yet (the design's later items): `dev = true` scenarios (not needed while a release build lists
only the campaigns' starts: the dev scenarios `ceaptun`, `fyrdelf`, ... are never listed there).
