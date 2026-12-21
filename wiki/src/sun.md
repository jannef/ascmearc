# Sun, moon, and sky

## Which places have a sky

[Outdoor areas](overworld.md#local-areas) and the [overworld](overworld.md) lie under the open sky.
They are lit by the sun and the sky by day, and by the moon at night. [Dungeons](dungeons.md) never
are. Terrain with a roof, such as the floor under a [gazebo](terrain.md#terrain-gazebo-floor), never
gets sun, moon, or sky light of its own, even on an outdoor level. Only the light that comes in
from outside reaches it (see [Daylight indoors](#daylight-indoors)). What stands on a roofed floor,
a table or a post, is under the same roof.

Everything on this page is for a clear sky. Clouds dim the sun, the sky, and the moon, and soften
their shadows; see [Weather](weather.md).

## The sun's path

The land lies as far north as Helsinki, on a world tilted as ours is, so the sun moves as it does
over Helsinki. It rises somewhere in the east (the right side of the map), stands highest at noon
(12:00) due south (the bottom of the map), and sets somewhere in the west (the left).

The seasons change its path through the year:

- **Midsummer**, the 21st of Highsun: the sun rises in the north-east at about 02:30 and sets in
  the north-west at about 21:30, almost 19 hours of sun. At noon it stands 53 degrees up.
- **Midwinter**, the 21st of Deepwinter: the sun rises in the south-east near 09:00 and sets in the
  south-west near 15:00, under 6 hours of sun. At noon it is only 6 degrees up.
- **The equinoxes**, the 21st of Seedtide and of Leaffall: about 12 hours of sun, rising due east
  and setting due west, 30 degrees up at noon.

The year has the calendar's 360 days, and the sun goes round once a year. The clock follows the
sun: it always stands highest at 12:00. On the 21st of each month:

{{#include generated/daylight.md}}

Sunrise and sunset are the moments the sun's upper edge crosses the horizon. Resting until dawn or
dusk (see [Resting](resting.md)) ends at them.

Its light changes with its height:

- Just after sunrise it is dim and deep orange. It turns orange, then warm gold, then warm white as
  it climbs, and from 40 degrees up it is a bright neutral white.
- The evening runs the same way in reverse.
- A winter sun never climbs high: even at noon in Deepwinter its light is a low, warm orange.

## Sky light

By day every cell under the sky also gets a dim, bluish **sky light**, whether it is in the sun or
in shadow. It is what keeps the shade from being black. Sky light is dimmer and more violet while
the sun is low.

After sunset the sky glows on in a violet **twilight** that fades as the sun sinks. It is gone once
the sun is 12 degrees below the horizon. In winter that takes about an hour and a half, near the
equinoxes a little less. Around midsummer the sun never sinks that far: the night stays a dim
twilight from dusk to dawn, the **white nights**.

## Daylight indoors

A house by day is not dark inside. Light from outside comes in through an open door, a window, or
a gap in the roof, and lights the rooms near it. Each step farther in gets less of it, and past a
few steps none arrives. Walls stop it, and so does a closed door: shut the door and the room goes
dark.

The light that comes in is the light of open ground in full sun: the [sun](#the-suns-path), the
[sky light](#sky-light), and the [moonlight](#moonlight) together. So a room is bright by its door at
noon, dim in the evening, and dark at night unless the moon is out. Each step can go to any of the
eight cells around, so the light turns corners, losing more at every turn.

{{#include generated/indoors.md}}

Like any light, it decides what can be [seen](light.md#what-light-is): by day you, and anything
watching, can see into a room near its open door without a lantern.

## Shadows

Terrain stands a number of cells tall (see the height column in the [terrain](terrain.md) table):
[trees](terrain.md#terrain-tree) 2, [pines](terrain.md#terrain-pine) and
[spruces](terrain.md#terrain-spruce) 3, [standing stones](terrain.md#terrain-standing-stone) 3,
[reeds](terrain.md#terrain-reeds) 1, [walls](terrain.md#walls) 1, and
[bushes](terrain.md#terrain-bush) and [drystone walls](terrain.md#terrain-drystone-wall) half a
cell. Anything tall casts a shadow
away from the sun. Cells in a shadow get no direct sunlight, only sky light. Shadows are long when
the sun is low, at dawn and dusk, and short at noon, when a tree's shadow falls just a cell or so
from it. Shadows turn as the sun moves.

[Bare trees](weather.md#trees-through-the-year) stand 2 cells tall, like trees in leaf, and
[fences](terrain.md#terrain-fence), [gates](terrain.md#terrain-gate-closed), statues, and furniture
stand 1. So their shadows take the sun from the ground behind them too, though you can see past
them.

[Creatures](creatures.md) cast soft shadows too, but those are only for show and do not change what you can see.

## Night and the moon

At night, once the twilight has faded, there is neither sun nor sky light. What [light](light.md#what-light-is) there is comes from the **moon**.

### Phases

The moon waxes and wanes once a month: its cycle from new moon to new moon is 30 days, the length
of a month, so its phases fall on the same days every month.

- **New moon** on the 1st: the moon is dark and gives no light at all.
- It **waxes** through the first half of the month. Around the 8th it is half lit (the first
  quarter).
- **Full moon** on the night from the 15th to the 16th: the whole moon is lit.
- It **wanes** through the second half, half lit again around the 23rd (the last quarter).

The [pause menu](the-screen.md#menus) tells the phase; see [Time and the calendar](time.md#the-moons-phase).

{{#include generated/moons.md}}

A second, small moon, **Wrecca**, crosses the sky too, but it gives no light: everything on this
page is the Moon's. Wrecca's phases, the eclipses, and the moons' other meetings are on [The
sky's events](sky-events.md#the-moons).

### The moon's path

The moon crosses the sky east to south to west, as the sun does. It stands its phase ahead of the
sun:

- A new moon stands beside the sun, so it is up by day and never in the night sky.
- A first-quarter moon is a quarter of the way round the sky from the sun: it rises around noon
  and stands high at dusk.
- A full moon stands opposite the sun: it rises around sunset and stands highest in the south at
  midnight.
- A last-quarter moon rises around midnight and stands high at dawn.

Being opposite the sun, a full moon takes the path the sun takes half a year away. A full moon in
winter climbs as high as the midsummer sun, about 53 degrees, and stays up all the long night. A
full moon in summer barely clears the horizon. The moon's path is also tilted 5 degrees from the
sun's, so it can stand up to 5 degrees higher or lower than that.

### Moonlight

Moonlight is faint and slightly purple. It is brightest when the moon is full and high in the sky.
It is weaker when only part of the moon is lit, and faint just after the moon rises and just before
it sets. By day there is none: the sun drowns it out. So moonlight grows as the evening twilight
fades, and fades away in the morning twilight. Besides its direct light, the moon gives a very faint
glow from the whole sky, on every cell under the sky.

Tall things cast **moon shadows** away from the moon, just as they cast shadows from the sun: long
while the moon is low, short when it is high. In a moon shadow there is only the faint glow of the
sky.

What you can see by moonlight depends on your [eyes](vision.md):

- **[Normal eyes](vision.md#the-four-types)** can just make out open ground, dimly, under a full or nearly full moon high in
  the sky, but nothing in its shadows. Under a half moon, a low moon, or a new moon they see
  nothing without a light.
- **[Low-light eyes](vision.md#the-four-types)** see by a half moon too, and under a full moon some of the shade as well.
- **[Darkvision](vision.md#the-four-types)** sees what normal eyes see, and everything within its radius as always.

Clouds hide the moon too: under an overcast or rainy sky even a full moon is too faint for normal
eyes (see [Weather](weather.md)).

When the moon is new or down, outdoor areas are dark unless you bring a
[light](light.md#light-sources) of your own, so light your [lantern](lantern.md). A few things,
such as a torch-carrying [creature](creatures.md) or a glowing [altar](terrain.md#terrain-altar),
shine on any night.

The overworld is a special case. At night it is drawn by a faint cold light, so you can tell the
cells you see from the ones you only remember, and moonlight comes on top of that. The cold light
does not decide what you see there, but the moon does widen your sight. See [The
overworld](overworld.md).

See also: [Sight and memory](sight.md) and [Temperature and ice](temperature.md).
