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

## 1. Summary

- **No Berserker-only mechanic is left.** No rule reads the class id: `git grep '"berserker"'
  crates/*/src xtask/src` finds only test modules (`character.rs:971`, `kit.rs:330`, both under
  `#[cfg(test)]`), a chargen test, and the wiki's class guide (`xtask/src/wiki/class_guide.rs:48`).
  No talent needs the class (`git grep 'class = "berserker"' assets` finds nothing).
- **Every row of the berserker's table is an enhancer of a shared system** (§2). The thief keeps
  its own sneak-attack steps the same way (`talents/improved_sneak_attack.toml`,
  `master_thief.toml`, both `granted`, effect `sneak_step`, on the table at
  `classes/08-thief.toml:40,43`).
- **Machinery added: none. Removed: none.** The one change proposed is text: comments, a test
  name and wiki lines that still say "the berserker's rage" where any rager is meant (§4).
- **The empty levels stay empty** (12, 25, 40, 60): recommended in Q2.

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
| **Battle-scarred** (6) | Protection, effect `protection` (also Stone hide, Bulwark, Wild guard, ...) | Protection +1, free (`talents/battle_scarred.toml:7`) |
| **Brutal critical** (18) | Critical hits. Great Weapon, a style anyone can train, already raises a two-hander's critical multiplier: +1 at 80, +2 at 100 (`weapon_skills.toml:433`) | One more step with any two-handed weapon (`talents/brutal_critical.toml:7`, effect `two_handed_crit`, read at `world/turn/actor.rs:1665-1670`). The thief's `sneak_step` pattern: a class-only step on a shared system |
| **Mighty thews** (32) | Stats, effect `stat` (also Iron will, Stubborn, the oaths) | Strength +2, Toughness +2 (`talents/mighty_thews.toml`) |
| **Toughened** (50) | Hit points by level, up to `hp_level = 50` (`experience.toml:48`); Hardy adds more as you level, for anyone with Toughness 11 (`talents/hardy.toml`) | Levels 51 to 60 add hit points again, +3 each (`talents/hardened.toml`, effect `hardened`, read at `world/character/talent.rs:155-161`). Again a class-only step on a shared system |

`two_handed_crit` and `hardened` are the two effect kinds only the berserker holds. Neither
opens a system: each is one more step on one everyone has, exactly as `sneak_step` is for the
thief. They stay (Q1).

## 3. What each player gains

Nothing moves for anyone in this design. Since the rage design:

- **Anyone** may come to rage through Fury-hearted, then pick every rage talent from its level;
  anyone may train Great Weapon to 80 and 100 for heavier criticals, take Hardy, and threaten with
  Intimidate.
- **The berserker** has Rage from level 1, the best start in Athletics and Survival, and four
  small steps: Protection +1, a heavier critical with a two-hander, +2 Strength and Toughness,
  and hit points past level 50.

## 4. The one slice: text that still says "the berserker's rage"

Docs, comments and one test name only, so not test-first (`ops/agents/rules.md` "Test first":
docs are exempt). No data value, no rule, no player string in `assets/lang/` changes, so no en or
fi line moves.

| Where | Today | After |
|---|---|---|
| `resources.toml:47` | "The berserker's rage (the Rage ability)" | "Rage (the Rage ability, the berserker's at level 1 or Fury-hearted's)" |
| `status/120-raging.toml:2` | "A berserker's rage" | "A rage" |
| `skills/intimidate.toml:6` | "War cry's (#844, the berserker's at 25)" | "War cry's (#844, a Might pick needing Rage, level 25)" |
| `experience.toml:22-23` | "Hardened (the berserker's talent)" | "Toughened (`hardened`, the berserker's at 50)": the talent's name is Toughened |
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

1. **Brutal critical and Toughened: keep them as the berserker's own steps?** They are the only
   effect kinds the class alone holds (`two_handed_crit`, `hardened`), but each adds a step to a
   shared system, as the thief's `sneak_step` does. The other way is to make them Might and Vigour
   picks (Great Weapon 50 at level 18; Hardy at level 48), as #2973 proposed.
   **Recommendation: keep them.** Great Weapon's ladder already gives anyone heavier criticals,
   and Hardy more hit points; turning the class's steps into picks is the method the owner
   rejected on #2973, and it would leave the berserker its Rage and two rows.

2. **The empty levels 12, 25, 40 and 60: leave them empty?** `rage.md` §5 left them to this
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
