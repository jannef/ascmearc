# Learning spells

You learn a spell from its grimoire, and deepen it by reading another copy of the grimoire. Your class's own
spells come at their levels instead (see [What your class gives](magic.md#what-your-class-gives)).

## Learning a spell

You learn a spell from its **grimoire**, a book written for teaching it. Every spell with a scroll
has a grimoire too: the grimoire of fireball teaches *[Fireball](magic.md#spell-fireball)*, the grimoire of
identify *[Identify](magic.md#spell-identify)*, the grimoire of lightning
*[Lightning bolt](magic.md#spell-lightning-bolt)*. A [scroll](scrolls.md) teaches nothing: reading one
casts its spell once.

Grimoires are rare. Wherever a scroll of a spell turns up by chance (in loot, a chest, a shop, a
creature's pack, or your [starting kit](starting-kit.md)), it is its grimoire instead one time in
ten. A scroll placed by hand stays a scroll. A grimoire weighs 800 g and is worth five times its
scroll.

A grimoire is written in plain words, so you know which spell it teaches as soon as you see it.

**Reading** a grimoire (`r`, then the grimoire) is how you learn from it. The read list shows your
chance beside each grimoire you could learn from, and asks before you begin. Reading the grimoire
of a spell you know at value 255, the most there is, only tells you so, and takes no time.

**A grimoire teaches you once.** When a reading succeeds, the grimoire crumbles to dust: "The
grimoire crumbles to dust." That goes for a spell learned and for a spell
[deepened](#how-well-you-know-a-spell).
If you carry a stack of the same grimoire, one of them goes. A reading that fails may crumble it
too, by a chance given below the table of chances. A swim in [deep water](terrain.md#deep-water)
may ruin a grimoire as it does a scroll ([Scrolls and water](scrolls.md#scrolls-and-water)). So once you know a spell, a spare copy of
its grimoire is worth keeping to deepen the spell, or worth selling. A reading you stop, or one
the game refuses, never harms the grimoire.

To learn at all you need some [mana](mana.md#how-much-mana-you-have), and training in
[Decipher script](skills.md#skill-decipher-script). Without the training, reading a grimoire is refused and
takes no time ("You have no training in Decipher script; you cannot make sense of how to learn a
spell from a grimoire.").

Reading a grimoire takes time, by the spell's [difficulty](magic.md#spell-difficulty): 10 minutes
at difficulty 8, plus 2 more for each point above it, at a normal pace. For Fireball, difficulty
19, that is 32 minutes:

{{#include generated/study-times.md}}

The world goes on around you while you read. A creature coming into view, a blow, or anything
else that would stop a rest stops the reading. The time is lost. Once you begin, you cannot stop
of your own accord.

Learning a spell is one check:

- You roll 2d12 plus your bonus, and must reach the spell's [difficulty](magic.md#spell-difficulty).
- Your bonus is your [Intelligence](stats.md#stat-intelligence) [modifier](stats.md#modifiers),
  the study points of your *[Decipher script](skills.md#skill-decipher-script)* (+3 at 27, +8 at
  60, +14 at 100, +22 at 200, at most +40), the points of the spell's
  [school skill](schools.md#school-skills) if you have it, and
  *[Quick study](talents-mind.md#talent-quick-study)*'s +2.
- Only the total counts (see [Checks and contests](stats.md#checks-and-contests)): a spell whose
  difficulty is at most 2 above your bonus is learned for certain, and one more than 24 above it
  cannot be learnt yet.

The spells you already know never make the next one harder.

A starting [wizard](class-wizard.md) with Intelligence 14 (+2), Decipher script 17
(*[Arcane training](class-wizard.md#talent-arcane-training)* reads it as 27: +3), and Evocation 17
(+4) has a bonus of 9 for an evocation spell. Fireball, difficulty 19, is learned when the dice
show 10 or more: 108 ways in 144. Without Evocation the bonus is 5, and the dice must show 14 or
more: 66 ways in 144.

The game tells you the chance in words: *certain*, *easy*, *a struggle*, or *far beyond you*.

If you fail, a **mishap** befalls you. The more the check missed by, the worse it is: *slight*
when it missed by less than 6, *bad* from 6, and *terrible* from 12. A few lucky mishaps can come
with any of them. A failure costs the time and the mishap, and the grimoire may crumble. This table
gives the chances by how far the spell's difficulty is above your bonus:

{{#include generated/study-chances.md}}

{{#include generated/study-crumble.md}}

{{#include generated/mishaps.md}}

All reading trains *[Decipher script](skills.md#skill-decipher-script)*. Reading a grimoire to its end
trains it and your [Intelligence](stats.md#stat-intelligence), whatever comes of it. Reading a
scroll trains it a little, and [making out a scroll](scrolls.md#making-out-a-scroll)
more.

Casting trains *[Spellcraft](skills.md#skill-spellcraft)*: spending [mana](mana.md) on a spell
trains it more often than not. Spellcraft does nothing else for now.

A [school skill](schools.md#school-skills) trains on its own school's spells only: four times in
five when you cast one, and every time you read a grimoire of one to the end.

## Who can learn

**A character not trained in Decipher script cannot learn a spell from a grimoire at all**, not even a
cantrip. Reading one is refused and takes no time. "Trained" means the skill is among your
[skills](skills.md); an item's or a talent's bonus to a skill you do not have does not train you.

Without the skill you can still read a scroll to [cast it](scrolls.md#spell-scrolls), which needs
[a check](scrolls.md#making-out-a-scroll), as it does with the skill. Your class's own spells
still come at their levels.

Every class that casts starts trained in Decipher script, with the dice given in
[the class table](skills.md):

- [wizards](class-wizard.md), [witches](class-witch.md), [priests](class-priest.md), and
  [druids](class-druid.md): 2d6+10;
- [bards](class-bard.md), [paladins](class-paladin.md), and [rangers](class-ranger.md): 2d4+4;
- an [aristocrat](class-aristocrat.md) one time in three (35 %, 2d4+4);
- an [ascetic](class-ascetic.md) one time in five (20 %, 2d4);
- a [merchant](class-merchant.md) one time in four (25 %, 2d4).

Other classes do not start with it. Some [background stories](background.md) add to it, and
level-up rolls raise it like any other skill. So does reading: see
[Learning a spell](#learning-a-spell).

## How well you know a spell

Every spell you know has a **value**, as a [skill](skills.md#improving-a-skill) does. You know a
spell at 10 when you learn it, or when your class gives it to you. It can grow to 255. The
[Magic page](schools.md#the-magic-page) shows each spell's value and, dimmer, how practised it is.

A spell grows the way a skill grows: by **training marks** and **skill rolls**.

- **Casting it.** Each time you cast the spell from your own mana and it goes off, it earns 3
  training marks (one that [fizzles](miscasts.md#fizzles) earns none). A
  [human](races.md#race-human) or [half-orc](races.md#race-half-orc) sometimes earns more, as with
  any skill. Marks gather up to 255.
- **Level-up rolls.** You may spend a level's [skill rolls](experience.md#levelling-up) on a spell
  you know, below 255. The level-up screen lists each spell under its school. A roll on a spell
  works as on any skill: it throws the die the spell's marks have reached, counting for less
  the higher its value ([why](skills.md#why-a-high-skill-grows-slowly)), and spends half of the
  marks. Your [affinity](skills.md#affinity) for the spell is the one you have for its school.
- **Reading its grimoire again.** A reading that succeeds gives the spell 128 marks at once, then
  one free roll on it, straight away ("The words settle deeper." "Your Frost improves."). The
  free roll is not one of your level's rolls. Then the book crumbles.

So a spell you cast often earns big rolls by itself while its value is low, and one you keep for emergencies grows
mostly from its grimoire.

**Reading again takes longer the better you know the spell**: twice the
[learning time](#learning-a-spell) at value 10 to 19, three times at 20 to 29, and so on, up to
ten times from 90 on. It is the same 2d12 check as learning the spell, 2 harder for every 10
points of value, up to 18 harder from 90 on. The read list shows "deepening" and your chance
("deepening: a struggle"), and asks before you begin.

{{#include generated/deepening.md}}

If you fail, you lose the time, and the book may crumble by the
same chance as a failed learning (see [Learning a spell](#learning-a-spell)). There is no mishap. A book that
survives may be read again at once. Deepening a spell brings no experience. A
[miscast](miscasts.md#forgotten-spells) can lower a spell's value, never below 10; the marks you
have stay.

**What the value gives** is the spell's own. Each spell has a table of what it adds at values 20,
30, and so on up to 100, and the additions stack. Between two of those values, each addition
grows in whole steps: Fireball's extra die comes at 50, while a 10 % mana cut at 60 is 5 % at
55. From 100 on the table gives nothing more, though the value goes on to 255. A value may add to the
roll (a bonus, a die more, bigger dice, dice rolled again), to the reach, to how long a blessing or
hex lasts, take a share off the mana or the casting time, or, for a spell that must hit, sharpen
the aim or widen the [critical](combat.md#criticals) range. A spell with no table casts the same
at every value. Only casts from mana gain: a [scroll](scrolls.md#spell-scrolls) you read or a
[wand](wands-and-rods.md#wands) you use casts at value 10. Creatures gain as you do: each starts with
its spells at value 10, and practises them as it rises in level.

{{#include generated/spell-ranks.md}}

See also: [Magic](magic.md), [Mana](mana.md), and [Skills](skills.md).
