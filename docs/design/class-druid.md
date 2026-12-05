# The Druid enhances shared systems (#2797)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the one the sibling
drafts use (Berserker #2973, Warrior #2974, Ascetic #2977, Witch #2979, Wizard #2980, Ranger
#2983, Bard #2984): a class thing that the code already keys to a talent, not to the class,
becomes a pickable talent in data, and the class table still grants it at its level. Written
against `origin/main` at 1fdeb8260; the owner's changes (§2.2, §2.3) checked at 0df787796. Nothing
here is built.

**The owner's approval, with changes** (#2989, 2026-12-05): *"take the pack leader and lord of the
wild out. give them conjuration and transmutation skills from the start. other than that, approved
for now"*, then *"create conjuration school"* (#3018).

**Machinery added: none.** No druid row is an active (`Ability::Class`), so the shared
`Source::Talent` menu arm and the wiki's `class_holders` line (`xtask/src/wiki/abilities.rs`)
gain nothing from the druid. **Removed:** two talents (Pack leader, Lord of the wild), and the
four summon fields of `ally_mod` that only they set (`count`, `duration_percent`, `lasting`,
`most`), with their seven reads, the menu's count line and the wiki generator's arms (§2.2).

## 1. What is exclusive today

The table is `classes/04-druid.toml:32-50`, 17 rows. No rule reads the druid's class id:
`git grep '"druid"' crates/*/src xtask/src` finds only tests (`kit.rs:848` is in the test module
from `kit.rs:844`) and the wiki's class guide (`xtask/src/wiki/class_guide.rs:76`).

| Rows | Why they are already shared, or stay the druid's |
|---|---|
| Spark, Willow's sway (`barkskin`), Call of the wild, Water walking, Bramble, Call lightning, Rime, Gale, Call of the forest, Cloudburst, Call the elements, Flame and frost (12 rows, 13 spells) | each a `kind = "spell"` talent whose spell has a scroll (`objects/scroll_of_<spell>.toml`, all 13 present), so anyone learns it. The row is the spell known free |
| Beast-friend (1) | the Wayfarer pick itself, Willpower 13 (`talents/beast_friend.toml:4,6`), named by the table (#790) |
| **Wild kinship** (1) | enhancer: an ally's kill paid in full, `ally_share 100` (`talents/wild_kinship.toml:10`). Anyone gets the same from Beast-bond (Wayfarer, Handle animal 20, `talents/beast_bond.toml:10-11`); `World::ally_share` reads talents only (`world/allies/ally.rs:238-244`). Stays (§3) |
| **Pack leader** (32), **Lord of the wild** (60) | enhancers of the calls: `ally_mod { count, most, duration_percent, lasting }` (`talents/pack_leader.toml:9`, `lord_of_the_wild.toml:9`), read from `talent_mods` for any summon or raised corpse the holder casts (`world/magic/summon_spell.rs:60`, `corpse_spell.rs:159-162`). **Removed by the owner** (§2.2) |

The issue's other two points are out of date:
- `ally_share = 100` read by class id: gone since #2832, which made it Wild kinship.
- The calls' `study_difficulty` (8–12): retired by #2954. Their `difficulty` is now 17, 30 and 40
  (`spells/call_of_the_wild.toml:8`, `call_of_the_forest.toml:8`, `call_the_elements.toml:9`).

So: the 12 spell rows and Beast-friend are shared; Wild kinship's effect is shared through
Beast-bond; Pack leader and Lord of the wild go (§2.2). Nature's ward is the one exclusive
mechanic:

| Talent (level) | Exclusive because | Read where |
|---|---|---|
| **Nature's ward** (18) | `tree = "class"`, `granted` (`talents/natures_ward.toml:4-5`); its `wading_proof` is no other talent's (`git grep wading_proof assets/data`: only it and the README's line, `talents/README.toml:168`) | `World::wade` reads `talent_mods(..).movement.wading_proof` (`world/health/disease.rs:133-134`), not the class |

Its other half, `status_eases poisoned 100`, is shared: Poison resistance (Vigour, Toughness 14,
`poison_resistance.toml:6-9`), Poison lore, Pure blood, Divine grace (`divine_grace.toml:9`) and
Dwarven resilience (`dwarven_resilience.toml:7`) give the same. The eases are summed
(`talent/vigour.rs:344-356`), so holding one of them leaves Nature's ward worth having.

## 2. The change

### 2.1 Nature's ward, a Wayfarer pick on Survival

| Talent | `tree` | `needs` | Why this gate |
|---|---|---|---|
| Nature's ward | `wayfarer` (beside Swimmer, the other wading talent, `talents/swimmer.toml:4`) | `skills = { survival = 20 }` | Survival is living off the land (`skills/survival.toml:4`). No level gate (decided below) |

It drops `granted`; the druid's table keeps its row. A granted talent skips `needs` (`class::grant`,
`world/classes/class.rs:64-84`), so the druid has it at 18 with no pick and no skill value.

**No level gate (my decision).** Its wading half spares only marsh ague (`diseases.toml:100,106`),
which matters most early, so a gate at 18 would open it where it matters least. A druid who picks
it before 18 gets a pick back at 18 (`held_already`, `class.rs:90-108`, #790), so it costs the druid
nothing. A skill-only gate exists already (`talents/beast_bond.toml:10`).

**Who reaches Survival 20.** Like every regular skill, Survival is trained-only (`skills.toml:4-6`). It is held by:
- the berserker, ranger and druid at `2d6+10` (`classes/01-berserker.toml:6`, `07-ranger.toml:6`,
  `04-druid.toml:6`); the warrior and commoner by chance, 30 % at `2d4` (`11-warrior.toml:8`,
  `13-commoner.toml:7`);
- lizardfolk (`races.toml:475`, `1d4+2`);
- seven background lines (`background/02-birth.toml:27`, `03-childhood.toml:141`,
  `04-youth.toml:155`, `05-trial.toml:82,116`, `07-leaving.toml:64`,
  `assets/campaigns/ascmearc/data/background/08-road.toml:19`).

Those are the non-casters who live in the wild, which is the talent's fiction. A trained holder
reaches 20 within a few levels' rolls; it marks on travel, lookout and foraging
(`skills/survival.toml:6`).

**Not a dead pick.** Wading in marsh and water happens on ordinary floors, and poison anywhere.
Strong swimmer (a sign's gift, `talents/strong_swimmer.toml`) already spares wading, but not
poison. **Not a clone**: no talent has the same `effects` list (#790's check).

**Not taken.** Removing Nature's ward (the owner allows removing a troublesome ability): it is not
troublesome, and removing it empties the druid's 18. Herbalism as the gate: fewer non-casters hold
it (the witch, druid, halfling, a ranger by chance, a Wortcunner).

### 2.2 Pack leader and Lord of the wild go (the owner)

The owner: *"take the pack leader and lord of the wild out"*. **This reverses the owner's own #828
q8** (*"let's start with cap per spell of 1 or something, and then let druid abilities increase
these numbers as druid level up"*) and the lasting calls of #828 Q6, by the owner's choice.

- The two talent files and the druid's rows at 32 and 60 go (`classes/04-druid.toml:46,49`). Those
  levels are left empty: agents add no talents.
- Every call then keeps its own `most` (1), brings its roll, and lapses on its clock, for anyone.
- Nothing else sets `ally_mod`'s summon fields: Beast-bond sets only `to_hit` and `protection`
  (`talents/beast_bond.toml:11`; `git grep ally_mod assets/data`). The four fields are dead, so
  they go from `AllyEffect::AllyMod` and `AllyMods` (`talent/ally.rs:16-31,63-70,88-98`), with
  their reads: `summon_spell.rs:61,88,96,98`, `corpse_spell.rs:160,182,200`, and the menu's count
  `spell_words.rs:41-43`. `summon_bias` stays (its own effect).
- The wiki generator's arms for them go (`xtask/src/wiki/talents/ally.rs:17-20` and their `parts`).

### 2.3 The druid starts in Conjuration and Transmutation (the owner)

The owner: *"give them conjuration and transmutation skills from the start"*. #3018 makes
Conjuration a ninth school and moves the calls into it; its issue leaves the druid's start to this
design.

- `classes/04-druid.toml:6` gains `conjuration = "2d6+10"`, the dice of its other main schools
  (Restoration, Transmutation, Evocation).
- **Transmutation is already `2d6+10` there** (`04-druid.toml:6`): no change.
- Enchantment stays at `2d4+4`. The owner did not ask to drop it; the druid's spells then hold none
  of that school, so the owner may cut it later.

**Depends on #3018**: the `conjuration` skill must exist first.

## 3. What stays the druid's, and why

The druid keeps its enhancers, as the thief keeps Improved sneak attack and Master thief
(`classes/08-thief.toml:40,43`):
- **Its schools**: Conjuration and Transmutation from the start (§2.3), so its calls and changes
  learn and cast better than anyone's.
- **Wild kinship**. Folding it into Beast-bond would hand the druid and the ranger Beast-bond's
  to-hit and Protection too, and touch the ranger, whose draft (#2983) keeps it the same way. The
  owner's #832 ruling (*"pet classes get 100% of xp share, but others get 50%"*,
  `spec/09-creatures.md:56`) is no reason on its own: its "others 50 %" half was already superseded
  when #2832 gave anyone the full share through Beast-bond.
- **The calls are hard to learn**, as the owner asked on #828 (q7: *"I'd say make these very hard
  to learn"*); the druid knows them free at 6, 25 and 40. Unchanged.
- The 12 spell rows, free at their levels.

No owner ruling on Nature's ward was found (`gh search` over issues and PRs; #801 left it
`wading_proof` alone).

## 4. What each player gains

- **A berserker, ranger, warrior, commoner or lizardfolk trained in Survival**, at Survival 20:
  marshes no longer make them ill, and poison leaves twice as fast.
- **The druid**: every remaining row at its level, free, with no gate, and a Conjuration start. It
  loses Pack leader and Lord of the wild: one of each call, on its clock.
- **Anyone who casts a call**: unchanged (no one else had the raises).

## 5. Owner choice

None is open. The owner decided §2.2 and §2.3; each other decision gives its reason.

## 6. Slices, in order

**Druid 1/3: Nature's ward pickable** (§2.1). Red today, each one thing, by `may_take` on a rigged `Candidate`
as `world/allies/handle_animal_tests.rs:94-126` does, in `world/character/land_talent_tests.rs`:
- `natures_ward_is_taken_by_a_warrior_with_survival_20` (red: `Err(Refusal::Granted)`,
  `talent.rs:672`);
- `natures_ward_is_unmet_below_survival_20` (red: `Granted`; asserts `Err(Refusal::Unmet(_))`).

**Tests that stay green**: `land_talent_tests.rs:308` (Nature's ward's wading, by `give`) and
`caster_tests.rs:178-190` (the druid's table).

**Tests and snapshots that may move** (a guess; **the slice's run confirms the list**): runs that
`levelup:auto` with Survival trained, where a new eligible Wayfarer offer changes later picks
(`world/character/talent.rs:396-420`, `talent.rs:740-747`):
- `abilities-menu-sic` (`crates/ascmearc/src/ui/screen_snapshots/abilities.rs:78`, a human ranger
  at `xp:60000000`): its message line shows the picks;
- `sic_tests.rs:254` and `:445`, `companion_tests.rs:482` (rangers), `oath_tests.rs:107` (a dwarf,
  Survival possible from a background line): none asserts the picks, so they should stay green;
- `abilities-menu-druid-calls` and `abilities-menu-no-herbs` (`abilities.rs:277,288`): with no level
  gate, a druid at Survival 20 may now pick it before 18 (refunded at 18).
Regenerate and read the diff. No golden shows a talent or the menu.

**Data**: `talents/natures_ward.toml` (`tree`, `needs`, no `granted`).

**Code**: the comment at `world/health/disease.rs:131-132` ("a druid with Nature's ward" → "one
with Nature's ward").

**Language**: no en or fi line moves; the description names no class
(`assets/lang/fi/data/talent.toml:757-758` keeps its hash). `cargo xtask lang --check --strict fi`.

**Wiki**: generated, Nature's ward's row moves to `talents-exploring.md` (Wayfarer,
`xtask/src/wiki/talents.rs:57`), and the druid's level table links it there
(`talents.rs:398-405`). By hand: one line in `wiki/src/diseases.md:87-89` (Marshes and swamps)
saying Nature's ward spares you. No hand page links `class-druid.md#talent-natures-ward`
(`--check-links`). No `> **Example:**` box names it.

**Docs**: none name Nature's ward as the druid's (`docs/dev/progression.md:139,464` describe the
effect only). **Spec**: none.

Saves are pinned per version: no shim. A saved druid keeps the talent by id.

**Druid 2/3: Pack leader and Lord of the wild out** (§2.2). After 1/3 (both move
`abilities-menu-druid-calls`). Red first, one thing, in `talent/ally.rs`'s tests:
- `ally_mod_refuses_a_summon_field` (`{ kind = "ally_mod", most = 1 }` fails to load under
  `deny_unknown_fields`, `talent/ally.rs:12`; red: it loads).

Tests that go or change: `caster_tests.rs:194,197` (the table's rows), `:618`
(`pack_leader_brings_two_wolves_from_one_call`) and `:637` (`lord_of_the_wild_…`) go; `:623`
(the elements with Pack leader) becomes one elemental from one call; `summon_spell_tests.rs:236`
(`ally_mod_brings_more_for_longer_and_keeps_more`) and its fixture `zz_lord` (`:77-81`) go. The
snapshot `abilities-menu-druid-calls` (`abilities.rs:288`, comment `:284-286`) moves: "2 called"
becomes "1 called". The slice's run confirms the rest.

Data: `talents/pack_leader.toml`, `lord_of_the_wild.toml` deleted; `classes/04-druid.toml:29-31,46,49`;
`talents/README.toml:83`; the comments of `spells/call_of_the_wild.toml:2`,
`call_of_the_forest.toml:2`, `call_the_elements.toml:3-4`. Language: fi
`data/talent.toml:675,829` and `lexicon/talent.toml:192,234` go (`cargo xtask lang --check --strict
fi`). Docs: `docs/dev/allies.md:226-239`; the module docs of `summon_spell.rs:12-22`,
`corpse_spell.rs:18-24`, `summon_spell_tests.rs:2-5`. Wiki: `wiki/src/allies.md:149-156` (one of
each call, on its clock; Wyrtruma's line loses "Before then"); the generated class levels and ally
effect texts. Spec: none names them.

**Druid 3/3: Conjuration from the start** (§2.3). **After #3018.** Content only, so not test-first
(`ops/agents/rules.md` "Test first"). One line in `classes/04-druid.toml:6`. A new skill roll at
creation shifts a druid's draws, so druid runs may move: `abilities-menu-druid-calls`,
`abilities-menu-no-herbs`, `learn_tests.rs:542`, `ui/spells.rs:1296`, `ui/target.rs:827`; the
slice's run confirms. Wiki: generated (the starting skills table). Docs: `docs/dev/spells.md:719`
names the druid's school dice; check it.

Saves: pinned per version, no shim.

**With the siblings**: no shared file. The Berserker (#2973) also gates Rage on Survival 20, so a
berserker may reach both; no sibling edits `natures_ward.toml` or `land_talent_tests.rs`.
