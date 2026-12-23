# Optimizations tried and rejected

The negative log: performance changes built or designed, measured, and not merged, so nobody
tries them again blind. Read it before proposing a performance change; if the idea is here, say
what is different this time. The rules a performance PR follows: `ops/agents/rules.md`
"Performance PRs".

**Adding an entry:** whoever closes a performance PR or issue as not worth it adds one entry,
newest first: what was tried, the numbers and where they were measured, why it was rejected, and
the PR or branch (kept on GitHub). Three to six lines; the PR holds the tables.

## Measurement lessons

- **Per-pass GPU timestamps are not trustworthy** on SwiftShader or Metal (a pass's start can be
  written before earlier passes finish; Metal's went backwards). Only whole-frame times are.
- **Process CPU in a window is the headline**, and it is noisy on a shared machine: keep only
  back-to-back pairs taken while the machine is quiet, and reserve the host.
- **Code-review findings of per-frame copies and compares** have not shown up in process CPU
  (#2585, #2597): profile a real frame before building one.
- **Generation and turn rows swing about 5 % between builds from codegen alone**: the release
  profile's codegen units and thin LTO move inlining with unrelated edits. Seen: one line written
  two ways (+1 to +6 %, #3028); `#[cold]` on a function generation never calls (+5 to +10 %,
  #3072); a new generic method (#3089); an unused new state field (+5 to +7 %, #3205); a turn
  row's +2.8 % instructions with nothing of the change on the profile (#3363). Read a row under
  5 % as noise unless two builds agree; over 5 % on code the row does not run, rebuild once with
  a small change of form; measure a new state field alone; and profile instruction counts before
  calling a turn row's few percent a cost of the new code.
- **On a hot per-cell divide, instruction counts hide latency**: time it (#3565).
- **Measure what a CPU look costs before moving it to the GPU** (#3487).

## Patterns that paid

What merged work taught, with its best evidence (measured; Ir is callgrind's instruction count).

- **Store derived state at its chokepoints, not in a lazy cache**: #3402's worn sum, arena rest
  −13 %, where #3376's lazy cache gave −8.4 % and a walk turn +1.2 %; #3411 −94 % Ir.
- **Work it out once a turn or a run, not per ask**: #3284 a walk turn 2.5 → 2.0 ms; #3429 an
  arena turn −11 %; #3454 a square −26 % Ir.
- **Hoist per row and column, not per cell; restructure, don't write for the vectoriser**: #3430
  a square 12.85 → 5.9 ms; of #3533's −13 %, the vectorised loop is about 1.6 %.
- **Visit only the cells that are read**: #3499 forest light −27 % Ir; #3355 a `delf` turn −23 %;
  #3601 a night's rest in a town −12 %.
- **Index, don't search**: #3265 a walk turn −33 %; #3281 a crowd's turn −50 %.
- **Read saves straight into their types, streamed**: #3282 load −57 %, peak 5.2 GB → 209 MB.
- **Shrink the bulk records**: rare fields in one boxed block, ids interned, hot fields inline
  (#3341 `Actor` 992 → 416 B; #3362 `ChunkRecord` 656 → 136 B).
- **Keep only what can't be remade, and only what is shown**: #3285 save −71 %; #3328 a seen
  bitmap; #3322 only the glyphs drawn, −35 MB.
- **The rules compute only what the rules read; a look is drawing's**: #3493 moved wall-face
  light from the snapshot into the compose pass: the snapshot build −38 % Ir (hub), −36 %
  (depths); a town's night of rest 2.81 → 2.40 s.
- **Draw only when something moves**: #2605 an idle run about 25–49 → 8 ms CPU a second.
- **Divide in floats, not integers, in a shader that covers the screen**: the atlas slot's column and
  row (#3568), −6 to −8 µs of 440 to 680 in five scenes.
- **Looks in shaders from raw facts; a rare look gets a draw of its own** (#3529, #3496).

## Rejected

### Another allocator for the tests (#2632 item 4), 2026-12-23

Not built: preloaded under the tests of combat and skills (824 tests). On Linux, instructions:
jemalloc −1 %, tcmalloc −3 %, CPU time within the noise. What paid was in the content's load, which
nearly every test does once with files of its own: 214 loads of 2,851 are repeats, so keeping more
of them would save little.

### The map's light and what the sky takes of it in one pass (#3887 part 4), 2026-12-23

Branch `light-one-pass`: one fragment function with two targets, +4 lines of code. On Linux,
2560x1440, whole-frame GPU time: −1 to −3 µs in eight scenes, 0 in a wood. The two passes run at
the same time, so leaving the second out saves 0 to 1: what counts is the longest shader. That was
the walk toward the sun, which now ends where no shadow reaches (−8 to −17 µs outdoors).

### Highlights and particles once an instance (#3568 parts 1 and 3), 2026-12-23

Not built: timed by patching the shaders. On Linux, 2560x1440, whole-frame GPU time, noise 1 to 3 µs.
Highlights off: −24 to −32 µs in halls whose every cell shines, −2 in a wood, 0 on the title. About
two thirds of it is painting; the vertex stage is 6 to 10 µs, and a second search along the
edges (what G1 below kept in a table) adds 2. Picking only from the places that catch a light: −3.
No particles at all: −3 to +2 µs in heavy rain and a grass fire, basic and dynamic light.
The blur's Gaussian weights (`bloom.wgsl`, once a tap) without their `exp`: 0 in four scenes.

### The exposure from the frame's 1/16 size in one step (#3887 part 3), 2026-12-23

One reduce step of 8x8 samples and `adapt` over its 920 texels, instead of steps down to 60 texels. On
Linux, 2560x1440, whole-frame GPU time: a glowing hall 412 → 474 µs, in dynamic light 496 → 558. The
mean of an odd-sized screen was 6.8 % off (4 % allowed). Kept: the steps.

### CI: dev builds without LTO or at level 0, and xtask as an artifact (#2632), 2026-12-22

- `CARGO_PROFILE_DEV_LTO: "off"` (PR #3968), both settings on each of two CI machines, wall time:
  core's and the client's tests build 12 to 18 % faster, core's run 16 to 19 % slower. With core's
  tests built once (#3979) that is about 35 s of a pull request's 34 runner minutes (computed): noise.
- `CARGO_PROFILE_DEV_OPT_LEVEL: 0` for the other crates' tests (PR #3990): on one machine 365 to
  133 s to build, 88 to 190 s to run; in two whole CI runs no gain against main's.
- xtask and the game built in one job for the docs, wiki, and smoke steps: those steps take about
  100 s in all after the build, and the jobs that ran them would wait for it.

### Dev build settings for ascmearc-simulation, and mapgen as a crate (#2632), 2026-12-22

On Linux, CPU seconds, with line tables only: the library 580 to 650, its tests 1,122 to 1,189 to
build and 2,452 to 2,801 to run. `lto = "off"`: 475 to 487, 814, and 2,924, so a filtered run gains
about 480 and the full suite comes out even. 64 codegen units: the library 642. `opt-level = 0`: the
tests build in 177 but run 1.9 to 2.9 times slower. `opt-level = 2`: 1,316 and 2,225 for the tests.
mapgen as a crate (not built): 3 % of core's generated code, and it needs `content` (57 %) below it.

### The title screen's wash on the GPU (#3487, branch `title-wash-gpu-3487`), 2026-12-16

The wash at rest once per layout plus a title branch in `compose_light.wgsl` (+315 lines). On
Linux, 1920x1080: 0.383 to 0.405 ms a frame either way, slightly worse. The CPU lines the issue
counted were the dabs, which stay on the CPU. Kept: the CPU wash at 10 Hz.

### The wall edges from one mask read (#3523, branch `wall-edges-filtered`), 2026-12-16

An 8-bit open-and-in-sight mask in the solid field's alpha, one `textureLoad` a pixel, instead
of the per-pixel 8-neighbour loop. On Linux NVIDIA, 2560x1440: hub and title within the spread,
rain and glow about 2 % faster. Not worth a second path and the mask's state. Kept: the loop.

### The GPU audit's G1 and G3, 2026-12-16

G1, the highlights' placement table once for each glyph (+170 lines): no gain outside the
spread. G3, one point-light walk for both the light and the air: slower in dynamic light (hub
0.422 → 0.450 ms; the per-light `exp` fade costs more than the second walk saves).

### The field-level blend by plain i32 division (PR #3565), 2026-12-16

`t / weight` instead of the exact reciprocal in `mapgen/local/fields.rs`: output identical,
+0.92 % time over 899 squares on Linux, while instructions moved +0.016 %. The cost is divide
latency.

### The painted highlights inside the console's fragment shader (#3419, PR #3496), 2026-12-15

Three forms inside the console's fragment shader (spots searched per pixel; found by a pass into
a texture; shiny cells marked in a byte already loaded): each slowed **every** frame by 0.08 to
0.1 ms on Linux, a quarter of the frame, however few cells shone; with the branch dead the time
was main's. A shader that covers the screen takes no branch that is seldom taken. Kept: the
highlights as a draw of their own over the shiny cells (`rendering.md`).

### The sun's march with the heights copied to an array first (#3492), 2026-12-15

Kept: the march over only the cells in sight and the ring beside them, reading heights as it
goes. Copying the heights into an area array first cost more than the direct reads (forest
4,618 M against 4,385 M Ir).

### Actors' shared definition blocks behind an `Arc` (#3271 part 3), 2026-12-13

Computed from measured parts: about 2 MB of a 15 MB surface state (140 B a creature), for an
`Arc`, a sharing pass at spawn and load, and copy on write. Boxed slices unshared save less but
need none of it. Worth it only if creature counts grow several times.

### The sun's and the moons' shade stored on the current level (#3398, branch `fshade`), 2026-12-13

A bit per cell kept by the terrain's writers and re-marched whenever a body's shadow line
changed: dense rows' walk −9 to −18 % Ir, but world rows +19 to +267 %, because the march changes
often on the overworld and the surface. Making it pay would need a lazy per-block cache.

### Metal's fixed GPU memory, and two drawables instead of three (#3290), 2026-12-12

On Mac about 11 MB of the fixed memory is ours; Metal's drawing pool (about 85 MB, the first
render encoder), its copy pool (56.5 MB, any `write_buffer`), and about 2.2 MB a command buffer
(wgpu-core gives each render pass its own; a frame has about 16) are the rest. A frame latency
of 1 (two drawables) saved one drawable's memory only, and risks lost frames on slower GPUs or
120 Hz displays. No copies a frame (mapped buffers) saves nothing: wgpu copies once itself as it
makes the device, so the copy pool is there without ours (16 bare passes a frame held 237 MB with
no copy of ours, 239 MB with one each frame; measured 2026-12-22).

### Creatures on a task skip their full look (#3272 first draft), 2026-12-12

Measured: the whole look is 1.9 % of a `walk` turn and 2.8 % of a `delf` turn; hearing was
50.8 %. Rejected by the owner (2026-12-12) for a change in play and a new tuning number; hearing
was fixed instead, by the one skip that paid (no heed to the calm sounds of those not hostile,
about 22 % of `delf`, computed). Rejected beside it: a hunter skipping its target's or every
noise (0.2 and 1.6 %, computed, each a new field in `Mind`), and wildlife not listening (little
past the first, and it would stop wildlife's missed checks training the player's Sneak).

### The worn sum kept lazily, keyed by a copy of the equipment (PR #3376), 2026-12-12

Rests −7 to −8 %, a walk turn +1.2 %. Rejected by the owner for its caching rules (a key copied
from the equipment, dropped by every mutable borrow). Built instead: `Inventory` with private
state whose few changing methods keep the sum (`items.md`), the pattern under "Patterns that paid".

### The GPU visual light, a slice at a time (#2544), 2026-12-12

Each slice measured "no CPU saving" while any other piece still made the light on the CPU, and
each left two light paths. The owner had it built in one PR with the CPU path deleted
(2026-12-12): a migration is judged whole (`ops/agents/rules.md` "A migration lands in one PR").

### Skills' value and marks in smaller integers, 2026-12-12

`u16` marks needed a coarser unit and retuned curves for at most 0.2 MB. Rejected by the owner;
later the same day the owner chose a byte for each, for one scale for every skill, not memory
(#3358).

### Core memory: the flyweight's small steps (#3271 survey), 2026-12-07

Computed from measured parts: strings to ids, shared item `parts`, a rare-fields block for
`Stack`, and the pile maps, names, flow, and actor indexes as sorted `Vec`s each save under
0.6 MB of a 49.6 MB surface. The chosen steps (actor flyweight, stored squares, chunk records,
the memory bitmap, exact capacity) took 27–31 MB of the 30–34 MB possible.

### The actor store as a `HashMap` or a plain slab (#3262), 2026-12-07

Against the shipped sparse set: the `HashMap` is 2 to 3 points faster a walking turn but slower
on every rest and the crowd, and its whole-map walks must sort (an unordered-iteration trap). The
plain slab is as fast but keeps a whole dead actor per id ever used; the owner found that leak
unacceptable.

### Sight as bitmaps and line masks (#3256), 2026-12-07

Measured first: the player's shadowcasting is under 3 % of `World::apply`, creatures' line of
sight under 2 %. Masks also cannot state "a wall is shown when any part is in the open interval".
The player's view cannot answer creatures' looks: walls, smoke, each eye's reach, and light are
not symmetric. The turn's cost is the light step.

### The surface's arrival: its 9 squares made in parallel (#3209), 2026-12-07

Measured first: the arrival took 120 to 133 ms on Linux with one thread, under its 150 ms budget.
A pool would add threads and their finishing order for nothing the budget asks.

### The surface's night's rest: forms of the ice's water scan (#3203), 2026-12-07

Picking the freezing water out first through a set's `iter().any` per cell (boxed or collected
iterator) was slower than the focus test first; a table indexed by terrain id was fastest and
merged.

### Chunks inside the level grid (#3028, PR #3066), 2026-12-06

Chunks inside `Grid` (any extra branch in `Grid::get` cost generation about 5 %), or an enum of
dense and chunked grids: each failed the 5 % gate. Merged instead: `LevelGrid`, a dense `Grid`
read first and a chunk map reached only on a miss through a `#[cold]` out-of-line call.

### Particles: emitters and mask kept by their producers (#2585, PR #2619), 2026-12-03

Process CPU a frame unchanged within the spread on Linux in six scenes; the packing step's own
saving is under 0.1 % of a core. Not worth the fresh flags and state that goes stale if a
producer forgets to mark its rows.

### UI console drawn only over its own cells (#2597, PR #2616), 2026-12-03

GPU time the same within ~2 % on Metal; about 6 % faster in one SwiftShader case. Not worth
+417 lines, new per-frame state, and one more pipeline.

### Animated free glyphs evaluated on the GPU (design for #2533, PR #2534), 2026-12-03

The title's painting was ~5 % of the main thread; the free-glyph quads themselves were the cost.
Rejected by the owner; the wave and pulse curves moved to the shader separately.
