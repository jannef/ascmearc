# Paladin

{{#include generated/class-card.md:paladin}}

## How to play

You fight up close with sword and shield, like a [warrior](class-warrior.md). From the
[abilities menu](abilities.md#the-abilities-menu) (`a`) you use [Smite](piety.md#talent-smite), a
harder blow for [stamina](stances.md#stamina), hardest against the undead and fiends, and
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

The smites and Retribution are paid in **[stamina](stances.md#stamina)**, the pool every
character holds. Lay on hands is paid in [mana](mana.md#how-much-mana-you-have): all of it.

**The unholy** are the creatures holy wrath falls hardest on: every type tagged undead, fiend,
demon, devil, or yugoloth. What a creature has done, or which side it is on, plays no part. A
hostile bear takes your smite as well as a ghoul does; only the ghoul takes the unholy die.

**The smites** are each a row of the [abilities menu](abilities.md). Each is a melee blow with what
you wield at the [hostile](creatures.md#factions) in a direction:

- **Cost:** its stamina (the table below), and the time of the attack. A miss still spends its
  stamina.
- **Effect:** your [Presence](stats.md#stat-presence) modifier is added to hit, and 1d6 more
  [damage](combat.md) per 10 levels (at least 1d6), with one die more against the unholy.
- **Refused:** with nobody hostile there, or short of stamina ("You are short of breath."), for
  no time and no stamina.

| Level | Smite | Stamina | What it does |
|---:|---|---:|---|
| Blessed, a gift | [Smite](abilities.md#ability-smite) | 3 | The blow, and nothing more |
| 12 | [Branding smite](abilities.md#ability-branding-smite) | 3 | The foe it wounds is [Branded](status-list.md#status-branded) for five minutes: it sheds a faint light wherever it goes, so you can see it in the dark and it lights its fellows |
| 32 | [Wrathful smite](abilities.md#ability-wrathful-smite) | 4 | The foe it wounds makes a [Willpower](stats.md#stat-willpower) [check](diseases.md#checks) against 13 plus your Presence modifier; failing, it is [Frightened](status-list.md#status-frightened) of you for 2d3 turns and flees |
| 50 | [Banishing smite](abilities.md#ability-banishing-smite) | 6 | A foe it wounds that was [summoned](creature-powers.md#summoning) is unmade, whatever its [hit points](hit-points.md#hit-points), your kill as any other; an unholy foe not summoned takes the smite's dice twice over; anyone else takes a plain smite |

A smite's extra effect still spends its stamina when it has nothing to do, and a blow that does no
damage carries no extra effect.

**[Lay on hands](abilities.md#ability-lay-on-hands)** (the Mynster's gift at Favoured)
spends all the mana you hold and a
spell's time, and heals 2 hit points for each point of mana spent, by magic, so bleeding stops.
Healing past your maximum is lost. With no mana it is refused, for no time ("You have too little
mana."), and so it is while you rage. 7 mana heals 14. **[Avatar](#talent-avatar)** (level 60)
makes it heal fully and cure every status that ticks and every [disease](diseases.md).

**[Retribution](#talent-retribution)** (level 25) works by itself. When a hostile creature
beside you lands a blow of its melee attack on you, your smite answers once the attack is over. It
costs 4 stamina and an [exertion](stances.md#stamina), and no time. With less, or while you are
off guard, nothing happens. An attack it
answers is not also [riposted](fighting-styles.md#style-ability-riposte); see
[Combat](stances.md#free-blows).

**[Holy wrath](piety.md#talent-holy-wrath)** (the Mynster's gift at Exalted) works by itself and costs nothing. Every
blow, shot, or throw of yours that hits the unholy, smites too, rolls 1d6 more of the blow's own
kind. It is [resisted](damage-types.md#armour-and-resistance) but never soaked by Protection. From
[Avatar](#talent-avatar) on, it lands on every creature you hit.

**[Zealot](talents-body.md#talent-zealot)** is a talent pick for whoever holds Smite, from level 6.
Every blow that hits you gives back a point of stamina, for a paladin who stands in the doorway
and takes them.

**Which side you are on.** [Lay on hands](abilities.md#ability-lay-on-hands), the smites,
Retribution, Holy wrath, and
[Consecrate](abilities.md#ability-consecrate) are yours only while your alignment score is 1 or
more (see [Powers of a side](alignment.md#what-it-changes)). Your faith does not matter. At
exactly 0, or below it, they are gone from the menu, and Retribution and Holy wrath do nothing.
Lean good again and they come back. Consecrate needs no god (see
[The rite at an altar](altars-forges-springs.md#the-rite-at-an-altar)).
