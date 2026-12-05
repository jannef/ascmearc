# The Berserker enhances shared systems (#2794)

Part of #2791. The thief is the model (`docs/design/thief.md`). Written against `origin/main` at
2dc1c3d66. Nothing here is built.

Every mechanic only the berserker can reach becomes something anyone can pick. The berserker
gets it earlier and free, and keeps the talents that make it better. **This needs no new
machinery and no code change to the rules.** It is a data change, with docs, wiki and tests.

## What is exclusive today

| Mechanic | Where | Who reaches it |
|---|---|---|
| **Rage** (the pool, Raging, the frenzy stance) | `talents/rage.toml` (`tree = "class"`, `granted = true`); `resources.toml` `rage`; `status/120-raging.toml`; `world/classes/rage.rs` | the berserker's table at level 1. Beornhama lends anyone else 12 rage that only decays (`uniques/beornhama.toml`, `world/health/wakes.rs`) |
| **Battle trance**, **Wild guard** | `talents/battle_trance.toml`, `talents/wild_guard.toml`: `needs = { class = "berserker", level = 6 }` | berserker picks only |
| **Brutal critical** (`two_handed_crit`) | `talents/brutal_critical.toml`, read in `world/turn/actor.rs:1628` | the berserker's table at 18 |
| **Toughened** (`hardened`: hit points per level past `hp_level` 50) | `talents/hardened.toml`, read in `world/character/talent.rs:156` | the berserker's table at 50 |
| Battle-scarred's raging part, Headlong, War cry, Blood frenzy, Mighty rage, Unstoppable | `talents/*.toml`, `tree = "class"` | the berserker's table; all read Rage |

Dead rows elsewhere, because of this:

- The Howl's piety counts kills only while Raging (`faiths/070-howl.toml:20`). For any other
  worshipper that row is dead.
- The **of Fury** suffix raises the rage pool (`affixes/of_fury.toml`, on body armour, rings and
  amulets). The wiki calls it "dead weight" on anyone else (`wiki/src/resources.md:88`).

**The code is not class-bound.** Everything keys off holding a talent with the `rage` effect:

- `World::rage` reads `talent_mods(..).martial.rage` (`world/classes/rage.rs:18`).
- The frenzy stance reads `MartialMods::rage_status` (`world/combat/frenzy.rs:14`).
- The ability is listed by `Ability::had_by` → `has_active` (`ability.rs:694`), with no class check.
- Beornhama tells "own" from "lent" by the talent, not the class (`Actor::lent_pool`,
  `world/health/wakes.rs:44`).
- A class table may hand out an ordinary pickable talent: the ranger and thief get Evasion, the
  ranger gets Sic 'em (`classes/README.toml` `abilities`; `talents/sic.toml`).

## The change

### 1. Rage: a Might talent anyone may pick

`talents/rage.toml`:

- `tree = "might"`, drop `granted`;
- add `needs = { either = { skills = { survival = 20 }, stats = { toughness = 14 } }, level = 6 }`.

The berserker's table keeps `{ level = 1, talent = "rage" }`. The table never gives a talent
again to one who holds it, and a berserker holds it from level 1.

### 2. Battle trance and Wild guard need Rage, not the class

Both get `needs = { talents = ["rage"], level = 6 }` in place of `class = "berserker"`.

### 3. Brutal critical: a Might talent for great-weapon fighters

`talents/brutal_critical.toml`:

- `tree = "might"`, drop `granted`;
- add `needs = { weapon_skills = { great_weapon = 50 }, level = 18 }`.

The berserker's table keeps it at 18, free and without the skill. The Great Weapon style's own
`crit` ladder (`weapon_skills.toml:411`, +1 at 80, +2 at 100) is unchanged, and the two add.

### 4. Toughened: a Vigour talent for the hardy

`talents/hardened.toml`:

- `tree = "vigour"`, drop `granted`;
- add `needs = { talents = ["hardy"], level = 48 }`.

Level 48 is the last pick before `hp_level` (`experience.toml:48`, `talent_every = 3`), so a
picker gets all ten levels, as the berserker does. It does nothing before level 51. The
berserker's table keeps it at 50.

### 5. Unchanged

Battle-scarred, Headlong, War cry, Blood frenzy, Mighty rage and Unstoppable stay the berserker's
table rows. They no longer hold an exclusive system. They are the berserker's enhancers of the
shared Rage: "a talent that adds a step". War cry already rides on the shared Intimidate skill
(`skills/intimidate.toml`). Mighty thews (`stat`) is already an enhancer.

**Removed:** nothing. **Machinery added:** none (0 new effect kinds, fields, or code paths).

## What each player gains

- **Anyone with Survival 20 or Toughness 14, from level 6:**
  - Rage, with its frenzy stance and the exhaustion after it;
  - then Battle trance and Wild guard;
  - a Fury suffix that does something;
  - the Howl's kill row, for its worshippers.
  Raging still blocks reading, study and casting (`status/120-raging.toml`). So a caster who
  takes it pays for it.
- **A great-weapon fighter** (Great Weapon 50, level 18): Brutal critical.
- **Anyone hardy at 48:** Toughened, hit points from levels 51 to 60.
- **A non-berserker who picked Rage and wears Beornhama:** a full rage that builds, not a lent
  one. This already follows from `lent_pool`.
- **The berserker's edge:**
  - Rage at level 1 instead of 6, with no needs and no pick spent;
  - Brutal critical and Toughened free, without the skill or Hardy;
  - the six rage enhancers and Mighty thews, which no one else gets.

## Owner choices

1. **How others reach Rage.**
   - **A. A Might pick, needing Survival 20 or Toughness 14, level 6 (recommended).** Data only.
   - B. A gift of the Howl. No faith grants a talent on main (`faiths/*.toml` have no such
     field), so this needs new machinery: 1 field and its grant.
   - C. Both: A now, B with the gifts design.
2. **Brutal critical.**
   - **A. Pickable with Great Weapon 50 (recommended).** Data only, and the level-18 row stays.
   - B. Remove it, code and all (`two_handed_crit`: `talent/offence.rs`,
     `world/turn/actor.rs:1628`), and start the berserker at Great Weapon 20 instead of 10
     (`classes/01-berserker.toml:11`). It removes one effect kind, but leaves level 18 empty.
3. **The rage enhancers.**
   - **A. They stay the berserker's table rows (recommended).** They are the class's edge.
   - B. Open Headlong and Blood frenzy as Might picks needing Rage, level 12 and 40. Then the
     berserker's edge is only getting them earlier and free.

## Build slice (one PR)

**Data:** the four talent files above.

**Red tests first** (core, `crate::test_support`; a non-berserker reaches level 6 by `xp:` and `levelup:`
dev actions, never by a fought run):

- `a_warrior_with_toughness_14_picks_rage_and_rages`: listed in the abilities menu, Raging, in
  the frenzy, and rage builds when struck.
- `rage_is_not_offered_below_its_needs`.
- `battle_trance_needs_rage_not_the_berserker`.
- `a_picked_rage_is_filled_by_beornhama_not_lent`.
- `brutal_critical_and_toughened_are_offered_past_their_needs`.
- `the_berserker_table_still_grants_rage_brutal_critical_and_toughened`.

Random picks now see three more talents, so a snapshot of a levelled random character may move.
Read the diff.

**Language:** no description changes; the four descriptions already read for anyone. No en or fi
line changes (`assets/lang/fi/data/talent.toml` keeps its hashes); `cargo xtask lang --check
--strict fi` confirms.

**Spec and docs:**

- `spec/10-combat.md:39`: "only a berserker's rage" → "only rage".
- `spec/11-magic.md:112`: "a berserker's own Rage" → "one who holds Rage".
- `docs/dev/progression.md` rows 29 and 64: Rage is a Might talent the berserker's table gives.
- `docs/dev/experience.md:19`.
- `docs/dev/resources.md` and `docs/dev/magic-items.md`, where they say "berserker's" Rage.
- The data comments:
  - `stances.toml` header;
  - `status/120-raging.toml`;
  - `resources.toml` above `rage`;
  - `experience.toml:22`;
  - `uniques/beornhama.toml`.
- The module docs of `world/combat/frenzy.rs`, `content/stance.rs:7,29` and
  `world/health/wakes.rs`.

**Wiki** (run `cargo xtask wiki`, then `--check-links`):

- `rage.md`: who may take it, and its needs;
- `class-berserker.md`;
- `stances.md:27,33`;
- `resources.md:5,32,82,88`;
- `piety.md:66`;
- the generated talent tables (`talents-body.md`): Rage, Battle trance, Wild guard, Brutal
  critical, Toughened.

Saves are pinned per version: no shim. A saved berserker keeps its talents by id.
