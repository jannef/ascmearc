# The Wizard enhances shared systems (#2801)

Part of #2791. Merges round 1 (talent gates) and round 2 (a fresh design) into one; the
evaluation is on the PR. Written against `origin/main` 33418b3af; amended after the owner's
approval (§4, §5) against `origin/main` c77bb1746. Nothing here is built.

**Summary.** The wizard's one real system is **scribing**: writing a scroll of a spell you know.
It becomes a common craft, open to anyone who knows a spell, with one check: the study check
that learning a spell already uses. Decipher script then governs all written magic: reading,
learning and writing. The other two class-only things become ordinary spells with grimoires and
scrolls: **Knock** (Transmutation) and **Mage armour** (Conjuration, a buff, as in D&D 3.5).
What is left of the wizard is a scholar's start: **one spell, chosen by race**, its school and
Evocation, Scroll adept, and Arcane training (Decipher, and quicker growth in every school).
**The wizard gains no class abilities after level 1.** Every later spell comes from grimoires,
as it does for anyone.

| | |
|---|---|
| **Added** | 1 check (scribing; the study check's terms, no new curve), 1 spell effect (`unlock`) with a lock aim, 1 status `combat` field (`deflection`), 1 optional `races` field on a class's level-table row (§4.1), 1 talent effect `school_marks`, the school-skill twin of Drilled's `weapon_marks` (§4.2) |
| **Removed** | `ClassActive::Knock` and `::Scribe` (`content/class.rs:543,546`); talent effects `knock`, `scribe`, `deflection_unarmoured` and their reads (`fixtures/knock.rs:17`, `magic/scribe.rs:74`, `turn/actor.rs:837-842`); the talents Scribe, Knock, Mage armour, Empower, Archmage, Arcane mastery; `spell_mod`'s `rungs` field (no user left); every wizard row after level 1 |
| **Not needed** | round 1's menu arm (`ability.rs:944-945`): no wizard class active is left |

## 1. What is exclusive today

The table (`classes/09-wizard.toml:30-47`) has 16 rows. Thirteen sit on shared systems: eight
spells, each with a scroll and so a grimoire (`grimoires.toml:1-12`), and five rows of shared
effect kinds (`read_percent`, `skill`, `spell_mod`, `spell_mana_percent`, `mana_regen_percent`,
also used by Scroll savant, School focus, Brimming and Clear mind). Three are the wizard's alone:

| Mechanic | Today |
|---|---|
| **Scribe** (12) | `ClassActive::Scribe`, gated by `may_use_class` (`magic/scribe.rs:74`); price `mana_times` 3 (`scribe.rs:16`); no check, draws nothing (`scribe.rs:26`) |
| **Knock** (4) | `ClassActive::Knock`, `use:knock:DIR`, reads `magic.knock` (`fixtures/knock.rs:15-17`) |
| **Mage armour** (25) | `deflection_unarmoured` 2, read only at `turn/actor.rs:837-842,857` |

## 2. The common system: scribing

Small enough to settle here: the code exists (`magic/scribe.rs`), and the check is the spec's
study check (`spec/11-magic.md:55`, `world/magic/learn.rs:136-155`). **No clean-slate issue
needed.**

| Rule | Value |
|---|---|
| Who | anyone who **knows** the spell (a grimoire, or a class row: "a way to meet a spell", `spec/11-magic.md:54`), if a scroll of it exists. No talent |
| Needs | one blank scroll (`objects/blank_scroll.toml`, loot at frequency 30, `:15`) |
| Time and price | as today: a study's turns (`scribe_turns`), the spell's base mana × 3 at the end; the 3 moves to `data/study.toml` (a `scribe` table), out of the talent |
| **Check (new)** | at the end, 2d12 + the study terms with no rank: Intelligence, Decipher's `study` curve, the school's skill, `study_bonus` (`learn.rs:146-149`), against the spell's difficulty + `scribe.offset` (data) |
| Failure | the mana spent, the blank kept. Failed by `scribe.spoil_by` (data) or more: the blank is spoiled too. Never a harm, always retried |
| Training | Decipher's `study` mark (`skills/decipher_script.toml:11`), and the Intelligence mark as now |
| Menu | an `Ability::Scribe` row in the Skill group beside Pick lock (`ability.rs:947-956`), shown to anyone who knows a spell a scroll holds; the cast block stays (`ability.rs:1289-1295`) |

Round 2 proposed a new Decipher `craft` curve and `craft_check` (`crafting/craft.rs:555`). The
study terms already say "skill at written magic" and already reward the wizard's head start
(Decipher 2d6+10, Arcane training, the school skills), so no curve is added.

**What players gain.** A druid writes Willow's sway scrolls; a priest who learned a spell from a
grimoire stocks it; blank scrolls are worth carrying for every caster. Scrolls stay rung-fixed
items, read by anyone by the shared Decipher rule (`spec/11-magic.md:134`).

## 3. Knock and Mage armour become spells

| Spell | School, kind, shape | Data | Code |
|---|---|---|---|
| **Knock** | Transmutation, `utility`, `touch`, verbal; difficulty ~12 | `spells/knock.toml`, `objects/scroll_of_knock.toml` (a grimoire by `grimoires.toml`); `talents/knock.toml` deleted (no class grants it now; learning needs no talent, `learn.rs:99-119`) | `[spell.effect] unlock = true` beside `identify`/`blink`/`weather` (`content/spell_def.rs:692-728`); aimed at an adjacent lock as Charnel burst aims at a corpse (`spell_def.rs:935`, `ui/target.rs:272-276`); the cast runs `knock.rs`'s body (lock gone, mimic found out, no trap) |
| **Mage armour** | Conjuration (as in D&D 3.5), `buff`, `self`, verbal + somatic; difficulty ~10 | `spells/mage_armour.toml`, a `status/` file with `combat = { deflection = 2 }`, ranks for time, a scroll; `talents/mage_armour.toml` deleted | status `combat` gains `deflection` (today `to_hit, damage, dodge, parry, shield`, `status/README.toml:28-31`), summed at `actor.rs:856-857` |

Mage armour drops its "no body armour" clause: armour already taxes every gestured spell
(`docs/design/spell-components.md:40,42`), and Deflection differs from the Dodge buffs (Willow's
sway, `status/510-barkskin.toml:8`). Price, miscast and components come from the one cast path.

**Locks for everyone:** Pick lock, kicking, and now a Knock scroll or a Knock learned from its
grimoire.

## 4. The thinner wizard

The owner, approving: *"just make wizard start with 1 spell, which depends on the race. Wizard
starts with spell skill matching that spell and evocation skill. sucks to suck if they started
with an evocation spell (not really, evocation spells are best level one probs)"*; *"give Arcane
training something like +25% marks on all magic skills"*; *"remove archmage, arcane mastery,
emppower in addition to what agent said to remove. essentially they gain nothing after level 1."*

| Level | Row | Change |
|---|---|---|
| 1 | Scroll adept | **kept**: faster, stronger scroll reading |
| 1 | Arcane training | **kept, grown**: +10 Decipher as now, and +25 % marks in every school skill (§4.2) |
| 1 | **one spell by race** (§4.1) | replaces Ray of frost and Burning hands |
| 3–36 | Magic missile, Knock, Blink, Shatter, Arcane bolt, Chain lightning, Sunfire | **removed**: the spells stay in the world (scrolls, grimoires, creatures); the wizard learns them as anyone does |
| 12 | Scribe | **removed**: scribing is everyone's (§2) |
| 25 | Mage armour | **removed** as a row: a spell for everyone (§3) |
| 32, 50, 60 | Empower, Arcane mastery, Archmage | **removed**: the talents are deleted |

**The wizard gains no class abilities after level 1.** From level 2 on a wizard grows as anyone
does: skill rolls, talent picks, and spells learned from grimoires. The wizard's edge is its
start: Decipher script at 2d6+10 and Arcane training make it the best learner, scribe and reader
of written magic.

The starting skills change in one way: the wizard starts with **two schools only**, the school
of its starting spell and Evocation, both at the class's Spellcraft dice (2d6+10). The other
schools' `2d4+4` go. A wizard whose starting spell is Evocation starts with **one school**,
Evocation, rolled **twice** and summed (the owner on #3113: *"if they get evocation \"double\",
give them more starting skill points in it"*): the raced row's `school_dice` add to the class's
own Evocation dice. Decipher script,
Spellcraft, Concentration and Knowledge, the staff, robe and scrolls (`09-wizard.toml:5-28`)
are unchanged. `spec/11-magic.md:58` ("a step lower for the rest") gains the wizard's exception.

### 4.1 The starting spell by race

**Integrator-approved defaults** (the owner set none). Each is a level-1 spell (difficulty 8 to
12) with a spell talent today; schools are the eight of D&D 3.5. Divination, Illusion and
Abjuration have no spell of difficulty 12 or below, so no race starts in them.

| Race | Spell (difficulty) | School | Why |
|---|---|---|---|
| Human | Magic missile (11) | Evocation | the plain scholar's first spell |
| Half-elf | Ray of frost (9) | Evocation | adaptable, the common cantrip |
| Dwarf | Burning hands (9) | Evocation | forge fire |
| Gnome | Spark (9) | Evocation | tinkerers' lightning (gnomes already know Glamour) |
| Duergar | Ray of frost (9) | Evocation | the cold of the deepest dark |
| Elf | Blessing (11) | Enchantment | elven grace and song |
| Goblin | Evil eye (8) | Enchantment | a sneak's hex |
| Halfling | Mend (9) | Conjuration | homely, unflappable |
| Drow | Grave breath (9) | Necromancy | the deep dark (drow already know Fume) |
| Half-orc | Hex of weakness (11) | Necromancy | the orc shaman's curse |
| Ratfolk | Cause wounds (12) | Necromancy | the festering touch of the sewers |
| Kobold | Curse of sloth (11) | Transmutation | the trap-maker's slowing |
| Lizardfolk | Willow's sway (11) | Transmutation | the swamp's swaying willow |

**Mechanism.** A level-table row gains an optional `races` list: `{ level = 1, talent =
"ray_of_frost", races = ["half_elf", "duergar"] }` is given only to those races. A talent is still
named once. A row with `races` that gives a spell also trains that spell's school by the class's
`school_dice` (2d6+10, its Spellcraft dice), added to what `skills` gives
the school (Evocation twice, summed, #3113). A load check: in a
class with raced rows, each race the class allows (`races_not`, `only`) is named by exactly one
raced row.

### 4.2 Arcane training's marks

Drilled (`talents/drilled.toml`, #3006) is `{ kind = "weapon_marks", value = 50 }`, summed and
rounded in `TalentMods::marks` (`talent/offence.rs:543`). That kind counts only weapon skills and
styles (`mark_weapon`), and the schools are skills, marked in `World::mark_skill`
(`world/character/skill_roll.rs:286`), which already scales by the race's
`skill_marks_percent` through `counted_marks`. So the school marks take the same shape on the
skill side: one effect kind `school_marks { value }`, its percent added to the race's in
`mark_skill` when the skill is a school (a skill with the `school` benefit,
`skills/README.toml:97-100`). Arcane training gains `{ kind = "school_marks", value = 25 }`
beside its +10 Decipher. No new curve or rounding.

## 5. Slices (each test-first; saves pinned, no shims)

| # | Slice | Depends on |
|---|---|---|
| 1 | Scribing for all | none |
| 2 | Knock, a spell | none |
| 3 | Mage armour, a spell | none |
| 4 | Nothing after level 1: rows, Empower, Archmage, Arcane mastery | none |
| 5 | The starting spell by race | 4 (both edit the table) |
| 6 | Arcane training's school marks | none |

1. **Scribing for all.** Red: a character with no Scribe talent who knows Blink and carries a
   blank scroll is refused (`start_scribe`); a rigged failed check keeps the blank. Add the
   check and `study.toml`'s `scribe` table, `Ability::Scribe`; remove the talent, its row,
   `ClassActive::Scribe`. Docs: `spec/11-magic.md:135`, `docs/dev/scrolls.md`, `docs/dev/cli.md`
   (`scribe:`), `docs/dev/screens.md`; wiki `scrolls.md`, `class-wizard.md`; en + fi lines.
2. **Knock, a spell.** Red: a learned Knock cast at a locked door unlocks it, with no class.
   Add the spell, scroll, `unlock`, the lock aim; remove the active, the `knock` effect, the
   talent and its row. Docs: `docs/dev/spells.md`, `docs/dev/chests.md:95`; wiki `chests.md`, the
   spell table (generated); en + fi.
3. **Mage armour, a spell.** Red: a status with `combat.deflection` raises Deflection. Add the
   spell, status and scroll; remove `deflection_unarmoured`, the talent and its row. Wiki
   `equipment.md`, `magic-items.md:608` (anchor), the tables (generated); en + fi.
4. **Nothing after level 1.** Red: `spell_mod` with `rungs` fails to load (today it loads).
   Delete Empower, Archmage, Arcane mastery and the rows at 3–60 that slices 1–3 leave; retire
   `spell_mod.rungs` and its reads, the wiki generator's arm (`xtask/src/wiki/magic.rs:435`);
   delete spell talents no source grants any more. Tests that read the removed talents go or
   move to Scroll adept. Wiki `class-wizard.md`, talent tables; the removed talents' en + fi lines go.
5. **The starting spell by race.** Red: a wizard starts knowing the spell of the raced row that
   names its race and no other row's; a wizard whose spell is not Evocation starts with that
   school and Evocation and no other school; a class with raced rows that leaves a race out fails
   to load. Add `races` (§4.1), the table, drop the other schools. Docs: `classes/README.toml`,
   `spec/11-magic.md:58`; wiki `class-wizard.md` (the race table, generated if the class tables
   are); en + fi for any new line.
6. **Arcane training's school marks.** Red: with Arcane training a school skill earns more
   marks than without; a non-school skill earns the same. Add `school_marks` (§4.2) to the
   effect kinds and `talents/README.toml`; Arcane training's file and description, en + fi. Wiki
   `class-wizard.md`, the talent table.

Snapshots to read: `abilities-menu-knock`, `-blood-magic`, `-spells-grown`
(`crates/ascmearc/src/ui/snapshots/`): Knock moves to Spells, Scribe to Skills; any wizard
scenario or test whose start moves with slice 5.

## 6. Owner questions (answered)

1. **Does scribing get a check?** Yes, the study check (§2).
2. **Mage armour: a spell, or removed?** A Conjuration spell, for anyone (§3); no longer a
   wizard row.
3. **Arcane mastery?** Removed, with Empower and Archmage (the owner): the wizard gains nothing
   after level 1 (§4).
