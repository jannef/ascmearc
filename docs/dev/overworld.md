# The overworld, the walk, and the chunks

The rules are in `spec/07-generation.md`; the generators' shared contract is `mapgen.md`.

## Decisions

- **The world is truly seamless**: the overworld's surface and the underground are walked
  plainly, with no fakes (the owner). There is no edge to leave a square by: a step off it is a
  step into the next. No travel shortcut or auto-walk joins the map and the walk, and what is out
  of focus stands still: nothing catches up (the owner).
- Floors lie on every other z, 2, 4, ... under the surface and −2, −4, ... above it; a stair is one
  cell of both its floors. Digging goes sideways only.
- A mountain is rock at z 0, diggable as underground; a lake or river is deep water, which may be
  swum and probably kills (the owner). A map step takes a little longer than the walk across.
- **`>` on any cell of the map comes down onto the walk**, the surface `world:0`, in that cell's
  square, on the side the player walked onto the cell from; on a settlement (`settlement` of its
  map terrain), always in its centre, and before a dungeon's entrance (the owner), but for one still
  hidden: a square that names its own place to land does it in `World::own_landing`, the one rule.
  `<` on the surface is the quick leave to the map, refused with enemies about.
- A campaign's overworld map is hand-authored (no generator): edit the file, and keep every
  walkable cell inside a region (a test checks).
- **What the campaign's plan places (`WorldDef::place`) is entered on the world's level at its
  depth**, `world:z`, by any way (`World::placed_in_world`): under the map, or a storey of a tower
  or of Heretogaburg above it. The rest is a level of its own: the levels under Dēaþwīc, the Pits, Meyn
  Bew, and a campaign with no `data/world.toml`.
- **Heretogaburg's gate floor stands on the island's square**, as a hand-made level stands on its
  own, the causeway's road laid to its gate: there is no stair out, and what hunts the player may
  follow them out (the owner). It has no cellars yet: the depths under it are kept free (the owner).
- **A dungeon's entrance is its level 0, on the land** (the owner): a real floor, its stairs to
  level 1 in it (`[dungeon.entrance]`, `mapgen/mouth.rs`). As at a castle's gate, the whole square
  is the floor's place (its record's id), and the cells under a roof (`LevelState::caves`) are where
  its folk come. No mountain beside it: its `map` is a hand-made level, drawn in place of a
  generator's, its folk and loot on that level's `ground` (`Content::is_paved`). What the level file
  would say of a floor (danger, population, loot) is the dungeon's to say, and the arrival line too,
  unless the map has its own: the dungeon's is then said on the floor below. The player
  arrives in it at the first step into it, by `>` or on foot (`World::cave_step`).
- **A hidden entrance is hidden on the map alone** (the owner): it stands from the start, and the
  sight of its mouth, or of a drawn one's floor, finds it (`World::find_mouths`).
- The way to the ducal ring uses no passage and no portal, so nothing that shuts one closes it.
- **While the player is on a storey, the land under it is held**: loaded and frozen
  (`World::hold_land`), so its air shows the land as it stood.

## Chunks

- A **chunk** is a 120 × 120 square of cells (`CHUNK`); chunks order by row, then column, the
  world-coordinate order **every iteration across chunks keeps**.
- A level's grid is **dense** or **chunked** (a slot for every chunk, empty until loaded); a cell
  of a chunk not loaded reads as `None`, as one off the grid does. Map generation, perception,
  and light use the dense `Grid` alone.
- **Which place a cell is** is `LevelState::record_at`: a level's chunk record, or on a chunked
  level its chunk's. Every rule that reads a danger, an item level, a temperature, the weather
  over it, or a town reads the place at the cell it acts at; the player's place
  (`WorldState::here`) decides the sky and light they see. A move into a chunk of another place
  is an arrival there (`World::cross_place`).
- Sight stops at a chunk not loaded, as at a wall, so nothing perceived lies outside the loaded
  chunks.
- Light's sources on a world-sized level never walk its cells: static lights are on each chunk's
  record, and a cell takes sources only from the loaded chunks of the 5 × 5 around the anchor.
- On a dense level every one of these is one test and the old behaviour.

### Focus and the anchor

- **Focus** is the anchor's chunk and its eight neighbours; the **ring** is the 16 around it; the
  **margin** is the anchor's square widened by `focus::MARGIN`. A dense level has no anchor, and
  every bound is the whole level.
- The anchor moves only by a step: after the player's action (`World::refocus`), when the player
  stands more than the margin outside its square. Every move that is not a step (a teleport, a
  blink, an arrival's free cell) keeps to the margin. An arrival anchors at once
  (`World::anchor_arrival`).
- A world-sized level's floods and scans take their bound from the anchor, never the whole
  level.

### Actors by chunk, and focus

The one actor map indexes a chunked level's actors by chunk; `Actors::set_pos` moves an actor and
its chunk entry in one call. Each reader asks the index by its rule, never every actor:
- **who is loaded** (`WorldState::loaded`) for what is seen or lights;
- **who is in focus** (`WorldState::in_focus`) for what acts, hears, notices, or is struck; a
  listener out of focus is frozen and does not hear, then or later;
- `WorldState::in_focus_near` for a reader within a reach of one cell;
- the cell's chunk for who stands on a cell; the allied and npc indexes for allies and named
  characters wherever they are.

The whole map (`Actors::values`) is read only for an id or identity link and the load checks,
each said in a comment; none runs every turn.

### The surface, loaded around the anchor

- As the anchor moves or the player arrives, every unmade square of focus is made at once, in
  world-coordinate order; the ring's wait, and one is made or loaded back right after each player action
  (`World::commit_queued`). The queue is the state as it stands, so it is saved and hashed with
  it.
- What a chunk holds at any depth is `Content::world_square`, and its terrain is made by
  `mapgen::Lay::terrain`; its contents are drawn as it is committed, then it is
  stamped at its chunk (`LevelState::stamp`): **one destructure names every layer**, so a new
  layer fails to compile until it is moved.
- Under the map a chunk no place owns is rock, and a place that owns one lies in rock there: made
  as it would be alone, then laid in (`Terrain::laid_in`), its edge as breakable as any wall. A cell
  of a place's own map is found in the run by `surface::level_at` and `Placement::cell` alone (a
  crypt lies turned). Nothing breaks the shaft of a stair that passes it,
  nor the column under an endless branch's entrance (Dēaþwīc).
- A rock chunk's record is a dungeon's (no sky, the underground's temperature) while the land
  beside it keeps the surface's, cell by cell. The pass's record is the surface's.
- A hand-made level placed on the surface is its square: stamped centred, its layers moved in
  under its own record, its per-level steps run as the square is committed.
- A shop restocks only while in focus and not frozen.

### Eviction and the cache

- As the anchor moves, every chunk loaded outside the 5 × 5 is stored and every stored one
  of focus is loaded back, in world-coordinate order; the ring's wait in the queue, whether or not
  the cache keeps their base. A level left is stored whole.
- Storing and stamping move a chunk's layers one way (`LevelState::take_layers`, `put_layers`):
  a chunk keeps its terrain as its differences from its **base**, the terrain its generator makes
  (so the generator's version must match, `mapgen.md`), and drops its ice.
- The cache of bases is the `World`'s, not state: a run with the cache and one without hash the
  same, and a chunk stored and loaded back is the chunk it was.

### Freezing

- A chunk out of focus is frozen and comes back exactly as it was: as it thaws, every moment in
  it moves on by the time it was frozen (`LevelState::shift_chunk`). **Each timed type is shifted
  by an exhaustive destructure** (no `..`): a new field fails to compile until it is shifted or
  named untimed.
- **Nothing but the weather's ice writes into a frozen chunk**: the guards sit at the writers every rule goes through
  (`World::set_terrain`, `LevelState::stain`, `LevelState::char`, `World::lands_on`,
  `World::free_cell_within`, `World::lay_web`, ...); a missile, bolt, or ray stops at its line as
  at a wall.
- **A creature stepping in** is the one thing that enters a frozen chunk: every move by rule
  within a level goes through `World::move_actor`, and one that crosses into a frozen chunk
  freezes there and then.
- The ice, statuses, and the player's memory are not shifted: a loaded chunk's ice follows the
  weather, frozen or not. Dense levels keep their rule: what
  came due while the player was away happens on their return.
- Freezing and thawing run on the anchor's move, an arrival, a departure, and a square made in
  the ring, never on an ordinary step.

### The map and the walk

The surface left by `<` is **held** while the player stays on that map cell: `>` straight back
down finds it as it was. Any other way off stores it. Map steps pass the run's clock only.

### The worker

Natively a thread makes squares' terrain ahead of the action that commits them: on the walk, and
on the map for what a meeting or `>` there would make at once. It never makes
contents, and terrain is a pure function of the seed and the place, so its timing changes how
long an action takes, never what it does: a run with it and one without hash the same. The web
has no threads.

### The client over a chunked level

Nothing the client keeps per frame is the level's size: the map grid is the viewport and a
margin. The level's size is read only by the camera's clamp and the look and aim cursors.

## Local areas

Each land's square grows by its table in `data/lands.toml`: its generator kind and its levels of
the world fields. **A new land is a table there**; the loader refuses a land without one.

- **World fields**: lattice values hashed from the seed, the field's name, and the world
  coordinates, so squares side by side read one unbroken field.
- **The corner rule**: a neighbour's weight is its share across the columns times its share
  across the rows, so the four squares at a corner read it alike.
- **The rim rule**: the courses (river and lake bands, streams, the road) are laid first, then
  the whole rim is sealed and only field passes write it, from world fields and hashes of the
  world cell. A retry never changes an edge. The rock round an entrance (`placed::crag`) is laid
  first of all, over the rim too on a mountain's side, where no port lies.
- **The bands are one world function**: a lake's or river's water at a cell depends on the world
  alone, never on the square asking, so water runs on across a chunk line as one body and deep
  meets deep. A river's **course** is drawn from the map alone.
- **Ports** (where a road, lane, way, or stream crosses a side) are a pure function of the seed,
  the edge's two cells, and the bands, so both squares of an edge compute the same ones. Every
  side whose neighbour is walkable keeps a way out.
- **The fall**: water runs downhill; no stream runs to a higher level, and mountain water never
  goes back up. It is made once per run of the world (the `World`'s, not state).
- **Land borders**: `borders::lands` is a cell's land from the seed, the map, and its place
  alone, the one answer the generator, forage, and fletching read.
- **The steading**: a lone farm whose way in is its own square, laid from `steading/<id>`, the
  same in every attempt; its folk placed with no draw.
- **The last attempt cannot fail**: a square has two attempts, and the second joins every
  pocket, so a square is never given up.
- An outdoor vault's `lands` limits it to those lands; a placed level's or outskirts vault is
  pinned and never drawn as a ruin.

### Tune by eye

`cargo dev-cli gen --level local:25,20` prints an area one character a terrain, `--edge "E:way@17"`
sets its ports by hand (`cli.md`); the `forest` scenario captures one.

## Hidden locations and named places

- A hidden location works like a secret door: the grid holds the plain terrain, so only the
  reveal and the dev views read it. `World::reveal_location` is the one reveal, by id, on every
  level of the campaign that holds it; no stream is drawn.
- **A hidden way with two ends**: a generated level's far end shares the id of a hand-made
  level's hidden location, so one reveal opens both, on levels made before or after it.
- Coming there another way reveals: leaving a way up's first floor to the map
  (`World::reveal_way_out`), or coming to a place in the world, from the next
  chunk or from the map (`World::mark_way_into`), reveals the hidden location that leads to it or to its dungeon.
- **A dungeon's entrance is hidden on the map alone** (the owner): it stands in its square, and a
  player who knows of it may go in. The sight of its mouth reveals it (`World::find_mouths`); until
  then its square goes by the land's name and `>` lands as on any.
- A named place (a legend's `name` and `note`) is kept by its legend key; the author keeps it off
  a hidden cell, which it would give away.
- A rumoured route marks the map's memory from the terrain grid alone, so hidden locations stay
  hidden.

## The world's data

A campaign's world is its `data/world.toml`: which hand-made levels stand on the surface, and
its towns' outskirts. Load checks: a placed level is the campaign's own, fits one chunk with a
margin of land on every side, one level to a chunk, in the square of the location that leads
into it, with no water on its map's edge but its watercourse (a river running in and on out is
a property test over every campaign, not a load check); a run of road on its edge is a track end (one cell) or
a road end (two), and a square with a road beside it on the map has a road end. An outskirts
square is one of the eight around its town, a land square, and takes the town's place, so no
arrival line between them. An outskirts vault is left out when it finds no clear site, so nothing
a quest, a service, or a shop needs stands there: the town's own level holds all of it.
