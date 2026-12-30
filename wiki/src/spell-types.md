# Spell types

Every spell of a [damage type](damage-types.md) carries that type's rule, whether it is cast from
[mana](mana.md#spending-it), a [scroll](scrolls.md#spell-scrolls), or a
[wand](wands-and-rods.md#wands). A breath, a dragon's or your own, leaves on those it harms what a
spell of its type does. The rules belong to magic alone: a
[Flaming](affixes.md#prefixes) sword's blow follows none of them. They spare no one: you and
your [allies](allies.md) are struck like anyone else the spell reaches.

{{#include generated/spell-types.md}}

**Fire catches.** One creature in four that a fire spell harms is left
[burning](status-effects.md#burning), whatever the spell. A [Fireball](magic.md#the-spells) on five
kobolds leaves one or two alight. A creature that takes no harm from it never burns.

A fire burst melts the ice on the cells it reaches, and whoever stands on that ice
[falls in](temperature.md#water-freezes). It leaves a fire on the cell at its centre, which gives
light for a minute. That fire does nothing else, and it never spreads.

**Cold slows the blood.** Every creature a cold spell harms is also
[Sluggish](status-list.md#status-sluggish), and anything burning on it goes out. A miss does
nothing. A cold burst freezes the [water](terrain.md#water) on the cells it reaches into ice that
holds a laden person, and puts out the fires there.

**Lightning seeks the nearest path.** When a ray, a bolt, a touch, or a line of electricity harms a
creature, one time in four it strikes once more. It hits the nearest creature beside that one that
has not been struck yet (ties go to the one that came into the world first), as hard as that one was struck.
Neither a roll to hit nor [Evasion](talents-body.md#talent-evasion) saves anyone from it. That creature
may arc on again, and so on. It is not choosy: [Spark](magic.md#the-spells) at a rat beside you may
jump back into you, or into your [ally](allies.md).

<a id="water-carries-it"></a>**Water carries it.** A creature harmed while standing in [water](terrain.md#water) sends the
spell on through the water around it, diagonals too. Everyone it reaches who has not been struck
yet is struck, you too if you are wading or [swimming](terrain.md#deep-water). They are struck one
after another, in the order they came into the world.

The current does not go on forever, and it weakens as it spreads. Shallow water carries it far.
Deeper water carries it a shorter way, and deep water shortest of all:
there it spreads down as well as out and fades fast. Each cell it crosses costs it something,
and the harm falls off with the cost. A creature right beside the one struck takes most of the
roll. One at the edge of its reach takes little or nothing. What anyone resists comes off after
that, as for any harm. When one cast harms several creatures in the same water, as a
[Lightning bolt](magic.md#the-spells) along a stream can, each other creature in the water takes
it once, from whichever of them gives the most: the one the cheapest way through the water reaches.

{{#include generated/spell-conducting.md}}

> **Example: Spark in a pool.** Spark rolls 5 against a kobold in still water. Another kobold
> stands two cells away in the same pool. The way there crosses one more cell of still water,
> then the cell it stands on: 12 + 12 = 24 of the 60. It takes 5 × (60 − 24) / 60 = 3.

A creature the water struck carries it no further through the water, so a line of waders cannot
pass it past its reach. It may still arc, at the harm it took. Every electricity spell does this,
whatever its shape.

[Ice](temperature.md#water-freezes) is not water. It carries nothing, and a frozen band splits a
pond in two. A creature that [flies](terrain.md#flying) is above the water: the current never
reaches it, and striking it over the water sends nothing on. Each creature only ever takes one hit
from a cast. Aiming shows you none of this.

**Chain lightning** takes its first jumps for certain: three at first, and up to six as your
[Willpower](stats.md#stat-willpower) grows. Any of its jumps reaches two cells instead of one, as
long as nothing that blocks sight stands between. After those, a jump happens one time in four as
usual. A chain ends when no creature that has not been struck is within reach of the last one, or
when the last one took no harm.

**[Conductor](talents-mind.md#talent-conductor)** makes every arc of your electricity spells happen, and
you resist electricity 25 %. It spares you nothing; it only makes your own lightning bite less.

**A ray, a bolt, or a touch** does to one cell what a burst does to all of its cells: to the cell
of the creature it strikes, or else the cell you aimed at. So [Ray of frost](magic.md#the-spells)
builds a bridge across a lake, one cell per cast. A line does it to the last cell it reaches; a
cone does not do it at all.

**Force pushes.** A force spell that takes at least a third of a creature's
[hit points](hit-points.md#hit-points), or lands a [critical](combat.md#criticals), knocks it a cell
away. It is pushed away from the centre of a burst, or otherwise away from you (and away from you
too if it is the one at the burst's centre). A cell that is not free stops the push, and so does
[being held or webbed](status-list.md#status-held). You do not move when you are at the centre of
your own burst, though you take the harm. [Magic missile](magic.md#spell-magic-missile) is the one
force spell that never pushes.

A force burst with a blast breaks the [shut doors](doors.md) it reaches, however sturdy, locked or
trapped. A trap on the door goes with it and strikes no one. [Chests](chests.md) break under any
blast below their hardness. A force blast also shatters thin [ice](temperature.md#water-freezes),
and whoever stands on that ice falls in. A fire blast leaves doors standing.

**Poison lingers.** Every creature a poison spell harms is [Poisoned](status-effects.md#poisoned)
one degree, on top of whatever else the spell does. Any other poison damage does the same, a
weapon's too.

**Death takes the dying first.** A necrotic spell does half again as much, rounded down, to a
creature below half its hit points, before what it resists. The undead
[absorb it](damage-types.md#what-the-undead-absorb).

**Acid keeps eating.** Every creature an acid spell harms is
[Corroded](status-effects.md#corroded) one degree: two more hit points over the next twelve seconds.
Acid that harms you also eats at what you wear: the first piece (your body armour first) is
[damaged](materials.md#item-damage) unless its material withstands acid by its chance, and a piece already
damaged is eaten away. Acid eats no creature's gear.

## Flashes of light

Lightning and fire spells light up what they reach, for a moment. Every cell that a bolt, a line,
a ray, a touch, a burst, or a cone (see [shapes](spellcasting.md#shapes)) of
[electricity or fire](damage-types.md) reaches gives off light of its own, and so does the cell of
whoever cast it. The light reaches 2 cells from each of them, and walls stop it as they stop any
[light](light.md#light-sources). The two lights are *Lightning flash* and *Fire flash* in the
table of lights.

The flash lasts until you act again. On screen its light fades out quickly once the spell has
struck: lightning's in 0.45 seconds, fire's in 0.6. What it lit stays in view, dimly, until you
act. With [Slides, camera](settings.md) off it does not fade: it stays bright until you act.
Until then:

- **You see by it.** Cast lightning down a dark hall and you see the floor along its path, two
  cells to either side, and whoever stands there. Once it is dark again you
  [remember](sight.md#memory) what you saw.
- **Casting it shows you.** Your own cell is lit, so every creature that can see your cell sees
  you, even in the dark. The same goes for a creature that casts lightning or fire: if you can
  see its cell, you see it.
- **It dazzles light-blind eyes.** A flash on your own cell is strong light, so a
  [drow](races.md#race-drow) who casts lightning or fire is dazzled until the flash is gone.

It does not matter where the spell comes from. Your own cast, a
[scroll](scrolls.md#spell-scrolls), a [wand](wands-and-rods.md#wands), a
[trap](traps.md#finding-traps), a creature's spell, and a dragon's fiery breath all flash the same.
So does lightning that jumps from one creature to the next or through water, a spell that
[a shield turns back](fighting-styles.md#style-ability-spell-reflection), a staff's fork to a
second foe, [Blaze](abilities.md#ability-blaze), and the fire of
[Rise from the ashes](horoscope.md#talent-rise-from-ashes).

A flash you see within 5 cells of you while you [rest](resting.md#how-resting-works), run,
dig, or do anything else that takes many turns stops you, so you see what it showed. One
farther off does not, but you still see and remember what it lit.
[Mirk](magic.md#spell-mirk) puts a flash out like any other light.

## What lies in its way

An area spell (a burst, a cone, or a line; see [shapes](spellcasting.md#shapes)) with a
[damage type](damage-types.md) may destroy [items lying on the floor](objects.md#piles) it reaches,
whether it is cast from [mana](mana.md#spending-it), a
[scroll](scrolls.md#spell-scrolls), or a [wand](wands-and-rods.md#wands). So may a
dragon's breath. A [Fireball](magic.md#the-spells) can burn the scrolls it lands on, and a blast of
[Frost](magic.md#the-spells) can shatter potions.

Each item in each stack there is lost at the chance given by the first row below that fits it, for
that spell type. A row fits by the item's [item class](objects.md#item-classes) or the
[material](materials.md#materials) of its main part. So a stack may lose some of its items or all
of them. A stack that no row fits is never touched.

Some things are never touched:

- what you carry or wear;
- what lies in a [chest](chests.md);
- what is [protected from item damage](materials.md#protected-items).

[Traps](traps.md) ruin nothing. A [corpse](food.md) that burns away never rises. You are told what
you see go: "The scroll burns up.", "3 potions freeze and shatter."

{{#include generated/spell-ruin.md}}

See also: [Spells with a rule of their own](spell-rules.md), [Temperature and ice](temperature.md),
and [Status effects](status-effects.md).
