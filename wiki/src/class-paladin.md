# Paladin

{{#include generated/class-card.md:paladin}}

## How to play

You fight up close with sword and shield, like a [warrior](class-warrior.md). From the
[abilities menu](abilities.md#the-abilities-menu) (`a`) you use [Smite](piety.md#talent-smite), a
harder blow for [stamina](stances.md#stamina) and half your mana, hardest against the undead and fiends, and
[Lay on hands](piety.md#talent-lay-on-hands), which spends all your [mana](mana.md#how-much-mana-you-have)
to give you hit points back at once. Your few spells come from level 6.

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

Smite is paid in **[stamina](stances.md#stamina)**, the pool every character holds, and in
half your [mana](mana.md#how-much-mana-you-have). Lay on hands is paid in mana: all of it.

**The unholy** are the creatures holy wrath falls hardest on: every type tagged undead, fiend,
demon, devil, or yugoloth. What a creature has done, or which side it is on, plays no part. A
hostile bear takes your smite as well as a ghoul does; only the ghoul takes the unholy die.

**[Smite](abilities.md#ability-smite)** (the Mynster's gift at Blessed) is a row of the
[abilities menu](abilities.md): a melee blow with what you wield at the
[hostile](creatures.md#factions) in a direction.

- **Cost:** 3 stamina, half the mana you hold (rounded down), and the time of the attack. A miss
  still spends both.
- **Effect:** your [Presence](stats.md#stat-presence) modifier is added to hit, and 1d4 more
  [damage](combat.md) for every 4 mana spent, with one die more against the unholy. 17 mana
  spends 8 and adds 2d4; against a ghoul, 3d4.
- **Too little mana:** with under 8 mana, half of it would be less than 4, so the smite spends
  none and adds no die for it. It still strikes, and still takes the unholy die. While you
  [rage](rage.md) you can spend no mana, so a smite spends none.
- **Refused:** with nobody hostile there, or short of stamina ("You are short of breath."), for
  no time and no cost. Mana never refuses it.

**[Lay on hands](abilities.md#ability-lay-on-hands)** (the Mynster's gift at Favoured) spends
all the mana you hold and a spell's time, and heals 2 hit points for each point of mana spent, by
magic, so bleeding stops. Healing past your maximum becomes a
[shield](hit-points.md#shields) of that many extra hit points for 60 seconds. With no mana it is
refused, for no time ("You have too little mana."), and so it is while you rage. 7 mana heals 14:
at 20 of 24 hit points, that is 4 back and a shield of 10.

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
[The rite at an altar](altars-forges-springs.md#the-rite-at-an-altar)).
