# Digging and walls

Walls are not forever. With a [pick-axe](#digging) and a lot of patience you can dig through
stone, and a big enough [explosion](#explosions) blows [walls](terrain.md#walls) apart. A wall
that gives way becomes [rubble](terrain.md#terrain-rubble): open ground you can walk on, a little
slowly, and [see across](sight.md#line-of-sight).

## Digging

1. **Learn to mine.** Only someone trained in the [Mining](skills.md#skill-mining) skill can dig.
   Every [dwarf](races.md#race-dwarf), [duergar](races.md#race-duergar), and
   [kobold](races.md#race-kobold) knows it, and some craftspeople and commoners do. Anyone else
   can learn it from [Alberich](npcs.md#alberich) in Fyrdelf, for gold.
2. **Get a digging tool.** A pick-axe or a mattock goes in the Tool slot of your
   [equipment](equipment.md): press `i`, then `m` ([Tool](equipment.md#what-fits-where)), then the
   tool's letter. Ælfric's General Store in Cēaptūn sells a pick-axe.
3. **Dig.** Press `u` (use a tool), then a direction: "Dig in which direction?". You start digging
   into the wall next to you ("You dig into the stone wall.").
4. **Keep at it.** Digging goes on by itself, turn after turn, as [resting](resting.md) does,
   until the wall gives way: "After 6 minutes, the stone wall crumbles."

Each turn of digging is a [normal action](turns.md#what-actions-cost), 6 seconds at a normal pace,
and it takes many turns. The harder the wall, the longer it takes. A better tool and more
[Strength](stats.md) get you through faster. A heavy load slows digging, as it slows everything
you do ([Burden](burden.md)). The [Tunneler](talents-exploring.md#talent-tunneler) talent does half again as
much work a turn (see [Talents](talents.md)). [Magic](magic-items.md) that digs faster, on a
pick-axe, gloves, or body armour, adds its percent of work a turn on top (see
[Magic items](magic-items.md)). So does the [Mining](skills.md#skill-mining) skill: 25 % more at 100, 40 % more at
200. Every wall you dig through trains it. Trained in Mining, a wall you dig through in a dungeon
may give you ore, stone, or a gem (see [Mining](mining.md)).

A pick-axe can itself be magic. Magic ones turn up rarely in the [loot](magic-items.md#finding-them)
of the more dangerous places (from [item level](affixes.md#base-items) 3) and in [shops](shops.md). Its
description gives its digging power: "Digs at 10". A mattock digs at 15. The pick-axes you start
with, find lying in a level, or take from a [dwarf](races.md#race-dwarf) are plain.

Digging times at average Strength (10) and a normal pace:

{{#include generated/digging.md}}

And with a pick-axe at other Strength scores:

{{#include generated/digging-strength.md}}

Without a tool ready, `u` tells you so: "You have no digging tool ready." Untrained in Mining, it
says "You do not know how to mine: that takes the Mining skill." Pointing it at open ground says
"There is nothing to dig there."

### Stopping and going on

Digging stops early, as [resting](resting.md#how-resting-works) does, when a
[hostile](creatures.md#factions) creature comes within 5 steps in [view](sight.md#line-of-sight)
("A kobold comes into view; you stop digging after 3 minutes.") or something worth a message
happens, such as a [sound you hear](hearing.md#what-you-hear), an attack on you, or the
[rain](weather.md) starting.

**What you dug stays dug.** The wall keeps the work you put into it, and the next `u` toward it
goes on from there ("You go on digging at the stone wall."). [Look mode](controls-prompts.md#look-mode)
calls a wall you have started on "partly dug". A dig also stops after a day of work, if it ever
runs that long.

### Noise

Digging is loud. Iron on stone carries a long way (see [Hearing](hearing.md)). Creatures nearby
hear it and some come to look, and when it is out of sight you hear it as "digging". Only you
dig; [creatures](creatures.md) do not.

## What breaks and what does not

- **[Packed earth](terrain.md#terrain-packed-earth)** gives way quickly,
  **[stone walls](terrain.md#terrain-wall)** take a while, and
  **[granite](terrain.md#terrain-granite)** takes longest. The table above gives each one's time.
- **[Doors](doors.md), [trees](terrain.md#terrain-tree), crystals, torches, and the like** never
  break: "You cannot dig through the closed door."
- **The outer walls of a dungeon floor** break like any other. Beyond them is solid rock you can
  tunnel through, from one dungeon into another if both lie at the same depth. Coming through into
  a place counts as arriving there.
- **The [edge](terrain.md#walls) of a place outside the world** never breaks, whatever it is made
  of: Grundlēas, the Pits, Meyn Bew, and the floors of Heretogaburg above the first. No pick bites the walls of a
  [wizard's tower](ascmearc.md#drȳtorr) or the rock under Grundlēas's entrance either.
- **Solid rock** deep in the ground shows as a stone wall once you dig next to it, so a tunnel you
  dig is walled like any corridor.

Only walls break. You cannot dig down or up, and you cannot dig on the
[overworld](overworld.md).

## Explosions

A [fireball trap](traps.md#trap-fireball)'s explosion (see [Traps](traps.md)) breaks, at once,
every wall in its blast that is softer than the explosion is strong: "The walls collapse!" The
table above says which walls a fireball breaks. It reaches only the walls it can touch, the cells
in line of sight of its centre and within its reach, so a blast never carries on through a wall it
breaks. Nothing is left to chance. [Granite](terrain.md#terrain-granite) and the edge of a
place outside the world hold.

## After a wall falls

The wall becomes rubble, and the rest follows at once. [Light](light.md#what-light-is) from beyond
the gap spills through, you see into what was behind it, and you [remember](sight.md#memory) it as
you remember everything you have seen ([Sight and memory](sight.md)). Dust rises where it fell.

## Where to dig

**[Fyrdelf](dungeon-guide.md#fyrdelf)**, the fire diggings under the hills of Ascdūn
([The Ascmearc](ascmearc.md)), is a mine and the place to try digging. Its foreman's cabin keeps a
spare [pick-axe](#digging) behind a plank wall.

## Hidden caves

Some floors hide small caves sealed in the rock beside them. Nothing leads to them: the only way
in is through a wall. They are there for whoever digs.

**Where.** On cavern, tunnel, and mine floors of a [dungeon](dungeons.md) only. A cavern or tunnel
floor has them 30% of the time, a mine floor 35%. A floor that has them tries for one or two. Each
cave is 12 to 60 cells of thin, twisting passage, at least two cells of solid rock from anything you
can walk to. Only the short passage out to its thin wall comes closer: one cell of rock.

**Chains.** One cave in four (25%) is a chain: one to three more caves lie behind the first, deeper
in the rock, each joined to the one before by a gap one cell wide.

**Finding one.** One wall of every hidden cave is thin: it lies between the cave and a passage you
can reach, one cell thick. [Search](searching.md#how-to-search) beside it (as for a
[secret door](doors.md#secret-doors), at the same difficulty) and *the wall here sounds hollow*.
A [vein](mining.md#veins) of ore always runs along the cavern wall next to that thin wall, so
whoever follows the ore ends there. The cave's own walls hold one or two more veins, of richer ore:
drawn as if the floor were 6 [danger levels](dungeons.md#who-lives-there-and-how-many) deeper.
Each time you arrive on its level until you have been inside, *a cold draught from the rock tells
of a sealed cave somewhere on this level*. Dig through the thin wall, blast it, or dig in
anywhere else if you guess well.

**What waits inside.** The dead: the spirits and skeletons of miners and adventurers buried there
long ago. Each cave holds one to three of them, drawn among those no stronger than the floor's
danger: a [skeleton](creatures.md#creature-skeleton) 6 times in 14, a
[skeleton warrior](creatures.md#creature-skeleton-warrior) 3 in 14, a
[skeleton archer](creatures.md#creature-skeleton-archer) 3 in 14, and a
[ghost](creatures.md#creature-ghost) 2 in 14, when the floor is dangerous enough for all of them;
those too strong for it are left out. In [Fyrdelf](dungeon-guide.md#fyrdelf) they are the
duergar's own dead: a [duergar warrior skeleton](creatures.md#creature-duergar-warrior-skeleton) 4 times in 10, a
skeleton 3 in 10, a skeleton warrior 2 in 10, and a ghost 1 in 10. A ghost drifts through walls and
may come out to meet you; the skeletons wait.

**What lies inside.** One or two finds in each cave of a chain: in the first, a
[magic item](magic-items.md#rarity) at least; in each one further in, a rare one. The last cave of a
chain holds a [chest](chests.md) of the level's depth, and with 60% one or two heaps of three
six-sided dice times five gold coins (15 to 90 a heap), and with 40% one or two loose gems. A lone
cave has no chest. About 15% of a cave's floor is glowing fungus, and up to two light crystals
stand at the ends of its passages.

See also: [Terrain](terrain.md), [Mining](mining.md), and [Searching](searching.md).
