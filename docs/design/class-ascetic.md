# The Ascetic enhances shared systems (#2798)

Part of #2791. The thief is the model (`docs/design/thief.md`); the method is the Berserker's
(#2973) and the Warrior's (#2974): a class thing that is already a talent keyed to the talent, not
the class, becomes a pickable talent in data, and the class table still grants it early. Written
against `origin/main` at 148f6d05d. Nothing here is built.

**Machinery added: none** under the recommendations. It is six talent files' `tree`, `granted`
and `needs`, with docs, wiki and tests. **Removed:** nothing.

## 1. What is exclusive today

| Mechanic | Where | Who reaches it |
|---|---|---|
| **Ki** (the pool) and the **d6 bare-hand die** | `talents/martial_arts.toml:4-9` (`tree = "class"`, `granted`, `unarmed_die` 6, `grants_resource` ki); `resources.toml:76-82` | the ascetic's table at 1 (`classes/05-ascetic.toml:25`) |
| **Flurry** (a second bare-hand blow for a point of ki) | `talents/flurry.toml:4-9` | the table at 1 |
| **Inner calm** (ki +2, back faster) | `talents/inner_calm.toml:6`: `needs = { class = "ascetic", level = 18 }` | ascetic picks only |
| **The die's growth**, d8 / d10 / d12 | `talents/hardened_hands.toml`, `iron_hands.toml`, `adamant_hands.toml` (`unarmed_die`); the Unarmed skill gives to-hit, damage, threat and speed, never a die (`weapon_skills.toml:238-249`) | the table at 12, 25, 40 |
| Step of the wind, Stunning strike, Roundhouse, Still mind (Stillness), Diamond soul, Quivering palm, Perfect self | `talents/*.toml`, `tree = "class"`; all but Perfect self spend ki | the table, 6 to 60 |

Dead rows elsewhere, because ki is the ascetic's alone: the **of Stillness** suffix
(`affixes/of_stillness.toml`, body, ring, amulet; the wiki calls it "no use" to anyone else,
`wiki/src/affixes.md:52-56`), and **Hǣrsceorp**'s Pain power, which gives ki only to a holder
(`uniques/haersceorp.toml:5-6,19`).

**The code is not class-bound.** No rule checks the class; everything reads the talents:

- the die: `talents.offence.unarmed_die` in `Actor::melee` (`world/turn/actor.rs:1574`) and
  `Actor::kick` (`:1829`), the biggest held counting (`talent/offence.rs:477`);
- Flurry: `free_blows_of(me).flurry` and `martial.flurry_cost` (`world/combat/free_blow.rs:447,451`);
- the pool: a picked talent runs `class::hand_out` (`world/character/talent.rs:375`), which holds
  its `grants_resource` pool, full (`world/classes/class.rs:36`, `focus::hold`);
- the ki actives: `TalentMods::has_active` (`talent.rs:399-416`), listed by `Ability::had_by`
  (`ability.rs:694-697`), found by effect in any tree (`content/access_character.rs:74`).

The only class lock is Inner calm's `needs`. `git grep '"ascetic"' crates/*/src` finds no rule,
only tests, scenario parsing and comments.

## 2. The change

### 2.1 Martial arts: a Might talent anyone may pick

`talents/martial_arts.toml`: `tree = "might"`, drop `granted`, add
`needs = { weapon_skills = { unarmed = 30 }, level = 6 }`.

The table keeps `{ level = 1, talent = "martial_arts" }`; a granted talent skips `needs`
(`class::grant`, `class.rs:64-84`), so the ascetic (Unarmed 20, `classes/05-ascetic.toml:9`) still
starts with it. Value 30 is Cleave's and Crusher's gate (`talents/cleave.toml`,
`talents/crusher.toml`). Might holds the whole bare-hand line: Mighty kick, Crusher, and the hands
(§2.3). Finesse, Inner calm's tree, would split the die's chain across two trees for no gain; the
change is the same size either way.

### 2.2 Flurry and Inner calm need Martial arts, not the class

- `talents/flurry.toml`: `tree = "might"`, drop `granted`, add `needs = { talents = ["martial_arts"] }`.
  Without ki it would rarely strike: short of ki, no blow (`free_blow.rs:451-455`), free only at
  full tilt (`world/combat/gather.rs:176-180`, Lēohtfōt's momentum). So it needs the pool's talent.
- `talents/inner_calm.toml`: `needs = { talents = ["martial_arts"], level = 18 }` in place of
  `class = "ascetic"` (as #2973 does for Battle trance).

### 2.3 The hands: Might talents by Unarmed value (Q1)

| Talent | Die | `needs` | The table grants it at |
|---|---|---|---|
| Hardened hands | 1d8 | `weapon_skills = { unarmed = 40 }, level = 12` | 12 |
| Iron hands | 1d10 | `talents = ["hardened_hands"], weapon_skills = { unarmed = 60 }, level = 25` | 25 |
| Adamant hands | 1d12 | `talents = ["iron_hands"], weapon_skills = { unarmed = 80 }, level = 40` | 40 |

Each: `tree = "might"`, drop `granted`. They chain, as Dodge missiles needs Dodge and Breaker needs
Mighty kick: only the biggest die counts (`offence.rs:477`), and `needs` has no "does not hold",
so unchained, a lower step taken after a higher one would be a dead pick (`levelup:auto` too,
taking the first offer). Chained, each is a step: three picks to the d12, with or without Martial
arts. The ascetic is untouched; its table grants them in order. The values follow the curve: fighting alone reaches about 44 / 59 / 72 by levels
10 / 25 / 45, with rolls spent about 55 / 76 / 96 (`weapon_skills.toml:44-45`), so 80 at 40 asks a
puncher who spends rolls.

### 2.4 Unchanged: the ki tricks stay the ascetic's enhancers (Q2)

Step of the wind, Stunning strike, Roundhouse, Still mind, Diamond soul, Quivering palm, Perfect
self and Purity of body stay rows of the table. None opens a system nobody else can reach: each
spends the shared ki, or adds to it, or (Purity of body, `disease_immune`) is already reachable
(`talents/craving_spoken_to.toml:8`). So each is "a talent that adds a step", as the berserker
keeps its six rage talents (#2973 §5) and the thief keeps Improved sneak attack and Master thief
(`classes/08-thief.toml:40,43`). Their own effect kinds (`roundhouse`, `stunning_strike`,
`quivering_palm`, `wind_step`, `stillness`, `no_penalty_to`, `catch_missiles`) stay, as War cry's
and the thief's do.

**What this leaves ascetic-only, stated plainly:** those seven effect kinds and all of
`world/classes/ascetic.rs` (290 lines), the larger part of the ascetic's entry in the epic's
audit. They are steps on the shared ki, and Stunning strike is already the stronger version of a
shared system: the Brawler's Staggering fist (`weapon_abilities/stunning_fist.toml`, value 40: a
critical leaves the foe staggered), which is the epic's "a cheaper/stronger version". Q2 asks
whether to open more.

**The issue's idea, not taken:** the tricks as Brawler weapon abilities on stamina, with ki as a
second, cheaper pool. That is a second payment path on the weapon-active code, which pays
stamina only (`world/combat/weapon_active.rs:84,165`), plus bare-hand and no-time actives it does
not have; #2974's review counted the same path as five pieces of machinery for one active. Martial
arts as a pick gives the pool to anyone in data.

## 3. What each player gains

- **Anyone with Unarmed 30, from level 6:** Martial arts (the d6 and ki), then Flurry and, at 18,
  Inner calm; an of Stillness suffix and Hǣrsceorp that do something.
- **Any bare-handed fighter:** the die to d12 by Unarmed value, one pick a step (chained), with or
  without ki.
  Mighty kick's kick already rolls the bigger of its die and this one (`actor.rs:1829-1832`).
- **The ascetic's edge:** Martial arts and Flurry at level 1 with no pick and no Unarmed 30; the
  hands free at 12 / 25 / 40, ahead of the values; and the eight enhancers no one else gets.

## 4. Owner choices

**Q1. How the bare-hand die grows for everyone.**
- **A. The three hands as Might picks by Unarmed value (recommended).** Data only.
- B. The Unarmed skill grows the die itself (the issue's idea): a `die` curve on weapon skills.
  Machinery: 1 field, its loader check, 2 reads (`actor.rs:1574,1829`); the `unarmed_die` kind and
  the three hands talents go, and the ascetic's edge becomes a higher Unarmed start. Free for
  everyone, but it removes the ascetic's die rows. It also changes Mighty kick, whose "both" bonus
  reads `unarmed_die.is_some()` (`actor.rs:1830`); a higher Unarmed start raises the ascetic's
  to-hit and damage too (`weapon_skills.toml:246-247`); and three talents' en and fi lines go.

**Q2. Which ki tricks open.**
- **A. Only Martial arts and Flurry, with Inner calm (recommended).** Data only; the pool has a
  shared spender, and the ascetic keeps eight enhancers.
- B. Also Step of the wind (6), Stunning strike (12) and Roundhouse (18), as Might picks
  needing Martial arts at those levels. Machinery: 1 code line, the abilities menu's group arm
  for the three (`ability.rs:944-945`, as #2973 §6 does for Rage; if #2973's
  `Rage => Source::Talent` arm lands first, B widens that arm instead); snapshots
  `abilities-menu-roundhouse` and `abilities-menu-stunning-strike` move.

## 5. Build slice (one PR, under A and A)

**Data:** `talents/{martial_arts,flurry,inner_calm,hardened_hands,iron_hands,adamant_hands}.toml`;
the table's comment (`classes/05-ascetic.toml:21-23`).

**Red tests first** (core, `crate::test_support`; the level and the Unarmed value set by `xp:`,
`levelup:` and direct setup, never by a fought run; one behaviour each, no number restated from
data):

- `a_warrior_who_picks_martial_arts_holds_ki_full`: red today, the pick is refused.
- `martial_arts_is_not_offered_below_its_unarmed_value`.
- `pick(...)` asserts in `world/character/resource_talent_tests.rs`, beside today's (one
  behaviour each; red today where they expect a pick):
  - Flurry: a warrior holding Martial arts may pick it; one without may not.
  - Each hand: offered at its Unarmed value and level, not just below the value.
  - The chain: Iron hands is not offered without Hardened hands, Adamant hands not without Iron
    hands.
  - Inner calm, lines 212-213: `!pick("human,male,ranger", 18, "inner_calm")` still passes, but
    now for lacking Martial arts: give it that message and add the positive case (a ranger
    holding Martial arts may pick it at 18).
- Rolling the die and striking the flurry need no new test: `actor.rs:1574` and
  `free_blow.rs:447-455` read the talents, and `class_active_tests.rs:608`, `ascetic_tests.rs`
  and `world/classes/ki_tests.rs:71` (no other class holds ki at level 1: still true) cover them.

**Snapshots and tables.** Read each diff.

- Non-ascetics' pick lists gain six talents. `talents-screen.snap` (a dwarf warrior's "Other
  talents") stops at Crafts, above Might and Finesse, so it is not expected to move.
- An ascetic's Talents page shows Martial arts, Flurry and the hands under Might,
  no longer under "Class abilities": visible to the player. No snapshot shows an ascetic's page.
- `abilities-menu-roundhouse.snap` and `abilities-menu-stillness.snap` jump an ascetic straight
  up (`xp:200000` / `xp:2000000`, then `levelup:auto`; `ui/screen_snapshots/abilities.rs:139,149`).
  The table grants every hand before any pick is offered, since each hand's level gate equals its
  table level, so the picks do not change whatever the Unarmed value.
- The generated wiki tables: `talents-body.md` (the six rows) and `class-levels.md` (the ascetic's
  rows link out instead of anchoring, `xtask/src/wiki/talents.rs:395-404`).

**Language:** no description changes; all six read for anyone. No en or fi line moves
(`assets/lang/fi/data/talent.toml` keeps its hashes); `cargo xtask lang --check --strict fi`.

**Spec, docs and comments** (from `git grep -n -i -E "ascetic's|only.{0,40}ascetic|class =
\"ascetic\"|\bki\b"`): `spec/` has nothing to change. `docs/dev/progression.md:180` (the die),
`:585-591` (Inner calm "ascetic 18"; Martial arts and Flurry in Might); `docs/dev/resources.md:129`
(Martial arts "(level 1) grants it"); `resources.toml:71-73`; `uniques/haersceorp.toml:1,6`.

**Wiki** (`cargo xtask wiki`, then `--check-links`):

- `class-ascetic.md:9-30,44-57`: the die table ("As an ascetic, your level picks the die") and the
  Martial arts and Flurry links, whose anchors move to `talents-body.md`;
- `ki.md:3-4,14,27-28`: who holds ki, the links;
- `sneak-attacks.md:34`, `magic-items.md:529`: Flurry's link;
- `resources.md:34,85`, `affixes.md:52-56`, `classes.md:89`, `talents.md:120-123`: ki and of
  Stillness no longer the ascetic's alone.

**Overlap with #2973:** `talents.md:120-123`, `progression.md:585-591`, `resources.md:85`,
`affixes.md:52-56` and `classes.md:89` are edited by both build slices; the second to merge
rebases its sentence. Two more:

- **One test function:** both edit the same function in `resource_talent_tests.rs`, #2973 at
  lines 206-208 (Battle trance), this one at 212-213 (Inner calm).
- **"The only class-limited picks"** (`progression.md:585-591`): after both land, Steady hand
  (ranger 12) is the only one left. The second slice to merge rewrites the sentence to say so,
  not just rebases it.

Saves are pinned per version: no shim. A saved ascetic keeps its talents by id.
