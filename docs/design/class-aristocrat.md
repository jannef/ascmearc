# The Aristocrat enhances shared systems (#2804)

Part of #2791. The final design after two rounds: round 1 (this file's earlier version) and round
2 (the PR comment "Round 2 design (fresh context)"), merged by an evaluator and built on the owner's
decision (2026-12-06, verbatim): *"remove riposte and peerless from aristocrat. Do not generalize
stipend."* Written against `origin/main` at 3ce4b3787. Nothing here is built. Paths are under
`assets/data/` and `crates/ascmearc-core/src/` unless given in full.

## Summary

**No new common system of the aristocrat's own.** Round 2's finding holds: the aristocrat's
class-only things are already shared machinery behind a class gate. The owner keeps one gate (the
stipend) and the design removes the other (the ring slots). The class gets thinner:

1. **Riposte and Peerless leave the table** (owner). Riposte stays a Finesse pick for anyone
   (`talents/riposte.toml:4,6`). Peerless is deleted; its effect kind stays, as Bane-eyed oath uses
   it (`talents/oath_bane_eyed.toml:9`).
2. **The stipend stays the aristocrat's, unchanged** (owner): Stipend granted at 1, Landed noble a
   creation pick that needs the class (`talents/landed_noble.toml:9`). No data or code moves.
3. **The extra ring slots lose their class gate.** They become `grown` slots (nobody's until a
   talent opens them, as the third hand and the tail already are, `slots.toml:79,87`), and a new
   granted talent, **Jewelled hands**, opens all three for the aristocrat. Later sources (a god's
   gift, an item) can grant it in data.
4. **Fencing stays** (level 6, Duelist +10): an enhancer of a shared style, and the owner did not name it.

**Machinery removed:** the slot's `class` field and the class plumbing of `has_slot`/`own_slot`.
**Added:** none (no `World::learn` line: nothing new is picked). **Talents:** +1 (Jewelled hands),
−1 (Peerless). Table: 5 rows → 4.

## 1. The two rounds

| | Round 1 | Round 2 |
|---|---|---|
| Common system found | none; Stipend shared | none, and says why: the generalizing is built, only gates are left. Names the town account (§4) |
| Thinner | keeps Fencing, Riposte, Peerless, class rings | removes Fencing, Peerless, the slot class gate |
| Class-only machinery removed | Stipend's gate | Stipend's gate, slot `class` |
| Owner rulings | quotes #1404/#1405 records, says which it reverses | relies on #2791; reverses #1404's fencing record without saying so |
| Balance | **handles it**: a quarter of the gold for others | **misses it**: whole Stipend for anyone, and Landed noble open to any holder (both picks: about 410 gold a level) |
| Errors | none found | "Most characters have one creation pick": everyone has 2 (`experience.toml:75`), the bard 3 (`classes/02-bard.toml:9`). A new `opened` slot field beside `grown`, which means the same (`content/slot.rs:91-94`) |
| Size | data only, one shared line | data, a field rename, one talent |

**Kept:** round 2's diagnosis, its ring ungating and Jewelled hands (with `grown` reused, not a new
field), and its removal of Peerless; the owner's decision settles the stipend (neither round's
sharing) and Riposte. Fencing stays, as round 1 had it.

**Jewelled hands, the pitch.** Good: it turns the engine's only class-gated slot rule into a
talent, so the ring fantasy ("nepo babies", #1404) survives while slots lose their class check, and
any future source grants rings with one data line. It adds no power. Approve.

## 2. The aristocrat after this

| Level | Now (`classes/12-aristocrat.toml:13-19`) | After |
|---|---|---|
| 1 | Family wealth, Stipend | Family wealth, Stipend, **Jewelled hands** (all granted) |
| 6 | Fencing | Fencing (unchanged) |
| 18 | Riposte (a Finesse pick, given) | removed: a pick like anyone's (Dex 13, a melee skill 50, level 12) |
| 50 | Peerless (`critical_confirm` 2) | removed; `talents/peerless.toml` deleted |

Starting package, kit, Landed noble and the stipend's numbers (`rules/stipend.toml:21-22`): unchanged.

## 3. Changes

| File | Now | After |
|---|---|---|
| `classes/12-aristocrat.toml:13-19` | five rows | the table of §2 |
| `talents/peerless.toml` | | deleted |
| `talents/jewelled_hands.toml` | new | `tree = "class"`, `granted`, three `opens_slot` (`extra_ring_1..3`); description names no class |
| `slots.toml:110,118,126,134` | `class = "aristocrat"` | `grown = true`; the comment says Jewelled hands opens them |
| `content/slot.rs:10-12,52-53,88-90,100-103,131-135,150` | the `class` field and its checks | gone; `belongs_to` takes no class; `grown`'s doc names the rings |
| `world/items/body_slots.rs:23-40,73`, `content/talent.rs:1617,1637` | class passed in; `opens_slot` on a class or grown slot | `has_slot`/`own_slot` drop the class; `opens_slot` needs `grown`; `talents/README.toml:177` |

Many-fingered still opens `extra_ring_1` (`profane/many_fingered.toml:10`; `opens` is a set, no stacking).

**Tests (red first):**
- `an_aristocrat_without_jewelled_hands_has_no_extra_ring` (`body_slots`): red, the class gives the slot today.
- `jewelled_hands_opens_three_ring_slots_for_any_class`: red, the warrior is refused the class slot.
- Change: the class-table test (`content/class.rs:966-967`) expects the new lists;
  `class_tests.rs:91-113` (a table-given ordinary talent is held like a pick) uses Family wealth
  instead of Riposte; `peerless_criticals_confirm_more_often` (`class_tests.rs:317`) moves to
  `oath_bane_eyed`, asserting only that confirm rises.
- Snapshots: the `aristocrat-equipment` case should not move (the rings are opened); read the diff.

**Text, wiki, docs:** en + fi for Jewelled hands; Peerless's lines go from `assets/lang/{en,fi}/`.
Wiki: `class-aristocrat.md` (Riposte, Peerless, the rings), `equipment.md:30`, the generated tables
(`cargo xtask wiki`). Spec `spec/12-character.md:173` (the table). `docs/dev/` slot notes if any name
the slot `class` (`cargo xtask docs-check`). Saves pinned per version; no shim.

## 4. For the Merchant evaluation: the town account

Stipend (aristocrat), Invest (merchant, #2988) and Patron (craftsperson, #2805) are three town
helpers keyed by a talent and placed by one function (`world/classes/stipend.rs:15-20`,
`place_servant`/`place_given`); each holds something of the player's in town and hands it over on a
chat. Round 2 asks whether they should be one "account in town". Not designed here; the owner's
"Do not generalize stipend" keeps the stipend the aristocrat's, so a town account, if the Merchant
evaluation wants one, takes the stipend in only as one class-keyed income. A clean-slate design
issue only if it is worth having on Invest and Patron alone.

## 5. Owner rulings

The owner, 2026-12-06 (verbatim, relayed): *"remove riposte and peerless from aristocrat. Do not
generalize stipend."* This supersedes #1404's record "The current fencing abilities (Fencing 6,
Riposte 18, Peerless 50) stay as they are" for Riposte and Peerless. Kept: #1404's record "Three
extra ring slots, aristocrats only" (only the mechanism changes), and #1405's records on the
stipend. #2791 (owner, 2026-12-04): "a class only enhances them a little".

## 6. Owner question

1. **Jewelled hands given only?** Recommended: **yes**, the aristocrat's alone, open to later gifts.
   The alternative (round 1's Q2 B) adds `opens_slot extra_ring_1` to Family wealth, so anyone rich
   wears a third ring; it reverses #1404's "aristocrats only".
