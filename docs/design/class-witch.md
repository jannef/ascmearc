# The Witch enhances shared systems (#2802)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the one the
Berserker (#2973), Warrior (#2974) and Ascetic (#2977) designs use: a class thing that the code
already keys to a talent, not to the class, becomes a pickable talent in data, and the class
table still grants it early. Talents are chained where a pick would otherwise be dead. Written
against `origin/main` at 7f04cf8a0. Nothing here is built.

**Machinery added: 2 match arms** in one function (`Ability::source`, the abilities menu's group),
plus one wiki-generator line (§5). The rest is seven talent files' `tree`, `granted` and `needs`,
with docs, wiki and tests. **Removed:** nothing.

## 1. What is exclusive today

The table is `classes/10-witch.toml:30-54`: 23 rows.

| Rows | Why they are already shared |
|---|---|
| 14 spells (Evil eye, Grave breath, Hex of weakness, Flay, Cause wounds, Grave feast, Soulglass, Charnel burst, Leech, Rouse the dead, Curse of sloth, Fear, Blight, Beguile) | each is a `kind = "spell"` talent whose spell has a scroll, so also a grimoire (`objects/scroll_of_<id>.toml`; `grimoires.toml:1-12`), learned on its school skill like any other spell |
| Second sight | `notice_hidden` and `searching` (`talents/second_sight.toml:7-10`), also given by Alert and Keen searcher (`talents/alert.toml`, `keen_searcher.toml`) |
| Hag's bargain | `reprieve` (`talents/hags_bargain.toml:7`), also given by Oath of doom (`talents/oath_doom.toml`) |

The other seven rows give something no other talent does:

| Talent (table level) | The kind only it has | Where it is read |
|---|---|---|
| Familiar (1) | `familiar` | `World::bring_familiar` at the run's start (`world/allies/familiar.rs:110-120`, called from `world/mod.rs:1103`); Call familiar's `has_active` (`talent.rs:423`) |
| Familiar's senses (25) | `familiar_senses` | `perception/seeing.rs:35-42` |
| Cackle (6) | `cackle` | `world/classes/witch.rs:29`; `talent.rs:404`; `noise.rs:509` |
| Malison (18) | `hex_tithe`; `status_damage` (shared only with Poison lore) | `world/magic/malison.rs:30`; `world/magic/caster.rs:74` |
| Poison lore (12) | `status_damage` (shared only with Malison) | `caster.rs:74` |
| Herb lore (1) | `meal_heals` (shared only with Cauldron) | `world/health/eat.rs:435-438` |
| Cauldron (50) | `meal_heals` (shared only with Herb lore) | `eat.rs:435-438` |

**None of this code checks the class.** Each place reads `talent_mods`.
`git grep '"witch"' crates/*/src` finds no rule, only tests and the kit's scroll count
(`kit.rs:847`). Three details matter below:

- **The touch needs no spell of the master's.** It lays Evil eye's status at
  `Actor::spell_degrees` (`familiar.rs:295-314`). That is read from the master's stats and spell
  mods (`world/magic/spell_rung.rs:163-180`), not from knowing the spell.
- **A familiar comes in two ways.** One is at the run's start, from the talent
  (`familiar.rs:110-120`). The other is by Call familiar, an hour's sitting, which for one who
  never had a familiar draws on the gameplay stream (`familiar.rs:236-258`, `calling_draw`, by the
  character's level, `player_level`, not the class's). Picking a talent runs `class::hand_out`
  (`world/character/talent.rs:375`), which brings no familiar. So a familiar picked mid-run is
  called (§4 Q2).
- **Two kept beasts already work.** A ranger's companion and a familiar may both be kept beasts
  (`docs/dev/companion.md` "Kept beasts", `PerceptionView::kept_beside`).

## 2. The change

Each talent drops `granted` and gets a tree and `needs` as below. The witch's table is unchanged.
A granted talent skips `needs` (`class::grant`, `world/classes/class.rs:64`). Each level gate
equals or exceeds the table's level, so the witch is always granted a talent before she could
pick it, and `held_already` (`class.rs:90`) never fires.

| Talent | Tree | `needs` | Why this gate |
|---|---|---|---|
| Familiar | wayfarer | `skills = { enchantment = 25 }, level = 6` | the familiar's touch is Evil eye, an enchantment (`spells/evil_eye.toml:7`). Wayfarer holds the other beast talents (Beast bond, Hunter's bond, Sic 'em) |
| Familiar's senses | wayfarer | `talents = ["familiar"], level = 25` | it does nothing without a familiar. It sits beside Hunter's bond, the companion's same viewpoint |
| Cackle | spellcraft | `skills = { enchantment = 25 }, level = 6` | it lengthens your hexes. Seven of the 17 hex spells are enchantments, the most of any school (`grep 'kind = "hex"' spells/`), among them Evil eye |
| Malison | spellcraft | `skills = { enchantment = 40 }, level = 18` | the same, one step on. Not chained to Cackle: neither needs the other to work |
| Poison lore | vigour | `skills = { alchemy = 30 }, level = 12` | half of it eases your own poisoning, which is vigour's kind (Poison resistance is there). Alchemy is the witch's poison craft (`2d6+10`) |
| Herb lore | grit | `skills = { herbalism = 20 }` | hunger's tree, beside Gourmand. No creation character reaches Herbalism 20: the highest start is 12 (witch or druid `2d4+4`) + 6 (the halfling's `1d4+2`, `races.toml:272`) |
| Cauldron | grit | `talents = ["herb_lore"], level = 50` | the second step of the same line. 51, 54, 57 and 60 are still pick levels (`experience.toml:47,74`) |

**The thresholds.** They sit where the other skill-gated picks do: Handle animal 20 to 30, and
Search 15 (`beast_bond`, `hunters_bond`, `sic`, `keen_searcher`). Only the witch starts with
Enchantment above 12 (`2d6+10`). The bard, druid and wizard start at `2d4+4`, and no race adds to
it. A school skill gains marks only from its own school's casts and studies
(`docs/dev/skills.md` "School skills"). So 25 and 40 ask a caster to cast enchantments. I did not
simulate how fast a wizard's Enchantment gets there.

**The menu group (the 2 arms).** Call familiar and Cackle are `Ability::Class` actives, so the
menu files them under **Class** for anyone (`ability.rs:945`). That is the case Sic 'em met in
#2793 (`ability.rs:943-944`) and Rage meets in #2973 (finding 1 of its review):

- `Ability::Class(ClassActive::Sic | ClassActive::CallFamiliar) => Source::Ally`: the group for
  allies, where Sic 'em already is.
- `Ability::Class(ClassActive::Cackle) => Source::Talent`. If #2973's `Rage => Source::Talent`
  lands first, this widens that arm instead.

## 3. What each player gains

- **A caster who casts enchantments:** from level 6 at Enchantment 25, a familiar (called, in an
  hour's sitting) whose blows hex, then its senses at 25. Also Cackle at 6 and, at Enchantment 40,
  Malison at 18. Malison's bite works on any caster's hexes, of any school
  (`malison.toml:9-21`).
- **Anyone with Alchemy 30:** Poison lore from level 12. It pays with any poison source, such as
  Blight or a poisoning weapon.
- **Anyone with Herbalism 20:** Herb lore, then Cauldron at 50. The angelica root heals, and so
  does a fresh corpse.
- **The witch's edge:** the familiar at her heel from the first turn with no pick, no hour and no
  Enchantment 25. She gets the seven at levels 1 to 50 with no pick and none of the values. She
  also keeps 16 rows no one else is granted: 14 spells free of the learn check, Second sight
  (Alert's notice and Keen searcher's searching in one row) and Hag's bargain. These are the
  thief's kind of enhancer (Improved sneak attack and Master thief, `classes/08-thief.toml:40,43`).

## 4. Owner choices

**Q1. How others reach the familiar.**
- **A. A Wayfarer pick at Enchantment 25 and level 6 (recommended).** Data, plus the menu arm.
- B. The issue's idea: a ritual spell learned from a grimoire with a high difficulty. This needs
  machinery: a spell kind or effect that calls a familiar, routed through the cast path. The cast
  path would replace Call familiar's free hour (no mana, no marks, `familiar.rs:19-26`) or run
  beside it. Call familiar's ability, its tests (`familiar_call_tests.rs`) and its wiki row would
  move too. It is a bigger change than the issue needs.

**Q2. When a picked familiar comes.**
- **A. By Call familiar, an hour's sitting, as a lost one does today (recommended).** Data only.
  The witch keeps the one at her heel from turn one, which is her edge.
- B. At once, on the pick. Machinery: one call to `bring_familiar` after a pick in
  `World::take_talent` (`world/character/talent.rs:303`, beside its `hand_out` at `:375`), plus its test. It draws on
  `familiar/<spec>`, the start's stream (`familiar.rs:58-66`), at most once per run.

## 5. Build slice (one PR, under A and A)

**Data:** `talents/{familiar,familiars_senses,cackle,malison,poison_lore,herb_lore,cauldron}.toml`
(`tree`, drop `granted`, `needs`, and the comments in `familiar.toml:1-4` and
`familiars_senses.toml:1-3`). The comments in `familiars.toml:1-5,16,20,31` ("the witch's",
"of her class": the code reads the character's level).

**Code (2 arms):** `ability.rs:943-945`, §2.

**Wiki generator (1 line):** `class_holders` (`xtask/src/wiki/abilities.rs:346-348`) lists only
the races and class tables that grant an active ("witches from level 6"). It should add "anyone
who takes it" when the talent's tree is not `class`. That makes Cackle's and Call familiar's rows
true. It also fixes Sic 'em's row (`classes/07-ranger.toml:43`), and Rage's after #2973.

**Red tests first.** These go in core, with `crate::test_support`. Reach the level and the skill
value with `xp:` and direct setup, never with a fought run. Each test checks one behaviour and
restates no number from data.

- One pick test per talent's gate: it is offered at its `needs`, and not when one of them is just
  short. Use a pick helper like `resource_talent_tests.rs:182-199`. Each is red today, because the
  pick is refused for a non-witch:
  - `familiar_is_picked_at_enchantment_25_from_level_6`
  - `familiars_senses_needs_familiar`
  - `cackle_is_picked_at_enchantment_25_from_level_6`
  - `malison_is_picked_at_enchantment_40_from_level_18`
  - `poison_lore_is_picked_at_alchemy_30_from_level_12`
  - `herb_lore_is_picked_at_herbalism_20`
  - `cauldron_needs_herb_lore`
- `a_wizard_who_picked_familiar_may_call_one`: `reason(w)` is `None`
  (`familiar_call_tests.rs:135`). It is red today, because the wizard cannot hold the talent.
- In `ability.rs`'s tests: `call_familiar_is_in_the_allies_group` and
  `cackle_is_in_the_talents_group`. Both are red today (`Source::Class`).
- Unchanged, and still right for the right reason, because a warrior holds no Familiar:
  `familiar_tests.rs:220` (a warrior begins without one) and `familiar_call_tests.rs:179` (refused
  without the ability). The calling, the touch, Cackle and Malison need no new test: they read the
  talents, and `familiar_call_tests.rs`, `familiar_tests.rs`, `witch_tests.rs` and
  `malison_tests.rs` cover them.

**Snapshots and tables.** Read each diff.

- `abilities-menu-witch.snap` and `abilities-menu-silenced.snap` (cases
  `ui/screen_snapshots/abilities.rs:363-369,403-409`, a witch): the **Class** heading goes. Cackle
  moves under **Talents** after Spells, and Call familiar under **Allies** at the end, so the
  pages may reflow. This is the visible change.
- A witch's Talents page shows the seven under Wayfarer, Spellcraft, Vigour and Grit, no longer
  under "Class abilities". No snapshot shows a witch's Talents page.
- `chargen-talents-screen.snap` is not expected to move: every new pick but Herb lore has a level
  gate of 6 or more, and no new character reaches Herbalism 20 (§2). `talents-screen.snap`
  stops at Crafts, above the four trees.
- Generated wiki tables: `talents-exploring.md` (Familiar, Familiar's senses), `talents-mind.md`
  (Cackle, Malison), `talents-body.md` (Poison lore, Herb lore, Cauldron), by
  `xtask/src/wiki/talents.rs:53-59`. In the witch's level table, the seven rows link out instead of
  anchoring (`talents.rs:390-406`). The abilities table's "who" column changes as above.

**Language:** no description changes. All seven already read for anyone ("your familiar", "you
cackle"). No en or fi line moves. Check with `cargo xtask lang --check --strict fi`.

**Spec, docs and comments**, built from `git grep -n -i -E "witch's|her familiar|familiar|cackle|malison|poison lore|herb lore|cauldron"`:

- `spec/09-creatures.md:63,66`: "the witch's familiar ... from the first turn" becomes the witch's
  from the first turn and anyone's who takes Familiar.
- `docs/dev/familiar.md`: the witch's throughout; who may take it, and called, not brought.
- `docs/dev/README.md:95`.
- `docs/dev/allies.md:9`.
- `docs/dev/companion.md:9,256`.
- `docs/dev/cli.md:791,1184,1188`.
- `docs/dev/hearing.md:26`.
- `docs/dev/status-effects.md:241`.
- `docs/dev/progression.md:127,206-211`: the kinds' rows say who holds them.
- `world/allies/familiar.rs:1-30` and `world/classes/witch.rs:1-2` (module docs; the file stays
  where it is).
- `talent/beast.rs:17-27`.

**Wiki** (`cargo xtask wiki`, then `--check-links`):

- `class-witch.md:5-47`: the seven links to `#talent-…` move to the tree pages, and say what
  others may take.
- `familiars.md:1-4` and on: whose a familiar is, and the calling for one who picked it.
- `buffs.md:63-67`: "her" cackle, familiar and malison.
- `mana.md:138`.
- `abilities.md:73`: Cackle leaves "Class abilities".
- `allies.md:10`.
- `companions.md:28,144`.
- `hearing.md:42`.
- `how-do-i.md:46`.
- `magic-items.md:557-559`.

The four links that point into `class-witch.md#talent-…` from `buffs.md`, `familiars.md` and
`mana.md` must be repointed; `--check-links` catches any that are missed. No
`> **Example:**` box on these pages names the seven.

**Overlap with #2973:** the `ability.rs` arm (§2), `abilities.md:73`, and the "who" column line
(this slice fixes Rage's row once both land). The second to merge rebases.

Saves are pinned per version, so there is no shim. A saved witch keeps her talents by id.
