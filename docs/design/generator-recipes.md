# Ascmearc — Generator recipes: what #2640 asked, what answers it, and outlines

**Built; this file is history.** Current behaviour is in spec §7 (`spec/07-generation.md`, the cave level bullet) and `docs/dev/mapgen.md` "Level outlines".

**Ring removed by the owner, 2026-12-07** ("remove ring dungeons"; #3261): caves floors draw `box` or `round` only, and the ring outline, its `hole`, and its weight are gone. The ring below is history.

Design for #2640, second round, written against `origin/main` at afad83a31 (`MAPGEN_VERSION`
9). The first round, `docs/design/level-generators.md` (#2642), is built: its issues S0–S6,
D1–D9, and O1–O10 are all closed. This document checks each of the issue's asks against what was
built. It then designs the one ask nothing answers: **varied level outlines**. Every claim about
the game names the file it was read from; nothing here was built or run.

**Second draft.** This draft takes the owner's decision of 2026-12-07 on the PR, in his words:
"i really could not care less. you can have both. some seeds have the core, some don't". So
outlines are drawn per floor from weights in data, round and ring both, with no shape picked by
hand for a branch. Lobes are dropped, and nothing more is asked here. The design review's
findings are written in: `make_room` asks `is_inner`, the tests leave hidden caves out, and the
slices are now one.

## Contents

1. Each ask, and what answers it
2. What is left
3. Outlines
4. Tests
5. The slice
6. Not in this design

## 1. Each ask, and what answers it

**Dungeons**

| The ask (#2640) | Answered by | Where |
|---|---|---|
| Big castle interiors | the `castle` kind: curtain, towers, and gatehouse the same on every floor, hall and ward in the middle, ranges of rooms by role; Heretogaburg, eight floors of 120 × 48 that climb (#2694, #2695) | `mapgen/castle/`, `campaigns/ascmearc/data/dungeons/heretogaburg.toml`, `spec/07-generation.md` "Branches and levels" |
| Towers | the `tower` kind (existed before #2640): Drȳtorr, Steorratorr, Wedertorr | `mapgen/tower.rs`, `*_tower.toml` |
| The volcano's mines, a mine-shaft layout | the `mines` kind dug from the branch's site: the shaft, lodes through every floor, haulage, stopes (#2689); Fyrdelf | `mapgen/mines.rs`, `mapgen/site.rs`, `fyrdelf.toml` |
| The sunken minster as a monastery | the `minster` kind: a central room with the floor's altar, four corridors, four quarters, ruin and flood by depth (#2690); Fennmynster | `mapgen/minster.rs`, `mapgen/ruin.rs`, `fennmynster.toml` |
| Caverns and tunnels | `caves` (automata or branching growth, #2687), `tunnels`, `passage` | `mapgen/caves.rs`, `mapgen/growth.rs`, `mapgen/tunnels/` |
| Hidden caves and cave systems behind rock, for miners | sealed special rooms of the `hidden_cave` effect, grown in deep rock and chained into systems (`system` percent), found by search or by the veins leading to the breach (#2688). On by default on every caves, tunnels, and mines floor: `hidden_caves = { chance = 30 ... }` (35 for mines) | `mapgen/hidden_cave.rs`, `data/generators.toml` lines 68, 124, 219 |
| **Varied level outlines (round, ring, other shapes)** | **nothing**: cut from the first round "for want of a user" (`level-generators.md` §2.1, §12) | §3 below |
| Lock-and-key where walls cannot be broken | seal gates, seal-stones, marks of the level, `no_teleport` (#2691); the room graph, planner, and validator (#2692); marks of the run (#2693); Grundlēas from its fifth floor (`seals = [2, 3]`), Hellegeat | `mapgen/seals.rs`, `mapgen/graph.rs`, `grundleas.toml` line 42, `data/dungeons/hellegeat.toml`, `data/terrain/996`–`999` |

**Outdoors.** Each land has its own algorithm in `data/lands.toml` (#2686):

| The ask | Answered by | Where |
|---|---|---|
| Forest | `woods`: stands by age, trails worn between the places animals go (#2701, PR #3100) | `mapgen/local/woods.rs` |
| Wilderness | `open` for plains and grassland: everything placed by the lie of the land (#2702, PR #3099); `terraces` for hills: shelves and crags (#2703, PR #3141); `fen` for swamp: pools against a water level (#2704, PR #3108) | `local/open.rs`, `local/terraces.rs`, `local/fen.rs` |
| Farmland near a town | `fields`: a world-wide block grid, strips, hedges, walls, lanes; the farmland terrain painted on the map (#2705, PR #3183) | `local/farm.rs`, `local/fields.rs`, `local/lanes.rs`, `data/terrain/795-farmland.toml` |
| A lone farm | `steading`: a location's generated level on the reserved farm sites (#2706, PR #3201) | `local/steading.rs`, `data/terrain/926-steading.toml` |
| The other land types | mountains and the volcano become rock chunks at the surface; lakes and rivers become a fill of deep water; then bridges, fords, and the pass. **Owned by the continuous world**: slices O14 and O15, not yet filed | `docs/design/continuous-world.md` §9.2, §13 |

A road cell has no generator of its own: it is the land of most of its neighbours with the road
through it (`data/lands.toml` header, `content/overworld.rs::Landscape::Road`).

**Connections.** These are built: world fields, the rim rule, ports after bands, arriving
opposite where you left, the fall, springs and streams, and which sides keep a way out (#2697 to
#2700; `local/fall.rs`, `local/ports.rs`, `local/reach.rs`, `local/land.rs`). A stream that rises
in one square crosses the edge at the same place in the next. It is made from the seed and the
squares alone, without generating the neighbour. The continuous world keeps this contract at
120 × 120 (#3027) and removes only the edge-leaving rule (O17b).

## 2. What is left

| | What | This design |
|---|---|---|
| 1 | Varied level outlines | §3 to §5 |
| 2 | Mountains, volcano, lakes, rivers, crossings | none: continuous world O14, O15 |
| 3 | Caves in the open rock between floors | none: the continuous world cut it ("not needed to be seamless", `continuous-world.md` §12) |

A note, not a question: branching caves (#2687) are used only by the showcase
(`campaigns/showcase/data/dungeons/showcase.toml` line 41). Putting them on a campaign branch
is one data line, outside this issue.

## 3. Outlines

**What it is.** An outline is the shape a cave floor grows inside. It is the floor's box, a
round, or a ring round a core of rock. Outside the outline is plain rock, dug as any rock is.
Nothing else about the floor changes: the same growth, stairs, vaults, lamps, patrols, special
chambers, and validation. Which shape a floor gets is drawn per floor from weights in data, so
in the owner's words "some seeds have the core, some don't".

**Where it applies: the `caves` kind only.** Its build already asks one question before it opens
a cell, `Canvas::is_inner` (`mapgen/mod.rs` line 348: inside the map and off its edge). These
all ask it: the automata's noise and smoothing, branching growth and its joins, vault spots and
the tunnels to them, and the boxed special rooms (`caves.rs::noise`, `smooth`, `branch`,
`join_pieces`, `tunnel`; `vault.rs::fits` line 59; `treasury.rs` line 109). The later passes
(`pools`, `light`, `patrols`, `special::cave_rooms`, `deep::lay`, `way_up::place`) only change
cells that are already floor. So an outline is that one question answered by a mask, with one
gap (`make_room`, below). The other kinds are left out:

| Kind | Why not |
|---|---|
| `tunnels` | It places caverns by zone boxes, not `is_inner` (`tunnels/mod.rs::caverns`). Its links run nearest-first, so a ring's link would cut across the core. Each needs its own change |
| `rooms`, `passage` | 80 × 21 and 120 × 30 floors (`banfeld.toml`, `skeul_hir.toml`): too thin for a shape to show |
| `mines`, `castle`, `minster`, `tower` | each already draws its own shape from a site or plan |

**The shapes**, each in the floor's box less its one-cell edge, integer only:

| Shape | The mask |
|---|---|
| `box` | every inner cell: today's floor, exactly |
| `round` | the ellipse that fills the box: `dx²·ry² + dy²·rx² ≤ rx²·ry²` (in `i64`) |
| `ring` | the round, less an ellipse round the same middle whose half-axes are `hole` percent of the outer's |

At 100 × 40, a round keeps about 78 % of the box. A ring with `hole = 40` keeps about 66 %
(πab over the box, by hand).

**Data.** One new field on the caves table in `data/generators.toml`, where every parameter is
given. A dungeon's template or row may give its own (field by field, `data/generators.toml`
header), and none does in this design:

```toml
[caves]
# The shape each floor grows inside, drawn per floor by these weights; outside it is plain rock.
# `box` (the floor's box), `round` (the ellipse filling it), `ring` (the round round a core of
# rock whose half-axes are `hole` percent of its own, 20 to 60).
outline = { box = 70, round = 15, ring = 15, hole = 40 }
```

**The weights: modest, so most floors stay `box`.** The recommendation is 70, 15, and 15: about
three cave floors in ten take a shape. The weights cover every caves floor: Lytelscræf, Ælfhām,
Wulfeshol, Wyrtholm, Dēopgang's wild deep, and Grundlēas's endless cave levels (`grundleas.toml`
line 47). The loader refuses weights that sum to 0 and a `hole` outside 20 to 60. A tuning PR
moves the weights; no code reads them but the draw.

**What the code gains**, counted:

| | |
|---|---|
| `content/generator.rs` | the field `CavesParams::outline`: the three weights and `hole`, with its check |
| `mapgen/outline.rs` (new, small) | `mask(outline, (w, h), rng) -> Option<Grid<bool>>`: a weighted pick of the shape, then `None` for `box` |
| `Canvas` | one field, the mask; `is_inner` also asks it; `inner_area()`, the count of inner cells, replaces the two `(w - 2) * (h - 2)` in `caves.rs` (`branch`'s target, `keep_largest_cave`'s least share). For `box` it is the same number |
| `caves.rs::make_room` | it skips a spot unless every cell of its ring asks `is_inner` true (the design review's finding 1: today it scans the whole box, so under a mask its cheapest spot is the rock outside the outline, filling it frees nothing, and `vault::fits` then refuses it). For `box`, every spot it scans already lies inside (`2..=width - 2 - w`, the ring one cell further out), so nothing changes |
| `mapgen/mod.rs` | the mask made once before the attempt loop, beside `mine_site` and `castle_site` (line 725), and set on each attempt's canvas |

There is no new system, pass, or type of level, and no new `Rng` constructor.

**Determinism.** The shape is drawn once per level, before the first attempt, from
`Rng::stream(seed, "outline/<level id>")` (`rng.rs` line 142), a stream of its own. So the shape
is the same on every attempt, and the attempt's map stream (`Rng::map`) is untouched: a `box`
floor is its old self cell for cell.

**What comes with it for free.**
- **Hidden caves.** They start in deep rock: at least three cells from open ground and from the
  level's edge (`hidden_cave.rs`, `DEEP`), drawn among all such rock. A ring's core is one such
  place, so a ring floor may hide a cave in its middle. The pass is unchanged.
- **Validation.** Unchanged (`connect::validate`). The kept cave is one 4-connected piece
  (`keep_largest_cave`), so any outline that leaves room for the least share passes as today. A
  floor that fails is drawn again by the attempt loop.
- **The continuous world.** A floor in its chunk is surrounded by rock (`continuous-world.md`
  §10.2, U2). The rock outside an outline is the same rock, dug the same way.

**Not checked without building.** A ring's automata cave should close round the core rather than
keep one arc. The noise starts at 55 % floor (`caves.rs` header) and is smoothed into rounded
halls, which should join across a band some ten cells wide. The slice's sweep is what shows it.

## 4. Tests

Written first and seen to fail (`ops/agents/rules.md` "Test first"), in `mapgen/outline_tests.rs`
and `mapgen/caves_tests.rs`. Every whole-floor test sets `hidden_caves.chance = 0` in its
params: hidden caves are dug later, on the template, and never ask `is_inner`, so they are not
the outline's to bound.

| Red test |
|---|
| A 100 × 40 caves floor with the outline pinned to `ring` (`{ box = 0, round = 0, ring = 1, hole = 40 }`), seeds 1 to 20, has no walkable cell outside the outer ellipse or inside the core, and validates. The same holds with `round` pinned |
| With `box` pinned, every floor's terrain equals today's, for the same seeds |
| A named vault on a `ring` floor whose rock the cave has filled is still stamped: `make_room` clears a spot inside the ring (the review's finding 1) |
| The mask: `round` holds the box's middle and none of its corners; `ring` holds neither the middle nor a corner. The loader refuses `hole = 70` and weights summing to 0 |
| The draw: the shape is the same on every attempt of a level. Over the levels of seeds 1 to 50 with the data's weights, all three shapes occur |
| The campaign's caves floors, seeds 1 to 3, are made with no `Exhausted` |

The slice also runs `ascmearc-cli sweep --time` over the caves floors before and after
(`docs/dev/mapgen.md` "Generation time"), and looks at a round and a ring with `dev-cli gen`.

## 5. The slice

One PR, one `MAPGEN_VERSION` bump (the next number free when it merges; 9 at this writing), with
the golden hashes in `mapgen/golden_tests.rs` renewed where they move (`docs/dev/mapgen.md` "The
generator's version"). Lytelscræf's bottom floor is a caves floor, so its hash moves when its
draw takes a shape.

| | PR | Needs |
|---|---|---|
| L1 | The outline on `caves`: the field and its weights in `data/generators.toml`, the draw, the mask, `is_inner`, `inner_area`, `make_room`; `docs/dev/mapgen.md` "Generator parameters"; `spec/07-generation.md` ("A cave level grows either as rounded halls ... the branch chooses": and inside the floor's box, a round, or a ring round a core of rock); the wiki's cave floors in `wiki/src/dungeon-guide.md`, with the exact chances | — |

#2640 closes with it: every ask is then answered here or by the continuous world.

## 6. Not in this design

| | Why |
|---|---|
| Lobes, or any other shape | the owner: round and ring, nothing more asked |
| Shapes picked by hand per branch | the owner: drawn per floor from data |
| Outlines on `tunnels`, `rooms`, `passage` | §3's table; each comes back as its own issue if a floor asks |
| A ragged edge drawn into the mask | the automata smoothing already roughens the cave against the outline's rock |
| Outlines larger than today's floor sizes | levels keep their sizes (`continuous-world.md` §3.1) |
| Mountains, lakes, rivers, crossings | continuous world O14, O15 |
| Caves in the open rock between floors | cut by the continuous world (§12 there) |
| Branching caves on a campaign branch | not this issue's ask (§2's note) |
