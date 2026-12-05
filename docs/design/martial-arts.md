# Martial arts: an Unarmed die curve and stance styles

Design document (2026-12-05) for #3001, **not yet approved**. Written against `origin/main` at
141a51e32. Supersedes the Ascetic draft #2977. The Ascetic class is not the subject: it is
named only where this design touches its data. Nothing here is built; §8 cuts it into PRs.

## 1. Summary

- **Bare hands roll a die that grows with Unarmed**: a new curve `die` on the `unarmed` skill,
  `[[0, 3], [90, 12]]` (1d3 untrained, as today, one side more per 10 points, 1d12 from 90).
  Martial arts loses its d6. Hardened, Iron and Adamant hands are deleted.
- **Brawler is deleted.** Its to-hit, damage and speed move into the stance styles and the die;
  its two abilities move to two of the styles.
- **A stance talent** (Wind stance, ...) puts a new stance in `stances.toml` and in the
  abilities menu, and adds its **style skill** (Wind style) at value 1. A style counts only
  in its stance, with bare hands. It grows by the usual marks and rolls, gives a bonus curve,
  and teaches abilities at 40, 70 and 100, all through the existing style machinery.
- **Four styles** (names are placeholders): **Wind** (speed, extra blows), **Stone** (hard
  hits, stagger and stun), **River** (parry, counters, throws), **Serpent** (precision,
  criticals, through guard and armour).
- **New machinery: six small pieces** (§4). Everything else is reused: stances' fields, style
  rows and curves, marks, `weapon_abilities/` files and effect kinds, stamina, `weapon_values`,
  `needs.weapon_skills`.
- **Owner's choice: what pays the style abilities** (§6). Recommended: **stamina**, as every
  weapon ability already does (no new code). Ki stays the Ascetic's.
- **Who gets them**: anyone. Each stance talent is a normal pick at Unarmed 20 (§7).

## 2. The die curve (question 1)

Today a bare-handed blow rolls 1d3, fixed in code (`crates/ascmearc-core/src/combat.rs:73-76`).
Only an `unarmed_die` talent effect changes it: Martial arts d6, Hardened hands d8, Iron hands
d10, Adamant hands d12 (`assets/data/talents/martial_arts.toml:8`, `hardened_hands.toml:7`,
`iron_hands.toml:7`, `adamant_hands.toml:7`), granted by the Ascetic's table at 1, 12, 25 and 40
(`assets/data/classes/05-ascetic.toml:25-34`). The blow reads it in
`crates/ascmearc-core/src/world/turn/actor.rs:1572-1578`, the kick in `:1827-1834`.

**After.** The `unarmed` skill (`assets/data/weapon_skills.toml:238-249`) gets one more curve,
in the same form as every benefit:

```toml
die = [[0, 3], [90, 12]]   # sides of the bare-hand die: 3 + value / 10, 12 from 90
```

| Unarmed value | 0 | 20 | 40 | 60 | 80 | 90+ |
|---|---|---|---|---|---|---|
| die | 1d3 | 1d5 | 1d7 | 1d9 | 1d11 | 1d12 |

The old Ascetic ladder for comparison: 1d6 at level 1 (Unarmed 20), 1d12 at level 40 (about
Unarmed 90 with rolls spent on it, `weapon_skills.toml:43-45`). The Unarmed `damage` curve stays.

- **Decided:** `die` is valid only on the `unarmed` role (a load check). Left out, bare hands
  roll 1d3 as now. Every actor with bare hands reads it at its Unarmed value, the value the
  skill's other benefits read; creatures hold no Unarmed value in data, so they still roll 1d3.
- **Decided:** Hardened, Iron and Adamant hands are deleted, and Martial arts keeps only its
  Ki grant. The curve replaces the whole ladder, so the four talents would be dead weight.
- **Decided:** the `unarmed_die` effect stays for its one other user, the profane gift Clawed
  (`assets/data/profane/clawed.toml:11`): bare hands roll the bigger of the curve's die and
  the gift's d8. Claws are a body change, not training, so they set a floor.
- **Decided:** a kick rolls the Unarmed die too. Mighty kick (`talents/mighty_kick.toml:7`)
  rolls the bigger of its d6 and the Unarmed die, adding its +2 when the Unarmed die is at
  least d6. This is today's "with trained hands" rule (`actor.rs:1829-1833`) read from the curve.

## 3. Brawler removed (question 2)

| What Brawler gives today | Where it goes |
|---|---|
| to-hit curve 0→5 (`weapon_skills.toml:485`) | each stance style's own to-hit curve |
| damage curve 0→10 (`:486`) | the Unarmed die (§2), and Stone style's damage curve |
| speed 10 at 100 (`:487`) | Wind style's speed |
| Staggering fist, value 40 (`weapon_abilities/stunning_fist.toml`) | Stone style 40 (the file's `skills` changes) |
| Hip throw, value 70 (`weapon_abilities/hip_throw.toml`) | River style 70 (the same) |
| Commoner's `styles = { brawler = 10 }` (`classes/13-commoner.toml:12`) | `weapon_skills = { unarmed = 10 }`: still a farmhand's fists |
| Ascetic's `style_choice` and gloves `trained = "brawler"` (`05-ascetic.toml:10,14`) | `styles = { staff_fighter = 10 }`; the gloves are always given |

With Brawler gone, bare hands outside a martial stance fight in no style: they train Unarmed
alone, as a kick does today.

## 4. Stance styles (question 3)

**How it plays.** Wind stance (a talent) puts "Wind stance" in the abilities menu (`a`). Using
it takes the stance at no cost in time (as `+`/`-` do, `world/mod.rs:1801-1816`). Using it
again returns to Neutral. `+` and `-` step from a martial stance as from Neutral. The status
bar shows the stance's name. Rage's frenzy overrides it as it overrides any stance
(`world/combat/frenzy.rs:23-24`). Taking the talent also adds Wind style to the weapon skills
screen at value 1. While the player is in Wind stance with nothing in the hands, every blow is
fought in Wind style. It earns marks, gives the style's curve, and its abilities hold, exactly as
Duelist does for one weapon. In any other stance, or with something in hand, the style does
nothing and does not train.

**Reused, unchanged:**
- `stances.toml` fields and `StanceDef::apply` (`content/stance.rs:133-199`): a martial stance
  is a stance row with its own trade.
- Style rows in `weapon_skills.toml`: `role = "style"`, `grip = "unarmed"`, curves, marks,
  `auto_at`, level-up rolls, `hidden = true` (listed only once held, never in Travelled hands'
  sweep: `content/weapon_skill.rs:504-506`, `world/classes/class.rs:47-52`), and Stylist and
  Early mastery, which already work on any style.
- `weapon_abilities/` files and effect kinds, gated by the attack's style
  (`weapon_abilities/README.toml:12-13`, `world/combat/weapon_active.rs:67-78`). Once the style
  follows the stance, the abilities follow with it, with no code of their own.
- The `weapon_values { to = 1, skills = ["wind_style"] }` talent effect, which adds the style at 1
  (`talents/README.toml:211-217`, `world/classes/class.rs:38-40`).
- `needs = { weapon_skills = { unarmed = 20 } }` for the gate (`talents/README.toml:29`).
- The stamina pool, which comes with the first weapon active (`resources.toml:94-97`).

**New, six pieces:**

| # | Piece | Where |
|---|---|---|
| N1 | `die` curve on the Unarmed skill (§2) | `content/weapon_skill.rs` field; `Actor::melee_with`, `Actor::kick` |
| N2 | Martial stances: rows in `stances.toml` with ids beyond the five fixed ones, held as `CombatStance::Martial(index)`, stepping as Neutral for `+`/`-` and the craving | `content/stance.rs:23-82` |
| N3 | A style's `stance` field: an unarmed style with a stance counts only in that stance. One configuration is now grip plus stance (`weapon_skills.toml:365-366`) | `WeaponSkills::style_for` (`content/weapon_skill.rs:1106`), `Actor::style` (`world/turn/actor.rs:1279`) |
| N4 | Talent effect `stance { stance }`: the stance as an ability (`Ability::Stance`) that applies `Action::SetStance` | `ability.rs` (the one registry), `content/talent.rs` |
| N5 | `free_blow` trigger `flurry` for a weapon ability | `FreeBlowKind` (`content/weapon_ability.rs:165-171`), one arm in `ability_switches` (`world/combat/weapon_ability.rs:144-150`) |
| N6 | `parry` allowed on a stance style, counted as bare hands' Parry | the check at `content/weapon_skill.rs:855`, the Parry entry at `world/turn/actor.rs:797-815` |

- **Decided:** stances are entered from the abilities menu, not added to the `+`/`-` line. That
  line runs from coward to aggressive (`content/stance.rs:43-50`); a second axis does not fit
  on it, and CLAUDE.md puts abilities in the one menu.
- **Decided:** the style names its stance (`stance = "wind"`), not the other way round, as "an
  ability names its skills; a skill does not list its abilities" (`weapon_abilities/README.toml:2-4`).

## 5. A first set of styles (question 4)

All names are **placeholders**. Every number is a first guess, kept in data. Abilities come at
40, 70 and 100, the steps the Brawler used. Actives cost stamina under option A of §6.

| Style | Stance trade (`stances.toml`) | Style curve (0 → 100) | 40 | 70 | 100 |
|---|---|---|---|---|---|
| **Wind**: quick, many blows | Dodge +2, damage −1 | to-hit 0→5, speed `[[0,0],[100,20]]` | *Step of the wind* (active `buff`: `light_footed` on self, a quarter of a wait, 2 stamina) | *Flurry* (switch: `free_blow` `flurry`, N5) | *Roundhouse* (active `sweep`, to-hit 0, 150 % of a blow, 5 stamina) |
| **Stone**: heavy, breaking | to-hit −1, damage +2, Dodge −1 | to-hit 0→4, damage 0→10 (Brawler's) | *Staggering fist* (moved: on a critical, staggered) | *Stunning strike* (active `knockback`: back a cell and stunned, 125 %, 4 stamina) | *Quivering palm* (triggered on `big_hit`: bleeding, 3 degrees) |
| **River**: yield and turn | Parry +2, to-hit −1 | to-hit 0→4, parry 0→7 (Duelist's, N6) | *Riposte* (the existing file gains `river_style`) | *Hip throw* (moved) | *Measure* (the existing file gains `river_style`: Parry counts against missiles, the catch) |
| **Serpent**: precise | to-hit +2, damage −1 | to-hit 0→6, threat 0→3 | *Nerve strike* (active `ignore_defence` `["dodge"]`, 3 stamina) | *Vital point* (active `sure_critical`, 4 stamina) | *Through the guard* (active `ignore_protection`, 125 %, 4 stamina) |

Each effect kind already exists (`weapon_abilities/README.toml:36-76`), apart from Flurry's
trigger (N5).

- **Decided:** the Ascetic's five ki tricks that the styles now carry (Flurry, Step of the wind,
  Stunning strike, Roundhouse, Quivering palm) are deleted as talents, with their effect kinds
  `flurry_cost`, `wind_step`, `stunning_strike`, `roundhouse` and `quivering_palm`
  (`talents/README.toml:530-545,625`; `ClassActive` in `content/class.rs:507-516`). One mechanic
  lives in one place. Until the Ascetic's own design, its table grants Wind stance at 1 and Stone
  stance at 12, in place of the deleted lines. Lēohtfōt's "a flurry's blow costs no ki"
  (`uniques/leohtfot.toml:5`) drops, because the flurry is free. Still mind, Diamond soul,
  Purity of body, Perfect self and Inner calm stay as the Ascetic's, with Ki.

## 6. What pays the style abilities (question 5, for the owner)

- **A. Stamina, as every weapon active (recommended).** No new code: the files carry `stamina`
  and the pool arrives with the first active (`resources.toml:94-97`). The stamina pool is
  already the limiter for weapon actives (`weapon_abilities/README.toml:24`). Ki stays the
  Ascetic's, for its own tricks.
- **B. Ki, granted by every stance talent.** Each stance talent adds `grants_resource ki`, and
  weapon actives gain a `resource` cost in place of stamina. New machinery is a cost field and
  a second payment path in `pay_active` (`world/combat/weapon_active.rs:165`). It gives the
  styles a pool of their own, but two pools for two kinds of feat.
- **C. No cost, time only.** Nothing new, but the stamina rule breaks for these actives alone,
  and a sure critical every blow is too strong.

Recommendation: **A**. It is the smallest design, and the Ascetic's later design can add Ki on
top (for example, Ki for a stronger use).

## 7. Who gets the stance talents (question 6)

- **Verified:** regular skills exist only when trained (`assets/data/skills.toml:4-5`). Weapon
  skills and styles exist from their first mark, at value 1 (`weapon_skills.toml:6-8`,
  `crates/ascmearc-core/src/weapon_skills.rs:7,120`). So anyone who fights bare-handed holds
  Unarmed, and anyone can reach a gate on it.
- **Decided:** four pickable talents, one per style. Each needs **Unarmed 20** and nothing else,
  in the tree of its identity: Wind in `finesse`, Stone in `might`, River in `guard`, Serpent in
  `weaponcraft`. One gate keeps the choice about identity, not a ladder. A character may take
  several and switch stances between fights.
- The Ascetic will later start with a stance talent and enhance the shared styles (Ki-paid
  riders, a value bonus like Fencing's), not own a mechanic of its own.

## 8. Slices

Each slice is one PR, test-first. Each test states one behaviour, reaches its state with dev
actions (`weapon:unarmed:40`, `talent:`, `stance:`), and computes the expected value from the curve or
the rule rather than restating data. "saves change" in each slice.

1. **The die curve** (N1; Hardened, Iron and Adamant hands deleted; Martial arts' die removed).
   - Tests: `bare_hands_roll_the_unarmed_curve_die`, `kick_rolls_the_unarmed_curve_die`,
     `mighty_kick_adds_its_bonus_from_d6`, `clawed_die_is_a_floor`, and the load check
     `die_only_on_unarmed`.
   - Docs: `weapon_skills.toml` header, `docs/dev/weapon-skills.md`, `docs/dev/progression.md:166,180`.
   - Wiki: a die column in the Unarmed table (`xtask/src/wiki/weapon_skills.rs`), and
     `wiki/src/class-ascetic.md`.
   - Lang (en+fi): Martial arts' description reworded; three talents' lines removed.
2. **Martial stances** (N2, N4). No content yet: the tests use a fixture stance.
   - Tests: `martial_stance_applies_its_trade`, `stance_talent_lists_the_stance_ability`,
     `using_the_stance_ability_takes_it`, `using_it_again_returns_to_neutral`,
     `plus_from_a_martial_stance_is_aggressive`. Screen snapshot: the status bar in a martial
     stance (`crates/ascmearc/src/ui/screen_snapshots.rs`).
   - Docs: `spec/10-combat.md` "Stances", `docs/dev/combat.md`, `docs/dev/cli.md`
     (`stance:` takes a martial id).
3. **Stance styles, with Brawler deleted** (N3; Commoner and Ascetic data from §3).
   - Tests: `stance_style_counts_only_in_its_stance`, `stance_style_trains_only_in_its_stance`,
     `stance_style_ability_holds_only_in_its_stance`, and the load check
     `two_unarmed_styles_need_different_stances`. Update `dump/mod.rs:411-452` (styles in use)
     and the brawler cases in `style_tests.rs`, `weapon_ability_tests.rs`,
     `weapon_active_tests.rs`, `dummy_tests.rs` and `content/class.rs:858`.
   - Docs: `spec/12-character.md` "Fighting styles", `docs/dev/weapon-skills.md`.
   - Wiki: `fighting-styles.md`, `class-ascetic.md`.
4. **Flurry and bare-hand parry for styles** (N5, N6).
   - Tests: `flurry_ability_strikes_twice_in_its_style`, `stance_style_parry_counts_bare_handed`.
   - Docs: `weapon_abilities/README.toml`, `docs/dev/weapon-skills.md`.
5. **The four styles** (content: four talents, four stances, four styles, the ability files;
   the five Ascetic tricks and their effect kinds deleted, §5).
   - No tests of numbers. Delete `stunning_strike_tests.rs` and the ascetic actives' cases in
     `class_active_tests.rs`. Run `cargo xtask balance` once to look at the result.
   - Docs: `docs/dev/progression.md`, `docs/dev/resources.md:129`, `spec/11-magic.md:117` (Lēohtfōt).
   - Wiki: `stances.md`, `fighting-styles.md`, `talents-fighting.md`, `class-ascetic.md`,
     `TERMS.md`.
   - Lang (en+fi): 4 talent names and descriptions, 4 stance names (`fi/lexicon/stance.toml`),
     4 style names and phrases, 9 ability names and descriptions; the 5 deleted talents' lines
     removed, Lēohtfōt's line reworded.
