# Menus, lists, and text fields

These are the keys inside menus, lists, and screens. The keys of play are on
[Controls](controls.md).

## Menus and screens

On every menu and screen these keys are fixed: you cannot rebind them.

| Command | Keys |
|---|---|
| Up / down | Up / Down, numpad `8` / `2`, or `k` / `j` |
| Left / right (change a setting) | Left / Right, numpad `4` / `6`, or `h` / `l` |
| Choose | `Enter` or numpad `Enter` |
| Back | `Esc`, always |
| Remove a key or reset a command's keys (Controls), delete a saved [character](saving.md#your-characters-and-the-graveyard) (Characters) | `Delete` or `Backspace` |
| Mark a [stack](objects.md#piles), mark everything ([picking up](objects.md#picking-up), [dropping](objects.md#dropping)) | `Space`, `,` |
| Next / previous page of a list of items | `>` or `PageDown` / `<` or `PageUp` |

## The mouse

The mouse works on every menu and screen, and
[on the map](controls-prompts.md#the-mouse-on-the-map), in the window and on the web page. It is an
extra: the keys do everything it does.

| Mouse | Does |
|---|---|
| Move onto a row | selects it |
| Click a row | chooses it, as its letter or `Enter` would |
| Click a tab, or a key named in the line at the bottom | presses that key |
| Click the `<` or `>` beside a setting | changes it |
| Wheel | moves up and down the list or the page |
| Right button | `Esc`; nothing while you play with no menu or prompt open |

While `--more--` waits, a click on the [message line](the-screen.md#messages) shows the next
messages. The click that brings the window to the front does nothing else. The mouse does nothing
while you hold `Shift`, `Ctrl`, `Alt`, or `Command`, and nothing about it can be rebound. The
version for the terminal has no mouse.

## Text fields

In a text field (your character's [name](character.md#name)), every key types what it types, but
these fixed keys:

| Command | Keys |
|---|---|
| Accept the text | `Enter` or numpad `Enter` |
| Erase the last character | `Backspace` or `Delete` |
| A random name | `Tab` |
| Back | `Esc`, always |

Some lists name their rows by letter, such as your [pack](objects.md#your-pack), a
[pile](objects.md#piles), or the [equipment](equipment.md#what-fits-where) slots. Others name them
by number, such as the [topics](npcs.md#chatting) someone offers. On those lists the letters and
digits always pick rows, whatever else they are bound to. The numpad's digits never pick rows
or turn [pages](the-screen.md#info-pages): on a screen the numpad moves the selection, as the
arrows do, with Num Lock on or off. In a text field they type.

A list of items is grouped by kind ([weapons](objects.md#class-melee-weapons),
[armour](objects.md#class-body-armour), [food](objects.md#class-food), and so on) and shows one
page at a time. The letters name the rows of the page you see, and start again at `a` on every
page.

## Objects

`,` or `;` picks up what lies where you stand. A single stack is picked up at once; where several
lie, you choose from a list. `d` opens the same kind of list for what you carry, to drop.

On these lists:

- A letter marks or unmarks a [stack](objects.md#piles), even `h`, `j`, `k`, and `l`.
- `,` marks everything, on every page.
- The arrows and Space work too.
- `>` and `<` turn the pages of a long list. What you marked stays marked.
- `Enter` confirms, and `Esc` cancels.

`I` shows your [pack](objects.md#your-pack), what it weighs, and how much more you can carry before
your [burden](burden.md) grows. It takes no time. See [Objects and your pack](objects.md).

`T` opens a list of what you carry that can be [thrown](ranged.md#shooting-and-throwing). Choose
one by its letter and aim it.

`e` (Consume) opens a list of what you can [eat](food.md#eating), titled "Consume what?". It shows
[food](food.md) lying where you stand first, then the food you carry. A letter, or `Enter` on the
marked row, eats it. [Potions](potions.md) and [magic crystals](crystals.md#consuming-a-crystal)
are in the same list. See [Food and corpses](food.md).

## Abilities

`a` opens the [abilities menu](abilities.md#the-abilities-menu): everything you can do because of
who you are. That includes [throwing your voice](hearing.md#throwing-your-voice), [disarming a trap](traps.md#disarming-traps), the other
[skills](skills.md) you use as actions, and racial and class abilities. They stand under what
each is good for and are lettered like a list of items.

Choose one by its letter, or press `Enter` on the `>` row. One you cannot use now is greyed out,
with the reason. The ability then asks for what it needs, such as a direction or a place to aim
at. The menu opens on the ability you used last, and `X` uses that one again at once.

Abilities have no keys of their own unless you give them one in Controls, where they are listed
last, under "Ability keys". See [Abilities](abilities.md).

`i` shows what you [wear and wield](equipment.md#what-fits-where), slot by slot, as ADOM's `i`
does (`I` is your pack). On this screen every letter names a slot. A slot's letter opens a list of
what you carry that fits there. Picking an item puts it on, swapping out what was there; picking
what is already there takes it off. Each change takes its time. You stay on the equipment screen
until you press `Esc`. See [Equipment](equipment.md).

See also: [Controls](controls.md), [Prompts and aiming](controls-prompts.md), and
[Objects and your pack](objects.md).
