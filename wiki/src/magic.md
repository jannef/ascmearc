# Magic

You cast a **spell** from the [abilities menu](abilities.md#the-abilities-menu) (`a`), where spells
have their own heading, *Spells*. Spells are paid for in [mana](mana.md). You know a spell for good
once your class gives it to you or once you have learned it from a grimoire (see [Learning spells](learning-spells.md)), unless a
[miscast](miscasts.md#forgotten-spells) makes you forget it.

Every spell follows the same rules: its [difficulty](#spell-difficulty), its
[shape](spellcasting.md#shapes), and how it finds its target. Learning one from a grimoire is a
[check](learning-spells.md#learning-a-spell) against its difficulty. Creatures that cast use the same spells by the same rules (see
[Spells](creature-tricks.md#spells)).

More about magic:

- [How spells work](spellcasting.md): shapes, targeting, spell types, zones, and how a spell grows
  with your stats.
- [Learning spells](learning-spells.md): grimoires, the study check, and how well you know a spell.
- [Schools and caster styles](schools.md): the eight schools of magic, the Magic page, and the
  styles you cast in.
- [Miscasts](miscasts.md): what can go wrong when you cast, and the miscast table.
- [Wands and rods](wands-and-rods.md): magic anyone can use.
- [Spell glow](spell-glow.md): how buffs and hexes show on the map.

## What your class gives

Each casting class gives only a few spells, at the levels in its [class table](classes.md#levels):

- A full caster gets a [cantrip](#spell-difficulty) at level 1, and from three to a dozen spells in all.
  The [wizard](class-wizard.md) and the [witch](class-witch.md) also start with a short
  [cone](spellcasting.md#shapes) that needs no hit roll: [Burning hands](#spell-burning-hands) and
  [Grave breath](#spell-grave-breath). These are good against a few weak foes, but a few casts
  empty the pool.
- A [bard](class-bard.md#levels) starts with one spell, which its race decides, and gets no
  more from its class.
- A paladin or a ranger gets a few boons and hexes.
- The other classes get none.

A class's spells are only where it starts. Any spell can be learned from a grimoire, and some come
only from grimoires ([Acid arrow](#spell-acid-arrow), [Grave spear](#spell-grave-spear),
[Slumber](#spell-slumber), [Glamour](#spell-glamour), [Phantasm](#spell-phantasm), and
others). A caster who finds few grimoires stays a modest one. A spell your class gives is yours
at that level, whatever your
[Decipher script](skills.md#skill-decipher-script).

{{#include generated/class-spells.md}}

Three spells are aimed at a [corpse](food.md#corpses) you see, of any age. Without one they are
refused, costing no time and no mana.

- [Charnel burst](#spell-charnel-burst) goes off where the corpse lies, without flying there. What
  it kills leaves corpses for the next one.
- [Grave feast](#spell-grave-feast) reaches only a corpse beside you or under your feet. It gives
  back hit points and mana, never past your maximum.
- [Rouse the dead](allies.md#the-risen) stands the corpse up.

[Beguile](#spell-beguile) makes a hostile creature you see your [ally](allies.md#the-charmed) for a
few minutes, against its own band. When the charm ends, or the moment you leave its level, it is
itself again, wherever it stands.

## The spells

Every spell has a **[difficulty](#spell-difficulty)**, from 1 to 78. It is how hard the spell is
to cast, and it sets its cost in [mana](mana.md#spending-it) and how long it takes to learn.

Every spell has a **base**: what it does for anyone who casts it. It may also have **ladders** for
its damage (or healing), its reach, and how long its effect lasts. A ladder names one
[stat](stats.md) and lists scores, with what the spell does at each. For example,
*[Fireball](#spell-fireball): 4d6 fire; Intelligence 13: 6d6, 16: 8d6, 19: 10d6, 25: 10d6+2*. When
your score reaches a number, you cast at that rung.

**The last rung is as far as your stats take a spell.** Your [talents](talents.md) and
[magic items](magic-items.md) may add to that in their own ways, each listed in its own row: a rung
up, a die more, bigger dice, a bonus, a die rolled again (see
[How a spell grows](spellcasting.md#how-a-spell-grows)). A [scroll](scrolls.md#spell-scrolls) you
read and a [wand](wands-and-rods.md#wands) you use cast at a rung of their own.

The list below gives each spell's difficulty, its base (what it does and how far it reaches), its
ladders, and its [mana](mana.md#how-much-mana-you-have) cost without armour or talents. Under "Grows with", a
stat alone is the damage or healing ladder; "range", "length", "radius", and "degrees" name the
others.

{{#include generated/spell-list.md}}

Every spell belongs to one of eight [schools of magic](schools.md): the kind of magic it is.

The abilities menu shows a spell's roll as you would cast it now, with its damage type, the way the
[character screen](character.md) shows a weapon's (`4d6 fire, 26 mana, aimed`). It also shows what
the spell costs you now, with your [talents](talents.md) and armour counted. The line below says how
far it reaches now and which dice you roll again.

**[Identify](#spell-identify)** asks which of your things to cast it on. The list of what you carry
unidentified opens, as for the [scroll of identify](scrolls.md#scroll-of-identify) (see
[Scrolls](scrolls.md#the-scroll-of-identify)). When it tells you something new, the thing's description opens.

Every [scroll](scrolls.md) holds a spell, and reading it casts that spell once. Spells are learned
for good from [grimoires](learning-spells.md#learning-a-spell): the grimoire of identify teaches
[Identify](#spell-identify), and the grimoire of light teaches [Light](#spell-light).

## Spell difficulty

Every spell has a difficulty, from 1 to 78. The game never shows it: the
[abilities menu](abilities.md#the-abilities-menu) and the read list tell you in words how a spell
or a grimoire will go. The tables on this wiki give the exact numbers.

The difficulty is the number your [cast check](miscasts.md#the-check) must reach. The same number
also sets:

- the spell's base [mana](#what-a-spell-costs) cost: 4 up to difficulty 12, then one more for each
  point above it;
- how long a grimoire of it takes to [read](learning-spells.md#learning-a-spell), and the
  [experience](experience.md) learning it pays;
- how hard its grimoire is to [learn](learning-spells.md#learning-a-spell): the study check must
  reach the difficulty;
- how hard its [scroll](scrolls.md#making-out-a-scroll) is to make out, and how hard it hits you
  when it [backfires](miscasts.md#the-miscast-table).

A spell of difficulty 8 or 9 is a *cantrip*. It costs as much as a spell of difficulty 12:
[Ray of frost](#spell-ray-of-frost) costs 4 mana, [Burning hands](#spell-burning-hands) 6 (a
cone), [Mend](#spell-mend) 3 (a touch). Anyone trained in
[Decipher script](skills.md#skill-decipher-script) can learn one: with no bonus at all, the check against difficulty 8 is made 123 times in 144.

What a spell does comes from its own roll and ladders (the list above) and its
[value](learning-spells.md#how-well-you-know-a-spell), whatever its difficulty.

## What a spell costs

A spell's mana cost is worked out in steps:

1. Start with its [difficulty](#spell-difficulty) less 8, at least 4: every spell of difficulty
   12 or less starts at 4, so a cantrip is never a trifle. A starting [wizard](class-wizard.md)'s pool buys four to
   eight casts of [Ray of frost](#spell-ray-of-frost).
2. Multiply by its [shape](spellcasting.md#shapes)'s share and by its
   [resolution](spellcasting.md#how-a-spell-finds-its-target)'s share (a touch is cheaper).
3. For a spell with a gesture, add your armour's
   [hindrance](spellcasting.md#armour-and-gestures) as a percent.
4. Round to the nearest point, once, and never below 1.
5. Apply your talents and your [value](learning-spells.md#how-well-you-know-a-spell) in the spell, their percents added together,
   rounding down and never below 1:
   *[School focus](talents-mind.md#talent-school-focus)* takes 10 % off the spells of its school or
   element, while *[Brimming](talents-mind.md#talent-brimming)* adds 10 %; the value takes off what the
   spell's own table says.
6. Last, *[Frugal caster](talents-mind.md#talent-frugal-caster)* takes a fifth off, and
   [magic items](magic-items.md) *of Thrift* their percent with it (see [Mana](mana.md)).
7. All the talents and items together never take off more than half of what the spell would
   cost with its value alone (steps 1 to 4, then the value's percent), rounded to the nearest.
   Once the cuts reach half, more of them save no more mana, unless Brimming has raised the
   price first.

How well you [learn](learning-spells.md#learning-a-spell) never counts. A spell you know costs the same whoever you are, and your
[mana](mana.md#how-much-mana-you-have) is what holds you back.

A few spells have a cost of their own instead, whatever their difficulty. **[Identify](#spell-identify)**
costs 60 [mana](mana.md#spending-it) (before your armour and talents), so no caster can cast it in
their first levels. A [wizard](class-wizard.md) has the mana for it from about level 7, and a
[priest](class-priest.md) or a [druid](class-druid.md) from about level 8. Its difficulty (14)
only says how hard it is to cast and learn. The druid's three calls have a cost of their own
too, lower than their difficulty would give: [Call of the wild](#spell-call-of-the-wild) 5,
[Call of the forest](#spell-call-of-the-forest) 20, and
[Call the elements](#spell-call-the-elements) 35.

Every piece of [armour](objects.md#class-body-armour) you wear hinders a spell's gestures by its
weight, 2 % a kilogram, and a spell with a gesture costs that much more. A spell of words alone
pays nothing. The rule and every piece's number are under
[Armour and gestures](spellcasting.md#armour-and-gestures).

A *Mage-wrought* piece (body armour, a [helmet](objects.md#class-helmets), or a shield) hinders
casting less, by its own number. Mage-wrought plate armour of 15 hinders 29 % instead of 44 %.
A piece eased to nothing adds nothing. The ease applies only to that piece, never to another, and
your [caster style](schools.md#caster-styles) still counts the armour before any ease.

## Teleports

A **teleport** moves someone at once to another cell of the same level, without a step. These
are teleports: a [potion of blinking](potions.md#utility-potions), the Blink spell (within 5 cells,
see [Spell rules](spell-rules.md)), a spell or lesson gone wrong ([Miscasts](miscasts.md)), the rod of teleport other
([Wands and rods](wands-and-rods.md)), a miscast that swaps you with someone, and a
[blink dog](creature-tricks.md#blinkers) hopping to your side.

**Where you land.** Any cell you could stand on: a trap, ice, a room still walled up, anywhere.
Nothing checks whether you can walk out again. Swapped with a ghost inside a wall, or with a flyer
over deep water, you come down on the nearest free cell you could have walked to instead.

**Landing on someone.** If a creature stands where you come down, you are set down on the nearest
free cell beside it instead, and both of you are hurt: each loses a share of its own maximum
[hit points](hit-points.md), rounded up, the same share for both.

> **Example: landing on an ogre.** You have 45 hit points at most, drink a potion of blinking, and
> come down where an ogre with 90 at most stands. You are set down on the nearest free cell, and
> each of you loses 10% of its own maximum, rounded up: you lose 5, the ogre 9.

**Nothing holds you, unless you are anchored.** A teleport frees you from whatever kept you from
stepping: being [held](status-list.md#status-held), [webbed](status-list.md#status-webbed), or
[pinned](status-list.md#status-pinned) all end. Even a rooted creature, such as a gate, is moved.
Only [Anchored](status-list.md#status-anchored) stops a teleport: whoever has it stays where
they are, and you are told it failed. A Blink spell cast while anchored costs nothing.

**Levels where teleports fail.** On some levels the air lies heavy and still. Everyone there, you
and every creature, is anchored while they stay, and for half a minute after they leave.

See also: [Miscasts](miscasts.md), [Wands and rods](wands-and-rods.md), and
[Spell glow](spell-glow.md).
