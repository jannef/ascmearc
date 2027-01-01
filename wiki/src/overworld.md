# The overworld

The overworld is the map of the land at large. It is drawn at map scale: one cell is a journey,
not a pace, and each step takes real time.

## Travel

A step on the overworld crosses one square of the land, the square `>` takes you down onto. It
takes as long as walking across that square on foot, 120 paces of 6 seconds, and a quarter
longer: the map is never quicker than the walk. Open land and roads take 15 minutes a step at a
normal pace. Land that is hard going on foot, such as marsh, takes longer (the table below). Every other action takes its usual time, as anywhere else.
[Waiting](turns.md#what-actions-cost) takes 6 seconds, and so does entering a [location](overworld.md#locations) or a
[local area](#local-areas) with `>` (see [Turns and movement](turns.md)).
[Resting](resting.md#how-resting-works) passes an hour quickly all the same. Mountains, volcanoes, and open water cannot be crossed. A river can only be
crossed by a bridge or at a ford.

{{#include generated/terrain-overworld.md}}

> **Example: a road and a swamp.** At a normal pace, a step onto a road takes 15 minutes, and one
> onto a swamp takes 17 minutes and 15 seconds. When you are [burdened](burden.md#burden-levels), the
> road takes 18 minutes and 45 seconds.

Most land is crossed as quickly as a road, since a walker finds the open ways through a wood.
Swamp, farmland behind its fences, and hills are slower. The
[survival](skill-benefits.md) skill makes every journey quicker, by up to a fifth. The
[status bar](the-screen.md#the-screen) shows the name of the region you are in, here and in its
[local areas](#local-areas).

A long journey takes days, and you get [hungry](hunger.md#how-hungry-you-are) on the way, so take
[food](food.md#eating) (see [Hunger](hunger.md)). On the way you may
[meet someone](encounters.md): footpads, raiders, travellers, or animals. The longer you are out in
the wild, the more you meet.

## Sight by daylight and moonlight

Sight on the overworld is plain [line of sight](sight.md#line-of-sight) within a radius. The radius
depends on how high the sun is, at night on the moon and the last of the twilight, and on the
[weather](weather.md): rain shortens it, and clouds dim the moon. [Light](light.md#what-light-is), your eyes' threshold, and
[darkvision](vision.md#the-four-types) play no part. Mountain ranges and dense forest block sight;
ordinary forest does not. A gift that changes your sight by day or by night passes from the one to
the other bit by bit through dusk and dawn.

{{#include generated/overworld-sight.md}}

At night the overworld is drawn in a faint cold light, so the cells in sight stand out from the dim
[remembered](sight.md#memory) map, with the [moonlight](sun.md#moonlight) on top. See
[Sun, moon, and sky](sun.md).

## The Ascmearc

The overworld you play on is the Ascmearc's, 60 cells wide and 150 long. Its places, regions, names, and the
whole map are on [The Ascmearc](ascmearc.md).

## Locations

Some cells are **locations**: ways into other levels, such as a hall, a cave, or a
[dungeon](dungeons.md). Walking onto one tells you where it leads, and `>` enters it. You arrive on
the [stairs](terrain.md#stairs) that lead back, and `<` there takes you out to the overworld at the
location. On the land, a dungeon's way in stands right above the stairs it leads down to, anywhere
in its square, with the square's clearing round it. [Lytelscræf](dungeons.md#the-dungeons),
[Dēopgang](dungeon-guide.md#dēopgang), [Dēaþwīc](dungeon-guide.md#dēaþwīc), and three
[hidden](#hidden-locations) dungeons, have no way in to go down: their first cave or hall is on the
land, and `>` puts you before its mouth. Another kind stands on the land with the stairs down inside
it, and `>` puts you in sight of it: the ruins of [Fennmynster](dungeon-guide.md#fennmynster) and
[Brocenburg](dungeon-guide.md#the-lairs-of-the-wanted), the mounds of
[Cealdhlāw](dungeons.md#the-dungeons) and [Ælfhām](dungeon-guide.md#ælfhām), and the caves of
[Wyrtholm and Wulfeshol](dungeon-guide.md#the-lairs-of-the-wanted). What the place is like, and the
[experience](experience.md#earning-experience) for finding it, come with your first step into the
cave, the ruin, or the mound, whether you came by `>` or on foot.

A town, a village, a churchyard, or a wizard's clearing is a square of the land itself ([Local
areas](#local-areas)): `>` on its cell takes you down onto the land there. In a town, a village, or
a [steading](#steadings) you always arrive in the middle, whichever side you came from: on the
square, by the well, or in the yard. You walk out of it into the land around, or go back up as from
anywhere on the land ([Leaving an area](#leaving-an-area)).

### Hidden locations

Some locations are **hidden**. Until someone tells you where one is, its cell on the map is just
the land it looks like, a stretch of swamp or forest. Walking onto it is a journey through that
land, and `>` explores it like any other cell. [Searching](searching.md#how-to-search) does not find
one.

**Only a [quest](quests.md) reveals a hidden location**, or getting there another way. If you come
into the square of a hidden tower, over the land or with `>` on its cell, you mark the tower on your
map. Coming into a hidden dungeon marks its mouth on your map too, however you got in: through a
tunnel from the dungeon beside it, or by [digging](digging.md#digging) ("You mark … on your map.").

A dungeon you walk into from the land is hidden on the overworld only:
[Fyrdelf](dungeon-guide.md#fyrdelf), [Ūtgang](dungeon-guide.md#ūtgang),
[Fennmynster](dungeon-guide.md#fennmynster), [Ælfhām](dungeon-guide.md#ælfhām), and [the four
lairs](dungeon-guide.md#the-lairs-of-the-wanted). Its mouth, its ruin, or its mound stands open on
the land from the start. If you walk there and see the mouth, or the floor inside the cave, the
ruin, or the mound, you mark the dungeon on your map, and you may go in before anyone has told you
of it. Until you have found it, `>` on its cell sets you down as on any other cell; from then on,
before the way in.

A [quest](quests.md) that reveals one has its giver mark the place on your map, either as the quest
is given to you or as you hand it in ("… marks the old barrow on your map."). From then on the
overworld shows the way in at that cell, wherever you were when you heard of it, and it leads in
like any other location. The [quest log](quests.md#the-quest-log) may say in words where the place
lies. Hearing of it a second time changes nothing.

### Rumoured ways

Some people tell you the way to a place when you ask them about it. Godgifu at the inn in Cēaptūn
knows the way to the barrows, the marsh, the mines, the volcano, the pass, and the duke's seat,
Heretogaburg. You mark the way on
your map at once, wherever you are, and it takes no time.

Every cell you would have seen walking that way from the town [by day](time.md#days) goes on your
map as you would remember it. That is every cell within 9 cells of the way and in
[line of sight](sight.md#line-of-sight) from it, so hills and mountains still hide what lies behind
them. Asking again adds nothing. Each way is a line through its waypoints, starting at the town's
cell, (22, 10):

{{#include generated/rumoured-ways.md}}

A rumoured way shows only the land itself. A [hidden location](#hidden-locations) along it is a
stretch of swamp or hills like any other, as if you had walked past it. Only a [quest](quests.md)
reveals one.

## Local areas

On any other cell you can stand on, press `>` to come down onto the land and walk it on foot.
Every cell of the map is a square of land 120 by 120 cells, and the squares join into one land:
walk off the side of one square and you are in the next, with no edge in between. The map marks
every square you set foot in.

- A lake is deep water all the way across, a square of it. You can
  [swim](terrain.md#deep-water) in, but 120 cells of deep water with nowhere to rest is probably death.
- A river winds through its squares as a band of water 12 to 34 cells wide (half as many rows
  where it runs east or west, since a cell is twice as tall as it is wide), with land on both
  banks. Its middle is deep; a strip of running water along each bank can be waded. A bridge or a
  ford carries the road over. Swimming across is shorter than a lake, but still a risk.
- Mountains and the volcano are solid rock, a cliff where the land meets them. The foot of the
  cliff wanders into the land beside it, never along a straight line. You can
  [dig](digging.md) into them; inside, you are under a roof, out of the sun and the weather.
- The pass, Beorggeat, is a way cut through the rock from the road to the mountains' far side.
  Its far end is the way out of the march: [stepping out there ends the run](ascmearc.md#leaving-the-march).

- It is made the first time you go there, and stays as you left it afterwards.
- What it looks like follows the terrain of the cell and its neighbours: meadows, woods with
  clearings, [hills](#hills) rising in steps of crags, [farmland](#farmland) in fenced fields, [marsh](terrain.md#terrain-marsh) with pools and
  [reeds](terrain.md#terrain-reeds). There are roads, rivers, or lake shores where the overworld
  has them, [streams](#streams-and-springs) where water runs down to them,
  and now and then ponds, ruins, or [deer](creatures.md#creature-deer).
- Areas side by side fit together. The woods, crags, and pools of all the areas are cut from one
  big map, so a tree line or a line of crags that reaches the edge of one area carries on into the
  next. Near a border between two lands the woods thin out or thicken halfway, and a riverbank or
  lake shore runs on from one area into the next as one body of water, around corners too. The very edge of an area never
  changes once the world is made.
- **Where two lands meet, they mix.** The border is never a straight line along the edge of an
  area. The two lands interleave across a band, the mix thinning out away from the edge. The
  softer land (the one that gives more, below) sets how wide the band is. Each land gives up
  ground by its share, so the harder one holds its ground. Lands that give alike mix cell by cell;
  against a much harder land the edge is crisper. Forest scatters far into the grass, farmland
  ends raggedly by its hedges, and the rock of the mountains reaches a little way into the land
  at their foot (the table's last row), but no land ever reaches into the mountains. The border
  wanders in long, slow curves, a good way into an area, so a land's outline from above does
  not run along the areas' edges. Roads, rivers, and lake shores keep their shapes through it.
- Roads and paths meet across the edge. A road that leaves one area by its east side enters the
  next area's west side at the same place. Every side that borders another walkable cell has a
  gap of open ground two cells wide, and the next area has its gap at the same place. Neither
  lies under a river or a lake. Where a river crosses a side, each bank gets its own gap. A road that runs off diagonally crosses at the corner, and the
  corner is open in every area that meets there. A road that ends in an area runs on as a trail.
- Towards mountains the ground rises into crags that close most of that side. The edge of the
  world cannot be crossed.
- **Forests grow by age.** Old wood has big trees four or five steps apart on bare floor, with
  bluebells. Younger wood has trees three steps apart and a [bush](terrain.md#terrain-bush) on
  about one cell in five. The youngest wood is a thicket: bushes on seven cells in ten, slow to
  push through, and a tree every six steps or so. Where the trees open up there is a clearing,
  grassy in the middle.
- **Most forest trees are conifers:** [pines](terrain.md#terrain-pine) and dark
  [spruces](terrain.md#terrain-spruce), half and half in a forest, about two spruces in three in a
  dense one. Leafy [trees](terrain.md#terrain-tree) grow along the edge of the woods and round the
  clearings, and among the conifers: in a forest, four trees in ten of the young thickets and one
  in ten of the older wood; in a dense forest, three in ten and one in twenty. Leafy trees lose
  their leaves in winter, and then you can [see through them](weather.md); conifers block your
  sight all year.
- **Trails run through the woods.** They link the places animals go: the clearing in the middle,
  each gap at the edge, the bank of each pond and stream, and the largest clearings (up to 6 in a
  forest area, 2 in a dense forest). Each trail is one cell wide, takes the easy way round
  thickets, and meets the others; where two places are close through the trees but far apart
  along the trails, a forest has up to 2 more trails between them and a dense forest 1. A dense
  forest also has more woods and more thicket than a forest.
- A wood may hide a [boar](creatures.md#creature-boar), a deep wood a
  [lynx](creatures.md#creature-lynx), and the hills a [badger](creatures.md#creature-badger). These
  wild beasts leave you be unless you fall on them, and they are the kinds a ranger may keep as a
  [companion](companions.md#companions).
- You arrive on the side you walked onto the cell from (on the road if you came along one), or in a
  clearing in the middle if you did not walk there. In a [town, village, or steading](#locations) you
  always arrive in the middle.
- Press `<` to go back up to the map, at the cell of the square you are in
  ([Leaving an area](#leaving-an-area)).
- Inside, a step is a pace again, not a journey: 6 seconds on open ground. By day the
  [sun and sky](sun.md#sky-light) light the area, under the same [weather](weather.md) as the
  overworld. At night only the [moon](sun.md#moonlight) lights it. Under a bright moon and a clear
  sky you can dimly make out the open ground; otherwise it is dark, so bring your
  [lantern](lantern.md).

How far each land gives where it meets another (for the mountains, how far their rock reaches). Where two meet, the band is as wide as the larger
of the two, split between them in proportion to what each gives.

{{#include generated/overworld-borders.md}}

## Plains and grassland

The plains and the grassland are open country. You can see a long way, and what stands there
stands where the ground puts it. The land rises and falls in long, low waves, and these waves run
on from one area into the next.

- The **lowest hollows** hold [still water](terrain.md#terrain-water), never in the two outermost
  rows or columns of an area.
- The **hollows** are green [grass](terrain.md#terrain-grass), with beds of
  [wildflowers](terrain.md#terrain-flowers) ringed by [buttercups](terrain.md#terrain-buttercups).
  Copses grow only in a hollow, unless a forest lies next door: then its edge carries on into the
  open. Seven copse trees in ten are conifers (pines in young growth, spruces elsewhere), the rest
  leafy [trees](terrain.md#terrain-tree).
- The **slopes** have patches of [tall grass](terrain.md#terrain-tall-grass).
- The **crests** are [dry grass](terrain.md#terrain-dry-grass), with a
  [boulder](terrain.md#terrain-boulder) now and then. A lone tree stands on a top: a crest higher
  than everything in an oval 16 columns and 8 rows out from it, unless a road, a ruin, or the
  clearing in the middle is there, or the top lies in the two outermost rows or columns of an
  area. So no two lone trees stand that close to each other.

The grassland is wetter, with more still water and more flowers. The plains have more
crest. The heights below are on a scale from 0, the lowest ground, to 1000, the highest:

{{#include generated/overworld-open.md}}

## Hills

The hills rise in steps. The ground is a set of flat shelves, each a little higher than the one
below, and wherever a shelf meets a lower one there is a [crag](terrain.md#terrain-crag), a wall
of rock you cannot climb. You walk along a shelf looking for the way up. The shelves and crags
run on from one area into the next.

- Each line of crags has a **break**, a ramp of
  [rocky ground](terrain.md#terrain-rocky-ground) through it where it is thinnest: one for every
  30 cells of its length in the area, or part of 30. A break never lies within two cells of the edge,
  so every shelf of an area can be reached from inside it.
- At the foot of a crag lies scree: bare rocky ground with a
  [boulder](terrain.md#terrain-boulder) here and there. Just beyond the scree, on the back of the
  shelf, stand a few [pines](terrain.md#terrain-pine). The rest of a shelf is patches of
  [grass](terrain.md#terrain-grass) and tall grass, with woods where the land is wooded.
- The top shelf may hold a [standing stone](terrain.md#terrain-standing-stone).
- Where the hills meet another land, a line of crags ends where the hills give way ([Local areas](#local-areas)).

The heights below are on a scale from 0, the lowest ground, to 1000, the highest. Below the first
height is the lowest shelf.

{{#include generated/overworld-terraces.md}}

## Streams and springs

Streams in the wild follow the lie of the land on the overworld map, and water always runs
downhill. Rivers and lakes are the lowest ground, then swamps, plains and grassland, forests,
hills, and highest of all the mountains and the volcano. Each land's cells stand at a height
somewhere in its range (the table below), and a mountain stands higher the further into its range
it lies.

The land rises away from the water. Each area on the shortest way over land from a river or lake
climbs between 2% and 10.4% of its land's range, gently in some stretches of the world and
steeply in others, until the top of the range. So the ground rises smoothly from one area to the
next.

Water runs from every cell to its lowest neighbour, on its way to a river or lake. It runs over
land, roads, and mountains, but never through a town, a dungeon's mouth, or any other location,
nor across a bridge, a ford, or the pass. It never runs into higher ground: a hollow fills up
until it spills over its lowest side, and the water runs on from there. Hollows form where a lower
land, such as plains, is walled in by a higher one with no river or lake inside. A stream that
crosses an area in a hollow runs through a pond there and on out of it.

- A **spring** rises in some cells, more often in hills and mountains than on the plains (the table
  below). Its stream runs down from cell to cell until it reaches a river, a lake, a swamp, or a
  pond.
- A stream crosses from one area into the next at the same place on both sides of the edge,
  through the middle of a side, never at a corner. It can come down out of the mountains into an
  area, but it never runs up into them. It runs into a river or lake along an area's side.
- Where streams meet they grow: a stream is as many cells wide as there are springs above it, at
  most three.
- A stream is always [shallow water](terrain.md#terrain-shallow-water), so you can wade it
  anywhere. A road crosses it on a bridge.
- A swamp swallows every stream that reaches it. A stream that finds no lower ground ends in a
  pond: in a valley walled in by mountains, or in land walled in by towns, bridges, fords, and
  other places water goes round.

The height of each land's cells, and the chance of a spring in one cell of each land and of a
pond or ruins in one of its areas (a pond of its own, besides any a stream ends in):

{{#include generated/overworld-lands.md}}

## Swamps

A swamp is pools and the ground between them. Where the land lies lowest there is
[shallow water](terrain.md#terrain-shallow-water), and in the middle of the bigger pools
[deep water](terrain.md#deep-water). Deep water never comes right up to dry ground: there is
always shallow water to wade around it, and it never lies on the edge of an area.

- Around the pools is [marsh](terrain.md#terrain-marsh) with [reeds](terrain.md#terrain-reeds).
  Higher up are grassy hummocks, with [trees](terrain.md#terrain-tree) where the woods reach and
  [dead trees](terrain.md#terrain-dead-tree) here and there.
- Pools in the same low ground are joined by narrow channels of shallow water, which wind along
  the lowest ground between them. A hummock is never cut by a channel.
- **There is always a mostly dry way across.** From every way into a swamp area, a path leads to
  the middle that keeps to dry ground where it can and never wades more than 3 cells of water in
  a row. It winds with the land, so it is seldom the shortest way.
- Pools, reeds, and hummocks run on from one area into the next, like the woods of other lands.

How often things grow on a swamp's ground:

{{#include generated/overworld-swamp.md}}

## Farmland

Round Cēaptūn and Holtwīc the land is farmed. Farmland is fields in blocks, with lanes between
them. Someone owns this.

- **The fields lie in a grid.** Their edges are straight lines across the whole land, so a field
  that runs off one area carries on into the next, and its hedge or fence meets itself at the
  edge. A field is about 18 cells wide and 9 rows deep.
- **Each field has one use.** Most are arable: cut into strips 3 rows deep, each strip
  [ploughland](terrain.md#terrain-plough), [stubble](terrain.md#terrain-stubble), or
  [barley](terrain.md#terrain-crop). The rest are pasture (grass), fallow (tall grass and flowers),
  or an orchard (trees in rows). Ploughland and barley are slow to cross.
- **Each field is closed in** by a [fence](terrain.md#terrain-fence), a
  [drystone wall](terrain.md#terrain-drystone-wall), or a hedge of
  [bushes](terrain.md#terrain-bush). Where farmland meets another land, the fields end raggedly
  near the edge ([Local areas](#local-areas)).
- **A field no lane runs into has a gate** ([closed gate](terrain.md#terrain-gate-closed)), never on
  the very edge of an area. It opens onto a lane, or onto a field whose own gate leads on to one, so you can
  always walk from the lanes to every field. A field cut by the edge of an area has a gate on each
  side of it.
- **Lanes** run between the fields, one cell wide. Each farmland area has one lane that leads on
  towards the nearest road or town, by the shortest way over the farmland. The lanes of the areas
  further out join it, so the lanes branch out from the roads like a tree. In an area, the lanes meet
  in the middle (or at the road, if one passes).
- **A lane keeps to the field edges.** It runs beside the hedges, fences, and walls, turns at right
  angles, and goes into a field only as far as it has to. It crosses a field's edge straight on.
- Now and then a field holds a barn or a byre instead of ruins. There are no deer.

How often a field has each use and each boundary:

{{#include generated/overworld-farmland.md}}

## Steadings

A **steading** is a lone farm. It is a [location](#locations), drawn `⌂` on the map, and `>` on it
takes you into the farm. You arrive in its yard. The farm fills its own area: the land around it
is like the land next to it, and you walk on out of it into the next square, as anywhere on
the [land](#local-areas). Like every location, its square is safe: nobody is
[met on the way](encounters.md#the-chance-of-meeting-someone) there.

- **The farm** is a house and one or two outbuildings (a barn, a byre) round a yard of trodden
  earth. Beside the house are a fenced garden, in beds of [barley](terrain.md#terrain-crop) and
  [ploughland](terrain.md#terrain-plough), and a fenced orchard of trees in rows. Sometimes the
  house has burnt down.
- **Two to four fields** lie round the farm, each closed in by a [fence](terrain.md#terrain-fence),
  ploughed in strips or left as pasture. Every garden, orchard, and field has one
  [gate](terrain.md#terrain-gate-closed), on its side towards the yard.
- **The farm stands on dry, level ground**, never near the edge of its area, and near water: a
  stream if one runs close, else a pond dug beside it.
- **A road that leads to a steading ends in its yard**, and a track runs on from the road round the
  fields to it. With no road, a track runs from the yard to the nearest way out of the area.
- **The land round the farm is grazed**: for 8 cells all round, no bushes or tall grass grow.

- **A farm with people** has them at home when you arrive: in the house, the yard, the barn, the
  garden, or the orchard, each where they belong. They stay at the farm and are friendly. You can
  [chat](npcs.md#chatting) with them and ask them about their farm and the country round it.

The Ascmearc has four steadings, and a household lives at each
([The steadings](ascmearc.md#the-steadings)).

## Leaving an area

There is no edge to walk off: the land goes on. To go back up to the map, press `<` anywhere on the
land (except on [stairs](terrain.md#stairs) up, which you take as usual). You are on the map at
the cell of the square you stood in, in 6 seconds, like taking [stairs](terrain.md#stairs),
**unless an enemy is about**. An enemy is about if there is:

- any creature [hostile](creatures.md#factions) to you that you can see, however far away, or
- any [hostile](creatures.md#factions) creature you cannot see that is within **10 steps** of you, a
  diagonal step counting as one. Steps are counted along a way to you: round walls and rock, over
  water, and through windows and doors, shut ones too. It counts awake or asleep. One with no way to you does not count,
  unless it can pass through walls: then the 10 steps are straight.

Creatures that are not [hostile](creatures.md#factions), such as townsfolk, merchants, and
[deer](creatures.md#creature-deer), never stop you. If an enemy is about, you are told "You cannot
slip away with enemies about." and no time passes. Fight, or get away from them first.

While you stay on that map cell, the land below waits for you. Press `>` there and you come back
down on the very cell you left, with everything as it was: a [fire](fire.md#how-it-spreads)
still burns, a creature stands where it stood, and your
[footprints](weather.md#tracks-and-melted-patches) are still in the snow. Once you walk on to
another map cell, the land is left behind. What was there still waits for you when you return,
but your footprints are gone, and you come down at the edge you walked in from. In a
[town, village, or steading](#locations) you come down in the middle both times, and at a dungeon
you walk into, such as [Lytelscræf](dungeons.md#the-dungeons), before the way in.

Underground and on the overworld itself, `<` still needs [stairs](terrain.md#stairs). Climbing up
out of a town's cellars or a tower brings you back onto the land, on the stairs you went down.

See also: [Encounters on the way](encounters.md), [The Ascmearc](ascmearc.md), and
[Weather](weather.md).
