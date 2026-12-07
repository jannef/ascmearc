# Ascmearc — The winners' statues on Cēaptūn's square, and the reeve's cellars

Design document (2026-12-07) for #2678, **approved by the owner** (merging this PR approves
it). Written against `origin/main` at 8935459ec. Nothing here is built.

The owner's direction (2026-12-07), in their words:

- "Caeptun has quite a large central square/street... perhaps we stick the status there, right
  into the town? we check 20 or so slots and make sure they do not interfere with any NPC path".
- "the overflow: perhaps we have a cellar under Reeve Leofric's house. (just cellar layer under
  the city chunk). Put overflwo there. Then if the overflow fills, make more cellar levels under
  the city much like mausoleum. Perhaps up to 5 levels or something."
- On this PR: "statues of departed stay in the graveayrd."; "first winner should stay on the most
  prestigeous location forever"; "sure, pedestals are fine"; "the first winnder is special. 21 is
  fine".

This file answers those and nothing more: where the statues stand, what fills them, where the
overflow goes, and the check that keeps the town's walkers clear.

## 0. Out of scope: the departed

**The departed stay in the graveyard** (the owner, above). Those who left without the ring keep
their statues in Līctūn's mausoleum (#2712, #2759; `docs/dev/graves.md`), and the Graveyard
screen keeps listing them. This design changes nothing there. It is about the winners only.

## 1. Summary

The winners stand on **21 pedestals on Cēaptūn's square**. **The first winner ever** stands
forever on the **square's head pedestal, (45, 11)**, on the square's axis behind the well (§3).
The other 20 pedestals hold **the highest scores** (§4). They are in two rows, along the square's north
and south edges.

Lower scores go down into **the reeve's cellars**, under Reeve Leofric's house. There are
up to **five cellar levels**, one under the other, each with **30 pedestals**. That makes **171
statues** in all. Past that, the lowest scores are not shown (§4 "Past five full cellars"), but
the first winner always is.

The **burial chain** places all of this. Līctūn's churchyard and crypts already use it
(`docs/dev/graves.md`), and the mausoleum's plinths too (#2712). It reads the graveyard file the
app keeps across runs, stands the departed on plinths in row order, and opens a level's way down
when the level is full. It links the next level of the chain and keeps it all out of the state
hash. Cēaptūn becomes the top of a chain called `ceaptun`, and the cellars are its levels 1 to 5.

The design adds:

- **one more kind of plinth**, one that holds the winners (`holds = "victors"`);
- a legend mark that pins the first winner to one pedestal;
- a roofed way down;
- a way down that the winners open.

No new system, file format, or store.

## 2. What is reused

| Reused | Where | For |
|---|---|---|
| The graveyard file's `[[departed]]` records, appended as a run ends by an ending | `crates/ascmearc/src/graveyard.rs` (`remember_departed`, `parse_departed`) | who won: name, race, class, the ending's id |
| `World::set_graveyard(dead, departed)`: the app gives the core what it read, and the core does no I/O | `crates/ascmearc/src/game.rs:205`, `ui/screens.rs:1328`; `world/fixtures/graveyard.rs` | getting the winners into the run |
| `[burial]` with `chain` and `depth`; the chain found from the files and linked by `link_chains`; places filled in row order across the chain (`Content::burial_of` gives the count above) | `content/burial.rs` | the square and the cellars as one chain |
| The way down, `burial_stairs`: plain ground until the level is full, then stairs to the next level of the chain. The deepest level's never opens. Līctūn's yard has one (`lictun.toml:95`, `v`) | `content/burial.rs`, `world/fixtures/graves.rs` (`bury`, step 5) | the trapdoor in the reeve's house, and each cellar's way down |
| `bury` step 4: the departed on the plinths, each with the n-th line of the level's `departed_epitaphs` (roles `{name}`, `{ending}`) | `world/fixtures/graves.rs` (`bury`, `departed_words`); `DEPARTED_EPITAPH_ROLES`, `content/burial.rs:32` | filling the pedestals and their words |
| Buried cells and opened stairs out of the state hash (`LevelState::unburied`, `hash.rs::levels`) | `world/turn/hash.rs` | determinism: replays verify under any graveyard |
| The burial pair check: an empty place and its filled terrain are the same in every rule | `content/burial.rs:293` | a statue changes only what is drawn and read |
| The ending row's `outcome` (`victory`/`loss`) and `record` | `assets/campaigns/ascmearc/data/endings/beorggeat.toml` | which departed are winners, and the words "who {ending}" |
| Look mode reads a grave terrain's words | `perception/truth.rs::epitaph` | what the player reads on a statue |
| The load-time patrol check `validate_route` | `content/level.rs:2114`, called at `:1383` | the NPC check (§6) |
| The crypts' conventions: no danger, no creatures, candles and a faint `ambient`, statue places | `docs/dev/graves.md` "Writing a burial level" | how a cellar is built |

## 3. The square's 21 pedestals

The square is the flagstones at x 34..56, y 11..20 of `assets/campaigns/ascmearc/levels/ceaptun.toml`.
Rows 15 and 16 are the main street. The patrols cross the square on rows 10, 12, 19 and 21
(villagers `3`, `1`, `2`, `5`; routes `E56`, `E18`, `E20`, `E58`). The free rows are 11, 13, 14,
17, 18 and 20.

The pedestals take every other cell of two rows:

- **The north row, y 11**: x 35, 37, ... 55. That is eleven, with the head pedestal (`F`) at
  **(45, 11)**.
- **The south row, y 20**: x 36, 38, ... 54. That is ten (`V`).

Each row is symmetric about x 45. Each pedestal has an open cell on either side, so every lane
still crosses the square.

In the excerpt below (x 32 to 59), `=` marks a cell a patrol walks. The pedestal cells were
checked against the map by a script: none is on a patrol cell (start cells included), a door, a
creature, a brazier, the well or the arrival.

```
      3333333344444444445555555555
      2345678901234567890123456789
  9   ..WWWWŧ'ŧWWWW...WWWWW+WWWWW.
 10   ============================   villager 3's walk (E56 W56)
 11   ..:V:V:V:V:V:F:V:V:V:V:V:...   the head pedestal F (45,11); ten more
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
 22   ##....WWWWWWŧ+ŧWWWWWW...WWWW   the Gæsthūs door (45,22)
```

**Why (45, 11) is the most prestigious place.** The square's one axis is the column x 45:

- the Gæsthūs door (45, 22) opens onto it;
- the well (45, 13) stands on it;
- the player arrives one cell beside it, at (46, 17).

(45, 11) is the cell where that axis meets the square's north edge, between the smithy (its door
at (39, 9)) and the private house (its door at (53, 9)). It is the only pedestal on the axis. It
is seen straight up the square from the arrival and from the inn's door, with the well in front of
it.

The Mynster is not on the square: its door is at (26, 22), west of it. So no pedestal can face
the temple.

## 4. The reeve's cellars

**The way in.** Leofric's house is the room at x 57..63, y 23..27, with its door at (60, 22) and
Leofric at (60, 26). He has no route, so he stands. The way down is its south-east corner,
**(63, 27)**: `"v" = { terrain = "plank_floor", burial_stairs = "cellar_stairs" }`, the same mark
as Līctūn's yard. It is plank floor until the cellars are needed. Then it becomes `cellar_stairs`,
a new roofed stairs-down terrain (§5). Today's `stairs_down` is not roofed, and it would open a
hole in the roof to rain and sky.

**The levels.** `assets/campaigns/ascmearc/levels/ceaptun_cellar_01.toml` to `_05.toml`, named
"The reeve's cellar N". Each has:

- `[burial] chain = "ceaptun"`, `depth = N`;
- stairs up `to` the level above (cellar 1's to `ceaptun`);
- a way down (`burial_stairs`), except on the fifth;
- **30 pedestals** (`empty_pedestal`, §5). The crypts hold 10 to 40 places, so 30 is in that range.

They follow the crypts' conventions: no danger, no creatures, a few candles, and each level its
own shape (the reeve's stores, the old tithe barn's undercroft, a well cellar, ...). The levels
are the owner's to review, as the crypts are.

**The cap is data.** A chain is as long as its files (`link_chains`), so the five files are the
cap. A sixth cellar is one more file, and no number in code changes.

**Where they lie in the seamless world.** The approved plan puts Cēaptūn in the surface chunk
(18, 28, 0) (`assets/campaigns/ascmearc/data/world.toml`). It puts Līctūn's crypts "under the
churchyard", in the chunks (19, 32, 1..20) (`docs/design/continuous-world.md` §4, the placement
table). The cellars are placed the same way: **(18, 28, 1..5)**, one level per chunk, straight
under the town. Nothing else is planned under Cēaptūn. Until the underground goes live (U3),
they are dense levels reached by their stairs, as the crypts are today. When this is built, the
continuous-world design's table gains one row: "The reeve's five cellars, a chain | (18, 28, 1..5)
| under the town".

**A cellar exists only once it holds a statue.** This is cheap. A level's way down stays plain
floor until its pedestals overflow, so cellar N is reachable only once at least one winner stands
in it. The level is still in the content and the world, as every crypt is. In the seamless world,
digging sideways at depth 1 to 5 could reach a cellar early. The player would find empty pedestals
there, as at a crypt today. Making the chunk truly absent until it is needed would be new
machinery, and this design does not add it.

**The order** (the owner, 2026-12-07: "first winner should stay on the most prestigeous location
forever"; later the same day: "for the winner statues: highest scores survice, and the first
winner -- in case space runs out", and "first winner stays on the special pedastal, others are
sorted by winning score"). The score is `docs/design/graveyard-score.md`'s, built by #3238:

| Pedestal | Holds |
|---|---|
| The head pedestal (45, 11) | **the first winner ever**, forever, whatever their score |
| The other 20 on the square, in row order | the 20 highest scores of the other winners, the highest first |
| Cellar 1, then 2, ... 5, in row order | the next highest, 30 a level |

- **A record with no score** (written before the score; "—" in `graveyard-score.md` §6) ranks
  below every scored one.
- **Ties** (equal scores, or both without one): the **oldest first**.

A new win stands where its score ranks, and every lower statue moves one place down the chain. A
winner whose score is not among the 20 best stands in a cellar, not on the square.

**Past five full cellars** (171 winners): the fifth cellar has no way down, so not every winner
can stand. The winners past its last pedestal are not shown, as in any burial chain ("those past
the last plinth unshown", `docs/dev/graves.md`). They are always the **lowest scores**, **never
the first**, who keeps the head pedestal.

**Only the first is pinned** (the owner: "the first winnder is special."). Plain first come,
first placed, where the first 21 would keep the square forever, was the other reading, and it
was not chosen. Before the score, this design placed the others newest first (#3219); the owner's
later ruling above sorts them by score.

## 5. What changes

**Data**:

| Addition | What |
|---|---|
| `assets/data/terrain/3NN-empty_pedestal.toml` | `walkable = false`, `stone`, glyph `▫`, `burial = "victor_statue"`, **`holds = "victors"`**; the description says the town keeps it for one who carries the ducal ring out of the march |
| `assets/data/terrain/3NN-victor_statue.toml` | `grave = true`, the same rules, glyph `Ω` in a bronze colour (the petrified `statue` and the mausoleum's `departed_statue` are grey) |
| `assets/data/terrain/0NN-cellar_stairs.toml` | `stairs = "down"`, `roofed = true`, `height = 2`, plank look: the roofed way down. `plank_floor` (`960-plank_floor.toml`) is roofed with height 2; `stairs_down` (`090-stairs_down.toml`) is neither. No roofed stairs-down terrain exists today |
| `ceaptun.toml` | the legend gets `"V" = { terrain = "empty_pedestal", ground = "flagstones" }` on 20 cells and `"F" = { terrain = "empty_pedestal", ground = "flagstones", first = true }` on (45, 11) (§3); `"v"`, the way down (§4); `[burial] chain = "ceaptun"`, `depth = 0`, `departed_epitaphs = [...]` |
| `ceaptun_cellar_01.toml` .. `_05.toml` | five hand-made cellar levels (§4), each with its `departed_epitaphs` |
| `assets/lang/en`, `assets/lang/fi` | the levels' names and arrival lines, the lines, and the three terrains' words |

The words reuse **`departed_epitaphs`**. It has the same roles (`DEPARTED_EPITAPH_ROLES`: `name`,
`ending`) and the same key (`level:<id>.burial.departed_epitaphs.<n>`), and it serves whichever
kind the level's plinths hold. This needs the rule "one plinth kind per level" (§5 "Code").
Līctūn's plinths all hold the departed, and Cēaptūn's and the cellars' all hold the victors.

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
| `Burial::victor_plinths: Vec<Pos>` and `first_plinth: Option<Pos>`; `resolve` sorts the places by `holds`; the legend's `first = true` | 2 fields, 1 legend key |
| Load checks, new: a level's plinths hold one kind (departed or victors); a level with victor pedestals has no places for the fallen; `first` only on a victor pedestal, at most one per chain, on depth 0 | 3 checks |
| Load checks, widened: "`[burial]`: no place for the dead" and the "needs a `[burial]` table" branch count `victor_plinths` (today they count only `places` and `plinths`, `content/burial.rs:150-165`); "a plinth needs `departed_epitaphs`" covers victor pedestals | 3 conditions |
| The `burial_stairs` check (`content/burial.rs:201`, today `plain` and `transparent`) also compares `roofed` and `height`, so an indoor way down can never open the roof | 1 condition |
| `Content::burial_of` also gives the victor pedestals of the levels above (it gives the places and plinths above today) | 1 count |
| `bury` step 4 runs a second time for the victors. It keeps the rows whose `outcome == Victory` (step 4 keeps `Loss` today). It puts the oldest on `first_plinth`, and the rest **by score, the highest first** (no score below every score, ties the oldest first) over the other pedestals of the chain (§4). It says the level's `departed_epitaphs` line n, **n counted from the oldest winner**, so a statue keeps its words as it moves down | one filter, one order |
| `bury` step 5 on a victors' level: the way down opens when the winners **outnumber** the pedestals down to this level (`>`). The fallen open it when they fill their places (`>=`, unchanged). With `>`, a cellar opens only when someone will stand in it (§4) | one condition |
| `world::Departed` (`world/fixtures/graveyard.rs:53`) gains `score: Option<u32>`, given from the record's `score` by `GraveyardStore::departed`; out of the hash as the rest of the graveyard is. Built by the score's PR, #3238, which also flips step 4's sort to score | 1 field |
| `GraveyardStore::departed` (`graveyard.rs:391`) gives every departed, not only `losses`. The core already sorts them by the row's outcome. The Graveyard screen keeps `losses` | one line |

**Determinism and I/O**: unchanged from the mausoleum and the crypts. The app reads
`graveyard.toml` (or `localStorage` on the web) and gives the core plain values through
`World::set_graveyard`. A run that is started fresh, continued, or replayed gets them the same way.
The pedestals are the same in every rule, filled or empty, and so is the way down, roofed either
way. The buried cells and the opened way down are left out of the hash. So a replay verifies
under any graveyard, unless it takes an opened way down, as with Līctūn today (`docs/dev/graves.md`
"Out of the state hash").

## 6. The NPC check

Town folk move in two ways only. A placed creature walks its legend `route` step by step and waits
when blocked (`world/creatures/ai.rs:727`, `patrol`). One without a route stands still. Cēaptūn
has no schedules. Shopkeepers keep to posts inside their shops (`[[shop]] post`).

| Check | Proves |
|---|---|
| **`validate_route` at load** (`content/level.rs:2114`, run for every placed creature at `:1383`): a patrol that steps onto terrain that is not `walkable` refuses the level ("patrol from (x,y) leaves walkable terrain at step N") | `empty_pedestal` is `walkable = false`, so a pedestal on any patrol cell fails `Content::load`. That covers the game, the tests and CI. The burial pair check makes the filled statue identical, so no graveyard can change it |
| A new test in `world/campaigns/ceaptun_tests.rs`: a flood over the walkable cells from the arrival reaches every door, every placed creature's cell, and the way down | that no pedestal cuts off a house, a shop, the reeve's trapdoor, or someone who stands still (`validate_route` covers only the walkers). Furniture added later beside a pedestal is caught here too |

Tests, in `world/campaigns/ceaptun_statues_tests.rs`, written before the code. Each tests one
behaviour, and the winners are given through `World::set_graveyard`, as
`lictun_mausoleum_tests.rs` gives the departed:

- 21 pedestals on the square, the head one at (45, 11), and 30 in each cellar;
- the first winner on the head pedestal, with 1, 22 and 200 winners;
- the highest score but the first winner's on the first of the other pedestals, and the first winner on the head pedestal whatever their score;
- a winner without a score below every scored one, and of equal scores the oldest first;
- a statue keeps its line as it moves down;
- a loss, one of the dead, or an unknown row never stands there, and a winner never stands in Līctūn's mausoleum;
- the way down shut at exactly 21 winners and open at 22, the same for each cellar, and roofed when open;
- the 22nd winner in cellar 1, reached by `travel`;
- past the fifth cellar the lowest scores are not shown, never the first, and its way down never opens;
- the hash under any graveyard;
- a save.

In `content/burial_tests.rs`, the load refusals:

- a victors-only level is accepted;
- mixed plinth kinds on one level are refused;
- victor pedestals beside places for the fallen are refused;
- two `first` marks, or one off depth 0, are refused;
- a roofed cell with an unroofed `burial_stairs` is refused.

The snapshot `ceaptun_start` changes (21 `▫`).

**Homes to edit in the build PR**:

- `spec/06-content.md` "Saves, permadeath, the graveyard": the line "Winners are not shown there" becomes where they are shown;
- `docs/dev/graves.md`: the third `holds`, `first`, one kind per level, the chain `ceaptun`, the victors' way down, the roof check;
- `docs/dev/campaign.md`: Cēaptūn's square and the cellars;
- `docs/design/continuous-world.md`: the cellars' row in the placement table;
- the wiki: `wiki/src/ascmearc.md` "Cēaptūn" and "Leaving the march", and `saving.md` line 41;
- `docs/dev/cli.md`, if `--departed` needs a winner's row in its example.

**Slices**: two PRs.

- **W1, the square**: the terrains, the code, Cēaptūn's `[burial]`, the pedestals, the way down
  (it never opens while the chain has one level), and the tests above for the square and the
  load checks.
- **W2, the five cellars**: the level files, their words in en and fi, and the overflow tests.
  It needs the score (#3238) merged first. W1 (#3224) is built newest first; #3238 flips the
  sort to score.

## 7. The owner's answers

All answered on this PR (2026-12-07); none is left open:

| Question | The owner | Decided |
|---|---|---|
| Are the departed in scope? | "statues of departed stay in the graveayrd." | No: they stay in Līctūn's mausoleum and the graveyard (§0) |
| Where does the first winner stand? | "first winner should stay on the most prestigeous location forever" | The head pedestal, (45, 11), forever (§3) |
| What does that pin? | "the first winnder is special." | Only the first winner ever. The other 20 pedestals hold the newest, and older ones go down into the cellars. Past 171, only the oldest are lost, never the first (§4) |
| How many pedestals on the square? | "21 is fine" | 21: the head pedestal and 20 more (§3) |
| Bare pedestals on a fresh install? | "sure, pedestals are fine" | 21 bare pedestals until the first win |
| The order of the others, and who is lost past 171 (later, 2026-12-07, after #2679's score) | "for the winner statues: highest scores survice, and the first winner -- in case space runs out"; "first winner stays on the special pedastal, others are sorted by winning score" | The first winner pinned; the others by score, the highest first (no score last, ties the oldest first); past 171 the lowest scores are lost, never the first. This replaces "the newest" and "only the oldest are lost" in the row "What does that pin?" (§4) |
