# Faiths

What a character professes (#2179, slice S1 of `docs/design/prayer.md` §11.1; the lore is
`docs/design/religions.md`). A new character starts with the faith of their people, the race's
`faith` (#2566: creation has no faith step), and keeps it on the character. Prayer
reads it (S2, `docs/dev/prayer.md`): who answers is the faith's face, whether the god hears
anywhere is its `answers` and `listens`, and it may say the prayer's lines its own way. Its
**side** says which altars are its faithful's own ("Altars" below, S3), and praying at an altar
reads the side and the altar's name ("Praying at an altar", S4): at the other side's altar it is
heresy, which may change the faith in play ("Heresy", T4 of `docs/design/prayer-streamlined.md`).
The rite, Consecrate for a goodly faith and Defile for a wicked one, gives an altar to the
player's faith ("The rite", #2197), and a shrine regards the player by their faith's side
("Shrines", S5). A temple's speaker greets a faith of the
other face coldly ("Temples", S6).

## Modules

| Module | What it holds |
|---|---|
| `content/faith.rs` | `FaithId` (an index in path order, saved), `FaithDef` (`id`, `name`, `description`, `face: Option<Face>`, `side: Option<Alignment>`, `glow`, `altar_description`, `answers`, `listens`, `words`, `uses`, `piety`; `hears_anywhere`), `Faiths` (`list`, `get`, `id`, `is_empty`), `Listens` (anywhere, altar), `NeedsFace` (holy, any; `allows`); the loader (`Content::load_faiths`, then `resolve_faiths` once races and classes are in) and the reads `Content::faiths`, `faith`, `faiths_open(race, class)`; `close_classes` fills `ClassDef::closed_by_faith`. A faith's face is the prayer's `Face` (`content/prayer.rs`), `None` for a faith with no face |
| `content/race.rs` | `RaceDef::faith` (the faith of their people) and `faiths` (the others open to a heretic of the race, in the race's order), resolved from `faith_spec`/`faiths_spec` |
| `content/class.rs` | `ClassDef::needs_face`: a class file's `faith` (`"holy"` the paladin, `"any"` the priest); `closed_by_faith`, the races whose own faith fails it, refused by `ClassDef::refuses` like `races_not` |
| `character.rs` | `CharacterSpec::faith(content)` (the race's `faith`), `Start::faith` |
| `world/turn/actor.rs` | `Actor::faith: Option<FaithId>`: set in `World::begin` from `Start::faith`, and changed in play only by heresy's conversion (`world/faith/heresy.rs`); `None` for every creature; saved and hashed, left out while `None` |
| `perception/truth.rs` | `PerceptionView::own_faith` (the player knows their faith) |
| `content/lexicon.rs`, `content/data_line.rs` | `faith:<id>`, the name (a proper name with its own article, its label as written: "the Mynster"), and the lines of data `faith:<id>.description`, `faith:<id>.words.<field>`, and `faith:<id>.use.<use>` |
| `content/altar.rs` | `Altar` (`side`, `faith`, `home`), `Altars` (`data/altars.toml`: `terrain`, `spent`, `weights`, `kind(side)`, `holds`), `AltarKind` (`name`, `description`, `glow`), `AltarWeights` (`pick`, `only`, `of`), `Relation` (own, plain, heresy, gamble), `side_id`; `Content::load_altars`, `altars`, `altar_glow`, `altar_phrase`, `altar_description`, `altar_relation(faith, altar)`, `altar_price(relation)`, `altar_face` |
| `content/level.rs` | a legend's `side`, `faith`, `home` (`parse_altar`) and a `[[room]]`'s `faith` on an altar room (`room_altar`): `LevelTemplate::altars`; the record's glow as a placed light |
| `content/dungeon.rs` | a level's `altars` (weights) and `altar_faith`: `LevelPlan::altars`, `altar_faith` |
| `content/validate.rs` | `check_altars`: every altar a non-test campaign's level or a vault places has a record |
| `mapgen/special.rs`, `mapgen/minster.rs` | a generated altar's record (`generated_altar`, `lay_altar`), `Canvas::altars`, `altar_odds` |
| `world/turn/level.rs` | `LevelState::altars` (saved and hashed, left out while empty), `altar_at`, `offer_at` (an altar with a record offers Pray) |
| `world/faith/` | What play reads of it: `pray.rs` (`Actor::prayer_face`, `held_prayer`, the prayer, `Hearer`, `pray_to`), `altar.rs` (praying at an altar: `World::prayer_altar`, `pray_at_altar`, `living_refusal`), `heresy.rs` (the other side's altar: `World::heresy`, the conversion), `standing.rs` (`World::standing`), `wrath.rs` (divine wrath, `docs/dev/prayer.md`), `temple.rs` (`World::faith_scorns`), `dark_face.rs` (`docs/dev/prayer.md`), `piety.rs` (what its god thinks of the player, `docs/dev/piety.md`) |
| `perception/truth.rs` (Pray) | `PerceptionView::prayer_altar` (the altar Pray prays at as the player sees it, and what a prayer there is), the menu's name, description, and greying of Pray by it, and `pray_place` (Pray's clause beside a living altar: `near` at one's own side's, `forsake` at the other's) |

## Data

`assets/data/faiths/NNN-<id>.toml`, one `[[faith]]` a file, in path order (the order of `Faiths::list`);
the field reference is `faiths/README.toml`. Thirteen faiths: the Light's five churches (the
Mynster, the Hearth, the Spark, the Glimmering, the Elder Light; holy, goodly), the Dark and the five dark ones (the Howl, the Weaver, the Never-Full, the
Reckoner, the Old Scales), and two with no face (the Frogs Beyond, `answers = false`; the Big
Ones, `listens = "altar"`). Each may say its prayers' lines its own way (`[faith.words]`,
`[faith.use]`; the faiths with a face but the Dark itself say `unheard` and most `pray`, and the
two with no face say `silent`, the reason the abilities menu greys Pray with). The table is optional: without it
no one has a faith and a race may not name one.

`races.toml`: `faith` (the faith of their people, required when there are faiths) and `faiths`
(the other churches open to them, which may take in a heretic of the race); the lore's §7
table. A class's `faith` (`classes/README.toml`) needs a face.

Load checks: unique ids; a `glow` names a light; a faith with no face says how it does not answer (`answers = false` or `listens = "altar"`); every race names
a known faith of its own and known others, never its own among them nor one twice.

## The rule

- **At creation** (#2566, the owner: "let's give everyone 'the faith of your people' by
  default. changing the faith can become a minigoal in itself"): no step chooses a faith; every
  character starts with their race's `faith` (`CharacterSpec::faith`), and the spec carries no
  faith (`--character` takes none).
- **Closed classes** (`close_classes` in `content/faith.rs`, once races and classes are loaded):
  a class whose `needs_face` (`NeedsFace::Holy`: a holy face; `Any`: holy or dark) the race's
  own faith fails is closed to the race (`ClassDef::closed_by_faith`), so creation does not list
  it, its Random never draws it, and `--character` refuses it, as `races_not` does. With the
  shipped data: no goblin priest (the Big Ones) and no lizardfolk priest (the Frogs Beyond); the
  paladin's `races_not` already names every race whose faith is not holy.
- **Open** (`Content::faiths_open`): the race's own and its others, in faith order, those whose
  face the class's `needs_face` allows: the churches that may take in a heretic (below). A human
  paladin: the Mynster and the Hearth; a human priest: the Mynster, the Hearth, the Dark.

## Altars

Every altar has a side (`docs/design/prayer.md` §6): **hallowed** (good), **old** (unaligned,
`Alignment::Neutral`), or **unhallowed** (evil), shown by its glow and named by its kind
(`altar:<side>` in the lexicon, `altar:<side>.description` for look mode and the feature
line). A faith's side follows its face (holy good, dark evil, none none) unless its file sets
`side`; every altar of a faith's side is its faithful's own. The data is `data/altars.toml`
(the three kinds, the default weights 1:2:1) and the faith files' `glow` and
`altar_description` (the look of an altar named for the church; a light each in
`lights.toml`, the Mynster's the hallowed gold, the Howl's the unhallowed red).

- **The record**: one `Altar` per altar cell on the level, on the `altar` terrain or a
  `spent_altar` (the record stays, so a spent altar remembers what it was). It replaces the
  altar room's side: the room keeps none (`SpecialRoom::side` is the shrine's alone).
- **Where it comes from**, the first that speaks: a legend entry's `faith` (its side is the
  faith's; `home` marks its church's own altar) or `side` (`good`, `unaligned`, `evil`); an
  altar room's `[[room]] side` and `faith` in a level file; a generated altar room's side,
  drawn by the dungeon level's `altars` weights (one `below(total)` from the map stream, the
  draw the room always made: 1:2:1 reads a roll as before), named for the level's
  `altar_faith` when that church is of the side drawn; the minster generator's altar the same
  way, drawing only when the weights give more than one side (Fennmynster's give one: hallowed
  and the Mynster's to depth 4, unhallowed and the Dark's below). Load refuses a faith with no
  side on an altar, a `side` that is not the faith's, `home` without `faith`, a record off an
  altar terrain, an `altar_faith` whose side the weights never draw, and (`check_altars`) a
  bare altar in a vault or a non-test campaign's level: the showcase's water garden keeps a
  record-less prop with the terrain's own `altar_glow`.
- **The light**: the record's glow (its church's, else its kind's) is placed on the cell
  unless the legend lights it; a spent altar gives none.
- **What it does**: every altar with a record offers Pray (`LevelState::offer_at`), and what a
  prayer there is follows from the relation ("Praying at an altar" below); one with no record
  (a test level's prop) offers nothing. Altars are walkable: Pray works on one or beside it,
  and a step onto one asks nothing (`ui/step_dialogs.rs`).
- **Shown**: look mode and the arrival line name an altar by its kind and add its church's
  `altar_description` when named, else its kind's (`ui/look.rs::lit_altar`,
  `world/fixtures/feature.rs`); the `rooms` dev layer lists every record (`altar at (x, y):
  good, mynster, home, spent`).

### Praying at an altar

S4, the design's §7 (`world/faith/altar.rs`). The Faith group's Pray (`World::pray_action`)
prays at the altar the player stands on, else the first around them in `Dir::ALL` order, with
a record, living or spent (`World::prayer_altar`); anywhere else it is the prayer
(`docs/dev/prayer.md`). The **relation** is `Content::altar_relation(faith, altar)`:

| Relation | When | What a prayer does |
|---|---|---|
| spent | the cell is `spent_altar` | refused, no time: "Whatever listened here has stopped." (`fixtures.altar_spent`) |
| `Gamble` | the altar is old (`side` neutral) and the faith's side is not unaligned (no shipped faith's is) | the dead gods' gamble, open to anyone, faith or none: `world/fixtures/pray.rs` (`docs/dev/special-rooms.md` "Altars and prayer"); no lean, no deed |
| `Own` | the faith's side is the altar's (named for any church of the side, a church's `home` altar too: `Altar::home` reads only for the rite and temples) | the prayer (`World::pray_to`) to their own god in their faith's words and face, the standing asked, at `altar_price(Own)` percent of the price (`prayer.toml` `[place] own = 50`, rounded up); worship with nothing to mend or to a god that does not hear (`docs/dev/prayer.md` "Worship") |
| `Plain` | a living altar to a faith of no side (the Big Ones), or to no faith | the prayer to their own god in the altar's face (`altar_face`: hallowed holy, unhallowed dark), the standing asked, at the whole price, or worship as at `Own`; the faithless and the Frogs are refused first |
| `Heresy` | a living altar of the other side (a faith of side good at an evil altar, or evil at a good one) | heresy (below): never refused for the standing or for nothing to answer |

Before any living altar's prayer: `living_refusal` (no faith, `Unavailable::Faithless`; a faith
that `answers = false`, `Unanswered`; a status that blocks casting). At `Own` and `Plain`,
first, while something the god takes or is offended by lies on the altar's cell (or, for a dark
god that takes the living, stands on it: an ally or a helpless creature), the prayer is a
**sacrifice** (`world/faith/sacrifice.rs`, `docs/dev/prayer.md` "Sacrifice"; K2 and K3 of
`docs/design/sacrifice.md`): at any standing, whatever ails the player. Heresy and the gamble
touch nothing on the altar. Then, with nothing among the uses held to answer (`World::prayer_problems` over `held_prayer`, the
band of favour of the player's standing, held wherever the player is heard, so the Big Ones
hold their Bede at an altar), or at a standing below `heard`, the prayer is **worship**
(`world/faith/worship.rs`, `docs/dev/prayer.md` "Worship"; K1 of `docs/design/sacrifice.md`):
never the free refusal or the silence there. The Big Ones have an empty `[faith.piety]`, so a
score that only prayer, worship, and offerings move: their one prayer at the start of 0, then worship
back. No living altar is ever spent by a
prayer.

### Heresy

T4 of `docs/design/prayer-streamlined.md` (§2.4), `world/faith/heresy.rs` (`World::heresy`).
No question, no dialog: the prayer is the act. A cast's time, whatever the standing and whatever
ails the player, then in order: the score with their god falls by `piety.toml`'s `heresy` (300),
never below 0, a score at 0 or below untouched (`pay_piety`, so a band crossed says its note);
the strain rises by `prayer.toml`'s `heresy_strain` (200, `World::raise_strain`, as the rite's); the alignment deed
`Deed::prayed(altar.side)` (`prayed_holy` / `prayed_dark`: alignment's `prayed_good` +5 /
`prayed_evil` −10; no piety table names them); the god's wrath (`World::divine_wrath`,
`Trigger::Heresy`, keyed `wrath/heresy/<n>`, the forsaken faith's `heresy` line, its tier by the
strain now). Then, unless the player died of it (`state.death`): at a score of 0 or below with
their god, and an altar named for a church open to their race and class
(`Content::faiths_open`), **conversion**: the church's score is written as it stands (0 for a
god never served: never `piety_start`'s class start), `Actor::faith` becomes the church, and the
new faith's `taken` line is said. Otherwise the altar's `stranger` line (the named church's
`[faith.words] stranger`, else the altar face's). No price beyond the 300, nothing mended, no
draw but the wrath's.

Nothing else follows a conversion: deeds are judged by the faith on the actor from then on,
the old score stays where it ended, the standing shown is the new god's, and a priest's spells
are untouched. A priest's rite follows the new side with nothing written: both stay taken and
each talent's `side` hands over the other ("The rite" below; test
`heresy_tests.rs::a_converted_priest_holds_the_other_sides_rite_from_then`).

The abilities menu (`PerceptionView::prayer_altar`, by what the player sees and remembers):
at an old altar Pray is named "Pray" with its own description and greyed only by a status that
blocks praying; at a living one it keeps the prayer's title, greyed by `living_refusal`; at a
spent one it is listed and refused when used. The standing's clause (`pray_clause`) is shown
away from altars and at one's own. Beside a living altar the menu says what a prayer there is
(`pray_place`): Pray's band description ends with the face's or the faith's `near` at one's own
side's ("Your god is near here."), or its `worship_here` while the god does not hear them
("You may worship here."); at the other side's the `forsake` warning is the whole
description (`pray_description`; heresy mends nothing, so the band's uses would mislead); a
description, never a prompt.

### The rite

The design is `docs/design/defile.md` (#2197; built: the talents, the gate, every altar row,
the town, and cursing the ground). One rite with two names, each the other's mirror: **Consecrate** (`consecrate.rs`, a
goodly faith's: the priest at 9, the paladin at 12) and **Defile** (`defile.rs`, a wicked
faith's: the priest at 9; Finnish Häpäise), both in `world/classes/`, their shared part in
`world/classes/rite.rs`.

- **Who holds which**: the priest's table gives both talents at 9; each carries a `side`
  (`TalentDef::side`, `side = "good"` on `consecrate`, `"evil"` on `defile`), held only while
  the holder's faith is of that side (`TalentDef::held_for`, `Actor::faith_side`). The side is
  read where the talent shows: `Ability::had_by` (the abilities menu and `use:`),
  `PerceptionView::own_talents` (the talent list), and the level's news
  (`World::grant_class`). Taken, both stay taken, so a conversion to the other side hands the
  other rite over with nothing written. The paladin's table names only Consecrate.
- **The gate** (`World::rite_heard`): answered only while the player's god holds them at
  `[rite] standing` (`data/prayer.toml`, `RiteRules`; `heard`, piety 0 or more) or better
  (`Standing::at_least`). Below it, or without a faith, it is used and does nothing
  (`rite_unheard`): the faith's `unheard` words (its own, else its face's), a cast's time, no
  mana. No alignment bars it: Consecrate's `alignment` band is gone, and it is no longer a
  `ClassActive::holy` gift.
- **The altars** (`rite::altar_for`, shared by `World::rite_altar` and the question: on the
  player's cell, else the first beside them in `Dir::ALL` order), each a `Row`: **spent**
  (woken), **own** (a living one of the player's side that is not their church's: a flip, free,
  no deed, a home altar keeps `home`), **old** (an unaligned one), and **other** (a living one of
  the other side, a home altar too). Never the player's own church's altar; without the
  prayer's rules the two priced rows are not offered. `take_altar` writes `Altar { side, faith:
  Some(the player's), home }`, the `altar` terrain, the faith's glow, the line
  (`classes.altar_consecrated`, `classes.altar_defiled`), and, but for a flip,
  `Deed::dedicated(side)` (`dedicated_holy` or `dedicated_dark`, `docs/dev/piety.md`;
  alignment's `[shift] dedicated_good` 100 and `dedicated_evil` −100).
- **The priced rows** (`World::rite_at_altar`; numbers in `[rite]` of `data/prayer.toml`,
  `RiteRules`): an **old** altar is taken, then `raise_strain(old)` and
  `divine_wrath(Trigger::Rite, classes.old_altar_answers)`; on the **other** side's altar one
  draw `rite/turn/<x>,<y>` wins `turn` percent of the time (won: taken, `home` cleared, the
  deed; lost: nothing), then `raise_strain(other)` and the wrath with `classes.altar_turns` or
  `classes.altar_holds`, then `World::outrage_town_here` (the town, below). The wrath's tier is
  the strain after the rite's own (`docs/dev/prayer.md` "Divine wrath").
- **The question** (`PerceptionView::rite_question` in `rite.rs`, a `RiteQuestion`: `other`,
  `stirred` (the tier after the rite's strain is above minor), `town`): `None` on a free row,
  below the gate, or where Consecrate lifts ground. The app's `ui/step_dialogs.rs::rite_dialog`
  asks with it before the ability's action (`input.rs::use_ability`; `ui.step_dialogs.rite_old`,
  `rite_other`, `rite_stirred`, `rite_town`; Go on / Leave it); `use:` in action text never asks.
- **The town** (`world/people/town_outrage.rs`): a town's folk are its own faction (its data's
  `faction`, `ceaptun` and `gimmwic` in the campaign's `data/factions/`, placed there by its
  level's legend `faction` and its `[[shop]]`s' `faction`; the town's dogs and cats stay
  `wildlife`). `outrage_town_here` on a level of `Content::town_at` inserts that faction into
  `Progress::turned_factions`, outrages every open shop on the town's levels, and says
  `people.town_outraged`; a faction already there is not turned again (nothing said).
  `Progress::stance_of`, which `stance_between`, the AI, the stride, and the perception read in
  place of `Content::stance_of`, makes a turned faction hostile to the player's for the rest of
  the run: no creature is rewritten, and one made there later is of the faction already. The
  player's own (an ally, a summon, a town's class helper) are of another faction. No town ever
  forgives (the owner, 2026-11-30).
- **The ground** (`world/classes/defile_ground.rs`): with no altar to take, Defile curses
  (`curse_at`, shared with the question): on ground no special room covers, a new
  `SpecialRoom::blob` of `[rite] ground` (`cursed`) over the walkable cells within `[rite] reach`
  (4) `Dir::ALL` steps that no door, wall, or other special room cuts off, marked entered (the
  player stands in it); inside an unholy room, `pervading = ground` over the whole level.
  Refused free in a special room of another kind, on a level a whole effect covers, and on the
  overworld. Said `classes.ground_defiled` or `level_defiled`. The first curse on a level is
  `Deed::Desecrated` (`desecrate`: alignment −50, the wicked base +8, the goodly −5), counted
  once a level by `LevelState::desecrated`. On a town's level it then calls
  `outrage_town_here`, and the question asks first (`RiteQuestion::ground`: the town's line
  only). Consecrate lifts what it laid as any unholy room or level.
- **Order**: Consecrate lifts unholy ground first, the altar on the next use; Defile takes an
  altar first, the ground only where there is none.
- **No softlock** (§6 of the design): the win condition needs no townsfolk (the owner, 2026-11-29);
  the player could already kill or outrage every one of them.
- **The work** (`World::begin_rite`, `work_rite`, `Spent::Rite`): refused free with nothing to
  do, then the gate, then the mana; a minute under `keep_at` (the rest's loop); done, the end
  runs under `World::end_seen` (its own events perceived, the last turn's not said again);
  interrupted, the mana and time are spent and nothing is done (Defile's lines `classes.stop_rite_came`,
  `stop_the_rite`).

Tests: `world/classes/rite_tests.rs`, `world/classes/rite_price_tests.rs` (the priced rows,
the question, the town), `world/classes/defile_ground_tests.rs` (the ground),
`world/classes/consecrate_tests.rs`,
`world/fixtures/curse_tests.rs`.

### Shrines

**A shrine stone** regards the player by their faith's side (`world/fixtures/shrine.rs::shrine_side`):
welcome on its side, Unwelcome on the other of good and evil, ignored without a faith of a side;
creatures by their nature. Tests: `world/fixtures/shrine_tests.rs`.

### Temples

S6, the design's §8.3. A dialogue may name the church its speaker serves (`faith =
"mynster"`: Sister Hild; `"glimmering"`: Mother Senara; `Dialogue::faith`, an unknown faith
refused). Such a speaker scorns the player by the band rule as anyone does, **or** when the
player's faith is answered by the other face (`world/faith/temple.rs::faith_scorns`, read by
`World::cold_greeting`): a cultist of the Dark gets Hild's `greet_evil` at any band, a dwarf of
the Spark her greeting. A faith with no face, and no faith, are greeted. Only the words change:
quests, services, and prices are everyone's (Pious's half price unchanged). Tests:
`world/campaigns/temple_faith_tests.rs`; text snapshots `dialogue-temple-dark`,
`dialogue-temple-spark`.

### For developers only: the two powers

Every god designed so far is an aspect of one of two powers: the Light's five churches are one
power seen five ways, and the Dark, the Howl, the Weaver, the Never-Full, the Reckoner, and the
Old Scales are the other. That is why one hallowed altar hears five churches and one unhallowed
altar hears six gods. **This shows nowhere** (the owner): no player text, wiki page, dialogue,
book, item or altar description, faith name, or line of data says or hints that the wicked gods
are one, or that the two powers exist. The wiki states the rule as a rule and gives no reason;
the in-world reason stays what each people believes. A reviewer refuses text that leaks it.

## Shown

Character creation's Faith step after the class (`ui/chargen_screen.rs`, `Step::Faith`, `--screen
faith`; the default preselected with the line "The faith of your people."; skipped for content
without faiths), the summary's Faith row (a way back to the step), the character screen's
`Faith` row after Alignment (`ui/character_screen.rs`), the `stats` dump's `Faith the Mynster`,
JSON `faith: "mynster"`, and the `progress` dev layer's prayer row (`faith mynster`). Text
snapshots: `faith-screen`, `faith-screen-goblin-priest`, `character-summary`,
`character-screen`.

## Tests

`content/faith_tests.rs` (the faiths in order with their faces, sides, and glows; a `side` of
its own; the loader's
refusals of faiths, races, and a class's narrowing; no faiths, no race may name one),
`character.rs` (`the_faith_is_the_races_unless_chosen_and_the_class_narrows_it`: the defaults,
the offered lists, the fallback, `check_open`, the start's faith moving no roll, the spec's JSON;
`specs_parse_and_print_as_race_gender_class`: the fourth word), `ui/chargen_screen.rs`, the dump
test `stats_show_the_players_scores_and_actors_show_everyones`. Altars: `content/altar_tests.rs`
(the kinds and weights load, the legend's and the rooms' records and their refusals, a bare
altar refused in a campaign), `mapgen/altar_tests.rs` (generated records by the weights, a
dungeon's own weights and `altar_faith`), `world/faith/altar_tests.rs` (own and home by side in
each faith's words, the half price, the Frogs and the faithless refused at a living altar and
gambling at an old one, the Big Ones at the plain price and never heretics, the standing at
one's own altar (worship, not silence), a spent altar, the menu's name and `pray_place`),
`world/faith/worship_tests.rs` (worship: `docs/dev/prayer.md` "Tests"), `world/faith/heresy_tests.rs`
(the 300 down to 0 and never below, 200 strain and one roll in the strain's tier, the alignment
deed once a prayer, no conversion while regard is left, conversion at 0 and from below with the
new table judging the next deed, none for the dead, none at an unnamed altar or for a paladin,
never refused free, no roll on a fall into Shunned), `world/fixtures/outcome_tests.rs` (the gamble: no lean, no deed, Pious changes
nothing), `ui/look.rs`
(`an_altar_says_its_kind_or_its_church_and_a_spent_one_what_it_is`), `ui/step_dialogs.rs`
(`an_altar_never_asks_and_a_spent_one_offers_nothing`).
