# Mana

Mana is your second pool, beside your [hit points](hit-points.md#hit-points), and it works the
same way. You have a maximum, you spend it, and it comes back by itself over time.

[Spells](magic.md#the-spells) spend it: those your class gives (see
[Classes](classes.md#levels)) and those you learn from [scrolls](scrolls.md#spell-scrolls).
[Rods](wands-and-rods.md#rods) spend it too. Each costs its mana, and with too little you cannot
cast it until enough has come back.

The [status bar](the-screen.md#the-screen) shows your mana right after your hit points, as
`MP 5/12`: what you have left out of your maximum. The [character screen](character.md) (`@`)
shows it beside your hit points.

Creatures may have mana too, but you never see theirs. [Magic items](magic-items.md) work for a
creature exactly as they do for you. One that wears or wields a "+5 to maximum mana" ring has 5
more mana (and starts with all of it). One whose amulet makes "mana come back 50% faster" regains
it half again as fast. A summoner pays for its summons from that larger pool.

## How much mana you have

Your maximum mana is what your [race](races.md) gives (your [class](classes.md) adds nothing), plus what your
[Intelligence](stats.md#stat-intelligence), [Willpower](stats.md#stat-willpower), and
[Presence](stats.md#stat-presence) add. High scores add to it and low ones take from it, but it
never goes below zero.

[Elves](races.md#race-elf), [gnomes](races.md#race-gnome), and [drow](races.md#race-drow) have the
most. [Dwarves](races.md#race-dwarf), [half-orcs](races.md#race-half-orc),
[lizardfolk](races.md#race-lizardfolk), [goblins](races.md#race-goblin), and
[ratfolk](races.md#race-ratfolk) have the least. Every race gives at least 2.

{{#include generated/mana.md}}

Each [level](experience.md#levels) up to 60 raises your maximum, and the mana you have now, by
half your race's mana plus what the best of your Intelligence, Willpower, and Presence adds (see
[Experience](experience.md#levelling-up)). So an elf keeps growing their mana after
[hit points](hit-points.md#hit-points) stop at level 50, while a half-orc
with ordinary wits gains little.

[Magic items](magic-items.md) that add to it ("+5 to maximum mana") raise your maximum, not what
you have now. The talent *[Deep well](talents-mind.md#talent-deep-well)* raises both: by 1 for every
character level you have, when you take it and again as each later
level comes (see [Talents](talents.md)).

The skill *[Concentration](skills.md#skill-concentration)*, once you are trained in it, deepens
your pool a little: +1 mana at 25, +5 at 100, +8 at 200. It never adds more than a fifth of what
your pool would be without it, so a pool under 5 gains nothing. Untrained, it gives nothing, even
when an item raises it (see [Skills](skills.md) for the table by value).

> **Example: an elf wizard's mana.** Ilmara, a level 1 elf
> wizard, has Intelligence 16 (+3), Willpower 13 (+1), and Presence 10 (+0)
> ([modifiers](stats.md#modifiers)).
>
> - **Their maximum:** 9 (elf) + 3 + 1 + 0 = **13 mana**: two casts of
>   [Burning hands](magic.md#spell-burning-hands) at 6 mana each.
> - **Each level:** half the elf's 9, plus the best of their Intelligence, Willpower, and Presence
>   modifiers: 4 + 3 = **7 more**.
> - **Coming back:** with Willpower 13, a point every 360 − 12 × 13 = 204 seconds (3 minutes and
>   24 seconds) at the usual pace, so an empty pool fills in about an hour.

## How fast it comes back

At the usual pace, a point of mana comes back every so often. The stronger your
[Willpower](stats.md#stat-willpower), the faster it comes:

{{#include generated/mana-regeneration.md}}

[Resting](resting.md#how-resting-works), some [status effects](status-effects.md#how-they-work)
and [diseases](diseases.md), [starving](hunger.md#how-hungry-you-are), and
[special rooms](special-rooms.md) change the pace:

{{#include generated/mana-paces.md}}

When several things change the pace at once:

- If several status effects slow it, only the slowest counts.
- A disease that slows it more than being [Diseased](status-list.md#status-diseased) does counts
  too.
- Resting makes up for some of the slowing, as it does for healing, and so does a
  [sanctuary](special-rooms.md#room-sanctuary).
- These speed it up on top of all that, their percents added together:
  - [magic items](magic-items.md) that speed it ("mana comes back 50% faster");
  - being born under [Water](horoscope.md#elements), whose gift
    *[Tidal](horoscope.md#talent-tidal)* makes mana come back 25 % faster (see [Horoscope](horoscope.md));
  - the talent *[Clear mind](talents-mind.md#talent-clear-mind)*, 25 % faster;
  - trained *[Concentration](skills.md#skill-concentration)*: 5 % faster at 20, 40 % at 100, 60 %
    at 200 (see [Skills](skills.md)).
- The talent *[Meditation](talents-mind.md#talent-meditation)* makes resting bring mana back half again
  as fast (resting's pace times 1.5).

Nothing else changes it: not your [burden](burden.md), not the [cold](temperature.md), and not
your [combat stance](stances.md#stances). Spending mana trains Concentration (below).

## Spending it

Anything that costs mana is refused when you have too little, and then spends nothing. Spending
any mana trains your [Willpower](stats.md#stat-willpower): each time is a chance at a training mark
(see [Stats](stats.md#raising-your-stats)).

Spending mana also trains *[Concentration](skills.md#skill-concentration)*, if you are trained
in it. Each point you spend is its own 12 % chance at a [skill mark](skills.md#improving-a-skill),
so big spends train it more than small ones. A 1-mana spell has a 12 % chance; a 10-mana spell
earns 1.2 marks on average. Only the mana you actually pay counts, after the cuts below.

The talent *[Frugal caster](talents-mind.md#talent-frugal-caster)* makes abilities cost a fifth less
mana, rounded to the nearest point and never below 1: 5 becomes 4, 6 becomes 5, 10 becomes 8.
[Magic items](magic-items.md) *of Thrift* make abilities cheaper in the same way, by their percent.

The talent and everything you wear are added up first, then rounded once. Together they never
take off more than half. For example, Frugal caster (20 %) and a 10 % ring take 30 % off, so 7
becomes 5. Three 20 % items and the talent still take off only 50 %, so 10 becomes 5. An item of
Thrift works even before you have identified it, and stops when you take it off.

This cut comes last, after everything else that changes the cost of a spell or a rod (see
[What a spell costs](magic.md#what-a-spell-costs)). It applies to every ability that costs mana:
spells, [rods](wands-and-rods.md#rods), and summoning.

The half counts every talent and item that makes a spell or a rod cheaper, not only this last
cut: *[School focus](talents-mind.md#talent-school-focus)* on a spell,
*[Channeler](talents-mind.md#talent-channeler)* on a rod. However you stack them, a spell or a rod
costs at least half its price without them. For example, a spell of 20 mana costs 10 with
School focus, Frugal caster, and two 20 % rings, not 9.

The talent *[Blood magic](talents-mind.md#talent-blood-magic)* gives you an ability (in the
[abilities menu](abilities.md#the-abilities-menu)) that turns 5 of your hit points into 3 mana at
once. It takes as long as a wait. It never takes your last hit point, so with 5 or fewer it refuses.
It never brings your mana above your maximum, and does nothing while your mana is full. It is not
a wound: nothing soaks it, and it trains nothing.

[Lay on hands](piety.md#talent-lay-on-hands) spends all the mana you hold at once, with
none of the cuts above, and heals 2 hit points for each point. It trains as any spending of mana does. With no mana
it is refused and spends no time.

[Smite](piety.md#talent-smite) spends half the mana you hold, rounded down, also with none of
the cuts, and strikes harder for each 4 points spent (the
[paladin's page](class-paladin.md#abilities) has the numbers). When half your mana is less
than 4, it spends none and still strikes, only without those dice.

## Mana on a kill

[Magic items](magic-items.md) *of Siphoning* give you some mana when you kill something close by,
never above your maximum. Only your own kills count, by your blow, your shot or throw, or your
spell, and the one you killed must stand **within 3 cells** of you.

Distance is measured round, as for every radius: 3 cells in a straight line, 3 across and 1 aside,
or 2 diagonally, but not 3 across and 2 aside.

You get nothing for a creature that dies of [poison](status-list.md#status-poisoned) or
[bleeding](status-list.md#status-bleeding) you caused, one a [trap](traps.md) kills, or one
your summoned creature kills, nor for a kill farther off. Two such items add up, identified or not.
A creature wearing one refills its own mana the same way when it kills.

While a [fiend familiar](familiars.md#the-tithe) lives, its master is paid mana for every death
under one of her [hexes](status-list.md#status-ill-wished), however it died, whoever killed it,
and at any distance: a share of the creature's level, never above her maximum. This adds to what
an item of Siphoning gives.

## When the most falls

- Taking off a [magic item](magic-items.md) that raised your maximum lowers the mana you have to
  the new maximum, if need be.
- A [disease](diseases.md) that damages your Intelligence, Willpower, or Presence lowers your
  maximum, and the mana you have with it.
- A [status effect](status-effects.md#how-they-work) that lowers one of those stats lowers your
  maximum only while it lasts. You keep the mana you had, but none comes back above the lower
  maximum until the effect passes.

## The fine print

- Mana comes back on game time, like [hit points](hit-points.md#hit-points), whatever you are doing:
  waiting, walking, fighting, or making a long journey. Only the total time counts, not how it is
  split up.
- Progress toward the next point carries over from turn to turn. It is lost once you are full.
- You never see how fast it comes back as a number, only your mana rising.

See also [Healing](healing.md) and [Stats](stats.md).
