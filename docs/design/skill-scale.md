# Weapon and style skills on the regular skill scale

**Built, except §10 (armour skills, #2821); the rest of this file is history.** Since #3358
(the owner, 2026-12-12) nothing rolls by itself: `auto_at` (§5, §6) is gone, values and marks are
0 to 255 for every skill, and a weapon use's marks count onto the regular skills' scale by a
`worth` curve over value. Current behaviour is in `spec/12-character.md` "Weapon skills" and "Fighting styles", `docs/dev/weapon-skills.md`, and `docs/dev/skills.md`.

Design for #2828 (part of #2791, classes → backgrounds: one skill model). A draft PR touching
only this file; merging it approves the design.

## Contents

1. Summary
2. The owner's decisions, and what exists today
3. The scale: value 0 to 999, rank r is value 10·r
4. Benefits by value, and where they spread finer
5. Growth: marks → reservoir → rolls
6. Pacing, today and after
7. Appearing at 1
8. Every reader of ranks, and its conversion
9. Creatures
10. Armour skills (spell components §7) on this model
11. What the player sees: the Skills screen, the level-up rolls, the wiki
12. Saves, replays, determinism
13. Build slices
14. Questions for the owner
15. Choices made along the way

## 1. Summary

Weapon skills, fighting styles (caster styles too), and the coming armour skills get a **value
0 to 999** like the regular skills (100 a master), in place of ranks 0 to 10. **Day one, old rank
r is value 10·r**, so the first slice moves no balance at all. Their per-rank lists stay in
`weapon_skills.toml` but are read as **points of a curve over value** (11 numbers are the points
at 0, 10, …, 100; straight between them, rounded down, level after the last), the regular
skills' `curve` growth. Where a list jumps by more than 1 between ranks (percent fields, the big
damage lists) the curve spreads the benefit finer by itself; the integer lists stay steps.

Growth becomes the regular skills' **marks → ladder → rolls**: a blow's marks (`[marks]`
unchanged) fill a reservoir; **a level-up roll may be spent on a weapon skill or style**; and a
skill whose marks reach its **`auto_at`** rolls by itself. For weapons `auto_at` is a curve
over value set at **three times today's per-rank marks**, so fighting alone grows a skill to
about 50 / 62 / 74 by levels 10 / 25 / 45 (today 60 / 80 / 100), and one level-up roll a level
spent on it brings back today's pacing (59 / 79 / 99). The ladder is read in percent of the
skill's `auto_at` (the regular skills' `auto_at` is 100, so nothing moves for them), and the
soft cap becomes a short **divisor curve** by value (`gain`), steep for weapons. A weapon skill
appears at **value 1 on its first mark**; regular skills keep "untrained does not exist".

The `W` screen folds into the Skills screen as sections; `advance:` takes weapon ids; the wiki's
rank tables become value tables. Five slices, test-first; the first is the pure rescale.

## 2. The owner's decisions, and what exists today

The owner (2026-12-04, #2828): the regular skills' scale and growth; benefits spread across
values; level-up rolls may be spent on weapon and style skills; `auto_at` pretty high for them,
so spending rolls is worthwhile and fighting alone still advances them, slowly; a weapon or style
skill appears at value 1 on its first mark.

Today (`docs/dev/weapon-skills.md`, `docs/dev/skills.md`):

- **Weapon skills** (`weapon_skills.rs`, `content/weapon_skill.rs`): `Training { rank: u8, marks:
  u32 }` per skill on `Actor::weapon_skills`; a blow earns `attempt` 1 + `hit` 2 marks scaled by
  `100 + per_level × (opponent level − rank)` %, at most 100; `train` raises a rank when the marks
  reach the skill's curve (`melee`, `missile` two thirds of it, `caster`), the rest carried. Rank
  6 comes about level 10, 8 about 25, 10 about 45 for a fighter of the monsters of their level.
  Benefits are `[Benefit; 11]`, one per rank.
- **Regular skills** (`skills.rs`, `world/character/skill_roll.rs`): `Trained { value, marks }`,
  values to 999; marks gathered by uses; a level's rolls (`advance:SKILL`) throw the ladder die
  of the marks' step (`[ladder]`: 1d2 … 4d5 at 0 … 800 marks), a step up for `known_for`, +1 for
  the class's other or a race's skill, half from `soft_cap` 100 on, and spend 50 % of the marks;
  marks reaching `auto_at` 100 roll at once by themselves (#1328).

## 3. The scale: value 0 to 999, rank r is value 10·r

- `Training` becomes the regular skills' `Trained { value: u16, marks: u32 }`, the same type:
  **one model**. `WeaponSkills` keeps its own table (`WeaponSkillId`, the typed `Benefit`
  fields of `weapon_skills.toml`); merging weapon rows into `skills/` would mean one benefit
  enum for two very different kinds of effect, for no gain to the player. What is shared is the
  scale, the stored type, the ladder, the roll, the screen, and the action.
- `MAX_VALUE` 999 for both. 100 is "master" as for the regular skills.
- Every number that was a rank in data is written as a value (×10) in the first slice
  (section 8); no code multiplies by 10.

## 4. Benefits by value, and where they spread finer

**Reading.** Each benefit list is a curve over value: the 11-number form is shorthand for the
points `[0, a0], [10, a1], …, [100, a10]`; a list of `[value, amount]` pairs is the full form,
for a benefit wanted at a value off the tens. Both read straight between points, rounded down,
level after the last: the regular skills' `curve` growth (`skills::Growth`), shared. At every
multiple of 10 this is exactly today's rank table, so slices 1 and 2 move nothing.

**What spreads finer by itself**, once values fall between the tens (slice 3 on):

| Kind of list | Example | Between the tens |
|---|---|---|
| Percent fields | `speed`, `reload`, `bash`, `ease_slow`, `ease_spell`, `armour` (and armour skills' `hinder`) | grow every few points (daggers' speed 20→30 between 90 and 100: +1 % a point) |
| Integer lists that jump by 2 or more | great blades, axes, polearms `damage` (7, 9, 12), Great Weapon and Brawler `damage` | +1 partway (great blades 94 gives 10) |
| Integer lists that rise by 1 | `to_hit`, `threat`, `crit`, `sneak`, `parry`, `cells`, `far_threat` | a step at the ten, as a rank today |

The step lists stay steps on purpose: +1 to hit or one more threat is the smallest unit there is.
No list is rewritten in the pair form now; a later content pass may move a step off a ten where
playtesting asks (for example the thief's dagger `sneak` step at 30 → 25). **Weapon abilities**
(`weapon_abilities/*.toml` `rank = N`) become `value = 10N`: thresholds, as talent gates are.

**Past 100** the curves are level: a master's benefits. (Owner question 1.)

## 5. Growth: marks → reservoir → rolls

**Marks.** Unchanged per blow, shot, throw, cast: `attempt`, `hit`, the stance, Weapon drill and
Forge-born's `weapon_marks`, a dummy's percent. The level scaling reads `opponent level − value ÷
level_value` (`[marks] level_value = 10`, new, in data). Marks are added through **one hook**,
`World::mark_weapon(id, by)` beside `World::mark_skill` (the regular skills' race
`skill_marks_percent` is not applied to weapons, as today).

**The reservoir and rolls.** Marks gather in `Trained::marks`. A roll on a weapon skill is the
regular one, through the one path `World::roll_skill` (made to take a `Skill` or a
`WeaponSkill` ref): the ladder die of the marks' step, a step up for a skill the class (the
background, #2791) is `known_for`, +1 for a skill the class or race starts in, the value grown,
`spend` % of the marks spent, the words "You feel more skilled with long blades." and the weapon
abilities news (`World::ranks_news`) as today.

**The ladder in percent of `auto_at`.** One `[ladder]` for every skill: its `marks` are read as
percent of the skill's `auto_at` at its value (of 100 when `auto_at` is 0, never). The regular
skills' `auto_at` is 100, so their steps read exactly as today. A weapon skill at value 55 with
`auto_at` 21 000 throws 3d3 at 10 500 marks and more.

**`auto_at` per group, as a curve over value.** In `weapon_skills.toml`, per curve name (the
`curve` a row already names: `melee`, `missile`, `caster`, and `armour` in section 10):

```toml
# The marks at which a skill of this curve rolls by itself, by its value: three times the marks
# its rank asked before #2828, so that fighting alone grows it slowly and a level-up roll spent
# on it is worth having. Straight between points, level after the last.
[auto_at]
melee   = [45, 135, 570, 1500, 5250, 12000, 52500, 114000, 204000, 264000, 528000]
missile = [30, 90, 375, 990, 3510, 8010, 35100, 75900, 135900, 176100, 352200]
caster  = [90, 180, 360, 720, 1440, 2880, 5760, 10800, 18000, 27000, 54000]
```

(the 11-number shorthand again: points at value 0, 10, …, 100.) The `[curves]` table goes: its
meaning lives on in `auto_at`. The factor 3 is the "pretty high" (section 6); it is data.

**`gain`, the soft cap as a divisor curve.** `[rolls] soft_cap = 100` becomes `gain = [[100,
2]]` (a roll adds its result divided by the last divisor at or below the value, rounded up, at
least 1): the regular skills unchanged. Weapon skills, styles, and armour skills read their own:

```toml
[rolls]
gain = [[50, 2], [70, 4], [90, 5], [100, 10]]
```

It replaces the steepening of today's curves for level-up rolls, which `auto_at` alone cannot
slow (a roll spent at a small reservoir still throws 1d2+1). `spend` stays the regular 50.

**The level-up roll** may be spent on any weapon skill or style the player holds (value 1 or
more): `advance:long_blades`. The roll count is the level's, shared with the regular skills:
a fighter now chooses between Athletics and Long blades. The loader refuses a weapon skill id
equal to a skill id (none clash today).

## 6. Pacing, today and after

A fighter of the monsters of their level, by a model of today's marks (cumulative melee marks
≈ 30·L^2.33, which puts today's ranks where the data's comment says), a class weapon (+1), from
value 10, 30 seeds; the `auto_at` and `gain` above (the simulation read `auto_at` by band, not
straight; slice 3 re-runs it on the data and states the final table in its PR):

| Level | Today (rank × 10) | Fighting alone | One roll a level spent on it | Two rolls a level |
|---|---|---|---|---|
| 3 | ~30 | 24 | 32 | 36 |
| 10 | 60 | 50 | 59 | 67 |
| 25 | 80 | 62 | 79 | 98 |
| 45 | 100 | 74 | 99 | 138 |

Fighting alone lands about a rank and a half to two and a half behind today; one roll a level
brings back today's ranks; every roll a fighter has (two) reaches master about level 25 and
leaves the regular skills unfed. Early on the automatic rolls carry most of the growth (the
reservoir passes `auto_at` every few fights); from about value 50 a level's inflow no longer
reaches it, and the spent rolls carry the skill, the dice set by how much was fought.

**Caster styles** train far fewer marks (a cast, not a blow). Their `auto_at` is three times their
own gentle curve, the same factor and the same `gain`, so their pace relative to today is the
weapons': a caster who casts alone is behind today, a roll a level restores it. Missile weapons
keep two thirds of the melee marks, as today.

## 7. Appearing at 1

- A weapon skill or style the actor does not hold **does not exist** for it (absent from the
  map, gives nothing, not listed), as a regular skill.
- **Its first mark** (`mark_weapon`) adds it at value 1 with that mark. Value 1 gives nothing (every
  curve reads 0 below its first point above 0). It is listed from then on.
- Hidden styles (Two Shields) need no `hidden` rule for the list any more: unheld is unlisted.
  `hidden` stays only for what talents may choose (`talent::may_take`).
- A gift of marks (a background's `weapon_marks`) makes the skill appear the same way: the one
  hook.
- **Regular skills: no.** The owner asked only for weapon skills, and an untrained regular skill
  is "you cannot do this at all" in many rules (steal, pick locks, disarm, forage, heal); letting
  a first mark train it would hand those out. Their uses mark only trained skills, as today.

## 8. Every reader of ranks, and its conversion

Code (`crates/ascmearc-core`) reads values; data names values. Slice 1 makes every one.

| Reader | Today | After |
|---|---|---|
| `Actor::benefit` → `WeaponSkillTable::benefit(id, rank)` | rank index | `benefit(id, value)`, the curve (§4) |
| Stylist, Fencing (`kind = "weapon", ranks = 1`; `TalentMods::raised`) | +1 rank, untrained stays 0 | `value = 10`: +10 on read, unheld stays absent |
| Weapon mastery `at_rank = 8` | rank gate | `at_value = 80` |
| Talent needs `weapon_skills = { bows = 3 }`, `any_weapon_skill = { …, rank = 7 }` (`talent.rs` `Need`) | rank | `{ bows = 30 }`, `value = 70` (25 talent files) |
| Travelled hands `weapon_ranks { to = 1 }` (`class.rs` `raise_to`) | floor rank 1 | `weapon_values { to = 10 }`: a floor, makes every row held |
| Early mastery `ability_ranks = 1`, weapon abilities `rank = N` (`weapon_ability.rs`, `ability.rs`) | rank | `ability_value = 10`, `value = 10N` |
| Tempered (`Actor::knows_best`) | highest rank | highest value |
| Knock-away hold (`knock_away.rs`) | rank added | value ÷ `[knock_away] skill_per` (10, `tuning.toml`) |
| Marks' level scaling (`MarkRules::earned`) | `level − rank` | `level − value ÷ level_value` |
| Target dummies (`dummy.rs`, `training.melee/ranged` 2 / 4) | rank cap | value cap 20 / 40; marks stop at the cap, a roll may pass it a little |
| Starting grants: races, classes `weapon_skills`, `styles`, `*_choice`; `roll_ranks` | dice 0–10 | values: `maces = 20`; the bard's daggers `"1d2"` becomes `"1d11+9"` (the one grant whose spread changes; its own stream, so no other roll moves) |
| Background `weapon_marks`, `best`, `prefer_trained` (`background.rs`) | marks, highest rank, rank > 0 | marks through `mark_weapon`, highest value, held |
| Kit `trained = "id"` (`kit.rs`) | rank > 0 | held |
| Thief's `sneak` lists (`ambush.rs`) | per rank | the curve: steps at 30 and 80 (daggers), 60 (short blades), unchanged |
| Two-shields banes, extra limbs, caster styles, Battle caster `armour` | benefit at rank | benefit at value |
| `WeaponSkills::shows`, `hidden` | rank 0 with marks shown | held or not (§7) |
| Perception `own_weapon_skills`, dumps (`dump/actors.rs`, `weapons.rs`, `json.rs`) | rank, marks/need | value, meter; dump `long_blades 37 (marks 412/5250)` |
| Wiki `xtask/src/wiki/weapon_skills.rs`, `talents/*`, `background.rs`, `creatures.rs` | rank columns | value columns (0, 10, … 100) |

## 9. Creatures

Creatures never train. Their `weapon_skills = { long_blades = 7 }` (93 creature files) become
values ×10 in slice 1; `animated.toml`'s `weapon_rank = { base = 1, per_level = 0.35, most = 10
}` becomes `weapon_value = { base = 10, per_level = 3.5, most = 100 }`, `shield_rank` likewise
(`per_level = 0.667`). An armed type's weapon still aims near `L/4` (#1169): the table is the
same at the tens. Creatures may later take values between the tens; nothing needs it now.

## 10. Armour skills (spell components §7) on this model

Slice 4 of the spell components design (#2821, on hold) is built on values, not ranks:

- Rows `role = "armour"` in `weapon_skills.toml` as §7.1 says, `curve = "armour"` with
  `[auto_at] armour` = the melee points (a separate name so it can be tuned alone).
- §7.3's per-rank lists are written in the 11-number shorthand: `hinder` light 0…100 (percent,
  spreads every point), heavy 0…50; `max_dex` and `protection` steps.
- Marks (§7.2) through `mark_weapon`; first mark makes the skill appear at 1; level-up rolls may
  be spent on them; `gain` as weapons.
- Armour drill raises both to **value 50** (`weapon_values`); Stalwart's gate `value = 20`;
  starting ranks → values (warrior Light 20, Heavy 10; paladin 10/10; ranger and thief Light 10).
- #2821 starts after slice 1 of this design merges, written in values from the start; nothing of
  it waits for slices 2–5. Its issue body is amended when this design merges.

## 11. What the player sees: the Skills screen, the level-up rolls, the wiki

- **One Skills screen** (`S`): sections Skills, Weapons, Fighting styles (caster styles with
  them, leaving the Magic page's list), and Armour (from #2821); each row a value and the meter
  (`skills::progress`: the ladder step in quarters, now of the skill's `auto_at`). The `W` key
  stays (a play-context `KeyCommand`, unchanged) and opens the same screen at the Weapons
  section; `weapon_skills_screen.rs` goes. Styles in use keep their `•`.
- **Level-up skill rolls**: the same sections in the one paged list; each row's dice as today
  (`3d3+1`, and `(3d3+1)/4` where `gain` divides); the description names the divisor's reason as
  it names the soft cap's.
- Never a benefit's number in the game; values were shown as ranks already.
- **Wiki**: `weapon-skills.md`, `fighting-styles.md`, the generated `weapon-marks.md`,
  `weapon-benefits.md`, `style-benefits.md`, talents' and creatures' tables in values;
  `skills.md` says weapon skills grow by the same rolls; a worked example of `auto_at` and
  `gain`. `wiki/TERMS.md` updated for "rank".

## 12. Saves, replays, determinism

Saves are pinned to the version: `Training { rank, marks }` becomes `Trained { value, marks }`
with no shim; the release carrying slice 1 is a version bump (the integrator's call). Slice 1
moves no hash (the same numbers ×10 and the same draws). Slice 3 moves replays that fight
(level-up rolls and automatic rolls on weapons, `levels_rng`); they are re-created with the
reason named. Everything stays in core, deterministic, no `HashMap` iteration (`WeaponSkills`
keeps its ordered vector or becomes a `BTreeMap` like `Skills`).

## 13. Build slices

Each test-first: the PR names the failing test and how it failed.

1. **The scale, no balance change.** `Trained { value, marks }` for weapon skills; every reader of
   §8 on values; data ×10 (classes, races, creatures, animated, talents, weapon abilities,
   dummies, tuning); benefits read at `value / 10`'s rank list; growth still the need curve, +10
   a step. Red first: "long blades at value 37 gives rank 3's to-hit" (fails to compile, then to
   read); "Brace needs spears value 50". Every existing test, ×10 in its literals, unchanged.
   Wiki and the `W` screen show values (×10).
2. **Benefits as curves.** The 11-number shorthand and the pair form read by `skills::Growth`;
   the loader checks the pair form. Red first: "great blades at value 94 adds damage 10";
   "a pair-form `sneak` step at 25". No hash moves (values are still tens).
3. **Growth by rolls.** `[auto_at]` curves, `[rolls] gain` (regular `soft_cap` → `gain`), the
   ladder in percent of `auto_at`, `mark_weapon` (appears at 1), `advance:` for weapon ids,
   `roll_skill` shared, `known_for` and +1 for weapon rows, the `[curves]` table removed. Red
   first: "a first dagger mark adds daggers at value 1"; "advance:long_blades spends a level
   roll"; "long blades rolls by itself at `auto_at`"; "a roll at value 75 adds a quarter". The
   PR re-runs the pacing (§6) on the data and states it; replays re-created.
4. **One Skills screen.** Sections, `W` opening it at Weapons, the level-up list's sections, the
   Magic page's caster-style list moved; text snapshots in `screen_snapshots.rs`.
5. **Wiki and docs.** The generated tables, the pages, `docs/dev/weapon-skills.md`,
   `docs/dev/skills.md`, `spec/12-character.md`. (Each slice already updates what it changes;
   this one is the prose pass and the worked examples.)

Order: 1 → 2 → 3 → 4; 5 alongside. #2821 after 1.

## 14. Questions for the owner

1. **Past master.** Benefits are level past value 100 and `gain` there divides by 10, so a weapon
   skill past 100 creeps and gives nothing more. Keep that (rank 10 as the ceiling of benefits),
   or should weapon benefits keep growing past 100 the way some regular skills' do (for example
   +1 to hit every 50 points)?
2. **How high is "pretty high".** With `auto_at` at three times today's marks, fighting alone
   ends at about 74 by level 45 (today 100) and one roll a level restores today. Is that the
   strength of incentive you want, or should fighting alone fall further behind (factor 4–5)
   or less (factor 2)?

## 15. Choices made along the way

- Shared growth and scale, separate benefit tables (§3), not one registry of skills.
- The ladder read in percent of `auto_at`, so one ladder serves both groups and the regular
  skills read exactly as today.
- `soft_cap` generalised to a `gain` divisor curve: the regular skills' data says the same.
- Benefits interpolate; the integer step lists stay at the tens; no content rebalance now.
- Regular skills do not appear on a first mark (§7).
- `W` kept as a shortcut into the merged screen.
- Caster styles share the factor and `gain` with weapons.
