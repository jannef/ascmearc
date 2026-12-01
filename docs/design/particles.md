# Ascmearc — Particles as data, drawn by the engine

Design for #2268, written against `origin/main` at 48b6d222c (the game on its own engine, Bevy
gone). Nothing here is implemented; §9 cuts it into small PRs once the design is approved.

**The owner's request** (2026-12-01, binding): particle systems described as **pure data** and
drawn from that by the engine; and "perhaps we could have an option for CPU generated fully
custom particles too, in case we want something very special that would be too complex to
parameterize".

**The approved outline**, which this document fills in:

- A particle description in data (`assets/data/`, toml, moddable): a **fixed vocabulary** of
  numbers and small curves. No scripting.
- The engine is a generic interpreter: one GPU pipeline reads a table of particle **kinds**
  (uploaded when it changes, as the glyph atlas and the animation table are) and a short list
  of active **emitters** (sent when it changes). Every particle is computed statelessly on the
  GPU, a pure function of visual time and a seed, as today's CPU particles are.
- The client only **places emitters**, from the perception snapshot.
- A **CPU path** stays for the rare effect the vocabulary cannot express, with a rule that
  keeps it from becoming the default.

**Scope.** The vocabulary, its toml and GPU layouts, every emitter that exists today mapped
onto it, the particle ideas of the FX design (#2260), what is left out, the CPU path, how it
is drawn, the migration, and what it costs. **Out of scope**: the spell effects' own glyphs
(a fireball's cells, a bolt's strokes, a ray's head), standing flames, missiles' glyphs, the
heard-sound markers, and the sensed marks. They are glyphs with a meaning, not particles, and
stay where they are (§5.6).

## Contents

1. What there is today, and what is wrong with it
2. The shape
3. The vocabulary
4. The layouts: toml, the seam, the GPU
5. Every emitter today, mapped
6. The FX ideas that are particles, mapped
7. What is left out, and the rule for adding
8. The CPU path for custom particles
9. Drawing
10. Migration, in small PRs
11. Costs and limits
12. Questions for the owner

## 1. What there is today, and what is wrong with it

Particles are already data and already stateless. A `ParticleEmitter`
(`ascmearc-core/src/content/particles.rs`) is written inline on a terrain, a creature, an
object, a spell effect, or a weather; `render/particles.rs` evaluates it each frame on the CPU
from visual time and a SplitMix64 generator; the producers (`ui/effects.rs`, `ui/rain.rs`,
`ui/missiles.rs`, `ui/spells.rs`) push the result onto the free-glyph layer. There are 79
emitters in the built-in content.

What is wrong:

- **Every live particle crosses the seam every frame.** A free glyph is four vertices of 96
  bytes. Heavy rain is up to 3000 particles: 1.15 MB built, lit on the CPU, and uploaded each
  frame, while nothing but the clock changed.
- **The CPU walks every possible particle each frame**, alive or not: two or three time slots
  for each of the view's cells in rain, each a 64-bit hash.
- **The vocabulary has no masks and no conditions.** Rain's "under the open sky" and "on open
  ground" are code in `ui/rain.rs`, with a texture of their own (`SkyMask`). #2258 found the
  same gap for time of day, weather, and temperature.
- **Copies.** The same splash is written twice (and a third nearly the same), the same door
  dust twice, the same splinters three times, near-identical fire embers six times, and
  sixteen casters carry their own sparkle. The missile's puff is a constant in Rust
  (`ui/missiles.rs::puff`).
- **Light is mirrored by hand.** Particles are lit on the CPU by a Rust copy of the lighting
  shader ("change both together").

What is right and is kept: particles are a pure function of time and a seed; they read only
what the player perceives; the look is subtle; `--freeze-time` shows the same picture every
run.

## 2. The shape

Three things, each with one owner:

| Thing | What it is | Who owns it | When it crosses the seam |
|---|---|---|---|
| **Kind** | how one sort of particle is born, moves, and looks: a row of numbers | data (`assets/data/particles/`) | when the content, the palette, or the atlas changes |
| **Placement** | where and when a kind is emitted: a trigger, a mask, conditions | data, on the thing that emits (a terrain, a creature, a weather…) | never: the client reads it |
| **Emitter** | one placed source right now: a kind, a position, a direction, a seed, a time span | the client, from the perception snapshot | when the list changes |

The engine knows kinds and emitters only. It knows no terrain, no weather, no trigger, no
rule of the game: a kind is numbers, an emitter is numbers, and the picture is a function of
those and the frame's visual time. On an idle frame nothing of the particles crosses but a
few shader parameters.

A fourth thing, the **cell mask**, is a small texture of one texel a map cell, made by the
client from perception (seen, under the sky, open ground, …), sent when it changes. Emitters
spawn and particles show only where its bits allow. It replaces `SkyMask`.

## 3. The vocabulary

Units: **cells** (x in cell widths, y in cell heights; y down) and **seconds** of visual time.
A position is the top-left corner of the particle's glyph cell, so `[0, 0]` puts the particle
exactly over its source's cell. Every field but `id`, `glyphs`, `colors`, and `life` has a
default that draws nothing special.

### 3.1 A kind

**Emission.** A kind is continuous or a burst, never both.

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `rate` | number | 0 to 48 | 0 | continuous: particles a second (a field: a second for each cell). One is born in each time slot of `1 / rate` seconds |
| `jitter` | number | 0 to 1 | 1 | how much of its slot a birth may wander: 1 is anywhere in it (today's look), 0 is a steady beat with each emitter on its own phase |
| `count` | integer | 1 to 48 | 0 | a burst: particles at once |
| `life` | number or `[min, max]` | 0.02 to 30 | required | seconds a particle lives, uniform in the range. One number `n` means `[0.7 n, n]` (today's rule) |

`rate × life` is at most 47 (a field: at most 3): an emitter never shows more than 48
particles, today's cap, and a kind that would is refused at load instead of being cut short
in silence.

**Where it is born.**

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `offset` | `[x, y]` | ±8 | `[0, 0]` | from the source's cell |
| `area` | `[x, y]` | 0 to 8 | `[0, 0]` | a random offset in a box, ± per axis |
| `ring` | `[min, max]` | 0 to 8 | none | instead of `area`: a random point at this distance from `offset`, any direction. Measured on screen in cell heights, so the ring is round |

**How it moves.** In closed form, so any moment can be computed without the ones before it.

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `velocity` | `[x, y]` | ±64 | `[0, 0]` | cells a second at birth |
| `spread` | `[x, y]` | 0 to 64 | `[0, 0]` | random variation of the velocity, ± per axis |
| `radial` | number or `[min, max]` | ±64 | 0 | speed away from `offset` along the line to where it was born (negative: toward it). Needs `area` or `ring` |
| `gravity` | number | ±64 | 0 | cells a second², down; negative rises |
| `drag` | number | 0 to 32 | 0 | how fast it loses speed, per second: after `1 / drag` seconds about a third is left |
| `wander` | `[x, y]` | 0 to 4 | `[0, 0]` | a slow drift to and fro, in cells: a sine on each axis, each particle on its own phase, the two axes out of step. `[s, 0]` is today's `sway` |
| `wander_rate` | number | 0 to 8 | 0.35 | its cycles a second |

**How it looks.**

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `glyphs` | string | 1 to 8 glyphs | required | the glyphs to draw |
| `pick` | `"random"` or `"life"` | | `"random"` | one glyph for each particle, or the glyphs in turn over its life (`*` then `+` then `·`) |
| `colors` | list of `"#rrggbb"` | 1 to 4 | required | colour over the life, evenly spaced stops, blended in linear light. Through the palette, as every content colour |
| `fade_in` | number | 0 to 1 | 0.1 | the first share of the life spent appearing |
| `fade` | number | 0 to 1 | 0.5 | the last share spent fading out |
| `opacity` | number | 0 to 1 | 1 | the most opaque it gets |
| `alpha` | list of `[t, a]` | 2 to 4 points | none | instead of the three above: opacity at up to four moments of the life (`t` from 0 to 1, rising), straight lines between |
| `scale` | number or `[start, end]` | 0.1 to 4 | 1 | glyph size against a cell, about the cell's centre; two numbers grow or shrink it over the life |
| `lean` | `"none"`, `"shear"`, `"turn"` | | `"none"` | along the kind's `velocity`: sheared so an upright stroke follows it (rain), or turned so the glyph's right side points along it |
| `glow` | number | 0 to 1 | 0 | how much it glows: its colour goes past white and blooms. A glowing particle is a light and is not shaded |
| `lit` | boolean | | `true` | whether the world's light shades it (ignored with `glow`): unlit particles show their colours as written |

**Where it may show.**

| Field | Type | Default | Meaning |
|---|---|---|---|
| `over` | list of mask names | `["seen"]` | the particle is drawn only while its middle is over a cell with all of these |
| `clip` | boolean | `false` | also cut it off pixel by pixel at such a cell's edge (rain at an eave) |
| `layer` | `"under"` or `"over"` | by its trigger (§3.2) | under the creatures, or over them and the missiles (and under a spell effect's own glyphs, §9.1) |

**One follow-up.**

| Field | Type | Default | Meaning |
|---|---|---|---|
| `then` | a kind's id | none | where and when each particle of this kind dies, one particle of that kind is born (a drop, then its ring). One step only: the kind named may have no `then` of its own |

That is the whole vocabulary of a kind: its `id` and 29 fields.

### 3.2 A placement

A placement is written on the thing that emits, where emitters are written today, and names
a kind.

| Field | Type | Meaning |
|---|---|---|
| `kind` | a kind's id | what is emitted |
| `on` | a trigger | when (the table below) |
| `where` | list of mask names | `field` only: the cells it spawns on |
| `when` | a table | conditions; all must hold (below) |
| `tint` | `"#rrggbb"` | multiplies the kind's colours, so one kind serves in many colours (casters' sparkles). The code gives it instead where the colour comes from the game (a spell's school) |

**Triggers.** A closed list. The first nine exist today; the client turns each into emitters
(§5).

| `on` | Written on | The emitter the client makes |
|---|---|---|
| `ambient` | terrain, object, creature | continuous, at each such cell, object on top of its pile, or creature in sight |
| `obstacle` | running water | continuous, where the flow meets a known cell that is not running water, turned downstream |
| `step` | terrain | a burst when a creature is seen stepping in |
| `toggle` | terrain | a burst when the cell is seen becoming this terrain |
| `break` | a closed door | a burst when it is seen breaking |
| `attack` | creature | a burst at its target when it is seen attacking |
| `flight` | object, spell effect | continuous from the missile or projectile while it flies, each particle left where it was born |
| `impact` | spell effect | a burst from each cell as the effect reaches it |
| `linger` | spell effect | a burst from each cell as the effect starts to fade |
| `field` | weather, or a `[[placement]]` of its own | continuous on **every cell of the view** that has all the `where` masks: one emitter for the whole view (rain) |
| `creatures` | a `[[placement]]` of its own | `ambient` on every creature in sight with the placement's `tag` (breath) |
| `cast` | a `[[placement]]` of its own | a burst at a caster seen casting, tinted by the spell's school |

`flight`, `impact`, and `linger` default to `layer = "over"`, the rest to `"under"`, as today.

**Masks.** One bit a cell, set only on cells the player sees now, so nothing unseen or
remembered ever emits or shows a particle.

| Mask | The cell |
|---|---|
| `seen` | is in sight |
| `sky` | is under the open sky: not roofed, and not a building's wall or door beside a roof the player knows (today's rain rule) |
| `ground` | is open ground: walkable, see-through, not water |
| `still_water` | is still water |
| `roofed` | is under a roof |
| `marked` | is not in sight, but a running spell effect or a burning missile was seen over it (their particles show there, as today). Set by the client, not written in data |
| a name from `[[mask]]` | has one of the terrains that mask lists (`grass`: grass, tall grass, bushes). At most 8 of these |

**Conditions** (`when`), the block #2258's evaluation asked for, read against the perception
snapshot each turn:

| Field | Type | Holds when |
|---|---|---|
| `sun` | `"up"` or `"down"` | the level is under the sky and the sun is so |
| `weather` | list of weather ids | the player knows the weather and it is one of them. A weather's own placements have it implied |
| `temperature` | `{ min, max }` in °C, either may be left out | the air where the player stands is in the range |
| `level` | list of `"dungeon"`, `"outdoor"`, `"overworld"` | the level is of that kind |
| `within` | cells | the source is this near the player (what the player feels is known only there) |
| `light` | `{ min, max }`, 1 is fully lit | the cell's light, as drawn, is in the range. On a `field` the GPU tests it cell by cell |

When a condition stops holding, the emitter stops emitting and the particles already born
live out their lives: nothing pops.

### 3.3 What the numbers add up to

For a particle of age `a`, with the random numbers of §9.5 (`u` a number from 0 to 1, `s` from
−1 to 1), the engine computes, and nothing else:

```
birth   = (slot + phase + u × jitter) / rate            a burst: the emitter's start
life    = life.min + u × (life.max − life.min)          alive while 0 ≤ a < life;  x = a / life
start   = offset + s × area                             or the ring's point
v       = velocity + s × spread + radial × (direction from offset to start)
moved   = v × a + ½ × gravity × a²                      with drag k:  (v − g/k)(1 − e^(−k a))/k + (g/k) a
drift   = wander × sin(2π (wander_rate × a + phase))    y at 0.73 of the rate, its own phase
place   = source + turned(start + moved + drift)        turned so the emitter's y points its `down`
colour  = stops at x, × tint                            alpha = the alpha curve at x
glyph   = a random one, or the one at x
scale   = start + x × (end − start)
```

## 4. The layouts: toml, the seam, the GPU

### 4.1 Toml

Kinds live in `assets/data/particles/`, one file a family (`fire.toml`, `water.toml`,
`dust.toml`, `weather.toml`, `spells.toml`), as terrain and creatures have a folder: mods
replace files, so a mod changes one family without copying the rest. Presentation only, as
`effects.toml` is: no rule reads it and it is not in the content fingerprint.

```toml
# assets/data/particles/fire.toml
[[particle]]
id = "sconce_sparks"
glyphs = "'`·"
colors = ["#ffe8a0", "#ff9030", "#802008"]
rate = 0.6
life = 0.5
velocity = [0.0, -1.2]
spread = [0.25, 0.3]
gravity = 0.4
offset = [0.0, -0.35]
area = [0.15, 0.0]
wander = [0.06, 0.0]
scale = 0.5
glow = 0.5
```

```toml
# assets/data/terrain/370-sconce.toml
[[terrain.particles]]
kind = "sconce_sparks"        # `on` defaults to "ambient", as today
```

Placements with no host of their own, and the content's masks, are in the same folder:

```toml
[[mask]]
id = "grass"
terrain = ["grass", "tall_grass", "dry_grass", "bush", "grassland"]

[[placement]]
kind = "dust_mote"
on = "field"
where = ["roofed", "ground"]
when = { light = { min = 0.9 } }
```

### 4.2 The seam

One new field of the frame, `Frame::particles`, in a new `frontend/particles.rs`. Like every
layer: plain numbers as the shader takes them, and what changes rarely is an `Option`.

```rust
pub struct Particles {
    pub params: ParticleParams,           // every frame
    pub kinds: Option<Vec<KindRow>>,      // when the content, the palette, or the atlas changed
    pub emitters: Option<Vec<EmitterRow>>, // when the list changed; sorted by layer, then kind
    pub mask: Option<CellMask>,           // when the view or what is seen changed
}
```

`ParticleParams`: the clip rectangle (the map viewport), the framebuffer position and size
of a level cell (so the camera's slide and a spell's shake move particles without resending
anything), the level position of the mask's and the light's first texel, the atlas's slot
grid, the glow gain (0 with the `glow` switch off), and the spell darkening (`keep` and
`dim`, as the console has). The visual time is the frame's own (`FrameParams`).

`CellMask`: one `Rg8Uint` texel a cell over the map grid and a margin of 4 cells (rain is
born above its cell and falls into the view from below its edge): the built-in bits in the
first byte, the content's eight in the second. Outside it every bit is clear.

### 4.3 The GPU

**A kind row** is 240 bytes, fifteen four-number vectors, in a read-only storage buffer:

```wgsl
struct Kind {
    emission: vec4<f32>,    // rate, count, life.min, life.max
    spawn:    vec4<f32>,    // offset, area
    ring:     vec4<f32>,    // ring.min, ring.max, radial.min, radial.max
    velocity: vec4<f32>,    // velocity, spread
    forces:   vec4<f32>,    // gravity, drag, wander_rate, jitter
    shape:    vec4<f32>,    // wander, scale.start, scale.end
    look:     vec4<f32>,    // glow; three spare
    alpha_t:  vec4<f32>,    // the alpha curve's four moments (fade_in, fade, opacity become these)
    alpha_a:  vec4<f32>,    // and its four values
    colors:   array<vec4<f32>, 4>,  // linear RGB, through the palette
    glyphs:   vec4<u32>,    // eight atlas slots, 16 bits each
    flags:    vec4<u32>,    // glyph and colour counts and the switches; the `over` mask bits;
                            // the `then` kind plus one; the time slots an emitter of it needs
}
```

**An emitter row** is 80 bytes:

```wgsl
struct Emitter {
    origin: vec2<f32>,   // level cells: the source's cell (a field: its first cell)
    to:     vec2<f32>,   // a trail: where the source ends its flight; else the origin
    span:   vec2<f32>,   // emits from span.x to span.y; a burst goes off at span.x
    down:   vec2<f32>,   // which way its y points: [0, 1] upright, downstream for foam
    tint:   vec4<f32>,   // linear RGB (white: none); w: the trail's easing
    key:    vec2<u32>,   // its 64-bit seed
    kind:   u32,
    flags:  u32,         // TRAIL, FIELD, OVER, UNDIMMED, MARKED; a field's `where` bits above them
    field:  vec4<f32>,   // a field: columns, rows, and its `when.light` range
}
```

**One pipeline, no vertex buffer.** A particle is an instance of one quad. The emitters come
sorted by kind; for each run of one kind the engine issues one instanced draw of `emitters ×
slots` instances, where `slots = ceil(rate × life.max) + 1` is the number of time slots that
can hold a live particle (a burst: `count`). The vertex shader takes the emitter from
`instance / slots` and the slot from `instance % slots`, computes §3.3, and puts a dead
particle's quad off the screen, where it costs no pixel. A field is one emitter drawn as
`columns × rows × slots` instances: the cell is `instance / slots`, its key the emitter's
mixed with the cell's level position (so the rain stays put as the camera scrolls), and the
vertex shader reads the mask before anything else.

No compute shader, no feedback, no readback, nothing kept between frames: it runs on the
web's WebGPU as it is, and a lost device loses nothing that the next frame does not carry
again.

**Limits**, held in `frontend/particles.rs` and checked where the data is loaded:

| Limit | Value | Over it |
|---|---|---|
| kinds | 256 | the content fails to load |
| glyphs, colours, alpha points of a kind | 8, 4, 4 | fails to load |
| particles of one emitter (`rate × life`, `count`) | 48 | fails to load |
| time slots of a field cell (`rate × life`) | 4 | fails to load |
| emitters in a frame | 4096 | the client leaves out ambient terrain emitters, farthest from the player first; bursts, trails, creatures, and fields are never left out |
| instances in a frame (live or not) | 262 144 | the same; a field that still does not fit is not drawn, and the log says so once |

## 5. Every emitter today, mapped

The 79 emitters fall into fourteen families. **All fourteen fit the vocabulary; none needs
the CPU path.** Five need something today's emitter struct lacks; each is named below as
*new*. The numbers are today's, so the look does not change.

### 5.1 Ambient, on terrain, objects, and creatures

A sconce, a brazier, lava, the fountain, the dusty floor, the six burning terrains, the
volcano's smoke; a burning arrow lying on the floor; a kobold's torch. As §4.1's sconce.
`sway = s` becomes `wander = [s, 0]`. The six burning terrains share a kind wherever their
numbers are the same (burning grass and a burning web differ only in `rate`: two kinds). A
creature's emitter follows it while it slides: the client moves the emitter (§9.4).

### 5.2 Bursts: `step`, `toggle`, `break`, `attack`

```toml
[[particle]]
id = "splash"                 # water, running water; shallow water has its own smaller one
glyphs = "'`,."
colors = ["#b8dcff", "#4f8fe0"]
count = 5
life = 0.45
velocity = [0.0, -2.6]
spread = [2.4, 0.8]
gravity = 10.0
offset = [0.0, -0.1]
area = [0.35, 0.1]
scale = 0.6
fade = 0.4
```

Door dust, splinters (a door's, a gate's, a smashed chest's: one kind), and rubble dust are
the same shape. The sixteen casters' `attack` sparkles become one kind and a `tint` each
(*new*: `tint`):

```toml
# assets/data/creatures/dark_wizard.toml
[[creature.particles]]
kind = "spell_sparkle"
on = "attack"
tint = "#c890ff"
```

Their three colour stops differ by more than a tint in places; where a tint does not give
the same picture, the caster keeps a kind of its own. The migration PR compares captures.

### 5.3 Foam: `obstacle` (a known hard case)

Fits with nothing new in the kind. Which way foam faces is not a property of the foam but of
where it is placed: the emitter row's `down` is the flow's direction, and the engine turns
every emitter by its `down` (upright ones by `[0, 1]`). The placement rule (running water
whose flow meets a known cell that is not running water) stays in the client, where it reads
perception.

```toml
[[particle]]
id = "foam"
glyphs = "·.,"
colors = ["#d8ecff", "#6a9cd0"]
rate = 0.6
life = 1.4
velocity = [0.0, -0.05]
spread = [0.3, 0.05]
offset = [0.0, 0.3]
area = [0.4, 0.08]
wander = [0.08, 0.0]
scale = 0.5
fade = 0.6
```

### 5.4 Trails: `flight` on a burning arrow and on a fireball's projectile

*New in the emitter row*, nothing new in the kind: `to`, `span`, and an easing. A trail's
particle is born where its source was at that moment, on the straight line from `origin` to
`to`, and stays behind. The spell's projectile flies evenly (easing 0); a missile uses the
missile's own easing (`ui/missiles.rs::EASE`), one number.

```toml
[[particle]]
id = "fireball_sparks"
glyphs = "'`·"
colors = ["#fff0a0", "#ff9030"]
rate = 40
life = 0.25
spread = [0.6, 0.6]
gravity = 1.0
area = [0.1, 0.1]
scale = 0.6
glow = 0.8
```

A burning missile's embers show over dark cells it was seen flying over: the client sets
those cells' `marked` bit while they last (*new*: the `marked` mask).

**The missile's puff** (`ui/missiles.rs::puff`, a constant in Rust) becomes the kind
`missile_puff`, an id the client requires (`content/required.rs`).

### 5.5 Spell bursts: `impact` and `linger`

A fireball's embers and smoke, frost's rime and crystals. One burst emitter for each affected
cell, its `span.x` the moment the effect reaches that cell (a burst's growth, a ray's head
passing, a bolt striking all at once; `ui/spells.rs` computes these today and keeps doing so,
once at the cast instead of every frame). A large fireball is about 150 emitter rows for a
second.

```toml
[[particle]]
id = "fireball_smoke"
glyphs = "░·∙"
colors = ["#5a524c", "#2c2826"]
count = 1
life = 1.0
velocity = [0.0, -0.8]
spread = [0.3, 0.2]
gravity = 0.2
area = [0.3, 0.2]
wander = [0.15, 0.0]
scale = 0.9
fade = 0.6
opacity = 0.45
lit = false                   # a spell's particles are drawn as written, as today
```

Spell particles are also not darkened by the spell's own darkening: the client sets the
emitter's `UNDIMMED` flag for them. They show over the spell's `marked` cells.

### 5.6 Rain: `drops`, `splash`, `ripples` (the other known hard case)

Rain is the reason for three of the additions: **fields**, **masks**, and **`clip`** (and
`lean`, which rain alone uses). With them it is plain data, and `ui/rain.rs` shrinks to
making the mask.

```toml
# assets/data/particles/weather.toml
[[particle]]
id = "rain_drop"
glyphs = "│"
colors = ["#a4b6c8"]
rate = 0.3                    # a second, for each cell
life = 0.14
velocity = [-4.0, 16.0]
spread = [0.3, 1.5]
offset = [0.56, -2.24]        # born above its cell, lands in it
area = [0.5, 0.5]
scale = 0.6
fade = 0.4
opacity = 0.35
lean = "shear"
over = ["sky"]                # drawn only while its middle is over open sky
clip = true                   # and cut at a roof's or a wall's edge, pixel by pixel

[[particle]]
id = "rain_splash"
glyphs = "·"
colors = ["#9aacbe"]
rate = 0.1
life = 0.25
velocity = [0.0, -1.5]
gravity = 10.0
offset = [0.0, 0.2]
area = [0.4, 0.2]
scale = 0.6
fade = 0.6
opacity = 0.45
```

```toml
# assets/data/weather.toml
[[rain.particles]]
kind = "rain_drop"
on = "field"
where = ["sky"]

[[rain.particles]]
kind = "rain_splash"
on = "field"
where = ["sky", "ground"]

[[rain.particles]]
kind = "rain_ripple"
on = "field"
where = ["sky", "still_water"]
```

How the sky clipping works: the `sky` bit is today's rule, computed by the client from
perception as `ui/rain.rs::Wet` does now. The vertex shader drops a particle whose middle is
not over a `sky` cell; with `clip`, the fragment shader reads the same mask at each pixel.
That is exactly today's two tests, on the same texture instead of two.

Rain's cap of 3000 particles a frame goes: the density is the data's, the limit §4.3's.

### 5.7 What stays as it is, and is not a particle

| Drawn today by | Why it is not a kind |
|---|---|
| a spell's cells, strokes, head, and projectile (`ui/spells.rs`) | shapes with a geometry from the perceived map: a bolt's forks go only into open cells, a burst's heat is its distance from the centre |
| standing flames (`ui/flames.rs`) | a spell burst's cell, drawn per cell |
| a missile's glyph and the dots behind it (`ui/missiles.rs`) | one thing with a meaning, not a spray |
| heard-sound markers, sensed marks | information: always drawn, also with reduced effects |

They stay free glyphs. Moving them to the GPU would be a different design (an "effect"
interpreter), and nothing asks for it.

## 6. The FX ideas that are particles, mapped

From `docs/design/fx-eye-candy.md` (#2260). Each is data only; each arrives with the PR that
builds the idea, bringing the vocabulary it needs (§10).

**4.11 Motes in the light.** A field on roofed open ground where the light is strong
(*new*: `when.light` on a field, tested by the GPU against the light texture). §4.1 has its
placement.

```toml
[[particle]]
id = "dust_mote"
glyphs = "·"
colors = ["#c8c0a8"]
rate = 0.007                  # about one for every forty cells
life = [3.0, 4.0]
velocity = [0.04, -0.03]
wander = [0.3, 0.15]
scale = 0.5
opacity = 0.2
```

**4.12 Breath in the cold.** *New*: `when`, the `creatures` trigger, `jitter`.

```toml
[[particle]]
id = "breath"
glyphs = "·"
colors = ["#dfe8f0"]
rate = 0.28                   # one every three to four seconds
jitter = 0.3                  # nearly a steady beat, each creature on its own
life = 0.8
velocity = [0.1, -0.4]
drag = 2.0
offset = [0.2, -0.3]
scale = [0.4, 0.7]
opacity = 0.3

[[placement]]
kind = "breath"
on = "creatures"
tag = "breathing"
when = { temperature = { max = 0 }, within = 4 }
```

**4.13 Fireflies.** *New*: a content mask (`grass`, §4.1), `when.sun`. They shed no light:
`glow` blooms the particle and lights nothing.

```toml
[[particle]]
id = "firefly"
glyphs = "·"
colors = ["#d8f060", "#a0d040"]
rate = 0.005                  # at most one for every sixty cells
life = [2.0, 4.0]
wander = [0.6, 0.4]
wander_rate = 0.2
fade_in = 0.15
fade = 0.3
scale = 0.5
glow = 0.6

[[placement]]
kind = "firefly"
on = "field"
where = ["sky", "grass"]
when = { sun = "down", weather = ["clear"], temperature = { min = 10 } }
```

**4.14 Drips.** *New*: `then`. The ring must appear where the drop ends, which two unlinked
kinds cannot promise at one drop every eight seconds.

```toml
[[particle]]
id = "drip"
glyphs = "'"
colors = ["#a8c0d8"]
rate = 0.0001                 # about one on screen every eight seconds
life = [0.3, 0.3]
gravity = 11.0                # falls half a cell
offset = [0.0, -0.5]
area = [0.4, 0.0]
scale = 0.5
opacity = 0.5
then = "drip_ring"

[[particle]]
id = "drip_ring"
glyphs = "°"
colors = ["#a8c0d8"]
count = 1
life = 0.5
scale = [0.4, 0.8]
opacity = 0.4

[[placement]]
kind = "drip"
on = "field"
where = ["ground"]
when = { level = ["dungeon"] }
```

**4.15 Gathering mana.** *New*: `ring`, `radial`, the `cast` trigger; the tint is the spell's
school colour (`data/spell_glow.toml`), given by the code. No "run backwards" is needed.

```toml
[[particle]]
id = "gathering_mana"
glyphs = "·"
colors = ["#ffffff"]          # the school's colour comes as the tint
count = 5
life = 0.15
ring = [0.8, 1.1]
radial = -6.5                 # drawn in: reaches the caster as it fades
scale = 0.5
fade_in = 0.2
fade = 0.3
opacity = 0.5
glow = 0.4
```

**Not particles**, though they sound like it: embers (4.7) are a cell's glow and a light;
the bolt's afterimage (4.10) is the bolt's own strokes; rooms you can feel (4.16) is a cell
animation and the haze; the shock ripple (4.17) is the haze. They are unchanged by this
design.

## 7. What is left out, and the rule for adding

The vocabulary is a list of numbers. It stays one by leaving these out, for good:

| Left out | Why |
|---|---|
| Scripting, formulas, one field computed from another | the moment a number can be an expression, the data is a language, with a parser, errors at draw time, and no bound on cost |
| Conditions with logic (`or`, `not`, nesting) | `when` is "all of these hold"; a second placement is the `or` |
| Collision with walls, floors, or creatures | it needs the map in the shader and a particle's past. Masks hide a particle where it may not be; it does not bounce |
| Particles acting on each other; flocking; attraction to something that moves | needs state and every other particle |
| Anything that must be stepped frame by frame | the stateless rule is what makes particles free of the frame rate and reproducible under `--freeze-time` |
| Chains of follow-ups, bursts of follow-ups, branching | `then` is one particle, one step. Two steps is a language again |
| Curves of more than four points, splines, named easings | four points draw every fade here; more is tuning nobody can see at this size and subtlety |
| Particles that light the ground | light is the light pipeline's (`Transients`, `SpellLights`, #2243). A glowing particle blooms and lights nothing |
| Textures, sprites, blend modes | glyphs from the atlas, straight alpha. (Additive glyphs wait for an approved effect, as #2258 decided for free glyphs) |
| Sorting by depth | there is no depth. The order is the layer, then the kind's order in the data |
| Sound, messages, anything the rules read | particles are a picture only |
| Per-kind effect switches | the `particles` and `weather` switches are the client's, over all of them |

**The rule for a new field.** The vocabulary may grow, slowly. A field is added only when
all of these hold, and the PR that adds it says so:

1. An approved effect cannot be drawn without it, or two effects on the CPU path want the
   same thing (§8.4).
2. It is a number, a short fixed list of numbers, or a choice from a closed list.
3. It has a closed form in the particle's age and its random numbers: no state.
4. Its default draws exactly what was drawn before, so no existing kind changes.
5. It fits the kind row at its fixed size (there is room for three more numbers before the
   row grows by a vector).

A request that fails 2 or 3 is refused, or goes to the CPU path if it passes §8.1.

## 8. The CPU path for custom particles

For the effect that is "very special" and "too complex to parameterize". The free-glyph
layer stays, drawn as today, so the carrier exists and costs nothing to keep.

### 8.1 When an effect may use it

All of these, stated in the PR that adds the effect:

1. **It needs something §7 leaves out for good**: state from frame to frame, the perceived
   map read for each particle (collision, following a wall), particles that act on each
   other or chase something that moves, or the glyph atlas's own pixels.
2. **It was tried in the vocabulary first.** The PR says which field fell short. "It was
   quicker to write in Rust" is not a reason.
3. **It is one effect in one place**, not a family. A second effect that wants the same
   custom behaviour triggers §8.4.

And it keeps every rule a kind keeps: it reads only the perception snapshot; its randomness
is the visual hash of §9.5 and never the game's; it is off with the `particles` switch and
with reduced effects; with frozen visual time it shows one fixed moment. An effect that
carries state advances it in fixed steps of visual time (sixty a second), never by the
frame's length, so the picture does not depend on the frame rate.

### 8.2 The interface

One module in the client, `render/custom.rs`, and one table in it:

```rust
/// A custom effect: writes its particles for this moment.
pub type Custom = fn(&CustomInput<'_>, &mut Vec<CustomParticle>);

/// Every custom effect, by the name its data uses. Each entry's doc comment says which rule
/// of the particle design's §8.1 lets it be here.
pub const CUSTOM: &[(&str, Custom)] = &[];

pub struct CustomParticle {
    pub pos: Vec2,          // level cells, as a kind's particle
    pub ch: char,
    pub color: LinearRgba,  // as written: before light, glow, and palette
    pub scale: f32,
    pub turn: f32,
    pub glow: f32,          // these four mean what the kind's fields mean
    pub lit: bool,
    pub over: Masks,
    pub layer: Layer,
}
```

`CustomInput` gives the perception view, the visual time, the placement's emitter (position,
key, span, tint), and the kind's row, so a custom effect can start from a kind's numbers and
call the CPU reference (§9.5) for the ordinary part of its motion.

Data places a custom effect as it places any kind. The kind names the function and may give
the look it reads:

```toml
[[particle]]
id = "will_o_wisp"
custom = "wisp"               # a name in `render/custom.rs::CUSTOM`
glyphs = "°"
colors = ["#a0ffd0"]
life = 6.0
```

A mod may place a custom effect and change its look. A mod cannot make one: that is code. An
unknown name fails the load.

### 8.3 How it shares the look

A custom effect never pushes a free glyph itself. It returns `CustomParticle`s, and one
function, `custom::push`, does to each what the particle shader does, in the same order:
the mask test at its middle (on the client's own copy of the mask's bytes), the palette, the
light (`VisualLight::sample` and `lighting::shade`, as free glyphs are lit today) or the
glow gain, the spell darkening, the clamp that keeps lit particles from blooming, then the
push. So lighting, glow, bloom, masks, and darkening cannot drift apart: a test gives the
same particle to `custom::push` and to the GPU reference and compares the colours.

Order: custom particles are free glyphs of the first part (§9.1), so an `under` one is drawn
just over the GPU's `under` particles and under the creatures, and an `over` one over the
creatures and just under the GPU's `over` particles. Per-pixel `clip` is not offered on this
path until an effect needs it.

**Limits.** At most 256 custom particles in a frame, all effects together (`custom::push`
stops there). At most 8 entries in `CUSTOM`, held by a test: raising the number is a
reviewed change, not a side effect.

### 8.4 A custom effect that turns out common

When a second effect wants what a custom one does, or a custom effect is placed from more
than three places in the data, it is common: the behaviour is proposed as a vocabulary
field under §7's rule, and if it passes, the custom function is deleted in the PR that adds
the field. If it cannot pass (it needs state), it stays custom and the two effects share the
one function. The table never holds two functions that do the same thing.

### 8.5 What would rightly need it

- Sparks that **bounce** off the floor and the walls of the room they are in (collision,
  the perceived map).
- A swarm of motes that **follows a creature** as it moves and regroups (chasing, state).
- A creature **dissolving into the pixels of its own glyph** (the atlas's pixels).
- Smoke that **pools** under a roof and spreads along the walls (the map, state).
- Leaves or ash that fall, **land**, and lie for a while where they landed (state).

What would not: gathering mana (`ring` and `radial`), a ring that grows (`scale`), drops and
their rings (`then`), rain under eaves (`clip`), anything that only wants another colour
(`tint`).

**It is built with its first effect, not before.** This design fixes its rules and its
interface; `render/custom.rs` and `custom::push` arrive in the PR of the first approved
custom effect. Until then nothing is on the path and nothing needs it (§5).

## 9. Drawing

### 9.1 Order

The particle pipeline draws twice from the same emitters, as the glow does from its quads.
The free glyphs are drawn in two parts, split at an index the client gives (one number in
their parameters): what it pushed before the flames and the spell effects, and those.

```
map console
glow's halos
particles, layer "under"     ← new
free glyphs, first part      (creatures, marks, missiles, custom particles)
particles, layer "over"      ← new
free glyphs, second part     (standing flames, spell effects' glyphs)
glow's glints
tint
(the screen pass of #2263: bloom, exposure)
UI console
```

This is today's order. Today particles are free glyphs: `ui/effects.rs` and `ui/rain.rs` push
theirs before the creatures; a missile's embers come after the missiles and before the
flames; a spell's particles come just before that spell's own glyphs ("embers fly out from
behind the glyphs"). Two small differences remain: when two spells run at once, the second
one's particles are now under the first one's glyphs instead of over them; and within a
layer the order is by kind, in the data's order, instead of by producer. Particles are
sparse and mostly translucent; the captures of §10 are the check.

### 9.2 Light

A particle is lit once, at its middle, in the vertex shader, as today (not per pixel).

- **`glow` above 0**: not shaded. Its colour is multiplied by `1 + glow × gain` and by the
  spell darkening's `keep`. With the `glow` switch off the gain is 0 and it stays in range.
- **`lit`**: shaded by `light_at` and `shade` of `lighting.wgsl`, the functions the map
  console uses, at the particle's middle (or its home cell where that point is unlit), with
  the terrain's readability floor, darkened as the map is; then clamped to display white, so
  light alone never makes a particle bloom.
- **neither**: its colours as written. Spell particles also skip the darkening (`UNDIMMED`).

The particle shader reads the light texture the frame already carries. The Rust mirror of
the lighting is no longer used for particles (free glyphs and the CPU path still use it),
and whatever #2243 makes of `light_at`, particles follow.

### 9.3 Masks

The vertex shader reads the mask at the cell under the particle's middle and drops the
particle unless every `over` bit is set (or, for a `MARKED` emitter, the cell is marked).
With `clip` the fragment shader does the same at each pixel. A field also reads the mask at
each cell before spawning there, and `when.light` reads the light. Every bit is set from
perception and only on cells in sight, so the hard rule holds by construction: the engine
cannot show a particle where the client did not say the player sees.

### 9.4 Emitters over time

The client keeps the list and sends it when it differs from the last one sent:

- the **view or the turn changed**: terrain, object, and creature sources and the mask are
  read again (the scans `ui/effects.rs::Sources` caches today);
- a **burst or a trail starts or runs out**: a row is added with its `span`, and removed one
  `life` after its end;
- an emitting **creature slides**: its row's `origin` follows it, so the list goes each
  frame for a tenth of a second. A few hundred rows of 80 bytes; today's free glyphs for the
  same scene are larger every frame;
- a **condition** changed: the row's `span.y` is set to now, and the row removed a life
  later.

A burst with frozen visual time is shown 0.15 s old, as today (`FROZEN_BURST_AGE`): the
client sets its start so.

### 9.5 Determinism

**Visual only.** No rule reads a particle, a kind, or the hash; nothing here reaches
`ascmearc-core`'s state or its random streams. Kinds are not in the content fingerprint.

**One integer hash, the same on both sides.** WGSL has no 64-bit integers, so today's
SplitMix64 cannot run in the shader as it is. It is replaced, on the CPU first, by a 32-bit
counter hash both sides compute exactly (integer multiply, shift, and exclusive-or wrap the
same way in Rust and WGSL):

```
mix(x):  x ^= x >> 16;  x *= 0x7feb352d;  x ^= x >> 15;  x *= 0x846ca68b;  x ^= x >> 16
draw(key, slot, n) = mix(mix(mix(mix(key.lo) ^ key.hi) ^ slot) ^ (n × 0x9e3779b9))
unit = (draw >> 8) / 2^24
```

`n` numbers the random draws of §3.3, each fixed for good (0 the birth, 1 the life, 2 the
glyph, …). Each is computed by itself, so a new field takes the next number and no existing
particle changes. A field's cell mixes its level position into the key. A `then` particle
uses its parent's key and slot and its own range of `n`.

**What is exact and what is close.** Which glyph, which slot, which cell: integers, exact.
Positions and alpha are floats: the GPU may differ from the CPU in the last bits (`sin`,
`exp`, fused multiplies), far below a pixel. Whether a particle is alive is a float test,
but its alpha is 0 at both ends of its life, so a disagreement at the edge draws nothing.

**The CPU reference** lives in the engine crate beside the seam types
(`frontend/particles.rs::evaluate`: a kind row, an emitter row, a slot, and a time in; a
place, a colour, a glyph, and a scale out), plain Rust with no GPU. It is the oracle for the
engine's test (§10, PR 3) and the helper the CPU path calls. It replaces the "change both
together" comment with a test.

**Time.** Visual time is an `f32` of seconds, as today. After some hours of one session its
steps are a few milliseconds, which fast particles (rain) would show as a faint shimmer. It
is today's limit, unchanged by this design; if it is ever seen, the frame's time becomes
whole seconds and a fraction, in the shader's parameters only.

### 9.6 Bloom, exposure, and reduced effects

- **Bloom**: only a `glow` kind exceeds display white, so only those bloom, as today.
- **Exposure** (#2263): the particle passes draw into the scene before the screen pass and
  are measured and dimmed with it, as free glyphs are. The UI is drawn after and untouched.
- **Edges**: the pass has four samples a pixel; a leaning or turned particle gets its edge
  pixels in part, as free glyphs do.
- **`particles` off, or reduced effects**: the client sends an empty emitter list, once. The
  engine has no setting. **`weather` off**: no weather placements. **`motion` off**: no
  trails, bursts at a fixed age, as today.
- **Frozen time**: the frame's time stands still, so the picture does; captures are
  reproducible.

### 9.7 Loading and validation

All of it in `ascmearc-core`, where content is loaded, so a mod's mistake is a load error
that names the mod's file (`ContentFiles::blame`), never a wrong picture or a crash at draw:

- unknown fields are errors (as today); every number is finite and in its range (§3.1);
- `rate` or `count`, not both, and the one its placements' triggers need;
- `life.min ≤ life.max`; alpha points rising from 0 to 1, at most four; `alpha` not with
  `fade_in`, `fade`, or `opacity`; `ring` not with `area`; `radial` only with one of them;
- the 48-particle and 4-slot limits; at most 256 kinds and 8 content masks;
- `then` names a burst kind of `count = 1` that has no `then`;
- a placement's `kind`, masks, weathers, and tag exist; its trigger suits its host (the
  check `content/validate.rs` has today); `where` only on a `field`;
- every glyph is in the atlas's set, as every content glyph is;
- `custom` names an entry of the client's table (checked by the client when it takes the
  content, failing the load the same way).

The engine validates nothing and trusts nothing: a kind index past the table draws nothing,
a mask read outside the texture is clear.

## 10. Migration, in small PRs

Each PR is one step with its own check. "Captures" are `--capture` pictures at several
`--freeze-time` values, posted on the PR before and after, of the scenes named.

| PR | What | How it is verified |
|---|---|---|
| 1 | **Kinds in data.** `assets/data/particles/`, the kind and placement types in core with §9.7's validation, every inline emitter moved to a kind and a placement, the copies folded, `missile_puff` out of the code. The client still evaluates on the CPU, with the old generator | pixel-identical captures and unchanged goldens: only where the numbers live moved. A test loads every kind and placement |
| 2 | **The hash and the reference.** The 32-bit hash; `frontend/particles.rs` with the row types and `evaluate`; the client's CPU evaluation calls it | unit tests of the reference (today's tests of `render/particles.rs`, moved). Individual particles differ, the look does not: captures side by side for the owner; goldens with particles in them are updated here, once, deliberately |
| 3 | **The engine's pipeline**, used by nothing yet: the seam field, the kinds table, the emitter list, the mask, the shader, the two passes, the free glyphs' split | **the reference test**: the vertex stage's result for every built-in kind, several seeds and times, is written to a float texture by a test-only fragment stage, read back, and compared with `evaluate` (place within a thousandth of a cell, alpha within a thousandth, glyph exact). A `bench-frames` row |
| 4 | **Point emitters cross**: ambient, obstacle, step, toggle, break, attack. `ui/effects.rs::emit` becomes placement only | captures of the hub, the sconces, the stream, a door, a splash, before and after: the same particles in the same places (PR 2 made them comparable). The golden compare within its tolerance |
| 5 | **Trails and spell bursts**: flight, impact, linger, the puff, the `marked` mask | captures of `effect:fireball@30,14`, a frost ray, a burning arrow in flight, across freeze times |
| 6 | **Rain**: fields, masks, `clip`, `lean`; `ui/rain.rs` becomes the mask | captures of the garden in rain at an eave and at a wall, at `--scale 1` and `--window 2560x1440 --scale 2`; `bench-frames` in heavy rain before and after |
| 7 | **The deletion** (below) and the docs | `cargo xtask docs-check`; the workspace builds with nothing left unused |
| 8… | **Additions, each with its effect**: `when` and `creatures` with breath (#2258's first batch); `when.light` with motes; content masks with fireflies; `then` with drips; `ring`, `radial`, and `cast` with gathering mana | each idea's own captures, and the reference test, which covers every field |

`tint`, `jitter`, `drag`, `scale` over life, `pick`, and the alpha curve are in the row from
PR 2: they are a line each in `evaluate` and the shader, and leaving room for them later
would change the row's layout twice.

**What is deleted at the end** (PR 7):

- `render/particles.rs`: `ambient`, `trail`, `burst`, `particle`, the SplitMix `Rng`, and
  `Particle`. What is left of the module is the packing of kinds and emitters into rows.
- The four scratch buffers of particles in `ui/presentation.rs`, and the per-frame loops
  that light and push particles in `ui/effects.rs`, `ui/rain.rs`, `ui/missiles.rs`, and
  `ui/spells.rs`.
- `ui/rain.rs`'s `rain`, `MAX_PARTICLES`, and the leans; `Wet` stays as the `sky`,
  `ground`, and `still_water` bits' maker.
- The sky mask of the free-glyph layer: `free_glyph::SkyMask`,
  `FreeGlyphs::push_under_sky`, `frontend::FreeGlyphs::sky`, `GLYPH_SKY`, the shader's `sky`
  texture and its two parameters. And `FreeGlyph::slant`, which only rain used.
- `ui/missiles.rs::puff`.
- The old emitter struct (`content::ParticleEmitter`) and the weather's three fixed slots
  (`drops`, `splash`, `ripples`).

`docs/dev/rendering.md` ("Particles", "Rain"), `docs/dev/client.md` ("The frame", "The
engine's renderer"), `docs/dev/content.md`, and `docs/dev/mods.md` are rewritten in the PRs
that change what they describe.

## 11. Costs and limits

Estimates from the code and the numbers in `docs/dev/client.md`; PR 3 and PR 6 measure.

**What crosses the seam.**

| | Today | After |
|---|---|---|
| An idle frame with sconces and dust | every live particle: 384 bytes each, each frame | the parameters: under 100 bytes |
| Heavy rain | up to 3000 particles: 1.15 MB a frame | the parameters; the three field rows crossed once |
| A step (the view scrolls) | the same as any frame | the emitter list (a few hundred rows of 80 bytes) and the mask (about 12 KB) |
| The kinds table | not there | 240 bytes a kind, about 60 of them, once |

**What the CPU does each frame.** Today: every slot of every emitter is hashed and tested,
every live particle lit and packed. After: nothing, unless the emitter list changed.

**What the GPU does.** Six vertex runs for each instance, live or not; most end after one
texture read and one hash. For a view of 100 by 50 cells:

| Scene | Instances | Of them alive |
|---|---|---|
| The hub: a dozen sconces, some braziers, 200 cells of dusty floor | about 500 | about 60 |
| A fireball as it lands | about 400 more for a second | about 250 |
| Heavy rain over the whole view (three fields, two slots a cell, the margin) | about 38 000 | about 700 |
| The limit | 262 144 | |

The pixels drawn are the same as today's. The vertex work in rain is new: about 230 000
short runs a frame, which a GPU that draws the frame in 0.76 ms does not notice. It is the
one number to watch on a slow machine and in the browser. If PR 6 measures it as too much,
the client cuts a field's rectangle to the box around its mask's cells, with no change to
the seam; a wall of the limit lower down is the fallback after that.

**Memory on the GPU**: the kinds table at most 61 KB, the emitters at most 328 KB, the mask
about 12 KB. Two more pipelines (the output's format and the HDR one).

**Code.** About 150 lines of WGSL, 250 of engine Rust with the reference, and the core's
types and validation; about 600 lines leave the client in PR 7.

**What it does not buy.** Particles are not what a frame costs today (bloom is). The gains
are the megabyte a frame in rain, emitters that modders write without touching code, masks
and conditions for the FX work, and one place where a particle's look is decided.

## 12. Questions for the owner

1. **The new hash moves every particle once** (PR 2). The look is the same in kind and
   density, but no individual spark is where it was, so goldens with particles in them are
   updated in that PR. It cannot be avoided if the GPU and the CPU are to agree. Accept?
2. **`then`**, the one follow-up (a drop, then its ring). It is the nearest thing to a
   language in the vocabulary. Proposed: accept it at one step, one particle, for good. The
   other choice is that drips' rings do not line up with their drops, or drips go to the CPU
   path.
3. **Should rain use it?** With `then`, a splash could appear where its drop lands, instead
   of on its own beat as today. It changes rain's look a little. Proposed: no, keep today's
   rain; decide after seeing drips.
4. **`tint`**: one sparkle kind and a colour for each of the sixteen casters, or sixteen
   kinds as now? Proposed: tint, and a caster keeps its own kind where a tint does not match
   its capture.
5. **Named kinds in their own folder** (`assets/data/particles/`), placements naming them by
   id, instead of emitters written inline as today. It is what lets the engine hold a table
   and what folds the copies; it costs a modder one more file to look in. Proposed: yes.
6. **The limits** of §4.3 (256 kinds, 48 particles an emitter, 4096 emitters, 262 144
   instances) and what gives way first (ambient terrain, farthest first; never bursts,
   spells, creatures, or weather). Proposed as written.
7. **The CPU path's bounds**: at most 8 custom effects and 256 custom particles a frame;
   built only with its first effect; a mod may place one but not make one. Proposed as
   written. Is there a custom effect already in mind that should be its first?
8. **The spell effects' glyphs stay on the CPU** (§5.7): a fireball's cells and a bolt's
   strokes are not particles and are not moved by this design. Proposed: leave them; an
   "effects as data on the GPU" design is a separate question for later, if ever.
