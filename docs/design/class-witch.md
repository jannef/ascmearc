# The Witch enhances shared systems (#2802)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the one the
Berserker (#2973), Warrior (#2974), Ascetic (#2977) and Wizard (#2980) designs use: a class thing
that the code already keys to a talent, not to the class, becomes a pickable talent in data, and
the class table still grants it early. Talents are chained where a pick would otherwise be dead.
Written against `origin/main` at 7f04cf8a0. Nothing here is built.

**Machinery added, under the recommendations:**
- **2 match arms** in one function (`Ability::source`, the abilities menu's group), shared with
  the sibling designs (§5 "Overlap").
- **1 call:** `bring_familiar` after a pick, so a picked familiar comes at once (Q2).
- **1 wiki-generator line** (§5).

The rest is seven talent files' `tree`, `granted` and `needs`, with docs, wiki and tests.
**Removed:** nothing.

## 1. What is exclusive today

The table is `classes/10-witch.toml:30-54`: 23 rows.

| Rows | Why they are already shared |
|---|---|
| 14 spells (Evil eye, Grave breath, Hex of weakness, Flay, Cause wounds, Grave feast, Soulglass, Charnel burst, Leech, Rouse the dead, Curse of sloth, Fear, Blight, Beguile) | each is a `kind = "spell"` talent whose spell has a scroll, so also a grimoire (`objects/scroll_of_<id>.toml`; `grimoires.toml:1-12`), learned on its school skill like any other spell |
| Second sight | `notice_hidden` and `searching` (`talents/second_sight.toml:7-10`), also given by Alert and Keen searcher (`talents/alert.toml`, `keen_searcher.toml`) |
| Hag's bargain | `reprieve` (`talents/hags_bargain.toml:7`), also given by Oath of doom (`talents/oath_doom.toml:11`) |

Each of the other seven rows carries at least one kind that no talent outside them has. Their
other kinds are shared:
- Herb lore's `rot_harm_percent` is Evergreen's too, and its `corpse_harmless` is Nourished's.
- Cauldron's `corpse_stats_percent` is Gourmand's too.
- Poison lore's `status_eases` is held by eight other talents.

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
  (`world/character/talent.rs:375`), which brings no familiar (Q2).
- **Two kept beasts already work.** A ranger's companion and a familiar may both be kept beasts
  (`docs/dev/companion.md` "Kept beasts", `PerceptionView::kept_beside`).

## 2. The change

Each talent drops `granted` and gets a tree and `needs` as below. The witch's table is unchanged.
A granted talent skips `needs` (`class::grant`, `world/classes/class.rs:64`). Each level gate
equals or exceeds the table's level, so the witch is always granted a talent before she could
pick it, and `held_already` (`class.rs:90`) never fires.

| Talent | Tree | `needs` | Why this gate |
|---|---|---|---|
| Familiar | wayfarer | `either = { skills = { enchantment = 25, handle_animal = 20 } }, level = 6` | the touch is Evil eye, an enchantment (`spells/evil_eye.toml:7`). The beast talents beside it in Wayfarer gate on Handle animal (Beast bond 20, Hunter's bond 25, Sic 'em 30) |
| Familiar's senses | wayfarer | `talents = ["familiar"], level = 25` | it does nothing without a familiar. It sits beside Hunter's bond, the companion's same viewpoint |
| Cackle | spellcraft | `level = 6` | the Spellcraft convention: all four of its talents gate on level only. It does nothing without a hex, so it gates itself |
| Malison | spellcraft | `level = 18` | the same. Its rows cover hexes of five schools (`talents/malison.toml:9-20`). Not chained to Cackle: neither needs the other to work |
| Poison lore | vigour | `skills = { alchemy = 30 }, level = 12` | half of it eases your own poisoning, which is vigour's kind (Poison resistance is there). Alchemy is the witch's poison craft (`2d6+10`) |
| Herb lore | grit | `skills = { herbalism = 20 }` | hunger's tree, beside Gourmand |
| Cauldron | grit | `talents = ["herb_lore"], level = 50` | the second step of the same line. 51, 54, 57 and 60 are still pick levels (`experience.toml:47,74`) |

**Why `either` for Familiar.** School skills are trained only, and an untrained skill cannot be
raised (`world/character/skill_roll.rs:217-222`). Only the bard, druid, wizard and witch have
Enchantment. An Enchantment-only gate would shut every other class out of the familiar (Q1 B).
Handle animal is held by the berserker, druid, paladin, ranger, aristocrat, commoner and merchant
(in `skills` or `optional_skills`). `either` is already in use (`chest_wise`, `treasure_hunter`).

**Reach.**
- **Enchantment 25 at level 6:** tight but reachable for a wizard. A wizard starts at 6 to 12, and
  a roll with no marks gives 1d2 (`skills.toml` `[ladder]`); casting enchantments adds marks.
- **Alchemy 30:** realistically the witch, a craftsperson who took Brewster, and the odd druid or
  wizard who brews.
- **Herbalism 20:** the witch, a druid, a ranger who has it, a halfling, or a Wortcunner. A
  craftsperson's Wortcunner trade rolls `3d6` plus Time served's 6 (`talents/wortcunner.toml`,
  `talents/time_served.toml:9`), 9 to 24, so 20 or more about 26 % of the time. Such a character
  is offered Herb lore at creation. That is harmless.

**The menu group (the 2 arms).** Call familiar and Cackle are `Ability::Class` actives, so the
menu files them under **Class** for anyone (`ability.rs:945`). That is the case Sic 'em met in
#2793 (`ability.rs:943-944`):

- `Ability::Class(ClassActive::Sic | ClassActive::CallFamiliar) => Source::Ally`: the group for
  allies, where Sic 'em already is.
- `Ability::Class(ClassActive::Cackle) => Source::Talent`: the one Talent arm the siblings share
  (§5 "Overlap").

**The call (Q2 A).** `World::take_talent` (`world/character/talent.rs:303`) calls
`bring_familiar` after `hand_out` (`:375`). `bring_familiar` already does nothing without the
talent or with a familiar alive (`familiar.rs:110-120`). It draws on `familiar/<spec>`, the
start's stream (`familiar.rs:58-66`), which a witch's start uses and a picker's start never did.
So the draw happens at most once per run.

## 3. What each player gains

- **Anyone who hexes:** Cackle from level 6 and Malison from 18. Malison's bite works on hexes of
  any school, such as a priest's Silence or a ranger's Web.
- **A caster of enchantments (25) or a beast handler (Handle animal 20), from level 6:** a
  familiar at once, whose blows hex, then its senses at 25.
- **Anyone with Alchemy 30:** Poison lore from level 12. It pays with any poison source, such as
  Blight or a poisoning weapon.
- **Anyone with Herbalism 20:** Herb lore, then Cauldron at 50. The angelica root heals, and so
  does a fresh corpse.
- **The witch's edge:** the familiar at her heel from the first turn, with no pick and no gate.
  She gets the seven at levels 1 to 50 with no pick and none of the values. She also keeps 16 rows
  no one else is granted: 14 spells free of the learn check, Second sight (Alert's notice and Keen
  searcher's searching in one row) and Hag's bargain. These are the thief's kind of enhancer
  (Improved sneak attack and Master thief, `classes/08-thief.toml:40,43`).

## 4. Owner choices

**Q1. Who may take the familiar.**
- **A. A Wayfarer pick at Enchantment 25 or Handle animal 20, from level 6 (recommended).** Data,
  plus the menu arm. Casters and beast handlers both reach it.
- B. The same pick, gated on Enchantment 25 alone. The familiar stays a caster's thing, but no
  class without Enchantment (all but the bard, druid, wizard and witch) can ever take it.
- C. The issue's idea: a ritual spell learned from a grimoire with a high difficulty. This needs
  machinery. No spell effect brings a familiar today, so it needs a new spell effect and a cast
  path beside or instead of `start_calling`. That path replaces Call familiar's free hour (no
  mana, no marks, `familiar.rs:19-26`) or runs beside it. Call familiar's ability, its tests
  (`familiar_call_tests.rs`) and its wiki row move too.

**Q2. When a picked familiar comes.**
- **A. At once, on the pick (recommended).** One call to `bring_familiar` (§2) and one test.
  Familiar's description ("A small beast of the old craft keeps to your heel ... Lost, it is
  called again in an hour's sitting", `talents/familiar.toml:10`) stays true for anyone, so no en
  or fi line moves.
- B. By Call familiar's hour, as a lost one comes today. There is no code change, but nothing
  comes or is said at the pick, so the description is false for a picker. Its en and fi lines must
  be reworded, for example "... comes to you in an hour's sitting, and again whenever it is lost".
  The cost is about the same as A's.

## 5. Build slice (one PR, under A and A)

**Data:** `talents/{familiar,familiars_senses,cackle,malison,poison_lore,herb_lore,cauldron}.toml`
(`tree`, drop `granted`, `needs`, and the comments in `familiar.toml:1-4` and
`familiars_senses.toml:1-3`).

**Code:** the 2 arms (`ability.rs:943-945`) and the `bring_familiar` call (`talent.rs`), §2.

**Wiki generator (1 line):** `class_holders` (`xtask/src/wiki/abilities.rs:346-348`) lists only
the races and class tables that grant an active ("witches from level 6"). It should add "anyone
who takes it" when the talent's tree is not `class`. That makes Cackle's and Call familiar's rows
true. It also fixes the rows for Sic 'em (`classes/07-ranger.toml:43`) and for the siblings'
actives.

**Red tests first.** These go in core, with `crate::test_support`. Reach the level and the skill
value with `xp:` and direct setup, never with a fought run. Each test checks one behaviour and
restates no number from data.

- One pick test per talent's gate: it is offered at its `needs`, and not when one of them is just
  short. Each is red today, because the pick is refused for a non-witch:
  - `familiar_is_picked_at_enchantment_25_from_level_6`
  - `familiar_is_picked_at_handle_animal_20_from_level_6`
  - `familiars_senses_needs_familiar`
  - `cackle_is_picked_from_level_6`
  - `malison_is_picked_from_level_18`
  - `poison_lore_is_picked_at_alchemy_30_from_level_12`
  - `herb_lore_is_picked_at_herbalism_20`
  - `cauldron_needs_herb_lore`
- `picking_familiar_brings_one_at_once`: a ranger who takes Familiar has a familiar beside them
  with no calling. It stays red with the data change alone, so it tests the call.
- In `ability.rs`'s tests: `call_familiar_is_in_the_allies_group` and
  `cackle_is_in_the_talents_group`. Both are red today (`Source::Class`).
- No calling test: the calling for a first-timer is already covered
  (`familiar_call_tests.rs:128-133,217`).
- Unchanged, and still right for the right reason, because a warrior holds no Familiar:
  `familiar_tests.rs:220` (a warrior begins without one) and `familiar_call_tests.rs:179` (refused
  without the ability). The touch, Cackle and Malison need no new test: they read the talents,
  and `familiar_tests.rs`, `witch_tests.rs` and `malison_tests.rs` cover them.
- **The shared pick helper.** The pick helper is a closure inside
  `the_resource_talents_need_their_class_and_level` (`resource_talent_tests.rs:181-199`). #2973
  (lines 206-208) and #2977 (212-213) edit that function too. The first slice to land lifts the
  closure into a module function. The others call it.

**Snapshots and tables.** Read each diff.

- `abilities-menu-witch.snap` and `abilities-menu-silenced.snap` (cases
  `ui/screen_snapshots/abilities.rs:363-369,403-409`, a witch): the **Class** heading goes. Cackle
  moves under **Talents** after Spells, and Call familiar under **Allies** at the end, so the
  pages may reflow. This is the visible change.
- `abilities-menu-druid-calls.snap` and `abilities-menu-no-herbs.snap` (`abilities.rs:278-290`,
  `xp:666667`, then `levelup:auto`) may move:
  - `advance_auto` spends every roll on the first trained skill (`skill_roll.rs:334-345`). For a
    druid, with no Abjuration, that is Alchemy, which ends far past 30.
  - `level_up_auto` takes the first offer in tree order (`talent.rs:396-420`). Poison lore is in
    Vigour, the first pickable tree after Stars, Heritage and Crafts, so it is likely taken from
    level 12, and a later pick moves.
  - Not run.
- A witch's Talents page shows the seven under Wayfarer, Spellcraft, Vigour and Grit, no longer
  under "Class abilities". No snapshot shows a witch's Talents page.
- Two snapshots are not expected to move:
  - `chargen-talents-screen.snap`: its character is not a craftsperson, and every other new pick
    has a level gate or a value no new character of that kind reaches.
  - `talents-screen.snap`: it stops at Crafts, above the four trees.
- Generated wiki tables: `talents-exploring.md` (Familiar, Familiar's senses), `talents-mind.md`
  (Cackle, Malison), `talents-body.md` (Poison lore, Herb lore, Cauldron), by
  `xtask/src/wiki/talents.rs:53-59`. In the witch's level table, the seven rows link out instead of
  anchoring (`talents.rs:390-406`). The abilities table's "who" column changes as above.

**Language:** under Q2 A no description changes, because all seven read true for anyone ("your
familiar", "you cackle", §4 Q2). No en or fi line moves; check with
`cargo xtask lang --check --strict fi`. Under Q2 B, `familiar.toml:10`'s en and fi lines move.

**Spec, docs and comments**, built from `git grep -n -i -E "witch's|of her class|her familiar"`
over `crates`, `assets/data`, `docs/dev` and `spec`:

- **Spec:** `spec/09-creatures.md:63,66`. "The witch's familiar ... from the first turn" becomes
  the witch's from the first turn, and anyone's who takes Familiar.
- **Dev docs:**
  - `docs/dev/familiar.md`: the witch's throughout; who may take it, and brought on the pick.
  - `docs/dev/README.md:95`.
  - `docs/dev/allies.md:9`.
  - `docs/dev/companion.md:9,256`.
  - `docs/dev/cli.md:791,1184,1188`.
  - `docs/dev/hearing.md:26`.
  - `docs/dev/status-effects.md:241`.
  - `docs/dev/progression.md:127,206-211`: the kinds' rows say who holds them.
- **Code comments:**
  - `world/allies/familiar.rs:1-30`.
  - `world/allies/ally.rs:43,106`.
  - `world/classes/witch.rs:1-2` (the file stays where it is).
  - `talent/beast.rs:17-27`.
  - `content/familiar.rs:1,28,30` ("of her class": the code reads the character's level).
  - `content/class.rs:538-541`.
  - `content/action.rs:92`.
  - `content/access_rules.rs:243` and `content/mod.rs:862`.
  - `content/access_magic.rs:87`.
  - `character.rs:229`.
  - `noise.rs:290`.
- **Data comments:**
  - `familiars.toml:1-5,16,20,31`.
  - `actions.toml:73`.
  - `talents/README.toml:657` ("a familiar from the first turn"; now also on the pick).

**Wiki** (`cargo xtask wiki`, then `--check-links`):

- `class-witch.md:5-47`: the seven links to `#talent-…` move to the tree pages, and the page says
  what others may take.
- `familiars.md:1-4` and on: whose a familiar is, and that one comes on the pick.
- `buffs.md:63-67`: "her" cackle, familiar and malison.
- `mana.md:138`.
- `abilities.md:73`: Cackle leaves "Class abilities".
- `allies.md:10`.
- `companions.md:28,144`.
- `hearing.md:42`.
- `how-do-i.md:46`.
- `magic-items.md:557-559`.

Five links point into `class-witch.md#talent-…` from other pages and must be repointed:
`buffs.md:67`, `familiars.md:4,29,69` and `mana.md:138`. `races.md:208` links Hag's bargain,
which stays. `--check-links` catches any that are missed. No `> **Example:**` box on these pages
names the seven.

**Overlap.** Three sibling designs also make a class active pickable and hit the same
`Ability::Class(_) => Source::Class` arm (`ability.rs:945`):
- #2973: Rage.
- #2974: Charge. It proposes no arm.
- #2980: Knock and Scribe.

The final state is **one shared arm**,
`Ability::Class(ClassActive::Rage | Charge | Cackle | Knock | Scribe) => Source::Talent`, beside
Sic 'em's Ally arm, which this slice widens with Call familiar. Whichever slice lands first adds
the Talent arm and the `class_holders` line, and the others widen them. The integrator may
instead fold all the arms into the first slice. The four slices also edit `abilities.md:73`, and
the pick helper (Tests, above) is shared with #2973 and #2977. The second slice to merge rebases.

Saves are pinned per version, so there is no shim. A saved witch keeps her talents by id.
