# Ascmearc — The warrior enhances shared systems

Design document for the owner's review (#2803, epic #2791), written against `origin/main` at
2dc1c3d66. It follows the thief's model (`docs/design/thief.md`): every mechanic that only the
warrior can reach becomes one anyone can reach, and the warrior only enhances it a little.
Nothing here is built; §6 cuts it into slices. Every number is data and hidden in the game; the
wiki states it.

## 1. Summary

The warrior is already mostly shared. Of its eleven class abilities
(`assets/data/classes/11-warrior.toml`), eight use effect kinds that other talents also use, and
they stay as they are. Three are warrior-only, and this design removes those three:

| Today (level) | Warrior-only because | Proposed |
|---|---|---|
| Charge (1) | a class active (`ClassActive::Charge`, `world/classes/charge.rs`, 228 lines) | **A weapon ability anyone learns**: an active, taught by value 30 in any melee weapon skill or Unarmed (§2). The warrior starts at Long blades **30**, so it still has Charge from level 1 |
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

**Machinery added: 2 pieces.** (1) A new active effect kind, `charge`, for weapon abilities
(§2.1). Its rules are the existing `charge.rs`, moved, with no new rule. (2) Stamina granted at
character creation when a starting value already teaches an active (§2.2). This is the existing
spec rule ("The first value that teaches an active grants stamina", `spec/12-character.md` "Weapon
abilities"), applied at creation. **Removed:** two class actives, two martial effect kinds
(`Charge`, `VeteransWind`), two talents (`charge`, `veterans_wind`), and the message
`draw_old_soldiers_wind`.

## 2. Charge, a weapon ability

### 2.1 The rule

`assets/data/weapon_abilities/charge.toml`, an active like Lunge or Shield rush:

```toml
[[weapon_ability]]
id = "charge"
name = "Charge"
description = "Rush a foe you see along the straight way and strike it as you come. The longer the rush, the more breath it costs. Nobody you pass gets a blow in."
skills = ["daggers", "short_blades", "long_blades", "great_blades", "axes", "maces", "spears", "polearms", "staves", "unarmed"]
value = 30
kind = "active"
aim = "cell"
stamina = 1
energy = { action = "step", percent = 100 }
systems = ["weapon_abilities", "weapon_skills", "stamina", "combat"]
[weapon_ability.effect]
kind = "charge"
per_cell = 1
```

- **What it does** is today's Charge, unchanged (`charge.rs` module docs): the same way, the
  same steps, the same blow at the end, no free blows for those passed, and the same refusals.
  The steps are priced as steps, and the blow comes free. The code moves from `world/classes/` to
  the weapon actives (`world/combat/weapon_active.rs` dispatches `(ActiveAim::Cell, charge)` to it).
- **Price**: `stamina` + `per_cell` × 1, 2, 3… for the paces (`charge_price`, kept). The
  discounts `Actor::weapon_stamina` already applies (Drillmaster, Armour-breaker's named ones,
  Ease's `active_stamina`) come off the **whole** price, never below 1. So the warrior's
  Drillmaster (25) makes every charge a point cheaper.
- **Only through what you fight with** (`Actor::holds_for`): you charge with a weapon of a
  skill whose value teaches it, or bare-handed with Unarmed. This is the one thing the warrior
  loses: today Charge works with any weapon, and now an axe needs Axes 30.
- **Onrǣs** (`uniques/onraes.toml`, `world/classes/onset.rs`) still makes the charge free, loud,
  and a knockback. It now reads the weapon ability instead of the class active, so anyone with
  Charge can use it.
- **The action text stays `use:charge:12,5`** (the id is free: the class active goes).
- Creatures learn it by value, as every ability is learned, but the AI uses no active
  (`docs/dev/weapon-abilities.md`), so nothing changes for them.

### 2.2 Stamina at creation

Today the warrior's stamina comes from the granted talent's `grants_resource`
(`talents/charge.toml`). Everyone else gets stamina from the first active a value teaches, but only
when a value rises (`fight.rs::grant_stamina`, called from `ranks_news`). At creation, the same
rule runs once over the starting values (`focus::hold` for stamina, beside `class::grant`). The
warrior then holds stamina from level 1 as now, and so does anyone who starts with a value of 30
in a melee skill.

### 2.3 Who has it, and when (Q1)

The value decides who starts with Charge. Starting melee values (`assets/data/classes/*.toml`):
warrior, paladin Long blades 20; priest Maces 20; druid Staves 20; thief Daggers 20; ascetic
Unarmed 20. All others start at 10 or nothing.

- **A (recommended): value 30, and the warrior starts at Long blades 30** (from 20). Only the
  warrior starts with Charge, which is the "better starting rank" of the model. A fighter of
  another class earns it after its first fights or by spending a level's roll. The warrior's
  extra 10 points also give +1 to hit with long blades (`weapon_skills.toml` `to_hit`).
- B: value 20, and no class data changes. The warrior, paladin, priest, druid, thief, and
  ascetic all start with Charge and stamina. The warrior keeps no edge in Charge before
  Drillmaster.

**What everyone gains**: Charge for any melee fighter, early; with it the stamina pool, which
today a non-warrior gets only at a value of 70; Onrǣs for everyone.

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
  `talents/whirling_charge.toml` gets `tree = "weaponcraft"` and loses `granted`, with `needs =
  { any_weapon_skill = { roles = ["melee", "unarmed"], value = 60 } }`. Value 60 is well past
  Charge's 30, so the holder has Charge, and it comes at about level 25 for one who fights
  (`weapon_skills.toml` `[auto_at]`). The warrior's table keeps it at 50, and a warrior who
  picked it earlier gets a pick there. **Everyone gains** a pick for charging fighters.
- B: it stays the warrior's own granted talent, as the thief keeps Lurk. Its kind stays used by
  one class, which is what the epic counts as class-only.

## 5. Data, language, wiki, docs

- **Data**: `classes/11-warrior.toml` (Long blades 30 under Q1 A; `charge` out; `second_wind`
  at 12; table comments); `talents/charge.toml` and `talents/veterans_wind.toml` deleted;
  `talents/whirling_charge.toml` (Q2); `weapon_abilities/charge.toml` new; `weapon_abilities/README.toml`
  (the `charge` kind); `resources.toml` and `uniques/onraes.toml` comments.
- **Language** (en and fi): the `classes.toml` messages about charging stay (`charge`,
  `short_of_breath_for_charge`, and the others). `draw_old_soldiers_wind` goes, from en and fi.
  In fi, `data/talent.toml` loses `[charge]` and `[veterans_wind]`, `lexicon/talent.toml` loses
  `veterans_wind`, `lexicon/ability.toml` loses `charge` and `veterans_wind` and gains a
  `"<skill>.charge"` row for each of the ten skills (as `"sword_and_board.shield_rush"`), and
  `lexicon/weapon_ability.toml` gains `charge`.
- **Wiki**: `class-warrior.md` "How to play" (Charge comes from Long blades), `abilities.md`
  (Charge leaves the class abilities and joins the weapon abilities; Veteran's wind goes),
  `stances.md` and `resources.md` (who holds stamina), `healing.md` (Veteran's wind),
  `magic-items.md` and `xtask/src/wiki/uniques.rs` (Onrǣs: anyone's Charge), `TERMS.md` (the
  Charge anchor). Generated: the class levels, talents, and weapon abilities tables, from data.
- **Docs**: `docs/dev/weapon-abilities.md` (the kind, the whole-price discount, the creation
  grant), `progression.md` (the `charge.rs` row), `resources.md`, `magic-items.md` (onset),
  `cli.md` (`use:charge`), `skills.md`, `status-effects.md`, `companion.md` (each names Charge or
  Veteran's wind). **Spec**: `spec/12-character.md` "Weapon abilities" (stamina from a starting
  value too).
- **Saves**: pinned to the version, no shims (`docs/dev/saves.md`).

## 6. Build slices (each test-first)

1. **Veteran's wind retired** (§3). First test: a warrior reaching level 12 holds Second wind,
   and one who picked it gets a pick instead.
2. **Charge as a weapon ability** (§2, with the owner's Q1). First tests: a non-warrior with Long
   blades 30 charges; a new warrior holds stamina and Charge at level 1; Drillmaster takes a point
   off a whole charge; Onrǣs frees a non-warrior's charge. `charge_tests.rs` moves with the code.
3. **Whirling charge pickable** (§4, Q2 A), after 2. First test: a non-warrior with the talent
   strikes those beside its charge.

## 7. Open: the owner's choices

- **Q1, Charge's value**: A, value 30 with the warrior at Long blades 30 (recommended); or B,
  value 20 with no class change.
- **Q2, Whirling charge**: A, pickable at melee value 60, granted to the warrior at 50
  (recommended); or B, stays the warrior's own.

**Shared with the Berserker design (#2794).** This design adds the Charge weapon ability (Unarmed
and every melee weapon skill teach it), grants Second wind to the warrior (the talent itself is
unchanged), and puts Whirling charge on the pick lists. It does not touch Cleave, Great cleave,
stamina's numbers, or any Might talent. If the Berserker design also moves something onto
Charge, Second wind, or the stamina grant, the two designs should agree on one version.
