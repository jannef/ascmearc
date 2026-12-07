# Faiths

What a character professes (#2179, slice S1 of `docs/design/prayer.md` §11.1; the lore is
`docs/design/religions.md`). A new character starts with no faith (#2810, the priest and the
paladin too; #2566: creation has no faith step), but for a class's starting faith (the
berserker's Howl, #3214), and takes one up by praying at a living altar of
a faith open to them ("Taking up a faith"); it is kept on the character. Prayer
reads it (S2, `docs/dev/prayer.md`): who answers is the faith's face, whether the god hears
anywhere is its `answers` and `listens`, and it may say the prayer's lines its own way. Every
living altar but an old one **belongs to one faith** ("Altars" below, #2808), and a prayer at an
altar is answered only at one's own faith's ("Praying at an altar"): at the other side's it is
heresy, which may change the faith in play ("Heresy", T4 of `docs/design/prayer-streamlined.md`),
and at any other faith's it is refused.
The rite, Consecrate for the good and Defile for the evil, makes an altar faithless ("The
rite", #2926), and a shrine regards the player by their faith's side
("Shrines", S5). A temple's speaker greets a faith of the
other face coldly ("Temples", S6).

## Modules

| Module | What it holds |
|---|---|
| `content/faith.rs` | `FaithId` (an index in path order, saved), `FaithDef` (`id`, `name`, `description`, `face: Option<Face>`, `side: Option<Alignment>`, `glow`, `altar_description`, `answers`, `listens`, `words`, `uses`, `piety`; `gifts: Vec<Gift>`; `hears_anywhere`), `Gift` (`standing`, `talent`), `Faiths` (`list`, `get`, `id`, `is_empty`), `Listens` (anywhere, altar); the loader (`Content::load_faiths`, then `resolve_faiths` once the races are in) and the reads `Content::faiths`, `faith`, `faiths_open(race)`. A faith's face is the prayer's `Face` (`content/prayer.rs`), `None` for a faith with no face |
| `content/race.rs` | `RaceDef::faith` (the faith of their people) and `faiths` (the others open to a heretic of the race, in the race's order), resolved from `faith_spec`/`faiths_spec` |
| `world/turn/actor.rs` | `Actor::faith: Option<FaithId>`: `None` when the run begins (`World::begin`), set in play by taking up a faith (`world/faith/convert.rs`) and changed only by heresy's conversion (`world/faith/heresy.rs`); `None` for every creature; saved and hashed, left out while `None` |
| `perception/truth.rs` | `PerceptionView::own_faith` (the player knows their faith) |
| `content/lexicon.rs`, `content/data_line.rs` | `faith:<id>`, the name (a proper name with its own article, its label as written: "the Mynster"), and the lines of data `faith:<id>.description`, `faith:<id>.words.<field>`, and `faith:<id>.use.<use>` |
| `content/altar.rs` | `Altar` (`side`, `faith`, `home`; `kind`), `AltarKindId` (good, old, evil, crude; `id`), `Altars` (`data/altars.toml`: `terrain`, `spent`, `weights`, `kind`, `kind_of`, `holds`), `AltarKind` (`name`, `description`, `glow`, `face`), `AltarWeights` (`of`), `Relation` (own, other, heresy, gamble, convert), `pick_altar`, `table_total`, `side_id`; `Content::load_altars`, `altars`, `faith_altar`, `altar_table(weights, fixed)`, `altar_glow`, `altar_phrase`, `altar_description`, `altar_relation(faith, altar)`, `altar_price(faith, relation)`, `altar_face` |
| `content/level.rs` | a legend's `side`, `faith`, `home` (`parse_altar`) and a `[[room]]`'s `faith` on an altar room (`room_altar`): `LevelTemplate::altars`; the record's glow as a placed light |
| `content/dungeon.rs` | a level's `altars` (weights) and `altar_faith`: `LevelPlan::altars`, `altar_faith` |
| `content/validate.rs` | `check_altars`: every altar a non-test campaign's level or a vault places has a record |
| `mapgen/special.rs`, `mapgen/minster.rs` | a generated altar's record (`generated_altar`, `lay_altar`), `Canvas::altars`, `altar_odds` |
| `world/turn/level.rs` | `LevelState::altars` (saved and hashed, left out while empty), `altar_at`, `offer_at` (an altar with a record offers Pray) |
| `world/faith/` | What play reads of it: `pray.rs` (`Actor::prayer_face`, `held_prayer`, the prayer, `Hearer`, `pray_to`), `altar.rs` (praying at an altar: `World::prayer_altar`, `pray_at_altar`, `living_refusal`), `convert.rs` (taking up a faith: `takes_in`, `World::take_up`, `World::convert`, shared with heresy), `heresy.rs` (the other side's altar: `World::heresy`), `standing.rs` (`World::standing`), `wrath.rs` (divine wrath, `docs/dev/prayer.md`), `temple.rs` (`World::faith_scorns`), `dark_face.rs` (`docs/dev/prayer.md`), `gifts.rs` (the gods' gifts, "Gifts" below), `piety.rs` (what its god thinks of the player, `docs/dev/piety.md`) |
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
table. The Howl is open to every race (`docs/design/rage-degrees.md` §3.1). A class's `faith`
is only its starting faith (#3214; "At creation").

`gifts` (optional): the talents its god gives at bands of piety, `[{ standing, talent }]` in
file order ("Gifts"); the Mynster's are Lay on hands (favoured), Smite (blessed), and Holy wrath
(exalted); the Howl's are Rage (heard), then a stage of it each at favoured, blessed and exalted
(Howl-kindled, Howl-fed, Howl-ridden; `docs/dev/resources.md` "Rage").

Load checks: a gift names a `granted` talent (`Content::check_gifts`, once the talents are
loaded); unique ids; a `glow` names a light; a faith with no face says how it does not answer (`answers = false` or `listens = "altar"`); every race names
a known faith of its own and known others, never its own among them nor one twice; a class's
`faith` is a known faith (`resolve_class_faith`).

## The rule

- **At creation** (#2810, the owner, 2026-12-04: every new character starts with no faith, "the
  priest and the paladin start faithless too, for now"; how those classes should start is #2811):
  no step chooses a faith, and the spec carries none (`--character` takes none). The race's
  `faith` is the faith of their people, open to them ("Open").
- **Only a class's starting faith** (#3214, `docs/design/rage-degrees.md` §3.4): a class's
  `faith` (the berserker's `"howl"`) is professed from the start: `World::begin` calls
  `World::profess` (piety 0) and `give_gifts` at that standing, unannounced as the class's own
  level 1 is (the berserker's Rage is the Howl's `heard` gift). It is then theirs as if taken up
  at an altar. Otherwise no class decides faith (#2927, `docs/design/faithless-priest-paladin.md`):
  no faith closes a class to a race (a goblin or lizardfolk priest is possible), and a class's
  starting faith is professed whatever the race (the Howl is open to every race). Entry requirements per faith are a
  later design (#2922).
- **Open** (`Content::faiths_open(race)`): the race's own and its others, in faith order: the
  faiths the faithless may take up and the churches that may take in a heretic (below). A human
  of any class: the Mynster, the Hearth, the Dark.

## Altars

Every altar is of a kind (`docs/design/prayer.md` §6, #2808), shown by its glow and named by it
(`altar:<kind>` in the lexicon, `altar:<kind>.description` for look mode and the feature line):
**hallowed** (a goodly faith's, `Alignment::Good`), **unhallowed** (a wicked faith's, `Evil`),
**crude** (a faith's of no side, the Big Ones' or the Frogs Beyond's: `Neutral` with a faith),
or **old** (`Neutral`, no faith: no living faith's, the gamble). Every altar of the first three
**belongs to one faith** (`Altar::faith`), its side the faith's (`Content::faith_altar`; a faith
of no side's is `Neutral`), and shows its faith's `glow` (else its kind's) and
`altar_description` (the lights in `lights.toml`). The data is `data/altars.toml` (the four
kinds, each a `name`, an optional `description` and `glow`, and the `face` a prayer at it is
answered in for a faith with no face: hallowed holy, unhallowed dark, crude **alien**; and the
default weights) and the faith files' `glow`, `altar_description`, and `altar_weight`.

**Crude is alien** (#2887): a crude altar is neither holy nor dark. It glows `altar_alien`, a
harsh radiation green (the kind's glow: the Big Ones and the Frogs Beyond name no glow of their
own, so both faiths' altars share it), and a prayer the Big Ones hear at their own is answered in
the third face, `Face::Alien` (`prayer.toml`'s `alien` words: a wordless hum, the plain fixes
with no twist). A faith whose `face` is `alien` has no side by it.

- **The record**: one `Altar` per altar cell on the level, on the `altar` terrain or a
  `spent_altar` (the record stays, so a spent altar remembers what it was). It replaces the
  altar room's side: the room keeps none (`SpecialRoom::side` is the shrine's alone).
- **Where it comes from**, the first that speaks: a legend entry's `faith` (its side is the
  faith's; `home` marks its church's own altar) or `side = "unaligned"` (an old altar); an
  altar room's `[[room]] faith` (or no `faith` and no `side`: an old altar) in a level file; a
  generated altar room's altar, drawn by `Content::altar_table` (below; one `below(total)` from
  the map stream, the one draw the room always made); the minster generator's altar the same
  way, drawing only when the table has more than one entry (Fennmynster's has one: the Mynster's
  to depth 4, the Dark's below). Load refuses a hallowed or unhallowed altar with no `faith`
  (`room_altar`: every such altar is a faith's), a `side` that is not the faith's, `home`
  without `faith`, a record off an altar terrain, an `altar_faith` whose kind the weights never
  draw, and (`check_altars`) a bare altar in a vault or a non-test campaign's level: the
  showcase's water garden keeps a record-less prop with the terrain's own `altar_glow`.
- **The roll** (`Content::altar_table(weights, fixed)`): the kind is drawn by the weights (the
  dungeon level's `altars`, else `data/altars.toml`'s: hallowed 5, unhallowed 6, crude 2, old
  0, so each of the thirteen faiths has one free altar in thirteen and no free altar is old),
  then the faith among the kind's faiths by their `altar_weight` (a faith file's, default 1; 0
  never), the level's `altar_faith` alone where it is of the kind drawn; an old altar is the
  kind's only entry. One table, so one roll draws both: an entry weighs its kind's weight times
  its own times every other drawn kind's sum (cut by their greatest common divisor). The
  dungeons keep their altars as before: Fennmynster `{ good = 1 }` and the Mynster to depth 4,
  `{ evil = 1 }` and the Dark below; Cealdhlāw `{ unaligned = 1 }` (old only); Dēopgang,
  Fyrdelf, and Ūtgang `{ unaligned = 1, evil = 1 }` (old or one of the six wicked faiths).
  The wiki's `altar-places.md` and `altar-faiths.md` are made from the same table
  (`xtask/src/wiki/altars.rs`). No faith is promised an altar in a run (the owner, #2808: "do
  not worry about softlocks here"); the odds are the wiki's.
- **The light**: the record's glow (its faith's, else its kind's) is placed on the cell
  unless the legend lights it; a spent altar gives none.
- **What it does**: every altar with a record offers Pray (`LevelState::offer_at`), and what a
  prayer there is follows from the relation ("Praying at an altar" below); one with no record
  (a test level's prop) offers nothing. Altars are walkable: Pray works on one or beside it,
  and a step onto one asks nothing (`ui/step_dialogs.rs`).
- **Shown**: look mode and the arrival line name an altar by its kind and add its faith's
  `altar_description` (the carvings say whose it is: the player knows an altar's faith by
  seeing it), else its kind's (`ui/look.rs::lit_altar`, `world/fixtures/feature.rs`); the
  `rooms` dev layer lists every record (`altar at (x, y): good, mynster, home, spent`).

### Praying at an altar

S4, the design's §7, narrowed by #2808 (`world/faith/altar.rs`). The Faith group's Pray
(`World::pray_action`) prays at the altar the player stands on, else the first around them in
`Dir::ALL` order, with a record, living or spent (`World::prayer_altar`); anywhere else it is
the prayer (`docs/dev/prayer.md`). The **relation** is `Content::altar_relation(faith, altar)`:

| Relation | When | What a prayer does |
|---|---|---|
| spent | the cell is `spent_altar` | refused, no time: "Whatever listened here has stopped." (`fixtures.altar_spent`) |
| `Gamble` | the altar is old (no faith) | the dead gods' gamble, open to anyone, faith or none: `world/fixtures/pray.rs` (`docs/dev/special-rooms.md` "Altars and prayer"); no lean, no deed |
| `Own` | the altar is the player's own faith's (a church's `home` altar too: `Altar::home` reads only for temples) | the prayer (`World::pray_to`) to their own god in their faith's words and face (a faith with no face, the Big Ones: the altar kind's `face`, crude alien), the standing asked, at `altar_price` percent of the price: `prayer.toml` `[place] own = 50`, rounded up, but the whole for a faith heard only at its altars (the Big Ones, as before); worship with nothing to mend or to a god that does not hear (`docs/dev/prayer.md` "Worship") |
| `Heresy` | a living altar of the other side (a faith of side good at an evil altar, or evil at a good one) | heresy (below): never refused for the standing or for nothing to answer |
| `Other` | any other living altar: another faith's of the player's side, a crude one for a faith of a side, any but their own for a faith of no side | refused, no time: "This is not your god's altar." (`fixtures.altar_not_yours`); Pray's description says the same beside it (`pray_place`) |
| `Convert` | any living altar, to the faithless | taking up its faith if their race may hold it, else refused, no time ("Taking up a faith" below) |

Before any living altar's prayer: `living_refusal` (a faith
that `answers = false`, `Unanswered`, the Frogs Beyond at their own altar too; a status that
blocks casting). At `Own`, first, while something the god takes or is offended by lies on the
altar's cell (or, for a dark god that takes the living, stands on it: an ally or a helpless
creature), the prayer is a **sacrifice** (`world/faith/sacrifice.rs`, `docs/dev/prayer.md`
"Sacrifice"; K2 and K3 of `docs/design/sacrifice.md`): at any standing, whatever ails the
player. Heresy and the gamble touch nothing on the altar. Then, with nothing among the uses held
to answer (`World::prayer_problems` over `held_prayer`, the band of favour of the player's
standing, held wherever the player is heard, so the Big Ones hold their Bede at their altar), or
at a standing below `heard`, the prayer is **worship** (`world/faith/worship.rs`,
`docs/dev/prayer.md` "Worship"; K1 of `docs/design/sacrifice.md`): never the free refusal or the
silence there. The Big Ones have an empty `[faith.piety]`, so a score that only prayer, worship,
and offerings move: their one prayer at the start of 0, then worship back. No living altar is
ever spent by a prayer.

**Finding one's faith's altar**: the churches' own altars (Cēaptūn's and Līctūn's the
Mynster's, Gimmwīc's the Glimmering's), the vaults that bring one (the shrine and the reliquary
the Mynster's, the conventicle the Dark's), Fennmynster's, and the free roll. A convert finds
the church that takes them in the same way: every hallowed and unhallowed altar is named, so
heresy at any of the other side's altars of a church open to them converts ("Heresy").

### Taking up a faith

#2810, `world/faith/convert.rs` (`World::take_up`). A faithless player's Pray at a living altar
(`Relation::Convert`; refused first only by a status that blocks casting). `takes_in(content,
character, altar)` is the altar's faith if `Content::faiths_open(race)` holds it: the faith of
their people or another of the race's (the class plays no part). Open: a cast's time, then `World::convert` (shared with heresy): the
faith's score written as it stands (0 for a god never served; `World::profess`), `Actor::faith`
set, its `taken` line (the faith's own, else its side's face's, else the altar's `face`: the Big
Ones' crude altar answers "Something hums in you now, and does not stop."), then `give_gifts` at the standing it
stands at (the Howl's Rage at `heard`, #3214). No price, strain, deed, wrath, draw, or
mending. Closed: refused, no time, "This god will not take you in." (`fixtures.altar_closed`).
Pray's description beside the altar (`pray_place`) says which: `fixtures.altar_take_up` ("To
pray here is to take up this god's faith.") or `altar_closed`; Pray is not greyed there.
A faith of no side is never left once taken (no heresy reaches it): player-made, and the
description says what the prayer does.

**The faithless elsewhere**: Pray away from an altar is refused free (`Unavailable::Faithless`,
"You cannot: you have no god yet."; greyed in the menu). No class power waits for a faith
(#2924): the holy powers are held, and the rite cast, by the sign of the alignment
(`docs/dev/alignment.md`), and the rite works without a god ("The rite").
Spells (the priest's Mend, Cure wounds, ...; the paladin's Blessing, Brand,
Unbinding) and the other passives work from the start. The piety of a god is 0 until a deed or
a prayer moves it (`docs/dev/piety.md`). Shrines, temples, and deeds already read a missing
faith ("Shrines", "Temples"; no god judges a deed).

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
their god, and an altar named for a church open to their race
(`Content::faiths_open`), **conversion**: the church's score is written as it stands (0 for a
god never served; `World::convert`, `convert.rs`), `Actor::faith` becomes the church, and the
new faith's `taken` line is said. Otherwise the altar's `stranger` line (the named church's
`[faith.words] stranger`, else the altar face's). No price beyond the 300, nothing mended, no
draw but the wrath's.

Nothing else follows a conversion: deeds are judged by the faith on the actor from then on,
the old score stays where it ended, the standing shown is the new god's, and a priest's spells
are untouched. A priest's rite does not follow the faith: both spells stay known, and each is
cast by the sign of the alignment alone ("The rite" below).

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

The design is `docs/design/faithless-priest-paladin.md` §1 (#2926; the ground half from
`docs/design/defile.md`, #2197; spells since #3120, `docs/design/class-priest-paladin.md` §7).
One rite with two names, each the other's mirror: **Consecrate** (`consecrate.rs`: the priest
at 9, the paladin at 12) and **Defile** (`defile.rs`: the priest at 9; Finnish Häpäise), both in
`world/classes/`, their shared part in `world/classes/rite.rs`. It serves no god: no faith,
standing, strain, draw, or wrath enters it.

- **Spells**: `data/spells/consecrate.toml` (Abjuration) and `defile.toml` (Necromancy), each a
  `utility` on `self` with `effect = { rite = "consecrate" | "defile" }`
  (`content::SpellRite`), its `mana` given outright and its `casts` the rite's time (10, a
  minute). They are learned as any spell: the class rows (`talents/consecrate.toml` and
  `defile.toml` are granted `spell` talents, as Mend's), a scroll (`objects/scroll_of_*.toml`),
  or its grimoire, so anyone may learn them (a wizard too). The one cast path casts them
  (`world/magic/cast.rs` hands a `rite` spell to `World::cast_rite`), with its Spellcraft
  check, its miscasts, its ranks, and its training.
- **Who casts which**: `World::cast_rite` refuses, said (`classes.rite_off_its_side`) and free,
  a caster who does not lean to the rite's side (`SpellRite::side`, `Actor::leans`: 1 or more
  good, −1 or less evil, exactly 0 neither), never by their faith; a scroll's reader too. Both
  spells stay known whatever the alignment. The paladin's table names only Consecrate.
- **The altar half** (`rite::altar_for`, shared by `World::rite_altar` and the question: on the
  player's cell, else the first beside them in `Dir::ALL` order) makes an altar faithless: any
  living altar that is not already old (a hallowed, unhallowed, or crude one, a home altar and
  the player's own church's too) becomes an **old altar** (`World::make_old`:
  `Altar::of(Neutral)`, `home` gone, the `altar` terrain, the old altar's glow,
  `classes.altar_made_old`). An old altar and a spent one have no work for the rite: a spent one
  made old would offer the gamble again, and loot sources deplete. Both rites do the same at an
  altar.
- **The deed**: every use, ground or altar, is `Deed::Consecrated` (Consecrate; `consecrate`,
  alignment +50) or `Deed::Desecrated` (Defile; `desecrate`, alignment −50), `docs/dev/piety.md`.
- **The question** (`PerceptionView::rite_turns_town` in `rite.rs`): whether the rite would turn
  a town, an altar made old or ground cursed on a town's level (never where Consecrate lifts
  ground). The app's `ui/step_dialogs.rs::rite_dialog` asks then before the ability's action
  (`input.rs::use_ability`; `ui.step_dialogs.rite_town`; Go on / Leave it); `use:` in action
  text never asks.
- **The town** (`world/people/town_outrage.rs`): a town's folk are its own faction (its data's
  `faction`, `ceaptun` and `gimmwic` in the campaign's `data/factions/`, placed there by its
  level's legend `faction` and its `[[shop]]`s' `faction`; the town's dogs and cats stay
  `wildlife`). An altar made old on a town's level, or ground Defile curses there, calls
  `outrage_town_here` (and any attack of the player's on one of its folk, a kill too,
  `World::outrage_town` from `World::provoke`, `docs/dev/combat.md` "Who minds a blow"): on a
  level of `Content::town_at` it inserts that faction into
  `Progress::turned_factions`, outrages every open shop on the town's levels, and says
  `people.town_outraged`; a faction already there is not turned again (nothing said).
  `Progress::stance_of`, which `stance_between`, the AI, the stride, and the perception read in
  place of `Content::stance_of`, makes a turned faction hostile to the player's for the rest of
  the run: no creature is rewritten, and one made there later is of the faction already. The
  player's own (an ally, a summon, a town's class helper) are of another faction. No town ever
  forgives (the owner, 2026-11-30).
- **The ground** (`world/classes/defile_ground.rs`): with no altar to take, Defile curses
  (`curse_at`, shared with the question): on ground no special room covers, a new
  `SpecialRoom::blob` of `[rite] ground` (`cursed`, `data/prayer.toml`) over the walkable cells
  within `[rite] reach` (4) `Dir::ALL` steps that no door, wall, or other special room cuts off,
  marked entered (the player stands in it); inside an unholy room, `pervading = ground` over the
  whole level. Refused free in a special room of another kind, on a level a whole effect
  covers, and on the overworld. Said `classes.ground_defiled` or `level_defiled`. Consecrate
  lifts what it laid as any unholy room or level.
- **Order**: Consecrate lifts unholy ground first, the altar on the next use; Defile takes an
  altar first, the ground only where there is none.
- **No softlock** (§6 of `docs/design/defile.md`): the win condition needs no townsfolk (the
  owner, 2026-11-29); the player could already kill or outrage every one of them.
- **The cast** (`World::cast_rite`): refused free off its side, then with nothing to do
  (`classes.nothing_to_consecrate`, `nothing_to_defile`), both before the mana; then paid
  (`World::pay_cast`: a fizzle stops it there, its mana and time spent), the spell's cast line
  said, and the rite done at once; the spell's casts are its time, one action, never broken off.

Tests: `world/classes/rite_tests.rs` (the altar, the side, a wizard casting it), `world/classes/rite_town_tests.rs` (the town),
`world/classes/defile_ground_tests.rs` (the ground), `world/classes/consecrate_tests.rs`,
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
Old Scales are the other. That is why heresy is between the two sides only. **This shows nowhere** (the owner): no player text, wiki page, dialogue,
book, item or altar description, faith name, or line of data says or hints that the wicked gods
are one, or that the two powers exist. The wiki states the rule as a rule and gives no reason;
the in-world reason stays what each people believes. A reviewer refuses text that leaks it.

### Gifts

#3115, slice S1 of `docs/design/class-priest-paladin.md` (§3), `world/faith/gifts.rs`. A faith's
`gifts` are talents its god gives the player of that faith, open to every class: the smallest
form, one field and one hook.

- **The hooks**: `World::set_piety` (`piety.rs`), on a rise into another band of the player's own
  faith, the dev action `piety:N` (`set_piety_dev`, so a replay reaches them), taking up a faith
  (`World::convert`, so a gift at `heard` comes on acceptance), and a class's starting faith
  (`World::begin`, unannounced) call `World::give_gifts(faith, reached)`: each gift of the band reached or a lower one that the
  player does not hold is taken as a pick is (`class::hand_out`, then `take_up_skills`) and said
  with the class's line (`classes.gain_talent`, "You gain Smite.") as a note after the band's.
- **Kept**: a fall takes no gift back; nothing given is ever taken (`spec/12-character.md`).
- **Sided**: a gift's talent keeps its `side`; off that side it is held but dormant
  (`TalentDef::held_for`), and its line is not said.
- **The talents** are `granted` (no pick list offers them) and in the class tree, named by no
  class table: the warrior's parked form (`docs/design/class-warrior.md` §5).

## Shown

No creation step (#2566): the summary's Faith line after Alignment (`ui/chargen_screen.rs`;
left out for content without faiths), the character screen's
`Faith` row after Alignment (`ui/character_screen.rs`), the `stats` dump's `Faith the Mynster`,
JSON `faith: "mynster"`, and the `progress` dev layer's prayer row (`faith mynster`). Text
snapshots: `class-screen-goblin`, `character-summary`, `character-screen`.

## Tests

`content/faith_tests.rs` (the faiths in order with their faces, sides, and glows; a `side` of
its own; the loader's
refusals of faiths and races; no faiths, no race may name one; `a_gift_names_a_granted_talent`), `world/faith/gifts_tests.rs` (a gift given on a rise and by `piety:N`, kept on a fall; the
Howl's Rage on taking it up, its favoured stage, an elf taken in), `world/character/character_tests.rs`
(`a_berserker_starts_in_the_howl_with_rage`), `character.rs`
(`a_goblin_may_be_a_priest`, `a_start_carries_no_faith`;
`specs_parse_and_print_as_race_gender_class`: a fourth word refused), `ui/chargen_screen.rs`
(`goblins_and_lizardfolk_are_offered_the_priest`), the dump
test `stats_show_the_players_scores_and_actors_show_everyones`. Altars: `content/altar_tests.rs`
(the kinds, faces, and weights load, the altar table (every faith alike by default, a fixed
faith alone in its kind, one roll read in order), the legend's and the rooms' records and their
refusals (an unnamed hallowed or unhallowed altar among them), a bare altar refused in a
campaign), `mapgen/altar_tests.rs` (generated records by the weights and every faith's light,
all thirteen faiths over the seeds, a dungeon's own weights and `altar_faith`),
`world/faith/altar_tests.rs` (own and home by faith in each faith's words, the half price,
another faith's altar of one's side refused free, the Big Ones only at their own and at the
plain price, the Frogs refused at their own, the Frogs refused at a living altar and the Frogs
and the faithless gambling at an old one, the standing at one's own altar (worship, not silence), a
spent altar, the menu's name and `pray_place`),
`world/faith/convert_tests.rs` (#2810: no faith and no piety at the start for a class without a starting faith, the
faithless prayer refused free, taking up an open faith at its altar for a cast's time and
nothing else, then the faithful's prayer; no head start; a closed faith refused free; the crude
altar's face; the faith-bound gifts refused free until a faith; the replay),
`world/faith/worship_tests.rs` (worship: `docs/dev/prayer.md` "Tests"), `world/faith/heresy_tests.rs`
(the 300 down to 0 and never below, 200 strain and one roll in the strain's tier, the alignment
deed once a prayer, no conversion while regard is left, conversion at 0 and from below with the
new table judging the next deed, none for the dead, none at an unnamed altar or for a paladin,
never refused free, no roll on a fall into Shunned), `world/fixtures/outcome_tests.rs` (the gamble: no lean, no deed, Pious changes
nothing), `ui/look.rs`
(`an_altar_says_its_kind_or_its_church_and_a_spent_one_what_it_is`), `ui/step_dialogs.rs`
(`an_altar_never_asks_and_a_spent_one_offers_nothing`).
