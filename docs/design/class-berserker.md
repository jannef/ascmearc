# The Berserker enhances shared systems (#2794)

Part of #2791. Written against `origin/main` at 0d5c2d3fa. Nothing here is built. Paths are under
`assets/data/` for data and `crates/ascmearc-core/src/` for code, unless they name another root.

## 0. Where this stands

The first draft, #2973, made the berserker's things into talent picks. The owner rejected it
(2026-12-05): *"the real question is how raging works as a mechanic"*, and moved that question to
#2994. Its design, `docs/design/rage.md`, is approved and **built** in five PRs: the refusals
(#3003), holding back (#3004), involuntary rage (#3005), the rage talents as Might picks needing
Rage (#3046), and the Fury-hearted gift (#3053).

So the mechanic this issue was mostly about is already common. What is left is to check the
rest of the class against the epic's rule (*"a class only enhances them a little"*, #2791) and
to answer what `rage.md` §5 left to this design: *"The levels these five rows leave empty in the
berserker table are for the berserker's own design."*

## The owner's ruling (2026-12-07)

*"get rid of battle scarred, brutal criticals, toughened, mighty thews"*

So the berserker's rows at 6 (Battle-scarred), 18 (Brutal critical), 32 (Mighty thews) and 50
(Toughened) go, with their talents, and nothing replaces them (the owner's standing rule: remove
rules, never replace them). The two effect kinds only they used, `two_handed_crit` (Brutal
critical) and `hardened` (Toughened), go with them, code and all: no other talent, item or unique
holds either (`git grep` over `assets/`; the affix also named `hardened`, +Protection on armour,
is a different thing and stays). This answers Q1. The rest of this document is updated to match.

## Rage from the Howl (#3210, 2026-12-07)

The owner, on the stages of rage: *"Howl gives raging immediately upon being accepted to the
faith. Berserker starts in the faith. so Howl gives 4 stages."* `docs/design/rage-degrees.md`
(#3210, approved) is now the home of everything about rage: its stages, where they come from, the
Howl's gifts, Kinbane (the renamed Fury-hearted), and Mighty rage's removal. For this class it
means one thing: **the berserker starts professing the Howl, and its Rage is the Howl's gift at
acceptance**, one stage at level 1, up to four by the god's favour (`rage-degrees.md` §3.1,
§3.4). The class's `{ level = 1, talent = "rage" }` row goes, so after the ruling above its
table is empty. That answers Q3. **Built** (#3214): the class's `faith = "howl"` and the row's
removal (`docs/dev/faith.md` "At creation").

## 1. Summary

- **No Berserker-only mechanic is left.** No rule reads the class id: `git grep '"berserker"'
  crates/*/src xtask/src` finds only test modules (`character.rs:971`, `kit.rs:330`, both under
  `#[cfg(test)]`), a chargen test, and the wiki's class guide (`xtask/src/wiki/class_guide.rs:48`).
  No talent needs the class (`git grep 'class = "berserker"' assets` finds nothing).
- **The berserker's table is empty.** Its Rage comes from starting in the Howl's faith
  (`rage-degrees.md` §3.4), not from a class row. The four other steps it had (Battle-scarred,
  Brutal critical, Mighty thews, Toughened) are removed by the owner's ruling.
- **Machinery added here: none** (the class `faith` field, the start in the Howl, is
  `rage-degrees.md`'s). **Removed: the effect kinds `two_handed_crit` and `hardened`**, with the
  four talents. The text slice (§4) is folded into the same build: comments, a test name and wiki
  lines that still say "the berserker's rage" where any rager is meant.
- **The empty levels stay empty** (now every level): recommended in Q2.

## 2. Each mechanic: the shared system, and the berserker's step

| Mechanic | The shared system (anyone) | The berserker's enhancement |
|---|---|---|
| **Rage** (the ability) and its stages | Had by whoever holds a `rage` talent effect (`TalentMods::has_active`, `talent.rs`): the Howl's gifts, the profane gift Kinbane, Beornhama. Where each stage comes from is `rage-degrees.md` §3 | It starts in the Howl's faith, so it has the Howl's Rage at level 1 (`rage-degrees.md` §3.4). No class row |
| **Raging** (+2 Strength and Toughness, −2 Intelligence a stage, what it refuses) | A status (`status/120-raging.toml`), with its `blocks` holding for any actor that has it, whatever the source (`rage.md` §3); its stages, `rage-degrees.md` §2 | None: the same for every rager |
| **The frenzy stance** | Entered by anyone raging with their own Rage ability, from any source (`world/combat/frenzy.rs`, `raging`: it reads the talent effect, not the class) | None |
| **Involuntary rage** | Anyone with the Rage ability, from any source (`rage.md` §4, `data/rules/rage.toml`) | None |
| **The rage talents** (Battle trance, Wild guard, Headlong, War cry, Blood frenzy, Unstoppable; Mighty rage goes, `rage-degrees.md` §6) | Might picks, `needs = { active = "rage", level = N }` (`talents/battle_trance.toml`, `wild_guard.toml`, `headlong.toml`, `war_cry.toml`, `blood_frenzy.toml`, `unstoppable.toml`), met by Rage from any source | None beyond holding Rage from level 1, so it may take them from the first level each allows |
| **War cry and Intimidate** | Intimidate is a skill: being trained in it gives the Intimidate ability, a threat (`skills/intimidate.toml`, `ability.rs` `Ability::Intimidate`). War cry (a rage pick) adds Intimidate's benefit to its difficulty | Starts trained in Intimidate, `2d4+4` (`classes/01-berserker.toml:6`), as the warrior, witch and aristocrat do |
| **Skills** | Athletics, Survival, Listen, Swim: shared skills | Starting ranks: Athletics and Survival `2d6+10`, the others `2d4+4` (`01-berserker.toml:6`) |

Battle-scarred (6), Brutal critical (18), Mighty thews (32) and Toughened (50) were rows here;
the owner's ruling removed them, and with them the effect kinds `two_handed_crit` and `hardened`,
which nothing else used.

## 3. What each player gains

Nothing moves for anyone but the berserker, who loses its four steps (the ruling). Since the rage design:

- **Anyone** may come to rage through the Howl (open to every race) or Kinbane, then pick every
  rage talent from its level;
  anyone may train Great Weapon to 80 and 100 for heavier criticals, take Hardy, and threaten with
  Intimidate.
- **The berserker** starts in the Howl with its Rage from level 1 (`rage-degrees.md` §3.4) and
  the best start in Athletics and Survival. The four
  small steps it had (Protection +1, a heavier critical with a two-hander, +2 Strength and
  Toughness, hit points past level 50) are gone by the owner's ruling.

## 4. The build: the ruling, and text that still says "the berserker's rage"

One PR (Part of #2794). Test first: a berserker at level 60 holds none of the four talents (red
before the rows go). It removes the four talents (their files, rows, en and fi lines, wiki rows
and generated tables) and the effect kinds `two_handed_crit` and `hardened` with their code and
tests. Level-up picks may shift; saves are pinned to the version, so no shim.
The Rage row and the start in the Howl are not this build's: they come with `rage-degrees.md`'s
second slice (its §8), which removes the row when it gives the berserker its faith (built, #3214).

Folded in, since it touches the same files: the wording pass below. Docs, comments and one test
name only.

| Where | Today | After |
|---|---|---|
| `resources.toml:47` | "The berserker's rage (the Rage ability)" | "Rage (the Rage ability, from any source)" |
| `status/120-raging.toml:2` | "A berserker's rage" | "A rage" |
| `skills/intimidate.toml:6` | "War cry's (#844, the berserker's at 25)" | "War cry's (#844, a Might pick needing Rage, level 25)" |
| `experience.toml:22-23` | "Hardened (the berserker's talent)" | goes with Toughened: the comment no longer explains why `hp_level` is 50 |
| `content/resource.rs:88` | "a berserker's rage" | "a rage" |
| `world/classes/rage.rs:1` | "The berserker's rage in the world" | "Rage in the world" |
| `world/combat/fight.rs:1137` | "the berserker's rage" | "rage" |
| `world/combat/frenzy.rs:1` | "a berserker's rage puts them in it" | "one's own rage puts one in it" |
| `world/combat/frenzy_tests.rs:58` | `only_a_berserkers_own_rage_brings_the_frenzy`, comment "is not a berserker" | `only_ones_own_rage_brings_the_frenzy`, comment "holds no Rage" (the test is unchanged: Raging by the dev grant, no Rage ability, no frenzy) |
| `docs/dev/progression.md:29` | "The berserker's Rage" | "Rage (any source)" |
| `wiki/src/buffs.md:77-78` | "Raging comes with the berserker's rage, one of the class abilities" | "Raging comes with [Rage](rage.md)" |
| `wiki/src/classes.md:89` | "the berserker's rage or the ranger's focus" | "the berserker's rage": Focus is gone (`class-ranger.md` §3), so its half goes too |
| `wiki/src/miscasts.md:75`, `wiki/src/food.md:129` | "a berserker's Frenzy" / "frenzy" | "the frenzy of a rage" |

Left as they are, because they are true: `classes/01-berserker.toml:21`, `uniques/beornhama.toml:5`
and `spec/11-magic.md:114` ("a berserker's own Rage filled": the comparison is with one who has
the ability; reword to "one with the Rage ability's" if the slice touches the line anyway),
`uniques/wergild.toml:2` (flavour: "the berserker's" axe, which any rager may use),
`world/health/wakes_tests.rs:2`, `crates/ascmearc/src/ui/screen_snapshots/pages.rs:158` (a
berserker's character is the one shown).

Checks: `cargo xtask docs-check`, `cargo xtask hygiene`, `cargo xtask wiki --check-links`,
`cargo test -p ascmearc-core frenzy`. Saves: nothing saved changes.

## 5. Questions for the owner

1. **Brutal critical and Toughened: keep them as the berserker's own steps?** **Answered** by the
   owner, 2026-12-07: *"get rid of battle scarred, brutal criticals, toughened, mighty thews"*.
   All four go, and nothing replaces them.

2. **The empty levels (now all of them): leave them empty?** `rage.md` §5 left them to this
   design. Filling them means either granting rage picks free on the table again (Battle trance at
   1 would be the issue's "higher start") or new talents. The first reverses the owner's
   *"stripping the rage enhancement talents out from the berserker class, and into pickable
   talents"*; the second adds talents, which agents do not.
   **Recommendation: leave them empty.** The berserker still gets a pick every third level like
   everyone (`experience.toml:74`), and spends them on the rage talents it qualifies for first.

3. **Rage itself: the gift as the only other source, or also a pick?** **Answered** by the owner
   on #3210, 2026-12-07: *"Howl gives raging immediately upon being accepted to the faith.
   Berserker starts in the faith."* Rage comes from the Howl's faith, open to every race, from
   Kinbane, and from Beornhama; no pick (`rage-degrees.md` §3).
