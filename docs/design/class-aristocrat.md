# The Aristocrat enhances shared systems (#2804)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the siblings'
(#2973, #2974, #2977, #2979, #2980, #2983, #2984, #2988, #2989): a class thing the code already
keys to a talent, not to the class, becomes a pickable talent in data, and the class table still
grants it. Written against `origin/main` at 49a3aaf04. Nothing here is built. Paths are under
`assets/data/` and `crates/ascmearc-core/src/` unless given in full.

**Machinery added: 0 or 1 line.** The one line is the one the Merchant's design adds (#2988 §2.2:
`World::learn` calls `stipend::place_given`); whichever slice lands first adds it, the other
reuses it (§2.2). The rest is two talent files' `tree`, `granted` and `needs`, with docs, wiki and
tests. **Removed:** nothing. **No menu arm and no `class_holders` line**: no row is an active
(`git grep -i 'stipend\|peerless\|fencing' ability.rs xtask/src/wiki/abilities.rs` finds nothing).

## 1. What the aristocrat has today

The table is `classes/12-aristocrat.toml:13-19`, five rows; plus three ring slots and one
creation pick. `git grep '"aristocrat"' crates/*/src` finds only tests and a kit joke
(`kit.rs:702`).

| Thing | Today | Verdict |
|---|---|---|
| **Family wealth** (1) | a Heritage creation pick for anyone (`talents/family_wealth.toml:5,7`); the table grants it | shared, no change |
| **Stipend** (1) | `tree = "class"`, `granted` (`talents/stipend.toml:7-8`); effect `stipend`, read class-blind (`world/classes/stipend.rs:182`, `FortuneMods::stipend`); the servant is keyed by the talent id (`campaigns/ascmearc/data/towns/ceaptun.toml:36`, checked at `stipend.rs:150`) | **becomes a Heritage creation pick** (§2, Q1) |
| **Landed noble** | Heritage creation pick, `needs = { creation = true, class = "aristocrat" }` (`talents/landed_noble.toml:9`) | **needs Stipend instead of the class** (§2, Q1) |
| **Fencing** (6) | `tree = "class"`, `granted`; `weapon` Duelist +10 (`talents/fencing.toml:4-7`). Duelist is anyone's style (`weapon_skills.toml:390`) | **stays**: an enhancer of a shared style |
| **Riposte** (18) | already a Finesse pick (`talents/riposte.toml:4,6`) | shared, no change |
| **Peerless** (50) | `tree = "class"`, `granted`; `critical_confirm` 2 (`talents/peerless.toml:4-7`); the kind is shared (Bane-eyed oath, `talents/oath_bane_eyed.toml:9`, 3) | **stays**: the capstone enhancer |
| **Extra ring 1-3** | `class = "aristocrat"` on the slot (`slots.toml:110-134`), read by `SlotDef::belongs_to` (`content/slot.rs:102-104`) and `has_slot` (`world/items/body_slots.rs:23-30`). Anyone may get Extra ring 1 from Many-fingered (`profane/many_fingered.toml:10`) | **stays** (Q2) |

So Stipend (with its servant) is the one mechanic only the aristocrat reaches, and Landed noble
the one pick locked by class. The rings are more of a shared system, already open in part.

## 2. The change (Q1 A)

### 2.1 Two data edits

| File | Field | Now | After |
|---|---|---|---|
| `talents/stipend.toml` | `tree` | class | heritage |
| | `granted` | true | dropped (a granted talent is refused as a pick, `talent.rs:672`) |
| | `needs` | none | `{ creation = true }`, as Family wealth (`family_wealth.toml:7`) |
| `talents/landed_noble.toml` | `needs` | `{ creation = true, class = "aristocrat" }` | `{ creation = true, talents = ["stipend"] }`, as Father's sword needs Family wealth (`fathers_sword.toml:9`) |

Why this works with no code:
- Everyone has two creation picks (`experience.toml:75`, `creation_talents = 2`). A non-aristocrat
  may spend both on Stipend and Landed noble, as a warrior may on Family wealth and Father's sword
  (`world/character/heirloom_tests.rs:77`).
- The aristocrat keeps Stipend free at level 1: the table still names it, and `class::grant` takes
  a table row without its `needs` (`world/classes/class.rs:64-84`). It is granted before the
  creation picks (`world/mod.rs:1057`, before `take_creation` at `:839`), so Landed noble is open
  to their first pick, as Father's sword is today (`heirloom_tests.rs:142`). A creation pick never
  offers what is held, as with Family wealth (`heirloom_tests.rs:142,145`).
- Chained, so no pick is dead: Landed noble does nothing without Stipend (`stipend.rs:182`).
- Growth and handover read the talent, not the class (`stipend.rs:179-193,213-255`); the servant
  is of the player's race and gender, not class (`stipend.rs:148-160`).

### 2.2 The servant of a picked Stipend

A town helper is placed when its level is made (`world/levels/travel.rs:718`,
`stipend::place_servant`), if the player holds the talent (`stipend.rs:150`). In the campaign the
run starts on the overworld (`campaigns/ascmearc/campaign.toml:9`, `start = "ascmearc"`), and
Cēaptūn is made later, so a picked Stipend already gets its servant. Only a run that starts in
Cēaptūn (the `ceaptun` scenario, as the tests use) makes the town in `World::begin`
(`world/mod.rs:1066`) before the creation picks call `World::learn`, which never places a helper
(`world/character/talent.rs:324-390`). The Merchant's design (#2988 §2.2) adds exactly that line
for a picked Invest; it serves Stipend unchanged. Whichever of the two slices lands first adds it.

### 2.3 What stays the aristocrat's

The aristocrat keeps its top enhancers, as the thief keeps Improved sneak attack and Master thief
(`classes/08-thief.toml:40,43`): Stipend and Family wealth free at level 1 (two creation picks'
worth, so their own picks go to Landed noble or Father's sword), Fencing, Peerless, and the extra
rings (Q2).

## 3. What each player gains

- **Anyone at creation**: a family stipend and its servant in Cēaptūn for one pick; Landed noble
  for a second.
- **The aristocrat**: unchanged.

## 4. Owner rulings

The aristocrat's rulings are recorded under the owner's account as "Owner, 2026-11-13", in the
integrator's words; no verbatim owner line was found for them (searched: issues and PRs on
"aristocrat", "stipend", "ring slots", "nepo"; #1404, #1405, #1408, #1412, #1734, #776, #802).
- #1404 (record): *"Three extra ring slots, aristocrats only. The class fantasy: they are nepo
  babies. … only an aristocrat has; every other class keeps exactly its current slots"*;
  *"The current fencing abilities (Fencing 6, Riposte 18, Peerless 50) stay as they are."*
- #1405 (record): the servant *"Only in an aristocrat's run; no other run has them"*; Stipend *"a
  new class ability of the aristocrat's, from level 1"*. Its comment (record): *"a level-1-only
  talent open only to aristocrats, **Landed noble**"*.
- #697, the owner verbatim: *"add level 1 only talents: family wealth: increase starting gold
  significantly, gives couple of gems."*
- #2791 (record, 2026-12-04): *"go the thief's way (docs/design/thief.md): shared core systems
  anyone can reach (skills, talents, gods, items); a class only enhances them a little"*. #2804's
  own idea: *"Stipend as a Heritage creation pick (as Family wealth is)."*

Q1 A **reverses** #1405's "Only in an aristocrat's run" and "open only to aristocrats"; Q2 B would
reverse #1404's "every other class keeps exactly its current slots". Fencing, Riposte and Peerless
stay as #1404 says.

## 5. Owner choices

**Q1. Stipend and Landed noble.**
- **A. Heritage creation picks for anyone, the aristocrat's free (recommended).** §2. The epic's
  rule and the issue's own idea; the only aristocrat-only mechanic goes, and the class keeps it
  free. Reverses #1405 as quoted.
- B. Keep both the aristocrat's. No change; follows #1405, but the stipend stays a class-only
  mechanic, which the epic asks to remove.

**Q2. The extra ring slots.**
- **A. Keep them the aristocrat's (recommended).** No change. Rings are a shared system; the
  aristocrat wears more of them, an enhancer like Deep pockets in #2988, and anyone may already
  wear a third through Many-fingered. Follows #1404.
- B. Family wealth also opens Extra ring 1: one effect line,
  `{ kind = "opens_slot", slot = "extra_ring_1" }` in `family_wealth.toml` (allowed: the slot is
  class-gated, `content/talent.rs:1639`; read by `has_slot`). The aristocrat is unchanged (they
  hold Family wealth); anyone rich wears a third ring, the same one Many-fingered opens (no
  stacking). Reverses #1404 as quoted. Adds `wiki/src/equipment.md:30` and
  `class-aristocrat.md:15-17` to the slice, and the `aristocrat-equipment` snapshot does not move.

Decided without asking: Fencing and Peerless stay (enhancers, and #1404); no new talent.

## 6. Slice (test-first, Q1 A)

**Red today**, each one thing, in `world/classes/stipend_tests.rs` (its helpers `run` and
`offered_landed`, `:19-49`):
- `a_warrior_is_offered_stipend_at_creation`: `creation_offers(&[])` for `human,male,warrior`
  holds `stipend`. Red: a class talent is never offered.
- `a_warrior_with_stipend_is_offered_landed_noble`: `creation_offers(&["stipend"])` holds
  `landed_noble`. Red: `class = "aristocrat"`.
- `a_warrior_who_picks_stipend_meets_the_servant`: `run("human,male,warrior", &["stipend"])` in
  the `ceaptun` scenario; `servant(&w)` (`:51`) is some. Red: the pick is refused; after the data
  edit, red until the §2.2 line (unless #2988 landed it).

**Stay green**: `an_aristocrat_has_the_stipend_from_level_one_and_no_one_else` (`:72-78`; the
warrior there picks outside Heritage; rename to `..._and_a_warrior_without_it_has_none`),
`an_aristocrat_is_offered_landed_noble`, `a_warrior_is_not_offered_landed_noble` (`:190-198`; now
the chain's other side), `the_aristocrat_is_born_to_family_wealth` (`heirloom_tests.rs:129-150`),
the class table test (`content/class.rs:972-973`), the balance probes `stipend_find*`
(`xtask/src/balance/classes.rs:43`).

**Will move** (regenerate, read the diff): the screen snapshots `chargen-talents-screen`,
`chargen-talents-marked` (`crates/ascmearc/src/ui/screen_snapshots/creation.rs:65,80`: a Stipend
row closes Heritage, later letters shift), `talents-screen`, `talents-screen-story`
(`screen_snapshots/progression.rs:70,107`: a Stipend row; Landed noble's "Needs: to be an
aristocrat" becomes "Needs: Stipend"). **May move**: any kitted start that names no picks, since
Random draws among one more offer (`world/character/creation.rs:181-187,298`), as #697 noted when
Heritage grew; replays record their picks and stay. No golden.

**Data**: `talents/stipend.toml`, `talents/landed_noble.toml` (fields and comments `:1-3`).
Comments only ("an aristocrat's run only", "the aristocrat's"): `rules/stipend.toml:1-3`,
`campaigns/ascmearc/data/creatures/{servant,squire,chambermaid}.toml:1-4`,
`campaigns/ascmearc/data/dialogue/servants.toml:1-2`, `campaigns/ascmearc/data/towns/ceaptun.toml:32`,
`talents/README.toml:180`, `loot_sources.toml:54`, `purses.toml:42`.

**Code**: the §2.2 line if first (as #2988 §2.2 lists it). Comments: `world/classes/stipend.rs:1-3`,
`world/levels/travel.rs:717`, `talent/fortune.rs:15`, the module doc of
`world/classes/stipend_tests.rs:1-5`.

**Language**: Stipend's and Landed noble's descriptions name no class (`stipend.toml:9`,
`landed_noble.toml:8`; fi `assets/lang/fi/data/talent.toml:643,1127`); no en or fi line moves.
`cargo xtask lang --check --strict fi`.

**Wiki**: generated, the aristocrat's level table keeps its Stipend row as a link, and the
`talent-stipend` anchor moves to `talents-origins.md` (`xtask/src/wiki/talents.rs:54,394-404`);
Landed noble's need reads "Stipend". By hand: `class-aristocrat.md:11,25` (repoint `#talent-stipend`
to `talents-origins.md#talent-stipend`), `:36` ("Only a run with Stipend has them"), `:41`
("needs Stipend"; the aristocrat has it); `talents-origins.md` Heritage list, a Stipend and
Landed noble bullet linking `class-aristocrat.md#stipend`; `TERMS.md:409` ("The stipend"). The
generators' "aristocrat's stipend" wording: `xtask/src/wiki/loot_sources.rs:33`,
`xtask/src/wiki/purses.rs:208`. `cargo xtask wiki --check-links`. No `> **Example:**` box names
Stipend.

**Docs**: `docs/dev/progression.md:400-404` (Heritage picks; Landed noble needs Stipend),
`docs/dev/npcs.md:130` (a holder's servant), `docs/dev/saves.md:50`, `docs/dev/magic-items.md:243`
("the stipend"). **Spec**: `spec/12-character.md:173`, "the aristocrat's Stipend" gains "(anyone
may take it at creation)".

Saves are pinned per version: ids unchanged, no shim. A saved aristocrat keeps Stipend by id.

**With the siblings.** `talent.rs`'s one line is shared with #2988 (and the Craftsperson's Patron,
#2805, if it opens). No arm and no generator line to widen.
