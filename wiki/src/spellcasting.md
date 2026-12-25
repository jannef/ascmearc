# How spells work

Every spell, whether you cast it or a creature does, follows the same rules. Its **shape** decides
what it covers. Its **resolution** decides whether it rolls to hit. Its **damage type** adds a rule
of its own: fire burns, cold slows, lightning jumps (see [Spell types](spell-types.md)). And its
**ladders** make it stronger as your stats grow. A few spells follow a rule no other spell does
(see [Spells with a rule of their own](spell-rules.md), where zones are too). For the spells
themselves, their levels, and their costs, see [Magic](magic.md).

## Casting a spell

Some classes give spells: the [priest](class-priest.md), [druid](class-druid.md),
[wizard](class-wizard.md), and [witch](class-witch.md) a few, a [bard](class-bard.md), a
[paladin](class-paladin.md), or a [ranger](class-ranger.md) one or two (see
[What your class gives](magic.md#what-your-class-gives)). You cast them from the
[abilities menu](abilities.md#the-abilities-menu) as **spells**. Each costs
[mana](mana.md#spending-it) by its [difficulty](magic.md#spell-difficulty) and your armour. It is
greyed out ("too little") while you have less mana, or while a status stops one of its
[components](#components); there is no other wait.

- A [burst](#shapes) flies and goes off as a [scroll](scrolls.md)'s does.
- A [line](#shapes) runs through everyone on it; its blows and kills are yours.
- A [hex](#shapes) falls on a [hostile](creatures.md#factions) you see within its reach.

## Components

Each spell needs **words**, a **gesture**, or both. In the abilities menu a spell's name is
followed by its components, dimmed: **V** for words (verbal), **S** for a gesture (somatic), and
**M** for a material. Most spells need both words and a gesture (VS).

- **Words only (V):** the blessings and the paladin's spells, and Fear.
- **A gesture only (S):** the signs and looks: Blink, Evil eye, Mesmerise, Phantasm, Silence,
  and Thunderclap.
- **Material (M):** a few strong spells use up something you carry each time you cast them:
  a [gem](gems.md) worth enough, or [herbs](herbs.md). The three spells aimed at a
  [corpse](food.md#corpses) use the corpse as their material (see
  [What your class gives](magic.md#what-your-class-gives)).

A status can take one away:

- Words: you cannot speak while [Silenced](status-list.md#status-silenced) or
  [Engulfed](status-list.md#status-engulfed).
- A gesture: strands bind your arms while [Webbed](status-list.md#status-webbed).
- Every spell: nothing is free while [Swallowed](status-list.md#status-swallowed), and a
  [rage](status-list.md#status-raging) is too wild for any spell.

A spell that needs what you lack is greyed out in the menu with the status as the reason. Trying
it says so ("You cannot cast Spark while silenced.") and takes no time and no mana. A silenced
caster can still cast a spell of gestures alone, and a webbed one a spell of words alone.
Creatures follow the same rules: a silenced caster casts only its silent spells, and with none
left it fights hand to hand.

### Words are heard

Words are chanted aloud, whoever casts the spell, and those near the caster may
[hear](hearing.md#the-hearing-check) them. A chant is quieter than a blow: it carries 4 cells in
the open, and hardly through a closed [door](doors.md). It is heard once the spell is done, so a
sleeper you cast at is not woken before the spell lands. Only
[Slumber](magic.md#spell-slumber) is heard first, so its words do not wake whoever it puts to
sleep. A spell that
[fizzles](miscasts.md#fizzles) is heard too. A spell of gestures alone makes no chant.
[Stealth](skills.md#skill-stealth) does not quiet your words, but
[Silent tread](class-thief.md#talent-silent-tread) halves them. Some spells make a noise of their
own as well, such as the blast of a [fireball](magic.md#spell-fireball).

A [scroll](scrolls.md) or a [wand](wands-and-rods.md) makes no chant like this one, only its
spell's own noise.

### Materials

A spell that asks for a **gem** uses up one loose gem worth at least the gold the table below
names. The gem's worth is its kind's worth times its size's and its cut's factors (see
[Size and cut](gems.md#size-and-cut)). Of the gems that are worth enough, the **cheapest** one
goes, so a diamond is never spent where a garnet would do. A gem set in a ring or a weapon never
counts. A spell that asks for **herbs** uses up that many herbs of any kinds, taken from your
biggest stack first.

The material is used up only when the spell goes off. A spell that
[fizzles](miscasts.md#fizzles) still costs its mana and its time, but you keep the gem or the herbs.
Without the material the spell is greyed out in the menu ("no gem fine enough", "too few
herbs"), and trying it takes no time and no mana. The menu's description of the
spell says what it uses up and how many casts your pack holds it for. It counts gems only if
you can tell what a gem is worth (the [Gem lore](talents-origins.md#talent-gem-lore) talent).

[Creatures](creature-tricks.md#spells) pay the same way. One that knows such a spell carries a few
gems for it and uses one up with each cast. Once they are gone it casts something else. What it has
not used lies where it dies. A [scroll](scrolls.md) and a [wand](wands-and-rods.md) use none.

> **Example: the cheapest gem goes.** You cast Sunfire (a gem worth at least 500 gold) carrying
> a medium ruby (300 × 4 = 1200), a large garnet (60 × 15 = 900), and a small garnet (60). The
> small garnet is worth too little. The large garnet is the cheaper of the two that are worth
> enough, so it crumbles to dust.

[Scrolls](scrolls.md), [wands, and rods](wands-and-rods.md) have no components: their magic is
the item's. A scroll is still read aloud, so you cannot read one while silenced.

{{#include generated/spell-components.md}}

### Armour and gestures

Armour gets in the way of a gesture. Every piece you wear counts: body armour, a helmet, gloves,
boots, and a shield, the light ones too. Clothing and cloaks don't. Each piece hinders casting by
its weight: **2 % for every kilogram**. The pieces add up into your **hindrance**, rounded down
to a whole percent at the end.

Only a spell with a gesture (S) pays it:

- it costs that much more [mana](magic.md#what-a-spell-costs) (a hindrance of 20 % makes it cost
  a fifth more);
- it is harder to cast without a [miscast](miscasts.md#the-check): 1 more on the difficulty for
  every full 10 %.

A spell of words alone (V) is cast in plate as in a robe.

The weight is the piece's real weight. A [mithril](materials.md) piece weighs two fifths as much
as steel, so it hinders two fifths as much. A piece made lighter by magic hinders less too. A
*Mage-wrought* piece hinders less by its own number of points, never below nothing, and only
for itself.

Wearing armour well eases it. Every piece is light or heavy, and your
[armour skill](weapon-skills.md#armour-skills) of its kind takes a percent off that piece's
share: Light armour **10 %** for every 10 of value, so at 100 light armour no longer hinders at
all; Heavy armour **5 %** for every 10, half at 100. A *Mage-wrought* piece's points come off
first, then the skill's percent.

> **Example: a paladin's kit.** A paladin starts in a hardened leather jerkin (4.5 kg), an iron
> helm (1.5 kg), gauntlets (1 kg), and a small shield (2.5 kg): 9.5 kg, a hindrance of 19 %.
> Their Light armour and Heavy armour at 10 take 10 % off the light pieces and 5 % off the
> gauntlets: 17 %. Every spell with a gesture costs 17 % more and is 1 harder to cast cleanly.
> Blessing, words alone, costs the same as without armour. At 19 %, counted before the ease,
> every spell the paladin casts is a Battle caster's.

From a hindrance of **10 %**, counted before any ease, every spell you cast, words or gesture,
is cast in the [Battle caster](schools.md#style-battle-caster) style. That is about 5 kg of
armour: studded leather, or a jerkin and an iron helm, or a large shield. It is the armour you
stand in that decides it, not how well you wear it.

Each piece alone, before any ease:

{{#include generated/spell-armour.md}}

### The free hand

A spell with a gesture (S) needs **one free hand** as you cast it. A hand is free when it holds
nothing, or holds a **staff** (a quarterstaff or an ironwood staff): a staff is held to cast
with.

- One one-handed weapon leaves your other hand free.
- A weapon and a shield, two weapons, or [two shields](fighting-styles.md#two-shields) leave no
  hand free. A buckler is a shield: the hand that holds it is full.
- A two-handed weapon fills both hands, unless it is a staff.
- A bow or a sling ready to shoot, and a tool in use, are not in your hands.
- A grown [third hand](profane-gifts.md#talent-extra-arm) left empty is free. A tail makes no
  gestures.

Two talents free a hand that holds something:

- [Spell in hand](talents-fighting.md#talent-spell-in-hand), taken for one weapon skill: a
  weapon of that skill leaves its hand free. A long sword with Spell in hand for long blades
  casts beside a shield. It is offered only for skills whose weapons it would free, so not for
  staves (their hand is free already) or bows (no hand holds one).
- [Shield-hand signs](talents-fighting.md#talent-shield-hand-signs): a shield leaves its hand
  free while your value in the shield's own [armour skill](weapon-skills.md#armour-skills) is
  at least the value in the talent's row. Light armour counts for a buckler or a small shield,
  Heavy armour for a large or a tower shield. With enough Light armour and too little Heavy
  armour, a small shield signs and a tower shield does not.

With no free hand, a spell with a gesture is greyed out in the menu ("your hands are full").
Trying it says "Your hands are full: Spark needs a free hand." and takes no time and no mana.
Put the shield away, or cast a spell of words alone: those need no hands, so a paladin with
sword and shield still says a blessing. Creatures follow the same rule: a caster with its hands
full casts only its spells of words, and fights on.

## Shapes

A spell strikes one target (a ray, a bolt, a touch, or yourself) or an area (a cone, a line, or a
burst). Areas cost more [mana](mana.md#spending-it): the base cost is multiplied by the shape's
share.

{{#include generated/spell-shapes.md}}

- A **ray** or a **bolt** flies along the line toward the place you aim at, and strikes the first
  creature in its way. A [hex](magic.md#spell-hex-of-weakness) is cast the same way at a hostile
  creature you see, and falls on it.
  [Magic missile](magic.md#spell-magic-missile) is different: it flies past everyone in its way
  and strikes only the creature you aim at. Aimed at an empty spot, it strikes the first creature
  at or past that spot. Walls still stop it.
- A **line** runs through everyone on it, as far as its length, until a wall stops it.
- A **cone** fans out from you toward where you aim, a quarter turn wide, as far as its length.
- A **burst** flies toward where you aim and goes off on the first creature in its way (or at the
  spot you aimed at). It strikes everyone it reaches within its radius, half as hard at its edge. It
  can catch you too.
- A **touch** reaches only a creature next to you.

How far a spell reaches is in its row, and so is how much further your
**[Willpower](stats.md#stat-willpower)** takes it. A [hex](magic.md#spell-hex-of-weakness)'s or a
[blessing](magic.md#spell-blessing)'s row says how long your **[Presence](stats.md#stat-presence)**
makes it last. Each degree lasts as long again, up to the maximum its
[status](status-effects.md#how-they-work) allows. A burst's cost depends on its base radius.

## How a spell finds its target

Each spell has one of four resolutions:

- An **attack** spell rolls [to hit](combat.md#hitting) like a
  [missile](ranged.md#shooting-and-throwing): 2d12 plus your [Dexterity](stats.md#stat-dexterity)'s
  modifier, against the target's [Defence](combat.md#defence). It can miss, it can be a
  [critical hit](combat.md#criticals), and it does full damage. (A spell may name another stat to
  aim with, but none does yet. A spell scroll or a wand always aims with Dexterity.)
- An **auto** spell always hits, for less damage.
- An **area** spell hits everyone in its shape with no roll, for less again per target.
  *[Evasion](talents-body.md#talent-evasion)* halves what it does.
- A **touch** spell rolls to hit at arm's length. It does the most damage, for less mana.

Only attack and touch spells can be critical hits. Like a blow, they threaten a
[critical](combat.md#criticals) on a natural 22 or more, and a critical rolls the damage again.

- [Magic items](magic-items.md) *of the Magus* add their number to your own spells' roll to hit.
- *Baleful* items widen the threat range by their number (a Baleful +2 threatens from 20), never
  below 2.
- Neither helps a spell scroll you read or a wand you use.
- Your [caster style](schools.md#caster-styles) adds to the roll when you cast the spell yourself.

[Resistances](damage-types.md#armour-and-resistance) take their share of any spell's damage.
[Armour](objects.md#class-body-armour) takes none.

What each resolution does to a spell's cost:

{{#include generated/spell-resolutions.md}}

## How a spell grows

Each spell's row lists its ladders: a stat, and the scores at which the spell changes. When your
score reaches a number, you cast at that rung. The score is the one your character screen shows,
with what your [status effects](status-effects.md), [stat damage](status-effects.md), and
[magic items](magic-items.md) do to it. A low score never shrinks a spell below its base.

Spell damage is rolled dice, as written in the spell's row. What makes it grow is its ladder, plus
your talents and items. Your [talents](talents.md) and [magic items](magic-items.md) each add in
their own way, listed in their own row:

- **Bigger dice.** *[Keen mind](talents-mind.md#talent-keen-mind)*, taken for a school of magic or an
  element, makes those spells roll dice a size bigger for you: a d6 becomes a d7, a d8 a d9.
- **A die more.** *[Brimming](talents-mind.md#talent-brimming)* rolls a die more on your damage and
  healing spells, and they cost a tenth more [mana](mana.md#spending-it).
- **A bonus.** *Potent* [magic items](affixes.md#prefixes) add 1 to 5 to every spell's roll,
  harm or healing (a Potent +2 ring makes 4d6 into 4d6+2).
- **A die rolled again.** *[Sure hand](talents-mind.md#talent-sure-hand)* rolls a spell die that shows a
  1 once more, and that roll stands.
- **Reach and degrees.** *[School focus](talents-mind.md#talent-school-focus)*, taken for a school or an
  element, makes those spells reach a cell farther (range or length, not a burst's radius, and
  never a touch's) and cost 10 % less. [Magic items](affixes.md#suffixes) *of Farcasting* add their cells to every spell's
  reach but a touch's, and *of Lingering* their degrees to every blessing and hex.
- **Your value in the spell.** Casting it, level-up rolls, and its grimoire raise it, and its
  value adds what the spell's own table says, in any of these ways and a few more (the aim, the
  critical range, the casting time, the mana): see
  [How well you know a spell](learning-spells.md#how-well-you-know-a-spell).

They apply in this order: the rung, then the dice, then the roll (with its rerolls), then the harm,
then the extra effects. A [critical](combat.md#criticals) rolls the dice twice, as a blow's does.

A **[spell scroll](scrolls.md#spell-scrolls)** you read casts at the rung its row gives, whatever
your stats. The [scroll of fireball](scrolls.md#scroll-of-fireball)'s is 1, so 6d6.
*[Scroll adept](class-wizard.md#talent-scroll-adept)* makes it a rung higher. A
**[wand](wands-and-rods.md#wands)** casts at a rung of its own, a rung higher with
*[Wand mastery](talents-fighting.md#talent-wand-mastery)*, and higher again with items *of Wands*. Your
other talents and items work on scrolls and wands as on your own casts, and their reach and degrees
are yours.

Most of these talents belong to Spellcraft, the tree a [wizard](class-wizard.md) takes bonus
talents from, alongside Scholar. See [Talents](talents.md) for every talent that affects spells.

Two kinds of damage only magic does, **[force](damage-types.md#damage-force)** and
**[necrotic](damage-types.md#damage-necrotic)**, are among the [damage types](damage-types.md).

The spells you cast are yours. What they kill earns you its [experience](experience.md), and a spell
of your own that catches you can kill you.

See also: [Magic](magic.md), [Spell types](spell-types.md), and
[Spells with a rule of their own](spell-rules.md).
