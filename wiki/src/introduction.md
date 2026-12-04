# Ascmearc

Ascmearc is a turn-based roguelike played on a grid, in the spirit of the classic ASCII game
ADOM. Everything on screen is a glyph: creatures, terrain, and the menus too. The glyphs are drawn
on the GPU with colored light, real shadows, and gently animated terrain.

This wiki explains how the game works: the rules you play by and the facts of its world. It is
written for players, and it describes the game as it is today, which is an early build.

In this build you can walk and explore, [travel the overworld](overworld.md#travel), and watch
the [days](time.md#days), the [moon](sun.md#moonlight), and the
[weather](weather.md#how-the-weather-changes) change. You [hear](hearing.md) what you cannot
see. You [talk to the people](npcs.md#chatting) you meet. You pick up and carry
[objects](objects.md), [wear](equipment.md#what-fits-where) them, and
wield them.

[Creatures](creatures.md) go about their business, notice you, and fight each other and you.
Blows and arrows are rolled against your [Defence](combat.md#defence). They hurt, they kill, and
[death](hit-points.md#death) is final. Spells work the same way, whether a creature casts them or
you do; they cost [mana](mana.md#how-much-mana-you-have) (see [Magic](magic.md)). How well you fight depends on
your [stats](stats.md), your weapon, and your armour.

**The numbers here are exact.** The game keeps many numbers to itself and tells you in words
instead: a creature looks "badly wounded", you "feel more skilled", boots make you "move
faster". The wiki gives the real numbers, generated from the game's data so they cannot drift.
That includes your bonus [to hit](combat.md#hitting) and where it comes from, the stat
[modifiers](stats.md#modifiers), [speeds](turns.md#speed), [how loud](hearing.md#how-loud)
things are, what a [weapon skill's value](weapon-skills.md#raising-a-weapon-skill) gives, and every creature's stats,
attacks, and senses ([Creatures in numbers](creature-numbers.md)).

- **Play in your browser:** <https://ascmearc.com/> (needs a browser with WebGPU)
- **Download for Windows, macOS, and Linux:** <https://github.com/jannef/ascmearc/releases>
- **Build a version from source:** {{#include generated/install.md:install}} (details in the [README](https://github.com/jannef/ascmearc#install-a-specific-version-from-source))
- **Source and issues:** <https://github.com/jannef/ascmearc>

## Where to start

- **New to the game?** Read [Your first run](first-run.md). [How do I...?](how-do-i.md) links the
  answers to the questions players ask most.
- **Choosing a build?** [Your character](character.md), [Classes](classes.md), and
  [Talents](talents.md) are where to start.
- **Looking something up?** The sidebar is in the order you meet things in play, from making a
  character to the reference at the end, [How the world works](time.md).

## Starting a run

The game opens on the main menu. **New run** starts a new character in [the Ascmearc](ascmearc.md),
the world you play in. (See [Saving](saving.md) for the characters you keep.) You make your
character one step at a time: your [race](races.md), your [gender](character.md#gender), and your
[class](classes.md). A summary then shows your [age and birth sign](character.md#age-birthday-and-sign)
and the [stats](stats.md) you will start with (see [Your character](character.md)). You set out
with your [starting kit](starting-kit.md):

{{#include generated/scenarios.md}}

Tables in this wiki that list names, times, or numbers are generated from the game's own data, so
they match the version of the game this wiki was published with.

**The Ascmearc** is the first world. You come down into it through
**[Beorggeat](ascmearc.md#the-places)**, a pass in the mountains on its western edge. You came for
the ring of the last duke of the march. Crossing the pass back, with the ring or without it, ends
the run. The road runs east to
**Cēaptūn**, a market town an easy morning's walk away (see [The
Ascmearc](ascmearc.md)).

Apart from the land and its places, this wiki does not describe levels or walk you through them.
The game's world is still being built.

**Credits**, on the main menu, shows the game's licence and who and what it is built on: the
font, the music, and the open-source libraries.

See also: [Your first run](first-run.md), [How do I...?](how-do-i.md), and
[What's in the game](features.md).
