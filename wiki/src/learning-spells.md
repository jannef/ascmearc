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
of a spell you know at rank 10 only tells you so, and takes no time.

**A grimoire teaches you once.** When a reading succeeds, the grimoire crumbles to dust: "The
grimoire crumbles to dust." That goes for a spell learned and for a [rank](#spell-ranks) gained.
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
scroll trains it one time in two, and [making out a scroll](scrolls.md#making-out-a-scroll)
always does.

Casting trains *[Spellcraft](skills.md#skill-spellcraft)*: spending [mana](mana.md) on a spell
trains it one time in four. Spellcraft does nothing else for now.

A [school skill](schools.md#school-skills) trains on its own school's spells only: one time in
four when you cast one, and every time you read a grimoire of one to the end.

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

## Spell ranks

Every spell you know has a **rank**, from 1 to 10. You know a spell at rank 1 when you learn it,
or when your class gives it to you. The [Magic page](schools.md#the-magic-page) shows each spell's
rank, and so does the grimoire's description.

**Reading a spell's grimoire again raises its rank.** Each rank takes a grimoire of its own,
since a reading that succeeds uses the grimoire up. Nothing else raises a rank: casting a spell a
thousand times leaves it where it was. Reading for rank 2 takes twice the
[learning time](#learning-a-spell), rank 3 three times, and so on to rank 10, and it is the
same 2d12 check as learning the spell, 2 harder for every rank you already hold. The read list shows the rank a grimoire would bring you to and your chance
("rank 3 of 10: a struggle"), and asks before you begin.

{{#include generated/deepening.md}}

If you fail, you lose the time, and the book may crumble by the
same chance as a failed learning (see [Learning a spell](#learning-a-spell)). There is no mishap. A book that
survives may be read again at once. If you succeed, the spell is yours at the next rank: "The
words settle deeper: you know Frost at rank 3 of 10." Then the book crumbles. A rank brings no
experience. A
[miscast](miscasts.md#forgotten-spells) can cost you ranks, never below rank 1; you win them back
the same way.

**What a rank gives** is the spell's own. Each spell has a table of what each rank from 2 adds,
and the additions stack: at rank 5 you have everything ranks 2 to 5 added. A rank may add to the
roll (a bonus, a die more, bigger dice, dice rolled again), to the reach, to how long a blessing or
hex lasts, take a share off the mana or the casting time, or, for a spell that must hit, sharpen
the aim or widen the [critical](combat.md#criticals) range. A spell with no table casts the same
at every rank. Only your own casts gain: a [scroll](scrolls.md#spell-scrolls) you read or a
[wand](wands-and-rods.md#wands) you use casts at rank 1, and so do creatures.

{{#include generated/spell-ranks.md}}

See also: [Magic](magic.md), [Mana](mana.md), and [Skills](skills.md).
