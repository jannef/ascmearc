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

**The owner's answers to the first draft** (2026-12-03), worked in below:

1. **Walking and world-map travel take roughly the same time**; fast travel may be a little
   slower than walking (§4.8).
2. **Passages are spatial.** No way is declared non-spatial: the levels the player walks on have
   a depth, and a staircase may span several depths (§5.2, §5.3).
3. **Tunnelling into a hidden dungeon marks it on the map**: "if they sequence break they
   sequence break" (§5.8).
4. **Ore in open rock is unlimited**, with no limit or balance machinery for tunnelling: "nobody
   is going to tunnel thousands and thousands of squares to do that. If they do, nice" (§5.8).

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
  80 steps across (8 minutes) on foot and 45 minutes on the map. The map's clock becomes the
  walk's, a quarter slower (§4.8), which moves encounters, hunger, and the travel tables.
- **The content's geography is not consistent in three dimensions.** Ūtgang climbs from Fyrdelf
  12 to the surface in three floors and six squares; the Skeul Hir joins Lytelscræf 2 to Gimmwīc,
  thirty squares apart, with one floor 120 cells wide. Stairs that span several depths fix
  Ūtgang; the Skeul Hir is relaid as a passage thirty squares long (§5.3).
- **Squares that have no local area today** (rivers, lakes, mountains, the volcano, towns) need
  land to walk on, and hand-made outdoor levels (Cēaptūn is 90×33, a square is 80×40) must meet
  their neighbours at their borders (§4.2).
- **Saves on the web**, which live in `localStorage` and must stay small however far the player
  walks (§6).

**Size, honestly:** question 1 is about 12 PRs (three of them large), question 2 about 10 more
on top of it; together roughly the size of the engine replacement. **Recommendation:** do the
chunked level and a two-square walking proof first (§9); land the clock (§4.8) with the walk,
before anything else the player sees; treat the underground as a second project that starts only
once the surface walk has been played.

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

**The owner's answer** (2026-12-03): the two take roughly the same time, and travel on the map
may be a little slower than walking. Bigger squares (a square 450 cells across to match the
plains' 45 minutes, and every landscape has its own number) and a slower turn outdoors (fights,
fire, and statuses are timed in seconds) were rejected in the first draft (§10).

**The rule.** An overworld step costs what walking the square costs, times a **map factor**:

    map step = cells along the step's axis (80 east-west, 40 north-south, 80 diagonally)
             × 6 s × the landscape's walk_percent / 100
             × map_percent / 100

- `walk_percent` per overworld terrain (data, replacing `travel_minutes`) is the average step
  price of crossing that landscape on foot: 100 for open grass and road, more where trees, scrub,
  or bog force detours and slower ground. A test generates squares of each landscape and checks
  that the cheapest crossing on foot lies within a band of the stated number, so the data cannot
  drift from the generators.
- **`map_percent = 125`** (data, `data/world.toml` `[walk]`): the map is a quarter slower than the
  best walk. It stands for what the map does not model (taking the usual way rather than the
  straight line, stopping to get one's bearings), and it is small enough that nobody walks to
  save time: the pass to Cēaptūn by road is about 48 minutes on foot and an hour on the map.
  Plains: 10 minutes a square on the map east-west (was 45); forest at perhaps `walk_percent`
  150, 15 (was 90). Crossing the whole Ascmearc east-west is about 20 hours on open land, not 90.
- The road's lead over open land shrinks to what it is on foot (a road and grass both cost 100 a
  step; the road is only straighter). If roads should matter more, a road cell can cost less
  than 100 to walk; that is a tuning choice, not part of this design.
- The north-south crossing being half the east-west one is a visible quirk on the map; it is the
  same stretch the light has.

**What retunes, in the same step, all in data:**

- **Encounters.** Chances are per hour of travel (`data/encounters.toml` `[rate]`, × the step's
  time). With steps four to five times shorter, each landscape's rate is multiplied by its old
  minutes over its new ones, so the encounters per square crossed stay as today (plains 300 → about
  1,350 basis points an hour). On the walk the roll is per square entered (§4.9), the same number.
- **Hunger** burns by time (`data/hunger.toml`, a point a game minute), and stays so: a journey
  costs about a quarter of today's food. That is the correct consequence; the food prices and
  the starting rations are checked against a journey's new length, not the burn rate.
- **The travel tables**: the wiki's terrain table (minutes per square) is regenerated from
  `walk_percent` and `map_percent`; the travel and map pages give the walk's and the map's times
  side by side.
- **Time on the road elsewhere**: quest timers and anything waiting on "days of travel" are read
  against the shorter journeys and loosened or tightened where a quest's pace no longer makes
  sense.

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

**Every level the player walks on has a depth** (the owner, 2026-12-03): a dungeon floor, a
hand-made level under the ground (Gimmwīc), and the walk (depth 0). A level occupies exactly one
depth. Each floor gets a **footprint**, the rectangle its generated level covers in world cells,
and a **world depth** `z`.

- **Default**: floor n of a branch is at depth n, its footprint centred under the branch's
  entrance square, so the ordinary branches (Lytelscræf, Cealdhlāw, Fyrdelf, Fennmynster,
  Dēopgang) need no data: each stair crosses one depth. A level plan row may give `z` (its world
  depth) and `at = [dx, dy]` (cells, from that centre) instead. A branch's floors keep their order
  (`z` strictly increasing down the branch), and a branch's first floor lies below its way in.
- **Checked when content loads**: no two footprints at one depth overlap (with a margin of rock,
  data), and every footprint lies under squares of the map. The main branches pass on distance
  alone: Lytelscræf (14, 27) and Līctūn's crypts (19, 32) are five squares apart; Fyrdelf (97, 21)
  and Ūtgang (103, 17) six.
- **The floor is stamped into its depth's rock** as the chunks over its footprint are made: the
  floor is generated whole (as today, from its own id's stream, so it is the same floor whether
  reached by stairs or by tunnel; a cache keeps it while its chunks are live) and its cells
  replace the rock's; its `void` is the rock's. Its own edge stops being unbreakable: the level's
  edge is now rock like any other. The floor keeps its level id for everything that names it
  (quests, arrivals, the danger by floor); the depth's level holds it as a region.

**Stairs span depths.** A stair joins a cell of one level to a cell of another, and the two may be
several depths apart. Its two ends are places in the world: (x, y, z) at the top and (x′, y′, z′)
at the bottom, z′ > z. A stair's **run** (how far its bottom lies from its top across the map) is
bounded by its **drop**: |x′ − x| and |y′ − y| at most `stair_run` cells per depth crossed (data,
`data/underground.toml`; proposed 40, a long flight cut into the rock). The content check reads
each link's two ends from the plans (a generated floor's stairs are placed by its generator, so
the check runs on the generated floors in a test, and the generator is asked to put a stair
within its allowed area: the same kind of request #2640's edge contracts make at a border).

- **What lies in the skipped depths: rock.** A stair from depth 3 to depth 6 passes depths 4 and 5
  without a level of its own: they are ordinary rock chunks there, with their veins and caves, and
  a player can dig into them. The stair's own way through them is not modelled (no shaft cells):
  it is a narrow cut a digger does not meet. Modelling the shaft was considered and rejected (§10).
- **Digging down from a floor meets the next floor at the right depth.** From a floor at depth 3,
  `dig:>` opens depth 4 (rock), again depth 5, and the third dig down opens depth 6 at the same
  (x, y): if that cell lies in the next floor's footprint, the digger comes out in that floor (on
  open ground, or in its rock, to dig on sideways), and arrives as by its stairs (§5.5). The three
  depths take three digs; the stair takes one walk down. Under no footprint, the digger is in the
  rock of depth 6, and the floor is somewhere beside them.
- **A long stair takes its time.** Taking a stair costs the walk along it: its run in cells plus
  `stair_depth_cells` per depth crossed (data, proposed 10), at the walk's step time. A stair of
  one depth and no run costs as today's step; Ūtgang's are a few minutes each. Followers come
  along as today (`stair_followers.rs`); the level left freezes as any level left does.

### 5.3 The ways that span many depths

There is no non-spatial escape hatch (the owner, 2026-12-03: "passages are spatial"). The cases
the first draft put behind one:

- **Ūtgang** climbs from Fyrdelf 12 (depth 12, under (97, 21)) to the surface at (103, 17) in
  three floors 80 wide. Its floors go at **depths 3, 6, and 9**, and its four stairs (the surface
  to floor 1, 1 to 2, 2 to 3, floor 3 down to Fyrdelf 12) each cross three depths. The 480 cells
  east are covered by the floors' own width (three times 80) and the stairs' runs (about 60 cells
  each, inside the 120 that three depths allow). The data is `z = 3`, `z = 6`, `z = 9` and an
  `at` per floor stepping west and south from the cave mouth.
- **The Skeul Hir** joins Lytelscræf 2 (depth 2, under (14, 27)) to Gimmwīc (depth 12, under
  (18, 57)), thirty squares south and four east. **It is relaid as a passage thirty squares long
  at depth 7**: one floor, about 1,240 by 30 cells, running under the land from below Lytelscræf
  to a square short of Dēopgang's shaft; its stair up crosses five depths to Lytelscræf 2's hidden
  way down, its stair down five more to Gimmwīc. Scaling its one floor (each of its cells standing
  for several of the world's) was the other choice and is rejected: a scaled floor breaks the one
  coordinate system the owner asked for, so a tunnel dug beside it, a dig down out of it, and the
  squares counted on the way would all disagree with where it is. What relaying costs:
  - **the generator**: the `passage` generator learns a route (a line of world cells, here south
    with a drift of four squares east, taken on diagonal steps) and lays its width along it; generated whole on first visit, about 37,000
    cells, less than the window, and stamped into the forty or so chunks under it;
  - **the content**: its numbers are per floor today, made for 120 cells. Population is already
    per 1,000 cells (`per_1000 = 25`), so it scales with length once `most` is lifted; vaults,
    loot, and chests become per length (data) so the walk is not empty;
  - **the trip**: about 1,240 steps, two hours underground, which is what thirty squares cost; the
    gnomes' way is a long road, as it should be;
  - **its south end** stops a square north of Dēopgang's footprints, which fill depths 1 to 11
    under (18, 57); the overlap check is what tells the author so, and the stair down runs the
    last 40 cells.
- **Gimmwīc** is a hand-made level at depth 12 under its square, stamped into the rock like a
  floor; it takes a `shell` (§5.5) if the gnome town is to be entered only by its ways (§11).

**Endless branches, Pits, towers, and Hellegeat.** Placing them is no harder; keeping rock around
them is, because some are remade:

- **Endless branches** (Grundlēas): floor n is at depth (its entrance's) + n, under its entrance,
  without end; the content check reserves the column under the entrance at every depth for it, so
  nothing else is placed there. But every staircase makes a new floor ("no stair goes twice to one
  place"): a tunnel dug to a floor would find a different floor next time. So each endless floor
  is sealed in a **shell** of unbreakable rock (data, `shell` on the branch; §5.5): it has a depth
  and a place, but it is reached only by its stairs, and nothing is dug into or out of it. Still
  special, then, in one way: its rock is closed.
- **The world has a deepest depth** (`deepest` in `data/underground.toml`, proposed 24: the
  deepest bounded floor is Gimmwīc at 12, with room under it). Digging below it is refused. An
  endless branch goes on below it in its shells; that is fine, because nobody digs there.
- **Towers** go up. Their floors have heights (negative depths) over their clearing's square, and
  there is no rock up there to make: a tower floor stays a level of its own, placed at its height,
  with `tower_wall` its unbreakable shell as today. The clearing, a hand-made level, is stamped into
  the walk like Cēaptūn (§4.2). Digging up from depth 0 into the air is not an action.
- **Pits of a portal branch** (Hellegeat) are the one exception, and not a passage: a Pit is
  opened by a miscast into another place, not dug to. It stays outside the world's coordinates,
  as today.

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
  level, or out of the world's depth range (below `deepest`, §5.3).
- **Through the depths a stair skips**: each dig down crosses one depth, whatever the stairs do
  (§5.2). Between a floor at depth 3 and the next at 6 lie two depths of rock; the third dig down
  comes out at depth 6, in that floor if its footprint is under the digger.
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
  place on reaching it, reaching it by tunnel reveals it too (the same call). **Tunnelling into a
  hidden dungeon marks it on the map** (the owner, 2026-12-03: "if they sequence break they
  sequence break"): arriving on any floor of a hidden branch by any way reveals the branch's
  hidden location, as finding its entrance does, through the same reveal call the arrival makes.
- **Vaults and treasure rooms.** Digging into a vault from behind is already possible inside a
  floor today (greater treasure rooms are designed for it); rock around floors only makes it
  possible from outside. Vaults that must be entered by their door take a `shell`.
- **Mining.** Rock outside floors is not a branch floor, so mining gives finds there, by the
  mining table at the rock's danger, without limit (the owner, 2026-12-03: "nobody is going to
  tunnel thousands and thousands of squares to do that. If they do, nice"). There is no cap, no
  diminishing chance, and no separate rock table: game time and food are the only bound, and that
  is enough.
- **Endless floors** are sealed in their shells and **Pits** are outside the world (§5.3), so no
  tunnel reaches either.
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

1. **The clock (§4.8).** Decided, but the widest-reaching change: encounters, hunger, journeys,
   quest timing, and the wiki all move at once, and `walk_percent` must be measured from the
   generators, not guessed.
2. **The chunked grid refactor.** About 280 places in core read a level's width, height, or
   grid directly. Most are "for every cell of the level" loops that must become "for every cell
   of the window" or "of this region". The perception snapshot, the dump, the client's camera, and
   the map screen all assume a level fits in memory. This is the largest single PR and touches hot
   files; it must land with no behaviour change for dense levels (every snapshot and replay
   unchanged).
3. **Edge contracts (#2640)** must cover every surface square kind and corners, and be
   independent of generation order and attempts. Without them the walk shows seams: a stream that
   stops at a border.
4. **The content's geography (§5.3).** Ūtgang needs depths per floor and stairs placed within
   their run; the Skeul Hir needs the passage generator to follow a route and its content
   retuned for a floor ten times longer; the hand-made towns need open borders. Generators must
   place stairs within an area they are given, which none does today.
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

13. **Footprints and world depths** (M): `z` and `at` in the level plans, every level's depth,
    the overlap check, the deepest depth, towers' heights, Pits left outside.
14. **Stairs that span depths** (M): stairs' two ends in the world, generators placing a stair
    within a given area, the run check (`stair_run`), a stair's time by its run and drop, Ūtgang
    at depths 3, 6, 9.
15. **The Skeul Hir relaid** (M): the `passage` generator along a route, the Skeul Hir at depth 7
    from under Lytelscræf to above Gimmwīc, its population, vaults, and loot per length.
16. **Rock chunks** (M): the generator by band and region, `data/underground.toml`.
17. **Floors in the rock** (L): stamping floors into their depth's chunks, unbreakable edges
    lifted, arrival by any way (with the hidden branch's reveal).
18. **Caves in the rock** (M): hidden pockets and their populations by danger.
19. **Digging down and up** (M): `dig:>` and `dig:<`, holes as stair pairs, the refusal list.
20. **Shells** (S): `shell` in data, endless floors sealed, the closed-shell test.
21. **Saves and budgets for rock** (S): differences only, a long-tunnel save size test; mining in
    rock is today's table at the rock's danger, so it needs no step of its own.
22. **Docs and wiki** (S): `docs/dev/digging.md`, `docs/dev/mapgen.md`, the wiki's digging and
    dungeon pages (the depths of the floors, the mining table for open rock).

**In total**: about 12 PRs for the walk (one XL split into several, three L), about 10 for the
underground; on the order of the engine replacement epic. The underground without the walk is not
much smaller: steps 2 to 4 and 9 are its foundation too.

## 9. Recommendation and the first step

**Do it, in this order, and stop to play after each stage:** the chunked level and window first,
proven on two squares; then the walk across the Ascmearc with its clock (§4.8); the underground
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
- **Keeping the map's times and letting walking be faster**, and **a map five times faster than
  today at exactly the walk's time** (the first draft's recommendation): the owner chose roughly
  equal times with the map a little slower (§4.8).
- **Non-spatial branches** (`spatial = false`, the first draft's escape hatch for the Skeul Hir
  and Ūtgang): the owner ruled passages spatial; stairs that span depths do the work (§5.2).
- **Scaling the Skeul Hir's one floor** to cover thirty squares: a cell standing for several
  breaks the one coordinate system (§5.3).
- **Modelling a long stair's shaft** through the depths it skips (stair cells at each depth, so a
  digger could break into it): every stair would touch several depths' chunks, generators would
  route around shafts, and the gain is a digger finding a stairwell by chance.
- **Generating rock as a fixed whole** (a world-sized grid): 9,600 × 2,400 cells per depth is
  23 million cells; generating on demand and storing only differences is the point.
- **Flowing water, collapses, digging creatures**: their own designs; not needed here.

## 11. Open questions

The owner answered the first draft's four (2026-12-03; worked in above). What is left is a
confirmation of three numbers and choices this draft proposes:

1. **The map factor.** The map at 125 % of the walk's time (§4.8): about an hour on the map for
   the 48-minute walk from the pass to Cēaptūn. Is a quarter "a little slower"?
2. **The Skeul Hir's length.** Relaid at its true length it is a two-hour trek underground with
   its loot and population scaled to match (§5.3). Is that the gnomes' road the owner wants, or
   should it be shorter by moving its ends (Lytelscræf's hidden way down, or where it meets
   Gimmwīc's depth) rather than by scaling?
3. **Gimmwīc's shell.** May players tunnel into the gnome town, or is it sealed so only the
   Dēopgang and the Skeul Hir lead in (recommended: open; a tunnel adds a way, and the town's
   people react to it as to any arrival)?
