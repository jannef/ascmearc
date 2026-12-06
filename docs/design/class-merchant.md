# The Merchant enhances shared systems (#2806)

Part of #2791. Round 3, written against `origin/main` 3d6184bb7. Paths are under `assets/data/`
and `crates/ascmearc-core/src/` unless given in full.

**What came before.** Rounds 1 and 2 were approved by the owner on 2026-12-06 and are built:
investing opened to everyone at Factor Wulfrun (#3051), and Deep pockets was removed (#3042). The
owner then put investing back to the merchant's own (#3101, built by #3138): *"investing -> revert
to merchant only"*. That ruling is settled, and this round does not reopen it. Rounds 1 and 2
kept Merchant's eye as the merchant's own, on #816. That leaves it as the one Merchant mechanic no
one else can reach, so this round asks how it becomes common.

## Summary

- **The common system: Merchant's eye becomes Appraise's use.** Anyone with Appraise at 50 or
  more (a number in data) can look over a thing they carry and learn what it is. It works as the
  merchant's ability does today: the time of a reading, no mana, no limit. This is the pattern of
  the craftsperson's Rig and the bard's Throw your voice: a class's action goes to its skill.
- **The merchant enhances it** by having the look from level 1, whatever their Appraise. The
  talent `merchants_eye` stays and still gives it. Only its row moves from level 12 to level 1.
  It is the Pick lock pattern: the skill **or** a talent (`ability.rs:761-764`).
- **Every player gains** an identification that grows from their own skill. A thief, a bard or a
  craftsperson who trains Appraise reaches it without a scroll, a spell, or Wulfrun's fee of 100
  gold an article.
- **Machinery:** 1 `had_by` arm, 1 entry in `Ability::source`, and a `[merchants_eye]` section in
  `rules/tuning.toml` (`skill`, `from`). **Removed:** nothing.
- **Unchanged:** Haggler, Invest (#3101), Pack mule, the kit, the skills, and the commoner.

## What the merchant has today (verified)

Class table: `classes/15-merchant.toml:12-17`.

| Row (level) | Where | Shared? | Verdict |
|---|---|---|---|
| Haggler (1) | `talents/haggler.toml` (`favour_percent` 15) | yes: favour is everyone's, from Presence, Negotiation's `bargain` and the talents (`world/people/shop.rs:257-258`); Diplomat has the same effect (`talents/diplomat.toml`) | stays, an enhancer (#787) |
| Invest (1) | `talents/invest.toml`; the gate is `invests()`, `world/classes/invest.rs:126` | no, by the owner's ruling | stays the merchant's (#3101, settled) |
| Pack mule (6) | `talents/pack_mule.toml`, a Grit pick | yes | stays |
| Merchant's eye (12) | `talents/merchants_eye.toml`; `world/classes/merchants_eye.rs` | **no**: `Ability::Class` is had only through the talent (`ability.rs:748-751`) | **becomes Appraise's use** (§1) |

Identification is already shared: Appraise tells a carried thing now and then each hour
(`skills/appraise.toml`, the `identify` benefit, 2 % to 20 %), and there is a scroll
(`objects/scroll_of_identify.toml`), a spell (`spells/identify.toml`), a prayer's use (`prayer.toml:189`)
and Wulfrun's paid appraisal (`campaigns/ascmearc/data/dialogue/ceaptun.toml:292-304`). Only the
look on demand is the merchant's.

Merchant's eye is not a spell-like. It draws no mana and is a careful look by a trained eye, so it
belongs to a skill, as Throw your voice does, and does not become a spell.

## 1. Merchant's eye, Appraise's use

| Rule | Now | After |
|---|---|---|
| Who | holders of the talent: the merchant from 12 | anyone whose Appraise is at `from` or more (`skill_value_of`, `world/turn/actor.rs:619`, which counts what lifts it, such as the `of_appraisal` affix), **or** a holder of the talent: the merchant from 1 |
| What, cost | identifies one carried stack as the scroll does, for the time of a `read` (`content/class.rs:730`); no check, no mana, no cooldown | unchanged |
| Where it is listed | the abilities menu's Class group | the Skill group, as Rig, Make do and Field forge are (`ability.rs:954-956`); still Class for the talent's holder (`Ability::source_for`, `ability.rs:990`) |
| Data | none | `rules/tuning.toml`: `[merchants_eye] skill = "appraise"`, `from = 50` (1 to 200) |

The code is one arm in `Ability::had_by` (`ability.rs:731`), beside Rig's, and Mark's bar
(`ability.rs:790`, `rules/mark.toml` `skill`, `from`) is its model:

```rust
// Merchant's eye is Appraise's from `from`, and the talent's holder's (#2806).
Ability::Class(ClassActive::MerchantsEye) => {
    let t = &content.tuning().merchants_eye;
    actor.talent_mods(content).has_active(ClassActive::MerchantsEye)
        || actor.skill_value_of(content, t.skill) >= t.from
}
```

`may_use_class` already goes through `had_by` (`world/classes/class_ability.rs:142-156`), so the
use path, the refusals and the training (`StatUse::Identified`) do not change. The name stays
Merchant's eye (Q4).

**Why a bar, and not "trained at all"** as for Rig and Throw your voice: five classes start
trained in Appraise (bard, thief, craftsperson and merchant always; wizard and aristocrat by
chance; `classes/*.toml`). With no bar, every bard and thief would identify everything for free
from level 1, and the scroll, the spell and Wulfrun's service would be worth little. Mark's bar is
30 Survival. Identifying is worth more, so the bar is higher.

## 2. What is left of the merchant

| Level | Now | After |
|---|---|---|
| 1 | Haggler | Haggler |
| 1 | Invest | Invest |
| 1 | — | Merchant's eye (moved from 12) |
| 6 | Pack mule | Pack mule |
| 12 | Merchant's eye | — |

The kit and the skills stay as they are (Appraise and Negotiation `2d6+10`, both `known_for`,
`classes/15-merchant.toml:6-7`). The merchant starts with what others reach by training: a
merchant at level 1 knows goods as a thief does at Appraise 50. The kit's scroll of identify
stays. It is a ware to sell as much as a tool.

## Owner rulings relied on (verbatim)

- #816 (2026-11-02): "get rid of identification talents. give item identification as an ability
  to merchant class". The merchant keeps it as a class ability, from level 1 now. Anyone else
  reaches it only through a skill, never a talent, so no identification talent comes back.
  Opening it to others still changes this ruling: Q1.
- #787 (2026-11-01): "purge most of shop favour class abilities, leave one for merchant (and that's
  all)". Haggler stays.
- #3101 (2026-12-06): "investing -> revert to merchant only". Settled. Invest is untouched.
- The commoner is not touched.

## Slice (test first; one PR)

1. **Merchant's eye is Appraise's from 50** (core, data, en and fi, docs, wiki).
   - Red, in `world/classes/merchants_eye_tests.rs`:
     `anyone_with_appraise_at_from_looks_things_over`: a character with no talents and Appraise
     at `from` identifies a ring for the time of a reading (red today: "You have no such
     ability."). Its pair, `below_from_without_the_talent_it_is_refused`, guards the bar.
     `the_merchant_gains_it_at_level_twelve` becomes `..._at_level_one`.
   - Code: the `had_by` arm, MerchantsEye in `Ability::source`'s Skill arm, the `[merchants_eye]`
     tuning (`content/tuning.rs`, checked as `throw_voice.range` is, `:264`).
   - Data: `rules/tuning.toml`, `classes/15-merchant.toml` (row 12 → 1),
     `talents/merchants_eye.toml`'s description, and the ability's description. Each is in en and
     in fi (`assets/lang/fi/data/talent.toml`).
   - Snapshots: `abilities_menu_merchants_eye` (`crates/ascmearc/src/ui/screen_snapshots/abilities.rs`)
     needs no `xp:40000` any more, and the `abilities` dump row reads `(skill)` for a non-merchant.
   - Docs: `spec/12-character.md:136` (Appraise's line), `docs/dev/progression.md:32,206`,
     `docs/dev/magic-items.md:88`, `talents/README.toml:656`. Wiki: `class-merchant.md`,
     `skills.md` (Appraise), `magic-items.md:195`, `scrolls.md:71`, `wands-and-rods.md:43`,
     with `xtask/src/wiki/talents/fortune.rs:125` reading `from`.
   - Saves are pinned to the version, with no shim.

## Open questions for the owner

1. **Should Merchant's eye become Appraise's use?** The 2026-12-06 approval kept it the
   merchant's own, on #816. **Recommended: yes.** It is the one Merchant mechanic left that no
   one else can reach, and the craftsperson's and the bard's actions went to their skills the
   same way. The alternative is to keep it the merchant's own, as approved, and close #2806 with
   no change.
2. **The bar: Appraise 50** (`from`, in data). **Recommended: 50.** The other choice is "trained
   at all", as for Rig and Throw your voice. That makes identifying free for every bard and thief
   from level 1.
3. **The merchant's row: level 1** (from 12). **Recommended: level 1.** Merchants start at
   Appraise 12 to 22 and are known for it, so at 12 they would often have reached 50 already, and
   the row would give nothing.
4. **The name stays "Merchant's eye"** for everyone (no id or lang churn, and a thief may have a
   merchant's eye). **Recommended: keep it.** The other choice is to rename the use (for example
   "Look over") and keep "Merchant's eye" as the talent's name.
