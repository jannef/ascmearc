# Spell difficulty: learning and casting as plain checks; schools as skills

**Built; this file is history.** Current behaviour is in `spec/11-magic.md` and `docs/dev/spells.md`
("Learning", "Miscasts"), `docs/dev/skills.md` ("School skills"), and
`docs/dev/character-creation.md`.

Design document (2026-12-04) for #2893, **not yet approved**. Written against `origin/main` at
cf9102ae6. Revision 2 answered the design review on #2896; revision 3 writes in the owner's
answers to its three questions (§2). Nothing here is implemented; §13 cuts it into PRs. Every
number below is data (never a code constant) and hidden in the game; the wiki states it
exactly. Odds are counted exactly, in ways of the 144 that 2d12 can fall, as `check::ways`
counts them (no sure ends, #2578).

**The owner** (2026-12-04, #2893):

> spell learning: spells should have some difficulty (a target number basically) instead of a
> level. decipher script is a 2d12 + bonuses vs. spell difficulty check. instead of what the
> fuck ever it is now. spellcasting should be 2d12 + bonuses - penalties (from wearing armor and
> stuff) vs spell difficulty check. […] i think i also want to bring back spell schools as
> skills 1-100+; they just add bonuses to the cast and learn checks for spells of that school,
> nothing else for now. we want to balance it so that spell learning and casting without the
> school specific skill is possible but a little painful.

And on the related issues: "reorganize the other issue as you see fit or fold into this" (§12).

## Contents

1. Summary
2. Owner decisions
3. Today, checked against the code and data
4. The spell's difficulty, in place of its level
5. Learning: one check
6. Casting: one check
7. The schools as skills
8. Starting school values; the class `affinity` retires
9. Balance: the odds tables
10. Every reader of the level, rewritten
11. Migration: data, wiki, docs, saves, language
12. Issues to reorganize
13. Build slices
14. Open questions for the owner
15. Choices made along the way

## 1. Summary

Every spell gets a **`difficulty`**, a target number written in its file, **in place of its
`level`**, which goes. Two checks read it:

```
learn:  2d12 + Int + Decipher script's study + the school skill + talents, items
        ≥ difficulty + per_rank × (rank sought − 1)
cast:   2d12 + Int + Spellcraft's cast + the school skill + rank_ease × (rank − 1) + talents, items
        − the armour hindrance ÷ armour_percent (spells with a gesture)
        ≥ difficulty
```

- **Learning** loses the overreach, the certain cut-off, the "learning" curve, the known-levels
  term, `study_difficulty`, and the class affinity. A failed study's mishap is graded by **how
  far the check missed**. Decipher script's `study` points grow on Spellcraft's `cast` curve.
  The Overreach talent retires with the overreach.
- **Casting** keeps its place in the cast (the check comes when the cast is paid, as #2819
  builds it: a narrow miss fizzles, a wide one goes off and then miscasts). Its difficulty is the
  spell's `difficulty` where it was `8 + level`; `base` and `per_level` leave `miscast.toml`.
- **Every other reader of the level reads the difficulty** (mana, study time, learning
  experience, backfire dice, the menus' order, the kits' random scrolls, the armour skills'
  marks), each through its own data, so that every number they give stays where it is today
  (§10). The "(level N)" in the grimoire and wand lines goes.
- **Eight school skills** return, one per school in the spell data: Abjuration, Divination,
  Enchantment, Evocation, Illusion, Necromancy, Restoration, Transmutation. They are regular,
  **trained-only** skills (value 0 to 999, 100 a master): a character has one from their class's
  starting dice (or a background), and it grows as every trained skill does. Their one benefit,
  `school`, adds points to the learn and cast checks of their own school's spells, nothing else.
- **The class `affinity` table retires**: its schools become the class's starting school skills
  (§8). Negative affinities go (classes only enhance, #2791).
- **Day one, `difficulty = 8 + level`** for 70 of the 72 spells. The two calls that
  `study_difficulty` made hard to learn get their difficulty raised directly instead (Call of the
  wild 17, Call of the forest 30); Rouse the dead stays 32; Call the elements comes down to 40 so
  it can be learned at all (§4).
- **Balance:** the only cost of lacking a school is the missing bonus (the owner's answer 3). The
  bonus is +4 at the start (a full caster's 2d6+10), +6 in the middle game, +8 at a master's
  100. A starting wizard casts Fireball 89 in 144 (62 %) with Evocation and 45 (31 %) without;
  low spells hardly move (§9).

## 2. Owner decisions

The owner answered the three open questions of revision 2 on #2896 (2026-12-04):

1. **One number.** "why would we keep level besides difficulty? i don't think that adds
   anything". `difficulty` replaces `level` everywhere; every reader of the level reads the
   difficulty, its numbers kept where they are today by data (§10).
2. **Trained only.** "schools are trained only". No appear-at-1 rule: a school skill comes from
   a class's starting dice (or a background, as any skill) and grows by the regular skill
   growth (§7).
3. **No additional pain.** "no additional pain. the pain should come from lacking the bonus from
   evocation/divination/necromancy/etc skill". The design has no term that reads a missing
   school: lacking it means only that its bonus is not there. The bonus curve stays as written
   (§7, §9).

## 3. Today, checked against the code and data

| Part | Today (main at cf9102ae6) | Where |
|---|---|---|
| **Learning gate** | trained in Decipher script (the `learn` benefit trained), and some mana | `learn.rs::start_study`, `Actor::learning` |
| **Certain** | a spell of level ≤ the *learning*: Decipher's `learn` curve `[[0,0],[10,0],[60,10],[100,30],[150,70]]`, at least 1 | `data/skills/decipher_script.toml` |
| **Above it** | 2d12 + Int + `study` (value ÷ 10, 20 at 200) + class affinity + Quick study's 2 against `base` 12 + `per_overreach` 1 × overreach (Overreach −33 %) + the levels of every spell known ÷ `known_per_point` 20 + `study_difficulty` | `learn.rs::study_odds`, `data/study.toml` |
| **Deepening** | always a check, `per_rank` 2 × (rank − 1) more; failure costs only the time | `study.toml` |
| **Mishap** | band by the plain overreach: slight below `bad_from` 6, bad below `terrible_from` 15, terrible from there | `study.toml`, `data/mishaps/` |
| **Casting** | 2d12 + Int + Spellcraft `cast` (`[[0,0],[20,2],[60,8],[100,14],[200,22],[999,40]]`) against `base` 8 + `per_level` 1 × level + 1 per `armour_percent` 10 of the armour's spell cost − `rank_ease` 1 × (rank − 1). The spell has already gone off; a failure rolls the miscast table by `die` + 5 × the miss − ward − stance | `world/magic/miscast.rs` (`after_cast`, `cast_difficulty`), `data/miscast.toml` |
| **Scrolls** | no check for a known spell, or for a trained reader whose learning ≥ the spell's level; else 2d12 + Int + Decipher's `decipher` points against 10 + level ÷ 5; a scroll with no spell behind it counts as level 0 | `world/magic/decipher.rs`, `data/rules/decipher.toml` |
| **Affinity** | `affinity` in six class files, −3 to +3 study points by school; the ranger and the others have none | `data/classes/`, `content/class.rs` |
| **Schools** | eight tags on the spells; no skills since #1263 (#1273) | `data/spells/*.toml` |

The spells by school (72), each with its difficulty as §4 sets it (8 + level, the calls marked):

| School (spells) | Spell, difficulty |
|---|---|
| Abjuration (5) | Blessing 11, Unbinding 16, Silence 19, Fire cloak 20, Rebuke 22 |
| Divination (3) | Sense the quick 13, Identify 14, See invisible 15 |
| Enchantment (10) | Evil eye 8, Mesmerise 13, Drowse 14, Bind 17, Call of the wild **17** (was 13), Fear 18, Slumber 23, Beguile 26, Call of the forest **30** (was 28), Call the elements **40** (was 43) |
| Evocation (24) | Light 8, Burning hands 9, Ray of frost 9, Spark 9, Flare 10, Acid splash 11, Magic missile 11, Acid arrow 13, Arcane bolt 14, Frost 14, Scorching ray 15, Thunderclap 15, Pitch fire 16, Shatter 16, Rime 17, Call lightning 19, Fireball 19, Gale 19, Lightning bolt 19, Flame 20, Mirk 20, Balefire 24, Chain lightning 28, Sunfire 38 |
| Illusion (1) | Glamour 16 |
| Necromancy (12) | Grave breath 9, Hex of weakness 11, Cause wounds 12, Grave feast 14, Blight 15, Flay 16, Charnel burst 17, Leech 18, Soulglass 19, Reek 21, Grave spear 22, Rouse the dead 32 |
| Restoration (5) | Mend 9, Cure wounds 11, Renewal 18, Remove disease 19, Benison 20 |
| Transmutation (12) | Curse of sloth 11, Willow's sway 11, Fume 12, Nightsight 12, Water walking 13, Blink 14, Slick 14, Brand 15, Web 15, Bramble 16, Haste 19, Cloudburst 28 |

## 4. The spell's difficulty, in place of its level

- **The field.** `difficulty = N` in every spell file, required, **1 to 78**
  (`MAX_SPELL_DIFFICULTY`, in place of `MAX_SPELL_LEVEL`'s 70: 8 more, so every spell the old
  range allowed has a day-one value). The `level` field goes: the loader refuses it, and
  `spells/README.toml` documents `difficulty` in its place.
- **Day one: `8 + level`**, written into each file once (not computed by the loader). That is
  today's cast difficulty exactly, so the slice that adds it moves no one's casting, except for
  the calls below. Every other reader keeps today's numbers through its own data (§10).
- **The calls.** `study_difficulty` goes (§5): one number per spell, for both checks. The four
  spells that had one get their `difficulty` set directly:

  | Spell (class that gets it) | 8 + level | `study_difficulty` today | New difficulty | Why |
  |---|---|---|---|---|
  | Call of the wild (druid, level 6) | 13 | +8 | **17** | harder than its tier, still a druid's early spell |
  | Call of the forest (druid, 25) | 28 | +10 | **30** | hard; the druid casts it better than today with Enchantment |
  | Rouse the dead (witch, 28) | 32 | +8 | **32** | already hard |
  | Call the elements (druid, 40) | 43 | +12 | **40** | the hardest spell in the game; at 43 a grimoire reader without a mastered Enchantment could not learn it at all |

  So that their mana stays today's, the three that move get the spell's existing `mana` field
  ("its base mana cost given outright … for a spell whose price is not its difficulty"): Call of
  the wild 5, Call of the forest 20, Call the elements 35 (all three are `self`/`auto`, whose
  cost percents are 100, so these are today's costs exactly). Their study time and learning
  experience follow the new difficulty: Call of the wild reads 80 turns longer and pays 20
  experience more, Call of the forest 40 and 10 more, Call the elements 60 turns and 15
  experience less. The druid is given all three and never studies them; only a grimoire reader
  sees the change.

  The price of one number for both checks: a call can no longer be very hard to learn and easy
  to cast. Call of the wild shows it: easier to learn than today (17 against today's effective
  21 and more), and a little harder for the druid to cast (99 in 144 at level 6, today 108).
- **Creatures** cast against the same difficulty. They have no school skills (their data may
  list one later, as any skill), so their odds are today's except on the calls.
- **Scrolls** (`rules/decipher.toml`): the reading check's difficulty reads the spell's
  difficulty, `base + difficulty ÷ per_point`, with `base` 9 and `per_point` 5. That is within
  one point of today's `10 + level ÷ 5` (Light 10, Fireball 12, Sunfire 16: as today). **A
  scroll with no spell behind it** (restoration) reads as difficulty `no_spell` 8, a new field
  beside them: 10, as today's level 0.
- **The trained reader's free read goes** with the learning (§5). A scroll of a spell you know
  is still read with no check. Every other read is the check, and its lack of sure ends makes it
  certain once the reader's bonus is within 2 of it. **The regression, accepted:** a starting
  wizard (Int +2, Decipher script 27: `decipher` +2) reads the kit's scroll of Light 134 in 144
  (93 %), where today it is free. A failure costs the read's time, in a fight a turn. The kit's
  Identify (129) and Fireball (123) are checks today too, with the same odds. A mid-game wizard
  (Int +3, Decipher 90: +7) reads every scroll of difficulty 19 or less for certain, Balefire's
  (24) 143, and Sunfire's 134, where today every scroll to level 25 is free.

## 5. Learning: one check

**The check.** 2d12 + bonus against the difficulty:

- **bonus** = Intelligence's modifier + Decipher script's `study` points + the school skill's
  `school` points (§7) + what talents add (Quick study's 2) + items (skill affixes raise the
  skill's value, as now);
- **difficulty** = the spell's `difficulty` + `per_rank` × (the rank sought − 1) when deepening
  (0 for a first learning).

**Retired:** the learning (`Actor::learning`, the `learn` benefit and its curve, `MAX_LEARNING`),
the overreach and the "certain" cut-off, `base` 12, `per_overreach`, `known_per_point` and
`Actor::known_levels` (no reason survives for knowing many spells to make the next harder),
`study_difficulty` (`SpellData::study_difficulty`, the field and the README line; §4 moves the
calls), and the class affinity (§8). A check that cannot fail (the bonus within 2 of the
difficulty) is the new "certain": no sure ends do that by themselves, and the words still say
"certain" at 144 ways.

**Kept, with reasons:** the gate (trained in Decipher script; the owner's #977 "no spell craft
skill, no learning spells", now read as `trains_effect(Effect::Study)`); the deepening's
`per_rank` (deepening is a harder reading of the same book: the issue's "whatever deepening
adds"); the time, the experience, the crumbling, and the words' thresholds.

**Decipher script's `study`** takes Spellcraft's `cast` curve, `[[0,0],[20,2],[60,8],[100,14],
[200,22],[999,40]]`: Decipher script is to learning what Spellcraft is to casting, so one
difficulty serves both. The skills README's bound on `study` (20) rises to 40, as `cast`'s.
Today's value ÷ 10 gave 2 at 27 and 9 at 90; the curve gives 3 and 12, which replaces part of
what the retired certain cut-off gave.

**The mishap from the margin.** A failed first learning draws a mishap by **how far the check
missed**: slight below `bad_from`, bad below `terrible_from`, terrible from there; `bad_from` 6,
`terrible_from` 12 (points of the miss, no longer levels of overreach). It is read with the one
band reader there is, `check::band(margin, &[1 − terrible_from, 1 − bad_from, 0])` (band 0
terrible, 1 bad, 2 slight, 3 made), as the crafts grade theirs; the wiki's split counts with
`check::ways_short_by`. For a starting wizard reading Fireball without Evocation (bonus 5,
difficulty 19): made 66, slight 50, bad 27, terrible 1, of 144. Today every failure of that
reading is a bad mishap (overreach 8). A deepening that fails still has no mishap.

**Overreach** (the talent) **retires**. Its whole rule was "a third fewer levels of overreach",
and the overreach is gone. Kept as a plain study bonus it would be a second Quick study (`study
{ bonus = 2 }`, the same effect and tree) with nothing of its own. The house rule for a cut rule
is to delete it, not to write a replacement. The Spellcraft tree loses the pick; saves are pinned
per version, so no shim. The `overreach_percent` key leaves the `study` effect.

## 6. Casting: one check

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
five (§6 of that design), so lacking the school's bonus mostly costs mana and turns, not harm.

**The miscast total** is untouched: `die` + `per_margin` × the miss − ward − stance.

## 7. The schools as skills

**Eight regular skills**, one file each under `data/skills/` (one file per new content entry),
named as the schools are: `abjuration`, `divination`, `enchantment`, `evocation`, `illusion`,
`necromancy`, `restoration`, `transmutation`. Every school in the spell data is one. None is
merged: Illusion has one spell, Glamour, but it is a school the data already names and the
gnomes' racial talent keys on (§15).

```toml
[[skill]]
id = "evocation"
name = "Evocation"
description = "Spells of force and the elements: fire, frost, lightning, and light."
kind = "rules"
mark = [{ on = "cast", chance = 25 }, { on = "study", chance = 100 }]
benefit = [{ effect = "school", curve = [[0, 0], [15, 4], [50, 6], [100, 8], [200, 11], [999, 20]] }]
```

- **A spell's school skill is the skill whose id is the spell's `school`.** No field says so: the
  id does. The loader refuses the `school` effect on a skill whose id is not a school named by
  some spell.
- **`school`** (a new benefit effect): points on the learn and cast checks of the skill's
  school's spells. Nothing else reads it: no damage, cost, reach, or speed ("nothing else for
  now").
- **The curve** `[[0,0],[15,4],[50,6],[100,8],[200,11],[999,20]]`: +2 at a hybrid's start (9),
  +4 at a full caster's (17) and from 15, +6 at 50, +8 at the master's 100, then slowly (+11 at
  200, +20 at 999). Steep first: a few points of practice are worth having; flat later, so that
  Spellcraft and Decipher script stay the main axes.
- **Trained only** (the owner's answer 2). Like every regular skill, a school skill the
  character is not trained in does not exist for them: it is not listed, gives nothing, and
  takes no marks. It comes from a class's starting dice (§8) or a background line, as any skill
  does, and grows by the regular growth: marks fill the reservoir, level-up rolls spend them
  (`advance:evocation`), and the marks reaching `auto_at` roll it by themselves.
- **Marks** reuse the existing uses: `cast` (spending mana on a spell, as Spellcraft's 25 %) and
  `study` (a grimoire read to its end, 100 %). On a skill with the `school` effect they count
  only for spells of its school.
- **The scale** is the regular skills': value 0 to 999, 100 a master, the rolls' soft cap
  (becoming `gain` with #2840). That is the owner's "1-100+".
- **Races** give none today (gnomes' Glamour and drows' Fume are cast without the school, as
  now); a race's `skills` may list one, as any skill.
- **What it reads.** `Actor::school_bonus(content, school)`: the `school` benefit of the skill of
  that id (0 untrained), through `skill_effect`'s value (affixes and talents' `skill` bonuses
  count).

**Shown:** on the Skills screen as any trained skill (value, no numbers of benefit); the dumps'
skills; the wiki's skill pages and generated benefit tables. The read list's words and the cast
already carry the odds' effect; nothing new is shown in the game.

## 8. Starting school values; the class `affinity` retires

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
school's bonus, for the whole run unless a background gave the skill: schools are trained only.
They are cast exactly as today.

## 9. Balance: the odds tables

**The characters** (each number from the data named; growth from the no-caster-level design
§3.3's pacing, which measured the regular skills' rolls; not re-run here):

| | Int (mod) | Spellcraft → `cast` | Decipher script → `study` | School → `school` |
|---|---|---|---|---|
| **A. Starting wizard** (level 1, human) | 14 (+2): 10 + 2d2+1's mean | 17 (2d6+10's mean) → +1 | 27 (17 + Arcane training's 10) → +3 | Evocation 17 → +4 |
| **B. Starting paladin** (level 1, a hybrid) | 10 (+0) | 9 (2d4+4) → +0 | 9 → +0 | Abjuration 9 → +2 |
| **C. Mid-game wizard** (about level 20) | 16 (+3) | 80 → +11 | 90 → +12 | Evocation 70 → +6 |
| **D. Dabbling aristocrat** (optional Spellcraft and Decipher, a few levels in) | 12 (+1) | 9 → +0 | 9 → +0 | 15 if a background gave one → +4 |

**The difficulties** across the columns, with spells at each: 10 (Flare; the cantrips are 8 and
9), 14 (Frost, Arcane bolt, Blink, Identify), 19 (Fireball, Haste, Silence), 24 (Balefire), 28
(Chain lightning, Cloudburst), 38 (Sunfire). Rank 1, no armour. Ways of 144 (percent):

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

**D. Dabbling aristocrat** (cast and learn bonus 1; the school +4 if a background gave it)

| | 10 | 14 | 19 | 24 | 28 | 38 |
|---|---|---|---|---|---|---|
| Cast or learn, with the school | 138 (96 %) | 116 (81 %) | 66 (46 %) | 21 (15 %) | 3 (2 %) | 0 |
| Cast or learn, without | 116 (81 %) | 78 (54 %) | 28 (19 %) | 3 (2 %) | 0 | 0 |

**The calls.** Learning them from a grimoire, mid-game wizard C and a level-30 wizard E (Int 18:
+4; Decipher script 108: +14), each without the school, with Enchantment or Necromancy at 20
(+4: a wizard's "rest" school, 2d4+4 at the start, grown a little), and E with it at a master's
100 (+8). Today's odds beside them (C's learning 25, E's 36, the known levels counted as +1):

| Learn | Call of the wild (17) | Call of the forest (30) | Rouse the dead (32) | Call the elements (40) |
|---|---|---|---|---|
| C, without | 144 | 55 (38 %) | 36 (25 %) | 0 |
| C, school 20 | 144 | 99 (69 %) | 78 (54 %) | 10 (7 %) |
| C today | 123 (85 %) | 108 (75 %) | 123 (85 %) | 6 (4 %) |
| E, without | 144 | 89 (62 %) | 66 (46 %) | 6 (4 %) |
| E, school 20 | 144 | 123 (85 %) | 108 (75 %) | 28 (19 %) |
| E, school 100 | 144 | 141 (98 %) | 134 (93 %) | 66 (46 %) |
| E today | 134 (93 %) | 123 (85 %) | 134 (93 %) | 108 (75 %) |

Learning the calls gets harder than today for a reader whose school is low, and Call the
elements becomes a late, school-mastered spell (today's 75 % for wizard E came from the
overreach being 0 at learning 36). Hard, still learnable: the owner's #828 Q7 by one number.

Casting them, by the classes that are given them (druid Int +0, witch Int +1; Spellcraft and the
school grown at the pacing above; today against `8 + level`):

| Cast | Class, level | Bonus today → with the school | Today | New |
|---|---|---|---|---|
| Call of the wild (17) | druid 6 (Spellcraft 30: +3; Enchantment 12: +3) | 3 → 6 | 108 (75 %) against 13 | 99 (69 %) |
| Call of the forest (30) | druid 25 (Spellcraft 90: +12; Enchantment 40: +5) | 12 → 17 | 45 (31 %) against 28 | 78 (54 %) |
| Rouse the dead (32) | witch 28 (Spellcraft 110: +14, Int +1; Necromancy 110: +8) | 15 → 23 | 36 (25 %) | 116 (81 %) |
| Call the elements (40) | druid 40 (Spellcraft 140: +17; Enchantment 70: +6) | 17 → 23 | 0 against 43 | 36 (25 %) |

Call of the wild is the one spell anyone casts worse than today (§4, the price of one number).

**Reading them.**

- **The only cost of lacking a school is its bonus** (the owner's answer 3). Neither check has a
  term that reads a missing school, and the "without" rows are exactly today's casting. The
  bonus is what moves: a starting wizard's Fireball 45 → 89 ways (31 % → 62 %) with Evocation, a
  mid-game wizard's Chain lightning 66 → 123 (46 % → 85 %). Low spells barely move (a starting
  wizard's difficulty-10 spells 129 → 143). The gap is widest at difficulty 19 to 28, the spells
  at the edge of a character's reach.
- **Nobody casts worse than today** except Call of the wild (above): the day-one difficulty is
  today's, and the school only adds. (The armour hindrance of #2820 is that design's change, not
  this one's.)
- **Learning, against today:** at the start about as today without the school (a starting
  wizard's Fireball 46 %, today's 46 % with affinity 2) and better with it (75 %). In the middle
  game clearly harder: today Decipher script 90 gives a learning of 25, and every spell to level
  25 (difficulty 33) is certain. Now Chain lightning is 90 % with Evocation and 54 % without.
  That is the owner's plain check doing what the cut-off hid. The calls: the table above.
- **The hybrid** casts Blessing (11) 116 in 144 with Abjuration (81 %), 99 without (69 %, as
  today). Blessing, Brand, and Unbinding are words only (spell components §3.1), so the
  paladin's armour never touches them: the same in any kit. The miscasts design's "half-casters
  at 1 in 3 to 1 in 7" holds.
- **Armour** (spell components §5) only on spells with a gesture: −1 per 10 % of hindrance, so
  chain mail alone −2, full plate −5, a full heavy harness −6, a tower shield on top −8. A
  starting wizard in chain mail casts Frost (14, verbal and somatic) 116 in 144 with Evocation
  (81 %, unarmoured 129) and 78 without (54 %, unarmoured 99). The armour skills (#2821, #2822)
  win it back as that design says.
- **Scrolls:** §4 (the trained reader's free read goes; the start's Light 134 in 144).
- **The words** keep their thresholds: "easy" from 96 ways, "a struggle" from 36, "far beyond
  you" below, "certain" at 144.

## 10. Every reader of the level, rewritten

The owner's answer 1: `difficulty` replaces `level` everywhere. Every reader of a spell's
`level` on main (grep of `SpellData::level`, its uses, and the data that names it), and what it
reads now. Each keeps today's numbers **by its own data**, written over the difficulty, not by
a formula on the old level. (Not among them: a scroll's or grimoire's item level and price,
which are the scroll object's own `level` and `value` in `objects/scroll_of_*.toml`, the
grimoire copying them, `content/grimoire.rs`. Those stay.)

| Reader | Where | Today | Now, by its data |
|---|---|---|---|
| The cast check | `miscast.rs::cast_difficulty` | `8 + level` (`base`, `per_level`) | the difficulty (§6) |
| The learn check | `learn.rs::study_odds` | `12 + overreach + …` | the difficulty (§5) |
| The scroll check | `cast.rs::pay_cast` → `decipher.rs::deciphers`, the Decipher ability | `10 + level ÷ 5` | `9 + difficulty ÷ 5`, `no_spell` 8 (§4) |
| Base mana | `spell_def.rs`, `spells.toml` `[mana] floor = 4` | `max(4, level)` | `[mana] curve = [[8, 4], [12, 4], [78, 70]]`: the base mana by difficulty (straight between points, as the skills' curves): 4 to difficulty 12, then one a point, 70 at 78; every spell's cost as today (the three moved calls by their `mana`, §4) |
| Study time (and scribing a scroll) | `learn.rs::study_turns`, `scribe.rs`, `study.toml` `turns_base`, `turns_per_level` | `100 + 20 × level` | `study.toml` `turns = [[8, 100], [78, 1500]]`: Fireball (19) 320, as today |
| Learning experience | `experience.rs::spell_xp`, `experience.toml` `[spell] per_level = 5` | `5 × max(level, 1)` | `[spell] xp = [[8, 5], [9, 5], [78, 350]]`: Fireball 55, as today |
| Backfire's force | `backfire.rs` (a code constant today) | `(level ÷ 3 + 1)d6`, `full` `(level ÷ 2 + 1)d6` | `miscast.toml` `backfire = { from = 8, every = 3 }`, `backfire_full = { from = 8, every = 2 }`: `1 + (difficulty − from) ÷ every` d6; today's dice, and the constant moves into data |
| The spell menus' order (abilities menu, known spells, the Magic page) | `access_magic.rs::spells_by_difficulty`, `learn.rs::known_spells`, `ability.rs` | by level, then path order | by difficulty, then path order (`spells_by_difficulty`): today's order but for the calls |
| The kits' random scrolls (bard, priest, druid, ranger, wizard, witch) | `classes/README.toml`, `kit.rs` | `random_scrolls { below_level = 10 }` | `below_difficulty = 18`: the same 45 spells |
| Player text: "Teaches Fireball (level 11): …", "Holds … (level N): …" | `describe.rs`; `describe.toml` `grimoire_teaches`, `wand_holds_spell` | the level shown | **"(level N)" goes**: the difficulty is a check's number and stays hidden (house rule); the read list's words tell the chance |
| The dumps | `dump/spells.rs` (`spells` layer, JSON `level`) | `Fireball (level 11, rank 1, 26 mana)` | `Fireball (difficulty 19, rank 1, 26 mana)`, JSON `difficulty` |
| The wiki's spell lists, class spell tables, study times | `xtask/src/wiki/spells.rs`, `learning.rs` | a Level column, sorted by level | a Difficulty column, sorted by difficulty (the wiki states it exactly) |
| The tests that name levels | `spell_def.rs` (levels per spell), `kit.rs` (below level 10) | levels | difficulties |
| Armour skills' marks from a gestured cast (planned) | spell components §7.2, #2821 | "scaled by the spell's level" | scaled by the spell's difficulty less `[marks] spell_from` (8, data), the difficulty read as an opponent's level (§12) |

## 11. Migration: data, wiki, docs, saves, language

- **Data.** `difficulty` in all 72 spell files in place of `level` (§4), `mana` on three calls;
  `study_difficulty` out of four files and the README; `spells/README.toml`; `spells.toml`'s
  `[mana]` curve; `study.toml` rewritten (`base`, `per_overreach`, `known_per_point`,
  `turns_base`, `turns_per_level` gone; `turns` curve; `bad_from` 6 and `terrible_from` 12 in
  points of the miss; the header's formula); `experience.toml` `[spell] xp`; `miscast.toml`
  (`base`, `per_level` gone, `backfire`, `backfire_full`, the header's formula);
  `rules/decipher.toml` (`base` 9, `per_point` 5 on the difficulty, `no_spell` 8, the free read
  gone); `skills/decipher_script.toml` (`learn` gone, `study` on the cast curve);
  `skills/README.toml` (the `school` effect, `study`'s bound 40); eight school skill files;
  `classes/` (affinity out, school dice in, `below_difficulty`) and `classes/README.toml`;
  `talents/overreach.toml` deleted, its row in `talents.toml`, `overreach_percent` out of the
  `study` effect (`talents/README.toml`); `miscasts/README.toml`'s backfire line.
- **Wiki** (generated where the fact lives in data): the spell lists' Difficulty column in place
  of Level; `learning-spells.md` rewritten to the one check (the "Your learning" section and
  `generated/learning.md` go; `study-chances.md` by the margin; `study-times.md` by difficulty;
  `study-affinities.md` goes; the mishap bands by the miss); `scrolls.md` (the free read gone);
  `miscasts.md`'s check and backfire; `spellcasting.md`/`mana.md` where they say "level";
  `skills.md` and the skill-benefit tables gain the eight schools (en names = the school
  names); the class pages' skill and spell tables; Overreach out of the talent pages; TERMS rows
  for "spell difficulty" and the school skills; the worked examples re-checked (`cargo test -p
  xtask`). Plain words for players: "every spell has a difficulty".
- **Docs:** `docs/dev/spells.md` ("Spell levels" becomes "Spell difficulty", "Learning",
  "Miscasts"), `docs/dev/skills.md` (the `school` effect), `docs/dev/scrolls.md`,
  `docs/dev/mana.md`, `docs/dev/character-creation.md` (school dice, `below_difficulty`),
  `spec/11-magic.md`, the `progress` dump layer (`learning 36 (…)` becomes `study +14
  (Decipher script 108)`).
- **Saves** are pinned per version: the eight new skill files shift the skill ids that sort after
  them (`abjuration` first), a talent goes, and the content fingerprint moves. No shim. Replays
  that study, cast, or read scrolls are re-created.
- **Language** (en + fi in the same PR): the skill names and descriptions; Finnish takes the
  school lexicon's words (`assets/lang/fi/lexicon/school.toml`): suojataika, näkötaika,
  lumotaika, voimataika, harhataika, kalmataika, parannustaika, muuntotaika. `grimoire_teaches`
  and `wand_holds_spell` lose "(level {level})" in both languages; Overreach's lines out of
  `assets/lang/fi/data/talent.toml` and `lexicon/talent.toml`; the untrained-study line if it
  names the learning.

## 12. Issues to reorganize

The owner left these to this design. Decided here; the integrator applies the list when the
design merges.

| Issue | Change | Absorbed by |
|---|---|---|
| #2819 Spell components 2/10: Fizzles (0.27.0) | **Leave as is.** It moves the check to the payment and adds fizzle rows; this design changes only the numbers the check reads. Either may land first; neither test depends on the other. | none |
| #2820 Spell components 3/10: Armour by weight (0.27.0) | **Leave as is.** Its hindrance is this design's casting penalty, unchanged. | none |
| #2821 Spell components 4/10: Armour skills (0.28.0) | **Edit, one line:** its marks from a gestured cast are scaled by the spell's difficulty less `[marks] spell_from` (8, data), not by the spell's level, which no longer exists. If #2821 lands before slice 1, it reads `level` and slice 1 rewrites that reader with the others (§10). | slice 1, if #2821 is first |
| #2822 Spell components 5/10: Armour skills ease casting (0.28.0) | **Leave as is.** The ease shrinks the penalty before this design divides it. | none |
| #2838 Skill scale 1/5 (0.27.0) | **Leave as is.** Its PR, #2894, is open; it moves weapon and style skills to values and touches no learn or cast code. School skills are regular skills, already on the scale. | none |
| #2839 Skill scale 2/5 | **Leave as is.** Regular skills' curves already are what it builds for weapons. | none |
| #2840 Skill scale 3/5 | **Leave as is.** School skills are trained only (the owner's answer 2): its appear-at-1 rule stays the weapon skills' alone. | none |
| #2841 Skill scale 4/5: One Skills screen | **Leave as is.** The school skills list with the regular skills. | none |
| #2842 Skill scale 5/5 | **Leave as is.** | none |
| #2893 (this design's issue) | Close on merge, once the three slices below are filed in 0.28.0, each linking its section. | slices 1–3 |

No issue moves between milestones.

## 13. Build slices

Three PRs, each test-first (the red test named in the PR, seen failing before the code), each
with its wiki, docs, and en + fi. Order: 1, then 2, then 3. Slice 1 is easiest after #2819 and
#2820 merge (they touch the same check), but does not need them.

1. **Difficulty in place of level.** `difficulty` on the spell (required, 1 to 78) and `level`
   removed, written as 8 + level in 70 files and as §4 sets it for the calls (with `mana` on
   three); `study_difficulty` retired (its loader field, the four files); every reader of §10
   on the difficulty through its data (`[mana] curve`, `turns`, `[spell] xp`, `backfire`,
   `below_difficulty`, the menus' order, the dumps, the wiki); "(level N)" out of the two lines;
   the cast check (`base`, `per_level` out of `miscast.toml`) and the scroll check (`base` 9,
   `per_point` 5, `no_spell` 8) on the difficulty. Red first: "a spell of difficulty 30 is cast
   against 30" (fails to parse, then reads 8 + level); "a spell file with `level` is refused";
   "a scroll with no spell is read against 10, from `no_spell`"; "the backfire of a difficulty-19
   spell rolls 4d6 from `miscast.toml`". Kept green and unchanged: every existing test of mana,
   study time, experience, kit scrolls, and miscasts, for every spell but the calls, with
   levels rewritten as difficulties in their literals and nothing else (the day-one numbers are
   today's).
2. **Learning as one check.** `study_odds` against the difficulty (+ `per_rank`); the learning,
   the overreach, the certain cut-off, and the known levels retired; Decipher's `learn` gone and
   `study` on the cast curve; the trained reader's free scroll read retired; mishaps by the miss
   through `check::band` (`bad_from` 6, `terrible_from` 12); Overreach retired; the class
   affinity still added (slice 3 replaces it); the wiki's learning and scroll pages and their
   generated tables. Red first: "a level-1 wizard's study of Magic missile is a check of 7
   against 11, 141 ways" (today: certain); "knowing Fireball does not raise the difficulty of
   Frost"; "a study missed by 12 draws a terrible mishap, by 11 a bad one"; "a wizard of learning
   3 reads a scroll of Light with a check" (today: free).
3. **The schools as skills.** The eight skill files; the `school` effect (its id-is-a-school
   rule); marks scoped to the school, trained skills only; `Actor::school_bonus` on both checks;
   `affinity` retired and the class school dice of §8; the wiki's skill and class tables and the
   affinity table's removal; en + fi names. Red first: "Evocation 17 adds 4 to a wizard's
   Fireball cast check, Necromancy 17 adds nothing"; "a wizard without Necromancy who casts Grave
   breath gains no Necromancy"; "the `school` effect on Steal is refused"; "a class file with
   `affinity` is refused".

## 14. Open questions for the owner

None. The owner answered all three on #2896 (§2).

## 15. Choices made along the way

- **One `school` benefit for both checks**, not a `cast` and a `study` per school: the owner's
  sentence is one bonus on both checks.
- **No `school` field on the skill:** the skill's id names its school; a field could only repeat
  it.
- **Decipher script's `study` on Spellcraft's `cast` curve:** with one difficulty for both
  checks the two skills should mean the same at the same value; and the retired cut-off's
  power had to go somewhere, or the middle game would learn far worse than it casts.
- **Day-one difficulty = 8 + level, and each reader re-based in its own data:** slice 1 moves no
  number but the calls'; the balance moves in slices 2 and 3, where the tables say. The curves
  (`[mana] curve`, `turns`, `xp`) are the regular skills' growth form, straight between points,
  so an author tunes cost, time, or experience by difficulty without touching code.
- **The difficulty hidden in the game:** it is a check's number, so "(level N)" goes rather than
  becoming "(difficulty N)"; the wiki states it exactly.
- **`study_difficulty` retired, the calls given their difficulty:** one number per spell. The
  calls stay hard (§9) at the cost of being hard to cast too; Call the elements comes down to 40
  so that it is learnable at all; `mana` keeps the three moved calls' cost.
- **The rank kept as a cast bonus** (the owner's lever on miscasts) and **`per_rank` kept**
  (what deepening adds): plain terms of the one check, not machinery beside it.
- **The known-levels term retired:** it made each spell harder to learn for every spell already
  known, with no rule reason left once learning is a plain check.
- **Mishap bands by the miss, 6 and 12, through `check::band`:** with the overreach gone the
  miss is the measure, and the crafts' band reader already grades by it.
- **Overreach retired, not made a bonus:** its rule went with the overreach; a +2 study bonus
  would duplicate Quick study, and a cut rule is deleted, not replaced.
- **The trained reader's free scroll read retired, the regression accepted:** a read is a plain
  check like the others, made certain by the check itself once the reader is good enough; the
  loss is at the start (Light 134 in 144) and in the middle game's highest scrolls.
- **All eight schools are skills, Illusion too:** the data names eight schools, a racial talent
  keys on Illusion (the gnomes'), and a school with one spell today is a school spells can be
  added to. Merging it into Enchantment would rewrite tags for nothing the owner asked.
- **Affinity becomes dice by one rule** (main/rest, a class's Spellcraft dice and one step
  lower) rather than a hand table: the starting values follow what each class already is, and
  negative affinities vanish, since a class only enhances.
- **#2819 left alone, #2821 edited by one line:** #2819 is small, planned for 0.27.0, and
  orthogonal; #2821 named the level, which goes.
