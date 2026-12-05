# The Craftsperson enhances shared systems (#2805)

Part of #2791. Two rounds merged into one (round 1: this file's first version; round 2: the PR
comment written in a fresh context). Written against `origin/main` 3ce4b3787. Nothing is built.
Paths are under `assets/data/` and `crates/ascmearc-core/src/` unless given in full.

## Summary

**Crafting is already a shared system.** Professions are trained skills, and every recipe belongs
to its skill: *"Every recipe is its skill's (#1387, the owner): the untrained see none and make
none"* (`docs/dev/crafting.md:145`). The gate is one function, `World::untrained`
(`world/crafting/craft.rs:560-569`). The craftsperson still locks four field actions of a trade
behind class talents.

**The common rule: a trade's actions belong to its skill.** This is #1387 carried from recipes to
actions. Anyone trained in the skill may use the action, and the class lock goes:

- **Rig** goes to anyone trained in Disable device (thieves, kobolds, and anyone who trains it).
  The kobolds' special grant goes with it.
- **Make do and mend** goes to anyone trained in the profession of the item's material.
- **Field forge** goes to anyone trained in Metalcraft.
- **Eye for the make** becomes what anyone trained in the material's profession reads on an item.

This needs no clean-slate design issue. It is #1387's existing rule applied to three `had_by`
reads and one perception check, not a new mechanic like rage or polymorph.

**What is left of the class:** the trades (class-only, as the owner ruled), Waste not, Patron,
Quick hands, Master's hand and Maker's mark. All of these change numbers on shared crafting or are
its town helper, and none of them locks an action.

**Machinery:** 5 talents and 5 effect kinds deleted, `regrant`'s kobold-only branch deleted, and
the kobolds' talent line deleted. Added: one rules file, one `rigs.toml` field, and one
`Source::Skill` arm. Net, the code gets shorter.

## 1. Verdict

| | Round 1 (pickable talents with skill gates) | Round 2 (a trade's actions belong to its skill) |
|---|---|---|
| Common system | none: five talents become picks gated at skill 15 | yes: #1387's rule carried to actions |
| Thinner class | no: all ten rows stay | yes: four rows go |
| Class-only machinery removed | `regrant`'s branch | 5 talents, 5 effects, the kobold grant, `regrant`'s branch (found in round 1) |
| Owner rulings | keeps them, but it is the data-flag shuffle rejected in #2973 | keeps them; it also moved the approved table's remaining rows, which is not needed |
| Size | 1 line, plus 3 shared lines, the Merchant's `place_given` line and five gates | 1 rules file, 1 field, 3 reads, 1 arm |
| Got right | the kobold `regrant` branch; Patron's placing gap; a thorough wiki, docs and tests list | the system; folding Time served into data; Patron kept as the class's |
| Got wrong | the method itself | moving Quick hands etc. to 25/40/60; an optional 25 % Disable device skill (gold-plating) |

**Round 2's design is kept**, without its table shift or its optional skill. Round 1's kobold
branch and its list of what moves are kept too.

## 2. The craftsperson today

`classes/14-craftsperson.toml:16-27`: ten rows, all granted, plus two trades at creation (`:12`).
No rule checks the class; each reads a talent effect (`talent.rs:419-421`;
`perception/truth.rs:580,608`).

## 3. The change

| Row (level) | Today | After |
|---|---|---|
| Time served (1) | `trade_bonus` 6, read only in `learn_trade` (`world/crafting/trade.rs:43`). Trades are class-only (`talents/smith.toml:9`), so it always adds the same +6 to the same people | **deleted.** The seven trades' `dice = "3d6"` (`smith.toml:10` and its six siblings) become `"3d6+6"`. `trade_bonus` goes (`talent/craft.rs:89,102,149`) |
| Eye for the make (1) | `eye_for_make` (`truth.rs:580,608`) | **deleted.** The make lines show for an item whose main material's profession the viewer is trained in (`World::profession_of`, `world/items/stock.rs:13`). Capacity already shows to anyone trained in Appraise (`truth.rs:580`), and the class starts with Appraise (`14-craftsperson.toml:8`) |
| Make do and mend (18) | `craft.make_do` (`talent.rs:420`). Untrained, the check is the stat alone (`docs/dev/crafting.md:1057`) | **deleted as a talent.** `had_by` becomes: trained in the material's profession (`mend_by`, `world/crafting/make_do.rs:113-124`). `seconds` and `difficulty` move to `rules/mend.toml` |
| Trapwright (25) | `craft.rigs` (`talent.rs:421`). The check adds `rigs.toml`'s `skill` (`rigs.toml:48`, `woodcraft`) through `craft_check` (`world/crafting/rig.rs:409`) | **deleted.** `had_by` becomes: trained in `rigs.toml`'s `skill`, now `disable_device`. A new `rigs.toml` field `effect = "disarm"` has the check read that skill's `disarm` curve (`skills/disable_device.toml`), since Disable device has no `craft` benefit |
| Field forge (32) | `craft.field_forge` (`talent.rs:419`) | **deleted as a talent.** `had_by` becomes: trained in Metalcraft. `seconds` moves to `rules/mend.toml` |
| Waste not (6), Patron (12), Quick hands (40), Master's hand (50), Maker's mark (60) | numbers on shared salvage, recipes, Temper, time and grade; Patron is the class's town helper (`campaigns/ascmearc/data/towns/ceaptun.toml:47`) | **stay at their levels.** The approved table (`docs/design/craftsperson.md` §13.10) keeps its rows; the gaps simply stay empty |

**The menu.** The three actives stay `ClassActive` variants and are filed under the skill, as
Disarm is (`ability.rs:945,953-960`): one arm,
`Ability::Class(ClassActive::MakeDo | FieldForge | Rig) => Source::Skill`. No key and no new menu
(#156).

**The kobolds.** Kobolds start trained in Disable device (`races.toml:438`, `1d6+4`), so they still
rig from level 1. `talents = ["trapwright"]` (`races.toml:446-448`) and its comment (`:81`) go.
`Talents::regrant`'s `class_granted` branch (`talent.rs:203-204,215-216,219-222`) served only that
line, and is deleted.

**Who gains.** Thieves (Disable device known-for, `classes/08-thief.toml:10-11`) and kobolds can
rig. Dwarves, duergar, rangers, druids, commoners and the apprentice smith get mending, the eye, and
(with Metalcraft) Field forge. The craftsperson loses nothing: its two trades open the three.
Note that a craftsperson rigs only if trained in Disable device (Q1).

## 4. Owner rulings relied on

| Source (records, not the owner's own posts) | Words | Here |
|---|---|---|
| `docs/dev/crafting.md:145` | *"Every recipe is its skill's (#1387, the owner): the untrained see none and make none"* | the common rule |
| `docs/design/craftsperson.md:372` (§13.1) | *"**The craftsperson at level 1 only** (the proposed default, anyone at creation, was overruled)"* | the trades stay the class's |
| `docs/design/craftsperson.md` §13.10 | *"the level table is approved as written"* | the kept rows stay at their levels |
| §13.13, #2671 | the makeshift anvil stays; *"this must be fixed"* | Field forge's rules unchanged |

## 5. Owner questions

1. **Which skill opens rigging?** **Recommended: Disable device.** It is the trap skill, and thieves
   and kobolds already have it. It needs one `rigs.toml` field. The other choice is Woodcraft,
   today's check skill: no field, and rigging opens to rangers, druids and wrights instead.
2. **Field forge: generalise, or delete?** **Recommended: generalise it to Metalcraft.** It is the
   only way to temper away from town (§13.13). Deleting it removes `world/crafting/field_forge.rs`
   and the `makeshift_anvil`.
3. **Patron: keep it as the class's, or make it a pick?** **Recommended: keep it.** It sells the
   graded recipes of the holder's own professions (`world/crafting/patron.rs:86-99`): an enhancer of
   shared crafting. A pick needs the Merchant's `place_given` line (`world/classes/stipend.rs:132`).

## 6. Slices (test-first, one PR each)

| Slice | Red test (one behaviour each) |
|---|---|
| 1. Time served into the trades' dice | `a_trade_is_handed_down_at_its_dice_alone` (`trade_tests.rs`; red: +6 from `trade_bonus`) |
| 2. Rigging to Disable device; the kobold line and `regrant`'s branch go | `one_trained_in_disable_device_may_rig` and `one_untrained_may_not` (`rig_tests.rs`); `kobolds_are_trapwrights` (`world/character/racial_tests.rs:376`) becomes `kobolds_may_rig`; `a_kobold_craftsperson_never_holds_it_twice` (`:389`) goes |
| 3. Mend and Field forge to their skills | `mending_needs_the_materials_profession`, `field_forge_needs_metalcraft`; the arm: `the_trade_actives_are_listed_under_skill` |
| 4. Eye for the make to the profession | `make_lines_show_to_one_trained_in_the_materials_profession` (`perception` tests) |

**Each slice also edits:**
- data: `talents/*.toml` and `talents/README.toml:238,245`; `classes/14-craftsperson.toml:13-27`;
- language: `assets/lang/{en,fi}` for removed talents and any reworded line;
- wiki: `wiki/src/{class-craftsperson,traps,crafting}.md`, `wiki/src/races.md:89`, `wiki/TERMS.md:165`, and
  the generated talents and abilities tables; `cargo xtask wiki --check-links`;
- docs: `docs/dev/crafting.md`, `docs/dev/traps.md:125-156`, `docs/dev/progression.md:443`;
- spec: `spec/10-combat.md:89`, `spec/12-character.md:173`.

**May move:** `rig-list` and `abilities-menu-*` screen snapshots, the Talents page snapshots, and
`levelup:auto` runs. Regenerate them and read every diff. No golden. Saves are pinned per version,
so no shim is needed.
