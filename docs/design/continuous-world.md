# Ascmearc — A seamless world in chunks: the overworld and the underground

**Third draft, rewritten** after the owner's direction of 2026-12-05 and the design review on
the PR. Written against `origin/main` at 3ce4b3787; timings measured on Linux at cb0e90b69.
Nothing here is built; §13 cuts it into PRs. Every statement about today's game names the file
it was read from.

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
14. Open questions for the owner

Appendix: the review's findings and where each is answered.

## 1. Summary

- **The world is a grid of square chunks of 120 × 120 cells, addressed (x, y, z).** (x, y) is
  the overworld square above (120 × 60 of them: 14,400 × 7,200 cells a depth); z is depth: 0 the
  surface, 1 and down the underground, −1 and up the floors over a tower's or the castle's
  square. 120 is the widest level the Ascmearc has (Fyrdelf's and Dēopgang's deep floors,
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
- **Stairs join (x, y, z) to (x, y, z ± 1)**, with one allowance for two places (§10.3).
  **Portals are the one exception to distance**: the gnomes' shortcut becomes a short tunnel
  ending in a portal to the starter cave (the owner); Meyn Bew and the Pits are other planes.
- **Performance is gated**: today's baseline is measured (§8.1); every slice runs a fixed
  benchmark set and may not move it more than 5 %.
- **Size: 26 to 30 PRs**, 20 to 23 for the overworld (the shared core work first) and 6 to 7
  for the underground (§13).

## 2. What exists today

| Fact | Where |
|---|---|
| The overworld is one hand-made level of 120 × 60 squares; a step costs the terrain's `travel_minutes` (road 20, plains 45, grassland 50, forest 90, hills 120, swamp and dense forest 150, ford, pass, and locations 30) | `assets/campaigns/ascmearc/levels/ascmearc.toml`, `assets/data/terrain/*.toml` |
| Of its 7,200 squares, 2,161 are not walkable on the map (mountains 1,470, lake 473, river 214, volcano 4), and 25 more are walkable with no local area (2 bridges, 2 fords, the pass, 20 locations): 30 % of the map | counted from the map; `local` in `assets/data/terrain/` |
| A local area is 80 × 40 (`SIZE`), made on the first `>` | `crates/ascmearc-core/src/mapgen/local/mod.rs:70` |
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
- **Determinism**: a chunk is made from keyed streams (a square from `Rng::map(seed,
  "local:x,y", attempt)` as today; rock from `"rock:x,y,z"`), never from visit order.

### 3.3 Storage

`Grid` becomes `Dense` (every level today) or `Chunked` (a `BTreeMap` of chunk to a 120 × 120
grid). A chunk is **unmade** (a pure function of the seed and its place), **stored** (made, now
evicted: its terrain differences from the generated chunk, its seen bits, its layer entries, its
attempt number), or **loaded** (in memory: in focus or frozen). The 35 position-keyed layers stay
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
| Mountains, volcano, lake, river | none | (x, y, 0) | the fill (§9.2) |
| Bridge, ford, the pass | none | (x, y, 0) | §9.2 |
| A location's square (cave mouth, barrow, mine, entrance; hidden ones too) | none | (x, y, 0) | land with the entrance in it (§9.3) |
| Cēaptūn, Holtwīc, Līctūn, three tower clearings | 90 × 32 at most | their square, z = 0 | stamped, the rest land (§9.4) |
| A branch's floor n | 60 × 30 to 120 × 60 | (entrance x, y, n) | straight under the entrance |
| Līctūn's twenty crypts, a chain | 70 × 29 at most | (19, 32, 1..20) | under the churchyard |
| Gimmwīc, Dēopgang's bottom | 72 × 26 | (18, 57, 12) | |
| Ūtgang's three floors | 80 × 21 | (103, 18, 3), (101, 19, 6), (99, 20, 9) | data overrides (§10.3) |
| The Skeul Hir | 120 × 30 | (18, 56, 11) | its top a portal (§10.4) |
| Tower floors; Heretogaburg's eight | clearing size; 120 × 48 | (x, y, −1) and up | §10.5 |
| Meyn Bew, Hellegeat's Pits, Grundlēas | — | **outside the world** | dense levels as today (§10.4) |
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
A cache of recently evicted chunks (32, natively; 8 on the web) keeps their loaded form so a
return does not regenerate; it is **not state**: a stored record round-trips exactly to the
loaded form (a property test), so whether a chunk came from the cache or from its record
cannot change anything.

### 5.2 The anchor and its margin: edges and corners

- The anchor moves only when the player stands **more than H = 20 cells outside it**, measured as
  the Chebyshev distance from the player to the anchor's 120 × 120 square, in x and y at once;
  then it becomes the player's chunk.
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
  them is within sight + the largest light = 60. A load check refuses `120 − H < sight + light`,
  so a longer sight or a bigger light later fails the check instead of reaching a frozen cell.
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
  `rage_sleeps` shift by its own gap. This is one function per timed type, and one red test
  catches a missed field: a chunk frozen for a day then run for 50 turns makes the same events as
  the same chunk frozen for no time.
- **This differs from today's levels**, where what came due while away happens on return (`curse.rs`
  docs). Levels outside the world (Meyn Bew, the Pits, Grundlēas, scenario levels) keep today's
  rule; changing them is not needed for the world.

**What relies on time passing elsewhere, and what happens to it:**

| Thing | Lives in | When away | Fine? |
|---|---|---|---|
| The clock, the day, the moons, the weather | the run (`WorldState::time`) | runs | yes |
| Hunger, the player's statuses, diseases, quests (none is timed), stat training, piety | the player and the run | run | yes |
| Followers beside the player | in focus with the player | run | yes |
| A summon left behind more than 100 cells | its chunk | its stay pauses with it | yes: it is there when the player returns |
| A level's spawner (`spawn.rs` `Spawner::at`) | the chunk record | pauses | yes: today's levels already put it off to `every` after arrival |
| Cursed risings (`curse.rs`) | the chunk | pause | yes; today they would rise on return |
| Fires, ice, zones, hallows, webs | the chunk | pause | yes |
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
forest fire at a line 100 cells off; food left far away never spoils; a corpse kept far away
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
| Light (`perception/lighting.rs:99`, `light/bounce.rs:38`) | sources near the viewer, an `Area` around what is seen | width and height only clip | **no change**; `LightCache::near` takes sources from loaded chunks |
| Hearing, noise (`noise.rs:605`) | Dijkstra in a square of `loudness / STEP_LOSS` | none | **no change** |
| Creature paths (`world/creatures/path.rs`, `ai.rs:602`) | A* within `bound` ≤ 64 | none | **no change** |
| AI targeting (`ai.rs`) | actors on the level | `on_level` | actors in focus, from the actor map |
| Scheduling (`world/turn/schedule.rs:411`) | `actors.on_level(current)` | the whole level acts | actors whose chunk is in focus, player first then ascending id |
| Spawning (`world/creatures/spawn.rs:85`, `:226`) | counts walkable cells of the level; draws a cell over `0..w × 0..h` | whole level | the count kept on the chunk record; the cell drawn in the chunk |
| Teleport trap (`world/fixtures/trap.rs:510-516`) | `foot_reach` flood, then every cell of the level | whole-level flood and scan | flood from the victim, within focus |
| Landings, blink, nearest free cell (`fixtures/landing.rs:42,68`, `collapse.rs:102`, `magic/spell_rule.rs:261`, `levels/travel.rs:582`) | flood from the level's way in | whole-level flood | flood from the cell, bounded by the reach or focus |
| Areas and bursts (`magic/spell.rs:99`) | cells within a radius | none | **no change**; cells out of focus untouched (§5.4) |
| Fire (`levels/fire.rs`) | the level's `burn_due` queue | one queue | events due in focus taken; frozen chunks' events wait (§5.4) |
| Ice (`levels/ice.rs:188`), field forge (`crafting/field_forge.rs:95`) | scan or flood the level | whole level | within focus |
| Reaches of the level's size (`magic/corpse_spell.rs:226`, `people/escort_waits.rs:73`, `creatures/incorporeal.rs:88`, `levels/travel.rs:555`) | `max(width, height)` | level size | capped at focus |
| Encounter placement (`levels/encounter_area.rs:96`) | the level's middle | one area | the chunk's middle |
| Digging's edge (`crafting/dig.rs:79`) | every level edge unbreakable | level edge | the world's edge only |
| Run to stairs (`world/turn/run_stairs.rs:68-81,163`) | Dijkstra over the perception's whole size | whole level | over remembered cells in focus |
| Known leavings (`perception/view.rs:129`) | loops every cell | whole level | the loaded chunks |
| Dumps (`dump/truth.rs`, `known.rs`, `map.rs`) | print the level | whole level | print focus (a `--window` layer) |
| The client (25 width and height reads: camera, map screen, minimap) | the level's size | whole level | focus and remembered chunks |

### 6.2 A frozen or unloaded neighbour, as each query sees it

| Query | A frozen ring chunk | A stored or unmade chunk (beyond the ring) |
|---|---|---|
| Sight, LOS | sees its terrain, objects, and actors as they stand (frozen is not invisible) | never reached: 220 cells away, sight is 40 |
| Light | its lights shine; its cells are lit | never reached |
| Noise | spreads through it; its listeners do not hear (they do not act) | never reached: noise is 30 |
| Paths | planned through it, within the search's own bound | treated as solid |
| Moving | a creature may step in, and freezes (§7.3) | refused: the cell is not loaded |
| Writes (fire, areas, digging, items) | refused (§5.4) | refused |

### 6.3 Bounds

Every query is bounded by its own radius, never by the chunk or the level: sight 40, light 20
(and bounce 3), noise 30, a path's bound ≤ 64, a spell's radius, a teleport's flood within
focus. So a turn's cost follows the view and the actors in focus, not the world's size or the
number of loaded chunks.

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
reused. The cost: a few hundred bytes per creature ever met stay in the state; a run meets
thousands, well under a megabyte.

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
| A collapsed floor | the player only ("creatures never fall", `collapse.rs`) | lands in the chunk below; the anchor moves there |
| A portal (the Skeul Hir's top, Meyn Bew) | the player and followers, as the stairs | as today |
| Flying or climbing | no creature changes depth on its own today | nothing to define |

### 7.5 Followers and leashed creatures

- The player's followers walk with them across lines like anyone (§7.2). One more than 100 cells
  behind freezes and waits (§5.3). Map travel keeps the retinue (`allies/ally.rs` `retinue`).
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

The local area at 120 × 120 is today's generator with only `SIZE` changed, so it is a floor, not
the answer: its validation is tuned for 80 × 40, and at 120 × 120 it takes 4.66 attempts on
average and gives up after 16 on 219 of the 900 areas. The worst time is those retries, not one
square. The median, 12.15 ms, meets the 30 ms budget (§8.6); O8 retunes the lands to the new size
and its gate is a sweep with no failed area and a worst time near one attempt's.

**Turn time** (`cargo xtask bench-turns`; another build was running on the machine, so these read
high, and the gate re-runs them on a quiet machine):

| Row | Average | Worst |
|---|---|---|
| hub | 0.115 ms | 0.212 ms |
| vast | 0.374 ms | 0.562 ms |
| world | 0.078 ms | 0.162 ms |
| forest | 0.267 ms | 2.029 ms |
| delf | 4.865 ms | 10.047 ms |
| d-pet | 6.188 ms | 12.174 ms |
| long | 6.990 ms | 11.791 ms |

A turn's cost follows the actors in it, not the cells: `vast` (the largest level) is cheaper than
`delf`, whose floor is full of creatures. Focus bounds the actors, so it bounds the turn.

### 8.2 Per-turn cost: each hot path and its bound

| Hot path | Scales with | Bound |
|---|---|---|
| Perception (sight, light, memory) | the view | radius 40 + light 20 + bounce 3 (§6.3) |
| Actors' turns, AI | actors in focus | focus is 9 chunks; outdoor squares hold a few creatures each, a dungeon depth one floor's (the rock around it holds none) |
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
  (§8.4).
- **Into the ring**: the chunks a move adds to the ring are made **one per turn**, from a queue
  saved in the state, in world-coordinate order. The proof that this is early enough: a new ring
  chunk is at least 220 cells away and must be loaded before it can be read (when the player is
  within 60 cells of it), so 160 steps of slack against at most 9 queued chunks. A load check
  states it: `2 × 120 − H − queue ≥ sight + light`.
- **Natively**, a worker thread makes the queued chunks ahead (generation is a pure function of
  the seed and the chunk); the turn takes the finished chunk or makes it itself. State is the
  same either way, so replays agree. On the web, one thread: one chunk a turn, about 30 ms on that
  turn (2.5 × the native median).
- **A crossing's worst case**: the turn an anchor move happens with no chunk ready makes one
  chunk: about 12 ms natively at the median, about 30 ms on the web (assumed 2.5 × native until the web
  build is measured in O10).
- **Arrival at a new depth or the start**: the 9 focus chunks are made at once (a dungeon floor
  and eight rock chunks: rock is a fill and veins, far cheaper than a square), the 16 of the ring
  queued. On the surface that is 9 squares: about 110 ms natively (9 × 12.15 ms), the price of a stair today and paid
  once.

### 8.4 Memory and residency

| | Count | Each | Total |
|---|---|---|---|
| Focus + ring, loaded | 25 | 14,400 cells × (2 B terrain + 4 B memory) + layers ≈ 100 KB | ≈ 2.5 MB |
| Eviction cache | 32 native, 8 web | ≈ 100 KB | ≈ 3.2 MB / 0.8 MB |
| Actors ever met | thousands | a few hundred B | < 1 MB |

**Eviction**: a chunk leaves the 5 × 5 when the anchor moves; it goes to the cache, least
recently in the 5 × 5 first out, and from the cache to its stored record.

### 8.5 Save size

A stored chunk: terrain differences, seen bits run-length encoded (14,400 bits, 1.8 KB raw), its
layer entries. Its actors are in the actor map. Budget: **under 1 KB a walked, unchanged chunk**
(a test). The web keeps saves in `localStorage` (about 5 MB, base64; `docs/dev/saves.md`): a run
that walks 2,000 squares stays under 2 MB. If the test fails, the web backend moves chunk
records to IndexedDB (a storage change, not a core one).

### 8.6 The gate

Every slice of §13 runs, before and after, on one machine, release build:

- `cargo xtask bench-turns` rows `hub`, `vast`, `overworld`, `forest`, `delf`, and, from O10, the
  new `walk` row (the full 5 × 5 on the surface: Cēaptūn, the road, forest, at its fullest);
- `cargo dev-cli sweep --time --seeds 3 --areas 300`.

**No row may get more than 5 % slower than main** (the PR quotes both tables; a run-to-run spread
above 5 % is re-run on a quiet machine, `docs/dev/optimizations.md` "Measurement lessons").
Budgets: `walk` 16 ms a turn, as `vast`; a crossing with no anchor move at the cost of an ordinary
step (within the 5 %); a square's generation 30 ms median native (the dungeon floor target,
`docs/dev/mapgen.md`).

## 9. The overworld

### 9.1 Walking

The surface is `world:0`. The player walks from Beorggeat to Cēaptūn square to square with
today's movement, run, and run to stairs, and nothing else. There is no edge to leave by: the
edge rule (`edge_leave.rs`, `edge_reach`), `EdgeExit`, `edge_exit`, and `arrival_opposite` have
no use on the surface and are removed (O16).

**The world map stays**, as the owner's first question asked: `<` (the quick leave, refused with
enemies about, `quick_leave.rs`) goes to the map at the square under the player; a map step
travels a square; `>` comes down into the walk on the side the player came from
(`reach::arrival`). That is today's travel, not a new shortcut.

### 9.2 Squares with no local area today

- **The fill** (new, the simplest generator there is): a mountain or volcano square is solid rock
  (`void`, showing `wall` when opened, so it can be dug like the underground); a lake or river
  square is deep water. Its neighbours already raise their height toward a mountain and lay a
  band along a river or lake side (`level-generators.md` §7.5), so the shore wanders inside the
  neighbour and meets the fill's face at the border. 2,161 squares, one PR.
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
and `depart` there asks the same question. **The run starts at the pass's east end**, facing the
march (the legend's `spawn = "player"` on `P` places the player in its chunk): leaving is a
deliberate walk west and a confirmed question. `depart` on `P` on the map stays.

### 9.7 The clock

A square is 120 steps of 6 s: **12 minutes on foot** either way. The owner's rule: about the
same on the map, a little slower.

    map step = 120 × 6 s × walk_percent / 100 × map_percent / 100

- `walk_percent` per landscape replaces `travel_minutes` (100 for road and open land, more where
  trees and bog slow a crossing); a test generates a square of each land and checks its cheapest
  crossing against the number.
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
  `encounter_roll` reads it on a map step and when the player's chunk changes on the walk: the
  same chance per square crossed either way, whatever the clock does.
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
never across water), within focus. The player is never moved. A map step's encounter enters the
walk at the square as `>` does and places as today.

## 10. The underground

### 10.1 Depths and rock

Depth z ≥ 1 is `world:z`. A chunk with no level in it is **rock**: `void` and veins
(`mapgen/vein.rs`), from `"rock:x,y,z"`, no retries. Its danger is the danger rule of the square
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
- **The Skeul Hir** (18, 56, 11) down to Gimmwīc (18, 57, 12): one depth, one chunk.

### 10.4 Links that are not stairs

| Link | Today | In the world |
|---|---|---|
| Collapsed floor (`collapse.rs`) | to the level below, a random landing cell | to the chunk below, the landing cell (its rules) nearest the cell above |
| Teleport trap (`trap.rs:495-530`) | a cell reached on foot from the level's way in | a cell reached on foot from the victim, within focus |
| Blink (`spell_rule.rs:253`) | within reach, flood from the way in | flood bounded by the reach |
| **The Skeul Hir** | Lytelscræf 2's hidden stairs down → one floor (`passage`, 120 × 30) → Gimmwīc; both ends hidden until Peran's answer | **the owner's portal**: a short tunnel at (18, 56, 11) beside Gimmwīc, its top a portal whose other end appears in Lytelscræf 2 (the starter cave, `lytelscraef.toml`), on the cell where the hidden stair is today (`crystal_portal`, the terrain of Meyn Bew's). Gimmwīc's `H` stays its stairs up; both ends hidden until the same reveal |
| Meyn Bew (`gimmwic.toml:106`) | Ysella's portal to "a pocket of the elemental plane of earth" | unchanged: a portal to another plane; its four floors are outside the world |
| Hellegeat's Pits | opened by a miscast | unchanged, outside the world |
| Grundlēas (52, 52) | every stair makes a new floor | outside the world (question 1) |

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

A tower's floors and Heretogaburg's eight stand at z = −1 and up over their square. The door or
gate is a link, as today (question 2). Nothing else exists above the ground.

### 10.6 Digging

Sideways only, across chunks: rock is rock everywhere, so a player can dig from Lytelscræf 3
(14, 27, 3) to under the volcano at depth 3 (100, 15, 3): 86 squares east, 10,320 cells at six
minutes each (hardness 600, Strength 10, a pick-axe), about **43 days**. Mining in open rock uses
today's table at the rock's danger, without limit (the owner). No digging down or up (§12).

## 11. Risks and the lasting cost

1. **Every later rule that loops over a level must be bounded.** The red test of S1 runs each
   per-turn system on a world-sized chunked fixture and fails on a whole-level loop or
   allocation, so the mistake is caught in the PR that makes it.
2. **Every later timed field must shift on thaw** (§5.3); the frozen-for-a-day test catches a
   missed one.
3. A generator change changes unvisited chunks of a run in progress; development builds treat it
   as save-breaking (say so in the PR).
4. Outdoor squares at 4.5 × the cells need their features retuned per cell; the O1–O4 tests
   rerun at the new size.
5. The web: one thread and small storage; measured on the web build (O10, O12).

## 12. Not in this design

| Cut | Why |
|---|---|
| A "walk on" action, travel shortcuts, new auto-walk | the owner |
| Catch-up of any kind | the owner: freeze |
| Relaying the Skeul Hir at 1,240 cells | the owner's portal |
| Stairs with a run in cells, a stair's time by length, generators placing stairs at given cells | a stair is a chunk-to-chunk link; nothing measures its cells |
| Shells, a deepest depth | Grundlēas is outside the world; nobody digs down |
| Digging down and up | sideways digging already makes each depth one place; a later design if wanted |
| Caves and creatures in open rock | not needed to be seamless |
| A 3 × 5 window | square chunks make 3 × 3 enough |
| Overhanging towns, an amended rim rule | the chunk holds the town |
| Levels above and below in focus | nothing perceived crosses depths |
| A multi-chunk generator | a future extension (§3.4) |

## 13. Build slices

One PR each, in order. Each names its red test, written first and seen to fail (`ops/agents/
rules.md` "Test first"); a pure refactor keeps every test, snapshot, and replay unchanged. Every
slice passes the performance gate (§8.6).

### Shared core and the overworld (20 to 23 PRs)

| | PR | Red test |
|---|---|---|
| **S1** | **World-space queries on one chunk**: the chunked `Grid`, the chunk record (one per dense level), and every whole-level loop of §6.1 bounded; dense levels behave exactly as today | a world-sized chunked fixture with one loaded chunk: sight, light, noise, a path, a burst, a teleport, and a spawn attempt each run without reading or allocating outside their bound |
| S2 | "Which place" through the chunk record: danger and spawning | two records in one fixture: each cell reads its own chunk's danger |
| S3 | The same for ambient, temperature, weather, music, arrival lines, the branch, quests | the fixture: the player's chunk decides the ambient |
| S4 | The actor index by (level, chunk); the schedule over focus | an actor stepping across a line is indexed in the new chunk the same turn |
| S5 | Run to stairs, known leavings, the dumps bounded | run to stairs on the fixture allocates no more than focus |
| S6 | The client over a chunked level (camera, map screen, minimap) | refactor |
| O8 | Squares at 120 × 120: `SIZE`, lands retuned per cell, O1–O4's tests at the new size | the sweep: every area's rim matches its neighbour's at 120, and no area fails |
| O9 | `data/world.toml`, every level placed in its chunk, the load checks | a world level 121 columns wide is refused |
| O10 | Focus: anchor, margin, the ring, loading, eviction, the cache, the generation queue, the `walk` bench row | **stepping back and forth across an edge 100 times, and walking a loop of 20 cells a side around a four-chunk corner (up, right, down, left) 100 times, causes no generation, no thaw, no eviction, and no state change beyond the steps**; a replay across ten anchor moves verifies |
| O11 | Freezing: `frozen_at`, the shift on thaw, nothing written into a frozen chunk | a chunk frozen a day then run 50 turns makes the same events as one frozen for no time; fire beside a frozen chunk gives it no catch moment |
| O12 | Creatures across lines: into the ring, frozen and resumed | §7.6's four tests |
| O13 | Saves of stored chunks, the web budget | a walked, unchanged chunk stores under 1 KB; a quest target in a stored chunk survives save and load |
| O14 | The fill | a mountain square's rim is all rock, its plains neighbour's facing rim as the rim rule says |
| O15 | Crossings and the pass | the road crosses a bridge square from port to port on foot |
| O16 | Location squares and hand-made levels stamped (one or two PRs) | Cēaptūn's chunk: its border joins the land on all four sides |
| O17 | The walk: `world:0`, `>` and `<` with the map, marking, the start in the pass, Beorggeat's ending; the edge rule, `edge_exit`, `arrival_opposite` removed (one or two PRs) | a step east off a square lands in the next with no level change; `depart` at the pass's west end offers `the_road_home` |
| O18 | The clock | a plains map step costs 15 minutes |
| O19 | Encounters on the walk (one or two PRs) | a rigged roll on entering a square places an ambushing party around the player; a rest's chance an hour is today's |

### The underground (6 to 7 PRs)

| | PR | Red test |
|---|---|---|
| U1 | Depths and rock: `world:z`, the rock chunk, its danger | a cell under an empty square at depth 3 is rock and mines at that square's danger |
| U2 | Floors in their chunks, edges breakable, arrival by any way with the reveal | digging into Fyrdelf 1 from the rock marks Fyrdelf on the map |
| U3 | Stairs between chunks: the reach check, Ūtgang's overrides | Ūtgang 3 leads to Fyrdelf 12 and passes; a stair three chunks off over one depth is refused |
| U4 | The Skeul Hir's portal, its lines in English and Finnish | after Peran's answer, the portal on Lytelscræf 2 leads to the Skeul Hir |
| U5 | Outside the world (Meyn Bew, the Pits, Grundlēas); towers and Heretogaburg above | Meyn Bew's floors have no chunk; a tower's floor 1 is at z = −1 |
| U6 | The fall and the teleports on world levels | a fall lands on the landing cell nearest the cell above |
| U7 | (if U2 runs long) the wiki and docs for the underground | — |

**Count: 26 to 30 PRs.** Against the review's 37 to 45: square chunks drop the 3 × 5 window and
the overhang; perception, noise, and paths are already bounded; actors stay in one map; the
portal drops the relay; freezing drops catch-up; digging down, shells, a deepest depth,
cell-aligned stairs, and caves in rock are cut.

## 14. Open questions for the owner

1. **Grundlēas outside the world?** Its floors are remade each time, so a tunnel could meet a
   floor that later changes. *Recommended*: yes; its steps are a magic way like a portal.
2. **Towers and Heretogaburg through the door as a link?** Walking in through the castle's gate
   on one level would put the gate floor in the surface chunk and make the castle generator meet
   the island. *Recommended*: the link now; the walk-in later if wanted.
3. **The map at 125 % of the walk** (15 minutes a plains square; the pass to Cēaptūn 90 against 72
   on foot). *Recommended*: yes.
4. **Where the run starts**: at the pass's east end on the walk, or on the map's `P` as today?
   *Recommended*: the pass (§9.6).

## Appendix: the review's findings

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
