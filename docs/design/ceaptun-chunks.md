# Ascmearc — Cēaptūn in the seamless world: a town of 1 to 9 chunks

Design for #3222 (part of epic #3025, slice O16), with #3221 (the crossroads) folded in. Written
against `origin/main` at 0e9543fab. Nothing here is built. **Revised after the design review**
(PR #3226, eight findings): water at the edges is O16's for every level; outlying houses only on
a clear site; the road-end check moves into #3221; §5 corrected; the S road's gaps named; the
margin's assumptions said; the cost table recounted (`[[outskirts]]`, `pinned`); the record-id
work named.

**Approved by the owner, 2026-12-07** ("go with recommendations for the 3226"): Q1 a, Q2 b,
Q3 a, Q4 a (§7).

**The owner (2026-12-07, verbatim):** "the caeptun rebuild is quite big i think, and needed to be
done with the seamless world. If the main chuk runs out, you can push private house to
neighbouring chunks (so the town can be 1-9 chunks big, dependin what we need)"; and "caeptun
needs to the cross-roads in the local map too" (#3221).

It answers the issue's four questions and nothing else. It reuses what `continuous-world.md`
§9.3 and §9.4 already say O16 does (a hand-made level stamped centred in its chunk, the land
generator making the rest) and adds only what a town larger than one chunk, and roads into a
stamped level, need. It does not design O16.

## 1. Summary

| Question | Answer |
|---|---|
| How a town spans 1 to 9 chunks | The **core** is the town's one hand-made level, stamped centred in its own chunk as §9.4 says, now at most **104 × 104** (8 cells of land on every side, §3.1). When the core runs out, **outlying houses** go into the eight chunks around it: each such chunk stays a land square of the map, and a world.toml row names the hand-made houses (outdoor vaults) the generator sites in it, under the town's record (§3.3). |
| How the town's chunks join the land | Every town chunk is made by the land generator with the town's cells as a fixed claim, so **every chunk line, even between two town chunks, is land meeting land** and the rim rule holds unchanged. The overworld's roads end at the core's **road ends**: two cells of `dirt_road` on its map edge (§3.2). |
| What carries over | Everything inside the core's map: furniture (#3220), routes, doors, shops, the arrival, the 21 pedestals and the way down at (63, 27) (#3219), the people. Two of O16's open notes apply to it (stairs and seals, and the per-level steps on commit). §4 lists each. |
| The other hand-made towns | The same rule. Each is one core level in its location's chunk, with at least one road end if its square has a road, and outskirts only if one outgrows its chunk. Today all of them fit one chunk, and none needs outskirts. Holtwīc and Līctūn widen their one-cell road exits to two (§5). |

**Cēaptūn today needs one chunk.** Its map is 90 × 32 (`levels/ceaptun.toml`), well inside
104 × 104. The crossroads (#3221) and the furniture (#3220) fit inside that map. The outskirts
are the rule for when the town grows. How much the rebuild grows it is the owner's Q1.

## 2. What exists today

| Fact | Where |
|---|---|
| A placed level is a `[[surface]]` row (`level`, `chunk`). Load checks: it fits one chunk (120 × 120), one level to a chunk, in the square of the location that leads into it. Cēaptūn is at chunk (18, 28) | `data/world.toml`; `content/world_data.rs` (`load_worlds`, the 120 check at line 148) |
| §9.4: the level is stamped centred in its chunk and the land generator makes the rest. A map with wall or void at an edge is redrawn to open ground there | `docs/design/continuous-world.md` §9.4 |
| §3.4 names, as a future extension, several chunk records naming one level id | same, §3.4 |
| The stamp moves every layer of a part made apart into the chunk, including its rooms and shops. Stairs and seals are on the record and are **not** moved (integrator note on #3025, from #3200) | `world/turn/stamp.rs` (`LevelState::stamp`) |
| Which place a cell is: the record of its chunk. A step into a chunk with another record id is an arrival (reach quests, the arrival line) | `world/turn/record.rs`, `world/levels/place.rs` (`cross_place`, compares `record_at(..).id`) |
| A town is found by level id: `levels = ["ceaptun"]` | `data/towns/ceaptun.toml`, `content/town.rs` (`town_at`) |
| Ports: both squares of an edge compute the same ports from the seed and the edge. A road port goes where both cells are road or one is a location, in the middle half of the side, at least `END` = 3 from the corners | `mapgen/local/ports.rs` (`route`, `place`) |
| The land's road is `dirt_road`, two cells wide. A road that ends at a place of the square's own (a steading's yard) has its rim stubs laid (`STUB` = 3 cells in) and is joined its own way | `mapgen/local/kit.rs`, `mapgen/local/road.rs` (`lay`, `stubs`) |
| The steading sites a hand-made farm in a square: clear, dry, level ground, `MARGIN` = 5 off the rim, near a road port. `site` returns `None` when the piece does not fit inside `MARGIN`, and a site marked not clear when the best one is blocked; the steading copes by shrinking its plan, then falling back to the middle. Its track joins the road's stubs by the cheapest way round the farm | `mapgen/local/steading.rs` (`site`, `lay`, `comings`, the module docs' step 4) |
| Outdoor vaults: hand-made pieces in the level-file format (terrain, objects, creatures with their patrols, each spawn's `faction` and `npc` kept) stamped onto a square's open ground; no shops, rooms, or chests. A vault named by data is `pinned`, never drawn at random. `ruins_of` draws every outdoor vault with `ruin` as a ruin in the lands | `content/vault.rs` (module docs, `pinned`), `content/level.rs` (the legend), `mapgen/local/mod.rs` (`ruins_of`, `stamp`) |
| A `[[surface]]` row has a required `level` (`deny_unknown_fields`) | `content/world_data.rs` (`SurfaceSpec`) |
| Cēaptūn's overworld cell (18, 28) has road on all four straight sides and farmland on the four diagonals | `levels/ascmearc.toml` |
| Two readers find the town from the current level, not the record at a cell: restocking (`state.current_level`) and the town's outrage (`current().record.id`) | `world/people/restock.rs`, `world/people/town_outrage.rs` |

## 3. The rule

### 3.1 The core: one level in the town's chunk

The core is the town's hand-made level, as today. It is stamped centred in its chunk (§9.4) and
the land generator makes the rest of the chunk as the location's square (§9.3). It holds
everything a player comes to the town for: the square, the temple, the shops, the reeve's house,
the people with quests and services, and the way down to the cellars. The owner's words name the
core. A second reason: until the walk goes live (O17b) the campaign plays the town as a dense
level, and outskirts exist only on the walk (§3.3).

**Its largest size: 104 × 104.** The load check "fits one chunk" becomes "fits one chunk with 8
cells of land on every side". Those 8 cells are the rim (1), a road port's stub (3, `STUB`), a
road two cells wide running along the town (2), the cleared ring `pave` leaves beside a road (1),
and one spare (1). Every hand-made level placed today passes (the largest is 90 × 32).

Two assumptions hold that count, and O16 confirms or widens it:
- **Every join in the margin is `connect::cheapest_path` round `Fixed` cells** (the diagonals'
  joins, and Q2a's bend if chosen), never `road::wind`: `wind` sways a leg by up to two rows,
  and `pave` ignores claims (it would pave into the town) and skips rim cells.
- **It is counted for one road.** Way, lane, and stream ports on the same side also land in the
  margin, and streams run to a meeting place inside the square (`water.rs`, `fall.rs`). Fitting
  them round a stamped level is O16's, as it is for every location square (§9.3).

**The edges are O16's, for every placed level.** §9.4's rule (wall or void at a map edge is
redrawn to open ground) also covers water: water that runs off a placed map's edge ends inside
the map, because the land beyond knows nothing of it. O16 redraws the cases and adds the load
check that refuses water on a placed level's edge. Today there are two: Cēaptūn's mill race
(`↓`, columns 86 and 87, every row) and Steorratorr's lake shore (`water`, `shallow_water`, and
`deep_water` off its north, east, and south edges; its square's neighbours are plains).

### 3.2 The roads: road ends

**A road end** is two adjacent `dirt_road` cells on the core map's edge, the road's look on the
land (`kit.rs`). **A track end** is one `dirt_road` cell there (the towers' clearings have one
each). The load check, added by #3221 (§6): a run of `dirt_road` on a placed map's edge is one or
two cells long, and a placed level whose square has a road on the overworld has at least one road
end. Which sides get one is the level's content: Cēaptūn's crossroads puts one on each of its
four. The town's paving (Cēaptūn's flagstones) turns to `dirt_road` for the last cells before
the edge.

On a dense level today, a road end is just where a road meets the edge, and walking off there
works as it does now. On the walk, the land joins each road to its road end:

| The overworld's road | How it joins (Q2's recommendation) |
|---|---|
| On a straight side with a road end on it (Cēaptūn's N, E, S, W) | The road port on that edge is placed **in line with the road end**. Both squares of the edge compute this from world.toml and the level's map, so they still agree. The road runs straight in from the rim to the town, with no path needed |
| On a straight side with no road end (Līctūn's W), or at a corner (a diagonal road: Līctūn's NW and SW) | The port or the corner's rim cells as today (`open_corners`). From the stub's inner end or the cell inside the corner, a road two cells wide joins the nearest road end by `cheapest_path` round the town: the steading's track (`steading.rs` step 4), two cells wide instead of one |
| A track end (the towers' clearings) | Joined, one cell wide, to the nearest way or lane port by the steading's track, as a steading with no road joins its yard |

A square without a stamped level is unaffected.

### 3.3 The outskirts: houses in the chunks around

When the core runs out of room, private houses go into the eight chunks around it (the owner).
None of them is a level:

- **The chunk stays a land square of the map**, made by its own generator (Cēaptūn's
  neighbours: road squares on the straight sides, farmland on the diagonals). Its ports, roads,
  lanes, and streams are the ones it has today, and every chunk line is land meeting land.
- **The houses are outdoor vaults** in the campaign's `vaults/`, `turns =
  false`. A vault already holds terrain, objects, and creatures with their patrols, so it holds
  walls, doors, furniture, and a villager at home.
- **A world.toml table of its own names them**, so `[[surface]]`'s required `level` stays as it
  is:

  ```toml
  [[outskirts]]
  town = "ceaptun"     # the placed level whose record the chunk takes
  chunk = [19, 28]
  vaults = ["ceaptun_east_cottages"]
  ```

  A vault so named is `pinned`, as a vault a branch level names is, and `ruins_of` leaves pinned
  vaults out (today it would draw a campaign's outdoor vault as a ruin in any land).

- **The generator sites each vault** as the steading sites its farm (`steading.rs::site`:
  clear, dry, level ground, `MARGIN` off the rim), after the courses and before anything grows.
  The `middle` term is measured to the side that faces the core's chunk, so the houses lie
  toward the town. **Only a clear site is used**: a vault cannot shrink as a steading's plan
  does, and stamping on a blocked site would lay its cells `Fixed` over a road or stream already
  laid. With no clear site the attempt fails and the next is made; on the last attempt (which
  cannot fail) that vault is left out of the chunk for the run. A load check refuses a vault
  that does not fit the square inside `MARGIN`. The track from the house door to the nearest road
  or lane is the steading's track. Where the houses lie in the chunk changes from run to run,
  like the land around them (Q4). A villager's patrol must fit the open ground: on the last
  attempt a spawn whose route fails is dropped (`mapgen/local/mod.rs`).
- **The chunk's record is the town's** (record id `ceaptun`: its name, kind, danger, and
  spawner, which is none for Cēaptūn). So the whole town is one place. Walking between town
  chunks says no arrival line. Walking into any of them from outside says the town's arrival
  line. This is §3.4's "several chunk records may name one level id", used only for a town's
  outskirts (Q3). **Work for the outskirts PR:** `ChunkRecord::id` is documented as the id of the
  level the chunk holds (`world/turn/record.rs`); with outskirts it is the place, and nothing may
  read it as "this chunk is Cēaptūn's map" (the base, the stamp, the per-level steps go by the
  world.toml rows instead). Restocking and the town's outrage read the town from the current
  level (§2); they must read the record at the cell before `town_at` covers the houses.
- **Only on the walk.** A dense level cannot hold them, so outskirts come in after O17b. Nothing
  a quest, service, or shop needs goes in them.

### 3.4 What this adds, counted

| Addition | Size |
|---|---|
| The road-end check: a `dirt_road` run on a placed map's edge is one or two cells, and a placed level on a road square has a road end (#3221) | one load check in `world_data.rs` |
| The placed-level size: fits 120 × 120 with 8 cells of land around | the existing check's number (O16) |
| Water on a placed map's edge refused | one load check (O16) |
| Road ports in line with a stamped level's road ends; other roads and track ends joined by the steading's track | one rule in `ports::place`, one join reusing `road::stubs` and `connect::cheapest_path` (O16) |
| `[[outskirts]]` (`town`, `chunk`, `vaults`): the chunk is among the eight around `town`'s chunk and is a land square (`Content::surface_square`), and each vault fits the square inside `MARGIN` | a new table of three fields in `WorldFile`, its parse, two load checks |
| A vault `[[outskirts]]` names is `pinned`, and `ruins_of` leaves pinned vaults out | one assignment, one filter |
| Named vaults sited in a square on a clear site, under the record of `town` | one call to `site` per vault in the square generator, `middle` measured to a side; the record copied from the core's |
| The town read from the record at the cell (restocking, outrage) | two readers |

There is no new system, data file, or kind of level. The first row of the table above belongs to
#3221, the next three to O16 (every stamped level needs them). The rest belong to an outskirts PR,
built only when a town first needs one.

## 4. What carries over from today's Cēaptūn

Everything in the core's map is stamped with it. Level coordinates stay the level's own, and a
cell (x, y) of the map is world cell (120·18 + ox + x, 120·28 + oy + y), where (ox, oy) is the
centring offset: (15, 44) for 90 × 32. The head pedestal (45, 11) is world cell (2220, 3415).

| What | How it carries over | Who does it |
|---|---|---|
| The buildings' furniture (#3220, branch `caeptun-furniture`) | In the map's cells; stamped with them | nothing new |
| Routes (`route = "E18 W18"`, ...) and doors | Relative to the creature's cell; `validate_route` checks them on the level as today. #3221's roads must not cut a route | #3221 |
| Shops (`area`, `post`, the piles) | `LevelState::stamp` already moves shops, rooms (the Mynster's sanctuary), and objects | nothing new |
| Restocking a shop on a stored chunk | The integrator's O14 note (#3208): `restock_shops` skips a shop on a stored chunk but marks it restocked. Cēaptūn's chunk is the first on the surface with shops | O16, from that note |
| The arrival `@` (46, 17) | The level's start cell, as it is today. The `ceaptun` scenario starts there. How the walk names a start place is O17b's | O17b |
| The 21 pedestals: north row y = 11 at odd x 35..55, the head one at (45, 11); south row y = 20 at x 36..54 (#3219) | Cells of the map. #3221's N and S roads keep off both rows; the gaps below are options, not a rule | #3221 |
| The way down at (63, 27), a roofed `cellar_stairs` in Reeve Leofric's house, and the five cellars at (18, 28, 1..5) (#3219) | The reeve's house stays in the core, so the cellars lie straight under the core's chunk. Stairs are on the record, which the stamp does not move yet: the integrator's O16 note (#3200) moves stairs and seals into `LevelState::stamp` | O16, from that note |
| The per-level steps a made square skips: the stipend servant (40, 27) and the patron (50, 23) (`data/towns/ceaptun.toml`), the lost and found's altar step (`campaign.toml`), the statues the burial places | Each runs when the core's chunk is committed, at the stamped cells (the same integrator note) | O16 |
| The town's faction, goodwill, outrage (`levels = ["ceaptun"]`) | The core's chunk, and any outskirts, carry record id `ceaptun` | nothing new |

**If the rebuild moves today's block inside the map** (rows added above, columns added to the
left), every cell the level and its data name moves with it: the shop areas and piles, the room,
the pedestals and (63, 27), the servant's and patron's `at`, and the tests that name cells. The
PR that does it renumbers them all at once. Adding rows below or columns to the right moves none
of them.

**The crossroads (#3221)** is a level PR on today's dense Cēaptūn and needs nothing of the world
but §3.2's load check. The E–W street (rows 15 and 16) already runs from edge to edge: its last
cells become road ends. The N and S roads are new, cut through the tree rows at the top and
bottom. The gaps clear of pedestals, any of which they can use:

| Road | Gap (x) | In the way |
|---|---|---|
| N | 32..33 | a tree at (32, 12); clean from y 0 to the street |
| N | 59..61 | trees and flowers at x 58..59; the dog's start (59, 12) |
| N | 73..76 | — |
| S | 34..37 | straight at x 34..35 hits the shrine's standing stone (35, 23), at x 36..37 the pedestal (36, 20): a jog at the lane (row 21), or the stone moved |
| S | 65..67 | a tree at (66, 25) |

The square's axis (x 45..47) is closed by the pedestals (45, 11) and (47, 11). On the walk, §3.2
joins all four to the land's roads.

## 5. The other hand-made towns

Each follows §3: one core level in its location's chunk, a road end if its square has a road,
outskirts only when it outgrows its chunk. No outskirts are planned for any of them.

| Level | Size | Roads on the overworld (`levels/ascmearc.toml`) | Has on its edges | Needs |
|---|---|---|---|---|
| Cēaptūn (18, 28) | 90 × 32 | N, E, S, W | the E–W street, flagstones | four road ends (#3221); the race ended inside (O16) |
| Holtwīc (18, 17) | 72 × 26 | S | a one-cell `dirt_road` off its south edge at (30, 25) | widened to two: the S port lines up with it (#3221) |
| Līctūn (19, 32) | 52 × 27 | W; NW and SW diagonal | a one-cell `dirt_road` at x = 1 off its north and south edges (the passing road); nothing on its west edge, and farmland north and south of its square | its N and S exits widened to two, near the west corners: the NW and SW diagonals join them, and the W road joins the nearer one (§3.2) (#3221) |
| Drȳtorr, Wedertorr, Steorratorr (the towers' clearings) | 80 × 32, 72 × 30, 72 × 30 | none | a one-cell track off the south edge (x 40, 35, 35) | nothing: track ends, joined to a way or lane port (§3.2); Steorratorr's lake ended inside (O16) |

Holtwīc's and Līctūn's widening goes in #3221, since its load check refuses them otherwise.

## 6. Where it lands

| PR | What | Red test |
|---|---|---|
| #3221 (after the furniture PR) | §3.2's road-end load check; Cēaptūn's four road ends; Holtwīc's and Līctūn's exits widened (§5) | on a fixture world, a placed level on a road square with no road end is refused, and so is a three-cell `dirt_road` run on its edge |
| **O16** (as the epic plans it) | §3.1's margin and the edges' water (Cēaptūn's race, Steorratorr's lake), §3.2's ports and joins, the stamp moving stairs and seals, the per-level steps on commit, the restock note | O16's own: "Cēaptūn's chunk: its border joins the land on all four sides", plus: on a fixture, a stamped level's road port lines up with its road end, and a placed level with water on its edge is refused |
| Outskirts (only when a town first needs one, after O17b) | §3.3: `[[outskirts]]`, its checks, `pinned`, siting on a clear site, the town's record, the two readers | on a fixture, an `[[outskirts]]` vault is placed in its chunk on a clear site, a step from the core's chunk into it says no arrival line, and an outrage started there turns the town's faction |

## 7. The owner's decisions

The owner, 2026-12-07: "go with recommendations for the 3226". Each question is decided as
recommended: **Q1 a, Q2 b, Q3 a, Q4 a**.

| # | Question | Options | Recommendation (decided) |
|---|---|---|---|
| Q1 | How big is "the rebuild"? | **a.** Today's town plus the crossroads and furniture: one chunk, outskirts only when a later issue adds houses. **b.** Grow the core now toward 104 × 104 with more streets and houses: still one chunk. **c.** b, plus outlying houses in some neighbouring chunks once the walk is live | **a**: it answers #3221 and #3222 with no new content. b and c are content issues, filed when wanted |
| Q2 | How does an overworld road meet the town? | **a.** The port stays where the router's hash puts it, and the road bends through the margin to the road end by `cheapest_path`. No router change. **b.** The port is placed in line with the road end, and the road runs straight from the rim into the town (§3.2) | **b**: a real crossroads, which is what #3221 asks for. It is one rule in `ports::place`, and it needs no path round the town on the straight sides |
| Q3 | Which place is an outlying chunk? | **a.** The town's: one place, its danger, no wild spawns, no arrival line between town chunks. **b.** The land's own: wild beasts and its own danger, with only the houses belonging to the town | **a**: "the town can be 1-9 chunks big" |
| Q4 | Where do outlying houses stand? | **a.** Sited by the generator (the steading's `site`, toward the core), so the place changes from run to run with the land. **b.** At a cell the author gives. The land must then route its roads and streams round a fixed claim it cannot see before the seed | **a**: it reuses `site`, and a clear site keeps the house off the roads and streams; the cost is that a house with no clear site is left out on the last attempt (§3.3) |
