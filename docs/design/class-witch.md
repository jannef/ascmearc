# The Witch enhances shared systems (#2802)

Part of #2791. This is the final design after two rounds (round 1 in this file's history, round 2
in PR #2979's comments). Written against `origin/main` at 33418b3af. Nothing is built. Paths are
`assets/data/` for data and `crates/ascmearc-core/src/` for code.

## Summary

- **The common system is the familiar.** Every line of its code already ignores the class. It
  comes to whoever holds the `familiar` effect (`world/allies/familiar.rs:118`). Call familiar's
  draw reads the character's level (`familiar.rs:247`). The touch lays Evil eye at the master's
  `spell_degrees` (`familiar.rs:300`), so the master needs no spell of their own. The model is
  D&D 3.5's *Obtain Familiar* feat: a familiar is a caster's pick, not a class feature.
  So Familiar becomes a **Spellcraft** pick, and Familiar's senses the pick after it.
- **No clean-slate design issue is needed.** The familiar was designed in the owner's own rounds
  (`docs/design/witch-familiar.md` §16, PR #924) and built class-blind. Only the gate is new.
- **Hexes are already shared:** 17 spells are `kind = "hex"`, in five schools
  (`git grep -l 'kind = "hex"' assets/data/spells`). The witch's two hex enhancers, Cackle and
  Malison, become Spellcraft picks that anyone who hexes can take.
- **Removed:** Second sight and Cauldron. Each one copies talents that exist already. **Parked:**
  Hag's bargain.
- **The thinner witch:** 14 spell rows (each already has a scroll), and four granted rows: Herb
  lore and Familiar at 1, Cackle at 6, Familiar's senses at 25. Her edge is the beast from the
  first turn, with no pick and no gate.
- **Machinery:** 2 match arms (the abilities menu's group), 1 call (Q2), and 1 wiki-generator line.

## 1. The table (`classes/10-witch.toml:30-54`) before and after

| Lvl | Talent | After | Why |
|---|---|---|---|
| 1 | Familiar | kept; also a pick: tree `spellcraft`, `needs = { skills = { spellcraft = 20 }, level = 6 }` | §2 |
| 1 | Herb lore | kept; also a pick: tree `grit`, `needs = { skills = { herbalism = 20 } }` | it uses only hunger's kinds (`talents/herb_lore.toml`). Gourmand is in Grit already |
| 1–44 | 14 spells | kept | every one has `objects/scroll_of_<id>.toml`: they are shared already, and the witch knows them for free |
| 6 | Cackle | kept; also a pick: tree `spellcraft`, `needs = { level = 6 }` | §2 |
| 12 | Poison lore | **row gone**; a pick: tree `vigour`, `needs = { skills = { alchemy = 20 }, level = 12 }` | it helps any poisoner. Vigour already holds Poison resistance. The witch starts at Alchemy `2d6+10` (`:9`), so she gets there early |
| 18 | Malison | **row gone**; a pick: tree `spellcraft`, `needs = { level = 18 }` | it bites hexes of every school (`talents/malison.toml`). It works without Cackle, so it isn't chained to it |
| 25 | Second sight | **removed** | Alert gives the same `notice_hidden 2` (`talents/alert.toml`). Keen searcher gives `searching 4` (`talents/keen_searcher.toml`) |
| 25 | Familiar's senses | kept; also a pick: `needs = { talents = ["familiar"], level = 25 }` | it does nothing without a familiar. The owner's Q3: *"shared sight + nose at some level"* (witch-familiar.md §16) |
| 50 | Cauldron | **removed** | `corpse_harmless` is Herb lore's, and `corpse_stats_percent 100` is Gourmand's (`talents/gourmand.toml`). Only a fresh corpse's 1d4 heal goes |
| 60 | Hag's bargain | **parked**: row dropped, the talent stays `granted` and so can't be picked (the warrior's method) | a pact is for a god or a profane gift to give. `reprieve` stays, because Oath of doom uses it |

A granted talent skips `needs` (`world/classes/class.rs:60-80`). The witch's rows sit at or
below each gate, so she never has to pick them.

## 2. The two gates the evaluator weighed (who can reach each)

School skills and every other regular skill are trained-only. An untrained skill can't be raised
(`world/character/skill_roll.rs:217-223`).

| Gate | Classes that hold the skill (`classes/*.toml`) | Verdict |
|---|---|---|
| Familiar: Enchantment 25 or Handle animal 20 (round 1) | Ench.: bard, druid, wizard, witch. Handle animal: druid, paladin, ranger, commoner; optional for the berserker, witch, aristocrat, merchant | gives a hex-laying beast to non-casters (a commoner) and leaves out the priest. A beast of the old craft is a caster's thing |
| **Familiar: Spellcraft 20, level 6 (round 2's skill, round 1's level)** | bard, priest, druid, paladin, ranger, wizard, witch; optional for the aristocrat (35 %) and the ascetic (20 %) | **kept.** It covers every caster, rangers included (so a familiar sits beside a companion, owner's Q8 *"can have both"*). Level 6 keeps the first-turn beast the witch's alone |
| Cackle: Enchantment 15 (round 2) | bard, druid, wizard, witch | **rejected.** Cackle lengthens *every* hex. 10 of the 17 hexes are not enchantments: Silence (abjuration) is for the priest and paladin, and Web, Slick and Bramble (transmutation) are for the ranger. None of these classes can ever train Enchantment |
| **Cackle: level 6 (round 1)** | anyone | **kept.** It is the Spellcraft tree's convention: Brimming, Channeler, Conductor and Sure hand gate on level only. Without a hex it does nothing, so it gates itself |

## 3. Machinery

| Part | What |
|---|---|
| Menu group, 2 arms (`ability.rs:943-945`) | `Ability::Class(ClassActive::Sic \| CallFamiliar) => Source::Ally`. `Ability::Class(ClassActive::Cackle) => Source::Talent`: the arm the sibling slices (Rage, Charge, Knock, Scribe) share, so the first to land adds it and the rest widen it. Round 2 missed this: without it a priest's Cackle is filed under "Class" |
| 1 call (Q2) | `World::take_talent` (`world/character/talent.rs:303`) calls `bring_familiar` after `hand_out` (`:375`). That function already returns early with no talent or with a living familiar (`familiar.rs:110-123`) |
| Wiki, 1 line | `class_holders` (`xtask/src/wiki/abilities.rs:346`) adds "anyone who takes it" for an active whose talent is not in the `class` tree |

## 4. Build slices (test first)

| # | Content | The red test it starts from |
|---|---|---|
| W1 | Familiar and Familiar's senses become picks, plus the call and the Ally arm | `a_priest_who_picks_familiar_has_one_at_once`; `familiar_is_not_offered_below_spellcraft_20`; `call_familiar_is_in_the_allies_group` |
| W2 | Cackle, Malison, Poison lore and Herb lore become picks, plus the Talent arm; the table is trimmed | `a_ranger_who_picks_cackle_lengthens_his_web`; `cackle_is_in_the_talents_group`; one offer-at-gate test per talent |
| W3 | Second sight and Cauldron removed; Hag's bargain parked | `the_witch_table_names_no_removed_talent` |

Each test reaches its level and skill by `xp:` and direct setup. None restates a number from data.

**Homes per slice:**
- Descriptions, en and fi: Familiar's text stays true under Q2 A. The removed talents' lang rows go.
- Docs: `docs/dev/familiar.md` ("the witch's" becomes "a familiar's"), `docs/dev/progression.md`,
  the module docs of `familiar.rs`, and the comments in `familiars.toml`.
- Spec: `spec/09-creatures.md` (the familiar).
- Wiki: `class-witch.md`, `familiars.md`, `buffs.md` and `mana.md`. The five links into
  `class-witch.md#talent-…` are repointed (`--check-links` catches any missed). Run
  `cargo xtask wiki` for the talent tables.

**Snapshots:** the witch's `abilities-menu-*.snap` files lose the **Class** heading. The druid's
`levelup:auto` cases may take Poison lore at 12. Read every diff.

**Saves** are pinned to the version, so there is no shim.

## 5. Owner questions

1. **Who may take the familiar?** *Recommend Spellcraft 20 from level 6*, which covers every
   caster. The alternative is round 1's "Enchantment 25 or Handle animal 20", which also lets in
   beast handlers who cast nothing. A third option, a ritual spell (5e's *Find familiar*), needs a
   new spell effect. The hour's sitting is already the ritual.
2. **When does a picked familiar come?** *Recommend at once, on the pick* (1 call, §3).
   Familiar's description then stays true. The other option is to come only through Call
   familiar's hour: no code changes, but the en and fi description must be reworded.
3. **Should each kind of familiar give its master a small gift** while it is near (a cat helps
   Stealth, a raven helps Appraise; round 2's idea)? *Recommend not now.* It is new content on a
   system the owner already designed. File it as its own issue if wanted.
