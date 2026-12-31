# Experience and levelling up

Killing monsters earns **experience points** (XP), and enough of them make you a higher **level**.
Your level (`Lv`) is in the [status bar](the-screen.md#the-screen). The
[character screen](character.md) (`@`) shows it with your XP and the XP at which the next level
comes, like `XP  85 / 128`. Dying shows the level you had reached.

## When you level up

The game says "Welcome to level N." Some things come by themselves at once:

- more [hit points](hit-points.md#hit-points) (up to level 50) and more
  [mana](mana.md#how-much-mana-you-have) (up to level 60), as [Levelling up](#levelling-up) below
  says;
- a chance for each of your [stats](stats.md#raising-your-stats) to rise, by how much you have used
  it;
- whatever your [class](classes.md#levels)'s level table gives at that level: a class ability, a
  spell, or a talent it names. Your class's own page has the table.

Then the **level-up screen** opens by itself, and you make the level's choices in this order:

1. your **[skill rolls](skills.md#improving-a-skill)**, every level: two for everyone, more for
   some races and a high Intelligence, spent on the skills you are trained in;
2. a **free Sworn foe**, for a [dwarf](races.md#the-dwarves-oaths) at levels 10, 20, 30, 40, and
   50;
3. a **[talent](talents.md)**, every third level: 3, 6, 9, and so on.

The screen can't be closed until everything is chosen, and nothing can be saved for later. Your
[weapon skills](weapon-skills.md#raising-a-weapon-skill) are not part of it: they rise with use,
not with levels.

## Earning experience

You get XP for:

- the kills you make yourself: with your weapon up close, with a shot, or with something you throw
  (see [Combat](combat.md) and [Ranged combat](ranged.md));
- a [creature](creatures.md) that [bleeds](status-effects.md#bleeding) to death from a wound you
  gave it (see [Status effects](status-effects.md));
- [quests](quests.md) you complete.

A creature that dies to a [trap](traps.md#finding-traps) or to another creature, or to a wound
another creature gave it, gives you nothing. Neither does anything else, such as a kill you merely
watched.

Every kind of [creature](creatures.md) has a **level** and an **XP value**. A creature is worth
about 5 XP per level plus 10; the level curve is built on that. The vermin are worth less, and some
creatures are not meant to be fought. A few are set to pay more or less than that, and the table
then shows what a kill pays and how, `45 (30 × 150 %)`:

{{#include generated/experience-creatures.md}}

## Experience for something new

Meeting something new teaches you a little.

- The first time you kill a kind of creature yourself, it is worth its XP once more, however far
  below you it is ("You learn something of kobolds."). The dead of a kind, a zombie or a
  skeleton of it, are the same kind: after the first kobold, a kobold zombie is nothing new. So are
  the lesser, plain, greater, and elder [elementals](creature-bodies.md#elementals) of one element:
  only the first of them you kill teaches you.
- The first time you arrive on a level, or in a place of its own on the surface (a wizard's
  tower; a dungeon whose first cave is on the land counts from the first step under its rock), you
  gain 5 XP for each point of its
  [danger](dungeons.md#who-lives-there-and-how-many) ("You gain 10 experience for finding your way
  here."). How deep the level lies does not matter, only how dangerous it is. A safe place with no
  danger, such as a town or a crypt, pays nothing. In a [Pit](pits.md) the danger grows as you do,
  and so does what a new floor pays.
- The first time you learn a spell by reading its [grimoire](learning-spells.md#learning-a-spell), you gain 5 XP for each point of the spell's
  [difficulty](magic.md#spell-difficulty) above 8 (at least 5): 55 for a spell of difficulty 19,
  350 for one of 78. Spells a class gives you cost
  nothing and pay nothing; a failed reading pays nothing.

Only the first time counts. A second [kobold](creatures.md#creature-kobold), or a level you have
been on before, is worth nothing more.

{{#include generated/experience-discovery.md}}

## Fewer points for weak monsters

The further a monster is below you in level, the less its death is worth. A monster of your own
level gives its whole value. What counts is the monster's own level: a
[shopkeeper](shops.md#fighting-a-shopkeeper)'s rises with yours, and one that takes another shape
keeps its own.

- **Below you**, it gives its XP times one minus the difference in levels over a number that grows
  with your level (the table below). Once the monster is that many levels below you, it is
  **grey** and gives nothing. Any kill that is not grey gives at least 1 XP.
- **Above you**, each level it has over you adds 5% to its value, up to four levels (+20%).

{{#include generated/experience-zd.md}}

For a level 7 character (grey five levels down), a monster worth 100 XP at its own level gives:

{{#include generated/experience-scaling.md}}

So a [kobold shaman](creatures.md#creature-kobold-shaman) is worth less every level you gain:

{{#include generated/experience-example.md}}

## Levels

Every [class](classes.md) stops at level 60, its last. The road there is long.

Each level costs a number of kills of [creatures](creatures.md) of your own level: 26 for level 2,
about 110 a level by level 10, and more for every level after that, up to 243 for level 60. The
first levels come faster:

| Level | Share of the full price |
|---:|---:|
| 2 | 25 % (6 kills) |
| 3 | 30 % |
| 4 | 35 % |
| 5 | 40 % |
| 6 | 50 % |
| 7 | 60 % |
| 8 | 70 % |
| 9 | 80 % |
| 10 | 90 % |
| 11 | 95 % |
| 12 on | 100 % |

That is about 1,700 such kills to reach level 20, and 9,700 to reach level 60. Real counts run
higher, because weaker monsters are worth less and grey ones nothing. At your last level your XP
still counts, but buys nothing more. Gaining a level says "You feel more experienced." and "Welcome
to level N." One kill can bring several levels at once.

Your **[race](races.md)** changes how much XP every level needs; your [class](classes.md) does
not. Long-lived races need more, short-lived ones less: an [elf](races.md#race-elf) needs 140 % of
the XP below, and a [kobold](races.md#race-kobold) 75 %.
[Character creation](character.md) says "Levels come slowly." or "Levels come quickly." where it
matters:

{{#include generated/experience-factors.md}}

The XP needed for each level, for a character of 100 % (a [human](races.md#race-human),
say) and for the quickest and the slowest race. The table
also shows what each level grows (see [Levelling up](#levelling-up)):

{{#include generated/experience-levels.md}}

## Levelling up

**Hit points.** Each level up to 50 raises your maximum
**[hit points](hit-points.md#hit-points)**, and the hit points you have now, by half your
[race](races.md)'s hit points plus your [Toughness](stats.md#stat-toughness)'s share, at least 1.
From level 51 on, levels add no hit points, so hit point pools do not run away.

**Stats.** Each level gives every [stat](stats.md) a chance to rise, by what you have done with it
since (see [Stats](stats.md#raising-your-stats)).

**Mana.** Up to level 60, each level raises your **[mana](mana.md#how-much-mana-you-have)** by half your race's
mana plus what the best of your [Intelligence](stats.md#stat-intelligence),
[Willpower](stats.md#stat-willpower), and [Presence](stats.md#stat-presence) adds, if that comes to anything (see [Mana](mana.md)).

**Skill rolls.** Every level gives **[skill rolls](skills.md#improving-a-skill)**: two for everyone,
whatever the class, one more for a [human](races.md#race-human), and more for a high
[Intelligence](stats.md#stat-intelligence). You spend them on your trained [skills](skills.md), or on the
[spells you know](learning-spells.md#how-well-you-know-a-spell), before you do anything else. How much each roll adds depends on how much you have used the skill
since its last roll (see [Skills](skills.md#improving-a-skill)).

## How creatures rise

Most creatures stay at the level of their kind. A few rise as you do: your
[companion](companions.md#how-a-companion-grows) and your [familiar](familiars.md), every
[shopkeeper](shops.md#fighting-a-shopkeeper), and the [bands](encounters.md) you meet again and
again. A level gives them what it gives you, by the same rules:

- **[Hit points](hit-points.md#hit-points)**, up to level 50: half their
  [race](races.md)'s plus their [Toughness](stats.md#stat-toughness)'s share, at least 1. A beast has
  no race: it gets about an eighth of what its kind has beyond Toughness, and Toughness's share.
- **[Mana](mana.md#how-much-mana-you-have)**, up to level 60: half their race's plus what the best of
  their Intelligence, Willpower, and Presence adds. A beast's share is an eighth here too.
- **[Skill rolls](skills.md#improving-a-skill)**, as many as a level gives you: two, one more for a
  human, and more for a high [Intelligence](stats.md#stat-intelligence).

They choose nothing. Every roll goes to the [weapon skill](weapon-skills.md) they know best, until
it stands at 100, then to the next best, and last to their other [skills](skills.md). One who knows
no weapon practises its bite or claws, which count as [Unarmed](weapon-skills.md#weapon-skill-unarmed).
A roll counts as one with 25 [training marks](skills.md#improving-a-skill), and adds the average of
its dice. A level itself never raises their stats, and brings [talents](talents.md) only to those
with a [calling](creature-bodies.md#callings). They practise their calling's skills first.

See also: [Talents](talents.md) and [Skills](skills.md).
