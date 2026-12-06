# Piety

What the player's god thinks of them (#2181, slice P1 of `docs/design/piety.md` §11.1, re-banded
by slice T1 of `docs/design/prayer-streamlined.md`, #2204): a hidden score per faith, moved by
deeds, by the price of an answered prayer, by worship, and by offerings (no time passing, no drift back: the
owner, 2026-11-29), read by prayer as a standing. The rules it implements are in spec/12-character.md ("Piety"); the player's
explanation is `wiki/src/piety.md`. Heresy is T4.

## Modules

| Module | What it holds |
|---|---|
| `piety.rs` | `Piety` (−`LIMIT` to `LIMIT`, `LIMIT = 100_000`; `new` clamps, `moved` adds whole and clamps to the type: linear, no diminishing; serde through `i32` with `try_from`, so a save with a score off the scale does not load) and `Deed`, the one closed vocabulary of deeds (alignment's `[shift]` and piety's tables both read it; `world/character/alignment.rs` re-exports it). A deed's `id` is its key in the tables (`kill_peaceful`, `consecrate`, ...); `Deed::quest(amount)` and `Deed::prayed(side)` pick the quest's by sign and a heretic prayer's by the altar's side (alignment's alone: no piety table names `prayed_holy` or `prayed_dark`) |
| `content/piety.rs` | `PietyRules` (`Content::piety()`, optional) from `data/piety.toml`: `least` and `most` (the play range, −200 to 5000, #2812, and `moved(from, amount)`, every move stopped at its ends though the type holds more), `heresy` (300: what a heretic prayer tears from the player's god, `docs/dev/faith.md` "Heresy"), the seven `PietyBand`s (one per `Standing`, best first: `standing(value)`, `band(standing)`), the base tables `good` and `evil` (`DeedTable { deeds, kills: KillTable { tags, while_status }, offerings: Vec<OfferingRow>, offences: Vec<OffenceRow> }`), and each faith's merged `FaithTable` (`table(faith)`: the side's base, the faith's own keys over it, its `offerings: Offerings` and `offences: Offences` the same, `content/offering.rs`; `None` for a faith with no side and no table); `sacrifice` (`SacrificeRules { gold, ease, great, corpse, living, coins }`, `worth(content, stack)`, `living_worth(content, creature)`, `piety(worth, most)`, `eased(piety)`; optional) |
| `content/offering.rs` | The offering and offence rows (`OfferingRow`, `OffenceRow`: one of `class`, `object`, `corpse`, `living`, a tag or `ANY`), merged by key into `Rows<V> { classes, objects, corpses, living }` (`Offerings` of percents, `Offences` of `Offence { strain, least }`), `for_stack(content, stack)` and `for_living(content, creature)` (a tag-keyed row: the greatest of the creature's tags and `"any"`), the loader's `check` (the living only on the wicked side) |
| `content/faith.rs` | `FaithDef::piety` (`FaithPiety`: a faith file's `[faith.piety]`, its `deeds`, `kills`, and `words`, `PietyWords`) and `FaithDef::side` (the faith file's `side`, `docs/dev/faith.md`): whose base table it reads |
| `world/faith/piety.rs` | The rules: `World::please(deed)`, `please_kill(creature, deed)`, `piety_score(faith)`, `greet_dawn()` (the `dawn_sky` deed only), `piety_rows()` (dev); the free `standing_of` (the band of a score, what `World::standing` and `PerceptionView::own_standing` both read) and `pray_clause` |
| `world/faith/standing.rs` | `World::standing(faith)`: `standing_of` over `Progress::piety`. Prayer answers at `heard` or better (`Standing::answers`, `docs/dev/prayer.md` "Who answers") and pays its price through `World::pay_piety` |
| `world/faith/worship.rs` | Worship (`docs/dev/prayer.md` "Worship"): `[worship]`'s `piety` added through `please_god` with `cap` as its cap, `daily` times between dawns |
| `world/faith/sacrifice.rs` | Sacrifice (`docs/dev/prayer.md` "Sacrifice"): the wanted things on the altar consumed, their worth's piety added through `please_god` |
| `world/character/experience.rs` | `Progress::piety: BTreeMap<FaithId, Piety>`, saved and hashed, left out while empty; `Progress::worship`, the day's worship |

## The rules

- **The score**: one entry per god with an opinion. A god without an entry is at 0, where
  every score starts: no class starts with a vow (#2810 removed the class `piety`, the priest's
  20 and the paladin's 40; a head start is #2811's to decide), and every run begins faithless,
  so no entry is written until a god notices something or a faith is taken up.
- **Deeds** (`please`): the player's own faith's table gives the deed's worth (its own key, else
  its side's base, else 0); a worth other than 0 moves the score by `PietyRules::moved`: whole, but never carried past
  `least` or `most` (a score already beyond them, which nothing writes yet, moves only back toward it). Only the
  player's own faith notices a deed in this slice.
- **Every move goes through `please_god(faith, worth, cap)`**: a gain (above 0) grows by the
  player's talents' percent (`FaithMods::piety_gain`: Anointed, the paladin's, 25), rounded down,
  so a gain under 4 grows by nothing; then, for worship only, it stops at the `cap` (worship's).
  A loss (the prayer's price, a bad deed, heresy) stays whole. Deeds, kills, worship, and
  offerings all grow; Ordained's cheaper prayer is `docs/dev/prayer.md`'s.
- **Kills** (`please_kill`, from `judge_kill`, only the player's kills): the kind's deed
  (`kill_hostile`, `kill_beast`, `kill_peaceful`), plus each tag of the victim's type the table
  lists, plus, for a hostile kill, each status in `kills.while` the player is under (the Howl's
  `raging`), summed and moved once.
- **The band notes**: a move that crosses into another band of the player's own faith pushes
  one note (`World::notes`, said after the deed's own lines): the faith's own word for the band
  reached (`faith:<id>.piety.<standing>`), else the band's `rise` or `fall`
  (`piety:band.<id>.rise`). A move within a band says nothing.
- **The gifts** (`world/faith/gifts.rs`, `docs/dev/faith.md` "Gifts"): a move that rises into
  another band of the player's own faith, and the dev action `piety:N`, give the faith's gifts of
  the band reached and the bands below that the player does not hold, each a note after the band's
  own line. A fall takes nothing back.
- **The dawn** moves no score: there is no waning, no mending, and no scorn (removed by the
  owner, 2026-11-29). `greet_dawn`, the last thing `daily_stat_check` does (06:00), is only the
  `dawn_sky` deed on a level under the open sky (`LevelKind::is_sky_exposed`). Alignment never
  reaches piety except through the deeds both read. No draw, no wall clock.
- **Worship** (`world/faith/worship.rs`): a prayer at a living altar of the player's own faith with
  nothing to mend, or to
  a god that does not hear them, adds `[worship] piety` (10) to the score with their god, never
  past `cap` (100), the first `daily` (1) time between dawns (06:00); from any depth below, so it
  is the road back from silence. Free of price, strain, and wrath; at the cap or done for the
  day, a line says so (`docs/dev/prayer.md` "Worship").
- **Offerings** (`world/faith/sacrifice.rs`): a prayer at a living altar of the player's own faith
  while something their god takes lies on it, before
  the prayer and the worship and at any standing: the things wanted (the faith's merged
  `offerings`; never a unique or a quest's object), and for a dark god the ally or helpless
  creature standing there, are consumed and buy a point per `[sacrifice] gold` (10) gold of
  worth (each thing's `Stack::value`, a copper coin at 10 to a gold, a corpse `corpse` (10) gold
  a level of its creature, a living one `living` (30), times its row's percent), rounded down,
  never past `most`; the strain eases by `ease` (100) percent of it. The rest stays on the
  altar. A creature taken is the player's kill, its deeds counted as any. Anything offensive
  (`offences`) spoils it: nothing bought, the gravest offence's `strain` added, and divine
  wrath once (`docs/dev/prayer.md` "Sacrifice").
- **Heresy** (`world/faith/heresy.rs`): a prayer at a living altar of the other side takes
  `heresy` off the score with the player's god through `pay_piety`, never below 0 (a score at 0
  or below is untouched). At 0 or below, a named altar's church that may have them becomes
  their faith; its entry is written as it stands (0 for a god never served; `World::convert`, as when the faithless take up a faith),
  and the old god's stays where it ended. Deeds follow the faith on the actor, so the new god's
  table judges the next one.
- **The standing** (`standing_of`): the band of the score (an entry, else 0); `heard` without
  `data/piety.toml` or for a faith with no table (the Frogs Beyond). The Big Ones' empty
  `[faith.piety]` gives them a table with no deeds: a score only prayer moves.
- **The craving** is never written: piety reads `eat_sapient` and `craving_threshold` as deeds
  and touches no `Progress::laws`, craving row, talent, or profane gift.

## Hooks, one line each

A deed is a `Deed` variant, an optional `[shift]` field (`docs/dev/alignment.md`), the base
table or `[faith.piety.deeds]` keys that count it, and one call where it happens. Besides
alignment's hooks (`docs/dev/alignment.md` "Hooks", which now also reach piety through
`player_did` and `judge_kill`):

| Deed | Hook |
|---|---|
| `quest_good`, `quest_evil` | `quest.rs::complete` → `World::quest_done(alignment)` (by sign; 0 is neither) |
| `prayed_holy`, `prayed_dark` | `world/faith/heresy.rs::heresy`: every heretic prayer (`Deed::prayed(side)`, by the altar's side); alignment's `prayed_good`/`prayed_evil` alone, no piety table names them |
| `desecrate` | `world/classes/defile_ground.rs::defile_ground` and `world/classes/rite.rs::make_old`: every use of Defile, cursing ground or making an altar old (`docs/dev/faith.md` "The rite"). The wicked base 8, the goodly base −5, as `consecrate` mirrored; alignment's `[shift] desecrate` −50 |
| `eat_sapient` | `laws.rs::ate_flesh`, a corpse the Second Law counts |
| `summon_fiend` | `laws.rs::player_summoned`, a creature the First Law counts |
| `ate_meal` | `eat.rs::finish`, food that is not a corpse |
| `crafted`, `gem_cut`, `gem_set`, `rigged` | `work.rs::work`, `Job::deed` of a recipe's making (`craft_make.rs`), Cut (`cut.rs`), Set (`set.rs`), a rig (`rig.rs`): work done to its end, whatever came of it |
| `mined` | `mine.rs::lay_mined`, anything broken out of a wall |
| `oath_kill` | `oath.rs::oath_kill`, an oath kill counted |
| `twist_passed` | `dark_face.rs::twist_landed`, each twist that lands on a creature |
| `dawn_sky` | `greet_dawn` |

## Data

`assets/data/piety.toml` (the numbers the wiki states; hidden in the game): `least` and `most`, the seven
`[[band]]`s (`id`, `from`, `description` for the wiki, `words` for Pray's clause, `rise`,
`fall`), `[side.good]` and `[side.evil]` (`deeds`, `kills = { tags, while }`, `offerings = [{
class | object | corpse | living, worth }]`, `offences = [{ class | object | corpse | living,
strain, least_wrath }]`), `[worship]`
(`piety`, `cap`, `daily`; `WorshipRules`, `PietyRules::worship`, optional: without it no
worship), `[sacrifice]` (`gold`, `ease`, `great`, `corpse`, `living`, `coins = { copper_coin =
10 }`; optional:
without it nothing on an altar is taken). Each faith file's
`[faith.piety]` (`faiths/README.toml`) adds and replaces keys (its `offerings` and `offences`
rows by their key, 0 cancelling);
`[faith.piety.words]` says each standing its own way. A class file's `piety`
(`classes/README.toml`).

Load checks (well-formedness, #1205): `least` −`LIMIT` to −1 and `most` 1 to `LIMIT`; `heresy` 0 to `most`; the bands exactly chosen, exalted,
blessed, favoured, heard, unheard, shunned, `from` descending, `favoured` above 0 and `heard` at
or below it, every band but the last within `least` to `most`, the last at −`LIMIT`; no `rise` on the
worst band nor `fall` on the best; no `wane` or `scorn` (serde: unknown fields, here and in a
faith's `[faith.piety]`); only `[side.good]` and `[side.evil]`; every deed key a `Deed` id
(serde), every worth on the scale, every tag one some creature carries, every `while` a known
status, every offering and offence row exactly one known `class`, `object`, `corpse`, or
`living` (a tag some creature carries, or `"any"`) at a `worth` or `strain` of 0 to 1000, a
`living` offering only on the wicked side (its base or a faith of the side); the
same for each faith's own table; `[worship]` `piety` 1 to `most`, `cap` 0 to
`most`, `daily` at least 1; `[sacrifice]` `gold` at least 1, `ease` 0 to 1000, `great` 1 to
`most`, each `coins` key an object of the `coins` class at least 1 to a gold coin.

## Shown

Never a number. The character screen's `Standing` row after Faith (`ui/character_screen.rs`:
`Chosen`, `Exalted`, `Blessed`, `Favoured`, `Heard`, `Unheard`, `Shunned`; shown for a faith whose god keeps an opinion), read
from `PerceptionView::own_standing`. Pray's description in the abilities menu ends with the
standing's clause while it is not heard (`PerceptionView::pray_clause`, away from an altar: the
faith's word, else the band's `words`). The band notes above. Text snapshot:
`character-screen` (the row); the clause and the dumps are tested in `piety_tests.rs`.

Dumps: the `stats` layer's `Standing heard`; the `progress` dev layer's `piety mynster 20
(heard), dark -6 (unheard)`; JSON `standing` (the player's), and with `--state` `piety: { mynster:
20 }` by faith id.

## Saves, determinism

`Progress::piety` and `Progress::worship` are `#[serde(default)]`, left out while empty: a run whose class has no starting
value and whose god noticed nothing saves and hashes as before. Nothing in piety draws. A
conversion changes the saved `Actor::faith` in play (saves are pinned to the version: no shim).

## Tests

`piety.rs` (the scale, linearity, `try_from`, every deed's id), `content/piety.rs` (the file, the
seven bands' edges, every move stopped at `least` and `most` while the type holds more, a fifth band, a
missing or oversized `least` or `most`, a band beyond them, `heard` off 0, a `wane` or `scorn` refused, an
unaligned base, an unknown deed, tag, or status refused, in `piety.toml` and in a faith file
(its `wane` too); a faith's merged table; `[sacrifice]` and the offering rows, bad ones
refused, a faith's offerings over its side's, 0 cancelling, an object's row over its class's, a
corpse never food; the living off the wicked side refused), `content/offering.rs` (rows merged,
corpses and the living by their tags), `world/faith/sacrifice_tests.rs` (offerings),
`world/faith/sacrifice_living_tests.rs` (corpses, the living, offences), `world/faith/piety_tests.rs` (the start by class, the base and a faith's own over it, a
`0` cancelling, a faith with no side, linearity stopped at the play range (5000 and −200), kills by tag and under Raging, the hooks, the
dawn moving no score, the band notes once (the new bands' too), prayer heard by
the standing, the craving untouched through dawns, falls, and climbs, saves, the word and Pray's
clause the player sees and the dumps),
`world/faith/pray_tests.rs` (`a_god_that_does_not_hear_the_player_is_silent`),
`world/faith/worship_tests.rs` (worship), `world/faith/gifts_tests.rs` (the gifts: given on a rise and by `piety:N`, kept on a fall; `content/faith_tests.rs` refuses a gift that names no granted talent), `world/faith/heresy_tests.rs` (the hit down to 0, conversion and the new god's table). The wiki's tables
are `xtask/src/wiki/piety.rs`.
