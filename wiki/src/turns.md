# Turns and movement

The game is turn based. You act, and then time passes while the [creatures](creatures.md) around you act, each at
its own pace, until it is your turn again.

## What actions cost

What you do decides how long it takes. Every action has a **cost**. A normal action costs 1000
and takes 6 seconds at a normal pace, which is your pace. An action that costs more takes longer in
proportion, and one that costs less is quicker: an action of cost 1400 takes 8.4 seconds.

{{#include generated/actions.md}}

Every action takes the same time wherever you are, the [overworld](overworld.md#travel) included.
Waiting there takes 6 seconds, and so do entering a place with `>` and going back up from
[the land](overworld.md#local-areas) to the overworld with `<`. Only steps on the overworld are
different: each is a journey (below).

Picking up or dropping takes one action, however many stacks you take. Putting on or taking off
[equipment](equipment.md) takes its slot's time for each thing that moves, so a swap takes both
times. Looking at your [pack](objects.md#your-pack) (`I`) or your [equipment](equipment.md) (`i`)
takes no time, and neither does anything that is refused, such as walking into a wall.

The clock counts whole seconds, so an action of 8.4 seconds shows as 8 or 9 seconds on it. A run
of actions still adds up to their exact time: five such actions take exactly 42 seconds.

A heavy load slows every action you take, journeys included. Each takes a quarter longer when
you are [burdened](burden.md#burden-levels) (a normal action takes 7.5 seconds) and half again as long
when you are [strained](burden.md#burden-levels) (9 seconds). [Overloaded](burden.md#burden-levels), you
cannot move at all. See [Burden](burden.md).

## Steps

On a dungeon or outdoor level, how long a step takes depends on the [terrain](terrain.md) you
step onto. A normal step takes 6 seconds. Wading through [water](terrain.md#water) or pushing
through a [bush](terrain.md#terrain-bush) takes twice as long (12 seconds). Moving through
[reeds](terrain.md#terrain-reeds), [marsh](terrain.md#terrain-marsh), or
[rubble](terrain.md#terrain-rubble) takes one and a half times as long (9 seconds). The full table
is on the [Terrain](terrain.md) page.

On the [overworld](overworld.md#travel) a step is a journey. At a normal pace it takes a quarter
of an hour or a little more, by the terrain you step onto.

You can move in eight directions, diagonals included. You cannot step into a
[wall](terrain.md#walls) or other solid terrain; trying takes no time. Walking into a closed
[door](doors.md) opens it, at the same cost as opening it. Moving into a [creature](creatures.md)
that is [hostile](creatures.md#factions) to you attacks it (see
[Creatures](creature-bodies.md#attacks)). Moving into any other creature swaps places with it, for
your step's time ("You swap places with the deer."). If it will not make way, that takes no time
("The sentry doesn't budge."); see [People and talk](npcs.md#getting-past).

## Running

Running moves you step after step in one direction, so you need not press a key for every step.
Hold `Alt` (`Option` on a Mac) and press a movement key ([Controls](controls.md)), or press `.`
(or the numpad's decimal key) and then a movement key (see
[the go menu](controls-prompts.md#the-go-menu)); `Esc` there cancels and takes no time. The second way works on a separate numpad, which may not
see the `Alt` held on another keyboard. Each step takes a step's time, as
if you had walked it, and you see each step as it is taken. Press any key to stop the run after
the step it is on. That key only stops the run: it does nothing else.

**In the open**, you keep going the same way until the next step cannot be made: a
[wall](terrain.md#walls) or other solid terrain, a closed [door](doors.md), a
[creature](creatures.md), deep [water](terrain.md#water), a [trap](traps.md#finding-traps) you know
of, or a cell you have never seen.

**In a corridor** (your first step lands in one), you follow it around its bends. You stop where
it branches (a side passage, or a closed door in its wall: a door counts as a way on), where it
ends, and where it opens into a room. A corridor that runs round in a ring stops you where you come
back to a cell you have already run over.

A run also stops for everything that stops a [rest](resting.md#how-resting-works). A
[hostile](creatures.md#factions) creature that comes within 5 steps in view stops it ("The kobold
comes close; you stop running."), and one farther off does not. So does an attack on you, or a
message on the message line, such as finding [stairs](terrain.md#stairs) or something lying where
you step.

If your first step is not one a run can take, you take a plain step instead: into a door, it opens
the door, and into a hostile creature, it attacks.

### Running to the stairs

Press `.` and then `>` to run to the nearest stairs down you know of on the level, or `.` and then
`<` for the nearest stairs up. Nearest means the shortest walk there, not the straight line. Only
[stairs](terrain.md#stairs) you have found count, and the way is found over the cells you have seen,
so a run never takes a path you could not know.

Some floors have two ways up, like the first floor of [Heretogaburg](dungeon-guide.md#heretogaburg):
stairs up to the next floor, and the way out of the dungeon. The run up makes for the stairs to
the next floor, even when the way out is nearer. It takes you to the way out only when you know
no way to the other stairs.

You stop on the stairs and do not take them: press `>` or `<` again to go. The way there is found
as the way to [any other place](#going-to-a-place) is.

If you know of no such stairs, or of no way to reach them, the game says so and no time passes.

### Going to a place

You can walk to any place you know in one go: pick it in
[the go menu](controls-prompts.md#the-go-menu) (`.`, then `Tab`), or point at it in
[look mode](controls-prompts.md#look-mode) (`l`), and press `Enter`. Or
[click it](controls-prompts.md#the-mouse-on-the-map).

`Tab` offers these, the nearest walk first, and those you know no safe walk to last:

- [stairs](terrain.md#stairs) and the ways into other places;
- [things](objects.md) lying about, but not a [shop's](shops.md) goods: the shop is one place;
- shut [chests](chests.md) and shut [doors](doors.md);
- [altars, springs, and anvils](altars-forges-springs.md);
- people you can [talk](npcs.md#chatting) to;
- the edges of what you know, where unexplored ground begins. One unbroken edge is one place, at
  its nearest point.

Under the open sky, only places in the square of the [overworld](overworld.md) you stand in count.

You take the shortest way over the cells you have seen, so it never tells you of a hidden door or
a trap you have not found. You see each step, and the run stops for everything that stops a
[run](#running). It goes around a creature in the way, or swaps places with one that
[makes way](npcs.md#getting-past) where that is shorter. Where something stands on the place itself,
a door, a chest, a creature, you stop beside it.

The way may lead through a closed [door](doors.md) you know of: the run opens it, which takes the
time opening a door takes, and goes on. A [locked door](doors.md#locked-doors) you have no key
for stops it, and the game says the door is locked. From then on the run takes another way, or stops
beside the door ("A locked door bars the way."), until you unlock it or carry another key.

The run goes around a [trap](traps.md#finding-traps) you know of when there is any other way,
even a much longer one. When the only way crosses one, the run stops beside it and the game says
"A trap lies in the way." It never steps onto a known trap for you: step onto it yourself, or
disarm it, and run again from there. Fire, webs, [ground a spell has made
harmful](spell-rules.md#zones), and [ice](temperature.md#walking-on-ice) that may not hold your
weight are treated the same: "Danger lies in the way."

If you know no way there, no dots show, and `Enter` says "You know of no way there." and takes no
time.

### Exploring

Press `x` to explore: you walk to the nearest ground with something you have not seen beside it, then
to the next, until something stops you. `.` and then `e` does the same. You see each step, and any key
stops you there.

Exploring goes only where you know a way, as [going to a place](#going-to-a-place) does. It opens
shut [doors](doors.md) on its way, but not [chests](chests.md). It picks nothing up and fights no
one. It never finds a [hidden door](searching.md#how-to-search) for you. Under the open sky it
explores the square of the [overworld](overworld.md) you stand in, and no farther. On the map of the
land it does nothing: go down into a square first.

It stops for everything that stops a [run](#running), and also when:

- a [hostile](creatures.md#factions) creature comes into view, at any distance. A deer or a
  townsman does not stop you;
- you see a [thing](objects.md) lying about that you did not know of ("You see a dagger and stop
  exploring.");
- your [hunger](hunger.md) grows worse;
- your [hit points](healing.md) fall below half of what you have at your best;
- the only way on leads through a [locked door](doors.md#locked-doors), a
  [trap](traps.md#finding-traps) you know of, or other dangerous ground. You stop beside it, and the
  game says what it is.

Press `x` again to go on. If someone who will not make way keeps turning you back, the game says
"Something is in the way." and you stop: go around them yourself.

If someone who will not make way holds every way on, you stop where you are, and the game says who
it is ("The kobold stands in your way.").

When nothing is left to explore, you walk to the stairs you know of, down if there are any, and the
game says "There is nothing left here that you can explore." There may still be something hidden.

Underground, exploring keeps to the ground of the place you are in. If you know a way that leads out
of it into the unknown, the game says "Nothing is left to explore here, but a way leads on into the
unknown." instead. Walk that way yourself.

In the dark you may see nothing of what lies beside you, even where you stand. Exploring tries each
such spot once, then says "It is too dark to see what lies further on." and stops. It tries them again
when you carry another [light](light.md), or when the sun has risen or set.

## Creatures act at their own pace

Every [creature](creatures.md) has its own pace, its **[speed](#speed)** (below). The game does
not show it. A faster creature takes less time over the same action, so it acts more often; a
slower one acts less often. A creature's actions have costs too: a step, a wait, or an attack
takes it as long as the cost and its pace say. A creature's [load](burden.md) slows it as yours
slows you.

After your action, the creatures on the level act in the order their turns come up, until it is
your turn again:

- A creature as quick as you acts once for each normal action of yours, right after you.
- A quicker creature may act twice or more before your next turn, and a slower one now and then
  lets one of your turns pass.
- The longer your action takes, the more the creatures do meanwhile. Wading through water takes
  you twice as long as a normal step, so creatures get about twice as many actions during it.
- When a creature's turn comes up at the same moment as yours, you go first.

Creatures on other [levels](dungeons.md) do not act at all while you are away. See [Creatures](creatures.md).

## Speed

Here is the exact rule. Everyone gains their **speed** in energy every second of game time. An
action costs its cost times its base time in seconds (6, or a journey's time on the overworld).
Whoever has paid off their last action acts next. So an action takes cost / 1000 × 1000 / speed ×
6 seconds: a normal action takes 6 seconds at speed 1000 and 3 seconds at speed 2000. Leftover
energy carries over, so a run of actions takes exactly their total time.

Your speed is the same whatever your [race](races.md) (see the table below). Some things make you
quicker:

- Magic [boots](objects.md#class-boots) and [cloaks](objects.md#class-cloaks) take a share off the
  cost of your steps, and magic [gloves](objects.md#class-gloves), [rings](objects.md#class-rings),
  and weapons off the cost of your attacks ([Magic items](magic-items.md)).
- Your value in a [weapon skill](weapon-skills.md) or [fighting style](fighting-styles.md) takes some
  off your attacks with it ([Weapon skills](weapon-skills.md#what-a-value-gives)).
- A [lizardfolk](races.md#race-lizardfolk) is up to a fifth quicker in the heat, and up to a
  quarter slower in the cold ([Cold-blooded](temperature.md#cold-blooded)).

After that, a [load](burden.md) multiplies the time of everything you do (see
[Burden](burden.md)), and so does being [bloated](hunger.md#how-hungry-you-are)
([Hunger](hunger.md)). Everyone's speed:

{{#include generated/speeds.md}}

See also: [Time and the calendar](time.md), [Terrain](terrain.md), and
[How creatures behave](creature-behaviour.md).
