# Spell difficulty: learning and casting as plain checks; schools as skills

Design document (2026-12-04) for #2893, **not yet approved**. Written against `origin/main` at
cf9102ae6. Nothing here is implemented; §12 cuts it into PRs. Every number below is data (never
a code constant) and hidden in the game; the wiki states it exactly. Odds are counted exactly,
in ways of the 144 that 2d12 can fall, as `check::ways` counts them (no sure ends, #2578).

**The owner** (2026-12-04, #2893):

> spell learning: spells should have some difficulty (a target number basically) instead of a
> level. decipher script is a 2d12 + bonuses vs. spell difficulty check. instead of what the
> fuck ever it is now. spellcasting should be 2d12 + bonuses - penalties (from wearing armor and
> stuff) vs spell difficulty check. […] i think i also want to bring back spell schools as
> skills 1-100+; they just add bonuses to the cast and learn checks for spells of that school,
> nothing else for now. we want to balance it so that spell learning and casting without the
> school specific skill is possible but a little painful.

And on the related issues: "reorganize the other issue as you see fit or fold into this" (§11).

## Contents

1. Summary
2. Today, checked against the code and data
3. The spell's difficulty
4. Learning: one check
5. Casting: one check
6. The schools as skills
7. Starting school values; the class `affinity` retires
8. Balance: the odds tables
9. What the level still does
10. Migration: data, wiki, docs, saves, language
11. Issues to reorganize
12. Build slices
13. Open questions for the owner
14. Choices made along the way

## 1. Summary

Every spell gets a **`difficulty`**, a target number written in its file. Two checks read it,
and nothing else about the spell:

```
learn:  2d12 + Int + Decipher script's study + the school skill + talents, items
        ≥ difficulty + the spell's study_difficulty + per_rank × (rank sought − 1)
cast:   2d12 + Int + Spellcraft's cast + the school skill + rank_ease × (rank − 1) + talents, items
        − the armour hindrance ÷ armour_percent (spells with a gesture)
        ≥ difficulty
```

- **Learning** loses the overreach, the certain cut-off, the "learning" curve, the known-levels
  term, and the class affinity. A failed study's mishap is graded by **how far the check
  missed**. Decipher script's `study` points grow on the same curve as Spellcraft's `cast`.
- **Casting** keeps its place in the cast (the check comes when the cast is paid, as #2819
  builds it: a narrow miss fizzles, a wide one goes off and then miscasts). Its difficulty is the
  spell's `difficulty` where it was `8 + level`; `base` and `per_level` leave `miscast.toml`.
- **Eight school skills** return, one per school in the spell data: Abjuration, Divination,
  Enchantment, Evocation, Illusion, Necromancy, Restoration, Transmutation. They are regular
  skills (value 0 to 999, 100 a master, the regular rolls and marks), and their one benefit,
  `school`, adds points to the learn and cast checks of their own school's spells, nothing
  else. They train by casting and studying their school's spells, and appear at value 1 on the
  first such mark.
- **The class `affinity` table retires**: its schools become the class's starting school skills
  (§7). Negative affinities go (classes only enhance, #2791).
- **Day one, `difficulty = 8 + level` for all 72 spells**, so anyone without a school skill
  casts exactly as today. Learning changes by design: the middle game no longer learns
  everything for certain.
- **Balance:** the school skill is worth +4 at the start (a full caster's 2d6+10), +6 in the
  middle game, +8 at a master's 100. Without it the same spell is a step harder: a starting
  wizard casts Frost (difficulty 14) 129 in 144 (90 %) with Evocation and 99 (69 %) without; a
  level-20 wizard casts Chain lightning (28) 123 (85 %) with, 66 (46 %) without (§8).
- **`level` stays** as the spell's tier: its mana, study time, learning experience, item level
  and price, backfire dice. It enters no check (§9; open question 1).

## 2. Today, checked against the code and data

| Part | Today (main at cf9102ae6) | Where |
|---|---|---|
| **Learning gate** | trained in Decipher script (the `learn` benefit trained), and some mana | `learn.rs::start_study`, `Actor::learning` |
| **Certain** | a spell of level ≤ the *learning*: Decipher's `learn` curve `[[0,0],[10,0],[60,10],[100,30],[150,70]]`, at least 1 | `data/skills/decipher_script.toml` |
| **Above it** | 2d12 + Int + `study` (value ÷ 10, 20 at 200) + class affinity + Quick study's 2 against `base` 12 + `per_overreach` 1 × overreach (Overreach −33 %) + the levels of every spell known ÷ `known_per_point` 20 + `study_difficulty` | `learn.rs::study_odds`, `data/study.toml` |
| **Deepening** | always a check, `per_rank` 2 × (rank − 1) more; failure costs only the time | `study.toml` |
| **Mishap** | band by the plain overreach: slight below `bad_from` 6, bad below `terrible_from` 15, terrible from there | `study.toml`, `data/mishaps/` |
| **Casting** | 2d12 + Int + Spellcraft `cast` (`[[0,0],[20,2],[60,8],[100,14],[200,22],[999,40]]`) against `base` 8 + `per_level` 1 × level + 1 per `armour_percent` 10 of the armour's spell cost − `rank_ease` 1 × (rank − 1). The spell has already gone off; a failure rolls the miscast table by `die` + 5 × the miss − ward − stance | `world/magic/miscast.rs` (`after_cast`, `cast_difficulty`), `data/miscast.toml` |
| **Scrolls** | no check for a known spell, or for a trained reader whose learning ≥ the spell's level; else 2d12 + Int + Decipher's `decipher` points against 10 + level ÷ 5 | `world/magic/decipher.rs`, `data/rules/decipher.toml` |
| **Affinity** | `affinity` in six class files, −3 to +3 study points by school; the ranger and the others have none | `data/classes/`, `content/class.rs` |
| **Schools** | eight tags on the spells; no skills since #1263 (#1273) | `data/spells/*.toml` |

The spells by school (72; difficulty = 8 + level, the day-one value of §3):

| School (spells) | Spell, difficulty |
|---|---|
| Abjuration (5) | Blessing 11, Unbinding 16, Silence 19, Fire cloak 20, Rebuke 22 |
| Divination (3) | Sense the quick 13, Identify 14, See invisible 15 |
| Enchantment (10) | Evil eye 8, Call of the wild 13*, Mesmerise 13, Drowse 14, Bind 17, Fear 18, Slumber 23, Beguile 26, Call of the forest 28*, Call the elements 43* |
| Evocation (24) | Light 8, Burning hands 9, Ray of frost 9, Spark 9, Flare 10, Acid splash 11, Magic missile 11, Acid arrow 13, Arcane bolt 14, Frost 14, Scorching ray 15, Thunderclap 15, Pitch fire 16, Shatter 16, Rime 17, Call lightning 19, Fireball 19, Gale 19, Lightning bolt 19, Flame 20, Mirk 20, Balefire 24, Chain lightning 28, Sunfire 38 |
| Illusion (1) | Glamour 16 |
| Necromancy (12) | Grave breath 9, Hex of weakness 11, Cause wounds 12, Grave feast 14, Blight 15, Flay 16, Charnel burst 17, Leech 18, Soulglass 19, Reek 21, Grave spear 22, Rouse the dead 32* |
| Restoration (5) | Mend 9, Cure wounds 11, Renewal 18, Remove disease 19, Benison 20 |
| Transmutation (12) | Curse of sloth 11, Willow's sway 11, Fume 12, Nightsight 12, Water walking 13, Blink 14, Slick 14, Brand 15, Web 15, Bramble 16, Haste 19, Cloudburst 28 |

\* has a `study_difficulty` (+8, +10, +12, +8): the calls, very hard to learn (the owner, #828 Q7).

## 3. The spell's difficulty

- **The field.** `difficulty = N` in every spell file, required (the loader refuses a spell
  without one), 1 to 60. It is the target number of both checks. `spells/README.toml` documents
  it beside `level`.
- **Day one: `8 + level`** for every spell (the table above), written into each file once, not
  computed by the loader. That is today's cast difficulty exactly, so the slice that adds it
  moves no one's casting. From then on the two numbers are separate: a spell can be made hard to
  cast and cheap, or easy and costly, by editing one of them.
- **Creatures** cast against the same difficulty. They have no school skills (their data may
  list one later, as any skill), so their odds are today's.
- **Scrolls** (`rules/decipher.toml`): the reading check's difficulty reads the spell's
  difficulty, `base + difficulty ÷ per_point`, with `base` 9 and `per_point` 5. That is within
  one point of today's `10 + level ÷ 5` everywhere (Light 10, Fireball 12, Sunfire 16, Call the
  elements 17: all as today). The "trained reader whose learning reaches the level reads at
  once" rule goes with the learning (§4); a scroll of a spell you know is still read with no
  check.

## 4. Learning: one check

**The check.** 2d12 + bonus against the difficulty:

- **bonus** = Intelligence's modifier + Decipher script's `study` points + the school skill's
  `school` points (§6) + what talents add (Quick study's 2) + items (skill affixes raise the
  skill's value, as now);
- **difficulty** = the spell's `difficulty` + its `study_difficulty` (default 0) + `per_rank` × (the
  rank sought − 1) when deepening (0 for a first learning).

**Retired:** the learning (`Actor::learning`, the `learn` benefit and its curve), the overreach and
the "certain" cut-off, `base` 12, `per_overreach`, `known_per_point` and `Actor::known_levels`
(no reason survives for knowing many spells to make the next harder), and the class affinity
(§7). A check that cannot fail (the bonus within 2 of the difficulty) is the new "certain": no
sure ends do that by themselves, and the words still say "certain" at 144 ways.

**Kept, with reasons:** the gate (trained in Decipher script; the owner's #977 "no spell craft
skill, no learning spells", now read as `trains_effect(Effect::Study)`); `study_difficulty` (the
owner's #828 Q7: the calls are very hard to learn, but not hard to cast); the deepening's
`per_rank` (deepening is a harder reading of the same book); the time, the experience, the
crumbling, and the words' thresholds.

**Decipher script's `study`** takes Spellcraft's `cast` curve, `[[0,0],[20,2],[60,8],[100,14],
[200,22],[999,40]]`: Decipher script is to learning what Spellcraft is to casting, so one
difficulty serves both. The skills README's bound on `study` (20) rises to 40, as `cast`'s.
Today's value ÷ 10 gave 2 at 27 and 9 at 90; the curve gives 3 and 12, which replaces part of
what the retired certain cut-off gave.

**The mishap from the margin.** A failed first learning draws a mishap by **how far the check
missed**: slight below `bad_from`, bad below `terrible_from`, terrible from there; `bad_from` 6,
`terrible_from` 12 (in points of the miss, no longer levels of overreach). For a starting wizard
reading Fireball without Evocation (bonus 5, difficulty 19): made 66, slight 50, bad 27, terrible
1, of 144. Today every failure of that reading is a bad mishap (overreach 8). A deepening that
fails still has no mishap.

**Overreach** (the talent) keeps its theme, "at home beyond your depth", on what is left of it:
its effect's `overreach_percent = -33` becomes `mishap_percent = -33`, the miss counted a third
smaller (rounded down) for the mishap's band. Its description: "You are at home beyond your
depth: a study that fails you goes a third less badly." No talent is added.

## 5. Casting: one check

**The check.** 2d12 + bonus − penalty against the spell's `difficulty`:

- **bonus** = Intelligence's modifier (`miscast.toml`'s `stat`) + Spellcraft's `cast` points +
  the school skill's `school` points + `rank_ease` × (the caster's rank in the spell − 1) +
  talents and items, as `Actor::cast_bonus` sums them now;
- **penalty** = the armour hindrance ÷ `armour_percent` (rounded down), only for spells with a
  gesture once spell components §5 (#2820) is built; until then the armour's spell cost, as now.

**Retired:** `miscast.toml`'s `base` 8 and `per_level` 1 (their sum is now the spell's own
number). The rank stays as a bonus: the owner made ranks the lever on miscasts (miscasts design,
revision 3, §1.1), and they are what deepening buys.

**When it is rolled.** The check comes when the cast is paid, and its outcome is the miscast
table's row, as spell components §6 (#2819) builds it: a fizzle row stops the spell (mana and
time spent), any other row lets it go off and then applies. The owner: "I believe we already
added fizzle to miscast." This design changes only the numbers the check reads, so it does not
care which lands first. With #2819 in, a narrow miss (the common one) fizzles about two times in
five (§6 of that design), so "without the school skill" mostly costs mana and turns, not harm.

**The miscast total** is untouched: `die` + `per_margin` × the miss − ward − stance.

## 6. The schools as skills

**Eight regular skills**, one file each under `data/skills/` (one file per new content entry),
named as the schools are: `abjuration`, `divination`, `enchantment`, `evocation`, `illusion`,
`necromancy`, `restoration`, `transmutation`. Every school in the spell data is one; no school
is merged (Illusion has one spell, Glamour; it is a school the data already names and races use,
§14).

```toml
[[skill]]
id = "evocation"
name = "Evocation"
description = "Spells of force and the elements: fire, frost, lightning, and light."
kind = "rules"
school = "evocation"
appears = true
mark = [{ on = "cast", chance = 25 }, { on = "study", chance = 100 }]
benefit = [{ effect = "school", curve = [[0, 0], [15, 4], [50, 6], [100, 8], [200, 11], [999, 20]] }]
```

- **`school`** (a new skill field, a school id): the skill's marks come only from spells of that
  school, and its `school` benefit counts only on them. The loader refuses `school` on a skill
  whose id is not a school, and an unknown school.
- **`school`** (a new benefit effect): points on the learn and cast checks of the skill's
  school's spells. Nothing else reads it: no damage, cost, reach, or speed ("nothing else for
  now").
- **The curve** `[[0,0],[15,4],[50,6],[100,8],[200,11],[999,20]]`: +2 at a hybrid's start (9),
  +4 at a full caster's (17) and from 15, +6 at 50, +8 at the master's 100, then slowly (+11 at
  200, +20 at 999). Steep first: a few points of practice are worth having; flat later, so that
  Spellcraft and Decipher script stay the main axes.
- **Marks** reuse the existing uses: `cast` (spending mana on a spell, as Spellcraft's 25 %) and
  `study` (a grimoire read to its end, 100 %), each only for the skill's school.
- **`appears = true`** (a new skill field): the skill appears at value 1 on its first mark, the
  rule the skill scale design §7 makes for weapon skills (#2840). Without it "without the school"
  would be for the whole run for most classes; with it a caster who keeps using another school's
  spell grows into it, and spending level-up rolls on it is the player's lever (open question 2).
  Other regular skills keep "untrained does not exist".
- **The scale** is the regular skills': value 0 to 999, 100 a master, the rolls' soft cap
  (becoming `gain` with #2840). That is the owner's "1-100+".
- **Races** give none today (gnomes' Glamour and drows' Fume are cast without the school, as
  now); a race's `skills` may list one, as any skill.
- **What it reads.** `Actor::school_bonus(content, school)`: the `school` benefit of the skill
  whose `school` it is (0 untrained), through `skill_effect`'s value (affixes and talents'
  `skill` bonuses count).

**Shown:** on the Skills screen as any trained skill (value, no numbers of benefit); the dumps'
skills; the wiki's skill pages and generated benefit tables. The read list's words and the cast
already carry the odds' effect; nothing new is shown in the game.

## 7. Starting school values; the class `affinity` retires

**The rule:** a class's school dice are its Spellcraft dice for its **main** schools, one step
lower for the **rest**. Main: today's affinity of 2 or more, or the school of most of the class's
own spells. Rest: today's affinity of 1, or the school of a spell the class gives at level 1.
Negative affinities give nothing (a class enhances; it never takes away, #2791). The steps:
2d6+10 → 2d4+4 → 2d4.

| Class (Spellcraft) | Main | Rest | Today's affinity |
|---|---|---|---|
| Wizard (2d6+10) | Evocation 2d6+10 | Abjuration, Divination, Enchantment, Illusion, Necromancy, Transmutation 2d4+4 | evocation 2, six schools 1, restoration −2 |
| Witch (2d6+10) | Necromancy, Enchantment 2d6+10 | Transmutation 2d4+4 | necromancy 3, enchantment 2, transmutation 1, restoration −1 |
| Priest (2d6+10) | Restoration, Abjuration 2d6+10 | Divination 2d4+4 | restoration 3, abjuration 2, divination 1, necromancy −2 |
| Druid (2d6+10) | Restoration, Transmutation, Evocation 2d6+10 | Enchantment 2d4+4 | restoration 2, transmutation 2, evocation 1, enchantment 1 (evocation is main: 5 of its 12 spells, Spark at level 1) |
| Bard (2d4+4) | Enchantment 2d4+4 | Divination, Illusion, Restoration 2d4 | enchantment 2, divination 1, illusion 1 (restoration: Mend at level 1) |
| Paladin (2d4+4) | Restoration, Abjuration 2d4+4 | none | restoration 2, abjuration 1, necromancy −3 (abjuration is main: Blessing and Unbinding) |
| Ranger (2d4+4) | Transmutation 2d4+4 | none | none (all three of its spells are transmutation) |
| Aristocrat, ascetic, and the rest | none | none | none |

They go into each class's `skills` (no `known_for` changes). The `affinity` field leaves
`ClassDef`, `classes/README.toml`, and the six files; the loader refuses it.

**What a class's own later spells meet:** the paladin's Brand (level 14, Transmutation) and the
bard's Thunderclap (25, Evocation) and Sense the quick (40, Divination) are cast without their
school at first; their first casts start the skill at 1 (§6). That is the "a little painful".

## 8. Balance: the odds tables

**The characters** (each number from the data named; growth from the no-caster-level design
§3.3's pacing, which measured the regular skills' rolls):

| | Int (mod) | Spellcraft → `cast` | Decipher script → `study` | School → `school` |
|---|---|---|---|---|
| **A. Starting wizard** (level 1, human) | 14 (+2): 10 + 2d2+1's mean | 17 (2d6+10's mean) → +1 | 27 (17 + Arcane training's 10) → +3 | Evocation 17 → +4 |
| **B. Starting paladin** (level 1, a hybrid) | 10 (+0) | 9 (2d4+4) → +0 | 9 → +0 | Abjuration 9 → +2 |
| **C. Mid-game wizard** (about level 20) | 16 (+3) | 80 → +11 | 90 → +12 | Evocation 70 → +6 |
| **D. Dabbling aristocrat** (optional Spellcraft and Decipher, a few levels in) | 12 (+1) | 9 → +0 | 9 → +0 | 15 when trained → +4 |

**The difficulties** across the columns, with spells at each (the day-one values): 10 (Flare;
the cantrips are 8 and 9), 14 (Frost, Arcane bolt, Blink, Identify), 19 (Fireball, Haste,
Silence), 24 (Balefire), 28 (Chain lightning, Cloudburst), 38 (Sunfire). Rank 1, no armour.
Ways of 144 (percent):

**A. Starting wizard** (cast bonus 3, learn bonus 5; Evocation +4)

| | 10 | 14 | 19 | 24 | 28 | 38 |
|---|---|---|---|---|---|---|
| Cast, with the school | 143 (99 %) | 129 (90 %) | 89 (62 %) | 36 (25 %) | 10 (7 %) | 0 |
| Cast, without | 129 (90 %) | 99 (69 %) | 45 (31 %) | 10 (7 %) | 0 | 0 |
| Learn, with the school | 144 (100 %) | 138 (96 %) | 108 (75 %) | 55 (38 %) | 21 (15 %) | 0 |
| Learn, without | 138 (96 %) | 116 (81 %) | 66 (46 %) | 21 (15 %) | 3 (2 %) | 0 |

**B. Starting paladin** (cast and learn bonus 0; Abjuration +2)

| | 10 | 14 | 19 | 24 | 28 | 38 |
|---|---|---|---|---|---|---|
| Cast or learn, with the school | 123 (85 %) | 89 (62 %) | 36 (25 %) | 6 (4 %) | 0 | 0 |
| Cast or learn, without | 108 (75 %) | 66 (46 %) | 21 (15 %) | 1 (1 %) | 0 | 0 |

**C. Mid-game wizard** (cast bonus 14, learn bonus 15; Evocation +6)

| | 10 | 14 | 19 | 24 | 28 | 38 |
|---|---|---|---|---|---|---|
| Cast, with the school | 144 | 144 | 144 | 141 (98 %) | 123 (85 %) | 28 (19 %) |
| Cast, without | 144 | 144 | 138 (96 %) | 108 (75 %) | 66 (46 %) | 1 (1 %) |
| Learn, with the school | 144 | 144 | 144 | 143 (99 %) | 129 (90 %) | 36 (25 %) |
| Learn, without | 144 | 144 | 141 (98 %) | 116 (81 %) | 78 (54 %) | 3 (2 %) |

**D. Dabbling aristocrat** (cast and learn bonus 1; the school +4 when trained)

| | 10 | 14 | 19 | 24 | 28 | 38 |
|---|---|---|---|---|---|---|
| Cast or learn, with the school | 138 (96 %) | 116 (81 %) | 66 (46 %) | 21 (15 %) | 3 (2 %) | 0 |
| Cast or learn, without | 116 (81 %) | 78 (54 %) | 28 (19 %) | 3 (2 %) | 0 | 0 |

**Reading them.**

- **Possible but a little painful.** Without the school skill a spell plays about four points
  harder at the start and six in the middle game: a starting wizard's Frost fails one time in
  three instead of one in ten; a mid-game wizard's Chain lightning about half the time instead
  of one in seven. Low spells stay easy either way (the cantrips and difficulty 10: 90 % and up
  for a caster). Nothing is out of reach that the school would bring within reach at the start;
  only the top spells (Sunfire, the calls) need the school *and* the main skills high.
- **Nobody casts worse than today**: the day-one difficulty is today's, and the school only adds.
  (The armour hindrance of #2820 is that design's change, not this one's.)
- **Learning, against today:** at the start about as today without the school (a starting
  wizard's Fireball 46 %, today's 46 % with affinity 2) and better with it (75 %). In the middle
  game clearly harder: today Decipher script 90 gives a learning of 25 and every spell to level
  25 (difficulty 33) is certain; now Chain lightning is 90 % with Evocation and 54 % without.
  That is the owner's plain check doing what the cut-off hid.
- **The hybrid** casts Blessing (11) 116 in 144 with Abjuration (81 %), 99 without (69 %, as
  today). In the paladin's kit (hindrance 19 % once #2820 is in: −1) it is 108 and 89. The
  miscasts design's "half-casters at 1 in 3 to 1 in 7" holds.
- **Armour** (spell components §5, for gestured spells): −1 per 10 % of hindrance, so chain mail
  alone −2, full plate −5, a full heavy harness −6, a tower shield on top −8. The armour skills
  (#2821, #2822) win it back as that design says.
- **The words** keep their thresholds: "easy" from 96 ways, "a struggle" from 36, "far beyond
  you" below, "certain" at 144.

## 9. What the level still does

The level stays, as the spell's **tier**: what the spell is worth, not how hard it is.

| Reads `level` | Kept? |
|---|---|
| Base mana (`max(floor, level)`), cost table | kept |
| Study time (`turns_per_level`), learning experience (`[spell] per_level`) | kept |
| Grimoire and scroll item levels, loot, price | kept |
| Backfire's force dice (`(level ÷ 3 + 1)d6`) | kept |
| Armour skills' S-cast marks, scaled by the spell's level (#2821) | kept |
| The dumps' `Fireball (level 11, …)` | kept, with `difficulty 19` beside it |
| The cast check, the learn check, the overreach, the scroll check | **moved to `difficulty`** |

A single number would couple cost and difficulty forever: making a spell cheaper would make it
easier to learn. Two numbers each with one job is the simpler model to tune (open question 1).

## 10. Migration: data, wiki, docs, saves, language

- **Data.** `difficulty` in all 72 spell files (8 + level); `spells/README.toml`; `study.toml`
  rewritten (`base`, `per_overreach`, `known_per_point` gone; `bad_from` 6 and `terrible_from` 12
  in points of the miss; the header's formula); `miscast.toml` (`base`, `per_level` gone, the
  header's formula); `rules/decipher.toml` (`base` 9, `per_point` 5 on the difficulty);
  `skills/decipher_script.toml` (`learn` gone, `study` on the cast curve); `skills/README.toml`
  (`school`, `appears`, the `school` effect, `study`'s bound 40); eight school skill files;
  `classes/` (affinity out, school dice in) and `classes/README.toml`; `talents/overreach.toml`.
- **Wiki** (generated where the fact lives in data): the spell list gains a Difficulty column;
  `learning-spells.md` rewritten to the one check (the "Your learning" section and
  `generated/learning.md` go; `study-chances.md` by the margin; `study-affinities.md` goes; the
  mishap bands by the miss); `miscasts.md`'s check; `skills.md` and the skill-benefit tables gain
  the eight schools (en names = the school names); the class pages' skill tables; the Overreach
  talent; TERMS rows for "spell difficulty" and the school skills; the worked examples re-checked
  (`cargo test -p xtask`). Plain words for players: "every spell has a difficulty".
- **Docs:** `docs/dev/spells.md` ("Spell levels", "Learning", "Miscasts"), `docs/dev/skills.md`
  (`school`, `appears`), `docs/dev/character-creation.md` (school dice), `spec/11-magic.md`, the
  `progress` dump layer (`learning 36 (…)` becomes `study +14 (Decipher script 108)`).
- **Saves** are pinned per version: the eight new skill files shift the skill ids that sort after
  them (`abjuration` first), and the content fingerprint moves. No shim. Replays that study or
  cast are re-created.
- **Language** (en + fi in the same PR): the skill names and descriptions; Finnish takes the
  school lexicon's words (`assets/lang/fi/lexicon/school.toml`): suojataika, näkötaika,
  lumotaika, voimataika, harhataika, kalmataika, parannustaika, muuntotaika. The Overreach
  description; the untrained-study line if it names the learning.

## 11. Issues to reorganize

The owner left these to this design. Decided here; the integrator applies the list when the
design merges.

| Issue | Change | Absorbed by |
|---|---|---|
| #2819 Spell components 2/10: Fizzles (0.27.0) | **Leave as is.** It moves the check to the payment and adds fizzle rows; this design changes only the numbers the check reads. Either may land first; neither test depends on the other. | none |
| #2820 Spell components 3/10: Armour by weight (0.27.0) | **Leave as is.** Its hindrance is this design's casting penalty, unchanged. | none |
| #2821 Spell components 4/10: Armour skills (0.28.0) | **Leave as is.** Its casting part (marks from gestured casts, scaled by the spell's level) reads `level`, which stays as the tier (§9). | none |
| #2822 Spell components 5/10: Armour skills ease casting (0.28.0) | **Leave as is.** The ease shrinks the penalty before this design divides it. | none |
| #2838 Skill scale 1/5 (0.27.0) | **Leave as is** (no PR open on 2026-12-04). School skills are regular skills, already on the scale. | none |
| #2839 Skill scale 2/5 | **Leave as is.** Regular skills' curves already are what it builds for weapons. | none |
| #2840 Skill scale 3/5 | **Edit, one line:** write the appear-at-1 rule once, for any skill with `appears = true`, so the school skills reuse it. If slice 3 below lands first, it builds `appears` for regular skills and #2840 reuses that. | shared with slice 3 |
| #2841 Skill scale 4/5: One Skills screen | **Leave as is.** The school skills list with the regular skills. | none |
| #2842 Skill scale 5/5 | **Leave as is.** | none |
| #2893 (this design's issue) | Close on merge, once the three slices below are filed in 0.28.0, each linking its section. | slices 1–3 |

No issue moves between milestones.

## 12. Build slices

Three PRs, each test-first (the red test named in the PR, seen failing before the code), each
with its wiki, docs, and en + fi. Order: 1, then 2, then 3. Slice 1 is easiest after #2819 and
#2820 merge (they touch the same check), but does not need them.

1. **Spell difficulty.** `difficulty` on the spell (required, 1 to 60), written as 8 + level in
   all 72 files; the cast check reads it (`base` and `per_level` out of `miscast.toml`); the
   scroll check reads it (`base` 9, `per_point` 5); the spell list's Difficulty column; the dumps.
   Red first: "a spell of level 1 and difficulty 30 is cast against 30" (`cast_difficulty`
   reads 9 before); "a spell file without `difficulty` is refused". Kept green and unchanged:
   every existing miscast test (the day-one values are today's).
2. **Learning as one check.** `study_odds` against the difficulty (+ `study_difficulty`, +
   `per_rank`); the learning, the overreach, the certain cut-off, and the known levels retired;
   Decipher's `learn` gone and `study` on the cast curve; the trained-reader no-check on scrolls
   retired; mishaps by the miss (`bad_from` 6, `terrible_from` 12); Overreach's
   `mishap_percent`; the class affinity still added (slice 3 replaces it); the wiki's learning
   page and its generated tables. Red first: "a level-1 wizard's study of Magic missile is a
   check of 7 against 11, 141 ways" (today: certain); "knowing Fireball does not raise the
   difficulty of Frost"; "a study missed by 12 draws a terrible mishap, with Overreach a bad one".
3. **The schools as skills.** The eight skill files; the `school` field and effect, `appears`;
   marks scoped to the school; `Actor::school_bonus` on both checks; `affinity` retired and the
   class school dice of §7; the wiki's skill and class tables and the affinity table's removal;
   en + fi names. Red first: "Evocation 17 adds 4 to a wizard's Fireball cast check, Necromancy
   17 adds nothing"; "a first cast of Grave breath gives a wizard without Necromancy the skill at
   1"; "a class file with `affinity` is refused".

## 13. Open questions for the owner

1. **Keep `level` beside `difficulty`?** "Instead of a level" could mean one number. Recommended:
   keep both, `level` for cost, time, experience, item level and price, `difficulty` for the two
   checks (§9), so tuning one never moves the other. The other way: `difficulty` alone, with
   mana and the rest read as `difficulty − 8`.
2. **School skills appear at 1 on their first mark?** Recommended: yes (§6). Otherwise a class
   that does not start in a school never gets it (regular skills cannot be gained), and "without
   the school" lasts the whole run rather than being a stage.
3. **How painful?** Recommended as written: +4 at the start, +6 in the middle game, +8 at 100
   (§8). One curve in eight files (one shape, so it can move as one) if it plays too soft or too
   harsh.

## 14. Choices made along the way

- **One `school` benefit for both checks**, not a `cast` and a `study` per school: the owner's
  sentence is one bonus on both checks.
- **Decipher script's `study` on Spellcraft's `cast` curve:** with one difficulty for both
  checks the two skills should mean the same at the same value; and the retired cut-off's
  power had to go somewhere, or the middle game would learn far worse than it casts.
- **Day-one difficulty = 8 + level:** the cast check is today's for everyone without a school,
  so slice 1 is pure plumbing and the balance moves in slices 2 and 3 only, where the tables say.
- **The rank kept as a cast bonus** (the owner's lever on miscasts) and **`study_difficulty`
  kept** (the owner's call on the calls); both are bonuses or penalties of the one check, not
  machinery beside it.
- **The known-levels term retired:** it made each spell harder to learn for every spell already
  known, with no rule reason left once learning is a plain check.
- **Mishap bands by the miss, 6 and 12:** with the overreach gone the miss is the measure; a
  terrible mishap needs a roll 12 short, which the check's spread reaches only for spells well
  beyond the reader.
- **Overreach reworked, not retired:** its theme ("beyond your depth") maps onto the mishap; no
  new talent, and a picked talent keeps doing something.
- **All eight schools are skills, Illusion too:** the data names eight schools, races and talents
  key on Illusion (the gnomes'), and a school with one spell today is a school spells can be
  added to. Merging it into Enchantment would rewrite tags for nothing the owner asked.
- **Affinity becomes dice by one rule** (main/rest, a class's Spellcraft dice and one step
  lower) rather than a hand table: the starting values follow what each class already is, and
  negative affinities vanish, since a class only enhances.
- **The scroll check reads the difficulty** (with `base` 9, within a point of today's) rather
  than keeping the level: every check of a spell reads one number.
- **#2819 left alone:** it is small, already planned for 0.27.0, and orthogonal (when the check
  is rolled versus what it reads).
