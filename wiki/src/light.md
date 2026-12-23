# Light

Light decides what you can [see](sight.md) in the dark places of the world. It is part of the
rules, not just decoration.

## What light is

Every cell has a light level with four channels: red, green, blue, and ultraviolet (UV). For each
channel, 255 means fully lit: a surface then shows its true color. More than 255 is overbright, and
the surface brightens a little further. Colored light is real: a red [crystal](terrain.md#terrain-crystal) lights its
surroundings red, and a surface lit only by red light shows only red.

A cell's light is the sum of:

- the level's **ambient** light (zero in most [dungeons](dungeons.md), so they are dark),
- **[sunlight](sun.md#the-suns-path), [moonlight](sun.md#moonlight), and [sky light](sun.md#sky-light)** under the open sky, dimmed by [clouds](weather.md#clouds-and-light) (see
  [Sun, moon, and sky](sun.md) and [Weather](weather.md)), and the part of it that comes in
  under a roof through doors and windows ([daylight indoors](sun.md#daylight-indoors)),
- every **light source** that reaches the cell.

Light does not bounce: a cell just past a light's reach is dark, however bright the floor beside
it.

A [sanctuary](special-rooms.md#room-sanctuary) adds a faint warm glow of its own.

## Light sources

Light comes from [wall torches](terrain.md#terrain-wall-sconce), [torch stands](terrain.md#terrain-sconce), [braziers](terrain.md#terrain-brazier), lamps, magical [crystals](terrain.md#terrain-crystal), glowing [fungus](terrain.md#terrain-fungus), [runes](terrain.md#terrain-uv-rune), [lava](terrain.md#terrain-lava), the
[altar](terrain.md#terrain-altar), [creatures](creatures.md) that carry a torch, and your own [lantern](lantern.md).
A lightning or fire spell [flashes](spell-types.md#flashes-of-light): what it reaches is lit until
you act again.
The [glow](spell-glow.md) of someone with a buff or a hex is only for show and lights nothing.
Each source has a color (its red, green, blue, and UV at the source), a brightness there (as
normal eyes see it; see [vision](vision.md#the-four-types)), and a reach in cells:

{{#include generated/lights.md}}

Light is strongest at the source and fades smoothly to nothing at the edge of its reach.
[Walls](terrain.md#walls), closed [doors](doors.md), and anything else that blocks
[sight](sight.md#line-of-sight), such as [trees](terrain.md#terrain-tree) and
[boulders](terrain.md#terrain-boulder), stop light. A light source in a cell that blocks sight,
such as one on a closed door, gives no light at all. The one exception is a
[wall torch](terrain.md#terrain-wall-sconce), set into its wall: it lights the open cells beside it,
but never through the wall.

Shadows come from the same rule. A pillar or a wall casts a shadow behind it, away from the light,
and the cells there get none of that light.

### A dropped torch

Some [creatures](creatures.md) carry a torch in hand. When one dies, the torch falls with it, still
burning: on the cell where it died, or on an open cell beside it, at random. It burns on the floor for a while,
then goes out, and nothing of it is left. You cannot pick it up while it burns. On the floor it
gives less light than it did in the creature's hand: compare the Fallen torch with the carried
torch in the table above. These creatures drop their torch:

{{#include generated/fallen-torches.md}}

## Your light gives you away

Light also decides whether a [creature](creatures.md) [notices](skill-uses.md#being-noticed) you.
Two things count, apart:

- **The light on your cell**, from every light but your own, as the creature's
  [eyes](vision.md#the-four-types) take it. Under the eye's threshold, the dark helps you a little;
  above it, every bit of light counts against you, more the brighter it is.
- **The light you give off**: your [lantern](lantern.md), a torch, a glowing item, a spell's glow,
  being on fire. It makes you a **beacon**: it takes points off your chance to stay unnoticed, and
  while you shine you get no help from the dark or from being far off. Only the strongest light
  you give off counts:

{{#include generated/light-beacons.md}}

A hooded lantern is the least bad: it shows the way and leaves your own cell dark. A creature's
own light counts too: a kobold's torch lights up whoever creeps toward it. The Phoenix's
[Inner light](horoscope.md#talent-inner-light) and the profane gift
[Ember-veined](profane-gifts.md#talent-ember-veined) are faint glows, but glows all the same: their
bearer is always a beacon, if only a dim one.

## Walls

A source lights a wall the way it would light a floor cell at the same distance, but only where you
can see a face of the wall that the source lights. So light never seems to leak through walls.

## What is only for show

Some effects look like light but never change what you can see:

- **Flicker.** Torches and fires flicker and drift in color, and lamps burn more calmly. Magical
  light ([crystals](terrain.md#terrain-crystal), [runes](terrain.md#terrain-uv-rune),
  [fungus](terrain.md#terrain-fungus)) holds perfectly steady. Flicker can be switched off in the
  [settings](settings.md).
- **Creature shadows.** [Creatures](creatures.md), you included, cast soft shadows. They are only
  drawn: a creature cannot hide in another creature's shadow, and nobody sees you any less for
  standing in one.
- **The shape of a shadow.** With Lighting set to dynamic, a tree, a stone, a statue, or a fence
  casts the shadow of its own shape from every lamp and fire. For the rules a shadow covers whole
  squares, and only things that block sight cast one: a statue hides nobody from the light.
- **Shadowed corners.** Floor right beside a wall, a closed [door](doors.md), or a tree is drawn
  darker, darkest in a corner, fading out within a third of a square, so a room has depth. Only
  daylight and a room's own light are shaded: a torch or a lantern lights a corner as fully as
  anywhere. Nothing there is any darker for the rules: you see,
  and are seen, as well in a corner as anywhere in the same light.
- **Glow and particles.** Sparks over a [brazier](terrain.md#terrain-brazier) or the glow of a [rune](terrain.md#terrain-uv-rune) are decoration.
- **Falling rain.** The drops are decoration; the clouds that dim the light are not (see
  [Weather](weather.md)).
- **Lit air.** Air thick with [smoke](spell-rules.md#zones), gas, or
  [falling snow](weather.md#snow) dims a little what lies in it, creatures too, and glows in the
  light of a lamp, a torch, or a fire nearby, less the further it is from the light. Its edges
  are soft. Dust on a [dusty floor](terrain.md#terrain-dusty-floor) lies on the floor and leaves
  the air clear.
  Sunlight and moonlight light no air. Walls stop it. It is drawn on the cells you see, never
  on the overworld map, and hides nothing: you see, and are seen, as well as without it. It goes
  with the Bloom and glow switch.

Each of these except creature shadows and shadowed corners has its own switch in the
[settings](settings.md), and [reduced effects](settings.md) turns them all off. Creature shadows
and shadowed corners have no switch of their own: reduced effects and the Low [graphics
quality](settings.md) leave them out. Low leaves out lit air too.

See also: [Sight and memory](sight.md), [Vision types](vision.md), and [Your lantern](lantern.md).
