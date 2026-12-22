# Fighting styles

A sword is one thing; how you hold it is another. A **fighting style** is the way you fight: with
one blade and a free hand, a weapon in each hand, a great two-handed weapon, behind a shield, with
a bow, by throwing, with a staff, or in a martial stance with your fists.

Each style is a skill like a [weapon skill](weapon-skills.md). It has a **value** (100 is a master),
**marks** that grow it by [skill rolls](skills.md#improving-a-skill), and benefits that add to your weapon skill's. A style
you have never fought in is not yours: your first hit in it gives it to you at 1.

## The styles

{{#include generated/styles.md}}

You train a style by fighting in it. Every attack that hits while you hold your weapons its way
earns marks in the style as well as in the weapon's own skill. A miss teaches neither. With a
shield, every attack the shield stops teaches the style too, as much as a hit. The other rules are
the same: more against stronger opponents, and your level's rolls to spend on it, bigger for the
marks gathered (see [Raising a weapon skill](weapon-skills.md#raising-a-weapon-skill)). A [dagger](weapon-skills.md#weapon-skill-daggers) alone in your hand
trains [Duelist](fighting-styles.md#style-duelist). The same dagger beside a sword trains [Twin Blades](fighting-styles.md#style-twin-blades). A shield alone is no style at
all, and neither is a [shield bash](abilities.md#ability-shield-bash) with an empty other hand.

- **[Duelist](fighting-styles.md#style-duelist)**: one one-handed weapon and nothing in the other hand. You [parry](combat.md#defence) better, hit
  more often, and strike faster.
- **[Twin Blades](fighting-styles.md#style-twin-blades)**: a weapon in each hand. See below.
- **[Great Weapon](fighting-styles.md#style-great-weapon)**: any two-handed weapon except a staff, such as the great sword or the great
  axe. You hit harder, your [criticals](combat.md#criticals) even more so, and you swing faster.
- **[Sword and Board](fighting-styles.md#style-sword-and-board)**: a one-handed weapon and a [shield](objects.md#class-shields). The shield protects better, a blow that
  hits may be followed by a free [shield bash](abilities.md#ability-shield-bash) (which trains [shield bashing](weapon-skills.md#the-skills)), and the
  shield [slows your blows](combat.md#a-shield-slows-your-blows) less.
- **Two Shields**: a shield in each hand. See [Two shields](#two-shields) below.
- **[Marksman](fighting-styles.md#style-marksman)**: shooting a [bow](weapon-skills.md#weapon-skill-bows), a [crossbow](weapon-skills.md#weapon-skill-crossbows), or a [sling](weapon-skills.md#weapon-skill-slings), whatever your hands hold. Shots hit more often
  and take less time, and a crossbow reloads faster.
- **[Skirmisher](fighting-styles.md#style-skirmisher)**: throwing anything at all. Throws hit more often and harder, and take less time.
  The style does not care what armour you wear or what you hold.
- **[Staff Fighter](fighting-styles.md#style-staff-fighter)**: a staff in both hands. You [parry](combat.md#defence) better, hit more often, and strike faster.

Shooting and throwing are styles of their own. So a marksman with a sword at their side trains both
[Marksman](fighting-styles.md#style-marksman) (with shots) and [Duelist](fighting-styles.md#style-duelist) (with blows). A kick is no style: you kick whatever your hands
hold, so it trains only [unarmed fighting](weapon-skills.md#the-skills), and no style helps it. Bare hands outside a
[martial stance](#martial-styles) are no style either.

## Martial styles

Four styles belong to the [martial stances](stances.md#martial-stances): the
[Wind](fighting-styles.md#style-wind-style), [Stone](fighting-styles.md#style-stone-style),
[River](fighting-styles.md#style-river-style), and [Serpent](fighting-styles.md#style-serpent-style)
styles. Nobody starts in one. The talent that teaches a stance gives you its style at 1, and it
is listed from then on.

A martial style counts only while you hold its stance, and only with its weapons: bare hands for
all four, and a staff for Wind and River too. Then it counts instead of the style your hands
would fight in otherwise, so a staff in the river stance trains the River style, not
[Staff Fighter](fighting-styles.md#style-staff-fighter). With any other weapon in hand the stance
counts as neutral, and the style gives nothing.

- **Wind** is quick: you hit more often and strike much faster. It teaches
  [Step of the wind](fighting-styles.md#style-ability-wind-step), a
  [Flurry](fighting-styles.md#style-ability-wind-flurry) of two blows with bare hands, and
  [Roundhouse](fighting-styles.md#style-ability-wind-roundhouse).
- **Stone** holds its ground and drives foes back: you hit more often and much harder. Its
  [Shove](fighting-styles.md#style-ability-shove), [Driving palm](fighting-styles.md#style-ability-driving-palm),
  and [Mountain breaker](fighting-styles.md#style-ability-mountain-breaker) throw a foe back
  farther and farther.
- **River** yields and turns: you hit more often and threaten more
  [criticals](combat.md#criticals). It teaches [Riposte](fighting-styles.md#style-ability-riposte),
  [Hip throw](fighting-styles.md#style-ability-hip-throw), and
  [Deflecting hand](fighting-styles.md#style-ability-deflecting-hand).
- **Serpent** is precise: you hit more often still and threaten many more criticals. Its
  [Staggering fist](fighting-styles.md#style-ability-stunning-fist) and
  [Fang](fighting-styles.md#style-ability-fang) work on a critical, and
  [Vital point](fighting-styles.md#style-ability-vital-point) makes a blow one.

Fighting with bare hands in a martial style may well beat fighting with a weapon.

## Caster styles

Spells have styles too, decided by the spell and your armour: Sniper, Toucher, and Battle caster. They
are on the [Schools and caster styles](schools.md#caster-styles) page, with their tables.

## Two weapons

Your off hand takes a shield or a **light** weapon (listed below; see the [weapons](combat.md#damage) table:
"main hand or off hand"). With a weapon in each hand, every attack you make up close is two blows.
The main hand strikes first, then the off hand, each at a penalty to hit.

The off hand's blow is made with its own weapon and trains that weapon's skill. A magic weapon's
own powers (see [Magic items](magic-items.md)) go with its own blow, while what your other gear gives helps both.
Each blow can draw blood and open a [bleeding](status-effects.md#bleeding) wound on its own. Both blows are one attack.
If the first blow kills, there is no second.

{{#include generated/light-weapons.md}}

[Twin Blades](fighting-styles.md#style-twin-blades) eases both penalties. From 70 it adds to hit as well, and from 90 neither
hand has any penalty: a full attack with each. Creatures that hold two weapons fight with both too.

Two weapons are slow until you learn them. One attack takes the times of both weapons added
together, each made quicker by its own [weapon skill](weapon-skills.md) and your gear as a single
blow would be (see [how long a blow takes](combat.md#damage)). Then Twin Blades decides the share
of that sum you pay: more than all of it untrained, half of it at 100 (the exact figures are under
[What a value gives](#what-a-value-gives)). Two daggers, 4.2 seconds a blow, take 10.08 seconds an
attack untrained, 7.14 seconds at Twin Blades 50, and 4.2 seconds at 100. So untrained, two
weapons are worse than one; they catch up with one weapon at about Twin Blades 64.

## Two shields

A shield fits either hand. With one on each arm you fight in **Two Shields**. Nobody starts with
this style. It is not listed on the [Skills screen](the-screen.md#skills), and neither are the talents that need it,
until you earn your first marks in it.

Every attack you make up close is a **[shield bash](abilities.md#ability-shield-bash)** with the first shield. It happens by itself; you need
not choose Shield bash from the abilities menu. It draws on and trains both [shield bashing](weapon-skills.md#the-skills) and
Two Shields. After a bash that hits, the other shield may follow with a bash of its own, more often
as the style rises.

The style protects well (its Shield adds to your shields'), and it hits harder. From 40, a blow
your shields turn [staggers](status-list.md#status-staggered) its striker (*[Staggering block](fighting-styles.md#style-ability-staggering-block)*). But two shields are clumsy:

- every bash is at a penalty to hit;
- every attack takes longer;
- your hands are full: you can't cast a spell with a gesture, only one of words (see
  [The free hand](spellcasting.md#the-free-hand)).

The style eases the first two: from 90 the penalty to hit is gone, and the slowness eases evenly
until it is gone at 100. It never frees a hand, but
[Shield-hand signs](talents-fighting.md#talent-shield-hand-signs) can. A [scroll](scrolls.md) you read or a
[wand](wands-and-rods.md#wands) you use needs no free hand.

## More than two hands

Two [profane gifts](profane-gifts.md#gifts-that-change-your-body) give you more to hold things
with: [Three-armed](profane-gifts.md#talent-extra-arm) a third hand, and
[Prehensile-tailed](profane-gifts.md#talent-prehensile-tail) a tail. Your main and off hand fight
just as before, in the style of what they hold. What the third hand or the tail holds comes on
top:

- **A weapon there** strikes one blow more in every attack up close, after your two hands'
  blows. It is at the off hand's penalty to hit, and it is fought in
  [Twin Blades](fighting-styles.md#style-twin-blades), which eases that penalty and trains with it.
  The tail holds only a light weapon; so does the third hand, as an off hand does.
- **A shield in the third hand** guards as any shield does. Shields never add up: only your best
  shield counts. Beside a weapon it guards in
  [Sword and Board](fighting-styles.md#style-sword-and-board), and after a blow that hits it may
  bash, by that style's chance. If your two hands already fight in Sword and Board or Two Shields,
  it bashes in that style instead. The tail never holds a shield.
- **A two-handed weapon** takes your two own hands, never the third. The third hand may still
  hold a light weapon or a shield beside it.

So every mix works, and each style counts for its own part:

| You hold | Your hands fight in | The extra hand |
|---|---|---|
| Two weapons and a shield | Twin Blades | the shield guards and bashes in Sword and Board |
| Three weapons | Twin Blades | a third blow, in Twin Blades |
| A weapon and two shields | Sword and Board | the second shield may bash too |
| Two shields and a weapon | Two Shields | a weapon blow, in Twin Blades |
| A two-handed weapon and a light weapon | Great Weapon | a weapon blow, in Twin Blades |

With both gifts you can strike four blows in one attack: main hand, off hand, third hand, and
tail. All of them are one attack, in the time of one. If a blow kills, the rest are not struck.
The [character screen](character.md) lists the third hand's and the tail's blows under their own
names.

## What a value gives

As with weapon skills, the game never tells you in numbers what a value gives. The table gives
the benefits at every 10 of value, and between two rows they grow as a weapon skill's do (see
[What a value gives](weapon-skills.md#what-a-value-gives)). These are the exact rules. A style's
benefits add to those of the weapon skill you fight with:

- **[To hit](combat.md#hitting)**, **[Damage](combat.md#damage)**, **Time**, **[Parry](combat.md#defence)**, **[Shield](combat.md#defence)**, and **Reload time** work as for
  weapon skills.
- **Critical damage**: a confirmed critical rolls its damage that many more times (×3 instead of
  ×2, ×4 at Great Weapon 100; see [Criticals](combat.md#criticals)).
- **Main hand** and **Off hand**: the penalty to hit of each hand's blow with two weapons.
- **Shield bash after a hit**: the chance that a blow that hits is followed by a free bash with your
  shield. With two shields, it is the chance that a bash that hits is followed by one with the
  other.
- **Bash penalty** and **Slower attacks**: with two shields, the penalty to hit of every bash and
  how much longer every attack takes.

{{#include generated/style-benefits.md}}

Untrained (0) gives nothing. Up to 50 the benefits grow slowly, and from 60 to 100 much faster.
Time and the easing of Slower attacks grow evenly, by the same for every point. 100 is mastery.

## What a value teaches

A style's value teaches abilities the same way a weapon skill's does (see
[What a value teaches](weapon-skills.md#what-a-value-teaches)). You are told as it rises, and the [abilities menu](abilities.md) lists them after the
style's name. Most fire by themselves, free and instant, but only while you fight in the style. A
duelist's [riposte](fighting-styles.md#style-ability-riposte) needs one weapon and an empty hand. [Staggering block](fighting-styles.md#style-ability-staggering-block) needs a weapon and a shield.

The *active* ones are used from the menu for [stamina](stances.md#stamina) and time, like a weapon skill's (see
[What a value teaches](weapon-skills.md#what-a-value-teaches)), and only in the style's grip:

- **[False lead](fighting-styles.md#style-ability-false-lead)** is one blow rolled as if the foe had no Parry and no Shield.
- **[Whirl](fighting-styles.md#style-ability-whirl)** and **[Staff sweep](fighting-styles.md#style-ability-staff-sweep)** strike every foe beside you, clockwise from the north. Each blow is at
  −2 to hit and brings the [free blows](stances.md#free-blows) the end of an attack brings. With a blade in each hand,
  the blades take turns.
- **[Mighty swing](fighting-styles.md#style-ability-mighty-swing)** rolls the blow's damage dice twice, at −2 to hit. Its bonus and extra effects
  count once, and it is not a [critical](combat.md#criticals).
- **[Shield rush](fighting-styles.md#style-ability-shield-rush)** (a [shield bash](abilities.md#ability-shield-bash)) and **[Hip throw](fighting-styles.md#style-ability-hip-throw)** (a blow) drive a foe they hit one cell
  back, if that cell is free, and [stagger](status-list.md#status-staggered) it. Against a wall or another creature, the foe stays
  where it is and is not staggered, but the blow lands all the same.
- **[Shove](fighting-styles.md#style-ability-shove)**, **[Driving palm](fighting-styles.md#style-ability-driving-palm)**,
  and **[Mountain breaker](fighting-styles.md#style-ability-mountain-breaker)** drive a foe they hit back 1, 3, and 10
  cells, one cell at a time, as long as the next cell is free. Driving palm and Mountain breaker
  then stagger a foe they moved or slammed. Mountain breaker slams a foe that a wall, a closed door, a piece of furniture, or a body
  stops short: 1d6 damage for every cell it did not travel, twice that on a critical. Its
  [resistance](damage-types.md#armour-and-resistance) counts, but its Protection does not. Deep water, lava, and open air stop a foe at the brink, unslammed, but a [flying](terrain.md#flying) foe crosses deep water. A foe that
  stands fast is not moved.
- **[Step of the wind](fighting-styles.md#style-ability-wind-step)** takes a fifth of a wait's
  time and makes your next action [light-footed](status-list.md#status-light-footed): it takes
  half its time.

{{#include generated/style-abilities.md}}

Two abilities that do the same thing never add up:

- A [riposte](fighting-styles.md#style-ability-riposte) from [Duelist](fighting-styles.md#style-duelist) and one from a [talent](talents-body.md#talent-riposte) are one riposte.
- [Staggered](status-list.md#status-staggered) is never more than one slowed action, however many blows staggered the foe.
- A new [pin](status-list.md#status-pinned) keeps the longer of the two and never adds.
- [Rend](fighting-styles.md#style-ability-rend) comes once per attack, when both blades hit and the foe lives. A [shield bash](abilities.md#ability-shield-bash) is not a second
  blade.
- [Light-footed](status-list.md#status-light-footed) lasts for your next action only.
- [Spell reflection](fighting-styles.md#style-ability-spell-reflection) turns back at most one spell per turn of yours, and a spell turned back is never
  turned back again. So two shield-bearers cannot bat a bolt between them.

## Where your styles come from

Your [class](classes.md) starts you with a value in a style or two. A [warrior](class-warrior.md) fights with
[sword and board](fighting-styles.md#style-sword-and-board), a [berserker](class-berserker.md) with a [great weapon](fighting-styles.md#style-great-weapon), and a [ranger](class-ranger.md) is a [marksman](fighting-styles.md#style-marksman). A [thief](class-thief.md) has learned
either [Twin Blades](fighting-styles.md#style-twin-blades) or [Duelist](fighting-styles.md#style-duelist) (the dice decide), and an [ascetic](class-ascetic.md) fights as a [Staff Fighter](fighting-styles.md#style-staff-fighter). The
[martial styles](#martial-styles) come from talents. The
[Skills screen](weapon-skills.md#seeing-your-skills) (`W` opens it at your weapon skills) lists your styles below your weapon skills, and marks the ones you
fight in now with a `•`.

See also: [Combat](combat.md), [Schools and caster styles](schools.md), and
[Stances and stamina](stances.md).
