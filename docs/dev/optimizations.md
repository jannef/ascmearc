# Optimizations tried and rejected

A log of performance changes that were built or designed, measured, and not merged, with the
numbers and the reason. Read it before proposing a performance change: if the idea is here,
say what is different this time. The rules a performance PR follows are in
`ops/agents/rules.md` "Performance PRs". Applied changes get no entries: what they taught is kept
as short patterns ("Patterns that paid"), not as a log.

**Adding an entry:** whoever closes a performance PR or issue as not worth it (the integrator, or
the reviewer who recommends it) adds one entry here in the same or the next docs PR: what was
tried, where it was measured, the numbers, and why it was rejected. Newest first. Keep the closed
branch on GitHub so the code can be found again.

## Measurement lessons

- **Per-pass GPU timestamps are not trustworthy** on SwiftShader or on Metal: on SwiftShader a
  pass's start timestamp can be written before the earlier passes finish, and on Metal the
  per-pass times went backwards. Only whole-frame times are. #2594's estimate of the UI pass at
  ~30 % of a software frame came from per-pass timestamps and did not hold (#2616); #2596, #2598
  and #2599 were planned from the same measurement, so measure them on whole frames first.
- **Process CPU in a window is the headline**, and it is noisy on a shared machine: keep only
  back-to-back pairs taken while the machine is quiet, and reserve the host while measuring.
- **Code-review findings of per-frame copies and compares** have so far not shown up in process
  CPU (#2585, #2597): profile a real frame before building one.
- **Generation rows swing about 5 points between builds** from codegen alone (#3028): the
  release profile's 4 codegen units and thin LTO move inlining with unrelated edits. On #3028 one
  `travel.rs` line written two ways read caves generation +5 to +6 % and +1 to +3 % against main,
  with generation's own code unchanged. Read a generation row under 5 % as noise unless two
  builds agree.
  It can exceed 5: on #3072, marking one function of `actors.rs` (which map generation never
  calls) `#[cold]` and `#[inline(never)]` read generation +5 to +10 % on every generator in two
  sessions; the same code without the two attributes was within ±1.5 %. A generation row over 5 %
  on a change that generation does not run is worth one rebuild with a small change of form
  before anything else.
  On #3089 a new generic method on `LevelGrid` (`chunk_iter`, called only by the ice
  update) read generation +4 to +10 % in two builds of two forms; reading the same cells through
  `LevelGrid::get` instead, no new method, was within ±3 %.
  On #3205 a new field on the state read the dense rows' turns +5 to +7 % (`hub`, `world`,
  `forest`, averages) whether it was an empty `BTreeSet` on `LevelState` or an empty map on
  `WorldState`, with no code reading it on those levels; the same queue derived from the state,
  no field, was within ±2 % on every row (and its first form read generation +5 to +10 %, gone
  after one change of form). A no-op control, one `#[inline(never)]` on code the rows never run,
  was within ±1 % but for one worst turn. Before adding a state field, measure it alone.
  On #3363 (after O12, #3357, read every turn row 2 to 4 % slower) callgrind on `bench-turns
  hub delf` read +2.8 % instructions with nothing of O12's own on the profile (its checks, a
  few thousand instructions): `BTreeSet` iterators and sorts elsewhere had moved out of line.
  O12's five call sites put back on `Actors::set_pos` read +0.2 %; `#[cold]` or `#[inline]` /
  `#[inline(never)]` on its wrapper changed nothing. The crossing reported by the index
  (`Actors::step`) read +1.3 % and put `delf` and `long` back to before O12 in time, while
  `walk`, `hub`, `vast`, `world`, and `forest` stayed 2 to 4 % over it. Profile instruction
  counts before calling a turn row's few percent a cost of the new code.

### Patterns that paid

What merged work taught, each with its best evidence (measured, as the PR reported it; Ir is
callgrind's instruction count).

- **Store derived state at its chokepoints, not in a lazy cache**: #3402's worn sum, arena rest
  −13 %, where #3376's lazy cache gave −8.4 % and a walk turn +1.2 %; #3411 `rot_pack` −94 % Ir.
- **Work it out once a turn or a run, not per ask**: #3284 a walk turn 2.5 → 2.0 ms (a crowd of
  1,008 deer 86 → 39 ms); #3429 an arena turn −11 %; #3454 a square −26 % Ir; #3393 −19 % Ir.
- **Hoist per row and column, not per cell; restructure, don't write for the vectoriser**: #3430
  a 120 × 120 square 12.85 → 5.9 ms; of #3533's −13 %, the vectorised loop is about 1.6 %.
- **Visit only the cells that are read**: #3499 forest light −27 % Ir; #3355 a look at one cell,
  not a whole field of view, a `delf` turn −23 %; #3430 water bands only where water lies;
  #3601 the walls near sight, each cell of the view's box once, not 25 times into a set, a
  night's rest in a town −12 %.
- **Index, don't search**: #3265 a cell's chunk by index, a walk turn −33 %; #3281 a sparse set
  for a `BTreeMap`, a 1,008-creature crowd's turn −50 %.
- **Read saves straight into their types, streamed**: #3282 load −57 %, peak 5.2 GB → 209 MB;
  #3331 actors read into their store, Mac fragmentation 41 → 8 MB.
- **Shrink the bulk records: rare fields in one boxed block, ids interned, hot fields inline**:
  #3341 `Actor` 992 → 416 B, a stored creature 1,145 → about 600 B; #3362 `ChunkRecord` 656 → 136 B.
- **Keep only what can't be remade, and only what is shown**: #3285 no stored ice, save −71 %,
  load −75 %; #3328 a seen bitmap, save −71 %; #3322 only the glyphs drawn, title RSS −35 MB.
- **Draw only when something moves**: #2605 an idle run with reduced effects about 25–49 → 8 ms
  CPU a second (computed from the measured cost a frame).
- **Looks in shaders from raw facts; a rare look gets a draw of its own**: #3529 deletes the CPU
  air glow for +0.07–0.08 ms a frame; #3496's own draw 0.325 ms a frame, 0.403 in the console's.

## Rejected

### The title screen's wash on the GPU (#3487, branch `title-wash-gpu-3487`, no PR), 2026-12-16

- **Kept:** the CPU wash at 10 Hz (`Painting::wash`, about 40 lines).
- **Rejected form:** the wash at rest once per layout, plus a `TITLE` branch in `compose_light.wgsl`
  doing the breath, the clouds' veil (a WGSL port of the title's two-layer cloud noise) and the
  flashes per cell per frame (+410 −95 code, net +315). Identical without a flash; flashes and
  clouds move every frame instead of 10 times a second.
- **Measured (on Linux, under the lock, 1920x1080, `bench-frames` method, 6 runs each):** title
  0.383 to 0.405 ms a frame; process CPU about 0.37 to about 0.41 ms a frame.
- **Rejected because** it saves nothing and is slightly worse (likely the particle emitters now
  rebuilt at the dabs' 20-60 Hz to keep the fire's breath; guessed, not profiled), for +315 lines.
  The issue's premise counted about 590 CPU lines, but those are the dabs, which stay on the CPU:
  measure what a CPU look actually costs before moving it.

### The wall edges from one mask read (#3523, branch `wall-edges-filtered`, no PR), 2026-12-16

- **Kept:** #3557's per-pixel 8-neighbour loop (`edge_at` in `console.wgsl`).
- **Rejected form:** an 8-bit "open and in sight" mask stored in the solid field's alpha when the
  field is built, read with one `textureLoad` a pixel (+60 −45 code lines). Captures pixel-identical.
  The aim was the register pressure the loop was suspected to add to scenes that never run edges.
- **Measured (on Linux NVIDIA, under the lock, 2560x1440, `cargo xtask bench-frames`, 3 rounds
  alternated, main then branch, ms a frame):** hub 0.363, 0.367, 0.368 against 0.363, 0.363, 0.362;
  title 0.712, 0.716, 0.733 against 0.718, 0.710, 0.709; rain 0.380, 0.380, 0.377 against 0.371,
  0.372, 0.373; glow 0.413 (median) against 0.406. Hub and title: inside the spread. Rain and
  glow: about 0.007 ms (2 %), a little above it.
- **Rejected because** the suspected cost is not there: the scenes that never run edges do not
  move (hub, title), and a 2 % gain on two does not pay for the second path, the mask's new state
  in the solid field, and 15 more shader lines. Register pressure from the loop is not what these
  scenes spend.

### The GPU audit's G1 and G3 (highlights' placement table, one point-light walk), 2026-12-16

- **G1, the highlights' placement table once for each glyph (+170 code lines):** no gain outside
  the spread (measured on Linux NVIDIA, 2560x1440, by the audit agent): the water garden 0.371 to
  0.368 ms, and 0.428 to 0.426 ms.
- **G3, one point-light walk for both the light and the air:** slower in dynamic light (measured,
  same machine): hub 0.422 to 0.450 ms, water garden 0.428 to 0.459 ms. Since #3569 the per-light
  `exp` fade costs more than the second walk saves.
- **Rejected because** G1 buys nothing for its lines and G3 costs a frame more than it saves.

### The field-level blend by plain i32 division (PR #3565, closed), 2026-12-16

- **Kept:** #3555's exact reciprocal in `crates/ascmearc-core/src/mapgen/local/fields.rs`
  (`m = ⌈2^54/w⌉`, `(t·m)>>54`, a constant at w = 10⁶).
- **Rejected form:** `total.map(|t| t / weight.max(1))` (+1 −6 code lines). Output
  bit-identical either way.
- **Measured (on Linux, under the lock, 5 runs alternated, 899 squares):** reciprocal 7,694.0 ms
  median (7,692.2 to 7,704.2); plain 7,765.0 ms (7,753.1 to 7,801.5), +0.92 %. Callgrind
  instructions in `square_terrain` moved only +0.016 %.
- **Rejected because** the cost is divide latency, not instructions: four i32 divides a cell
  against none at the constant weight, about 3.9 ns a blended cell (computed). On a hot per-cell
  divide, instruction counts hide latency; time it.

### The painted highlights inside the console's fragment shader (#3419, PR #3496), 2026-12-15

- **Kept:** the map's highlights as a draw of their own, an instance for each shiny cell, the
  spots found in its vertex stage (`console.wgsl`'s `sheen_vertex`; docs/dev/rendering.md
  "Painted highlights"). The console's own shader has nothing of them.
- **Rejected forms**, all inside the console's fragment shader, which covers every pixel of
  the map: (a) the spots searched per pixel of a shiny cell's ink; (b) the spots found once a
  cell by a pass of its own into a texture the fragment shader read; (c) as (b), with the
  shiny cells marked in a byte the shader already loads, so a matte cell read nothing more.
  Each slowed **every** frame by about the same, however few cells shone, and (b) and (c)
  gained little over (a): the cost was not the search but the highlight code being in that
  shader at all. With the branch made dead (`if false`) the time was main's again.
- **Measured (on Linux, the real GPU, offscreen at 2560 × 1440 and scale 1, ms a frame as
  `bench-frames` measures them, best of 3, under the measurement lock; main `72ac47410`, which
  still drew #3477's CPU spots):**

  | Scene | main | (a) per pixel | (a) dead | (b) pass | (c) marked | kept |
  |---|---|---|---|---|---|---|
  | hub: a gem, a sword, gold | 0.304 | 0.403 | 0.320 | 0.386 | 0.408 | 0.325 |
  | hub: four gems, mail | 0.324 | 0.416 | 0.335 | 0.404 | 0.417 | 0.325 |
  | the Frost Grotto's ice | 0.304 | 0.398 | 0.306 | 0.373 | 0.394 | 0.323 |

  Runs of one binary differ by about 0.02 ms. On Mac (the same scenes, measured) the forms
  cost 0.07 to 0.1 ms over main's 0.93, and the kept one 0.02 to 0.03.
- **Rejected because** a look only a few cells have must not cost every pixel: 0.08 to 0.1 ms
  is a quarter of this frame. A shader that covers the screen takes no branch that is
  seldom taken; what few cells need is its own draw over them.

### The sun's march over the cells read, with the heights still copied to an array (#3492), 2026-12-15

- **Kept (PR for #3492):** `Sunlight::compute` marches only the cells in line of sight and the
  ring beside them (the wall faces), reading heights as it goes; `lit_in_sight` drops cells out of
  sight before shading them. Nothing stored. Output identical (tests, dumps, replays from main
  verified on the branch).
- **Rejected form:** the same march over the cells read, but the heights still copied first into
  an array over the area plus the shadow's margin (27 cells at low sun). The array's fill costs
  more than the march's direct reads: forest 4,618 M against 4,385 M, world 1,819 M against
  1,797 M.
- **Measured (on Linux, callgrind Ir, `bench-turns` rows, each its 400-turn walk and its rest,
  main `b5de6955c`):** whole program, and `perception::lighting::light` inclusive.

  | Row | main | (2) filter first only | (1) + (2), kept | heights array form |
  |---|---|---|---|---|
  | depths, whole | 1,712.0 M | 1,700.3 M (−0.7 %) | 1,700.1 M (−0.7 %) | |
  | depths, light | 52.5 M | 39.3 M | 39.5 M (−25 %) | |
  | world, whole | 1,811.2 M | 1,811.1 M (−0.0 %) | 1,796.6 M (−0.8 %) | 1,819.5 M (+0.5 %) |
  | world, light | 107.5 M | 106.0 M | 90.8 M (−16 %) | 117.0 M |
  | hub, whole | 2,133.7 M | 2,100.1 M (−1.6 %) | 2,099.6 M (−1.6 %) | |
  | hub, light | 125.6 M | 90.5 M | 90.7 M (−28 %) | |
  | forest, whole | 4,767.8 M | 4,744.5 M (−0.5 %) | 4,384.6 M (−8.0 %) | 4,618.2 M (−3.1 %) |
  | forest, light | 1,268.1 M | 1,243.1 M | 928.2 M (−27 %) | 1,125.6 M |

  `sight::light_but` (a watcher's look at a hider's light, one cell, which filled the whole
  (1 + 2 × margin)² array) on forest: 46.6 M to 2.4 M.

### Actors' shared definition blocks behind an `Arc` (#3271 part 3), 2026-12-13

- **Tried (measured, not built):** the blocks every creature copies from its type when it is made
  (`stats`, `hp_base`, `mana_base`, `skills`, `weapon_skills`, `spells`; `talents` is in the rare
  block since #3271's first steps) behind one shared `Arc`, after the cold block, the ids, and the
  stored derived numbers (#3442) had landed. A throwaway probe on Mac, release, main `83d3c639d`:
  a decoded 4,312-square surface (16,266 creatures; its whole state 15.06 MB) and the 40-floor
  dungeon (3,271 creatures; 3.80 MB).
- **Measured:** an actor is 416 bytes inline; with its heap, a surface creature is 500 B and a
  dungeon creature 557 B. Every creature's blocks still equal a fresh spawn's (16,266 of 16,266
  and 3,271 of 3,271), one distinct block per type (5 and 52). The blocks are 92 B inline, plus
  52 B of heap per surface creature (`skills`' one-entry map, 64 B on 79 % of them) and 19 B per
  dungeon creature.
- **Computed:** sharing saves 140 B a surface creature (28 %), 2.28 MB of the 15.06 MB; 107 B a
  dungeon creature (19 %), 0.35 MB of 3.80 MB. The sharing must be made again on load (a decoded
  save gives each actor its own copy), and every write copies the block first (copy on write).
- **Also computed:** `skills` and `spells` as sorted boxed slices and `weapon_skills` as a boxed
  slice, unshared: 49 B a surface creature, 0.80 MB; 0.08 MB in the dungeon.
- **Why not:** about 2 MB on a large surface (the actors are 8.9 MB of it, down from about 21 MB
  before #3271's first steps), for an `Arc` in the inputs, a sharing pass at spawn and load, and
  a copy on write in the edit guard. The boxed slices are smaller still. Worth it only if creature
  counts grow several times.

### The sun's and the moons' shade stored on the current level (#3398, PR #3425), 2026-12-13

- **Tried:** the shade of each body in the sky kept as a bit per cell on the current level (a
  dense level whole, a world's 9 focus chunks). The terrain's writers kept it cell by cell, and
  the whole of it was marched again whenever a body's rounded shadow line (its march) changed.
  Every reader of light read the bits instead of marching its area each turn. A first form also
  re-marched on every clock move of a rest. That doubled the forest row's rest. The final form
  kept the shade only at perception and outside long actions.
- **Measured (on Linux, callgrind Ir inside `World::apply`, `bench-turns`, main `ca3895c6e`):**
  the 400-turn walk part was better on the dense rows: forest −18.3 %, court −14.3 %, c-moon
  −9.5 %, f-moon −15.3 %. Their rests changed by +0.1 to +0.5 %. It was worse on the world
  rows: world +267 % (333 M to 1,222 M), walk +68 % (12.2 G to 20.6 G), walk-long +19 %. Their
  rests were +4 to +7 %. The shade's upkeep was `world` 960 M against main's 100 M of reader
  marches, `walk` 9.8 G against 2.6 G, and `walk-long` 62.1 G against 11.6 G.
- **Rejected because** the march changes often on the overworld (long turns) and the surface
  (a 130,000-cell focus). Re-marching the whole store each time costs several times what marching
  the area read each turn does. Making it pay there would need the store filled lazily per
  block where it is read: a cache with validity rules, for a saving of at most 9–18 % on the
  dense rows' walk turns. The branch `fshade` is kept.

### Metal's fixed GPU memory: what it is, and the one setting of ours tried (#3290), 2026-12-12

- **Question:** a profile (2026-12-07) found about 100 MB of GPU memory on the Mac that does
  not grow with the window size. Metal ignores `MemoryHints` (#3327).
- **How measured (on Mac, release, the hub, `--scale 1`, all measured):** three things read
  together. `MTLDevice.currentAllocatedSize` ("Metal's count"), through a temporary print (not
  committed). The process's `vmmap -summary` and `footprint`. And a small wgpu program and a
  plain Metal program (objc2-metal, no wgpu) that repeat the engine's steps one at a time.
  `xctrace record` (the Game Memory template) never finished, attached or launched, so
  Instruments gave nothing.

  | Window | Metal's count | owned unmapped (graphics) | IOAccelerator (graphics) | drawables (IOSurface) |
  |---|---|---|---|---|
  | 640×360 | 27.6 MB | 191.4 MB | 41.2 MB | 3.0 MB |
  | 1280×720 | 75.3 MB | 229.9 MB | 43.5 MB | 10.9 MB |
  | 2560×1378 | 241.1 MB | 362.1 MB | 44.5 MB | 38.8 MB |
  | offscreen 640×360 | 25.7 MB | 192.8 MB | 76.5 MB | none |
  | offscreen 1280×720 | 68.0 MB | 235.1 MB | 81.1 MB | none |
  | offscreen 2560×1440 | 236.1 MB | 399.4 MB | 81.1 MB | none |

- **Whose it is (measured):**
  - **Ours, about 11–12 MB fixed.** Metal's count fits 12.0 MB + 60.8 B a pixel offscreen and
    11.1 MB + 69.7 B a pixel in a window. The fixed part: the device 1.1 MB, `Renderer::new`
    1.3 MB, and the atlases 3.6 MB (`smooth atlas` and `atlas distances` 1232² R8, 1.52 MB each,
    `atlas` 616² R8, `glow atlas` 560×70 RGBA). The rest is small textures, uniforms, and
    buffers.
  - **Metal's drawing pool, about 85 MB** of "owned unmapped (graphics)". The plain Metal
    program's first render encoder (one clear of a 1×1 texture) adds 84.6 MB. Metal's count
    stays at 1.7 MB.
  - **Metal's copy pool, 56.5 MB**, added by the first blit encoder (a 512 KiB fill). wgpu turns
    every `queue.write_buffer` and `write_texture` into a copy. Both pools stay while each frame
    uses them (120 frames with a blit: 141.1 MB, without one: 85.1 MB). Both are freed about
    0.4 s after the last use (1.2 MB left).
  - **About 2.2 MB of "IOAccelerator (graphics)" for each command buffer with work in it**, on
    a base of about 10.5 MB. In the plain Metal program, 20 render encoders in one command buffer
    cost 0.25 MB more than one. 20 command buffers of one encoder each cost 46.4 MB against 3.4.
    wgpu-core ends every render pass in a command buffer of its own (its `(wgpu internal) Pre
    Pass` and `close_and_swap`, `command/render.rs`), so on Metal each pass is one. A wgpu frame
    of n passes holds 12.7, 32.8, 55.2, and 99.9 MB at n = 1, 10, 20, 40. The game's frame has
    about 16 passes: the light's 2 (when it moves), the scene, bloom's 11 at 720p (bright, 5
    blurs, 3 reduces, adapt, composite), the UI, and the screen's. That makes about 44 MB in a
    window. Offscreen has about two frames of them in flight, so about 81 MB.
  - Compared with the issue's numbers: the fixed part Metal's count sees is ours, about 11 MB.
    The fixed part the process holds is the two pools plus the command buffers, about 185 MB at
    720p. None of it shows at `Renderer::new`: the first frame's passes make it.
- **Tried: two drawables instead of three** (`desired_maximum_frame_latency` 1, not 2, which
  wgpu-hal makes `maximumDrawableCount` 2). Windowed, 600 frames, 2 rounds alternated:
  - **Memory:** Metal's count fell from 79.04 to 75.28 MB at 1280×720 and from 254.67 to
    241.14 MB at 2560×1378. That is one drawable, 4 B a pixel, and none of the fixed part.
  - **Frame pacing:** the same at 60 Hz: mean intervals 16.72–16.74 ms, median 16.67 ms, and
    1 frame over 1.5× the median in every run.
  - The surface sometimes holds 4 drawables at latency 2 (14 MB at 720p against 10.9 MB in other
    runs).
- **Not merged because:** the saving grows with the window and is not the fixed part. With a
  frame latency of 1, the CPU waits for the display before every frame on every backend. A GPU
  slower than this Mac's, or a 120 Hz display, could then lose frames, and neither was measured.
  It stays an option if memory at large windows matters more than that risk.
- **What could still shrink, all larger changes:**
  - Fewer render passes a frame, about 2.2 MB each on Metal: bloom's 11 are most of them.
  - No copies in a frame, which would free the 56.5 MB copy pool. Every frame writes its
    time-driven uniforms with `queue.write_buffer`, so this needs mapped buffers
    (`MAPPABLE_PRIMARY_BUFFERS`, native only) or immediates in place of those writes.
  - Neither was built.

### Creatures on a task skip their full look (#3272 first draft), 2026-12-12

- **Tried (design only, no code):** a hunting, patrolling, or fleeing creature looks at its
  target alone (a cheap target check) and makes its full look only every `[hunt] look_every`
  turns, the first draft of `docs/design/creature-hearing.md`.
- **Measured:** the whole look is **1.9 % of a `walk` turn and 2.8 % of a `delf` turn** (`perf`,
  Linux, main `05d00cd9a`); hearing was 50.8 % of a `delf` turn in the same profile.
- **Rejected (by the owner, 2026-12-12) because** at most those 1.9–2.8 % could be saved, for a
  change in play and a new tuning number. The design turned to hearing instead: option F,
  creatures ignore the calm sounds of those not hostile to them, was built (#3272).

### The worn sum kept lazily, keyed by a copy of the equipment (#3369, PR #3376), 2026-12-12

- **Tried:** `Actor::mods` built a whole `Mods` (`Mods::worn`) on every read. PR #3376 kept the
  sum in a `OnceLock<Box<_>>` on an `Inventory` that read and wrote as its `Vec<Stack>` through
  `Deref`/`DerefMut`: every `DerefMut` dropped the sum, and a read checked a clone of the
  equipment and the content's address against what the sum was built for, building afresh on a
  miss. A first form, a `Mutex<Option<Arc<Mods>>>` keyed by a global write counter, was dropped in
  the same PR: its hit path's lock and reference counts cost about what the build did (arena avg
  turn +2.6 %, walk +3.3 %, measured).
- **Measured (on Linux, under the measurement lock, main and branch alternated, 3 runs each,
  `bench-turns`):** rests arena **−8.4 %**, walk **−7.4 %**, delf −2 %; the average turn arena
  +0.5 % (noise), delf **−1.5 %**, walk **+1.2 %** (worse, in every run). Callgrind: `Mods::worn`'s
  share of `World::apply` from 3.55 / 3.01 / 1.74 % (arena / delf / walk) to 1.02 / 0.74 / 0.34 %.
- **Rejected (by the owner) because** of its caching rules: a sum kept by a key (a copy of the
  equipment, the content's address) and dropped by every mutable borrow of the list, rather than
  one inventory whose few changing paths keep the sum right. Built instead (#3369): `Inventory`
  (`inventory.rs`) with private stacks, equipment, and sum, changed only through its methods,
  each summing again when what is worn changes (docs/dev/equipment.md "The inventory").

### The GPU visual light, a slice at a time (#2544; built whole instead), 2026-12-12

- **Context:** `docs/design/gpu-visual-light.md` moved the visual light to the GPU in eight
  slices, each a PR measured alone. The first slices (free glyphs lit on the GPU; #2587's glyph
  looks in the shader, PR #3279) each measured "no CPU saving": while any other piece still made
  the light on the CPU every frame, the frame was composited and sent anyway, and each slice
  left two light paths behind. The owner had the rest built in one PR with the CPU path deleted
  (2026-12-12). What is logged here is that a slice of this could not be judged alone.
- **Light bytes a frame, measured** (On Mac, release, offscreen 1920x1080, every frame drawn,
  frames 11 to 1010; a temporary counter in the renderer's intake, not committed):

  | scene | before, basic / dynamic / flicker off | after, any mode |
  |---|---|---|
  | hub (four torches) | 169.4 KB / 237.3 KB / 0 | 0.09 KB (the pass's parameters); 0 with flicker off |
  | Cēaptūn at dusk | 169.4 KB / 237.6 KB / 1.0 KB | 0.09 KB |
  | fight (a fireball in flight) | 169.4 KB / 237.6 KB / 111 KB | 0.9 KB (the table with the moving light) |

  Per turn the light is 306 KB in a dungeon and 442 KB under the sky (base, flags, reach, and
  the sky's layer), against 169 KB (237 KB dynamic) before: more a turn, nothing a frame.
- **CPU a frame, measured** (On Mac, the same runs timed: user + system CPU of 1010 frames less
  that of 10, over 1000; 3 rounds, main and the branch alternated; the machine was loaded by
  other builds, load about 10, so each cell's range is wide and only the direction is read),
  ms a frame, median [range]:

  | scene, mode | main | branch |
  |---|---|---|
  | hub, basic | 0.959 [0.766–1.228] | 0.846 [0.756–1.143] |
  | hub, dynamic | 0.951 [0.797–1.320] | 0.876 [0.767–1.225] |
  | hub, flicker off | 0.629 [0.625–1.001] | 0.778 [0.646–1.044] |
  | dusk, basic | 1.035 [0.817–1.360] | 0.814 [0.795–1.177] |
  | dusk, dynamic | 1.135 [0.972–1.412] | 0.940 [0.829–1.218] |
  | dusk, flicker off | 0.964 [0.678–0.989] | 1.146 [0.813–1.165] |
  | fight, basic | 1.252 [0.785–1.289] | 1.133 [0.762–1.165] |
  | fight, dynamic | 1.348 [0.960–1.369] | 1.180 [0.892–1.213] |
  | fight, flicker off | 1.265 [0.771–1.315] | 1.148 [0.757–1.221] |

  With flicker on the medians are 0.08 to 0.22 ms lower; the ranges overlap, so it is not shown
  to be a saving on this machine. With flicker off the branch read higher in two of three
  scenes, within the ranges: at dusk the clouds now make the light every frame on the GPU (two
  small passes), where the CPU remade it ten times a second. A quiet Linux measurement (the
  design's §1 method) was queued under the measurement lock, but the box stayed loaded (load 15
  to 17) and it did not run: these numbers are still owed on a quiet machine.
- **What it bought, apart from the numbers:** one light path (the CPU composite, the CPU
  flicker and creature-shadow modules, the CPU cloud noise, and the frame-skip test are gone), creature
  shadows for every light, and free glyphs that are sent only when they change (#2587).

### Skills' value and marks in smaller integers (type audit), 2026-12-12

- **Tried (audit only, no code):** `Trained { value: u16, marks: u32 }` (`skills.rs`) as `u8`
  and `u16`, from a read-only audit of the bulk types on main `cd4b4c891`.
- **Measured / computed:** `Trained` is 8 B, the `u32` setting its alignment, so a `u8` value
  alone saves nothing (computed). Values run 0 to 999 (`MAX_VALUE`; past 100 weapon benefits are
  level, but some regular skills' curves go on: Music's degrees every 100, Feint's to 200), so
  `u8` cannot hold them. Marks reach `auto_at`, up to 528,000 for melee and armour at value 100
  (`weapon_skills.toml` `[auto_at]`), past `u16`. Both in `u16` would make `Trained` 4 B: at most
  ~0.2 MB in a long run, 1 to 3 trained skills on ~16,000 creatures (computed).
- **Rejected (by the owner) because** marks in `u16` need a coarser unit (every 16 marks as one),
  a retuning of the training curves with remainders for the small gains (an attempt's 1, a hit's
  2), for 0.2 MB at most, and less once #3271's shared blocks stop bulk creatures training. The
  real saving in skills is the container (a `BTreeMap` for 1 to 3 entries, ~1.1 MB computed),
  which goes with #3271 part 3.
- **Later the same day** the owner chose 255 as the top of both, a value and its marks a byte
  each (`Trained { value: u8, marks: u8 }`, 2 B), with the automatic roll cut (#3358): for one
  scale for every skill, not for memory. That PR folded the curves past 255 and put the weapon
  skills' marks on the regular skills' scale by a `worth` curve, so no coarser unit or remainders
  were needed.

### Core memory: the flyweight's small steps (#3271 survey), 2026-12-07

- **Context:** a survey of core's state for the flyweight pattern (strings to ids, shared
  prototype blocks, rare-fields blocks) and smaller allocations, on actors, items, and the rest
  (#3271's measurement comments). On Linux, release, main `7906e28bd`: a 3,872-square surface
  save, where core's state is 49.6 MB (measured), and a 40-floor dungeon, 8.48 MB (measured).
  Nothing was built: every saving below is computed from measured parts. The owner took the
  survey's recommendations; these steps were left out.
- **Chosen instead**, for contrast: the actor flyweight (#3271), the stored squares without their
  `LevelState` shell (#3298), the chunk records (#3299), the terrain memory bitmap (#3269 part 2),
  and exact capacity for the item `Vec`s (#3292, 1.75 MB alone). All ten of the survey's steps
  save about 30.5 MB of the surface's 49.6 MB, or 33.9 MB with the actors' wider cold block
  (computed); the chosen ones take about 27–31 MB of that.
- **Items beyond exact capacity:** items are 3.78 MB of the surface (computed from measured
  parts), and they are already a flyweight: a `Stack` keeps a 2-byte definition id, and 78.5 % of
  surface stacks (42.6 % in the dungeon) equal a fresh `Stack::new` (measured). Exact capacity
  alone saves 1.75 MB (0.33 MB dungeon). The rest, each alone (computed, surface · dungeon):
  - strings to ids (`Affix.id`, the rare name, `ItemPart`'s strings): 0.17 MB · 0.12 MB;
  - shared `parts` (254 different values among 1,018 surface stacks with parts): 0.13 ·
    0.13 MB;
  - a rare-fields block for `Stack` (a 16-byte stack): 1.87 · 0.32 MB, most of it the smaller
    `Vec` buffers that exact capacity already gets.

  With exact capacity in, the three add only about 0.66 MB together on the surface (computed:
  2.41 − 1.75).
- **The loaded memory grid at 2 B a cell instead of 4** (a `TerrainId` with a niche for "none"):
  0.85 MB surface, 0.66 MB dungeon (computed). Superseded by the terrain memory bitmap
  (#3269 part 2), which replaces the grid.
- **The tail, each under 0.6 MB on the surface** (computed): the stored squares' pile maps as
  sorted `Vec`s 0.60 MB; the records' `id` and `name` strings as ids 0.49 MB (0.25 MB once #3298
  drops the stored copy); stored water flow as a sorted `Vec` 0.37 MB; the actor indexes
  (`by_chunk`, `by_level`) as sorted `Vec<ActorId>`s about 0.3 MB (rough: from the actor count).
- **Why not:** each adds code to maintain for a few hundred KB, while the chosen steps take about
  27–31 MB of the 30–34 MB possible.
- **Actors' shared blocks (`Arc`):** the #3271 measurement found no creature ever writes its
  definition blocks today: 16,123 of 16,123 stored-square creatures equal a fresh spawn, and over
  9.2 M creature-turns only the player wrote them (measured). Sharing saves 18–21 % of a bulk
  creature (computed), most of it `Talents`' 80 inline bytes, which the cold block gets without
  an `Arc`. Measured again after the first two steps and not built: "Actors' shared definition
  blocks behind an `Arc`" above.

### The actor store: a `HashMap` and a plain slab, against the sparse set (#3262), 2026-12-07

- **Context:** the run's actors were a `BTreeMap` by id. Three stores were built behind the same
  `Actors` methods and timed against it: a `HashMap` with a fixed Fx hasher (every whole-map
  walk sorted by id), a plain slab (`Vec<Option<Actor>>` by id), and a sparse set (an id-to-place
  `index`, the actors packed). The sparse set shipped; the other two did not.
- **Measured** on Linux, release, the four rotated, 4 processes each, under the measurement
  lock (medians, change against the `BTreeMap`): walk turn `HashMap` −8.9 to −10.7 %, slab −6.4
  to −8.5 %, sparse set −5.1 to −7.4 %; night's rest `HashMap` −11.2 to −16.0 %, slab −16.5 to
  −20.7 %, sparse set −16.1 to −18.9 %; a crowd of 1,008 deer, turn `HashMap` −39.0 %, slab
  −51.6 %, sparse set −49.8 %, rest −32.6 %, −43.6 %, −41.3 %. Peak memory at 3,958 squares:
  `BTreeMap` 5,194 MB, `HashMap` +30 MB, slab +11 MB, sparse set +14 MB.
- **Why not:** the `HashMap` is about 2 to 3 points faster on a walking turn but slower on every
  rest and the crowd, and its whole-map walks sort each time (an unordered-iteration trap if one
  forgets). The plain slab is as fast as the sparse set but keeps a whole dead actor (1,016
  bytes) per id ever used, where the sparse set keeps 4; the owner found that leak unacceptable.

### Sight as bitmaps and line masks; creatures' looks from the player's field of view (#3256), 2026-12-07

- **Context:** the owner asked whether vision could be done with bitmaps: a bit per cell for what
  stops sight, a precomputed mask of the cells on the line to each cell in reach, and a cell seen
  when its mask meets no stopping cell. The same was asked for creatures' looks
  (`World::nearest_in_sight`), and whether the player's field of view could answer "who sees the
  player" if sight is symmetric.
- **Measured first, not built:** `perf record -g` (frame pointers, 1,999 Hz; one profile per
  case) of a walking turn on the surface (`walk`, fresh and after 2,000 squares made) and of the
  `hub` and `vast` rows, on Linux, release, main at 9b190bc85. The player's shadowcasting
  (`seeing::line_of_sight`, `compute_fov` inlined in it) was under 3 % of the samples in
  `World::apply` on every case, and the creatures' line of sight (`LineOfSight::compute`) under
  0.5 % on the surface and about 2 % on `hub`. All of `nearest_in_sight` was under 5 %, and most
  of that was choosing whom to look at and the light on their cells, not the line of sight.
  Bitmaps would save at most those few percent. The turn's cost is light: `lighting::light`,
  bounce, the sun's shadows, and wall faces (33 to 34 % of `apply` on the surface, 33 % on
  `vast`) and, before #3256, the chunk search behind every cell read.
- **Equivalence, not checked by a build:** masks would have to reproduce symmetric
  shadowcasting (`fov.rs`) exactly. An open cell is seen there when its centre's slope is clear of
  every nearer blocking tile, which a fixed mask per cell can state. But a wall is shown when any
  part of it is in the open interval, which a single mask cannot. The game reads both.
- **Why the player's field of view cannot answer creatures' looks:**
  - Line of sight is symmetric between two open cells only. A wall cell is shown without the
    cell behind it seeing back.
  - Smoke breaks it: a viewer in smoke sees nothing; a cell in smoke is hidden but beside the
    viewer.
  - Each eye has its own reach: the player's and the creature's radius differ, and on the surface
    the player's daylight reach adds talents.
  - Seeing also needs light on the target's cell enough for the looker's eye, or the looker's
    darkvision. That is not symmetric: someone in the dark sees someone lit, not the other way.
  - The player's view is found once per turn, but a creature that opens a door changes what the
    others see before the snapshot is found again.
- **Left:** the light step (`perception/lighting.rs`, `light/sun.rs`; bounce light, then part of it, is gone since #3373) is where
  a perception change would pay. #3256 made the cell reads cheap; the reads themselves (several
  per cell per step) remain.

### The surface's arrival: its 9 squares made in parallel (#3209), 2026-12-07

- **Context:** the `arrive` row (an arrival on the surface, its 9 focus squares made at once,
  150 ms native) was feared to need the 9 squares made in parallel, at about 10 ms of terrain
  and 2.5 ms of contents and stamping each.
- **Measured first, not built:** the walk's start (the whole `World::new`, 9 squares made, the
  worker making the ring meanwhile) took 119.7 to 122.5 ms on average and 133 ms at the worst
  (the gate, `bench-turns arrive`, 5 runs of 5 arrivals) on Linux, release: under its 150 ms
  with one thread for the squares. A pool would add threads, their order of finishing, and a
  wait per arrival for nothing the budget asks.
- **Left:** the web makes the 9 in its one thread (about 1.7 × native, design §8.3); and
  `walk-long`'s rest is 8 to 11 % over `walk`'s with no reader of the whole run left, spread
  over the turn: the design's remedy, if O13's budget calls for it, is §7.1's fallback (a stored
  chunk's ordinary creatures out of the actor map).

### The surface's night's rest: forms of the ice's water scan (#3203), 2026-12-07

- **Context:** the `walk` row's dusk-to-dawn rest took about 1,000 ms against its 500 ms budget.
  A sampled profile (gdb, the rest repeated) put half of it in the chunk-by-chunk ice update
  (`ice.rs`, 35 chunks, some 18,000 iced cells, a tick every 100 turns) and most of the rest in
  creatures' looks round reading every actor in focus. Merged: the ice read and written per chunk
  (its columns of the ice map, its own cells, only what changed), `WorldState::in_focus_near` for
  the readers within a reach: 469 to 483 ms against main's 973 to 990 (the gate, 5 runs each).
- **Tried and dropped:** picking the chunk's freezing water out first in the open-water scan,
  through the `froze` set's `iter().any` per cell, in a boxed iterator (790 to 900 ms) and in a
  plain collected one (730 to 830 ms), against 620 to 660 ms for the same work with the focus
  test first. The same idea through a table indexed by terrain id was the fastest (about 560 ms
  at that step) and is what was merged.
- **Measured** on Linux, release, `bench-turns walk` with its rest repeated 12 times, main and
  the branch alternately, 3 runs each; the first four rests' times quoted.
- **Left:** loosening holds and the turn order still build the whole focus set every turn
  (about 15 % of the rest; since #3267 it is kept once a turn, `world/turn/actors/kept.rs`), and
  creatures' own turns (`live`, sight's sky) the rest.

### Chunks inside the level grid (#3028, PR #3066), 2026-12-06

- **Tried:** four ways to hold a chunked world-sized level next to every dense one, for the
  continuous world's storage (`docs/design/continuous-world.md` §3.3). Moving the chunk record
  alone, with main's `Grid`, was within ±2 % on every row; all the cost below was the grid.
  1. Chunks inside `Grid` (a `Store` enum of dense cells or chunks), one test per read, a
     chained `iter`: world turn +12 to +15 %, local area generation +10 %, caves and mines +5 to
     +8 %.
  2. The same with a plain `iter`: world turn +4 to +5 %, generation still +4 to +8 %. Any extra
     branch in `Grid::get` cost generation about 5 %; an unused extra field cost nothing.
  3. An enum of a dense `Grid` and a chunk grid, on the level only (generation keeps `Grid`):
     generation at par, turns +7 to +10 %.
  4. The enum with the chunk reads made cold (a cold fallback): world turn still +9 %.
- **Measured** on Linux, release, a quiet machine, main and the branch alternately: 5 runs of
  `cargo xtask bench-turns hub vast world forest delf long`, 2 of `ascmearc-cli sweep --time
  --seeds 3 --areas 300`.
- **Rejected because** each failed the design's 5 % gate (§8.6). Merged instead: `Grid`
  unchanged, and a `LevelGrid` struct holding a dense `Grid` read first and a boxed chunk map
  reached only on a miss, through a `#[cold]`, out-of-line call (a chunked level's dense grid is
  0 × 0): worst row world turn +3.2 %, generation within the build-to-build noise above.

### Particles: emitters and mask kept by their producers (#2585, PR #2619), 2026-12-03

- **Tried:** producers keep their particle rows and the cell mask between frames behind a "fresh"
  flag, instead of the renderer comparing and cloning the emitter list and the mask every frame
  (the scheme #2563 used for free glyphs).
- **Measured** on caccy (RTX 4080, Linux), release, offscreen 1920x1080, 5 runs each: process CPU
  per frame unchanged within the run-to-run spread in all six scenes (hub 0.639 → 0.616 ms, title
  0.602 → 0.595 ms, ...). The packing step itself fell (title 8.09 → 0.26 µs a frame), and the
  title's client frame went 117 → 104 µs: computed, under 0.1 % of a core.
- **Rejected because** the saving is invisible in process CPU and does not pay for the added
  keep/fresh flags, debug assertions, and the state that goes stale if a producer forgets to mark
  its rows.

### UI console drawn only over its own cells (#2597, PR #2616), 2026-12-03

- **Tried:** draw the UI console as rectangles over only the cells that hold something, with a
  console-shader variant that compiles out light, burn, shape light, wall light, and glint.
- **Measured** on the Mac (Metal), release, 1920x1080, offscreen and in a window, 3 runs each,
  pixels byte-identical: GPU time the same within ~2 % in all six cases (e.g. showcase 0.50–0.56
  ms a frame on both). SwiftShader, whole frame: about 6 % faster in one case (arena default,
  165–172 → 156–161 ms), within noise in the other five.
- **Rejected because** there is no saving on real GPUs and a small one in one software case, for
  +417/−21 lines in the engine, new per-frame state on the renderer, and one more pipeline.

### Animated free glyphs evaluated on the GPU (design for #2533, PR #2534), 2026-12-03

- **Tried (design only):** a generic motion record so free glyphs drift, flicker, and twinkle in
  the free-glyph vertex shader instead of being repainted on the CPU.
- **Measured:** profiling the title on main showed its painting at ~5 % of the main thread; the
  free-glyph quads were the real cost (building ~10 %, upload ~4 %, compose ~3 %).
- **Rejected (by the owner) because** the motion record isn't worth its cost when the quads
  themselves are the expense; cheaper fixes (faster vertex building, a colour-only re-send) were
  to be discussed first. The wave and pulse curves did move to the shader separately (#2543).
