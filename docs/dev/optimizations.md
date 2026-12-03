# Optimizations tried and rejected

A log of performance changes that were built or designed, measured, and not merged, with the
numbers and the reason. Read it before proposing a performance change: if the idea is here,
say what is different this time. The rules a performance PR follows are in
`ops/agents/rules.md` "Performance PRs".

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

## Rejected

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
