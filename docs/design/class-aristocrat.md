# The Aristocrat: a hollow nepo baby (#2804)

**Approved by the owner, 2026-12-06.**

Part of #2791. Final, after two design rounds and the owner's decisions. Written against
`origin/main` at 3ce4b3787. Nothing here is built. Paths are under `assets/data/` and
`crates/ascmearc-core/src/` unless given in full.

The owner, 2026-12-06 (verbatim): *"remove riposte and peerless from aristocrat. Do not generalize
stipend."* Then: *"don't create jewelled hands talent. jsut keep their unique gimmick. actually even
take fencing away from them.. basically we want nothing from aristocrats generalized. just a hollow
nepobaby (that is probably the best class because it carries so many extra stat sticks)"*.

## Summary

**Nothing is generalized, and no new system or talent is added.** The aristocrat is deliberately
hollow. Its strength is its unique gimmick, the three class-locked extra ring slots
(`slots.toml:110-134`, read by `content/slot.rs:102-103` and `world/items/body_slots.rs:23-30`), plus
the stipend. Both stay exactly as they are. The class table loses three rows:

| Level | Now (`classes/12-aristocrat.toml:13-19`) | After |
|---|---|---|
| 1 | Family wealth, Stipend | unchanged |
| 6 | Fencing (`weapon` Duelist +10) | removed; `talents/fencing.toml` deleted |
| 18 | Riposte (given) | removed; stays a Finesse pick for anyone (`talents/riposte.toml:4,6`) |
| 50 | Peerless (`critical_confirm` 2) | removed; `talents/peerless.toml` deleted |

The other things stay unchanged: Landed noble (a creation pick that needs the class,
`talents/landed_noble.toml:9`), the stipend's numbers (`rules/stipend.toml:21-22`), the starting
package (`styles = { duelist = 10 }`, kit), and the ring slots. No effect kind dies: Stylist uses
`weapon` with a `value` (`talents/stylist.toml:8`), and Bane-eyed oath uses `critical_confirm`
(`talents/oath_bane_eyed.toml:9`). No code changes.

## Slice (data and its tests; test-first exempt: content)

| Area | Change |
|---|---|
| Data | `classes/12-aristocrat.toml:16-18` (three rows go); delete `talents/fencing.toml`, `talents/peerless.toml`; the example in `classes/README.toml:112` names another talent; the "Fencing" in `weapon_abilities/README.toml:12` goes |
| Tests | `content/class.rs:964-969`: the lists lose `fencing`, `riposte` and `peerless`, and the bad-id case at `:969` replaces another id. `world/classes/class_tests.rs:91-113` (a table-given ordinary talent is held like a pick) uses Family wealth instead of Riposte and drops `fencing`. `:340-350` gives `stylist` instead of `fencing`. `:317` `peerless_criticals_confirm_more_often` gives `oath_bane_eyed` and asserts only that confirm rises |
| Snapshots | Any screen case of an aristocrat above level 6 that lists talents or attacks (Duelist +10 gone); regenerate and read the diff. Core snapshots and replays: none expected. No golden |
| Code comments | `content/class.rs:108`, `world/classes/class.rs:112`, `talent/offence.rs:58`, `world/combat/weapon_ability.rs:66` name Fencing as an example: use Stylist or Gain |
| en + fi | en text is in the deleted data files. fi: delete `[fencing]` and `[peerless]` in `assets/lang/fi/data/talent.toml:419-420,850-851` and `fencing`, `peerless` in `assets/lang/fi/lexicon/talent.toml:122,239`. Riposte's lines stay. `cargo xtask lang --check --strict fi` |
| Wiki | Generated: the aristocrat's level table (`cargo xtask wiki`). By hand: `wiki/src/class-aristocrat.md` (the rings and the stipend stay; nothing there names the three), `wiki/src/classes.md:75` ("You gain Fencing." becomes another example). `cargo xtask wiki --check-links` |
| Docs, spec | `docs/dev/progression.md:16,265`, `docs/dev/weapon-abilities.md:48`, `docs/dev/magic-items.md:827` (Peerless named); `spec/12-character.md:173` (the table). `cargo xtask docs-check` |

Saves are pinned per version, so no shim is needed. A saved aristocrat that holds Fencing or Peerless is from an older version.

## For the Merchant evaluation

Round 2 noted that Stipend, Invest (#2988) and Patron (#2805) are three talent-keyed town helpers.
One function places all three (`world/classes/stipend.rs:15-20`), and round 2 asked whether they
should be one "account in town". The stipend stays the aristocrat's ("Do not generalize stipend"),
so a town account, if one is wanted, stands on Invest and Patron alone.

## Owner questions

None: the owner has decided everything.
