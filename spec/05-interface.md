# Ascmearc design — 5. Input and interface

Part of the design document; the index is [`specification.md`](../specification.md).

The game is played from the keyboard, ADOM-style; the mouse is an extra. Every screen tells the player what their character knows, and nothing more.

## Keys

- Keyboard first. Default keys are ADOM's: an ADOM command takes ADOM's key. A command ADOM lacks, or keeps behind a prefix, takes a key ADOM leaves free.
- Movement is the numpad and the arrows. The vi keys are never bound in play by default.
- Only play commands are rebindable. The keys of menus, menu lists, screens, info pages, prompts, dialogs, text fields, and aiming are fixed. The owner: "do not fucking make menus rebindable. that just gets too messy"; "at least menu lists like that. it just won't work".
- Esc is fixed. It always cancels a prompt, backs out of a screen, or opens the pause menu. No binding, settings file, or keymap can lock the player out.
- Letters and digits on a list always name rows, never commands.
- Rebinding a key that another command in the same context uses moves it, and the screen says so. The table never holds a conflict.
- Play keys may carry Ctrl, Alt, Super, or Shift. Matching is exact. Shortcuts the OS or browser keeps are refused.
- Keymaps export to and import from a hand-editable file. An import changes only the commands it lists.
- The mouse does nothing a key does not. On a screen, moving onto a row selects it, a click is the press of the key the cells stand for (a row, a tab, a key the hint line names), the wheel scrolls, and the right button is Esc. While aiming, the cursor follows it and a click looses. On the map it shows what look mode says of the cell it points at and the way there, taking no time; a click walks there, on a cell beside the player it is a step, and on a foe further off it does nothing. In plain play the right button does nothing, so that the pause menu never opens by mistake. It acts only when it moves or a button goes down, so lying still it never fights the keys. Nothing about it is rebindable.
- The `?` help is generated from the bindings, so it is always right. Hints name the play keys as bound.

## Abilities

- Everything a character can do because of who they are (race, birth sign, class, talent, skill, weapon skill, style, item, place) is in one abilities menu, not a key each.
- Basic roguelike commands keep their own keys. Digging is using a tool, not an ability.
- An ability may have a key of its own for players who want one. It is unbound by default.
- The menu says why an ability cannot be used now. It opens on the last ability used, and one key repeats it.
- A stance menu (`=`) lists every stance the character knows and greys one that cannot be taken now, with why (rage, the craving, a martial stance's weapons not in hand). `+` and `-` stay quick steps through the four chosen stances.

## Screens and prompts

- Screens are modal and stacked. Esc returns to the screen below, as it was left.
- While a screen is open no game time passes, except for what is chosen on it (pick up, drop, wear, eat), which takes its normal time.
- Direction prompts, the go menu, look mode, aiming, and `--more--` are input modes, not screens.
- What look mode says of a cell stands in a small panel beside it, never over it. The go menu, targeting, and the mouse show the same panel.
- One parameterized dialog asks every question: a title, the text, and options with roles. The safe option is selected first, so Enter alone is never regretted. Held-key repeats never open or answer a dialog.
- The interface asks before a risky step: onto a known trap, into deep water, into a feature that offers an action, on while fainting, or a burst read so close it may catch the reader. It asks too before any deed that would hurt an ally, or someone not hostile, whom the player sees. The rules never ask; they do what they are told.
- An action on a cell beside the player (open, chat, dig, a directional ability) counts the targets the player knows of there. With none, the rules refuse it at once, taking no time. With one, it acts on it. With several, it asks the direction. Kick always asks.
- Every way to quit asks first. Closing the window saves without asking.
- The info pages (Character, Inventory, Equipment, Skills, Magic, Quests, Talents, Story) are switched by number keys and Tab, each replacing the last. They share one frame.
- One Skills screen lists everything the player has trained, by section: the skills in groups (a school under Spellcraft, a spell under its school; a parent the player lacks is a dim line that cannot be chosen), the weapon skills, the armour skills, and the fighting styles (the caster styles among them), each with its value and a meter of how big its next roll is. `W` opens it at the weapon skills. The level-up rolls list the same rows. The groups are for looks: a parent changes nothing about how a skill grows.
- The level-up screen opens by itself and cannot be left until its choices are made.
- The quest log is read-only. Quests are never abandoned.
- The death screen replaces every other screen. The save is deleted at once.
- Behind the death screen the place where the character died, as the player saw it, loses its colour, becomes an old map drawn on parchment, and burns away, from where the character died outwards, into the night of the title screen. With reduced effects it is a still paper map.

## Menus and runs

- The main menu offers Continue (the last character played), Characters, Graveyard (once anyone has died), New run, Settings, Controls, Credits, Mods (on the desktop), and Quit.
- The pause menu offers Resume, Settings, Controls, Save and quit to menu, and Quit (which saves). It carries one line of prose on the world: the date, the moon, the weather under the open sky, and the temperature.
- Settings opens on a short list of pages: Controls, Graphics, Effects, Sound, and Language and units, each opened by Enter or its number; Esc goes from a page back to the list. Where are my files? and Reset to defaults sit under the pages.
- A new run's seed is drawn fresh. Only developer builds show it or let it be typed.
- Character creation goes race, birth-sign reveal, class, talents, name, summary. Every step has a Random row, and Esc steps back: the step gone back to keeps its choice, those after it are forgotten.

## What is shown

- Every screen reads the perception snapshot, never ground truth, with the exceptions of [`04-perception.md`](04-perception.md) "The perception snapshot".
- Hidden numbers stay hidden: no modifiers, potentials, speed, chances, or a creature's to-hit or hit points. Effects are told in words.
- The owner's exception: "player just needs to know how much +hit and damage, dv and pv equipment has". Item lists, descriptions, and the equipment screen give an item's own to-hit, damage, range, Defence, and Protection.
- The character screen shows the player's own standing attacks (to-hit, damage, range) and their Defence and Protection as totals.
- The level-up skill-roll step shows the dice each roll throws.
- A spell's row shows its roll, damage type, and mana cost.
- An unidentified item's magic counts for nothing in shown numbers until it is identified.
- Item lists are one paged list. Stacks are grouped by item class, at most 26 to a page, with letters restarting on each page. There is no scrolling.
- Actions name stacks by position, never by a page's letter.

## Status bar

- The owner: "status bar should really not convey that much information. It all should naturally be from player PV... but just don't put useless stuff there. Just basically a hud to track character status."
- It shows only the character's status, from the perception snapshot: where they are, hit points, mana, resources, status effects, hunger, burden, level, stance, kept beasts, and the time of day.
- No dots between the segments.
- The turn, position, light, vision, and seed are developer segments, never in a release.
- When space runs out, the least important segment gives way first. Being Hungry or worse is kept to the last.
- The character screen lists every condition the bar may have given up, so the two never disagree.

## Messages

- Messages never carry a number.
- An attack is reported only if the player perceives it. An end they do not see is "something".
- A plural noun takes a plural verb: "The flames burn the goblin.", "Your shards glance off its hide."
- The same message repeated folds into one with a count.
- When a turn's messages overflow, `--more--` pages them; what was only noted during a long action, without stopping it (chatter, footsteps), is passed over, kept in the log. It is presentation only: the rules, replays, and dumps never see pages.
- Long actions (rest, dig, run, a meal, a long search) stop for whatever would stop a rest.

## Sound

- Every sound is synthesised from numbers in data; there are no recordings. Nothing is told by sound alone: whatever is heard is also shown or said, so a player with the sound off misses nothing.
- Settings has a Sound page: sound on or off, a master volume and three rows under it (interface, game, alerts), the music's volume and its quality (how many players its string sections have: Auto picks the most the computer can keep up with, Max all of them whatever they cost), mute in the background, the speakers plugged in (Mono among them: the same in every speaker; with surround speakers the orchestral music is heard as a concert recording: the orchestra in front, the hall it plays in from the rear speakers, folded into the front on stereo), and reduced audio. `--no-audio` launches without sound.
- The interface ticks as a list's cursor moves, and beeps at the new level when a volume row changes. A key that does nothing is silent. Which happening plays which sound is data (the event map).
- What the player sees happen in a turn, or is told of it, sounds: steps, doors, blows, spells, deaths, traps, the player's statuses, a level change, and lines of the message log by their ids. Nothing the player does not perceive sounds. Each sound falls when its animation shows it (a blow when the lunge lands, a spell's impact when it strikes); sounds that fall together are spread apart, a sound repeated within a turn is heard once, and a turn starts only so many. The next action completes a turn's sounds as it completes its motion.
- What the player hears but does not see sounds too, from what the game already tells them: footsteps, doors, fighting, and thunder heard out of sight, from roughly where they came, fainter and duller the fainter they were heard. A sound is put left or right of the player by where it happened (never all the way into one ear), and what is seen far off is quieter; the Speakers set to Mono put everything in the middle.
- No sound is made on the game's thread: it says what should be heard, and the engine's own threads make and mix it. A capture, a replay, and a dump have no sound.
- How it is built: `docs/dev/audio.md`; the design and what is still to come: `docs/design/audio.md`.

## Language

- The game is shown in the language the player chooses in Settings, English by default, never guessed from the system. Switching takes effect at once, mid-run included: what was already said reads in the new language too.
- Every word the player reads is the language's data, never English written in code. What the player typed (a name), made-up words (a scroll's label), and notation (dice, signed numbers) read alike in every language.
- The log holds what was said, not its wording: a word changed in a language never changes a run, a save, or a replay.
- The narrator uses the language's full grammar. Creatures' speech uses none: it is whole lines, chosen by gender and number, written in the speaker's register (a dialect inside the language, by race or by the speaker's own).
- A line a language lacks is read in English. English and Finnish are complete: every screen, message, word, and line of the game and of the Ascmearc campaign. The showcase, the test world of dev builds, stays English.
- A language is data, so a mod can add one.
- The wiki is English only.
- How it is built: `docs/dev/localization.md`.
