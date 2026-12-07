# Ascmearc — Cēaptūn in the seamless world: a town of 1 to 9 chunks

Design for #3222 (part of epic #3025, slice O16), with #3221 (the crossroads) folded in. Written
against `origin/main` at 0e9543fab. Nothing here is built.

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
| How the town's chunks join the land | Every town chunk is made by the land generator with the town's cells as a fixed claim, so **every chunk line, even between two town chunks, is land meeting land** and the rim rule holds unchanged. The overworld's roads end at the core's **road ends**: two cells of `dirt_road` on its map edge, one per road side (§3.2). |
| What carries over | Everything inside the core's map: furniture (#3220), routes, doors, shops, the arrival, the 21 pedestals and the way down at (63, 27) (#3219), the people. Two of O16's open notes apply to it (stairs and seals, and the per-level steps on commit). §4 lists each. |
| The other hand-made towns | The same rule. Each is one core level in its location's chunk, with road ends on its road sides, and outskirts only if one outgrows its chunk. Today all of them fit one chunk, and none needs outskirts (§5). |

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
| The steading sites a hand-made farm in a square: clear, dry, level ground, `MARGIN` = 5 off the rim, near a road port. It always returns a site, and its track joins the road's stubs by the cheapest way round the farm | `mapgen/local/steading.rs` (`site`, `comings`, the module docs' step 4) |
| Outdoor vaults: hand-made pieces in the level-file format (terrain, objects, creatures with their patrols) stamped onto a square's open ground. `ruin = false` is allowed only for a steading's part | `content/vault.rs` (module docs; the check at line 316), `assets/vaults/farmhouse.toml` |
| Cēaptūn's overworld cell (18, 28) has road on all four straight sides and farmland on the four diagonals | `levels/ascmearc.toml` |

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
and one spare (1). The land needs this room to meet its ports and keep the rim contract. Every
hand-made level placed today passes (the largest is 90 × 32).

**The edges.** §9.4's rule (wall or void at a map edge is redrawn to open ground) also covers
water: a stream or race that runs off the map's edge ends inside the map instead, because the
land beyond knows nothing of it. Cēaptūn's mill race (`↓`, columns 86 and 87, every row) is the
one case among the placed levels. #3221's PR redraws it.

### 3.2 The roads: road ends

**A road end** is two adjacent `dirt_road` cells on the core map's edge, the road's look on the
land (`kit.rs`). The core has one on each side where its overworld cell has a road. A load check
on the placed level enforces it. The town's paving (Cēaptūn's flagstones) turns to `dirt_road` for
the last cells before the edge.

On a dense level today, a road end is just where a road meets the edge, and walking off there
works as it does now. On the walk, the land joins each road to its road end:

| The overworld's road | How it joins (Q2's recommendation) |
|---|---|
| On a straight side (Cēaptūn's N, E, S, W) | The road port on that edge is placed **in line with the road end**. Both squares of the edge compute this from world.toml and the level's map, so they still agree. The road runs straight in from the rim to the town |
| At a corner (a diagonal road: Līctūn's NW and SW) | The corner's rim cells as today (`open_corners`). From the cell inside the corner, a road two cells wide joins the nearest road end by the cheapest way round the town. This is the steading's track (`steading.rs` step 4), two cells wide instead of one |

A square without a stamped level is unaffected.

### 3.3 The outskirts: houses in the chunks around

When the core runs out of room, private houses go into the eight chunks around it (the owner).
None of them is a level:

- **The chunk stays a land square of the map**, made by its own generator (Cēaptūn's
  neighbours: road squares on the straight sides, farmland on the diagonals). Its ports, roads,
  lanes, and streams are the ones it has today, and every chunk line is land meeting land.
- **The houses are outdoor vaults** in the campaign's `vaults/`, `ruin = false`, `turns =
  false`. A vault already holds terrain, objects, and creatures with their patrols, so it holds
  walls, doors, furniture, and a villager at home.
- **A world.toml row names them:**

  ```toml
  [[surface]]
  chunk = [19, 28]
  vaults = ["ceaptun_east_cottages"]
  part_of = "ceaptun"
  ```

- **The generator sites each vault** as the steading sites its farm (`steading.rs::site`:
  clear, dry, level ground, `MARGIN` off the rim). The `middle` term is measured to the side
  that faces the core's chunk, so the houses lie toward the town. `site` always returns a site,
  so a named vault is always placed, and the last attempt still cannot fail. The track from the
  house door to the nearest road or lane is the steading's track. Where the houses lie in the
  chunk changes from run to run, like the land around them (Q4).
- **The chunk's record is the town's** (record id `ceaptun`: its name, kind, danger, and
  spawner, which is none for Cēaptūn). So the whole town is one place. Walking between town
  chunks says no arrival line. Walking into any of them from outside says the town's arrival
  line. `town_at` (goodwill, outrage, restock) covers the houses. This is §3.4's "several chunk
  records may name one level id", used only for a town's outskirts (Q3).
- **Only on the walk.** A dense level cannot hold them, so outskirts come in after O17b. Nothing
  a quest, service, or shop needs goes in them.

### 3.4 What this adds, counted

| Addition | Size |
|---|---|
| The placed-level check: fits 120 × 120 with 8 cells of land around, and has a road end on each road side | two load checks in `world_data.rs` |
| Road ports in line with a stamped level's road ends; diagonal roads joined by the steading's track, two wide | one rule in `ports::place`, one join reusing `road::stubs` and `connect::cheapest_path` |
| `[[surface]]` rows with `vaults` and `part_of`: the chunk is among the eight around `part_of`'s chunk and is a land square (`Content::surface_square`) | two optional fields, one load check |
| `ruin = false` allowed on a vault that a world.toml row names | one condition in `content/vault.rs` |
| Named vaults sited in a square, under the record of `part_of` | one call to `site` per vault in the square generator, `middle` measured to a side; the record copied from the core's |

There is no new system, data file, or kind of level. The first two rows belong to O16 (every
stamped level with roads needs them). The last three belong to an outskirts PR, built only when
a town first needs one.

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
| The 21 pedestals: north row y = 11 at odd x 35..55, the head one at (45, 11); south row y = 20 at x 36..54 (#3219) | Cells of the map. #3221's N and S roads keep off both rows (the N road can use the gap at x 32..33 north of the lane, the S road the gap at x 34..37) | #3221 |
| The way down at (63, 27), a roofed `cellar_stairs` in Reeve Leofric's house, and the five cellars at (18, 28, 1..5) (#3219) | The reeve's house stays in the core, so the cellars lie straight under the core's chunk. Stairs are on the record, which the stamp does not move yet: the integrator's O16 note (#3200) moves stairs and seals into `LevelState::stamp` | O16, from that note |
| The per-level steps a made square skips: the stipend servant (40, 27) and the patron (50, 23) (`data/towns/ceaptun.toml`), the lost and found's altar step (`campaign.toml`), the statues the burial places | Each runs when the core's chunk is committed, at the stamped cells (the same integrator note) | O16 |
| The town's faction, goodwill, outrage (`levels = ["ceaptun"]`) | The core's chunk, and any outskirts, carry record id `ceaptun` | nothing new |

**If the rebuild moves today's block inside the map** (rows added above, columns added to the
left), every cell the level and its data name moves with it: the shop areas and piles, the room,
the pedestals and (63, 27), the servant's and patron's `at`, and the tests that name cells. The
PR that does it renumbers them all at once. Adding rows below or columns to the right moves none
of them.

**The crossroads (#3221)** is a level PR on today's dense Cēaptūn and needs nothing of the world.
The E–W street (rows 15 and 16) already runs from edge to edge: its last cells become road ends,
and it crosses the mill race by a bridge. The N and S roads are new, cut through the tree rows
at the top and bottom. On the walk, §3.2 joins all four to the land's roads.

## 5. The other hand-made towns

Each follows §3: one core level in its location's chunk, road ends on its road sides, outskirts
only when it outgrows its chunk.

| Level | Size | Roads on the overworld (`levels/ascmearc.toml`) | Needs |
|---|---|---|---|
| Cēaptūn (18, 28) | 90 × 32 | N, E, S, W | four road ends (#3221) |
| Holtwīc (18, 17) | 72 × 26 | S | one road end on its south edge |
| Līctūn (19, 32) | 52 × 27 | W; NW and SW diagonal | one road end on its west edge. The diagonals join it (§3.2) |
| Drȳtorr, Wedertorr, Steorratorr (the towers' clearings) | 80 × 32, 72 × 30, 72 × 30 | none | nothing |

Each needs its road end in its own level PR, checked by §3.2's load check once O16 lands. No
outskirts are planned for any of them.

## 6. Where it lands

| PR | What | Red test |
|---|---|---|
| #3221 (after the furniture PR) | Cēaptūn's four road ends, the race ended inside the map and bridged, on today's dense level | the level's four edges each hold one road end, and every route still validates |
| Holtwīc's and Līctūn's road ends | one level PR, both towns | the same, on their road sides |
| **O16** (as the epic plans it) | §3.1's margin, §3.2's ports and joins, the stamp moving stairs and seals, the per-level steps on commit, the restock note | O16's own: "Cēaptūn's chunk: its border joins the land on all four sides", plus: on the walk, each of Cēaptūn's four road ports lines up with its road end, and the way down at (63, 27) is in the chunk at the stamped cell |
| Outskirts (only when a town first needs one, after O17b) | §3.3's rows, the vault check, siting, the town's record | a `[[surface]]` row with a vault in (19, 28) places the vault in that chunk in every one of 3 seeds, and a step from the core's chunk into it says no arrival line |

## 7. Questions for the owner

| # | Question | Options | Recommendation |
|---|---|---|---|
| Q1 | How big is "the rebuild"? | **a.** Today's town plus the crossroads and furniture: one chunk, outskirts only when a later issue adds houses. **b.** Grow the core now toward 104 × 104 with more streets and houses: still one chunk. **c.** b, plus outlying houses in some neighbouring chunks once the walk is live | **a**: it answers #3221 and #3222 with no new content. b and c are content issues, filed when wanted |
| Q2 | How does an overworld road meet the town? | **a.** The port stays where the router's hash puts it, and the road bends through the margin to the road end. No router change. **b.** The port is placed in line with the road end, and the road runs straight from the rim into the town (§3.2) | **b**: a real crossroads, which is what #3221 asks for. It is one rule in `ports::place`, and it needs no path round the town on the straight sides |
| Q3 | Which place is an outlying chunk? | **a.** The town's: one place, its danger, no wild spawns, no arrival line between town chunks. **b.** The land's own: wild beasts and its own danger, with only the houses belonging to the town | **a**: "the town can be 1-9 chunks big" |
| Q4 | Where do outlying houses stand? | **a.** Sited by the generator (the steading's `site`, toward the core), so the place changes from run to run with the land. **b.** At a cell the author gives. The land must then route its roads and streams round a fixed claim it cannot see before the seed | **a**: it reuses `site`, which always finds room, and nothing can clash |
