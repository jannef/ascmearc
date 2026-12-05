# Ascmearc — The warrior enhances shared systems

Design document for #2803 (epic #2791), written against `origin/main` at 2dc1c3d66. This
revision follows the owner's direction on PR #2974 exactly, and replaces the earlier drafts:

> weapon drill - rename to something like "drilled" (not final name) and it gives +50% marks in
> weapon, armour and style skills / consolidate second wind and vigour, give the vigour talent at
> level 6 or something. / whirling charge - make it a talent requiring charge, and make charge a
> pickable talent with some suitable martial stat requirements / remove, put park these as
> unpickable talents that might come from some other source such as religion later: champion,
> battle rythm, weapon mastery / remove: drillmaster, shield line, armour drill

**Approved** by the owner (2026-12-05): *"yeah, merge winds, 13+13 sounds fine to me. approved"*.
So Vigour is Second wind and Veteran's wind merged (§3), and Charge needs Strength 13 and
Toughness 13 (§4).

Nothing here is built; §7 cuts it into slices. Every number is data and hidden in the game; the
wiki states it. Paths are relative to `assets/data/` for data and `crates/ascmearc-core/src/` for
code, unless they name another root.

## 1. Summary

The warrior's table goes from eleven abilities (`classes/11-warrior.toml:22-32`) to five:

| Level | Today | Proposed |
|---|---|---|
| 1 | Weapon drill | **Drilled** (placeholder name): +50% marks in weapon, armour, and style skills (§2) |
| 1 | Charge | **Charge**, now also pickable with stat requirements (§4) |
| 6 | Shield line | **Vigour**: Second wind and Veteran's wind merged into one talent (§3) |
| 12 | Veteran's wind | — (merged into Vigour) |
| 18 | Cleaving strike | Cleaving strike (unchanged) |
| 25 | Armour drill, Drillmaster | — (removed, §6) |
| 32 | Weapon mastery | — (parked, §5) |
| 40 | Battle rhythm | — (parked, §5) |
| 50 | Whirling charge | **Whirling charge**, now also pickable, needs Charge (§4) |
| 60 | Champion | — (parked, §5) |

A level whose entry goes gives nothing in its place. Picks come from `experience.toml`, not from
the table (`classes/README.toml:6`, #2807).

**Machinery added: none.** Drilled is Forge-born's existing effect (§2). Vigour is Second wind
renamed (§3). Charge and Whirling charge become pickable through `needs` (§4). "Parked" is the
existing `granted = true` flag with no table naming the talent (§5).

**Removed:** the class active Veteran's wind, its effect kind, and its code (§3). The talents
Drillmaster, Shield line, and Armour drill (§6). Drillmaster's global form of `weapon_stamina`,
which then has no user (§6).

## 2. Weapon drill becomes Drilled

How marks are counted today:

- A weapon or style attack calls `World::practise_at` (`world/combat/fight.rs:1253`). The marks
  earned are scaled by the stance (`:1269`), then by the talents through `OffenceMods::marks(role,
  marks)` (`:1271-1273`).
- Armour skills go through the same `practise`: struck (`world/combat/armour_skill.rs:73`) and a
  gestured cast (`:90`).
- `OffenceMods::marks` (`talent/offence.rs:552-558`) sums every `weapon_marks` effect whose
  `role` matches the skill's role, or which has no role, and scales by that percent, rounded to
  the nearest mark.
- Weapon drill is `{ kind = "weapon_marks", role = "melee", value = 25 }`
  (`talents/weapon_drill.toml:7`), so melee skills only.
- Forge-born is `{ kind = "weapon_marks", value = 50 }` (`talents/forge_born.toml:7`). With no
  role, it already covers every weapon skill, every style, and both armour skills (roles `melee`,
  `launcher`, `thrown`, `style`, `armour`, …, `weapon_skills.toml`).

**Drilled** is therefore data only:

```toml
# talents/drilled.toml (was weapon_drill.toml); the name is a placeholder
id = "drilled"
name = "Drilled"
tree = "class"
granted = true
description = "Years of drill: you learn every weapon, fighting style, and armour faster."
effects = [{ kind = "weapon_marks", value = 50 }]
systems = ["weapon_skills", "styles"]
```

A warrior born under the forge (Forge-born, `horoscope.toml:195`) gets +100% in all. The two add,
as today's 25 + 50 do (`world/character/element_gift_tests.rs:274`).

## 3. Second wind and Veteran's wind become Vigour

There is no talent called Vigour today. Vigour is a tree (`talents/trees/040-vigour.toml:2-3`), and
Second wind is in it. The warrior's Veteran's wind is a class-only copy of Second wind
(`talents/veterans_wind.toml:7` vs `talents/second_wind.toml:7`).
- Both build the same `SecondWind` struct (`talent/martial.rs:152-158`, `talent/vigour.rs:223-229`).
- Both heal `max(level × per_level, at_least)` (`talent.rs:387`) and apply the same Winded cooldown.
- They differ only in the floor: 10 for Veteran's wind, 8 for Second wind.

**Decided** (the owner: *"yeah, merge winds"*): the two merge into **one talent named Vigour**:

- **Vigour** is today's Second wind: Vigour tree, `needs = { stats = { toughness = 13 }, level = 6 }`
  for those who pick it, `per_level = 1, at_least = 8`, Winded. The id and action text change from
  `second_wind` / `use:second_wind` to `vigour` / `use:vigour`. The talent shares its name with its
  tree. The wiki already tells them apart (`talents-body.md#talent-…` vs the tree heading).
- **The warrior** is granted Vigour at **6**. A granted talent skips `needs` (`class::grant`,
  `world/classes/class.rs:64`), so no Toughness 13 is asked.
- **The commoner** keeps it at 32 under the new id (`classes/13-commoner.toml:18`).
- **Held already:** someone who picked it before their table grants it gets a pick in its place
  (`class::held_already`, `world/classes/class.rs:90`).
- **Removed** (Veteran's wind):
  - `talents/veterans_wind.toml`
  - `ClassActive::VeteransWind` (`content/class.rs:494`, `:569`, `:601`, `:701`)
  - `MartialEffect::VeteransWind` and `veterans_wind` (`talent/martial.rs:17-18`, `:100`, `:113`, `:152-158`)
  - `content/talent.rs:448`, `:588`
  - `talent.rs:405`
  - `ability.rs:1402-1404`
  - `World::veterans_wind` (`world/classes/class_ability.rs:86`, `:177-196`)
  - the message `draw_old_soldiers_wind`
- **Renamed** (Second wind → Vigour):
  - `TalentActive::SecondWind` (`content/talent.rs:252`, `:263`, `:271`)
  - `Ability::SecondWind` (`ability.rs:132`, `:532-539`, `:732`, `:772`, `:820`, `:892`, `:962`, `:1022`, `:1071`, `:1154`, `:1237`, `:1345`)
  - `VigourEffect::SecondWind` (`talent/vigour.rs:31-34`, `:137`, `:161`, `:223-229`)
  - `world/mod.rs:1714`
  - `world/character/second_wind.rs` (renamed `vigour.rs`)
  - `action/mod.rs:308`
  - `action/text.rs:699`, `:707`, `:1385`, `:1524-1532`
  - `xtask/src/wiki/abilities.rs:92`, `:295`
  - the messages `catch_second_wind` and `no_second_wind`

## 4. Charge and Whirling charge, pickable

The class active's code is class-blind. `content/access_character.rs:74` finds it by its effect
among all talents, the abilities menu lists it for any holder (`ability.rs:544`), and
`world/classes/charge.rs:61` reads `talent_mods(..).martial.charge`. So both changes are data:

```toml
# talents/charge.toml: tree "class" -> "weaponcraft", `granted` removed
needs = { stats = { strength = 13, toughness = 13 } }     # the owner: "13+13 sounds fine"
# talents/whirling_charge.toml: tree "class" -> "weaponcraft", `granted` removed
needs = { talents = ["charge"] }
```

- The rule, its price, Onrǣs, the aiming, and the cost text are unchanged. Charge keeps
  `grants_resource = stamina` (`talents/charge.toml:7`), so whoever picks it holds the stamina pool.
  That makes the pool earlier than the first active a value teaches, which is at 70 today
  (`weapon_abilities/*.toml`). It comes only to those who spend a pick on the one thing that
  spends it. 0.28.0's combat rebalance can tune it in data (the Charge `needs`, `resource`, and
  `per_cell`).
- The martial arts design (#3002, pending) makes stamina a pool every character holds. When that
  lands, Charge's stamina grant goes, so Charge's slice must not depend on the grant. Drillmaster
  is still removed, per the owner's Warrior direction (§6).
- The warrior's table keeps Charge at 1 and Whirling charge at 50 (§1). One held already brings a
  pick (`class.rs:90`).
- Stats in other martial talents' needs: Cleave and Crusher need Strength 13
  (`talents/cleave.toml:6`, `talents/crusher.toml`), Staggering blow Strength 15, and Second wind
  Toughness 13 (`talents/second_wind.toml:6`). The warrior's starting stats add Strength 1d3+1 and
  Toughness 1d3 (`classes/11-warrior.toml:5`).

## 5. Parked: Champion, Battle rhythm, Weapon mastery

**How a talent is unpickable today:** `granted = true`, as all three already are
(`talents/champion.toml`, `talents/battle_rhythm.toml`, `talents/weapon_mastery.toml`). Pick lists
never offer a granted talent (`content/talent.rs:1251`; `spec/12-character.md:164`), and the class
tree's `class = true` keeps them off as well (`talents/trees/160-class.toml:7`). **Parking is
taking them off the warrior's table**, with the files and effects kept and no new flag. Their
effect kinds stay in use by others (`weapon`, `resource_build`), so no code goes dead. A later
source, such as a god's gift, names them as any grant does.

**One wiki change:** the talents-by-system table marks every granted class-tree talent
"(class)" (`xtask/src/wiki/talents.rs:425-426`), and `needs_text` calls one "given by a class's
table" (`:459-460`). A talent that no table grants should be left out of both (a filter, not
machinery). Otherwise the wiki would claim a class gives it.

## 6. Removed: Drillmaster, Shield line, Armour drill

- **Shield line** (`talents/shield_line.toml`): the file and the warrior's entry. Its kind
  (`weapon`, `role = "style"`) is shared, so no code goes.
- **Armour drill** (`talents/armour_drill.toml`): the file and the entry. Its kind
  (`weapon_values`) stays for Travelled hands (`classes/02-bard.toml`). Comment
  `world/classes/class.rs:44`.
- **Drillmaster** (`talents/drillmaster.toml`): the file and the entry. It is the only data user of
  `weapon_stamina` without `abilities` (Armour-breaker names its abilities,
  `talents/armour_breaker.toml`). The dead branch goes:
  - `talent/offence.rs:441-443` and the field `:314`
  - the subtraction at `world/combat/weapon_active.rs:100`
  - the comments at `:13` and `:81`
  - `abilities` becomes required (`talent/offence.rs:149-153`)

## 7. Tests, snapshots, language, wiki, docs, slices

**Slices**, each test-first (the red test named in the PR, one behaviour each):

1. **Drilled.**
   - `drilled_adds_half_the_marks_to_an_armour_skill`: struck in light armour, 50% more marks.
   - `drilled_adds_half_the_marks_to_a_style`.
   - Then rename the old test `weapon_drill_and_shield_line` (`world/classes/class_active_tests.rs:162`) and drop its Shield line half.
   - Update `world/character/stars_tests.rs:175` and `world/character/element_gift_tests.rs:274` (25 → 50).
2. **Vigour.**
   - `a_warrior_holds_vigour_at_level_6`.
   - `veterans_wind_is_no_ability` (`use:veterans_wind` refused).
   - Rename `second_wind_gives_hit_points_back_then_winds` (`world/character/body_talent_tests.rs:64-87`).
   - Update the held-already cases (`world/classes/class_tests.rs:119-159`).
   - Delete `veterans_wind_heals_by_the_level_then_winds` (`class_active_tests.rs:212-228`).
   - Update `crates/ascmearc-core/tests/action_fuzz.rs:100-102` (`vigour` in, `veterans_wind` out).
3. **Charge and Whirling charge pickable.**
   - `charge_is_offered_at_strength_and_toughness_13`.
   - `whirling_charge_is_offered_only_to_a_holder_of_charge`.
   - `a_warrior_still_holds_charge_at_level_1`.
4. **Park and remove.**
   - `a_warrior_reaching_60_holds_none_of_the_parked_or_removed`.
   - Update `class_active_tests.rs:138-149` (the warrior's rows), `:188-196` (Armour drill, deleted), and `world/classes/charge_tests.rs:314-382` (Battle rhythm and Whirling charge by table: give them by hand).
   - Update `world/combat/weapon_active_tests.rs:800-814` and `world/items/affix_stamina_tests.rs:231-232` (Drillmaster: rewrite on Armour-breaker's named discount, or drop).

**Screen snapshots** (`crates/ascmearc/src/ui/snapshots/`):
- `…talents-screen.snap`, `…talents-screen-story.snap`, `…talents-screen-profane.snap`
- `…abilities-menu-fire-breath.snap`, `…abilities-menu-hounds-bay.snap` (Veteran's wind, Second wind)
- the chargen and level-up pick lists where Charge now appears

**Language**:
- **en**: `messages/classes.toml:38` `draw_old_soldiers_wind` out; `messages/character.toml:41`, `:98` reworded for Vigour (ids `catch_vigour`, `no_vigour`). The English names and descriptions live in the data files above.
- **fi**:
  - `messages/classes.toml:24` out; `messages/character.toml:36`, `:92` re-stamped.
  - `lexicon/talent.toml`: `:19` armour_drill, `:99` drillmaster, `:293` shield_line, and `:364` veterans_wind out; `:376` weapon_drill → `drilled`; `:286` second_wind → `vigour`.
  - `lexicon/ability.toml`: `:139` second_wind → `vigour`; `:186` veterans_wind out.
  - `data/talent.toml`: `[armour_drill]` `:53`, `[drillmaster]` `:341`, `[shield_line]` `:1036`, and `[veterans_wind]` `:1294` out; `[weapon_drill]` `:1330` → `[drilled]`; `[second_wind]` `:1015` → `[vigour]`; `[charge]` `:194` and `[whirling_charge]` `:1342` unchanged.
  - `docs/dev/localization.md:1900` (Second wind is *Hengähdys*): the term moves to Vigour.

**Wiki**:
- `class-warrior.md:11`: Drilled.
- `weapon-skills.md:63`, `:115`: Drilled, and no Armour drill.
- `stances.md:95`, `:103` and `resources.md:65`: no Battle rhythm, no Drillmaster.
- `healing.md:22`, `:52`, `talents.md:60`, `:113`, `abilities.md:73`: Vigour.
- The generated class-level, talents, and abilities tables, from data.

**Docs**:
- `docs/dev/weapon-skills.md:65`, `:219` and `caster-styles.md:73`: Drilled.
- `weapon-abilities.md:143`, `:204`, `:215`: no Drillmaster.
- `progression.md:84`, `:190`, `:326`, `:520`, `:529`, `:554`, `status-effects.md:330`, `cli.md:1178`, `screens.md:457`: Vigour.
- `magic-items.md:826`: Champion, now parked.

**Spec**: `spec/12-character.md:189` (the mark bonuses name Weapon drill; it becomes Drilled).

**Saves**: pinned to the version, no shims (`docs/dev/saves.md`).

## 8. Shared with the Berserker design

PR #2973 (issue #2794): both make a class active pickable by
data alone (Rage there, Charge here). This design renames Second wind to Vigour. #2973 names Second wind
only as the Talent group's example in the menu; that line follows the rename.
