# Performance budgets

Proposed budgets, to be confirmed on reference hardware: 60 fps at 1440p on an integrated GPU;
turn processing at most 5 ms in the hub and 16 ms in the vast level.

## Methodology

- **Turn time**: `cargo xtask bench-turns` (release build). Scripted walk of 400 turns per level
  through `ascmearc-core` only (no rendering); each `World::apply` that takes a turn is timed. The
  verdict compares the **max** turn time with the budget; the command fails when over budget.
  After the walk it skips (dev `skip`) to 18:00 and times one `rest:dawn`: 7200 six-second turns
  through the normal pipeline unless a creature interrupts it (budget 500 ms).
- **Frame time**: `cargo xtask bench-frames [WxH]` (release build, default `2560x1440`, scale 1).
  Runs the game offscreen (a capture has no window: the engine's headless loop waits for no
  display, only for the GPU's previous frame, so it runs at most one frame ahead of it, #3295)
  with
  `ASCMEARC_DRAW_EVERY_FRAME=1` (a capture's run otherwise draws only the captured frame) and
  `--capture-after-frames` 10 and 2010, 5 runs each, takes the best run of each, and divides the
  wall-clock difference by 2000. Startup, asset loading and the screenshot cancel out. The
  command fails if a level exceeds 1000/60 ms.
- Caveats: this is offscreen rendering with no presentation or vsync, so it is a throughput proxy
  for CPU frame cost plus submitted GPU work, not a measured on-screen frame rate. Since #3295 one
  frame can be in flight while the next is made, as with a window's swap chain, so the CPU's
  and the GPU's work overlap but neither runs ahead (before, frames piled up on the GPU and a
  GPU-bound machine was under-reported). The 1440p integrated-GPU
  claim can only be confirmed on such hardware.

## Results

Machine: Apple M5 Pro (integrated GPU, Metal), macOS 26.6.2, release profile, 2026-10-17, measured
on `main` with lighting (#39), effects (#37), procgen (#40) and the status line (#41) merged.

| Measurement | Hub | Vast | Depths | Budget |
|---|---|---|---|---|
| Turn time, avg | 0.020 ms | 0.051 ms | 0.007 ms | |
| Turn time, max (400 turns) | 0.042 ms | 0.123 ms | 0.016 ms | 5 ms / 16 ms / 5 ms |
| Rest dusk to dawn, 7200 turns (2026-10-17, game clock #52) | 121 ms | 17 ms | 50 ms | 500 ms |
| Rest dusk to dawn, 7200 turns (2026-10-18, speed #75 and hearing #78; 232 / 53 / 82 ms without hearing) | 249 ms | 57 ms | 81 ms | 500 ms |
| Turn time, max (400 turns; 2026-10-18, creature AI #77, after objects #98) | 0.129 ms | 0.293 ms | 0.026 ms | 5 ms / 16 ms / 5 ms |
| Rest dusk to dawn, 7200 turns (2026-10-18, creature AI #77; the depths rest is cut short by an attack) | 269 ms | 66 ms | n/a | 500 ms |
| Frame time, 2560x1440 | 0.89 ms (about 1120 fps) | 0.89 ms (about 1120 fps) | n/a | 16.7 ms |
| Frame time, 1280x720 | 0.79 ms | 0.84 ms | n/a | 16.7 ms |

Moonlight (#82, 2026-10-18, same machine): the courtyard and a forest area at midnight under the
full moon (moon shadows instead of sun shadows) take at most 0.19 ms and 0.16 ms a turn; a rest
from dusk to dawn under the full moon in the forest area, with deer in view range so that every
turn is perceived, takes 218 ms (500 ms budget).

A rest perceives after every turn while a creature is within the view range plus one; farther
away, turns pass in batches between perceptions (no creature can come into view in them), which is
why the vast level rests fastest.

Creature AI (#77) is measured in the arena too, where a dozen creatures see, aim, and attack every
turn: 0.088 ms a turn on average, 0.202 ms at most (budget 5 ms). Its worst rest is a night in the
kobolds' camp behind a closed door while the fight in the pit goes on unseen and unheard, every
turn perceived because the fighters are within the view range: 353 ms for 7200 turns (budget
500 ms; the `fight` row of `bench-turns`). Creature sight is the costly part; it is computed only
for cells where a hostile stands, nearest first, with line of sight only out to that distance,
darkvision before light, and (until #3373 removed it) bounce light only when the rest of the light fell short (before
those, the same rest took about 1 s).

Full population (#326, 2026-10-25, same machine under load from other builds, load average
4 to 6): the `delf` row is a generated 120×60 cave floor of a fixture branch of danger 8 laid
down at its full population (80 creatures, the ceiling of the campaign design's §9.3), the
player with hit points enough to walk among them. Its turns take 0.59 ms on average and 1.36 ms
at most (budget 16 ms, the vast level's), so the ceiling of 80 stays. A night's rest there took
about 7.7 s for 7200 six-second turns (the hub's and the vast level's took 0.53 s and 0.59 s in
the same run): with 80 creatures some are always within the view range, so every turn was
perceived, and all 80 acted every turn (about 1 ms a turn, as the walk's).

Coarse turns while resting (#349, 2026-10-25, same machine, load average 6 to 7): far creatures
take their turns in strides of up to 20 steps while the player rests (`world/turn/stride.rs`;
`docs/dev/creatures.md` "Coarse turns while the player rests"), busy ones far away at 20 times the price, and a rest's turn
past the out-of-view stretch is looked at by the rules of sight for the watched creatures' cells
alone instead of a whole perception when nothing but movement happened. With them, and with
three changes that make every turn cheaper (`Actor::talent_mods` borrows a shared empty
`TalentMods` for an actor without talents instead of building one, a creature with nothing to
live through skips working out its healing paces in `World::live`, and a step away from beside
creatures checks adjacency before free-blow talents), the `delf` row's rest is judged again:
210 ms for 4962 turns (eight rests, each but the first cut short by a cave beetle wandering into
view; about 300 ms a night at that pace), against 7.7 s. The same run's other rests: hub 88 ms,
vast 60 ms, depths 52 ms, courtyard 94 ms, overworld 41 ms, forest 48 ms, the moonlit courtyard
and forest 92 ms and 46 ms, the arena fight 64 ms. Counted in instructions (`/usr/bin/time -l`,
which load does not skew), the `delf` rest went from about 123 billion to about 5 billion; a
profile of what is left shows ordinary creature turns near the player, `World::live` for every
actor at every moment the clock stops, and the rest's sight checks, in about equal parts.

Panoplies (#486, 2026-10-27, same machine): the `panop` row is the same 120×60 cave floor at
danger 40 whose population is `animated_panoply` alone, at full population: creatures that wear
and wield up to ten things each, whose magic every rule reads through `Mods::worn` (the animated
objects design's open performance risk, §12). Its turns take 1.0 ms on average and 2.2 ms at
most (budget 16 ms; `delf` 0.4 ms and 1.2 ms in the same run), so `Mods::worn` stays uncached.
Its rest is cut short at once (the panoplies see the player), so the row times the walk only.

Spell circles (#779, 2026-11-01, same machine): `bench-frames` has two more rows, `circle`, a
hall of 48 peaceful kobolds each buffed, hexed, or both and the player with a buffs' and a
hexes' circle, fifty circles in view (then `xtask/src/bench_circles.rs`, the design's stress case,
docs/design/buff-circles.md §10.3), and `c-off`, the same hall with the Spell circles switch off;
their difference is the circles' own cost, printed after the table and not judged (it is the
difference of two best-of-five runs, whose noise is of the budget's size).

| Measurement | hub | vast | circle | c-off | fifty circles |
|---|---|---|---|---|---|
| Frame time, 2560x1440 | 0.893 ms | 0.902 ms | 0.990 ms | 0.940 ms | 0.050 ms (budget 0.2 ms) |
| Frame time, 2560x1440, an earlier run | 0.901 ms | 0.901 ms | 0.986 ms | 0.944 ms | 0.042 ms |
| Frame time, 1280x720 | | | 0.888 ms | 0.782 ms | 0.106 ms |

The circles' CPU part is an `O(circles)` loop a frame plus one mesh of a quad each; the GPU part
is one draw of fifty small quads. Within the budget at both sizes.

After #786 (the per-cell masks, crowding, backdrop, halo, tidal lock, and pulse; 2026-11-01,
same machine, runs alternated with main's): fifty circles cost 0.080 and 0.081 ms at 2560x1440
against main's 0.056 and 0.053 (budget 0.2 ms). A single pair can mislead: one run of main
printed -0.115 ms. The runes' masks and crowding are worked out on the CPU (`O(circles²)`, with
far pairs skipped at once), so the shader reads one byte a rune. A first cut that masked every
rune in the shader (twenty texel loads a pixel) and changed the material's uniform every frame
cost 0.30 ms.

After C5 (#786: no backdrop, the rings' glow, glints, the circled glyphs' glow and glints in a
second pass over the free glyphs; 2026-11-02, an M5 Pro): fifty circles cost 0.084 ms at
2560x1440, as C4's 0.080 within the noise (budget 0.2 ms). The runes were then dropped (the
owner, #797): the shader does strictly less per pixel (no rune loop, no atlas taps but the
glyph's) and the CPU no masks or crowding. Two runs after it on the same machine under a load
average of 20 to 30 (other builds) printed 0.247 and 0.225 ms, with the hub row itself swinging
from 0.97 to 1.54 ms: not a measurement; rerun on an idle machine.

The spell circles were taken off buffs and hexes (#2173): the same hall now draws the spell glow
alone, the glyphs' halo and glints with the circle renderer's lines off, in quads a cell height
square instead of the circles' extent. The rows are `glow` and `g-off` (the Spell glow switch),
the fixture `xtask/src/bench_glow.rs`; the shader does strictly less per pixel (no rings, no
polygon). Not re-measured in that PR.

Visual light skip (#785, 2026-11-02, same machine, load average 8 to 49 from other builds):
`lighting::update` skips a frame whose composite would repeat the last (docs/dev/rendering.md).
`bench-frames` has a `steady` row, the hub with the Flicker switch off. `lighting::update` alone,
mean of frames 11 to 2010, timed with a temporary `Instant` (not committed), median of three runs:

| `lighting::update` | hub | steady | vast | courtyard | depths |
|---|---|---|---|---|---|
| before, 2560x1440 | 0.051 ms | 0.058 ms | 0.057 ms | 0.054 ms | 0.047 ms |
| after, 2560x1440 | 0.051 ms | 0.0002 ms | 0.060 ms | 0.056 ms | 0.049 ms |
| before, 1280x720 | 0.017 ms | 0.019 ms | 0.017 ms | 0.021 ms | 0.014 ms |
| after, 1280x720 | 0.018 ms | 0.0001 ms | 0.019 ms | 0.021 ms | 0.015 ms |

With flicker on, every scene has a torch or lava in view and composites every frame as before;
with it off (or under `--freeze-time`, or idle) the composite and the upload are skipped. Whole
frames (`bench-frames`, two alternated rounds, best of five each) moved within their noise:
`steady` 0.895/0.961 ms before, 0.990/0.942 ms after at 2560x1440, 0.786/0.776 ms and
0.788/0.792 ms at 1280x720.

Frame time is nearly identical across levels and resolutions, which means the loop is CPU or
submission bound on this machine; the offscreen run at the default 60 Hz pacing is bounded by the
sleep granularity, not by rendering. All budgets are met with a large margin. Before lighting and
effects landed the same measurement gave 0.48 ms per frame; the cost roughly doubled. Re-measure on
a real Windows/Linux integrated GPU before confirming the budgets in the spec.

Ranger and companion (#923, 2026-11-03, Apple M5 Pro (Darwin 25.6), a release build, other builds running, one run each): `bench-turns` has a `d-pet` row, the `delf` floor with the `world` scenario's kind of character, a human ranger of a high level (`xp:300000` and the level-ups, so the companion's grade is high too and the walk is not cut short by the cave's creatures) and their starting beast beside them, an ally in every turn of the floor (`PET_SCENARIO`). Its turns took 0.96 ms on average and 1.65 ms at most (budget 16 ms), against `delf`'s 0.63 ms and 1.40 ms in the same run, so the companion adds about 0.3 ms a turn. Its rest was cut short at once (18 turns: the cave's creatures see the player), so the row times the walk; a rest with a companion among far-off creatures is not measured. The first run of the session, while a build was compiling, was slower throughout (`delf` 1.10 ms on average and 7.5 ms at most, and `f-moon` a single 7.4 ms turn over its 5 ms budget); the two runs after it were clean (`f-moon` 0.57 ms at most), so that was load, not a regression. No budget failed in a clean run.

A long run, and the kept talent sum (#1495, #1507, 2026-11-14, Apple M5 Pro (Darwin 25.6), release builds of `main` and the branch, each run twice, the two binaries alternated; other agents' builds kept the load average at 26 to 57, so the maxima are noise and the averages are what to read). `bench-turns` has two rows for a long run: `l-1`, the deepest floor of a 40-floor cave branch (120×60, danger 8, about 75 creatures) walked fresh, and `long`, the same floor after visiting the other 39 first (`World::dev_travel`, untimed), so the run holds some 3,000 actors. The player of `long` has the levels its discoveries brought, so the two walks are not the same; `main` against the branch on one row is the comparison. Average turn in ms, `main` / the branch, the two runs each:

| row | `main` | branch |
|---|---|---|
| hub | 0.160, 0.130 | 0.049, 0.067 |
| arena | 0.335, 0.288 | 0.136, 0.215 |
| delf | 2.52, 2.43 | 1.83, 2.76 |
| d-pet | 3.30, 3.34 | 1.62, 2.56 |
| panop | 1.61, 1.55 | 1.05, 1.81 |
| l-1 | 1.80, 1.81 | 1.23, 2.17 |
| long | 12.09, 11.91 | 2.73, 4.02 |

The hub's night's rest went from 206 and 212 ms to 22 and 30 ms, `d-pet`'s from 80 to 24 and 43 ms: the player's talents were summed on every read (some 300 a turn), now once until they change (`Talents::mods_cached`, docs/dev/progression.md "The kept sum"). Measured alone (the first step, before the level index), the kept sum took `long` from about 12 ms to 8.2 and 8.4 ms. The level index (`Actors::on_level`, docs/dev/creatures.md) took it the rest of the way: `long` is now within twice `l-1` (its player's levels make the rest), where `main` was 6.6 times; `main`'s `long` was over its 16 ms budget at its maximum in both runs, the branch's never. A profile of `long` on `main` had the whole-map scans (B-tree iteration and the level ids' string compares) at the top; on the branch what is left at the top walks the floor's own actors (`step_up`, `hearers`).

Lazy line of sight to noises (#1723, 2026-11-15, Apple M5 Pro (Darwin 25.6), release builds of `main` and the branch alternated, load average about 4.5). A creature that hears something now sweeps its line of sight only out to the noise it checks, widening it only for a farther one, and not at all for a noise beyond its sight or from an actor it does not see (`ai.rs::noise_to_look_into`, as `nearest_in_sight` already did). `bench-turns fight delf`, `main` / the branch, two runs each: `delf` 1.652, 1.649 / 1.609, 1.601 ms a turn on average (2.70, 2.73 / 2.63, 2.65 ms at most); the `fight` rest 16.3, 16.5 / 17.1, 17.6 ms, and in three more alternated runs 16.7, 16.5, 16.8 / 16.8, 16.7, 16.7 ms. About 3 % off `delf`'s turns; the rest is unchanged within its noise. The answers are the same.

The switch to the engine (#2227, 2026-12-01, Apple M5 Pro on Metal, release). `bench-frames`
now runs the game on `ascmearc-engine`, with every frame drawn (`ASCMEARC_DRAW_EVERY_FRAME=1`).
With the bloom of #2255 (load average 6 to 14): hub 1.411 ms, steady 1.405, vast 1.410, glow
1.437, g-off 1.427, bound by the GPU and by bloom (0.52 ms with the Glow setting off, 0.46 ms at
1280x720, and 0.131 ms (hub) or 0.018 ms (steady) of client and uploads when nothing is drawn).
With the cheaper bloom of #2259 (the wide halo at a quarter of the size, paired taps; load
average 10 to 20, two runs): hub 0.818, 0.764 ms, steady 0.872, 0.753, vast 0.815, 0.750, glow
0.849, 0.821, g-off 0.782, 0.763, where the Bevy host had 0.977, 0.950, 0.977, 1.041, and 1.016
(#2227's step 0): the engine's frame is now the cheaper (`docs/dev/client.md` "The crates").

Particles (#2268, 2026-12-01, Apple M5 Pro, Metal): the engine's particle pipeline alone, with
`cargo test -p ascmearc-engine --all-features -- --ignored --nocapture particle_stress`
(`renderer/particle_tests.rs`): 1920x1080 offscreen at four samples a pixel, 160 by 45 cells of
12 by 24 pixels, every glyph all ink (the worst there is for fill), a field over the whole view,
sixty frames and one readback. Not yet measured on lavapipe or in a browser, so
`assets/data/particles/limits.toml` keeps its provisional numbers.

| Frame | Instances | ms a frame |
|---|---|---|
| no particles | 0 | 0.34 |
| 100 000 live, `scale` 0.25 | 108 000 | 0.61 |
| 100 000 live, `scale` 1 | 108 000 | 3.17 |
| 1 000 000 live, `scale` 0.25 | 1 008 000 | 7.18 |
| 1 000 000 live, `scale` 1 | 1 008 000 | 43.33 |
| the medium budget: 2 000 000 instances, `fill` 4.0 (28 800 live, cell-sized) | 2 001 600 | 2.08 |
| 2 000 000 instances, none alive | 2 001 600 | 2.27 |

An instance of no live particle costs about a nanosecond (four vertex runs that end after a
mask read and three hashes); what costs is fill, as the design said: a million cell-sized
particles cover the view 139 times over. The last two rows are within the noise of each other.

The client on that pipeline (#2268, 2026-12-01, the same machine, release): the game's particles
are the engine's, and the client sends rows only when they change. `bench-frames` has a `rain`
row, the forest in heavy rain (three fields). The whole frame, the build before and the build
after run in turn (best of five each, 2560x1440, every frame drawn), in ms a frame: hub 0.797
and 0.801, rain 0.800 and 0.805, the water garden 0.805 and 0.805, the effects room 0.801 and
0.801: the frame is bound by the GPU and by bloom, and the particles are within its noise
either way. `Client::frame` alone in that rain, 600 frames with time running (a temporary
test): 0.014 ms a frame before, with 66 quads (25 489 bytes) of free glyphs built, lit, and
uploaded every frame; 0.001 ms after, and nothing uploaded: no row, no mask, no quad
(`client.rs::the_particles_cross_once_and_time_alone_sends_none_again` holds that). The scene
is small on the CPU because the forest's player sees some sixty cells of rain; the old path's
cost grew with what is in sight, up to its cap of 3000 particles (1.15 MB a frame).
A field walks every cell of its rectangle on the GPU each frame, alive or not, at about a
nanosecond an instance: over the whole grid and its margin at 2560x1440 the three fields were
some 120 000 instances and 0.09 ms a frame (rain 0.91 ms against 0.82). So a field's rectangle
is what is in sight (`ui/particle_mask.rs::Mask::sight`), and the rain costs what is seen of
it.

The headless loop paced (#3295, 2026-12-08, release). Each turn now submits what its frame
uploaded, drawn or not, and waits for the turn before's work: before, frames piled up on the GPU
with every frame drawn, and a run that drew only its capture kept every frame's uploads. Measured
with `/usr/bin/time -l` on the Mac (M5 Pro, Metal), 2000 frames at 1280x720, before and after:
the title scene with every frame drawn 1189 MB resident and 5357 MB peak footprint, after 161 MB
and 451 MB; the hub drawing only its capture 305 MB and 523 MB, after 138 MB and 347 MB. The
existing rows barely move: on Linux (RTX 4080, Vulkan, under the measurement lock), main and the
branch alternated, best of five each, two rounds, 2560x1440, the hub 0.503 and 0.501 ms before
against 0.522 and 0.515 after, vast 0.503/0.508 against 0.523/0.515, glow 0.729/0.737 against
0.736/0.740; steady, g-off, rain, fire, and f-off moved by less than 0.035 ms either way,
within their rounds' spread. The hub and vast are about 3 % slower in both rounds: the cost of
no longer running ahead of the GPU.

`bench-frames`' `title` row (#3295; the title scene behind the main menu, some 15,000 painted
dabs): on Linux 0.297 ms a frame at 1280x720 and 0.623 ms at 2560x1440 (measured, load under 2).
What bounds it differs by machine:

| 2560x1440, ms a frame | Linux, RTX 4080 | Mac, M5 Pro |
|---|---|---|
| every frame drawn, the defaults (4× multisampling, glow) | 0.60 (CPU 0.44) | 2.13 |
| multisampling off | 0.54 | 2.01 |
| glow off | 0.49 | 1.90 |
| both off | 0.41 | 1.82 |
| drawn not at all: the client and its uploads | 0.18 | 0.16 |

Measured as `bench-frames` measures (best of five, the 2010-frame run less the 10-frame one;
the CPU is the process's user and system time); on the Mac at a load of 6 to 8, on Linux at 5
to 11 (other agents' builds). At 1280x720 the same order: Linux 0.29, 0.29, 0.18, 0.18, 0.10; the Mac 0.82, 0.76, 0.71,
0.63, 0.13. On the Mac the frame is the GPU's: the main thread spends 65 to 70 % of its time in
wgpu's fence wait (`sample`, 8 s of each size), and the frame grows with the pixels (2.6 times
for 4 times the pixels); bloom is 0.1 to 0.2 ms of it, multisampling 0.06 to 0.11 ms, and the
rest is the scene pass's fill (the dabs over the sky), the frost, and the composite, which this
cannot tell apart. On Linux the frame is the CPU's: at 1280x720 its CPU time equals its wall
time, and `perf` (frame pointers, 3000 frames) puts a third of it in the game (the client's
frame 26 % at 720 and 36 % at 1440, inclusive: the dabs' `title_scene::present`, the free glyphs'
instances, the particles' rows compared), a quarter in libc (its symbols unresolved), and a fifth in NVIDIA's
driver; `Renderer::draw`, the commands recorded, is 18 % and 12 %. Presenting is not in any of
it: a capture has no surface.
