# Ascmearc design — 3. Rendering

Part of the design document; the index is [`specification.md`](../specification.md).

## Glyphs and layers

- Glyphs come from a bundled OFL-licensed monospace font, rasterized at the exact pixel size. Still glyphs are drawn 1:1, crisp at any size and DPI. Moving, scaled, or turned glyphs use a supersampled copy.
- Layers, bottom to top: the map grid (terrain, remembered terrain, objects, known traps, stains, in-cell animation), free glyphs (creatures, missiles, anything that moves or grows past its cell) with the particles under and over the creatures, the UI, and post-processing.
- Drawing cost follows the viewport, never the level's size.
- A pile shows its top object. Known stairs and locations keep their glyph over a pile. A known trap shows over everything on its cell: danger first.
- Perception states: a visible cell is drawn fully. A remembered cell is dim and desaturated, terrain and objects as last seen, never creatures, effects, or current light. An unknown cell is blank.
- Glyph animation (wave, flow, pulse, shimmer, cycle) is declared in data. Each cell has its own phase, so neighbours never move in lockstep.
- Wide fields of outdoor ground and water vary faintly in colour from cell to cell, by position, so they read as texture, never as noise or stripes. Declared per terrain in data.
- Water is calm: a faint swell, rare glints that reflect nearby light (dark water never glints), and running water drifting downstream as one surface. Flow is presentation only: no rule reads it.
- A composite animated thing shows the colours of what it wears in horizontal bands. Never a rainbow, never a cycle through the colours.
- Marks drawn on creatures (unaware: a cooler colour; ally: a faint underline) tell state without hiding what the creature is. They look the same with effects on or off.

## Visual light

- Visual lighting is derived from the perception snapshot's gameplay light. It is smoothly interpolated between cells, but never across walls or into unseen cells.
- Two lighting modes, a setting: basic (one light a cell, smoothed; the default, and what reduced effects draws) and dynamic (each point light drawn per pixel from where it is, with the gameplay falloff). Dynamic light is the same light at every cell's centre and never lights a cell the game calls dark, except past a thing the player sees that stops light: its shadow has the thing's own shape there, not a whole cell's.
- Visual-only light changes (flicker, hue drift, dips, creature shadows, the light of missiles and spell effects) never affect gameplay. Magical light is steady. Firelight is gently alive, felt more than noticed, never strobing.
- Creature shadows are visual only: creatures never hide in each other's shadows. They are long when the sun or moon is low.
- Darkvision shows as a faint monochrome that fades with darkness and distance. UV light is drawn only for eyes that see UV.
- Bloom takes only glowing glyphs. Lit colours stay at most white, so glyph cores stay readable.

## Motion and time

- Visual time runs while gameplay waits. Animation never blocks or changes gameplay. New input finishes running animations at once, so fast play never waits.
- Visual randomness uses its own random source and never touches gameplay randomness.
- Particles, missiles, and spell effects are pure functions of visual time and the event that made them. Only what the player perceives emits or is drawn.
- Missiles fly on screen along the cells the player saw. What lands is held back until the missile arrives.
- Frozen visual time makes every capture reproducible.

## Effects

- Effects are subtle: sparse, short-lived particles, gentle glow, barely visible distortion, short fades. Spell effects are the one place where effects may be loud, and they are short, never garish.
- Particles are data: a fixed vocabulary of numbers and small curves, no scripting. A kind says how one sort of particle is born, moves, and looks; the thing that emits (a terrain, a creature, an object, a spell effect, a weather) places a kind by name. A mod writes its own. A value outside its range, or content past the limits file, fails the load instead of being cut short in silence (`docs/dev/rendering.md` "Particles").
- The graphics quality (Low, Medium, Max) is what the graphics may cost the machine, one setting every costly part of the picture may read. It sets how many particles a scene may hold: a lower one gives up the faintest follow-ups and the farthest ambient sources first. Until the player chooses, the game picks it for the machine's GPU at the first launch, and again only when the GPU changes; it never changes the player's choice. The particle switch and reduced effects still turn particles off whatever the quality.
- Every effect has its own switch. Reduced effects turns them all off. Blood is a content preference, not an effect, so reduced effects leaves it alone. The spell glow is information, so reduced effects only stills it.
- Effects that move the whole view can cause motion sickness, so a setting of their own, Reduce motion sickness, turns them all off (today the screen shake and the world swaying while the player reels or swims); each effect says whether it is one. Effects in one spot, such as a blast's ring of wavering air, stay.
- No information depends on an effect. With animation off, heard sounds keep a still marker, and the spell glow stays without its glints rather than vanish.
- Weather is drawn: rain falls only on visible cells under the open sky and is lit like other particles. The darker look of a rainy day comes from the gameplay light, not from an effect.
- Blood and char tint cells by amount and dry with time. A little is barely there; only many deaths in one place look gory.
- Spell glow: an actor with a buff or a hex has its glyph glow and glint in the colour of its first effect's school, only where the player sees. It sheds no light. Spell circles about buffed and hexed actors are gone (the owner, #2173), and so is their renderer (#2240).

## Readability

- Colour palettes (default, high contrast, red-green colourblind) transform colours on output. Game data colours are never altered.
- UI text keeps at least 4.5:1 contrast.
- The UI never conveys information by colour alone: the selected row has a `>` marker and refusals start with `!`.
