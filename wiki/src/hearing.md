# Hearing

You hear things you cannot see: footsteps in the dark, a door closing behind a wall. The [creatures](creatures.md)
around you hear too.

## What makes noise

- **Footsteps.** Every step makes noise, yours and the creatures'. Some [creatures](creatures.md)
  are heavier on their feet than others, and some, such as [bats](creatures.md#creature-bat), which
  fly, make no sound at all. A heavy load makes steps louder: a quarter louder when burdened, half
  again as loud when strained (see [Burden](burden.md)).
- **[Doors](doors.md).** Opening a door makes noise, and closing one is louder still. Kicking a
  door is louder than either. The bang comes from the door itself and is heard on both sides,
  whether the door holds or breaks (see [Doors](doors.md)).
- **Stealth.** The [stealth](skill-benefits.md) skill does not make your steps any quieter.
  It makes them harder to hear: it counts against everyone's [hearing
  check](#the-hearing-check) for your footsteps and the doors you open and close. Your attacks
  are as loud as ever. Talents work the same way: [Light step](talents-body.md#talent-light-step),
  [Skulk](class-thief.md#talent-skulk), and [Silent tread](class-thief.md#talent-silent-tread) make your steps and doors harder to hear,
  and [Heavy-footed](horoscope.md#talent-heavy-footed) easier (see
  [Hide, Quiet, Notice, Listen](skill-uses.md#hide-quiet-notice-listen)).
- **Fighting.** Attacks are noisy. You may hear fighting, a
  [bowstring](ranged.md#shooting-and-throwing), or chanting (a [spell](magic.md#the-spells)) where
  you cannot see it. A [throw](ranged.md#shooting-and-throwing) sounds like fighting, but quieter.
  See [Creatures](creatures.md).
- **[Digging](digging.md#digging).** Digging into a wall is loud, louder than fighting (see
  [Digging and walls](digging.md)).
- **[Traps](traps.md).** Some traps are loud when they go off. An [alarm](traps.md#trap-alarm)'s
  bell carries farther than anything. A [fireball](traps.md#trap-fireball) explodes,
  [lightning](traps.md#trap-lightning-bolt) cracks like thunder, and an [arrow
  trap](traps.md#trap-arrow) twangs like a bowstring ("You hear an explosion to the west."). See
  [Traps](traps.md).
- **[Flasks](potions.md#flasks).** A thrown potion shatters with a crash of glass where it
  breaks, as loud as a throw.
- **[Voices](npcs.md#muttering).** People muttering to themselves can be heard a few cells away.
  If you hear one you cannot see, you hear a voice, and its words unless it was faint: "You hear a voice to the
  north: "Weeds. Always the weeds."" See [People and talk](npcs.md#muttering).
- **Songs.** A [bard](class-bard.md)'s song ([inspire](abilities.md#ability-inspire), the
  [lullaby](abilities.md#ability-lullaby)) is sung aloud, a voice louder than muttering, heard where
  the bard stands. Creatures that hear it and cannot see the singer come to look.
  [Stealth](skill-benefits.md) does not quiet it.
- **A cackle.** A [cackle](abilities.md#ability-cackle), a [witch](class-witch.md)'s favourite, is
  a voice louder than muttering (60), heard where the cackler stands. Those who hear it come to look. Stealth does
  not quiet it either.

How loud a step is also depends on what you step onto. Wading through [water](terrain.md#water)
splashes, and crashing through [bushes](terrain.md#terrain-bush) or over loose
[rubble](terrain.md#terrain-rubble) is loud. [Grass](terrain.md#terrain-grass),
[flowers](terrain.md#terrain-flowers), the [forest floor](terrain.md#terrain-forest-floor), a [dirt
road](terrain.md#terrain-dirt-road), and [dust](terrain.md#terrain-dusty-floor) soften your steps.
Steps on anything not listed here, such as stone floor, [flagstones](terrain.md#terrain-flagstones),
and [stairs](terrain.md#stairs), sound normal (100%). A step's loudness is the walker's footsteps
times the terrain's share, rounded down:

{{#include generated/footsteps.md}}

Where a noise is made matters too. Everything is twice as loud in an [echoing
hall](special-rooms.md#room-echoing), and much quieter in a [hushed
chamber](special-rooms.md#room-hushed) (see [Special rooms](special-rooms.md)).

The [overworld](overworld.md#travel) is silent: its steps are journeys, not footsteps.

### How loud

The game only ever tells you that a sound is faint, clear, or loud. Behind that, every noise has
a **loudness** where it is made. The table says how far each one carries in the open: as far as
any loudness is left.

A load makes your footsteps louder (above, and [Burden](burden.md)), and a special room
multiplies everything made in it. Creatures' footsteps and Listen are on [Creatures in numbers](creature-numbers.md#pace-senses-and-size).

{{#include generated/noises.md}}

## How sound travels

A sound spreads out from where it was made and grows fainter with every cell it travels. It goes
around corners through open space, but never through [walls](terrain.md#walls) or solid rock. A
**closed [door](doors.md) muffles** it heavily, so through a closed door you only hear what happens
close behind it. An open door lets sound through freely.

Sound takes the easiest way, so a noise behind a long wall may still reach you around its end. The
exact numbers:

{{#include generated/sound-travel.md}}

What muffles sound:

{{#include generated/muffling.md}}

## The hearing check

Hearing works the same way as [being noticed](skill-uses.md#being-noticed), for you and for
every creature. When a sound reaches someone who does not see who made it, they roll 2d12, add
their [Willpower](stats.md#stat-willpower) [modifier](stats.md#modifiers) and their **Listen**,
and hear it if they reach the number needed. Nothing is automatic: a faint step may be heard and
a loud one missed. Someone who sees who made the sound simply hears it.

Your **Listen** is what your [Listen](skills.md#skill-listen) skill gives, plus your ears (+1
for you; each creature type has its own), plus talents: [Keen ears](talents-exploring.md#talent-keen-ears) and
[Tracker](class-ranger.md#talent-tracker). The sound's side is called its passive. The mover's
**Quiet**, what their [Stealth](skills.md#skill-stealth) gives plus talents such as
[Light step](talents-body.md#talent-light-step), counts on steps and doors only.
Distance counts the cells the sound travelled, so a closed door's muffling counts as 3 more
cells:

{{#include generated/hearing-check.md}}

How much the roll beats the number decides how well the sound is placed. Of the cells the stage
allows, the listener picks one at random that sound passes. It never picks its own cell, or a
cell where it sees someone standing. A cell that only looks empty can still be picked. So a loud
sound is placed exactly, and a faint one only roughly.

> **Example: a goblin hears a step.** An untrained fighter steps 3 cells from a goblin. Their
> passive is 0 for Dexterity, 0 for Stealth, 0 for the distance, and 0 for a step's loudness of
> 60. The goblin, with Willpower 8 (a −1 modifier) and ears of 0, must roll 4 + 0 + 1 = 5 or more
> on 2d12: 138 of the 144 rolls, so it hears the step **95.8%** of the time. It places it exactly
> on a 15 or more: 55 rolls, **38.2%**.

The chance a step is heard, and in brackets heard loud, straight across open floor:

{{#include generated/hearing-chances.md}}

## What you hear

You only notice sounds whose source you cannot see. If you see the creature walking, you see
what happens, and there is nothing more to hear. So hearing tells you about [creatures](creatures.md) in the dark,
around corners, and behind [doors](doors.md).

A sound you hear shows on the map as a faint dotted ring, `◌`, until your next turn:

- It marks the cell your [hearing check](#the-hearing-check) placed it on: exactly for a loud
  sound, one of the cells beside it for a clear one, one of the cells around it for a faint one.
  That cell may be one you can see that looks empty.
- Fainter sounds have fainter markers.
- It never tells you what made the sound.
- With glyph animation on, a ring ripples out of the marker when you hear it. With reduced
  effects the marker is simply still; it never disappears, because it is information.

[Look mode](controls-prompts.md#look-mode) (`l`) describes a marker: "You hear footsteps here.", "You faintly hear
footsteps here.", or "You hear footsteps here, where you remember a stone floor."

## Messages

New sounds are written to the [message line](the-screen.md#messages), with the direction they came from:

```
You hear footsteps to the north-east.
You faintly hear a door close to the west.
```

Only news gets a message. A sound is not news if you heard the same kind of sound near the same
place within the last 10 turns, allowing for whatever made it to have moved a couple of cells each
turn. So a creature walking back and forth behind a door is reported once each time it comes
back into earshot, not on every step.

## Listening at a door

Anyone trained in [Listen](skills.md#skill-listen) can stop at a closed [door](doors.md) next to
them and listen. Choose **Listen at a door** in the [abilities](abilities.md) menu, then a
direction. It takes a turn, as waiting does.

For that turn, your [hearing check](#the-hearing-check) for a sound that comes to you through
that door gets 1 more, on top of your Listen. Every sound you hear
that turn is told, new or not, with its marker on the map as usual. If there is none, you are told
you hear nothing beyond the door. Listening always earns a training mark in Listen, whatever you
hear.

## Resting

A new sound stops a [rest](resting.md), or any other long work such as crafting, unless it is a
calm one: footsteps, a door opening or closing, a heartbeat, or a voice. Those are written to the
message line and you work on, whoever made them, so a busy town does not keep you from your work.
Fighting, a scream, banging, an explosion, and every other sound stop you. A sound you already
know about, such as fighting you have been hearing for a few turns, does not.

## Creatures hear you

Your footsteps, the [doors](doors.md) you open and close, and your [attacks](combat.md#hitting)
reach the creatures around you by the same rules, and each makes the same check. A creature with
enemies that hears something it cannot see goes to have a look at the cell it placed it on.

Creatures pay no heed to the quiet sounds of their own side. An awake creature ignores the
footsteps, doors, and voices of creatures that are not its enemies, so a cave's band does not go
chasing its own steps. It still comes to their fighting and cries, and it hears every sound you
make. A sleeper hears everything.

Once beside that cell, it swings at it, whether or not anyone is there. If you stand on it, the
blow is aimed at you, at −4 to hit if you are
[invisible](creature-tricks.md#when-you-are-invisible). If no one is there, it swings at empty air.
That takes it as long as a blow, makes as much noise as a blow (which may wake or draw others),
and it is done with that cell: unless it hears something new, it goes back to where it came from.

On its way, a creature does not walk around someone it cannot see. If it steps into you, it bumps
into you: it loses the step, you both notice each other, and it knows exactly where you are, so
its next move is a swing at you. "Something bumps into you."

A sleeper in a [teeming den](special-rooms.md) wakes only when it hears a sound loud. Every step of
yours a creature fails to hear trains your Stealth. Walk softly, and mind the doors. See
[Creatures](creatures.md).

## Throwing your voice

You can make a voice sound somewhere else, if you are trained in [Bluff](skills.md#skill-bluff).
[Throw your voice](abilities.md) in the [abilities
menu](abilities.md#the-abilities-menu) (`a`) aims a cursor, as a shot does. The place must be one
you see, not a wall, and at most 6 cells away (the same disc as missile ranges).

The voice is made there, as loud as someone [muttering](npcs.md#muttering) to themselves (loudness
50; a sound loses 10 a cell, 14 diagonally). It spreads from there by the rules above, and nothing
is heard where you stand. Every creature it reaches hears it. One with enemies that cannot see that
spot goes to have a look, as at any noise, so throw it past a corner to draw a guard away from
where you want to go. One that can see the spot sees nothing there and stays.

You made the voice, so you do not hear it, but the map marks where it sounded with the same dotted
ring until your next turn. It takes a [normal action](turns.md#what-actions-cost) (6 seconds at a
normal pace). It is refused, taking no time, on yourself, out of reach, at a place you do not see,
and on the [overworld](overworld.md#travel), which is silent.

See also: [What skills give](skill-benefits.md), [How creatures behave](creature-behaviour.md), and
[Sight and memory](sight.md).
