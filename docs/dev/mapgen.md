# Map generation

The rules are in `spec/07-generation.md`; the surface's squares and the continuous world are
`overworld.md`; special rooms are `world.md` "Room effects". The generators at work, step by
step, as animated GIFs: [mapgen-gifs/](mapgen-gifs/README.md).

## Keyed random streams

- Every generated level draws from ChaCha8 streams derived from the run seed and a label: the
  map from `map/<level id>`, and **every later step from a stream of its own**, so adding or
  changing one step never moves what another draws, and a floor without a step's feature is
  exactly its old self. A new step gets its own label.
- The labels: `traps/`, `secrets/`, `deep_water/`, `cracks/`, `hidden_caves/`, `hidden/`,
  `outline/`, `floor_kind/`, `population/`, `vault_monsters/`, `statue-names/`, `swarm/`,
  `loot/`, `vault_chests/`, `chests/`, `treasure/`, `gear/` (each `<level id>`); `site/<branch
  id>/<n>` and `vault_phases/<branch id>` for what a branch's floors share; `courses/<id>` and
  `steading/<id>` on the surface.
- **One loot stream a level** (the owner, 2026-11-26, #2161): `loot/<level id>` goes on, never
  restarted, through the floor loot, the dens' hoards, the tempting hoards, the rooms' own loot,
  and a hidden cave's finds, in that order. Adding loot never changes a level's terrain.
- In play every rule draws by a key of its own (`<rule>/<decision>/<actor key>@<second>#<n>`,
  `rng::draw`, "Keys" in `rng.rs`): there is no shared keyed stream (#1662).
- `Rng::weighted` is the one weighted draw; the loaders of drawn tables refuse a sum that
  overflows (`rng::weight_sum`).
- Generation is integer-only.

## The generator contract

- A generated level is made in two calls. `mapgen::terrain` makes its terrain (cells, features,
  vaults and their creatures, stairs, rooms, traps, secret doors) from the seed, the place,
  and a `Shape` that only floors remade on every visit read. `mapgen::contents` then draws its
  contents (loot, population, dens, hoards, chests, gear) from the `Visit` as it stands when the
  level is committed. Terrain is a pure function of the seed and the place, so a worker can make
  it ahead.
- A level that fails validation is regenerated from the next derived stream.
  `connect::validate` is the final check everywhere: walkable cells and every door (secret ones
  too) reached from the `<`, and the stairs and a key to each lock reached without a key or a
  search.
- A valid level then hides its branch's traps (`mapgen::hide_traps`) and a few doors
  (`mapgen::hide_secrets`: never a locked door, a patrol's, a shop's, or a vault's, and only
  where `connect::validate` still passes, which treats a secret door as a door for reaching
  every cell and as a wall for reaching the stairs and the keys).
- *Far* means far to walk (`walks`, eight ways), never a straight line.
- Each step after the first lays things only where nothing earlier lies, stands, or is trapped,
  and never turns a cell with something on it into terrain that cannot hold it.
- **What the player reaches is asked of one definition**, a level's ways (`connect::Ways`):
  validation, placement, and the loader count them alike. A hand-made level, a mod's too, is
  checked at load (`level.rs::check_ways_out`): from its arrival, its ways reach each of its
  stairs and hidden locations.
- The insta snapshots (`src/mapgen/snapshots/`, `src/mapgen/local/snapshots/`) hold terrain and
  stairs only, not what is put on them. A changed layout: review the maps in the diff, then
  accept deliberately.

### The generator's version

A stored chunk of the world is kept as its differences from the terrain regenerated for it, so
terrain that came out differently would corrupt it without a word. A save records
`mapgen::MAPGEN_VERSION` and another build refuses it. **Bump it with any change to what a
generator makes** from a seed and a place: its code, a table it reads, or data that tunes it (a
land's shares, a vault's map). A change to contents alone leaves it. `mapgen/golden_tests.rs`
hashes the terrain of a few squares and floors: when one fails, bump the version and put the new
hashes in the test.

### Blocking things

**Blocking things go through one placement step** (`place::blocking`): a generator that stands
something not walked through on a floor passes the cell it drew and the thing's allowed area,
and gets back that cell, the nearest one that cuts no way, or none. Nudging draws nothing. A
recipe that adds a blocking thing places it through this step. Hand-made content (vault
interiors, hand-made levels) is exempt. A seal gate counts as a way, and the four cells beside a
seal-stone are never taken.

## Generator parameters

- Data picks a generator's kind and its numbers; the order of its steps is code, as the order
  is the algorithm: no pipeline type, pass registry, or steps listed in data.
- Every tunable is data, not a const: `data/generators.toml` gives every kind's full table, a
  branch's or row's `generator` overrides only the fields it names, and a row of another kind
  starts from that kind's defaults. **Changing a default changes every branch of that kind**:
  the snapshots catch it.
- A ramp (`ParamRamp`: a number, `[first, last]`, `[first, middle, last]`, or a squared curve)
  runs a parameter over the branch's floors of that kind.
- The surface's lands pick their generator the same way, in `data/lands.toml`.

## Branches and level plans

- A `[[dungeon]]` holds only the branch's fields; `[dungeon.level]` is the level template and
  `[[dungeon.levels]]` rows layer over it field by field for their depths. Each depth resolves
  to one `LevelPlan`, so any level field may vary by depth. Rows are read by hand, not serde's
  `flatten`, so an unknown field is still refused.
- The checks are on the resolved plan, not on which table gave a field. Plans are derived at
  load: saves are unaffected.
- What a floor gives in play (loot, creatures, locks, hidden things, arrival experience) reads
  its danger, never its depth; depth only lays out the world (#2094).
- A branch's first level is 1, or 0 with an `[dungeon.entrance]`: ask `DungeonDef::first`,
  `first_id`, and `depths`, never `1..=depth`.
- Ways up: a branch's `below` makes its deepest `>` lead to another branch's level, which gets
  one more `<` per such branch, placed with no draw. A bottom: a branch's `bottom` names a
  hand-made level that carries its own `<`.
- A generated level's hidden location is placed whether its way is revealed or not, so the cell
  is a pure function of the seed and the level.
- A plan's `walls` replaces the palette's wall; such a floor gets no sealed room,
  and nothing on it is dug.
- Special-room and shop odds may vary by depth (`room_effects`, `shops` in a template or row),
  resolved once per depth at load.
- Layer bosses: an unslain boss's lair is stamped and its `>` held hidden until the kill opens
  it.

### The Pits

A portal branch exists only as instances, `hellegeat@S:N`: every stream is labelled by that id
and its floor seed is the run seed, so a Pit's map is a pure function of the run seed, `S`, the
depth, and the player's level as the Pit was first entered (kept in its record). A Pit's warden
lair is stamped whether the warden lives or not. The loader refuses stairs, hidden locations,
quests, and `below` naming a Pit's floor.

### Endless branches

`generate_for` runs an endless floor under its own seed, so `cargo dev-cli gen --level
grundleas:3 --seed S` shows what that seed makes, not a run of seed `S`'s third floor. The
population's danger stops rising at the roster's top; the dread and the hidden and lock ramps
read the floor's rising danger.

## Vaults

- The author's reference is `assets/vaults/README.toml` (the loader skips it).
- Named vaults (a range's `vaults`, pinned) are stamped first; a floor where one fits nowhere
  fails the attempt. Pinned vaults never turn and draw nothing extra, so a branch without named
  vaults draws what it did.
- A random vault is turned one of the eight ways by a draw from the map stream as it is tried.
  `content/vault_turn.rs::turned_template` destructures `LevelTemplate` by every field: **a new
  field with a position or direction must be decided on there**.
- `mapgen::spaced_vaults` deals a branch's random vaults round phases, so no vault comes within
  four floors of itself in a branch, with no saved state. A vault's `danger` keeps it off floors
  whose pools could draw outside it.
- A vault is told its size and its doors (`content/vault.rs`): the drawing is the smallest room,
  and a repeated strip makes the larger ones, read from the file at load. Every way to stamp a
  random vault goes through `mapgen/vault.rs` `turned`, or `sized` and `doored`.
- Vaults hold their own keys, and every stamp is tested: every shared dungeon vault onto every
  kind of floor that stamps random vaults. **A new shared vault joins the test by being in
  `assets/vaults/`**. The old "every vault stamps in 600 seeds" statistical bound was dropped
  (the owner, 2026-12-07).
- A vault's `monsters` cells are drawn with the population from their own stream; the population
  keeps off them, and a hidden trap never lies on a route the vault writes for its pool.
- Test fixtures at peace leave the shared vaults out: a tag pool holds only types hostile to the
  player.
- Outdoor vaults (ruins, steading parts) are stamped by the surface's generator; one with a shut
  door cannot be a ruin.

## The seamless surface

The overworld and the underground are **truly seamless**: plain walking, no fakes (the owner).
Everything a square writes on its rim is a world function of the seed, the map, and the world
cell, so two squares agree on every shared cell; the rules are `overworld.md` "Local areas".

The overworld maps and the vast level are hand data: edit their files.

## Generation time

`ascmearc-cli sweep --time` times every generation (core counts attempts; only the CLI reads the
clock). **It is a report, not a test**: nothing passes or fails on a time. A change to a
generator quotes the table before and after and is held to these targets (release build, all
attempts):

| Level | Target |
|---|---|
| a surface square, 120×120, drainage included | 25 ms |
| a dungeon floor up to 120×60 | 30 ms |
| a floor over two chunks (240×120); caves | 450 ms; 1 s |
| a floor over four (240×240) | 1.5 s |

25 ms keeps a chunk made on the web within one action near 60 ms (the web takes about 1.7 times
native).

## The generators

One line each of what a new one must keep; the module docs list the steps.

- **What knows nothing of the game is `ascmearc-floors`** (`MIT OR Apache-2.0`): `Pos` and `Grid`
  (one type, under the simulation's names too), the searches, the regions, the
  corridors, which wall a loop opens, the caves and their styles, growth, and noise. Chance comes in as `draw(n)`. A pure step goes there; one that
  reads `Canvas`, `Content`, or `Rng` stays here.
- **Voronoi** (`mapgen/voronoi/`, its corridors, loops, and locks in `mapgen/rooms.rs`): every floor
  of rooms and corridors. **Placing stairs is never a generator's job** (the owner): the branch
  gives each floor its stairs (`mapgen/stairs.rs`), one cell of the world's grid on both floors a stair joins.
  A place a kind cannot give a stair is a rule there, which the floor above and below keep too,
  never another attempt. A locked room's key lies at least a third of the floor's longest walk from
  each locked door. The priority is
  stairs, then hand-made rooms, then ordinary ones: a hand-made room the level names always stands,
  and only ordinary rooms shrink or drop. It is made to need no second attempt, and its tests fail
  on one. A dungeon's look is its numbers in `[voronoi]`; no code asks which dungeon it is.
- **Caves** (`mapgen/caves.rs`, `mapgen/voronoi/caves.rs`): by the rule of the voronoi floors
  above, the stairs are given and the first attempt stands. Each region draws one of the floor's
  styles, each the trained weights of one small net (`data/rules/cave_styles.toml`), never written by
  hand but trained (`cargo xtask style`); an example map is our own or in the public domain.
  Whatever the weights say, the floor stays joined.
  Cealdhlāw's tunnels are such caves, small and far apart. Grundlēas's floors draw on every
  style. `one_way` (Ūtgang, the Skeul Hir) leaves no second route: no step opens a cell that closes a
  ring, or closes one that starts a pillar, and no pool is laid.
- **The last attempt** (`voronoi::caves::open`): one open hall, for any kind of floor. It has the
  given stairs, the vaults the level names, and a lair's way down; anything new a floor cannot do
  without must stand there too.
- **Loops** (`mapgen/loops.rs`): open a wall only where two places are close through it and far
  apart on foot; the pass draws nothing. A looped room is never locked.
- **Deep water** (`mapgen/deep.rs`, caves only) and **shallows** (`mapgen/shallows.rs`): graded
  after validation; a square's rim is never graded.

### The room graph and the seals

`graph::Plan` is a floor of rooms as a graph; `seals::plan` cuts its spine at the smallest cuts into
gates and puts each stone in the region before. `seals::validate` floods from the `<` opening
each gate whose stone it reaches, eight ways as the player walks; a gate of the run never opens
there. A room with a gate or stone is never locked, special, or a shop.

### Mines

The stairs are given and the first attempt stands, by the rule of the voronoi floors: the station
is laid round the `<`, and a drive joins the `>` to the workings. What every floor shares (the
lodes) is a site drawn from `site/<branch id>/<n>`, a pure function of the seed and the branch,
never saved; where a lode meets a floor's station or a named vault, the lode gives way.

### The minster

The owner's plan (2026-12-03): a central room, four corridors, four quarters each divided alone,
the named vaults first. A room lies round each stair it is given, no two in one quarter. Deeper
floors flood and fall to ruin by ramps. **The stairs are always
joined without a swim**: deep water is a choice, never a toll (#1752).

### The castle

A built place laid from the outside in, rooms opening into rooms, no corridors. Its site is the
same on every floor and attempt; every castle floor of a branch has one size (checked at load). A
castle that `climbs` stands on the land with a gate for its stair out (`castle/gate.rs`), turns the stairs, and ends in a roof whose weather `roof_weather` holds.

### Towers

A tower goes **up** from a hand-made clearing to a hand-made top; `Content::fit_tower` gives every
floor the clearing's size and footprint and fixes the stairs at load, so floors are made in any
order. Its floors are outdoor (the sky comes with the kind) and get no vaults, special rooms,
secret doors, or locks (`world.md` "Towers").

### Hidden caves

Small sealed caves in the rock of caves and mines floors, each a sealed special room
with one breach, from `hidden_caves/<level id>` after validation. Arriving, the player is told one
is on the level (its room effect's `arrive`), never where.

### The fill and the rock chunk

The surface's squares without a local area (`mapgen/fill.rs`): a lake is deep water in every
cell; a mountain is a rock chunk, `void` behind a rim of `wall`, under the underground's record.
Neither can fail.
