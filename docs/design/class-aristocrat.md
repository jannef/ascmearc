# The Aristocrat enhances shared systems (#2804)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the siblings'
(#2973, #2974, #2977, #2979, #2980, #2983, #2984, #2988, #2989): a class thing the code already
keys to a talent, not to the class, becomes a pickable talent in data, and the class table still
grants it. Written against `origin/main` at 49a3aaf04. Nothing here is built. Paths are under
`assets/data/` and `crates/ascmearc-core/src/` unless given in full.

**Machinery added: none of its own.** It reuses #2988's: the §2.2 line in `World::learn`
(`crates/ascmearc-core/src/world/character/talent.rs`) that calls `stipend::place_given`, and
`place_given`'s visibility widened from `pub(super)` to `pub(in crate::world)`
(`world/classes/stipend.rs:132`, its doc `:15-20,130-131`, the comment at `world/classes/class.rs:117`),
as #2988 §6 lists them; whichever slice lands first adds all of it. The rest is data: two talent
files, and under Q1 D (recommended) the stipend's numbers and one class-table row, with docs, wiki,
tests and one balance probe. **Removed:** under Q1 D, Landed noble as a pick (the aristocrat is
granted it). **No menu arm and no `class_holders` line**: no row is an active
(`git grep -i 'stipend\|peerless\|fencing' ability.rs xtask/src/wiki/abilities.rs` finds nothing).

## 1. What the aristocrat has today

The table is `classes/12-aristocrat.toml:13-19`, five rows; plus three ring slots and one
creation pick. `git grep '"aristocrat"' crates/*/src` finds only tests and a kit joke
(`kit.rs:702`).

| Thing | Today | Verdict |
|---|---|---|
| **Family wealth** (1) | a Heritage creation pick for anyone (`talents/family_wealth.toml:5,7`); the table grants it | shared, no change |
| **Stipend** (1) | `tree = "class"`, `granted` (`talents/stipend.toml:7-8`); effect `stipend`, read class-blind (`world/classes/stipend.rs:182`, `FortuneMods::stipend`); the servant is keyed by the talent id (`campaigns/ascmearc/data/towns/ceaptun.toml:36`, checked at `stipend.rs:150`) | **becomes a Heritage creation pick**, smaller for others (§2, Q1) |
| **Landed noble** | Heritage creation pick, `needs = { creation = true, class = "aristocrat" }` (`talents/landed_noble.toml:9`) | **granted by the table at level 1**, so the aristocrat's stipend stays today's (§2, Q1) |
| **Fencing** (6) | `tree = "class"`, `granted`; `weapon` Duelist +10 (`talents/fencing.toml:4-7`). Duelist is anyone's style (`weapon_skills.toml:390`) | **stays**: an enhancer of a shared style |
| **Riposte** (18) | already a Finesse pick (`talents/riposte.toml:4,6`) | shared, no change |
| **Peerless** (50) | `tree = "class"`, `granted`; `critical_confirm` 2 (`talents/peerless.toml:4-7`); the kind is shared (Bane-eyed oath, `talents/oath_bane_eyed.toml:9`, 3) | **stays**: the capstone enhancer |
| **Extra ring 1-3** | `class = "aristocrat"` on the slot (`slots.toml:110-134`), read by `SlotDef::belongs_to` (`content/slot.rs:102-104`) and `has_slot` (`world/items/body_slots.rs:23-30`). Anyone may get Extra ring 1 from Many-fingered (`profane/many_fingered.toml:10`) | **stays** (Q2) |

So Stipend (with its servant) is the one mechanic only the aristocrat reaches, and Landed noble
the one pick locked by class. The rings are more of a shared system, already open in part.

## 2. The change (Q1 D, recommended)

### 2.1 Data edits

| File | Field | Now | After |
|---|---|---|---|
| `talents/stipend.toml` | `tree` | class | heritage |
| | `granted` | true | dropped (a granted talent is refused as a pick, `crates/ascmearc-core/src/talent.rs:671-672`) |
| | `needs` | none | `{ creation = true }`, as Family wealth (`family_wealth.toml:7`) |
| `rules/stipend.toml:21-22` | `purse.coins` | `10d10+150` (about 205) | `2d10+40` (about 51) |
| | `loot.chance` | 85 | 30 |
| | `loot.finder.rarity` | 100 | 0 |
| `talents/landed_noble.toml:10` | `stipend_more` | `gold = 100, chance = 15, magic = 200` | `gold = 300, chance = 55, magic = 100`: with the new base, exactly today's plain stipend (coins ×4 ≈ 205, chance 85, rarity 100; `stipend.rs:81-87`) |
| | `needs` | `{ creation = true, class = "aristocrat" }` | unchanged: nobody else is offered it |
| `classes/12-aristocrat.toml:13-19` | `abilities` | | `{ level = 1, talent = "landed_noble" }`, as the table grants the Heritage Family wealth |

Why this works with no code:
- Everyone has two creation picks (`experience.toml:75`, `creation_talents = 2`); Stipend costs
  one, as Family wealth does.
- The aristocrat keeps Stipend and Landed noble free at level 1: the table names them, and
  `class::grant` takes a table row without its `needs` (`world/classes/class.rs:64-84`), before the
  creation picks (`world/mod.rs:1057`, before `take_creation` at `:839`). A creation pick never
  offers what is held, as with Family wealth (`heirloom_tests.rs:142,145`).
- The fields are signed sums (`talent/fortune.rs:21,119-123`) added to the rules' own
  (`stipend.rs:81-87`), so the split is numbers only.
- Growth and handover read the talent, not the class (`stipend.rs:179-193,213-255`); the servant
  is of the player's race and gender, not class (`stipend.rs:148-160`).

### 2.2 The servant of a picked Stipend

A town helper is placed when its level is made (`world/levels/travel.rs:718`,
`stipend::place_servant`), if the player holds the talent (`stipend.rs:150`). In the campaign the
run starts on the overworld (`campaigns/ascmearc/campaign.toml:9`, `start = "ascmearc"`), and
Cēaptūn is made later, so a picked Stipend already gets its servant. Only a run that starts in
Cēaptūn (the `ceaptun` scenario, as the tests use) makes the town in `World::begin`
(`world/mod.rs:1068`) before the creation picks call `World::learn`, which never places a helper
(`crates/ascmearc-core/src/world/character/talent.rs:324-390`). The Merchant's design (#2988 §2.2)
adds exactly that line, with `place_given`'s visibility, for a picked Invest; it serves Stipend
unchanged. Whichever of the two slices lands first adds both.

### 2.3 What stays the aristocrat's

The aristocrat keeps its top enhancers, as the thief keeps Improved sneak attack and Master thief
(`classes/08-thief.toml:40,43`): the full stipend (Stipend and Landed noble free at level 1, the
"stronger version" of the epic), Family wealth free, Fencing, Peerless, and the extra rings (Q2).

## 3. What each player gains

- **Anyone at creation**: for one pick, a servant in Cēaptūn and a small family allowance: about
  51 gold a level (about 3,000 over 60 levels, passing Family wealth's 180-450 by about level 4-9)
  and a 30 % plain loot roll kept only if magic, rare, a potion, scroll or gem.
- **The aristocrat**: today's plain stipend, free (no pick spent on it). They lose the option of
  today's richer Landed noble (double gold, a roll every level, magic four times as likely).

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

The stipend's size, #1405's comment (record): *"Gold: plentiful, about 200 gold per level."*,
*"Loot: balanced so roughly 30–50% of level-ups add something."* Q1 D keeps both for the aristocrat.

Q1 A, C and D **reverse** #1405's "Only in an aristocrat's run"; A also its "open only to
aristocrats", and D drops Landed noble as a pick (the aristocrat gets the plentiful one free). Q2 B would
reverse #1404's "every other class keeps exactly its current slots". Fencing, Riposte and Peerless
stay as #1404 says.

## 5. Owner choices

**Q1. Stipend and Landed noble.**
**The cost of sharing it whole.** Today's stipend pays 10d10+150 gold (about 205) at every
level-up to 60, an 85 % loot roll with magic and rare twice as likely, and a find at about 36-38 %
of level-ups (`rules/stipend.toml:21-22`; probe `stipend_find`, `xtask/src/balance/ranges.toml:357-359`):
roughly 12,000 gold and 20-odd finds a run. Family wealth, the other Heritage pick, pays 180-450
once (`family_wealth.toml:9`); kits start with a few gold, chain mail is 250 and plate armour 900
(`objects/chain_mail.toml:11`, `plate_armour.toml:12`). So a whole stipend passes Family wealth by
the second level-up and buys plate by about level 5, for one pick and no gate. It was tuned for a
class with no training in arms (`wiki/src/class-aristocrat.md:9`); for anyone else it would be the
best creation pick by far. Invest, by contrast, is gated at Negotiation 20 and needs gold put in
(#2988).

- A. Stipend whole for anyone; Landed noble needs Stipend (not the class). Two `needs` edits. Too
  strong, as above; reverses #1405 twice.
- B. Keep both the aristocrat's. No change; follows #1405, but the stipend stays a class-only
  mechanic, which the epic asks to remove.
- C. Stipend whole for anyone; Landed noble kept the aristocrat's (unchanged). One file. Keeps one
  class-locked pick (the epic's audit counts them), and the same income problem as A.
- **D. Stipend for anyone, small; the aristocrat's full (recommended).** §2: data only. The shared
  base is a quarter of the gold and a plain 30 % roll; Landed noble, granted by the table at 1,
  lifts the aristocrat to exactly today's plain stipend, so #1405's "plentiful" and "30–50 %" hold
  for them. Anyone may take the servant and an allowance worth about a pick; the class keeps the
  stronger version, the epic's shape. Cost: the richer Landed noble pick goes.
- Not taken: a gate for non-aristocrats (a stat or skill at creation). Nothing in `needs` marks
  "born rich" (a background rolls after the picks, `docs/dev/progression.md:398-399`), and a gate
  still hands the whole income to whoever passes it.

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

## 6. Slice (test-first, Q1 D)

**Red today**, each one thing, in `world/classes/stipend_tests.rs` (its helpers `run` and
`offered_landed`, `:19-49`):
- `a_warrior_is_offered_stipend_at_creation`: `creation_offers(&[])` for `human,male,warrior`
  holds `stipend`. Red: a class talent is never offered.
- `an_aristocrat_holds_landed_noble_from_level_one`: `run("human,male,aristocrat", &[])` holds
  `landed_noble`. Red: it is only a pick.
- `a_warrior_who_picks_stipend_meets_the_servant`: `run("human,male,warrior", &["stipend"])` in
  the `ceaptun` scenario; `servant(&w)` (`:51`) is some. Red: the pick is refused; after the data
  edit, red until the §2.2 line (unless #2988 landed it).

**Stay green**: `an_aristocrat_has_the_stipend_from_level_one_and_no_one_else` (`:72-78`; the
warrior there picks outside Heritage; rename to `..._and_a_warrior_without_it_has_none`),
`a_warrior_is_not_offered_landed_noble` (`:195`), `landed_nobles_gold_percent_raises_the_gold_of_the_same_roll`
(`:175`; it reads the percent from data). **Change**: `an_aristocrat_is_offered_landed_noble`
(`:190`) goes (it is held, never offered); `the_aristocrat_is_born_to_family_wealth`
(`heirloom_tests.rs:128-150`) drops its line `:144`; the class table test
(`content/class.rs:972-973`) gains `landed_noble` at level 1. **Probes**
(`xtask/src/balance/classes.rs:43-48`, `ranges.toml:357-363`): `stipend_find` is the aristocrat's
(today's plain, the owner's 30-50 %); `stipend_find_landed_noble` becomes `stipend_find_picked`, a
warrior with Stipend, no target.

**Will move**: 18 screen snapshots (the review applied the two Heritage edits and ran them;
regenerate and read the diff). The cause is Random creation picks: they draw
`rng.index(offers.len())` over every tree (`world/character/creation.rs:298-312`), so one more offer
reshuffles every UI case with a Random non-aristocrat start; accepted, as at #697.
- A Stipend row in Heritage: `chargen-talents-screen`, `chargen-talents-marked`
  (`crates/ascmearc/src/ui/screen_snapshots/creation.rs:65,80`), `talents-screen`,
  `talents-screen-story` (`screen_snapshots/progression.rs:70,107`).
- Reshuffled picks: `abilities_menu_{war_cry, roundhouse, stunning_strike, stillness, witch, knock,
  silenced, fire_breath}`, `character_attacks_sword_and_shield`, `character_screen_familiar`,
  `level_up_free`, `level_up_talent`, `talents_screen_profane`, `talents_screen_spellcraft`.

Core's snapshots and tests do not move (the review's run); replays record their picks. Q1 D's
table row may also move a case that lists an aristocrat's talents; read the diff. No golden.

**Data**: `talents/stipend.toml`, `talents/landed_noble.toml` (fields and comments `:1-3`),
`rules/stipend.toml:21-22` (and its field notes `:8-19`), `classes/12-aristocrat.toml`.
Comments only ("an aristocrat's run only", "the aristocrat's"): `rules/stipend.toml:1-3`,
`campaigns/ascmearc/data/creatures/{servant,squire,chambermaid}.toml:1-4`,
`campaigns/ascmearc/data/dialogue/servants.toml:1-2`, `campaigns/ascmearc/data/towns/ceaptun.toml:32`,
`talents/README.toml:180`, `loot_sources.toml:54`, `purses.toml:42`.

**Code**: #2988's §2.2 line and `place_given`'s visibility if first (as #2988 §6 lists them). Comments: `world/classes/stipend.rs:1-3`,
`world/levels/travel.rs:717`, `talent/fortune.rs:15`, the module doc of
`world/classes/stipend_tests.rs:1-5`.

**Language**: Stipend's and Landed noble's descriptions name no class (`stipend.toml:9`,
`landed_noble.toml:8`; fi `assets/lang/fi/data/talent.toml:643,1127`); no en or fi line moves.
`cargo xtask lang --check --strict fi`.

**Wiki**: generated, the aristocrat's level table keeps its Stipend row as a link, and the
`talent-stipend` anchor moves to `talents-origins.md` (`xtask/src/wiki/talents.rs:54,394-404`); the
table gains Landed noble at 1. By hand: `class-aristocrat.md:11,25` (repoint `#talent-stipend` to
`talents-origins.md#talent-stipend`), `:25-31` (the numbers: anyone's base, the aristocrat's with
Landed noble), `:36` ("Only a run with Stipend has them"), `:41-43` (Landed noble: the aristocrat's
from level 1); `talents-origins.md` Heritage list, a Stipend bullet linking
`class-aristocrat.md#stipend`; `TERMS.md:409` ("The stipend"). The
generators' "aristocrat's stipend" wording: `xtask/src/wiki/loot_sources.rs:33`,
`xtask/src/wiki/purses.rs:208`. `cargo xtask wiki --check-links`. No `> **Example:**` box names
Stipend.

**Docs**: `docs/dev/progression.md:400-404` (Stipend a Heritage pick; Landed noble the table's),
`docs/dev/balance.md:93` (the probes),
`docs/dev/npcs.md:130` (a holder's servant), `docs/dev/saves.md:50`, `docs/dev/magic-items.md:243`
("the stipend"). **Spec**: `spec/12-character.md:173`, "the aristocrat's Stipend" gains "(anyone
may take it at creation)".

Saves are pinned per version: ids unchanged, no shim. A saved aristocrat keeps Stipend by id.

**With the siblings.** The `World::learn` line and `place_given`'s visibility are shared with #2988 (and the Craftsperson's Patron,
#2805, if it opens). No arm and no generator line to widen.
