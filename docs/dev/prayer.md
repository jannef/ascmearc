# Prayer

One Pray for everyone with a faith (#2179, slice S2 of `docs/design/prayer.md` §11.1; paid in
piety and tired by the strain since slice T2 of `docs/design/prayer-streamlined.md`, #2204):
the Faith group's ability answers what ails the player most among the uses they hold. What they
hold is the **band of favour** of their standing with their god (slice T3, the design §2.3),
the same for everyone: the priest's eight prayer talents of #883 are gone, and the priest gets
nothing in their place. Who answers is the player's faith's face (`docs/dev/faith.md`); the dark face's
twists (§6.2) and Communion with the dark (§6.3) came with #884; Sanctuary (§6.4, #885), the
priest's 50, is hallowed ground: `docs/dev/special-rooms.md` "Hallowed ground". On or beside an
altar the same ability prays at the altar instead: the prayer below at an altar of the
player's own faith, heresy at the other side's, refused at another faith's (#2808) (`world/faith/heresy.rs`, T4), the gamble at an old
one (`world/faith/altar.rs`, `docs/dev/faith.md` "Praying at an altar" and "Heresy").

## Modules

| Module | What it holds |
|---|---|
| `content/prayer.rs` | `PrayerRules` (`Content::prayer()`), parsed from `data/prayer.toml`: `strain`, `decay`, `patience` (`asks_too_much`), `price` (`Price { least, percent }`, `Price::at(piety)`), `place` (`PrayerPlace { own }`), `wrath` (`WrathTiers { moderate, great }`, `tier(strain)`), the `release` statuses, `heresy_strain`, `favour` (`Favour`: `standing`, `uses`, `answers`, `all`, `title`, `description`; `band(standing)`, the lowest for a standing not answered; `held(standing) -> Prayer`: the uses of the band and every band below, its `answers` and `all`, `answers_to`), each face's `pray`/`nothing`/`unheard`/`stranger`/`weary`/`heresy`/`taken`/`near`/`forsake`/`tired`/`worship`/`worship_full`/`worship_today`/`worship_here`/`sacrifice`/`sacrifice_great`/`spurned`/`offerings_here` lines, and the uses in priority order with their words; `PrayerUse` (the closed list: disease, poison, wounds, release, mana, hunger, restoration, curse, identify), `Face` (holy, dark, alien; `ALL`), `Faced`, `Standing` (`answers`: heard or better); `check_wrath`, after the outcome tables (`DIVINE_WRATH`, `Content::divine_wrath()`). Optional: without the file every prayer is refused. |
| `content/faith.rs` | A faith's `face`, `answers`, `listens` (`FaithDef::hears_anywhere`), and its own words: `FaithWords` (`[faith.words]`: `pray`, `nothing`, `unheard`, `stranger`, `weary`, `heresy`, `taken`, `near`, `forsake`, `tired`, `worship`, `worship_full`, `worship_today`, `worship_here`, `sacrifice`, `sacrifice_great`, `spurned`, `offerings_here`, `silent`) and `uses` (`[faith.use]`) |
| `ability.rs` | `Ability::Pray`, `Source::Faith` (the Faith group, between Class and Spells): had while the game has faiths; `unavailable` greys it without a faith (`Unavailable::Faithless`) or with one that does not hear anywhere (`Unanswered`, said in the faith's `silent` words), besides what blocks a cast. |
| `world/faith/pray.rs` | `Strain` (saved in `Progress::prayer`), `Actor::prayer_face`, `held_prayer(content, actor, piety)` (the band of favour of the standing with the actor's faith, wherever it is heard), `prayer_title` (the band's title by the face, and the band; `None` for a faith that does not hear anywhere), `World::pray_action` (`Action::Pray`: the altar on or beside, else the prayer), `Hearer` (whose words, which face, whose standing is asked and whose regard pays, the place's percent of the price, whether the place takes worship) and `World::pray_to` (one prayer, `Prayed`), `prayer_price`, `World::strain_now`, `World::prayer_line`/`prayer_use_line` (the faith's words, else the face's), the problems (`ails`), the fixes (`answer_prayer`, which calls the dark face's twists), `World::prayer_state` (dev). |
| `world/faith/worship.rs` | Worship (below): `Worshipped { at, count }` (saved in `Progress::worship`; `today(now)`, the count since the last dawn), `World::takes_worship(hearer)`, `World::worship(hearer)`. |
| `world/faith/sacrifice.rs` | Sacrifice (below): `World::sacrifice(at, hearer, events)` (step 1 at an altar, before `pray_to`), `judge` and `judge_living` (an offence row, else an offering row; no unique, no quest object), `World::altar_victim` (the living creature a god may take) and `World::helpless`, `slay_on_altar`, `offerings_lie` (Pray's `offerings_here` clause, for the perception). |
| `world/faith/wrath.rs` | Divine wrath, the one source of divine punishment: `Trigger` (`Weary`, keyed `weary`; `Heresy`, keyed `heresy`; `Rite`, keyed `rite`, the rite's priced rows, `docs/dev/faith.md` "The rite"; `Offence`, keyed `offence`, an offering that offends, "Sacrifice") and `World::divine_wrath(trigger, line, least, events)` (below). |
| `world/faith/standing.rs` | The seam: `World::standing(faith) -> Standing` (below). |
| `world/faith/piety.rs` | `World::piety_score(faith)` and `World::pay_piety(faith, price)`: the price taken as a deed's worth is (`docs/dev/piety.md`). |
| `world/faith/dark_face.rs` | The dark face's twists: `nearest_seen`, `pass_on_diseases`, `pass_on_poison`, `turn_hexes_back`; Communion: `World::communes` (the talent and the Dark face) and `communing_here` (and an unholy effect where the player stands). |
| `world/fixtures/rooms.rs` | `World::dwell`, the room status's one place: an unholy effect's status skips an actor that `communes`. |
| `perception/truth.rs` | `PerceptionView::ability_name` / `ability_description`: away from an altar, Pray by its band of favour's title as the face gives it (`Bede`/`Mutter` at Heard and below) and that band's description (the abilities menu, the `abilities` dump); `pray_description`, the same description as a line of data (`prayer:favour.<standing>.description`), which the abilities menu shows in the player's language (beside an altar of the other side, the `forsake` warning alone, `docs/dev/faith.md` "Praying at an altar"); beside an old altar, plain Pray, greyed only by what blocks the gamble; beside a living one, the title, greyed by `living_refusal`. Pray is never in the Here group. `pray_tired`: the faith's (else the face's) `tired` clause while the strain is above the patience; the abilities menu adds it after `pray_clause` (`ui/abilities_screen.rs::describe`). |

## Data

`assets/data/prayer.toml` (the numbers the wiki states; hidden in the game): `strain = 100`,
`decay = "5m"`, `patience = 200`, `price = { least = 50, percent = 5 }`, the `release` list,
`[[favour]]` (one band per answered standing, `heard` first: `standing`, `uses` added to the
bands below, `answers` (default 1), `all`, `title = { holy, dark }`, `description`; heard wounds,
Bede/Mutter; favoured hunger, disease, poison, Orison/Whisper; blessed release, curse,
Prayer/Invocation; exalted mana, restoration, identify, 2 answers, Litany/Rite; chosen `all`,
Miracle), `[place] own = 50`, `[wrath] moderate = 401, great = 601`, `[words]` (the faces' fallbacks), and
the uses. `assets/data/outcomes/divine_wrath.toml`: an outcome table (`content/outcome.rs`) of
banes alone, `kinds = { bane = 100 }`, `exhaust = 0`, seventeen rows over the three tiers (each
tier's weights summing to 100). The priest's table (`classes/03-priest.toml`) holds no prayer:
only `communion` (9, Communion with the dark: `{ kind = "communion" }`, beside Consecrate)
touches it. Each faith file may say any line its own way (`[faith.words]`, `[faith.use]`;
`faiths/README.toml`); the Frogs Beyond and the Big Ones say `silent`. Load checks
(well-formedness only, #1205): `decay` a duration, `price.percent` 0 to 100, `place.own` 1 to
100, `wrath.moderate` below `wrath.great`, the release statuses known and none the diseases'
status or a status a resource brings (each lasts exactly while its disease or pool does), each
use at most once (a second's words would never be read), the bands of favour exactly the
answered standings in order (`heard` to `chosen`), each answering at least one problem (`answers`
1 or more, or `all`); the wrath table there whenever the
prayer is, banes alone, never spent, none with `explode` or `becomes` (it lands where the player
stands, altar or not), and every tier with a row. A use left out of the list is never answered.
There is no `prayer` talent effect: a talent file that names one is refused as an unknown kind.

## Who answers (`world/faith/standing.rs`)

- **The face** (`Actor::prayer_face`) is the faith's: holy, dark, alien, or none (no faith, or a
  faith with no face; at its own altar such a faith is answered in the altar kind's face, the
  crude altar's alien one for the Big Ones, `docs/dev/faith.md` "Altars"). The alien face says
  its own words and answers with the plain fixes: no twist. The band no longer picks it: a Callous Mynster priest is the holy face's.
- **The standing** (`World::standing`) is the one place prayer asks a god's opinion: the band of
  the player's piety with the faith (`docs/dev/piety.md`), `Heard` without `data/piety.toml` or
  for a faith that notices nothing. A prayer is answered at `Heard` or better
  (`Standing::answers`, a piety of 0 or more); below it the god is silent. The alignment band
  does not reach it (only deeds, prayer's price, and heresy move piety). A heretic prayer asks
  no standing: it is never refused for one (`docs/dev/faith.md` "Heresy").

## The rule (`World::pray_action`)

On or beside an altar with a record (`World::prayer_altar`) it is the altar's prayer
(`docs/dev/faith.md` "Praying at an altar"). Anywhere else:

1. Refused, no time and nothing taken: what `Ability::Pray.unavailable` says (no faith, "you
   have no god yet": everyone starts faithless and takes up a faith at an altar, #2810,
   `docs/dev/faith.md` "Taking up a faith"; a faith that does not hear anywhere, its `silent` words; Raging, Silenced);
   no `prayer.toml` or nothing held ("You have nothing to pray for."); no problem among the uses
   held (the `nothing` line).
2. **Held** (`held_prayer`): the band of favour of the player's standing with their faith
   (`PrayerRules::held`): its uses and those of every band below, its `answers`, its `all`; for a
   standing not answered (Unheard, Shunned), `heard`'s, so a silent god's prayer is refused free
   or unheard by what Heard would mend. The same for every class.
3. The problems, in the file's order, each only if its use is held (or `all`): disease, a disease
   **showing** (`Infection::shown`; a brewing one alone is no problem, so praying tells nothing
   of one); poison, Poisoned; wounds, Bleeding or `hp < max_hp`; release, any status of the list;
   mana, `mana < max_mana`; hunger, `Hunger::Hungry` or worse; restoration, stat damage or a
   drained point; curse, `World::cursed_worn() > 0`; identify, `World::unidentified()` not empty.
4. **Worship** (below), where the hearer takes it, when step 3 found nothing or the standing
   asked is below `Heard`: in place of the free refusal of step 1 and the silence of step 5.
5. Not heard (the standing asked below `Heard`): the `unheard` line, a cast's time
   (`price_of(Cast)`), no price, no strain, no draw.
6. **Answered, always**, a cast's time: the `pray` line, then the first `answers` problems (all of
   them with `all`), each fixed and said in its use's line: disease, `end_disease` for every
   infection, brewing ones too; poison and bleeding, the statuses removed and `ended`; wounds,
   `hp = max_hp`; release, every listed status ended (as Stillness ends its); mana, `mana =
   max_mana`; hunger, nutrition up to `states.satiated` (never down); restoration, `World::mend`
   (the temple's: `StatDamage::mend_all`, `restore_drained`); curse, `World::decurse` (the
   temple's: every bound thing worn or wielded off and at the player's feet, still cursed, each
   said; the pack untouched); identify, `World::identify` on every stack of
   `World::unidentified` (the temple's, each named). The curse and identify lines are said before
   their fixes (which name each thing), the others after. With `all`, every resource pool
   held fills to `World::resource_max`. The `Status`-ended and `Disease`-recovered events the
   fixes raise are dropped: the prayer's line covers them (a status that `follows` still begins).
7. **The price** (`prayer_price`), of the piety the prayer found: `Price::at(piety)` (`least`, or
   `percent` of it rounded down, whichever is more), times the place's percent rounded up
   (`Hearer::percent`: 100 away from an altar, `[place] own` at an altar of the player's own faith, but 100 for a faith heard only at its altars, the Big Ones;
   for one who `communing_here()`, no more than `own`), taken by `World::pay_piety`: whole, below
   0 too, stopped only at the normal range's end; the band crossed says its note
   (`docs/dev/piety.md`). Then the strain becomes the strain found plus `strain`, at the current
   time and pace.
8. **Asking too much**: when the strain the prayer found was above `patience`, the face's (or the
   faith's) `weary` line and `World::divine_wrath(Trigger::Weary)`.
9. Nothing trains (no stat mark, no caster style), and no alignment moves.

Every line is the faith's own if its file says one (`faith:<id>.words.<field>`,
`faith:<id>.use.<use>`), else the face's (`prayer:words.<face>.<field>`,
`prayer:use.<id>.<face>`): lines of data (`docs/dev/localization.md` "Lines of data").

## Divine wrath (`world/faith/wrath.rs`)

The one source of divine punishment: whatever angers a god calls `World::divine_wrath(trigger,
line, least, events)`, and nothing punishes in a god's name any other way. Its triggers are
`Trigger::Weary` (step 7 above, key `weary`), `Trigger::Heresy` (every prayer at the other
side's altar, key `heresy`, the forsaken faith's `heresy` line: `docs/dev/faith.md` "Heresy"), and
`Trigger::Rite` (the rite's priced rows, which first add their own strain through
`World::raise_strain`, `docs/dev/faith.md` "The rite"), and `Trigger::Offence` (an offering that
offends, key `offence`, "Sacrifice" below); a later one adds a `Trigger` variant
with its key and calls the same function with its own line. The function: nothing without the prayer's rules or the table;
the tier is `WrathTiers::tier(strain_now())`, the strain after the act has added its own, never
below `least` (an offence's `least_wrath`; `OutcomeTier::Minor` from every other caller); the
row is one draw by weight among the tier's rows of the table, from the keyed stream
`wrath/<key>/<n>` (`<n>` = `Progress::wrath`, the run's count of wrath rolls, which the roll
raises before drawing); `line` is said, then the outcome befalls the player where they stand
(`World::befall` at the player's cell: a `summon` near `feature` comes beside them), with
whatever the outcome itself draws.

## The dark face (`world/faith/dark_face.rs`)

Every dark-face faith answers the same problems in the same order, each fix with a twist after
it (no draw of its own but a passed-on disease's incubation, `World::infect`'s roll):

| Use | Twist |
|---|---|
| disease | every infection cured (brewing ones too) is caught by the **nearest creature the player sees** (`nearest_seen`: on the current level, `Perception::sees_actors_at`, the least `dist2`, the lowest `ActorId` on a tie) through `World::infect` (no check: it incubates), `by` the player; one immune to the diseases' status by its type takes none; none seen, nothing more |
| poison | the Poisoned effect cured is laid on that creature at its degrees through `World::afflict` (`by` the player: immunity and resistance apply; a death of it is the player's kill) |
| release | each effect ended whose `by` is a creature (not the player) the player sees on the level is laid on it at its degrees, `by` the player; a hold (`StatusDef::hold`) lays Webbed instead |
| hunger | fed to `states.bloated − 1` (one short of Bloated), not `states.satiated` |
| wounds, mana, restoration | the words alone |

The use lines of `prayer.toml` say the twists ("The sickness leaves you, and finds another.");
the creatures' statuses begin silently (only the player's are told). Nothing here is a blow: no
stance changes, no alignment moves (a kill is judged as any kill of the player's).

## Worship (`world/faith/worship.rs`)

K1 of `docs/design/sacrifice.md` (§2.1 step 3, §2.5; #2207). `Hearer::worships` is set at an
`Own` living altar (`altar.rs`: the player's own faith's) and away from one for a player `communing_here()`;
`takes_worship` also asks `piety.toml`'s `[worship]` and a table for the faith asked. Such a
prayer with no problem among the uses held, or to a standing below `Heard` whatever ails the
player, is worship: a cast's time; the `worship` line; then, by the score with the faith asked
(`piety_score`) and the count of worships since the last dawn (`Worshipped::today`: 0 once
`at.next_at(DAWN) <= now`, 06:00), the first that applies: at `cap` or above, the
`worship_full` line; `daily` counted today, the `worship_today` line; else `piety` added, never
past `cap` (`please_god`, so a band crossed says its note), and `Progress::worship` written
(`at` now, the day's count plus one). It works from any depth below the cap. No price, no
strain, no wrath, no draw, no alignment. Every other place is unchanged: the free refusal and
the silence away from these, heresy at the other side's altar, the refusal at another faith's (#2808), the gamble at an old one.

Pray's description beside an altar of the player's own faith ends with `worship_here` in place of
`near` while their god (with a table, and `[worship]` in the rules) does not hear them
(`PerceptionView::pray_place`): the standing is felt. Whether something ails them is not asked
there, since the curse use reads what the player may not know.

## Sacrifice (`world/faith/sacrifice.rs`)

K2 and K3 of `docs/design/sacrifice.md` (§2.1 step 1, §2.2 to §2.4; #2207). `pray_at_altar`
builds the `Hearer` of an `Own` living altar (after `living_refusal`), then asks
`World::sacrifice(at, hearer, events)` before `pray_to`: so the design's step 1 comes before the prayer
and the worship as built, at any standing and whatever ails the player. Communion's prayer
(`World::prayer`, away from an altar), heresy, and the gamble never reach it, and touch nothing
on the altar. Each stack on the altar's cell (`LevelState::objects_at`) that is neither
`Stack::is_unique` nor among `World::quest_objects` (the item-damage guard's set: no softlocking
the win) is judged by the faith's table (`PietyRules::table`, `content/offering.rs`): it
**offends** when `Offences::for_stack` matches it, else it is **wanted** when
`Offerings::for_stack` does with a worth above 0 (its object's row, else a corpse's by its
creature's tags, the greatest of them and `"any"`, else its class's, never a corpse by its class).
The **living**: `World::altar_victim` is the creature on the altar's cell, not the player, not in
the retinue, the player's ally (`Ally::master`) or `World::helpless` (asleep, `off_guard`, or a
status blocking `Step`: held, webbed, pinned), and never summoned (`AllySource::Summoned`, a
`summoner`, `risen`), a unique, a named one (`Actor::npc`), an escort, or a target dummy; it is
judged by `for_living` the same way (a god with no `living` row ignores it; the loader allows
`living` offerings only on the wicked side). Nothing wanted and nothing offensive: `None`, and
the prayer or worship goes ahead with the pile untouched. Else, a cast's time: the wanted and
offensive stacks leave the pile (`LevelState::set_pile`, the rest in order); a creature taken is
slain (`slay_on_altar`: the `fixtures.altar_slay` line, then `World::dies` with the player as
killer, so the kill's experience, deeds, alignment, and quest tally are as any kill's; the
corpse it left, the one of its corpse object died this moment, is taken off the pile, and what
it carried stays on the altar). **An offence**: the strain raised by the gravest offence's
`strain` (`Offence`'s order: strain, then least) through `raise_strain`, then
`divine_wrath(Trigger::Offence, the "offended" line, its least)`; nothing bought, nothing eased,
no other line. **Else** the worth summed as `SacrificeRules::worth` (hundredths of a gold coin: a
`coins` coin at its rate, rounded down per stack, a corpse `corpse` gold × its creature's
`level`, anything else `Stack::value` × 100; a creature `living_worth`, `living` gold × its
type's `level`) times the row's percent, and
`SacrificeRules::piety` (a point per `gold`, rounded down, at most `normal`) added through
`please_god` (so stopped at the range and a band crossed says its note); the strain eased by
`eased` (`ease` percent of the nominal gain, even where the range stopped it) through
`ease_strain`. The lines: `sacrifice`, or `sacrifice_great` from `great` piety; then `spurned` if
anything was left. No price, no strain added, no wrath, no draw, no alignment, nothing
identified. `Stack::value` prices a copper coin at 0 (its object's `value`: junk to shops), so
`[sacrifice] coins` gives the face value of coins other than the gold coin (10 copper to a gold).

Pray's description beside an altar of the player's own faith ends with `offerings_here` in place of
`near` and `worship_here` while the pile as the player knows it (`PerceptionView::objects`)
holds something wanted or offensive, or an ally of theirs they see on the altar (not a summoned
one, `PerceptionView::altar_ally`) is wanted or offensive (`offerings_lie`, the quests read from
the perception's `quests`). A helpless foe there is not told: whether it sleeps is not always
known. An offence reads as an offering: the creed and the wiki say what offends.

## Communion with the dark

`FaithEffect::Communion` → `FaithMods::communion`. `World::communes(id)`: the actor holds it and
its prayer face is Dark (by its faith, whatever its band: a Neutral priestess of the Weaver
communes). Two reads, each where an unholy effect (`RoomEffectDef::unholy`: cursed, draining,
haunted; a room's or the level's) lies at the actor's cell:

- The prayer: `communing_here()` → the price at no more than `[place] own` percent, as at an
  altar of the player's own faith (step 7); the strain as anywhere; and worship (above), as at an
  altar of the player's own faith.
- `World::dwell`: an unholy effect's `status` (the draining room's Ebbing) is not laid on one that
  communes; a holy effect's status still is.

A priest of a holy faith holds the talent and it does nothing.

## What items do to the strain

Two uniques (docs/dev/magic-items.md "Unique items"), the only things besides time and prayer that
move it:

- **Scrift's Shrive** (#2111, `world/combat/shrive.rs`): a blow of the weapon that hits takes
  its `per_hit` off (a critical its `per_crit`; a kill of the undead or a `fiend`-tagged creature
  all of it) through `World::ease_strain`, which writes `value = now − amount` (never below 0)
  at the current time. Nothing without strain.
- **Swīge's `strain_decay`** (#2112): `Strain::pace`, saved and left out while `None` (100).
  `World::keep_strain_pace`, once a turn from `run_turn` (beside `allies_lapse`), compares it
  with the fastest `strain_decay` the player wears (`World::strain_pace`) and, when it differs,
  writes the strain down as it stands (`value = now`, `at` = now) with the new pace, so time
  before the change counts at the old pace (up to a turn late). A prayer writes the current
  pace too. A run without such a unique never writes it, and saves and hashes as before.

Tests: `world/combat/shrive_tests.rs`, `world/magic/hush_tests.rs` (the pace).

## Saved state, determinism

`Progress::prayer: Option<Strain { value, at, pace }>`, left out until the first answered
prayer; `Progress::worship: Option<Worshipped { at, count }>`, left out until the first worship
that counts; `Progress::wrath: u32`, the count of wrath rolls, left out while 0 (a run that never
prays saves and hashes as before). The strain is a function of `GameTime`, so however time is
cut it passes the same. A heretic prayer adds `heresy_strain` to it. Draws: none for a prayer
unless it brings wrath, then one keyed `wrath/weary/<n>` (a heretic prayer's always,
`wrath/heresy/<n>`) plus the outcome's own (`outcome/line/player` for a row of several lines, and
whatever its hooks roll). Replays: `pray`.

## Dumps

`abilities`: `Bede (faith): nothing` (the face's title of the band of favour: `Orison (faith)`
for anyone Favoured). `progress` (dev): `prayer strain 180 (tired), face holy, faith mynster,
heard, answers 1, uses wounds, hunger` (`(tired)` while above the patience); the piety row
shows the price paid. JSON with `--state`: `prayer: { strain, tired, face, standing, uses,
answers }` (`answers` null with `all`), and `state.progress.wrath`.

## Wiki, probe

`wiki/src/prayer.md` (#886) states the numbers exactly from `xtask/src/wiki/prayer.rs`:
`prayer-price` (the price, the usual range's price, the place's share, Communion, the gate),
`prayer-strain` (the strain a prayer adds, its pace and how long one prayer's takes to pass, the
patience), `prayer-wrath` (the first to seventh prayer in a row: the strain each finds and
leaves, and the wrath's tier; the tiers' edges), `prayer-uses` (the file's order, each use's
problem and each face's fixes in the rules' words (the crude altar's alien face beside the two), `use_text` the one `match` on `PrayerUse`,
the lines, and the lowest standing that holds it), `prayer-favour` (the bands of favour: each
standing's piety, what it adds, its answers, its names), and `prayer-rites` (the class that
communes with the dark: its Consecrate, Communion, and Sanctuary with their bands
and numbers); and from `xtask/src/wiki/outcomes.rs::divine_wrath`, `divine-wrath` (every row
by tier: its chance in its tier, what it does, its lines; each row anchored `wrath-ID`). A use's
row anchors as `prayer-ID` (`text::Term::PrayerUse`). The worked example "a new
convert's first prayers" is `xtask/src/wiki/examples.rs::prayer_a_new_converts_first_prayers`. Worship's numbers
are `wiki/src/piety.md`'s `piety-worship` (`xtask/src/wiki/piety.rs::piety_worship`), its
example "a warrior who worships" `examples.rs::piety_a_warrior_who_worships`. The offerings are
`wiki/src/altars-forges-springs.md`'s `offerings` (every god's merged rows by share), `offences`
(every god's merged offences, strain and least wrath), and
`offerings-rates` (`[sacrifice]`), from `xtask/src/wiki/offerings.rs`, its example "a dwarf's
offering" `examples.rs::altars_a_dwarfs_offering`.

## Tests

`world/faith/pray_tests.rs`: a priest's Orison heals for a cast's time, draws nothing, adds 100
strain and costs 50; answered at 0 and not at −1 (unheard: nothing taken, no strain, no draw);
the price at 0 and 1000 (50 both); the purse emptied by the answered prayer and the next
unheard; three quick prayers with no draw, then the god tired (the `tired` clause, the dump's
`(tired)`), and rested not; the strain's pace (5 minutes a point, Swīge's twice as fast) however
time is cut; the free refusal; the faithless and the Frogs refused free, the Big Ones away from
an altar; each use at its standing; the priority order; a brewing disease alone; two answers at
Exalted, all and every pool at Chosen; a warrior holding what a priest holds; the face from the faith (a Callous Mynster priest heard by the holy
face); a god that does not hear the player; the faiths' own words; a silenced priest; save and
replay. `world/faith/favour_tests.rs`: each standing's name for both faces and every class; a
use above the standing refused free; the curse use dropping exactly what `World::decurse` drops,
the pack's cursed ring kept, its lines in order; the identify use naming what the temple's
service names; both last in the order; a talent file with a `prayer` effect refused.
`world/faith/wrath_tests.rs`: the fourth quick prayer answered at its usual price, then
one roll (the `weary` line, the mirrored row); the tier at 400, 401, 600, and 601; a prayer at
the patience and an unheard one roll nothing; the count saved, and a second run the same.
`world/faith/dark_face_tests.rs`: the plague passed to the nearest seen creature (brewing ones
too), the holy face passing nothing on, the poison at its degrees and an immune skeleton taking
none, a hex turned on its seen caster and not an unseen one, a holder webbed, the brim;
Communion by face: half the price in a cursed room (and the whole price for the holy face), no
Ebbing in a draining one; worship in communion and not outside it.
`world/faith/worship_tests.rs`: nothing to mend at one's altar is worship, free of price and
strain, in each face's words; an ailment the standing mends is the prayer; the cap (at 99, at
100 and above, the hint); once a day and again after the dawn; worship for an Unheard god with an
ailment and from −1000; nothing changed away from an altar, at the other side's or an old one;
the Big Ones at their own altar; Pray's `worship_here`; the day saved.
`world/faith/sacrifice_tests.rs`: gold at face value and the glad line, copper at its rate (a
shop's 0), the offering before an ailment and the worship, a class row at a stack's value and a
faith's row over its side's, unwanted things left (only them: the worship), a unique and a
quest's object never taken, the strain eased and stopped at 0, piety at 1000, an Unheard god
taking it, nothing at the other side's or an old altar, the Big Ones at their own, Pray's
`offerings_here`, save. `world/faith/sacrifice_living_tests.rs`: a corpse by its creature's
level and a faith's 0 over its side's; an ally slain with no corpse, the kill the player's, what
it carried left; a sleeping foe taken, an awake one not; the summoned, the unique, and the
Light's god leaving a creature be; an offence spoiling the offering, its strain once (the
gravest), one wrath roll; the tier by the strain and never below `least_wrath`; a living spider
at the Weaver's; Pray's clause for an offence and an ally. `content/offering.rs`: rows merged,
corpses and the living by their tags, bad rows refused (the living off the wicked side too).
`world/faith/altar_tests.rs`: the half price at an altar of one's
side, a home altar too. `content/prayer.rs`: every number of the file, the price's least or
percent, the tiers by strain, every wrath row loaded and none touching an altar, a bad file and
a bad wrath table refused, the rite's standing (`[rite]`, answered where a prayer is),
none optional, each standing's uses, answers, and names. `world/magic/caster_tests.rs`: the
priest's table, without the eight. `world/fixtures/curse_tests.rs`: Consecrate answers a god who
hears the player, whatever the band (`docs/dev/faith.md` "The rite").
