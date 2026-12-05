# The Berserker enhances shared systems (#2794)

Part of #2791. The thief is the model (`docs/design/thief.md`). Written against `origin/main` at
2dc1c3d66. Nothing here is built.

Every mechanic only the berserker can reach becomes something anyone can pick. The berserker
gets it earlier and free, and keeps the talents that make it better. **This needs no new
machinery.** It is data and one menu-group line (§6), with docs, wiki and tests.

The issue's idea of a "higher start" for the berserker's Rage is dropped on purpose. Getting
Rage five levels earlier, free, is the head start, and it needs no second talent.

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

### 5. Unchanged: the six rage talents stay the berserker's

Battle-scarred, Headlong, War cry, Blood frenzy, Mighty rage and Unstoppable stay rows of the
berserker's table. This is decided, not an owner choice:

- **The issue says so:** "the berserker's table then gives it at level 1 with a higher start,
  and the rest of the table stays as enhancers" (#2794).
- **The thief does the same.** Improved sneak attack and Master thief stay the thief's own rows
  (`classes/08-thief.toml:40,43`). They grow the sneak multiplier everyone has.

None of the six opens a system nobody else can reach. Each needs the shared Rage, so each is "a
talent that adds a step".

- War cry is a stronger form of the threat anyone trained in Intimidate makes
  (`skills/intimidate.toml`, `rules/intimidate.toml`).
- War cry and Unstoppable keep effect kinds of their own (`war_cry`, `unstoppable`). The thief's
  steps on the sneak multiplier keep theirs the same way.

Mighty thews (`stat`) is already an enhancer.

### 6. The one code line: Rage's menu group

`Ability::source` puts every class active under the abilities menu's **Class** heading
(`ability.rs:945`). A warrior who picked Rage would see it there, beside nothing of their class.

Sic 'em met the same case when it was opened to everyone (#2793). It got one arm of its own
(`ability.rs:944`). Rage gets the same:

```rust
Ability::Class(ClassActive::Rage) => Source::Talent,
```

`Source::Talent` is Second wind's group. War cry stays under Class.

**Removed:** nothing. **Machinery added:** none: no new effect kind, field, or rule. The one
change to code is the menu arm above.

## What each player gains

- **Anyone with Survival 20 or Toughness 14, from level 6:**
  - Rage, with its frenzy stance and the exhaustion after it;
  - then Battle trance and Wild guard;
  - a Fury suffix that does something;
  - the Howl's kill row, for its worshippers.

  Raging still blocks reading, study and casting (`status/120-raging.toml`). So a caster who
  takes it pays for it.
- **Elves and the other frail races** reach Rage only through Survival. Their Toughness tops out
  at 12 (`races.toml:127-128`). This is intended: the needs are "hardy or wild", and they may
  still be wild.
- **A great-weapon fighter** (Great Weapon 50, level 18): Brutal critical.
- **Anyone hardy at 48:** Toughened, hit points from levels 51 to 60. A berserker who picks it
  at 48 loses nothing at 50: a table row already held gives the pick back (`held_already`,
  `world/classes/class.rs`).
- **A non-berserker who picked Rage and wears Beornhama:** a full rage that builds, not a lent
  one. This already follows from `lent_pool`.
- **The berserker's edge:**
  - Rage at level 1 instead of 6, with no needs and no pick spent;
  - Brutal critical and Toughened free, without the skill or Hardy;
  - the six rage talents and Mighty thews, which no one else gets.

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
     (`classes/01-berserker.toml:11`). It removes one effect kind, but it changes the class's
     start and leaves level 18 empty.

## Build slice (one PR)

**Data:** the four talent files of §1–4.

**Code:** the menu arm of §6.

**Red tests first.** They go in core and use `crate::test_support`. A non-berserker reaches
level 6 by the `xp:` and `levelup:` dev actions, never by a fought run. Each test checks one
thing:

- `a_warrior_with_toughness_14_may_pick_rage`.
- `rage_is_not_offered_below_its_needs`.
- `a_picked_rage_is_listed_under_talents`: the menu group, §6.
- `battle_trance_needs_rage_not_the_berserker`.
- `a_picked_rage_is_filled_by_beornhama_not_lent`.
- `brutal_critical_and_toughened_are_offered_past_their_needs`.
- `the_berserker_table_still_grants_rage_brutal_critical_and_toughened`.

Raging, the frenzy and rage building need no new test. Their tests already do not depend on the
class (`world/combat/frenzy_tests.rs`, `world/character/resource_tests.rs`).

**One existing test would pass for the wrong reason.** `world/character/resource_talent_tests.rs:206-208`
asserts `!pick("human,male,warrior", 6, "battle_trance")`, "not a berserker". After the change
it still passes, but because the warrior lacks Rage.

- Change its message to "no Rage".
- Add the positive case: a warrior who holds Rage may pick Battle trance at 6.

**Snapshots and tables that move.** Read each diff.

- Non-berserkers' pick lists gain **five** talents: Rage, Brutal critical and Toughened, then
  Battle trance and Wild guard once they hold Rage.
- A berserker's own Talents page shows Rage, Brutal critical and Toughened under Might and Vigour,
  no longer under "Class abilities". This is visible to the player.
- `crates/ascmearc/src/ui/snapshots/ascmearc__ui__screen_snapshots__talents-screen.snap`: a
  warrior's "Other talents", which lists every talent with its needs, gains the rows in view.
- `ascmearc__ui__screen_snapshots__abilities-menu-war-cry.snap`: Rage leaves the "Class" heading
  for the talents' group (§6).
- The generated wiki tables: `talents-body.md` and the berserker's class table.

**Language:** no description changes. The four descriptions already read for anyone. No en or fi
line changes (`assets/lang/fi/data/talent.toml` keeps its hashes); `cargo xtask lang --check
--strict fi` confirms.

**Spec, docs and comments.** Built from `git grep -n -i -E "berserker's (own )?rage|berserker's
frenzy|only.{0,30}berserker|class abilit"` and a read of the rage pages:

- `spec/10-combat.md:39`: "only a berserker's rage" → "only rage".
- `spec/11-magic.md:112`: "a berserker's own Rage" → "one who holds Rage".
- `docs/dev/progression.md`:
  - line 29 (`rage.rs`'s row) and line 64;
  - lines 585 and 591 ("Might, berserker 6": now "Might, needs Rage, 6");
  - line 592 ("the stance a berserker's rage holds them in").
- `docs/dev/experience.md:19` (Hardened).
- The data comments:
  - `stances.toml:4`;
  - `status/120-raging.toml:2`;
  - `resources.toml:43`;
  - `experience.toml:22`;
  - `uniques/beornhama.toml:5`.
- The code comments:
  - `content/resource.rs:88`;
  - `content/stance.rs:7,29`;
  - `content/access_character.rs:72`: `class_active` finds the talent in any tree, not only the
    class tree;
  - `world/combat/fight.rs:1146`;
  - `world/combat/frenzy.rs:1-5`;
  - `world/health/wakes.rs`.

**Wiki** (run `cargo xtask wiki`, then `--check-links`):

- `rage.md`, throughout: who may take it, its needs, and the berserker's rows as the berserker's
  enhancers (from line 3, and "The berserker's later levels add to it");
- `class-berserker.md`;
- `abilities.md:73`: Rage leaves the "Class abilities" list;
- `buffs.md:76`;
- `classes.md:89`;
- `stances.md:27,33`;
- `resources.md:5,32,82,88`;
- `piety.md:66`;
- `food.md:129` and `miscasts.md:75`: "a berserker's frenzy" becomes "a frenzy" if it is no
  longer only theirs;
- the generated tables above.

Saves are pinned per version: no shim. A saved berserker keeps its talents by id.
