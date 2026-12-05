# The Wizard enhances shared systems (#2801)

Part of #2791. Merges round 1 (talent gates) and round 2 (a fresh design) into one; the
evaluation is on the PR. Written against `origin/main` 33418b3af. Nothing here is built.

**Summary.** The wizard's one real system is **scribing**: writing a scroll of a spell you know.
It becomes a common craft, open to anyone who knows a spell, with one check: the study check
that learning a spell already uses. Decipher script then governs all written magic: reading,
learning and writing. The other two class-only things become ordinary spells with grimoires and
scrolls: **Knock** (Transmutation) and **Mage armour** (Conjuration, a buff, as in D&D 3.5). Arcane mastery is
parked. What is left of the wizard is a scholar's starting package and three enhancers: the
best reader and writer of scrolls (Scroll adept, Arcane training) with the strongest spells
(Empower, Archmage).

| | |
|---|---|
| **Added** | 1 check (scribing; the study check's terms, no new curve), 1 spell effect (`unlock`) with a lock aim, 1 status `combat` field (`deflection`) |
| **Removed** | `ClassActive::Knock` and `::Scribe` (`content/class.rs:543,546`); talent effects `knock`, `scribe`, `deflection_unarmoured` and their reads (`fixtures/knock.rs:17`, `magic/scribe.rs:74`, `turn/actor.rs:837-842`); the Scribe talent; Arcane mastery's row |
| **Not needed** | round 1's menu arm (`ability.rs:944-945`): no wizard class active is left |
| **Separate** | the mana-cut cap (Archmage's −50 % outside the cap) is filed apart; Archmage is unchanged here |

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
| **Knock** | Transmutation, `utility`, `touch`, verbal; difficulty ~12 | `spells/knock.toml`, `objects/scroll_of_knock.toml` (a grimoire by `grimoires.toml`), `talents/knock.toml` → `kind = "spell"` | `[spell.effect] unlock = true` beside `identify`/`blink`/`weather` (`content/spell_def.rs:692-728`); aimed at an adjacent lock as Charnel burst aims at a corpse (`spell_def.rs:935`, `ui/target.rs:272-276`); the cast runs `knock.rs`'s body (lock gone, mimic found out, no trap) |
| **Mage armour** | Conjuration (as in D&D 3.5), `buff`, `self`, verbal + somatic; difficulty ~10 | `spells/mage_armour.toml`, a `status/` file with `combat = { deflection = 2 }`, ranks for time, a scroll, talent → `kind = "spell"` | status `combat` gains `deflection` (today `to_hit, damage, dodge, parry, shield`, `status/README.toml:28-31`), summed at `actor.rs:856-857` |

Mage armour drops its "no body armour" clause: armour already taxes every gestured spell
(`docs/design/spell-components.md:40,42`), and Deflection differs from the Dodge buffs (Willow's
sway, `status/510-barkskin.toml:8`). Price, miscast and components come from the one cast path.

**Locks for everyone:** Pick lock, kicking, and now a Knock scroll or a Knock learned from its
grimoire.

## 4. The thinner wizard

| Level | Row | Change |
|---|---|---|
| 1 | Scroll adept, Arcane training | **enhancers, kept**: faster, stronger scroll reading; +10 Decipher, so better learning *and* scribing |
| 1 | Ray of frost, Burning hands, **Mage armour** | spells; Mage armour moves from 25 to 1 (a frail body needs it early; a cast ward is weaker than the passive) |
| 3–36 | Magic missile, **Knock** (4), Blink, Shatter, Arcane bolt, Chain lightning, Sunfire | spells |
| 12 | Scribe | **removed**: scribing is everyone's (§2) |
| 32, 60 | Empower, Archmage | **enhancers, kept** unchanged |
| 50 | Arcane mastery | **parked**: no row; the talent stays in data, unpickable, for a later source (as the warrior's Champion) (Q3) |

The starting package (`09-wizard.toml:5-28`: skills, staff, robe, scrolls) is unchanged.

## 5. Slices (each test-first; saves pinned, no shims)

1. **Scribing for all.** Red: a character with no Scribe talent who knows Blink and carries a
   blank scroll is refused (`start_scribe`); a rigged failed check keeps the blank. Add the
   check and `study.toml`'s `scribe` table, `Ability::Scribe`; remove the talent, its row,
   `ClassActive::Scribe`. Docs: `spec/11-magic.md:135`, `docs/dev/scrolls.md`, `docs/dev/cli.md`
   (`scribe:`), `docs/dev/screens.md`; wiki `scrolls.md`, `class-wizard.md`; en + fi lines.
2. **Knock spell.** Red: `use:knock:DIR` gone, a learned Knock cast at a locked door unlocks it
   with no class. Add the spell, scroll, `unlock`, the lock aim; remove the active and `knock`
   effect. Docs: `docs/dev/spells.md`, `docs/dev/chests.md:95`; wiki `chests.md`, the spell
   table (generated); en + fi.
3. **Mage armour, Arcane mastery.** Red: a status with `combat.deflection` raises Deflection.
   Add the spell, status and scroll; remove `deflection_unarmoured`; move the row to 1, drop
   Arcane mastery's row. Wiki `equipment.md`, `magic-items.md:608` (anchor), class tables
   (generated); en + fi.

Snapshots to read: `abilities-menu-knock`, `-blood-magic`, `-spells-grown`
(`crates/ascmearc/src/ui/snapshots/`): Knock moves to Spells, Scribe to Skills.

## 6. Owner questions

1. **Does scribing get a check?** *Recommend yes, the study check* (§2). Without it, a commoner
   who learned one spell writes exactly as well as the wizard, and Decipher has no part in it.
2. **Mage armour: a spell at level 1, or removed?** *Recommend a spell*: one status field, and a
   Deflection ward is not Willow's sway. Removed would leave the frail wizard nothing early.
3. **Park Arcane mastery?** *Recommend park*: mana regen is shared (Clear mind, Tidal, rest,
   items), and a level-50 grant of +100 % is a class-only number, not an enhancer of a pick.
