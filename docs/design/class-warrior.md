# Ascmearc — The warrior enhances shared systems

Design document for the owner's review (#2803, epic #2791), written against `origin/main` at
2dc1c3d66. It follows the thief's model (`docs/design/thief.md`): every mechanic that only the
warrior can reach becomes one anyone can reach, and the warrior only enhances it a little.
Nothing here is built; §6 cuts it into slices. Revised after the design review on PR #2974: Charge is now a pickable talent, by data alone. Every number is data and hidden in the game; the
wiki states it.

## 1. Summary

The warrior is already mostly shared. Of its eleven class abilities
(`assets/data/classes/11-warrior.toml`), eight use effect kinds that other talents also use, and
they stay as they are. Three are warrior-only, and this design removes those three:

| Today (level) | Warrior-only because | Proposed |
|---|---|---|
| Charge (1) | a granted class talent; its active (`world/classes/charge.rs`, 228 lines) is held by no one else | **A pickable Weaponcraft talent** (any melee or Unarmed value 30) that the warrior's table keeps at level 1 (§2). Data only |
| Veteran's wind (12) | a class active (`ClassActive::VeteransWind`, `class_ability.rs::veterans_wind`) that does what Second wind does | **Retired.** The warrior is **granted Second wind** at 12 instead (§3) |
| Whirling charge (50) | its kind, `whirling_charge`, is used by no other talent | **A pickable Weaponcraft talent** that the warrior is granted at 50 (§4; owner's choice Q2) |

What stays, and why it is already shared. Each one enhances a system anyone trains (weapon and armour skills, free blows, stamina), and its kind is also used outside the warrior:

| Talent (level) | Kind | Also used by |
|---|---|---|
| Weapon drill (1) | `weapon_marks` | Forge-born (a birth-sign gift) |
| Shield line (6), Weapon mastery (32), Champion (60) | `weapon` | the pickable Shield expert, Two-weapon training, Deadly aim, Thrower |
| Cleaving strike (18) | `free_blow` cleave | the Might talent Cleave (two cleaves together cleave on and on, `talent/offence.rs:367`; anyone can get the same with Cleave and Great cleave) |
| Armour drill (25) | `weapon_values` (Light and Heavy armour to 50) | Travelled hands |
| Drillmaster (25) | `weapon_stamina` | the pickable Armour-breaker |
| Battle rhythm (40) | `resource_build` on stamina, everyone's pool | Blood frenzy, Zealot |

No pickable talent is locked to the warrior (`grep 'class = "warrior"' assets/data/talents/`
finds nothing).

**Machinery added: none.** Every change is data, as the Berserker design does with Rage (#2973
§1). The class active's code is class-blind: `content/access_character.rs::class_active` finds it
by its effect among all talents, the abilities menu lists it for any holder (`ability.rs`), and
`charge.rs` reads `talent_mods(..).martial.charge`. **Removed:** the class active Veteran's wind
(`ClassActive::VeteransWind`, `MartialEffect::VeteransWind`, `World::veterans_wind`), the talent
`veterans_wind`, and the message `draw_old_soldiers_wind`.

## 2. Charge, a pickable talent

`assets/data/talents/charge.toml` changes in three lines:

```toml
tree = "weaponcraft"                # was "class"
# granted = true                    # removed: anyone may pick it
needs = { any_weapon_skill = { roles = ["melee", "unarmed"], value = 30 } }   # as cleave.toml
```

- **The rule is unchanged** (`charge.rs`): the same way, steps, price (a point, and 1, 2, 3… for
  the paces), blow, Onrǣs's onset, aiming (`ui/target.rs`), and cost text
  (`ui/abilities_screen.rs`). It works with whatever the holder fights with, as today.
- **The warrior's table keeps** `{ level = 1, talent = "charge" }`. A granted talent skips `needs`
  (`class::grant`, `world/classes/class.rs`), so the warrior still starts with it. Its edge is that
  it gets Charge free at level 1, while anyone else spends a pick on it after reaching value 30.
- **Stamina.** The talent keeps `grants_resource = stamina` (held through `class::hand_out` and
  `focus::hold`), so whoever picks it holds the stamina pool, full, from then on.
- **What everyone gains**: Charge for any melee fighter who wants it, and with it Onrǣs (today the
  boots do nothing for a non-warrior).

### 2.1 Stamina comes earlier for whoever picks Charge

Today a non-warrior gets the stamina pool from the first active a weapon value teaches, and the
lowest active is at 70 (False lead, Gap shot, Hip throw, Mighty swing, Shield rush, Staff sweep,
Whirl; the rest at 90, `assets/data/weapon_abilities/`). A pickable Charge at 30 gives the pool
from about the first few levels, **but only for those who spend a pick on Charge**. Until 70 the
pool pays only for Charge. So the pool comes early only together with the one thing that spends
it, and fighters who don't pick Charge keep today's timing.

It touches two things:

- **Stamina's pickable talents** (Deep lungs, Steady breathing) are now worth picking sooner. That
  is why it is a choice and not a rule.
- **0.28.0's combat rebalance** gets one more stamina user to tune early in a career. Every number
  involved is data: Charge's `needs` value, its `resource` cost, and its `per_cell`. Battle rhythm
  and Blood frenzy stay class talents, so their value does not change.

This is not an owner choice: the pool comes with the talent that spends it, as it does for the
warrior today. The balance pass can raise the `needs` value if early charging proves too strong.

## 3. Veteran's wind retired, Second wind granted

Veteran's wind (`per_level = 1, at_least = 10`) and Second wind (`per_level = 1, at_least = 8`,
Vigour, needs Toughness 13 and level 6) are the same ability with the same cooldown, Winded
(`talents/veterans_wind.toml`, `talents/second_wind.toml`). Both give
`max(level, at_least)` (`talent.rs::SecondWind::hp_at`), so at level 12, where the warrior gets
it, both give 12. The floors differ only below level 10.

- The warrior's table gives `second_wind` at 12 in place of `veterans_wind`. This is the
  commoner's pattern: it is granted Second wind at 32 (`classes/13-commoner.toml`). A granted
  talent ignores `needs`, so no Toughness 13 is asked.
- A warrior who already picked Second wind gets a talent pick in its place (`class::held_already`,
  `spec/12-character.md` "Talents").
- **The warrior gains** Second wind without the Toughness. **Nobody loses** anything. **Removed**:
  `ClassActive::VeteransWind`, `MartialEffect::VeteransWind`, `World::veterans_wind`, the talent,
  and its message.

## 4. Whirling charge (Q2)

With Charge shared, Whirling charge is a talent that adds a step to a shared system. Its rule is
unchanged (`charge.rs`: after each step, a free blow at each hostile beside you, each once).

- **A (recommended): a pickable Weaponcraft talent, and the warrior is granted it at 50.**
  `talents/whirling_charge.toml` gets `tree = "weaponcraft"`, drops `granted`, and gets `needs = {
  talents = ["charge"], level = 25 }`. The warrior's table keeps it at 50. A warrior who picked it
  earlier gets a talent pick there instead (`class::held_already`). **Everyone gains** a pick for
  charging fighters.
- B: it stays the warrior's own granted talent, as the thief keeps Lurk. Then its kind is still
  used by one class only, which is what the epic counts as class-only.

## 5. Data, language, wiki, docs, tests

- **Data**: `talents/charge.toml` (§2); `talents/whirling_charge.toml` (Q2); `talents/veterans_wind.toml`
  deleted; `classes/11-warrior.toml` (`second_wind` at 12, table comments); the comment in
  `resources.toml` on who holds stamina; `uniques/onraes.toml`'s comment (anyone's Charge).
- **Language** (en and fi): `draw_old_soldiers_wind` leaves `messages/classes.toml`. In fi,
  `data/talent.toml` loses `[veterans_wind]`, and `lexicon/talent.toml` and `lexicon/ability.toml`
  lose `veterans_wind`. The Charge and Whirling charge texts stay; their descriptions are read
  again for words that say "the warrior's" (none today).
- **Wiki**: `class-warrior.md` (Charge is also pickable), `abilities.md` (Charge and Whirling
  charge are anyone's by pick; Veteran's wind goes), `stances.md` and `resources.md` (who holds
  stamina: anyone with Charge), `healing.md` (Veteran's wind), `magic-items.md` and
  `xtask/src/wiki/uniques.rs` (Onrǣs: anyone's Charge). Generated from data: the class levels and
  talents tables (`xtask/src/wiki/talents/`).
- **Docs**: `docs/dev/progression.md` (the `charge.rs` row: anyone's), `resources.md` (stamina
  from the talent for anyone), `magic-items.md` (onset), `cli.md` (`use:charge`),
  `status-effects.md` (Veteran's wind), `localization.md` (Veteran's wind). **Spec**:
  `spec/12-character.md` "Classes and their tables" only if it names a warrior active (it does not
  today).
- **Saves**: pinned to the version, no shims (`docs/dev/saves.md`).
- **Tests and snapshots that move**:
  - Veteran's wind: `world/classes/class_active_tests.rs:149` (the warrior's list of actives) and
    `:212` (`veterans_wind_heals_by_the_level_then_winds`, which becomes a Second wind check at
    12), `crates/ascmearc-core/tests/action_fuzz.rs:102` (`"veterans_wind"`), and the screen
    snapshots `crates/ascmearc/src/ui/snapshots/…abilities-menu-fire-breath.snap` and
    `…abilities-menu-hounds-bay.snap` (both list Veteran's wind).
  - Charge pickable: `…chargen-talents-*.snap` may move where a race-boosted start reaches 30
    (the review's finding 4: an elf paladin, a duergar priest, a ratfolk thief start at 30), and the
    level-up pick lists. `…abilities-menu-charge.snap` and `…abilities-menu-charge-free.snap` should
    not move.

## 6. Build slices (each test-first)

1. **Veteran's wind retired** (§3). First test: a warrior reaching level 12 holds Second wind, and
   one who picked it gets a pick instead.
2. **Charge and Whirling charge pickable** (§2, §4). First tests: a non-warrior with Long blades
   30 is offered Charge, picks it, holds stamina, and charges; the warrior still holds it at level
   1; under Q2 A, Whirling charge is offered only to a holder of Charge.

## 7. Open: the owner's choice

- **Q2, Whirling charge**: A, pickable (needs Charge, level 25), granted to the warrior at 50
  (recommended); or B, stays the warrior's own.

**Shared with the Berserker design (PR #2973, issue #2794).** Both designs make a class active
pickable by data alone (Rage there, Charge here). Neither edits the other's data: this design
leaves Cleave, Great cleave, the Might and Vigour trees, and stamina's numbers alone. It grants
Second wind to the warrior, but the talent itself does not change.
