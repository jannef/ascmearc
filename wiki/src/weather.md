# Weather

Under the open sky (outdoor areas and the [overworld](overworld.md)) there is weather: **clear**,
**overcast**, **rain**, or **heavy rain**. It is the same everywhere in the land at a time. In
[dungeons](dungeons.md) you cannot tell what the weather is outside.

The [pause menu](the-screen.md#menus) (`Esc`) tells the weather while you are under the sky, for
example *The 12th of Rainmoon, 1444, under a waxing gibbous moon, rain at 9 °C, the world waits.*
It calls clear weather *clear skies* and overcast *grey skies*. In the cold it says *snow* and
*heavy snow* (see [Snow](#snow)).

## How the weather changes

The weather changes every three hours or so, not always on the hour. It tends to last: a rainy
spell often goes on for half a day. It mostly changes to a neighbouring kind: from clear to
overcast, from overcast to rain, from rain to heavy rain, and back. When it changes, the
[light](light.md#what-light-is) dims or brightens over about an hour as the clouds come and go.

How likely each weather is depends on the [month](time.md#the-calendar). The land has Helsinki's
climate, each month like its month of our year, Frostmere like January. Winter is grey: in
Darkening and Deepwinter the sky is clear less than a fifth of the time, and it rains on
most days. Late spring and summer are the sunniest, clear about half the time, with summer
showers. In the cold, rain falls as [snow](#snow). The chances by month:

{{#include generated/weather.md}}

Over many days each weather comes up as often as its chance says. Nothing you do changes it: the
weather is the same however you spend the time, waiting, resting, or travelling.

## Clouds and light

Clouds take light away from the sky. They block most of the direct light of the
[sun](sun.md#the-suns-path) and the [moon](sun.md#moonlight), so [shadows](sun.md#shadows) grow
faint. They spread some of that light over the whole sky, so the light is flat and grey. Overcast
days are duller, and rainy days darker still:

{{#include generated/weather-effects.md}}

By day you still see well enough in any weather. After sunset the worse the weather, the sooner it
is too dark for [normal eyes](vision.md#the-four-types). At night clouds hide the
[moon](sun.md#moonlight): under an overcast sky even a full moon is too faint for
normal eyes. So [outdoor areas](overworld.md#local-areas) are dark unless you
bring a [lantern](lantern.md). See [Sun, moon, and sky](sun.md).

## Clouds and warmth

The weather also changes the temperature: clear nights are colder, overcast ones milder, and rain
cools the air (see [Temperature and ice](temperature.md)).

## Rain and sight

On the [overworld](overworld.md), rain shortens how far you [see](sight.md) by the cells in the last
column above, but never below the 2 cells you see on the darkest night. Overcast skies take no
cells away. At night, though, any cloud cover dims the moon, and with it how far you see by
moonlight: on an overcast night a full [moon](sun.md#moonlight) shows you less than on a clear one.
On foot, in outdoor areas, the weather changes the light, and how fast fire spreads.

## Rain and fire

Rain does not put out a fire, but wet grass and wood take much longer to catch from the
[fire](fire.md#how-it-spreads) beside them. In rain a grass fire dies out where it started, unless
something that burns long, such as a tree, keeps it going.

## Snow

When it rains in the cold, it snows instead: rain falls as light snow and heavy rain as heavy
snow. Everything rain does, snow does too: it darkens the sky, shortens your sight on the
overworld, and slows fire.

{{#include generated/snow-falls.md}}

### Snow on the ground

Snow piles up through the winter: first a dusting, then more and more. Warm spells melt some of
it, and by late spring it is gone. The snow on open ground is the same depth everywhere under the
sky. Some ground holds less of it: in a forest the trees catch some. None lies on water, marsh,
or anything burning, and none indoors or underground.
[Ice](temperature.md#walking-on-ice) of every thickness holds snow like the ground, but only the
snow that fell after the water froze: a pond that froze last night lies almost bare in a deep
white field.

Deeper snow is slower to walk through:

{{#include generated/snow-depths.md}}

This counts as rough ground: the [Balance](skills.md#skill-balance) skill takes away part of the
extra time, and walking through it trains Balance. On the overworld, deep snow makes a journey
take longer in the same way, and Survival shortens it as usual. Creatures wade through it too,
except the [weightless](creature-traits.md#trait-weightless): those that fly and the incorporeal.

> **Example: a day of heavy snow.** Heavy snow falls all day on bare ground, well below freezing.
> It brings 14.4 mm of water: 14.4 cm of snow as it falls. It settles as it lies, so by the end
> of the day it is 11 cm deep.

### The early snow

Winter comes early to the Ascmearc. In the year you set out, the frost and the first snow arrive
a few days before you do. From Darkening 9 until Darkening 15 the open air stays below freezing,
so still and shallow water starts to [freeze](temperature.md#water-freezes). On Darkening 9 and
10 it snows: a day and a half of heavy snow, then light snow through the night that stops just
before your first morning. You set out over white ground. When Darkening 15 begins, the month's
own weather returns, and the snow lies or thaws with it.

These are the only days whose weather is fixed; the rest of the year is left to chance. Where a
row says "As usual", the weather or the air is what it would have been. Rain in the frost falls
as snow:

{{#include generated/weather-overrides.md}}

### Tracks and melted patches

Every step into the snow packs it down: yours, and every creature's that walks. A creature
that [flies](terrain.md#flying) leaves no track, and neither does an
[incorporeal](creature-bodies.md#incorporeal-creatures) one. Each step presses the snow a little
firmer (see the numbers above), so a busy path sinks lower with every step but never wears
through to the ground. Packed snow looks greyer and a little bluer than fresh snow, and darker
the firmer it gets, so a trail shows. Packed snow is shallower, so it is quicker to
walk: a trodden trail costs only what its own depth does. Fresh snow falls on a trail as on the
rest of the field and fills it in again.

[Fire](fire.md#how-it-spreads), a burst of heat, and digging melt or clear the snow instead: only
the snow that falls afterwards lies there.

### Blood on snow

[Blood](hit-points.md#blood) shows red on the snow, until enough fresh snow falls on it to cover
it (see the table above). Then you no longer see it.

## Trees through the year

Leafy trees and bushes follow the seasons. Pines keep their needles all year. A leafy tree goes
from bare to budding, then to its first leaves (*mouse-ear*, a haze of bright yellow-green), full
fresh leaf, and summer's dark green. In autumn the leaves turn yellow, orange, and red (*ruska*),
thin, and fall. The run begins in Darkening, so the leafy woods start bare.

A bare, budding, leafing, or half-bare tree lets your [sight](sight.md#line-of-sight) through and
keeps no sunlight off the ground: the thin [shadow](sun.md#shadows) its branches throw is only
drawn. A tree in full leaf, green or turned, blocks sight again. You still
cannot walk through either. Bushes never block sight.

The weather drives it, not the date. The spring's warmth brings the leaves out, so a cold spring
holds them back. In autumn the shortening day starts the turn, and the cold after it brings the
leaves down. The colour changes slowly through each stage: in autumn a tree goes from green to
yellow, orange, red, and brown before it is bare. Each tree is a little early or late, so the
woods turn in a wave of colours:

{{#include generated/leaves.md}}

Grass and flowers keep the same year. Grass and tall grass are green from the first leaves until
autumn, yellow through the ruska, and lie withered from the leaves' fall until the buds come out
in spring. Wildflowers, buttercups, and bluebells bloom from the first leaves, fade in the ruska,
and stand as withered stalks through the winter. Each patch is a little early or late, as the
trees are.

## Messages and resting

When the weather changes while you are under the sky, the [message line](the-screen.md#messages) says so:

| From | To | Message |
|---|---|---|
| Clear | Overcast | "Clouds gather." |
| Clear or overcast | Rain | "It starts to rain." |
| Clear or overcast | Heavy rain | "It starts to pour." |
| Rain | Heavy rain | "The rain grows heavy." |
| Heavy rain | Rain | "The rain eases." |
| Rain or heavy rain | Overcast | "The rain stops." |
| Rain or heavy rain | Clear | "The rain stops and the sky clears." |
| Overcast | Clear | "The sky clears." |
| Clear or overcast | Snow or heavy snow | "It starts to snow." |
| Snow | Heavy snow | "The snow grows heavy." |
| Heavy snow | Snow | "The snow eases." |
| Snow or heavy snow | Overcast | "The snow stops." |
| Snow or heavy snow | Clear | "The snow stops and the sky clears." |
| Rain or heavy rain | Snow or heavy snow | "The rain turns to snow." |
| Snow or heavy snow | Rain or heavy rain | "The snow turns to rain." |

Arriving under the sky says nothing; the pause menu tells the weather.

Rain or snow starting, or growing heavier, wakes you: it stops a [rest](resting.md). That
counts rain turning to heavy snow, or snow to heavy rain, too. Other news (clouds gathering or
parting, the rain or snow easing or stopping, or turning to the other no heavier than before) is
written to the message line but does not stop a rest.

## What you see

While it rains, faint drops fall on the cells you see under the sky, splash on open ground, and
ring on still [water](terrain.md#water). They never fall under a roof. Heavy rain falls thicker.
Drops are lit like everything else, so you hardly see them at night except in the light of your
[lantern](lantern.md). The Weather switch in the [settings](settings.md), and [reduced
effects](settings.md), turn the falling rain off. The darker light stays, since it is part of what
you see.

While it snows, faint flakes drift slowly down instead, under the sky only. The Weather switch
turns them off too. Snow on the ground lies white, bluish in shade. A thin layer lies in
patches with the ground between; from about 4 cm it covers the ground. The ground's own marks
fade as it deepens: grass first, at 3 cm, furrows at 6 or 7, tall grass and crops later, roads
last. A faint trace of each stays, so you can still tell a field from a road. Whatever stands
under the open sky and is not walked onto rises out of it with a little snow on top: fences,
trees, stones, chests, anvils, barrels, tables, and the like. Bushes and reeds do too, and in
winter so do the mountains on the [overworld](overworld.md#travel). Doors, gates,
[stairs](terrain.md#stairs), items, [locations](overworld.md#locations) on the map, and what you
walk onto are never buried. If
one of them, or anything standing in the snow, is too pale to see on the white, it turns dark in
its own colour. A creature standing in snow has a dark outline, so you
can see it on the white. [Look mode](controls-prompts.md#look-mode) names the snow
(*snow-dusted*, *snow-covered*, *snow-buried* grass). It is part of what you see, so no switch
hides it. Cells you remember show today's snow.

See also: [Sun and moon](sun.md), [Temperature and ice](temperature.md), and
[The overworld](overworld.md).
