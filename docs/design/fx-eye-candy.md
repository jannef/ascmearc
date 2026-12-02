# Ascmearc — Eye candy on the engine: twenty small effects

Design document for the owner's review (#2258, the FX work's tracking issue; first draft
2026-11-30, written against `origin/main` at 4b08f36a2). **Revised 2026-12-01** against
`origin/main` at cb3abef with the owner's answers (§9, [on
#2260](https://github.com/jannef/ascmearc/pull/2260#issuecomment-7316837639)) and the FX
friction round 5 evaluation ([on
#2258](https://github.com/jannef/ascmearc/issues/2258#issuecomment-7317398489)), which decides
the engine gaps (§7). Two ideas are built (8, 9); §8 gives the order for the rest.

**The owner's request** (2026-11-30): "Goal is to work super nice effects for whatever the team
can think of ... start with ... creating some ideas similar to eye adaption i had earlier - no
gameplay effect, just eye candy". The earlier idea is #2257: when something very bright
appears, the rest of the screen dims briefly, as eyes adapt.

It builds on what is drawn today (`docs/dev/rendering.md`) and on the frame the client hands
its host (`docs/dev/client.md`, "The frame", "The engine's renderer"). It does not repeat #2257
(eye adaptation in the engine's output pass), #2255 and #2256 (bloom), or #2243 (dynamic
lighting); where an idea touches one of them, it says so.

## Contents

1. Summary
2. The rules every effect here keeps
3. What the FX team can reach without touching the engine
4. The ideas
5. Ranking
6. The first batch
7. Engine gaps
8. Implementation plan
9. Questions for the owner (answered)

## 1. Summary

Twenty ideas, after the owner's answers (§9):

| Status | Ideas |
|---|---|
| Built | 8 (#2270); 9, which became a morph into the corpse (#2271); 2, rising light only (#2337); 1 (#2340); 12 (#2346); 7 (#2353); 3 on the overworld (#2338) and the other outdoor levels (#2366); 10 (#2358); 11 (#2369); 13 (#2360); 14 (#2268); 16 (#2361); 18 (#2373); 19 (#2376); 17 as the true ripple and 20, on the warp (`fx-sway-ripple`) |
| Struck | 6 tunnel vision; 15 gathering mana; 17 the shock ripple as an approximation |
| Waits for the weather rules to have it (thunder, fog) | 4 far lightning; 5 morning mist |

| # | Idea | In one line | Carried by | Engine change | Status |
|---|---|---|---|---|---|
| 1 | Slow eyes | walking from bright into dark, the view starts a little too dark and comes up over a second or two | light | no | built (#2340) |
| 2 | Light that eases | a door opens or a lamp is lit, and the light arrives over a tenth of a second instead of at once | light | no | built, rising only (#2337) |
| 3 | Cloud shadows | on a sunny day, wide soft patches of slightly dimmer light drift over the ground | light | no | built on the overworld (#2338) and on outdoor levels (#2366) |
| 4 | Far lightning | in heavy rain the open sky flickers once, faintly, now and then | light | no | waits for thunder |
| 5 | Morning mist | at dawn near water the ground looks a little paler and greyer, slowly drifting | light | no | waits for fog |
| 6 | Tunnel vision | badly hurt, the far edge of the view loses some colour | light | no | struck |
| 7 | Embers | where a fire spell burnt, the ground glows dull red and cools over two seconds | free glyphs, light | no | built (#2353) |
| 8 | A struck glyph flinches | a creature that is hit blinks pale and leans a pixel or two away | free glyphs | no | built (#2270) |
| 9 | A death that fades | a dying creature's glyph sinks and fades over a quarter second instead of vanishing | free glyphs | no (the morph, #2288) | built as the morph (#2271) |
| 10 | The bolt's afterimage | after lightning, a faint dark ghost of the bolt stays for a third of a second | free glyphs | no | built (#2358) |
| 11 | Motes in the light | a few dust specks drift in strongly lit indoor air | free glyphs | no | built (#2369) |
| 12 | Breath in the cold | in freezing air, living things puff a faint mist now and then | free glyphs | no | built (#2346) |
| 13 | Fireflies | on warm clear nights, a few small lights wander over grass | free glyphs | no | built (#2360) |
| 14 | Drips | in caves, a rare drop falls and leaves a tiny ring | free glyphs | no | built (#2268: `data/particles/drips.toml`) |
| 15 | Gathering mana | at a cast, a few specks in the school's colour are drawn into the caster | free glyphs | no | struck |
| 16 | Rooms you can feel | a cold room's floor glitters now and then; a hot room's air wavers | cell animation, cell fx | no | built (#2361) |
| 17 | Shock ripple | a blast's pressure passes outward as a ring of wavering air | post | the true ripple: the warp's rings (#2453) | built as the true ripple (`fx-sway-ripple`) |
| 18 | Text that settles | a new message is a touch brighter for a third of a second | UI console | no | built (#2373) |
| 19 | Vignette and the blow's side | the view's corners a shade darker; a hard blow darkens the side it came from | tint | **yes**: shaped tints (#2309) | built (#2376) |
| 20 | The world sways | reeling or under water, the whole view wavers slowly | post | **yes**: the warp's sway (#2453) | built (`fx-sway-ripple`), behind "Reduce motion sickness" too |

First batch (§6): 8 and 9 are built; 2 (rising only), 1, and 12 follow the engine PRs (§8).

## 2. The rules every effect here keeps

- **No gameplay effect.** Nothing here is read by the rules. Nothing depends on the frame rate.
  Visual randomness is hashed from visual time and a position or an id, as particles are today.
- **Nothing the player does not already perceive.** Every trigger below is named from the
  perception snapshot (`PerceptionView`), the turn's perceived events (`Outcome.events`), or
  the frame's own clock. Remembered cells get no effects, as today.
- **Subtle.** The owner's bar: short, barely perceptible, never noisy; when in doubt, subtler.
  Each idea says why it stays under that bar and gives starting numbers. The numbers are
  starting points for captures, to be tuned down, not promises.
- **Reduced effects turns each one off**, all but the still vignette of 4.19, and each sits
  behind an existing switch (`glyph_animation`, `motion`, `particles`, `glow`, `distortion`,
  `screen_fades`, `flicker`, `weather`). One new setting, by the owner (2026-12-02): "Reduce
  motion sickness" turns off besides the effects that move the whole view (today 20 and the screen shake).
- **A cell the game calls dark never looks lit** (#2243's rule; the owner kept it without
  exception, §9): no effect lights a dark cell, not even for a moment.
- **Frozen time shows one fixed moment.** An effect the last turn started begins at visual
  time 0, so `--freeze-time T` shows its moment `T`, as spell effects, the flinch, and the
  morph do. No effect adds a frozen rule of its own (round 5). Captures and goldens stay
  reproducible. No new goldens are proposed: each effect is checked by unit tests of its curve
  and by captures on its PR, which the owner approves.
- **No player text.** None of these adds a message. An effect that seems to want one (thunder
  after far lightning) goes without.

## 3. What the FX team can reach without touching the engine

The client packs one `Frame` per frame; the engine draws it. The FX team works on the client's
side of that seam. What each part of the frame can carry:

| Frame part | What it is | What an effect can do with it |
|---|---|---|
| `light` | per map cell: red, green, blue light, a colour saturation, and a gain. The shader blends it smoothly between cell centres | any slow, soft, wide change of brightness or colour over the map: dimming, warming, greying, flicker. The strongest tool here, because it is already smooth and already per frame |
| `map` cells, the `anims` bytes | per cell: an animation table entry and phase, a glow byte, a heat-haze byte | a cell's glyph can glint, glow past white (and so bloom), or waver |
| `map` cells, colours | per cell foreground and background | recolouring, but only in whole cells; soft shapes show as blocks |
| `glyphs` | free glyphs at any pixel position, any colour and alpha, scaled, slanted, turned | particles; a creature's glyph moved, tinted, or faded |
| `glow` | a soft halo and glints about a glyph | a halo on something that is a glyph |
| `post.tint` | one flat colour over the whole map view. With #2309 (PR #2315) it becomes `post.tints`, several tints drawn in order, each with an optional elliptical falloff | today: fades and flashes of the whole view, all at one strength. After #2309: a vignette, a flash about a point, a shadow from one side |
| `post.bloom` | on or off; with it on, the screen pass (bloom's composite, #2263) also applies the eye adaptation's exposure | nothing more |
| `ui` | the UI console's cells | a text's colour over time |

The client's visual light (`render/lighting.rs`) already has three visual-only inputs beside
the snapshot's light: moving lights (`Transients`), spell lights with a darkening
(`SpellLights`), and creature shadows. Seven of the ideas below are a fourth input of the same
kind. One caution applies to all of them: the composite skips a frame when nothing it reads
changed (`VisualLight::would_repeat`), so each new input must become one of its conditions, as
`docs/dev/rendering.md` says (and §7's client-side friction).

## 4. The ideas

Each idea: what the player sees, when, why it is subtle, what reduced effects does, what it
costs, and how it would be built.

### 4.1 Slow eyes

The slow sibling of #2257. That one answers a flash; this one answers a place.

- **Sees.** Stepping from a bright place into a dark one (out of daylight into a cave mouth,
  out of a torchlit hall into an unlit passage, or the lantern going out), the whole view
  starts about a fifth darker than it will be and comes up over one and a half seconds.
  Stepping from dark into bright, the view starts about a tenth brighter and settles in under
  half a second. Eyes take longer to get used to the dark than to the light.
- **When.** The light on the player's own cell (`PerceptionView::light` at the player's
  position) changes sharply between two turns, or the level changes.
- **Why subtle.** A change of a fifth at most, eased, and only on a sharp change. Walking down
  a corridor of torches never triggers it. The readability floor is untouched, so nothing
  becomes unreadable.
- **Reduced effects.** Off. Behind `screen_fades`.
- **Cost.** Nothing new per frame: one more factor in a multiply that already happens. The
  light is recomposited each frame while it runs (up to 1.5 s after a trigger).
- **Build.** Client only. The same path the spell darkening uses: one global factor on the
  composited light (`VisualLight::keep`) and on the map shader's floor (`ConsoleParams::dim`).
  The brightening is a factor above 1, which the shader's overbright knee already softens.
  #2257 is built (#2263): its exposure lives in the engine's screen pass, and this factor in
  the client's light, so the two multiply. Tune them together in captures so that slow eyes
  never deepen #2257's dimming past its own floor. The state (the factor and its age) stays in
  the client, which sends finished light: no engine change.

### 4.2 Light that eases (rising light only)

- **Sees.** A door opens and the room's light spills into the corridor over about 120 ms. A
  lamp is lit and its pool grows to full over the same time. Light that falls changes at once,
  as today: a lamp put out is out on the next frame.
- **When.** The perceived light of a cell in view is higher than it was the turn before.
- **Why subtle.** 120 ms is at the edge of notice. It reads as softness, not as an animation.
  Cells that only now came into view do not ease: what the player newly sees appears at once.
- **Reduced effects.** Off: light snaps as today. Behind `motion`.
- **Cost.** The client keeps the last composite and blends toward the new one for a few
  frames: one extra pass over the light grid on those frames, and a light upload each of them.
- **Build.** Client only, in `render/lighting.rs`: blend by level position, since the grid's
  origin moves with the camera. Each channel of a cell's light that falls takes its new value
  at once (the owner, §9): #2243's rule "a cell the game calls dark never looks lit" holds
  without exception, not even for 120 ms. Easing up only ever shows a cell darker than its
  light, never lighter.

### 4.3 Cloud shadows

- **Sees.** Under the open sky by day, in clear weather, wide patches (fifteen to thirty cells
  across) where the sunlight is 6 to 8 percent dimmer drift across the ground, about one cell
  every three seconds. In overcast weather there are none: the light is flat.
- **When.** `PerceptionView::sky` has the sun up and `weather` is clear.
- **Why subtle.** Under a tenth of the light, very wide, very slow. A player notices that the
  meadow feels alive before noticing why.
- **Reduced effects.** Off. Behind `weather`.
- **Cost.** The largest of the light ideas: outdoors by day the light can no longer skip
  frames. Recompositing at ten times a second is enough for something this slow, and the
  shader's blending hides the steps. To be measured with `cargo xtask bench-frames` before it
  ships.
- **Build.** Client only. The sun is its own source in the composite; scale its share per
  cell by a slow noise of the level position and visual time. Indoor cells lit through a
  window dim with the patch that is over the window.

### 4.4 Far lightning

**Waits for the weather rules to have thunder** (the owner, §9): no decoration shows weather
the rules don't have. Kept as written for when they do.

- **Sees.** In heavy rain, once every half minute to two minutes, everything the sky lights
  brightens by about 15 percent in a cool white for 80 ms, and again, weaker, 150 ms later. No
  bolt is drawn and no message is shown.
- **When.** `weather` is heavy rain and the level is under the sky.
- **Why subtle.** Rare, a tenth of a second, and not overbright, so it does not bloom and does
  not trip #2257.
- **Reduced effects.** Off. Behind `weather` and `flicker`.
- **Cost.** A recomposite on the few frames it lasts.
- **Build.** Client only: a gain on the sky's share of the light, timed by a hash of a
  visual-time slot. Risk to weigh: a player may wait for thunder, or wonder whether something
  happened. It stays faint enough to pass as weather.

### 4.5 Morning mist

**Waits for the weather rules to have fog** (the owner, §9), as 4.4. Kept as written for when
they do.

- **Sees.** In the hour around sunrise, in cool air, lit ground within a few cells of open
  water looks a little paler and greyer (light lifted by about 5 percent toward grey, colour
  down by about 15 percent), in soft patches that drift slower than the cloud shadows. It
  thins as the sun climbs and is gone an hour after sunrise.
- **When.** The time of day, the temperature, the weather (not rain), and the water cells in
  view, all from the snapshot.
- **Why subtle.** It only ever touches cells that are already lit, and it hides nothing: every
  glyph stays as readable as before.
- **Reduced effects.** Off. Behind `weather`.
- **Cost.** As cloud shadows.
- **Build.** Client only: the light's colour and its saturation channel. Risk: the game has no
  fog rule, and a player could take this for one. If captures suggest that, drop it.

### 4.6 Tunnel vision

**Struck** (the owner, §9): colour loss at low health costs readability exactly when it
matters most. Kept below as the record of what was proposed.

- **Sees.** Below a quarter of their hit points, the terrain at the far edge of what the
  player sees loses about a quarter of its colour. Within four cells of the player nothing
  changes. It deepens slightly toward a tenth of hit points.
- **When.** `own_hp`.
- **Why subtle.** Only terrain, only far away, only colour. Creatures and objects keep their
  full colour, since colour tells what they are. The status bar already says the same thing.
- **Reduced effects.** Off. Behind `screen_fades`.
- **Cost.** None to speak of: a factor on the saturation while it shows.
- **Build.** Client only: the light texture's saturation channel, scaled by distance from the
  player. Free glyphs are lit on the CPU and are left out on purpose.

### 4.7 Embers

**Built** (#2353; `ui/embers.rs`). Drawn as free glyphs (each bare ground cell's glyph again in
the afterglow's colour), not the cells' glow byte, and timed from the start of the linger by a
function of the age, not a phase of its own. Current behaviour: `docs/dev/rendering.md`
"Embers". The proposal as written:

- **Sees.** When a fire spell's flames are gone, the cells it burnt keep a dull red glow in
  their glyphs and a faint red light on the floor, cooling to nothing over about two seconds,
  unevenly, cell by cell.
- **When.** A perceived `Event::Spell` whose effect asks for it in `data/effects.toml`, on the
  cells the player saw it on.
- **Why subtle.** It starts well under the fireball's own brightness and only fades. The
  scorch marks that stay are already there today.
- **Reduced effects.** Off. Behind `glow`.
- **Cost.** A few cells' fx bytes and one small light for two seconds.
- **Build.** Client and data: a new optional `afterglow` on an effect (colour, seconds), a
  phase after `linger` in `render/spells.rs`, the cells' glow byte (`CellFx`), and a fading
  `SpellLight`.

### 4.8 A struck glyph flinches

**Built** (#2270; `ui/flinch.rs`). The owner's review made the blink stronger: 80 % toward
white, eased out over 220 ms. Frozen time shows the moment `T`, not nothing. Current
behaviour: `docs/dev/rendering.md` "The flinch". The proposal as written:

- **Sees.** A creature that takes a blow blinks 40 percent of the way to white for about 70 ms
  and leans one or two pixels away from where the blow came from, back within 120 ms. A miss
  does nothing. Today the attacker lunges and the target does not react at all.
- **When.** A perceived `Event::Attacked` whose strike landed, on a target in sight.
- **Why subtle.** Two pixels and a blink. It is over before the eye settles on it, but fights
  stop looking like one glyph leaning on a still one.
- **Reduced effects.** Off. Behind `motion`. Frozen time shows nothing, as with lunges.
- **Cost.** None: the glyph is already a free glyph while it moves.
- **Build.** Client only: beside the lunges in `ui/motion.rs`, and the colour mix in
  `ui/glyphs.rs` before the light, as the unaware tint is mixed.

### 4.9 A death that fades

**Built as a morph** (#2271, on the owner's word there; `ui/dying.rs`). The dying creature's
glyph morphs into its corpse, the top object on its cell, with the engine's glyph morph
(#2288) over 200 ms. The sink and fade below is the fallback when there is nothing to become.
Current behaviour: `docs/dev/rendering.md` "A death that morphs". The proposal as written:

- **Sees.** A creature that dies in sight does not vanish between two frames. Its glyph sinks
  two pixels and fades over 250 ms, and what it dropped shows through as it goes.
- **When.** A perceived `Event::Died` of an actor that was in sight.
- **Why subtle.** A quarter second, no particles, no colour change. It never hides the cell:
  the item or corpse under it is drawn from the first frame.
- **Reduced effects.** Off. Behind `motion`.
- **Cost.** One free glyph for a quarter second.
- **Build.** Client only: `ui/effects.rs` handles `Died` (it is ignored today) by keeping the
  creature's last glyph and position as a fading free glyph.

### 4.10 The bolt's afterimage

**Built** (#2358; `ui/afterimage.rs`) for Lightning bolt and Spark, the strokes of the bolt's
last flicker slot drawn still. Current behaviour: `docs/dev/rendering.md` "Afterimage". The
proposal as written:

- **Sees.** For about 350 ms after a lightning bolt is gone, a faint dark violet line (about a
  tenth opacity, fading) lies where its last shape was, as a bright line leaves a dark trace
  in the eye.
- **When.** The end of a bolt effect that asks for it in `data/effects.toml`.
- **Why subtle.** A tenth opacity on the bolt's own path, fading, a third of a second. Against
  a dark floor it is nearly invisible; against a lit one it reads as the eye recovering.
- **Reduced effects.** Off. Behind `screen_fades`.
- **Cost.** The bolt's strokes drawn once more for a few frames.
- **Build.** Client and data: `render/spells.rs` keeps the last frame's strokes still (no
  jitter) and draws them in the afterimage colour through the free glyphs. This pairs with
  #2257: that one dims the view during the flash, this one marks where the flash was.

### 4.11 Motes in the light

- **Sees.** In strongly lit indoor air (sunlight through a door or window, the pool about a
  brazier), a few specks (`·`) drift slowly, each for three or four seconds, at a fifth
  opacity. About one for every forty such cells.
- **When.** Visible roofed floor cells whose perceived light is above a threshold.
- **Why subtle.** Sparse, slow, faint, and only where the light is strong enough to show dust.
- **Reduced effects.** Off. Behind `particles`.
- **Cost.** A handful of particles; they count toward the particle cap.
- **Build.** Client and data: a new kind of ambient emitter in `ui/effects.rs`, keyed by the
  cell's light instead of its terrain, with its emitter in data.

### 4.12 Breath in the cold

- **Sees.** In freezing air, the player and each living creature in sight puffs a faint pale
  speck that rises a third of a cell and fades in under a second, once every three to four
  seconds, each on its own beat.
- **When.** `PerceptionView::temperature` is freezing, for the player and for seen creatures
  near them. Which creatures breathe is a creature tag in data (undead, constructs, and
  elementals do not).
- **Why subtle.** One speck per creature every few seconds. It makes a cold room or a winter
  morning felt without a word.
- **Reduced effects.** Off. Behind `particles`.
- **Cost.** At most one particle per creature in sight.
- **Build.** Client and data: an ambient emitter on creatures, as casters' sparkles are today,
  with a new condition on the temperature. The snapshot gives the temperature where the player
  stands, so creatures farther than a few cells are left out rather than guessed at.

### 4.13 Fireflies

**Built** (#2360) as data alone: a field of the content's own (`data/particles/fireflies.toml`)
over grass and bushes under the sky on outdoor levels, only over cells with some light. Current
behaviour: `docs/dev/rendering.md` "Particles" (the content's own fields). The proposal as
written:

- **Sees.** On a clear, warm night, over grass and bushes under the open sky, a few
  yellow-green points fade in over half a second, wander a cell or so, and fade out. At most
  one for every sixty such cells in view. With `glow` on each has a small halo from bloom.
- **When.** The sun is down, the weather is clear, the temperature is mild or warm, and the
  cell's terrain carries the emitter.
- **Why subtle.** Very sparse and slow. They shed no light on the ground: a cell the game
  calls dark stays dark.
- **Reduced effects.** Off. Behind `particles`.
- **Cost.** A handful of particles.
- **Build.** Client and data: ambient emitters on terrain with new conditions (night, weather,
  temperature) in the emitter data, read in `ui/effects.rs`. The halo depends on bloom's look,
  which #2256 is still settling; tune after it merges.

### 4.14 Drips

- **Sees.** On cave levels and in flooded rooms, now and then a drop (`'`) falls half a cell
  and leaves a small ring (`°`) that fades in half a second. About one on screen every eight
  seconds.
- **When.** The level's kind or the known room's effect, on visible floor and water cells.
- **Why subtle.** One event every several seconds, two glyphs, half a second.
- **Reduced effects.** Off. Behind `particles`.
- **Cost.** One or two particles at a time.
- **Build.** Client and data: a rare ambient emitter. The rain's splash and ripple emitters
  are the pattern.

### 4.15 Gathering mana

**Struck** (the owner, §9): too close to the cut spell circles. Kept below as the record of
what was proposed.

- **Sees.** As a spell is cast, four to six specks in the school's colour, starting about a
  cell away, are drawn into the caster over 150 ms while the spell's own effect begins.
- **When.** A perceived `Event::Spell` with a caster in sight; the colour from
  `data/spell_glow.toml`.
- **Why subtle.** A handful of specks for a seventh of a second, half opacity, under the
  spell's own show. It delays nothing.
- **Reduced effects.** Off. Behind `particles`.
- **Cost.** A handful of particles per cast.
- **Build.** Client only: a burst in `ui/effects.rs`, run backwards (toward its source). The
  owner cut the spell circles (2026-11-26) to stop marks being an integral part of spells; if
  this reads as the same kind of thing, drop it. It is ranked low for that reason.

### 4.16 Rooms you can feel

**Built** (#2361): the room effect's `glint` and `haze` in data (`data/room_effects/`: a cold
hall glints, a hot room wavers), drawn by `ui/room_fx.rs`. The glint is the water's, in the light
on the cell, on one bare floor cell in four. Current behaviour: `docs/dev/rendering.md` "Rooms you
can feel". The proposal as written:

- **Sees.** In a cold room the player has entered, about one floor glyph in twelve glints pale
  blue for a moment, each on its own slow beat (once in five to eight seconds). In a hot room
  the air wavers at about a quarter of the strength of the haze over lava.
- **When.** `PerceptionView::room` (known only once the player has been inside) names a cold
  or a hot room, on its visible cells.
- **Why subtle.** The glints are sparse and brief; the haze is a quarter of an effect the
  rendering notes already call barely perceptible. The status bar already shows the
  temperature.
- **Reduced effects.** Off. The glint behind `glyph_animation`, the haze behind `distortion`.
- **Cost.** None: both are bytes the shader already reads.
- **Build.** Client and data: the room effect names a look; `ui/effects.rs::draw_cell_fx`
  writes the haze byte, and the glint is a `shimmer` entry in the animation table given to the
  chosen cells. The table has 32 entries and the terrain uses fewer than ten, so there is
  room.

### 4.17 Shock ripple

**Built as the true ripple** on the engine's warp (`Post::warp`'s rings, #2453); the
approximation stays struck (the owner, §9). What it is now: `docs/dev/rendering.md` "Shock
ripple". Behind `distortion`, and not one of the effects "Reduce motion sickness" turns off: it
moves one spot, not the whole view (the owner, 2026-12-02). Kept below as the record of what was
proposed.

- **Sees.** A blast's pressure passes outward from its centre as a ring, one cell wide, of
  slightly wavering air, reaching a few cells past the blast's edge in about 250 ms.
- **When.** A perceived burst effect that asks for it in `data/effects.toml`.
- **Why subtle.** A pixel or two of waver in a thin ring for a quarter second, under a
  fireball that is far louder.
- **Reduced effects.** Off. Behind `distortion`.
- **Cost.** The map's fx bytes are uploaded each frame while it runs.
- **Build.** An approximation is client only: a moving ring of haze bytes. The haze wobbles on
  its own pattern, so the ring shimmers; it does not push outward. A true ripple, which
  displaces the picture along the radius, needs a pass that samples the drawn scene (§7). Try
  the approximation first, and keep it only if it looks right.

### 4.18 Text that settles

- **Sees.** A new line in the message area is about 15 percent brighter than its colour and
  settles to it over 300 ms. In the status bar, a hit point or mana number that just changed
  does the same.
- **When.** The message log or the player's own numbers change between turns.
- **Why subtle.** A small brightening of text the player is about to read anyway. It draws the
  eye to what changed, and no information is added.
- **Reduced effects.** Off. Behind `motion`.
- **Cost.** The UI console's cells are uploaded on the frames it runs.
- **Build.** Client only: the foreground colours in the UI's draw over a few frames. The
  screen snapshots are text and do not see colours, so none changes.

### 4.19 Vignette, and the side a blow came from (needs the engine)

- **Sees.** The corners of the map view are a shade darker (6 to 8 percent), always. On a hard
  blow to the player, the side of the view the blow came from darkens for 150 ms.
- **When.** Always; and a perceived `Event::Attacked` on the player, with its `from`.
- **Why subtle.** A steady vignette is not noticed, only missed when gone. The blow's shadow
  is short and one-sided.
- **Reduced effects.** The vignette stays (it is still); the blow's shadow is off.
- **Cost.** None measurable: the tint is one blended full-screen triangle in the scene pass,
  and round 5 measured a frame with one and without one alike within the noise (0.184 and
  0.189 ms at 2560×1440).
- **Build.** On the shaped tint (§7, gap 1: #2309, PR #2315), client only once it merges.
  `post::compose` sends the vignette as a second tint after the merged flat fades: black,
  centred on the map view's clip, its radius the clip's half size × √2, `inner` about 0.5,
  `ends` [0, 1]. Black at alpha a multiplies the scene by 1 − a, so it is a true vignette,
  not a grey film. The blow's shadow is a third tint while it runs: black, its centre past the
  clip's edge on the blow's side, `ends` [1, 0], its alpha animated by the client over 150 ms.
  The vignette is in the tint, not in a screen pass, because the tint is drawn with bloom on
  or off, and the screen pass runs only with bloom on (`Renderer::draw`). With `glow` off a
  screen-pass vignette would vanish, which 4.19's "the vignette stays" forbids.

### 4.20 The world sways (needs the engine)

**Built** on the engine's warp (`Post::warp`'s sway, #2453): `docs/dev/rendering.md` "The world
sways". The game has no drunk or confused status; the reeling statuses are Stunned, Staggered,
Drowsy, and Transfixed (`data/sway.toml`), and under water is standing in deep water. Besides
`distortion` it is behind a setting of its own, "Reduce motion sickness" (the owner,
2026-12-02: the effects that can cause nausea, those that move the whole view; `docs/dev/settings.md`).
Kept below as the record of what was proposed.

- **Sees.** While the player is drunk or confused, the whole map view wavers by a pixel or
  two on a slow beat (once in three to four seconds). Under water, a slower, wider waver.
- **When.** The player's own statuses (`own_effects`) and the terrain they stand in.
- **Why subtle.** A pixel or two, slow. The UI stays still, so text stays crisp.
- **Reduced effects.** Off. Behind `distortion`.
- **Cost.** With `glow` on, nothing new: the screen pass already runs. With it off, about
  what the UI split costs (0.1 to 0.35 ms at 1440p, #2263), and only while the sway shows.
- **Build.** Not possible today. The per-cell haze moves glyphs inside their own cells and
  leaves backgrounds and free glyphs alone, so it cannot move the picture as a whole. It needs
  the screen pass to read the scene at an offset, and to run without bloom (§7, gap 2). That
  engine change (round 5's E3, made outside the FX team) lands when this idea is built, not
  before: no seam field without the effect that writes it. The client writes `Post::screen {
  clip, offset }` with the offset already animated.

## 5. Ranking

Value is what it adds to the look (5 most). Effort: S is a day or less for one agent, M a few
days, L more. Risk is the chance the owner rejects the look or it proves not worth its cost.

The ranking as drafted; the last column is where each idea stands after the owner's answers
(§9). The rest of the list is built by rank, skipping what is built, struck, or waiting.

| Rank | # | Idea | Value | Effort | Risk | Engine | Status |
|---|---|---|---|---|---|---|---|
| 1 | 8 | A struck glyph flinches | 5 | S | low | no | built (#2270) |
| 2 | 2 | Light that eases | 5 | M | low: rising light only, so the dark-cell rule holds | no | built (#2337) |
| 3 | 9 | A death that fades | 4 | S | low | no | built as the morph (#2271) |
| 4 | 1 | Slow eyes | 4 | S | low | no | built (#2340) |
| 5 | 12 | Breath in the cold | 3 | S | low | no | built (#2346) |
| 6 | 7 | Embers | 4 | M | low | no | built (#2353) |
| 7 | 3 | Cloud shadows | 4 | M | medium: frame cost outdoors | no | built on the overworld (#2338) and on outdoor levels (#2366) |
| 8 | 10 | The bolt's afterimage | 3 | S | low | no | built (#2358) |
| 9 | 16 | Rooms you can feel | 3 | S | low | no | built (#2361) |
| 10 | 13 | Fireflies | 3 | M | low; tuned against #2256's bloom, now merged | no | built (#2360) |
| 11 | 11 | Motes in the light | 3 | M | low | no | built (#2369) |
| 12 | 18 | Text that settles | 2 | S | low | no | built (#2373) |
| 13 | 6 | Tunnel vision | 3 | S | medium: touches readability | no | struck |
| 14 | 4 | Far lightning | 3 | S | medium: may read as an event | no | waits for thunder |
| 15 | 19 | Vignette, the blow's side | 4 | S once the tint has a shape | low | **yes**: #2309 | built (#2376) |
| 16 | 14 | Drips | 2 | S | low | no | |
| 17 | 17 | Shock ripple | 3 | M | high as an approximation | the true one: the screen pass | built as the true one (`fx-sway-ripple`) |
| 18 | 5 | Morning mist | 3 | M | high: may read as fog | no | waits for fog |
| 19 | 20 | The world sways | 3 | M once there is a scene pass | medium | **yes**: E3, with it | built (`fx-sway-ripple`) |
| 20 | 15 | Gathering mana | 2 | S | high: close to the cut spell circles | no | struck |

## 6. The first batch

Five effects, none of which needs an engine change, each a small PR of its own:

1. **A struck glyph flinches** (4.8). Every fight shows it, it is the smallest to build, and
   it fills the most visible gap: the target of a blow does nothing today. **Built** (#2270).
2. **A death that fades** (4.9). The same code neighbourhood and the same reasoning. **Built**
   as the morph into the corpse (#2271).
3. **Light that eases** (4.2), **rising light only** (§9). The largest change to how the game
   feels moment to moment.
4. **Slow eyes** (4.1). The direct sibling of the owner's own idea, and it uses a path that
   exists. #2257 is built (#2263), so the two are tuned together in its captures.
5. **Breath in the cold** (4.12). One data-driven emitter that makes temperature, a rule the
   game already has, visible.

Together they touch three different parts of the frame (free glyphs, light, particles), so
the batch also shows early where the client's seams are comfortable and where they are not.
The last three wait for the engine PRs of §7, the owner's order (§8), though none of them
needs those PRs to be built: none touches the tint or the particles' unit.

## 7. Engine gaps

The FX team does not change `crates/ascmearc-engine`. These are the places where the engine
stopped an effect when this was drafted. The owner put them before the rest of the first
batch; the FX friction round 5 evaluation (on #2258) decided each, and a non-FX agent makes
the engine PRs.

| # | Gap | What it blocks | Round 5's verdict |
|---|---|---|---|
| 1 | **The tint has no shape.** `Post::tint` is one flat colour over a rectangle (`tint.wgsl`), and the client merges every running fade into it (`post.rs::ScreenTints`), so a steady vignette and a fade cannot share the one slot | a vignette; a flash centred on a blast; a shadow from one side (4.19) | **Engine change E1** (#2309, PR #2315): `Post::tints: Vec<Tint>`, drawn in order under the UI console; `Tint::falloff: Option<Falloff>` with a centre, an elliptical radius, an `inner` fraction, and the factors at the centre and past the edge; `Tint::opacity` as the CPU reference. `None` is today's flat tint, and no picture changes until 4.19 writes a shape |
| 2 | **Nothing samples the drawn scene except bloom.** Since #2263 bloom's composite is the screen pass (it also applies #2257's exposure), but it runs only with bloom on (`Renderer::draw`), and it reads the scene at the same pixel | whole-view sway (4.20), a true radial ripple (4.17), any colour grading | **No change yet.** It lands as E3 with 4.20, not before: `Post::screen: Option<Screen>`, `Screen { clip, offset }`; the screen pass runs when bloom is on or `screen` is set, and reads the scene at `p − offset` inside `clip`. Up to rank 18 nothing reads it, and the seam adds no field before the change that reads it (`frontend/frame.rs`). The vignette goes in the tint (gap 1) instead: it must stay with bloom off |
| 3 | **The engine keeps nothing between frames, and the frame gives time but no time step** | anything that smooths over frames inside the engine: #2257 itself, trails, true afterimages | **Solved by #2263**: the renderer keeps the time between drawn frames for the exposure, engine-internal, with no seam field. Nothing here needs more: the client keeps its own state and sends finished values |
| 4 | **Light is one value per cell.** The shader blends between cell centres | sharp shafts of light, shadows with edges, light that moves smoothly with a carried torch | #2243 is this, already planned. Nothing here asks for more |
| 5 | **Free glyphs blend one way** (straight alpha) and nothing but a glyph can be drawn | soft additive light shapes (beams, wide glows) | not needed by any idea here; noted for later. The glow layer's atlas is the client's to fill, so a soft disc can be had that way |
| 6 | **Nothing draws over the UI console** but the UI console | effects that cross from the map onto the status bar or the message area | not needed; 4.18 works inside the UI console's own cells |

The draft also said that until the Bevy host was deleted every shader change was made twice.
The Bevy host is gone (#2266), so that reason for keeping off the engine no longer holds; the
stale "Ported from the Bevy host" comments went with E2 (#2313).

The particles' friction from #2289, which the owner put in the same order, is **E2, merged**
(#2313): no layer-wide `ParticleParams::scale`; instead the length of an emitter's `down` is
its unit, promised in its documentation and held by a reference test and a GPU parity row.

Friction on the client's side, which the FX team can live with but should be known:

- The light's frame skipping (`VisualLight::would_repeat`) is easy to break: every new input
  to the light must be added to it, or the map keeps stale light. Round 5's cleanup (the
  inputs as one `LightInputs` struct, destructured exhaustively) goes first, or into the
  first of 4.2 and 4.1.
- Effects that keep the light changing every frame (4.3) give up that skipping while they
  show. Their frame cost has to be measured, not assumed.
- Particle emitters are tied to a terrain, a creature, or the weather. Emitters that depend on
  the light, the time of day, or the temperature (4.11, 4.12, 4.13) need conditions the
  emitter data does not have yet. That is a content and client change, not an engine one.
- `FROZEN_BURST_AGE` and `FROZEN_RIPPLE_AGE` (`ui/effects.rs`) are still there (round 2's
  frozen clock has not landed). New effects start at age 0 and add no frozen rule of their
  own (§2).

## 8. Implementation plan

The owner's order (2026-12-01, "go with recommendation on 2260, once engine fixes land"):

| Step | What | Where | State |
|---|---|---|---|
| 1 | E1: shaped tints, several per frame | engine and `render/post.rs` | #2309, PR #2315 |
| 2 | E2: `down`'s length is the emitter's unit; the comment sweep | engine | merged (#2313) |
| 3 | The rest of the first batch: light that eases (rising only), slow eyes, breath in the cold | client and data | after step 1 |
| 4 | The rest of the ranking, by rank: 7, 3, 10, 16, 13, 11, 18, 19 (on step 1's shapes), 14, then 20 | client and data | after step 3 |
| 5 | E3: the screen pass without bloom, as `Post::warp` (a sway and rings, so 4.17's true ripple too; the owner, 2026-12-02: the engine part first) | engine | built (#2453); its effects, 17 and 20, built (`fx-sway-ripple`) |

One issue per effect, each linking its section here and #2258. Each PR:

- keeps to the client and data, and edits `docs/dev/rendering.md` where the effect is
  described;
- adds unit tests for its curve and its trigger (what starts it, that reduced effects turns it
  off, and what frozen time shows);
- posts captures at several `--freeze-time` values, before and after, on the PR, where the
  owner approves the look;
- adds no golden.

Not filed: 6, 15, and 17 (struck); 4 and 5 until the weather rules have thunder and fog.

## 9. Questions for the owner (answered)

The owner, 2026-12-01: "go with recommendation on 2260, once engine fixes land". The
integrator's recommendations, recorded on #2260, are the answers:

| # | Question | Answer |
|---|---|---|
| 1 | **Light that eases (4.2)**: may a cell that has just gone dark still look faintly lit for about a tenth of a second? | **No. The easing runs only when light grows.** A cell that has gone dark is dark at once: no exception to the perception rule, not even for 120 ms |
| 2 | **Tunnel vision (4.6)**: is any loss of colour at low health acceptable, given that it touches terrain only? | **Struck.** Colour loss at low health costs readability exactly when it matters most |
| 3 | **Far lightning (4.4) and morning mist (4.5)**: both show weather the rules do not have (no thunder, no fog). Wanted as decoration, or left until the weather has them? | **Left until the weather has them.** No decoration shows weather the rules don't have |
| 4 | **Which of the twenty should never be built?** | **Struck:** tunnel vision (6); gathering mana (15), too close to the cut spell circles; the shock ripple (17) as an approximation (a true one waits for the screen pass). **Built already:** the flinch (8, #2270); the death (9), which became the morph (#2271) |
