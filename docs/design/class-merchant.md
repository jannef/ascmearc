# The Merchant enhances shared systems (#2806)

Part of #2791. Round 3, written against `origin/main` 3d6184bb7 and amended to the owner's ruling
of 2026-12-07. Paths are under `assets/data/` and `crates/ascmearc-core/src/` unless given in
full.

**What came before.** Rounds 1 and 2 were approved by the owner on 2026-12-06 and are built:
investing opened to everyone at Factor Wulfrun (#3051), and Deep pockets was removed (#3042). The
owner then put investing back to the merchant's own (#3101, built by #3138): *"investing -> revert
to merchant only"*. That ruling is settled, and this round does not reopen it. Rounds 1 and 2
kept Merchant's eye as the merchant's own, on #816. That left it as the one Merchant mechanic no
one else could reach, so this round asked how it becomes common.

## The owner's ruling (2026-12-07, verbatim)

> tie the idetification abilitu to appraise, merhants get no special treatment, but perhaps their
> apprise gets +25% treatment from level 1 / take appraise out from thief, craftsperon, wizard and
> aristocrat. make it sometimes with bard. / approve with these changes

This round is built as the ruling says. It answers the draft's open questions (below).

## Summary

- **The common system: the identification look is Appraise's use.** Anyone with Appraise at 50 or
  more (a number in data) can look over a thing they carry and learn what it is. It works as the
  merchant's ability does today: the time of a reading, no mana, no limit. This is the pattern of
  the craftsperson's Rig and the bard's Throw your voice: a class's action goes to its skill.
- **The merchant gets no special treatment.** The talent `merchants_eye` and its level-12 row go.
  The look is had only through Appraise, by the merchant as by anyone.
- **The merchant learns Appraise faster:** a quarter more Appraise training marks from level 1,
  by the mechanism that gives the wizard a quarter more marks in the schools of magic (Arcane
  training's `school_marks`, #3109–#3114).
- **Fewer classes start with Appraise.** The thief, the craftsperson, the wizard and the
  aristocrat lose it; the bard has it only by chance. The merchant is the one class that always
  starts with it.
- **Every player gains** an identification that grows from their own skill. Anyone who trains
  Appraise reaches it without a scroll, a spell, or Wulfrun's fee of 100 gold an article.
- **Machinery:** 1 `had_by` arm, 1 entry in `Ability::source`, a `[merchants_eye]` section in
  `rules/tuning.toml` (`skill`, `from`), and an optional `skill` on the existing `school_marks`
  effect. **Removed:** the `merchants_eye` talent and its effect kind.
- **Unchanged:** Haggler's shop favour, Invest (#3101), Pack mule, the kit, and the commoner.

## What the merchant has today (verified)

Class table: `classes/15-merchant.toml:12-17`.

| Row (level) | Where | Shared? | Verdict |
|---|---|---|---|
| Haggler (1) | `talents/haggler.toml` (`favour_percent` 15) | yes: favour is everyone's, from Presence, Negotiation's `bargain` and the talents (`world/people/shop.rs:257-258`); Diplomat has the same effect (`talents/diplomat.toml`) | stays, an enhancer (#787); also carries the Appraise marks (§2) |
| Invest (1) | `talents/invest.toml`; the gate is `invests()`, `world/classes/invest.rs:126` | no, by the owner's ruling | stays the merchant's (#3101, settled) |
| Pack mule (6) | `talents/pack_mule.toml`, a Grit pick | yes | stays |
| Merchant's eye (12) | `talents/merchants_eye.toml`; `world/classes/merchants_eye.rs` | **no**: `Ability::Class` is had only through the talent (`ability.rs:748-751`) | **becomes Appraise's use** (§1); the talent and the row go |

Identification is already shared: Appraise tells a carried thing now and then each hour
(`skills/appraise.toml`, the `identify` benefit, 2 % to 20 %), and there is a scroll
(`objects/scroll_of_identify.toml`), a spell (`spells/identify.toml`), a prayer's use (`prayer.toml:189`)
and Wulfrun's paid appraisal (`campaigns/ascmearc/data/dialogue/ceaptun.toml:292-304`). Only the
look on demand was the merchant's.

The look is not a spell-like. It draws no mana and is a careful look by a trained eye, so it
belongs to a skill, as Throw your voice does, and does not become a spell.

## 1. The identification look, Appraise's use

| Rule | Now | After |
|---|---|---|
| Who | holders of the talent: the merchant from 12 | anyone whose Appraise is at `from` or more (`skill_value_of`, `world/turn/actor.rs:619`, which counts what lifts it, such as the `of_appraisal` affix); no talent gives it |
| What, cost | identifies one carried stack as the scroll does, for the time of a `read` (`content/class.rs:730`); no check, no mana, no cooldown | unchanged |
| Where it is listed | the abilities menu's Class group | the Skill group, as Rig, Make do and Field forge are (`ability.rs:954-956`) |
| Data | none | `rules/tuning.toml`: `[merchants_eye] skill = "appraise"`, `from = 50` (1 to 200) |

The code is one arm in `Ability::had_by` (`ability.rs:731`), beside Rig's, and Mark's bar
(`ability.rs:790`, `rules/mark.toml` `skill`, `from`) is its model:

```rust
// The identification look is Appraise's from `from` (#2806).
Ability::Class(ClassActive::MerchantsEye) => {
    let t = &content.tuning().merchants_eye;
    actor.skill_value_of(content, t.skill) >= t.from
}
```

`may_use_class` already goes through `had_by` (`world/classes/class_ability.rs:142-156`), so the
use path, the refusals and the training (`StatUse::Identified`) do not change. The look gets its
own description in the abilities menu (`msg::ability_description`), as Rig has, since no talent
describes it any more. The `merchants_eye` talent effect (`FortuneEffect::MerchantsEye`) has no
holder left and is removed with the talent.

**The name** may stay "Merchant's eye": a thief may have a merchant's eye, and keeping it spares
id and language churn. The build keeps it unless it reads wrong, and then says so on its PR for
the owner.

**Why a bar of 50, and not "trained at all"** as for Rig and Throw your voice: with no bar,
anyone trained in Appraise would identify everything for free from level 1, and the scroll, the
spell and Wulfrun's service would be worth little. Mark's bar is 30 Survival. Identifying is
worth more, so the bar is higher. The owner's ruling keeps the draft's bar.

## 2. The merchant's Appraise marks

The wizard's Arcane training gives a quarter more training marks in every school's skill: its
effect `school_marks { value = 25 }` (`talents/arcane_training.toml`) adds 25 to the race's
`skill_marks_percent` in `World::mark_skill` (`world/character/skill_roll.rs:289-306`). The
merchant reuses exactly that addition, for Appraise:

- `school_marks` takes an optional `skill`. Without it, it reads as now (every school's skill).
  With it, it counts for that one skill only. `GrowthMods` keeps the named ones beside
  `school_marks`, and `mark_skill` adds them in the same place.
- Haggler, the merchant's level-1 class talent, gains `{ kind = "school_marks", skill =
  "appraise", value = 25 }`. A haggler's trade is knowing what goods are worth. Putting it on
  Haggler adds no talent and no row.
- A merchant of a plain race (100) counts 125 Appraise marks where anyone else counts 100, from
  level 1. A human (125) counts 150.

## 3. Who starts with Appraise

| Class | Now | After |
|---|---|---|
| Merchant | `2d6+10`, known for it | unchanged |
| Bard | `2d4+4`, always | by chance: `optional_skills` `appraise = { chance = 30, dice = "2d4+4" }` |
| Thief | `2d4+4` | none |
| Craftsperson | `2d4+4` | none |
| Wizard | by chance (20 %, `2d4`) | none |
| Aristocrat | by chance (20 %, `2d4`) | none |

A character of any class can still get Appraise from a race (`races.toml:314`) or a background
(`background/*.toml`), and train it from there. Starting rolls move with these changes. Saves are
pinned to the version, with no shim.

## 4. What is left of the merchant

| Level | Now | After |
|---|---|---|
| 1 | Haggler | Haggler, now with a quarter more Appraise marks |
| 1 | Invest | Invest |
| 6 | Pack mule | Pack mule |
| 12 | Merchant's eye | — |

The kit and the skills stay as they are (Appraise and Negotiation `2d6+10`, both `known_for`,
`classes/15-merchant.toml:6-7`). The merchant starts at Appraise 12 to 22 and learns it fastest,
so the merchant reaches the look sooner than others, but has nothing they cannot reach. The kit's
scroll of identify stays. It is a ware to sell as much as a tool.

## Owner rulings relied on (verbatim)

- 2026-12-07 (this round): quoted above.
- #816 (2026-11-02): "get rid of identification talents. give item identification as an ability
  to merchant class". The 2026-12-07 ruling replaces its second half: the look is Appraise's now.
  Its first half holds: no identification talent comes back.
- #787 (2026-11-01): "purge most of shop favour class abilities, leave one for merchant (and that's
  all)". Haggler stays, with the same favour.
- #3101 (2026-12-06): "investing -> revert to merchant only". Settled. Invest is untouched.
- The commoner is not touched.

## Slice (test first; one PR)

1. **The look is Appraise's from 50; the merchant's Appraise marks; Appraise's classes** (core,
   data, en and fi, docs, spec, wiki).
   - Red, in `world/classes/merchants_eye_tests.rs`:
     `anyone_with_appraise_at_from_looks_things_over`: a character with no talents and Appraise
     at `from` identifies a carried ring for the time of a reading (red today: "You have no such
     ability."). Its pair, `below_from_it_is_refused`, guards the bar. The tests that the
     merchant gains the talent at level 12 go with the talent.
   - Red, beside Arcane training's (`world/character/skill_roll_tests.rs`): a merchant's
     Appraise marks are 1.25 times a non-merchant's for the same use.
   - Red, in `world/classes/class_tests.rs`: the thief, the craftsperson, the wizard and the
     aristocrat start without Appraise, and the bard has it only by chance.
   - Code: the `had_by` arm, MerchantsEye in `Ability::source`'s Skill arm and its own
     description, the `[merchants_eye]` tuning (`content/tuning.rs`, checked as
     `throw_voice.range` is, `:264`), `school_marks`'s optional `skill`; the `merchants_eye`
     effect removed.
   - Data: `rules/tuning.toml`, `classes/15-merchant.toml` (row 12 removed),
     `talents/merchants_eye.toml` removed, `talents/haggler.toml`, the four classes and the bard,
     `talents/README.toml`. Each text is in en and in fi (`assets/lang/fi/data/talent.toml`,
     stamped).
   - Snapshots: `abilities_menu_merchants_eye` (`crates/ascmearc/src/ui/screen_snapshots/abilities.rs`)
     reaches the look by Appraise, not by `xp:40000`, and lists it under Skill; character
     creation and class snapshots move with the starting skills.
   - Docs: `spec/12-character.md:136` (Appraise's line), `docs/dev/progression.md:32,206`,
     `docs/dev/magic-items.md:88`. Wiki: `class-merchant.md`, `skills.md` (Appraise),
     `magic-items.md:195`, `scrolls.md:71`, `wands-and-rods.md:43`, the class pages of the
     five classes whose skills change, and `xtask/src/wiki/talents/` for Haggler's new effect.
   - Determinism: a fresh replay, `--create` then `--verify`.

## The draft's open questions, answered by the ruling

1. **Should Merchant's eye become Appraise's use?** Yes: "tie the idetification abilitu to
   appraise".
2. **The bar: Appraise 50, or trained at all?** The ruling did not change the draft's bar: 50,
   in data.
3. **The merchant's row: level 1 or 12?** Neither: "merhants get no special treatment". The row
   and the talent go; the merchant gets a quarter more Appraise marks from level 1 instead.
4. **Keep the name "Merchant's eye"?** It may stay; the build keeps it unless it reads wrong, and
   then says so on its PR for the owner.
