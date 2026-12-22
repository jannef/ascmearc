# Hit points and death

Hit points measure how much harm you can take. They come back slowly with time. When they run out
you die, and death in this game is for good. This page also covers the blood that fights leave
behind. How blows land and how much they do is on [Combat](combat.md). Every way to get your
health back is on [Healing](healing.md).

## Hit points

Your **hit points** are your [Toughness](stats.md#stat-toughness) plus what your [race](races.md)
gives; your [class](classes.md) adds nothing. Each [level](experience.md#levelling-up) up to 50 adds
half your race's hit points again, plus your Toughness's share:

{{#include generated/hit-points.md}}

A [dwarf](races.md#race-dwarf) with Toughness 16 starts with 7 + 16 = 23 hit points, whatever
their class. An [elf](races.md#race-elf) with Toughness 8 starts with 11. You start every run unhurt. The [status bar](the-screen.md#the-screen) shows your hit points (`HP 18/24`), and so
does the character screen.

Creatures have hit points too, but the game never shows their numbers. They are listed on
[Creatures in numbers](creature-numbers.md#hit-points-defence-and-resistances).
[Look mode](controls-prompts.md#look-mode) tells you how hurt a creature looks:

- unhurt
- lightly wounded: more than two thirds left
- wounded: more than a third left
- badly wounded: more than a sixth left
- nearly dead

{{#include generated/health.md}}

### Getting hit points back

Hit points come back with time. They come back faster the tougher you are, and twice as fast while
you [rest](resting.md#how-resting-works). They come back slower, or not at all, while you [bleed](status-effects.md#bleeding), are [poisoned](status-list.md#status-poisoned), or are
[diseased](status-list.md#status-diseased). The details are on [Healing](healing.md).

A [disease](diseases.md) that lowers your [Toughness](stats.md#stat-toughness) lowers your maximum hit points too (see
Diseases). Creatures heal the same way while you are on their level. In a
[sanctuary](special-rooms.md#room-sanctuary) (a [special room](special-rooms.md)) wounds heal three times as fast, yours and
everyone else's.

### Shields

A **shield** is a store of extra hit points that sits on top of your own, for a short time. Harm
takes the shield first, and only what it cannot take reaches your hit points. A blow it takes
whole costs you nothing. A shield is not the kind you carry on your arm.

- You hold one shield at a time. A new one replaces yours only if it is larger; two shields never
  add up.
- Each shield lasts as long as what gave it says. When its time is up it is gone, whatever is
  left of it.
- It soaks every kind of harm: blows, traps, poison, bleeding, starving. It does not save you from
  turning to [stone](status-list.md#status-stiffening).

For now only [Lay on hands](abilities.md#ability-lay-on-hands) gives one: the healing past your
maximum becomes a shield for a minute. The status bar shows it beside your hit points
(`HP 24/24 +6`), and the character screen has a Shield row while it lasts.

## Death

A creature at 0 [hit points](#hit-points) dies: "The giant rat dies." Everything it carried, including what it
wore and wielded, falls where it stood for you to pick up, with its corpse on top (see
[Food and corpses](food.md)). A wounded creature may also die later of its wounds: "The giant rat
bleeds to death."

When **you** reach 0 hit points, you die: "You die..." The run is over. A screen tells you what
killed you, where, when, and after how many turns. It names the killer if you saw it, says "Bled to
death" if your wounds did it, or says you starved (see [Hunger](hunger.md)). Killed by your own
spell, scroll, or flask, you are told so. But if the [burst](creature-powers.md#bursts) of a
creature you killed with it is what kills you, the screen names that creature.

There is no going back. Your save is deleted at once (see [Saving](saving.md)). Your character
is remembered in the [graveyard](saving.md#your-characters-and-the-graveyard) on the main menu,
with what killed them. Press `Enter` or `Esc` to return to the main menu and start a new run.

## Blood

Big hits and kills leave blood where they land:

- A big hit leaves a little spatter: a blow that takes a large share of its target's
  [hit points](#hit-points) (the table below), or any [critical](combat.md#criticals) ("hits you hard!").
- A kill leaves a pool where the victim fell, and a spray behind it, away from whoever struck the
  blow.

Only some [kinds of damage](damage-types.md) spill blood. Blades, blunt blows, [acid](damage-types.md#damage-acid), and
[force](damage-types.md#damage-force) do. [Fire](damage-types.md#damage-fire) sears the wound shut, and [cold](damage-types.md#damage-cold), [electricity](damage-types.md#damage-electricity),
[poison](damage-types.md#damage-poison), and [necrotic](damage-types.md#damage-necrotic) harm leave no wound to bleed: a creature killed by a fireball leaves no
blood, only [char](#char). A sword that cuts or stabs spills blood either way. The table on
Damage types lists every kind.

How much blood depends on how big the victim was and how it died. For a victim of medium size:

{{#include generated/blood-amounts.md}}

A smaller victim spills less and a bigger one more, in percent of a medium one's:

{{#include generated/blood-sizes.md}}

A blow far beyond what was needed to kill spills up to twice as much, and a critical half again.
An arrow or a thrown weapon spills half, sprayed along its flight. Blood that sprays into a wall
right beside the victim stains that wall on the side facing it. A cell holds at most 100.

Blood adds up. One kill is easy to miss, but where many died the floor is soaked. Fresh blood is
red and dries darker and browner over a few hours. The cave beetle bleeds a greenish-black ichor.
Water, lava, and fire take no stains.

You see blood wherever you see the floor. On a wall you see it only from the splattered side. You
remember blood as you last saw it, and [look mode](controls-prompts.md#look-mode) mentions it: "on blood-stained stone floor".

Blood is only for show. It never changes a fight, and the Blood switch in the
[settings](settings.md) hides it.

## Char

[Fire](damage-types.md#damage-fire) leaves scorch marks where it burns. The more a spot burns, the darker it gets: first a little
brown soot, then blackened, then charred through.

- A [fireball](magic.md#spell-fireball) or a fire flask chars every floor cell its blast reaches, less at the blast's
  edge.
- A cone of fire, such as [Burning hands](magic.md#spell-burning-hands) or a dragon's breath, chars every cell it covers.
- A [fire zone](spell-rules.md#zones) chars the cells it burns on as it is laid.
- A creature burned by fire chars the cell it stands on, more for a blow that would have spilled
  much blood.
- Walls beside a burning cell take a part of that cell's char on the side facing it.

How much each one leaves:

{{#include generated/char-amounts.md}}

A [fire on the ground](fire.md) leaves soot as each cell burns out, on the floor cells beside it
that do not burn themselves and on the side of a wall facing it. A spot that already has char, or
a wall side that does, takes no more, so a long fire beside a floor soots it once. Scorched earth
and charred trees take none: they show the burn already. A web, a piece of furniture, or a door
that burns away chars the floor it leaves:

{{#include generated/fire-soot.md}}

Each share is 60 to 140 % of the numbers above, at random. A cell holds at most 100: under 30 it
is scorched, under 65 blackened, then charred. Water, lava, and fire take no char.

You see and remember char the way you see and remember blood, and look mode names it first:
"A charred blood-stained stone floor." Blood on a charred floor is drawn over the char. Char is
only for show, never changes a fight, and the Blood switch hides it too.

See also: [Combat](combat.md), [Healing](healing.md), and [Status effects](status-effects.md).
