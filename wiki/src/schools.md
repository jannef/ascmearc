# Schools and caster styles

Every [spell](magic.md#the-spells) belongs to one of eight **schools of magic**: evocation,
necromancy, abjuration, conjuration, transmutation, enchantment, divination, and illusion. A school
is the kind of magic a spell is. Each school is also a [skill](#school-skills) of the same name.

What each school is for:

- **Abjuration** wards: it turns the dead away and breaks hexes.
- **Conjuration** calls, carries, and makes. It summons creatures to your side, moves you through
  space (Blink), makes things out of nothing (webs, smoke, acid, a slick of grease, a poison
  cloud), and heals.
- **Divination** reveals what is hidden.
- **Enchantment** works on the mind: sleep, charm, binding, and blessing.
- **Evocation** is raw force and the elements: fire, frost, lightning, wind, light, and darkness.
- **Illusion** fools the senses: Glamour and Silence.
- **Necromancy** is death and decay: wounds, withering, fear, and the risen dead.
- **Transmutation** changes what is: your speed, your sight, the weather, a weapon, the ground.

A spell's school matters for:

- *[Keen mind](talents-mind.md#talent-keen-mind)* and *[School focus](talents-mind.md#talent-school-focus)*,
  which you take for one school (or one element) and which help only its spells, and the
  gnomes' *[Gnomish illusionist](races.md#race-gnome)*, which helps only illusion spells;
- its [school skill](#school-skills), which makes its spells easier to
  [learn](learning-spells.md#learning-a-spell) and to [cast](miscasts.md);
- the colour of a [spell glow](spell-glow.md).

How well you cast depends on your stats, your [talents](talents.md), your items, and the
[caster style](#caster-styles) a spell is cast in.

## The schools

{{#include generated/schools.md}}

## School skills

Each school has a [skill](skills.md) of the same name: *[Abjuration](skills.md#skill-abjuration)*,
*[Conjuration](skills.md#skill-conjuration)*, *[Divination](skills.md#skill-divination)*,
*[Enchantment](skills.md#skill-enchantment)*,
*[Evocation](skills.md#skill-evocation)*, *[Illusion](skills.md#skill-illusion)*,
*[Necromancy](skills.md#skill-necromancy)*, and *[Transmutation](skills.md#skill-transmutation)*.

A school skill adds points to two [checks](stats.md#checks-and-contests), and only for the
spells of its own school: the check to [learn the spell](learning-spells.md#learning-a-spell)
from a grimoire, and the check every cast makes against a [miscast](miscasts.md). It does
nothing else. How many points it adds at each value is on [What skills give](skill-benefits.md).

You can learn and cast every spell without its school skill. You only lack the bonus.

A school skill is like any other skill: you have it only if your class (or your background)
gives it to you, and it grows when you [improve it](skills.md#improving-a-skill). Casting a
spell of its school trains it four times in five (a spell that fizzles does not), and reading a
grimoire of its school to the end trains it more. Spells of other schools never train it.

A wizard learns the school skills faster: with
[Arcane training](class-wizard.md#talent-arcane-training), each training mark a school skill
earns has a 25% chance to count as two. That adds to a [human's](races.md#race-human) or a
[half-orc's](races.md#race-half-orc) own 25%, so a human wizard's school marks count as two half
the time.

Each casting class starts with the schools it is made for, with the same dice as its
[Spellcraft](skills.md#skill-spellcraft), and a little of a few more: the dice are in
[Which skills you start with](skills.md#which-skills-you-start-with). Other classes start with
none.

The [wizard](class-wizard.md#levels) and the [bard](class-bard.md#levels) are different: each starts
with the school of its first spell, which its race decides. A bard has that one school and no
other.

## The Magic page

The **Magic page** is page `5` of the [info pages](the-screen.md#info-pages), between the
[Skills screen](the-screen.md#skills) and the [quest log](quests.md#the-quest-log).
Open any info page and press `5`, or `Tab` to it. It has no key of its own in play. It is one
column, which scrolls (↑↓) when the window is too small for it. From the top, it shows:

- your [mana](mana.md#how-much-mana-you-have), as the status bar does;
- every spell you know, by difficulty then name, with its [value](learning-spells.md#how-well-you-know-a-spell), a dim meter of how practised it is (as the Skills screen shows a
  skill), and the roll it makes now and its mana, as the [abilities menu](abilities.md) shows
  them ("Magic missile   10  ────  4d4 force, 4 mana, aimed").

The page is for reading only: spells are cast from the abilities menu. Looking at it takes no time.
A character who knows no spells sees "You know no spells."

## Caster styles

**The spell you cast decides your style.** A caster style is a [fighting style](fighting-styles.md)
of its own:

- A spell that [rolls to hit](spellcasting.md#how-a-spell-finds-its-target) and is a **touch** is
  cast as a **[Toucher](#style-toucher)**.
- A spell that rolls to hit and is anything else (a ray, a bolt) is cast as a
  **[Sniper](#style-sniper)**, wherever you aim it, even at the creature beside you.
- A spell cast in **armour that hinders casting** by 10 % or more (its
  [hindrance](spellcasting.md#armour-and-gestures) before any ease) is a
  **[Battle caster](#style-battle-caster)**'s, whatever the spell.
- Every other spell, out of such armour, is cast in no style: a burst, a cone, a line, a bolt that
  never misses, a heal (a touch heal too), a buff, or a hex. It trains no style, and no style helps
  it.

Every spell you cast with your own [mana](mana.md#how-much-mana-you-have) trains the style it was cast in,
whether it lands or not. (A blow trains its style only when it hits.) It earns **marks** toward the next
rise: more when it lands, more against a strong foe, and fewer as your value rises. When you have
enough marks the value rises by 10.

A spell **lands** when it does what it is for: harm to someone, a hex that takes hold, a heal of a
hit point or more, a buff on you, a cure, an item identified.

- A spell that lands earns the marks of an attempt and of a success.
- A spell that misses (a ray or a touch that
  [rolls to hit](spellcasting.md#how-a-spell-finds-its-target) and fails), or finds nobody, earns
  only an attempt's marks.

The marks are weighed by the strongest creature the spell struck at. When it struck at nobody (a
buff, a bolt into an empty corridor), they are weighed by your own level. The marks and their
weighing are the same as for [weapon skills](weapon-skills.md#raising-a-weapon-skill), on a slower curve
of their own (the Caster columns there). Nothing limits how often you may train. A spell read from
a [scroll](scrolls.md) or used from a [wand](wands-and-rods.md#wands) trains no style: the magic
is the item's.

- **[Sniper](#style-sniper)**: a ray or a bolt that rolls to hit, out of such armour. It hits more
  often, and better still against a target five cells away or more, where its
  [critical range](combat.md#criticals) is wider too. From 50 these spells reach a cell
  farther, and from 90 two.
- **[Toucher](#style-toucher)**: a touch that rolls to hit, out of such armour. It hits more often,
  its critical range is wider, and its criticals roll the damage up to twice more. From 40 it
  does a point more harm, pressed home; from 70 two, and at 100 three.
- **[Battle caster](#style-battle-caster)**: any spell cast while your armour hinders casting by
  10 % or more (about 5 kg: studded leather, mail, plate, a large shield), a buff on yourself as
  much as a bolt at a foe. Its spells that roll to hit hit more often. It does not ease the
  hindrance: your [armour skills](weapon-skills.md#armour-skills) do. From 40, a spell that lands wards you
  with a point of [Defence](combat.md#defence) until your next action
  (*[Spell guard](#style-ability-spell-guard)*). The armour counts before any ease: a
  *Mage-wrought* piece still puts you in this style.

A touch reaches only the creature beside you. Nothing makes it reach farther: not
[School focus](talents-mind.md#talent-school-focus), not a style, not an item.

The [wizard](class-wizard.md) and the [druid](class-druid.md) start in Sniper, the
[witch](class-witch.md) and the [priest](class-priest.md) in Toucher, and the
[paladin](class-paladin.md) in Battle caster. Any caster may advance in any of them by casting
that way.

The [Skills screen](the-screen.md#skills) lists your caster styles with the other fighting styles,
and marks Battle caster with a `•` as the style you cast in while you wear
such armour. Sniper and Toucher depend on the spell, so it never marks them.

What each value gives, exactly: *To hit far away* and *Critical range far away* count from five
cells. *Reach* is cells farther (a range). *Every roll* is a point on the roll.

{{#include generated/caster-style-benefits.md}}

What a value teaches, as with a weapon style ([What a value teaches](fighting-styles.md#what-a-value-teaches)).
Only Battle caster teaches an ability:

{{#include generated/caster-style-abilities.md}}

See also: [Magic](magic.md), [Learning spells](learning-spells.md), and [Miscasts](miscasts.md).
