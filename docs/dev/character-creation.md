# Character creation

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/12-character.md. Keep it current with the code, as CLAUDE.md says.

Character creation (M15) lives in `ascmearc-core/src/character.rs`:
`CharacterSpec` (race id, `Gender`, class id; `FromStr`/`Display` as `dwarf,female,warrior`;
serialized as `{race, gender, class}`) and `CharacterSpec::start(content, seed, start_date)` →
`Start` (starting `Stats`, the race's vision, and a `Character`: the spec, `raised` (the stat the
gender raised: male Strength, female Dexterity, other `other_stat(seed)` from the
`character/gender` stream), `born` (`BirthDate { year: i64, month, day }`: age uniform in the
race's `age` range and birthday from `character/birth/<race>`, counted back from the start date
with `BirthDate::counted_back`; `age_on(date)`), and `sign` (`content::Sign { animal, element }`,
the birth year's)). Scores: 10 + race + gender + class + animal + element, clamped to 1..=40;
potentials `base_potential` + the race's, then multiplied by the race's `potential_percent` for
the stat (`RaceDef::potential_of`, the one rule, which the wiki's `potentials.md` table reads too:
rounded to the nearest, a half up, clamped to 1..=40), never below the score. Flags for rules:
`Character::born_of_element("fire")`, `born_in_year_of("manticore")`. Content:
`data/races.toml` (`content/race.rs`: `Races` with `base_potential`, `RaceDef` with `vision`,
`age`, `stats`, `potential`, `potential_percent`, `marks_percent`, `skill_marks_percent` (a
race's growth, percents 1..=1000 per stat or race-wide, default 100; the marks ones are applied in
play, docs/dev/stats.md and skills.md; the wiki table `race-growth.md`), `hp`, `mana` (a character's alone: a class adds none, #2807), `natural`, `resist`, `light_blind`, `disease_check`,
`eats_rotten`, `alignment`, `rolls`), `data/classes/` (`content/class.rs`:
`ClassDef` with `stats`, `alignment`, `known_for`, `optional_skills` (#662, rolled from
their own stream `character/optional-skills/<spec>`, so adding or changing one moves no other
roll; a race's `optional_skills`, #682, come after the class's from the same stream;
`docs/dev/skills.md`; `skill_choice`, #1406, `ClassDef::skill_choice`: one of its skills
picked uniformly, then its dice, from the stream `character/skill-choice/<spec>` after the
optional skills, so nothing else moves; the loader refuses an unknown skill, one of the class's
`skills`, one named twice, or fewer than two; only the commoner has one, the four professions
(`data/recipes/`) at `2d4+4`, its optional Metalcraft and Woodcraft dropped, its Mining kept;
like an optional skill it gets no class bonus on a level-up roll; Decipher script, the one way to learn from a grimoire since #1270,
`docs/dev/spells.md` "Learning": wizard, witch, priest, druid `2d6+10` in `skills`, bard,
paladin, ranger `2d4+4`, aristocrat `{ chance = 35, dice = "2d4+4" }`, ascetic `{ chance = 20,
dice = "2d4" }`, and merchant `{ chance = 25, dice = "2d4" }` in `optional_skills`; Spellcraft,
which only casting trains, keeps the dice it had, #987; the school skills (`docs/dev/skills.md`
"School skills"), by the spell difficulty design §8: the class's Spellcraft dice for its main
schools, one step lower (`2d6+10` → `2d4+4` → `2d4`) for the rest; no `affinity`, which the
loader refuses; the wizard's two schools by its raced row and `school_dice`, #3113: the school
of its race's spell by `ClassDef::school`, rolled from the stream `character/school/<spec>`
after the skill choice and added to the class's `skills`, so its Evocation is rolled twice when
its spell is Evocation; the bard's one school the same way, #3135, its `school_dice` its
Spellcraft dice `2d4+4` and no school in its `skills`; a level-up roll on that school counts as one of the class's skills),
and the level table's
`abilities` (`docs/dev/progression.md` "Class tables"; level 1's are given
in `start_run`); no `hp`, `mana`, `experience`, `rolls`, or `bonus_talents`, which the loader
refuses (#2807); one file per class, `NN-id.toml` in the order offered; `Start::hp` and
`Start::mana` are the race's, and `Start::alignment` the
sum of their `alignment`s and the birth animal's, the starting score, `docs/dev/alignment.md`),
and `data/horoscope.toml` (`content/horoscope.rs`: `Horoscope` with `anchor_year`, `animals`,
`elements`, `sign_of_year`, `great_cycle` (60), `name` ("Fire Manticore"), `alignment(sign)`
(the animal's nudge to the starting score, #272)); all optional.
Adjustments are `PerStat<Dice>` (`stats::adjustments`, 0 for a stat not named; `stats::roll`
rolls them in stat order, and every score is kept within 1 to 40) and are rolled from `character/rolls/<spec>` in a fixed
order (race, class, animal, element, race potentials): **adding a die to data changes later
rolls** of every character with that race or class. `Dice` (`ascmearc-core/src/dice.rs`) is the
one dice type (parse `2d3+1`/`-1d2`/`+2`, `Display`, `min`/`max`, `roll(&mut Rng)`); combat
uses it for damage. Scenarios name their character (`character = { race, gender, class, name }`,
`ScenarioDef::character` and `character_name`; the `name` optional); with one, `vision`, `stats`,
`potential`, and `hp` are refused.
`World::new` starts as the scenario's character, `World::with_character(content, scenario, seed,
Some(&spec))` as another, `World::with_character_named(.., name)` named, and
`World::start_run(.., kit)` with the starting kit or without (below); `WorldState::character`
(the `Character`, saved, hashed) and `PerceptionView::character` (the player knows it;
`PerceptionView::time` for their age). `Character::class_arg` is the Class row, a label
(`Bard`). Replays record the spec, the name (`Replay::name`), and
whether the run started with the kit (`Replay::kit`). A run with the kit also takes its creation talents
(`CharacterSpec::talents`, else the Random picks; the Talents step after the class,
`ui/chargen_talents_screen.rs`, and `--talents`; `docs/dev/progression.md` "Creation picks"),
and the summary's Talents row names them. A class's `creation_bonus` (`ClassDef::creation_bonus`,
`{ count, trees }`, `content/class.rs`: count 1 to 8, trees named and known) adds that many
**bonus picks at level 1** from its trees, spent first (the craftsperson's two trades; same
section). A scenario's own character may name its picks (`character = { .., talents = [..] }`,
`ScenarioDef::character_talents`): a run of it (no character given, or the same race, gender, and class naming no picks, as a replay records it) takes them first, with or without the kit
(`World::take_scenario_picks` without it, the rest dropped; with it the Random picks fill the
rest), so the forge's Wulfhere smiths and works wood (Smith, Wright) and the quarry's Bram works wood and
gems (Wright, Gemcutter) now that the craftsperson trains no profession of its own. The summary and the character screen show
final scores only: never dice, a breakdown, a modifier, or a potential (the step screens and the
wiki show adjustments as written in data; the wiki also gives the modifiers and the races'
potentials exactly). Classes only raise starting scores (never lower one, #1800), give hit
points, train skills and weapon skills, and give a starting kit.

**Class limits** (#1279): a class file's `races_not` (race ids), `only` (`[{ race, genders }]`,
`content/class.rs::OnlySpec`), and `hidden` are `ClassDef::races_not`, `only`, and `hidden`; the
loader checks every race they name (`ClassDef::check_races`, right after the classes parse).
`ClassDef::refuses(race, gender)` is the one rule, the reason in words (`a goblin cannot be a
paladin`, `a drow may be a priest only if female`); `ClassDef::offered_to` adds `hidden`, and
`Content::classes_offered(race, gender)` is the list New run's class step shows
(`ui/chargen_screen.rs::classes_offered`; its Random rolls among the rows, so it never draws a
closed or hidden class). `Draft::spec` falls back from a preselected class not offered (the
scenario's, or one remembered before the race or gender changed) to the first offered.
`CharacterSpec::check_open` (`check` plus `refuses`) is what the game's and `ascmearc-cli`'s
`--character` ask; hidden classes pass it (no class is hidden now: the commoner is offered again
since #1406, the merchant since #1407, the craftsperson since #1419). A scenario's own character,
a replay, and a save are never checked. Tests: `character.rs`
(`classes_are_closed_to_some_races_and_genders`, `class_limits_name_known_races`),
`chargen_screen.rs` (`the_class_step_lists_and_draws_only_classes_open_to_the_race_and_gender`),
`ascmearc-cli`'s `characters_are_race_gender_class`, the text snapshots `class-screen-drow-male`
and `class-screen-dwarf`; the wiki's `class-limits.md` (`xtask/src/wiki/character.rs`).

**Faith** (#2179, #2566, #2810, `docs/dev/faith.md`): no step chooses it, and every character
starts with none (the faith is taken up at an altar, `docs/dev/faith.md` "Taking up a faith"),
but for a class's starting faith: a class's `faith` (the berserker's Howl, #3214) is professed
from the start at piety 0 with its `heard` gifts (`World::begin`; the berserker's Rage). The
race's `faith` in `races.toml` is the faith of their people. Otherwise no class decides faith
(#2927): the race alone says which faiths are open, and no faith closes a class, so a goblin or
lizardfolk may be a priest. The summary shows no faith;
the character screen shows one after Alignment once it is held. Tests: `character.rs`
(`a_goblin_may_be_a_priest`, `a_start_carries_no_faith`), `world/character/character_tests.rs`
(`a_berserker_starts_in_the_howl_with_rage`), `chargen_screen.rs`
(`goblins_and_lizardfolk_are_offered_the_priest`, `the_summary_names_no_faith`), the text
snapshot `class-screen-goblin`.

**Races in the rules** (#255). `WorldState::race_of(content, actor)` is the one lookup of the
player's race (`None` for a creature, or a run without a character); `load`, `size_of`, and every
race trait go through it. The traits, each read in one place:
- `natural` (`content::Hide`, as a creature's): `Actor::hide(content,
  race)` is the race's hide, else the creature type's; `Actor::defence`, `protection`,
  `soaked_by`, and `target` take the race for it, and so does `fight::Guard::of` (the hide's name
  in messages). `World::defence_of`/`protection_of` pass it (the dump reads those).
- `resist` (resolved by `Content::resolve_per_kind` in `Races::parse`): `Actor::resistances(content,
  race)` adds it to the creature type's; `World::resistances_of` passes it, so blows, blasts, and
  status doses all see it.
- `light_blind` (`content::LightBlind { glare, sight, to_hit }`): `LightBlind::dazzled_by(light)`
  is the rule. `Perception::compute` reads it on the viewer's own cell (after the light, before
  visibility) and caps the visible reach at `sight` (wall completion too), keeping `dazzled` for
  `PerceptionView::dazzled` (the status bar's `Dazzled`, the dump header's `dazzled`, JSON
  `dazzled`). `world/turn/glare.rs`: `World::glared(attacker, profile)` (called once in
  `fight::resolve`, so melee, missiles, and free blows) takes `to_hit` off while
  `sight::light` on the attacker's cell dazzles it; `World::glare_news(before)` (in `perceive`)
  notes when it begins and ends. Creatures never have a race, so never pay for the light.
- `disease_check`: `World::disease_modifier(actor, stat)` (`world/health/disease.rs`), both checks.
- `eats_rotten`: the top of `World::eat_rotten` (`world/health/eat.rs`).
- `passive_search = "traps"` (`PassiveSearch::Traps`): `World::notices(at, hidden)`.
Tests: `world/character/race_tests.rs` (test races beside the built-in ones, one trait each, and the evil
races' starting bands); `content/race.rs` (parsing and refusals).

**Names** (#218): `Character::name` (saved, hashed: saves change). `character::check_name` is the
one check (trimmed, 1 to `MAX_NAME` = 20 characters, no control character; what the font draws is
the text field's business, `render::atlas::draws`). `data/names.toml` (`content/names.rs`:
`Names`, a `male` and a `female` list by race id, checked against the races; `Names::offered`
gives `other` both; not fingerprinted) feeds `character::random_name(content, seed, spec, draw)`,
drawn from `character/name/<race>,<gender>/<draw>`, its own stream, so no roll moves (the class
plays no part). `CharacterSpec::start` names the character with draw 0 (else `NAMELESS`,
"Wanderer"); a run told no name (`with_character`, a replay or command line without one) gets
`character::default_name`: the scenario's `character_name` for its own character, else draw 0. The
CLI and the game take `--name`; the `stats` dump layer starts `Name Brakka` and the JSON
`character` has `name`. Character creation's Name step (`ui/name_screen.rs`, after the Talents step) is
the game's text field: typed text is literal, `Context::Text` edits it (`docs/dev/screens.md`); an
empty field gives draw 0 (`Draft::name`), and the summary starts the run with the name
(`MenuChoice::NewRun { name, .. }`). The name is shown on the character screen, the summary, the
death screen ("Here lies Brakka,"), and the list of saved characters (`docs/dev/saves.md`); no rule
or message reads it yet.

**Wording and the seed** (#256): everything here is deterministic in the seed, and no player-facing
text says so (UI, messages, scenario descriptions, the wiki): randomness is "chance", "fate", or
"random". The Random rows say `Let chance pick your race.`; "other" on the gender step says `+1 to
one stat, chosen by fate.` and the summary shows `Other` (`gender_description`; the stat is never
named before the run starts), while the character screen, once the run has begun, names it
(`character_screen::gender_text`: `Other (Willpower +1)`). A release build's new run gets a seed no
one chose (`new_run_screen::fresh_seed`; see `docs/dev/screens.md`); developer builds keep the
seed field, and only they show the seed on the summary. Code comments, data comments, the spec, and
these notes keep explaining the determinism exactly.

**Starting kits** (#257; the ranger's has a knife, carried, not
wielded, for Fletching, #1021): the data side is `content/kit.rs`
(`KitLineSpec`, parsed with the race, class, or sign as written, a string or a table;
`Content::load_kits` resolves them into `Kit` (`KitItem { keep: Keep, one_of, trained,
gender, magic, prefer_trained, fill }`) and a race's `bare`
slot ids into `RaceDef::bare: Vec<SlotId>` once objects, gems, slots, and weapon skills are known, resolving each
alternative with `object::parse_stacks` (what a line keeps is the author's: something worn or
wielded where no slot takes it stays carried, `Pack::equip`); `RaceDef::kit`, `ClassDef::kit`, and
`SignPart::kit` (the horoscope's hook, empty in data). The rules are `ascmearc-core/src/kit.rs`:
`kit::roll(content, character, trained, seed)` → `Pack { items, equipment }` from the stream
`character/kit/<spec>`, the kits in `kits_of` order (class, race, animal, element), a line
drawing only if `KitItem::applies` (one `rng.index` among alternatives, then
`magic::loot::make` of the kit row at `kit::ITEM_LEVEL` for a `magic` line; `kit.rs::give`), every line but
the `fill` ones, then the class's random spell scrolls (#1104: `ClassDef::random_scrolls`, `random_scrolls = { count = "1d3", below_difficulty = 18 }`
in the class file, resolved by `content/kit.rs::resolve_scrolls` into `RandomScrolls { count,
scrolls }`, the scroll of each spell below the difficulty, `Content::scroll_of`, in spell order: the
count rolled, then one `rng.index` per scroll, each carried; the wizard and witch 1d3, the priest,
druid, and ranger 1d2, the bard 1d4, none else), then last the `fill` lines in the same kit
order (#1173): each draws its alternative, and its item is made only if
`equipment::free_slot` still finds a slot for it, else left out (never carried). Whatever line
it comes from, an item to wear or wield whose slot is one of the race's `bare` is left out after
its draw (the halflings' `bare = ["feet"]`). So the class's own garb or armour wins and the
race's everyday clothes and shoes dress the rest: every class but the commoner, berserker,
druid, and the martial ones in leather has a body garment of its own (robe, habit, frock,
doublet, gown, kirtle, houppelande, long coat, leather apron), the priest, ascetic, and wizard
shoes (sandals, slippers), and every race fills the body and the feet (the halfling the body
only). Clothing is the item class `clothing` (`data/item_classes.toml`, after the armour
classes; no `kind`, so never loot, magic, a shop's stock, or an animated panoply's part; the
general store buys it): `data/objects/<id>.toml` per garment, Dv 0 Pv 0, in the Body or Feet
slot (docs/dev/equipment.md). The dwarf's and duergar's steel and iron (gauntlets, helm, boots,
jerkin, crossbow and bolts) are `fill` lines too, so a dwarven paladin wears the order's
gauntlets and a dwarven ranger keeps the ranger's bow; `Pack::put` joins stackables,
`Pack::equip` uses `equipment::free_slot`. `CharacterSpec::start` returns it as `Start::kit`
(`weapon_skills` now also returns the class-trained set: its fixed values and the picked
choice sets). **Who gets it**: `World::start_run(content, scenario, seed, character, name,
kit)` is the full constructor; `kit` is true for a run whose character the player chose:
`Game::new_run` (New run's character creation), the game and `ascmearc-cli` when `--character` or
`--name` is given, and `Replay::start` when the replay says `kit`. Everything else
(`World::new`, `with_character`, `with_character_named`, `--scenario` alone, tests, golden
walks, old replays) starts with the scenario's pack alone, as before kits: what the scenario
readies (`ScenarioDef::wield`, `wield = ["lantern"]`, put in the first free slot each fits),
then its `carry`. Every race without darkvision has a lantern ready in its kit
(`{ wield = "lantern" }`: elf, half-elf, human, halfling, gnome, lizardfolk, ratfolk; #643);
the halfling's apples gave way to it, so the weakest halfling paladin stays Unburdened. `WorldState::kit`
(saved, hashed, left out while false, so other runs hash as before) records it, and
`Replay::new` copies it into the replay. `kit::starting_pack(content, scenario, kit)` is the one
place the starting pack is put together (the kit, if any, else the scenario's `wield`, then `carry` on top): used by
`World::start_run` and the summary (`ui/chargen_screen.rs::kit_words`, names from
`Pack::names`). **Everything a run starts with is known by type** (#1173, a game rule rather
than a kit's flag): `World::begin` puts `kit::known_types(content, &pack.items)` into
`WorldState::known_scrolls`, every type of the whole starting pack with a label
(`kit::is_labelled`: a scroll, potion, wand, or rod), the kit's and a scenario's own pack alike
(docs/dev/scrolls.md); a background story's items the same way (`world/character/background.rs::story_item`).
Magic items stay unidentified. A scenario's `spells` (`ScenarioDef::spells`, `spells = ["haste"]`, resolved by
the loader, an unknown id refused) go into `Actor::spells` in `World::begin`, for its own
character and a chosen one alike, on top of the class's: known from the start as a spell learned from a grimoire
is (saved and hashed as `Actor::spells` always is). Only the test world's `glow` uses it, and
it is the one built-in scenario with no `character` (it gives the eyes, stats, hit points, and
300 mana itself; `world/character/character_tests.rs` and `content/tests.rs`'s scenario test name it). The heritage talents (Family wealth's gold and gems, Father's sword's
heirloom; #697) come on top as they are taken, after the pack (`world/character/heirloom.rs`,
docs/dev/progression.md "Creation picks"): the summary's kit list does not name them. The
aristocrat's Family wealth is its class's at level 1 (#1404): `World::begin` hands it down
(`hand_down` on what `class::grant` gave, `TalentEffect::is_handed_down`) right after
`assemble`, on top of the kit, and recomputes perception. `rot::made_at` dates the food as before. Tests: `content/kit.rs` (parsing,
refusals), `kit.rs` (Twin Blades and Duelist, the berserker's pick, deterministic choices, no
other roll moves, the casters' random scrolls within their dice and below level 10, every
starting scroll and potion known and named in the `inventory` dump, every worn or wielded item finds its slot unless an earlier line took it (a
race's bow after the class's own: an elven ranger), every kit dressing the body and the feet but
a bare race's (every race, class, gender, and pick over six seeds), clothing Dv 0 Pv 0 and never
loot, every race's `fill` lines worn by its commoner, a scenario's own pack known by type, nobody
Strained at the worst case (`least_score`) and an ordinary character (`ordinary_score`, dice at
their mean, no sign) Unburdened but for the aristocrat's and merchant's wealth and a small
or frail race's warrior or paladin (#695: their armour; #1173: frail is a Toughness penalty,
elves and drow, whose shoes tipped them over; a player may toss it), magic unidentified, who
gets the kit and the scenario's pack, the gender and sign hooks, a replay with and without the
flag). Since #695 the martial classes start armoured, the elven races with a bow (the drow a
crossbow) of the weapon skill their race gives a value in (the half-elf's `bows` is a fixed 10),
the halfling with a sling, and the dwarf in steel; materials are named as placements name them
(`"long_bow:hardwood"`, `"bolt:steel*12"`).
The wiki's tables are `xtask/src/wiki/kits.rs` (`class-kits.md`, `race-kits.md`). The screen
snapshots' `kit: true` starts a case's run with the kit (`kit-equipment`, `kit-inventory`, and
`kit-summary` in `crates/ascmearc/src/ui/screen_snapshots.rs`); the golden manifest's `kit = true`
does the same for an entry.

**Background story** (#702; docs/dev/background.md): a run with the kit is told a story in
`World::start_run`, after `take_creation` (so it reads the picks, Random ones too, and meets no
pick's prerequisite) and before mana and the perception; its effects land on the finished
character (scores and potentials by `Stats::gift`, gold, items the kit's way, skills, marks, the
starting alignment), and `Character::story` keeps the ids. The summary says under the kit "Fate
will have its say when you set out." `World::draft` tells none.

## Lineages: the half-elf

A race row with `lineage = { race, template }` (`content/race.rs`: `RaceDef::lineage`, a
`Lineage`) is offered at creation as a race but is none of its own (docs/design/polymorph.md
§3). The loader makes its `RaceDef` its race's with the row's own fields written over it
(`resolve_lineages`): it may write only `LINEAGE_FIELDS` (name, description, age, potential,
potential_percent, optional_skills, kit, bare, faith, faiths, each read as the character is made),
and any other field is refused (its race's), as is a lineage of a lineage; `check_lineages` asks
that its template is one of `data/templates/`. `CharacterSpec::start` rolls the character from
that table, keyed by the spec as chosen (`half_elf,female,bard`: the streams and the name list are
the half-elf's), then rewrites `Character::spec.race` to the lineage's race, and `World::start_run`
gives the template (`World::be_born_of`, `world/character/template.rs`) before the class's level 1
hand-downs, the beasts, and the story. So a half-elf is a human holding the `half_elf` template:
human in play (eyes, hit points, growth, Versatile, the extra skill roll), the template's effects
on top (`docs/dev/profane-gifts.md` "Templates").

`Races::lineage_of(race, holds)` is the one rule of what a character is of: the lineage whose
template they hold, else their race (`World::lineage`, `World::lineage_spec` with the spec as
chosen, `PerceptionView::own_lineage`). What the data keys by race reads it: a talent's `race`
need (`Candidate::player`: Diplomat, the elven ways), the familiar and companion lists and their
draws (`companion/<spec>`, the familiar spells' `familiar/draw/player`), the story's `when.race` (`Witness::lineage`), Father's sword's weapon
and its stream, the faiths open at an altar (`faith/convert.rs::takes_in`), and the name the
character screen, the saves list, and the graveyard give the race; a replay records the spec as
chosen (`Replay::new`), and the Talents page and the `talents` dump mark the template `(template)`. A talent's `eyes` need reads a
talent's `vision` before the race's (the template's low-light eyes). Tests:
`world/character/template_tests.rs`, `content/race.rs`'s `a_lineage_is_its_race_with_its_own_creation_fields`,
`replay.rs`'s `a_replay_of_a_half_elf_records_the_half_elf`, the screen snapshot
`talents-screen-half-elf`.

## A change of species

`World::change_species(species)` (`world/character/polymorph.rs`, docs/design/polymorph.md §5;
tests `world/character/polymorph_tests.rs`) changes the player's species for good: a
`Species::Race` rewrites `spec.race` (and clears `Character::species`), a `Species::Type` sets
`Character::species` and `Actor::creature` (under a form, `Underneath::creature`, whose `shift`
moves by the change so the form's scores stay). `Character::table` is the species' racial table
(the type's, else the race's), which `WorldState::species_of`, the racial talents
(`racial::grants`), `World::level_hp`, `World::level_mana`, hunger, skill rolls, search, and
`PerceptionView::own_race` read. The change moves each stored score and its potential by the
tables' adjustment difference (`Stats::gift`, dice at their average rounded half up,
`form::adjustment`), `hp_base` and `mana_base` by the tables' `hp` and `mana` difference plus half
of it per level gained up to `hp_level` and `mana_level`, sets `WorldState::vision` to the new
table's eyes, keeps the hit points' share (`form::kept_share`), regrants the layers
(`stars::grant`: the old race's talents go, gifts and boons stay), then sheds what is worn where
the body has no slot (all of it for a type that is not `sapient`, else `World::shed_unworn`) and
the heaviest stack while the load is over the limit. `World::polymorph(cause)` draws a race the
player is not, never a lineage (`polymorph/<cause>/player`: the potion's and the trap's own
keys), and changes to it. A template is a boon, so it survives the change: a half-elf turned
dwarf is a dwarf holding the `half_elf` template, whose lineage `Races::lineage_of` still names
`half_elf`. `Character::species_id` is the id a graveyard record keeps (`Fallen::words` and
`Content::species_phrase` name a creature type's). `Character::species` is left out of saves
while `None`.

## Birth signs' gifts and lucky days (#265)

Design: `docs/design/horoscope.md` (§3–§6, §8–§10, §12). `data/horoscope.toml`'s animals and
elements name their gifts in `grants` (talents of the `stars` tree, `granted = true`, a `flaw`
only among an animal's), and `[[lucky]]` lists the five lucky days (`animal`, `element`, `day`,
`title`, `description`, `grants`). `content/horoscope.rs`: `Horoscope::lucky(sign, day)`,
`Horoscope::grants(sign, day)` (the animal's, the element's, a lucky day's, in that order) and
`check_talents` (run after both load: grants exist, are granted `stars` talents, none twice for a
sign; talents' `animal`/`element` needs name real ones; content without the `stars` tree, a
fixture, grants nothing). `Content::lucky`, `Character::lucky`/`title`/`titled_name`/
`sign_title`/`grants`.

The lucky days' gifts (#269): Scourge and Warden of the gate are data only (`free_blow`
`cleave`/`opportunist`, `protection`, `penalty_percent`). Reborn whole is `reborn_whole`, read in
`World::rise_from_ashes` (`world/character/stars.rs`, the Phoenix's `rise_from_ashes` kind; the once is
`Progress::once`'s `RISEN`, saved and hashed with `Progress`, left out while empty) through
`World::reborn_whole` (`world/character/lucky.rs`). Drowning grip is `grip { status = "held" }`
(`OffenceMods::grip`): `World::grip`, one line at the end of `World::resolve`, holds the target of
a melee hit (a status caused by the holder) and lets go of every other it held (a miss lets go
of the target too); `World::let_go` runs in `player_moves` after the step and in `travel`. Held
`blocks = ["step"]`, the first status a creature suffers that blocks anything: `creature_steps`
refuses every step (and door) while a status of the creature blocks `step`, and
`World::held_back` turns the creature's plan to step or patrol into an attack on its holder if
that one is hostile and beside it, else a wait. Nothing draws at random. Tests:
`world/character/lucky_tests.rs`; the screen snapshots `character-screen-lucky` (showcase seed 440, the
Deep One) and `death-screen-lucky` (arena seed 142, the Iron Scourge).

`world/character/stars.rs` puts the grants into `Actor::talents` (first, in grant order;
`Talents::regrant` drops every granted talent of the `stars` tree first) in `World::with_character_named` and again
in `World::from_state`: they are **never a stored choice**, so a gift added to the data reaches a
saved character and a removed one leaves it. They change hashes of runs whose sign has gifts, as
any rule change does; the birth draws are untouched, so seeds keep their dates and signs. The
gifts' effects are `TalentEffect`s read at one hook each (`docs/dev/progression.md`); `stars.rs`
also says what is wading (`wading`: terrain that freezes, or a disease's wading ground).

The gifts from the Salamander to the Basilisk (#266) that are more than a read at a hook live in
`world/character/gifts.rs`: the actives (`SignActive` in `content/horoscope.rs`, `Ability::Sign` under
`Source::Sign`, `Action::Gift`, `World::use_gift`: Horn's grace, the Transfixing stare at
its effect's `range`, creature sight through `World::sees_now` in `ambush.rs`), Relentless's streak
(`Streak { target, count, turn }` on `Actor::streak`, saved and hashed and left out of the JSON
while `None`; a blow continues it at the same target while `turn <= streak.turn + 1`, the player's
turn counter, so anything else in between starts it over), Barbed hide (`World::barbed`,
`Harm::Barbs`), and Slip away (`World::slipped`). The cooldowns and the stare's hold are statuses
(`graceless`, `spent_eyed`, `transfixed` in `data/status/`). Most scenarios' characters are
Water Basilisks, so their runs now notice in passing (Unblinking draws a check a turn near
hidden things), list the stare first in the abilities menu, and are made way for by no one.
Tests: `world/character/gifts_tests.rs`.

The Roc to the Barghest (#267) add Eyes of the heights, Hoard sense, Keen ears (a Shadow pick, given
as a gift: `stars::grant` takes a gift of a tree others pick from once, as a pick, unless held), Set in your ways,
Old lore, Rise from the ashes, Inner light, Frail, Grasping arms, Of the deep, Ungainly ashore,
Hound's nose, and Gatekeeper (their effect kinds and hooks: `docs/dev/progression.md`). Rise from
the ashes is the one gift with state: `Progress::once` keeps `risen` (`stars::RISEN`); the rising
itself is `World::rise_from_ashes` in `stars.rs`, with the `ashen` status, the `phoenix_fire`
effect, and Inner light's `ember` light preset in data. Tests: `world/character/stars_roc_tests.rs`, the
gatekeeper's in `world/combat/free_blow_tests.rs`, the screen
case `eat-screen-smell` (seed 21, a Barghest).

The element gifts (#268): Kindled is `lantern_light` (Lamplighter's preset; the two do not
stack), Forge-born `weapon_marks` without a `role` (every weapon skill and style, read in
`OffenceMods::marks`), Tidal `mana_regen_percent` (`World::mana_rate`). Blaze is Fire's **sign active**, the third after #266's: `SignEffect::Blaze` makes the talent
one (`Content::sign_active`), `SignMods::blaze`; it is used as `Action::Gift` (`use:blaze`,
priced in `buff.rs` by its `cast` cost) and dispatched by `World::use_gift` in `world/character/gifts.rs`.
Its rule is `world/character/element_gifts.rs` (`blaze`, `kindle`): the burst's cells from
`spell::burst_cells`, one roll on `stars/burst/player`, `World::spell_hurts` for each creature but the player,
`World::shock(Heat)`, a `LevelState::fires` entry on each walkable cell but the player's, said
with `read.rs::say_spell` ("The blaze burns the kobold."), then the `burnt_out` status (12 h).
Its look is `blaze` in `data/effects.toml`. Tests: `world/character/element_gift_tests.rs` (the grants,
the burst and its cooldown, refusals, the dump row and action text, Kindled, Forge-born, Tidal,
a replay and a save), the `abilities-menu-blaze` text snapshot.

The sign-limited picks (#270): fifteen non-granted talents of the `stars` tree, one per animal
and per element (but the Salamander's and the Sphinx's, cut in #774), each with an `animal` or `element` need (and most a level), offered by
`talent::offers` like any talent (the level-up screen, the creation Talents step); the Talents
page (`PerceptionView::talents`) leaves out those of other signs. Their rules are one read each
at the hooks in `docs/dev/progression.md` ("Sign-limited picks"), and `world/character/sign_picks.rs` holds
what is more: the two new sign actives (`SignActive::FireBreath`, aimed at a cell within
its effect's `range`, a bolt by `World::cast_bolt` along `read.rs::bolt_line`; `SignActive::HoundsBay`,
`Act::Howl` and `noise::hearers` for who hears it), `World::frightened` (the AI hook before
`held_back`: a creature with a status that `flees` steps away from its `by`), and Horn of
plenty's healing. Second rising is the second `Progress::once` flag, `risen_twice`
(`stars::RISEN_TWICE`), read by `World::rise_from_ashes` and `OwnTalent::spent`. Graceless and
Spent-eyed are now cooldowns of several degrees (3 × 8 h, 2 × 1 h; `horns_grace`/`stare` give
`degrees`), so the picks shorten them by giving fewer. Tests: `world/character/sign_pick_tests.rs` (each
pick offered only under its sign, every rule, the actives' refusals and cooldowns, the fear).

The damage-type forms (#271): Flame-hardened (#266), Kindled, and Of the deep each carry a
`resist` effect of 25 % (fire, fire, cold) beside their other effects, tagged `damage_types`;
they sum in `Actor::resistances` with gear and Elemental ward under `Resistances::sum`'s cap
(a Fire Wyvern resists fire 50 %). The design's burst halving never landed: damage types were
in first. Test: `world/character/gifts_tests.rs::the_damage_type_forms_resist_fire_and_cold`.

The calendar and moon flavour (#273, design §7): `[flavour]` in `data/horoscope.toml` parses into
`Horoscope::flavour` (`content/horoscope.rs::Flavour`, its light preset resolved after the
lights load; `Content::flavour`). Without the table every read below is a no-op. The hooks:
`World::healing_rate_at` (the birthday's percent, last; `world/character/flavour.rs::birthday_healing`)
with `World::live` stopping at the birthday's midnights (`until_birthday_turns`, only on the
birthday and its eve, so other days' rests are unchanged); `World::perceive` calls
`birthday_news` with the time of the last perception (`World::perceived_at`, not saved: a
loaded world has just perceived its moment), and `World::with_character` adds the line when a
run begins on the birthday; `World::gift_cooldown` replaces the five sign actives' `afflict` of
their cooldowns (birth month: fewer degrees, the last part worn; the actor's own easing pace,
`VigourMods::eases_every`, counted); `Content::full_moon_reach(time)` (via
`content/horoscope.rs::full_moon_up`) is read by perception's scent and overworld night sight
(only for the reaches `TalentMods::gift_reach` marks: `scent` and `night_sight` effects of
`stars` talents, noted in `Talents::mods`) and by `Ability::reach_at` (the stare, its rule
in `world/character/gifts.rs` and the targeting mode); `LightCache::sources` swaps Inner light's preset
for `Flavour::inner_light_at`. Tests: `world/character/flavour_tests.rs` (the birthday's pace and its
exactness over splits, the note, the halved cooldown, the moon's reaches, the content checks),
`world/character/land_talent_tests.rs::a_full_moon_lets_hounds_nose_smell_blood_two_cells_farther`.
The elements' seasons (#1732): `[flavour] seasons.ELEMENT = { from, to, more }` names two months
of `data/calendar.toml` by name (`Calendar::month_number`), resolved after the calendar loads
(`content/horoscope.rs::resolve_seasons`) into `Flavour::seasons` (`Season::holds` wraps past the
year's end); `Flavour::season_more(element, time)` is the one read. `World::in_season(id, gift)`
(`world/character/flavour.rs`) gives it for the player when `gift` is their element's
`grants[0]` and they hold it, read at the five hooks: Lithe (`supple`) in `World::defence_of` (Dodge),
Blaze in `World::blaze` (dice of the same size), Stone hide in `World::protection_of`, Keen edge
in `World::resolve` (`World::season_threat`, after the gift's own threat in `Actor::stanced`),
Always a way in `World::search_modifier`. Combat-time reads only: the status bar's Dv and Pv
(`perception/truth.rs::own_defence`) leave the season out, so the game shows no number for it.
Tests: `flavour_tests.rs` (every month of every season, the year's end, each hook in and out,
the checks), `element_gift_tests.rs::in_fires_season_a_blaze_rolls_a_die_more`.

Shown: the reveal (`ui/sign_screen.rs`, `--screen sign`, after the race), the summary's Sign row,
the character screen's dimmed Stars line (gift names, two lines at most) and the title after the
name (character and death screens), the `stats` dump's `Sign Wood Salamander, the Racer`, the
`talents` dump's `(sign)` / `(sign, flaw)`, JSON `character.lucky`, `talents[].granted`/`flaw`.
The wiki's `horoscope-animals.md`, `horoscope-elements.md`, `horoscope-lucky.md`,
`horoscope-talents.md` (the picks by sign)
(`xtask/src/wiki/horoscope.rs`) state the rules exactly and the odds by race at the showcase's
start. Tests: `world/character/stars_tests.rs` (grants per sign and day, the lucky days pinned, restore,
every hook, the prerequisites, content checks, the lucky capture's seed 440), the screen tests in
`ui/sign_screen.rs`.
