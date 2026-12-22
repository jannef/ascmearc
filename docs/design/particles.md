# Ascmearc — Particles as data, drawn by the engine

Design for #2268, written against `origin/main` at 48b6d222c (the game on its own engine, Bevy
gone). **Built through §10's PR 8** (2026-12-02): the old CPU path is gone and the current
truth is `docs/dev/rendering.md` "Particles" and "Rain", `docs/dev/client.md` ("The frame",
"The engine's renderer"), `docs/dev/content.md`, and `docs/dev/mods.md`. §10's row 9, the
additions, continues under #2258 and #2268 (`then` is built with drips); §1 describes the game before PR 1.

**Revised 2026-12-01**, with the owner's approval, after the comparison with cocos2d, libGDX,
and Godot on PR #2269: continuous emitters start warm (§9.4), `follow` (§3.1, §9.4), one
meaning for each shape of value (§3), fading as one curve (§3.1), a field kind's reach checked
at load (§9.7), and the renames `fade` → `fade_out` and `spread` → `velocity_jitter`. The
limits are no longer the CPU path's caps or constants: they are data, the guard is fill, and
a player setting scales them (§4.4, §11). The owner's answers are in §12.

**Revised again 2026-12-01**: the owner took in all five candidate fields that the previous
revision costed ("just include them all"): `orbit`, `shade`, `stagger` (§3.1), `then` of up to
four particles (§3.1), and `density` on a placement (§3.2). They fit the rows as they were
(§4.3), and §7 records them as the owner's exception to its rule 1. The same day the owner
allowed `then` **chains**: a follow-up may have its own, as deep as the limits file's
`chain_depth` (3 shipped), and a cycle is refused at load (§3.1, §4.3, §9.7, §11); the
player's graphics quality cuts chains shorter, each choice's depth in the limits file too
(§4.4).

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
stay where they are (§5.7).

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
12. The owner's answers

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
| **Kind** | how one sort of particle is born, moves, and looks: a row of numbers | data (`assets/data/looks/particles/`) | when the content, the palette, or the atlas changes |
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

**One shape, one meaning.** A pair of numbers in brackets means one of two things, and the
field decides which, never the kind that uses it:

- On a field that is a place or a motion on the two axes (`offset`, `area`, `velocity`,
  `velocity_jitter`, `wander`) it is `[x, y]`. Such a field never takes a single number.
- On every other number field that takes a pair (`life`, `ring`, `radial`) it is `[min, max]`,
  **always a random range**: each particle draws its own value, uniform in it. A single
  number there means exactly that number.

Nothing else is written as a bare pair. A value that changes over the life is a table with
names (`scale = { from = 0.4, to = 0.7 }`, the points of `alpha`) or a list of colours, and a
pair on a field that offers no range (`scale = [0.4, 0.7]`) is refused at load with the shape
to write instead (§9.7).

### 3.1 A kind

**Emission.** A kind is continuous or a burst, never both.

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `rate` | number | 0 or more | 0 | continuous: particles a second (a field: a second for each cell). One is born in each time slot of `1 / rate` seconds |
| `jitter` | number | 0 to 1 | 1 | how much of its slot a birth may wander: 1 is anywhere in it (today's look), 0 is a steady beat with each emitter on its own phase |
| `count` | integer | 1 to the emitter limit; 1 to 4 on a `then` child | 0 | a burst: particles at once |
| `stagger` | number | 0 to 2 | 0 | a burst only: seconds its births are spread over, each particle at its own moment in them. 0 is all at once (today) |
| `life` | number or `[min, max]` | 0.02 to 30 | required | seconds a particle lives. One number means exactly that; a range gives each particle its own, uniform in it |

`jitter` alone is always the birth's timing; the velocity's variation is `velocity_jitter`.

`rate × life` (the longest life) is below the **emitter limit**, and on a field below the
field's slots (§4.4: shipped as 1024 and 4, both data). A kind over them is refused at load
instead of being cut short in silence.

Today's code shortens every life by a hidden rule: a life of `n` is drawn from 70 % to 100 %
of `n` (`render/particles.rs::LIFE_JITTER`). The vocabulary has no hidden rule. The migration
writes it out, `life = [0.7 n, n]`, in every kind it moves, so nothing changes on screen and
a modder who writes `life = 1.0` gets one second.

**Where it is born.**

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `offset` | `[x, y]` | ±8 | `[0, 0]` | from the source's cell |
| `area` | `[x, y]` | 0 to 8 | `[0, 0]` | a random offset in a box, ± per axis |
| `ring` | number or `[min, max]` | 0 to 8 | none | instead of `area`: a random point at this distance from `offset`, any direction. Measured on screen in cell heights, so the ring is round |
| `follow` | boolean | | `true` | when its source moves, whether the particles already in the air move with it (an aura). `false`: each stays where it was born (a torch's smoke behind the kobold that carries it). §9.4 has the rule; it matters only on a source that moves, a creature |

**How it moves.** In closed form, so any moment can be computed without the ones before it.
The formulas are chosen to look right, not to be physics: no rule of the game reads a
particle, so nothing depends on a spark's path being a real body's. What must hold is that a
particle's moment is a function of its age and its random numbers and nothing else (so the
picture does not depend on the frame rate and `--freeze-time` repeats it), and that the GPU
and the CPU reference compute the same function (§9.5).

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `velocity` | `[x, y]` | ±64 | `[0, 0]` | cells a second at birth |
| `velocity_jitter` | `[x, y]` | 0 to 64 | `[0, 0]` | random variation of the velocity, ± per axis: a box around `velocity`, not a cone's angle |
| `radial` | number or `[min, max]` | ±64 | 0 | speed away from `offset` along the line to where it was born (negative: toward it). Needs `area` or `ring` |
| `gravity` | number | ±64 | 0 | cells a second², down; negative rises |
| `drag` | number | 0 to 32 | 0 | how fast it loses speed, per second: after `1 / drag` seconds about a third is left |
| `wander` | `[x, y]` | 0 to 4 | `[0, 0]` | a slow drift to and fro, in cells: a sine on each axis, each particle on its own phase, the two axes out of step. `[s, 0]` is today's `sway` |
| `wander_rate` | number | 0 to 8 | 0.35 | its cycles a second |
| `orbit` | number | ±4 | 0 | turns a second round `offset` (negative: the other way), measured on screen so a circle is round. Needs `ring` or a non-zero `area`: the particle's arm from `offset` turns, `radial` lengthens or shortens it. 0 is no turn (today) |

**How it looks.**

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `glyphs` | string | 1 to 8 glyphs | required | the glyphs to draw |
| `pick` | `"random"` or `"life"` | | `"random"` | one glyph for each particle, or the glyphs in turn over its life (`*` then `+` then `·`) |
| `colors` | list of `"#rrggbb"` | 1 to 4 | required | colour over the life, evenly spaced stops, blended in linear light. Through the palette, as every content colour |
| `shade` | number | 0 to 0.5 | 0 | each particle up to this share brighter or darker than the colours, fixed for its life: brightness only, never hue, alpha untouched. 0 is every particle alike (today) |
| `fade_in` | number | 0 to 1 | 0.1 | the first share of the life spent appearing |
| `fade_out` | number | 0 to 1 | 0.5 | the last share spent fading out |
| `opacity` | number | 0 to 1 | 1 | the most opaque it gets |
| `alpha` | list of `{ t, a }` | 2 to 4 points | none | the opacity curve written out, instead of the three above: opacity `a` at up to four moments `t` of the life (`t` from 0 to 1, rising), straight lines between |
| `scale` | number or `{ from, to }` | 0.1 to 4 | 1 | glyph size against a cell, about the cell's centre. `{ from = 0.4, to = 0.7 }` grows or shrinks it over the life. Never a pair: no random size is offered |
| `lean` | `"none"`, `"shear"`, `"turn"` | | `"none"` | `"shear"`: sheared so an upright stroke lies along the kind's `velocity`, one slant for every particle of the kind (rain). `"turn"`: turned so the glyph's right side points the way that particle is moving at that moment (a spark arcing over under `gravity`) |
| `glow` | number | 0 to 1 | 0 | how much it glows: its colour goes past white and blooms. A glowing particle is a light and is not shaded |
| `lit` | boolean | | `true` | whether the world's light shades it (ignored with `glow`): unlit particles show their colours as written |

**Fading is one curve.** There are two ways to write a fade and one thing that is drawn.
`fade_in`, `fade_out`, and `opacity` are a shorthand, and the loader turns them into the
curve before anything else sees them:

```
alpha = [{ t = 0, a = 0 }, { t = fade_in, a = opacity }, { t = 1 − fade_out, a = opacity }, { t = 1, a = 0 }]
```

The kind row, the shader, and the reference know only the four points; there is no second
implementation to drift. Both ways are kept because they serve different kinds: nearly
every kind wants "appear, hold, fade", and three plain numbers with good defaults are easier
to write and to read than four points; the curve is for the few shapes the three cannot say
(a flicker, a second pulse, a hold and a sudden end). So that the shorthand is exact,
`fade_in + fade_out` is at most 1 (today's code multiplies the two ramps, which is the same
curve wherever they do not overlap, and no emitter today overlaps them: 0.1 and at most 0.8).
A `fade_in` or `fade_out` of 0 leaves that end at `opacity`. A kind that writes `alpha` and
any of the three is refused. Before the first point and after the last the curve holds their
values.

**`lean = "turn"` follows the particle, `"shear"` the kind.** A turned particle points along
its own velocity at its age: the derivative of `moved` and of the turned arm (§3.3), which
have its `velocity_jitter`, `radial`, `gravity`, `drag`, and `orbit` in them, turned by the emitter's `down` and
measured on screen. `wander` is left out of it (a slow drift should not swing the glyph), and
a particle that is standing still is upright. A sheared particle uses the kind's `velocity`
as written, so rain keeps one slant however each drop's speed varies.

**Where it may show.**

| Field | Type | Default | Meaning |
|---|---|---|---|
| `over` | list of mask names | `["seen"]` | the particle is drawn only while its middle is over a cell with all of these; never empty (refused at load) |
| `clip` | boolean | `false` | also cut it off pixel by pixel at such a cell's edge (rain at an eave) |
| `layer` | `"under"` or `"over"` | by its trigger (§3.2) | under the creatures, or over them and the missiles (and under a spell effect's own glyphs, §9.1) |

**Follow-ups: chains, up to four a step.**

| Field | Type | Default | Meaning |
|---|---|---|---|
| `then` | a kind's id | none | where and when each particle of this kind dies, the named kind's `count` of particles are born there (a drop, then its ring). That kind is a burst of `count` 1 to 4. It may have a `then` of its own: a **chain**, at most `chain_depth` steps below the kind an emitter emits (the limits file, §4.4; 3 shipped), and never reaching a kind already in it. The new particles take nothing of the old one's velocity: each moves as its own kind says |

`then` gains no field of its own: how many follow a death is the child's `count`, and a
child may `stagger` them after its parent's death. A chain is a line, not a tree of
choices: each kind names at most one follow-up, every particle of it has the same
follow-ups, and nothing chooses between kinds. A follow-up is left where it is born,
whatever its own `follow` says (as a trail's particle is): its parent's death is a place, not
the source.

The emitter's kind is the chain's **root**, level 0; the kind its `then` names is level 1,
and so on. A particle of level `n` exists only if every ancestor does: a root slot, then
one child `j₁` of the level-1 count, then `j₂` of the level-2 count, … The path `j₁ … jₙ`
names it.

The player's graphics quality may draw fewer levels than the content writes: the depth drawn
is the smaller of the content's `chain_depth` and the setting's (§4.4). A level cut off is
not drawn; the levels above it are drawn exactly as they would be.

That is the whole vocabulary of a kind: its `id` and 33 fields (30, and `orbit`, `shade`,
`stagger` since the owner took them in on 2026-12-01).

### 3.2 A placement

A placement is written on the thing that emits, where emitters are written today, and names
a kind.

| Field | Type | Range | Default | Meaning |
|---|---|---|---|---|
| `kind` | a kind's id | | required | what is emitted |
| `on` | a trigger | | `"ambient"` | when (the table below) |
| `where` | list of mask names | | required on a `field` | `field` only: the cells it spawns on; never empty (refused at load) |
| `when` | a table | | none | conditions; all must hold (below) |
| `tint` | `"#rrggbb"` | | white | multiplies the kind's colours, so one kind serves in many colours (casters' sparkles). The code gives it instead where the colour comes from the game (a spell's school) |
| `density` | number | above 0, at most 1 | 1 | the share of the kind's particles this placement shows: each slot is kept or dropped by a draw of its own, so the particles kept at 0.4 are among those kept at 0.7. 1 drops none (today). The code may give it instead, as it may a `tint` (a weather's strength, a fire burning down) |

Six fields (and a `creatures` placement's `tag`); `density` since the owner took it in on
2026-12-01. **A change of `density` pops**: the particles between the old and the new value
appear or vanish at once, mid-life, while the ones both keep do not move. The owner's choice
(2026-12-01): kept as it is, with no stepping or fade of the change.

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
live out their lives: nothing pops (unlike a change of `density`, above).

### 3.3 What the numbers add up to

For a particle of age `a`, with the random numbers of §9.5 (`u` a number from 0 to 1, `s` from
−1 to 1), the engine computes, and nothing else:

```
keep    = u ≤ density                                   else the slot draws nothing (its own draw, before the rest)
birth   = (slot + phase + u × jitter) / rate            a burst: the emitter's start + u × stagger
life    = life.min + u × (life.max − life.min)          alive while 0 ≤ a < life;  x = a / life
start   = offset + s × area                             or the ring's point
v       = velocity + s × velocity_jitter                the motion of the whole
arm     = (start − offset) + radial × dir × a′          dir: from offset to start;  a′ = a, with drag k: (1 − e^(−k a))/k
moved   = v × a + ½ × gravity × a²                      with drag k:  (v − g/k)(1 − e^(−k a))/k + (g/k) a
heading = d/da (moved + rotate(arm, 2π × orbit × a))  for `lean = "turn"` only. `moved`'s part: v + gravity × a, with drag k:
                                                        v e^(−k a) + (g/k)(1 − e^(−k a)); the arm's: its `radial` and its turn
drift   = wander × sin(2π (wander_rate × a + phase))    y at 0.73 of the rate, its own phase
source  = where the emitter is now                      `follow = false`: where it was at `birth` (§9.4)
place   = source + turned(offset + rotate(arm, 2π × orbit × a) + moved + drift)
                                                        rotated on screen; turned so the emitter's y points its `down`
colour  = stops at x × (1 + shade × s) × tint           alpha = the alpha curve at x
glyph   = a random one, or the one at x
scale   = scale.from + x × (scale.to − scale.from)
child j = born at the parent's `birth + life` (+ its own u × stagger), at the parent's place there;  j from 0 to count − 1
```

**A particle of level `n`** computes its birth by computing its ancestors first, from the
root down, in closed form. The root's slot gives its `birth` and `life` (its draws), so its
death, `birth + life`, and its place then. That is the level-1 particle's birth and start;
its own draws (§9.5, keyed by the root's slot and its path) give its life and motion, so its
death and its place then; and so on to level `n`, which then computes itself at the frame's
time. No state, nothing kept: each ancestor is §3.3 evaluated once, at one age (its death).
The cost grows with the depth: a level-`n` particle does the work of about `n + 1`
particles, and each level's instances are its parent's times its count (§4.3, §11). That is
what bounds `chain_depth`.

(`gravity` is on y only, in `moved` and in `heading`. With `orbit = 0` the rotation is the
identity and `offset + arm` is `start` plus its radial motion, slowed by `drag` as before, so
`place` is what it was. `orbit` turns the arm only: the point it circles moves by
`velocity`, falls by `gravity`, and slows by `drag`, and the turning itself does not slow. It
is not the path of a body orbiting under those forces, which has no closed form; it looks
right, and it is a closed form in the age.)

## 4. The layouts: toml, the seam, the GPU

### 4.1 Toml

Kinds live in `assets/data/looks/particles/`, one file a family (`fire.toml`, `water.toml`,
`dust.toml`, `weather.toml`, `spells.toml`), as terrain and creatures have a folder: mods
replace files, so a mod changes one family without copying the rest. Presentation only, as
`effects.toml` is: no rule reads it and it is not in the content fingerprint.

```toml
# assets/data/looks/particles/fire.toml
[[particle]]
id = "sconce_sparks"
glyphs = "'`·"
colors = ["#ffe8a0", "#ff9030", "#802008"]
rate = 0.6
life = [0.35, 0.5]            # today's `life = 0.5`, its hidden rule written out
velocity = [0.0, -1.2]
velocity_jitter = [0.25, 0.3]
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
grid, the glow gain (0 with the `glow` switch off), the spell darkening (`keep` and
`dim`, as the console has), and `chain_depth` (§4.4), which bounds the shader's walk down a
chain. The visual time is the frame's own (`FrameParams`).

`CellMask`: one `Rg8Uint` texel a cell over the map grid and a margin of 4 cells (`margin`,
§4.4; rain is
born above its cell and falls into the view from below its edge): the built-in bits in the
first byte, the content's eight in the second. Outside it every bit is clear.

### 4.3 The GPU

**A kind row** is 240 bytes, fifteen four-number vectors, in a read-only storage buffer. It
has no spare number left: the next field grows it by a vector, to 256 bytes (§7, rule 5).

```wgsl
struct Kind {
    emission: vec4<f32>,    // rate, count, life.min, life.max
    spawn:    vec4<f32>,    // offset, area
    ring:     vec4<f32>,    // ring.min, ring.max, radial.min, radial.max
    velocity: vec4<f32>,    // velocity, velocity_jitter
    forces:   vec4<f32>,    // gravity, drag, wander_rate, jitter
    shape:    vec4<f32>,    // wander, scale.from, scale.to
    look:     vec4<f32>,    // glow, orbit, shade, stagger
    alpha_t:  vec4<f32>,    // the alpha curve's four moments (the loader has already turned
    alpha_a:  vec4<f32>,    // fade_in, fade_out, opacity into it); and its four values
    colors:   array<vec4<f32>, 4>,  // linear RGB, through the palette
    glyphs:   vec4<u32>,    // eight atlas slots, 16 bits each
    flags:    vec4<u32>,    // glyph and colour counts and the switches (`follow` is one);
                            // the `over` mask bits;
                            // the `then` kind plus one; the time slots an emitter of it needs
                            // (a child's `count`, 1 to 4, is its own row's `emission.y`)
}
```

**An emitter row** is 80 bytes, twenty four-byte numbers:

```wgsl
struct Emitter {
    origin: vec2<f32>,   // level cells: the source's cell (a field: its first cell)
    to:     vec2<f32>,   // a trail: where the source ends its flight; else the origin
    span:   vec2<f32>,   // emits from span.x to span.y; a burst goes off at span.x
    down:   vec2<f32>,   // which way its y points: [0, 1] upright, downstream for foam
    tint:   vec4<f32>,   // linear RGB (white: none); w: the trail's easing
    key:    vec2<u32>,   // its 64-bit seed
    kind:   u32,
    flags:  u32,         // TRAIL, FIELD, OVER, UNDIMMED, MARKED (5 bits); a field's `where` bits
                         // (16: the built-in byte and the content's); the placement's `density`
                         // as a byte (255 is 1, keeping every slot); 3 bits spare
    field:  vec4<f32>,   // a field: columns, rows, and its `when.light` range. Any other
                         // emitter: its source's last move, for `follow = false` (where it
                         // came from, when the slide began and ended; §9.4)
}
```

Neither row grew in either revision: `follow` is a switch among the kind's flags and its
move is in a vector only fields used, and the new shapes of `scale`, `life`, and the fade
are the loader's business. The five fields of 2026-12-01 took the kind row's last three
spare numbers (`orbit`, `shade`, `stagger`) and 8 of the emitter row's 11 spare flag bits
(`density`); `then` of up to four, and chains, need nothing: the count is the child's own,
and each kind's flags already name its `then`, so a chain is walked from row to row.

**One pipeline, no vertex buffer.** A particle is an instance of one quad. The emitters come
sorted by kind; for each run of one kind the engine issues one instanced draw of `emitters ×
slots` instances, where `slots = ceil(rate × life.max) + 1` is the number of time slots that
can hold a live particle (a burst: `count`). The vertex shader takes the emitter from
`instance / slots` and the slot from `instance % slots`, computes §3.3, and puts a dead
particle's quad off the screen, where it costs no pixel. A slot whose `density` draw (§3.3's
`keep`) is over the row's density byte ends there, before any other draw. A field is one
emitter drawn as `columns × rows × slots` instances: the cell is `instance / slots`, its key the emitter's
mixed with the cell's level position (so the rain stays put as the camera scrolls), and the
vertex shader reads the mask before anything else.

**Follow-ups: one instanced draw for each level of a chain.** A root kind with `then` is
drawn once more for each level below it, over the same emitters (the run of that root kind):
level `n` with level `n`'s kind row, `emitters × slotsₙ × countsₙ` instances, where

```
slotsₙ  = ceil(rate × Σ over levels 0…n of (life.max + stagger)) + 1      the root slots whose level-n descendants could be alive
          (a burst root: its count)
countsₙ = count₁ × count₂ × … × countₙ                                    the product of the counts along the chain, at most 4ⁿ
```

The instance gives the emitter, the root slot, and the path: `instance % countsₙ` read in
mixed radix, the last level's count fastest. The vertex shader walks the chain from the root
kind's row down `n` times by each row's `then` index (a loop bounded by the parameters'
`chain_depth`), computing each ancestor's death (§3.3, "A particle of level `n`"), then
itself. A root slot that `density` drops has no descendants; an ancestor whose death falls
outside its emitter's span has none either.

So a draw is per (root kind, level), not per kind: a kind that is a follow-up in two chains
is drawn in each, with that chain's ancestors. The client makes the list of draws when the
kinds change, walking each root's chain once; the draws are sorted by layer, then by root
kind and level, so a chain's levels draw in order (a ripple over its splash).

No compute shader, no feedback, no readback, nothing kept between frames: it runs on the
web's WebGPU as it is, and a lost device loses nothing that the next frame does not carry
again.

### 4.4 Limits: data, not constants

The owner, 2026-12-01: the limits of the first draft were far too low, and they should be
configuration. They were today's CPU caps carried over (48 particles an emitter, a few
thousand a frame), and this pipeline has none of the costs those caps were for. A dead slot
is a hash and a quad that covers nothing. What costs is **fill**: every live particle is an
alpha-blended quad about a cell in size. So the counts are generous, the real guard is a
fill budget, and every number is data (§11 has the reasoning and the measurement).

**The limits file.** One small file beside the kinds, loaded and validated with them (§9.7),
replaced by a mod as any file is:

```toml
# assets/data/looks/particles/limits.toml
[limits]
# What the content may ask for. Checked at load; the same on every machine and setting.
kinds = 1024            # kinds in the content
emitter = 1024          # live particles of one emitter: `rate × life` + 1, or `count`; with its whole `then` chain
field_slots = 4         # time slots of one cell of a field: `rate × life` + 1
margin = 4              # cells of mask round the map, and a field kind's reach (§9.7)
chain_depth = 3         # `then` steps below the emitted kind (§3.1): the deepest the content may write

# What one frame may hold. Scaled by the player's graphics quality.
emitters = 16384        # emitter rows
instances = 2000000     # instances, live or not
fill = 4.0              # particle area, in areas of the view
custom = 256            # particles of the CPU path (§8)

# The player's setting: each choice scales the frame's four, and cuts chains at its depth.
[limits.quality.low]
scale = 0.25
chain_depth = 1         # the first follow-up only: a drop keeps its ring

[limits.quality.medium]
scale = 1.0
chain_depth = 2

[limits.quality.max]
scale = 4.0             # no `chain_depth`: the content's own, above
```

These numbers are provisional. PR 3's measurement (§10) sets the ones that ship.

| Limit | What it bounds | Over it |
|---|---|---|
| `kinds`, `emitter`, `field_slots`, `margin`, `chain_depth` | the content | the content fails to load, naming the file (§9.7) |
| a quality's `chain_depth` | how deep a chain is drawn at that setting | the levels below it are not drawn (below) |
| `emitters`, `instances` | a frame's rows, and its vertex work | the drop order below |
| `fill` | a frame's pixels | the drop order below |
| `custom` | the CPU path | `custom::push` stops there |

Three limits are not in the file because the layouts fix them: a kind's 8 glyphs, 4 colours,
and 4 alpha points (the kind row), and the 8 content masks (the mask texture's second byte).

**Fill.** The client estimates each emitter's fill when it builds the list, never each
frame: the particles it expects alive (`rate ×` the mean life, a burst its `count`; a field
that times its cells that have the `where` masks) times a particle's mean area in cells
(`scale²`, averaged over the life when it changes), with each level of its `then` chain
added: that level's particles times the product of the counts along the chain to it
(`countsₙ`, §4.3); and the whole times the placement's `density`. The sum is
divided by the view's area in cells, so the budget reads as layers of particles over the
whole view, whatever the window's size: at `fill = 4.0` the particles of a frame may cover
the view four times over. It counts the whole quad, since a blended quad costs its pixels
whether the glyph's ink is there or not. Because the area goes with `scale²`, small
particles are cheap: a kind at `scale = 0.5` costs a quarter of a cell-sized one, at 0.25 a
sixteenth.

**What gives way** (the owner's answer 6: as written). When a frame's rows, instances, or
fill would pass its budget, the client leaves out ambient terrain emitters, farthest from
the player first, until it fits. Bursts, trails, creatures, and fields are never left out
that way. A field that alone does not fit is not drawn, and the log says so once.

**The player's setting.** The graphics quality, a row of its own in the settings screen (#2539: one setting that any cost may read, the particles first):

| | English | Finnish |
|---|---|---|
| the row | Graphics quality | Grafiikan laatu |
| its choices | Low, Medium, Max | Matala, Keskitaso, Maksimi |

It is `graphics_quality` at the top of the settings file, `"low"`, `"medium"`, or `"max"`; the default is `"max"`. It does two things and
nothing else: it multiplies the four frame budgets by its `scale`, and it cuts `then` chains
at its `chain_depth`. The content's limits are not scaled, so the same content loads on every
setting, and what thins first is the drop order above.

**Chains at each setting** (the owner, 2026-12-01). The depth drawn is the smaller of the
content's `chain_depth` and the setting's (a setting that gives none takes the content's).
A level below it is simply not drawn: its parents live and die as they always do, and no
particle that is drawn changes, since a deeper level never moves a shallower one (§9.5). So
a change of the setting adds or removes whole levels at once, at the moment of the change,
as its budget change already adds or removes whole ambient emitters (the drop order): nothing
else pops mid-life. The cut is the client's: it issues no draw for the levels below
(§4.3), counts none of them in the instance and fill budgets, and sends the depth as the
parameters' `chain_depth`, so the shader's walk is bounded by it too. The shipped caps, and
why:

| Setting | Chain depth | Why |
|---|---|---|
| Low | 1 | the first follow-up is often what makes an effect read (a drip's ring); deeper levels are its trimmings |
| Medium | 2 | every built-in kind's chain fits (the deepest, drips, is 1), so the game looks as made; a mod's third level, the widest and faintest (the counts multiply), is the first thing a cheaper frame gives up |
| Max | the content's (3 shipped) | nothing is cut |

The `particles` switch and reduced effects still turn particles off whatever
the quality is. It is a fixed row of a menu, not a command: no `KeyCommand`, nothing
rebindable. Its text is in `assets/lang/` in English and Finnish, in the PR that adds it.

**The engine holds no limit of its own.** It sizes the kinds table and the emitter buffer to
the lists it is handed, rounded up, and makes a larger one when a list outgrows it; a draw's
instance count is whatever the rows say; the mask is as large as the client made it. It
knows only what the device forces: a list that would pass the device's largest storage
buffer is cut at its end and logged once, and instance counts are 32 bits.

**Ceilings.** The loader refuses a limits file past these, so a typing mistake or a careless
mod cannot make the game ask for gigabytes or hang the GPU for seconds a frame (in the
browser a hung GPU is a lost device):

| Limit | Ceiling | Why there |
|---|---|---|
| `kinds` | 4096 | a table of 1 MB; far more kinds than content has things to emit |
| `emitter` | 65 536 | one emitter's instanced draw stays a small part of a frame's ceiling |
| `field_slots` | 64 | a view of 6000 cells at 64 slots is already 400 000 instances a field |
| `margin` | 16 | the mask grows with it on every side |
| `chain_depth` | 6 | a level-6 particle does the work of seven, and its level's instances are up to 4⁶ = 4096 times its root slots'; past that a chain is a cost, not a look |
| `emitters` | 65 536 | a buffer of 5 MB, well inside the 128 MB a WebGPU device must allow |
| `instances`, after a quality's `scale` | 16 777 216 | a hundred million vertex runs a frame: past what any target draws at 60 frames a second |
| `fill`, after a quality's `scale` | 64 | sixty-four blended layers over the whole view, at four samples a pixel |
| `custom` | 4096 | these are built and lit on the CPU each frame, 384 bytes each |
| a quality's `scale` | 0.01 to 16 | |
| a quality's `chain_depth` | 0 to the `chain_depth` ceiling | 0 draws no follow-up; one above the content's is allowed and means the content's |

**Capacity, not a target.** The art rule is unchanged: effects are subtle. The built-in
content uses about a hundredth of these budgets (§11) and should go on doing so; the room is
for mods, for the rare dense moment, and so that the number that gives way on a slow machine
is a setting the player chooses, not a constant in the code.

## 5. Every emitter today, mapped

The 79 emitters fall into fourteen families. **All fourteen fit the vocabulary; none needs
the CPU path.** Five need something today's emitter struct lacks; each is named below as
*new*. The numbers are today's, so the look does not change.

### 5.1 Ambient, on terrain, objects, and creatures

A sconce, a brazier, lava, the fountain, the dusty floor, the six burning terrains, the
volcano's smoke; a burning arrow lying on the floor; a kobold's torch. As §4.1's sconce.
`sway = s` becomes `wander = [s, 0]`. The six burning terrains share a kind wherever their
numbers are the same (burning grass and a burning web differ only in `rate`: two kinds).
Every `life = n` is written `life = [0.7 n, n]` (§3.1), here and in the families below.

A creature's emitter moves with it while it slides (§9.4). Today all of a creature's
particles jump along with it, which is `follow = true`, the default, so the migration changes
nothing. The kobold's torch smoke is the case for `follow = false`; it changes a look, so it
is its own small step with captures (§10).

The six burning terrains' embers, and the sparks of the sconce and the brazier, are where
`shade` reads best: `shade = 0.15` and each spark is a little brighter or dimmer than the
next, so a fire looks less stamped out. That too changes a look, so the migration leaves
them at 0 and it is a small step of its own with captures (§10). Shading is brightness only,
so the palette holds, and a lit spark is still clamped to display white (§9.2).

### 5.2 Bursts: `step`, `toggle`, `break`, `attack`

```toml
[[particle]]
id = "splash"                 # water, running water; shallow water has its own smaller one
glyphs = "'`,."
colors = ["#b8dcff", "#4f8fe0"]
count = 5
life = [0.315, 0.45]
velocity = [0.0, -2.6]
velocity_jitter = [2.4, 0.8]
gravity = 10.0
offset = [0.0, -0.1]
area = [0.35, 0.1]
scale = 0.6
fade_out = 0.4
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

Every burst here goes off all at once, as today, so the migration writes no `stagger`. A
splash or a puff of door dust with `stagger = 0.05` reads less like one stamp (its drops
leave over a twentieth of a second); that is a change of look, made later with captures if
wanted, never in the migration.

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
life = [0.98, 1.4]
velocity = [0.0, -0.05]
velocity_jitter = [0.3, 0.05]
offset = [0.0, 0.3]
area = [0.4, 0.08]
wander = [0.08, 0.0]
scale = 0.5
fade_out = 0.6
```

### 5.4 Trails: `flight` on a burning arrow and on a fireball's projectile

*New in the emitter row*, nothing new in the kind: `to`, `span`, and an easing. A trail's
particle is born where its source was at that moment, on the straight line from `origin` to
`to`, and stays behind, whatever the kind's `follow` says. The spell's projectile flies
evenly (easing 0); a missile uses the
missile's own easing (`ui/missiles.rs::EASE`), one number.

```toml
[[particle]]
id = "fireball_sparks"
glyphs = "'`·"
colors = ["#fff0a0", "#ff9030"]
rate = 40
life = [0.175, 0.25]
velocity_jitter = [0.6, 0.6]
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
life = [0.7, 1.0]
velocity = [0.0, -0.8]
velocity_jitter = [0.3, 0.2]
gravity = 0.2
area = [0.3, 0.2]
wander = [0.15, 0.0]
scale = 0.9
fade_out = 0.6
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
# assets/data/looks/particles/weather.toml
[[particle]]
id = "rain_drop"
glyphs = "│"
colors = ["#a4b6c8"]
rate = 0.3                    # a second, for each cell
life = [0.098, 0.14]
velocity = [-4.0, 16.0]
velocity_jitter = [0.3, 1.5]
offset = [0.56, -2.24]        # born above its cell, lands in it
area = [0.5, 0.5]
scale = 0.6
fade_out = 0.4
opacity = 0.35
lean = "shear"
over = ["sky"]                # drawn only while its middle is over open sky
clip = true                   # and cut at a roof's or a wall's edge, pixel by pixel

[[particle]]
id = "rain_splash"
glyphs = "·"
colors = ["#9aacbe"]
rate = 0.1
life = [0.175, 0.25]
velocity = [0.0, -1.5]
gravity = 10.0
offset = [0.0, 0.2]
area = [0.4, 0.2]
scale = 0.6
fade_out = 0.6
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

Rain's cap of 3000 particles a frame goes: the density is the data's, the limits §4.4's.

Rain is also what §9.7's reach check is for. A drop is born up to 2.74 cells above its own
cell and up to 1.06 to its side (heavy rain: 3.02 and 1.13), and falls into it: inside the
mask's margin of 4, so a drop whose cell is just off the view is still drawn as it crosses
the edge. A mod's rain that falls from higher than the margin is refused at load instead of
popping in.

The owner's answer (§12): rain stays as it is today, its splashes on their own beat, not tied
to the drops.

**Light and heavy rain keep kinds of their own in the migration**: today they differ in more
than number (heavy rain's drops are faster, larger, and more opaque, its ripples more opaque,
its splashes thrown higher), so sharing kinds would change a look. The numbers, though, are
nearly a third of each other's: light rain's rates are 0.3, 0.1, and 0.12 to heavy rain's
0.9, 0.3, and 0.35. Should the two ever be made one set of kinds, that is `density`: heavy
rain places them at 1, light rain at 0.33, and the code could give the density from the
weather's strength instead. Light rain's drops are then a subset of heavy rain's, so a
weather that worsens adds drops among the falling ones. A change of density pops the
particles between the two values (§3.2); for rain, a tenth of a second of life, it does not
show. That is a change of look with its own captures, not part of the migration.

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
life = [0.56, 0.8]
velocity = [0.1, -0.4]
drag = 2.0
offset = [0.2, -0.3]
scale = { from = 0.4, to = 0.7 }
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
fade_out = 0.3
scale = 0.5
glow = 0.6

[[placement]]
kind = "firefly"
on = "field"
where = ["sky", "grass"]
when = { sun = "down", weather = ["clear"], temperature = { min = 10 } }
```

**4.14 Drips.** *New*: `then`. The ring must appear where the drop ends, which two unlinked
kinds cannot promise at one drop every eight seconds. The ring is one (`count = 1`): rings
at one point would draw over each other. Where a drip lands on stone rather than in a pool,
`then = "drip_splash"`, a burst of `count = 3` small drops thrown up and out, is the same
mapping with up to four follow-ups; it waits for the FX design to want it.

**A chain, as a mod might write it.** No approved effect is a chain yet, and rain stays as
it is (§12, answer 3). A firework: a shell rises, bursts into four sparks, each spark drops
two embers as it dies, and each ember leaves a wisp of smoke. Depth 3, the shipped
`chain_depth`; up to 1 × 4 × 2 × 1 = 8 smoke wisps for each shell.

```toml
[[particle]]
id = "firework_shell"         # level 0: the emitted kind
glyphs = "'"
colors = ["#fff0c0"]
count = 1
life = 0.6
velocity = [0.0, -9.0]
gravity = 8.0                 # slows to its top as it dies
scale = 0.5
glow = 0.8
then = "firework_spark"

[[particle]]
id = "firework_spark"         # level 1: four at the shell's top
glyphs = "*+·"
pick = "life"
colors = ["#ffe080", "#ff6040"]
count = 4
life = [0.5, 0.7]
ring = 0.1
radial = 3.0
drag = 2.0
gravity = 1.5
shade = 0.15
glow = 0.7
then = "firework_ember"

[[particle]]
id = "firework_ember"         # level 2: two where each spark burns out
glyphs = "·"
colors = ["#ff9030", "#802008"]
count = 2
stagger = 0.1
life = [0.4, 0.6]
velocity_jitter = [0.3, 0.2]
gravity = 3.0
scale = 0.5
glow = 0.4
then = "firework_smoke"

[[particle]]
id = "firework_smoke"         # level 3: a wisp where each ember dies; no `then`
glyphs = "░"
colors = ["#5a524c"]
count = 1
life = [0.8, 1.2]
velocity = [0.0, -0.3]
wander = [0.1, 0.0]
scale = 0.8
opacity = 0.25
lit = false
```

Drawn as four draws over the shells' emitters (§4.3): level 0 with 1 instance a shell,
level 1 with 4, level 2 with 8, level 3 with 8. A level-3 wisp computes the shell's top, its
spark's death, and its ember's death before itself. Had `firework_smoke` named
`firework_shell` as its `then`, the load would fail: "particle kinds form a cycle:
firework_shell → firework_spark → firework_ember → firework_smoke → firework_shell".

```toml
[[particle]]
id = "drip"
glyphs = "'"
colors = ["#a8c0d8"]
rate = 0.0001                 # about one on screen every eight seconds
life = 0.3                    # exactly: every drop falls the same way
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
scale = { from = 0.4, to = 0.8 }
opacity = 0.4

[[placement]]
kind = "drip"
on = "field"
where = ["ground"]
when = { level = ["dungeon"] }
```

**4.15 Gathering mana.** *New*: `ring`, `radial`, `orbit`, `stagger`, the `cast` trigger;
the tint is the spell's school colour (`data/looks/spell_glow.toml`), given by the code. No "run
backwards" is needed. `orbit` makes the drawing in a slight spiral (under a tenth of a turn
over a mote's life), and `stagger` lets the five arrive one after another instead of as one
shrinking ring.

```toml
[[particle]]
id = "gathering_mana"
glyphs = "·"
colors = ["#ffffff"]          # the school's colour comes as the tint
count = 5
life = 0.15                   # exactly, so each one arrives
ring = [0.8, 1.1]
radial = -6.5                 # drawn in: reaches the caster as it fades
orbit = 0.5                   # half a turn a second round the caster: a slight spiral
stagger = 0.1                 # born over a tenth of a second, so they arrive in turn
scale = 0.5
fade_in = 0.2
fade_out = 0.3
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
| Follow-ups of more than four a step, chains deeper than `chain_depth`, cycles | each step is up to 4 follow-ups and each level multiplies the instances (§4.3); a cycle would never end, and is refused at load naming it |
| Branching logic in a chain: a follow-up chosen by chance or by a condition, two kinds after one, a number computed from the parent | a chain is a line of kinds with fixed counts. No expressions, no choices: those are a language again |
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
5. It fits the rows. The kind row has no spare number left (§4.3), so the next kind field
   grows it by a vector, to 256 bytes, and the PR says so; the emitter row has 3 spare flag
   bits.

A request that fails 2 or 3 is refused, or goes to the CPU path if it passes §8.1.

**The owner's exception, 2026-12-01.** `orbit`, `shade`, `stagger`, `then` of up to four
(and, the same day, its chains), and `density` joined the vocabulary without an approved effect that needs them ("just
include them all"): the owner waived rule 1 for these five, once. They meet rules 2 to 5.
Every other field still needs all five rules.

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

**Limits.** At most `custom` custom particles in a frame (§4.4's limits file; shipped as
256), all effects together: `custom::push` stops there. These are built, lit, and uploaded
on the CPU each frame, so this one number is small on purpose. At most 8 entries in `CUSTOM`,
held by a test: that is a rule about code, not a budget, and raising it is a reviewed
change, not a side effect.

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

What would not: gathering mana (`ring`, `radial`, `orbit`), a vortex at a portal (`orbit`),
a ring that grows (`scale`), drops and their rings or splashes (`then`), a fire burning down
(`density` from the code), rain under eaves (`clip`), anything that only wants another colour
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
  `life` after its end (a burst with `stagger`: `life.max + stagger` after it; with a `then`
  chain, the `life.max` and `stagger` of every level added);
- an emitting **creature slides**: for a kind that follows its source (the default) its
  row's `origin` follows it, so the list goes each frame for a tenth of a second. A few
  hundred rows of 80 bytes; today's free glyphs for the same scene are larger every frame.
  For a kind that does not follow, the row goes once, when the slide starts (below);
- a **condition** changed: the row's `span.y` is set to now, and the row removed a life
  later;
- a placement's **density** given by the code changed: the row's density byte is rewritten.
  The particles between the two values appear or vanish at once (§3.2, the owner's choice);
  the others do not move.

A burst with frozen visual time is shown 0.15 s old, as today (`FROZEN_BURST_AGE`): the
client sets its start so. A staggered burst then shows the particles born by that age.

**Continuous emitters start warm.** An `ambient`, `obstacle`, `field`, or `creatures` row
that is new because the view scrolled, a level was entered, or the player came to see its
source gets `span.x = −∞` (the float's negative infinity: `span.x` is only ever compared with
a birth). Its slots come from visual time itself, so the sconce round the corner is already
burning and the rain already falling when first seen, as `render/particles.rs::ambient`
draws them today. Nothing is simulated to get there: the particle born two seconds ago is
computed as any other is. Other systems pay for this with a warm-up pass; here it is the
absence of a start.

One case starts at "now": a `when` condition that did not hold for that source on the turn
before, on the same level, and holds now (the sun sets, the frost comes, a creature walks
within `within`). Its row gets `span.x` = now, and its particles appear one at a time, each
with its own fade in. The client keeps each placement's last answer to tell the two cases
apart; a source it has no answer for from the turn before is warm. A field's `when.light` is
tested by the GPU for each cell and has no start at all.

**A kind that does not follow** (`follow = false`). Each of its particles is drawn from
where its source was when that particle was born, as a trail's is. The row carries the
source's last move in the vector only a field uses otherwise: where it came from, and the
visual times its slide began and ended; `origin` is where it was going and now is. The
source's place at a time `t` is

```
P(t) = from + (origin − from) × ease(clamp((t − began) / (ended − began), 0, 1))
ease(x) = 1 − (1 − x)³          the slide's curve, `ui/motion.rs::ease_out`
```

and a particle's source is `P(birth)`. `birth` is already a function of the key and the slot
(§3.3), so the place is a function of the row, the slot, and the time: closed form, no
state, nothing kept from the frame before. A particle born before the slide is drawn from
`from`, one born during it from a point on the way, one born after it from `origin`, each
for its whole life, at any frame rate and with time frozen. A source that has not moved has
`from = origin`. The curve is written once more in the shader and in the reference, and the
reference test covers it.

The row remembers **one** move. When the creature moves again, every particle born before
the new move began is drawn from that move's start, so smoke older than one step is pulled
along a step behind its creature instead of being left in a long trail. That is accepted:
those are a few faint particles late in their lives, and a longer memory would be a list in
every row. A lunge is not a move and is not carried. `follow` is not read on a trail (it
always leaves its particles behind) or on a field (nothing moves).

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
particle changes. `shade` takes one such number (drawn for a live particle only) and
`density` another (drawn for every slot, first); `stagger` reuses the birth draw, which a
burst has no other use for. A field's cell mixes its level position into the key. A
follow-up uses its root's key and slot, and its level and path in place of the slot:
`slot′ = mix(slot ^ mix(level ^ (path × 0x9e3779b9)))`, the path `j₁ … jₙ` packed two bits a
level. So each particle of a chain has its own draws, its ancestors' draws are the ones they
use themselves (the recomputation of §3.3 finds the same deaths), child 0 at every level is
the same particle whatever the counts, and a deeper level changes no shallower one.

**What is exact and what is close.** Which glyph, which slot, which cell: integers, exact.
Positions and alpha are floats: the GPU may differ from the CPU in the last bits (`sin`,
`exp`, fused multiplies), far below a pixel. Whether a particle is alive is a float test,
but a kind that fades in and out has alpha 0 at both ends of its life, so a disagreement at
the edge draws nothing (a kind with a `fade_in` or `fade_out` of 0 may differ by one frame
of one particle there). "The same" between the two sides means within the reference test's
tolerance (§10, PR 3), not bit for bit; and none of it claims to be physics (§3.1).

**The CPU reference** (deleted with its tests, the owner, 2026-12-19: nothing but its own tests
called it) lived in the engine crate beside the seam types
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
  engine has no setting. **The graphics quality** (low, medium, max; §4.4) scales the
  frame's budgets in the client and cuts `then` chains at its depth; reduced effects still turns particles off whatever it
  says. **`weather` off**: no weather placements. **`motion` off**: no
  trails, bursts at a fixed age, as today.
- **Frozen time**: the frame's time stands still, so the picture does; captures are
  reproducible.

### 9.7 Loading and validation

All of it in `ascmearc-core`, where content is loaded, so a mod's mistake is a load error
that names the mod's file (`ContentFiles::blame`), never a wrong picture or a crash at draw:

- unknown fields are errors (as today); every number is finite and in its range (§3.1);
- `rate` or `count`, not both, and the one its placements' triggers need;
- a range's `min ≤ max` (`life`, `ring`, `radial`); a pair only where §3 gives it a
  meaning: `scale = [a, b]` is refused with "write `{ from, to }`", an `[x, y]` field given
  one number likewise;
- alpha points' `t` rising from 0 to 1, at most four; `alpha` not with `fade_in`,
  `fade_out`, or `opacity`; `fade_in + fade_out ≤ 1`; `ring` not with `area`; `radial` and
  `orbit` only with one of them (`orbit` with a non-zero `area`); `stagger` only on a burst;
- `orbit` within ±4, `shade` within 0 to 0.5, `stagger` within 0 to 2; a placement's
  `density` above 0 and at most 1 (a placement that shows nothing is not written), the kind's
  limits checked at its full rate whatever the density;
- no value is ever clamped at draw time: one that would have to be is a load error;
- the limits file itself (§4.4): every number present, positive, and under its ceiling,
  except a quality's `chain_depth`, which may be 0 or left out; the three qualities `low`,
  `medium`, and `max` all present, each with a `scale`;
- the kind against the limits **as that file gives them**, never against numbers in the
  code: `rate × life.max` and `count` against `emitter`, a field kind against `field_slots`,
  the number of kinds against `kinds`; and at most 8 content masks (the mask texture's
  second byte);
- **a kind placed on a `field` stays within the mask's margin** (`margin`, 4 cells). Its
  *reach* is the farthest a particle's middle can be from its home cell, on either axis, at
  any moment of its longest life. Past the margin, a particle whose home cell is outside
  the field's rectangle could be inside the view, and would pop in at the edge. The loader
  computes the reach from the kind's extremes, not by sampling. On each axis the start is
  within `offset ± area` and the velocity within `velocity ± velocity_jitter`; the place
  `start + moved` is taken at age 0, at `life.max`, and at the age where the speed on that
  axis is zero (a drop thrown up turns there: `−v / gravity`, with drag `ln(1 − v k / g) / k`),
  for the least and the greatest velocity; `wander` is added. A `ring` and a `radial` count
  on both axes at their greatest (`ring.max + |radial| × life.max`), and 2.5 times that on x:
  they are measured in cell heights, the loader does not know the font, and no monospace
  cell is narrower than that. An `orbit` cannot carry a ring past that; with `area` it can
  turn a corner of the box onto either axis, so the box's half diagonal counts on both. A
  chain's reach is the sum of its levels' reaches, whatever their counts;
- `then` names a burst kind of `count` 1 to 4. Following `then` from any kind never comes
  back to a kind already passed: a **cycle** (`a → b → a`, or a kind naming itself) fails the
  load with every kind of it in order, "particle kinds form a cycle: a → b → a", and the
  files that define them. The longest chain below a kind that is placed is at most
  `chain_depth` steps (the error names the chain and the limit);
- the whole tree of a placed kind is within the emitter limit: `Σ over levels of slotsₙ ×
  countsₙ` (§4.3) at most `emitter`; on a field, each level's `slotsₙ × countsₙ` for one cell
  is at most twice `field_slots`;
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
| 1 | **Kinds in data.** `assets/data/looks/particles/`, the kind and placement types in core with §9.7's validation, every inline emitter moved to a kind and a placement (each `life = n` written out as `[0.7 n, n]`, `fade` as `fade_out`, `spread` as `velocity_jitter`, `sway` as `wander`), the copies folded, `missile_puff` out of the code. `orbit`, `shade`, `stagger`, and `density` in the types and the validation, set by no built-in kind or placement. The limits file, with its provisional numbers. The client still evaluates on the CPU, with the old generator | pixel-identical captures and unchanged goldens: only where the numbers live moved. A test loads every kind and placement |
| 2 | **The hash and the reference.** The 32-bit hash; `frontend/particles.rs` with the row types and `evaluate`, `orbit`, `shade`, `stagger`, and `density` among them; the client's CPU evaluation calls it | unit tests of the reference (today's tests of `render/particles.rs`, moved), and one for each of the four (below). Individual particles differ, the look does not: captures side by side for the owner; goldens with particles in them are updated here, once, deliberately |
| 3 | **The engine's pipeline**, used by nothing yet: the seam field, the kinds table, the emitter list, the mask, the shader, the two passes, the free glyphs' split | **the reference test**: the vertex stage's result for every built-in kind, several seeds and times, is written to a float texture by a test-only fragment stage, read back, and compared with `evaluate` (place within a thousandth of a cell, alpha within a thousandth, glyph exact). A `bench-frames` row. **The stress measurement** that sets the shipped numbers of the limits file (§11): a test-only kind at 100 000 and at 1 000 000 live particles, each at `scale` 0.25 and at 1, on the development machine (an M5), on lavapipe, and in the browser; the PR posts the table of frame times and writes the numbers |
| 4 | **Point emitters cross**: ambient, obstacle, step, toggle, break, attack. `ui/effects.rs::emit` becomes placement only. The frame's budgets and the drop order (§4.4) | captures of the hub, the sconces, the stream, a door, a splash, before and after: the same particles in the same places (PR 2 made them comparable). A capture on the first frame of a level and one just after the view scrolls: the sconces are already burning (the warm start). A unit test of the drop order under a tiny budget. The golden compare within its tolerance |
| 5 | **Trails and spell bursts**: flight, impact, linger, the puff, the `marked` mask | captures of `effect:fireball@30,14`, a frost ray, a burning arrow in flight, across freeze times |
| 6 | **Rain**: fields, masks, `clip`, `lean`, the reach check; `ui/rain.rs` becomes the mask | captures of the garden in rain at an eave and at a wall, at `--scale 1` and `--window 2560x1440 --scale 2`; `bench-frames` in heavy rain before and after |
| 7 | **The graphics quality setting** (§4.4): the settings row, its text in English and Finnish, the budgets scaled, chains cut at each quality's depth | a text snapshot of the settings screen (`ui/screen_snapshots.rs`); `cargo xtask lang --check --strict fi`; a unit test that each quality scales the budgets, that the depth drawn is the smaller of the two `chain_depth`s (no draw and no budget for the levels below; the levels above unchanged), and that reduced effects still sends no emitters |
| 8 | **The deletion** (below) and the docs | `cargo xtask docs-check`; the workspace builds with nothing left unused |
| 9… | **Additions, each with its effect**: `when` and `creatures` with breath (#2258's first batch); `when.light` with motes; content masks with fireflies; `then`, with its count of up to four and its chains, with drips; `ring`, `radial`, and `cast` with gathering mana; `follow = false` with the kobold's torch smoke; `lean = "turn"` with the first kind that arcs. Changes of look to existing kinds, each its own step if wanted: `shade` on the fires' sparks, `stagger` on the bursts, light and heavy rain as one set of kinds at two densities (§5) | each idea's own captures, and the reference test, which covers every field. `then`'s PR adds a CPU-reference test of the count (below) |

`tint`, `jitter`, `drag`, `scale` over life, `pick`, the alpha curve, `follow`'s switch
and move, and the four fields of 2026-12-01 that have a place in a row (`orbit`, `shade`,
`stagger` in the kind row's `look`, `density` in the emitter row's flags) are in the rows from
PR 2: they are a line each in `evaluate` and the shader, and leaving room for them later
would change the rows' layout twice. PR 3's GPU reference test then covers them as every
field. Each of the five has a test of the CPU reference of its own, in the PR named:

| Field | PR | The reference test |
|---|---|---|
| `orbit` | 2 | with a ring and no `radial`, a particle a quarter of `1 / orbit` old is a quarter turn round `offset` at the ring's distance, on screen; a negative `orbit` turns the other way; at 0 every place equals the place without the field |
| `shade` | 2 | every particle's colour is the stops' times a factor within `1 ± shade`, the same for its whole life, its hue and alpha unchanged; at 0 the colours equal the unshaded ones, and no other draw of any particle moves |
| `stagger` | 2 | a burst's births all lie within `[start, start + stagger]` and spread over it across seeds; each lives its `life` from its own birth; at 0 every birth is the start |
| `density` | 2 | the slots kept at 0.4 are a subset of those kept at 0.7 for the same seeds, about 40 % of them; at 1 every slot is kept; a dropped parent has no children |
| `then` up to 4, and chains | 9 (drips) | each of a parent's `count` children is born at the parent's death, in place and time; child 0 is the same particle at counts 1 and 4; the children differ from each other. **A depth-3 chain** (the firework of §6, counts 1, 4, 2, 1): for several seeds and times, every level-3 particle's birth equals, in place and time, the death of the level-2 particle of its path as `evaluate` computes it on its own, and that one's the level-1's, and that one's the root's; the number of live particles at each level never passes `slotsₙ × countsₙ`; the instance index decodes to the path and back. The loader's tests: a cycle of two and a kind naming itself are refused with the cycle named, a chain one past `chain_depth` is refused, one at it loads |

**What is deleted at the end** (PR 8). Each item went with the PR whose step replaced it
(4 to 7, and #2334 for `FreeGlyph::slant`); PR 8 found none of them left in the workspace.
SplitMix's `Rng` stays, moved to `render/rng.rs`: the spell effects' shapes and the standing
flames, which are no particles (§5.7), draw from it; `Wet` went too, its bits made by
`ui/particle_mask.rs`.

- `render/particles.rs`: `ambient`, `trail`, `burst`, `particle`, the SplitMix `Rng`, and
  `Particle`. What is left of the module is the packing of kinds and emitters into rows.
- The four scratch buffers of particles in `ui/presentation.rs`, and the per-frame loops
  that light and push particles in `ui/effects.rs`, `ui/rain.rs`, `ui/missiles.rs`, and
  `ui/spells.rs`.
- `ui/rain.rs`'s `rain`, `MAX_PARTICLES`, and the leans; `Wet` stays as the `sky`,
  `ground`, and `still_water` bits' maker.
- ~~The sky mask of the free-glyph layer~~: kept, the title scene's clouds use it to slide
  behind the land pixel by pixel (#2289). `FreeGlyph::slant`, which only rain used, goes.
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
| The frame's budget (medium quality, provisional) | 2 000 000 | |

The pixels drawn are the same as today's. The vertex work in rain is new: about 230 000
short runs a frame, which a GPU that draws the frame in 0.76 ms does not notice. If PR 6
measures it as too much on a slow machine or in the browser, the client cuts a field's
rectangle to the box around its mask's cells, with no change to the seam.

**Where the limits come from.** Not from today's caps: 48 particles an emitter and rain's
3000 a frame were what a CPU could hash, light, and upload each frame, and nothing of that
is left. Taken from what this pipeline does:

- **A dead slot** costs a hash, a compare, and a quad that covers no pixel. Millions fit in
  a frame's vertex time on any GPU the game targets; that is the instance budget, and it
  takes no memory, since there is no instance buffer.
- **A live particle** costs its pixels: an alpha-blended quad the size of a cell times
  `scale²` (a cell is about 12 by 24 pixels at 1080p, more at 1440p), at four samples a
  pixel. This is the real limit, and it is why the guard is the fill budget and not a count:
  a hundred thousand particles at `scale = 0.25` cover what six thousand cell-sized ones do.
- **A row** costs its bytes once: 80 for an emitter, 240 for a kind.

What today's scenes use of the provisional budgets, at the medium quality:

| Scene | Instances, of 2 000 000 | Fill, of 4 view areas |
|---|---|---|
| The hub | about 500 | under 0.01 |
| A fireball as it lands | about 900 | about 0.03 |
| Heavy rain over the whole view | about 38 000 | about 0.06 |

So the built-in content sits near a hundredth of the capacity, which is as it should be:
effects stay subtle, and the room is for mods, for rare dense moments, and for slow machines
running at the low quality. The shipped numbers are **set by measurement**, not by this
table: PR 3's stress kind at 100 000 and 1 000 000 live particles, small (`scale` 0.25) and
cell-sized, on the development machine, on lavapipe, and in the browser. The fill number in
particular is a guess until then.

**What the fields of 2026-12-01 cost.** None grows a row (§4.3).

| Field | Instances | Fill | Vertex work |
|---|---|---|---|
| `orbit` | none | none | a rotation of the arm |
| `shade` | none | none | one hash draw for a live particle |
| `stagger` | none (a burst's are its `count`); its row lives `stagger` longer | none | none: it reuses the birth draw |
| `then` up to 4, and chains | each level's draw: its root slots times the product of the counts to it | each level's live particles times that product | a level-`n` particle first computes its `n` ancestors' ends, about `n + 1` particles' work |
| `density` | unchanged, and none saved: every slot of the full rate is drawn | times the density | one hash draw for every instance, first, so a dropped slot ends sooner |

`then`'s count and its chains are the only ones that move the budgets. Level `n` of a chain
costs `slotsₙ × countsₙ` instances for each emitter, `countsₙ` the product of the counts
along the chain (at most 4ⁿ), and each of its vertex runs does about `n + 1` particles' work
(its ancestors recomputed); its fill is its live particles times `countsₙ`. The instance
count, the fill estimate (§4.4), and the loader's limits check (§9.7) all sum the levels.
The firework of §6 is 1 + 4 + 8 + 8 = 21 instances a shell, about 65 particles' work. At the
shipped `chain_depth` of 3 and every count 4, a burst of one is 1 + 4 + 16 + 64 = 85
instances, about 310 particles' work. The emitter limit counts the whole tree, so a deep,
wide chain under a fast continuous root is refused at load, not thinned at draw. The
player's graphics quality cuts chains at its own depth (§4.4: 1 at Low, 2 at Medium, the
content's at Max), and the frame's budgets count only the levels drawn, so a lower setting
gives up the widest, faintest levels before the drop order has to leave out any emitter. For a view of 100 by 50 cells (6264 field cells with the margin):

| | Instances at a count of 1 | At a count of 4 |
|---|---|---|
| Drips (§6): the drops, then their rings | 12 528 + 12 528 | 12 528 + 50 112 |
| Rain, if each drop's splash were a `then` instead of a field of its own (it is not: §12, answer 3) | 37 584 for the three fields | 75 168 |

Against a frame's budget in the millions both are small, and the fill grows only by the
live children, which is what the eye sees anyway.

**Memory on the GPU**: the buffers are sized to what is in use and grow (§4.4): the built-in
kinds about 14 KB (at the `kinds` limit 246 KB), a busy frame's emitters some tens of KB (at
the `emitters` limit 1.3 MB), the mask about 12 KB. Two more pipelines (the output's format
and the HDR one).

**Code.** About 150 lines of WGSL, 250 of engine Rust with the reference, and the core's
types and validation; about 600 lines leave the client in PR 8.

**What it does not buy.** Particles are not what a frame costs today (bloom is). The gains
are the megabyte a frame in rain, emitters that modders write without touching code, masks
and conditions for the FX work, and one place where a particle's look is decided.

## 12. The owner's answers

The eight questions this section asked were answered by the owner on 2026-12-01 (PR #2269).
They are recorded here as decisions.

1. **The new hash moves every particle once** (PR 2). **Yes.** The look and the density stay;
   no individual spark is where it was. Goldens with particles in them are updated in that
   one PR, deliberately.
2. **`then`**, the follow-up (a drop, then its ring). **Yes.** First as one step and one
   particle; then, the same day, up to four particles a step (with the candidates, below);
   then **chains** (the owner: "allow `then` chains"): a follow-up may have follow-ups of its
   own, as deep as the limits file's `chain_depth` (3 shipped), with cycles refused at load
   (§3.1, §4.3, §9.7).
3. **Should rain use `then`?** **No.** Rain stays as it is today: its splashes fall on their
   own beat, as §5.6 maps them. (§11 costs what a splash for each drop would take, should
   that ever be wanted.)
4. **`tint`.** **Yes**: one sparkle kind and a colour for each caster. A caster keeps a kind
   of its own only where its capture differs from the tinted one.
5. **Named kinds in their own folder**, placements naming them by id. **Yes.**
6. **The limits and what gives way first.** **The drop order: yes, as written** (ambient
   terrain, farthest first; never bursts, spells, creatures, or weather). **The numbers: no.**
   The owner, the same day: they were far too low, inherited from the CPU path, and they
   should be configuration, not constants. §4.4 and §11 are rewritten on that: the limits are
   data, the real guard is fill, a player setting scales the budgets, and a measurement sets
   the shipped numbers.
7. **The CPU path.** It stays **specified** (§8) **and unbuilt** until a first approved
   effect needs it.
8. **The spell effects' glyphs stay on the CPU** (§5.7). **Yes.** An "effects as data on the
   GPU" design is a separate question, if ever.

Approved with them, the same day, from the comparison with cocos2d, libGDX, and Godot (PR
#2269): the warm start, `follow`, one meaning for each shape (`scale = { from, to }`, a
single `life` exact), `lean = "turn"` on the particle's own velocity, `fade_out` and
`velocity_jitter`, the reach check, and fading as one curve. All are in the sections above.

**The five candidates** (2026-12-01): the previous revision costed five fields in a §13 of
their own, for the owner to pick from. The owner: "just include them all". `orbit`, `shade`,
`stagger`, `then` of up to four, and `density` are in the vocabulary (§3), as the owner's
exception to §7's rule 1, and that section is gone.

Nothing is open.
