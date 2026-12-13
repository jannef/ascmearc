# Ascmearc — Level generators: places made by different algorithms

Design for #2640, written against `origin/main` at 908255a3d (version 0.26.0). Nothing here is
built; §11 cuts it into issues. The research it builds on is #2636. Every statement about what
exists was read from the files named; what could not be checked without building is marked
*(unchecked)*.

**Second draft.** It takes the owner's answers of 2026-12-03 on the PR (seal-stones; seals that
work across dungeons; farmland painted; the dead in hidden caves; the minster as a central room
with four corridors), the owner's decisions on the castle (#2645) and on teleports in puzzle
levels, and the design review on the PR. What the review cut is named in §12.

**The owner's request** (#2640): generators that make places feel truly different, by different
algorithms, not one generator with different shapes or colours. Dungeons: big castle interiors,
towers (exist), the volcano's mines, the sunken minster as a monastery, caverns with hidden
caves for miners, varied outlines, lock-and-key only where walls cannot be broken. Outdoors: a
generator per kind of land. Connections: any feature can be requested at an edge and continues
into the neighbouring square, without generating the neighbour.

**A word on words.** The issue says "recipe". In code and data the thing stays what it is
today, a **generator kind** with its parameters (`GeneratorKind`, `data/generators.toml`):
"recipe" already means crafting (`data/recipes/`). This document says *recipe* for "a kind and
the order it runs its steps in" and adds no type of that name.

## Contents

1. What exists
2. The shared blocks, and how a recipe uses them
3. Dungeon recipes
4. Hidden caves
5. Seals: lock-and-key where walls cannot be broken
6. Outdoor recipes
7. The edge contract
8. Determinism, saves, speed
9. Tests
10. What the player is told; the wiki
11. Order of work
12. Alternatives turned down, and what was cut
13. Questions for the owner

## 1. What exists

| What | Where | What this design does with it |
|---|---|---|
| Seven kinds: `rooms`, `caves`, `tunnels`, `passage`, `mines`, `minster`, `tower`; a level picks one with `generator = { kind = "...", ... }` in its `[dungeon.level]` template or a `[[dungeon.levels]]` row; every tunable is in `data/generators.toml` | `content/generator.rs`, `content/dungeon.rs`, `mapgen/*.rs` | Kept. New kinds and new parameters go in the same tables. Selection in data is already solved for dungeons |
| One attempt loop: the kind builds on a `Canvas` from `Rng::map(seed, id, attempt)`, `build_walls`, `connect::validate`, up to 16 attempts; then traps, secrets, loot, population, chests, gear, veins, each from its own stream | `mapgen/mod.rs` | Kept exactly. New passes after validation take new streams of their own, so a floor without them is its old self |
| `connect.rs`: `flood`, `distances` (walking steps), `cheapest_path` (turn-penalised), `validate` (everything reached without a lock or a secret door; a sealed room exempt if its breach is sound) | `mapgen/connect.rs` | The base of §2's placement and loop passes and of §5's validator |
| Walking distance is used by caves, mines, and the hidden location, but not by `rooms`: its `>` goes by Manhattan distance between room centres, its extra links to *near* rooms at random, and the population keeps a Chebyshev distance from the stairs | `rooms.rs::place_stairs`, `connections`; `population.rs` | Fixed in §2.3 and §2.4 |
| Locks close only dead-end rooms; the key is an object left in an unlocked room. A door breaks to a kick (`sturdiness`), a lock yields to Open lock, a wall to a pick-axe (`hardness` 600) | `rooms.rs::lock_rooms`, `door.rs`, `docs/dev/digging.md` | Left alone on ordinary levels (the owner: ordinary doors get kicked in). §5 is for levels where none of the three works |
| A sealed special room: no door, one breach to dig or blast, found by searching ("The wall here sounds hollow"), kept clear of stairs, keys, creatures, traps, and spawns. A `SpecialRoom` may be any set of cells, not only a box | `treasury.rs`, `content/room_effect.rs`, `world/skills/search.rs`, `docs/dev/special-rooms.md` | §4's hidden caves are sealed rooms of a new effect: the hiding, finding, validation, saving, and dumps exist |
| Ore veins: wall cells laid last from `veins/<level>`, mined with the Mining skill | `mapgen/vein.rs`, `data/mining.toml` | §3.3 (the mine's lodes) and §4 (veins that lead to a hidden cave) |
| The minster: an east–west hall with aisles, side chapels, a crossing, a chancel with an apse, a cloister, a chapter house; then ruin and flood by depth, `rejoin` so no way needs a swim | `mapgen/minster.rs` | The plan is replaced (§3.4); the ruin, the flood, `rejoin`, the fittings, and the parameters that are not the old plan's stay |
| The mines: parallel drives `drive_every` rows apart (12 in data), cross-cuts, walled chambers, natural hollows, lava, timber | `mapgen/mines.rs` | The layout step is replaced (§3.3); the rest stays |
| Local areas, 80×40, one per overworld cell with a land or road `landscape`; left by any edge, back to the overworld cell; entered from the side the player stepped from | `mapgen/local/`, `docs/dev/overworld.md` | Kept. §6 and §7 |
| Six lands, **one algorithm**: `cover.rs` has a function per land, and each is noise patches plus scatter with other shares. Their chances and counts (`features`) are constants in code | `local/cover.rs`, `local/mod.rs::features` | This is the owner's complaint outdoors. §6 gives each land its own algorithm and moves the numbers to data |
| What squares agree on today: the *share* of woods blends toward the neighbour's land; a river or lake lies along the side the overworld has it. What they do not: a road leaves at `junction ± 6`, drawn per square; a brook picks its own two sides and places; a river's width is drawn per square | `local/road.rs`, `water.rs::brook`, `water.rs::sides` | §7 |
| The overworld is hand-made, 120×60. No farm or farmland terrain exists; the campaign design reserves "4 farms and hamlets" as locations. Mountains, the volcano, rivers, and lakes have no local area; a location (town, dungeon mouth, tower) leads to its own level | `campaigns/ascmearc/levels/ascmearc.toml`, `data/terrain/7xx–9xx`, `docs/design/campaign.md` | §6.5, §6.6, §7.5 |
| Wooden gates: `gate_closed` and `gate_open`, a flammable door in a fence | `data/terrain/290`, `300` | §6.5's field gates are these. §5's seal gate is another terrain with another name |
| A teleport lands on any walkable cell without a trap or ice; nothing looks at sealed rooms, so it can land in one (bug #2644, fixed apart from this design: a random landing must be reached from the `<`) | `world/fixtures/trap.rs::lands_on` | §4 needs #2644 merged first; §5.1 adds a level effect that stops teleports altogether |
| Fennmynster is the Mynster's drowned mother house: its altars are the Mynster's on floors 1 to 4 and the Dark's from floor 5 down ("the cult keeps the drowned floors") | `data/dungeons/fennmynster.toml` | §3.4's central room holds the altar the floor's data names; the plan claims no new lore |

## 2. The shared blocks, and how a recipe uses them

**Decision: no pipeline type, no pass registry, no steps listed in data.** A recipe stays what a
generator is today: one function `build(canvas, rng, needs, params)` that calls plain functions
in its own order. What is shared is a handful of small modules those functions live in. Data
picks the kind and its numbers; the order of steps is code, because the order is the algorithm.

The blocks, each a module under `mapgen/`:

### 2.1 Outlines: cut

The first draft had an outline mask (round, ring, crescent, cross, lobes, ragged) as a parameter
on four kinds. No floor in this design asks for one: the castle and the minster draw their own
shape, and the mines' lodes are fixed for the branch, which an outline drawn per floor would cut
across. It is left out until a branch wants one (§12); the section keeps its number so the
review's references still point somewhere.

### 2.2 The site (`site.rs`)

What every floor of one branch shares: the castle's curtain, towers, and which tower each floor's
stairs stand in; the mine's shaft and lodes. A site is a small plain struct per kind, computed at
the top of `build`; it is not saved. It is a pure function of the seed and the branch (its data
included), so floors are still made in any order, as the tower's stairs are known at load
(`Tower::stairs_at`).

**Nothing in a site comes from a finished floor.** Whatever one floor must agree on with the
next (a stair cell) is the site's choice, never the previous floor's result.

**A site cannot be why a floor fails.** A site is the same on every attempt, so a site that left
no room for a floor's named vault would fail all 16. Three rules:

1. **Plots.** The branch's named vaults are data, known when the site is made. The site sets
   aside a *plot* for them: a block of the plan sized for the largest named vault of the branch,
   clear of the curtain, towers, shaft, and lodes. A floor stamps its named vaults in the plot
   first; a floor without one builds over the plot as over any ground.
2. **The site checks itself.** `Site::check` (the plot holds every named vault of every floor,
   the stair cells are clear, the lodes miss the shaft) reads the site and the branch's data
   only. The site is drawn from `site/<branch id>/<n>` for the first `n` in 0..16 that passes.
   That is still a pure function of the seed and the branch.
3. **Load refuses what no seed can fit:** a named vault larger than the kind's least plot at
   the level's size is an error naming the vault and the branch.

If every `n` fails, the floor fails as a floor does today when all its attempts fail. The sweep
over every branch floor (§9) is what shows it never happens for the game's own data.

This is the cheapest thing in the design that makes a place feel like one place: the same
walls on every floor of the castle, the same shaft down the mine.

### 2.3 The room graph (`graph.rs`)

`Plan { rooms: Vec<Room>, links: Vec<Link> }`: a room is its cells (or box) and a role; a link
joins two rooms at a cell and says what stands there (a gap, a door, a seal, a secret door).
`rooms.rs` has this already as its private `Room` with doors; the tunnels have `Cavern`, the
mines `Chamber`. The graph is lifted out when its first reader needs it, not before: that is the
seal planner on `rooms` (§5.3, D8); the castle's roles by depth (§3.1) are the second. Caves have
no rooms and use cell distances only.

### 2.4 Placement by walking distance (`connect::distances`, exists)

One rule for every kind: *far* means far to walk. `rooms` gets it for the `>` (a room among the
farthest third by steps from the `<`), for the key of a locked room (not beside its own door:
at least a third of the floor's longest walk away), and the population's keep-away from the
stairs becomes steps, not a Chebyshev box (a creature behind a wall two cells from the stair is
not near it). Helpers: `farthest(dist, share)` and `band(dist, from, to)`, cells in row order
so a draw among them is deterministic.

### 2.5 Loops that cut a detour (`loops.rs`)

Replaces "a few extra links to near rooms at random". A loop is worth a door only where two
places are close through the wall and far apart on foot.

1. Walk distances from three landmarks: the `<`, the cell farthest from it, and the cell
   farthest from both. For two cells `p`, `q` and a landmark `L`, `|d(L,p) − d(L,q)|` never
   exceeds the true walk between them, so the largest of the three is a safe *least* detour.
2. Candidates: a wall cell (or two in a row) with walkable ground on both sides, not stamped,
   not on a special room. Score: the least detour of its two sides.
3. Open the best candidate if it scores at least `min_detour` (percent of the floor's longest
   walk, in data); ties by cell order. Recompute; repeat up to `loops` times, each at least
   `gap` steps from the last. What is opened is the kind's choice: a door, an arch, a bored
   squeeze, a fallen wall.

Every loop made this way shortens a real walk, which is what fleeing and flanking need.
`rooms` and `tunnels` switch to it; the castle and the minster use it after their own loops.

**The order of steps in `rooms`**, fixed here because three issues touch it (today: vaults,
rooms, `connections` with its random extras, both stairs, light, patrols, locks, special rooms,
shops):

1. vaults, rooms;
2. corridors: the spanning tree only (the random extra links go);
3. the `<`;
4. loops, measured from the `<`; each opening is added to both rooms' `Room.doors`, so
   everything later counts it;
5. the `>`, by walking distance on the looped floor (§2.4);
6. seals, on a floor that asks for them (§5.3);
7. light, patrols;
8. locks (`lock_rooms` and `treasury::fits_room` count `Room.doors`, loops included, so a room
   a loop opened is no longer a dead end and is not locked);
9. special rooms, shops.

S1 does step 5 on today's floor (after `connections`); S2 splits `place_stairs` and adds steps
2 to 4.

### 2.6 Validation

`connect::validate` stays the one gate. It grows two checks, each only where the level has the
thing: a sealed room of any shape has a sound breach (§4; today's check, generalised from the
box), and the seals open in order (§5.4). Local areas keep `reach::validate` and gain the edge
checks (§7.6).

### 2.7 How a land picks its recipe

Dungeons are done (§1). Outdoors gets the same shape: a new `data/lands.toml` with one table
for each `Landscape` that has a local area of its own: plains, grassland, forest, dense forest,
hills, swamp, and (from O9) farmland. Each of those is required. `Road`, `River`, and `Lake`
get none and the loader refuses one: a road cell is made as the land of most of its neighbours
with the road through it, and river and lake cells have no local area. A table holds the land's
`generator = { kind = "woods", ... }`, the numbers now in `local/mod.rs::features` (pond,
ruins, deer, the beast, the glade) and in `cover.rs` (wood shares), and its levels for the
world fields (§7.2). Terrain keeps choosing its land with `landscape = "forest"`. A campaign
that wants its plains made another way changes one line.

## 3. Dungeon recipes

Each is described by what it lays first and what that constrains, because that order is where
the feel comes from.

### 3.1 The castle (new kind `castle`)

**The feel:** a built place with an outside and an inside, a front and a back. You are always
some number of doors from the gate, and the rooms get more private the further in you go. You
move through rooms, not along corridors.

**The algorithm: enclosure from the outside in.**

1. **The site** (§2.2): the curtain, a thick wall (three cells: wall, a one-cell passage inside
   it, wall) set in from the level's edge, a rectangle with up to two corners cut or one side
   bowed; a tower at each corner and one more per 30 cells of a long side (round or square, one
   draw for the castle); the gatehouse on one side; a stair cell in each tower; the plot for
   the named vaults, in one range. The same on every floor.
2. **The stairs are the site's.** The site draws a walk over the towers, one per floor: floor
   *n*'s way on stands in tower *t(n)*, and floor *n + 1*'s way back in the same tower, so the
   two cells are one above the other. Each *t(n + 1)* is drawn among the towers at least a
   third of the curtain's length from *t(n)*. The first floor's way in is the gatehouse. No
   floor reads another floor.
3. **The great spaces** (the floor's map stream from here): the great hall (the largest room,
   long and narrow) and the ward (a wide flagged room that stands for the courtyard; pillared
   on the floors past the first), laid along the long axis in a drawn order.
4. **The ranges:** the band between the curtain and the great spaces, five to eight cells deep,
   is cut along its length by cross walls into rooms (`tower::divide`'s rule, one way only).
   Rooms in a row open into each other by doors in a line near the outer wall, and each range
   has one to three doors onto its great space. No corridors are dug anywhere. A floor's named
   vault is stamped in the site's plot before the cross walls are drawn.
5. **The wall passage:** the passage in the curtain runs from tower to tower, with a door into
   a range here and there. It is the castle's long loop.
6. **Roles by depth:** count doors from the floor's way in over the graph (§2.3). Rooms take
   roles from a table in data, each with a band of depth, a least size, and what it needs
   beside it: guardroom and stores shallow, the kitchen beside the hall, the chapel and armoury
   in the middle, the lord's chambers and the strongroom deepest. A role is dressed with what
   exists: a room effect where one fits (`armoury`, `forge`, `hearth`, `shrine`, `scriptorium`,
   `treasury`), else `dress.rs` furniture (`table`, `bed`, `barrel`, `weapon_rack`, `shelves`).
7. **Ruin** (a ramp, the minster's code moved to a shared `ruin.rs`): walls between rooms
   fallen to rubble, the wall passage blocked in places, a tower broken open (never a tower the
   site gave this floor's stairs).
8. Then loops (§2.5, at most two more), light (sconces, as `rooms`), patrols (the wall passage
   is a patrol's lap), special rooms and shops on what the roles left plain.

**Validation:** `connect::validate`; a hall, a ward, and the floor's two stair towers exist and
are joined; every range room is reached; the wall passage or a loop door makes at least one
cycle. "The way on is far to walk" is the site's rule in step 2 and a number the tests report,
not an input to anything.

**Where it stands** (the owner, #2645): the seat of the last Duke of Ascmearc, a new place in
the south-east corner of the map, on the map from the start. Brocenburg stays Herrick's ruined
fort and is not touched. The duke, the ducal ring, and the first victory are #2645's; this
design gives the place its floors and nothing of its story.

**Proposed for that place** (numbers for D4 to start from; the owner corrects them on #2645):

| | Proposed | Why |
|---|---|---|
| Floors | 8, the duke's hall the last | long enough for the roles to deepen floor by floor; Fennmynster has 8, Dēopgang 11 |
| Size | 120×48 on every floor (the kind's least is 100×40) | the ranges need five to eight cells on each side of a hall and a ward; the same size on every floor because the curtain is the same |
| Danger | `{ base = 26, per_depth = 2 }`: 26 at the gate, 40 on the eighth floor | the owner's "about danger 40" on the boss floor; a steeper climb than the other branches' 1 a floor, so the gate is not already the top of the game |
| The duke's hall | a named vault on the last floor, in the site's plot; the last floor has no way on | as the other branches' bottom vaults |
| Direction | climbing, the gate floor at the bottom, if a branch that is not a `tower` can count upward *(unchecked)*; else downward like the other dungeons | a seat is entered at the ward and ruled from above |
| Ruin | a ramp, low at the gate | #2645 says nothing of its state; a ramp in data is cheap to change |

The kind is first built and tested on a showcase branch (as the towers were on `tower_climb`),
so D3 does not wait for the place's content.

### 3.2 Towers (exist)

Unchanged.

### 3.3 The mines (the `mines` kind, its layout replaced)

**The feel:** nobody dug here for the fun of it. Every tunnel goes to ore or comes back from
it, and you can read where the ore was from where the tunnels are.

**The algorithm: the ore first, then the digging that follows it.**

1. **The site** (§2.2): the shaft (a cell and the station round it, the same on every floor:
   the stairs stand there), two to four **lodes**, each a bent band through the rock, drawn
   once for the branch and shifted a few cells per floor so a lode leans as it goes down, and
   the plot for the named vaults, clear of the shaft and of every floor's lodes.
2. **The haulage:** from the shaft station one wide straight drive toward each lode
   (`cheapest_path`, bends dear, as today's drives), timbered.
3. **The stopes:** along each lode the worked part becomes open ground: long uneven chambers
   that follow the band, with pillars of rock left standing where it is wide. How much of each
   lode is worked is a ramp (`worked`, more with depth up to the middle floors, less at the
   bottom where they stopped).
4. **What is left:** the unworked part of each lode stays in the walls as veins (`vein.rs` lays
   them along the lode's cells on a mines floor, in place of its random starts). A miner finds
   ore at the ends of the stopes, where a miner would look.
5. **The rest of the working:** cross-cuts between lodes; dead headings that went looking and
   found nothing; walled chambers off the haulage (stores, the foreman's, as today).
6. Then today's steps unchanged: hollows the miners broke into, lava, joining, light, timber,
   locked chambers, special rooms, shops. The second staircase stands in a stope far from the
   shaft by walking: the way down is through the workings, not beside the way in. (It is this
   floor's own choice and the next floor does not read it: every floor's way in is the shaft.)

The level keeps its whole box: there is no outline (§2.1), so nothing drawn per floor can cut a
lode that is the same on every floor.

`openness` and `lava` keep their meaning. Fyrdelf's twelve floors use it; Ūtgang stays a
`passage`.

**Validation:** as today, and every stope is joined to the shaft.

### 3.4 The minster (the `minster` kind, its plan replaced)

Today's plan is a real-world church: a nave, aisles, a chancel, an apse, a cloister. The owner's
plan (2026-12-03): **a central room, four corridors from it in the cardinal directions, and the
four quarters between them filled with randomly generated room layouts.** The first draft's
reading of the Mynster's teaching (rays, a walk round the lamp, the sick behind the lamp hall)
is dropped whole, and with it the sightline check and the one-door rule the review found
contradicting each other.

**The feel:** a house built round one room. Every way through it crosses the middle or goes
round it, and no two quarters are alike.

**The algorithm:**

1. **The central room,** near the middle of the level (a drawn size and a drawn offset of a few
   cells), round or square by a draw. It holds the altar the floor's data asks for (`altars`,
   `altar_faith`, laid with today's `lay_altar`, which puts it in the chancel now). In
   Fennmynster that is the Mynster's altar on floors 1 to 4 and the Dark's from floor 5, as the
   data already says. This design adds no altar and no faith.
2. **The four corridors,** straight from the central room north, east, south, and west to
   within a few cells of the level's edge, three cells wide. On a 100×40 floor the east and
   west ones are long and the north and south ones short.
3. **The four quarters** are the rectangles between the corridors. Each is laid out by itself:
   - named vaults first: a floor's named vault (the sunken crypt on the bottom) is stamped in
     a drawn quarter that holds it, and that quarter is divided round it. **This is a change:**
     today the plan is laid first and vaults are fitted beside it, clear of the core;
   - the quarter draws its **grain** (the least and most room size: a few halls, or many small
     rooms) and, where it is large enough, whether it has a **garth** (an open court with a
     walk round it, today's cloister code);
   - the rest is cut into rooms by recursive division (the minster's own `split`, both ways),
     stopping at the grain;
   - doors: a spanning tree over the rooms that share a wall, in a drawn order, then one to
     three doors from the quarter onto each of its two corridors.
   Two quarters of one floor draw different grains unless the draw says otherwise, so the
   north-east of a floor does not read like its south-west.
4. **Fittings:** today's `furnish`, by a room's size and its doors from a corridor (tombs,
   stores, side chapels, as now). No new room uses are claimed.
5. Then today's steps in today's order: the random vault, joining, **ruin** and **flood** by
   their ramps, `rejoin`, stairs (the `>` far from the `<` by walking), lights, patrols, locked
   stores, special rooms. The central room and the four corridors are core space as the hall
   and aisles are now: never deep water, never a locked door.

A quarter opens on two corridors, so the plan has a loop round the centre by itself; the loop
pass (§2.5) and the ruin's fallen walls add more, the deeper the floor.

No site: nothing is shared between floors, each floor draws its own centre.

**Validation:** as today (every floor joined, the stairs without a swim); the central room and
all four corridors exist and are joined to each other dry.

**What D6 rewrites besides the code,** since each still describes the church plan: the comment
at the top of `data/dungeons/fennmynster.toml` ("built to a church's plan"), the `[minster]`
table of `data/generators.toml` (the nave's and aisles' numbers go; `ruin`, `flood`, the vault
chance, the locks, and the light stay), `docs/dev/mapgen.md` "The minster", `spec/07-generation.md`,
and the wiki's dungeon guide ("Every floor is built to the same church plan").

**The name.** The kind stays `minster` and this document says "the minster".
`docs/design/campaign.md` reserves "a monastery" as a separate location; nothing here builds or names it.

Līctūn's hand-made crypts are not generated and not touched.

### 3.5 Caverns (`caves` and `tunnels`, extended)

Two additions; the automata caves and the bored tunnels stay.

- **A second way to grow a cave** (`growth = "branching"`, default `"automata"`): start from a
  few cells and add one frontier cell at a time, a cell at the tip of a branch weighing
  several times one on its flank. It gives thin, forking, coral-like caves with many dead
  ends, unlike the rounded halls the automata make. It makes exactly as many draws as it adds
  cells: no rejection loop.
- **Hidden caves** (§4), on `caves`, `tunnels`, and the mines' hollows.

### 3.6 `rooms`

Stays the plain dungeon. It gains the `>` and the key by walking distance (§2.4), loops that
cut detours (§2.5, with the order of steps fixed there), and seals on a floor that asks (§5).
Rounded or broken room corners (#2636's idea 6) are
left to a later issue: variety of shape, not of algorithm.

## 4. Hidden caves

**What they are:** small caves sealed in the rock beside the level, and now and then a chain
of them. Nothing leads to them. They are for the player who digs. The dead are in them: the
spirits and skeletons of miners and adventurers buried there long ago (the owner, 2026-12-03).

**Decision: a hidden cave is a sealed special room** of a new effect `hidden_cave` (`sealed =
"dig"`, as the greater treasure room), with its cells as the room's cells. Everything that makes
a sealed room safe and findable then applies: `connect::validate` exempts its cells if the
breach is sound; stairs, keys, and the hidden location are never inside; traps, the population,
and the spawner keep out; the breach "sounds hollow" to a search and to the stone sense; a
pick-axe, a rod of digging, or a blast opens it; it is saved and dumped.

**Placing** (a new step after validation, stream `hidden_caves/<level id>`, so a floor without
them is exactly its old self; chance, count, and sizes per floor in the kind's table):

1. Find the rock that is deep enough: cells at least 3 from any open cell, the edge, a stamped
   cell, or a special room.
2. Draw a start there and grow a pocket by branching growth (§3.5), 12 to 60 cells, keeping at
   least two cells of rock between it and the level's open ground.
3. **The breach is one cell.** Grow one arm of the pocket toward the nearest cell reached from
   the `<` until exactly one rock cell lies between them: that cell is the breach, 4-adjacent
   to reached ground on one side and to the pocket's floor on the other. This is
   `breach_fault`'s rule as it stands ("one wall to break, never two"). The first draft's skin
   of two or three cells broke it and is dropped. If no arm can reach, the pocket is not placed.
4. With `system` percent, grow one to three more pockets from the first, each joined to the
   last by a one-cell squeeze, each deeper in the rock. A system is one special room with one
   breach.
5. `build_walls` faces the pocket as it faces any open ground, from inside. The main cave's
   walls do not change: its side of the breach was wall already.

**Leading a miner there** (existing mechanics only):

- the hollow wall, found by searching;
- **veins:** on a floor with hidden caves, the vein step starts one vein at a wall cell of the
  main cave beside the breach and grows it away along that wall. Whoever follows the ore ends
  at the hollow wall;
- nothing else. No message on arrival (the greater treasure room has one; a cave nobody knows
  of should not).

**What they hold** (existing kinds of thing, numbers in the effect's row):

- **the dead:** the effect's row names `dwellers`, a count range and a weighted list of
  creature types that exist: `skeleton`, `skeleton_warrior`, `skeleton_archer`, `ghost`
  (`duergar_skeleton` where the branch's data swaps the list). The placing step sets them on
  the pocket's cells from its own stream, kept to types at or under the floor's danger. A
  ghost drifts through walls (`incorporeal`), so it may come out to meet the digger; the
  skeletons wait;
- richer veins in the pocket's own walls, and `crystal` and `fungus` as terrain;
- loot cells of a better grade than the floor's, rolled by the level's one loot stream after
  the special rooms' own (one more step at the end of `mapgen::Loot`'s order), the grade a step
  better in each further pocket of a system;
- a chest in the last pocket of a system, by the effect's `treasure`.

**Rules that change, each named:**

1. **`breach_fault` and `treasury::stamp`** read "the room's cells" where they read "the box".
   The one-wall rule itself is unchanged (step 3).
2. **`vein.rs`'s keep-off rule.** Today no vein takes a cell of the ring round a special room.
   That stays for the breach cell of every sealed room, and for the whole ring of every room
   but a `hidden_cave`. Round a `hidden_cave` the ring is open to veins except the breach: the
   led vein above starts there, and the pocket's own richer veins are ring cells. A vein cell
   on the ring is still a wall that breaks, so mining it is one more way in; the hollow search
   and `LevelState::breach_at` read the breach cell only, which never holds ore.
3. **Creatures in a sealed room.** Today `connect::validate` wants every creature reached and
   the population keeps out of sealed rooms, save a mimic standing in for a chest. The
   `hidden_cave` effect's `dwellers` are the second exception: creatures the placing step put
   inside the room are exempt, and no other creature is ever placed there.
4. The effect row and the placing step.

**Not part of this design:** bug #2644 (a teleport can land inside a sealed room and leave the
player with no way out). It exists today with the greater treasure room, is being fixed by its
own issue (a random landing must be reached from the `<`), and D2 waits for that fix, because
hidden caves would make the bug more likely.

## 5. Seals: lock-and-key where walls cannot be broken

The owner's rule: lock-and-key only where walls cannot be broken. On an ordinary floor a locked
door is a short delay (kick, pick, dig round), and `lock_rooms` stays as it is.

The owner's answers (2026-12-03): the key is a **seal-stone** the player touches; the idea is
introduced by a seal puzzle around the fifth floor of the endless dungeon, Grundlēas; and seals
must work **across dungeons**, a gate in one place opened by a stone in another, because deeper
levels will hold such gates. So one mechanism with two scopes is designed here.

### 5.1 The puzzle level

Two level plan fields, each usable on a branch's template or on one `[[dungeon.levels]]` row:

- `walls = "adamant"`: the name of a wall terrain with no `hardness` (the tower wall is already
  one). The kind builds with that wall, as `tower::palette` swaps the palette today; only walls
  are ever dug, so the rock behind needs nothing. Such a level has no veins, no sealed rooms,
  and no hidden caves: `content` refuses the combination at load.
- `no_teleport = true`: **teleportation does not work on this level** (the owner, 2026-12-03:
  "teleportation does not work on puzzle levels. just handwave some level effect"). Every
  teleport of the player or of anything else that starts or would end on the level fails and
  says so: the teleport trap, the potion of blinking, spell and learning mishaps, warps, rods,
  and any teleport added later, because the check sits in the one function they all call
  (`World::teleport`). The blink dog's Blink, a creature's hop to beside its target, is not a
  teleport in this sense and is left alone. Teleport traps are not placed on
  such a level (the trap step skips them, so a branch need not restate its trap list for one
  floor). The player is told once on arrival in words (a line in `assets/lang/`, with Finnish);
  why the air is so is not this design's to say.

The flag is general: any puzzle level can set it, with seals or without. A level that asks for
seals of the level's own (§5.3) must set both fields; load refuses it otherwise.

### 5.2 Gates, stones, and marks

**Decision: the "key" is not an object.** A carried key can be burnt, sold, stolen, dropped on
another level, or left in a body the player cannot get back to. A stone cannot.

- a **seal gate** (`seal_gate`, `seal_gate_open`; the existing `gate_closed` and `gate_open`
  are wooden field gates and keep their names) is a terrain that is solid, see-through (a
  grille: the player sees what is behind it), not a door (no kick, no pick, no Knock), and has
  no hardness;
- a **seal-stone** (`seal_stone`) is a standing feature (solid, like an altar, with no
  hardness). Walking into it *strikes* it, for good;
- every gate and every stone bears a **mark**. Striking a stone opens every gate that bears
  its mark, for good. Marks are rows of a new `data/seals.toml`: an id, the sign the player
  sees on the gate and on the stone (a name in `assets/lang/`, a colour), and a **scope**:

| Scope | Where its stone and gates are | Where "struck" is kept | Placed by |
|---|---|---|---|
| `level` | one level | `LevelState` | the planner (§5.3) |
| `run` | anywhere in the world: a stone in one dungeon, gates in others | the run's state: `WorldState::seals_struck`, a sorted set of mark ids | content: vaults and hand-made levels (§5.5) |

- **a gate opens from its inner side to anyone**: bumping it from the side away from the
  level's `<` opens it, for good. Teleports are off on a puzzle level (§5.1), but a fall from
  the floor above, a way up from below, and a way in from another branch can still set the
  player down past a gate. The rule covers all of them at once: **from any cell the player can
  walk out to the `<`, and from the `<` everything can be reached in order.**

State: `seals` on `LevelTemplate` and `LevelState`, by the gate's cell: its mark and its inner
side; stones by cell with their mark. One fixture module (`world/fixtures/seal.rs`) and one line
in the bump dispatch. No callbacks: a strike sets the gates' terrain on the current level there
and then, and for a `run` mark also adds the mark to the run's set.

**A `run` mark reaches other levels on arrival, not at generation.** When the player enters any
level, each shut gate there whose mark is in the run's set opens (one loop in the arrival code).
So a level is still made from the seed alone, a level visited before the strike and one made
after it behave the same, and Grundlēas, whose floors are made anew at every stair, needs
nothing special.

### 5.3 The planner (marks of the level)

It runs inside the kind's `build`, on the room graph (§2.3), at step 6 of §2.5's order: after
the loops and the `>`. Kinds with a graph can ask for it (`seals = [1, 3]` in data): `rooms`
first, the castle and the minster when a floor of theirs wants one.

1. **The spine:** the path from the arrival room to the `>` room in the graph.
2. **Where gates may go:** the links on the spine. For each, the *cut* is every link that joins
   the two sides the spine link separates (itself alone if it is a bridge; found by one
   depth-first walk in link order). Draw up to the asked number of spine links, spread along
   the spine, preferring small cuts. The spine link gets the gate; the cut's other links are
   walled up, loop openings among them. A loop inside one region stays.
3. **Regions:** the gates cut the level into regions 0 (arrival) to k, in order.
4. **Stones:** the stone of gate *i* goes in region *i − 1* (with `backtrack` percent, in an
   earlier one), in the room farthest to walk from the gate that is not on the spine. So the
   player meets the gate first, sees through it, and has to go and look. Each gate takes the
   next `level` mark of `seals.toml` in file order, so two gates on a floor never share a sign.
5. The `>` is in region k. On the bottom floor of a branch the named vault is.

### 5.4 The validator

It does not trust the planner; it reads the finished grid. Its floods treat doors, locked doors,
and secret doors exactly as `connect::validate` does.

1. Flood from the `<`; shut gates are walls. Open every `level` gate whose stone is in the
   flood. Repeat until nothing opens. Every `level` gate must then be open, and every walkable
   cell reached, save the cells behind a `run` gate (check 4). (So every stone was reachable
   before its gate: the order holds.)
2. For every `level` gate, at the moment before it opened, the cell on its inner side was not
   in the flood. (So "inner" is true, and the open-from-inside rule can never be used to skip a
   gate from the front.)
3. With every gate, of either scope, passable from its inner side only, every walkable cell
   reaches the `<`. (The way out, from anywhere.)
4. **A `run` gate never stands between the `<` and anything the level needs.** With every
   `run` gate shut, the flood of check 1 still holds the `>`, every stair, every key, every
   `level` stone, and every creature. What lies behind a `run` gate is an extra: its cells are
   exempt from "every walkable cell reached", as a sealed room's are, and its inner side is the
   side the flood did not reach.

A level that fails is discarded and the next attempt's stream used, like any other.

### 5.5 Seals across dungeons (marks of the run)

A `run` gate or stone is not planned; it is **placed by content**: a glyph with a mark in a
vault file or a hand-made level. Vaults are already named per floor (`needs.vaults`) and stamped
by every kind, so "a sealed chamber on Grundlēas's fortieth floor, opened from the bottom of
another dungeon" is a named vault with a seal gate for a door, and a stone in the other
dungeon's bottom vault. No kind's code knows about it.

What keeps it from ever locking the run, checked when the content loads:

1. **A gated vault holds its gate.** In a vault file with a `run` gate, the cells behind the
   gate are enclosed by terrain with no hardness: a flood from the inner side through anything
   walkable or diggable does not leave the vault. So the level round it may have breakable
   walls; the vault itself is the place "whose walls cannot be broken". (A hand-made level with
   a `run` gate: the same flood, inside the level.)
2. **Every `run` mark with a gate has a stone,** in a level that always exists and is kept: not
   a floor of a forgetting dungeon, not a place that some runs do not have.
3. **Marks are ordered.** If mark A's stone stands behind a gate of mark B, B comes before A;
   a cycle, or a stone behind its own gate, is a load error.
4. With §5.4's check 4, no level needs a `run` gate open to be passed. A `run` gate guards an
   extra. If a later design wants one on the way to a victory, rules 2 and 3 are what it must
   add to, by also proving the stone's level is reached without that gate.

On an ordinary level round a gated vault, teleports work, and #2644's rule (a random landing is
reached from the `<`) keeps them out of the shut vault as it keeps them out of a sealed room.

The player learns of a far strike in words, with no name of the place ("Far off, stone grinds
on stone"), and a gate's look text names its sign, so the stone is known when it is found.

### 5.6 First uses

- **Grundlēas, floor 5** (the owner: "around level 5"): one row in `data/dungeons/grundleas.toml`,
  `from = 5, to = 5`, with `walls = "adamant"`, `no_teleport = true`, `seals = [2, 3]`. The
  floor is forgotten at the stair like every floor there, so the puzzle is new at each visit.
- **A `run` mark:** the mechanism is built and tested with a showcase pair (a stone in one
  showcase dungeon, a gated vault in another). #2645 ties what the last duke let fail to seals
  deep under the land; which stones and gates the game's own dungeons get is that story's
  content, not decided here.

## 6. Outdoor recipes

Six lands share one algorithm today (§1). Each gets its own. All of them are built on §7's
two base layers (world fields and courses), then run their own steps inside the square. The
steps common to every land stay where they are: the glade, ponds, ruins (outdoor vaults), the
join, the deer and the beast.

| Land | Kind | The algorithm in one line | What it feels like to cross |
|---|---|---|---|
| forest, dense forest | `woods` | stands by age, then trails found as cheapest paths between the places animals go | you follow paths; you cannot see far; off the path is slow or shut |
| plains, grassland | `open` | a height field; everything is placed by where water would lie | you see a long way; things are few and far apart, each where it belongs |
| hills | `terraces` | the height field cut into shelves; the lines between shelves are crags with a few breaks | you walk along a shelf looking for the way up |
| swamp | `fen` | the height field against a water level | you pick a dry way between pools, or wade |
| farmland | `fields` | a world-wide grid of field blocks, each cut into strips, with lanes | hedges and gates; straight lines; someone owns this |
| a lone farm (a location, §6.6) | `steading` | a house sited by rule, then rings of use outward into the wild land | the wild land, then a fence, then a yard |

A road cell stays what it is: the land of most of its neighbours, with the road through it.

**What each land puts on its rim.** The rim rule (§7.1) lets a rim cell come only from world
fields and courses. So on the rim every land uses the same rule: the cell's *class* (open,
wood, rock, water) is read from the world fields against the land's levels, and a tree or a
boulder stands there by a hash of the cell's world coordinates against the field's value, never
by `cover::scatter` or any other draw of the square. Inside the rim the steps below place things
their own way. `reach::join` and the trails never change a `Rim` cell: they end at ports, which
are courses.

### 6.1 Woods (forest and dense forest)

1. **Canopy** and **age**, two world fields (§7.2). Where canopy is under the land's level
   there is a clearing. Age picks the stand: old (big trees four or five cells apart, bare
   floor between, bluebells), middle (trees two or three apart, bushes), young (thicket:
   bushes packed close with a few trees, mostly shut).
2. Inside the rim, trees are set by spacing, not by chance per cell: `cover::scatter`'s rule
   (no two nearer than the gap), the gap read from the age at that place. On the rim, by the
   world hash (above).
3. **Attractors:** the glade, every pond and stream bank, every clearing's middle, every way
   port on the rim (§7.3).
4. **Trails:** a spanning tree over the attractors plus the pairs the loop rule likes (§2.5),
   each trail the cheapest path over a cost grid (old stand cheap, thicket dear, water dearer),
   cleared one cell wide. Trails bend round thickets and meet at water, as worn paths do.
5. Dense forest is the same kind with the canopy level higher, more young stand, and fewer
   attractors. (One algorithm, two tables: the two lands differ in how shut they are, and that
   is what their names promise.)

### 6.2 Open country (plains and grassland)

1. **Height,** a world field with long, low waves.
2. Bands by height: the lowest hollows hold a pond or wet grass with flowers; the slopes tall
   grass; the crests dry grass, a boulder, a lone tree on the highest point in sight.
3. Copses only in hollows that also score high on a second, sparse field.
4. Streams (§7.4) run in the hollows by construction, since inside the square a course follows
   the cheapest path over height.

Grassland has the water level higher and more flowers; plains more crest.

### 6.3 Terraces (hills)

1. The same height field, steeper, cut into three or four levels.
2. Every cell where two levels meet is a crag. Scree (boulders, rocky ground) lies on the low
   side.
3. Each crag line gets a break (a ramp of rocky ground) where it is thinnest, and at least one
   per 30 cells of the length it has **inside this square**. A break keeps two cells from the
   rim, so the crag cells on the rim are the field's and the same from both sides. The join
   pass then guarantees every shelf is reached.
4. The top shelf may hold a standing stone; pines on the shelves' backs.

The game has no height in its rules: a crag is a wall, a shelf is ground. The lines are what
the player reads.

### 6.4 Fen (swamp)

1. Height against a water level: below it by much, deep water (never on the rim, never with a
   dry cell beside it, as lakes today); below it, shallow water; near it, marsh and reeds;
   above it, hummocks with trees and dead trees (`tree`, `dead_tree`).
2. Pools are joined by sluggish channels along the lowest path between them.
3. The join may wade (shallow water is walkable) but prefers dry ground, so there is always a
   mostly-dry way from side to side and it is never the straight one.

### 6.5 Fields (farmland; new land, new overworld terrain)

1. **The block grid:** field boundaries are lines in world coordinates, their places a hash
   of the line's number (§7.2). A block that lies across two squares is therefore the same
   block in both, and its hedge meets itself at the edge.
2. Each block's inside is decided by a hash of the block: its use (plough, stubble, crop,
   pasture, fallow, orchard), its boundary (`fence`, `drystone_wall`, hedge of `bush`), and
   one gate (the existing `gate_closed`).
3. **Lanes** are courses (§7.3): each farmland cell has one, on to the neighbour nearer the
   nearest road or town, so the lanes branch out from the roads like a tree (#3301); inside a
   square a lane keeps beside the field lines and enters a block only as far as it must. Every
   block's gate opens on a lane or on a block that has one.
4. A barn or a byre now and then (outdoor vaults marked for farmland).

New terrain: `plough`, `stubble`, `crop` (three ground terrains), and nothing else: pasture
is `grass`, fallow `tall_grass` and `flowers`, an orchard `tree` in rows. New overworld terrain
`farmland` and `Landscape::Farmland`, painted on the overworld by the agent round Cēaptūn and
Holtwīc and corrected on the PR (the owner: yes).

### 6.6 Steading (a lone farm: a location with a generated level)

A steading is **not a land**. `docs/design/campaign.md` reserves "4 farms and hamlets" as
locations and owns which sites they are and who lives there. This design gives such a site its
ground: a location whose level is generated by the `steading` kind in place of a hand-made file.
Because the local pipeline makes it, it keeps the edge contract like any square (fields, ports,
the rim rule), which a hand-made location does not (§7.5).

1. The land under it is made first by the recipe of most of its neighbours (as a road cell).
2. **The site:** the cell that scores best on: dry, level, near water (a stream, else a pond
   is dug), not on the rim, a short walk from a road port if there is one.
3. **Rings outward:** the house and one or two outbuildings round a yard (outdoor vaults
   marked for a steading; the Burnt Steading is one); a fenced garden and orchard; two to four
   fenced fields with gates; then the wild land again, grazed (`grass`, no bushes or tall
   grass) for a distance.
4. A track from the yard to the road port or the nearest way port.

O10 builds the kind and puts it on the campaign's reserved farm sites with buildings and no
people. Who lives there is the campaign's content.

### 6.7 What picks what

`Landscape` gains `Farmland` only. `data/lands.toml` (§2.7) maps each land to its kind.
`data/encounters.toml` and `data/forage.toml` need a row for farmland (their loaders require
every land). A steading is picked by its location's entry, not by a land.

## 7. The edge contract

The player never sees two squares at once. What they notice is memory: I left by the east
side beside a stream, I stepped east, and there is the stream. The contract is built to make
that true for everything, and to be checkable.

### 7.1 The rule

**The world is one continuous map, 9,600 by 2,400 cells, cut into squares.** A square never
asks what its neighbour generated. It asks the *world* (the seed and the overworld) what is at
its rim, and the neighbour asks the same question and gets the same answer.

Two kinds of thing reach an edge, and they are handled differently:

- **fields**: things with no identity, only a value at each place (how wooded, how high, how
  wet). §7.2.
- **courses**: things with identity that run from somewhere to somewhere (a river, a stream, a
  road, a lane, a trail). §7.3.

Everything else (a pond, a ruin, a glade, a herd) is the square's own, drawn from its own map
stream, and keeps at least two cells from the rim.

**The rim rule:** the outermost row and column of a square are made only from fields and
courses. No draw from the square's own stream changes a rim cell (a new claim, `Rim`, above
`Fixed` in `land.rs`), and no later step (the join, a trail, a crag's break) may write one. So
a retry (attempt 2 of 16) changes the inside and never the edge. What a land may put on its rim
is in §6.

### 7.2 World fields

A field is value noise as `local/noise.rs` makes it, with one change: a lattice value is not
the next draw of the square's stream but a hash of the seed, the field's name, and the lattice
point's **world** coordinates (`rng::lattice`, FNV-1a written without allocation as
`stream_key` is). A cell at `(x, y)` of square `(cx, cy)` samples at `(cx × 80 + x, cy × 40 +
y)`. Two squares side by side then sample one unbroken field.

- The canopy, age, height, and wetness of §6 are fields. A tree line, a crag line, a pool's
  shore are where a field crosses a level, so they run across an edge without anyone placing
  them there. This is how **forest edges and cliffs** cross.
- **Every land has a level for every field** (in `lands.toml`): the plains have a canopy
  level too, a high one, and the forest a water level. Near a side the levels blend toward the
  neighbour's and meet halfway at the edge, as `cover::wood_share_at` blends shares today, over
  the nearest third. Both squares therefore read their facing rims with the same levels, and
  the class of a rim cell (open, wood, rock, water) carries on across a border between two
  lands. What stands for a class is each land's own (an oak here, a pine there). So across a
  forest–plains border the tree line wanders over the border instead of following it.
- The field-block lines of §6.5 are a field of another shape: a hash per world line. They are
  drawn only in farmland; at a border with another land the hedge on the edge line closes the
  block.
- A river's or lake's bank today wanders by a noise drawn per square and a width drawn per
  square. Both become functions of the world position along the bank, so the band a river
  lays along the north side of one square meets the band along the north side of the next.

### 7.3 Courses and ports

A course crosses an edge at a **port**: a place along that edge and a width, a pure function
of the world: the seed, the edge (its two cells, the smaller first), the course's kind, and the
river and lake bands that lie along the edge's ends. Bands come first: they are world-made
(§7.2), so both squares know which cells of their shared edge are under water, and a road, way,
or lane port is drawn by its hash among the edge's cells that are not. (A band never covers a
whole edge between two walkable cells: it lies along the side toward the river, and that side's
neighbour is the river.) A stream's port may lie under a band: it runs into it. Both squares
compute the same port; neither generates the other. Inside, each square joins its ports its
own way (a
winding line, `water::course`; or a cheapest path over its cost grid), and marks the port's
cells on the rim first.

Ports of different kinds on one edge are placed in a fixed order of kinds, each keeping a gap
from those before it, so they never collide; that order is a function of the edge too.

Which edges a course crosses is decided on the overworld, by one of two routers:

| Router | Decides from | Courses |
|---|---|---|
| **map** | the hand-made overworld: this cell and that one are both road (or one is a location) | roads (as today, but the port replaces `junction ± 6`), lanes from each farmland cell on towards the nearest road or town |
| **fall** | the drainage of the overworld (§7.4) | streams |

And one course every edge between two walkable cells has: a **way**, a gap of open ground two
cells wide at a port. It replaces "every side has ways out" as something each square arranges
alone: a dense forest's game trail now leaves at the place the next square's trail arrives.
`reach::arrival` keeps choosing where the player comes in, and gains one rule: **leave a
square by an edge and enter the neighbour across that same edge, and you arrive opposite where
you left.**

How that fits travel as it is (`world/levels/travel.rs`): leaving by an edge goes back to the
overworld cell, and every level change clears `overworld_step`; the player then steps, the step
sets `overworld_step`, and entering the new cell's area reads it for the arrival side.
`overworld_step` is not touched (the encounters read it too, `encounter.rs`). Beside it:

- `leave_by_edge` records `edge_exit: Option<(Dir, i32)>`, the side left by and the offset
  along it, **after** the level change's clear; only for the four straight sides;
- it is used when the player's **next** overworld step goes that same way and the area entered
  is the one stepped into: the arrival is the rim cell at the same offset on the opposite side;
- that cell need not be walkable: the two facing rims are neighbouring rows of the world, not
  the same cells (at a way port both are open; elsewhere a tree may face a gap). Then the
  nearest walkable rim cell on that side that is joined to the inside; if the side has none,
  today's `reach::arrival`;
- any other action drops it: a step another way, a second step, entering anything else, any
  other level change. It is saved (left out when empty), since a save can fall between the
  leave and the step.

A diagonal road keeps crossing at the corner cell, a fixed place that needs no draw.

A request in a test or a scenario is the same thing by hand: `cargo dev-cli gen --level
local:25,20 --edge "E:stream@17,W:road@30"` overrides the routers for that square.

### 7.4 Small features: a stream that exists only here

"Small" does not mean "undecided". A stream is small on the map and still a fact of the world.

- **The fall:** every overworld cell's steps to the nearest river, lake, or sea, by a
  breadth-first walk over the hand-made map, done once at load (7,200 cells). Mountains carry
  water; a location's cell does not (§7.5).
- **Down:** a cell's downhill neighbour is the orthogonal neighbour with the least fall, ties
  by a hash of the seed and the cell. Streams cross sides, never corners.
- **Springs:** each cell has a spring or not, by a hash against its land's `springs` per
  thousand (in `lands.toml`: many in the hills and mountains, few on the plains).
- **A stream** runs from its spring down, cell to cell, to the water. Its size on an edge is
  the number of springs above it: one cell wide, then two, then three. **A stream of any size
  is `shallow_water` along its whole length**, which is walkable, so `reach::join` can always
  cross it and no ford has to be made. Deep running water stays what it is today: the
  overworld's rivers, along a side.
- A swamp cell ends a stream (it spreads into the fen). A cell with nowhere lower to send it
  ends it in a pond.

For one square the question "what streams cross my edges" is answered from that table: no
neighbour is generated, and it costs a pass over the overworld (§8.3).

A feature that touches no edge (a pond, a spring that sinks in its own square) stays the
square's own draw. That is the only kind of "exists only locally" there is: if it reaches an
edge, the world knows about it.

`water::brook` (a per-square draw of two sides) is removed.

### 7.5 At the overworld's boundaries

| Neighbour | What happens at that side |
|---|---|
| the map's rim (no cell) | fields run on (the world has no edge for a hash); no ports; no way out |
| mountains, the volcano | the height field is raised toward that side, so crags close most of it; streams may come *out* of it at a port. Ways: see below the table |
| a river or lake cell | the band along that side, as today, its bank from the world (§7.2); a stream's port lies under the band and the stream runs into it |
| a location (town, dungeon mouth, tower clearing, graveyard) | a road port toward it, as today's rule that stairs count as road. No stream is routed through it and no field is asked of it: its level is hand-made. A hand-made level may later declare ports of its own in its file; not in this design |
| another land | the levels blend (§7.2); courses do not care |
| a road that ends | the road's course ends in the square: at the steading if there is one, else it thins to a trail |
| a hidden location's cell | a plain cell in every way, as today |

**Which sides keep a way out.** Today every side must. A way toward a mountain leads nowhere
the player can step, so the rule becomes, in this order:

1. a way port on every side whose neighbour is a walkable cell;
2. a way on every side one of whose two **corner** neighbours is walkable, at that corner's end
   of the side (the overworld is walked diagonally too);
3. if that still leaves none, one way on one side, chosen by a hash of the cell.

Rule 2 is for real cells: on the Ascmearc's map four land cells have no walkable neighbour to
the north, east, south, or west and are reached only diagonally ((26,5), (82,12), (108,15),
(10,51), found by the review's script over the level file). Without it their squares would have
no rim cell to leave by, and the quick leave is refused while a hostile is near. A way on a
side with no partner square is plain open ground on the rim, placed by the same hash.

`reach::validate` requires, for every square, at least one walkable rim cell joined to every
arrival; O4's sweep over every local area of the overworld checks it.

### 7.6 The checks

`reach::validate` gains: every port's cells on the rim are what the port says (shallow water
of the port's width, road, open ground for a way); no way, road, or lane port lies under a
band; every port is joined to the inside; no rim cell differs from what fields and courses
give; a walkable rim cell is joined to every arrival (§7.5). The two-square test is in §9.

## 8. Determinism, saves, speed

### 8.1 Determinism

Unchanged rules: integers only, no hash-map iteration, a keyed stream per purpose, a failed
attempt retried from the next derived stream.

| New stream or hash | Key | Drawn when |
|---|---|---|
| the site | `site/<branch id>/<n>`, the first `n` whose site passes its own check (§2.2) | at the top of a kind's `build`; the same for every floor and attempt |
| hidden caves | `hidden_caves/<level id>` | after validation, before veins |
| a world lattice value | hash of seed, field name, world lattice point | on demand |
| a port | hash of seed, the edge's two cells, the kind; among the cells the world's bands leave | on demand |
| a spring; a down tie; a rim tree or boulder; a lone way's side | hash of seed and the cell | on demand |

The seal plan, the loops, and the castle's, mine's, and minster's layouts draw from the floor's
map stream, in a fixed order (§2.5 for `rooms`), since a failed validation must be able to
redraw them. Everything keyed by a hash, and the site, is independent of the attempt.

Generation never reads the run's state. A struck `run` mark opens gates when a level is
entered (§5.2), not when it is made.

Order of iteration: rooms and links in the order made; cells in row order; candidates sorted
before a draw. The bridge walk visits links in index order.

### 8.2 Saves and versions

A level is generated on its first visit and saved whole; an unvisited one is made from the
seed when it is first entered. So a generator change alters only levels not yet visited. Saves
are pinned to the game's minor version and nothing before 1.0 is frozen, so:

- no shims, no old-generator fallbacks. A recipe PR changes unvisited levels of a run in
  progress, as any tuning change does today;
- two seams can show in such a run and neither breaks anything: a visited square beside one
  made later by the new rules (the stream may not meet), and a castle floor visited before
  the site existed (its stair not over the next one; travel goes by the stairs' links, not
  their cells);
- new template and state fields (`seals` on a level; `seals_struck` and `edge_exit` on the
  run) default to empty and are left out when empty, as `hollows` is;
- replays and snapshots that cross a changed generator are remade, as now.

### 8.3 Speed

No generation benchmark exists today (`cargo xtask bench-turns` times turns), so the first
issue (§11, S0) adds the measurement before anything is changed: `cargo dev-cli sweep --time`
prints, per kind and size, the median and the worst time and the attempts used. **It is a
report, not a test.** A timing assertion on shared runners would fail for reasons that are not
ours, so nothing passes or fails on a time: the weekly ignored-tests run prints the table into
its job summary, and each recipe's PR quotes its before and after. The targets below are what
a reader of that table holds a change to (release build):

| Level | Target for all attempts |
|---|---|
| a local area (80×40) | 10 ms, the drainage pass included |
| a dungeon floor up to 120×60 | 30 ms |
| the largest a kind allows (400×300) | 250 ms |

What costs: the loop pass is three floods per loop opened (at most `loops + 1` rounds); the
seal validator one flood per gate; a world field one hash per lattice point per octave (a few
hundred a square); the drainage table one pass over 7,200 cells with one hash each, recomputed
per local area because generation is a pure function with no cache (move it to load, keyed by
seed, only if the measurement says so).

## 9. Tests

- **Snapshots** (`insta`, terrain and stairs only, as now): two or three floors of each new or
  changed kind at fixed seeds; a square of each land; a sealed floor with its gates and stones
  drawn.
- **Property tests on validity** (`proptest`, as `tunnels_tests.rs` does):
  - every kind: joined, deterministic (two runs equal);
  - loops: every opened loop's two sides were at least `min_detour` apart before it opened
    (measured by a true walk in the test, not the landmark bound);
  - sites: equal for every floor and attempt of a branch; every floor's named vault inside the
    plot;
  - castle: one hall, a cycle, every room reached; floor *n*'s way on over floor *n + 1*'s way
    back, with the floors made in either order;
  - minster: every floor joined and the stairs without a swim (today's test); a central room
    and four corridors joined dry; the altar's faith is the floor's `altar_faith`;
  - mines: every stope joined to the shaft; every vein on a lode;
  - hidden caves: never reached from the `<` without breaking a wall; reached once the breach
    is broken; `breach_fault` finds nothing; only the effect's dwellers inside; the main cave's
    cells equal to the same floor made without them;
  - seals: §5.4's four properties, and a walker dropped on any walkable cell reaches the `<`;
    a `run` mark struck before a level is made and after it give the same level once entered;
    the load checks of §5.5 each refuse a file made to break them;
  - `no_teleport`: each teleport source fails on such a level and none of its traps is a
    teleport trap.
- **The edge test:** for random seeds and random pairs of neighbouring cells, generate both and
  compare the facing rims: every port present on both at the same offset, kind, and width, and
  none under a band (exact, for every pair); and the share of facing cells whose class (open,
  wood, rock, water) differs no higher than between any two neighbouring rows inside a square.
  That bound is for two squares of one land. For a border between two lands the classes still
  carry on (the levels meet halfway, §7.2) but the bound is looser; O1 measures it and sets the
  number.
- **The sweeps** (`mapgen/seeds_tests.rs`, weekly long runs): every branch floor and, new,
  every one of the overworld's local areas (about 5,000) for a few seeds, each required to
  succeed and to have a way out (§7.5); the times go to S0's report.
- **By eye:** `cargo dev-cli gen --level <id> --seed <s>` for each kind (it gains `--edge`,
  §7.3, and prints the room graph's roles and the seal order); `print_areas` for squares side
  by side: a new `--around X,Y` prints a 3×3 block of squares as one map, which is how a seam
  is seen.

No goldens: all of this is map state.

## 10. What the player is told; the wiki

In the game little is explained: a gate is seen with its sign, a stone is seen with the same
sign, a hollow wall is found by searching. Player text (the gate's and the stone's lines, the
marks' names, the far strike's line, the line that teleports fail here, the hidden cave's name
in look mode) goes in `assets/lang/` with Finnish, and never mentions the seed.

The wiki states the truth: per branch its kind (the dungeons page's generated table); the
minster's new plan in the dungeon guide; hidden caves (how often, what they hold, who waits in
them, that a vein leads to the hollow wall) on the digging page; seals, the marks, the
open-from-inside rule, and the levels where teleports fail on the doors page; a page
per land saying what its squares are made of and its springs, ponds, and ruins odds (a
generated table from `lands.toml`). Each recipe's PR carries its wiki part.

## 11. Order of work

One issue and one PR each, small, in this order within a column; the columns are independent
after the shared row. Every PR updates `spec/07-generation.md`, `docs/dev/mapgen.md` or
`docs/dev/overworld.md`, and the wiki where a player fact changes.

**Outside this design, needed by it:** #2644 (random landings only on cells reached from the
`<`; a bug today) before D2. #2645 (the last duke's castle) owns D4's content.

**Shared (first):**

| | Issue | Changes output? |
|---|---|---|
| S0 | `sweep --time`: the generation report, in the weekly run's summary (§8.3). No assertion | no |
| S1 | Placement by walking distance: `rooms`' `>` and key; the population's keep-away (§2.4) | rooms floors, populations |
| S2 | Loops that cut detours, and `rooms`' order of steps; `rooms` and `tunnels` use them (§2.5) | rooms, tunnels |
| S4 | `data/lands.toml`: the lands' numbers out of code (§2.7) | no |

(S3, outlines, and S5, the teleport fix, are gone: §12 and #2644. The numbers are kept so the
review's references still read.)

**Dungeons:**

| | Issue | Needs |
|---|---|---|
| D1 | Branching growth for caves (§3.5) | — |
| D2 | Hidden caves: the effect, the placing, the breach and vein rule changes, the dead, loot (§4) | D1, #2644 |
| D5 | The site (§2.2) with its first user, the mines: lodes first (§3.3) | — |
| D6 | The minster's plan: a central room, four corridors, four quarters; `ruin.rs` shared; the data comments, docs, and wiki that describe the church plan (§3.4) | — |
| D7 | Seal gates, seal-stones, marks of the level, `no_teleport`: terrain, `seals.toml`, state, the fixture (§5.1, §5.2) | — |
| D8 | The room graph lifted from `rooms.rs` (§2.3) with its first reader, the seal planner and validator; Grundlēas floor 5 (§5.3, §5.4, §5.6) | S2, D7 |
| D9 | Marks of the run: the run's set, opening on arrival, gates and stones in vault files, the load checks; a showcase pair (§5.5) | D7 |
| D3 | The castle kind on a showcase branch (§3.1) | S2, D5's site, D8's graph |
| D4 | The last duke's castle: the place on the map, its eight floors and danger (§3.1's proposal), on #2645's content | D3, #2645 |

**Outdoors:**

| | Issue | Needs |
|---|---|---|
| O1 | World fields, every land's levels, the rim rule; today's cover reads them (§7.1, §7.2) | S4 |
| O2 | Ports after bands: roads, ways; arriving opposite where you left; `gen --edge`, `--around` (§7.3) | O1 |
| O3 | The fall, springs, streams (always shallow); `brook` removed (§7.4) | O2 |
| O4 | Which sides keep a way out, the corner rule, the sweep that checks it (§7.5) | O2 |
| O5–O8 | One land each: woods, open country, terraces, fen (§6.1–§6.4) | O3 |
| O9 | Farmland: three terrains, the land, the block grid, lanes; painted on the overworld (§6.5) | O3 |
| O10 | The steading: a location's generated level, on the campaign's reserved farm sites (§6.6) | O9 |

(O11, line courses, is gone: §12.)

## 12. Alternatives turned down, and what was cut

- **Steps listed in data** (a level names its passes in a table). It reads as flexible and
  would make every order of every pass something to keep valid. The order of steps is each
  algorithm's substance; data picks the kind and the numbers.
- **Generating a neighbour's rim to match it.** The owner ruled it out, and it cascades: that
  neighbour's rim depends on its neighbours.
- **A draw per edge for streams** ("does a stream cross here?"). Each square would see stubs:
  streams that start and stop at edges for no reason. Drainage costs one pass and gives
  streams that run from springs to rivers.
- **Carried keys for seals,** kept safe by a rule each for fire, theft, sale, and other
  levels, or by a keyring that swallows them. More rules, and a softlock in any one missed.
  The owner chose stones.
- **Opening far gates when a level is generated** (generation reading which marks are struck).
  A level would no longer be a function of the seed, and a level made before the strike would
  differ from one made after. Opening on arrival costs one loop.
- **Letting teleports work on puzzle levels,** argued safe by the open-from-inside rule alone.
  The owner ruled it: they do not work there. The inner-side rule stays for falls and for
  arrivals from below.
- **A hidden cave behind two or three cells of rock.** It breaks the one-wall breach rule that
  every sealed room keeps; one cell, found by search or by the vein beside it, is enough.
- **Tile-constraint solving for buildings.** #2636 found no integer implementation, and a
  castle and a minster are better said as "what constrains what" than as tile adjacency.
- **The minster read from the Mynster's teaching** (rays, a walk round the lamp, the sick
  behind the lamp hall). It invented lore, contradicted itself in two places, and put a
  Mynster altar where the data has the Dark's. The owner gave the plan in §3.4.

**Cut for want of a user** (the house rule against speculative abstractions; each comes back
as its own small issue when a floor or a square asks for it):

- **Outlines** (the first draft's §2.1 and S3): round, ring, crescent, cross, lobes, ragged.
- **Line courses** (O11): old walls, dykes, and hedgebanks routed by hash across squares.
- **A round tower wall.**
- **The steading as a land** (`Landscape::Farm`): it is a location (§6.6).
- **New swamp and woodland terrain** (willow, sapling, short grass): the recipes use what
  exists.

## 13. Questions for the owner

Answered since the first draft, and written in above: seal-stones (§5.2); seals from the fifth
floor of Grundlēas and across dungeons (§5.5, §5.6); teleports off on puzzle levels (§5.1);
farmland painted on the overworld (§6.5); the dead in hidden caves (§4); the minster's plan
(§3.4); the castle is the last duke's seat in the south-east, not Brocenburg (#2645).

Still open. Each has a default; the work proceeds on the default unless answered otherwise.

1. **The castle's numbers** (§3.1): 8 floors of 120×48, danger 26 at the gate to 40 in the
   duke's hall, climbing if a branch can. Default: as proposed; corrected on #2645.
2. **Which far seals the game's own dungeons get** (§5.6): which stone opens which gate, and
   where. It is the story's (#2645: what the duke let fail). Default: none until that content
   is written; the mechanism ships with a showcase pair.
3. **A far gate on the way to a victory.** As designed, a gate opened from another dungeon
   only ever guards an extra (§5.5, rule 4), so it cannot lock a run. If the better victories
   of #2645 need one on the required way, say so: the load checks grow by one proof. Default:
   extras only.
