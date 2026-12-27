# The screen

The map fills most of the window. Above it, the **[message line](#messages)** (two rows) tells you
what this turn brought. Prompts use the same line, and [look mode](controls-prompts.md#look-mode) opens a panel on the map. This page
also covers the info pages, the menus, and the death screen; the keys are on
[Controls](controls.md).

Below the map, the **status bar** shows, from left to right:

- The name of the level. On the overworld and on its land, also the region you are in.
- Your [hit points](hit-points.md#hit-points), as `HP 18/24`: what you have left, then your most
  (see [Combat](combat.md)).
- Your [mana](mana.md#how-much-mana-you-have), as `MP 5/12`, the same way (see [Mana](mana.md)).
- Each [resource](resources.md) you hold, as `Rage 7` or `Sta 7/10` (see
  [Resources](resources.md)).
- What ails you, if anything, the most urgent first: `Bleeding`, `Poisoned`, `Diseased` (see
  [Status effects](status-effects.md) and [Diseases](diseases.md)).
- How [hungry](hunger.md#how-hungry-you-are) you are, unless you are not hungry: `Hungry`, `Weak`,
  `Fainting`, `Starving`, `Satiated`, or `Bloated`. From `Hungry` down, the colour grows more
  alarming as it gets worse (see [Hunger](hunger.md#what-you-see)).
- Your [burden](burden.md#burden-levels), when you have one: `Burdened`, `Strained`, or `Overloaded`
  (see [Burden](burden.md)).
- Your [level](experience.md), as `Lv 3`, and your [combat stance](stances.md) unless it is
  neutral.
- How your [companion](companions.md) or familiar looks, as `Snel: unhurt`.
- The time of day, as `14:32` (see [Time and the calendar](time.md)).

The date, the moon, the weather, and the temperature are not on the status bar: the
[pause menu](#menus) tells them.

At its right end, `? controls` reminds you where the keys are. It names the key as you bound it
(`Esc menu` when the controls have no key), and so does the welcome line at the start of a new
run.

When the window is too narrow for everything, the status bar leaves out the least important parts
first: the region, then your animal's health. The time, your [burden](burden.md#burden-levels),
your [hunger](hunger.md#how-hungry-you-are), your [status effects](status-effects.md#how-they-work)
(the least urgent go first), your [resources](resources.md) (the last one goes first), your
[mana](mana.md#how-much-mana-you-have), your [hit points](hit-points.md#hit-points), and the name of the level
stay longest. From `Hungry` down, your hunger outlasts them all. Parts come back as soon as there
is room. The [character screen](#character) always lists everything that ails you, even what
the status bar has no room for.

## Messages

The message line shows this turn's messages: everything said since you last acted, one after
another, wrapped at the ends of words. Rows they leave free show earlier messages, each
starting on a row of its own; one too long for the rows left is not shown (with nothing newer
on the line, its end is). Those from before the last turn are dimmed. A message repeated in a
row is shown once with a count, as in `You open the door. (×2)`.

When a turn says more than the two rows hold, the line shows what fits, then `--more--`, and
waits. `Space` or `Enter` shows the rest, a page at a time, and `Esc` skips the rest of this turn's
messages. Until then no other key does anything, and a key you hold down never turns the page, so
nothing happens that you have not read.

A [rest](resting.md#how-resting-works), a long [dig](digging.md), or any other long work counts as
one turn here: what stopped it shows the same way. What was only written down while you worked,
without stopping you (footsteps, someone muttering, a status wearing off), never waits at
`--more--`: the line passes over it, showing the latest of it that fits whole in the rows left free, and the
message history keeps all of it. Both keys can be rebound in their own
group in Controls. Skipping has no key until you bind one, but `Esc` always skips. A screen that
opens by itself, such as someone answering you, comes first: `--more--` waits beneath it until it
closes.

`v` opens the **message history**: the last 200 messages, the newest at the bottom, where it
opens. The up and down keys scroll it a line at a time, and `<` and `>` (or `PageUp` and
`PageDown`) a screenful. `Esc`, `Enter`, or `v` closes it. It takes no time.

## Character

`@` shows who you are:

- your name, [race](races.md), and [class](classes.md);
- your [age, birthday](character.md#age-birthday-and-sign), and [birth sign](horoscope.md);
- your [stats](stats.md); one lowered by a status effect or a disease is shown lowered, in red;
- your [hit points](hit-points.md#hit-points) and [Defence](combat.md#defence) (`Dv`; see
  [Combat](combat.md));
- everything that ails you, all of it, even what the status bar has no room for: your [status
  effects](status-effects.md), being dazzled, your [hunger](hunger.md#how-hungry-you-are), and
  your [burden](burden.md#burden-levels) (`Status  Bleeding, Poisoned, Hungry, Burdened`), and
  the diseases you know you have (`Diseased  Filth fever`; see [Diseases](diseases.md));
- your weight, what you carry, and the weights at which your [burden](burden.md) changes.

It takes no time. Press `@` or `Esc` to close it, or `A` for your skills.

## Skills

`A` lists everything you have trained: the [skills](skills.md#the-skills) you are trained in, by kind,
with your [spells](learning-spells.md#how-well-you-know-a-spell) under their schools, then
your [weapon skills](weapon-skills.md), your armour skills, and your [fighting styles](fighting-styles.md) (the
[caster styles](schools.md#caster-styles) among them). Each shows its value and a small meter of how
practised it is, which is how big its next [roll at a level-up](skills.md#improving-a-skill) will be.
The meter falls as the skill rises, for a [higher skill needs more practice](skills.md#why-a-high-skill-grows-slowly).
A `•` after the meter marks the styles you fight or cast in now. `W` opens the same screen at your
weapon skills. Pick a row with the arrow keys; a skill's row tells what it does.
Under a weapon skill or a fighting style stand the abilities it taught you that
[fire by themselves](weapon-skills.md#what-a-value-teaches). It takes no time.
Press `A`, `W`, or `Esc` to close it.

## Info pages

Eight screens form one set of numbered pages: the [character screen](#character), the
[inventory](objects.md#your-pack), the [equipment screen](equipment.md#the-equipment-screen), the
[skills screen](#skills), the [Magic page](schools.md#the-magic-page), the [quest log](quests.md#the-quest-log), the
[talents](talents.md) page, and [your story](background.md#when-it-is-told). The bottom edge of
each shows

`1 Character · 2 Inventory · 3 Equipment · 4 Skills · 5 Magic · 6 Quests · 7 Talents · 8 Story`

with the page you are on highlighted. All pages are the same width, so the frame stays put as you
turn them. The game keeps most of its numbers hidden, with one exception: every list of items,
the inventory and the equipment screen among them, shows after each item what it gives, its
to-hit and damage, or its Defence and Protection, "a long sword (+0 hit, 1d9)", "a chain mail
shirt (Dv +2, Pv 3)" (see [Equipment](equipment.md#numbers)). In a small window the pages go by short names (`1 Char · 2 Inv · 3 Eqp · 4 Skl · 5 Mag
· 6 Qst · 7 Tal · 8 Story`), and in the narrowest by their numbers alone.

While one of them is open, `1` to `8` switch to the page with that number. These are the number
keys above the letters; on a page the numpad moves the selection, as the arrows do. `Tab` and `Shift`+`Tab` go to the next or previous
page, wrapping around. The new page replaces the one you were on, so `Esc` closes it and takes you
back to where you opened the first one.

The number keys do nothing during play. On a screen that is a step of a page, such as choosing
what goes in a slot, they keep their own meaning. Every page except the Magic page also has its
own key (`@`, `I`, `i`, `A`) that opens and closes it; you reach the Magic page by its number
from another page. The digits and `Tab` are fixed; only "Previous info page" can be given a key
in the Controls screen. They are separate from the play keys, so `Tab` can be both "next target"
while aiming and "next info page" on an info screen.

## Death

When you die, a screen says what killed you (if you saw it), where, when, and after how many
turns. Your save is already gone (see [Saving](saving.md)). `Enter` or `Esc` returns to the main
menu.

## Menus

`Esc` during play, when no prompt is open, opens the pause menu: Resume, Settings, Controls, Save
and quit to menu, and Quit, which saves too. In the browser neither menu has Quit: close the tab. Under its title one line tells the date, the
[moon's phase](sun.md#phases), the [weather](weather.md) when you are under the open sky, and the
[temperature](temperature.md) where you are, for example: *The 11th of Darkening, 1444, under a
waxing gibbous moon, rain at 4 °C, the world waits.* Indoors and underground it says *the air at
10 °C* instead of the weather. In a narrow window the moon is left out first, then the weather.

The main menu, where the game opens, has Continue (when there is a saved run), Characters (when
any character is saved), Graveyard (once any character has died), New run, Settings, Controls, and
Quit (not in the browser); see [Saving](saving.md) and [Settings](settings.md). New run goes on to
creating your character, one step at a time. The arrow keys (or `j` and `k`) choose, `Enter` goes
on, and `Esc` goes back a step (see [Your character](character.md)).

No game time passes while a menu or screen is open. That includes the
[inventory](objects.md#your-pack), the [equipment screen](equipment.md#the-equipment-screen), the
[character screen](#character), the pick-up screen and the pack's drop mode, the [abilities
menu](abilities.md#the-abilities-menu), and the screen of [topics](npcs.md#chatting) someone you
[chat](npcs.md#chatting) with offers. Only what you choose to do there takes time:
[picking up](objects.md#picking-up), [dropping](objects.md#dropping), putting on or taking off,
and using an [ability](abilities.md). Asking about a topic takes none.

## Developer keys

Test builds, and desktop builds started with `--dev`, add a few keys for trying things out. They
are not part of normal play, and the browser version does not have them. They are fixed: Controls
cannot rebind them, and `?` does not list them:

| Key | Does |
|---|---|
| `F2` | Reveal the map: draws everything on the level, even what you cannot see, in violet |
| `F3` | Switch to the next [vision type](vision.md) |
| `F4` | Show how brightly each cell you see is lit, as a digit from `0` (dark) to `9` (fully lit) |
| `F5` / `F9` | Save / load a snapshot of the run |
| `F6` | Skip an hour: the [clock](time.md#the-calendar) jumps ahead, and nobody acts meanwhile |
| `F7` | Set the next [weather](weather.md) for three hours, after which the usual weather returns |
| `F8` | Identify everything you carry: [magic items](magic-items.md) show what they are |

With these keys on, the status bar also shows, at its end, the [turn](time.md#what-takes-time)
count, your position (column, row), how brightly your own cell is [lit](light.md#what-light-is)
(`Light`, where 255 is full light), and your [vision type](vision.md#the-four-types). They give
way first when the window is narrow.

See also: [Controls](controls.md), [Menus and lists](controls-menus.md), and
[Your character](character.md).
