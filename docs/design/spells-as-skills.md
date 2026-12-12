# Spells are skills learned from grimoires

**Built; this file is history.** Current behaviour is in `spec/11-magic.md` (the spells bullets)
and `docs/dev/spells.md` "Values" and "Learning".

Design for #3359 (milestone 0.29.0). A draft PR touching only this file; merging it approves the
design. Built as **one PR after #3358** ("Skills: no automatic roll …") merges: the rank path is
replaced and deleted in the same PR (owner rule: replacements in one piece).

## 1. Summary

The owner (2026-12-12): "make spells just regular skills learned from grimoires. give reading a
grimoire of known skill the effect of some marks and immediate free roll after."

A spell known stops having a **rank** (1 to 10) and has a **value** with **marks**, the same
`Trained` every skill has (after #3358: no automatic roll, marks capped at 255 and drained only by
a spent roll). Old rank r is value 10·r, so on day one every rank reader (the spell's table, the
miscast ease, the study's difficulty and time) gives exactly what it gives today. What changes is
growth:

| | Today | After |
|---|---|---|
| Learned from the grimoire | rank 1 | value 10, no marks |
| Re-read the grimoire, check made | +1 rank | +`marks` (128) marks, then a free roll at once |
| Re-read, check failed | nothing, may crumble | the same |
| Casting it | trains nothing in the spell | 1 mark per own cast |
| A level-up roll | cannot go to a spell | may be spent on a spell (`advance:fireball`) |
| The top | rank 10 | the skills' generic cap, 255 (`MAX_VALUE`); the table is level from 100 (owner, §5) |

The owner's approved recommendations, kept as written: (1) the re-read keeps the whole study check
(time, difficulty, crumbling), success gives marks and the free roll, failure nothing; (2) a read
gives a fixed number of marks, about half the cap; (3) the school skill stays the bonus to
casting and learning checks, the spell's own value gives its `[spell.ranks]` table; (4) spells are
shown on the Magic page, not in the Skills screen's list.

## 2. What exists today (verified)

| Fact | Where |
|---|---|
| `Actor::spells: BTreeMap<SpellId, u8>`, the rank; a class's (or race's) spell never deepened is absent and reads rank 1; rank 0 = a class spell forgotten | `world/turn/actor.rs` (field), `world/magic/spell_rank.rs` |
| `MAX_SPELL_RANK = 10` | `content/spell_rank.rs` |
| `[spell.ranks]`: entries `"2"`…`"10"`, what each rank adds, cumulative (`Ranks::at`); 80 of 83 spell files have one | `content/spell_rank.rs`, `assets/data/spells/*.toml` |
| Only an own cast reads the rank (`Actor::rank_mods` in `Actor::spell_mods`); a scroll, a wand, a creature cast at rank 1 | `world/magic/spell_mods.rs`, `spell_rank.rs` |
| Deepening: the read of a known spell, rank-sought × the learning time, difficulty + `per_rank` (2) × ranks held; made: +1 rank and the grimoire crumbles; failed: no mishap, crumbles by `crumble` (25 %) | `world/magic/learn.rs`, `StudyRules::rank_difficulty` in `content/learning.rs`, `assets/data/study.toml` |
| Miscast check: difficulty − `rank_ease` (1) × (rank − 1) | `MiscastRules::difficulty` in `content/miscast.rs`, `world/magic/miscast.rs` |
| Miscasts `rank_loss` (`stumble` 1, `falter` 2; never below rank 1) and `forget` | `world/magic/forget.rs`, `assets/data/miscasts/` |
| Casting marks the school skill and Spellcraft (`on = "cast", chance = 25`), study marks the school skill | `assets/data/skills/*.toml` |
| A level-up roll: `World::roll_skill` on a `SkillRef` (`Skill`, `Weapon`), the `[ladder]` die by marks, `[rolls] gain`, `spend` 50 % of the marks | `world/character/skill_roll.rs`, `skills.rs`, `assets/data/skills.toml` |
| The skill-scale precedent: weapon ranks became value 10·r, their per-rank lists read as points of a curve over value | `docs/design/skill-scale.md` §1, `skills.rs` `Growth::curve` |

## 3. The answers

### 3.1 The rank table as a curve over value

`[spell.ranks]` stays **as written in all 80 files** (the skill-scale precedent: the weapon lists
stayed, read anew). Entry `"N"` is the point at value **10·N**; value 10 (and below) is nothing.
Each field of `SpellMods` runs straight between the cumulative sums at neighbouring points,
rounded down, and is level from 100 on: `Ranks::at(rank)` becomes `Ranks::at_value(value)`. A
whole-number step (`dice = 1` at `"5"`) still arrives whole at value 50; a percent (`mana_off = 10`
at `"6"`) spreads over 50 to 60. The loader's checks are unchanged. Fireball at value 45: cells 1,
reroll 1, bonus 2, dice 0 (the die comes at 50).

### 3.2 The learned starting value

**Value 10, no marks** — today's rank 1, so the first learning gives what it gives today, and the
first-learning XP (`wiki/src/experience.md`) is unchanged. A class's or race's spell, never
trained, is absent from the map and reads value 10, as today it reads rank 1.

### 3.3 Re-reading the grimoire of a spell known

The same study as today's deepening, read on the value:

| | Formula (day one equal to today's) |
|---|---|
| Time | learning time × (min(value ÷ 10, 9) + 1) (today: × the rank sought, at most 10) |
| Difficulty | spell difficulty + `per_rank` × min(value ÷ 10, 9) (today: × the ranks held, at most 9) |
| Made | `marks` marks (new key in `study.toml`, 128; counted through `World::mark_skill`, so the race's `skill_marks_percent` applies), saturating at 255; then **one free roll at once** through `World::roll_skill`: the same die, `levels_rng`, words ("Your Fireball improves."), and spend as a level-up roll; no `Due` touched. The grimoire crumbles. |
| Failed | the time gone, no mishap, the grimoire crumbles by `crumble` — as today |
| Refused, no time | the spell at value 255, the generic cap ("You know all there is of Frost.", as today at rank 10) |

÷ is whole division. Time and difficulty level at value 90, today's last deepening, so a read past
100 stays possible (it buys marks and a roll; the table gives nothing more there). Order of draws: the check's two (gameplay stream), then the roll's
(`levels_rng`, its own stream), then the crumbling's one on a failure, so no other draw moves.

Computed on **today's** `[ladder]` (marks as percent of 100): 128 marks reach step `3d4` (7.5 on
average), so a read is about +7 value where today it is +10; #3358 re-reads the ladder on 0–255,
and the read's step moves with it. `marks` is data, tuned by the balance probe in the build PR.

### 3.4 Marks per cast

**1 mark per own cast** of the spell that goes off (paid with own mana; a fizzle trains no school,
`world/magic/miscast.rs`, and so no spell), through `World::mark_skill`, so the race's percent applies. Scrolls, wands,
and flasks mark nothing in the spell. Arcane training's `school_marks` stays on the school skill
only (no new talent reach). The number is one new key, `cast_marks = 1` in `spells.toml`.

So a spell cast about 128 times since its last roll reaches the read's step by casting alone, and
one cast often (a Magic missile) reaches the top step (255); a spell kept for emergencies rolls
small unless its grimoire is read.

### 3.5 Spending level-up rolls on spells

- `SkillRef` gains `Spell(SpellId)`. `advance:<spell id>` (no spell id collides with a skill or
  weapon skill id today; the loader refuses a collision) spends a roll on a spell known below 255.
- The roll is the skills' own: `Ladder::die(step(marks))` on the one `[ladder]` (#3358's 0–255
  reading), `spend` 50 % of the marks. **No known-for step and no +1** (no class or race lists a
  spell; nothing reaches spells that does not reach them today). `gain`'s divisor applies as to any
  skill (whole below 100, halved from 100).
- The value stops only at the skills' generic `MAX_VALUE` (255), as any skill's (owner, §5); no
  spell-only cap.
- The level-up screen's skill-roll step lists the spells known below 255 after the fighting
  styles, under the Magic page's heading "Spells", each with its value, meter, and dice, as the
  other sections. `levelup:auto` is unchanged (the first trained skill).

### 3.6 Forgetting and lost value

| Case | After |
|---|---|
| `forget` a learned spell | its entry goes, marks with it (as today) |
| `forget` a class's or race's spell | an entry at **value 0** (as today's rank 0): not known, not listed, not cast |
| Learned again | from its grimoire at value 10, no marks, as the first time (as today) |
| `rank_loss` | renamed **`value_loss`**, `ranks` → **`points`** (`stumble` 10, `falter` 20): the value falls by `points`, never below 10; marks kept |

Value 0 never means a known spell: learning starts at 10 and loss stops at 10.

### 3.7 Scrolls, wands, and creatures

No value at all, which reads as value 10: nothing from the table, no miscast ease (a scroll or a
wand makes no miscast check anyway). A creature's spells are its type's list, never
`Actor::spells` (`forget.rs`), so creatures cast at value 10 exactly as they cast at rank 1 today.
No constant is added: "not an own cast" is `CastBy`, as now.

### 3.8 The miscast ease

`MiscastRules::difficulty` reads the value: ease = `rank_ease` × ((value − 10) ÷ 10), level from
100 — the same numbers. `rank_ease` keeps its name and value (1 for every 10 points above 10).

### 3.9 Saves and the memory form

`Actor::spells: BTreeMap<SpellId, Trained>`, the one `Trained` of #3358 (value and marks). One
byte more per entry than today's `u8`; only spells learned, trained, or forgotten from a class are
stored. Saves are pinned to the version, so there is no conversion (`docs/dev/merging.md` "The
save format"). Replays that deepen a spell or cast one change their hash (marks, the free roll's
`levels_rng` draws); the build PR re-creates those it names.

`MAX_SPELL_RANK` is deleted with no replacement: a spell's value is capped by the skills'
generic `MAX_VALUE` (255), and the table's last point ("10", value 100) is only where its curve
levels.

### 3.10 What the player sees (en and fi)

The Magic page's rank column becomes the Skills screen's row form: the value as a number and the
dimmer meter (`skills::progress`), read from perception (`PerceptionView::own_spell_rank` →
`own_spell`, a `Trained`). No benefit numbers, as now.

| Key | en today → after | fi today → after |
|---|---|---|
| `ui/magic_screen` `rank` | "rank {rank}" → **deleted** (the bare number) | "aste {rank}" → deleted |
| `ui/object_screen` `deepening` | "Deepening {spell} to rank {rank} of {max}" → "Deepening {spell}" | "{spell:Gen} syventäminen asteelle {rank}/{max}" → "{spell:Gen} syventäminen" |
| `ui/object_screen` `mark_rank` | "rank {rank} of {max}: {chance}" → renamed `mark_deepening`, "deepening: {chance}" | "aste {rank}/{max}: {chance}" → "syventäminen: {chance}" |
| `messages/describe` `grimoire_known` | "You know it at rank {n} of {most}: reading it would deepen it." → "You know it: reading it would deepen it." | "Osaat sen tasolla {n}/{most}: …" → "Osaat sen: sen lukeminen syventäisi taitoasi." |
| `messages/describe` `grimoire_known_all` | "You know it at rank {most} of {most}: it has nothing more to teach." → "You know it fully: it has nothing more to teach." (at 255) | → "Osaat sen täysin: sillä ei ole enää mitään opetettavaa." |
| `messages/magic` `words_settle_deeper` | "The words settle deeper: you know {spell} at rank {rank} of {most}." → "The words settle deeper." (then the roll's own "Your {skill} improves.") | → "Sanat painuvat syvemmälle." |

Unchanged: `know_all_of`, `words_add_nothing` ("The words add nothing new."), the miscast's "You know Fireball less well than
you did."; the level-up screen's "Spells" heading reuses `ui/magic_screen` `spells`.

### 3.11 The wiki

| Page | Change |
|---|---|
| `learning-spells.md` | "Spell ranks" becomes "How well you know a spell": value from 10 (the table grows to 100, the value goes on to 255), marks from casting and from each read, the free roll, level-up rolls on spells; the deepening paragraph's times and difficulties by value |
| generated `spell-ranks.md` (`xtask/src/wiki/spells.rs`) | the table by value (20 … 100) |
| generated `deepening.md` (`xtask/src/wiki/learning.rs`) | time and difficulty by value held, 10 … 90 |
| `miscasts.md` | the ease "−1 for each 10 points of the spell's value above 10"; lost ranks → lost value, never below 10 (`xtask/src/wiki/miscast.rs` words) |
| `spellcasting.md`, `magic.md`, `schools.md`, `races.md` | "rank" → the spell's value; the Magic page's row |
| `polymorph.md` | Bear shape's extra degrees at values 20, 50, 80 |
| `skills.md`, `experience.md` | skill rolls may go to a spell; spells are on the Magic page |
| `TERMS.md` | the "Spell rank" row → "A spell's value, deepening a spell" |

Dev docs: `docs/dev/spells.md` (ranks), `skills.md` (`SkillRef::Spell`), `screens.md` (the read
list and the Magic page), `cli.md` (`advance:` takes spell ids; the `spells` dump's `rank` →
`value`, `marks`), `progression.md`, `spec/11-magic.md` (the rank bullets).

### 3.12 Code deleted (the rank path)

- `Actor::spell_rank`, `set_spell_rank`, `rank_mods`, `rank_sought`; `forget.rs`'s
  `miscast_rank_loss` (becomes the value loss); `World::deepen_spell`'s rank; `Lesson::rank` and
  `Odds::rank` (the read list's "rank 3 of 10"); `StudyRules::rank_difficulty` (re-read on value);
  `MAX_SPELL_RANK`; `MishapEffect::RankLoss`; the rank reading in `magic/describe.rs`,
  `dump/spells.rs`, `perception/truth.rs`, `ui/magic_screen.rs`, `ui/object_screen.rs`.
- Tests on ranks are rewritten on values: `spell_rank_tests.rs`, `forget_tests.rs`,
  `learn_tests.rs`, `necromancy_rank_tests.rs`, `transmutation_rank_tests.rs`,
  `tests/spell_ranks_abjuration_enchantment_restoration.rs`, `racial_magic_tests.rs`.
- Added: `SkillRef::Spell`, `Ranks::at_value`, `study.toml` `marks`, `spells.toml` `cast_marks`,
  no new constant. No new system, screen, or stream.

## 4. Proof (test first)

- A read of a known spell, made: marks + `marks` (capped at 255), then one roll on `levels_rng`;
  failed: value and marks unchanged.
- An own cast marks the spell once; a scroll's or wand's cast does not.
- `advance:fireball` raises the value by the ladder's die at its marks; refused at 255; past 100 the spell's mods stay level.
- `Ranks::at_value(10·r) == Ranks::at(r)` for every spell and r (the day-one equality), and a
  point between runs straight, rounded down.
- `forget` of a class spell writes value 0; `value_loss` stops at 10.
- `cargo xtask balance`: a caster's spell values by level, main (ranks × 10) against the branch.

## 5. Questions for the owner

**A. Where a spell's value stops — decided (B).** The owner (2026-12-12): "no specific stopping
point. just generic enforced cap of 255". A spell's value is capped only by the skills' generic
`MAX_VALUE` (255), with no spell constant; grimoire reads and level-up rolls are allowed up to it
and refused only at 255, as for any skill at its cap. The rank table and the miscast ease stay
level from 100.

No question is left open.

## 6. Choices made along the way

- The rank table's files are not rewritten (keys read as 10·N), as the weapon lists were not.
- The first learning gives no marks and no roll: the owner's words are for a spell already known.
- No class step or +1 on a spell's roll, and Arcane training stays on the school skill: nothing
  reaches spells that does not today; a later talent may (a pitch, not this design).
- `rank_loss` renamed to `value_loss` with `points`, so no data says "rank" for a thing the game
  no longer has.
