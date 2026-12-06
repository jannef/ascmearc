# Ascmearc design — 7. Generation: dungeons, the overworld, shops, special rooms

Part of the design document; the index is [`specification.md`](../specification.md).

## Branches and levels

- A dungeon branch is a stack of generated levels. A level is made on its first visit and then kept, except on the endless branch and in the Pits, which forget floors.
- Each level is made from its own random stream. Traps, secret doors, loot, population, dens, and treasure each have a stream of their own, so a level's map is the same whatever is laid on it.
- Every walkable cell, stair, and door can be reached from the arrival. No level needs a key it does not give. A secret door only hides a way the player can do without. Nothing a generator stands in the way (a chest, a statue, a room's dressing or feature) cuts a way: one that would is moved to the nearest place where it cuts none, or left out. A level that fails these checks is made again.
- A branch may share a site across its floors: what every floor agrees on, made from the run and the branch alone, never from a floor made before. The mines' site is their shaft (the way in on every floor), their lodes (the same bands of ore through every floor, leaning a little deeper down), and a plot no lode crosses that holds the branch's named vaults. A mine is dug from its ore: haulage from the shaft to each lode, stopes worked along the lodes, and the ore left in the rock as veins; the way down is in a stope far from the shaft. A named vault too big for any plot is refused when the game loads.
- Far means far to walk: what a level places far from something (a rooms or caves level's `>` from its `<`, a locked room's key from its door, the first creatures from the stairs) is measured in steps on foot round walls, never in a straight line (docs/design/level-generators.md §2.4).
- A rooms or tunnels level joins its rooms or caverns without a loop, then opens a wall (a door, a squeeze) only where two places are close through it and far apart on foot, so every loop shortens a real walk (docs/design/level-generators.md §2.5).
- A branch may climb out to the overworld from another branch's floor, or end in a hand-made level.
- A minster floor is built round one central room, which holds the floor's altar, with four corridors from it to the north, east, south, and west and four quarters of rooms between them, each quarter laid out on its own; a vault the floor names lies in one quarter. Its water rises and its walls fall deeper down, but the central room and the corridors never hold deep water, and the stairs are always joined without a swim.
- A castle is built from the outside in: its curtain (a wall, a passage inside it, and a wall), its towers, and its gatehouse are the same on every floor, and so is which tower each floor's stairs stand in, a floor's way on in the same tower as the next floor's way back, and the next way on a long walk round the curtain from it; the first floor is entered at the gatehouse. Each floor has the great hall and the ward along its middle and ranges of rooms between them and the curtain, opening into each other; no corridors. The rooms take their roles by how many doors they lie from the way in: guardrooms and stores near it, the kitchen beside the hall, the chapel and the armoury in the middle, the lord's chambers and the strongroom deepest. A vault the branch names stands in a plot the castle keeps for it. Ruin rises floor by floor, but never in the towers of the floor's stairs. A castle may climb instead of going down: entered at its gate, each way on leads up, and its top floor is the roof, under the open sky, its curtain and towers round an open roof with the named vault in the plot, in a weather the branch may fix; its first floor's way out is a `<` beside its way on, and stepping onto either says which it is, and a run to the stairs up makes for the way on (#2815). The last duke's seat, Heretogaburg, is a castle of eight floors that climbs, his hall on the roof, in heavy rain.
- Shallow water comes in three depths that differ only in colour and name, never in rules: the generators lay it, and last each cell takes its depth from what lies around it, the deepest beside deep water, the lightest beside anything but water, the middle one between; a square's rim keeps the lightest, since the square across the edge is out of sight (#3148).
- A cave level grows either as rounded halls or as thin, forking passages with many dead ends; the branch chooses.
- A tower is a branch whose floors go up: from a hand-made clearing, its ground floor, to a hand-made top. Every floor stands on the clearing's footprint, the same stair running through it, divided into rooms and halls between its stairs, and kept by the tower's own folk, who stray nowhere else; danger rises floor by floor (docs/design/wizard-tower.md §8).

## Seals

- Lock-and-key goes only where walls cannot be broken (the owner). A floor may be built of walls nothing breaks (`walls`), with no veins and no sealed rooms.
- A seal gate is a grille: seen through, never opened by a hand, a kick, a pick, Knock, digging, or a blast. Its key is a seal-stone of the same sign on the level, struck by walking into it, which opens every gate of its sign for good. The key is never an object.
- A gate always opens from its far side, away from the level's `<`, to anyone. From any cell one can walk out to the `<`.
- On a level marked `no_teleport` every teleport fails and says so (traps, potions, mishaps, warps, rods, the Blink spell), and no teleport trap or room that warps is laid. A creature's blink to its target is no teleport. The player is told on arrival.
- A `rooms` floor may ask for seals (`seals = [fewest, most]`, only beside `walls` and `no_teleport`): gates stand on the way from the arrival room to the room of the `>`, where the fewest other ways cross, spread along it; those other ways are walled up. The gates cut the floor into regions in order, the `>` in the last; each gate's stone stands in a room of the region before it (now and then an earlier one), the farthest from the gate, so the player meets the gate first, sees through it, and goes looking. No two gates of a floor share a sign.
- A floor with seals is checked on its finished map, not trusted to its plan: from the `<`, striking every stone reached opens the gates one after another until every one is open and every stair, creature, and walkable cell is reached, the same with locked and secret doors shut; no gate's far side is reached before it opens; and from every walkable cell, with gates passable from their far side only, the `<` is reached. A floor that fails is made again. Nothing on such a floor can be dug: every wall that would break is the floor's unbreakable wall.
- Grundlēas's fifth floor is a seal puzzle: two or three gates, made anew at every visit.
- A mark of the run has its stone in one place and its gates anywhere in the world, in another dungeon too. Content places them (a vault or a hand-made level), never the planner. Striking the stone is kept for the run: a gate of its mark elsewhere opens as the player arrives on its level, never as a level is made, so a level made before the strike and after it is the same once entered. A strike with no gate in sight is heard from far off, the place unnamed.
- A run's gate never locks the run: what it keeps is shut in by walls nothing breaks, its stone stands where every run of the campaign has it and keeps it (a hand-made level, or a vault a bounded branch's level names) and reaches it from the campaign's start by ways every run has (stairs and branch floors, never a hidden way a quest reveals, burial stairs, or a portal), any scenario that reaches a gate reaches a stone of its mark, the marks are ordered (no stone behind its own gate, none in a ring), and with every run gate shut a generated floor still reaches its stairs, creatures, keys, and stones of the level. A run's gate keeps an extra only. The game's own dungeons have none yet; the showcase has a pair.

## Vaults

- Vaults are hand-made pieces stamped whole into rock. Their entrances are reachable and their locks have keys.
- Vaults drawn at random are rare and spaced through a branch. A vault may be limited to a danger range, a campaign, or named branch levels.
- A vault a branch level names is there for certain, and only there.
- A vault drawn at random may be turned any of eight ways unless its file forbids it.
- A vault that draws a crowd of monsters should be avoidable and pay better loot.

## The endless branch

- The endless branch has no last floor. Every staircase leads to a new floor, and a floor left is gone with its memory.
- A forgotten floor never takes what a quest still needs: a quest's own objects turn up at the campaign's lost and found (the Mynster's altar step in the Ascmearc), an escort catches up with the player, and a unique a kill quest names counts as slain.
- A floor's danger rises with depth without end. Its draws stop rising at the top of the branch's roster.
- Every tenth floor may have a layer boss whose lair hides the only way down until the boss is slain. A slain boss's depth is ordinary from then on.

## The Pits

- The Pits are instances of a shared fiend branch, opened only by a portal miscast. A Pit's danger grows with the player.
- A Pit's fifth floor has a warden whose death seals that Pit. The player is never sealed in.

## Danger and spawning

- Every level has a danger, 0 where none is given. Nothing is drawn or spawns at 0.
- A draw weighs creature types by how near their level is to the danger, times their rarity. Some draws are strays (from anything the campaign knows) or out of depth (above the floor's danger, reaching further at lower odds, with no cap).
- The owner's rule: "anything may come at astronomical odds; that is where the stories come from."
- Dread monsters come at one draw in N, set by the place and rising with its danger.
- A branch floor's locks and hidden things (secret doors, hidden traps) are harder by the branch's share of the floor's danger. Gameplay reads the danger, never the depth; depth only lays out the world (#2094).
- A unique type is met once a run.
- A level with a danger starts full and refills slowly toward a cap, out of the player's sight. Floors the player is not on are frozen.
- The odds are hidden in the game; the wiki gives every one.

## The overworld

- One overworld per campaign. Every cell with local ground is a local area, made on its first visit and kept. Walking off its edge returns to the overworld cell.
- How a land's local areas grow, and its numbers (its levels of the world fields, springs, ponds, ruins, deer, its wild beast, the glade), are data, one table per land: plains, grassland, forest, dense forest, hills, swamp. A road cell is the land of most of its neighbours with the road through it; rivers and lakes have no local area.
- Forest and dense forest grow one way, by two tables (the `woods` kind): clearings where the canopy lies under the land's level; stands by age (old: big trees four or five apart on bare floor with bluebells; middle: trees two or three apart with bushes; young: a thicket of bushes with a few pines), trees set by spacing inside the rim; then trails, a spanning tree over the places animals go (the glade, the way ports, a bank of each pond and stream, the middles of the largest clearings) plus a loop or two where the trails make a long detour, each the cheapest path through the stands (old cheap, thicket dear, water dearer), cleared one cell wide. Dense forest has more woods, more young stand, and fewer clearings drawn to.
- The swamp is a fen: the wetness field against its water level. Above it, shallow water; far above it, deep water, never on the rim and never beside dry ground (water lies all around it). Just below it, marsh with reeds; below that, marsh; further below, grass hummocks with trees (where the canopy also rises above its level) and dead trees. Inside the rim the pools of each stretch of low ground are joined by shallow channels along the lowest ground between them, never across a hummock, and from every way out a way leads to the middle that may wade but prefers dry ground, never wading more than three cells in a row. All of it reads the world fields and hashes of world cells only.
- The local areas are cut from one continuous world. Woods, pines, crags, and pools are where world fields (noise over the whole world, sampled at each cell's world position) rise above the land's levels, which blend halfway towards the neighbour's at an edge, so a tree line or a crag line runs on into the next square. A river's or lake's bank wanders and widens by the world position along it.
- Open country (plains and grassland) is placed by the lie of the land, a world field of long low waves, against the land's levels: still water in the lowest hollows, green grass and flowers in the hollows, patches of tall grass on the slopes, dry grass and a boulder now and then on the crests, and a lone tree on each top, a crest higher than everything within sight of it. Woods grow only in the hollows (copses), except near a woodier neighbour, whose edge carries on into the open. Grassland's water level is higher and its flowers more; the plains have more crest.
- The rim rule: a local area's outermost row and column come only from the world fields and courses (river and lake bands, streams, the road), never from the area's own draws; no later step (joining pockets, trails) changes them, so a retried attempt never changes an edge.
- A local area is always made: its last attempt joins every walkable cell to the rest, through laid water or ruins if nothing else leads there, and is checked only for that, so no square of the world is ever given up.
- The hills rise in terraces: the lie of the land (the world field of long low waves open country is placed by) is cut into four shelves, and wherever a shelf meets a lower one there is a crag, a wall, so the crag lines run on across the edges. Scree (rocky ground, boulders) lies at a crag's foot, pines just beyond it, grass on the rest of a shelf, and the top shelf may hold a standing stone. Each crag line has a break, a ramp of rocky ground through it where it is thinnest, at least one per 30 cells of its length inside the area, never on the rim's two outer cells, and every shelf is reached. Near a border with another land the terraces fade out, so a crag line ends before it.
- Courses cross an edge at ports: a place along the edge and a width, the same for both squares, worked out from the world (the seed, the edge, the kind, and the river and lake bands over the edge's ends, which no road or way port lies under). A road crosses where both cells are road (or one is a location); every edge between two walkable cells has a way, two cells of open ground. A diagonal road crosses at the corner, whose three rim cells are open in every square meeting there; a road that ends in a square runs on as a trail.
- Which sides keep a way out, in order: a way on every side whose neighbour is walkable; a way on every other side one of whose corner neighbours is walkable, at that corner's end; else one way on one side, by a hash of the cell. A way with no square across it is plain open ground on the rim. The map's rim has no ports and no way out. Every square has a walkable rim cell joined to every arrival.
- Near a side the levels blend towards the neighbour's land, halfway at the edge; at a corner the four squares weigh a quarter each. Mountains and the volcano have levels of their own (terrain's `levels`), whose low rock level raises crags over most of the side towards them.
- Streams follow the overworld's drainage, and water runs downhill: every cell that carries water (land, roads, mountains; not locations, bridges, fords, or the pass) has an elevation, water lowest, then each land in its own range (rising away from the water, steeper or gentler by a world noise field spanning many squares), mountains and the volcano highest, rising into their ranges. A priority flood from the water gives each cell its way down, to its lowest orthogonal neighbour, a dip filled to where it spills and its water running on from there (a square in a filled dip shows the standing water as a pond its stream runs through); water never runs to a higher level, and never from the land up into the mountains: a stream comes down out of them but never runs into them, and a valley they wall in ends its streams in a pond. Springs rise in a share of each land's cells (a number per land, and one for mountains); a stream runs from its spring down to the water, crossing each edge on its way at a stream port, as many cells wide as springs above it (at most three). A stream is shallow water all along, so it never blocks a way and a road crosses it on a bridge. A swamp ends every stream that reaches it; a stream with nowhere lower ends in a pond.
- Walk off an outdoor area by a side, step the same way on the overworld, and enter: you arrive on the opposite side at the same place along it (or the nearest open cell of that side). Any other action in between forgets it.
- Leaving an outdoor area by its edge, or by the stairs, is refused while hostiles are near. The refusal names no creature and takes no time.

## Encounters

- Encounters happen on overworld steps. Their chance depends on the land, the time spent, and the time of day.
- Tables match by region, land, moon phase, weather, quests, days, and a level ceiling ("no level floor": the owner).
- Lookout checks decide who spots whom: an ambush, a meeting, or the player's choice to lie in wait, slip past, or fight.
- An encounter's question must be answered before anything else. A party the player escaped stays and is met again.

## Shops

- A shop is a room of goods with a named keeper by its door, ADOM-like. Everything traded that lies on its floor is for sale.
- Picking goods up adds them to a debt. Paying takes no time.
- What the player uses up, they have bought. Only paying, putting goods back, theft, and the keeper's death clear a debt.
- Walking out of the door is never theft by accident. The keeper turns the player back, at a step's cost, and the game asks first: pay and leave, or go back. A player who owes more gold than they carry (goods used up cannot be put back) is turned back once more with the keeper's warning; after it, still short, a step out of the door goes through and is theft, asked first as any other way out. A debt never locks the player in a shop (#2669).
- Leaving any other way while owing is theft, and the game always asks first, so theft is always the player's choice.
- A keeper who is robbed, attacked, or catches the player stealing joins `outraged` and comes after them. That shop never trades again.
- A dead keeper's shop is abandoned: its goods and purse are free.
- The only number the player sees is the price. Presence, Negotiation, talents, and a good keeper's view of the player's alignment move prices within a cap. The player never sees by how much.
- A magic item is priced for its magic, above its base item: each known affix by its tier's item level, a unique's by the unique's own item level. Rotten food, junk, keys, and quest letters are never traded.
- Unpaid goods cannot be shot or thrown.
- The Steal skill takes from a keeper's pack, never from the shop floor.
- Generated shops appear only on rooms and mines levels, in a single-door room (a mine's worked chamber) other than the arrival's. Each branch has its own odds, kinds, and keepers. A town's own kinds are never generated.
- Every shop restocks as the player gains a level: a few goods go, a few of its kind come, their magic made at an item level that climbs slowly with the player's level, the item level (the danger) of a shop's floor outside a town, and its town's trade (quests done, a merchant's stake). A base item comes only once that item level reaches its own, as in loot, so a starting town sells no plate; a potion, scroll, wand, or rod comes once the item level is within two of its own and leaves once it is under half the item level (or half its kind's highest level, if lower), healing, the cures, and identify aside (#2089), and what a shop no longer stocks leaves first. Each level gained counts once, wherever the player is, and the result does not depend on when they look. The game says it only through the townsfolk's talk of hard and better times (#1735).

## Special rooms

- A special room carries an effect that changes the rules while one is inside it, ADOM-like. Rarely an effect covers a whole level.
- The rules ask for the effects at a cell in one way. Percents multiply, glows add, and a flag holds if either source sets it.
- An effect applies to the player and creatures alike unless it says otherwise.
- The first glimpse of a room and the first entry each say a line, once. Perception knows a room only once it has been entered. A whole-level effect is never named, only felt: its line is said on every arrival.
- Light, noise, healing, mana, temperature, and burden rooms change only that one quantity. Everything else follows from it.
- A sanctuary keeps hostiles out. A heavy hall never traps the player. A hall of mirrors fools only the player: creatures read ground truth. A collapsed floor always leaves a sound way round, so its fall may kill.
- A tempting hoard seals and summons guardians when its first stack is lifted. A treasure room hides behind secret doors.
- A greater treasure room has "no door and no corridor, ever" (the owner). It is found by searching for the hollow wall and opened only by digging or a blast.
- Hidden caves are small caves sealed in the rock beside a caves, tunnels, or mines floor, now and then a chain of them joined by squeezes: minecraft-like, for the player who digs (the owner). Nothing leads to one but its one thin wall, found by searching, and a vein of ore along the cave's wall that ends there; no line is said on arrival. The dead wait inside, the spirits and skeletons of miners and adventurers buried long ago; finds a grade better than the floor's, better in each further pocket, and a chest at the end of a chain. Tunnelling into one by another way is fine.
- Dens: sleepers are woken by noise, harm, or a neighbour's cry, never by light or sight. A den's sleepers count toward the spawn cap. Armouries and workshops are homes of animated things.
- Unholy rooms (cursed, draining, haunted): the dead rise, mana ebbs, a rest is haunted. Consecrate lifts them.
- Every altar but an old one belongs to one faith (#2808): hallowed, a goodly faith's; unhallowed, a wicked faith's; crude, a faith's of no side (the Big Ones, the Frogs Beyond). Its glow and its look say whose it is; an old altar is no living faith's. A generated altar's kind is drawn by the dungeon's weights, then its faith among that kind's (by default every faith alike, and no free altar old). An altar hears only its own faith's faithful, at half the price (the Big Ones at the whole); one of the other side is heresy, and any other faith's refuses the prayer; an old altar answers anyone with a boon, nothing, or a bane, and may be spent after a prayer. The rite (Consecrate for the good, Defile for the evil) makes any altar but an old one an old altar, no god's (`spec/12-character.md`). No prayer grants a wish.
- A shrine heals those of its side and hinders the other side: the player by their faith's side (with none, ignored), a creature by its nature.
- A spring never runs dry; the foul water is the price.
- Forge and Temper: every attempt on an item counts for that item's whole life. Failing on an undamaged item damages it; failing on a damaged item destroys it. An anvil never touches affixes.
- A scriptorium doubles Decipher script's marks.
- Hallowed ground is a rite's sanctuary, not a room.
- A room's effect is drawn among the effects it is eligible for. A branch may favour effects with fixed shares or ban them. A new effect turns up in every dungeon that does not ban it.
