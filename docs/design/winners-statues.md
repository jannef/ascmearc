# Ascmearc — The winners' statues on Cēaptūn's square

Design document (2026-12-07) for #2678, **pending the owner's approval** (merging this PR
approves it). Written against `origin/main` at 8935459ec. Nothing here is built.

The owner's direction (2026-12-07): "Caeptun has quite a large central square/street... perhaps
we stick the status there, right into the town? we check 20 or so slots and make sure they do not
interfere with any NPC path". This file answers that and nothing more: where the 20 statues stand,
what fills them, and the check that keeps the town's walkers clear. The issue's other half, the
statues of those who left without the ring, is already built (§6, Q1).

## 1. Summary

The winners stand on **20 pedestals on Cēaptūn's square**, two rows of ten along its north and south
edges. The **mausoleum's machinery** (#2712: `docs/dev/graves.md`) fills them. That machinery
already reads the graveyard file the app keeps across runs, stands the departed on plinths in
row order, cuts their words, and keeps it all out of the state hash. The design adds **one more
kind of plinth**: one that holds the winners (`holds = "victors"`). It also makes Cēaptūn a
burial ground of one level that has only these plinths. No new system, file, or store.

## 2. What is reused

| Reused | Where | For |
|---|---|---|
| The graveyard file's `[[departed]]` records, appended as a run ends by an ending | `crates/ascmearc/src/graveyard.rs` (`remember_departed`, `parse_departed`) | who won: name, race, class, the ending's id |
| `World::set_graveyard(dead, departed)`: the app gives the core what it read, and the core does no I/O | `crates/ascmearc/src/game.rs:205`, `ui/screens.rs:1328`; `world/fixtures/graveyard.rs` | getting the winners into the run |
| `[burial]` on a hand-made level, the chain of one level, plinths filled in row order | `content/burial.rs` (`resolve`, `link_chains`) | the square's pedestals |
| `bury` step 4: the departed on the plinths, each with the n-th epitaph, `{name}` and `{ending}` | `world/fixtures/graves.rs` (`bury`, `departed_words`) | filling the pedestals |
| Buried cells out of the state hash (`LevelState::unburied`, `hash.rs::levels`) | `world/turn/hash.rs` | determinism: replays verify under any graveyard |
| The burial pair check: an empty place and its filled terrain are the same in every rule | `content/burial.rs:293` | a statue changes only what is drawn and read |
| The ending row's `outcome` (`victory`/`loss`) and `record` | `assets/campaigns/ascmearc/data/endings/beorggeat.toml` | which departed are winners, and the words "who {ending}" |
| Look mode reads a grave terrain's words | `perception/truth.rs::epitaph` | what the player reads on a statue |
| The load-time patrol check `validate_route` | `content/level.rs:2114`, called at `:1383` | the NPC check (§5) |

## 3. The slots

The square is the flagstones at x 34..56, y 11..20 of `assets/campaigns/ascmearc/levels/ceaptun.toml`.
Rows 15 and 16 are the main street. The patrols cross the square on rows 10, 12, 19 and 21
(villagers `3`, `1`, `2`, `5`; routes `E56`, `E18`, `E20`, `E58`). The free rows are 11, 13, 14,
17, 18 and 20. The pedestals (`V`) take **every other cell of rows 11 and 20, x 36 to 54**: ten in
each row, symmetric about the well's column (x 45). Each pedestal has an open cell on either side,
so every lane still crosses the square. In the excerpt below (x 32 to 59), `=` marks a cell a
patrol walks; the pedestal cells were checked against the map by script.

```
      3333333344444444445555555555
      2345678901234567890123456789
  9   ..WWWWŧ'ŧWWWW...WWWWW+WWWWW.
 10   ============================   villager 3's walk (E56 W56)
 11   ..::V:V:V:V:V:V:V:V:V:V::...   ten pedestals: (36,11), (38,11), ... (54,11)
 12   T.::1==================::.Td   villager 1's walk (E18 W18)
 13   ..:::::::::::~:::::::::::..*   the well (45,13)
 14   ..:::::::::::::::::::::::..*
 15   ::::::::::::::::::::::::::::   the main street
 16   ::::::::::::::::::::::::::::
 17   ..::::::::::::@::::::::::...   the arrival (46,17)
 18   .T:::::R:::::::::::R:::::...   the braziers
 19   ..:2====================:**.   villager 2's walk (E20 W20)
 20   ..::V:V:V:V:V:V:V:V:V:V::...   ten pedestals: (36,20), (38,20), ... (54,20)
 21   ============================   villager 5's walk (E58 W58)
 22   ##....WWWWWWŧ+ŧWWWWWW...WWWW
```

No pedestal stands on a patrol cell, a door, a creature's cell, a brazier, the well or the arrival.
Fill order is row order: the north row west to east, then the south row.

## 4. What fills a pedestal

**Data** (no code):

| Addition | What |
|---|---|
| `assets/data/terrain/3NN-empty_pedestal.toml` | `walkable = false`, `stone`, glyph `▫`, `burial = "victor_statue"`, **`holds = "victors"`**; the description says the town keeps it for one who carries the ducal ring out of the march |
| `assets/data/terrain/3NN-victor_statue.toml` | `grave = true`, the same rules, glyph `Ω` in a bronze colour (the petrified `statue` and the mausoleum's `departed_statue` are grey) |
| `ceaptun.toml` legend | `"V" = { terrain = "empty_pedestal", ground = "flagstones" }`, 20 cells (§3) |
| `ceaptun.toml` `[burial]` | `chain = "ceaptun"`, `depth = 0` (a chain of one level, so it needs no way down), `victor_epitaphs = [...]` (about six lines; en and fi in the same PR) |

The words, as drafts for the build PR (`{name}`: "Brakka the dwarf warrior"; `{ending}`: the
row's `record`, starting lower case, e.g. "left the Ascmearc over Beorggeat with the ducal
ring."):

- "{name}, who {ending} Cēaptūn remembers."
- "Raised by the town for {name}, who did what the reeve could not."
- "{name}. The march takes many; this one it gave back."

The exile and the slayer of the duke differ through `{ending}`: the exile's record says "the last duke
still behind it".

**Code**, counted:

| Change | Size |
|---|---|
| `Holds::Victors`, a third variant (`content/burial.rs`) | 1 variant |
| `Burial::victor_plinths: Vec<Pos>` and `victor_epitaphs: Vec<String>`; `resolve` sorts the places by `holds`, and its checks gain "a victor plinth needs `victor_epitaphs`" and the roles `name` and `ending` | 2 fields, 2 checks |
| `bury` step 4 runs a second time for `victor_plinths`, keeping rows whose `outcome == Victory` (step 4 keeps `Loss` today) and saying `data_line::victor_epitaph` (`level:<id>.burial.victor_epitaphs.<n>`) | one filter, one key |
| `GraveyardStore::departed` (`graveyard.rs:391`) gives every departed, not only `losses`: the core already sorts them by the row's outcome. The Graveyard screen keeps `losses` | one line |

**More than 20 winners**: the mausoleum stands the oldest first, and those past the last plinth
are not shown. See Q2 for the winners: the recommendation is **the most recent 20**, so a new winner
always sees their statue. That is a `skip(len - 20)` before the fill (the count is
`victor_plinths.len()`, not a number in code).

**Determinism and I/O**: unchanged from the mausoleum. The app reads `graveyard.toml` (or
`localStorage` on the web) and gives the core plain values through `World::set_graveyard`. A run
started fresh, continued, or replayed gets them the same way. The pedestals are the same in every
rule filled or empty, and the buried cells are left out of the hash. So a replay verifies under
any graveyard.

## 5. The NPC check

Town folk move in two ways only: a placed creature walks its legend `route` step by step and
waits when blocked (`world/creatures/ai.rs:727`, `patrol`), and one without a route stands still.
Cēaptūn has no schedules. Shopkeepers keep to posts inside their shops (`[[shop]] post`).

| Check | Proves |
|---|---|
| **`validate_route` at load** (`content/level.rs:2114`, run for every placed creature at `:1383`): a patrol that steps onto terrain that is not `walkable` refuses the level ("patrol from (x,y) leaves walkable terrain at step N") | `empty_pedestal` is `walkable = false`, so a pedestal on any patrol cell fails `Content::load`: the game, the tests and CI. The burial pair check makes the filled statue identical, so no graveyard can change it |
| A new test in `world/campaigns/ceaptun_tests.rs`: flooding over the walkable cells from the arrival reaches every door and every placed creature's cell | that no pedestal cuts off a house, a shop, or someone who stands still (`validate_route` covers only the walkers) |

Tests, in `world/campaigns/ceaptun_statues_tests.rs` (written before the code, one behaviour each,
the winners given through `World::set_graveyard` as `lictun_mausoleum_tests.rs` gives the departed):
twenty pedestals on the square; winners stand in row order; a loss, one of the dead, or an unknown
row never stands there (and a winner never stands in Līctūn's mausoleum); the 21st winner (Q2); the
lines cycle; the hash under any graveyard; a save. The snapshot `ceaptun_start` changes (20 `▫`).

**Homes to edit in the build PR**: `spec/06-content.md` "Saves, permadeath, the graveyard" (the
line "Winners are not shown there" becomes where they are shown), `docs/dev/graves.md` (the third
`holds`, `victor_epitaphs`, the chain `ceaptun`), `docs/dev/campaign.md` (Cēaptūn's square), the
wiki (`wiki/src/ascmearc.md` "Cēaptūn" and "Leaving the march", `saving.md` line 41), `docs/dev/cli.md` if
`--departed` needs a winner's row in its example.

## 6. Statues of the departed

The issue also asks how those who left **without** the ring stand in the mausoleum. That is built:
#2712 (the plinths) and #2759 (Līctūn's mausoleum, 19 plinths, six mocking lines; `docs/dev/graves.md`,
`world/campaigns/lictun_mausoleum_tests.rs`). This design adds nothing to it (Q1).

## 7. Questions for the owner

| | Question | Options | Recommendation |
|---|---|---|---|
| Q1 | Are the statues of the departed (those who left without the ring) still in this issue's scope? | **a.** No: built by #2712 and #2759, and this issue closes with the winners. **b.** Yes: say what is missing from Līctūn's mausoleum | **a** |
| Q2 | Which winners stand once more than 20 have won? | **a.** The most recent 20 (a new winner always sees their statue, the oldest step down). **b.** The first 20 forever, as the mausoleum does (no code; a later winner never stands). **c.** The best 20: the duke slain above the exile, then the most recent (needs the ending's `rank` in the filter) | **a** |
| Q3 | On a fresh install the square shows 20 bare pedestals. Is that acceptable? A pedestal has to block movement whether it is empty or filled, or the hash would depend on the graveyard | **a.** Yes: bare pedestals that "wait for whoever brings the ring out" are a hint of the goal. **b.** Fewer slots (10, the north row only) | **a** |
