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

## 1. Summary

- **No Berserker-only mechanic is left.** No rule reads the class id: `git grep '"berserker"'
  crates/*/src xtask/src` finds only test modules (`character.rs:971`, `kit.rs:330`, both under
  `#[cfg(test)]`), a chargen test, and the wiki's class guide (`xtask/src/wiki/class_guide.rs:48`).
  No talent needs the class (`git grep 'class = "berserker"' assets` finds nothing).
- **The berserker's table keeps one row: Rage at level 1** (§2). The four other steps it had
  (Battle-scarred, Brutal critical, Mighty thews, Toughened) are removed by the owner's ruling.
- **Machinery added: none. Removed: the effect kinds `two_handed_crit` and `hardened`**, with the
  four talents. The text slice (§4) is folded into the same build: comments, a test name and wiki
  lines that still say "the berserker's rage" where any rager is meant.
- **The empty levels stay empty** (12, 25, 40, 60, and now 6, 18, 32, 50): recommended in Q2.

## 2. Each mechanic: the shared system, and the berserker's step

| Mechanic | The shared system (anyone) | The berserker's enhancement |
|---|---|---|
| **Rage** (the ability) | Had by whoever holds a `rage` talent effect (`TalentMods::has_active`, `talent.rs`). Today that is the berserker's row and the lesser profane gift Fury-hearted (`profane/fury_hearted.toml`, `excludes = ["rage"]`). Beornhama lends a rage to anyone (`uniques/beornhama.toml`) | Rage free at level 1 (`classes/01-berserker.toml:24`), the owner's words on #2994: *"berserker gets the rage talent level 1 with ability to fly into rage"* |
| **Raging** (+2 Strength and Toughness, −2 Intelligence, what it refuses) | A status (`status/120-raging.toml`), with its `blocks` holding for any actor that has it, whatever the source (`rage.md` §3) | None: the same for every rager |
| **The frenzy stance** | Entered by anyone raging with their own Rage ability, from any source (`world/combat/frenzy.rs`, `raging`: it reads the talent effect, not the class) | None |
| **Involuntary rage** | Anyone with the Rage ability, from any source (`rage.md` §4, `data/rules/rage.toml`) | None |
| **The rage talents** (Battle trance, Wild guard, Headlong, War cry, Blood frenzy, Mighty rage, Unstoppable) | Might picks, `needs = { active = "rage", level = N }` (`talents/battle_trance.toml`, `wild_guard.toml`, `headlong.toml`, `war_cry.toml`, `blood_frenzy.toml`, `mighty_rage.toml`, `unstoppable.toml`), met by Rage from any source | None beyond holding Rage from level 1, so it may take them from the first level each allows |
| **War cry and Intimidate** | Intimidate is a skill: being trained in it gives the Intimidate ability, a threat (`skills/intimidate.toml`, `ability.rs` `Ability::Intimidate`). War cry (a rage pick) adds Intimidate's benefit to its difficulty | Starts trained in Intimidate, `2d4+4` (`classes/01-berserker.toml:6`), as the warrior, witch and aristocrat do |
| **Skills** | Athletics, Survival, Listen, Swim: shared skills | Starting ranks: Athletics and Survival `2d6+10`, the others `2d4+4` (`01-berserker.toml:6`) |

Battle-scarred (6), Brutal critical (18), Mighty thews (32) and Toughened (50) were rows here;
the owner's ruling removed them, and with them the effect kinds `two_handed_crit` and `hardened`,
which nothing else used.

## 3. What each player gains

Nothing moves for anyone but the berserker, who loses its four steps (the ruling). Since the rage design:

- **Anyone** may come to rage through Fury-hearted, then pick every rage talent from its level;
  anyone may train Great Weapon to 80 and 100 for heavier criticals, take Hardy, and threaten with
  Intimidate.
- **The berserker** has Rage from level 1 and the best start in Athletics and Survival. The four
  small steps it had (Protection +1, a heavier critical with a two-hander, +2 Strength and
  Toughness, hit points past level 50) are gone by the owner's ruling.

## 4. The build: the ruling, and text that still says "the berserker's rage"

One PR (Part of #2794). Test first: a berserker at level 60 holds none of the four talents (red
before the rows go). It removes the four talents (their files, rows, en and fi lines, wiki rows
and generated tables) and the effect kinds `two_handed_crit` and `hardened` with their code and
tests. Level-up picks may shift; saves are pinned to the version, so no shim.

Folded in, since it touches the same files: the wording pass below. Docs, comments and one test
name only.

| Where | Today | After |
|---|---|---|
| `resources.toml:47` | "The berserker's rage (the Rage ability)" | "Rage (the Rage ability, the berserker's at level 1 or Fury-hearted's)" |
| `status/120-raging.toml:2` | "A berserker's rage" | "A rage" |
| `skills/intimidate.toml:6` | "War cry's (#844, the berserker's at 25)" | "War cry's (#844, a Might pick needing Rage, level 25)" |
| `experience.toml:22-23` | "Hardened (the berserker's talent)" | goes with Toughened: the comment no longer explains why `hp_level` is 50 |
| `content/resource.rs:88` | "a berserker's rage" | "a rage" |
| `world/classes/rage.rs:1` | "The berserker's rage in the world" | "Rage in the world" |
| `world/combat/fight.rs:1137` | "the berserker's rage" | "rage" |
| `world/combat/frenzy.rs:1` | "a berserker's rage puts them in it" | "one's own rage puts one in it" |
| `world/combat/frenzy_tests.rs:58` | `only_a_berserkers_own_rage_brings_the_frenzy`, comment "is not a berserker" | `only_ones_own_rage_brings_the_frenzy`, comment "holds no Rage" (the test is unchanged: Raging by the dev grant, no Rage ability, no frenzy) |
| `docs/dev/progression.md:29` | "The berserker's Rage" | "Rage (any source)" |
| `wiki/src/buffs.md:77-78` | "Raging comes with the berserker's rage, one of the class abilities" | "Raging comes with [Rage](rage.md), the berserker's from the first level and Fury-hearted's" |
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

2. **The empty levels 12, 25, 40 and 60 (and now 6, 18, 32 and 50): leave them empty?** `rage.md` §5 left them to this
   design. Filling them means either granting rage picks free on the table again (Battle trance at
   1 would be the issue's "higher start") or new talents. The first reverses the owner's
   *"stripping the rage enhancement talents out from the berserker class, and into pickable
   talents"*; the second adds talents, which agents do not.
   **Recommendation: leave them empty.** The berserker still gets a pick every third level like
   everyone (`experience.toml:74`), and spends them on the rage talents it qualifies for first.

3. **Rage itself: the gift as the only other source, or also a pick?** Today a non-berserker
   rages only through Fury-hearted (or Beornhama's lent rage). A pick (Might, needing Survival or
   Toughness) would widen it.
   **Recommendation: the gift only, as the owner chose on #2994** (*"One other source could be a
   profane gift"*). The mechanic is reachable, and Rage stays the berserker's mark. Any later
   source is one `needs` line or a gift file.
