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
  [Sun, moon, and sky](sun.md) and [Weather](weather.md)),
- every **light source** that reaches the cell.

Light does not bounce: a cell just past a light's reach is dark, however bright the floor beside
it.

A [special room](special-rooms.md) can change that. A [shadowed room](special-rooms.md#room-shadowed)
drains all of it, and a [sanctuary](special-rooms.md#room-sanctuary) adds a faint warm glow of its
own.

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
- **Shadowed corners.** Floor beside a wall, a closed [door](doors.md), or a tree is drawn a
  little darker, and a corner more, so a room has depth. Nothing there is any darker for the rules: you see,
  and are seen, as well in a corner as anywhere in the same light.
- **Glow and particles.** Sparks over a [brazier](terrain.md#terrain-brazier) or the glow of a [rune](terrain.md#terrain-uv-rune) are decoration.
- **Falling rain.** The drops are decoration; the clouds that dim the light are not (see
  [Weather](weather.md)).
- **Lit air.** Near a lamp, a torch, or a fire, air thick with [smoke](spell-rules.md#zones),
  [dust](terrain.md#terrain-dusty-floor), or [falling snow](weather.md#snow) glows a little in
  its light. Sunlight and moonlight light no air, except in a light shaft. It is drawn on the
  cells you see and hides nothing. It goes with the Bloom and glow switch.
- **Light shafts.** Under a roof, the sun by day or a moon by night shines in through a window,
  an open doorway, or a hole in the roof as a beam of light with dust in it. The beam falls the
  way the shadows do, away from the sun: long when the sun is low, short at noon. A window on the
  shady side lets none in. Only for show: the floor under a roof is as dark for the rules as
  before, so you see a beam only where a lamp or your own light lets you see the floor. It goes
  with the Bloom and glow switch.

Each of these except creature shadows and shadowed corners has its own switch in the
[settings](settings.md), and [reduced effects](settings.md) turns them all off. Creature shadows
and shadowed corners have no switch of their own: reduced effects and the Low [graphics
quality](settings.md) leave them out. Low leaves out lit air and light shafts too.

See also: [Sight and memory](sight.md), [Vision types](vision.md), and [Your lantern](lantern.md).
