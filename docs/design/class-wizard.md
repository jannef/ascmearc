# The Wizard enhances shared systems (#2801)

Part of #2791. The thief is the model (`docs/design/thief.md`); the method is the Berserker's
(#2973), the Warrior's (#2974) and the Ascetic's (#2977): a class thing that is already a talent,
read by the talent and not by the class, becomes a pickable talent in data, and the class table
still grants it early. Written against `origin/main` at 7f04cf8a0, with spell difficulty, school
skills and spell components on it. Nothing here is built.

**Machinery added: one code line**, the abilities menu's group arm for Knock and Scribe
(`ability.rs:944-945`, as #2973 adds one for Rage). The rest is three talent files' `tree`,
`granted` and `needs`, with docs, wiki and tests. **Removed:** nothing.

## 1. What is exclusive today

The wizard's table (`classes/09-wizard.toml:30-47`) has 16 rows. After spell difficulty, school
skills and components, 13 of them already sit on shared systems:

| Rows | Shared system | Why it is an enhancer, not a lock |
|---|---|---|
| Ray of frost, Burning hands, Magic missile, Blink, Shatter, Arcane bolt, Chain lightning, Sunfire (`kind = "spell"`) | spells | each has a scroll and so a grimoire (`objects/scroll_of_*.toml`, `grimoires.toml:1-12`); the row is the spell known free |
| Arcane training (`skill`, Decipher script +10) | skills | a deeper start in a skill seven classes train |
| Scroll adept (`read_percent` −50, `spell_mod scroll_rungs` 1) | scrolls | the stronger Scroll savant (`talents/scroll_savant.toml`: `read_percent` −50, Scholar, Intelligence 13) |
| Empower, Archmage (`spell_mod rungs`, `spell_mana_percent`) | spell hooks | stronger School focus and Brimming (`talents/school_focus.toml`, `brimming.toml`, same kinds) |
| Arcane mastery (`mana_regen_percent` 100) | mana | the stronger Clear mind and Tidal (25 each, `talents/clear_mind.toml`, `tidal.toml`) |

Three rows are the wizard's alone. Each is a talent (`tree = "class"`, `granted = true`), and no
one else can take it:

| Mechanic | Data | Code, keyed to the talent |
|---|---|---|
| **Knock** (level 4): 5 mana, the lock beside you springs | `talents/knock.toml:4-7` (`knock { mana = 5 }`) | `world/fixtures/knock.rs:17` reads `talent_mods(..).magic.knock`; listed by `TalentMods::has_active` (`talent.rs:427`) through `Ability::had_by` (`ability.rs:690-695`); its price `ability.rs:1272-1276` |
| **Scribe** (level 12): a scroll of a spell you know, for three casts' mana | `talents/scribe.toml:4-7` (`scribe { mana_times = 3 }`) | `world/magic/scribe.rs:56` (`magic.scribe`), `:74` (`may_use_class`, which asks `had_by`, `world/classes/class_ability.rs:138-152`); `talent.rs:428` |
| **Mage armour** (level 25): Deflection +2 with no body armour on | `talents/mage_armour.toml:4-7` (`deflection_unarmoured` 2) | `world/turn/actor.rs:837-842,857` reads `talents.defence.deflection_unarmoured` |

`git grep '"wizard"' crates/*/src` finds no rule, only tests, a lexicon test and UI tests.
`Content::class_active` finds an active's talent by its effect in any tree
(`content/access_character.rs:74-78`).

## 2. The change

### 2.1 Three pickable talents

| Talent | `tree` | `needs` | The table grants it at |
|---|---|---|---|
| Knock | `delver` (doors and chests, beside Lockbreaker and Chest-wise) | `skills = { spellcraft = 20 }, level = 4` | 4 |
| Scribe | `scholar` (scrolls, beside Scroll savant) | `skills = { decipher_script = 40 }, level = 12` | 12 |
| Mage armour | `guard` (beside Deflection) | `skills = { spellcraft = 40 }, level = 25` | 25 |

Each drops `granted`. The table keeps its rows. A granted talent skips `needs` (`class::grant`,
`world/classes/class.rs:64-84`), so the wizard still has each at its level, with no pick and no
skill value. Each level gate equals its table level, so the wizard is granted the talent before
it could pick it, and `held_already` (`class.rs:90`) never fires. The syntax exists:
`skills = { x = N }, level = L` (`talents/ambusher.toml:6`, `pack_tactics.toml:10`); Handle
animal's talents were opened the same way (`world/allies/handle_animal_tests.rs:115`).

**Why these skills.** Knock and Mage armour are magic paid for or worn by a caster, so they ask
for Spellcraft, the casting skill. Seven classes train it: priest, druid, wizard and witch at
`2d6+10`, bard, paladin and ranger at `2d4+4` (`classes/*.toml`, `skills`). No race gives it
(`races.toml`), but the tower wizards' quest teaches it (`spec/09-creatures.md:90`). A school
would shut out most of them: only the priest, paladin and wizard train Abjuration. Scribe writes
only spells you know, and spells are learned by Decipher script (`talents/arcane_training.toml:1-3`).
The same seven classes train it, and literate casters' corpses teach it
(`creatures/README.toml:403`).

**The values.** Picks come every third level (`experience.toml:74`), so the first chances are at
6, 12 and 27. Skills grow only by rolls, two a level plus Intelligence's (`skills.toml` `[rolls]`),
each die set by the marks on the ladder (`[ladder]`). So:

- Spellcraft 20 at level 4: half the full casters start there, and the rest get there within a
  few rolls.
- Decipher script 40 at level 12: a caster who studies grimoires and spends some rolls on it.
- Spellcraft 40 at level 25: any caster who casts. This one is cheap on purpose: Mage armour is
  useless to anyone who wears body armour, which under the components design costs casters
  dearly anyway.

No pick is dead: Knock needs only mana, which comes from race and mental stats, not class
(`docs/dev/mana.md`); Scribe needs a spell known, which Decipher 40 all but promises; Mage armour
works whenever no body armour is worn. None needs a chain.

### 2.2 The menu group (the one code line)

`Ability::source` puts every class active under **Class** (`ability.rs:945`). A priest who picks
Knock would see it there, under a heading that says it comes from her class. The fix is one arm,
as Sic 'em has (`ability.rs:944`) and #2973 adds for Rage:

```rust
Ability::Class(ClassActive::Knock | ClassActive::Scribe) => Source::Talent,
```

The wizard's two move to Talents too. Kobolds' Trapwright shows that leaving them under Class is
possible (`docs/dev/traps.md:126`), but the heading would then be false for everyone else.
Mage armour has no active, so no arm.

### 2.3 Unchanged: the wizard's enhancers

The eight free spells, Arcane training, Scroll adept, Empower, Archmage and Arcane mastery stay
rows of the table (§1). Each is a better start in, or a stronger version of, a shared system,
which is #2801's "a cheaper/stronger version". The thief keeps its two in the same way
(`classes/08-thief.toml:40,43`). The `spell_mod` fields only the wizard uses (`rungs`,
`scroll_rungs`) are hooks of a shared kind, like the thief's multiplier steps, not a system of
their own.

## 3. What each player gains

- **Any Spellcraft caster, from level 4:** Knock, a quiet way through locks that is not Pick lock
  and not Shatter (which breaks the door or chest, `talents/shatter.toml:6`).
- **Any Spellcraft caster, from level 25:** Mage armour, for one who goes unarmoured (a druid, a
  witch, a bard).
- **Any reader of grimoires, from level 12:** Scribe, and with it a use for blank scrolls
  (`objects/blank_scroll.toml`).
- **The wizard's edge:** all three earlier than the skills would allow, with no pick spent, plus
  the enhancers in §2.3.

## 4. Owner choices

**Q1. Knock: a talent or a spell.**
- **A. A Delver talent by Spellcraft (recommended).** Data, plus the one menu line.
- B. A spell with a scroll and a grimoire (the issue's idea), so it has a difficulty, a school,
  components and ranks. Machinery: a utility effect `unlock` beside `identify`, `blink` and
  `weather` (`content/spell_def.rs:692-728`) with its loader check; a cast arm that runs today's
  `knock.rs`; aiming at a lock (a touch spell aims at a creature, `ui/target.rs:279-281`); a
  scroll object and its en and fi lines. `ClassActive::Knock`, `MagicEffect::Knock` and their
  arms in `content/class.rs`, `talent.rs`, `beside.rs` and `ability.rs` go. The wizard gets the
  spell as a `spell` row at 4.

**Q2. Mage armour: a talent or a spell.**
- **A. A Guard talent by Spellcraft (recommended).** Data only.
- B. An abjuration buff spell (the issue's idea). Machinery: a status `combat` gains
  `deflection` (it has `to_hit`, `damage`, `dodge`, `parry`, `status/README.toml:28-29`): one
  field, its loader, one read in `Actor::defence`. The "no body armour" rule goes, or needs a
  second field. A spell, a status and a scroll with their en and fi lines; the
  `deflection_unarmoured` kind goes. It changes the feel: a ward cast and renewed, not one always
  on.

**Decided, not asked:** Scribe as a Scholar talent. The issue's other idea, Scribe as a
Decipher script use, would move `ClassActive::Scribe` to an `Ability::Skill` row and give the
same reach for more code.

## 5. Build slice (one PR, under A and A)

**Data:** `talents/{knock,scribe,mage_armour}.toml` (`tree`, `granted`, `needs`).

**Code:** the arm at `ability.rs:944-945`. Comment fix: `content/access_character.rs:72`
("the talent of the class tree": any tree).

**Red tests first** (core; `talent::may_take` on a built `Candidate` for the skill value and the
level, as `handle_animal_tests.rs:115-124` does; one behaviour each, no number restated from
data):

- `knock_is_offered_to_a_priest_at_its_spellcraft` (red: `Refusal::Granted` today) and
  `knock_is_not_offered_below_its_spellcraft`;
- the same pair for Scribe (Decipher script) and Mage armour (Spellcraft);
- `knock_and_scribe_are_listed_as_talents` (`Ability::source`; red: `Source::Class`).

Knocking, writing and deflecting need no new test: `knock.rs:17`, `scribe.rs:56` and
`actor.rs:838` read the talents, and `fixtures/chest_tests.rs:251,266`,
`creatures/mimic_tests.rs:210`, `magic/scribe_tests.rs` and `magic/caster_tests.rs:754` cover
them. `chest_tests.rs:284` and `scribe_tests.rs:215` (the wizard's levels) still pass.

**Snapshots** (read each diff):

- `abilities-menu-knock`, `abilities-menu-blood-magic` and `abilities-menu-spells-grown`
  (`crates/ascmearc/src/ui/snapshots/`): Knock, and Scribe in the last two, move from Class to
  Talents; the Class heading goes.
- `talents-screen-spellcraft` (a level-3 wizard) is not expected to move: its Other talents stop
  at Heritage, above Guard, Delver and Scholar.
- A wizard's Talents page shows the three under Delver, Scholar and Guard from their levels,
  not under Class abilities. No snapshot shows it past level 3.
- The generated wiki tables: `talents-exploring.md`, `talents-mind.md`, `talents-fighting.md`
  (the three rows) and `class-levels.md` (the wizard's three rows link out,
  `xtask/src/wiki/talents.rs:395-404`).

**Language:** no description changes; all three read for anyone. No en or fi line moves;
`cargo xtask lang --check --strict fi`.

**Spec, docs and data comments** (from `git grep -n -i -E "wizard's (knock|scribe|mage
armour)|knock|scribe|deflection_unarmoured"`):

- `spec/11-magic.md:135` ("blank scrolls for the wizard's Scribe");
- `docs/dev/chests.md:95`, `docs/dev/scrolls.md:116-117` (who has Knock and Scribe);
- `docs/dev/screens.md:434` (Knock and Scribe under `Source::Talent`, beside Second wind);
- `docs/dev/progression.md:308-318` ("Class actives": some are picks now);
- `talents/systems/330-chests.toml:1-4`, `actions.toml:70`, `objects/blank_scroll.toml:1-2`.

Code comments that call them "the wizard's" stay true and are left alone.

**Wiki** (`cargo xtask wiki`, then `--check-links`):

- `class-wizard.md:22-31` ("The wizard's Knock", "The wizard's Scribe": the class gets them
  early; anyone may pick them);
- `chests.md:92-93`, `scrolls.md:200`, `miscasts.md:14`, `equipment.md:123`: not the wizard's
  alone;
- `abilities.md:73-75` (Knock leaves the Class abilities list);
- `magic-items.md:608`: the `class-wizard.md#talent-mage-armour` anchor moves to
  `talents-fighting.md`.

## 6. Overlaps

**With the Witch (#2802).** This design changes no shared caster talent: School focus, Keen
mind, Brimming, Sure hand, Clear mind, Tidal and Scroll savant are untouched. Places both slices
may edit:

- the menu arm at `ability.rs:944-945`, which #2973 (Rage) also widens; if the witch opens Cackle
  or Call familiar, the second slice to merge widens the arm rather than adding one;
- `ability.rs:1289-1295` (`Scribe | CallFamiliar` blocked while casting is): this design leaves
  it as it is;
- `wiki/src/abilities.md:73-75` (Cackle and Knock in one list) and `talents-mind.md` (if her
  talents go to Spellcraft or Scholar);
- `world/magic/scribe.rs:1` and `scribe_tests.rs:1` cite "the witch and wizard design §6.1"; no
  change here.

**With #2973 and #2977:** `docs/dev/progression.md:308-318` and `wiki/src/abilities.md:73-75`;
the second slice to merge rebases its sentence.

Saves are pinned per version: no shim. A saved wizard keeps its talents by id.
