# Every status effect

How [status effects](status-effects.md) work, and the common ones in words, are on their own page.
These tables give every status effect in four groups, with the exact paces. **What it does** is
what it costs and changes while it lasts, and how you see it on others. **Caused by** is where it
comes from; the creatures whose attacks cause it are listed in [Who causes it](#who-causes-it).
**How it ends** is how it wears off, and every way to end it at once.

## Harmful

These cost [hit points](hit-points.md#hit-points) or [mana](mana.md) as time passes, and can kill.

{{#include generated/status-effects.md:harmful}}

## Hindering

These cost nothing, but leave you weaker, slower, or unable to do something.

{{#include generated/status-effects.md:hindering}}

## Helpful

These help whoever has them. Some cost something besides, as a rage does.

{{#include generated/status-effects.md:helpful}}

## Cooldowns and marks

These do nothing by themselves. A cooldown only waits to wear off, and keeps the ability that
caused it from being used again. A mark matters to something else: a light, a smite, a
[spell glow](spell-glow.md).

{{#include generated/status-effects.md:cooldowns}}

## Resisting a creature's attack

When a creature's attack, throw, gaze, or breath carries a status effect, you get a chance to
shake it off. First the attack's chance decides whether it carries the effect at all. Then you
make a [check](stats.md#checks-and-contests) of the stat in this table, and the effect only takes hold if
the check fails. A grab, a fold, or a maw is slipped the same way, with [Dexterity](stats.md#stat-dexterity).
Shaking an effect off [trains](stats.md#raising-your-stats) the stat you checked.

The difficulty grows with the creature's level, a point for every so many levels, as the table
says. It also gives the difficulty at three levels. A few creatures have a difficulty of their own,
named in [Who causes it](#who-causes-it). Creatures resist the effects of other creatures' attacks
the same way.

{{#include generated/rider-checks.md}}

## Who causes it

Every creature whose attack, throw, or gaze can cause a status effect, with the chance a hit has,
how bad it makes it, and the check that resists it. A [Held](held.md) creature's grip is the
difficulty of breaking free.

{{#include generated/status-causes.md}}

See also: [Status effects](status-effects.md), [Buffs and hexes](buffs.md), and
[Diseases](diseases.md).
