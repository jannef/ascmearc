# Ascmearc — Level generators: places made by different algorithms

Design for #2640, written against `origin/main` at 908255a3d (version 0.26.0). Nothing here is
built; §11 cuts it into issues. The research it builds on is #2636. Every statement about what
exists was read from the files named; what could not be checked without building is marked
*(unchecked)*.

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
12. Alternatives turned down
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
| The minster: an east–west hall with aisles, side chapels, a crossing, a chancel with an apse, a cloister, a chapter house; then ruin and flood by depth, `rejoin` so no way needs a swim | `mapgen/minster.rs` | The plan is replaced (§3.4); the ruin, the flood, `rejoin`, the fittings, and the parameters stay |
| The mines: parallel drives a fixed 12 rows apart, cross-cuts, walled chambers, natural hollows, lava, timber | `mapgen/mines.rs` | The layout step is replaced (§3.3); the rest stays |
| Local areas, 80×40, one per overworld cell with a land or road `landscape`; left by any edge, back to the overworld cell; entered from the side the player stepped from | `mapgen/local/`, `docs/dev/overworld.md` | Kept. §6 and §7 |
| Six lands, **one algorithm**: `cover.rs` has a function per land, and each is noise patches plus scatter with other shares. Their chances and counts (`features`) are constants in code | `local/cover.rs`, `local/mod.rs::features` | This is the owner's complaint outdoors. §6 gives each land its own algorithm and moves the numbers to data |
| What squares agree on today: the *share* of woods blends toward the neighbour's land; a river or lake lies along the side the overworld has it. What they do not: a road leaves at `junction ± 6`, drawn per square; a brook picks its own two sides and places; a river's width is drawn per square | `local/road.rs`, `water.rs::brook`, `water.rs::sides` | §7 |
| The overworld is hand-made, 120×60. No farm or farmland terrain exists; the campaign design reserves "4 farms and hamlets". Mountains, the volcano, rivers, and lakes have no local area; a location (town, dungeon mouth, tower) leads to its own level | `campaigns/ascmearc/levels/ascmearc.toml`, `data/terrain/7xx–9xx` | §6.6, §6.7, §7.5 |
| The human church: the Mynster, whose teaching is **the Lamp** ("the Light lit a lamp against the dark and gave it to men to carry"); it stresses mercy, burial, the sick, and penance before healing ("Pray first, then come back to me"). Fennmynster is its drowned mother house | `data/faiths/010-mynster.toml`, `docs/design/religions.md` §3.2 | §3.4 builds the monastery's plan from these lines and from nothing outside the game |

## 2. The shared blocks, and how a recipe uses them

**Decision: no pipeline type, no pass registry, no steps listed in data.** A recipe stays what a
generator is today: one function `build(canvas, rng, needs, params)` that calls plain functions
in its own order. What is shared is a handful of small modules those functions live in. Data
picks the kind and its numbers; the order of steps is code, because the order is the algorithm.

The blocks, each a module under `mapgen/`:

### 2.1 Outline (`outline.rs`)

A `Mask`: the cells a level may use; everything outside stays solid and no later step digs it
(the stamped grid already gives that protection to vault cells). Shapes, all integer tests, rows
counted double as `local/` does so a circle looks round on screen:

| `shape` | What |
|---|---|
| `full` | the whole box (today) |
| `round` | an ellipse filling the box |
| `ring` | a round with a middle left out; `hole` says what fills it: `rock`, `water`, `lava`, or `chasm` (rock for now; a chasm is a later terrain) |
| `crescent` | a round less an offset round |
| `cross` | two bars |
| `lobes` | two to four overlapping rounds |
| `ragged` | any of the above with its rim pushed in and out by one-dimensional noise |

In data it is one more optional parameter on `rooms`, `caves`, `tunnels`, and `mines`: `outline =
"ring"`, or a weighted list (`outline = [{ shape = "full", weight = 6 }, { shape = "ring",
weight = 1 }]`) drawn from the map stream first. `full` draws nothing, so every floor that does
not ask for an outline is unchanged. The castle and the monastery make their own outline
(§3.1, §3.4); a tower's is its clearing's wall (a round tower needs only `Content::fit_tower`
to read the wall's cells instead of its box; not in this design's order of work).

### 2.2 The site (`site.rs`)

What every floor of one branch shares: the castle's curtain and towers, the mine's shaft and
lodes, the monastery's lamp and rays. It is drawn from a new stream, `site/<branch id>`, so it
is a pure function of the seed and the branch and floors are still made in any order (the tower
already works this way with its stairs, known at load). A site is a small plain struct per
kind, computed at the top of `build`; it is not saved.

This is the cheapest thing in the design that makes a place feel like one place: the same
walls on every floor of the castle, the same shaft down the mine.

### 2.3 The room graph (`graph.rs`)

`Plan { rooms: Vec<Room>, links: Vec<Link> }`: a room is its cells (or box) and a role; a link
joins two rooms at a cell and says what stands there (a gap, a door, a seal, a secret door).
`rooms.rs` has this already as its private `Room` with doors; the tunnels have `Cavern`, the
mines `Chamber`. The graph is lifted out when its first reader needs it (the castle, §3.1), not
before. Readers: role assignment by depth, the seal planner (§5), and the tests. Caves have no
rooms and use cell distances only.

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
   not on a special room, both sides inside the mask. Score: the least detour of its two sides.
3. Open the best candidate if it scores at least `min_detour` (percent of the floor's longest
   walk, in data); ties by cell order. Recompute; repeat up to `loops` times, each at least
   `gap` steps from the last. What is opened is the kind's choice: a door, an arch, a bored
   squeeze, a fallen wall.

Every loop made this way shortens a real walk, which is what fleeing and flanking need.
`rooms` and `tunnels` switch to it; the castle and the monastery use it after their own loops.

### 2.6 Validation

`connect::validate` stays the one gate. It grows three checks, each only where the level has
the thing: the mask is respected (§2.1), a sealed room of any shape has a sound breach (§4;
today's check, generalised from the box), and the seals open in order (§5.3). Local areas keep
`reach::validate` and gain the edge checks (§7.6).

### 2.7 How a land picks its recipe

Dungeons are done (§1). Outdoors gets the same shape: a new `data/lands.toml`, one table per
`Landscape`, every one required (as `data/encounters.toml` requires every land), holding the
land's `generator = { kind = "woods", ... }` and the numbers now in `local/mod.rs::features`
(pond, ruins, deer, the beast, the glade) and in `cover.rs` (wood shares). Terrain keeps
choosing its land with `landscape = "forest"`. A campaign that wants its plains made another
way changes one line.

## 3. Dungeon recipes

Each is described by what it lays first and what that constrains, because that order is where
the feel comes from.

### 3.1 The castle (new kind `castle`)

**The feel:** a built place with an outside and an inside, a front and a back. You are always
some number of doors from the gate, and the rooms get more private the further in you go. You
move through rooms, not along corridors.

**The algorithm: enclosure from the outside in.**

1. **The site** (`site/<branch>`): the curtain, a thick wall (three cells: wall, a one-cell
   passage inside it, wall) set in from the level's edge, a rectangle with up to two corners
   cut or one side bowed; a tower at each corner and one more per 30 cells of a long side
   (round or square, one draw for the castle); the gatehouse on one side. Each tower has a
   stair cell. The same on every floor.
2. **The great spaces** (the floor's map stream from here): the great hall (the largest room,
   long and narrow) and the ward (a wide flagged room that stands for the courtyard; pillared
   on floors below the first), laid along the long axis in a drawn order.
3. **The ranges:** the band between the curtain and the great spaces, five to eight cells deep,
   is cut along its length by cross walls into rooms (`tower::divide`'s rule, one way only).
   Rooms in a row open into each other by doors in a line near the outer wall, and each range
   has one to three doors onto its great space. No corridors are dug anywhere.
4. **The wall passage:** the passage in the curtain runs from tower to tower, with a door into
   a range here and there. It is the castle's long loop.
5. **Roles by depth:** count doors from the gate over the graph (§2.3). Rooms take roles from
   a table in data, each with a band of depth, a least size, and what it needs beside it:
   guardroom and stores shallow, the kitchen beside the hall, the chapel and armoury in the
   middle, the lord's chambers and the strongroom deepest. A role is dressed with what exists:
   a room effect where one fits (`armoury`, `forge`, `hearth`, `shrine`, `scriptorium`,
   `treasury`), else `dress.rs` furniture (`table`, `bed`, `barrel`, `weapon_rack`, `shelves`).
6. **Stairs:** the `<` in the gatehouse on the first floor; below it, in the tower whose stair
   cell the floor above put its `>` on. The `>` in the tower farthest to walk.
7. **Ruin** (a ramp, the minster's code moved to a shared `ruin.rs`): walls between rooms
   fallen to rubble, the wall passage blocked in places, a tower broken open.
8. Vaults take a range's slot before the cross walls are drawn. Then loops (§2.5, at most
   two more), light (sconces, as `rooms`), patrols (the wall passage is a patrol's lap),
   special rooms and shops on what the roles left plain.

**Validation:** `connect::validate`; a hall, a ward, and a gatehouse exist; every range room is
reached; the wall passage or a loop door makes at least one cycle.

**First user:** Brocenburg, "the broken fort" (§13, Q3), on larger floors (120×48; the kind's
least size is 100×40) and with ruin high from the first floor.

### 3.2 Towers (exist)

Unchanged. They gain nothing here but the option of a round wall (§2.1).

### 3.3 The mines (the `mines` kind, its layout replaced)

**The feel:** nobody dug here for the fun of it. Every tunnel goes to ore or comes back from
it, and you can read where the ore was from where the tunnels are.

**The algorithm: the ore first, then the digging that follows it.**

1. **The site:** the shaft (a cell and the station round it, the same on every floor: the
   stairs stand there) and two to four **lodes**, each a bent band through the rock, drawn once
   for the branch and shifted a few cells per floor so a lode leans as it goes down.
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
   shaft by walking: the way down is through the workings, not beside the way in.

`openness` and `lava` keep their meaning. Fyrdelf's twelve floors use it; Ūtgang stays a
`passage`.

**Validation:** as today, and every stope is joined to the shaft.

### 3.4 The monastery (the `minster` kind, its plan replaced)

Today's plan is a real-world church: a nave, aisles, a chancel, an apse, a cloister. This
world's church is the Mynster, and its teaching is the Lamp (§1). The plan below is drawn from
that teaching's own lines and from nothing else.

**The feel:** a house built round one light. Wherever you stand in the sound parts of it, there
is a straight way with the lamp at its end; the deeper and more ruined it gets, the fewer of
those ways still show it.

**The algorithm: a centre, rays from it, and three quarters hung on the rays.**

1. **The site:** the lamp's cell, near the middle, and five to eight **rays**: straight ways
   out from it, their slopes from a fixed table of whole-number steps. The same on every
   floor: the lamp of each floor stands over the lamp of the floor below.
2. **The lamp hall:** a round room about the lamp (an `altar` of the Mynster with `candles`; the
   altar's record as today's `lay_altar`). *The Light lit a lamp against the dark.*
3. **The walk:** a ring passage round the lamp hall, walled from it but for **one door, on the
   side away from the gate**. Whoever comes in walks round the lamp before reaching it.
   *Penance before healing.*
4. **The rays** are cut as straight passages from the walk outward, each ending in a small
   lamp room (a lesser light, `candles` or a `sconce`). *Given to men to carry.* A ray is
   never bent and nothing is built across it, so the lamp shows down its length.
5. **The three quarters** fill the wedges between rays, one work of the Mynster each
   ("We heal, we bury, and we pray"), every room with a door onto a ray:
   - **the sick:** long wards with beds in rows, a still-room, a spring; reached only through
     the lamp hall (its door opens off the hall's far side), so the plan itself says "pray
     first, then come back";
   - **the dead:** a washing room, tomb ranges (`sarcophagus`), the ossuary (`bone_wall`), the
     founder's shrine;
   - **the house:** rows of small equal cells for the brothers and sisters, a refectory, a
     kitchen, stores, the scriptorium.
   How the wedges are shared out is a ramp: the house has most of the upper floors, the dead
   most of the lower.
6. Then today's steps unchanged: vaults (stamped first, the plan laid round them; the sunken
   crypt on the bottom), fittings, **ruin** and **flood** by their ramps, `rejoin`, stairs (the
   `<` in the house or at the gate, the `>` far by walking), lights, patrols, locked stores,
   special rooms. The walk and the rays are core space as the hall and aisles are now: never
   deep water, never a locked door.

The radial plan and the single door give long detours by themselves; the loop pass (§2.5) and
the ruin's fallen walls cut them, more the deeper the floor.

**Validation:** as today (every floor joined, the stairs without a swim), and on a floor with
ruin below a threshold the lamp is in line of sight from the outer end of at least half the rays.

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

Stays the plain dungeon. It gains the outline (§2.1), the `>` and the key by walking distance
(§2.4), and loops that cut detours (§2.5). Rounded or broken room corners (#2636's idea 6) are
left to a later issue: variety of shape, not of algorithm.

## 4. Hidden caves

**What they are:** small caves sealed in the rock beside the level, and now and then a chain
of them. Nothing leads to them. They are for the player who digs.

**Decision: a hidden cave is a sealed special room** of a new effect `hidden_cave` (`sealed =
"dig"`, as the greater treasure room), with its cells as the room's cells. Everything that makes
a sealed room safe and findable then applies unchanged: `connect::validate` exempts its cells
if the breach is sound; stairs, keys, the hidden location, and creatures are never inside;
traps, the population, and the spawner keep out; the breach "sounds hollow" to a search and to
the stone sense; a pick-axe, a rod of digging, or a blast opens it; it is saved and dumped.

**Placing** (a new step after validation, stream `hidden_caves/<level id>`, so a floor without
them is exactly its old self; chance, count, and sizes per floor in the kind's table):

1. Find the rock that is deep enough: cells at least `skin + 2` from any open cell, the edge,
   a stamped cell, or a special room.
2. Draw a start there and grow a pocket by branching growth (§3.5), 12 to 60 cells, never
   nearer than `skin` cells of rock (one to three, drawn) to the level's open ground.
3. The breach is the rock cell where the pocket comes nearest a cell reached from the `<`.
   Where the skin is two or three cells thick, the breach is the first of them and the rest
   crumble as ordinary wall behind it.
4. With `system` percent, grow one to three more pockets from the first, each joined to the
   last by a one-cell squeeze, each deeper in the rock.
5. `build_walls` faces the pocket as it faces any open ground, from inside. The main cave's
   walls do not change: its side of the skin was wall already.

**Leading a miner there** (existing mechanics only):

- the hollow wall, found by searching;
- **veins:** on a floor with hidden caves, the vein step starts one vein at a breach and grows
  it along the skin. Whoever mines the ore breaks through. This is the main way they are found;
- nothing else. No message on arrival (the greater treasure room has one; a cave nobody knows
  of should not).

**What they hold** (existing kinds of thing, numbers in the effect's row):

- richer veins in their own walls, and `crystal` and `fungus` as terrain;
- loot cells of a better grade than the floor's, rolled by the level's one loot stream after
  the special rooms' own (one more step at the end of `mapgen::Loot`'s order), the grade a step
  better in each further pocket of a system;
- a chest in the last pocket of a system, by the effect's `treasure`;
- no creatures in the first cut (Q5).

**New, and named as such:**

1. The effect row and the placing step.
2. **A teleport never lands in a sealed room whose breach still stands** (`World::lands_on`,
   which the teleport trap and Blink share). Today either can drop a player without a pick-axe
   into a greater treasure room with no way out. That is a softlock in the game now; hidden
   caves would make it more likely, so it is fixed first.
3. `treasury::stamp` and `content::breach_fault` read "the room's cells" where they read "the
   box".

## 5. Seals: lock-and-key where walls cannot be broken

The owner's rule: lock-and-key only in special dungeons whose walls cannot be broken. On an
ordinary floor a locked door is a short delay (kick, pick, dig round), and `lock_rooms` stays
as it is.

### 5.1 The sealed level

A level plan field, `walls = "adamant"` (the name of a wall terrain with no `hardness`; the
tower wall is already one). The kind builds with that wall, as `tower::palette` swaps the
palette today; only walls are ever dug, so the rock behind needs nothing. Such a level has no
veins, no sealed rooms, and no hidden caves: `content` refuses the combination at load.

### 5.2 Gates and seal-stones

**Decision: the "key" is not an object.** A carried key can be burnt in a fireball's pile,
sold, stolen, dropped on another level, or left in a body the player cannot get back to. Each
of those would need a rule of its own to keep the win reachable. So:

- a **gate** is a terrain that is solid, see-through (a grille: the player sees what is behind
  it), not a door (no kick, no pick, no Knock), and has no hardness;
- a **seal-stone** is a standing feature in the same level (solid, like an altar, with no
  hardness). Walking into it opens every gate that bears its mark, for good;
- **a gate opens from its inner side to anyone**: bumping it from the side away from the
  level's `<` opens it, for good.

The third rule is the whole no-softlock argument for arrivals that skip the order (a Blink
past a gate, a teleport trap, a fall from the floor above, coming up the `>` from below, a way
up from another branch): **from any cell the player can walk out to the `<`, and from the `<`
everything can be reached in order.** Nothing has to forbid a teleport.

State: `seals` on `LevelTemplate` and `LevelState`, by the gate's cell: the stone's cell and
the inner side. One fixture module (`world/fixtures/seal.rs`) and one line in the bump
dispatch. No callbacks: the bump on the stone sets the gates' terrain there and then.

### 5.3 The planner

It runs inside the kind's `build`, on the room graph (§2.3), after the links and stairs are
laid and before loops. Kinds with a graph can ask for it (`seals = [1, 3]` in data): `rooms`,
the castle, the monastery.

1. **The spine:** the path from the arrival room to the `>` room in the graph.
2. **Where gates may go:** the graph's bridges (the links whose loss parts it; one depth-first
   walk in link order) that lie on the spine. Draw up to the asked number among them, spread
   along the spine. If there are too few bridges, the planner picks a spine link anyway and
   walls up the other links that cross the same cut (a loop inside one region stays).
3. **Regions:** the gates cut the level into regions 0 (arrival) to k, in order.
4. **Stones:** the stone of gate *i* goes in region *i − 1* (with `backtrack` percent, in an
   earlier one), in the room farthest to walk from the gate that is not on the spine. So the
   player meets the gate first, sees through it, and has to go and look.
5. **The way back:** if the walk from the stone back to its gate is longer than `long_way`,
   the loop pass (§2.5) may open one door between the stone's branch and the spine, both ends
   in one region. Loops never cross a region's border.
6. The `>` is in region k. On the bottom floor of a branch the named vault is.

### 5.4 The validator

It does not trust the planner; it reads the finished grid.

1. Flood from the `<` over walkable cells and doors; gates are walls. Open every gate whose
   stone is in the flood. Repeat until nothing opens. Every walkable cell must then be
   reached, and every gate open. (So every stone was reachable before its gate: the order
   holds.)
2. For every gate, at the moment before it opened, the cell on its inner side was not in the
   flood. (So "inner" is true, and the open-from-inside rule can never be used to skip a gate
   from the front.)
3. With every gate passable from its inner side only, every walkable cell reaches the `<`.
   (The way out, from anywhere.)

A level that fails is discarded and the next attempt's stream used, like any other.

### 5.5 What is not decided here

Which dungeon is sealed (Q2). The planner, the terrain, and the fixture are built and tested on
a showcase branch (as the towers were on `tower_climb`).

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
| a lone farm | `steading` | a house sited by rule, then rings of use outward into the wild land | the wild land, then a fence, then a yard |

A road cell stays what it is: the land of most of its neighbours, with the road through it.

### 6.1 Woods (forest and dense forest)

1. **Canopy** and **age**, two world fields (§7.2). Where canopy is under the land's level
   there is a clearing. Age picks the stand: old (big trees four or five cells apart, bare
   floor between, bluebells), middle (trees two or three apart, bushes), young (thicket:
   bushes and saplings, mostly shut).
2. Trees are set by spacing, not by chance per cell: `cover::scatter`'s rule (no two nearer
   than the gap), the gap read from the age at that place.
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
   per 30 cells of its length. The join pass then guarantees every shelf is reached.
4. The top shelf may hold a standing stone; pines on the shelves' backs.

The game has no height in its rules: a crag is a wall, a shelf is ground. The lines are what
the player reads.

### 6.4 Fen (swamp)

1. Height against a water level: below it by much, deep water (never on the rim, never with a
   dry cell beside it, as lakes today); below it, shallow water; near it, marsh and reeds;
   above it, hummocks with willows and dead trees.
2. Pools are joined by sluggish channels along the lowest path between them.
3. The join may wade (shallow water is walkable) but prefers dry ground, so there is always a
   mostly-dry way from side to side and it is never the straight one.

### 6.5 Fields (farmland; new land, new overworld terrain)

1. **The block grid:** field boundaries are lines in world coordinates, their places a hash
   of the line's number (§7.2). A block that lies across two squares is therefore the same
   block in both, and its hedge meets itself at the edge.
2. Each block's inside is decided by a hash of the block: its use (plough, stubble, crop,
   pasture, fallow, orchard), its boundary (`fence`, `drystone_wall`, hedge of `bush`), and
   one gate.
3. **Lanes** are courses (§7.3) toward neighbouring farmland, roads, and towns; every block's
   gate opens on a lane or on a block that has one.
4. A barn or a byre now and then (outdoor vaults marked for farmland).

New terrain: `plough`, `stubble`, `crop` (three ground terrains). New overworld terrain
`farmland` and `Landscape::Farmland`, painted by hand round the towns (Q4).

### 6.6 Steading (a lone farm; new land, new overworld terrain)

1. The land under it is made first by the recipe of most of its neighbours (as a road cell).
2. **The site:** the cell that scores best on: dry, level, near water (a stream, else a pond
   is dug), not on the rim, a short walk from a road port if there is one.
3. **Rings outward:** the house and one or two outbuildings round a yard (outdoor vaults
   marked for a steading; the Burnt Steading is one); a fenced garden and orchard; two to four
   fenced fields with gates; then the wild land again, grazed (short grass, no bushes) for a
   distance.
4. A track from the yard to the road port or the nearest way port.

Who lives there is content, not this design.

### 6.7 What picks what

`Landscape` gains `Farmland` and `Farm`. `data/lands.toml` (§2.7) maps each land to its kind.
`data/encounters.toml` and `data/forage.toml` need rows for the two new lands (their loaders
require every land).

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
  road, a lane, a trail, a wall). §7.3.

Everything else (a pond, a ruin, a glade, a herd) is the square's own, drawn from its own map
stream, and keeps at least two cells from the rim.

**The rim rule:** the outermost row and column of a square are made only from fields and
courses. No draw from the square's own stream changes a rim cell (a new claim, `Rim`, above
`Fixed` in `land.rs`). So a retry (attempt 2 of 16) changes the inside and never the edge.

### 7.2 World fields

A field is value noise as `local/noise.rs` makes it, with one change: a lattice value is not
the next draw of the square's stream but a hash of the seed, the field's name, and the lattice
point's **world** coordinates (`rng::lattice`, FNV-1a written without allocation as
`stream_key` is). A cell at `(x, y)` of square `(cx, cy)` samples at `(cx × 80 + x, cy × 40 +
y)`. Two squares side by side then sample one unbroken field.

- The canopy, age, height, and wetness of §6 are fields. A tree line, a crag line, a pool's
  shore are where a field crosses a level, so they run across an edge without anyone placing
  them there. This is how **forest edges and cliffs** cross.
- A land's levels (how much canopy counts as woods) differ by land. Near a side they blend
  toward the neighbour's, as `cover::wood_share_at` blends shares today, over the nearest
  third. So across a forest–plains border the tree line wanders over the border instead of
  following it.
- The field-block lines of §6.5 are a field of another shape: a hash per world line.
- A river's or lake's bank today wanders by a noise drawn per square and a width drawn per
  square. Both become functions of the world position along the bank, so the band a river
  lays along the north side of one square meets the band along the north side of the next.

### 7.3 Courses and ports

A course crosses an edge at a **port**: a place along that edge and a width, a pure function
of the seed, the edge (its two cells, the smaller first), and the course's kind. Both squares
compute it; neither generates the other. Inside, each square joins its ports its own way (a
winding line, `water::course`; or a cheapest path over its cost grid), and marks the port's
cells on the rim first.

Ports of different kinds on one edge are placed in a fixed order of kinds, each keeping a gap
from those before it, so they never collide; that order is a function of the edge too.

Which edges a course crosses is decided on the overworld, by one of three routers:

| Router | Decides from | Courses |
|---|---|---|
| **map** | the hand-made overworld: this cell and that one are both road (or one is a location) | roads (as today, but the port replaces `junction ± 6`), lanes between farmland cells |
| **fall** | the drainage of the overworld (§7.4) | streams |
| **line** | origins drawn by hash, a direction, a length in squares | old walls and dykes; hedgebanks |

And one course every edge between two walkable cells has: a **way**, a gap of open ground two
cells wide at a port. It replaces "every side has ways out" as something each square arranges
alone: a dense forest's game trail now leaves at the place the next square's trail arrives.
`reach::arrival` keeps choosing where the player comes in, and gains one rule: **leave a
square by an edge and enter the neighbour across that same edge, and you arrive opposite where
you left** (the offset kept beside `WorldState::overworld_step`, cleared like it).

A diagonal road keeps crossing at the corner cell, a fixed place that needs no draw.

A request in a test or a scenario is the same thing by hand: `cargo dev-cli gen --level
local:25,20 --edge "E:stream@17,W:wall@30"` overrides the routers for that square.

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
  the number of springs above it: a brook one cell wide, then two, then a small river with a
  ford.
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
| mountains, the volcano | the height field is raised toward that side, so crags close most of it; streams may come *out* of it at a port; no way port: **a side toward land the player cannot walk onto need not have a way out** (today every side must). A square always keeps a way on every side toward a walkable cell |
| a river or lake cell | the band along that side, as today, its bank from the world (§7.2); a stream's port lies under the band and the stream runs into it |
| a location (town, dungeon mouth, tower clearing, graveyard) | a road port toward it, as today's rule that stairs count as road. No stream is routed through it and no field is asked of it: its level is hand-made. A hand-made level may later declare ports of its own in its file; not in this design |
| another land | the levels blend (§7.2); courses do not care |
| a road that ends | the road's course ends in the square: at the steading if there is one, else it thins to a trail |
| a hidden location's cell | a plain cell in every way, as today |

### 7.6 The checks

`reach::validate` gains: every port's cells on the rim are what the port says (running water
with the port's flow, road, open ground for a way); every port is joined to the inside; no rim
cell differs from what fields and courses give. The two-square test is in §9.

## 8. Determinism, saves, speed

### 8.1 Determinism

Unchanged rules: integers only, no hash-map iteration, a keyed stream per purpose, a failed
attempt retried from the next derived stream.

| New stream or hash | Key | Drawn when |
|---|---|---|
| the site | `site/<branch id>` | at the top of a kind's `build`; the same for every floor and attempt |
| hidden caves | `hidden_caves/<level id>` | after validation, before veins |
| a world lattice value | hash of seed, field name, world lattice point | on demand |
| a port | hash of seed, the edge's two cells, the kind | on demand |
| a spring; a down tie; a line course's origin | hash of seed and the cell | on demand |

The outline, the seal plan, the loops, and the castle's, mine's, and monastery's layouts draw
from the floor's map stream, in a fixed order, since a failed validation must be able to redraw
them. Everything keyed by a hash is independent of the attempt.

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
- new template and state fields (`seals`; the exit offset) default to empty and are left out
  when empty, as `hollows` is;
- replays and snapshots that cross a changed generator are remade, as now.

### 8.3 Speed

No generation benchmark exists today, so the first issue (§11, S0) adds the measurement
(`cargo dev-cli sweep --time`) before anything is changed. Budgets, release build, to be
confirmed against that first measurement and then held by an `#[ignore]`d test in the weekly
run:

| Level | Budget for all attempts |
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
  changed kind at fixed seeds; each outline; a square of each land; a sealed floor with its
  gates and stones drawn.
- **Property tests on validity** (`proptest`, as `tunnels_tests.rs` does):
  - every kind, every outline: joined, deterministic (two runs equal), nothing outside the
    mask;
  - loops: every opened loop's two sides were at least `min_detour` apart before it opened
    (measured by a true walk in the test, not the landmark bound);
  - castle: one hall, a cycle, every room reached, stair cells equal across floors;
  - monastery: every floor joined and the stairs without a swim (today's test); the sick's
    quarter is reached only through the lamp hall on a floor with no ruin;
  - mines: every stope joined to the shaft; every vein on a lode;
  - hidden caves: never reached from the `<` without breaking the breach; reached once it is
    broken; nothing the level needs inside; the main cave's cells equal to the same floor made
    without them;
  - seals: §5.4's three properties, and a walker dropped on any walkable cell reaches the `<`;
  - teleports: no landing cell in a standing sealed room.
- **The edge test:** for random seeds and random pairs of neighbouring cells, generate both and
  compare the facing rims: every port present on both at the same offset, kind, width, and
  flow; and the share of facing cells whose class (open, wood, rock, water) differs no higher
  than between any two neighbouring rows inside a square.
- **The sweeps** (`mapgen/seeds_tests.rs`, weekly long runs): every branch floor and, new,
  every one of the overworld's local areas (about 5,000) for a few seeds, each required to succeed
  within the budget.
- **By eye:** `cargo dev-cli gen --level <id> --seed <s>` for each kind (it gains `--edge`,
  §7.3, and prints the room graph's roles and the seal order); `print_areas` for squares side
  by side: a new `--around X,Y` prints a 3×3 block of squares as one map, which is how a seam
  is seen.

No goldens: all of this is map state.

## 10. What the player is told; the wiki

In the game nothing new is explained: a gate is seen, a stone is seen, a hollow wall is found
by searching. Player text (the gate's "sealed" line, the stone's, the hidden cave's name in
look mode) goes in `assets/lang/` with Finnish, and never mentions the seed.

The wiki states the truth: per branch its kind and outline odds (the dungeons page's
generated table); hidden caves (how often, how thick the rock, what they hold, that veins lead
to them) on the digging page; seals and the open-from-inside rule on the doors page; a page
per land saying what its squares are made of and its springs, ponds, and ruins odds (a
generated table from `lands.toml`). Each recipe's PR carries its wiki part.

## 11. Order of work

One issue and one PR each, small, in this order within a column; the columns are independent
after the shared row. Every PR updates `spec/07-generation.md`, `docs/dev/mapgen.md` or
`docs/dev/overworld.md`, and the wiki where a player fact changes.

**Shared (first):**

| | Issue | Changes output? |
|---|---|---|
| S0 | `sweep --time` and the budget test | no |
| S1 | Placement by walking distance: `rooms`' `>` and key; the population's keep-away (§2.4) | rooms floors, populations |
| S2 | Loops that cut detours; `rooms` and `tunnels` use them (§2.5) | rooms, tunnels |
| S3 | Outlines (§2.1) | only floors that ask |
| S4 | `data/lands.toml`: the lands' numbers out of code (§2.7) | no |
| S5 | Teleports keep out of sealed rooms (§4, new 2) | no map |

**Dungeons:**

| | Issue | Needs |
|---|---|---|
| D1 | Branching growth for caves (§3.5) | — |
| D2 | Hidden caves: the effect, the placing, veins that lead there, loot (§4) | D1, S5 |
| D3 | The site stream and the room graph, lifted from `rooms.rs` (§2.2, §2.3), with the castle (§3.1) on a showcase branch | S2 |
| D4 | Brocenburg becomes a castle (content; Q3) | D3 |
| D5 | The mines: lodes first (§3.3) | D3's site |
| D6 | The monastery plan (§3.4); `ruin.rs` shared | D3's site |
| D7 | Gates and seal-stones: terrain, state, the fixture (§5.2) | — |
| D8 | The seal planner and validator, on a showcase branch (§5.3, §5.4) | D3, D7 |

**Outdoors:**

| | Issue | Needs |
|---|---|---|
| O1 | World fields and the rim rule; today's cover reads them (§7.1, §7.2) | S4 |
| O2 | Ports: roads, ways, arriving opposite where you left; `gen --edge`, `--around` (§7.3) | O1 |
| O3 | The fall, springs, streams; `brook` removed (§7.4) | O2 |
| O4 | Sides toward unwalkable land (§7.5) | O2 |
| O5–O8 | One land each: woods, open country, terraces, fen (§6.1–§6.4) | O3 |
| O9 | Farmland: terrain, the land, the block grid, lanes; painted on the overworld (§6.5; Q4) | O3 |
| O10 | The steading (§6.6) | O9 |
| O11 | Line courses: old walls and dykes (§7.3) | O2 |

## 12. Alternatives turned down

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
  See Q1.
- **Forbidding teleports past gates.** The open-from-inside rule covers teleports, falls, and
  arrivals from below with one rule and no special cases.
- **Tile-constraint solving for buildings.** #2636 found no integer implementation, and a
  castle and a monastery are better said as "what constrains what" than as tile adjacency.
- **A new kind for every variation** (round caves, ring rooms). Outline is a parameter; a kind
  is a different algorithm.

## 13. Questions for the owner

Each has a default; the work proceeds on the default unless answered otherwise.

1. **Seals: a stone you touch, not a key you carry** (§5.2). It cannot be lost, so the win
   cannot be. It costs the pleasure of holding a key. Default: stones. The other way is a key
   that goes on a keyring at pick-up and cannot be dropped, with the key's cell protected
   until then.
2. **Which dungeon is sealed?** None exists. Default: build the system on a showcase branch
   only; a real adamant dungeon is a content issue when you name one.
3. **Brocenburg as the first castle,** on 120×48 floors (it is 80×21 rooms now, four floors).
   Default: yes.
4. **Farmland on the overworld.** It is painted by hand. Default: the agent paints one or two
   cells round Cēaptūn and Holtwīc and three lone farms from the campaign design's reserved
   sites, and you correct it on the PR.
5. **Something asleep in a hidden cave?** A sealed sleeper harms no one until dug out, and is
   a good fright. It needs the "no creature in a sealed room" rule relaxed for sleepers.
   Default: no creatures in the first cut.
6. **The monastery's reading of the Lamp** (§3.4): one lamp at the centre, straight ways that
   show it, a walk round it before the one door, the sick reached only through it, three
   quarters for heal, bury, and pray. It is lore as much as layout. Default: as written.
