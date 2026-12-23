# Prompts, looking, and aiming

## Prompts

Some commands ask a question on the [message line](the-screen.md#messages) before they act:

- [Kicking](doors.md#kicking-a-door-open) asks `In which direction? (Esc to cancel)`, and so do opening or
  closing a [door](doors.md) and
  [stealing](abilities.md#ability-steal) when more than one thing beside you could be meant (see
  [Something beside you](#something-beside-you)).
- [Digging](digging.md), with more than one wall beside you to dig, asks `Dig in which direction?
  (Esc to cancel)` (see [Digging and walls](digging.md)).
- [Chatting](npcs.md#chatting) when several creatures are near asks `Talk in which direction? (Esc
  to cancel)` (see [People and talk](npcs.md)).
- [Disarming a trap](traps.md#disarming-traps), with more than one known trap beside you, asks
  `Disarm in which direction? (Esc to cancel)`
  (see [Traps](traps.md#disarming-traps)).
- [Resting](resting.md#how-resting-works) asks how long (see [Resting](resting.md)).

Answer with a direction or the key shown, or press `Esc` to cancel. Pressing any other command also
cancels the prompt. The [rest prompt's](resting.md#how-resting-works) keys (`h`, `d`, `n`) are its
own and fixed: in play `d` still drops.

A few things ask first, in a small window over the map: quitting, stepping onto a trap you know
(see [Traps](traps.md)), leaving a [shop](shops.md) owing money, and dropping something a shop
would buy (see [Shops](shops.md)). The window lists its answers, each with the keys that choose it.
`y` picks the yes answer, `n` the no answer, and `Esc` the one that backs out. You can also move
with the arrow keys and press `Enter`. The safe answer is selected at first, so pressing `Enter`
alone never does something you might regret. The yes and no keys are their own: you can rebind
them without touching any key of play.

## The go menu

`.` (or the numpad's decimal key) opens the go menu on the message line: `Go: a direction, < >,
[Tab] places, [l]ook`. It takes no time until you set off.

- A movement key [runs](turns.md#running) that way.
- `>` or `<` [runs to the nearest stairs](turns.md#running-to-the-stairs) down or up.
- `Tab` picks the nearest [place you know](turns.md#going-to-a-place), and again the next one;
  `Shift`+`Tab` picks the one before. A [panel](#look-mode) beside it says what is there, and dots on
  the map show the way. `Enter` walks there.
- `l` goes on to [look mode](#look-mode), with the cursor on the place you picked, or on you.
- `Esc` cancels.

These keys are fixed. If you have given `l` to a movement key, it runs that way here too.

## Something beside you

A command or [ability](abilities.md) that works on something next to you looks around you first:

- With **nothing** beside you to use it on, it does nothing and tells you so at once, taking no
  time. No prompt opens.
- With **one** thing, it acts on that at once, without asking.
- With **two or more**, it asks which way, as above.

Only what you know counts: a door or chest you see or remember, a trap you know of, a creature you
can see. What each one looks for:

| Command or ability | What it works on beside you |
|---|---|
| Open | a closed [door](doors.md) or a shut [chest](chests.md) |
| Close | an open door with nothing standing in it |
| [Chat](npcs.md#chatting) | any creature |
| Use tool, with a [digging](digging.md) tool ready | a wall you can dig through |
| [Disarm a trap](abilities.md#ability-disarm) | a trap you know of |
| [Pick lock](abilities.md#ability-pick-lock) | a closed door or a shut chest (unless you can see the chest is not locked) |
| [Listen at a door](abilities.md#ability-listen) | a closed door |
| [Wedge a door](abilities.md#ability-wedge) | a closed door not wedged already |
| [Steal](abilities.md#ability-steal) | a creature that is not hostile |
| [Tame](abilities.md#ability-tame) | a beast that can be tamed and is no ally |
| [Gather](abilities.md#ability-gather) | the glowing fungus |
| [Smite](abilities.md#ability-smite) and other class blows, weapon blows aimed in a direction | a hostile creature (a lunge reaches one two paces off) |

[Kicking](doors.md#kicking-a-door-open) always asks: you may kick any way you like.

## Look mode

`l` puts a cursor on the map, on you, and a small panel beside it tells what you know about the cell
under it. The movement keys move it a cell at a time. `Tab` jumps to the next thing worth a look, and
`Shift`+`Tab` to the one before: first the [creatures](creatures.md) you see, the nearest first, then
the [places you know](turns.md#going-to-a-place).

The panel tells:

- What you see there. For a creature: "hostile" if it is
  [hostile](creatures.md#factions) to you, how hurt it looks (unhurt, lightly wounded, wounded,
  badly wounded, or nearly dead; see [Combat](combat.md)), whether it
  [bleeds](status-effects.md#bleeding) (see [Status effects](status-effects.md)), and what it
  [wields and wears](equipment.md#what-fits-where). Then the [objects](objects.md) lying there and
  the [terrain](terrain.md): "A giant rat (hostile, unhurt), on stone floor." or "A kobold
  (hostile, badly wounded, bleeding), wielding a spear, on stone floor." A wall you have started
  digging into is "partly dug".
- A [trap](traps.md#finding-traps) you know there, as part of the ground: "A pit, on stone
  floor." (see [Traps](traps.md)).
- What you remember there, if you cannot see it now: the terrain and the objects you saw on it.
- Where [stairs](terrain.md#stairs) and places on the [overworld](overworld.md#locations) lead.
- The [special room](special-rooms.md) the cell lies in, once you have been inside it: "A stone
  floor in a sanctuary."
- A [sound](hearing.md) you heard there this turn ([Hearing](hearing.md)).
- [Smoke](spell-rules.md#zones) that hides a place you have never seen: "Thick smoke hangs here,
  hiding whatever lies behind it."
- Otherwise, "You don't know what is there."

If your [Knowledge](skills.md#skill-knowledge) is above a creature's level, the panel also says
what you know of its kind: "You know the skeleton is immune to poison, resistant to piercing, and
vulnerable to bludgeoning." (see [Skills](skills.md#skill-knowledge)).

Dots on the map show the way you know to the cell under the cursor, and `Enter`
[walks there](turns.md#going-to-a-place). Without dots, you know no way there.

The map scrolls when the cursor goes off the screen, here and in the go menu and aiming, and comes
back to you when you leave.

Looking takes no time. Press `l` or `Esc` to leave.

## The mouse on the map

Point at a cell, and the panel of [look mode](#look-mode) tells what is there, with dots along the
way you know. It takes no time, and it is gone when you press a key or point off the map.

Click a cell, and you [walk there](turns.md#going-to-a-place). Another click, or any key, stops you
on the way. For 0.3 seconds after you stop, clicks do nothing, so a late one never sends you off
again. Click a cell beside you, and you step there, as with a movement key: you attack a
[hostile](creatures.md#factions) creature, open a [door](doors.md), or swap places with a friend. A
click on a hostile creature further off does nothing.

When a [prompt](#prompts) asks for a direction, click a cell beside you to answer. In look mode the
cursor follows the mouse too.

## Aiming

`t` shoots or throws whatever is in your Missile weapon slot. A [bow, a crossbow, or a
sling](ranged.md#getting-ready) shoots its [ammunition](ammunition.md) from the Missiles slot; you
ready both with `i`. A [throwing weapon](ranged.md#shooting-and-throwing) (a dagger, a spear,
rocks) or any other weapon is thrown. `T` instead lists what you carry that can be thrown, so you
can choose one. There is no separate key for firing a launcher: `t` does it.

Either key puts a cursor on the map:

- It starts on your last target if you still see it and it is within range (an empty spot is never
  remembered), else on the nearest [hostile](creatures.md#factions) creature you see within range,
  else on you.
- `Tab` moves it to the next creature you see, nearest first, and `Shift`+`Tab` moves it back. The
  movement keys move it anywhere, into the dark too.
- A faint dotted line shows the way the missile would fly, as far as you know the ground. It ends
  before anything solid you know of, and at the edge of the range. A target past the line's end is
  marked on the cursor, and the message line says "Out of range." or "The way is blocked." (a
  wall, or a creature in the way that the missile would reach first).
- The same panel as in [look mode](#look-mode) describes the target. It never shows a chance to
  hit.
- `Enter`, or the key that started the aim (`t` again, or `T` for a throw), shoots or throws, and
  `Esc` cancels. The next time, the cursor starts on the same target, so `t` `Enter` shoots it
  again.
- With the [mouse](controls-menus.md#the-mouse), the cursor goes to the cell you point at. A click
  shoots or throws there, and the right button cancels.

`Tab` and `Enter` are fixed. Only the previous target is in Controls, with no key until you bind
one. An [ability](abilities.md) that asks for a place is aimed the same way: `Enter`, the
abilities key `a`, or the key that repeats the last ability, `X`, uses it.

A spell scroll you read (`r`, see [Scrolls](scrolls.md)) is aimed the same way, and `Enter` or `r`
reads it at the cursor. A [lightning bolt](magic.md#spell-lightning-bolt) runs through creatures,
so only walls block its line. If a [fireball](magic.md#spell-fireball) would land close enough to
catch you, the game asks first.

[Throwing your voice](hearing.md#throwing-your-voice) (an [ability](abilities.md)) is aimed the
same way too. Nothing flies, so there is no line. On a cell you do not see, or a wall, the cursor
is marked and the message line says "You do not see there."; beyond 6 cells it says "Out of
range." `Enter` throws your voice there.

See [Ranged combat](ranged.md).

See also: [Controls](controls.md) and [Menus and lists](controls-menus.md).
