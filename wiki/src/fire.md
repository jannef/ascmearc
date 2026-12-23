# Fire

Grass, bushes, trees, wooden doors, furniture, and [webs](terrain.md#webs) can catch fire. A fire
burns for a while, spreads to whatever burns around it, and then dies out, leaving scorched earth
or a charred tree. Webs, furniture, and doors burn away to the floor they stood on: a
burnt table leaves the planks under it, not a patch of stone, and a burnt door an empty doorway.
Where that ground burns too, it goes with them: a burnt gate on grass leaves scorched earth, and
the grass under a statue or a standing stone burns with the field around it.
A fire also leaves soot on the floor and walls around it as it dies out (see
[char](hit-points.md#char)).

## What sets it alight

Any fire that spreads over an area sets what burns there alight: a
[Fireball](magic.md#spell-fireball), [Burning hands](magic.md#spell-burning-hands), a dragon's breath, burning oil, a pool of
burning pitch. So does a fire left burning on a cell, such as a burning arrow that lands in dry
grass. Cold and other kinds of magic set nothing alight.

Stone, earth, roads, and water never burn. Neither do [marsh](terrain.md#terrain-marsh) and
[reeds](terrain.md#terrain-reeds), which stand in wet ground, so a wet patch stops a grass fire.
The overworld map never burns.

## How it spreads

Fire spreads to whatever burns on the eight cells around a burning cell, but not at once. A cell
catches only after it has stood next to fire for a while without a break: its **catch time**. If
every fire beside it burns out first, it does not catch.

How long a fire burns depends on what is burning. Dry grass flares up and is gone in two turns,
while a tree burns for two minutes:

{{#include generated/fire-burnable.md}}

The catch time depends on what would catch and on the [weather](weather.md#how-the-weather-changes)
over it. Rain does not put a fire out: a cell that is burning burns to its end. But wet ground
takes much longer to catch. In rain, a burning patch of grass dies out before the grass beside it
catches, so a grass fire does not sweep the field. A burning tree lasts long enough to light the
grass around it, and a forest still burns, slowly. In heavy rain even a tree burns out alone.

Under a roof, underground, and in dungeons there is no weather, so the clear-weather times apply.
The catch times, in seconds:

{{#include generated/fire-catch.md}}

> **Example: a tree in the rain.** A tree beside grass catches fire while it rains. The grass
> needs 60 seconds next to fire to catch in rain, and the tree burns for 120, so the grass
> catches after 60 seconds and burns for 24. The grass beyond it stands next to that fire for
> only those 24 seconds, short of its 60, so the fire stops there.

Fire spreads from cell to cell in game time, not by your turns, so it keeps burning while you
[rest](resting.md#how-resting-works), and the result is the same however long you wait.

A burning web that covered grass or other ground leaves that ground behind, and if it burns, it
catches in turn.

## Standing in fire

A burning cell lights up the area around it. Whoever is in it is burned at the start of each of
their turns, and on every step into it. [Fire resistance](damage-types.md#armour-and-resistance) takes its share. You
cannot walk into a burning tree or burning woodwork at all until it has burned away.

Creatures keep out of fire when they can. They go round a burning cell when the way round is not
much longer, and one standing in fire steps out of it. A creature caught fast in a web cannot,
which is the point of setting the web alight. Creatures that fire cannot hurt pay it no mind.

{{#include generated/fire-harm.md}}

## Putting it out

Frost and wind put fires out: a cold spell such as [Frost](magic.md#spell-frost) over the
flames, or the line of a [Gale](magic.md#spell-gale). The cell is just what it was before it caught, unburnt.
