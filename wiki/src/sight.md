# Sight and memory

## Line of sight

You see in straight lines, and line of sight works both ways: if you have a clear line to a cell,
anything standing there has a clear line to you. [Walls](terrain.md#walls) and closed
[doors](doors.md) block sight; open doors and most floor do not. Some other terrain blocks sight
too, such as [trees](terrain.md#terrain-tree), [boulders](terrain.md#terrain-boulder), and
[crags](terrain.md#terrain-crag) (see [Terrain](terrain.md)).

The farthest you can see is 40 cells. The edge of any radius is slightly rounded: a cell counts as
within radius `r` when its squared distance is at most `r² + r`.

## When you see a cell

A cell is visible when it is in line of sight, within 40 cells, **and** one of these is true:

- it is [lit](light.md#what-light-is) brightly enough for your eyes (your [vision type](vision.md) sets how bright), or
- it is close enough to be seen with [darkvision](vision.md#the-four-types).

The cell you stand on is always visible.

You see a [creature](creatures.md) when you see its cell **and** you have
[noticed](skill-uses.md#being-noticed) it. So a creature in the dark is hidden from you unless it
is within your [darkvision](vision.md#the-four-types), and a creature carrying a
[light](light.md#light-sources) shows up. You may still hear one you cannot see (see
[Hearing](hearing.md)). Objects lying on a cell are seen the same way as creatures, with no
noticing (see [Objects and your pack](objects.md)).

A creature that is not your foe you notice at once. A foe you must notice: every turn you look at
each foe on a cell you see, and make the same check a creature makes for you. Most creatures are
noticed at once; a sneaky one in a dim room may get close first. Until you notice it, it is not
shown at all, though its torch or lantern still shines where you can see. Nothing marks it, and
what it does is told as "something" ("Something hits you."). When it strikes you, or you strike
at it, you notice it. Once noticed, it stays noticed while you see it, and for some turns after.

Creatures see by these same rules, each with its own eyes. Standing in the dark hides you from a
creature that cannot see in the dark. A lit [lantern](lantern.md) shows you to any creature that
has a clear line to you and is near enough. See [Creatures](creatures.md).

If you see floor through a narrow gap, you also see the walls around that floor, so a lit passage
never appears without its walls. Such walls show only the terrain itself: no creatures or objects,
and nothing beyond them. In total darkness this does not apply to your own cell, so you see only
yourself.

## Memory

The game remembers the terrain you have seen on each level, as you last saw it, and the piles of
objects lying on it. Remembered cells are drawn dim and washed out. A [door](doors.md) you saw open is
remembered open until you see it closed. A pile is remembered as it lay when you last saw it, even
if it changed since, and forgotten once you see it gone.

Memory holds terrain and objects only. You never remember creatures, effects, or the light that
was there. When you look away, a creature you saw drops off the map, and remembered cells lose
their light: they are simply dimmed. The faint `◌` markers of [sounds you heard](hearing.md) last only
until your next turn.

## The overworld is different

On the overworld sight follows the [time of day](time.md#days), the [moon](sun.md#moonlight), and the [weather](weather.md), not [light](light.md#what-light-is). See
[The overworld](overworld.md).

See also: [Vision types](vision.md), [Hearing](hearing.md), and
[How creatures behave](creature-behaviour.md).
