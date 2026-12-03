# Ascmearc — A continuous world: walking the overworld on foot, and digging through one underground

**Exploratory.** A feasibility study for the owner's review (2026-12-03), not a commitment. The
owner asked, "just for fun", what it would take. Written against `origin/main` at 908255a3d.
Nothing here is built. §8 cuts it into PR-sized steps, §9 says whether and how to start.

**The owner's two questions.**

1. **A correct, continuous overworld.** Keep the world map and its square-to-square travel, and
   keep entering local areas; but also let the player walk on foot, continuously, from Beorggeat
   (the mountain pass) to Cēaptūn, crossing from one square's land into the next without a seam.
2. **A continuous underground in world coordinates.** Put every dungeon floor at a real place
   (x, y, depth), so a player with time could dig from Lytelscræf 3 (the starter cave) to depth 3
   under the volcano through exactly the right number of squares. Rock between the dungeons is
   made on demand in chunks from (run seed, x, y, depth) and stored only where changed.

**The owner's starting model for loading** (2026-12-03): "simulate the current 'chunk' and all
neighbouring chunks, then dynamically load and unload stuff." §4.3 to §4.7 work it out.

It builds on: the overworld and local areas (`docs/dev/overworld.md`, `mapgen/local/`,
`content/overworld.rs`), dungeon branches and level plans (`data/dungeons.toml`,
`content/dungeon.rs`, `docs/dev/mapgen.md`), levels and travel (`world/turn/level.rs`,
`world/levels/travel.rs`, `world/turn/actors.rs`), digging and mining (`docs/dev/digging.md`),
time and the scheduler (`docs/dev/time.md`, `world/turn/schedule.rs`, `world/turn/stride.rs`),
sight, light, and noise (`sight.rs`, `perception/`, `noise.rs`), saves (`docs/dev/saves.md`), and
the parallel design for edge contracts, #2640 (`docs/design/level-generators.md` when its draft
appears). This document does not design edge contracts: it says what it needs from them (§4.2).

## Contents

1. Summary and verdict
2. What exists today
3. The one idea both answers share: a chunked level
4. Question 1: walking the overworld
5. Question 2: one underground in world coordinates
6. Budgets: performance, memory, saves, the web
7. Hard problems and risks
8. The work, as PR-sized steps
9. Recommendation and the first step
10. Rejected ideas
11. Open questions

## 1. Summary and verdict

Both are feasible, and they are the same piece of engineering twice: **a level that is too big
to hold whole, kept as chunks, with only a window of chunks around the player alive.** The
surface becomes one such level (`walk`, depth 0), made of the squares' local areas; each depth
below it becomes another (`rock:1`, `rock:2`, ...), made of generated rock with the dungeon floors
set into it. Every rule keeps working on one level with one coordinate system, because the
seams are in storage, not in the rules.

The hard parts are not the chunks. They are:

- **Time.** Walking a square takes a fraction of what the map charges for it: a plains square is
  80 steps across (8 minutes) on foot and 45 minutes on the map. A correct world needs one of
  them to change, and changing the map's clock moves hunger, encounters, and travel balance (§4.8).
- **The content's geography is not consistent in three dimensions.** Ūtgang climbs from Fyrdelf
  12 to the surface in three floors and six squares; the Skeul Hir joins Lytelscræf 2 to Gimmwīc,
  thirty squares apart, with one floor 120 cells wide. Some ways must be declared not spatial, or
  rebuilt (§5.3).
- **Squares that have no local area today** (rivers, lakes, mountains, the volcano, towns) need
  land to walk on, and hand-made outdoor levels (Cēaptūn is 90×33, a square is 80×40) must meet
  their neighbours at their borders (§4.2).
- **Saves on the web**, which live in `localStorage` and must stay small however far the player
  walks (§6).

**Size, honestly:** question 1 is about 12 PRs (three of them large), question 2 about 9 more
on top of it; together roughly the size of the engine replacement. **Recommendation:** do the
chunked level and a two-square walking proof first (§9); decide the clock question (§11) before
anything the player sees; treat the underground as a second project that starts only once the
surface walk has been played.

## 2. What exists today

**The overworld** is one hand-made level of kind `overworld`, 120×60 squares
(`assets/campaigns/ascmearc/levels/ascmearc.toml`). A step costs the terrain's `travel_minutes`
(road 20, plains 45, grassland 50, forest 90, hills 120, swamp and dense forest 150, a ford 30).
Beorggeat is at (12, 28), Lytelscræf at (14, 27), Cēaptūn at (18, 28), Fyrdelf (hidden) at
(97, 21), the volcano Fyrbeorg at (100..101, 15..16), Ūtgang (hidden) at (103, 17). By road the
pass to the town is six squares, two hours on the map.

**Local areas** (`mapgen/local/`) are 80×40 cells (`SIZE`), one per overworld square whose
terrain has a `local` ground (plains, grassland, road, forest, dense forest, hills, swamp). Each is
generated on the first `>` from `Rng::map(seed, "local:x,y", attempt)`, reading the square's
landscape and its neighbours' roads, rivers, lakes, and land, so a road leaves on the side where
the map's road goes; but nothing makes the two sides of a border agree cell for cell. An area is
left by walking off any edge (`EdgeExit`, the edge rule `world/levels/edge_leave.rs`) or by the
quick leave (`<`, `world/levels/quick_leave.rs`). Once made, it is a whole `LevelState` in
`WorldState::levels`, saved in full. Hand-made outdoor levels (Cēaptūn 90×33, Holtwīc, Līctūn)
take the square's place.

**Levels** are `LevelState` (`world/turn/level.rs`): a dense `Grid<TerrainId>` and `Grid` of
memory sized to the level, and about forty `BTreeMap<Pos, _>` layers (objects, fires, blood,
dug progress, traps, locks, ...). `Pos` is `i32` × `i32`. Actors live in one map by id with an
index by level (`world/turn/actors.rs`). **Only the current level runs**: creatures on other
levels gain no energy (`docs/dev/time.md`), so a level left is frozen until the player returns.
While the player rests, far creatures take coarse turns (`stride.rs`, `STRIDE` 20).

**Dungeon branches** (`data/dungeons/`, `DungeonDef`) are stacks of generated floors,
`<id>:<depth>`, each made on its first visit from the run seed and its id, its size per level plan
(Lytelscræf 60×30, three floors; Cealdhlāw 80×21, six; Fyrdelf 100×36, twelve; Fennmynster
100×40, eight). Stairs are links between level ids (`StairsLink`), not places in space. A branch
may be a way up to another's floor (`below = "fyrdelf:12"`, Ūtgang), end in a hand-made level
(`bottom = "gimmwic"`, Dēopgang), be endless (Grundlēas, a Pit), or be a tower going up.

**Digging** (`world/crafting/dig.rs`) is sideways only: a wall of `hardness` 600 takes a
pick-axe at Strength 10 sixty turns (six minutes); granite 3000. A level's edge cells never break
(`LevelState::on_edge`). Nobody digs up or down; the only way between levels is the stairs.
`void` is solid rock, never seen, which shows a `wall` face when opened. Mining gives finds by the
wall's band, nothing off a branch floor (`mine.rs`); veins are placed by `mapgen/vein.rs`.

**Sight, light, noise.** Sight is capped at `VIEW_RADIUS` 40 cells; the biggest light in
`data/lights.toml` has radius 20; a noise reaches at most `MAX_REACH` 30 cells (`noise.rs`).
Presentation reads the perception snapshot only.

**Budgets that exist.** `cargo xtask bench-turns`: the vast level (420×300, 126,000 cells, many
lights and patrols) is budgeted 16 ms a turn; ordinary levels 5 ms.

## 3. The one idea both answers share: a chunked level

A **chunked level** is a `LevelState` whose terrain, memory, and position-keyed layers are held
per chunk instead of in one dense grid, over a very large coordinate range, with only some chunks
present. Everything that takes a `Pos` on a level keeps working; what changes is how the level
stores and finds a cell.

- **A chunk is one square's footprint: 80×40 cells** (the local area's size, so today's local
  generator makes a surface chunk unchanged in shape). Chunk (cx, cy) covers cells
  `[80·cx, 80·cx+80) × [40·cy, 40·cy+40)`. Underground chunks use the same size, so the rock
  under a square is the chunk under it at every depth.
- **Storage.** `Grid` on `LevelState` becomes an enum: `Dense` (every level today, unchanged) or
  `Chunked` (a `BTreeMap<ChunkId, Box<Chunk>>` of dense 80×40 grids). The `BTreeMap<Pos, _>`
  layers stay as they are: keyed by world cells, they already work on any range; unloading a
  chunk moves its entries out into the chunk's stored record (`BTreeMap::range` over the chunk's
  rows), loading moves them back. The actor index gets a second key, the chunk, beside the level.
- **A chunk is in one of three states**: *unmade* (never generated; it exists only as a pure
  function of the seed and its place), *stored* (made once, now unloaded: only its differences
  from the generated chunk, the player's memory of it, and the things in it are kept), and *live*
  (in memory, simulated).
- **Coordinates.** The surface walking level spans the overworld's 120×60 squares: 9,600 × 2,400
  cells. Depth d is the chunked level `rock:d` over the same range. One world cell is (x, y, d).
- **Determinism.** Chunks are generated from keyed streams (`Rng::map(seed, "walk:cx,cy",
  attempt)`, `Rng::map(seed, "rock:d:cx,cy", 0)`), never from the order of visits, so a chunk
  made late is the chunk made early. The set of live chunks is part of the world state (§4.7).

What does not change: one current level, its scheduler, perception reading the current level,
stairs as links between levels. The surface walk and each depth are just levels.

## 4. Question 1: walking the overworld

### 4.1 Scale and the two kinds of travel

A square is 80×40 cells. Tall glyphs make that square on screen, but in the rules a cell is a
cell, so crossing a square east-west is 80 steps and north-south 40 (the owner accepted the same
stretch for light, which is oval for the same reason). The walk from Beorggeat to Cēaptūn is six
squares east, about 480 steps by road.

Both kinds of travel stay:

- **The world map** (`m` or a menu entry, the existing overworld level) for long journeys, square
  by square, as now.
- **The walk** (the `walk` level) for everything on foot. `>` on a square drops the player into
  the walk at that square, on the side they came from (today's arrival rule, `reach.rs::arrival`).
  The quick leave `<` returns to the world map on the square they stand in. Walking off a square's
  edge no longer leaves: the next square is simply there. The edge rule and the `EdgeExit` go
  away for the walk (they stay for hand-made levels reached in other ways, if any remain).

The player is always in one place. On the walk, their square on the map is the square under
them; on the map, their place on the walk is the arrival point.

### 4.2 How squares agree at their edges

This is #2640's work, not this design's; the walk needs these things from it:

1. **An edge contract per border, keyed by the border** (the two squares and the side), drawn
   from its own stream before any attempt of either square, so it does not depend on which square
   is made first or how many attempts either needed. A stream that crosses, a road, a river band,
   a forest's edge, an open strip of grass: each is "at these cells of this border".
2. **Corners too**: the four squares at a corner agree on its cell.
3. **Every surface square kind**, not just the seven with local ground today: rivers (water
   across, a bridge or a ford where the map has one), lakes (deep water to the shore), mountains
   (a cliff face: impassable rock at the surface, with walkable passes where the map has one),
   the volcano, and town squares.
4. **Hand-made levels as fixed neighbours.** Cēaptūn, Holtwīc, and Līctūn are stamped into the
   walk at their squares (centred; Cēaptūn's 90 columns overhang its square by five on each
   side, which its neighbours treat as a `Fixed` claim, like a vault). Their border cells are
   read as the contracts of the squares around them. Their maps need open borders: today their
   edges are "walk off to leave", so a few need redrawing where a wall or a void meets the edge.
5. **Validation by contract.** Today an area is checked reachable from its ways out. On the walk,
   each square checks that every open stretch of every contract is reachable from every other
   inside the square; then the whole walk is connected wherever the map is, by induction, with no
   global search. An attempt that fails is retried with the same contracts.

### 4.3 The live window

The owner's model, made exact. **The anchor** is a square saved in the world state. **The
window** is the anchor's square and its neighbours. **Hysteresis**: the anchor moves only when
the player stands more than `H` cells outside the anchor square (in either axis); it then moves to
the square the player is in. Walking along a border therefore never loads and unloads on every
step: the player must go `H` cells in before anything changes, and `H` back past the border before
it changes back.

**How big the window must be.** The window must hold every cell that can matter to what the player
sees or what can reach them this turn:

- sight: `VIEW_RADIUS` 40 cells;
- light: a light up to 20 cells beyond the last cell seen can light it (the largest radius in
  `data/lights.toml`);
- noise: 30 cells (`MAX_REACH`), less than sight, so covered;
- a creature that can reach the player in one turn: a step or two, covered.

So the player must be at least 60 cells from the window's edge, in every direction, at the worst
moment (the player `H` cells past the anchor square). East-west, one neighbour is 80 cells: 80 − H
≥ 60 holds for H up to 20. **North-south a square is only 40 cells**, so one neighbour leaves 40 −
H, too little. The window is therefore **3 squares wide and 5 tall** (the anchor, one neighbour
each side east-west, two north-south): 240 × 200 cells, 15 chunks, 48,000 cells, roughly square
in cells as the owner's 3×3 is square on screen. With `H` = 10 the margin is 70 cells east-west
and 70 north-south.

The numbers are data (`data/world.toml`, `[walk] window = [1, 2]`, `hysteresis = 10`), and the
content check refuses a window that does not cover sight plus the largest light plus `H` (so a
bigger light or longer sight later fails the check rather than leaking an unloaded cell into
view).

**When the anchor moves** (after the player's action, before the other actors act), the chunks
that leave the window are stored and the ones that enter are loaded or made. A move east or west
swaps a column of 5 chunks, north or south a row of 3, a diagonal 7 (in, and as many out).

### 4.4 What an unloaded chunk does

**Frozen, then settled.** It is what a level the player has left does today: nothing in it acts
and nothing gains energy. On loading, things already keyed to the clock settle to the present
with no draws and no turns run: fires past their `burn_due`, ice past `ice_until`, statuses and
zones past their end, corpses rotting by age, blood drying. These are functions of (state, now),
so a chunk settled after a day is the chunk run through the day where nothing but time touches
it. Creatures do not walk about while unloaded; they stand where they were, healed by elapsed time
if healing is by time.

A coarse catch-up (running an unloaded chunk's creatures in big strides for the hours missed)
was considered and rejected for the first version (§10): it costs a step's time in proportion to
the time away, and nothing in it is visible to the player except that the deer moved.

Both are deterministic. Frozen is also what the game does today, so no rule changes.

### 4.5 Creatures and the window's edge

- **Ownership.** An actor belongs to the chunk it stands in (the actor index, §3). When a chunk
  is stored, its actors go with it; when loaded, they come back with their energy as it was.
- **The edge is a wall to creatures.** A creature never steps into a chunk that is not live; its
  path-finding sees the window's border as solid. Because the window reaches 60 cells or more past
  the player, a creature chasing them, or fleeing them while in sight, is always inside it. A
  creature that wanders more than 60 cells away from the player and reaches the edge waits there,
  and is stored with its chunk when the anchor moves off.
- **Allies, a companion, a familiar, summons** follow the player and are within sight, so within
  the window. As a rule, an actor whose leader is the player is moved with the player if its chunk
  would be stored (it follows, as stair followers do today, `stair_followers.rs`).
- **Missiles and spells** stop at the window's edge like at a wall; nothing the player does reaches
  past 60 cells anyway.
- **Encounters** while walking (§4.9) are placed inside the window, out of sight.

### 4.6 Perception at the window's edge

The perception snapshot is built from the live window only, and by §4.3 every cell the player can
see, every light that can reach those cells, and every sound they can hear is live. Nothing
unloaded is read. Memory of stored chunks (what the player has seen of them) is kept per chunk
(§4.10) and shown from the chunk's record: the map screen and the scrolling view show remembered
land beyond the window from it, never from the generator (regenerating would show the true land,
not what was seen).

### 4.7 Loading never depends on frames or speed

The live set is a function of saved state: the anchor and the window's data. The anchor moves only
inside the turn pipeline, after an action and before the scheduler runs, so it is part of the turn
and of the replay. Loading is synchronous inside core: a turn that moves the anchor makes the new
chunks before the next actor acts. Core never asks how long anything took.

The client may **prefetch**: chunk generation is a pure function of (seed, chunk), so a client
thread may make the next ring's chunks ahead of time into a cache that core reads instead of
generating. The cache is not state (not saved, not hashed); a cache miss only makes the step
slower. On the web, with one thread, there is no prefetch, and a step that moves the anchor pays
for up to seven chunks (§6).

### 4.8 Time: the map and the walk must agree

Today a square on the map costs `travel_minutes` (plains 45); on foot it is 80 steps of 6 s on
ground of move cost 100, **8 minutes** east-west and 4 north-south. Road 20 minutes on the map,
8 on foot; forest 90 on the map, perhaps 12 on foot around the trees. The pass to Cēaptūn is two
hours on the map, under fifty minutes on foot. A correct world cannot have both, or the player
walks everywhere to save time.

The options:

- **(a) The map charges what the walk takes.** An overworld step's price becomes the walk's: the
  square's cells along the axis of the step (80, 40, or 80 diagonally) × 6 s × the landscape's
  average step price (`walk_percent` per overworld terrain in data, replacing `travel_minutes`).
  A test generates squares of each landscape and checks that the cheapest crossing is within a
  band of the stated number. The map becomes about five times faster in game time: crossing the
  whole Ascmearc east-west is about 16 hours, not 90.
- **(b) Bigger squares.** A square 450 cells across would match the plains' 45 minutes, but every
  landscape has its own number and a square has one size; and the walk from the pass to the town
  would be 2,700 steps. Rejected.
- **(c) A slower turn outdoors.** Rejected: fights, fire, and statuses are timed in seconds.
- **(d) Accept the gap**, and call the map's time "the long way" (resting, finding the way). Not
  correct, which is what the owner asked for.

**Recommendation: (a).** It is the only one that is correct by construction, and nothing is frozen
before 1.0. What it moves, all in data and all to retune in the same step: encounter chances are
per hour of travel (`data/encounters.toml`), so they become per square or are scaled; hunger and
fatigue per hour make the map cheaper in food; quest timers and the calendar's pace of a journey
shorten; the wiki's travel tables change. The north-south crossing being half the east-west one
is a visible quirk on the map; it is the same stretch the light has.

### 4.9 The world while walking

- **Time and sky** run as on any level: the walk is sky-exposed, with the day, the moons, and the
  weather.
- **The world map** while walking shows the overworld level's memory; each square the player sets
  foot in is marked seen on it, and the overworld's sight (`daylight::overworld_sight`) is not run
  while walking. The map's player marker is the square under them.
- **Encounters.** The map's encounter roll (`World::watch_roll`, per hour) becomes, on the walk, a
  roll per square entered (the anchor's move is not the trigger: the square under the player is),
  from the same tables by the same keyed stream, with the party placed in the window out of sight,
  on the side the table says. The local area's own residents (deer, the wild beast) are the
  chunk's population, as today.
- **Quests, reveals, places.** Hidden locations, places, and regions are by square; they are found
  on the walk as on the map: standing on the square and seeing its cell.

### 4.10 Saves

Today a visited local area is a whole `LevelState`: its terrain grid, memory grid, and layers, a
few tens of kilobytes serialized. On the walk, a stored chunk keeps only:

- **terrain differences** from the generated chunk (`BTreeMap<Pos, TerrainId>`; a dug wall, a
  burnt bush, a door opened);
- **memory**: one bit per cell seen (400 bytes for a square) plus the few cells remembered
  differently from the terrain (memory is of what was seen, and the terrain may have changed
  since);
- **the position-keyed layers' entries** in it (objects, blood, fires, traps, ...) and its actors;
- the generated chunk's **attempt number**, so it is remade the same without retrying.

A chunk the player only walked through, changed nothing in, and killed nothing in stores the
seen bits and its creatures (a deer is a few hundred bytes). A run that walks a third of the
Ascmearc (2,400 squares) stores about 2,400 × (400 B + its creatures), on the order of 2 MB
before compression. §6 says why that matters on the web.

Saves stay pinned to the game version; a changed generator invalidates saves as any content
change does today (`docs/dev/saves.md`), which is the reason stored chunks may keep only
differences: the same version regenerates the same chunk.

## 5. Question 2: one underground in world coordinates

### 5.1 Coordinates

World depth d ≥ 1 is the chunked level `rock:d`, over the same 9,600 × 2,400 cells as the walk,
in the same 80×40 chunks. The cell (x, y) at depth d is under the walk's (x, y). The player is on
one depth at a time; changing depth is changing level, as stairs are today.

### 5.2 Placing the dungeon floors

Each spatial branch floor gets a **footprint**: the rectangle its generated level covers in
world cells, and a **world depth**.

- **Default**: floor n of a branch is at world depth n, its footprint centred under the branch's
  entrance square. A level plan row may give `at = [dx, dy]` (cells, from that centre) and `z`
  (its world depth) instead, as data.
- **Checked when content loads**: no two footprints at one depth overlap (including a margin of
  rock, data), and every footprint lies under squares of the map. Today's content passes on
  distance alone for the main branches: Lytelscræf (14, 27) and Līctūn's crypts (19, 32) are five
  squares apart; Fyrdelf (97, 21) and Ūtgang (103, 17) six.
- **The floor is stamped into its depth's rock** as the chunks over its footprint are made: the
  floor is generated whole (as today, from its own id's stream, so it is the same floor whether
  reached by stairs or by tunnel) and its cells replace the rock's; its `void` is the rock's. Its
  own edge stops being unbreakable: the level's edge is now rock like any other. The floor keeps
  its level id for everything that names it (quests, arrivals, the danger by floor); the world
  depth's level holds it as a region.
- **Stairs stay links.** A floor's `<` and the `>` above it are not required to be one above the
  other: a stair is a sloping way whose path is not modelled. Pinning `<` under `>` would need the
  generators to place a feature at a given cell (the same kind of request #2640's edge contracts
  make at a border); worth doing later, not needed to dig. What the player could notice: digging
  straight down beside a `>` does not come out by the `<` below. Nobody will, in practice.

### 5.3 What does not fit, and the escape hatch

Some ways in the content are not geometry:

- **Ūtgang** climbs from Fyrdelf 12 (world depth 12, under (97, 21)) to the surface at (103, 17)
  in three floors 80 wide: twelve depths and about 480 cells east in three steps. It fits only
  with long sloping stairs (allowed by §5.2) and world depths given per floor (`z = 9, 5, 1`, or
  as the author likes).
- **The Skeul Hir** joins Lytelscræf 2 (under (14, 27)) to Gimmwīc (the bottom of Dēopgang,
  under (18, 57), about depth 12) with one floor 120 cells wide: the real distance is thirty
  squares north-south, 1,200 cells. It cannot be placed honestly as it is.
- **Endless branches and Pits** (Grundlēas, a Pit) are never the same twice and keep only the
  current floor.
- **Towers** go up, not down; **Hellegeat** is a portal branch shared by campaigns.

**The escape hatch: `spatial = false`** on a branch (data; the default for endless branches,
Pits, towers, and Hellegeat). A non-spatial branch's floors are levels as today: no footprint, no
rock around them, digging out of them stops at their edge as now. Whether the Skeul Hir becomes
non-spatial (a magic way, which suits the gnomes) or is rebuilt as a long passage is a content
choice (§11).

### 5.4 Rock chunks

A rock chunk is made from `Rng::map(seed, "rock:d:cx,cy", 0)`, needs no validation (nothing in
rock has to be reachable), and so never retries. What it holds, by bands of depth and by the land
above (the square over it: under mountains granite, under the volcano heat and lava, under the
fens water), all in data (`data/underground.toml`):

- **the rock itself**: `void` that shows its `wall` face when opened, with granite and other
  hardnesses by band;
- **veins**, placed as `mapgen/vein.rs` places them in floors today, by a density per band;
- **hidden caves**: small pockets made by a cave generator, kept a margin inside the chunk so they
  never cross its edge (no contracts underground in the first version), with a population by
  danger (below);
- **water and lava pockets**: still terrain, as a floor's are today (no flooding: nothing in the
  game makes water flow into a dug cell, and this design adds none).

**Danger, not depth** (the owner's rule for loot and arrivals): a rock chunk's danger is a data
function of its band and the region above it, and everything in it (cave populations, the
mining table's danger) reads that danger. Depth places the bands; it decides nothing else.

### 5.5 Digging, sideways, down, and up

- **Sideways** is today's dig, on the chunked level: rock is breakable everywhere except where data
  says not (a footprint's `shell`, below).
- **Into a dungeon floor**: the tunnel meets the floor's rock and then its rooms. Arriving on a
  floor's cells by any way calls the same arrival as the stairs do (the floor's arrival line, the
  branch counted as entered, `branch_open`), one direct call from the crossing into the
  footprint, not an event.
- **Down and up** are new actions on the dig: `dig:>` and `dig:<` (the dig's direction prompt
  takes `>` and `<`). Digging down at (x, y, d) takes `dig_down_percent` (data) of the cell's
  hardness, then makes a rough way down (`hole`, a stairs-down terrain) at (x, y, d) and a rough
  way up at (x, y, d + 1), opening that cell (making its chunk if unmade). Up is the same
  mirrored. A hole is a stair pair, so followers follow and creatures may use it as they use
  stairs. Refused where the other end is not plain rock or open ground: under a lake or river
  (water would have to come down), into a building (a town's, a tower's floor), into a hand-made
  level, or out of the world's depth range.
- **To the surface**: digging up from depth 1 opens onto the walk at (x, y). The walk is depth 0.

**Footprints that must not be dug into** (a lock-and-key dungeon of #2640 with unbreakable walls,
a vault of `tower_wall`) give `shell = "<terrain>"` in data: the rock cells around the footprint
are made of that unbreakable terrain, so the only ways in are the designed ones.

### 5.6 What is simulated

Only the player's depth, in the same 3×5 window of chunks as the walk (sight and light underground
are bounded by the same numbers). The depths above and below are frozen, exactly as other levels
are today: noise does not pass through rock between depths, nothing falls, and nothing digs but
the player. Treating "the levels above and below" as part of the window was considered: it would
triple the live cells for nothing the player can perceive (§10).

### 5.7 Saves

Rock chunks are stored only once something in them changes: a dug cell, a dropped object, a cave
whose creatures were met. A stored rock chunk is its differences (dug cells and their `dug`
progress, opened faces), its seen bits, and its layers' entries, as in §4.10. A tunnel of 6,880
cells is 6,880 terrain differences (a few bytes each) and the seen bits of the chunks it crosses:
about 87 chunks × 400 B for the bits; well under a megabyte.

### 5.8 Conflicts with the game's rules

- **Never softlock the win.** Digging adds ways; it removes none, as long as nothing dug can
  close a way (no flooding, no collapse: neither exists). Holes are refused where they would break
  a level that cannot be remade (hand-made levels, buildings). A hole in a dungeon floor's room is
  a new stair, nothing more. The victory's story conditions must count arrival by any way
  (§5.5), so a player who tunnels in is not stranded in a story that waits for the stairs.
- **Hidden places and quests.** Fyrdelf is hidden until a quest; a digger can reach it without the
  quest. That is a bypass, not a softlock; it costs weeks of game time (§5.9). If a quest reveals a
  place on reaching it, reaching it by tunnel reveals it too (the same call). Whether a tunnel into
  a hidden dungeon should mark its entrance on the map is a choice (§11).
- **Vaults and treasure rooms.** Digging into a vault from behind is already possible inside a
  floor today (greater treasure rooms are designed for it); rock around floors only makes it
  possible from outside. Vaults that must be entered by their door take a `shell`.
- **Mining.** Rock outside floors is not a branch floor, so mining gives finds there. That makes
  ore unbounded in principle, bounded by game time and food; the bands' chances can be set lower
  in rock than in floors (data). Nothing else in the game is unbounded the same way (§11).
- **Endless and Pit floors** are non-spatial (§5.3), so no tunnel reaches their current floor.
- **Danger** of rock is by band and region (§5.4), never by the player.

### 5.9 The owner's example, counted

Lytelscræf 3 is under (14, 27); depth 3 under the volcano is under (100, 15). The difference is
86 squares east and 12 north: 6,880 cells east-west and 480 north-south, so 6,880 cells to
dig (diagonal steps take the north-south part for free). At a pick-axe and Strength 10 on ordinary rock (hardness 600,
six minutes a cell), that is about 690 hours, **some 29 days of digging**, less with Mining,
Tunneler, a Delving affix, and caves on the way, much more through granite. Food and rest come on
top. It is a feat, which is what the owner described.

## 6. Budgets: performance, memory, saves, the web

- **Turn time.** The window is 48,000 cells, under half of the vast level (126,000), which is
  budgeted 16 ms a turn. The work per turn scales with actors and lights in the window, not cells;
  the walk's population is sparse (a few creatures a square). Budget: **5 ms a turn** on the walk
  and in rock, as for an ordinary level, with a new `bench-turns` row (the window at its fullest:
  a town, a road, three squares of forest).
- **Anchor moves.** A move loads up to seven chunks (five for the common east-west move). Generation of one local area today: to be
  measured (it is not benchmarked). Budget: **a step that moves the anchor in under 50 ms on the
  web** (a step's lag the player feels only as a slight stutter, once every 60 or so steps).
  If one area takes more than 10 ms on the web, make the walk's generator cheaper per chunk or
  load a far row a step later (still deterministic: the far row is outside the 60-cell margin, so
  it can be made a turn after the anchor moves, on a rule saved in the state, not on time).
- **Memory.** A live chunk is about 3,200 cells × (terrain 2 B + memory 4 B + light and
  perception arrays): tens of kilobytes; fifteen of them well under a megabyte. Not a concern
  natively or on the web.
- **Path-finding.** Creatures path within the window (240 × 200); a search bounded by the window
  is the same order as on the vast level. Dijkstra over the window for running to stairs works on
  the perception, which is bounded by sight.
- **Saves on the web** are the binding limit: `localStorage` is typically about 5 MB per origin,
  and saves are stored as base64 (a third larger), with the page-hide save encoding the whole
  state. §4.10's two megabytes for a third of the map is too close. The stored chunks need a
  compact form (seen bits run-length encoded, differences only) and a budget: **under 1 KB a
  visited, unchanged square**. If that cannot hold, the web build stores chunk records in
  IndexedDB (larger quota) through the storage backend; that is a storage change, not a core one.
- **Encoding time.** `save::Saving::park` clones the state each turn on the web (microseconds for
  the vast level). Stored chunks are cold data; keeping them in an `Arc`-shared structure keeps
  the clone cheap.

## 7. Hard problems and risks

1. **The clock (§4.8).** The biggest decision and the one with the widest reach: encounters,
   hunger, journeys, quest timing, and the wiki all move. Everything else is engineering.
2. **The chunked grid refactor.** About 280 places in core read a level's width, height, or
   grid directly. Most are "for every cell of the level" loops that must become "for every cell
   of the window" or "of this region". The perception snapshot, the dump, the client's camera, and
   the map screen all assume a level fits in memory. This is the largest single PR and touches hot
   files; it must land with no behaviour change for dense levels (every snapshot and replay
   unchanged).
3. **Edge contracts (#2640)** must cover every surface square kind and corners, and be
   independent of generation order and attempts. Without them the walk shows seams: a stream that
   stops at a border.
4. **The content's geography (§5.3).** Ūtgang, the Skeul Hir, and the hand-made towns need
   content work or the non-spatial flag; each such case is a small owner decision.
5. **Creatures at the window's edge** look odd if the player turns to watch: a fleeing deer stops
   at an invisible line 60 cells away. It is out of sight by construction, but a long-sighted
   talent or a scrying spell that shows far cells must be bounded by the window too (the content
   check of §4.3 covers sight; a spell that shows a far place must not look past the window).
6. **Determinism under change.** A chunk is regenerated from its seed whenever it is loaded and
   not stored; any generator change silently changes chunks of an existing save. The version pin
   already forbids loading such a save; development builds of one version must treat a generator
   change as a save-breaking change (say so in the PR, as for terrain order today).
7. **Multi-level digging.** Holes connect depths without levels being designed for it: a hole
   down into a floor's vault, a layer boss's lair, a shop. Shells and the refusal list (§5.5)
   must be kept with the content; a test walks every footprint's border to check that each shell
   is closed.
8. **The web build.** Single-threaded (no prefetch), small save storage, page-hide encoding.
   Each step's budget must be measured on the web build, not natively.
9. **Scope creep.** Flowing water, collapsing tunnels, creatures that dig, noise through floors:
   each would be its own design. None is needed for either question.

## 8. The work, as PR-sized steps

Sizes: S (a day's work for one agent, under ~400 lines), M (a few hundred to a thousand lines),
L (over a thousand lines or many files), XL (should be split further when planned).

**Question 1: the walk**

1. **Measure** (S). Bench rows for generating one local area of each landscape, natively and on
   the web build; the numbers decide §6.
2. **Chunked grid storage** (XL; split as: the `Grid` enum and chunk store, then the
   per-cell loops by subsystem). No behaviour change: every snapshot and replay unchanged.
3. **Chunk loading and the window** (L): the anchor, the window, hysteresis, storing and loading
   layers and actors, settling clock-keyed state on load, data in `data/world.toml`, the content
   check. Tests: walking a line back and forth over a border loads each chunk once; a replay
   across many anchor moves verifies.
4. **Creatures at the edge** (M): the edge as a wall in path-finding and movement, followers moved
   with the player, missiles and spells stopped.
5. **Edge contracts** (#2640's slices; L in total, not counted here).
6. **Surface squares without a local area today** (L): river, lake, bridge, ford, mountain,
   mountain pass, volcano, town-square generators with contracts.
7. **Hand-made levels in the walk** (M): stamping Cēaptūn, Holtwīc, and Līctūn, their borders as
   contracts, redrawing the borders that are not open.
8. **The walk level itself** (M): `>` into the walk, `<` out to the map, the map's marker and
   marking, encounters per square, the dumps (`dump` with a window layer).
9. **Saves of stored chunks** (M): differences, seen bits, the compact form, the web budget test.
10. **The clock** (M, mostly data): `walk_percent` replacing `travel_minutes`, the crossing test,
    encounters per square, hunger and journey retuning, the wiki's travel tables.
11. **The client** (M): the camera and map screen over a chunked level, memory of stored chunks
    on the map screen, prefetch natively.
12. **Docs and wiki** (S): `docs/dev/overworld.md`, `spec/07-generation.md`, the wiki's travel
    and map pages.

**Question 2: the underground** (after the walk is played)

13. **Footprints and world depths** (M): data fields, `spatial`, the overlap check, the content
    decisions of §5.3.
14. **Rock chunks** (M): the generator by band and region, `data/underground.toml`.
15. **Floors in the rock** (L): stamping floors into their depth's chunks, unbreakable edges
    lifted, arrival by any way.
16. **Caves in the rock** (M): hidden pockets and their populations by danger.
17. **Digging down and up** (M): `dig:>` and `dig:<`, holes as stair pairs, the refusal list.
18. **Shells** (S): `shell` in data and the closed-shell test.
19. **Mining in rock** (S): the bands' chances for rock, the wiki's table.
20. **Saves and budgets for rock** (S): differences only, a long-tunnel save size test.
21. **Docs and wiki** (S): `docs/dev/digging.md`, `docs/dev/mapgen.md`, the wiki's digging page.

**In total**: about 12 PRs for the walk (one XL split into several, three L), about 9 for the
underground; on the order of the engine replacement epic. The underground without the walk is not
much smaller: steps 2 to 4 and 9 are its foundation too.

## 9. Recommendation and the first step

**Do it, in this order, and stop to play after each stage:** the chunked level and window first,
proven on two squares; then the walk across the Ascmearc with the clock decided; the underground
last, as its own project.

**The first step that proves the idea** (after step 1's measurements; steps 2 and 3, small):
a dev scenario `walk2` on a fixture overworld of two plains squares side by side, with a road
crossing their shared border (contract written by hand in the fixture until #2640 exists), a
window of everything plus one stored chunk beyond. It proves:

- crossing the border on foot with no seam, on one level, with one coordinate system;
- a deer that wanders off is stored with its chunk and is where it was when the player comes
  back;
- the anchor's hysteresis (a line walked back and forth along the border loads nothing new);
- `replay --create` and `replay --verify` across several anchor moves;
- a save after walking holds only the seen bits and the deer for the stored chunk.

If that is clean and the per-step budget holds on the web, the rest is a long but ordinary road.
If the chunked grid refactor (step 2) turns out to touch more than it should, the walk can fall
back to a narrower version: each square stays a level of its own and crossing a border is an
instant level change with the neighbour's arrival cell given by the contract (seamless to walk,
but with sight and creatures stopping at the border). That loses "correct" at the edges and is
not recommended, but it is a cheap thing to have if the full version stalls.

## 10. Rejected ideas

- **Stitching separate levels** at run time (each square its own `LevelState`, the rules taught
  to look across): every rule that takes a position would have to know about neighbours. One
  chunked level puts the seam in storage, where only a few modules see it.
- **A 3×3 window of squares** as the owner first put it: correct on screen, short in the rules,
  because a square is 40 cells north-south (§4.3).
- **Catching up unloaded chunks by coarse turns**: cost grows with time away, nothing visible
  gained; frozen-then-settled is today's rule for other levels.
- **The levels above and below in the window**: nothing the player perceives crosses depths.
- **Bigger squares or slower outdoor turns** to make the clock agree (§4.8).
- **Generating rock as a fixed whole** (a world-sized grid): 9,600 × 2,400 cells per depth is
  23 million cells; generating on demand and storing only differences is the point.
- **Flowing water, collapses, digging creatures**: their own designs; not needed here.

## 11. Open questions

1. **The clock.** Make world-map travel charge what the walk takes (recommended; the map becomes
   about five times faster and encounters, hunger, and journeys are retuned), or keep the map's
   times and let walking be faster?
2. **Ways that are not geometry.** Is the Skeul Hir non-spatial (a magic way, recommended) or
   rebuilt as a passage thirty squares long; and may Ūtgang have long sloping stairs?
3. **Tunnels into hidden places.** Does digging into a hidden dungeon's floor mark its entrance on
   the map (recommended: no; the player does not know where they are until they climb out, which
   already reveals it)?
4. **Ore in rock.** Unbounded but slow (recommended, at lower chances than floors), or only in
   veins placed per chunk?
