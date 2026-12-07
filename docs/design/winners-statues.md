# Ascmearc — The winners' statues on Cēaptūn's square, and the reeve's cellars

Design document (2026-12-07) for #2678, **pending the owner's approval** (merging this PR
approves it). Written against `origin/main` at 8935459ec. Nothing here is built.

The owner's direction (2026-12-07), in their words:

- "Caeptun has quite a large central square/street... perhaps we stick the status there, right
  into the town? we check 20 or so slots and make sure they do not interfere with any NPC path".
- "the overflow: perhaps we have a cellar under Reeve Leofric's house. (just cellar layer under
  the city chunk). Put overflwo there. Then if the overflow fills, make more cellar levels under
  the city much like mausoleum. Perhaps up to 5 levels or something."

This file answers those and nothing more: where the statues stand, what fills them, where the
overflow goes, and the check that keeps the town's walkers clear. The issue's other half, the
statues of those who left without the ring, is already built (§7, Q1).

## 1. Summary

The winners stand on **20 pedestals on Cēaptūn's square**, two rows of ten along its north and
south edges. When the square is full, a way down opens in **Reeve Leofric's house** to **the
reeve's cellars**: up to **five cellar levels**, one under the other, each with **30 pedestals**.
That makes **170 statues** in all.

The **burial chain** fills all of this. Līctūn's churchyard and crypts already use it
(`docs/dev/graves.md`), and the mausoleum's plinths too (#2712). It reads the graveyard file the
app keeps across runs, stands the departed on plinths in row order, opens a level's way down when
the level is full, links the next level of the chain, and keeps it all out of the state hash.
Cēaptūn becomes the top of a chain called `ceaptun`, and the cellars are its levels 1 to 5.

The design adds **one more kind of plinth**: one that holds the winners (`holds = "victors"`). It
also lets that kind open a way down. No new system, file format, or store.

## 2. What is reused

| Reused | Where | For |
|---|---|---|
| The graveyard file's `[[departed]]` records, appended as a run ends by an ending | `crates/ascmearc/src/graveyard.rs` (`remember_departed`, `parse_departed`) | who won: name, race, class, the ending's id |
| `World::set_graveyard(dead, departed)`: the app gives the core what it read, and the core does no I/O | `crates/ascmearc/src/game.rs:205`, `ui/screens.rs:1328`; `world/fixtures/graveyard.rs` | getting the winners into the run |
| `[burial]` with `chain` and `depth`; the chain found from the files and linked by `link_chains`; places filled in row order across the chain (`Content::burial_of` gives the count above) | `content/burial.rs` | the square and the cellars as one chain |
| The way down, `burial_stairs`: plain ground until the level is full, then stairs to the next level of the chain. The deepest level's never opens. Līctūn's yard (an outdoor surface level) has one (`lictun.toml`, `v`) | `content/burial.rs`, `world/fixtures/graves.rs` (`bury`, step 5) | the trapdoor in the reeve's house, and each cellar's way down |
| `bury` step 4: the departed on the plinths, each with the n-th epitaph, `{name}` and `{ending}` | `world/fixtures/graves.rs` (`bury`, `departed_words`) | filling the pedestals |
| Buried cells and opened stairs out of the state hash (`LevelState::unburied`, `hash.rs::levels`) | `world/turn/hash.rs` | determinism: replays verify under any graveyard |
| The burial pair check: an empty place and its filled terrain are the same in every rule | `content/burial.rs:293` | a statue changes only what is drawn and read |
| The ending row's `outcome` (`victory`/`loss`) and `record` | `assets/campaigns/ascmearc/data/endings/beorggeat.toml` | which departed are winners, and the words "who {ending}" |
| Look mode reads a grave terrain's words | `perception/truth.rs::epitaph` | what the player reads on a statue |
| The load-time patrol check `validate_route` | `content/level.rs:2114`, called at `:1383` | the NPC check (§6) |
| The crypts' conventions: no danger, no creatures, candles and a faint `ambient`, statue places | `docs/dev/graves.md` "Writing a burial level" | how a cellar is built |

## 3. The square's 20 pedestals

The square is the flagstones at x 34..56, y 11..20 of `assets/campaigns/ascmearc/levels/ceaptun.toml`.
Rows 15 and 16 are the main street. The patrols cross the square on rows 10, 12, 19 and 21
(villagers `3`, `1`, `2`, `5`; routes `E56`, `E18`, `E20`, `E58`). The free rows are 11, 13, 14,
17, 18 and 20. The pedestals (`V`) take **every other cell of rows 11 and 20, x 36 to 54**: ten in
each row, symmetric about the well's column (x 45). Each pedestal has an open cell on either side,
so every lane still crosses the square. In the excerpt below (x 32 to 59), `=` marks a cell a
patrol walks. The pedestal cells were checked against the map by a script.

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

## 4. The reeve's cellars

**The way in.** Leofric's house is the room at x 57..63, y 23..27, with its door at (60, 22) and
Leofric at (60, 26). He has no route, so he stands. The way down is its south-east corner,
**(63, 27)**: `"v" = { terrain = "plank_floor", burial_stairs = "stairs_down" }`, the same mark as
Līctūn's yard. It is plank floor until the cellars are needed, then stairs down.

**The levels.** `assets/campaigns/ascmearc/levels/ceaptun_cellar_01.toml` to `_05.toml`, named
"The reeve's cellar N". Each has `[burial] chain = "ceaptun"`, `depth = N`, stairs up `to` the
level above (cellar 1's to `ceaptun`), a way down (`burial_stairs`) except on the fifth, and
**30 pedestals** (`empty_pedestal`, §5). The crypts hold 10 to 40 places, so 30 is in that range.
They follow the crypts' conventions: no danger, no creatures, a few candles, each level with its
own shape (the reeve's stores, the old tithe barn's undercroft, a well cellar, ...). The levels
are the owner's to review, as the crypts are.

**The cap is data.** A chain is as long as its files (`link_chains`), so the five files are the
cap. A sixth cellar is one more file, and no number in code changes.

**Where they lie in the seamless world.** The approved plan puts Cēaptūn in the surface chunk
(18, 28, 0) (`assets/campaigns/ascmearc/data/world.toml`). It puts Līctūn's crypts "under the
churchyard", in the chunks (19, 32, 1..20) (`docs/design/continuous-world.md` §4, the placement
table). The cellars are placed the same way: **(18, 28, 1..5)**, one level per chunk, straight
under the town. Nothing else is planned under Cēaptūn. Until the underground goes live (U3),
they are dense levels reached by their stairs, as the crypts are today. The continuous-world
design's table gains one row when this is built: "The reeve's five cellars, a chain | (18, 28, 1..5)
| under the town".

**A cellar exists only once it holds a statue.** This is cheap. A level's way down stays plain
floor until its pedestals overflow, so cellar N is reachable only once at least one winner stands
in it. The level is still in the content and the world, as every crypt is. In the seamless world,
digging sideways at depth 1 to 5 could reach a cellar early. The player would then find empty
pedestals and no stairs up, the same as at a crypt today. Making the chunk truly absent until
needed would be new machinery, and the design does not add it.

**Order** (Q2). Recommended: **the newest winners on the square, the older ones pushed down**.
The chain is filled from the most recent winner. The 20 newest stand on the square, the next 30 in
cellar 1, and so on. A new winner always sees their statue in town, and the oldest move one place
down on each new win. The other order, first come first placed, is what the mausoleum does: the
first 20 winners keep the square forever, and later ones go below.

**Past five full cellars** (170 winners). The fifth cellar has no way down, and the winners past
its last pedestal are not shown. The burial chain already works this way ("those past the last
plinth unshown", `docs/dev/graves.md`). With the recommended order, the ones not shown are the
oldest. With first come first placed, they would be the newest, and a new win would show nowhere.
That is the main reason for the recommendation.

## 5. What changes

**Data**:

| Addition | What |
|---|---|
| `assets/data/terrain/3NN-empty_pedestal.toml` | `walkable = false`, `stone`, glyph `▫`, `burial = "victor_statue"`, **`holds = "victors"`**; the description says the town keeps it for one who carries the ducal ring out of the march |
| `assets/data/terrain/3NN-victor_statue.toml` | `grave = true`, the same rules, glyph `Ω` in a bronze colour (the petrified `statue` and the mausoleum's `departed_statue` are grey) |
| `ceaptun.toml` | legend `"V" = { terrain = "empty_pedestal", ground = "flagstones" }` on the 20 cells of §3; `"v"`, the way down (§4); `[burial] chain = "ceaptun"`, `depth = 0`, `victor_epitaphs = [...]` |
| `ceaptun_cellar_01.toml` .. `_05.toml` | five hand-made cellar levels (§4), each with its `victor_epitaphs` |
| `assets/lang/en`, `assets/lang/fi` | the levels' names and arrival lines, the epitaphs, the two terrains' words |

Drafts of the words, for the build PR (`{name}`: "Brakka the dwarf warrior"; `{ending}`: the
row's `record`, starting lower case, e.g. "left the Ascmearc over Beorggeat with the ducal
ring."):

- "{name}, who {ending} Cēaptūn remembers."
- "Raised by the town for {name}, who did what the reeve could not."
- "{name}. The march takes many; this one it gave back."

The exile and the slayer of the duke differ through `{ending}`: the exile's record says "the last
duke still behind it".

**Code**, counted:

| Change | Size |
|---|---|
| `Holds::Victors`, a third variant (`content/burial.rs`) | 1 variant |
| `Burial::victor_plinths: Vec<Pos>` and `victor_epitaphs: Vec<String>`; `resolve` sorts the places by `holds` | 2 fields |
| Load checks: a victor pedestal needs `victor_epitaphs`, with the roles `name` and `ending`; **a level holds the fallen or the victors, not both**, so that one rule opens its way down | 2 checks |
| `Content::burial_of` also gives the victor pedestals of the levels above (it gives the places and plinths above today) | 1 count |
| `bury` step 4 runs a second time for `victor_plinths`. It keeps the rows whose `outcome == Victory` (step 4 keeps `Loss` today), takes them **most recent first** (Q2; the losses stay oldest first), and says `data_line::victor_epitaph` (`level:<id>.burial.victor_epitaphs.<n>`) | one filter, one order, one key |
| `bury` step 5 on a victors' level: the way down opens when the winners **outnumber** the pedestals down to this level (`>`). The fallen open it when they fill their places (`>=`, unchanged). With `>`, a cellar opens only when someone will stand in it (§4) | one condition |
| `GraveyardStore::departed` (`graveyard.rs:391`) gives every departed, not only `losses`. The core already sorts them by the row's outcome. The Graveyard screen keeps `losses` | one line |

**Determinism and I/O**: unchanged from the mausoleum and the crypts. The app reads
`graveyard.toml` (or `localStorage` on the web) and gives the core plain values through
`World::set_graveyard`. A run that is started fresh, continued, or replayed gets them the same way.
The pedestals are the same in every rule, filled or empty. The buried cells and the opened way
down are left out of the hash. So a replay verifies under any graveyard, unless it takes an opened
way down, as with Līctūn today (`docs/dev/graves.md` "Out of the state hash").

## 6. The NPC check

Town folk move in two ways only. A placed creature walks its legend `route` step by step and waits
when blocked (`world/creatures/ai.rs:727`, `patrol`). One without a route stands still. Cēaptūn
has no schedules. Shopkeepers keep to posts inside their shops (`[[shop]] post`).

| Check | Proves |
|---|---|
| **`validate_route` at load** (`content/level.rs:2114`, run for every placed creature at `:1383`): a patrol that steps onto terrain that is not `walkable` refuses the level ("patrol from (x,y) leaves walkable terrain at step N") | `empty_pedestal` is `walkable = false`, so a pedestal on any patrol cell fails `Content::load`. That covers the game, the tests and CI. The burial pair check makes the filled statue identical, so no graveyard can change it |
| A new test in `world/campaigns/ceaptun_tests.rs`: a flood over the walkable cells from the arrival reaches every door, every placed creature's cell, and the way down | that no pedestal cuts off a house, a shop, the reeve's trapdoor, or someone who stands still (`validate_route` covers only the walkers) |

Tests, in `world/campaigns/ceaptun_statues_tests.rs`, written before the code. Each tests one
behaviour, and the winners are given through `World::set_graveyard`, as
`lictun_mausoleum_tests.rs` gives the departed:

- twenty pedestals on the square, thirty in each cellar;
- the newest winner on the first pedestal;
- a loss, one of the dead, or an unknown row never stands there, and a winner never stands in Līctūn's mausoleum;
- the way down shut at exactly 20 winners and open at 21, and the same for each cellar;
- the 21st winner in cellar 1, reached by `travel`;
- past the fifth cellar the oldest are not shown, and its way down never opens;
- the lines cycle;
- the hash under any graveyard;
- a save.

The snapshot `ceaptun_start` changes (20 `▫`).

**Homes to edit in the build PR**:

- `spec/06-content.md` "Saves, permadeath, the graveyard": the line "Winners are not shown there" becomes where they are shown;
- `docs/dev/graves.md`: the third `holds`, `victor_epitaphs`, the chain `ceaptun`, the victors' way down;
- `docs/dev/campaign.md`: Cēaptūn's square and the cellars;
- `docs/design/continuous-world.md`: the cellars' row in the placement table;
- the wiki: `wiki/src/ascmearc.md` "Cēaptūn" and "Leaving the march", and `saving.md` line 41;
- `docs/dev/cli.md`, if `--departed` needs a winner's row in its example.

**Slices**: two PRs. **W1** the square: the terrains, the code, Cēaptūn's `[burial]`, the
pedestals, the way down (it never opens while the chain has one level), and the tests above for
the square. **W2** the five cellars: the level files, their words in en and fi, and the overflow
tests.

## 7. Statues of the departed

The issue also asks how those who left **without** the ring stand in the mausoleum. That is built:
#2712 (the plinths) and #2759 (Līctūn's mausoleum, 19 plinths, six mocking lines; `docs/dev/graves.md`,
`world/campaigns/lictun_mausoleum_tests.rs`). This design adds nothing to it (Q1).

## 8. Questions for the owner

| | Question | Options | Recommendation |
|---|---|---|---|
| Q1 | Are the statues of the departed (those who left without the ring) still in this issue's scope? | **a.** No: they were built by #2712 and #2759, and this issue closes with the winners. **b.** Yes: say what is missing from Līctūn's mausoleum | **a** |
| Q2 | In what order do the winners fill the square and the cellars? | **a.** Newest on the square, older ones pushed down into the cellars; past 170 the oldest are not shown. **b.** First come, first placed, as the mausoleum: the first 20 keep the square, later ones go below, and past 170 a new winner is not shown at all | **a** |
| Q3 | On a fresh install the square shows 20 bare pedestals. Is that acceptable? A pedestal has to block movement whether it is empty or filled, or the hash would depend on the graveyard | **a.** Yes: bare pedestals that "wait for whoever brings the ring out" are a hint of the goal. **b.** Fewer on the square (10, the north row only), and the overflow goes to the cellars sooner | **a** |
