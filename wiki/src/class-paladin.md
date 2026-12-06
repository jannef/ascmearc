# Paladin

{{#include generated/class-card.md:paladin}}

See also: [Zeal](zeal.md).

## How to play

You fight up close with sword and shield, like a [warrior](class-warrior.md), and you hold
[zeal](zeal.md): every blow of yours that hits, and every blow that hits you, builds a point.
Spend it from the [abilities menu](abilities.md#the-abilities-menu) (`a`) on
[Smite](piety.md#talent-smite), a harder blow, hardest against the undead and fiends, or on
[Lay on hands](piety.md#talent-lay-on-hands), hit points back at once. Your few spells come from level 6.
A deed that moves you toward evil empties your zeal (see [Alignment](alignment.md)).

Smite, Lay on hands, and Holy wrath are not the paladin's own. They are the
[gifts](piety.md#gifts) of the Mynster, given to anyone of its faith, of any class, as its
opinion of them rises. A paladin of the Mynster earns them as anyone else does.

You start with no [faith](character.md#your-faith), and none of your powers waits for one. You
may take up any faith open to your people, the Dark too. Your
holy powers work while your [alignment](alignment.md#what-it-changes) is good, which it is from
the start (see [Which side you are on](#abilities)).

## Levels

{{#include generated/class-levels.md:paladin}}

## Abilities

**[Anointed](#talent-anointed)** (level 1) works by itself and costs nothing. Every gain in your
god's regard, your [piety](piety.md#anointed), is 25 % more, rounded down: a consecration worth
10 to the Mynster brings you 12, and a day's worship 12 instead of 10. A gain of 3 or less is not
raised, a loss is never made bigger, and [worship](piety.md#worship) still stops at its cap.

The paladin fights from one pool, **[zeal](zeal.md)**, for wrath and mercy
alike. It holds 10, plus your [Presence](stats.md#stat-presence)
[modifier](stats.md#modifiers), plus a point per 10 [levels](experience.md#levels). It comes with
Smite, the Mynster's gift at Blessed, holding 5. Until you hold Smite you have no zeal.

You build a point of zeal with every blow, shot, or throw of yours that hits, and with every blow
that hits you. It also comes back a point a minute, resting too (see
[Zeal](zeal.md)). Your [mana](mana.md#how-much-mana-you-have) is for your spells; none of
this spends it.

**A deed that moves you toward evil** empties the pool at once ("Your zeal deserts you."). It fills
again, and bars nothing (see [Alignment](alignment.md)).

**The unholy** are the creatures holy wrath falls hardest on: every type tagged undead, fiend,
demon, devil, or yugoloth. What a creature has done, or which side it is on, plays no part. A
hostile bear takes your smite as well as a ghoul does; only the ghoul takes the unholy die.

**[Smite](abilities.md#ability-smite)** (the Mynster's gift at Blessed) is a row of the
[abilities menu](abilities.md): a melee blow with what you wield at the
[hostile](creatures.md#factions) in a direction.

- **Cost:** 3 zeal, and the time of the attack. A miss still spends its zeal.
- **Effect:** your [Presence](stats.md#stat-presence) modifier is added to hit, and 1d6 more
  [damage](combat.md) per 10 levels (at least 1d6), with one die more against the unholy.
- **Refused:** with nobody hostile there, for no time and no zeal.

**[Lay on hands](abilities.md#ability-lay-on-hands)** (the Mynster's gift at Favoured) spends 6 zeal and a spell's time to
heal 2 hit points a level.

**[Holy wrath](abilities.md#ability-holy-wrath)** (the Mynster's gift at Exalted) is a row of the
abilities menu that you turn on and off.

- **Cost:** turning it on takes a wait's time. While it is on, every 6 seconds take 1
  [stamina](stances.md#stamina) and 2 [mana](mana.md). Turning it off takes no time.
- **Effect:** every melee attack you make strikes every hostile beside you, one blow each,
  starting with the one you attacked and going clockwise, as
  [Whirl](fighting-styles.md#style-ability-whirl) does. And every blow, shot, or throw of yours
  that hits the unholy, smites too, rolls 1d6 more of the blow's own kind. It is
  [resisted](damage-types.md#armour-and-resistance) but never soaked by Protection.
- **Ends:** when you turn it off, or when you lack the stamina or the mana for the next 6 seconds.
- **Refused:** without 1 stamina and 2 mana, for no time.

**Which side you are on.** [Lay on hands](abilities.md#ability-lay-on-hands), Smite, and Holy
wrath are yours only while your alignment score is 1 or
more (see [Powers of a side](alignment.md#what-it-changes)). Your faith does not matter. At
exactly 0, or below it, they are gone from the menu, and a Holy wrath left on ends within 6 seconds.
Lean good again and they come back. The spell [Consecrate](magic.md#spell-consecrate), yours at
level 12, stays known, but it is refused, at no cost, while you do not lean good. It needs no god (see
[The rite at an altar](altars-forges-springs.md#the-rite-at-an-altar)). Your
zeal builds whichever side you are on.
