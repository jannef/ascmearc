# The Witch enhances shared systems (#2802)

Part of #2791. This is the final design after two rounds and the owner's redirect (verbatim):
- *"no. we make familiar a spell. witch starts with it, and has a talent that reduces it's mana
  cost at level 1. it can scale with levels, but also with ability score rungs. Perhaps with
  enough ability scores it can gain a template? Infernal/Celestial depending on caster
  alignment?"*
- *"just load all the familiar related stuff from witch to the spell"*
- *"actually, make multiple familiar spells. higher difficulty variants are basically the same,
  but have mighter base creatures"*
- *"better witch abilities could just be in better familiar spells for example"*

Written against `origin/main` at 7708c0f94. Nothing is built. Paths are `assets/data/` for data
and `crates/ascmearc-core/src/` for code.

## Summary

- **The common system: three familiar spells** in Conjuration, the summoning school after #3039.
  They all work the same way, and each higher tier is harder to learn and brings mightier beasts
  (§1). Each has a scroll and a grimoire, so anyone can learn them.
- **The witch's later powers move into the tiers.** Familiar's senses and Malison's bite come with
  tier 2, and Malison's tithe with tier 3 (§3). Anyone who learns a tier gets the same.
- **Scaling:** the familiar's level follows the caster's level, as now, and each rung of the
  spell raises it further. At the top rung the familiar gains a template: Celestial if the caster
  is good, Infernal if evil, none at exactly 0 (§2).
- **The thin witch:** she knows Call familiar from level 1, and **Old craft** (level 1) makes
  every familiar spell cheaper. She also keeps her 14 other spell rows. Nothing else is granted.
- **Depends on** #3039 (Conjuration) and, for the template only, #3036 (polymorph's `template`
  tree).
- **Machinery (counted):**
  - 1 spell effect (`familiar`), with its cast path;
  - 1 tier table in `familiars.toml`;
  - 3 reads of the tier (senses, bite, tithe);
  - 1 line that adds a spell's id to its tags;
  - 1 menu arm (Cackle);
  - 1 wiki-generator line.

## 1. The familiar spells

| Tier | Spell (id) | Difficulty, mana | Base creatures | Adds |
|---|---|---|---|---|
| 1 | Call familiar (`call_familiar`) | 10, 10 | the race lists as now (`familiars.toml` `[start.by_race]`: cat, toad, raven, hare, bat, ...) | the touch and the hunt (below) |
| 2 | Call greater familiar (`call_greater_familiar`) | 18, 20 | `black_hound` (level 5), `panther` (6): today's rares | its senses; the bite on hexed foes |
| 3 | Call fiend familiar (`call_fiend_familiar`) | 26, 30 | `imp` (9), `quasit` (12) | the tithe |

The numbers are in data. Each file follows `spells/call_of_the_wild.toml`: `kind = "summon"`,
`shape = "self"`, `effect = { familiar = { tier = N } }`, and a scroll. Each tier adds to the
tiers below it.

- **Race lists:** kept for tier 1 only, where they are the flavour the owner chose (#907 Q2).
  Tiers 2 and 3 have one list each.
- **Gone:** the rares, `rare_per_mille`, and `bargain_level` (`familiars.toml:24`). The imp
  moves to tier 3.
- **Every tier keeps** the touch (Evil eye at the caster's `spell_degrees`, `familiar.rs:300`),
  hunting hexed foes first (`World::quarry`), and two kept beasts side by side (#924 Q8: *"can
  have both"*).

**Casting a familiar spell:**
- **No familiar alive:** the remembered familiar comes back if it is of this tier
  (`Character::familiar`, then tagged with its tier). Otherwise one is drawn from the tier's list,
  as `calling_draw` draws now (`familiar.rs:247-252`).
- **One alive, of a lower tier:** it departs, with no corpse, and the new one comes.
- **One alive, of the same or a higher tier:** refused, with no mana spent and a new line.
- **No free cell:** the mana is spent and nothing comes.

**Gone with the spells:**
- the Familiar talent and `TalentMods::beast.familiar` (`talent.rs:422`);
- Call familiar the ability (`ClassActive::CallFamiliar`, `content/class.rs:541`) and its action
  (`ActionKind::CallFamiliar`, `content/action.rs:97`);
- the hour's sitting (`actions.toml:78`, `call_turns`, `start_calling`);
- the beast at the run's start (`bring_familiar`, `familiar.rs:110-127`) and its stream.

## 2. Rungs and the template (every tier)

| What | Design |
|---|---|
| The rung | each spell has `[spell.grows] count = "presence 14 1, 18 1, 22 1"`, so the value stays one beast. `Actor::spell_rung` reads the rung from that ladder (`spell_rung.rs:66-80`, `spell_def.rs:644-648`), and Empower's rungs add to it. The rung is read at the cast and kept on the familiar |
| Rungs 1 and 2 | the familiar's level rises `rung_grade = 2` per rung above its master's grade (`familiar.rs:150`) |
| Rung 3 | a template, by `Actor::leans` (`world/turn/actor.rs:386`): good gets `celestial`, evil gets `infernal`, 0 gets none |

The templates live in polymorph's `templates/` (`docs/design/polymorph.md` §3 "Templates"), and
`World::bestow` gives them. They are data only, after 3.5's celestial and fiendish creatures:

| Template | `needs` | `effects` |
|---|---|---|
| `celestial` | `beast` | `vision darkvision`; `resist` 25 to acid, cold and electricity |
| `infernal` | `beast` | `vision darkvision`; `resist` 25 to cold and fire |

`needs = beast` keeps the template off tier 3's fiends (imp, quasit), so they never get one,
under polymorph's own rule. No `alignment` pull is set. The template slice ships after #3036.

## 3. Where each witch power goes

| Power (`classes/10-witch.toml:30-54`) | Where it goes | Why |
|---|---|---|
| Familiar (1) | **tier 1 spell**, known by the witch at level 1 | the owner's redirect |
| Familiar's senses (25) | **built into tier 2**: the familiar's tier replaces the `familiar_senses` talent read (`perception/seeing.rs:35-42`) | it is a familiar power. Talent and rung are both gone |
| Malison (18): the bite, `status_damage` +3 on 11 hex statuses | **tier 2**: the familiar's own blows bite foes under its master's hex. Read beside the touch (`combat/fight.rs:1215`) | a beast that savages the hexed is what a greater familiar does. The talent is **removed** |
| Malison (18): the tithe, `hex_tithe` | **tier 3**: while the familiar lives, a hexed foe's death pays its master mana (`world/magic/malison.rs:30` reads the familiar's tier as well) | the fiend's bargain. It needs no talent |
| Cackle (6) | **a Spellcraft pick** at `level = 6`; no longer granted | it works on anyone's hexes, with no familiar involved. A familiar that cackles would need AI work for no gain |
| Herb lore (1) | **a Grit pick** at `herbalism = 10`; no longer granted | hunger, not a familiar thing. Gourmand is in Grit. The witch's `2d4+4` reaches 10 |
| Poison lore (12) | **a Vigour pick** at `alchemy = 20, level = 12`; no longer granted | any poisoner can use it. Vigour already holds Poison resistance |
| Second sight (25) | **removed** | Alert (`notice_hidden 2`) and Keen searcher (`searching 4`) cover it |
| Cauldron (50) | **removed** | Herb lore (`corpse_harmless`) and Gourmand (`corpse_stats_percent 100`) cover it |
| Hag's bargain (60) | **parked**: the row is dropped, and the talent stays `granted`, so it can't be picked | a pact is a god's or a profane gift's to give |
| 14 spells (1–44) | **kept** | each already has a scroll: a learning head start, the druid's pattern |

**Old craft** (`talents/old_craft.toml`) is tree `class`, granted at 1:
`spell_mod { cost = -40, when = ["call_familiar", "call_greater_familiar", "call_fiend_familiar"] }`.
`when` takes spell tags (`content/spell_def.rs:1008`), so one line adds the spell's id to them,
plus the tag validator (`content/spell_mod.rs:161`). Until #3038 is fixed, the cost cut sits
outside the half-price cap. −40 leaves room under the cap once it holds.

**The witch's skills** gain `conjuration = "2d4+4"`. After #3039 she has none, and school skills
are trained-only (`world/character/skill_roll.rs:217-223`).

## 4. Slices (test first)

| # | Content | Red tests |
|---|---|---|
| W1 | tier 1, Old craft, the tag line, and the removals in §1 | `casting_call_familiar_brings_a_familiar`, `a_familiar_spell_is_refused_while_one_of_its_tier_lives`, `call_familiar_brings_back_the_remembered_one`, `old_craft_cuts_only_familiar_spells` |
| W2 | tiers 2 and 3: senses, bite, tithe; Malison and Familiar's senses removed | `a_greater_familiar_replaces_a_lesser`, `a_greater_familiar_shares_its_sight`, `a_greater_familiars_blow_bites_a_hexed_foe`, `a_hexed_foe_dying_pays_mana_with_a_fiend_familiar` |
| W3 | rungs raise the grade | `a_higher_rung_familiar_has_a_higher_grade` |
| W4 | the templates (after #3036) | `top_rung_familiar_of_a_good_caster_is_celestial`, `of_an_evil_caster_is_infernal`, `of_a_caster_at_zero_has_none`, `a_fiend_familiar_takes_no_template` |
| W5 | the picks (Cackle, Herb lore, Poison lore), the removals, the menu arm | `a_ranger_who_picks_cackle_lengthens_his_web`, `cackle_is_in_the_talents_group` |

Each test sets up its state directly or with dev actions (`xp:`, `learn:`) and restates no
number from data.

**Homes:**
- Text: new en and fi lines for the three spells, Old craft, the refusal, the departure and the
  templates. The removed talents' lines go.
- Docs: `docs/dev/familiar.md` (rewritten around the tiers) and `docs/dev/spells.md`.
- Spec: `spec/09-creatures.md:63,66` and `spec/11-magic.md`.
- Wiki: `familiars.md`, `class-witch.md`, the spell and talent tables (`cargo xtask wiki`,
  `--check-links`).
- Saves are pinned to the version.

## 5. Owner questions

1. **Does the witch start with a familiar beside her, or cast it on her first turn?**
   *Recommend casting it.* That leaves one path instead of two, and Old craft makes it cheap.
2. **How big is Old craft's cut?** *Recommend −40 %.* At −50 % it alone would fill the half-price
   cap once #3038 holds, so the spells' rank cuts would add nothing for her.
3. **Should tier 3 have a non-fiend choice, for a good caster who wants a template?**
   *Recommend not now.* The creature data has no celestial beast. One can be added later as data.
