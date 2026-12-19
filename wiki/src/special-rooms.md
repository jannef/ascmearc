# Special rooms

Now and then a room of the dungeon is not like the others. A **special room** holds a reward,
a danger, or something to use: a place to [heal](healing.md#how-fast-you-heal), a hoard, an
altar.

This page lists every kind. Some have pages of their own: [Teeming dens](teeming-dens.md), full of
sleeping creatures; [Altars, forges, and springs](altars-forges-springs.md), the rooms that
hold something to use; and [Cursed rooms](cursed-and-hallowed.md), where the dead rise.

## Finding one

The first time you step into a special room, a message tells you what it is:

```
You feel at peace here.
```

From then on you know the room. [Look mode](controls-prompts.md#look-mode) names it on any of its floor
you see or remember ("A stone floor in a sanctuary.", "You remember a stone floor here, in a
sanctuary."). Before you have been inside, it is just a room, though you may notice something odd
about it from the doorway, such as a faint warm glow. Some rooms give themselves away from outside:
the first time you see any part of one, a line hints at what lies there.

A generated level has a special room one time in three, and never more than one, though some
[dungeons](dungeons.md) allow more. The kind is drawn first, then tried in the level's rooms until
one suits it. In the rooms-and-corridors levels it is a whole room, walls and doors included, but
never the room you arrive in. In the caverns it is a patch of the cave, well away from where you
arrive. In a castle a room with a part to play comes first, as its own kind: its chapel is an
altar room, its armoury an armoury, its smithy a forge. Cēaptūn's Mynster is a sanctuary.

## By dungeon

Each [dungeon](dungeons.md) may have odds of its own, and some of its levels other odds again. A
dungeon may favour one kind of room, ban another, or never have a [shop](shops.md).

- "A level has one" is the chance that a level has a special room, and again for each further one
  up to "At most a level".
- The kind of room is then drawn. The rooms a dungeon favours keep their fixed share of the draws,
  and a room it bans never comes. Every other room comes by its weight in the table of rooms
  below.
- "A shop" is the chance that a rooms-and-corridors level has one, if one of its rooms suits (see
  [Shops](shops.md)).

{{#include generated/branch-odds.md}}

## The rooms

"Weight" is how often a room is drawn against the others. "Share" is the part of all draws it gets
where a dungeon favours or bans nothing. "Only" says where it can come at all.

{{#include generated/special-rooms.md}}

- **Sanctuary.** A place of peace with a faint warm glow, enough to see by. You
  [heal](healing.md#how-fast-you-heal) much faster while you stand in it (see
  [Hit points and death](hit-points.md#getting-hit-points-back)). Creatures [hostile](creatures.md#factions) to you will
  not step in; they stay outside, waiting. They can still strike at you across the threshold if
  you stand in the doorway, and shoot at you from outside. Creatures that are not hostile to you
  come and go as they please.
- **Hearth-warmed room.** Rooms kept warm by braziers: 12 °C warmer than the level around them.
  You never find one on a new floor. They are the wizards' homes at the tops of the
  [towers](ascmearc.md#drȳtorr), whose balconies outside stand in the weather.
- **Teeming den.** A room full of sleeping [creatures](creatures.md) and the things they have
  gathered. You may smell it before you see it, and you hear it when you step in. See
  [Teeming dens](teeming-dens.md).
- **Armoury.** Racks of old arms along the walls, and [animated](animated.md) arms and armour
  asleep among them. See [Teeming dens](teeming-dens.md#homes-of-animated-things).
- **Treasure room.** Wealth nobody has touched in a long time. Inside lie one or two chests of the
  level's depth (see [Chests](chests.md)), two to five heaps of [gold](shops.md#money) coins (three
  six-sided dice times two coins: 6 to 36 coins a heap), and one to three loose [gems](gems.md)
  (more with a talent that finds gems: see [Coins and gems](wealth.md)).

  Every door of it is a [secret door](doors.md#secret-doors), so you must
  [search](searching.md#how-to-search) the walls to find the way in, or [dig](digging.md#digging) in.
  In a cavern it is a box cut into the rock with one hidden door. Nothing guards it and nothing
  seals it: its only dangers are its chests' [traps](traps.md#finding-traps) and the time it takes
  to find. Each time you arrive on its level until you have been inside, *something tells you
  there is wealth hidden on this level*.
- **Greater treasure room.** A fortune walled up in the rock. Inside lie two to four
  [chests](chests.md) of the level's depth, four to ten heaps of [gold](shops.md#money) coins (four
  six-sided dice times five coins: 20 to 120 coins a heap), and two to six loose [gems](gems.md).

  It has **no door and no corridor at all**: nothing leads there, and the only way in is through a
  wall. One of its walls, beside a passage you can reach, is always thin. Search beside it (as for
  a [secret door](doors.md#secret-doors), at the same difficulty) and *the wall here sounds
  hollow*. Look at it and it is a hollow stone wall. Dig through it with a pick-axe, or
  [blast](digging.md#explosions) it open (a [scroll of fireball](scrolls.md#scroll-of-fireball)
  does it). Any other wall of it can be [dug](digging.md#digging) too, if you guess well. Without a
  digging tool or a blast you cannot get in, so come back with one.

  Nothing the level needs is ever inside, no [trap](traps.md#finding-traps) is hidden in it, and
  no creature wanders in. Each time you arrive on its level until you have been inside,
  *something tells you a fortune lies walled up on this level*.
- **Hidden cave.** A small cave sealed in the rock of a cavern, tunnel, or mine floor, sometimes
  a chain of them, made apart from the other special rooms. Like a greater treasure room it has
  one thin wall that sounds hollow to a search, and the dead wait inside. You are told of it
  when you arrive on its level. How often, what it holds, and who waits there: see
  [Hidden caves](digging.md#hidden-caves).
- **Tempting hoard.** Three items lie on its floor, better than the level's own (three item levels above it), and no one guards them. Now and then a loose [gem](gems.md) lies there too (see [Coins and gems](wealth.md)).

  The moment you pick anything up inside, the room seals. Every door of it slams shut and locks
  ("The doors slam shut!"); a door with something in the doorway stays open. Two to four creatures
  [hostile](creatures.md#factions) to you, a step more dangerous than the level's own, appear at
  the room's edges, where you cannot see them if there is such a place. The
  [locks](doors.md#locked-doors) are of the level's depth, and no key but a
  [skeleton key](doors.md#keys) fits. [Pick](doors.md#picking-locks) them,
  [kick](doors.md#kicking-a-door-open) the doors in, or fight. A cave chamber has no doors, so there only the
  guardians come. A room seals once.
- **Cursed room.** The dead do not rest in it. You never find one on a new floor: only the spell
  [Defile](magic.md#spell-defile) makes one. See [Cursed rooms](cursed-and-hallowed.md).
- **Altar room.** An altar stands in the middle of the room, hallowed, old, or unhallowed (see
  [Altars](altars-forges-springs.md#altars)), and a faint glow rises from it; you notice it from
  the doorway. Stand on it or beside it and you may [pray](abilities.md#ability-pray) (see [Praying at an altar](altars-forges-springs.md#praying-at-an-altar)).
  Only rooms of 9 floor cells or more can be one.
- **Forge.** A cold forge with an old anvil in the middle of the room; you smell soot and cold
  iron from the doorway. Stand beside the anvil and you may [temper](altars-forges-springs.md#forges)
  metal arms or armour you carry. Only rooms of 9 floor cells or more can be one.
- **Spring.** Clear water in an old stone basin. [Drink](altars-forges-springs.md#healing-springs) from
  it, mostly to your good, until it runs dry. Only rooms of 9 floor cells or more can be one.
- **Scriptorium.** Shelves of rotting scrolls stand in the middle of the room (shown as `≡`), and
  you may smell the dust and old vellum before you see it. Two to four [scrolls](scrolls.md) lie on
  its floor, unread, of the kinds the level would give anyway. Only rooms of 9 floor cells or more
  can be one.

See also: [Dungeons and danger](dungeons.md) and [The dungeons one by one](dungeon-guide.md).
