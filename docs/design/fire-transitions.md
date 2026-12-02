# Fire transitions: the death scene's burn, finer than a cell, on fire in the game

Design for #2463. Draft: merging the PR approves it.

## 0. What was asked, and what already exists

The owner, 2026-12-02, in short: reuse the death scene's burn mask for fire in the game (grass,
forest, webs, anything that burns). Core keeps the fire and its rules exactly as they are. Each
turn the client feeds what the player perceives into a burn field, and the GPU plays the change
toward the new state with the slow-burn shader, so the picture catches up with the game a little
behind it. It is display only: no rule reads the GPU. The mask draws only the transition while a
cell burns (the front creeping through the cell, the scorch ahead of it, the flames, the
cooling). The burning, charred, and burnt-out looks already in data stay the truth: the mask takes
its colours from them and hands back to them, and a cell whose fire is out leaves the field and is
drawn as today. A cell that cannot burn but stands next to fire may go only as far as soot (a
"furthest stage" per cell).

**No design covers this yet.** `docs/design/` has two neighbours, and this extends both rather
than duplicating either:

- `death-scene.md` (#2391; the mask itself #2400, #2421): the burn mask, built for the death
  scene only. This design gives that same mask (`Frame::burn`, `burn.wgsl`) a second use; it does
  not add a second burn shader.
- `fx-eye-candy.md` 4.7 **Embers** (#2353, `ui/embers.rs`): a *fire spell's* afterglow on the
  cells it burnt, for about two seconds. It stays as it is. This design is about *terrain* fire
  (#1756), which embers never touch: `ui/embers.rs` skips cells of fire.

## 1. What exists today

### Core: the fire and its rules (`docs/dev/fire.md`)

- **The rule** is `crates/ascmearc-core/src/world/levels/fire.rs`. A terrain that burns has a
  `burn` table in its data file (`burns`, `spreads`, `burning`, `leaves`; documented in
  `assets/data/terrain/README.toml`). What every burning cell shares is
  `assets/data/rules/fire.toml` (`damage_type`, `harm`, `avoid`).
- **Burnable terrain**, with `burns`/`spreads` in game seconds (a normal turn is 6 s,
  `spec/08-architecture.md`): dry grass 12/6, tall grass 18/6, grass, flowers, buttercups,
  bluebells 24/12, forest floor 30/18, bush 36/12, tree 120/24, pine 90/18, dead tree 60/12, web
  12/6, doors, gates, fences, and furniture 36–90/12–30. So a grass front moves about a cell every
  two turns, dry grass a cell a turn.
- **What a cell is while it burns**: one of six burning terrains, `burning_grass`, `burning_bush`,
  `burning_tree`, `burning_wood`, `burning_doorway`, `burning_web`
  (`assets/data/terrain/461-…466-*.toml`). All share `fg = #ffb050`, `bg = #2a0c04`, `glow = 0.5`,
  a `haze`, a light from `assets/data/lights.toml` (`burning_grass`, `burning_wood`,
  `burning_web`), an ember particle kind, and `flames = "blaze"`.
- **What it leaves**: `scorched_earth` (`595`: `fg #6a5e50`, `bg #14100c`), `burnt_tree` (`655`),
  or the ground under a feature (webs, furniture, doors: `LevelState::ground_at`).
- **State**: `LevelState::burning: BTreeMap<Pos, Blaze>`, where `Blaze` is `{ from, lit, spread }`
  (the terrain that caught, when it caught, whether it has spread), and `LevelState::burn_due`, one
  event a cell. `World::set_alight` turns the cell its `burning` terrain at once.
- **How turns advance it**: `World::fires_burn`, at the end of every turn on the current level,
  takes the events due by now, earliest first, each at its own game time: a cell spreads at
  `lit + spreads` (its burnable neighbours catch at that very moment, so their `lit` is exact), and
  burns out at `lit + burns` (`fire_out`: `leaves`, or the ground). A rest or a long action runs
  many events in one turn; a level left behind catches up on return.
- **Lit by** `World::ignite` (every fire area, through `sear.rs`) and `World::catch_fire`
  (`spell_type.rs::lay_fire`); **put out by** `World::douse_fires` (Gale).
- **Char** (`crates/ascmearc-core/src/scorch.rs`) is a stain like blood, which no rule reads:
  fire *spells* and fire blows leave it, from soot to charred, in the fire damage type's
  `char = { light = "#3a2a1e", heavy = "#0c0a08" }` (`assets/data/damage_types.toml`). **Ground
  fire leaves no char today**: `fire.rs` never touches `scorch`.

### Perception

`crates/ascmearc-core/src/perception/` passes a cell's terrain (`CellView::Visible(t)` or
`Remembered(t)`, `seen.rs`), so a burning cell is just its burning terrain. **Nothing of the
`Blaze` reaches the client**: not when the cell caught, not what it was. Char is seen and
remembered like blood (`scorch`, `scorch_memory`).

### The client, drawing fire today

- The cell is drawn as its burning terrain: its glyph and colours, the `glow` byte (bloom), and
  `haze` (heat haze in `console.wgsl`).
- **Standing flames** (`crates/ascmearc/src/ui/flames.rs`): every visible cell whose terrain has
  `flames` gets Blaze's spell look (`data/effects.toml`) as free glyphs, flickering in visual time.
- **Light**: the burning terrain's light, from the perception; the client's visual light eases it
  in (`render/lighting.rs`), so it does not pop.
- **Particles**: each burning terrain's ember kind (`data/particles/fire.toml`).
- **Char** on the map: `ui/scorch.rs` shifts a scorched cell's colours toward the char.
- So a catch, a spread, and a burn-out are each **a whole cell swapped at once**, at the end of
  the turn.

### The death scene's burn mask

- `crates/ascmearc/src/render/death.rs` (`Sheet`: `catches`, `fraying`, `piece`, `stages`) works
  out when each cell of the sheet catches; `crates/ascmearc/src/ui/death_burn.rs` turns that into
  the field and sends it.
- The engine: `Frame::burn` (`crates/ascmearc-engine/src/frontend/frame.rs`), the types `Burn`,
  `BurnParams`, `BurnField` (`frontend/layers.rs`), the shader
  `crates/ascmearc-engine/src/renderer/burn.wgsl`, joined into `console.wgsl`, GPU tests in
  `renderer/burn_tests.rs`. Described in `docs/dev/rendering.md` "The death scene" and
  `docs/dev/client.md` "The frame".
- How it draws: the field is one `Rgba32Float` texel per cell (rgb: what shows once burnt away;
  a: the moment the cell catches). A pixel reads the moment **bilinearly between the cells'
  centres**, so the front moves smoothly through a cell, then frays it by value noise (`fray`
  seconds, pieces `grain` pixels across). From the time since its moment each pixel picks its
  stage: **scorching** (`BURN_TINT`: the lit cell multiplied through up to five `tints`, the glyph
  sinking in, `heat` at the very front), then **flame**, **char**, and **ash** (`BURN_SHOW`: a
  flat colour *in place of the cell, unlit*), then the field's colour.
- What does not fit the game as it is: the stages' colours and seconds are **one set for the
  whole field**; a moment must be finite (no "not in the field"); `BURN_SHOW` is unlit, which is
  right for the night behind paper and wrong on a lit map; and the client keeps the cell as paper
  until its whole area has caught (`holds`), a rule the game needs too.

## 2. The proposal

### 2.1 What the field holds, turn by turn

The client keeps a **fire field** for the map console: an entry for each visible cell that burns,
and for the cells beside them that the fire will reach or soot. It is rebuilt from the perception
whenever the turn changes (`game.applied`), the view scrolls, or the window resizes; nothing in it
is remembered from frame to frame but the display clock (2.2).

Each entry is the cell's **moments**, in game seconds:

- **catch**: when it caught. For a burning cell this is core's own `lit`, exact (section 3 adds it
  to the perception). Neighbours caught by a spread all share their spreader's spread moment, and
  the next ring catches `spreads` seconds later, so the bilinear moment between centres already
  makes the front creep at the fire's own speed: **the stagger comes from core's times, not from
  the client.**
- **out**: when it burns out, `lit + burns` of the terrain it was.
- For a cell **about to catch** (burnable, in sight, beside a burning cell that has not spread
  yet): its catch is predicted as that neighbour's `lit + spreads`, the earliest one. This is only
  so the scorch can run ahead of the front into it; the cell is drawn as it is until core says it
  burns. A prediction that turns out wrong (doused) drops out at the next turn.
- **furthest stage**: *burn* for a burning or about-to-catch cell; *soot* for a cell beside a
  burning one that cannot burn (floor, a wall's face, stone). A soot cell gets the predicted moment
  as if it would catch, and its pixels go no further than scorching to soot (2.3).

The rules for what is in the field:

- **Burning cells keep their moments**; the field is rebuilt, but the same cell gets the same
  numbers every turn, so nothing jumps.
- **A burning cell first seen late** (it caught out of sight, or the player just came round the
  corner) gets its true `lit`, so it appears already in its current state: half caught, burning,
  or cooling.
- **Remembered cells** are not in the field. They are drawn as last seen, as today (a remembered
  burning cell stays a burning terrain in memory, still).
- **A cell whose fire is out** stays in the field until its cooling has played (2.3), then leaves
  it and is drawn as today: its `leaves` terrain or ground, and its char if it has any.

### 2.2 The display clock: a little behind, never more than about a turn

The shader's time is a **display clock** `D` in game seconds, chasing game time `G`:

- When a turn ends, `D` runs from where it was to `G` over `catch_up` real seconds (data; about a
  step's slide, so 0.5 s to start), evenly. A held key starts the next stretch from wherever `D`
  is, so it is never more than about a turn's `catch_up` behind.
- Between turns `D` stands at `G`: the world is turn-based, so the front stands still while the
  player thinks; the flames still flicker (they are the free glyphs of `ui/flames.rs`, in visual
  time).
- **A long rest, a long action, or a level change** (`G − D` above `jump`, data, about 30 game
  seconds): `D` jumps to one normal turn (6 game seconds) before `G`, so the player sees the
  last turn play, not an hour of fire in half a second.
- The field's moments are sent relative to `G` (so f32 holds them exactly); `D − G` is the time.
- **What the console draws follows `D`, not core's terrain**: a cell in the field is drawn as the
  terrain it was (`from`) until its whole area has caught (the death scene's `holds`: the latest
  corner's moment, plus the fray), then as its burning terrain until `D` reaches `out`, then as
  core's terrain now. Blaze's flames (`ui/flames.rs`) start when the cell holds and stop at
  `out` by the same rule. This is the hand-off: the data's looks are drawn by the console as
  today, and the mask only covers the moments between them.
- The burning terrain's **light** and its **ember particles** follow core at once, as today: the
  light eases in already, and the particles are terrain-driven. At worst they run a turn ahead of
  the front; if captures show that reads wrong, they follow the console's choice instead.

### 2.3 The stages, and where their colours come from

Per pixel, from `D − moment` (the pixel's moment: bilinear between centres, frayed by noise), with
the colours taken from data and not invented:

| Stage | When | Draws | Colours from |
|---|---|---|---|
| none | before `scorch` ahead of the moment | the cell as the console draws it | the cell's terrain |
| scorch | `scorch` seconds up to the moment | the lit cell tinted toward soot, the glyph sinking in, `heat` at the very front | the fire damage type's `char` (light, then heavy); `heat` from the burning terrain's `fg` |
| flame | the moment until the cell holds | the pixel painted the burning terrain's background, hot at the front and settling, **then lit** like the cell, with its `glow` | the burning terrain's `bg`, `fg`, `glow` |
| burning | from hold to `out` | nothing: the console draws the burning terrain, flames, haze, as today | the burning terrain |
| cooling | `out` to `out + cooling`, each pixel at its own moment (a second noise) | the cell as the console draws it (its `leaves` now), with a dying ember glow over it | the burning terrain's `fg` fading to nothing |
| soot (furthest stage *soot*) | from the scorch onward, while in the field | the scorch, stopped at the char's `light` colour, a lighter tint on a wall's face | the fire damage type's `char.light` |

So the mask has no colours of its own: per cell it points at a **look**, the six burning terrains
plus soot, whose colours the client reads from `assets/data/terrain/` and
`assets/data/damage_types.toml`. Its own numbers are only times and amounts: `scorch`, `cooling`,
`fray`, `grain` (pieces of about a third of a cell), `fill` (2.4), `catch_up`, `jump`, and how
strong the heat and the embers are. They go in a small presentation file of their own,
`assets/data/fire_look.toml` (as the death scene's are in `title.toml`'s `[death]`), never in
`rules/fire.toml`, which is gameplay.

There is **no char or ash stage** in the game: what a cell is once burnt out is its `leaves`
terrain (`scorched_earth`, `burnt_tree`) or ground, and that is the data's look. The cooling
glow fades over it instead.

### 2.4 What the engine's mask must gain

Today it covers the whole sheet with one set of stages. In the game it covers only the burning
cells of the map console, under lighting. The changes, all in `burn.wgsl`, `frontend/layers.rs`,
and their tests; the death scene's mode draws exactly as now:

1. **A mode**: `BurnParams::mode`, *scene* (today) or *map*.
2. **A texel for the map**: `catch` and `out` moments, the cell's look index, and its furthest
   stage, in the same `Rgba32Float` texture (an index and a stage are small integers, exact in a
   float).
3. **Looks**: a small table of up to 8 in the uniform, each its scorch's light and heavy colours,
   its heat, its flame's background and hot colour, its glow, and its ember colour.
4. **Outside the field**: a texel marked *none* (a sentinel look). The shader reads the pixel's
   own cell's texel first, and a pixel of a cell outside the field returns `BURN_NONE` before any
   bilinear read or noise: the mask costs one texture load on every map pixel that is not near
   fire.
5. **The border rule**: a pixel takes the bilinear moment of the four nearest texels, a *none*
   corner counting as its own cell's moment plus `fill`; and never later than its own cell's
   catch plus `fill`. So a single burning cell between stone still catches all over within `fill`
   seconds (and the client's `holds` uses the same bound), and a front never leaks into a cell
   outside the field. The furthest stage is the pixel's own cell's: a soot cell's pixels stop at
   soot.
6. **Lit painting**: a new stage result, *paint*, whose colour replaces the cell's background
   (and hides its glyph) **before** the lighting, and whose glow goes through the glow byte as a
   glyph's does, so the flames' pixels are lit like their cell and bloom like the burning
   terrain. `BURN_SHOW` stays for the scene.

The one `Frame::burn` serves both: the death scene and the game never draw at the same time.
`docs/dev/client.md` "The frame" gets the map mode's row.

### 2.5 Perception, memory, and the rules

- Gameplay reads nothing of this: core runs the fire exactly as today, and the client's clock and
  field are display only.
- The mask reads the perception snapshot only: visible burning cells with their catch and what
  they were (section 3), visible terrain for the predictions, and nothing for remembered or unseen
  cells. A fire out of sight shows nothing new until it is seen.
- A prediction is drawn only as scorch ahead of a front the player sees, at most `scorch` seconds
  early, and only on a cell the player sees.

### 2.6 Reduced effects

- `motion` off: no mask and no display clock: cells swap at the turn's end, as today.
- `glow` off: no heat at the front, no glow on the flame pixels, no embers when cooling (the
  colours stay).
- `flicker` is untouched: the mask does not flicker; the flames' free glyphs keep their switch.

### 2.7 Cost

- **CPU**: rebuilt only on a new turn, a scroll, or a resize, from the perception's list of
  burning cells in view and their neighbours: a few hundred entries for a big grass fire. The
  field is one texel a console cell (a 200×60 map is 192 kB), uploaded only when rebuilt.
- **GPU**: one texture load on every map pixel while any fire is in view; near fire, the death
  scene's cost (four loads, two noises), which runs full-screen at frame rate already. Off when
  no fire is in view (`on = false`, the shader's first branch).
- **Core**: one more list in the perception, built from `LevelState::burning` for visible cells.

## 3. What changes where, and the PRs

| Where | Change |
|---|---|
| core | **No rule changes.** The perception adds the visible burning cells' `Blaze` as the player sees it: `from` and `lit` (a `PerceptionView::blaze(p)`), and a `fire` dump layer. Not saved (the perception is derived each turn) |
| engine | 2.4: the map mode, its texel, the looks table, the sentinel and its early out, the border rule, lit painting; GPU tests in `renderer/burn_tests.rs` |
| client | a new `ui/fire_burn.rs`: the field from the perception (2.1), the display clock (2.2), the looks from data (2.3); `draw_map` and `ui/flames.rs` draw a field cell by the clock; `content`: `fire_look.toml`'s loader |
| data | `assets/data/fire_look.toml` (times and amounts only) |
| docs | `docs/dev/fire.md` (what the perception passes), `docs/dev/rendering.md` (a "Fire transitions" entry), `docs/dev/client.md` (the frame row) |

The PRs, in order:

1. **Core: the perceived blaze** (small). `PerceptionView::blaze`, the dump layer, core tests (a
   cell caught in sight has its `lit`; out of sight nothing; remembered nothing).
2. **Engine: the map mode** (an engine PR by a non-FX agent, `ops/agents/rules.md` "The FX
   team"). The texel, the looks, the sentinel, the border rule, painting under the light; the
   scene mode unchanged (its GPU tests and the death scene's goldens untouched); GPU tests of each
   new rule.
3. **Client: fire transitions** (the FX part). The field, the clock, the hand-off, the data file,
   reduced effects. Clips on the PR (`cargo xtask clip` of a grass fire and a burning web, before
   and after, and a capture at `--scale 1`). No golden unless the owner asks: the clips show it.
4. *(Only if the owner says yes to question 1)* **Core: ground fire chars**: a burn-out leaves
   char (`scorch.rs`) on itself and on the faces of the walls beside it, so the soot stays after
   the cell leaves the field.

## 4. Open questions for the owner

1. **Should soot stay?** Today ground fire leaves no char; spells do. As designed, the soot on a
   floor or wall beside a fire is the mask's alone and goes when the fire is out. *Recommended:*
   yes, PR 4: core chars what a burn-out stood beside (a stain no rule reads, as a spell's char
   already is), and the mask hands back to it like every other look.
2. **How far behind?** `catch_up` 0.5 s (about a step's slide) and `jump` 30 game seconds. Longer
   catch-up shows more of the creep; shorter keeps fire in step with fast play.
3. **Light and embers ahead of the front?** As designed, a cell's fire light and ember particles
   come on at the end of the turn while its front is still creeping in (the light eases in).
   *Recommended:* keep it so, and change it only if the clips show it reads wrong.
