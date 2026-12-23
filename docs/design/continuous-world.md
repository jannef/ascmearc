# Ascmearc — A seamless world in chunks: the overworld and the underground

The surface (§3 to §9) is approved and built (`docs/dev/overworld.md` says how it works). What is
under it and above it (§10, built by §13) is not.

**The owner's direction (2026-12-05), in their words:**

- "i asked for a seamless world, not a scam seamless walking": truly seamless, the overworld
  **and** the underground ("we would need the underground to stay").
- "we do not need any automated walking logic beyond the dumb one we have today": the player
  simply walks. No "walk on" edge action, no travel shortcuts, no new auto-walk.
- "basically each world zone would be a chunk with x,y,z coordinates. we would probably have
  quite large chunk size, and all our current levels fit inside that chunk size. basically just
  have that as max parameters we ever want to pass to the level generators." "we want square
  chunks." "we can also reduce some level sizes if it's not justifiable."
- "there is no need to accommodate for screen size if the whole thing is implemented".
- "we would perhaps then refactor the reality breaking gnome shortcut into a portal and the end
  of the short tunnel, where the other end appears in the starter cave."
- "We can also have multi-chunk dungeon generators as gimmicks in the future."
- The biggest concern: "making the simulation run without tanking performance with the
  seamless world".
- "there is also some trickery required to figure out what happens when player continuously
  steps across same chunk boundary", "or walks up right down left up etc. on a chunk
  intersection".
- "so we will just freeze time when a chunk is 'not in focus', no need to catch up", because
  "the other alternative (catch-up) is not really possible due to how causality works, if we can
  have fires spreading across etc".
- "then we need to figure out how to make monster ai, pathfinding, LOS, hearing etc. work across
  boundary", "including monsters transitioning from a chunk to another".

Also decided: walking and map travel take roughly the same time, the map a little slower; a
staircase may span several depths; tunnelling into a hidden dungeon marks it on the map; ore in
open rock is unlimited; floors lie on every other z, with rock between; a staircase is one
position shared by the two floors it joins; towers and Heretogaburg stand in the world.

**The owner's decisions**, each written into the section it touches:

| # | Question | The owner | Decided | Where |
|---|---|---|---|---|
| 1 | Grundlēas | "Grundleas is outside the world. make that entire z-slice surrounded by undiggable rock" | outside the world; the column of chunks under its entrance is undiggable rock at every depth | §10.7 |
| 2 | Towers and Heretogaburg | stand in the world, their storeys above their squares | z below 0 is above the ground | §10.5 |
| 3 | The map's pace | "map travel: ok not important" | 125 % of the walk | §9.7 |
| 4 | Where the run starts | "scenario decides. it can be identical to what it is now, it can start on the map." | the scenario's choice: on the map as today, or on the walk | §9.6 |
| 5 | Mountains | "mountain is diggable sure. that means z=0 mountain tiles are just surface level underground chunks dwarf fortress style i guess" | a mountain or volcano square is a rock chunk at z = 0: underground at surface level | §4, §9.2 |
| 6 | Lakes and rivers | "sure, but trying to do that is probably death." | deep water, swimmable under today's swim rules, deadly in practice | §9.2 |
| 7 | Dungeons wider than a chunk | "let dungeon definition control if they want some layers reserve neighbouring chunks, in addition to the column below the entrance. we might want extra large levels, and we might want the dungeon to continue from some other column down after a larger level" | a floor's own data says which chunks it covers | §3.4, §10.2 |
| 8 | The vertical world's four questions | approved as recommended | Ūtgang's mouth lies beside Fyrdelf's; no cellars under Heretogaburg yet; one staircase between two floors; what hunts the player may follow through the castle's gate and the Skeul Hir's slab | §10.3 to §10.5 |

## 1. Summary

- **The world is a grid of square chunks of 120 × 120 cells, addressed (x, y, z).** (x, y) is
  the overworld square (120 × 60 of them: 14,400 × 7,200 cells a depth). z is 0 on the surface,
  2, 4, ... for the floors below it, −2, −4, ... for the storeys above it (§10.1). A mountain
  square is a rock chunk at z = 0 (§9.2).
- **Each depth is one level in world coordinates**, stored per chunk. Sight, light, noise,
  paths, areas, and fire work on world cells, so a chunk line is not a line to any rule: it is
  only where storage is cut.
- **Focus**: the 3 × 3 chunks around an anchor simulate; the ring of 16 around them is loaded
  and **frozen**; everything else is stored. The anchor moves only when the player is more than
  20 cells outside it, so stepping back and forth over a line, or circling a corner, changes
  nothing (§5.2).
- **Frozen means time stops there** (the owner): nothing acts, nothing burns or rots, no clock
  runs; it resumes exactly as it was. No catch-up.
- **A chunk is made in two parts**: terrain, a pure function of the seed and the place, which a
  worker may make ahead and a store may regenerate; and contents (loot, population, lairs,
  uniques), drawn once, in turn, from the run's state, and never regenerated (§3.2).
- **A plan says what each chunk at each depth holds** and where every stair and passage lies, so
  any floor is made alone (§10.2). A floor lies in one chunk, or covers up to four (§3.4).
- **A staircase is one cell of the two floors it joins** (§10.3). Two dungeons side by side at one
  depth are joined by a passage that is walked (§10.4). **Portals are the one exception to
  distance.**
- **Performance is gated**: no slice may slow the benchmarks by more than 5 % (§8.6).

## 2. What the underground starts from

| Today | Where |
|---|---|
| Every floor under or over the ground is a dense level of its own; only `world:0` is chunked. A stair is a link between level ids | `content/world_data.rs`, `world/levels/travel.rs` |
| `Chunk` is (x, y); the depth is in the level's id. A rock chunk's key already has a z (`rock:x,y,z`) | `chunk.rs`, `mapgen/fill.rs` |
| Floors of rooms and of caves are given their stairs: one cell for both floors a stair joins, drawn from the seed and the branch, at least 30 cells from the floor's other stair | `mapgen/stairs.rs`, `[stairs]` in `data/generators.toml` |
| A castle's and a tower's floors share their stairs' cells too, each from its own site | `mapgen/castle/site.rs`, `content/tower.rs` |
| **Mines** (Fyrdelf) keep the `<` in one shaft on every floor and place the `>` themselves; **the minster** (Fennmynster) places both. Neither lines up | `mapgen/mines.rs`, `mapgen/minster.rs` |
| Hand-made chains (Līctūn's twenty crypts, the reeve's five cellars, Gimmwīc) do not line up as drawn | `levels/*.toml` |
| Nothing falls from floor to floor, and teleports keep to focus | `world/magic/teleport.rs` |

## 3. The world in chunks

### 3.1 The chunk size: 120 × 120

| | |
|---|---|
| Every level of the world fits unchanged | widest 120, tallest 60 (§4); no level shrinks |
| One square is one chunk | the map keeps its grid and every location its cell |
| Square, as the owner asked | 120 steps across either way; today's 80-by-40 quirk goes |
| Focus covers what can matter | §5.2: the player is always ≥ 100 cells from the focus edge; sight + light is 60 |

80 would shrink eleven 120-wide floors for nothing; 160 makes every outdoor square 1.8 × the
cells of 120 with nothing needing it. Screen and view size do not constrain it (the owner).

For today's 80 × 40 local areas it means **120 × 120 squares, 4.5 × the cells**. The generators
take their size from `SIZE` and sample world fields at world coordinates, so a tree line keeps
its scale and a square holds more of it; what is counted per area (`lands.toml`, the area's
population) is retuned per cell in the same PR (O8).

### 3.2 Addressing and the chunk record

- A cell is (X, Y, z), X = 120·x + i, Y = 120·y + j; `Pos` stays `i32 × i32` and `Chunk` (x, y);
  z picks the level `world:z` (§10.1).
- **The chunk record** (new, small, per chunk): what is per level today and per place in a world:
  the level id it holds (`lytelscraef:2`, `local:14,27`, `ceaptun`, or `rock`), its name, kind,
  ambient, floor, seals, `no_teleport`, pervading effect, temperature, `ice_until`, its spawner
  (with its walkable-cell count, counted once when made), its stairs, and `frozen_at` (§5.3). A
  rule that asks "what level is this" reads the record of the chunk at the cell. A dense level
  outside a world has one record for all of it, so nothing changes there.
- **Determinism**: a chunk's terrain is made from keyed streams (a square from `Rng::map(seed,
  "local:x,y", attempt)` as today; rock from `"rock:x,y,z"`), never from visit order.

**Terrain and contents are made apart.** Today one call makes both, and the contents read the
run (`Visit`: the finder, the uniques met and dropped, the slain; `mapgen/mod.rs:519`). So:

| Part | What | Made from | Where | Regenerated? |
|---|---|---|---|---|
| **Terrain** | cells, features, the stamped level's map, ports, the attempt that passed | the seed and the place only | anywhere: a worker ahead of time, or the turn | yes: a stored chunk keeps only its differences from it |
| **Contents** | loot, the initial population, a layer boss's lair, a unique's place, gear and animated objects | the seed, the place, and the run's `Visit` **at the moment of commit** | in turn, when the chunk is committed to the state, in queue order | **never**: they live in the record's layers and the actor map from then on |

Commit is one step of the turn: the chunk's terrain (from the worker or made now) is put in the
state, then its contents are drawn from the `Visit` as it stands, with actor ids from
`next_actor_id`. Two queued chunks commit one after the other, so the second sees the first's
unique as met and cannot place it again. A worker can never make contents, so its timing
cannot change them; a store never remakes them, so ids are stable for good.

### 3.3 Storage

`Grid` becomes `Dense` (every level today) or `Chunked` (a `BTreeMap` of chunk to a 120 × 120
grid). A chunk is **unmade** (its terrain a pure function of the seed and its place), **stored**
(made, now evicted: its terrain differences from the generated terrain, its memory, its layer
entries, its attempt number), or **loaded** (in memory: in focus or frozen).

**Memory is stored as what it is**, the terrain as remembered (`level.rs:63`), never as "seen"
bits. A chunk can change in focus while unseen (a fire, a burned door, a dug wall); rebuilding
memory from seen bits and the current terrain would show what was never seen (the CLAUDE.md
perception rule). The record keeps: the cells never seen (run-length), the cells whose memory
differs from the truth and what they remember, and `ground_memory` and `object_memory` entries
as they are; every other seen cell remembers its true terrain. The round-trip property test
(§5.1) covers the memory layers.

**The generator is pinned**: a stored chunk is a difference from a regenerated base, so a base
that changes corrupts it silently. A `MAPGEN_VERSION` constant goes into the save envelope beside
the content fingerprint, and `save::decode` refuses a save made with another
(`GeneratorMismatch`). A test of golden chunk hashes (a square, a rock chunk, and a stamped
floor, three seeds) fails when generator output changes and says to bump it. Release saves were
already safe (pinned to the version); this makes development saves refuse instead of
corrupting. The 35 position-keyed layers stay
keyed by world cells (`BTreeMap::range` takes a chunk's rows out on eviction and puts them back
on load). **Actors never leave the one actor map** (§7.1).

### 3.4 A floor over several chunks

A floor larger than a chunk is **one level, made whole and stamped into each chunk it covers**
(`LevelState::stamp`). **At most four chunks, in any rectangle**: 2 × 2 (240 × 240 cells), or three
or four in a row. A floor two chunks wide or less is always in focus whole. On a longer one the far
end, more than a chunk away, is frozen, as land that far off is on the surface.

- **Its chunks are made together**: the first one needed commits them all in that action, the
  contents drawn once for the whole floor. A stored chunk of it needs the whole floor's terrain
  again, so that is made once for all its chunks and kept in the cache (§5.1).
- **Each chunk's record has the floor's id**, name, kind, danger, and item level, and the stairs and
  seals that stand in it. Walking between them is no arrival (`World::cross_place` compares ids).
  A place's own cells count from the floor's top-left cell, not the chunk's.
- **Each chunk has its own spawner** and counts and caps its own creatures, as every chunk does, and
  the first population is counted chunk by chunk too: a large floor is as full as a small one.
- **Memory, sight, paths, and noise cost what they do now**: 25 chunks are loaded whatever fills
  them, and the rest is bounded by reach (§8.2). What grows is the creatures: 320 on 240 × 240, four
  chunks at the cap of 80, took about 2 ms a turn (one run, the player waiting), of a budget of 16.

**The bound is the time to make one** (measured: a release build on a Mac in use, 6 floors each,
median and worst; the web takes about 1.7 times as long, §8.3):

| Generator | 120 × 60 | 240 × 120 | 240 × 240 | Largest in the world |
|---|---|---|---|---|
| Rooms (`voronoi`) | 7, 15 ms | 123, 158 ms | 479, 637 ms | four chunks, its limit raised from 200 × 100 |
| Mines | 4, 6 ms | 26, 43 ms | 56, 79 ms | four chunks |
| Caves, by style | 16, 18 ms | 224 to 780, 897 ms | 1.2 to 5.7, 8.7 s | **two chunks**, until they are made faster |
| Minster, castle | — | — | — | as today, 200 × 100: two chunks side by side |

So the worker makes the floors that the current floor's stairs lead to ahead of time, and natively
the stair does not wait. The web has no worker: there the stair waits for the
floor, 1.5 s at the worst of the sizes allowed (computed).

## 4. Every level in its chunk

| Level | Size | Chunk | Notes |
|---|---|---|---|
| An outdoor square (plains, grassland, road, forest, dense forest, hills, swamp) | 80 × 40 → 120 × 120 | (x, y, 0) | §3.1 |
| Mountains, volcano | none | (x, y, 0) | **a rock chunk at surface level** (§9.2), as in the underground (§10.1) |
| Lake, river | none | (x, y, 0) | the fill: deep water (§9.2) |
| Bridge, ford, the pass | none | (x, y, 0) | §9.2 |
| A location's square (cave mouth, barrow, mine, entrance; hidden ones too) | none | (x, y, 0) | land with the entrance in it (§9.3) |
| Cēaptūn, Holtwīc, Līctūn, three tower clearings | 90 × 32 at most | their square, z = 0 | stamped, the rest land (§9.4) |
| A branch's floor n | 60 × 30 to 120 × 60 | (entrance x, y, 2n) | under the entrance, unless its data says otherwise (§10.2) |
| Līctūn's twenty crypts | 70 × 29 at most | (19, 32), z = 2 to 40 | under the churchyard |
| The reeve's five cellars | 52 × 26 at most | (18, 28), z = 2 to 10 | under the town |
| Gimmwīc, Dēopgang's bottom | 72 × 26 | (18, 57, 24) | |
| The Skeul Hir | 120 × 30 | (18, 56, 24) | beside Gimmwīc (§10.4) |
| Ūtgang's three floors | 80 × 30 | (98, 21), z = 8, 16, 24 | the last beside Fyrdelf 12 (§10.4) |
| Tower floors | their clearing's size | their clearing's (x, y), z = −2, −4, ... | §10.5 |
| Heretogaburg's eight | 120 × 48 → 104 × 48 | (113, 56), z = 0 to −14 | §10.5 |
| Meyn Bew, Hellegeat's Pits, Grundlēas | — | **outside the world** | dense levels as today (§10.7) |
| Dev and scenario levels (`drakes_lair`, the showcase's arenas, `vast`) | up to 420 × 300 | outside the world | the 400 × 300 kind limits stay for them |

**Load checks**: a hand-made level fits one chunk and a generated floor what §3.4 allows its
generator; one level per chunk and z; an even z.

## 5. Focus: what simulates, what is frozen

### 5.1 Three sets

| Set | Which chunks | In the state? | Each turn |
|---|---|---|---|
| **Focus** | the anchor and its 8 neighbours at the player's z (360 × 360 cells) | the anchor is saved and hashed | actors act, fires and timers run, spawners tick |
| **Frozen ring** | the 16 around the focus at the same z (5 × 5 in all) | yes: a function of the anchor | nothing; read by queries (§6.2) |
| **Stored** | every other made chunk, every other depth | its compact record | nothing |

Other depths are never in focus: a stair or a portal moves the anchor to the new depth (§7.4).
A cache of recently evicted chunks (32) keeps the terrain their generator made so a
return does not regenerate; it is **not state**: a stored record round-trips exactly to the
loaded form (a property test), so whether a chunk came from the cache or from its record
cannot change anything.

### 5.2 The anchor and its margin: edges and corners

- The anchor moves only when the player stands **more than H = 20 cells outside it**, measured as
  the Chebyshev distance from the player to the anchor's 120 × 120 square, in x and y at once;
  then it becomes the player's chunk. It is updated **right after the player's action and before
  any creature acts**, so a creature stepping into a chunk on that turn sees the new focus.
- **An edge**: stepping back and forth across a line, the player is at most a cell or two outside
  the anchor; nothing moves.
- **A corner**: circling the point where four chunks meet in a loop of any size up to 20 cells,
  the player is within 20 of the anchor's square in both axes at every step (the Chebyshev
  distance to the square is the larger of the two axis distances, each ≤ 20); nothing moves.
- **Thrash needs 42 steps**: the anchor moves from A to its neighbour B when the player is 21
  cells into B; moving it back needs them 21 cells into A again: 42 steps at the least, and the
  chunks it brings back are in the frozen ring or the cache, so it costs a thaw, never a
  generation.
- **Coverage**: the player is never more than 20 cells outside the anchor, so never less than
  120 − 20 = 100 cells from the focus edge, and 220 from the ring's outer edge. What can affect
  them is within R = sight + the largest light = 60 cells. A load check refuses
  `120 − H < R`, so a longer sight or a bigger light later fails the check instead of reaching a
  frozen cell. The bond's view (`light_reach`) is not in R: it reads only loaded chunks, and a
  cell beyond them is unseen through the beast's eyes as through a wall.
- **Moves that are not steps keep the margin.** A teleport trap, a landing, a blink, or anything
  else that puts the player on a cell by rule may only pick a cell within the anchor's square
  widened by H, so it never moves the anchor and the proof above holds. A creature placed by a
  rule (an encounter's party, a summon) may be put anywhere in focus. Only an arrival (stairs, a
  portal, `>` from the map) re-anchors, and an arrival makes its focus at once (§8.3).
- **The z rule**: focus is only ever at the player's z. Stairs and a portal re-anchor at
  the destination (§7.4); the depth left is stored, as a level left is today.

### 5.3 Frozen: time stops

The owner's rule: a chunk not in focus is frozen, and resumes exactly as it was. The owner's
reason: catch-up "is not really possible due to how causality works, if we can have fires
spreading across": to catch up a chunk honestly one would have to simulate it with its
neighbours.

- **Nothing in a frozen chunk acts or changes**: its actors gain no energy, its fires do not
  burn, its blood does not dry, its corpses do not rot, its spawner does not tick.
- **Its clock stops.** Timestamps in the game are absolute (`GameTime`), so "stops" is done by
  a shift: a chunk records `frozen_at`; when it comes back into focus at `now`, every timestamp
  in it moves by `now − frozen_at` (fire events in `burn_due`, `burning`, `catching`, zones'
  `until`, hallows, risings, `ice_until`, blood and scorch ages, objects' freshness and rot, the
  spawner's next attempt). Each frozen actor records its own `frozen_at` (it may have walked in
  later than the chunk froze) and its statuses, its stay (`ally.rs` `until`), `risen`, and
  `rage_sleeps` shift by its own gap. This is one function per timed type, each written as an
  **exhaustive destructure** (`let Self { a, b, c } = self;`, no `..`), so a new field fails to
  compile until it is shifted or named as untimed. A red test checks the behaviour on a fixture
  that fills every timed field: a chunk frozen for a day then run for 50 turns makes the same
  events as the same chunk frozen for no time. The destructure, not the fixture, is what catches a
  field added later.
- **This differs from today's levels**, where what came due while away happens on return (`curse.rs`
  docs). Levels outside the world (Meyn Bew, the Pits, Grundlēas, scenario levels) keep today's
  rule; changing them is not needed for the world.

**What relies on time passing elsewhere, and what happens to it:**

| Thing | Lives in | When away | Fine? |
|---|---|---|---|
| The clock, the day, the moons, the weather | the run (`WorldState::time`) | runs | yes |
| Hunger, the player's statuses, diseases, quests (none is timed), stat training, piety | the player and the run | run | yes |
| Followers beside the player | in focus with the player | run | yes |
| A summon left in a chunk that leaves focus | its chunk | its stay pauses with it | yes: it is there when the player returns |
| A level's spawner (`spawn.rs` `Spawner::at`) | the chunk record | pauses | yes: today's levels already put it off to `every` after arrival |
| Cursed risings (`curse.rs`) | the chunk | pause | yes; today they would rise on return |
| Fires, zones, hallows, webs | the chunk | pause | yes |
| Ice | the chunk | follows the weather | yes |
| Blood drying, corpses rotting, food spoiling on the ground | the chunk | pause | yes (minor cheese below) |
| Regrowth | — | none exists | — |

### 5.4 What spreads or moves at the focus edge

One rule: **nothing writes into a frozen chunk, except a creature stepping in** (§7.3). The
spreading thing waits at the line and goes on once the other side is in focus.

| Thing | At the line |
|---|---|
| Fire (`fire.rs`) | a burning cell in focus gives no catch moment to a neighbour in a frozen chunk. When that chunk thaws, each of its burnable cells beside fire starts its exposure from that moment, as a newly lit neighbour does today. A fire in a frozen chunk stays lit, paused |
| An area spell, an explosion, a breath | touches only the cells and actors in focus; the frozen side is unchanged |
| Zones (clouds, laid areas) | do not move; their cells in a frozen chunk pause with it |
| Water and gas flow | none exists (`flow` is a river's direction, static); nothing to define |
| Noise | spreads through frozen cells (terrain is read); a frozen listener does not hear it and never hears it later |
| Light | a light in a frozen chunk shines on (§6.2) |
| A fleeing or chasing creature | steps across and freezes (§7.3) |

Deterministic because focus is a function of the saved anchor, and every rule above reads only
state.

**Exploits, stated** (the house rule is only "no softlocking victory"): walking away pauses a
forest fire at the focus edge (100 to 220 cells off, as the player stands); food left far away never spoils; a corpse kept far away
stays fresh; a cursed corpse far away never rises. Each is minor cheese and none can stop the
run being won: the stairs, the road, the towns, and the quests do not depend on anything
pausing.

## 6. One world space: queries across chunk lines

### 6.1 Each system, its per-level assumption, and its replacement

Because each depth is one level in world coordinates, every query already asks "the cell at
(X, Y) on `world:z`", served by the chunked `Grid` from whichever loaded chunk holds it. What
has to change is the few places that assume the level is small enough to scan or allocate whole:

| System | Today | Per-level assumption | World space |
|---|---|---|---|
| Sight, LOS (`fov.rs`, `perception/seeing.rs:132,213`, `sight.rs:210`) | a box of the view radius | width and height only clip | **no change** |
| Light: drawing (`perception/lighting.rs:99`, `light/bounce.rs:38`) | an `Area` around what is seen | width and height only clip | **no change** |
| Light: the sources (`light/cache.rs:235-300`) | statics gathered from every cell once per level; every static, fire, zone, and actor of the level walked each turn; masks kept per level for good | **whole level** | **bounded**: statics kept on the chunk record, counted when the chunk is made or its terrain changes; sources gathered from focus and the ring only; a chunk's masks dropped when it leaves the ring (S1c) |
| Hearing, noise (`noise.rs:605`) | Dijkstra in a square of `loudness / STEP_LOSS` | none | **no change** |
| Creature paths (`world/creatures/path.rs`, `ai.rs:602`) | A* within `bound` ≤ 64 | none | **no change** |
| AI targeting (`ai.rs`) | actors on the level | `on_level` | actors in focus, from the actor map |
| **Every other reader of the actor map** (33 `on_level` callers, 88 whole-map scans) | every actor of the level, or of the run | **whole map** | **bounded** by an index query, each with its rule (S4b, S4c): `in_focus` for what acts or notices (hearing skips frozen listeners, §5.4; notice, struck, spread, stride, rest's "enemies about"); `loaded` for what is seen or lights (perception, light, unseen); **per chunk** for counts (`hostiles_here` and the spawner's cap: each chunk counts its own, or nine focus chunks would share one cap); the whole map only where an id lookup or the player's own retinue needs it, said in a comment |
| Scheduling (`world/turn/schedule.rs:411`) | `actors.on_level(current)` | the whole level acts | actors whose chunk is in focus, player first then ascending id |
| Spawning (`world/creatures/spawn.rs:85`, `:226`) | counts walkable cells of the level; draws a cell over `0..w × 0..h` | whole level | the count kept on the chunk record; the cell drawn in the chunk |
| Teleport trap (`world/fixtures/trap.rs:510-516`) | `foot_reach` flood, then every cell of the level | whole-level flood and scan | flood from the victim, within the anchor's square widened by H (§5.2) |
| Landings, blink, nearest free cell (`magic/teleport.rs`, `levels/travel.rs`) | flood from the level's way in | whole-level flood | flood from the cell, bounded by the reach and by the anchor's square widened by H |
| Areas and bursts (`magic/spell.rs:99`) | cells within a radius | none | **no change**; cells out of focus untouched (§5.4) |
| Fire (`levels/fire.rs`) | the level's `burn_due` queue | one queue | events due in focus taken; frozen chunks' events wait (§5.4) |
| Ice (`levels/ice.rs:188`) | scans the level | whole level | each loaded chunk |
| Field forge (`crafting/field_forge.rs:95`) | floods the level | whole level | within focus |
| Reaches of the level's size (`magic/corpse_spell.rs:226`, `people/escort_waits.rs:73`, `creatures/incorporeal.rs:88`, `levels/travel.rs:555`) | `max(width, height)` | level size | capped at focus |
| Encounter placement (`levels/encounter_area.rs:96`) | the level's middle | one area | the chunk's middle |
| Digging's edge (`crafting/dig.rs:79`) | every level edge unbreakable | level edge | the world's edge only |
| Run to stairs (`world/turn/run_stairs.rs:68-81,163`) | Dijkstra over the perception's whole size | whole level | over remembered cells in focus |
| Known leavings (`perception/view.rs:129`) | loops every cell | whole level | the loaded chunks |
| Dumps (`dump/truth.rs`, `known.rs`, `map.rs`) | print the level | whole level | print focus (a `--window` layer) |
| The client (25 width and height reads: camera, map screen, minimap) | the level's size | whole level | focus and remembered chunks |
| The below view (`perception/below.rs`) | the `below` level at the same coordinates | another level | `world:0` at the same cell, held frozen (§10.5) |

### 6.2 A frozen or unloaded neighbour, as each query sees it

| Query | A frozen ring chunk | A stored or unmade chunk (beyond the ring) |
|---|---|---|
| Sight, LOS | sees its terrain, objects, and actors as they stand (frozen is not invisible) | never reached: 220 cells away, sight is 40; the bond's view stops there (unseen) |
| Light | its lights shine; its cells are lit | never reached |
| Noise | spreads through it; its listeners do not hear (they do not act) | never reached: noise is 30 |
| Paths | planned through it, within the search's own bound | treated as solid |
| Moving | a creature may step in, and freezes (§7.3) | refused: the cell is not loaded |
| Writes (fire, areas, digging, items) | refused (§5.4) | refused |

### 6.3 Bounds

Every query is bounded by its own radius, never by the chunk or the level: sight 40, light 20
(and bounce 3), noise 30, a path's bound ≤ 64, a spell's radius, a teleport's flood within the
anchor widened by H. A turn's
cost follows the view and the actors in focus, not the world's size, the number of loaded
chunks, or the number of actors ever made. The `walk-long` bench row (§8.6) holds it to that.

### 6.4 Order

Across chunks every iteration is in world-coordinate order (`BTreeMap` of chunks, cells in row
order) or actor-id order; no `HashMap` iterates anywhere (CLAUDE.md).

## 7. Creatures moving between chunks

### 7.1 Where an actor lives

**One world actor map, as today** (`world/turn/actors.rs`), with its index widened from level to
(level, chunk), updated on every move. Not per-chunk lists: an actor id stays valid wherever the
actor is, a quest target, a summoner link, or a leader link never needs a chunk to be loaded to
resolve, and saving needs nothing new. Evicting a chunk moves its terrain and layers out, never
its actors: they stay in the map, frozen. Ids come from `next_actor_id`, as today, and are never
reused. The cost: every creature ever made stays in the state. A run that walks 2,000 squares
makes tens of thousands (each committed square's population, met or not), so two things are
measured, not assumed: the turn (no reader walks the whole map after S4b–S4c; the `walk-long`
row) and the save (O13 measures bytes per actor and the total).

**The fallback**, if either fails its budget: the ordinary creatures of a **stored** chunk (no
quest, leader, summoner, or follower tie to anything outside it) move out of the actor map into
the chunk's record with their ids, and come back on load. The promise narrows from "every id
resolves without loading" to "every id with a tie resolves without loading", which is all a
quest or a link needs. It is O13's second PR if needed, and counted.

### 7.2 A move across a line between two chunks in focus

The same step as any other: the same turn, no delay, no re-spawn; the index moves the actor to
the new chunk. Its target, memory of the player, heard noises, path, statuses, inventory,
allegiance, leader and summoner links are fields of the actor and do not change.

### 7.3 A move into a frozen chunk

A creature in focus may step into a frozen ring cell (its path may lead there). It then freezes
mid-intent: its `frozen_at` is set, and it keeps its target and path. When that chunk comes into
focus it resumes with its energy and intent as they were, its timers shifted (§5.3). It cannot
step into a chunk beyond the ring (not loaded): that is a wall, at least 220 cells from the
player.

### 7.4 Across depths

| Way | Who | In the world |
|---|---|---|
| Stairs | the player, and followers within reach (`levels/stair_followers.rs`) | they arrive on the same cell of the other depth; the anchor moves to its chunk; the depth left is stored |
| A passage (§10.4) | anyone | a walk across a line like any other (§7.2) |
| A portal | the player and followers, as the stairs | as today |

### 7.5 Followers and leashed creatures

- The player's followers walk with them across lines like anyone (§7.2). One left in a chunk
  that leaves focus (100 to 220 cells behind, as the player stands) freezes and waits (§5.3). Map travel keeps the retinue (`allies/ally.rs` `retinue`).
- Posts, patrols (`spawn.rs` routes), dens, and shopkeepers keep their cells in world
  coordinates. A patrol whose route crosses into the ring walks in and freezes, and resumes
  there. Shopkeepers stand in towns, inside one chunk.

### 7.6 Tests

- A chase: a wolf at (119, 60) of one chunk hunting the player across the line into the next
  keeps its target and reaches them on the turn it would inside one chunk.
- Frozen and resumed: a creature that steps into a ring chunk keeps its position, energy, path,
  and status ends shifted by the time away, and moves on its first turn in focus.
- Across depth: an ally beside the player takes the stairs with them and is in focus below.
- A quest target in a stored chunk is in the actor map after save and load, its id unchanged.

## 8. Performance

The owner's biggest concern. Every choice above is held to it; this section is the measurement
and the gate.

### 8.1 What a turn's cost follows

A turn's cost follows the actors, not the cells: the largest level (`vast`) is cheaper than a floor
full of creatures (`delf`). So focus bounds the turn as long as no reader walks every actor (§6.1).

### 8.2 Per-turn cost: each hot path and its bound

| Hot path | Scales with | Bound |
|---|---|---|
| Perception (sight, light, memory) | the view | radius 40 + light 20 + bounce 3 (§6.3) |
| Actors' turns, AI | actors in focus | focus is 9 chunks; outdoor squares hold a few creatures each, a dungeon depth one floor's (the rock around it holds none) |
| Every other actor-map reader | actors in focus or loaded | the index; `walk-long` measures it |
| Light sources | sources in focus and the ring | per chunk |
| Paths | per search | `SEARCH_LIMIT` 64 |
| Noise | per noise | loudness / `STEP_LOSS` ≤ 30 |
| Spawning | attempts due | the walkable count is on the chunk record, never rescanned |
| Fire | events due | the `burn_due` queue |
| Teleports, landings | per use | flood bounded by the reach or focus |
| Anchor move (common) | — | **nothing**: no move, no work (§5.2) |
| Anchor move | chunks thawed and made | 3 enter focus from the ring (5 on a diagonal), a timestamp shift each; 5 enter the ring (9 on a diagonal), made off the critical path (§8.3) |

The per-turn work of a frozen chunk is zero; of a stored chunk, zero.

### 8.3 Generation off the critical path

- **Into focus**: the chunks that enter focus were already loaded in the ring: a thaw, no
  generation. A move never makes a focus chunk, except on arrival at a new depth or at the start
  (below).
- **Into the ring**: the chunks a move adds to the ring are committed **one per player action**,
  from a queue saved in the state, in world-coordinate order. The proof, in cells and chunks kept
  apart:
  - A player action moves the player at most one cell (§5.2: every move that is not a step stays
    within the anchor widened by H, and an arrival makes its own focus).
  - The anchor moves when the player is 21 cells into the new chunk, so the nearest cell of a
    newly queued ring chunk is at least (120 − 21) + 120 = 219 cells away.
  - A cell can be read when it is within R = 60 cells (§5.2), so the player has at least
    219 − 60 = 159 actions before any queued chunk can be read.
  - The queue holds at most 9 chunks (one diagonal move), each committed in one action, and the
    next anchor move is at least 42 actions away, so it never grows past 9.

  The load check, in cells: `queue_max × 1 action ≤ 2 × C − (H + 1) − R` actions, at one cell
  an action: 9 ≤ 159.
- **Natively**, a worker thread makes the queued chunks' **terrain** ahead (a pure function of
  the seed and the place, §3.2); the action that commits a chunk takes the finished terrain or
  makes it itself, then draws its contents. State is the same either way, so replays agree. On
  the web, one thread: terrain and contents of one chunk on that action.
- **A crossing's worst case**: an action that commits a chunk whose terrain is not ready makes it:
  10.3 ms natively at O8's median, about 17.5 ms on the web (1.7 × native, measured by O8 in
  #3027: a wasm build with the web profile, run in Node's V8, 1,800 squares at 120 × 120;
  worst 38–49 ms on the web, 23–27 ms natively), and bounded by O8's worst-case term (§8.6).
- **Arrival** (a stair, a portal, the start, or `>` from the map onto the walk): the 9
  focus chunks are made or thawed at once and the 16 of the ring queued. Underground that is a
  dungeon floor and eight rock chunks (rock is a fill and veins, far cheaper than a square). On
  the surface, 9 squares: about 95 ms natively (9 × 10.3 ms, O8's median) and about 160 ms on
  the web (9 × 17.5 ms), the price of a stair today. The gate measures it (the `arrive` row, §8.6).

### 8.4 Memory and residency

| | Count | Each | Total |
|---|---|---|---|
| Focus + ring, loaded | 25 | 14,400 cells × (2 B terrain + 4 B memory) + layers ≈ 100 KB | ≈ 2.5 MB |
| Eviction cache | 32 | the generated terrain, 14,400 cells × 2 B = 28.8 KB | 0.92 MB |
| Actors ever made | tens of thousands after 2,000 squares | measured in O13 | budget in O13; the fallback of §7.1 if over |

**Eviction**: a chunk leaves the 5 × 5 when the anchor moves; it goes to the cache, least
recently in the 5 × 5 first out, and from the cache to its stored record.

### 8.5 Save size

A stored chunk: terrain differences, its memory (§3.3: the unseen cells run-length encoded,
the cells remembered other than true, `ground_memory` and `object_memory` entries), its layer
entries. Its actors are in the actor map. Budget: **under 1 KB a walked, unchanged chunk** (a
test; a chunk walked through is mostly unseen runs and true memory, so it is small). The web keeps saves in `localStorage` (about 5 MB, base64; `docs/dev/saves.md`): a run
that walks 2,000 squares stays under 2 MB. If the test fails, the web backend moves chunk
records to IndexedDB (a storage change, not a core one).

### 8.6 The gate

Every slice of §13 runs, before and after, on one quiet machine, release build:

- `cargo xtask bench-turns`: the rows `hub`, `vast`, `world`, `forest`, `delf`, and `long`, each
  with its turn **and** its dusk-to-dawn rest (the rest's 500 ms budget, `REST_BUDGET_MS`); the
  rows `walk` (the full 5 × 5 on the surface: Cēaptūn, the road, forest, at its
  fullest), **`walk-long`** (the same after walking 2,000 squares, so the actor map holds tens of
  thousands; the world's `long`), and `arrive` (`>` from the map onto the walk: 9 squares made);
  from V6, `delve`: Fyrdelf 12 in the world, within 5 % of `delf`'s cost for as many actors;
- `cargo dev-cli sweep --time --seeds 3 --areas 300`.

**No row may get more than 5 % slower than main** (the PR quotes both tables; a run-to-run spread
above 5 % is re-run on a quiet machine, `docs/dev/optimizations.md` "Measurement lessons").

**Budgets**: `walk` and `walk-long` 16 ms a turn, as `vast` (`walk-long` within 10 % of `walk`:
the turn does not grow with actors made); a crossing with no anchor move at the cost of an
ordinary step (within the 5 %); `arrive` 150 ms native.

## 9. The overworld

### 9.1 Walking

The surface is `world:0`. The player walks from Beorggeat to Cēaptūn square to square with
today's movement, run, and run to stairs, and nothing else. There is no edge to leave by: the
edge rule (`edge_leave.rs`, `edge_reach`), `EdgeExit`, `edge_exit`, and `arrival_opposite` have
no use on the surface and are removed (O17b).

**The world map stays**, as the owner's first question asked: `<` (the quick leave, refused with
enemies about, `quick_leave.rs`) goes to the map at the square under the player; a map step
travels a square; `>` comes down into the walk on the side the player came from
(`reach::arrival`). That is today's travel, not a new shortcut.

**While the player is on the map**, `world:0` has no focus: every loaded chunk freezes (its
`frozen_at` stamped) and goes to the cache and then its record, as a depth left by a stair
does. Map steps pass the run's clock only. **`>` is an arrival** (§8.3): its focus is made or
thawed at once (the `arrive` row), never an anchor move. One PR (O17a) makes the two
transitions.

### 9.2 Squares with no local area today

- **Mountains are underground at surface level** (the owner: "mountain is diggable sure. that
  means z=0 mountain tiles are just surface level underground chunks dwarf fortress style i
  guess"). A mountain or volcano square is a **rock chunk** (§10.1) at z = 0, the same kind as
  one in the depths, made by the same rock generator from `"rock:x,y,0"`:
  - its terrain is `void` and veins (`mapgen/vein.rs`), showing `wall` when opened, dug as the
    underground is, ore unlimited, at the danger of its square;
  - its **chunk record says underground**: the record's level id is `rock`, its kind and ambient
    those of a rock chunk below, not of the surface. A tunnel dug into a mountain is under a
    roof: no sky, no sun or moon light, no weather, the underground's temperature. The cells of
    the land beside it keep the surface's, cell by cell, because the record is read per chunk at
    the cell (§3.2, S3);
  - it is on `world:0` with the land, so focus, sight, noise, and paths cross its border as any
    line (§6); a dug mouth on a mountain's face opens from the field straight into the tunnel,
    with no stair.
  The neighbours already raise their height toward a mountain (`level-generators.md` §7.5), so
  the slope meets the rock's face at the border. 1,474 squares (mountains and the volcano).
- **Lakes and rivers are deep water** (the fill, the simplest generator there is): every cell of
  the square is `water`; its neighbours lay a band along a river or lake side, so the shore
  wanders inside the neighbour and meets the water at the border. 687 squares. The fill and the
  rock chunk at z = 0 are one PR (O14).
- **Swimming them is allowed and is probably death** (the owner: "sure, but trying to do that is
  probably death."). No new rule: today's swimming (`world/levels/swim.rs`) applies unchanged:
  the dive asked first, the Strained refused, a swim check every turn in the water against
  Toughness and Swim, raised by burden and gear, each failure `Harm::Drowning` by how far it
  missed, paper soaked. A lake or river square is 120 cells of deep water across, so a crossing
  is up to 120 checks in a row with nowhere to rest: that, not a rule of its own, is what makes
  it deadly for nearly anyone. Water walking crosses as it does any water. The wiki's swimming
  page says so plainly.
- **What changes on the map's barriers**: mountains become diggable (120 cells at about 6
  minutes each: about 12 hours a square with a pick-axe), so the western rim and the volcano can
  be reached by tunnel; lakes and rivers can be swum by the reckless. The world's outer edge
  stays unbreakable.
- **Crossings**: a bridge square is the river with the road on a bridge; a ford, shallow water;
  the road's ports come from O2's router.
- **The pass, Beorggeat** (12, 28): a cut through rock from the western rim to the road's port on
  the east; its west end is the place `Beorggeat` (§9.6).

### 9.3 Location squares

A mouth, barrow, mine, or entrance square is the land of its landscape (the hidden ones carry
one, `"3" = { terrain = "hills", hidden = ... }`; the others take their neighbours', as a road
square does, `lands.toml`) with the entrance stamped in the middle as a `Fixed` claim. A hidden
one is plain ground until revealed, the `hidden` mechanism of today. All twenty in one PR.

### 9.4 Hand-made outdoor levels

Stamped centred in their chunk; the land generator makes the rest. Cēaptūn (90 × 32) leaves 15
columns and 44 rows on each side, so the town lies inside the rim and **the rim rule holds as
merged** (the last draft's 5-column overhang is gone). A town's map that has wall or void at an
edge (made to be walked off) is redrawn to open ground there.

### 9.5 The map and the walk together

The map's marker is the square under the player, each square they set foot in is marked seen,
and regions, places, and reveals are by square as on the map. Under the ground the map shows the
square above.

### 9.6 The ending at Beorggeat

Today `depart` on the map's `P` cell offers Beorggeat's endings with their `ask`; nothing fires
on arrival. On the walk, `at = "Beorggeat"` resolves to the place cells at the pass's west end,
and `depart` there asks the same question. `depart` on `P` on the map stays.

**Where the run starts is the scenario's choice** (the owner: "scenario decides. it can be
identical to what it is now, it can start on the map."). A scenario names its start as today
(`start_level`, `assets/campaigns/ascmearc/scenarios/*.toml`), and the world adds one more
choice:

- **On the map**, as today: `start_level = "ascmearc"`, the legend's `spawn = "player"` on `P`.
  The campaign's `ascmearc` scenario may stay exactly as it is; its first `>` is an arrival on
  the walk (§9.1).
- **On the walk**: `start_level = "world:0"` with a `start_place` (a place on the walk, such as one
  at the pass's east end); the start is an arrival (§8.3).
- **On a level**, as the dungeon scenarios do today (`start_level = "cealdhlaw:1"`); a floor in
  the world starts at its chunk.

Which one the campaign uses is a content choice in its scenario file, not a rule of this design.

### 9.7 The clock

A square is 120 steps of 6 s: **12 minutes on foot** either way. The owner's rule: about the
same on the map, a little slower.

    map step = 120 × 6 s × walk_percent / 100 × map_percent / 100

- `walk_percent` per landscape replaces `travel_minutes` (100 for road and open land, more where
  trees and bog slow a crossing): a land's usual square, not its worst. A test generates every
  square of every land on the map and checks that the map is never quicker than walking: each
  square's cheapest crossing takes no longer than its map step, `walk_percent` × `map_percent`
  (the map's percent is the margin for a land's hardest squares).
- `map_percent = 125` (`data/world.toml`, new): plains 15 minutes on the map (45 today); the pass
  to Cēaptūn, six squares by road, 72 minutes on foot and 90 on the map (two hours today).
- Hunger burns by time, as now; rations, prices, and journeys are checked against the shorter
  trips; the wiki's travel tables are regenerated.

### 9.8 Encounters on the walk

**The travel roll is per square; the watch roll stays per hour.** Today both read `[rate]` per
hour; multiplying it to keep travel encounters when steps shrink would multiply every rest,
forage, pipe, and work roll (`watch_roll`). So:

- **`[per_square]`** (new, `assets/data/encounters.toml`): the chance per square entered, in
  basis points, set to today's rate × today's minutes: road 33, plains 225, grassland 250, forest
  750, hills 1,000, dense forest and swamp 2,000; the phase's and the table's percents as today.
  `encounter_roll` reads it once on a map step, and on the walk **once per step, at
  `per_square / 120`** (the chance in parts per 1,200,000): a square is 120 steps either way,
  so the chance per square crossed is the same on the map and on foot, whatever the clock does.
  It rolls per distance walked, never per chunk line, so stepping back and forth over a line
  gives the same chance as walking on, and nothing is gained by it.
- **`[rate]` per hour is untouched** and drives `watch_roll`, which now also rolls on `world:0`.

The lookouts, `refuse_pending`, the dialog with no cancel, and the known party are unchanged:

| Outcome | On the map (today, kept) | On the walk |
|---|---|---|
| Pass by | nothing | nothing |
| Drop, met | pending: the choices | pending: the same |
| Ambushed | the area opens; player in the middle, party around | the party is placed around the player at `ambushed` cells; the owed turns as today |
| Fight, lie in wait | player `player.fight` / `player.ambush` percent in from the edge; party `fight` / `ambush` cells further in | the party is placed `fight` / `ambush` cells ahead along the player's last step; lying in wait, `wait_seconds` pass first |
| Evade made | the detour's time; the party stays in the area | the detour's time; the party is placed **out of the player's sight** in the chunk, so it persists as a known party |
| Evade failed | party `close` cells toward the edge | party `close` cells off, behind the player |

Placement keeps `encounter_area.rs`'s rule (the free cell nearest the mark, reached on foot,
never across water), within focus. The player is never moved (§5.2's margin is untouched). A map step's encounter enters the
walk at the square as `>` does and places as today.

## 10. The underground and the storeys above

### 10.1 Depths, heights, and rock

- **Floors lie at even z**: 0 the surface, 2, 4, ... down, −2, −4, ... up. An odd z is the rock (or
  the ceiling) between two floors: nothing is made or saved there, and a load check refuses it.
- Each even z is one chunked level, `world:z`, the surface's size, made when first visited.
- **One lookup from a place's id to its level and top-left cell**: `surface::level_at`, used
  wherever a place's id is looked up in `state.levels` today (#3571).
- A chunk that no place owns is **rock** below the ground: `void` and veins from `"rock:x,y,z"`,
  at the danger of the square above, the chunk of §9.2. Above the ground it is **open air**, a
  fill as a lake's is.

### 10.2 The plan

The plan answers two questions for any (chunk, z): what is there, and where its stairs and passages
lie. It is worked out from the content and the seed as the run starts and never saved, like the
run's drainage (`Fall`). Every chunk is made from it alone, in any order.

- **A region is a branch, or a chain of hand-made levels**, in the column of chunks at its
  location's square: floor *n* at z = 2*n* (a tower's or castle's storeys at −2, −4, ...).
- **A branch's own definition says where a floor lies otherwise**, in its `[dungeon.level]` and
  `[[dungeon.levels]]` rows, up as well as down. Its `size` gives how many chunks it covers. Two new
  fields give the rest: `chunk`, its top-left chunk counted from the entrance's (default `[0, 0]`),
  and `z` (default 2*n*). A branch with no entrance on the map counts from its `bottom`'s chunk.

  ```toml
  [[dungeon.levels]]     # a great hall, over the entrance's chunk and three neighbours
  from = 4
  to = 4
  size = [240, 240]

  [[dungeon.levels]]     # and on down from its south-east corner
  from = 5
  chunk = [1, 1]
  ```

  Ūtgang's floors say `z` = 8, 16, and 24, and the Skeul Hir `chunk = [0, -1]` and `z = 24`; no
  other shipped floor says either. A campaign with no `data/world.toml` (the test world) keeps its
  floors as dense levels, where neither field moves anything.
- **Each floor is centred in the chunks it covers.** Two floors of different sizes meet in the cells
  they share on the world's grid, and the stair between them is drawn from those
  (`mapgen/stairs.rs`, which lines them up by their top-left corners now).
- **Load checks**: every chunk a floor covers is on the map, owned by nothing else, and not in
  Grundlēas's column (§10.7); two floors joined by a stair share a chunk and have a cell for the
  stair in it (`stairs::check`), the entrance's square and the first floor too, so every floor is
  reached. A floor is a rectangle, so it is always
  in one piece.
- **Nothing is drawn about who owns what**, which is why these can be load checks. The seed draws
  only cells: stairs, and where passages cross. A later region laid by the seed (caves in open rock)
  takes chunks the plan shows as free.

### 10.3 Stairs

A stair belongs to the boundary between two floors and stands on the same cell (X, Y) of both.
`mapgen/stairs.rs` is that function already; it becomes the one answer for every kind of floor. Two
floors are joined by one staircase, as today, however large they are.

- **Castles and towers** answer from their site through the same function. **Mines and the minster
  take given stairs**: a mine's station is laid round the `<` it is given; the minster puts a room
  on each.
- **The entrance on the surface is the first boundary**: it stands over the first floor's `<`,
  wherever in its square that is (at least `MARGIN` from the edge), no longer in the middle.
- **Hand-made levels pin their stairs.** A generated floor above one takes its cell: Gimmwīc lies
  centred, and Dēopgang 11's `>` stands over its `<`. Between two hand-made levels the lower one is
  laid with its `<` under the stair above, turned one of the eight ways (`content/vault_turn.rs`)
  where it would leave the chunk as drawn. Both chains fit this way (worked out from their maps),
  and a load check keeps it so.
- **A long stair** joins two floors with others' depths between them, on the same cell. Each depth
  it passes keeps that cell as a shaft of masonry nothing breaks, so no tunnel cuts it.
- `<` and `>` work as today and arrive on the stair's own cell. A stairwell walked cell by cell
  (#3579) can later be cut at that same cell.

### 10.4 Passages and portals

**A passage joins two regions side by side at one depth**: an open tunnel, walked like any other,
across the line between their chunks. The plan draws from the seed where it crosses; each floor
carves its own half from there (`cheapest_path`), so neither needs the other made. In a one-way
floor it ends on the cell a stair would have been given.

- **Ūtgang** stands in the chunk east of Fyrdelf, (98, 21), its floors at z = 24, 16, and 8. Its
  lowest is beside Fyrdelf 12: a gap in the east of the drake's floor leads into it, instead of the
  stair by the hoard (`mapgen/way_up.rs`). Three long stairs, four depths each, climb from floor to
  floor and out. Its hidden mouth moves on the map from (103, 17) to (98, 21), right above.
- **The Skeul Hir** lies at (18, 56, 24), north of Gimmwīc at the same depth. When Peran gives the
  moot's answer, a slab in the wall of the arrival cave swings open on a tunnel, a little over 100
  cells long, that leads to it. The slab is a hidden location that opens as a doorway and leads to
  no other level. Whoever digs there first gets in early, as decided for hidden places.

Creatures that hunt the player follow through a passage, the slab, and Heretogaburg's gate.

**A portal is the only way that ignores distance:**

| Portal | Leads |
|---|---|
| The Skeul Hir's far end | to Lytelscræf 2, on the cell where the hidden stair is today, shown as `crystal_portal`; hidden until the same answer. Peran's words and the arrival lines are reworded in English and Finnish |
| Ysella's portal | to Meyn Bew, as today |
| A miscast's | to the Pits, as today |
| Grundlēas's stairs | to a floor that has never been, as today |

### 10.5 Above the ground

- **Towers.** The clearing's tower is the ground floor at z = 0, and each storey lies above it on
  the same cells, as `content/tower.rs` lays them today. Outside the walls is open air. The
  floors stop being levels of their own.
- **The view from a tower's top** needs no new sight: `perception/below.rs` reads `world:0` at the
  same cell. The surface left by a stair is held loaded and frozen, as it is when the player goes up
  to the map (`walk_left`). So the view reaches past the clearing to the land round it. Its write
  of the land's memory stays until #3578 replaces the whole view.
- **Heretogaburg.** Its gate floor is stamped on the island's square (113, 56, 0) as a hand-made
  level is, its floor a roofed terrain, as a house's in a town. The gatehouse's stair out becomes a
  gate in the wall, and the causeway's road is laid to it. The seven storeys above are at z = −2 to
  −14, the last the roof. Its floors shrink from 120 to 104 columns, because a level on the surface
  keeps `MARGIN` of land on each side; the generator makes them at that size (tried: floors 1, 2,
  4, 7, and 8, 15 seeds each). z = 2 and down under it is kept for its cellars, an
  issue of their own.

### 10.6 Digging and arriving

- **Digging goes sideways only**, across chunks. A floor's edge breaks like any wall; the world's
  outer edge does not.
- **Walking or digging into a place's chunk from another place is arriving there**:
  `World::cross_place` says its line today, and also counts the branch as entered and reveals a
  hidden one on the map.

### 10.7 What stays outside the world

Meyn Bew, the Pits, and Grundlēas stay dense levels with unbreakable edges, and what fell due while
the player was away still happens on return there. The chunks under Grundlēas's entrance,
(52, 52, z) for every z ≥ 2, are rock with no `hardness`: no pick or blast breaks it, and it has no
veins. A load check refuses a region there.

### 10.8 What the player meets differently

- Taking a stair keeps their place: they come out right under or over where they stood.
- In Fyrdelf the way up is no longer in the same shaft on every floor. A dungeon's entrance stands
  anywhere in its square, not always in the middle.
- They can dig out of any floor, and from one dungeon to another at the same depth.
- Ūtgang is walked into from the drake's floor and comes out a square from Fyrdelf's mouth. The
  Skeul Hir is walked into from Gimmwīc.
- What hunts or hears them follows through a passage or a gate, not only when beside them on a stair.
- They walk in through Heretogaburg's gate, and see the real land from a tower's top.
- Time stops on a floor left behind, as in the rest of the world: no corpse there rots or rises.

The win stays reachable: every floor's stairs are joined by its generator's own checks, no stair can
be dug away, and no way to the ducal ring uses a passage or a portal.

## 11. Risks and the lasting cost

1. **Every later rule that loops over a level must be bounded**: the chunked fixture's tests fail
   on a whole-level loop or allocation.
2. **Every later timed field must shift on thaw** (§5.3); the exhaustive destructure makes a
   missed one fail to compile.
3. **Every later reader of the actor map** must go through the index (§6.1); `walk-long` shows a
   missed one as a turn that grows with the run.
4. **A generator change** changes the base that stored chunks are differences from: the golden
   chunk hashes fail until `MAPGEN_VERSION` is bumped, and saves of the old one are refused, not
   corrupted (§3.3).
5. **Contents drawn outside commit**: a later generator feature that reads the run must be on the
   contents side (§3.2); the worker test (O10c) catches one on the terrain side.
6. **Every place id must go through one lookup** (§10.1): a direct `state.levels[id]` finds nothing
   once that place is in the world.
7. The web: one thread and small storage; each floor visited adds up to 25 chunks to the save,
   nearly all rock, which stores next to nothing; V6 measures it.

## 12. Not in this design

| Cut | Why |
|---|---|
| A "walk on" action, travel shortcuts, new auto-walk | the owner |
| Catch-up of any kind | the owner: freeze |
| Simulating joined floors, sight between floors, walked stairs, falling, creatures' paths between floors, generators of several z | deferred (#3577 to #3582); shared stair cells and even z leave room for them |
| The summary of which sides of a chunk are open (#3575) | nothing reads it before #3577, so it is built there. It is worked out from the terrain, so adding it later moves no address |
| A generator that lays a path through chunks nobody owns (#3574) | every passage joins two neighbours |
| A floor larger than four chunks, or not a rectangle | the time to make one (§3.4); no generator makes another shape |
| Digging down and up | sideways digging already makes each depth one place |
| Caves and creatures in open rock | not needed to be seamless |

## 13. Build slices

One PR each, with its red test written first and the performance gate passed (§8.6).

**Built**, by the names the code's comments use: O8 to O18 (the square generator, focus, eviction,
the worker, freezing, saves, water and rock squares, crossings, placed levels, the map and the walk,
the clock), S1a to S6b (chunked grids, records, and bounded readers), G1 and G2 (terrain apart from
contents, the generator's version). Encounters on the walk (§9.8) are #3932's.

The surface stays live throughout. V5a to V5c are built in tests only; **V6 puts the
underground in the world**, and in the same PR its floors stop being levels of their own. No shipped
dungeon has a floor over several chunks yet, so V5d's is a new one of the test world's.

| | PR | Issue | After | Red test |
|---|---|---|---|---|
| V1 | `world:z` for even z, and one lookup from a place's id to its level and cell | #3571 | — | a chunk at z = −2, 0, and 2 comes back the same from a save; a burial ground stamped before the graveyard is given is filled |
| V2 | Mines take given stairs | #3572 | — | over many seeds, Fyrdelf's floors made in either order have each stair on one cell |
| V3 | The minster takes given stairs; castles and towers answer through the same function | #3572 | — | the same for Fennmynster, its stairs joined without a swim |
| V4 | The plan: regions, a floor's `chunk` and `z`, floors centred in their chunks, the entrance over the first `<`, pinned and turned hand-made levels, long stairs, where passages cross; its load checks | #3573 | V1, V2, V3 | the shipped world loads with no (chunk, z) owned twice, and every crypt's `<` lies under the stair above it; two regions on one chunk are refused, and so is a floor that shares no chunk with the one above it |
| V5a | Rock chunks at every depth, shafts, Grundlēas's column | #3573 | V4 | a cell at (52, 52, 4) breaks to no pick or blast; one under an empty square mines at that square's danger |
| V5b | Passages: each floor carves its half | #3574 | V4 | Fyrdelf 12 and Ūtgang 3, made in either order, meet at the line with no gap |
| V5c | Floors stamped in their chunks, their edges breakable; arrival by any way | #3573 | V5a | digging into Fyrdelf 1 from the rock marks it on the map |
| V5d | Floors over several chunks: made whole, stamped in each; the generators' limits; the floors below made ahead | #3574 | V5c | a test-world dungeon, given a world by the test: one chunk, then three in a row, then on down from the last; and one of 2 × 2. The large floor is the same whichever of its chunks is asked for first, has no seam, and is walked across with one arrival; each stair is one cell of both floors |
| V6 | **The underground goes live**: stairs between depths, the entrances' places, Ūtgang's mouth, Gimmwīc's slab, the `delve` row | #3572 | V5b, V5c | a walk down Lytelscræf and back keeps (X, Y) at each stair |
| V7 | The Skeul Hir's portal and its words, in both languages | new | V6 | after Peran's answer, the portal in Lytelscræf 2 leads to the Skeul Hir and back |
| V8 | Towers: storeys and open air above the clearing, the view over the held surface | #3576 | V6 | from Wedertorr's top the air shows the cell of `world:0` below it, and the land does not tick |
| V9a | Heretogaburg's gate floor on its square, 104 columns wide | #3924 | V6 | the road joins the gate, and a step through it is a step |
| V9b | Its storeys above, the roof last; its dense path deleted | #3924 | V8, V9a | from the land to the duke's roof and back without leaving the world |

Thirteen PRs. **At the same time**: V1, V2, and V3; then V5a and V5b; then V5d and V6; then V7, V8,
and V9a.

Each PR updates the wiki and `docs/dev/` for what it changes; the last one deletes this document.
