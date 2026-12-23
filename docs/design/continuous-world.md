# Ascmearc — A seamless world in chunks: the overworld and the underground

**Approved by the owner, 2026-12-05** ("approve with these and start cracking"), with the six
answers of "The owner's decisions" below written in. Written against `origin/main` at
3ce4b3787; timings measured on Linux at cb0e90b69.
The surface is built, the underground is not (#3025); §13 cuts it into PRs. Every statement about
the game as it was then names the file it was read from.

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

The owner's earlier answers (2026-12-03) stand: walking and map travel take roughly the same
time, the map a little slower; passages are spatial, and a staircase may span several depths;
tunnelling into a hidden dungeon marks it on the map; ore in open rock is unlimited.

**The owner's decisions (2026-12-05), approving this design**, each written into the section it
touches:

| # | Question | The owner | Decided | Where |
|---|---|---|---|---|
| 1 | Grundlēas | "Grundleas is outside the world. make that entire z-slice surrounded by undiggable rock" | outside the world; the column of chunks under its entrance is undiggable rock at every depth | §10.4, §10.7 |
| 2 | Towers and Heretogaburg | "towers: sure, door" | outside the world, entered by the door or gate | §10.5 |
| 3 | The map's pace | "map travel: ok not important" | 125 % of the walk | §9.7 |
| 4 | Where the run starts | "scenario decides. it can be identical to what it is now, it can start on the map." | the scenario's choice: on the map as today, or on the walk | §9.6 |
| 5 | Mountains | "mountain is diggable sure. that means z=0 mountain tiles are just surface level underground chunks dwarf fortress style i guess" | a mountain or volcano square is a rock chunk at z = 0: underground at surface level | §4, §9.2 |
| 6 | Lakes and rivers | "sure, but trying to do that is probably death." | deep water, swimmable under today's swim rules, deadly in practice | §9.2 |

## Contents

1. Summary
2. What exists today
3. The world in chunks
4. Every level in its chunk
5. Focus: what simulates, what is frozen
6. One world space: queries across chunk lines
7. Creatures moving between chunks
8. Performance
9. The overworld
10. The underground
11. Risks and the lasting cost
12. Not in this design
13. Build slices

Appendix: the two reviews' findings and where each is answered.

## 1. Summary

- **The world is a grid of square chunks of 120 × 120 cells, addressed (x, y, z).** (x, y) is
  the overworld square above (120 × 60 of them: 14,400 × 7,200 cells a depth); z is depth: 0 the
  surface (`world:0`), 1 and down the underground. Nothing is above the ground: towers and
  Heretogaburg stay outside the world (§10.5). A mountain square is a rock chunk at z = 0,
  underground at surface level (§9.2). 120 is the widest level the Ascmearc has (Fyrdelf's and Dēopgang's deep floors,
  Heretogaburg, the Skeul Hir), so **no level shrinks** and 120 × 120 is the largest any
  generator is asked for in a world.
- **Each depth is one level in world coordinates**, stored per chunk. Sight, light, noise,
  paths, areas, and fire work on world cells, so a chunk line is not a line to any rule: it is
  only where storage is cut. That is the whole trick, and it is why the refactor is mostly
  bounding a few whole-level loops (§6), not teaching every rule about neighbours.
- **Focus**: the 3 × 3 chunks around an anchor simulate; the ring of 16 around them is loaded
  and **frozen**; everything else is stored. The anchor moves only when the player is more than
  20 cells outside it, so stepping back and forth over a line, or circling a corner, changes
  nothing (§5.2).
- **Frozen means time stops there** (the owner): nothing acts, nothing burns or rots, no clock
  runs; it resumes exactly as it was. No catch-up.
- **A turn's cost follows focus only once every whole-map loop is bounded**: today about 120
  places read the actor map whole (33 `on_level` callers, 88 scans of every actor) and light
  gathers every source of the level. Two slices sweep them to focus (§6.1, §13), and a bench row
  after 2,000 squares walked proves it (§8.6).
- **A chunk is made in two parts**: terrain, a pure function of the seed and the place, which a
  worker may make ahead and a store may regenerate; and contents (loot, population, lairs,
  uniques), drawn once, in turn, from the run's state, and never regenerated (§3.2).
- **Stairs join (x, y, z) to (x, y, z ± 1)**, with one allowance for Ūtgang (§10.3); a fall goes
  where the way down leads (§10.4).
  **Portals are the one exception to distance**: the gnomes' shortcut becomes a short tunnel
  ending in a portal to the starter cave (the owner); Meyn Bew and the Pits are other planes.
- **Performance is gated**: today's baseline is measured (§8.1); every slice runs a fixed
  benchmark set and may not move it more than 5 %.
- **Size: 36 to 40 PRs**, 30 to 33 for the shared core and the overworld, and 6 to 7 for the
  underground (§13). The first is O8, the 120 × 120 square generator that cannot fail; the
  campaign switches to the walk at O17b and to the underground at U3, and until then the world
  exists only in tests and a dev scenario (§13 "Going live").

## 2. What exists today

| Fact | Where |
|---|---|
| The overworld is one hand-made level of 120 × 60 squares; a step costs the terrain's `travel_minutes` (road 20, plains 45, grassland 50, forest 90, hills 120, swamp and dense forest 150, ford, pass, and locations 30) | `assets/campaigns/ascmearc/levels/ascmearc.toml`, `assets/data/terrain/*.toml` |
| Of its 7,200 squares, 2,161 are not walkable on the map (mountains 1,470, lake 473, river 214, volcano 4), and 25 more are walkable with no local area (2 bridges, 2 fords, the pass, 20 locations): 30 % of the map | counted from the map; `local` in `assets/data/terrain/` |
| A local area is 80 × 40 (`SIZE`), made on the first `>` | `crates/ascmearc-simulation/src/mapgen/local/mod.rs:70` |
| **Merged (#2640, O1–O4)**: world fields sampled at world coordinates, the rim rule (`Rim` above `Fixed`), ports after bands, streams from the fall, which sides keep a way out; `level-generators.md` §7.1 already treats the world as one continuous map cut into squares | `mapgen/local/noise.rs`, `fields.rs`, `land.rs`, `ports.rs`, `fall.rs`, `reach.rs`; `docs/design/level-generators.md` §7 |
| **Merged (O2)**: arriving opposite where you left | `mapgen/local/reach.rs:238`, `world/levels/edge_exit.rs` |
| **Merged (D5)**: the per-branch site | `mapgen/site.rs` |
| Hand-made outdoor levels: Cēaptūn 90 × 32, Holtwīc 72 × 26, Līctūn 52 × 27, the clearings of Drȳtorr 80 × 32, Wedertorr and Steorratorr 72 × 30 | `assets/campaigns/ascmearc/levels/*.toml` |
| Dungeon branches: `assets/campaigns/ascmearc/data/dungeons/` (field reference `assets/data/dungeons.toml`), floors 60 × 30 to 120 × 60 | those files |
| Stairs are links between level ids (`StairsLink`) | `world/turn/level.rs` |
| Only the current level runs (`on_level(current)` in the schedule); "levels the player is not on stay frozen, so what was due while they were away rises on their first turn back" | `world/turn/schedule.rs:404-417`, `world/fixtures/curse.rs` docs, `docs/dev/time.md` |
| One actor map by id, indexed by level; ids from `next_actor_id` | `world/turn/actors.rs:19`, `world/mod.rs:320` |
| `LevelState`: dense terrain and memory grids, 35 position-keyed layers, area `Vec`s, per-level fields (id, name, ambient, kind, floor, stairs, start, exit, seals, no_teleport, pervading, temperature, `ice_until`, spawner) | `world/turn/level.rs:30-240` |
| Sight `VIEW_RADIUS` 40; the largest light 20; noise at most 30 | `perception/mod.rs`, `assets/data/lights.toml`, `noise.rs` |
| A bonded beast's view widens how far light is found: `apart + bond.los.radius()` | `perception/seeing.rs:97-102` (`light_reach`) |
| **The actor map is read whole in about 120 places**: 33 callers of `actors.on_level(level)` outside `actors.rs` (`light/cache.rs:291`, `turn/hearing.rs`, `combat/notice.rs`, `creatures/spawn.rs` `hostiles_here`, ...) and 88 scans of `state.actors.values()`, `values_mut()`, or `iter()` (`perception/seeing.rs:385`, `perception/seen.rs:106`, `allies/ally.rs:597`, `combat/tally.rs:228`, ...) | counted with `grep` on 3ce4b3787, tests left out |
| **Light gathers the whole level**: `LevelLights::new` collects statics from every cell, `sources()` walks every static, fire, zone, and actor of the level each turn before `near` filters, and masks are kept per level for good | `light/cache.rs:136-300` |
| Memory is the terrain *as remembered*, not a seen bit: a cell changed out of sight is remembered as it was | `world/turn/level.rs:63,66,86` (`memory`, `ground_memory`) |
| Generation reads the run: a `Visit` (the finder, `player_level`, the uniques met, the slain, the uniques dropped) decides the loot, the initial population, and a layer boss's lair; only the terrain is the same for anyone | `mapgen/mod.rs:519-536` |
| A local area that fails 16 attempts is `GenError::Exhausted`; the local area's target is 10 ms at 80 × 40, a dungeon floor's 30 ms | `mapgen/local/mod.rs:315`; `docs/dev/mapgen.md` "Generation time" |
| The below view: from a tower's top, open air shows the level below (`below = "drytorr"`, ...) at the same coordinates, and writes its memory, "the one cross-level write" | `perception/below.rs`; `drytorr_top.toml`, `wedertorr_top.toml`, `steorratorr_top.toml` |
| Saves are pinned to the game version and the content fingerprint; nothing pins generator code, and development builds share one version | `save.rs`; `docs/dev/saves.md` |
| **Per-turn perception is already bounded** (only the box in view is stored; width and height only clip) | `perception/seeing.rs:132,213`, `lighting.rs:99`, `grid.rs:165`, `light/bounce.rs:38` |
| **Noise and paths are already bounded** (a square of `loudness / STEP_LOSS`; A* within `bound`, at most `SEARCH_LIMIT` 64) | `noise.rs` docs; `world/creatures/path.rs`, `ai.rs:77-79,602` |
| **Fire is an event queue**, `burn_due` ordered by (time, cell); a turn costs only the events due | `world/levels/fire.rs` docs |
| Encounters: `encounter_roll` after a map step, `watch_roll` per turn of a rest, forage, pipe, or work, both from `[rate]` per hour; lookouts, four outcomes, the pending choice, evading; `encounter_area.rs` places a fight | `world/levels/encounter.rs:7-27,358,380,902,1003`; `assets/data/encounters.toml` |
| Endings: `depart` on an ending's place; Beorggeat's rows are at place `Beorggeat` on level `ascmearc` | `assets/data/endings.toml`, `assets/campaigns/ascmearc/data/endings/beorggeat.toml` |
| Links that are not stairs: collapsed floors, the teleport trap, blink, Meyn Bew's portal (`gimmwic.toml:106`), the Skeul Hir's hidden stairs at both ends (`gimmwic.toml:112`, `lytelscraef.toml:45`), the Pits | `world/fixtures/collapse.rs`, `trap.rs:495-530`, `magic/spell_rule.rs:253`; `assets/data/dungeons/hellegeat.toml` |
| No quest has a time limit; nothing regrows (a forage spot can be tried again at once) | no `GameTime` in quest code; `world/skills/forage.rs` docs |
| Generator kinds allow up to 400 × 300; the showcase's `vast` (420 × 300) is a benchmark scenario | `content/generator.rs:57-63` |
| `data/world.toml` does not exist; this design proposes it | — |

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

- A cell is (X, Y, z), X = 120·x + i, Y = 120·y + j; `Pos` stays `i32 × i32`; z picks the level
  `world:z`.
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

### 3.4 A future extension: generators over several chunks

Not designed, not sliced, not ruled out: several chunk records may name one level id;
addressing, focus, storage, and saves are per chunk whatever fills it. Only the load check "a
level fits one chunk" would change.

## 4. Every level in its chunk

| Level | Size | Chunk | Notes |
|---|---|---|---|
| An outdoor square (plains, grassland, road, forest, dense forest, hills, swamp) | 80 × 40 → 120 × 120 | (x, y, 0) | §3.1 |
| Mountains, volcano | none | (x, y, 0) | **a rock chunk at surface level** (§9.2), as in the underground (§10.1) |
| Lake, river | none | (x, y, 0) | the fill: deep water (§9.2) |
| Bridge, ford, the pass | none | (x, y, 0) | §9.2 |
| A location's square (cave mouth, barrow, mine, entrance; hidden ones too) | none | (x, y, 0) | land with the entrance in it (§9.3) |
| Cēaptūn, Holtwīc, Līctūn, three tower clearings | 90 × 32 at most | their square, z = 0 | stamped, the rest land (§9.4) |
| A branch's floor n | 60 × 30 to 120 × 60 | (entrance x, y, n) | straight under the entrance |
| Līctūn's twenty crypts, a chain | 70 × 29 at most | (19, 32, 1..20) | under the churchyard |
| The reeve's five cellars, a chain | 52 × 26 at most | (18, 28, 1..5) | under the town (`docs/design/winners-statues.md` §4) |
| Gimmwīc, Dēopgang's bottom | 72 × 26 | (18, 57, 12) | |
| Ūtgang's three floors | 80 × 21 | (103, 18, 3), (101, 19, 6), (99, 20, 9) | data overrides (§10.3) |
| The Skeul Hir | 120 × 30 | (18, 56, 11) | beside Dēopgang 11; its top a portal (§10.4) |
| Tower floors; Heretogaburg's eight | clearing size; 120 × 48 | **outside the world**, entered by the door | §10.5 |
| Meyn Bew, Hellegeat's Pits, Grundlēas | — | **outside the world** | dense levels as today (§10.4); under Grundlēas's entrance, (52, 52, z ≥ 1) is undiggable rock (§10.7) |
| Dev and scenario levels (`drakes_lair`, the showcase's arenas, `vast`) | up to 420 × 300 | outside the world | the 400 × 300 kind limits stay for them |

**Load checks**: every world level fits its chunk; one level per chunk; every stair within reach
(§10.3).

## 5. Focus: what simulates, what is frozen

### 5.1 Three sets

| Set | Which chunks | In the state? | Each turn |
|---|---|---|---|
| **Focus** | the anchor and its 8 neighbours at the player's z (360 × 360 cells) | the anchor is saved and hashed | actors act, fires and timers run, spawners tick |
| **Frozen ring** | the 16 around the focus at the same z (5 × 5 in all) | yes: a function of the anchor | nothing; read by queries (§6.2) |
| **Stored** | every other made chunk, every other depth | its compact record | nothing |

Other depths are never in focus: a stair or a fall moves the anchor to the new depth (§7.4).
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
  fall, a portal, `>` from the map) re-anchors, and an arrival makes its focus at once (§8.3).
- **The z rule**: focus is only ever at the player's z. Stairs, a fall, and a portal re-anchor at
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
| **Every other reader of the actor map** (33 `on_level` callers, 88 whole-map scans; §2) | every actor of the level, or of the run | **whole map** | **bounded** by an index query, each with its rule (S4b, S4c): `in_focus` for what acts or notices (hearing skips frozen listeners, §5.4; notice, struck, spread, stride, rest's "enemies about"); `loaded` for what is seen or lights (perception, light, unseen); **per chunk** for counts (`hostiles_here` and the spawner's cap: each chunk counts its own, or nine focus chunks would share one cap); the whole map only where an id lookup or the player's own retinue needs it, said in a comment |
| Scheduling (`world/turn/schedule.rs:411`) | `actors.on_level(current)` | the whole level acts | actors whose chunk is in focus, player first then ascending id |
| Spawning (`world/creatures/spawn.rs:85`, `:226`) | counts walkable cells of the level; draws a cell over `0..w × 0..h` | whole level | the count kept on the chunk record; the cell drawn in the chunk |
| Teleport trap (`world/fixtures/trap.rs:510-516`) | `foot_reach` flood, then every cell of the level | whole-level flood and scan | flood from the victim, within the anchor's square widened by H (§5.2) |
| Landings, blink, nearest free cell (`fixtures/landing.rs:42,68`, `collapse.rs:102`, `magic/spell_rule.rs:261`, `levels/travel.rs:582`) | flood from the level's way in | whole-level flood | flood from the cell, bounded by the reach and by the anchor's square widened by H |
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
| The below view (`perception/below.rs`) | the `below` level at the same coordinates | another level | tower tops stay outside the world; the surface chunk below is loaded frozen and read-only (§10.5) |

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
anchor widened by H. **This is not yet true of the code**: the actor map's readers and light's
sources walk the whole level or the whole run (§2). Once S1c and S4b–S4c bound them, a turn's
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
| Stairs | the player, and followers within reach (`levels/stair_followers.rs`) | as today; the anchor moves to the destination's chunk; the depth left is stored |
| A collapsed floor | the player only ("creatures never fall", `collapse.rs`) | lands where the way down leads, as today (§10.4); the anchor moves there |
| A portal (the Skeul Hir's top, Meyn Bew) | the player and followers, as the stairs | as today |
| Flying or climbing | no creature changes depth on its own today | nothing to define |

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

### 8.1 Today's baseline (measured)

Linux, release build, the build box, cb0e90b69. **Generation** (`cargo run --release -p
ascmearc-cli -- sweep --time --seeds 3 --areas 300`):

| Level | Median | Worst |
|---|---|---|
| a local area, 80 × 40 | 4.50 ms | 6.88 ms |
| **a local area at 120 × 120** (`SIZE` changed for the probe, not committed) | 12.15 ms | 574.34 ms (16 attempts) |
| rooms 80 × 21 | 2.98 ms | 4.24 ms |
| caves 120 × 60 | 8.35 ms | 14.44 ms |
| mines 120 × 60 | 14.81 ms | 24.39 ms |
| castle 120 × 48 | 7.71 ms | 10.75 ms |
| passage 120 × 30 (the Skeul Hir) | 3.45 ms | 3.55 ms |

The local area at 120 × 120 is today's generator with only `SIZE` changed, and it is **not
usable as it stands**: its validation is tuned for 80 × 40, and at 120 × 120 it takes 4.66
attempts on average and gives up after 16 on 219 of the 900 areas (`GenError::Exhausted`: in a
seamless world, a chunk that cannot exist, mid-walk). The worst time is retries (`sweep --time`
counts every attempt), about 36 ms an attempt in the bad cases. The median, 12.15 ms, is over
the local area's 10 ms target (`docs/dev/mapgen.md`). Everything from O9 on rests on this, so
**O8 comes first** (§13) and its terms are §8.6's.

**Turn time** (`cargo xtask bench-turns`; another build was running on the machine, so these read
high; the baseline is taken again on a quiet machine before S1):

| Row | Average | Worst |
|---|---|---|
| hub | 0.115 ms | 0.212 ms |
| vast | 0.374 ms | 0.562 ms |
| world | 0.078 ms | 0.162 ms |
| forest | 0.267 ms | 2.029 ms |
| delf | 4.865 ms | 10.047 ms |
| d-pet | 6.188 ms | 12.174 ms |
| long | 6.990 ms | 11.791 ms |

A turn's cost follows the actors, not the cells: `vast` (the largest level) is cheaper than
`delf`, whose floor is full of creatures, and `long` (after 39 floors, so the most actors in the
map) is the slowest. That is why the whole-map readers (§6.1) are the risk to the turn: focus
bounds the turn only once they are bounded.

### 8.2 Per-turn cost: each hot path and its bound

| Hot path | Scales with | Bound |
|---|---|---|
| Perception (sight, light, memory) | the view | radius 40 + light 20 + bounce 3 (§6.3) |
| Actors' turns, AI | actors in focus | focus is 9 chunks; outdoor squares hold a few creatures each, a dungeon depth one floor's (the rock around it holds none) |
| Every other actor-map reader | actors in focus or loaded | today the whole map (§2); after S4b–S4c, the index; `walk-long` measures it |
| Light sources | sources in focus and the ring | today the whole level (§2); after S1c, per chunk |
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
- **Arrival** (a stair, a fall, a portal, the start, or `>` from the map onto the walk): the 9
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
  with its turn **and** its dusk-to-dawn rest (the rest's 500 ms budget, `REST_BUDGET_MS`); from
  O10 the new rows `walk` (the full 5 × 5 on the surface: Cēaptūn, the road, forest, at its
  fullest), **`walk-long`** (the same after walking 2,000 squares, so the actor map holds tens of
  thousands; the world's `long`), and `arrive` (`>` from the map onto the walk: 9 squares made);
- `cargo dev-cli sweep --time --seeds 3 --areas 300`.

**No row may get more than 5 % slower than main** (the PR quotes both tables; a run-to-run spread
above 5 % is re-run on a quiet machine, `docs/dev/optimizations.md` "Measurement lessons").

**Budgets**: `walk` and `walk-long` 16 ms a turn, as `vast` (`walk-long` within 10 % of `walk`:
the turn does not grow with actors made); a crossing with no anchor move at the cost of an
ordinary step (within the 5 %); `arrive` 150 ms native.

**O8's terms**, the square generator at 120 × 120, before anything else is built on it:

- **A last attempt that cannot fail**: the last attempt relaxes validation to what a seamless
  world needs (every walkable cell connected, the rim as the world fields say) and always
  passes, so `generate` never returns `Exhausted` for a square of the world.
- **No failure over every square of the map** (every square with a local area × 3 seeds, not
  a sample), and the worst within 2 × the median.
- **The budget, stated honestly**: `docs/dev/mapgen.md`'s local-area row (10 ms at 80 × 40)
  becomes **25 ms at 120 × 120, all attempts included**, amended in O8's PR. Why it changes:
  the square has 4.5 × the cells, and today's rate per cell would allow 45 ms; 25 ms keeps the
  web's one-chunk action near 60 ms and a surface arrival under 150 ms native.
- **The web measured**: O8 times generation in the web build (the factor over native that §8.3
  assumes at 2.5).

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
- **On a level**, as the dungeon scenarios do today (`start_level = "cealdhlaw:1"`); a world
  level's floor starts at its chunk once the underground is live (U3).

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

## 10. The underground

### 10.1 Depths and rock

Depth z ≥ 1 is `world:z`. A chunk with no level in it is **rock**: `void` and veins
(`mapgen/vein.rs`), from `"rock:x,y,z"`, no retries: the same rock chunk as a mountain square
at z = 0 (§9.2), made by O14 and reused here. Its danger is the danger rule of the square
above (danger, not depth). No caves or creatures in open rock (§12).

### 10.2 Floors in their chunks

A floor is generated whole, as today, and stamped into its chunk; the rest is rock. Its edge is
no longer unbreakable (`LevelState::on_edge`, `dig.rs:79`); the world's is. **Reaching a floor by
any way** (stairs, or a tunnel dug into it) calls the same arrival: its arrival line, the branch
counted as entered, a hidden branch revealed and marked on the map (the owner, 2026-12-03). One
direct call when the player steps into a chunk whose record holds another level.

### 10.3 Stairs

A stair joins (x, y, z) to (x, y, z + 1): a branch's next floor is in the chunk below. It
arrives at the floor's `<` wherever the generator put it; stairs are not aligned cell for cell
(the player changes depth only by stairs and falls, so nothing measures it).

One allowance, used twice: **a stair may cross k depths and move up to k chunks sideways** (the
owner allowed stairs spanning depths, 2026-12-03). The depths between are rock.

- **Ūtgang** climbs from Fyrdelf 12 (97, 21, 12) to its mouth (103, 17, 0): floors at z = 9, 6,
  3 in (99, 20), (101, 19), (103, 18); four stairs of three depths, none more than two chunks
  sideways. Data: a `chunk = [x, y, z]` per floor in `utgang.toml`.
- **The Skeul Hir** (18, 56, 11) down to Gimmwīc (18, 57, 12): one depth, one chunk. Its own
  depth holds Dēopgang 11 at (18, 57, 11), the chunk beside it: both are in focus together, with
  about 95 cells of rock between their floors. A player can dig from Dēopgang 11 into the Skeul
  Hir before Peran's reveal. That is allowed (the owner's answer on sequence breaks: tunnelling
  into a hidden place reveals it, §10.2), and stated here so it is not mistaken for a leak.

### 10.4 Links that are not stairs

| Link | Today | In the world |
|---|---|---|
| Collapsed floor (`collapse.rs`) | to "the level the way down leads to", a random landing cell | **where the way down leads, as today**: the floor the stair down reaches (Ūtgang 3's leads to Ūtgang 6 at (101, 19, 6), three depths and a chunk off, not to the rock under it), on the landing cell nearest the corresponding cell (the same offset in the destination's chunk). An arrival (§8.3) |
| Teleport trap (`trap.rs:495-530`) | a cell reached on foot from the level's way in | a cell reached on foot from the victim, within focus |
| Blink (`spell_rule.rs:253`) | within reach, flood from the way in | flood bounded by the reach |
| **The Skeul Hir** | Lytelscræf 2's hidden stairs down → one floor (`passage`, 120 × 30) → Gimmwīc; both ends hidden until Peran's answer | **the owner's portal**: a short tunnel at (18, 56, 11) beside Gimmwīc, its top a portal whose other end appears in Lytelscræf 2 (the starter cave, `lytelscraef.toml`), on the cell where the hidden stair is today (`crystal_portal`, the terrain of Meyn Bew's). Gimmwīc's `H` stays its stairs up; both ends hidden until the same reveal |
| Meyn Bew (`gimmwic.toml:106`) | Ysella's portal to "a pocket of the elemental plane of earth" | unchanged: a portal to another plane; its four floors are outside the world |
| Hellegeat's Pits | opened by a miscast | unchanged, outside the world |
| Grundlēas (52, 52) | every stair makes a new floor | **outside the world**, its z-slice walled in undiggable rock (the owner, §10.7) |

**The portal rule**: a portal is the only link that ignores distance. Each end is a place, in
the world (the Skeul Hir's two ends) or on a level outside it (Meyn Bew, the Pits, Grundlēas).
Nothing else jumps.

What the portal simplifies: no 1,240-cell relay of the Skeul Hir, no route-following `passage`
generator, no population, vaults, and loot per length, no stair of five depths at each end; the
floor's data (`skeul_hir.toml`: 120 × 30, its loot, danger 14) stays. What changes:
`skeul_hir.toml`'s `above` becomes a portal link, Lytelscræf 2's `hidden` terrain becomes
`crystal_portal`, and Peran's reveal ("a slab swings up on a stair") is reworded in English and
Finnish.

### 10.5 Above the ground

Towers' floors and Heretogaburg's eight **stay outside the world**, dense levels entered by the
door or gate, a link as today (the owner: "towers: sure, door"). Nothing exists above the ground
in the world.

**The below view** (`perception/below.rs`): a tower's top shows, through its open air, the level
named by `below` (its clearing) at the same coordinates, and writes that level's memory. In the
world that clearing is stamped centred in its surface chunk (§9.4). So:

- while the player is on a floor with a `below`, the surface chunk holding it is loaded **frozen
  and read-only**, like a ring chunk; its creatures stand as they stood (as today: "other
  levels do not tick");
- coordinates translate by the stamp's offset: a floor cell (i, j) shows the chunk cell at the
  clearing's origin + (i, j). A load check requires the top and its clearing to be the same
  size, so every air cell maps inside that one chunk;
- writing memory there stays the one cross-level write: memory is the player's knowledge, not
  the world's state, so it does not break "nothing writes into a frozen chunk".

It is part of U5.

### 10.6 Digging

Sideways only, across chunks: rock is rock everywhere, so a player can dig from Lytelscræf 3
(14, 27, 3) to under the volcano at depth 3 (100, 15, 3): 86 squares east, 10,320 cells at six
minutes each (hardness 600, Strength 10, a pick-axe), about **43 days**. Mining in open rock uses
today's table at the rock's danger, without limit (the owner). No digging down or up (§12).

### 10.7 Grundlēas's z-slice

The owner: "Grundleas is outside the world. make that entire z-slice surrounded by undiggable
rock". Its floors are remade on every stair, so they cannot be a place in the world; its stairs
are a magic way like a portal (§10.4), and its floors stay dense levels outside the world, their
edges unbreakable as today's are.

In the world, the column of chunks under its entrance, **(52, 52, z) for every z ≥ 1**, is a
rock chunk of **undiggable rock**: a terrain with no `hardness`, which never breaks
(`assets/data/terrain/README.toml` "Breaking walls"), and which no explosion breaks either. A
tunnel from any side meets a wall that does not give, so nobody digs to where Grundlēas would
lie or finds a floor that later changes. Its record names `grundleas` as the level the column
belongs to; the column has no veins and no mining. A load check refuses a world level placed in
the column. It is part of U5.

## 11. Risks and the lasting cost

1. **Every later rule that loops over a level must be bounded.** The red tests of S1a–S1c and S4b–S4c run each
   per-turn system on a world-sized chunked fixture and fail on a whole-level loop or
   allocation, so the mistake is caught in the PR that makes it.
2. **Every later timed field must shift on thaw** (§5.3); the exhaustive destructure makes a
   missed one fail to compile.
3. **Every later reader of the actor map** must go through the index (§6.1); `walk-long` shows a
   missed one as a turn that grows with the run.
4. **A generator change** changes the base that stored chunks are differences from: the golden
   chunk hashes fail until `MAPGEN_VERSION` is bumped, and saves of the old one are refused, not
   corrupted (§3.3).
5. **Contents drawn outside commit**: a later generator feature that reads the run must be on the
   contents side (§3.2); the worker test (O10c) catches one on the terrain side.
6. Outdoor squares at 4.5 × the cells need their features retuned per cell; the O1–O4 tests
   rerun at the new size (O8).
7. The web: one thread and small storage; generation measured in O8, saves in O13.

## 12. Not in this design

| Cut | Why |
|---|---|
| A "walk on" action, travel shortcuts, new auto-walk | the owner |
| Catch-up of any kind | the owner: freeze |
| Relaying the Skeul Hir at 1,240 cells | the owner's portal |
| Stairs with a run in cells, a stair's time by length, generators placing stairs at given cells | a stair is a chunk-to-chunk link; nothing measures its cells |
| Shells, a deepest depth | Grundlēas is outside the world, its column undiggable (§10.7); nobody digs down |
| Digging down and up | sideways digging already makes each depth one place; a later design if wanted |
| Caves and creatures in open rock | not needed to be seamless |
| A 3 × 5 window | square chunks make 3 × 3 enough |
| Overhanging towns, an amended rim rule | the chunk holds the town |
| Levels above and below in focus | nothing perceived crosses depths in the world; the one view that does today, a tower top's, stays with the towers outside it (§10.5) |
| Anything above the ground in the world | towers and Heretogaburg stay outside, entered by their doors |
| A multi-chunk generator | a future extension (§3.4) |

## 13. Build slices

One PR each, in order. Each names its red test, written first and seen to fail (`ops/agents/
rules.md` "Test first"); a pure refactor keeps every test, snapshot, and replay unchanged. Every
slice passes the performance gate (§8.6).

### Going live

Until the walk is whole, the world exists **only in tests and a dev scenario**: a `walk`
scenario (behind the `showcase` feature, as `vast` is) plays `world:0` from O10 on, and the
campaign keeps today's overworld and levels. So focus can land (O10) before freezing shifts
time (O11) without a live run ever seeing a fire expire by the unshifted clock.

- **The surface goes live at O17b**: the campaign's overworld becomes `world:0`. Dungeon
  floors are still dense levels outside the world then, entered by their stairs as Meyn Bew is
  (a link from the location square), so nothing underground has to exist yet.
- **The underground goes live at U3**: U1 and U2 build `world:z` and place the floors in
  their chunks behind `underground = false` in `data/world.toml`; U3 joins the stairs between
  chunks and turns it on.

### Shared core and the overworld (30 to 33 PRs)

| | PR | Red test |
|---|---|---|
| **O8** | **First.** The square generator at a given size (the size a parameter; the live `SIZE` stays 80 × 40 until O17b): lands retuned per cell, O1–O4's tests at 120 × 120, a last attempt that cannot fail, the web build's generation timed, `docs/dev/mapgen.md`'s budget row amended (§8.6) | at 120 × 120, every square of the map with a local area × 3 seeds is made with no `Exhausted`, every rim matches its neighbour's, and the worst is within 2 × the median |
| S1a | The chunked `Grid` and the chunk record (one per dense level); dense levels behave exactly as today | a world-sized chunked fixture with one loaded chunk reads and writes its cells, and a cell outside it reads as unloaded |
| S1b | The floods and scans bounded: spawn, trap, landing, ice, field forge, the four reach sites, encounter placement, dig's edge; moves that are not steps kept within the anchor widened by H | on the fixture, a teleport, a landing, a blink, and a spawn attempt each run without reading or allocating outside their bound |
| S1c | Light's sources bounded: statics per chunk record, sources from focus and the ring, masks dropped with their chunk | on the fixture, a lamp in an unloaded chunk is never gathered, and evicting a chunk drops its masks |
| S2 | "Which place" through the chunk record: danger and spawning | two records in one fixture: each cell reads its own chunk's danger |
| S3 | The same for ambient, temperature, weather, music, arrival lines, the branch, quests | the fixture: the player's chunk decides the ambient |
| S4a | The actor index by (level, chunk); the schedule and AI targeting over focus | an actor stepping across a line is indexed in the new chunk the same turn |
| S4b | The actor map's readers in perception, light, hearing, notice, and spawning swept to `in_focus`, `loaded`, or per chunk, each with its rule (§6.1) | a frozen listener does not hear; two focus chunks each reach their own spawner cap; a turn on the fixture with 10,000 actors in stored chunks reads none of them |
| S4c | The remaining readers (allies, combat, tally, roar, approach, stride, rest, ...) | the same 10,000-actor fixture over a turn of combat and a rest |
| S5 | Run to stairs, known leavings, the dumps bounded | run to stairs on the fixture allocates no more than focus |
| S6a | The client's camera and view over a chunked level | refactor |
| S6b | The map screen and the minimap over chunks | refactor; a screen snapshot of the minimap at a chunk corner |
| G1 | Terrain and contents apart (§3.2): the worker-safe terrain call, contents drawn at commit from the `Visit` | two chunks committed in one action with a unique available: only the first places it |
| G2 | `MAPGEN_VERSION` in the save envelope, the golden chunk hashes | a save with another `MAPGEN_VERSION` is refused with `GeneratorMismatch` |
| O9 | `data/world.toml`, every **surface** level placed in its chunk, the load checks | a world level 121 columns wide is refused |
| O10a | The anchor and its margin, the ring, loading | **stepping back and forth across an edge 100 times, and a loop of 20 cells a side around a four-chunk corner 100 times, cause no generation, no thaw, no eviction, and no state change beyond the steps** |
| O10b | Eviction, the cache, the persistent queue, commit one per action | a replay across ten anchor moves verifies; the cache's presence changes no state hash |
| O10c | The native worker, the web path, the `walk`, `walk-long`, and `arrive` rows | a run with the worker and one without hash the same after ten anchor moves while a unique is met mid-queue |
| O11 | Freezing: `frozen_at`, the shift on thaw by exhaustive destructure, nothing written into a frozen chunk | a chunk frozen a day then run 50 turns makes the same events as one frozen for no time; fire beside a frozen chunk gives it no catch moment |
| O12 | Creatures across lines: into the ring, frozen and resumed | §7.6's four tests |
| O13a | Saves of stored chunks with memory (§3.3), the web budget | a chunk changed while unseen, stored and loaded, remembers it as it was; a walked, unchanged chunk stores under 1 KB; the round trip covers memory |
| O13b | Actor bytes measured after 2,000 squares; the fallback of §7.1 if over budget | a quest target in a stored chunk survives save and load with its id |
| O14 | The fill and the rock chunk at z = 0 (§9.2): mountains and the volcano as rock chunks with an underground record, lakes and rivers as deep water | a mountain square's rim is all rock, its plains neighbour's facing rim as the rim rule says; a cell dug into a mountain reads the underground's ambient and no weather while the plains cell beside it reads the surface's |
| O15 | Crossings and the pass | the road crosses a bridge square from port to port on foot |
| O16 | Location squares and hand-made levels stamped (one or two PRs) | Cēaptūn's chunk: its border joins the land on all four sides |
| O17a | The map and the walk: `<` freezes and stores `world:0`, `>` is an arrival | after `<` and three map steps, `>` makes focus at once and the chunks left are frozen with their `frozen_at` |
| O17b | The walk goes live: `world:0` for the campaign, `SIZE` 120 × 120, marking, the scenario's start (on the map or the walk, §9.6), Beorggeat's ending; the edge rule, `edge_exit`, `arrival_opposite` removed (one or two PRs) | a step east off a square lands in the next with no level change; `depart` at the pass's west end offers `the_road_home`; a scenario with `start_level = "world:0"` and a `start_place` starts on the walk at that place, and the `ascmearc` scenario still starts on the map's `P` |
| O18 | The clock | a plains map step costs 15 minutes |
| O19 | Encounters on the walk, per step (one or two PRs) | a rigged roll places an ambushing party around the player; 240 steps back and forth over a line roll 240 times at `per_square / 120`, as 240 steps forward do; a rest's chance an hour is today's |

### The underground (6 to 7 PRs)

| | PR | Red test |
|---|---|---|
| U1 | Depths and rock: `world:z`, the rock chunk (O14's, at every depth), its danger (behind `underground = false`) | a cell under an empty square at depth 3 is rock and mines at that square's danger |
| U2 | Floors placed in their chunks, edges breakable, arrival by any way with the reveal (two PRs: every generator's edge, then arrival) | digging into Fyrdelf 1 from the rock marks Fyrdelf on the map |
| U3 | Stairs between chunks, the reach check, Ūtgang's overrides; **the underground goes live** | Ūtgang's last floor leads to Fyrdelf 12 and passes; a stair three chunks off over one depth is refused |
| U4 | The Skeul Hir's portal, its lines in English and Finnish | after Peran's answer, the portal on Lytelscræf 2 leads to the Skeul Hir |
| U5 | Outside the world (Meyn Bew, the Pits, Grundlēas, towers, Heretogaburg); Grundlēas's undiggable column (§10.7); the below view over a frozen read-only chunk | Meyn Bew's floors have no chunk; digging into (52, 52, 4) from its neighbour is refused at every cell of the border, by pick and by blast; from Wedertorr's top, the air shows the clearing's cell in its surface chunk, and the chunk does not tick |
| U6 | The fall and the teleports on world levels | a fall from Ūtgang 3 lands on Ūtgang 6 at the landing cell nearest the corresponding cell, not in the rock below |
| U7 | (if U2 runs long) the wiki and docs for the underground | — |

**Count: 36 to 40 PRs.** The second review's tally, taken: S1 is three (the `Grid` and record,
the floods and scans, light), the actor-map sweep two, the client two, focus three, saves with
memory two, the terrain/contents split one, the map ↔ walk transitions one, U2 two; and one more
for the generator pin. Still cut against the first review's 37 to 45: square chunks drop the
3 × 5 window and the overhang; perception, noise, and paths are already bounded; the portal
drops the relay; freezing drops catch-up; digging down, shells, a deepest depth, cell-aligned
stairs, caves in rock, and floors above the ground are cut.

## Appendix A: the first review's findings

| # | Finding | Answered in |
|---|---|---|
| 1 | O1–O4 and §7.1 merged | §2; the rim rule holds as merged (§9.4) |
| 2 | The cheap walk-on | the owner rejected it (§12) |
| 3 | The PR count | §13 |
| 3 | Perception, spawning, teleport floods | §6.1 site by site (perception, noise, paths were already bounded) |
| 3 | 30 % of the map without a local area | §9.2, §9.3 |
| 4 | Per-hour encounters multiplying rests | §9.8: per square for travel, per hour for watches; `encounter_roll` is the travel roll |
| 5 | Encounters on the walk | §9.8 |
| 6 | Collapse, teleports, Meyn Bew, Heretogaburg | §10.4, §10.5, §7.4 |
| 7 | Beorggeat's ending | §9.6 |
| 8 | Cēaptūn's overhang; Cēaptūn 90 × 32; the dungeon path; `data/world.toml` new | §9.4; §2 |
| 9 | §8 against §9 sizes; delayed loading against the proof | one slice table; §8.3's bound |
| 10 | The underground for its own sake | the owner keeps it; new pieces in §10, cuts in §12 |

## Appendix B: the second review's findings

| # | Finding | Answered in |
|---|---|---|
| 1 | The actor map read whole in about 120 places | §2 (counted), §6.1 (each reader's rule), §6.3, §7.1 (the fallback), §8.6 (`walk-long`), S4b–S4c |
| 2 | The stored record loses memory | §3.3 (memory stored as remembered), §8.5, O13a |
| 3 | Generation is not pure | §3.2 (terrain and contents apart, commit in turn), §8.3, G1, O10c's red test |
| 4 | O8 first, on harder terms | §8.1, §8.6 (O8's terms: a last attempt that cannot fail, every square, 2 × the median, 25 ms with the reason, the web measured), §13 (O8 first, live `SIZE` kept) |
| 5 | Light scans the whole level | §2, §6.1, §8.2, S1c |
| 6 | Teleports and landings break the proof | §5.2 (moves that are not steps keep the margin), §8.3 (the proof in cells and chunks), S1b |
| 7 | The below view crosses depths | §10.5, §12, U5; the owner's decision 2 |
| 8 | Encounters farmable at a line | §9.8 (per step at `per_square / 120`), O19 |
| 9 | Falls under Ūtgang | §7.4, §10.4, U6 |
| 10 | Nothing pins the generator | §3.3 (`MAPGEN_VERSION`, golden chunk hashes), §11, G2 |
| 11 | The count | §13: 36 to 40 |
| 12 | Order and the live switch | §13 "Going live"; O9 places surface levels only, floors in U2 after U1's `world:z` |
| 13 | The map and the walk | §9.1, §8.3, O17a, the `arrive` row |
| 13 | "More than 100 cells behind" | §5.3, §5.3's table, §7.5 reworded: freezing follows the chunk |
| 13 | The bond's viewpoint | §5.2 (not in R; reads only loaded chunks), §6.2 |
| 13 | The Skeul Hir beside Dēopgang 11 | §4, §10.3 (the dig around the reveal, allowed) |
| 13 | The gate's rows | §8.6: `world`, `long`, the rest, a quiet baseline |
| 13 | The freeze test's reach | §5.3 (exhaustive destructure), §11 |
| 13 | Mountains and water become crossable | §9.2; the owner's decisions 5 and 6 |
| — | The anchor's update point | §5.2: after the player's action, before creatures act |
