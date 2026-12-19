# The overworld and local areas

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/07-generation.md. Keep it current with the code, as CLAUDE.md says.

A campaign's overworld (the showcase's is
`assets/campaigns/showcase/levels/overworld.toml`) is its one level of kind `overworld`
(`Content::overworld_of(campaign)`; a run's local areas are its campaign's, `docs/dev/campaign.md`) (`LevelKind::Overworld`: a step's base time is walking the terrain's square on the walk, its
`walk_percent` of 120 steps of 6 s, slowed by the map's percent, `TerrainDef::map_step`,
docs/dev/time.md; every other action, waiting and `>` included, the usual 6 s).
Its locations are stairs-down terrain (`hall`, `cave_mouth`, `dungeon_entrance`) whose legend `to`
names the level; the level's `<` with `to = "overworld"` leads back to the location (`World::travel`
arrives on the stairs leading back). **`>` on any other cell comes down onto the walk**, the
surface `world:0` (below, "The map and the walk", #3427, the design's O17b), in that cell's square:
every run of a campaign with an overworld walks it, made empty as the run first comes down
(`World::surface_ready`). A square the walk makes is `Content::surface_square`: land (`local:x,y`,
`content/overworld.rs`: `local_area_id`, `parse_local_area`, `Content::local_area(campaign, id)`,
valid where the terrain has a `local` ground and a land or road `landscape`; a location only where
its terrain has a `local` ground, a **steading**, below), a crossing, the pass, a location's
square, or a hand-made level's. The player comes down on the side they walked onto the cell from:
`WorldState::overworld_step` (the last overworld step, cleared by any level change) picks the side
and `mapgen::local::arrival` the edge cell of the square (road first, then dry, open ground near
the middle of the side); without a step, on the walkable cell nearest the square's middle. There
is no edge to leave a square by: a step off it is a step into the next. The square generator
(`mapgen/local/`, below) makes them at `local::SIZE`, 120 × 120, a chunk.
A dungeon's location still leads into its level by its stairs (its floors are outside the world
until the underground goes live, U3). **A hand-made level placed on the surface** (`data/world.toml`:
Cēaptūn, Holtwīc, Līctūn, the towers' clearings) is its square there: `>` on its map cell comes
down onto the walk in the square, and its floors' way up (Līctūn's crypt, a tower's first floor)
comes out there, on its stairs that lead back down, else at the level's player start
(`World::placed_on_walk`, `World::placed_arrival`, `world/levels/walk_map.rs`; `take_stairs`). A
run that starts on such a level or on a local area (a dev scenario: `ceaptun`, `drytorr`, `forest`)
keeps it as a level of its own, off the walk, with no edge to leave by (`surface::level_at` finds
it there first); on a placed level `<` goes up to the map at its square, a local area has no way
up. The quick leave
(#474; `world/levels/quick_leave.rs`): `Action::Ascend` with no
stairs up underfoot on the surface goes to the campaign's map at the square under the player
(`World::walk_exit`, `World::leave_to_map`, priced as `Stairs` by the dispatch) unless
`enemies_about`: an actor on the level with
`Stance::Hostile` toward the player that `Perception::sees_actors_at`, or any within
`[quick_leave] reach` (`data/rules/tuning.toml`; 10, Chebyshev) unseen; ground truth, read as a rule. Refused, it says
`QUICK_LEAVE_REFUSED` and spends nothing. `take_stairs` calls it in its "no way" branch, so stairs
underfoot win and dungeons and the overworld are untouched. Tests: `world/levels/quick_leave_tests.rs`.
The edge rule (#803), arriving opposite where you left (#2698), and the edge exit of local areas
and hand-made outdoor levels went with the walk (#3427): nothing is left by its edge.
Sight on the overworld is line
of sight within `daylight::overworld_sight` (day 9, twilight 5, night 2 plus one per
`MOONLIGHT_PER_CELL` of `Sky::moonlight`, at most `SIGHT_MOONLIT` 4), ignoring light. The
overworld is sky-exposed (sun, moons, and sky, like outdoor levels); `daylight::overworld_night`
tops its ambient light up to the faint `OVERWORLD_NIGHT` where the sun's sky falls short
(moonlight comes on top), so cells in sight stand apart from memory at night (local areas get
none). Regions (`[[region]]` in level
files, `LevelTemplate::region_at`, `PerceptionView::region`) show in the status bar. Unlike
`vast.toml`, the overworld map is hand-authored: edit the file directly (keep every walkable cell
inside a region; a test checks).

Local areas are generated in `mapgen/local/`, each land by its table in `assets/data/lands.toml`
(`content/lands.rs`, `Content::lands`, #2686): its `generator = { kind = ... }` (how it grows: `open`, open
country, for plains and grassland, `open.rs`, with its own levels; `woods` for forest and dense
forest, `woods.rs`, with its numbers, below; `terraces` for the hills, `terraces.rs`, with its
own numbers; `fen` for the swamp, `fen.rs`, with its numbers, below; `fields` for farmland,
`farm.rs`, with its numbers, below), its `levels`
of the world fields (canopy, age, height, wetness),
its `springs` per thousand cells (#2699), its chances of a pond and ruins, its
deer, its wild beast (`beast = { creature, count }`: a forest's boar, a dense forest's lynx, the
hills' badger, none or one, grazed as the deer after them so the land and herd are unchanged), and
its glade. The pond, ruins, deer, and beast, and the lone trees, bushes, and boulders `cover.rs`
scatters, are counted per 80 × 40 cells: a square of another size has as many per cell
(`Land::per_cells`; #3027), so the continuous world's 120 × 120 squares (design
`docs/design/continuous-world.md` §3.1) have 4.5 times as many as an 80 × 40 area once did.
The square's size is a parameter (`Setting::size`; the game's is `local::SIZE`, 120 × 120, a chunk;
`local::generate_sized` and `ascmearc-cli sweep --area-size` make another). Every land (plains, grassland, forest, dense forest, hills, swamp, farmland) needs a table and a
road, river, or lake may have none (a road cell is made as the land of most of its neighbors);
the loader refuses either, naming the table; each land has an `elevation` range,
above 0 and below the mountains', which the loader checks; one more table, `[mountains]`, holds the
springs and the elevation (at the foot, and the `rise` per cell further in) of the cells neither
walkable nor water (mountains, the volcano); without the file the lands are
`Lands::default`, the file's numbers. `mod.rs` (`Setting`: the cell's
landscape and its neighbors' roads, rivers, lakes, and land, read from the overworld; the attempt
loop, glade, ruins, deer, and the beast; `ruins_of`: a land some outdoor vault names in its
`lands` stamps only those, farmland's `barn` and `byre`, and the other lands only the vaults that
name no land; `lands` is refused on a dungeon vault and a level, and must name lands), `kit.rs` (the terrain and creature ids it
builds with, checked when content with an overworld loads), `noise.rs` (integer value noise and
quantiles: "this share of the area"; **world fields**, `World::field`, whose lattice values are
`rng::lattice` hashes of the seed, the field's name, and the lattice point's world coordinates, a
cell `(x, y)` of overworld cell `(cx, cy)`'s `w × h` square sampling at `(cx × w + x, cy × h + y)`, so
squares side by side read one unbroken field; an octave's lattice column and easing are worked
out once per column and its row and easing once per row, the same integers as one cell's alone,
#3414), `fields.rs` (the canopy, age, height, and wetness
fields against the land's levels, blended halfway towards each land neighbour's over the nearest
third, a road neighbour counting as the land it is made as, a mountain or the volcano by its
terrain's `levels`, low in rock, so crags close most of that side: woods, pines, crags, pools;
**the corner rule**, #2700: a neighbour's weight is its share across the columns times its share
across the rows, so at a corner the four squares weigh a quarter each and read it alike), `land.rs`
(the canvas with per-cell `Claim`s: `Rim` the rim, `Fixed` water, roads, ruins; `Clear` glade,
banks, roadsides, no obstacles; `Free`; and **the rim rule**, #2697: the courses, the river and
lake bands, the streams, and the road, are laid first, the bands as world functions and the
streams and road from the area's `courses/<id>` stream, the same in every attempt; then `seal_rim` claims
every other rim cell `Rim` and `Land::set` leaves the whole rim alone, so only the field passes,
`set_by_field`, write it, from world fields and hashes of the world cell: a retry never changes
an edge, and the join and trails never reach it), `water.rs` (river and lake
bands, ponds, streams, winding courses; **the bands are one world function** (`water::Bands`, #3352): a cell's depth in a lake's band is a world `lake_width` field (16 to 22 columns) plus the world `bank` field's wander (up to 8 in or out) less its distance to the nearest lake's square around (every side and corner, a row counting as two, rounded about a corner); **a river's band** (#3433) runs along the river's **course** (`course.rs`: drawn from the map alone; each river or crossing square runs down to the neighbour closest to its flow, squares side by side across the river whose downs lie as far apart or meet are one cross-section, its node the middle of its squares, the nodes joined to the ones they run down to and smoothed three times along those lines (a river's node never toward a brook's, so a brook joins a river without bending it), a course with nowhere to run on ending in its lake's square and one rising nowhere coming out of the mountain, the map's edge, or the lake behind it; a placed level's square with a **watercourse** (`content::Watercourse`, #3602: running water off two edges of its map) is a cross-section of its own on the course of the river the map runs into it, flowing the way the watercourse leaves, its node fixed between the watercourse's ends and the course running into a point 8 cells straight out from its end in (`course::LEAD`), on through the level, and on from the point 8 cells out from its end out, those pieces' ends **held**, so the river runs on through the level as its own water and enters and leaves it along the level's own water, Cēaptūn's mill race; a watercourse is a brook's or a river's as the course that runs into it is), a cell's depth in it the world `river_width` field (9 to 14 columns from the course to either bank) plus the `bank` field's wander (up to 3) less the distance (a row counting as two) from the course to the cell moved off it by the world fields `river_wx` and `river_wy` (up to 30 columns and 15 rows, octaves a square tall), so the river winds as one band some 20 to 30 columns wide through its squares, land on either side, and turns, meets another, and runs into a lake where the map's squares do; **a brook** (a cross-section whose river squares are all of a terrain the map walks, `brook`, Mylenburna; a crossing's squares have no say, so a section of crossings alone, a bridge's, is never one) is 3 columns from its course to either bank, so never deep yet never broken, and winds up to 12 columns and 6 rows; a piece of the course with a held end winds less within 40 columns of that end, in step with the distance, to none at the end (`water::CALM`, inside `water::REACH`), so the band meets the level's water exactly, and every other piece winds in full; each cell takes the deepest of the course's pieces; both read over the square and 2 cells around it, the course only where it comes within `water::REACH` of the square; nothing of the square itself goes in, so two squares give one answer for one world cell and the water runs on across a chunk line as one body, whichever square lies across; a square with no lake around and no course near makes none of the fields (#3408); a band's water more than 3 columns in, or beside a lake's square, is `deep_water` where all eight neighbours are water (a band's, or a lake's square, the fill, deep in every cell), asked of the same function beyond the rim, so deep meets deep across every chunk line, a river's band is deep in its middle with wadeable running water along both banks, and the shore stays wadeable where it is a real shore (#1020, #3343); still or running water the deep closes off in the square, the rim's too, and an islet of a band (ground the deep rings, its bank a dip) are deep as well, so the first attempt's join never meets a pocket it cannot reach; ponds and streams have none (a fen's pools have their own, `fen.rs`); `water::streams` lays each stream port's stream, its rim cells and a stub three cells straight in, winding to a meeting place in the middle half (in a river's square, to the river's water nearest its stub, which it joins), as wide as at its port, `shallow_water` laid `Fixed` and never over a band, so a stream never blocks a way and a road over it is a bridge; a spring rises at the meeting place, and a stream with nowhere lower ends there in a pond of still water), `fall.rs` (the **fall** router, #2699, #2781, design §7.4: water runs downhill; every overworld cell carrying water has an integer elevation, water 0, a land cell in its land's `elevation` range, its place there a slope summed along its breadth-first way over the land to the water (20 to 104 thousandths of the range per square, by the world `elevation` field, octaves of 6 and 3 squares, at its square's middle; a cell the way never reaches at the top), so the land rises smoothly away from the water and only a lower land walled in by a higher one makes a hollow, a mountain or the volcano the `[mountains]` elevation plus `rise` per step into its range, so above every land; land, roads, and mountains carry water, not locations, bridges, fords, or the pass; a priority flood from the water, lowest first, ties by an `rng::lattice` hash, reaches each cell from its lowest neighbour, its water level the higher of its elevation and that neighbour's level (a dip filled to where it spills; a square whose level stands above its elevation, carrying a stream, gets `pond` with its stream out as well, so the stream runs through standing water and is never seen to climb); a cell's down is that neighbour, so no stream ever runs to a higher level, except from land into a mountain, which is none: a valley walled in by mountains ends its streams in a pond, as does a cell the flood never reaches; so mountain water comes down onto the land and never goes back up; a run of the world makes it once, as the world is made or loaded (`World`'s, not state, made in `World::assemble` and handed to the worker; debug builds check it against a fresh one as each square is made, #3415), and a local area of the map makes its own; a spring where a hash of the cell is under its land's `springs`, a road cell's land the one it is made as; a stream's width on an edge is the springs above it, one to three; a swamp ends every stream that reaches it, and a cell with nowhere lower ends it in a pond; `Fall::at` gives a square its streams in and out, its spring, and its pond, and a river's square only the streams that run into it, #3433), `road.rs`, `open.rs` (**open country**, #2702, design §6.2: plains and grassland by the lie of the land, a
world field `lie` of long low waves read over the square and `open::SIGHT` beyond it, against
the generator's `water`, `hollow`, and `crest` levels: still water in the lowest hollows, `Fixed`
and two cells off the rim; green grass, flowers (a fine `blooms` field above `flowers`) and
buttercups at a bed's fringe in the hollows; patches of tall grass (`sward`) on the slopes; dry
grass on the crests, a boulder where a hash of the world cell is under `boulders` per thousand,
and a lone tree on each top, a crest cell above every cell within `SIGHT` (16 columns, 8 rows),
ties by a hash of the world cell, so no two tops see each other; the woods, `cover.rs`'s
`plant_woods_where`, grow only in the hollows (copses), on the rim (the common rule), and where a
woodier neighbour draws the canopy level below the land's own; every pass a world function, the
ground cover on the rim, the water, boulders, and lone trees off it; `open_tests.rs`), `terraces.rs` (**terraces**, #2703, design §6.3: the hills; the lie of the
land, the world field `lie` of long low waves open country reads too, read over the square and
`terraces::MARGIN` cells beyond it and cut at the generator's three `shelves` levels into four
shelves; a cell beside a lower shelf (of its eight) is a crag, so the crags on the rim are a
function of the world and meet across the edge; at a crag's foot on the low side scree, the land's
rocky ground with a boulder by a hash of the world cell under `scree` per thousand, two and three
cells out a pine under `pines`; grass in patches of fine world fields on the rest; the common
woods, off the scree; a standing stone on the top shelf under `stones`; each crag line, as it
stands in the square, gets breaks, ramps of rocky ground across it from one shelf to
another, at least one per `terraces::BREAK_EVERY` (30) cells of its length inside the rim, each
the thinnest in its run of the line (the fewest crag cells, at most four, crossed by steps
across the rows and columns; ties by a hash), cut two cells or more from the rim and
kept `Clear` with the cells they lead to, so `reach::join` reaches every shelf; towards another
land a crag line ends where the hills' cells do, in the border's band (`borders.rs`); no fixtures, so no `place::blocking`:
crags, boulders, pines, and stones are `Free` terrain the join may clear; `terraces_tests.rs`),
`borders.rs` (**land borders**, #3503: where squares of two lands meet, they interleave across a
band; `borders::lands` is a cell's land from the seed, the map, and its place alone, the one
answer the generator and forage and fletching read, `land_at`; the band of a column's border is
decided with the squares of the cell's row, a row's with those of its column, a cell both would
take going to the one it lies further past the border of (a square across a corner takes none); each land's `give` in `lands.toml` (cells): the softer
land's give is the band's width, each square entered as far as its land's share of the two
gives (never past its middle), the border's place a low-frequency world field spanning a square
or two, so a land's outline meanders across square lines, its place across the band the world field of `[borders]`'
`octaves` (spread about its middle by `spread` percent, folded back where it overshoots) plus a hash of the cell up to `jitter` points scaled by the harder's give over the
softer's, so like lands mix cell by cell and a much harder one keeps a ragged edge; the mountains
are never entered, their rock, the `wall`, reaching as far as `[mountains]`' `give` into the land
beside them, the mountain's foot (#3451); water, the pass, and the map's rim take no part, a road's,
river's, location's, or crossing's square counting as the land it is made as; `borders_tests.rs`:
no border lies on a square line for more than 12 cells in a row, and the softer land's square is
entered deeper than the harder's at every edge), `cover.rs`
(what every kind shares on the fields: `grow` grows the square's own land and, on a copy each,
every other land a border brings in, each cell taken from its land's growth, a mountain's rock
on open ground; pools and crags before the kind, the common woods clumped
by a fine world field with a hashed jitter, `plant_woods_where`, scattered trees, bushes, and
boulders inside the rim only, and the shores' reeds after), `woods.rs` (the
`woods` kind, forest and dense forest, #2701, design §6.1: clearings where the canopy is under the
level, grassy away from the woods' edge; the stand by the age field against the level, young
above it, middle up to 150 below, old further: a young thicket of bushes (70 % by a hash) and a few
trees six apart, a middle stand of trees three apart and bushes (20 %), an old stand of trees
four (five where 250 below) apart on bare floor with bluebells; the trees mostly conifers
(`woods::tree`, #3543): leafy within 15 canopy points of the edge (`EDGE`), and by a place hash
the land's `young` percent of a young stand's and its `leafy` percent of the rest, the other
conifers a spruce by a hash the land's `spruce` percent of the time, else a pine (open country's
copses and the hills' woods, `cover::plant_woods_where`: the generator's `leafy` percent leafy, then
pines where young, spruces elsewhere; its `trees` and `undergrowth` are in `lands.toml` too); ground cover, bushes,
and the rim's trees (a hash against 1393 / gap² per thousand) are field passes; inside the rim
the trees go by spacing, `cover::scatter`'s rule with the stand's gap, the woods' cells in a
shuffled order; then one to three boulders; then the **trails**: attractors (the glade, the cell
inside each way port, a bank of each piece of water nearest the middle, and the middles of the
largest clearings of 24 cells or more, at most the land's `clearings` per 80 × 40 cells), a
spanning tree grown from the glade by one cheapest-path search carried on from branch to branch
(`woods::spanning`, 4-way, no bend cost) from the trails so far to the nearest attractor left, over a cost grid (open ground and old stand 1, middle 2, young 3, a bush
4 more, a tree 6 more, a boulder 10 more, water 12, never the rim, a crag, or what is laid and
cannot be walked), each cleared one cell wide to the ground and claimed `Clear`; then up to the
land's `loops` more, each between the two attractors whose walk along the trails most exceeds
the straight way between them, if by 40 % of the longest walk along them), `fen.rs` (the swamp's `fen` kind, #2704, design §6.4: the wetness field against the land's water
level in bands, by the numbers in `lands.toml`: `shallow_water` above it, laid `Fixed`, and
`deep_water` far above it (`deep`) off the rim where all eight neighbours are water, so no dry
ground ever borders it, and none that shuts walkable ground off from the middle (peeled back to
shallow, ring by ring); just below it (`shore`) marsh with `reeds` per thousand by a world-cell
hash; below that plain marsh; from `hummock` below on, grass with `trees` per thousand where the
canopy is above its level and `dead_trees` per thousand; all field passes, so on the rim too. Then
inside the rim: **channels**, every low cell (above `hummock` below the level, off the rim) given
its nearest pool by one search from all pools over a cost grid dearer the higher the ground,
the cheapest meeting of each two pools' grounds a candidate join, and a spanning tree of those,
cheapest first, dug as shallow water along both halves; **dry ways**, `reach::dry_way` from
every way port to the middle, wading at most `fen::WADE` cells in a row. No step draws from the
square's stream; `cover::grow` skips the still pools and the shores' reeds for a fen and keeps the
crags; `fen_tests.rs`), `farm.rs` (farmland's `fields` kind, #2705, design §6.5: **the block
grid**, `farm::Blocks`, east–west lines `block[1]` rows apart and north–south lines `block[0]`
columns apart within each band of rows, each line shifted by up to a third of that by an
`rng::lattice` hash of its number, so the lines and the blocks are the world's and a block across
two squares is one block; a block owns the line along its north and its west; each block's use
(plough, stubble, crop, pasture as `grass`, fallow as `tall_grass` with `flowers`, orchard as
`tree` every third column of every other row, none beside a line) and boundary (`fence`,
`drystone_wall`, a hedge of `bush`) by a hash of the block, weighted by `uses` and `bounds`; a
ploughed, stubbled, or cropped block cut into strips of `farm::STRIP` rows, each one of the three
by a hash of the block and the strip; towards another land the blocks end raggedly in the
border's band (`borders.rs`); all of it a field pass, so it writes the rim. **Gates**, the
square's own and never on the rim: from the lanes and roads (else the start), each part of a block
the square holds that the ways do not reach yet gets one `gate_closed` in a line cell between it
and a reached cell, the first such block by its place in the world first, the cell by a hash of
the block, until every part is reached; so every gate opens on a lane or on a block that has its
way out, and a block across an edge has a gate on each side; `farm_tests.rs`), `lanes.rs`
(**lanes**, design §7.3: each lane port's rim cell and two cells straight in, then the cheapest
way to the road's junction, else the middle; in farmland a cell inside a block, off a field line and
not beside one, costs more than every other cell of the square together, so a lane enters the
blocks only as far as its port and its junction make it, runs beside the lines, and crosses one
square on, #3301; laid as one cell of `dirt_road`, `Fixed`, with the other courses before the rim is sealed;
streams and roads it meets stay as they are; it draws nothing), `steading.rs` (**the steading**,
#2706, design §6.6: a lone farm, a location whose way in is its own square. Its terrain,
`steading`, has stairs down, a `local` ground, and the `road` landscape, so its square is made as
a road cell's, of the land of most of its neighbours, and its neighbours give it a road port where
they are road and a lane where they are farmland, as towards any location; `link_steadings`
(`content/overworld.rs`, after the levels load) sets its stairs' `to` to its own `local:x,y`,
refusing a legend's `to`, and `Content::local_area_at` admits such a location; the square goes by
the location's name (`said_level_name`). `build` lays the farm after the streams from the stream
`steading/<id>`, the same in every attempt: **the plan**, a house and one or two outbuildings
(outdoor vaults by their `steading = "house"` or `"outbuilding"`, by id) round a yard of
`dirt_road`, a fenced garden (beds of `crop` and `plough`) and orchard (`tree` in rows on `grass`)
either side of the house, the outbuildings across the yard, turned upside down (house south) or
mirrored by a draw; **the site**, the place the plan fits with a ring of free, dry ground,
`steading::MARGIN` (5) off the rim, the least on `Fields::rock` or `wet` above their levels, then
nearest water beyond `NEAR_WATER` (14), nearest a road port's stub (else a way port), with room
for fields either side, and nearest the middle; if the whole plan fits nowhere clear, the plan
without outbuildings, then only the house and its yard where it fits best; a pond dug beside it when
no water lies within `NEAR_WATER` of the yard; **fields**, two to four on the drawn sides round
it, `GAP` (2) off, each the deepest, then the longest, that fits on free dry ground, centred on
its side of the farm or slid along it, arable in strips (70 %) or
pasture, every plot `fence` with one `gate_closed` on its side nearest the yard, laid `Fixed`;
**the road**, `road::stubs` (the road's port stubs and corner cells, as `road::lay` paves them)
then a track of `dirt_road` from each by `connect::cheapest_path` round the farm to the yard
(bridging a stream), else one track from the nearest way port; the lanes run to the yard. No
ruins, no dead-end trail; after `cover::grow`, `steading::graze` turns `bush` and `tall_grass`
within `GRAZED` (8) of the farm to `grass`; the square's start is the yard's middle, where the
stairs arrive. **The folk**: the overworld legend's `folk` for the cell (`LevelTemplate::folk`,
`content/folk.rs`) are placed last, after the beasts, by `steading::settle`: each part's folk
spread evenly over its free cells in row order (walkable plain ground, no feature or door, no
pile, no creature, not the start), an outbuilding's or a part with too few free cells falling
back to the yard; no draw, so the same map and seed place them alike on the dense level and in a
chunk; a household may live in a burnt house's roofed half. `steading_tests.rs`: the snapshot, the house off the rim near water, the yard on a
track, every plot gated and joined, the ports round each square meeting, the folk at home), and
`reach.rs` (trails; `dry_way`, the cheapest path from a port to the middle with water dear and
obstacles cleared, deep water forded, leaving a cell of the area's ground (any deep water beside
it made shallow) where it would wade more than its limit in a row; `close_corners`, which closes a corner nothing could join; joining
pockets, a pocket on the rim always joined rather than grown over; validation, which asks for a
walkable rim cell, joined to the start and so to every arrival; the join and both checks count a
closed door as a way, `reach::is_way`, so a field's gate joins its block and is never cut round; **the last attempt cannot fail**
(#3027, design `continuous-world.md` §8.6): a square has two attempts, and the second, if
the first fails validation, joins every pocket (`join`'s `last`), clearing through what is laid inside (water, ruins) when nothing else leads there (deep water forded as shallow water, so no dry ground borders the deep),
and is checked by `validate_joined` only for what a seamless world needs, the start and every
walkable cell joined to it, so `generate` never gives a square up (`GenError::Exhausted`); `arrival`), and `ports.rs` (**ports**, #2698, design §7.3: where a course crosses one of
the four straight sides, a place along it and a width, a pure function of the seed, the edge's
two cells, the kind, and the river and lake bands over the edge's ends, `water::Bands`, which
each square asks of its own rim and its neighbour's; the **map** router gives a road port where
the cell's `Setting::roads` has that side, a **lane** port, one cell, on each edge of the **lane
tree** (`ports::Lanes`, #3301: from each cell of a land grown as `fields` that a road or a location
reaches through such cells, to the straight neighbour one step nearer the nearest one, among
several by an `rng::lattice` hash of the cell; so a farmland square has one lane on towards the
road and one from each square that leads through it, `lanes.rs`),
and a **way**, two cells of open ground, by **which
sides keep a way out** (#2700, design §7.5), in order: every side whose neighbour is walkable
(on the world a river's square counts, land with the river through it, #3433), and on such a
side each run of it a band leaves dry that has no road, lane, or way gets a way of its own, so
both banks of a river keep a way across every edge;
every other side one of whose corner neighbours is walkable, at that corner's end (in the quarter
of the side there, kept 4 cells from the side's other ports); else one side by an `rng::lattice`
hash of the cell; a way with no square across it is plain open ground on the rim; the map's rim
gets no port; the **fall** router a stream port, one to three cells, on every side a stream
crosses, also towards the mountain it comes out of or the river or lake it runs into (never
towards a mountain it would run into: water runs downhill); kinds
placed in the order road, lane, way, stream, each by an `rng::lattice` hash of the seed and the edge
among the offsets no band covers (a stream's among all of them: it runs into a band), 3 cells
from the side's ends and 4 from the ports before it, a road not by a hash but at the offset
nearest the middle of the side (`ports::middle`; on the surface, in line with a placed level's
road end: "Location squares and placed levels" below), so a road the map draws straight runs on
in one line from square to square and moves off it only where a band lies over the middle (#3489);
ways laid by `ports::lay`, `Fixed`, before the rim is sealed; `road.rs` runs straight out from
each road port three cells (its stub), paving no other rim cell, and from the cell inside the
corner of a diagonal road, paving the corner and the rim cell beside it on each side, then
one straight line from each of those inner ends to the junction: the middle of the line
between them when there are two (a road through the square stays one line), else the middle
of the square (a location's entrance in its square), never a bend of its own (#3489); and `road::open_corners` lays open ground on those three cells
in every other square meeting at a corner a diagonal road crosses (`Setting::crossings`, from
the four cells around the corner); a road runs diagonally only where neither cell beside both
ends is a road, a bridge, or a location (`turned`: the arms of a crossroads, and a road and a
location beside it, join through that cell, never by a diagonal round it, #3489); a road with one way out runs on from its junction as a trail;
`reach::validate` checks every port's rim cells are what it says, road or the square's bridge
(a crossing's own surface, a ford's shallows), the area's
ground, or shallow water (a band's water where a stream runs into one, deep water where it runs
into a lake, which is the lake's and need not be joined), and joined to the start, or in a
square a river's band parts into banks to its bank's own start, `reach::banks`: the first
walkable rim cell of each piece the river's deep water leaves, so the banks are each joined in
themselves and never to each other by a ford through the river).
`mapgen/local/tests.rs` holds the edge test (the facing rims of neighbouring squares differ in
class, open, wood, rock, water, no more than the lines next to them inside; across a border
between two lands at most 115% of that; every port on both facing rims at the same offset, kind,
and width, a road or a way never on water: `ports_meet_across_edges` over random cells;
`streams_run_on_from_spring_to_water` follows streams down square by square, their ports meeting
and their water joined inside, shallow all the way, or through a filled hollow's pond;
`no_stream_leaves_a_square_towards_a_mountain` over both campaigns; `fall.rs`'s
`no_stream_climbs_but_out_of_a_pond`: a land-to-land step onto higher ground leaves only a square
that shows a pond, and under a tenth of the steps climb at all), the retry test (attempts 0 to 2 lay the same rim); `mapgen/local/ways_tests.rs`
the ways out (the Ascmearc's four cells reached only diagonally, the map's rim, diagonal roads at
the corners, mountains), and `mapgen/seeds_tests.rs`'s ignored
`every_local_area_generates_with_a_way_out` sweeps every local area of every overworld for three
seeds. Overworld terrain picks its land with `landscape` in
`data/terrain/`; outdoor vaults are vault files with `kind = "outdoor"` (nine: Burnt Steading,
Drowned Mill, Fairy Ring, Hermit's Hut, Hoar-stone, Old Battle, Ruined chapel, Ruined tower, Stone
circle; `docs/design/generic-vaults.md` §4; and farmland's Barn and Byre, and the steading's
Farmhouse). A vault's `steading` (`"house"`, `"outbuilding"`) makes it a part a steading builds
with (the Burnt Steading a house, the Barn and the Byre outbuildings); `ruin = false`, only on
such a part, keeps it out of the ruins (the Farmhouse). The generator joins what it cannot walk to, so a ruin
cannot hold a shut door (a closed door is not walkable: the Hermit's Hut's stands open), and a
ruin's own water is laid for good (`cover::shores` leaves it, so a mill-pond keeps its shape).
Tune by eye:
`ASCMEARC_AREAS="25,20 60,44" cargo test -p ascmearc-core --lib print_areas -- --ignored
--nocapture` prints areas with one character per terrain (`ASCMEARC_SEED` for the seed;
`ASCMEARC_AROUND=25,20` instead prints the 3×3 block of squares around that cell as one map, to
see a seam), `cargo dev-cli gen --level local:25,20 --edge "E:way@17"` one with ports of your
own (docs/dev/cli.md), and the `forest` scenario or `--content-dir` scenarios with `start_level =
"local:x,y"` capture them.

Hidden locations (#327; the campaign design §8): a legend's `hidden =
{ id, terrain, to, name, opens }` on a plain overworld cell (or on a plain cell of a hand-made level, #1446:
Gimmwīc's crystal portal; its `terrain` any stairs, up or down; never in a vault, `Vault::new`; ids unique within a campaign,
`Content::validate`; `Content::hidden_locations` lists a campaign's, its overworld's first, and
`hidden_location` finds one by id; `opens`, optional, is what the player is told as a quest
reveals it, instead of "<Giver> marks … on your map.") (`content/level.rs::parse_hidden`; `to` is
checked with the stairs' targets in `Content::validate`) goes into `LevelTemplate::hidden` and
`LevelState::hidden` (by cell; ground truth). It works like a secret door: the terrain grid holds
the plain terrain, so the view, memory, look mode, local areas (`Content::local_area` reads the
template), and every perception-built dump show it with no filter; only `world/levels/reveal.rs` and the
dev views (`dump/truth.rs::truth_rows`, the F2 overlay in `ui/dev.rs`) read `hidden`.
`World::reveal_location(id)` (the one reveal, on whichever level of the campaign holds it, called by `world/people/quest.rs` at a quest's
`reveals.when` (`given` or `done`; a rolled quest's variant reveals its own, #422), by the dev
`quest_roll` choosing a variant, by the dev action `reveal:ID`, and by
`World::reveal_way_out`, the climb-out trigger below) records the id in
`WorldState::revealed` (which also opens the branch behind it to rolled quests' picks,
`World::branch_open`, when it leads to the branch's first floor); on each of its levels that is
instantiated, `reveal_on` takes the entry out of `hidden`, sets the terrain and the
player's memory of the cell (the map is marked wherever they are), and pushes a `StairsLink`
(up or down as the terrain's `stairs` is) with the location's `name` as its lexicon word
(`StairsLink::name`, `place_word::hidden`;
preferred by `PerceptionView::leads_to` and the "The way into … is here." and "You enter …"
messages); otherwise `instantiate_level` applies every revealed id as the level is made
(`reveal::apply_revealed`). No stream is drawn.
A hidden way with two ends (#1760): a `[[dungeon.levels]]` row of one level may give `hidden =
{ id, terrain, to, name }` (no `opens`; `content/level.rs::parse_generated_hidden`,
`DungeonDef::hidden_location`, `Content::generated_hidden_locations`), the far end of a hand-made
level's hidden location of the same id: `Content::validate` (`check_generated_hidden`) asks that
twin, each leading to the other's level or both to the one floor of a branch between them (its
`above` the generated end's level, its `bottom` the hand-made one's), and one far end an id. The generator picks its cell as
the level is made, revealed or not (`mapgen/hidden.rs`, `docs/dev/mapgen.md`), and keeps it in
the template's `hidden`, so the one reveal by id opens both ends, a far end on a level made before
it too, and a level made after it has it open from the start. The two ends' links carry no
name: they go by the levels they lead to ("You climb the stairs to Lytelscræf 2."). The
Ascmearc's one is the Skeul Hir, Gimmwīc's `H` (stairs up) and Lytelscræf 2's end (stairs down),
both to `skeul_hir:1`, the stair's own floor between them (#1840, `docs/dev/mapgen.md` "The Skeul
Hir"), revealed by `gnome_reply` as given. Tests: `world/campaigns/skeul_hir_tests.rs` (both ends
before and after, a floor made before and after the reveal on the same cell, both directions
through the stair's floor, its `<` to Lytelscræf 2 however entered, the content checks).
`PerceptionView::known_locations` (the `locations` dump layer, JSON `known_locations`) lists the
overworld's ways in that the player sees or remembers. Tests: `world/levels/reveal_tests.rs` (a fixture
hiding a barrow in the Wildlands, revealed by the hermit's `depths` quest; the built-in Wildlands
hide nothing).
A hidden location's `to` may be left out: it leads nowhere yet, like stairs without one.
Climbing out reveals (#1117): `take_stairs` (`world/levels/travel.rs`, one line
before `travel`) asks `World::reveal_way_out(from, to)`: when `to` is the campaign's overworld and
one of its hidden locations, still hidden, has `to == from` (the level being left), it is revealed
first, so `travel` lands the player on its fresh `StairsLink` (the one leading back to `from`),
and "You mark … on your map." follows the climb-out line. Any other arrival reveals nothing. Only
a way up's first floor climbs out to a hidden location (its `<` is `Content::way_into`, which
reads hidden locations' `to` too): a hidden branch's own first floor, entered from the overworld,
can be left only through its revealed way in, and one started on by a scenario leads nowhere.
The Ascmearc's Ūtgang (`0`, (103, 17), hills → `cave_mouth`, `to = "utgang:1"`) is revealed only
so. Tests: `world/levels/way_out_tests.rs` (the `utgang` scenario climbs out, the `locations` layer
before and after, back down and up again with no second mark, a replay; out of Fyrdelf and
Grundlēas nothing is revealed).

Named places (#332): a legend's `name` (and `note`, a sentence for look mode) on any cell of a
hand-made level goes into `LevelTemplate::places` (`content/level.rs::parse_place`; the author
keeps it off a `hidden` one, which it would give away), keyed by its legend entry (`Place::key`,
lines of data: `docs/dev/localization.md`). A way in on that cell carries the name's key as
`StairsLink::name`, so look mode, "The way into … is here." (`world/levels/travel.rs`), and the
`locations` layer name it even while it leads nowhere yet; `PerceptionView::place` gives the
place on a cell the player sees or remembers, and `ui/look.rs` names it after the terrain and
adds the note.

The Ascmearc (#332; the campaign design §5): `assets/campaigns/ascmearc/levels/ascmearc.toml`,
the first real campaign's overworld, 120×60, drawn from the design's 1:2 sketch by a throwaway
script and then edited by hand (no generator: edit the file). Its legend's `P` is Beorggeat, the
start (`mountain_pass`: no stairs, no local area, mountains on three sides, so the road east is
the only way on; its `<` leaves the march by an ending, `docs/dev/campaign.md` "Endings"); `K`
Heretogaburg (`dungeon_entrance` at (113, 56), on an island in Grægsæ at the end of a road
causeway from (99, 51)) leads to `heretogaburg:1`, the last duke's castle (#2715); `T` Cēaptūn (`town`) leads into the town's level `ceaptun` (#336, `docs/dev/campaign.md`
"Cēaptūn"), `1` Cealdhlāw (`barrow`) leads to `cealdhlaw:1` (#337, `docs/dev/mapgen.md`), and
`8` Lytelscræf (`cave_mouth`, at (14, 27), two cells from the pass and in its first sight; the
one location closer than six cells to another, on purpose) leads to `lytelscraef:1` (#792); `2` Fennmynster and `3` Fyrdelf are hidden, and so is `0` Ūtgang (#1117, above). The rivers are two
cells wide (watertight to diagonal steps), crossed only at the bridge `b` and the ford `%`;
Mylenburna, a brook (`brook`, double arrows), is one cell wide and waded anywhere, from the
northern wall at (21, 6) south past Holtwīc, through Cēaptūn as its mill race (the town's
watercourse, "The world's data" below), and on into Beorhtburna at (20, 39).
Regions are rectangles in first-match order (the forests' hearts first). Its scenario `ascmearc`
starts on the pass and says its `arrival` line. Tests: `world/campaigns/ascmearc_tests.rs` (regions, the
closed way back, the town's distance, names and spacing, the rivers, the travel budget, no leak
of the hidden two, a replay, the legend's `name` and `note` checks). Fyrdelf's hidden entry
leads to `fyrdelf:1` (#339; `mapgen/fyrdelf_tests.rs` reveals it with the dev `reveal:fyrdelf`,
walks there, goes down and back up as a replay). Fennmynster's leads to `fennmynster:1` (#338;
`mapgen/fennmynster_tests.rs` does the same from Micelfenn's cell, (70, 48)). The four lairs of
the wanted (#426, `docs/dev/guild.md`) are hidden on reserved sites, legend entries `4` to `7`:
Wyrtholm (88, 46, swamp → `cave_mouth`), Wulfeshol (18, 49, dense forest → `cave_mouth`),
Bānfeld (42, 31, hills → `barrow`), Brocenburg (66, 12, forest → `dungeon_entrance`), each at
least six cells from every other location and with no road beside it (`ascmearc_tests`); each
is revealed by its own variant of `guild_wanted` (`mapgen/lairs_tests.rs` walks to each and goes
down once `reveal:ID` marks it). `V` Holtwīc (`town`, (18, 17), #1140) is the village at the north
road's end, leading into `holtwic` (`docs/dev/campaign.md` "Holtwīc"); `E` Ælfhām (25, 13, forest →
`barrow`, `to = "aelfham:1"`) is the hidden fairy mound seven cells north-east of it, for the
wise-woman's quest to reveal (#1141; `world/campaigns/holtwic_tests.rs`); `I` Drȳtorr (19, 11,
forest → `tower`, `to = "drytorr"`) is Master Ordgar's hidden tower north-west of the mound, for
her second quest to reveal (#1784; `docs/dev/towers.md`, `world/campaigns/drytorr_tests.rs`); `W`
Wedertorr (42, 23, hills → `tower`, `to = "wedertorr"`) is Mistress Ælfswīð's hidden tower on
Hlāwdūn, for Ordgar's quarrel to reveal (#1786; `world/campaigns/wedertorr_tests.rs`); `S`
Steorratorr (103, 40, plains → `tower`, `to = "steorratorr"`) is Master Sigeric's hidden tower in
Ēastmearc by the shore of Grægsæ, revealed with it (#1787; `world/campaigns/steorratorr_tests.rs`). `g` Līctūn (`graveyard`, (19, 32),
#1258) is Cēaptūn's churchyard beside the south road, four cells out of town, leading into
`lictun` (`docs/dev/campaign.md` "Līctūn"): with the starter cave, the one location closer than
six cells to another (`ascmearc_tests`: four from the town, at least five from every other). The
four steadings (#2706, `steading`, no `to`: each leads into its own square, `steading.rs` above)
are on the design's reserved farm sites, with houses and no people: `H` Hwætestede (12, 19, by the
fields west of the north road), `A` Æppelstede (30, 36, on the grass south-east of the town), `B`
Berewīc (52, 29, beside the east road), `J` Ēastede (46, 44, beside the south road past
Beorhtburna), each at least six cells from every other location (`ascmearc_tests`).

Rumoured ways (`docs/dev/npcs.md`): a dialogue topic's `route` marks the
overworld's memory as day sight along it would (`world/people/rumour.rs`), reading only the terrain
grid, so hidden locations stay their plain terrain and are never marked or named; a visible
location (Cealdhlāw) is remembered and then listed by the `locations` layer as when seen.

Overworld encounters (#804; `docs/dev/encounters.md`): after an overworld step onto a cell with a
local area (`travel.rs::player_moves` records it, `World::apply` rolls it after the turn), a
party may be met; a fight opens in the cell's local area as `>` would open it, the player placed
by how the encounter went. A rest and a forage on the overworld roll too, each turn (#807,
`World::watch_roll`).

## Chunks: the continuous world's storage

The storage the continuous world is built on (#3028, design `docs/design/continuous-world.md`
§3.2, §3.3), used in a run by the surface, the walk (below). `crate::chunk`: a **chunk** is a 120 × 120
square of cells (`CHUNK`), `Chunk::of(p)` the one holding a cell; chunks order by row, then
column, the world-coordinate order every iteration across chunks keeps. A level's terrain is a
`LevelGrid` (`level_grid.rs`), and the cells seen of its memory (`seen.rs`) are shaped the same: **dense** (every level today, written to a save as a
`Grid` is) or **chunked** (`LevelGrid::chunked`: a slot for every chunk on the grid, row-major,
empty until it is loaded, so a cell's chunk is found by its index and never searched for, #3256;
`load`, `unload`, `is_loaded`); a cell of a chunk not loaded reads as `None`, as one off the grid does,
and `iter` walks the loaded chunks in order, each row-major. `crate::grid::Grid` stays dense, as
before chunks: map generation, perception, and light use it alone. A `LevelGrid` reads its dense
`Grid` first and reaches the chunks only when that misses, out of line; one type holding both,
with a test before each read, made generation 5 to 15 % and an overworld turn up to 15 % slower
(#3028's measurements).

What a level knows of itself as a whole is its **chunk record** (`world/turn/record.rs`,
`ChunkRecord`, `LevelState::record`): its id, name, kind, ambient light, floor, seals,
`no_teleport`, pervading effect, temperature, `ice_until`, spawner, stairs, `frozen_at`, and,
while the chunk is stored, its cells and layers (`stored`, below). A
dense level has its one record; a world-sized level has its own and one per chunk made
(`LevelState::chunks`), and a chunk is unmade, stored, or loaded (`LevelState::residency`).
**Which place a cell is** is `LevelState::record_at(p)`: a dense level's one record (a test of
an empty map, one field read), on a chunked level the record of `Chunk::of(p)`, out of line (the
level's own where that chunk is not made). Danger and spawning read it (#3070, S2):
`World::danger_at` and `World::place_at` give every rule that reads a danger or an item level
(traps, hoards, haunting, outcomes, mining, locks, searching, arrival experience, drops,
restocks, a chest's look) the place at the cell it acts at, and the spawner is the one on the
record of each chunk in focus (S4b, below; the player's cell's with no focus), with its walkable-cell count kept on it
(`Spawner::walkable`: counted when the place is made, kept by `LevelState::put_terrain`, never
rescanned). The rest of "which place is this" reads it too (#3071, S3):
- **the place the player is in**, `WorldState::here` (the record at the player's cell), decides
  the ambient light and the sky for everything the player sees and for creature sight with them
  (`WorldState::sky`, `perception/lighting.rs`, `sight.rs`), the weather the player sees
  (`World::weather_now`), standing under the open sky (`World::under_open_sky`), and the dawn's
  deed;
- **the place at a cell** decides its temperature (`WorldState::temperature_at`, through
  `temperature_of` a record's), whether it is out of the weather and the weather over it for
  fire (`fire.rs`), and whether rain reaches it; each chunk's ice is brought up to the clock
  under its own record's temperature and `ice_until`, over that chunk's cells in focus alone
  (`LevelState::advance_ice`, out of line for a chunked level, `ice.rs::update_chunk_ice`): only
  a chunk with a tick due is asked its weather, its ice read from that chunk's columns of the ice
  map and its water from the chunk's own row-major cells (`LevelGrid::chunk`), and a cell whose
  ice keeps its look is not written again (#3203); a stored chunk, whose cells are out of the
  level and which keeps no ice, has its record's clock moved alone, no weather asked, and as every chunk's clock
  is brought to the same tick, and a chunk made or loaded since starts at its own, the records
  are read again only when the clock reaches the next tick (`World::update_ice`: on 2,000 stored
  chunks the weather asked at each tick and the records read each turn took the `walk-long`
  row's rest from about 480 to 850 ms, #3209);
  a kill counts for kill quests in the place of the cell it died on (`fight.rs`);
- **arriving in a place**: on a level, the arrival cell's place is reached by reach quests and
  says its arrival line (`travel.rs`); on a chunked level a step into a chunk of another place
  does the same (`World::cross_place`, `world/levels/place.rs`, one test of an empty map per
  step and the rest out of line). Escort and lure quests stay with the level, whose actors they
  look for (the actor index, S4). Music cues no place of a run yet (`docs/dev/music.md`), so
  nothing of it reads a record. A chunk's `ice_until` and its spawner start when it is made
  (the surface's loading, below), as a level's do.

**Sight on a chunked level** (#3089): line of sight stops at a cell of a chunk not loaded, as at
a wall, and that cell is never seen (`Seeing::hide_unloaded` in `perception/seeing.rs`, after
wall completion and walls by face light), so nothing the perception or the level's memory reads
lies outside the loaded chunks. On a dense level it is one test and nothing more.

**Light's sources** on a world-sized level (#3069, design §6.1; `light/cache.rs`) never walk its
cells. A chunk's static lights (placed by the legend, else its terrain's own) are on its record
(`ChunkRecord::statics`), counted when the chunk is made (`light::statics_of` over the square
made apart, below; the fixture's grass has none) and kept by `LightCache::terrain_changed` as its terrain changes. The light at
a cell takes its sources only from the loaded chunks of the 5 × 5 around the level's anchor
(`RING`: focus and its ring), or, on a level with no anchor yet, around that cell's chunk (any
5 × 5 around a cell holds every source that can light it): statics from those chunks' records alone; fires, fire zones, flashes, and actors' lights
elsewhere are passed over, and actors come from the loaded chunks only (`Actors::loaded`, S4b). On a dense level a cell's
sources are first cut to those within the widest light's radius (`LevelLights::sources_near`),
so a far actor's gear is never looked at. A
chunk loaded or unloaded since the last gathering drops the masks over it (`LevelLights::track`). A
dense level is one place: its statics stay in the light cache, gathered from every cell once, and
its sources and masks are as before chunks; the dense or chunked choice is made once per call, and
the chunked gathering is out of line.

**Actors by chunk, and focus** (#3072, the design's S4a): the one actor map
(`world/turn/actors.rs`) indexes a chunked level's actors by chunk as well as by level
(`Actors::chunk_level`, called for a chunked level as it is put in the run, `WorldState::insert_level`,
the one way a level enters the state, and for each one as a world is assembled). `Actors::set_pos`
moves an actor and, on a chunked level, moves it to its new chunk in the index in the same call,
so an actor stepping across a chunk line is in the new chunk at once. On a run of dense levels the
chunk index is empty and a move pays one test of that, and a dense level is never keyed by chunk.
Focus is the level's own (`LevelState::focus` around `LevelState::anchor`, `world/turn/focus.rs`);
`LevelState::focus_bound` is it on a level with an anchor and `None` on a dense one, all of which
is in focus. `Actors::in_focus` gives the ids of the chunks under that bound in id order (a dense
level's own set, borrowed). On a chunked level the set is kept, not built per reader (#3267):
`WorldState::keep_focus` makes it as each turn begins, after the anchor's rule (`anchor.rs`), and
the same calls that move an actor between chunks in the index (`Actors::set_pos`, `set_level`,
`insert`, `remove`, `retain`) move it in or out of the kept set (`world/turn/actors/kept.rs`). A
reader is handed the kept set, borrowed, only when it asks for the same chunks it was made for, so
a focus moved since (an arrival, a test that sets the anchor) is built afresh as before; the debug
check after every action (`Actors::indexed`) compares it with one built from the actors. Who is
loaded (`Actors::loaded`) is kept the same way (#3382): `WorldState::keep_focus` keeps the ids of
the chunks loaded then (`Actors::keep_loaded`), the same calls move an actor in or out of it, and a
reader is handed it, borrowed, only while the same chunks are loaded; a chunk stored or loaded
since (an arrival, a test) is read afresh until the next turn keeps it again. The schedule (`World::turn_order` in
`world/turn/schedule.rs`: the player, then the creatures in focus by ascending id) and AI targeting
(`world/creatures/ai.rs`: sight's hostiles, routes, clear shots) read it.

**The senses and the spawner over focus** (#3096, the design's S4b). Each reader of the actor
map in perception, light, hearing, notice, and spawning asks the index by its rule, never every
actor of the level or the run:
- **who is loaded** (`WorldState::loaded`, `Actors::loaded`: the actors of the level's loaded
  chunks) for what is seen or lights: whom the player's look reaches and sees, the disguised
  mimics, glinting gear (`perception/actors.rs`, `sensed.rs`), the bond's beast and what it notices,
  Blood scent (`seeing.rs`), who stands on the level below (`below.rs`), actors' lights and
  dousers (`light/cache.rs`), and the unseen (`world/creatures/unseen.rs`: every actor
  perception may show, or one out of focus would show however hidden);
- **who is in focus** (`WorldState::in_focus`: `Actors::in_focus` with the level's own bound) for
  what acts, notices, or hears: the hearers of a noise (`noise.rs`; a listener out of focus is
  frozen and does not hear, then or later, §5.4), the cell a listener guesses
  (`world/turn/hearing.rs`), a performance heard (`perception/played.rs`), noticing
  (`world/combat/notice.rs`), and the companion whose nose finds the unseen (`unseen.rs`);
- **per chunk** for the spawner (`world/creatures/spawn.rs`): on a level with focus each chunk in
  it made and loaded ticks its own spawner, in row order, counts the hostiles in its own chunk
  against its own cap (`World::hostiles_in`, through `LevelState::place_area`), and draws its
  cell in itself, so nine chunks never share one cap; with no focus the one spawner is the player's
  cell's, as before;
- **the cell's chunk** for who stands on a cell (`WorldState::actor_at` through `Actors::at_cell`,
  which perception reads too);
- **the allied index** (`Actors::allied`) for the player's own allies, wherever they are
  (`perception/seen.rs`);
- **the npc index** (`Actors::named`) for a named character by its npc id, wherever it is (a
  town's servant, a quest's escort, a quarrel's wizards; #3254, `docs/dev/npcs.md`).

On a dense level each query hands back the level's own set, borrowed, so those readers decide as
before.

The rules' other readers of the actor map (#3097, S4c: allies, combat, auras, summons, spells,
holds, strides, the rest's watch, quests' people, and the rest outside the senses, which are
S4b's) read `WorldState::in_focus(level)`, the level's own `focus_bound` handed to
`Actors::in_focus`: what acts, is struck, or is near someone is in focus, and an area, a burst, or
an aura leaves an actor outside it untouched (§5.4). A reader that looks only within a reach of
one cell (a stride's way and the foes it keeps clear of, `world/turn/stride.rs`; the hearers of a
noise, `noise.rs`; the mimics a search finds, `world/skills/search.rs`; the free blows a step
gives, `step_away` and `step_up` in `world/combat/free_blow.rs`, #3396) asks
`WorldState::in_focus_near` instead: the ids of the focus chunks that reach there, so on the
surface a creature's look round reads a few chunks, not all 25 (#3203). It borrows the chunk
index's own sets of those chunks and merges them in id order as they are read
(`Actors::in_focus_near`, `Actors::of_near`, #3382), so no set is built for each ask. Who stands on a cell (`WorldState::actor_at`,
a sacrifice's victim, ice's shock) reads only the chunk that holds the cell (`Actors::at_cell`), in
focus or frozen. A level other than the current one (a forgotten or endless floor) is read through
its own `on_level`. The whole map (`Actors::values`) is read only for an id or identity link (an
ally's master, a summoner, a holder, a grudge, a lure quest's unique by its type) and the state's load
checks, each said in a comment; none runs every turn. How long no creature can come near a rest
(`World::out_of_view_for`, `schedule.rs`, read by every stretch of a rest or a wait) reads those
in focus, the others being frozen (#3209: it read every actor of the run, 10,000 on the
`walk-long` row). `world/turn/crowd_tests.rs` checks it: on the
fixture with 10,000 actors in stored chunks (`test_support::stored_crowd`), a blow, a creature's
step, the rest's watch, and how long a rest goes unwatched read none of them, as the actor map's probe sees (`actors.rs`, `probe`:
`cfg(test)` only, the ids a reader is handed).

Tests of the continuous world build on `test_support::chunked_world` (a chunk for each square
of the campaign's overworld map, only the chunks asked for made and loaded, each grass under a
record of its own; `world/turn/record_tests.rs`, light's in `light/chunk_tests.rs`),
`chunked_world_of` for chunks under the records of the places given (two places with different
dangers side by side), and a run on it on `test_support::chunked_run` (the showcase's run with
that level current and the player on it; `world/turn/focus_tests.rs`), or on
`test_support::on_chunked_world` (a level the test made, its anchor the player's chunk,
perceived there), or on `chunked_run_of` (`chunked_world_of`'s level;
`world/turn/senses_focus_tests.rs`). These are made at the epoch; a test that plays turns there makes its level at
the run's moment with `chunked_world_made`, or the first turn catches up on every ice tick and
spawn attempt since (`world/levels/place_tests.rs`).

**The client over a chunked level** (#3074, the design's S6a): nothing the client keeps per
frame is the level's size, so a world-sized level costs it no more than a small one. The map
grid is the viewport and one margin cell (`crates/ascmearc/src/ui/mod.rs`, `draw_map_layer`);
the visual light, the particles' cell mask, the flames, and the fire's burn cover that grid and
their margins (`crates/ascmearc/src/render/lighting.rs`, `crates/ascmearc/src/ui/particle_mask.rs`,
`crates/ascmearc/src/ui/flames.rs`, `crates/ascmearc/src/ui/fire_burn.rs`). Each reads the cells
under it through `PerceptionView::cell`, where a cell of a chunk not loaded is unknown, as an
unexplored one is. The level's width and height are read in three places only:
- the camera's clamp (`camera_origin` in `crates/ascmearc/src/ui/mod.rs`): on a chunked level
  these are the world's edges, so the camera keeps the player in the middle as on any large
  level. A step across a chunk line is a step, which the camera eases; only a level change or a
  jump of more than one cell snaps it (`crates/ascmearc/src/ui/motion.rs`);
- the look and aim cursors, kept on the level (`crates/ascmearc/src/ui/target.rs`,
  `crates/ascmearc/src/input/prompts.rs`);
- nothing of the light: the creature shadows are walked on the GPU over the light grid
  (`crates/ascmearc-render/src/light_table.wgsl`), whose cells are the viewport's.

The client is checked on the `walk` scenario's surface (#3302, the design's S6b; it has no map
screen and no minimap, so the map view is all there is), at the Hall's square, a location's and
so unmade, beside three made land squares. The screen snapshot `walk-chunk-corner`
(`crates/ascmearc/src/ui/screen_snapshots/play.rs`, the map grid as text through
`check_map`, `crates/ascmearc/src/ui/screen_snapshots.rs`) shows the made squares as one map
and the unmade one as empty cells. The client tests (`crates/ascmearc/src/ui/chunked_tests.rs`,
each a whole `Client::frame` on the run): the step that moves the anchor eases the camera one
cell, and the map grid is empty exactly where perception is unknown on both sides of it; the
look cursor on a cell of an unmade or a stored chunk describes it as any unknown cell; the aim
cursor moves onto the unmade square a cell a step, its line of fire passing cells never seen.

**The floods and scans bounded** (#3068, the design's S1b; `world/turn/focus.rs`). A
world-sized level's rules that would flood or scan the whole level take their bound from its
**anchor** (`LevelState::anchor`, the chunk focus is around, below). A dense level has none, and
every bound is the whole level, so the rules there walk what they walked before. **The margin** (`LevelState::margin`):
the anchor's square widened by H = 20 (`focus::MARGIN`). A teleport's flood and its cells, a
blink, and an arrival's free cell (`world/fixtures/landing.rs`,
`world/magic/spell_rule.rs::blink_cells`,
`world/levels/travel.rs::free_cell_within`) keep to it, so a move that is not a
step never moves the anchor; on a world the teleport floods from the victim's cell, a world's
way in being anywhere. **Focus** (`LevelState::focus`, the anchor and its eight neighbours):
the ice that forms (`world/levels/ice.rs`), the field forge's flood
(`world/crafting/field_forge.rs`), an
encounter's reachable cells, and the ring searches once as wide as the level
(`LevelState::focus_reach`: a corpse's rising cell, an escort's spot, where what falls comes to
lie, `free_cell_near`). **The anchor's chunk** (`LevelState::anchor_area`): where a spawn's cell
is drawn, and the middle an encounter's way in leads to (`LevelState::middle`). Digging was
already bounded right: only the world's edge is unbreakable (`LevelState::on_edge`), never a
line between chunks. A flood's marks are a `grid::Window` over its bound
(`LevelState::marks`), so it allocates its bound alone.

**The anchor follows the player** (#3188, the design's O10a, §5.2; `world/turn/anchor.rs`). On
a world-sized level, right after the player's action and before any creature acts
(`World::refocus`, from `World::run_turn`), the anchor becomes the player's chunk when the level
has none yet, or when the player stands more than H cells outside its square (the Chebyshev
distance to the square, both axes at once). Stepping back and forth across a chunk line, or
circling a corner where four chunks meet, keeps the player within H of the square, so the anchor
stays put; moving it back after a move takes 42 steps at the least. Every move that is not a step
keeps to the margin (above), so only a step moves it. The chunks the move leaves out of focus
freeze, and the frozen ones it brings into focus thaw (below, "Freezing"): a spawner among them
goes on with the wait it had as it froze, never the attempts it missed. On a dense level the
rule is one test of the level's kind per action. Then the 5 × 5 around the new anchor is loaded
(below). An arrival on a world-sized level (stairs, a fall, a portal: `World::travel`) anchors it
at the arrival's chunk at once, whatever its anchor was (`World::anchor_arrival`), before the
arrival's free cell is sought, so the turn of the arrival already sees its focus.

**The surface, loaded around the anchor** (#3188, the design's O10a, §5.1, §8.3;
`world/levels/surface.rs`). The surface is `world:0`, a world-sized level as large as its
campaign's overworld map in chunks (`content::SURFACE`); a run comes down onto it from the map
(below, "The map and the walk"), or starts on it: a scenario naming `start_level = "world:0"`
(the `walk` dev scenario, the showcase's Wildlands behind the `showcase` feature) starts in the
square of the map's player start, anchored there, at that square's own start; with a
`start_place`, a place of the map that its square lays on the walk (`Content::walk_place`: the
pass's mouth, Beorggeat, below), on the first of its cells there (`World::arrive_on_surface`;
the load check refuses any other name, `content/validate.rs`). On that arrival and each time the anchor moves, every unmade
land square of the anchor's **focus** is made at once, in world-coordinate order
(`World::load_around`); those of the **ring** around it (the 16 around focus) wait, and right
after each player action, before any creature acts, the first of them still unmade in
world-coordinate order is made (`World::commit_queued`, #3205, the design's O10b, §8.3): one
square an action, so a turn that moves the anchor makes one, not five. The player is 159 actions
at the least from reading a square of the ring, and a move leaves 9 of them unmade at the most
(§8.3). The queue is no field of its own: it is the state as it stands (the anchor and the chunks
made), so it is saved and hashed with them, and a square that leaves the 5 × 5 before its turn is
no longer queued (made when it comes back). A **square of the map's own** (`Content::surface_square`,
not a location's or a hand-made level's: its land, the local area `local:x,y`; a lake,
**the fill**, `deep_water` in every cell under the same id; a river's square, land with the river
through it (below); the mountains or the volcano, **a
rock chunk** at surface level, `rock:x,y,0`, under the underground record `rock`;
`mapgen/fill.rs`, `docs/dev/mapgen.md` "The fill and the rock chunk", #3304) is made at 120 × 120
by the square generator (`mapgen::square_terrain`), its contents drawn as it is committed from the run as it
stands (`World::as_now`), its actors numbered from the next id, then stamped at its chunk's
origin (`LevelState::stamp`, `world/turn/stamp.rs`: every layer of the square made apart moved
in one destructure that names every field, so a new layer fails to compile until it is moved;
its creatures made onto the world moved the same way, `travel::make_creatures`) under its own
record (its static lights and its spawner's walkable cells counted, its water given the ice the
weather gives it then, `world/levels/ice_curve.rs`, `docs/dev/temperature.md`; a fill or rock is named as the map names its
square, `Content::square_name`). A rock chunk's record is a dungeon's (no sky, no sun or moon,
no weather, the underground's fixed temperature) while the land beside it keeps the surface's,
cell by cell, as every rule reads the record at the cell; a tunnel dug into a mountain's face from
the field is under that roof at once, with no stair (`docs/dev/digging.md`). Swimming a lake or a
river is today's rule (`world/levels/swim.rs`): a lake square is 120 cells of deep water, a river
a band some 15 to 25 deep cells across. **A river's square** (a map terrain with the `river`
landscape, `Fill::River`, #3433) is made under `local:x,y` by the local generator as a road's
square is (`local::world_area`: the land of most of its neighbours), with no road of its own and
the river running through it as its band along the course (`course.rs`, `water::Bands`, above),
the same world function every square near it reads, so the band runs on across every chunk line
and the land on either side is the land's. **A crossing**
(a bridge or a ford, a map terrain with a `crossing`, `Fill::Crossing`; #3350, the design's O15)
is made under `local:x,y` by the local generator as a road's square is (`local::world_area`: the
land of most of its neighbours, its roads coming in from the ports both squares of each edge
compute alike), with the river running through it as through a river's square
(`mapgen/local/crossing.rs`). The road crosses the band laid as the map terrain's
`crossing` (`bridge`; a ford's `shallow_water`, which the depths regrade, wadeable), and it is
built straight as every road is (`road::lay`: each port's stub, then one straight line from bank to bank).
A road port on an edge with a crossing on either side lies in the middle of the side, wet or dry
(`ports::middle`), so every edge along a bridge or a ford puts its road at the same place and the
crossing runs in one row (or column) from the land's port on one bank to the other's. **The pass** (a map terrain with a `cut`, Beorggeat's `mountain_pass`,
`Fill::Pass`) is made under `local:x,y` by `mapgen/fill.rs`: the rock chunk's rock and veins with
a way of the `cut` ground (`rocky_ground`) cut three cells wide from every port the land beside
lays on its sides (`local/pass.rs`, those ports read from the land's own router; a road square
beside it on a side counts the pass as a road's end, `Setting::roads`, so its road runs to a
road port the cut opens at, #3452) to a junction,
and, the ports being on one side only, on to a mouth on the rim opposite (Beorggeat's west end),
its bared rock showing its face. Its record is the surface's (outdoors, under the sky, named
as the map names its square), so a tunnel dug into its walls is under the sky too, unlike a
mountain's. None of these can fail. Stepping
back and forth across a chunk line or circling a corner makes nothing (`surface_tests.rs`).

**Location squares and placed levels** (#3305, the design's O16, §9.3, §9.4;
`docs/design/ceaptun-chunks.md` §3.1, §3.2, §4; `mapgen/local/placed.rs`,
`world/levels/placed_tests.rs`). What a square holds besides its land is
`Content::placed_at` (`content::Placed`): the hand-made level `data/world.toml` places there, else
the map's location there (its stairs down, or its hidden location; a steading, whose stairs lead
into its own square, is a land square). Each is made under its land square's key (`local:x,y`)
by `mapgen::square_terrain`, which on the world alone (`local::make_square`, never a local area
of the map) makes a location's square as a road's square is made (`local::world_area`: the land
of most of its neighbours, its roads coming in) or, hidden, as the land it shows, and stamps:
- **a location's entrance** in the middle, laid `Fixed` after the roads, which end at it
  (`road::lay_to`): the location's terrain with its stairs down to the level it leads to (the
  dense level behind it, as Meyn Bew's is; floors stay outside the world until U3), named as the
  location; a hidden one's is the land's plain ground with the hidden location there, revealed
  as anywhere (`reveal.rs`: on the surface too, and as its square is made if it was before);
- **a hand-made level**, centred: while the land is made it is a block laid `Fixed`, its ring as
  its map has it and the rest `void`, so the land grows round it, joins every pocket to its
  ring, and is checked as any square; then the map is laid whole (`placed::paste`, the ground
  under its features its legend's or its floor), and as the square is committed its layers
  (people, things, lights, rooms, shops, stairs, seals, named places) are moved in
  (`mapgen::local::embed`, one destructure of the level) under the level's own record (its id,
  name, arrival, danger), so the square is the level. Its streams meet beside it and run round
  it. Its watercourse is a river's course through it (`course.rs`, above): the band, laid before
  the level's block, runs into the level's water and on out of it (#3602). **Its roads**: a road port on a side with one of the map's road ends lies in line with it
  (`placed::aligned`, which both squares of the edge compute from the world's data and the map:
  `ports::route_in`) and runs straight in; a road on a side with no road end, and a diagonal
  one, runs from its stub (or the cell inside the corner) round the level to the nearest road
  end, two cells wide, and a track end is joined one cell wide to the nearest way or lane port,
  each by `connect::cheapest_path` round what is laid (never `road::lay`), so the roads keep to
  the 8 cells of land the level leaves. Each per-level step a level takes as it is made runs as
  the square is committed, at its stamped cells: its statues named and its burial laid (in the
  square made apart, `graveyard::name_statues_on`, `graves::bury_on`), then the town's class
  helpers (`stipend.rs`), an escort waiting there (`escort_waits.rs`), and what a forgotten
  floor dropped (`forgotten.rs`), each finding the level by `surface::level_at` (itself, or its
  chunk of the surface and its top-left cell there). A stamped level's land is made as the
  location's square, whose neighbours do not blend their fields towards it (a location has no
  land of its own on the map): its rim may differ from theirs in class, joined at the ports.

The stamp moves **stairs and seals** too (`LevelState::stamp`): they are on the chunk's record,
moved to the chunk's cells, and read at the cell (`LevelState::stairs_at` reads
`record_at(p)`; a seal's gate and stone are read at the record of the stone's chunk); an arrival
on a world finds the stairs back among its chunks' records (`World::travel`). A shop restocks
only while it is in focus and its chunk not frozen (`LevelState::in_focus`, the record's
`frozen_at`; `restock.rs`): one frozen or stored with its chunk, the level's focus left
included, waits, unmarked, and catches up as an anchor's move brings it into focus (`anchor.rs`);
its town is the one of the place it stands in (`record_at(shop.min)`).

**The map and the walk** (#3351, #3427, the design's O17a, O17b, §9.1, §9.5, §9.6;
`world/levels/walk_map.rs`, `walk_map_tests.rs`, `walk_live_tests.rs`). Every run of a campaign
with a map walks its surface. `<` on the surface is the quick leave (`quick_leave.rs`: refused with
enemies about, priced as stairs) to the campaign's map at the square under the player
(`World::walk_exit`); the retinue comes along as on any travel. The surface left is **held**
while the player stays on that map cell (#3606): its focus frozen, every chunk of it still
loaded, nothing on it changing, and the cell they left from kept (`WorldState::walk_left`). The
first step on the map, or any other way off it but straight back down, stores it whole (below,
"Eviction", `World::let_walk_go`, `World::store_left`): nothing of it is loaded while the player
travels the map, and map steps pass the run's clock only. **Straight back down** (`>` on the
same cell) finds it as it was: its anchor kept (`World::anchor_arrival` keeps the anchor of a
level held loaded for an arrival within its margin), its focus thawed (moved on by the time
away, "Freezing"), and the player on the cell they went up from. Holding it costs no memory
beyond what walking the surface does (the same 5 × 5 stays loaded), and saves the store and the
load back when the player comes straight down; a save made on the map keeps it held. `>` on the map onto a square the walk makes
(`Content::surface_square`: land, a crossing, the pass, a hand-made level's square) is an
**arrival**, never an anchor's move (`World::descend_onto_walk`): the surface is made empty if the
run has none yet (`World::surface_ready`), anchored at the square, its focus made or loaded back
and thawed at once (moved on by the time away, "Freezing"), its ring queued; then the player comes
down on the side they walked onto the map's cell from (`mapgen::local::arrival` on the square's
cells), or, with no map step since `<`, on the walkable cell nearest its middle. A dungeon's
location square still leads into its level by its stairs. A map encounter opens on the walk in its
square the same way (`encounter_area.rs`, `docs/dev/encounters.md`). **The map's marker**: each
square the player sets foot in is marked seen on the map as a cell seen there is
(`World::mark_on_map`): the square the anchor comes to (an arrival, or the player more than the
margin into it), and, on a step within the margin, the player's own square when it is not the
anchor's (a corner cut; `anchor.rs`); nothing while the map is not made (the `walk` scenario starts
on the surface, and its first `<` makes the map). **The region** the status bar names is the
map's at the player's square (`PerceptionView::region`), and **the wild** a forage or a fletcher's
wood reads is the map cell's landscape of a land square (`forage.rs::landscape_at`, by the chunk's
record, `local:x,y`). **Beorggeat** (§9.6, #3488): the pass's mouth cells on its
rim are the **way out** (`way_out`, the pass's ground going on out of sight: not walkable, not
see-through, so the rock beyond never shows), and its map cell's named place lies on the cells
just inside them (`mapgen/fill.rs`, `local/pass.rs`), so an ending row at that place of the map
(`data/endings/`, `level` the map) is met there on the walk too (`World::ending_here`): `depart`
there asks the same question; `depart` on the map's `P` stays. A step from such a cell onto ground
seen to be no way to walk (the way out on the walk, the mountains around `P` on the map) asks the
departure dialog as `<` does (`step_dialogs::going_out_dialog`, `docs/dev/screens.md` "Leaving by
an ending").

**Eviction and the cache** (#3205, the design's O10b, §3.3, §8.4; `world/levels/evict.rs`). When
the anchor moves, every chunk loaded outside the 5 × 5 around it is **stored**, and every stored
chunk inside it is loaded back, then and there, not by the queue (`World::evict_around`, from
the anchor's move and an arrival), each in world-coordinate order. **A level left is stored
whole** (#3351, §5.2's z rule, §9.1): as the player leaves a world-sized level (stairs; `<` to
the map once they step on from the cell they went up to, above), every chunk still loaded
freezes and is stored (`World::store_left`, from `World::travel`), its anchor kept but read by nothing until an arrival moves it and loads back
the 5 × 5 around it. Storing is the stamp in
reverse (`LevelState::store`, `world/turn/stored.rs`): the chunk's cells leave the terrain grid
with their memory (`Terrain::store`, `world/turn/terrain.rs`), and every position-keyed layer's entries in it are taken out by its columns
(a range of each map: cells order by x, then y), moved to the chunk's own cells, and kept in its
record (`ChunkRecord::stored`, saved and hashed), one destructure naming every field. It keeps
the entries and nothing around them (#3298): the three layers stored chunks commonly hold (piles,
the ground under features, placed lights) in it, and the other 29, which almost every chunk
leaves empty, in one block behind a pointer, made only where one of them holds anything
(`world/turn/stored_rare.rs`). Its ice is not kept: it is dropped as it is
stored, its cells showing their water again, and the weather's is given as it is loaded back
(`World::let_ice_go`, `World::ice_as_weather_left_it`; `docs/dev/temperature.md`, #3269). Its terrain is kept as the cells that differ from
its **base**, the terrain its square's generator makes (a pure function of the seed and the
place; a chunk that holds no square of the surface keeps all of it), and its memory as the run
lengths of its cells seen and not, and the cells seen whose terrain changed since, each with what
is remembered there (#3269; a cell of thin ice seen is one of them once its ice is let go).
Loading it back
(`LevelState::unstore`) puts each where it was, its layers with the stamp's own helpers. The level's lists (its special rooms, shops, spell zones, and risings) stay
in the level (a rising due on a chunk out of focus waits until it is in focus again,
`World::rise_tick`), and a stored chunk's actors stay in the one actor map (§7.1). A stored
chunk keeps its `frozen_at`, so one loaded back thaws as one kept in the ring does. The **cache**
(`world/levels/chunk_cache.rs`, `World`'s, not state) keeps the base of each chunk loaded (storing
reads it) and of the 32 most recently evicted (8 on the web), the least recently in the 5 × 5
first out, so a chunk that comes back soon is loaded without generating; a base not kept (after a
load, or past the cache) is made ahead by the worker as the player heads its way (below), else
generated again in the action. A chunk stored and loaded back is the chunk it was
(the property test in `world/turn/stored_tests.rs`), so a run with the cache and one without hash
the same, and leaving and coming back restores every chunk exactly (`evict_tests.rs`).

**Freezing** (#3303, the design's O11, §5.3, §5.4; `world/turn/freeze.rs`). A chunk of a
world-sized level out of focus is frozen, and comes back exactly as it was. It **freezes** as
the anchor's move leaves it out of focus, as the player leaves the level (`World::freeze_focus`,
from `World::travel`, §5.2's z rule: then it is stored too, "Eviction" above), or as it is made
in the ring (`surface.rs`): its record's
`frozen_at` is set to now, and so is each actor's standing in it (`Actor::frozen_at`: an actor
may come there later than the chunk froze, §7.3), its fires' events leave the queue
(`LevelState::pause_fires`, `world/levels/fire.rs`), and a spell zone with cells on both sides of
its line is cut in two there, so a zone lies wholly in focus or wholly in one frozen chunk. A
chunk frozen already keeps its moment. It **thaws** as a move or an arrival brings it into focus
at `now` (after the chunks the move loads back are loaded): every moment in it moves on by `now −
frozen_at` (`LevelState::shift_chunk`: burning and catching cells, burning objects, blood and
char, what lies in piles, chests, and statues, its risings and its zones, its spawner's next
attempt), its fires' events go back in the queue, each actor in it moves on by its own gap (its
stay, `risen`, `rage_sleeps`, its shield, what it carries), and `frozen_at` is `None` again.
Each is one function per timed type written as an exhaustive destructure (no `..`), so a field
added to one fails to compile until it is shifted or named as untimed. Not shifted: the ice and
`ice_until`, which follow the weather (a chunk out of focus is not brought up in its cells, and
a stored one gets the weather's ice as it is loaded, above); statuses and diseases, which are
banks of seconds lived, advanced only for actors in focus; what counts turns, not the clock;
and the player's memory. **Nothing writes into a frozen chunk** (`LevelState::in_focus`, one
test of the anchor on a dense level): a burning cell gives no catch moment to a neighbour there,
and as the chunk thaws each burnable cell beside fire across its lines starts its wait then
(`World::fire_across`); a fire, a burning object, a zone, a rising, or rotting food there waits
(`fires_burn` never sees its events, `burn_out`, `zones_fade`, `rise_tick`, `rot_away`); a burst,
a cone (a breath), a blast, a zone laid, char, and ice's frost and shock touch only cells in
focus. The guards sit at the writers every rule goes through: `LevelState::stain` and
`LevelState::char`, `World::set_terrain`, `World::free_cell_within`, `World::lands_on`,
`World::flash`, `World::ruin_items`, `World::lay_web`, and a spell type's fire cell; a missile
falls, and a bolt or a ray stops, at a frozen chunk's line as at a wall, and a rule's choice of
cell (a summon's, a trap's, an escort's) skips frozen cells; a write beside the player needs no
guard, for the player stands 100 cells or more from the edge of focus. **A creature stepping in**
is the one thing that enters a frozen chunk (#3349, the design's O12, §7.3): every move by rule
within a level (a step, a stride, a drive, a teleport, a swap) goes through `World::move_actor`,
and one that crosses into a frozen chunk's cell freezes there and then, its own `frozen_at` now
(the actor index's move, `Actors::step`, tells it of a crossing of a chunked level's line;
nothing more on a dense level, and the rest out of line). It leaves the turn under way with the
energy its step left it (`World::frozen_out`, `schedule.rs`; asked only once the world's count
of freezes has moved since the turn began, so a turn where nobody freezes pays one compare an
action, #3363) and keeps its mind and patrol
route; as the chunk thaws it moves on by its own gap and acts in its first turn in focus. Paths
are planned through the ring's cells as through any loaded one; a cell of a chunk not loaded is
solid, so nobody steps into a stored or unmade chunk. A follower that changes level frozen (a
companion left in a chunk out of focus, which comes along wherever it stands) arrives thawed by
its gap (`World::cross_to`, `travel.rs`), never carrying the moment it froze; one beside the
player was in focus and never froze (`world/turn/crossing_tests.rs`). The spawner keeps one rule: its wait is shifted as its chunk thaws, and an arrival puts
off only a dense level's (`World::arrive_spawner`). Dense levels and the levels outside the world
keep today's rule: what came due while the player was away happens on their return. The freeze
and the thaw run on the anchor's move, an arrival, a departure, and a square made in the ring,
never on an ordinary step, and each visits only the chunk's entries (a range of each map by its
columns) and the actors the index keys to it (`world/turn/freeze_tests.rs`: a chunk frozen a day
then run 50 turns makes the same events as one frozen for no time).

**The worker** (#3209, the design's O10c, §8.3; `world/levels/worker.rs`). Natively, a thread
of the `World`'s own (not state: never saved or hashed, a fresh one for a world cloned or loaded,
started on the first square asked for) makes the squares' **terrain** ahead of the action that
commits them: after each action on a world-sized level, the queue's, first first, then those
each move of the anchor the player is heading for would queue, and the **bases** of the stored
ones it would load back that the cache no longer keeps (a long run coming back to squares it
left: five bases made in the action took the `walk-long` row's worst turn to 52 ms), each move's
in world-coordinate order. The moves are those across each edge of the anchor's square the player
stands within 59 cells of, or past (`surface.rs`, `ASK`; the nearer edge first, then the corner
between two, whose diagonal move makes 9 squares): a straight walk asks 79 actions before the
move, where asking only once the player was in the next chunk gave 21, which a run at machine
speed outran, waiting 8 to 15 ms a square in the action (#3413). Under half a chunk, so a player
in the middle of the square asks for no move. A new ask replaces the last (what is no longer
wanted is dropped, made or not), so turning back costs the thread's idle work alone and never
piles up; asked again only when the anchor, those moves, or the chunks made change
(`World::ask_ahead`); on an arrival and the walk's start, the ring's before focus is made, so it
is made meanwhile. The commit is unchanged, one square an action in queue order: it takes the
terrain the worker made, waits for the one it is making, or makes it itself, then draws the
contents from the run as it stands; loading a stored chunk back takes its base from the worker
the same way (`evict.rs`). The terrain is a pure function of the seed and the place and
the worker never makes contents, so its timing changes how long an action takes, never what it
does: a run with the worker and one without hash the same (`worker_tests.rs`). **The web** has no
threads: there the thread is compiled out and the action makes the terrain itself, as before.

**The run to the stairs, the known leavings, and the dumps** (#3073, the design's S5). The run
to the stairs searches focus only (`PerceptionView::focus`, the level's; `world/turn/run_stairs.rs`),
so it never holds more than focus's cells; the known leavings (`PerceptionView::known_leavings`)
walk the loaded chunks; and the dumps print focus, a chunked level's as a window
(docs/dev/cli.md "Dump layers"). On a dense level each covers the whole level as before.

## The world's data

A campaign's world as one place (design `docs/design/continuous-world.md` §4) is its
`data/world.toml` (`content/world_data.rs`, `Content::world_of(campaign)`, a `WorldDef`; the
Ascmearc's alone has one). The walk reads it for which squares to make
(`Content::surface_square`; a campaign without the file, the test world, has none of its levels
stamped there).
The surface is `world:0`, and every square of the campaign's overworld map is its chunk
(x, y, 0); `WorldDef::surface(chunk)` says what one holds (`SurfaceChunk`), `None` off the map:

- **a hand-made level** (`Level`), placed by the file's `[[surface]]` rows (`level`, `chunk =
  [x, y]`), to be stamped centred in it: Cēaptūn, Holtwīc, Līctūn, and the three towers'
  clearings. The towers' floors, Heretogaburg, Meyn Bew, the Pits, and Grundlēas stay outside
  the world, and the dungeons' floors are the underground's;
- **a location's square** (`Location`): a cell of the map with stairs down or a hidden location,
  named by the level it leads to, read from the map, not the file;
- **the map's own square** (`Square`): its land (`local:x,y`), water, or rock (`Content::fill_at`,
  `Fill`; the walk makes all three, "Chunks" above).

The load checks (`world_data_tests.rs`): a placed level is a hand-made level of the campaign's
own that fits one chunk with `content::MARGIN` (8) cells of land on every side (at most
104 × 104: the rim, a road port's stub, a road two cells wide, the cleared ring beside it, and
one spare; `docs/design/ceaptun-chunks.md` §3.1), on the map, one level to a chunk and one chunk
to a level, in the square of the map's location that leads into it, and with no water on the
edge of its map but its **watercourse** (`Content::watercourse`, `check_watercourse`, #3602):
running water flowing across the edge, one run in and one out on two different sides, a river of
the map whose arrow points into the square across the side it comes in by, and a river across
the side it leaves by, so the river's course runs through it (`course.rs`, above; Cēaptūn's
mill race, Mylenburna's course off its north and south edges); any other water there would run
off into land that knows nothing of it (Steorratorr's lake shore ends inside its map). A placed
level meets the
roads (docs/design/ceaptun-chunks.md §3.2, `Content::check_road_ends`): a run of `dirt_road` on
its map's edge is one cell (a **track end**: the towers' clearings) or two (a **road end**), and a
level whose square has a road among its eight neighbours on the overworld has a road end
(Cēaptūn one on each side, Holtwīc on its south edge, Līctūn at its north-west and south-west
corners). A campaign with the file needs an overworld. Later slices add the world's other facts to the same file.

**A town's outskirts** (`[[outskirts]]`: `town`, `chunk`, `vaults`; docs/design/ceaptun-chunks.md
§3.3, #3300): a square beside a placed level holding outdoor vaults of the campaign's (Cēaptūn's
private houses, `ceaptun_family_house` north and `ceaptun_cottages` south of the town;
`WorldDef::outskirts`, `Content::outskirts_at`). The square stays the map's land; its generator
sites each vault after the courses as a steading sites its farm (`steading::site`, its middle
term measured to the side facing the town), on a clear site only, else the vault is left out of
that attempt, and runs a track from each door to the nearest road (`mapgen/local/outskirts.rs`).
Its record takes the town's id and name (`world/levels/surface.rs`), so it is the town's place:
no arrival line between them, and the town's outrage and trade talk read the record where the
player stands. A vault so named is `pinned` and never drawn as a ruin. Load checks: the town is a
placed level, the chunk one of the eight around it and a land square with no location, each
vault an outdoor vault of the campaign's that fits a square inside the steading's margin.
