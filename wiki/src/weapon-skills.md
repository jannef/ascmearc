# Weapon skills

The more you fight with a kind of weapon, the better you get with it. Every kind of weapon is a
**weapon skill** with a **value**, the same scale as your other [skills](skills.md): 100 is a
master. Each attack of yours that hits earns **marks** in the skill it uses, and the skill grows by
[skill rolls](skills.md#improving-a-skill), as your other skills do: "You feel more skilled with long
blades." A [shield](objects.md#class-shields) has a skill too, for [bashing](weapon-skills.md#weapon-skill-shield-bash) with it.

Each skill grows only by its own use. Someone who is good with a
[long sword](weapon-skills.md#weapon-skill-long-blades) is still a beginner with a short one until
they practise with it.

## The skills

{{#include generated/weapon-skills.md}}

Every weapon belongs to one skill (see the weapon tables in [Combat](combat.md#damage) and
[Ranged combat](ranged.md)). Every throw that hits trains **[thrown weapons](weapon-skills.md#weapon-skill-thrown)**, whatever you throw: a dagger thrown is
not a dagger held. **[Unarmed](weapon-skills.md#weapon-skill-unarmed)** covers fighting with your bare hands, and every [kick](doors.md#kicking-a-door-open) at a creature,
whatever you wield (see [Doors](doors.md)).

When your [shield](objects.md#class-shields) stops an attack, you learn the shield style you fight in,
[Sword and Board](fighting-styles.md#style-sword-and-board) or [Two Shields](fighting-styles.md#style-two-shields), as much as from a hit of your own. Shield bashing
learns nothing from it. The Shield part of your [Defence](combat.md#defence) grows only with these two styles.

**[Shield bashing](weapon-skills.md#weapon-skill-shield-bash)** is striking with the shield you hold.
A bash does the shield's own [damage](combat.md#damage) plus your [Strength](stats.md#stat-strength), like every blow,
and trains this skill. You bash in three ways:

- With a weapon and a shield, a blow that hits may be followed by a free bash. The chance comes
  with your value in [Sword and Board](fighting-styles.md#style-sword-and-board): a beginner in the style has none
  (see [What a value gives](fighting-styles.md#what-a-value-gives)).
- [Shield rush](fighting-styles.md#style-ability-shield-rush), which Sword and Board teaches, is a bash you choose.
- With a shield in each hand, every blow is a bash (see
  [Two shields](fighting-styles.md#two-shields)).

Spells have their own page. The [caster styles](schools.md#caster-styles) are trained the same way,
by casting, and a spell that rolls to hit aims with its caster style's value. They are listed with
the other fighting styles.

## Seeing your skills

`W` opens the **[Skills screen](the-screen.md#skills)** at your weapon skills. The same screen
lists your [skills](skills.md) above them and your [fighting styles](fighting-styles.md) below,
the [caster styles](schools.md#caster-styles) among them. Each shows your value and a small meter
(`━━──`) of how practised it is, which is how big its next roll will be. A `•` after the meter
marks the styles you fight or cast in now. Opening it takes no time.

A skill you have never used is not listed: your first hit with it gives you the skill at 1,
which does nothing yet. In a small window the list scrolls as you move through it (↑↓). It is
page 4 of the [info pages](the-screen.md#info-pages).

The game never tells you in numbers what a value gives you. You see your values, and you feel the
difference in a fight. The tables below are the exact rules.

## Raising a weapon skill

You earn marks for every attack that hits. A miss teaches you nothing. How much you learn depends on whom you
fight. Your skill counts as one level for every 10 of its value (57 counts as 5). An opponent
whose [level](experience.md#levels) is below that teaches you less, and eventually nothing at
all. One at it or above teaches you the full marks, but never more. From 60, a
[giant rat](creatures.md#creature-rat) (level 1) teaches you nothing. To become a master you need masterful foes.

The [aggressive](stances.md#stance-aggressive) stance and the berserker's
[frenzy](stances.md#stance-frenzy) count the marks of every hit for a quarter more, rounded to the nearest: 4 marks instead of 3.

What a hit earns counts toward the skill's training marks at a share (the last table below). Below
one whole mark, the rest is a chance of one. The marks gather, up to
255, as your other skills' do. Fighting alone raises nothing: a weapon skill grows only by the
[skill rolls](skills.md#improving-a-skill) you spend on it.

- **Your level's skill rolls.** You may spend any of your level's rolls on a weapon skill or a
  fighting style you have, instead of another skill. The more marks it has gathered, the bigger
  the die (the same [ladder](skills.md#improving-a-skill) as your other skills). A weapon or style you have an [affinity](skills.md#affinity) for grows faster.

As with every skill, the higher the value, the less its marks count for in a roll (see
[why a high skill grows slowly](skills.md#why-a-high-skill-grows-slowly)). Missile
weapons count for more than weapons up close: a shot is slower than a blow. The caster styles,
trained by casting, count for more again (the Caster row). You start every skill with no marks.

{{#include generated/weapon-marks.md}}

> **Example: a warrior's long blades.** A [warrior](class-warrior.md) has
> [long blades](weapon-skills.md#weapon-skill-long-blades) at 55 and has gathered 200 marks in
> them since their last roll.
>
> - **A hit:** against a foe of level 5 or more it earns 3 marks. Melee marks
>   count at 25%: the hit is a 75% chance of one more mark.
> - **Their affinity:** a warrior has +3, a human's +1 for every skill: +4 in all.
> - **Their level's roll:** with that affinity, every 29 points of value halve the marks. At 55,
>   their 200 marks count as 54. That is past the ladder's 50, so the ladder gives `3d3`, 3 to 9.
> - **A second roll:** the first spent half of their marks, so 100 are left. After the smallest
>   roll, another at 58 rolls `2d4`.

## Armour skills

How well you wear armour is a skill too. Every piece of armour is **light** or **heavy**, and
each kind has its skill: **Light armour** and **Heavy armour**. They have values, marks, and
[skill rolls](skills.md#improving-a-skill) like the weapon skills, and you can spend your level's
rolls on them.

- **Every attack aimed at you** teaches the skill of each kind of armour you wear: a blow, a shot,
  a throw, or a spell that rolls to hit. It earns 1 mark, and 2 more if it hits you, weighed by
  the attacker's [level](experience.md#levels) just as your own attacks are. Two heavy pieces
  teach Heavy armour only once per attack.
- **Every spell with a gesture** you cast in armour teaches the skill of each kind of piece that
  [hinders](spellcasting.md#armour-and-gestures) it: 1 mark, weighed as if the spell's
  [difficulty](magic.md#spell-difficulty) less 8 were the opponent's level. A spell of
  words alone teaches nothing. A spell that fizzles still teaches.

A value raises the **Dexterity cap** of every piece of that kind you wear: the most your
[Dexterity](stats.md#stat-dexterity) may add to your [Defence](combat.md#defence) in it. It
also adds **Protection** while your body armour is of that kind, and takes a percent off the
casting [hindrance](spellcasting.md#armour-and-gestures) of every piece of that kind: Light armour
all of it at 100, Heavy armour half. The
[warrior](class-warrior.md), [paladin](class-paladin.md), [ranger](class-ranger.md), and
[thief](class-thief.md) start with some.

{{#include generated/armour-skills.md}}

## Target dummies

The [Weyfarers' Gilde](guild.md#the-yard) keeps a yard of training dummies in Cēaptūn, straw men
on posts that never fight back. Walk into one to strike it, or [shoot](ranged.md#shooting-and-throwing)
or throw at it. A dummy never moves, is never hurt, and never dies, so it gives no
[experience](experience.md), loot, or [quest](quests.md) credit, and the townsfolk do not mind
you beating it. It is never [unaware](sneak-attacks.md#unaware), and no attack on it is a [sneak attack](sneak-attacks.md).

A dummy teaches only the weapon skill and [fighting style](fighting-styles.md) of the attack,
never a [stat](stats.md#raising-your-stats), and slowly: half the marks a level-1 opponent would give, rounded
(2 for a hit at 0). It teaches blows, shield bashes, kicks, and throws up to
**20**, and shots with a bow, crossbow, or sling (and their style) up to **40**. Once a skill
has that value, your first hit with it on the dummy tells you "You have learned all the dummy
can teach you.", and it learns nothing more there. There is no daily limit: the time it takes is the price.

Missiles shot or thrown at a dummy stop there, hit or miss. One in four (25 %) is ruined; the
rest drop on a free cell beside the dummy, to be picked up again. A missile that never breaks is
never ruined.

{{#include generated/target-dummies.md}}

## What a value gives

Each skill has its own benefits, which apply while you fight with it. The tables below give them
at every 10 of value. Between two rows a benefit grows in a straight line, rounded down: great
blades give +9 damage at 90 and +12 at 100, so +10 at 94. A benefit that rises by one from row
to row changes only at the row, so long blades at 37 hit as well as at 30. Anything past 100
gives what 100 gives.

- **[To hit](combat.md#hitting)** and **[Damage](combat.md#damage)** add to every attack with the skill. Damage is added to every roll
  of the dice, so a critical gets it twice or more.
- **[Critical range](combat.md#criticals)** widens the rolls that threaten a critical. A dagger that threatens on 20 to
  24 threatens on 19 to 24 at one wider (see [Criticals](combat.md#criticals)).
- **Time** takes that much off the time of each attack. It adds to your style's and the rest
  (see [Damage](combat.md#damage)). **Reload time** takes
  that much off reloading a [crossbow](weapon-skills.md#weapon-skill-crossbows).
- **[Parry](combat.md#defence)** adds to the Parry part of your [Defence](combat.md#defence) while you wield a weapon of the skill.
- **[Shield](combat.md#defence)** adds to the Shield part of your Defence while you hold a shield.
- **Sneak attack** adds that many rolls to a [sneak attack](sneak-attacks.md#growing-the-multiplier)
  made with the skill. Daggers have it at 30 and 80, short blades at 60. A thrown dagger
  is a throw, so it gets none.

Untrained (0) gives nothing. Up to 50 the benefits grow slowly. From 60 to 100 they grow much
faster, above all in damage, with a wider critical range and more Parry. To hit rises only a
little more. Time is the exception: it grows evenly, by the same for every point, so daggers
take 7% off at 50 and 15% at 100. 100 is mastery.

{{#include generated/weapon-benefits.md}}

## What a value teaches

A value can also **teach an ability**. You are told so as it rises ("You feel more skilled with
long blades. You have learned the deep cut."). The Skills page (`A`) then lists it under the skill
that taught it.

Most of these **fire by themselves**. They cost nothing, take no time, and work whenever you fight
with a weapon of the skill, so they are on the Skills page and not in the [abilities menu](abilities.md). An ability names
its skills: [Deep cut](weapon-skills.md#weapon-ability-deep-cut) belongs to any blade, at 50 in that blade's skill. Creatures with the
value have the abilities too, by the same rules: a spearman with spears at 50 braces against you as you
come.

**Active abilities** (marked *active* in the table) are used, not fired. You pick one from the
abilities menu, which names it after its skill ("Long blades: Vital strike"), and aim it as it asks: a direction for a blow, a place for a shot, nothing for a
sweep or Shield wall. It costs two things, and only once it goes ahead. A refused use, with nobody
to strike or nothing to shoot, costs nothing.

- **Stamina** (see [Combat](stances.md#stamina)). The menu shows it: "Spears: Lunge  3 stamina, in a direction".
- **Time**: the percentage in the table of the time the action normally takes you. For a blow
  with what you hold, that means your weapon's speed, your [style](fighting-styles.md), and your [stance](stances.md#stances) all count.
  The action may also be a shot or a wait. No active is instant. The game never shows this time.

The menu greys an active out while you are short of stamina ("you are short of breath"), or while
what you hold does not suit it ("your hands are not so held"). [Lunge](weapon-skills.md#weapon-ability-lunge) needs a spear or a staff in hand.
A style's actives need its grip: [Shield wall](fighting-styles.md#style-ability-shield-wall) needs a shield and a weapon, or two shields.

Each active is its own action. Three in three turns cost all three together, and the empty pool is
the price. With a pool of 12 that comes back a point every 12 seconds, a 5-point active comes at
best once every ten turns.

[Creatures](creatures.md) use actives too, from the same [stamina](resources.md#stamina): one that
has the skill value and holds the right weapon knows every active it teaches. You read which one it
uses: "The hobgoblin warlord uses mighty swing." In each of its turns in a fight, if at least one active
is ready and suits the moment, there is a 25% chance that it uses one instead of a plain attack, each
as likely as another:

- a blow, when you are in its reach (Lunge also from 2 cells away, in a straight line);
- a sweep, only with two or more foes beside it;
- Shield wall, only below half its hit points, with a foe beside it;
- a shot, only with no friend of its own on the line.

Creatures do not use [Wind step](fighting-styles.md#style-ability-wind-step).

- **[Lunge](weapon-skills.md#weapon-ability-lunge)** strikes the first foe within 2 cells in the direction. The cell between must be empty
  and passable (a closed [door](doors.md) blocks), and nothing on it is sprung. A foe struck across the empty
  cell brings no free blows (no [riposte](talents-body.md#talent-riposte), no [cleave](talents-body.md#talent-cleave)).
- **[Piercing shot](weapon-skills.md#weapon-ability-piercing-shot)**: a hit flies on along its line and attacks the next one there, whoever it
  is, once.
- **[Sunder](weapon-skills.md#weapon-ability-sunder)** and **[Gap shot](fighting-styles.md#style-ability-gap-shot)** ignore all [Protection](combat.md#protection). Against a foe with none, they cost the same
  and do nothing more (the game never tells you a foe's Protection).
- **[Shield wall](fighting-styles.md#style-ability-shield-wall)** ([Sword and Board](fighting-styles.md#style-sword-and-board) or [Two Shields](fighting-styles.md#style-two-shields)) leaves you [Walled](status-list.md#status-walled) for 5 turns. Your Shield gets +3 on
  top of the shield's own, and every attack you make takes a quarter longer. Walled and [Hasted](status-list.md#status-hasted)
  multiply.

{{#include generated/weapon-abilities.md}}

The [Early mastery](talents-fighting.md#talent-early-mastery) talent teaches every one of them 10 sooner. So do the talents that
make you fight as someone more practised ([Stylist](talents-fighting.md#talent-stylist)). A status these abilities leave,
such as [Bleeding](status-effects.md#bleeding) or [Staggered](status-list.md#status-staggered), is a [status effect](status-effects.md) like any other: a [staggered](status-list.md#status-staggered) foe's next
action takes half again as long. A brace and a point-blank shot are [free blows](stances.md#free-blows), so they bring
no free blows of their own.

## Where your skills come from

You start with some skills from your [race](races.md) and your [class](classes.md). A [warrior](class-warrior.md) knows [long blades](weapon-skills.md#weapon-skill-long-blades),
a [ranger](class-ranger.md) knows [bows](weapon-skills.md#weapon-skill-bows), and a [thief](class-thief.md) knows [daggers](weapon-skills.md#weapon-skill-daggers). Some starting values are dice (`1d11+9` is 10 to 20),
rolled when you start. A [berserker](class-berserker.md) has learned either [axes](weapon-skills.md#weapon-skill-axes) or great blades, and the dice decide
which. Your race's and your class's values add up.

Creatures have skills too: the [kobolds](creatures.md#creature-kobold) of the war band know their [spears](weapon-skills.md#weapon-skill-spears) and [bows](weapon-skills.md#weapon-skill-bows). They do not
get better (yet).

See also: [Fighting styles](fighting-styles.md), [Combat](combat.md), and [Abilities](abilities.md).
