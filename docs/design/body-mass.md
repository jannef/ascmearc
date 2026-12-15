# Body mass: height, build, and hunger by body and activity

Design for #3547. Written against `origin/main` at a73352977. A draft: merging it approves it.

The owner (2026-12-15): replace the races' hand-set `hunger` percentages
(`assets/data/races.toml`) with the body. Every character rolls a height from their race; mass
follows height by the race's shape; Strength and Toughness move it; hunger follows mass and what
the character is doing. Gender plays no part (#3546).

## Summary

- **Height**: rolled once at creation from the race's dice (`height = "4d12+144"`), saved in
  `Character` as whole centimetres. The only new saved state.
- **Mass** = race `shape` × height² × **bulk**. Bulk is 1.5 % per point of Strength + Toughness
  above or below 20, from the character's own scores (`Actor::stats`), within 0.85 to 1.40.
  Dexterity does not count. Mass is derived, never saved.
- **Training changes mass.** A trained Strength or Toughness adds bulk at once; nothing
  temporary does (items, statuses, Weak, stat damage).
- **Resting burn** ∝ mass^0.75, normalised so a 70 kg body burns today's 1,440 points a day.
- **Activity** multiplies it: idle 1, walking 2.5, fighting and digging 5, swimming, climbing and
  struggling 6; a slowing load multiplies again. It replaces `[exertion]`.
- **Targets met**: on the reference mix (§5) a loaf of bread lasts 2,540 actions and a new average
  human is Hungry after 6,860.
- **What mass drives**: the player's own weight (ice) and hunger. Carrying, sizes, holds,
  knockback, swimming, and corpses stay as they are (§6).
- **The player sees words** ("tall and heavy-set"); the character screen drops the body's kilograms.
  The wiki gives everything exactly.

Data: races lose `hunger` and gain `height` and `shape`; hunger.toml loses `[exertion]` and gains
`[activity]`. Code: one saved field, one mass function, the exertion chokepoint widened to every
activity, two words on the character screen.

## 1. Height

Each race rolls its height in centimetres from dice at creation, as it rolls `age`. The roll is
drawn on a key of its own, so no other draw at creation moves. Four dice give a bell shape with
hard ends. The human anchor is medieval Northern Europe, with men and women averaged into one
people: a mean of 170 cm (men about 172, women about 160; one distribution, no gender).

| Race | `height` | Mean | Spread (SD) | Range |
|---|---|---|---|---|
| Human | `4d12+144` | 170 | 6.9 | 148–192 |
| Half-elf | `4d12+146` | 172 | 6.9 | 150–194 |
| Elf | `4d12+154` | 180 | 6.9 | 158–202 |
| Drow | `4d12+142` | 168 | 6.9 | 146–190 |
| Half-orc | `4d12+152` | 178 | 6.9 | 156–200 |
| Lizardfolk | `4d12+154` | 180 | 6.9 | 158–202 |
| Dwarf | `4d8+120` | 138 | 4.6 | 124–152 |
| Duergar | `4d8+114` | 132 | 4.6 | 118–146 |
| Ratfolk | `4d8+107` | 125 | 4.6 | 111–139 |
| Goblin | `4d6+96` | 110 | 3.4 | 100–120 |
| Halfling | `4d6+91` | 105 | 3.4 | 95–115 |
| Gnome | `4d6+86` | 100 | 3.4 | 90–110 |
| Kobold | `4d6+81` | 95 | 3.4 | 85–105 |

The half-elf is a lineage (human plus a template): it writes `height`, read as the character is
made like its `age`, and keeps the human's `shape`.

## 2. Mass from height and build

```
mass (g)  = shape × height_cm² / 100 × bulk
bulk      = 1 + 0.015 × (Strength + Toughness − 20), within 0.85 and 1.40
```

`shape` is a race field: tenths of kilograms per square metre (a per-race BMI) at Strength +
Toughness 20. The race's average mass comes out where its kin among the creatures already stand
(`creatures/kobold.toml` 25 kg, `goblin.toml` 30, `drow_archmage.toml` 55,
`duergar_mindbreaker.toml` 65, `orc_warrior.toml` 80). Typical Str + Tou is 10 + 10 plus the
race's `stats`, dice at their mean, before class and sign.

| Race | `shape` | Typical Str + Tou | Average mass | Resting pace | Today's `hunger` |
|---|---|---|---|---|---|
| Human | 242 | 20 | 70 kg | 100 % | 100 |
| Half-elf | 242 | 20 | 72 kg | 102 % | 100 |
| Elf | 194 | 17 | 60 kg | 89 % | 80 |
| Drow | 201 | 18 | 55 kg | 83 % | 80 |
| Half-orc | 242 | 24.5 | 82 kg | 112 % | 120 |
| Lizardfolk | 249 | 23.5 | 85 kg | 116 % | 90 |
| Dwarf | 334 | 24.5 | 68 kg | 98 % | 110 |
| Duergar | 345 | 22 | 62 kg | 91 % | 90 |
| Ratfolk | 211 | 18 | 32 kg | 56 % | 110 |
| Goblin | 260 | 17 | 30 kg | 53 % | 80 |
| Halfling | 285 | 17 | 30 kg | 53 % | 125 |
| Gnome | 254 | 19 | 25 kg | 46 % | 90 |
| Kobold | 295 | 16 | 25 kg | 46 % | 80 |

A human spans 45 kg (148 cm, slight) to 125 kg (192 cm, at the bulk cap); their resting pace
spans 72 % to 154 %.

**Dexterity does not count.** It is quickness, not bulk; counting it would make the nimble races
heavier, the opposite of their look.

**Training changes mass.** Bulk reads `Actor::stats`, the scores stat training raises, so a
warrior who trains Strength and Toughness from 20 to 40 in sum grows 30 % heavier and hungers
22 % more: strength has an upkeep. Nothing temporary moves it: a ring of Strength, a potion,
Weak from hunger, poison, and stat damage leave the body as it is. The cap (Str + Tou 47) keeps a
late character within 40 % of their build at 20. No message marks the change; the build word on
the character screen moves (§8).

## 3. Resting burn

```
pace (percent) = 100 × (mass / reference)^0.75 × activity × load × talents and worn magic
```

`reference` is the player creature's `weight` (`creatures/player.toml`, 70,000 g): no new field.
At pace 100 a point burns every `burn_seconds` (60): 1,440 points a day, today's number for an
average human. The ¾ power is computed in integers (x^¾ = √(x · √x) with integer square roots,
in fixed point), so it is the same bits on every platform.

## 4. Activity

The clock keeps burning at the body's resting pace (`World::digest`, unchanged). An action
burns its own time once more at `activity × load − 1` on top, through the chokepoint that charges
exertion today (`World::exert`, `world/health/hunger.rs`), widened from blows, shots, and throws
to every activity below. `[exertion]` goes.

```toml
# hunger.toml: an action's intensity in percent of idle (every action not named is 100)
[activity]
walk = 250       # a step (overworld journeys too)
fight = 500      # a melee blow, a kick, a shot, a throw
dig = 500        # a turn of digging
swim = 600       # a step in deep water
climb = 600      # a climb
struggle = 600   # a struggle against a hold or bonds
```

- **Load** multiplies every activity above idle by its burden's slowdown (`Burden::slowdown`:
  Burdened ×1.25, Strained and Overloaded ×1.5). The action also takes that much longer, so a
  Burdened step costs 1.56 times an unburdened one. A wait or a rest under a load costs nothing
  more.
- **Travel**: a step on the overworld is a walk across the square's whole time (900 s at
  `walk_percent` 100, `rules/tuning.toml` `[map]`): 37.5 points for an average human, today 15.
  A day spent walking burns 3,600 points, 2.4 rations.
- **Resting** is idle: 8 hours cost 480 points.

| Average human, unburdened | Today | New |
|---|---|---|
| A day of rest | 1,440 | 1,440 |
| A step (6 s) | 0.1 | 0.25 |
| A blow | 2.1 | 0.5 |
| A shot or throw | 1.1 | 0.5 |
| A day of walking | 1,440 | 3,600 |

Blows get cheaper, walking dearer: the burn follows the time and the effort, not a flat price per
blow.

## 5. The targets

The **reference mix**, per 20 actions of 6 s each: 12 steps, 5 blows, 2 waits or searches, 1
swimming stroke. Its intensity is (12 × 2.5 + 5 × 5 + 2 × 1 + 1 × 6) / 20 = 3.15, so an average
human burns 0.1 × 3.15 = 0.315 points an action.

- **A loaf of bread** (800 points, `objects/bread.toml`): 800 / 0.315 = **2,540 actions**
  (target about 2,500).
- **A new human Hungry**: from `start` 3,600 to below `not_hungry` 1,440 is 2,161 points:
  2,161 / 0.315 = **6,860 actions** (target about 7,000).

`start`, `max`, the states, and every food stay as they are. Other races on the same mix: half-orc
6,100 actions to Hungry, dwarf 7,020, elf 7,700, halfling 12,950 (6,470 with §7's recommended
Second breakfast), kobold and gnome 14,840.

## 6. What mass drives

Every reader of a creature's weight or size in core today, and the decision:

| Reader | Today | Decision |
|---|---|---|
| The player's own weight (`Actor::weight`, `world/turn/actor.rs`: base from the creature's `weight`) | 70 kg for every player | **Change**: the base is the character's mass in their own body, the type's `weight` in a creature's body (§7) |
| Ice (`world/levels/ice.rs`, `ice::gives_way`) | the actor's weight plus load | **Follows** by itself: a 30 kg halfling crosses thinner ice than an 85 kg lizardfolk |
| Hunger (`World::hunger_percent`) | race `hunger` | **Change**: §3 |
| Carrying (`burden.rs`: 1.5 kg × (2 Str + Tou) × size `carry`) | scores and size | **Keep**: Strength and Toughness already carry; mass adds nothing |
| Size (`sizes.toml`: carry, blood, drops; `World::size_of` for banes, the small races' dodge, webs, bleeding) | small or medium | **Keep**: size stays the race's class of body |
| Collapsing floors (`world/fixtures/collapse.rs`) | Burdened doubles the chance | **Keep** |
| Holds and bonds (`world/health/hold.rs`) | a Strength check | **Keep** |
| Knockback (`world/combat/knockback.rs`) | no weight | **Keep** (open question 4) |
| Swimming and drowning (`world/levels/swim.rs`) | burden and worn weight | **Keep**: the body floats; gear sinks it |
| Corpses (`hunger.toml` `[corpses]`) | weigh their creature's `weight`, feed by size | **Keep**: the player leaves no corpse; creatures keep their fixed `weight` |

Creatures are unchanged: one fixed `weight` per type, no height, no hunger.

## 7. Polymorph, Lean, sustaining magic, Second breakfast

- **Polymorph** (`docs/design/polymorph.md`): a temporary form weighs its type's `weight` (on
  ice too, as today), but hunger keeps reading the true body, as that design says of hunger. A
  permanent change of species takes the type's `weight` as the body's mass, unscaled, for weight
  and hunger alike; height and build no longer apply, and the screen shows neither word.
- **Lean** keeps `hunger_percent −15`. Its `no_exertion` becomes: no activity counts above walking
  (fighting, digging, swimming, climbing, and struggling at 2.5). Its line: "You go hungry more
  slowly, and hard work costs you no more than walking."
- **Sustaining magic** (of Sustenance, of Hunger, the potion of sustenance, the uniques): unchanged.
  Its percent comes off the pace (§3) as today, at least 1. The ratfolk craving's rules stay;
  their numbers start from the body's pace instead of the race's percent.
- **Second breakfast** (`talents/second_breakfast.toml`): its three effects stay. With race
  percentages gone a halfling rests at 53 % of a human instead of 125 %, and its Bloated training
  (a mark chance every 10 points digested) falls from about 9 marks a stat a day to 3.8. Options:
  - **A (recommended)**: the talent adds `hunger_percent +100` (an effect that exists). A halfling
    then burns 106 % of a human: a big appetite in a small body, as today, and about 7.6 marks a
    day. The description stays true.
  - **B**: nothing added; `bloated_training` every 4 points keeps about 9 marks a day. Halflings
    become the cheapest race to feed.

## 8. What the player sees

The game names height and build in words, against the race's own spread for height and against
Strength + Toughness for build. The character screen shows them beside the age.

| Height (of the race's mean) | Word | Build (Str + Tou) | Word |
|---|---|---|---|
| under 92 % | very short | 14 or less | slight |
| 92–96 % | short | 15–18 | slim |
| 96–104 % | (none) | 19–21 | (none) |
| 104–108 % | tall | 22–26 | sturdy |
| over 108 % | very tall | 27–36 | heavy-set |
| | | 37 or more | massive |

Both middle words empty: "of middling height and build". Proposed lines:

- English: "Tall and heavy-set." / "Short and slight." / "Of middling height and build."
- Finnish: "Pitkä ja roteva." / "Lyhyt ja hento." / "Keskikokoinen."; the other words
  hyvin lyhyt, hyvin pitkä, hoikka, tanakka, järkälemäinen.

The weight line drops the body: "Carrying 12 kg (Burdened)" in place of "Weight 82 kg (you
70 kg, carrying 12 kg, Burdened)" (`ui/character_screen.toml`). The burden thresholds stay in
kilograms: they follow from scores the player knows.

**The wiki is exact**: generated tables of each race's height dice, shape, average mass, and
resting pace; the activity table; the bulk formula and build bands; the arithmetic of §5 as a
tested worked example. `hunger.md` "Races" and "A halfling's second breakfast", `races.md`,
`stats.md` (Strength and Toughness add bulk), and `talents-body.md` (Lean) change with it.

## 9. Saves and versions

- `Character` gains `height` (u16, centimetres). Saves load only in their exact version
  (`docs/dev/merging.md` "The save format: pinned to the version"): no shim.
- Mass and pace are derived, never saved. `Satiation` keeps its units (second-percents banked).
- Hunger moves in every run that lasts long enough, so replays that cross a state change are made
  again in the build PR, which says which.

## 10. The probe

A balance probe, `hunger.rs` in `xtask/src/balance/`: a level-1 human warrior per seed, as rolled
(height and build vary), on a rig level with a corridor, a pool, and kobolds summoned one at a
time beside them (`summon:kobold@X,Y` when the last falls). It plays the reference mix in action
text (12 `move`, 5 blows, 2 `wait`, 1 stroke) until Hungry. Rows:

| Row | Target | Range |
|---|---|---|
| Actions from the start to Hungry, human | 7,000 | 5,950–8,050 |
| Actions a loaf of bread feeds, human | 2,500 | 2,125–2,875 |
| Actions from the start to Hungry, halfling | 6,470 (option A) | 5,500–7,450 |

The formula's pieces (the ¾ power, bulk's bounds, an activity's extra, load) are unit tests on
rigged values in core, not the probe.

## Open questions

1. **Small races eat about half** of a human (ratfolk, goblin, halfling, gnome, kobold: 46–56 %;
   today 80–125 %). Is that the intended outcome of "hunger follows the body"? Recommended: yes.
2. **Second breakfast**: option A (`hunger_percent +100`, a halfling eats like a human) or B
   (cheap to feed, `bloated_training` every 4). Recommended: A.
3. **Lizardfolk** come out hungriest of all (116 %, today 90): no exception for cold blood, as
   the owner asked for no race percentages? Recommended: no exception.
4. **Mass in knockback and holds**: leave both to Strength and size for now? Recommended: yes;
   a later issue if play asks for it.
