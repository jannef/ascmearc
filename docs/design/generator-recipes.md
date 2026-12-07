# Ascmearc — Generator recipes: what #2640 asked, what answers it, and outlines

Design for #2640, second round, written against `origin/main` at afad83a31 (`MAPGEN_VERSION`
9). The first round, `docs/design/level-generators.md` (#2642), is built: all of its issues
(#2682 to #2706) are closed. This document checks each of the issue's asks against what was
built, and designs the one ask nothing answers: **varied level outlines**. Every claim about the
game names the file it was read from; nothing here was built or run.

## Contents

1. Each ask, and what answers it
2. What is left
3. Outlines
4. Which floors get one (the owner's choice)
5. Tests
6. Slices
7. Questions for the owner
8. Not in this design

## 1. Each ask, and what answers it

**Dungeons**

| The ask (#2640) | Answered by | Where |
|---|---|---|
| Big castle interiors | the `castle` kind: curtain, towers, gatehouse the same on every floor, hall and ward in the middle, ranges of rooms by role; Heretogaburg, eight floors of 120 × 48 that climb (#2694, #2695) | `mapgen/castle/`, `campaigns/ascmearc/data/dungeons/heretogaburg.toml`, `spec/07-generation.md` "Branches and levels" |
| Towers | the `tower` kind (existed before #2640): Drȳtorr, Steorratorr, Wedertorr | `mapgen/tower.rs`, `*_tower.toml` |
| The volcano's mines, a mine-shaft layout | the `mines` kind dug from the branch's site: the shaft, lodes through every floor, haulage, stopes (#2689); Fyrdelf | `mapgen/mines.rs`, `mapgen/site.rs`, `fyrdelf.toml` |
| The sunken minster as a monastery | the `minster` kind: a central room with the floor's altar, four corridors, four quarters, ruin and flood by depth (#2690); Fennmynster | `mapgen/minster.rs`, `mapgen/ruin.rs`, `fennmynster.toml` |
| Caverns and tunnels | `caves` (automata or branching growth, #2687), `tunnels`, `passage` | `mapgen/caves.rs`, `mapgen/growth.rs`, `mapgen/tunnels/` |
| Hidden caves and cave systems behind rock, for miners | sealed special rooms of the `hidden_cave` effect, grown in deep rock, chained into systems (`system` percent), found by search or by the veins leading to the breach (#2688). Default on every caves, tunnels, and mines floor: `hidden_caves = { chance = 30 ... }` (35 for mines) | `mapgen/hidden_cave.rs`, `data/generators.toml` lines 68, 124, 219 |
| **Varied level outlines (round, ring, other shapes)** | **nothing**: cut from the first round "for want of a user" (`level-generators.md` §2.1, §12) | §3 below |
| Lock-and-key where walls cannot be broken | seal gates, seal-stones, marks of the level, `no_teleport` (#2691); the room graph, planner, and validator (#2692); marks of the run (#2693); Grundlēas from its fifth floor (`seals = [2, 3]`), Hellegeat | `mapgen/seals.rs`, `mapgen/graph.rs`, `grundleas.toml` line 42, `data/dungeons/hellegeat.toml`, `data/terrain/996`–`999` |

**Outdoors.** Each land has its own algorithm in `data/lands.toml` (#2686):

| The ask | Answered by | Where |
|---|---|---|
| Forest | `woods`: stands by age, trails worn between the places animals go (#2701, PR #3100) | `mapgen/local/woods.rs` |
| Wilderness | `open` for plains and grassland: everything placed by the lie of the land (#2702, PR #3099); `terraces` for hills: shelves and crags (#2703, PR #3141); `fen` for swamp: pools against a water level (#2704, PR #3108) | `local/open.rs`, `local/terraces.rs`, `local/fen.rs` |
| Farmland near a town | `fields`: a world-wide block grid, strips, hedges, walls, lanes; the farmland terrain painted on the map (#2705, PR #3183) | `local/farm.rs`, `local/fields.rs`, `local/lanes.rs`, `data/terrain/795-farmland.toml` |
| A lone farm | `steading`: a location's generated level on the reserved farm sites (#2706, PR #3201) | `local/steading.rs`, `data/terrain/926-steading.toml` |
| The other land types | mountains and the volcano become rock chunks at the surface, lakes and rivers a fill of deep water; bridges, fords, and the pass after them: **owned by the continuous world**, slices O14 and O15, not yet filed | `docs/design/continuous-world.md` §9.2, §13 |

A road cell has no generator of its own: it is the land of most of its neighbours with the road
through it (`data/lands.toml` header, `content/overworld.rs::Landscape::Road`).

**Connections.** Built: world fields, the rim rule, ports after bands, arriving opposite where
you left, the fall, springs and streams, which sides keep a way out (#2697 to #2700; `local/fall.rs`,
`local/ports.rs`, `local/reach.rs`, `local/land.rs`). A stream that rises in one square crosses
the edge at the same place in the next, made from the seed and the squares alone, without
generating the neighbour. The continuous world keeps this contract at 120 × 120 (#3027) and
removes only the edge-leaving rule (O17b).

## 2. What is left

| | What | This design |
|---|---|---|
| 1 | Varied level outlines | §3 to §6 |
| 2 | Mountains, volcano, lakes, rivers, crossings | none: continuous world O14, O15 |
| 3 | Branching caves are used by no campaign floor, only by the showcase (`campaigns/showcase/data/dungeons/showcase.toml` line 41) | a question (§7, Q3), no work unless the owner wants it |
| 4 | Caves in the open rock between floors | none: the continuous world cut it ("not needed to be seamless", `continuous-world.md` §12) |

## 3. Outlines

**What it is.** An outline is the shape a cave floor grows inside: the floor's box, or a round,
a ring round a core of rock, or a few overlapping lobes. Outside the outline is plain rock, dug
as any rock is. Nothing else about the floor changes: the same growth, stairs, vaults, lamps,
patrols, special chambers, validation.

**Where it applies: the `caves` kind only.** Its whole build already asks one question before
it opens a cell, `Canvas::is_inner` (`mapgen/mod.rs` line 348: inside the map and off its
edge): the automata's noise and smoothing, branching growth and its joins, vault spots and the
tunnels to them, and the boxed special rooms (`caves.rs::noise`, `smooth`, `branch`,
`join_pieces`, `tunnel`; `treasury.rs`; `vault.rs`). So an outline is that question answered by
a mask. The other kinds are left out:

| Kind | Why not |
|---|---|
| `tunnels` | caverns are placed by zone boxes, not `is_inner` (`tunnels/mod.rs::caverns`), and links run nearest-first, so a ring's link would cut across its core; each needs its own change |
| `rooms`, `passage` | 80 × 21 and 120 × 30 floors (`banfeld.toml`, `skeul_hir.toml`): too thin for a shape to show |
| `mines`, `castle`, `minster`, `tower` | each already draws its own shape from a site or plan |

**The shapes**, each in the floor's box less its one-cell edge, integer only:

| Shape | The mask | Its numbers |
|---|---|---|
| `box` | every inner cell: today's floor, exactly | — |
| `round` | the ellipse that fills the box: `dx²·ry² + dy²·rx² ≤ rx²·ry²` (in `i64`) | — |
| `ring` | the round, less an ellipse round the same middle whose half-axes are `hole` percent of the outer's | `hole`, 20 to 60 |
| `lobes` | `count` ellipses: the first round the middle, half-axes 60 to 100 percent of the box's; each later one round a cell drawn from those already in the mask, half-axes 35 to 60 percent; clipped to the box. Joined by construction: each middle lies in the shape so far | `count`, [least, most], 2 to 5 |

At 100 × 40 a round keeps about 78 % of the box, a ring with `hole = 40` about 66 %
(πab over the box, by hand).

**Data.** One new field on the caves table, given in `data/generators.toml` (every parameter is
given there) and overridden as any other by a dungeon's template or row
(field by field, `data/generators.toml` header):

```toml
[caves]
# The shape the floor grows inside; outside it is plain rock. `box` (the floor's box), `round`,
# `ring` (`hole`: the core's half-axes, percent of the outer's), `lobes` (`count`: how many).
outline = { shape = "box" }
```

A row: `generator = { kind = "caves", outline = { shape = "ring", hole = 40 } }`. The loader
refuses `hole` outside 20 to 60 and `count` outside 2 to 5.

**What the code gains**, counted:

| | |
|---|---|
| `content/generator.rs` | an enum `Outline { Box, Round, Ring { hole }, Lobes { count } }`, the field `CavesParams::outline`, its check |
| `mapgen/outline.rs` (new, small) | `mask(outline, (w, h), rng) -> Option<Grid<bool>>`: `None` for `box` |
| `Canvas` | one field, the mask; `is_inner` also asks it; `inner_area()`, the count of inner cells, replaces the two `(w - 2) * (h - 2)` in `caves.rs` (`branch`'s target, `keep_largest_cave`'s least share), which for `box` is the same number |
| `mapgen/mod.rs` | the mask made once before the attempt loop, beside `mine_site` and `castle_site` (line 725), and set on each attempt's canvas |

No new system, pass, or type of level. `box` leaves every floor as it is.

**Determinism.** `round` and `ring` draw nothing. `lobes` draws from a stream of its own,
`outline/<level id>`, once per level, before the first attempt: the same shape on every attempt,
and the attempt's map stream (`Rng::map`) untouched.

**What comes with it for free.**
- **Hidden caves.** They start in deep rock, at least three cells from open ground and from the
  level's edge (`hidden_cave.rs`, `DEEP`). A ring's core and a round's corners are such rock,
  so a ring floor is likely to hide a cave in its middle, with no change to that pass.
- **Validation.** Unchanged (`connect::validate`): the kept cave is one 4-connected piece
  (`keep_largest_cave`), so any outline that leaves room for the least share passes as today; a
  floor that fails is drawn again by the attempt loop.
- **The continuous world.** A floor in its chunk is surrounded by rock (`continuous-world.md`
  §10.2, U2); the rock outside an outline is the same rock, dug the same way.

**Not checked without building.** That a ring's automata cave usually closes round the core
rather than keeping one arc: the noise starts at 55 % floor (`caves.rs` header) and is
smoothed into rounded halls, which should join across a band some ten cells wide, but slice L1's sweep is what shows it.

## 4. Which floors get one (the owner's choice)

The first round cut outlines because no floor named one. Three ways to give them users:

| | How | Adds | Feels like |
|---|---|---|---|
| **A (recommended)** | Named per branch in its dungeon file, by hand: Wyrtholm `round` (caves hollowed under a hummock, `wyrtholm.toml`), Wulfeshol `ring` (`wulfeshol.toml`), Ælfhām `lobes` (the fey's twisting caves, `aelfham.toml`) | three data lines | each branch has its own shape every run; the rest of the caves as today |
| B | Drawn per floor: the caves table names weights, `outlines = [["box", 50], ["round", 20], ["ring", 15], ["lobes", 15]]`, drawn from `outline/<level id>`; a row may still pin one | a weighted list field and one draw, instead of the single field | every caves floor, Grundlēas's endless cave levels too (`grundleas.toml` line 47), may take any shape |
| C | Showcase only | nothing beyond §3 | the mechanism exists, the campaign unchanged |

**Recommendation: A.** It is the smallest change that puts shapes in play, gives three branches
a look of their own, and leaves B one line away if wanted later. The named vaults fit:
`robbers_hoard` and `still_room` are 15 × 7 and `moss_bower` 11 × 9 (`campaigns/ascmearc/vaults/`),
inside a 100 × 40 ring's band of about 29 columns at its sides, and inside Ælfhām's first lobe
(at least about 41 × 17 on its 70 × 30 floor); where one does not, `caves.rs::make_room` already fills
cave to make room.

## 5. Tests

Written first and seen to fail (`ops/agents/rules.md` "Test first"), in `mapgen/outline_tests.rs`
and `mapgen/caves_tests.rs`:

| Slice | Red test |
|---|---|
| L1 | a 100 × 40 caves floor with `outline = { shape = "ring", hole = 40 }`, for seeds 1 to 20: no walkable cell outside the outer ellipse or inside the core, and the floor validates; the same with `round`; with `box` every floor's terrain equals today's (the golden chunk hash of Lytelscræf's bottom floor unchanged, `golden_tests.rs`) |
| L1 | the mask: `round` holds the box's middle and none of its corners; `ring` holds neither the middle nor a corner; the loader refuses `hole = 70` |
| L2 | `lobes` with `count = [3, 3]`: the mask is one 4-connected piece, the same on every attempt of a level, and two levels' masks differ |
| L3 | each named branch's floors, seeds 1 to 3, made with no `Exhausted` and no floor cell outside its outline |

L1 also runs `ascmearc-cli sweep --time` over the showcase floor before and after
(`docs/dev/mapgen.md` "Generation time") and looks at it with `dev-cli gen`.

## 6. Slices

One PR each, in order. Every slice changes what a generator makes, so each bumps
`MAPGEN_VERSION` (the next number free when it merges; 9 at this writing) and puts the new golden
hashes in `mapgen/golden_tests.rs` where they move (`docs/dev/mapgen.md` "The generator's
version").

| | PR | Needs |
|---|---|---|
| L1 | The outline on `caves`: `box`, `round`, `ring`; the field, the mask, `is_inner`, `inner_area`; one showcase floor `ring`; `docs/dev/mapgen.md` (generator parameters), `spec/07-generation.md` ("A cave level grows either as rounded halls ... the branch chooses": and within an outline) | — |
| L2 | `lobes` and its stream (drop if the owner cuts it, Q2) | L1 |
| L3 | The campaign's floors, as the owner chose in §4; the wiki where a page describes those floors (`wiki/src/dungeons.md`) | L1 (L2 for Ælfhām) |

Three small PRs; under option B, L3 also adds the draw.

## 7. Questions for the owner

Each has a default; the work proceeds on it unless answered otherwise.

1. **Which floors** (§4): A, B, or C. Default: A.
2. **Lobes** as the "other shape": keep, or round and ring only. Default: keep (the issue asks
   for other shapes; it is one small slice).
3. **Branching caves in the campaign** (§2, row 3): built, used only in the showcase. Name it on
   a branch (one data line, e.g. on Dēopgang's cave floors), or leave it. Default: leave; it is
   not this issue's ask.

## 8. Not in this design

| | Why |
|---|---|
| Outlines on `tunnels`, `rooms`, `passage` | §3's table; each comes back as its own issue if a floor asks |
| A ragged edge drawn into the mask | the automata smoothing already roughens the cave against the outline's rock |
| Outlines larger than today's floor sizes | levels keep their sizes (`continuous-world.md` §3.1) |
| Mountains, lakes, rivers, crossings | continuous world O14, O15 |
| Caves in the open rock between floors | cut by the continuous world (§12 there) |
| Closing #2640 | when L3 merges: every ask is then answered here or by the continuous world |
