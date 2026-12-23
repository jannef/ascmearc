# Skills

Skills are what you have trained in: moving quietly, dodging out of harm's way, finding your way
through the wild. Your [race](races.md) and your [class](classes.md) train you in some of them when your character is made.
You are **untrained** in the rest. Some skills also let you do something new, such as stealing or
treating a wound; those uses are explained on [Using your skills](skill-uses.md).

- An untrained skill does not exist for you. It is not shown anywhere, and it gives you nothing.
  That is not the same as a skill at 0: a skill you are trained in at 0 is shown, and it can grow.
- A trained skill has a **value**, usually between 5 and 30 when you start. 100 is a master. The
  higher it stands, the slower it grows.
- `A` shows your **[Skills](the-screen.md#skills)** screen. It lists every skill you are trained in
  under the headings of [the tables below](#the-skills), with your [spells](learning-spells.md#how-well-you-know-a-spell) under their schools, then your
  [weapon skills](weapon-skills.md#seeing-your-skills), armour skills, and fighting styles, each with its value and a
  small meter (`━━──`) of how practised it is, which is how big its next roll will
  be (see [Improving a skill](#improving-a-skill)). Use the arrow keys to read what each skill is about. Looking takes no
  time. `A` on the [character screen](character.md) (`@`) opens it too, and the summary at the end of character
  creation lists the skills you will start with.

The game never shows in numbers what a skill does for you. You see the value and feel the
difference. This page gives the rules, with the exact numbers.

## The skills

Skills come in three sorts:

- **Passive** skills work by themselves, all the time.
- Some are used as **actions**: [searching](searching.md#how-to-search), [picking a lock](doors.md#picking-locks), [binding a wound](skill-uses.md#treating-yourself).
- Some are **checked by rules** when something calls for them, such as [athletics](skills.md#skill-athletics) when you [kick a door](doors.md#kicking-a-door-open).

Skills used as actions appear in the [abilities menu](abilities.md) once you are trained in them. Their
names there:

- [Disable device](skills.md#skill-disable-device): **[Disarm a trap](abilities.md#ability-disarm)** and **[Rig a trap](abilities.md#ability-rig)** (see [Rigging traps](traps.md#rigging-traps))
- [Open lock](skills.md#skill-open-lock): **[Pick lock](abilities.md#ability-pick-lock)**
- [Steal](skills.md#skill-steal): **[Steal](abilities.md#ability-steal)**
- [Heal](skills.md#skill-heal): **[Heal](abilities.md#ability-heal)**
- [Decipher script](skills.md#skill-decipher-script): **[Decipher](abilities.md#ability-decipher)** (see [Deciphering a scroll unread](scrolls.md#deciphering-a-scroll-unread))
- [Survival](skills.md#skill-survival), though it is a passive skill: **[Forage](abilities.md#ability-forage)**
- [Jewelcraft](skills.md#skill-jewelcraft): **[Jewelcraft…](abilities.md#ability-jewelcraft)**, its [profession](skill-uses.md#professions)'s recipes (Cut and Set, see [Gem cutting](gem-cutting.md); rings and amulets, see [Making jewellery](jewellery.md))
- [Metalcraft](skills.md#skill-metalcraft): **[Metalcraft…](abilities.md#ability-metalcraft)**, its profession's recipes (Temper among them)
- [Woodcraft](skills.md#skill-woodcraft): **[Woodcraft…](abilities.md#ability-woodcraft)**, its profession's recipes (arrows, bolts, sling stones, and Whittle among them), and **[Wedge a door](abilities.md#ability-wedge)** for those
  trained in it (see [Wedging a door](doors.md#wedging-a-door))

The tables follow the headings of the Skills screen. The headings only sort the list: a skill
grows the same wherever it stands. On the screen the eight schools stand under Spellcraft, and each
spell under its school. If you are not trained in Spellcraft or in the school, it stays there as a
dim line you cannot pick.

{{#include generated/skills.md}}

Benefits marked **trained only** are given only to those trained in the skill. If you are
untrained you cannot try, and a magic item that raises the skill (see [Magic items](magic-items.md)) does not
change that. Everything else a skill gives, a magic item gives even to the untrained, as if the skill
were trained at the item's bonus.

## A skill at work

A passive skill helps more the higher it is, and a skill used as an action works more often.
What each one gives, skill by skill, with its exact numbers from 0 to 200, is on
[What skills give](skill-benefits.md). Stealth, Spot, and Listen make four numbers that talents
add to: [Hide, Quiet, Notice, and Listen](skill-uses.md#hide-quiet-notice-listen). Here is one
of the skills at work.

> **Example: a thief disarms an arrow trap.** A thief with Dexterity 14 and
> [Disable device](skills.md#skill-disable-device) 25 tries to
> [disarm](traps.md#disarming-traps) an [arrow trap](traps.md#trap-arrow) of difficulty 14 (it
> is harder on deeper dungeon floors).
>
> - **What they add:** +2 for Dexterity 14 ([modifiers](stats.md#modifiers)), and +2 from
>   Disable device: its points grow evenly from +0 at 0 to +8 at 100, so 25 gives
>   8 × 25 ÷ 100 = 2. In all, **+4**.
> - **What the dice must reach:** 14 − 4 = **10**: 108 of the 144 rolls, **75%**.
> - **Setting it off:** falling short by 5 or more (a total of 9 or less, so dice of 5 or less)
>   sets the trap off at them: 10 rolls in 144, **6.9%**.
> - At Disable device 100 they add +10 and the dice need 4: only 3 rolls in 144 fail (2.1%), and
>   none sets the trap off.

## Which skills you start with

Each [race](races.md) trains one or two skills. Each [class](classes.md) trains a handful: a few of them well (`2d6+10`), the
rest a little (`2d4+4`). A skill both your race and your class train adds the two. [Humans](races.md#race-human) train no skill of
their own, but they put extra work into one of their class's skills, picked at random. Every
[commoner](class-commoner.md) learned one trade growing up: one of the [professions](crafting.md), picked at
random, which they always start with. The dice are
rolled when your character is made, after your [stats](character.md#how-your-stats-add-up), so they never change a [stat](stats.md).

Each class also has a few skills its members **may** start with. Each has the chance in the last
column, then its dice, rolled once when your character is made. So two characters of the same
class can begin with different skills. The game shows only the skills you have, never the chances.

Your race's skill and the human's extra class skill add to one of these as to any other. A race may have such a skill too: a
[half-elf](races.md#race-half-elf) may start with [Bluff](skills.md#skill-bluff), whatever the class
(rolled after the class's own).

{{#include generated/skill-grants.md}}

A skill you never started with can still be learnt for gold, from a teacher
([Training](npcs.md#services)): [Alberich](npcs.md#alberich) in Fyrdelf teaches
[Mining](skills.md#skill-mining), and [Eadric the smith](npcs.md#eadric-the-smith) in Cēaptūn
[Metalcraft](skills.md#skill-metalcraft).

Some [creatures](creatures.md) are trained in skills too: deer listen well, and the [kobold shaman](creatures.md#creature-kobold-shaman) knows something of
[spells](magic.md#the-spells). You never see a creature's skills in the game. They are on
[Creatures in numbers](creature-numbers.md#stats-and-skills).

## Improving a skill

In short: **using a skill builds up practice, and each new level turns that practice into points.**

**Training marks.** Each time you use a skill in a way that matters, it may earn **training
marks**. How many is in the table of skills above, in percent of a mark: at 25% one use in four
earns a mark, at 300% every use earns three. Skills you use all the time, such as
[balance](skills.md#skill-balance), earn marks rarely, and what you do now and then earns several
at once.

- **[Stealth](skills.md#skill-stealth)**: a step of yours that a [creature](creatures.md) nearby fails to [hear](hearing.md#the-hearing-check).
- **[Listen](skills.md#skill-listen)**: [hearing](hearing.md) something new, and every turn spent [listening at a door](hearing.md#listening-at-a-door).
- **[Dodging](skills.md#skill-dodging)**: dodging an attack ("You dodge the kobold's spear."), or stepping past a [trap](traps.md#finding-traps) you know
  of ("You deftly avoid the arrow trap."). It counts as a dodge only when your Dexterity or
  Dodge is why the blow missed (see [why an attack missed](combat.md#why-an-attack-missed)). A blow that would have missed
  anyone, or one your armour or shield stopped, is no dodge.
- **Balance**: doing anything but waiting while your load slows you down, a step onto rough
  ground that slows you (bush, reeds, rubble, ice; not water), and an action taken while
  [staggered](status-list.md#status-staggered).
- **[Survival](skills.md#skill-survival)**: a journey on the [overworld](overworld.md#travel).
- **[Herbalism](skills.md#skill-herbalism)**: a forage that runs its time, and every
  [gather](herbs.md#gathering) that runs its time.
- **[Mining](skills.md#skill-mining)**: every wall you dig through.
- **[Swim](skills.md#skill-swim)**: a step wading through [water](terrain.md#water) or [marsh](terrain.md#terrain-marsh) now and then, every [plunge through the ice](temperature.md#falling-in), and
  the checks in [deep water](terrain.md#deep-water) (one every turn you spend there), made or not.
- **[Steal](skills.md#skill-steal)**: every attempt to steal, whatever comes of it.
- **[Bluff](skills.md#skill-bluff)**: one [feint](skill-uses.md#feinting) in four, one
  [voice thrown](hearing.md#throwing-your-voice) in two, and every try at [talking your way past](encounters.md#talking-past) a party, whatever comes of
  them.
- **[Open lock](skills.md#skill-open-lock)**: a try at picking a lock, whether it works or not.
- **[Heal](skills.md#skill-heal)**: a try at treating yourself, whether it works or not.

Only skills you are trained in earn marks, and everyone earns them alike. Marks gather until a roll on the
skill spends them, up to 255; a skill with 255 earns no more until a roll spends some. Marks
alone never raise a skill: only a skill roll you spend on it does. The
Skills screen's meter shows how practised a skill is (the step its marks have reached on
the ladder below, as they count at its value), never the marks.

**Skill rolls.** Every level gives you a number of **skill rolls** (see [Experience](experience.md)). You spend each
one on a trained skill of your choice, before you do anything else. Nothing stops you putting every
roll into one skill. A spell you know grows the same way, and a roll may go to it too (see
[How well you know a spell](learning-spells.md#how-well-you-know-a-spell)).

A roll throws the die the skill's marks have reached on the ladder, adds it to the skill, and
spends half of the skill's marks (rounded up). So a second roll on the same skill that level is
smaller. No skill goes past 255. The game says "Your stealth improves."

[Weapon skills](weapon-skills.md#raising-a-weapon-skill) and fighting styles grow by these same
rolls, on the same ladder: you may spend a level's roll on one you have.

### Why a high skill grows slowly

The higher a skill stands, the less its marks count for: **every 25 points of its value halve
them**. At 25, 100 marks count as 50. At 50 they count as 25. What they count as chooses the die.

A part of a mark counts as a whole one, so any practice is worth something. Only a skill with no
marks at all adds exactly 1. Every skill, weapon skill, fighting style, and spell follows this one
rule.

### Affinity

Some characters learn a skill more easily than others. Your **affinity** for it says how much. Each
point of affinity adds a point to the 25, and each point below zero takes one off. At +5, only
every 30 points of value halve the marks. So a skill you have an affinity for goes on growing by
big rolls to a higher value, and one you are bad at slows down early.

Your affinity adds up from:

- your [class](classes.md#affinities);
- your [race](races.md#affinities), with the half-elf's +1 for [Spot](#skill-spot);
- your [birth sign](horoscope.md#skills-of-the-signs), the animal and the element;
- a craftsperson's [trade](talents-origins.md#crafts-a-craftspersons-trades), +2 for its skill.

The sum is never counted as more than +6 or less than −4. A [spell](learning-spells.md#how-well-you-know-a-spell)
has the affinity of its [school's skill](schools.md#school-skills). An affinity trains nothing by
itself: it does nothing for a skill you do not have.

The table shows what 100 marks count as.

{{#include generated/skill-halving.md}}

So put a level's rolls on several skills: a roll spends half of the skill's marks, and the next one
on the same skill mostly throws a smaller die.

> **Example: a thief's stealth.** A [thief](class-thief.md) has
> [Stealth](skills.md#skill-stealth) at 40 and 140 marks in it.
>
> - A thief's affinity for it is +4, and every human's +1: a human thief's makes +5.
> - With that, every 30 points halve the marks. At 40, their 140 marks count as 56, and the ladder
>   gives `3d3`, 3 to 9. Without any affinity they would count as 47, for `2d4`.
> - The roll spends 70 marks and leaves 70. After the smallest roll, a second one at 43 rolls `2d4`.

The level-up screen shows these numbers before you choose. It lists the same rows as the
Skills screen, in the same order, but not a spell that stands at 255. Beside each it shows the dice a roll on it
adds (`1d3`, `2d4`, or a bare `+1` when it has no marks). For the selected skill it explains how
they came about (`Rolls 1d5: its 70 marks count as 20 at this value. Affinity +3 (class +2, race
+1).`), with a
line saying where your rolls come from (`3 skill rolls a level: base 2, race 1`). The roll itself
is thrown only when you choose.

{{#include generated/skill-ladder.md}}

How many rolls a level gives: two for everyone, whatever the class, plus your race's, plus your [Intelligence](stats.md#stat-intelligence)'s.

{{#include generated/skill-rolls.md}}

Only you train, for now. Creatures keep the skills they have. Your skills and their marks are saved
with your run.

See also: [What skills give](skill-benefits.md), [Using your skills](skill-uses.md), and
[Weapon skills](weapon-skills.md).
