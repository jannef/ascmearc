# Special rooms

Developer notes for special rooms (the second wave's design is
`docs/design/special-rooms.md`; #3663 cut the rooms that only changed a rule while one stood
inside). Every special-rooms change edits this file, not the generator notes.

## Data

`data/room_effects.toml` holds the shared odds, `chance` (33: percent a floor makes a special
room) and `per_level` (1); each effect is one file under `data/room_effects/` (`NNN-id.toml`,
loaded in file order; `content/room_effect.rs`), its fields documented in
`data/room_effects/README.toml`. At most 256 effects (a `u8` id); ids are indices (in the save
fingerprint). The loader checks only what resolves and what the code needs (#1205): no ranges on
the numbers. `RoomEffectDef::eligible` reads `min_cells` and `max_cells`;
`RoomEffectDef::can_pervade` says what may cover a whole level (a level file's top-level
`effect`, Defile's cursed level): an effect with a `pervade` line and nothing laid in one room.

Effects today, by weight (sum 100): teeming den 22, altar 16, tempting hoard 13, sanctuary 12,
spring 10, armoury 9, scriptorium 8, forge 6, treasure room 3, greater treasure room 1. Weight 0,
never drawn: cursed (Defile makes it in play), hearth (a level file's `[[room]]` only: the
wizards' tops, `docs/dev/towers.md`), and hidden cave (made by its own step).

A dungeon's `room_effects` (in a `[dungeon.level]` template or a `[[dungeon.levels]]` row;
`content/dungeon.rs`, `RoomOddsSpec::over`/`resolve`, field by field: the row's, the template's, the
shared file's) sets `chance`, `per_level`, `favoured = { id = share, ... }` (fixed shares in
percent) and `banned = [ids]`, resolved into `RoomOdds { chance, per_level, favoured, banned }`.
Content errors: unknown ids (the numbers are the author's, #1205: shares past 100 leave the rest
undrawn). Fyrdelf favours the armoury at 20, Fennmynster bans the forge, and the towers and some
branches set `chance = 0`.

## Generation

`mapgen/special.rs`, last, from the level's map stream, so a level without a special room keeps
its terrain. `budget`: how many the floor makes, one with the odds' `chance` and again for each
further one up to `per_level`. `fill` then makes them until the floor holds that many (`taken`
counts all but a hidden cave): each kind drawn first (`draw`) among those the floor `allowed`
(a den with a population of its own only where it is peopled, `den::peopled`), then tried at the
floor's spots in a drawn order until one makes it; a kind made at none is set aside and another
drawn. `fill_rooms` is `fill` over the rooms of a rooms, minster, or mines floor (`Spot`: each
room but the arrival room and vaults, its box with its walls and doors); `cave_rooms` over eight
cave chambers well away from the arrival. A room with `secret_doors` must fit one
(`treasury::fits_room`), and a sealed effect is stamped as a box of its own
(`treasury::stamp`). `place` draws an altar's kind first (`roll_altar`) and stands a `dressing`
after `make` (`dress.rs`).

A castle's roles (`mapgen/castle/roles.rs::dress`) come under the same budget: each role room, in
a drawn order, is made its effect (the chapel an altar room, the armoury, the smithy a forge, the
library a scriptorium, the strongroom a treasure room) while `special::taken` is under it and the
effect fits, else gets its furniture. What budget is left goes to the plain rooms of its ranges
(`castle/finish.rs::special_rooms`, `special::fill_rooms`).

`draw`: if any eligible effect is favoured, one draw in 0..100 walks the favoured ones in effect
order by their shares; past them (or with none favoured), a weighted draw by `weight` over the
eligible effects that are not favoured; if that set is empty, over the favoured ones by their
shares. Adding an effect changes what existing seeds draw (#402).

## Teeming dens

Filling (`mapgen/den.rs`, `den::fill`, called in `mapgen::contents` right after
`population::populate`, only on a branch level with a danger): every special room whose effect has
a `swarm` gets `Swarm::sleepers(free cells)` sleepers from the level's own stream `Rng::swarm`
(`swarm/<level id>`), and `Swarm::hoard(placed)` items (one per its `per_sleepers`) from the level's loot
stream (`mapgen::Loot`, `loot/<level id>`, going on after the floor loot and before the tempting hoards: one loot stream a level), so nothing else on the level moves. Free
cells: the room's cells of plain floor (the palette's) with no stairs, light, trap, or creature.
Candidates: `Content::candidates` of the branch's population and of the generic list, filtered to
types hostile to the player (`Content::stance` against the `player` creature) and not unique. The
theme (`Theme::roll`): no draw when both percents are 0; else one `below(100)`, then for a warren or
a tribe one `danger::draw` for the first type. Per sleeper: `Theme::draw` (mixed: `danger::draw`;
a warren: the type; a tribe: `danger::draw` over the faction's candidates, else the first type),
then a cell (`swap_remove` of a drawn index). Each is a `CreatureSpawn` with `asleep: true`, no
route, `rolls_gear: true` (so `gear::arm` rolls it after the population, in spawn order). The
hoard: `loot::find` of the den row at the item level + `loot_level` (the visit's finder), and
apart from it the effect's `swarm.purse` (the purse table's `den` row, `docs/dev/wealth.md`), each
on a plain floor cell of the room (stairs and lights left out) drawn anew, on one fork of the loot
stream. `population.rs` keeps
its creatures and their routes out of a den (as out of a sanctuary), and `special::make` refuses a
den where a generator patrol walks. `travel.rs::make_creature` gives a spawn with `asleep` the
first status that `sleeps` (`Content::sleep_status`) at one degree.

Sleep (`world/creatures/den.rs`): a creature whose effects include a status with `sleeps` (Asleep:
`data/status/`, `max = 1`, no `eases`, `seen = "asleep"`) — `World::asleep`:

- The player asleep (a hex's backfire, a night hag's Slumber, a rod's cloud they stand in) acts
  as ever, then sleeps on for the status's `player_turns` (Asleep: 3), helpless: `run_turn` adds
  that many waits' price to the action's, as it adds a faint's (`World::doze`, kept in `dozing`;
  not for a sleep given during that very action, `World::fresh`), and `World::doze_ends` wakes
  them as the turn ends. A blow before then wakes them (`wake`), and at the top of the schedule's
  next step `World::roused` gives back the lost turns not yet slept (never past ready). A sleep
  with no `player_turns` ends at the action instead: `World::spend_actions` ends the player's
  `sleeps` statuses as it eases `per_action` ones (#2674). A creature's sleep never ends there.

- `creature_turn` first asks `World::slumbers`: a sleeper's turn is a wait (× `stride::STRIDE`
  while the player rests), its `heard` cleared; it never reaches `coarse_turn` or `decide`.
- `World::unaware` (`ambush.rs`) is true for a sleeper whatever it sees: a sneak attack lands.
- `World::spread_noise` (`world/turn/hearing.rs`) is where every noise is heard (`make_noise_at`
  and `sound_at` call it; `noise::hearers` decides who it reaches, the hearing check who hears:
  `docs/dev/hearing.md` "The hearing check"): each hearer keeps the `Heard`, then each sleeper among
  them wakes when it heard it at its den's `wake` stage or louder (`wakes_to`; `Here::swarm`, the
  room's only; any stage outside a den).
- `World::hurt`: harm that leaves an actor alive (spared or not) wakes it.
- `World::wake`: removes the sleep status (not through `ended`; the player woken is told the
  status's `end`, "You wake up."), says "The <creature> wakes up." if the player's last perception sees its
  cell, and cries: `make_noise_at(id, Act::Mutter, cry × 100 / VOICE_NOISE)` (a voice of `cry`), which recurses into `spread_noise`. Each sleeper wakes once,
  so the cascade ends; it is deterministic (hearers in actor order, each hearing check a keyed draw).

Sleepers are ordinary hostile actors otherwise: `hostiles_here` counts them toward the spawn cap,
a kill is `kill_hostile`, the status is saved and hashed with the actor. The `bench-turns` `delf`
fixture branch favours teeming dens (`xtask/src/bench.rs`).

## Homes of animated things

#487 (animated objects A5, `docs/design/animated-objects.md` §10.4): the armoury, a teeming den
with two additions any den kind may use.

- **A den's own population** (`swarm.population` → `Swarm::kinds`): `den::fill` draws its
  sleepers from `Content::candidates(kinds)` (no uniques, any faction) with no generic list (no
  strays; an out-of-depth draw that finds nothing deeper falls back to the danger), the theme
  rolled over the same; `den::deeper` adds `swarm.danger` to the floor's danger for the draw
  (capped at `MAX_DANGER`; none on a floor without one). Eligibility (`den::peopled`, asked by
  `special::allowed`): such a kind is drawn only where a candidate of its population
  `danger::weighs` at `Canvas::least` (`DangerRule::at(depth, 1)`, the floor's danger for a
  player of level 1: the map stage reads no player) + `swarm.danger`. The branch's own population is not read, so a branch of
  kobolds has armouries of blades.
- **Dressing** (`mapgen/dress.rs`, `dress::dress`, called by `special::place` after `make`
  succeeds, from the map stream: only a room with `dressing` draws more): `Dressing::pieces`
  of its walkable cells; candidates are its cells of free plain floor (`is_free_floor`, no
  patrol, trap, or object) with a cardinal neighbour that is not walkable and no door among the
  eight; each is drawn (`swap_remove`), skipped if the room's walkable cells would no longer be
  joined without it (`special::joined`), else set to the terrain. A room with `dressing` and no
  candidate at all (`dress::spots` empty: a cave chamber in the open, no wall by any of its
  floor) is never made (`special::make` refuses it, with no draw, as it does a `feature` with no
  cell), so no armoury stands bare. The den's fill runs after the
  map, so racks are never a sleeper's or a hoard's cell (they are not plain floor). A hand-made
  level's `[[room]]` gets no dressing and no sleepers.

Terrain: `weapon_rack` (`‡`), not walkable, transparent, with a
description. Tests: `content/room_homes_tests.rs` (dressing's and the den fields' parsing and
refusals, resolving the population) and `mapgen/homes_tests.rs` (fixture branches of kobolds at
danger 3 and 30, and Fyrdelf's bottom floor).

## Tempting hoards

Items (`mapgen/hoard.rs`, `hoard::fill`, called in `mapgen::contents` right after
`den::fill`, only on a branch level with a danger): every special room whose effect has a
`hoard` gets `hoard.items` items, each `loot::find` of the hoard row, and apart from them its
`hoard.purse` (the purse table's `hoard` row, `docs/dev/wealth.md`), at the item level + `loot_level` (the visit's finder), each on a plain floor cell of the room (the palette's floor,
no stairs, light, or trap) drawn anew, from the level's loot stream (`mapgen::Loot`,
`loot/<level id>`), going on after the dens' hoards and before the rooms' own loot, never
restarted.
`population.rs` keeps its creatures out of a hoard and `special::make` refuses one where a
generator patrol walks, as for a den: it lies unguarded.

Sealing (`world/fixtures/hoard.rs`): `World::lift_in_hoard(at)` is the one line in
`carry.rs::pick_up`, after the pick-up is said. Inside a room with a `hoard` that has not sealed,
the first lift marks it `sealed` and `seal` runs: every cell of the
room (`cells()`: a rooms level's rectangle holds its walls and doors) that is an open door with
nothing in the doorway is shut (`set_terrain` to its `closes_to`), every closed door there then
gets `Lock::new(None)` unless it is locked already (only a skeleton key fits; `lock_difficulty`
adds the branch's depth), and each makes a slam through `sound_at` (`Banging`, `KICK_NOISE`, no
maker: sleepers and creatures hear it as a trap's noise); "The doors slam shut!" (`fixtures.doors_slam`)
when any. No `Event::DoorClosed` is sent (the pick-up has no event list; the screen follows the
terrain). Then `guard`: on a level with a danger rule (`Content::spawning`) and a danger,
`rng.range(least, most)` guardians from the gameplay stream, each `danger::draw` at the
danger + `hoard.danger` over the branch's population and generic list (`Content::candidates`,
hostile to the player, not unique), placed by `travel::make_creature` (`rolls_gear: true`, awake,
no route) on a cell from `guard_cells`: the room's walkable cells with no actor, door, or stairs,
those on its edge (a neighbour outside the room or not walkable) first, among them first the
cells the last perception does not see (`Perception::sees_actors_at`), then the seen ones, then
the inner cells; each cell taken once. Saved: `sealed` on `SpecialRoom`. The `rooms` dev layer adds `, sealed`.

## Treasure rooms

#617 (chests C5, docs/design/chests-and-treasure.md §6.1, §6.3–6.6). `mapgen/treasury.rs`:

- **Eligibility**: on a rooms level, `fits_room` (asked by `special::fill_rooms`): the room has a door, no staircase, nothing lying in it (the
  locked rooms' key), no locked door, and `aside`: the down staircase and every key outside a
  vault are still reached from the up staircase without its doors, locked doors, or secret ones
  (so sealing never breaks `connect::validate`; about one room in three qualifies). On a cave
  level, a box fits (`spots`).
- **The cave's box** (`stamp`, in `special::cave_rooms` in place of the chamber): its interior
  `box_size(min_cells)` (one wider than square, at least 9 cells: 4 × 3), its interior and ring
  all rock (`pal.void`), off the edge, not stamped, in no special room, with at least one ring
  cell (not a corner) 4-adjacent to walkable cave floor outside it (`door_spots`). One
  `rng.pick` among the spots and one among its door spots, from the map stream; the interior
  becomes floor, that cell a closed door, and `special::make` keeps the room (its rect with the
  ring). `build_walls` makes the ring walls.
- **Sealing** (`seal`, in `generate_for` right after the first `connect::validate`, before
  `hide_traps`): each rim cell of such a room that is walkable or a closed door becomes a closed
  door, then a secret door (`secret_look`, `Secret { door: door_closed, difficulty:
  search().secret_door }`), outside the branch's `secret_doors` count; `hide_secrets` then
  never picks them (they are no longer doors). If `validate` then fails (the eligibility makes
  it rare), the cells are put back and the room is dropped (plain). No draw.
- **Contents** (`fill`, after `chest::fill`, before the gear): `Rng::treasure`
  (`treasure/<level id>`), per room with `treasure` in room order: the `chests` dice, per chest
  one `rng.pick` among the free floor cells that touch no door or secret door of the room and
  leave its walkable cells joined (`special::joined`), then `chest::lay` (lock, trap of the
  branch's that fit a fixture, `roll_contents`, the mimic draw: a floor chest's draws); then
  its `purse` at the item level (`wealth::purse_placed`, the purse table's `treasury` row: the
  `coins.heaps` dice, per heap a cell and `coins.dice` × `each` coins of `wealth::currency`;
  the `gems.dice`, per gem a cell and `gem::loose`). Free cells:
  the room's plain floor without stairs, light, trap, lock, chest, or creature (a floor chest's
  mimic); a chest's cell also has nothing lying on it (#661: its terrain is no floor, so a pile
  there would lie on a wall); chests take theirs away, heaps and gems share. A room too small for its chests holds what fits.
- The floor's population keeps out of it (`population.rs`), and `make` refuses one a patrol
  walks through, as for a den or a hoard. Floor chests (`chest::fill`) may still land inside.
- **The hint** (`world/fixtures/treasury.rs`, `arrive_lines`): in `World::travel` after the `pervade`
  line (a hidden cave's too), and in `World::new`; per effect with an `arrive` line, if the level has a room of it not
  `entered` that the player does not stand in, the line once (effects in id order). Nothing
  saved.

### Greater treasure rooms

#618 (chests C6, the design's §6.2, §6.3). The `great_treasury` effect, `sealed = "dig"`:

- **The box on both generators** (`treasury::stamp`, `fits_box`): the same box as a cave's
  treasure room, but its way in must be beside a walkable cell reached from the up staircase
  (`treasury::reached`, a flood through walkable cells and closed doors, as `validate` reaches;
  passed to `spots`/`door_spots`), and no door is made: the drawn cell becomes
  `SpecialRoom::breach` (saved, hashed). On a rooms level
  `special::fill_rooms` stamps it in place of making a room special (after the
  corridors, stairs, patrols, and keys, so nothing leads to it or lies in it); on a cave level
  `special::cave_rooms` does, as for a treasure room. `build_walls` walls the ring (stone, hardness 600).
- **`connect::validate`**: a sealed room's cells are exempt from "every walkable cell reached",
  provided `content::breach_fault` finds nothing wrong with its breach (a wall that breaks, on
  the room, off the edge, 4-adjacent to a reached cell outside and to floor inside); a sealed
  room without a breach is `Invalid::NoBreach`, a bad one `BadBreach`. Stairs, keys, and
  creatures must still be reached, so none is ever inside, save a mimic standing in for one of
  its chests (`mapgen/chest.rs::lay`; `content.is_mimic`), found with the room.
- **Kept out**: `hide_traps` skips its cells, `population.rs` (as any room with `treasure`),
  the spawner (`world/creatures/spawn.rs`, as a sanctuary), floor chests (their eight neighbours must be
  open, so never beside the breach), and `treasury::fill`'s chests (`by_door` counts the breach);
  every teleport and blink while the breach stands (`world/fixtures/landing.rs`, #2644: only cells
  reached on foot from the level's way in), so none walls the player in.
- **The hollow wall** (`world/skills/search.rs`): `Hidden::Hollow`, listed by `hidden_near` for each
  room's breach in reach that still stands (`LevelState::breach_at`) and is not yet found, at
  `search().secret_door` plus the branch's depth; ease 0; the stone sense notices it. Found:
  `LevelState::hollows` (a `BTreeSet<Pos>`, saved), the wall remembered,
  "The wall here sounds hollow.". `World::set_terrain` drops it from `hollows` as it drops a
  secret, so a dug or blasted breach is no longer hollow. `PerceptionView::hollow` and
  `known_hollows` read it; look mode says "a hollow stone wall"; JSON dumps `known_hollows`.
  The map shows the wall as any wall.
- **Level files** (`content/level.rs`): a `[[room]]` of a sealed effect needs `breach = [x, y]`
  (the wall that opens it is the author's to lay, #1205); `breach` on another effect is refused.
  The showcase's `chests` scenario
  (level `treasure_hall`, #619) has a hand-made treasure room behind a secret door and a greater
  one with its breach beside a pick-axe (`world/fixtures/chest_hall_tests.rs`).
- **Dumps**: `rooms` adds `, breach (x, y)`; `truth` draws a standing breach `H`.
- **Hidden caves** (#2688; `mapgen/hidden_cave.rs`, docs/dev/mapgen.md "Hidden caves"): the
  `hidden_cave` effect is sealed too, a blob of cells (its floor and the walls round it) rather
  than a box, made by its own step, never drawn. Its fields (`content/room_cave.rs`): `cave =
  { finds, veins, richer, fungus, crystals }` and `dwellers = { count, types }` (resolved with
  the dens' populations, `RoomEffects::resolve_populations`); an effect has `cave`, `dwellers`,
  and `sealed` all three or none. Everything above holds for it: `breach_fault` and
  `treasury::spots` read the room's cells (`SpecialRoom::contains`), so the blob's breach is
  checked as a box's and no box is stamped over it; the hollow
  search, the stone sense, digging and blasts, landing, dumps, and saves are unchanged.
  Differences: `connect::validate` exempts the creatures inside a room whose effect has
  `dwellers` (the dead the step placed) as it does a sealed room's mimic, and no other creature
  is ever placed there (`population.rs` keeps out of every sealed room); `vein.rs` keeps only its
  breach off, not its ring; `treasury::fill` leaves it to the step, whose chest stands in the last
  pocket of a chain. Its `arrive` line tells of it on every arrival until it is entered, as a treasure room's.
- `band_up` (the design's chests of the band above) is not done: a chest's band follows from its
  saved level alone, so it needs a saved band offset and touches `chest::lay`; the greater
  room's richer dice stand in for it.

## Scriptoria

#414, the design's §9.4. Data: the `scriptorium` effect and the terrain `shelves` (`≡`, stone, not
walkable, transparent, a `description`), placed by `special.rs` as any `feature` is (no side, no
light). Loot (`mapgen/room_loot.rs`, `room_loot::fill`, called in `mapgen::contents` after
the danger block, so on every generated branch level): every special room whose effect has a
`loot` gets `rng.range(least, most)` items, each `loot::find` of the room-loot row among the class at the
floor's item level (the row takes no finder), on a cell of the room's plain
floor (no stairs, light, or trap) drawn after it, all from the level's loot stream
(`mapgen::Loot`, `loot/<level id>`) going on after the hoards. The test
`mapgen/scriptorium_tests.rs` checks the level is otherwise the same without the loot, and that
the room's loot goes on from where a hoard left the stream.

## Altars and prayer

#406, the design's §7. Data: the `altar` effect, the terrains `altar` (glyph `_`, walkable,
its own light `altar_glow` for an altar with no record) and `spent_altar` (dark, no light,
walkable), the altars' kinds and their lights `altar_good`, `altar_neutral`, `altar_evil`
(`data/altars.toml`, `data/lights.toml`; the record, its side and church, is
`docs/dev/faith.md` "Altars"), the
`pray` action cost (1000 a turn), and the outcome table `data/outcomes/dead_altar.toml` (the old
altar's gamble; what every other altar does with a prayer is `docs/dev/faith.md` "Praying at an
altar").

Outcome tables (`content/outcome.rs`, `Content::outcomes`, one file each, the id its name):
`seconds`, `kinds` (boon, nothing, bane weights), `exhaust` (default 50), `spent`
(needed while `exhaust` is above 0), and `[[outcome]]` (`kind`, `tier` minor/moderate/great,
`id`, `weight` within its kind, `message` or `messages`, `otherwise`, and `effect`, an
`OutcomeEffect`: each field one hook, applied in the struct's order). There is no lean: the
gamble draws by its kinds' weights alone (the lean, and Pious's `devout`, went with the hidden
side in #2179's S4). `Content::offer_at(terrain)` is what a feature cell offers (the first
effect whose `feature` it is), so a spent altar, another terrain, offers nothing; on a level,
`LevelState::offer_at(content, p)` asks it, and an altar offers Pray while it has a record (one
with none, a test level's prop, offers nothing).

Walking into a feature (#975): `ui::step_dialogs::offer_dialog`, beside the trap's question, asks for a step
into a cell the perception shows (visible or remembered) that blocks the way and offers something
(`PerceptionView::offer_at`), with no actor seen on it; an altar is walked onto, so it asks
nothing. The question is the offer's entry in `assets/lang/en/ui/step_dialogs.toml`
(`offer_pray`, `offer_drink`, `offer_temper`) with the terrain as a phrase, `Ability::offered` the
ability, and yes is `ScreenAction::UseAbility`, the menu's own path. An anvil (`Offer::Temper`,
no ability) asks nothing: `ui::step_dialogs::step_screen` opens a screen (below). A
new feature with an existing offer asks with no code; a new `Offer` adds its question there.
The rules are unchanged: a `move` into one says it blocks the way, with no time. Doors and chests
act on a step, and the rest that block (`shelves`, `statue`, `fountain`) offer
nothing, so none of them asks.

Generation (`mapgen/special.rs`): `place` draws the side only for an effect with `sides` (one
draw from the map stream: `below(total)` of the level's altar
weights, `special::roll_altar` over `Content::altar_table`: the altar's kind and faith, #2808), then `make` finds the feature's
cell (`feature_cell`: plain free floor nearest the box's middle, nothing on it or on a patrol,
no door among its eight neighbours, and the room's walkable cells still 4-connected without it;
none, and the room is not made), lays it, and puts the side's light on it (`canvas.lights`); an
altar's kind and faith go to its record instead (`docs/dev/faith.md` "Altars"), with its glow,
and the room keeps none.
Level files: `[[room]] side = "..."` (only for an effect with `sides`; default neutral; an
altar room's only `unaligned`, an old altar) and, in an altar room, `faith`; an altar room's record on each of its altars (`content/level.rs`).

The gamble (`world/fixtures/pray.rs`): `Ability::Pray` (`Source::Faith`, the Faith group's one
prayer, had by everyone while the game has faiths or an altar; never in the Here group,
`Ability::here`). `Action::Pray` (`World::pray_action`: at an old altar on or beside the player
`pray_at_altar` sends it to `start_prayer(at)` for anyone, faith or none, `docs/dev/faith.md`
"Praying at an altar"; `Spent::Pray`), `World::pray`: `keep_at` until the table's `seconds` have
passed (each turn the `pray` price, the last cut to `price_until`), a broken prayer says so and
nothing else; done, `prayer_answered`: no deed, `draw_outcome(table, table.kinds)`
(`world/fixtures/outcome.rs`; kind, then outcome, keyed stream), `befall`, then, while the
altar's cell is still the feature and the player lives, the exhaustion draw (`exhaust` above 0
only): `set_terrain(spent)` with the placed light removed.

Outcomes (`world/fixtures/outcome.rs`, `World::befall`): the line first (drawn among `messages`; for an
outcome with `otherwise`, only once a hook found something to do, else `otherwise`), then the
hooks: `heal`/`mana` (dice or `full`, capped), `cure` (statuses, `ended`), `cure_by`
(`World::cure` with the means: `prayer` cures diseases), `mend` (`World::mend`), `drain`,
`status` (one table or a list of them, each afflicted with a scratch event list, so the
status's own start line is not said),
`hunger` (to the least nutrition of the state `hunger` states away, Satiated to Fainting),
`objects` and `loot` (at `foot_of`: the walkable cell beside the feature nearest the player and
not theirs, else theirs), `know_traps`, `identify`, `forget` (`Stack::forget`), `burn`
(`Harm::Spared`), `smite` (`Harm::Place`, can kill: `Cause::Altar`), `lose_coins`
(item class `coins`), `snuff`, `summon` (`danger::draw` over the branch's hostile non-unique
candidates at the floor's danger plus `danger`, else its deepest; at `Near::Feature` the nearest
free cell within 3, at `Near::Edge` a free cell of the room farthest from the feature, out of
the player's view if any; none on a level without a danger), `disease`, `wither`, `drain_stat`
(`{ stat, points }`: `World::drain_points`, a drain's loss with no check, counted in
`Actor::drained`; found only when a point was taken, else the `otherwise` line; the gambles'),
`xp` (a share
of the span to the next level, `grant_xp`), `tithe` (the most valuable stack, worn and wielded
too, never a quest's object: `World::untakeable`, `world/items/untakeable.rs`), `teleport` (the trap's move), `explode` (`sound_at`, then `cast_burst` with
`Caster::Place`, whose harm is `World::place_hurts`: resisted, "The altar's fire burns you.", a
seen creature's line, `Harm::Place`), and `becomes` (the placed light removed, `set_terrain`).

What is saved: the altar's record (`LevelState::altars`), and the terrain says a spent or a
blown altar. The `rooms` dev layer adds `, spent`/`, destroyed`
(`dump/truth.rs::feature_state`), and a line per altar. The showcase's `shrine` scenario has a
hallowed (the Mynster's), an old, and an unhallowed (the Weaver's) altar side by side, and south of
them altars of the Mynster, the Hearth, and the Howl: a Mynster priestess's own, home-less
hallowed altar, the Hearth's that is not hers, and the Howl's bane.

The great outcomes (#407, `world/fixtures/boons.rs`; tests `world/fixtures/boons_tests.rs`) are five more hooks,
applied after `becomes`: `gift` (`Stats::gift` on a random stat; the spring's Welling too), `wrath` (`Stats::lessen`,
floor `DRAIN_FLOOR`, then stat damage clamped and `keep_hp_within_max`), `levels` (positive:
`gain_level`, `add_xp` to the next threshold exactly, unscaled by `xp_percent`; negative:
`World::lose_level`), `talent` (Chosen: `talent::offers` flattened to the ways not held, one
drawn, `bestow`: `Talents::take`, `class::hand_out`, and pushed to
`Actor::boons`), and `flaw` (Forsaken: the `flaw` talents not held, by id, one drawn, given
likewise); `rarity` (`magic`/`rare`, only with `loot`) is the relic's floor, the `LootGrade`
of the feature row's `loot::find`; `purse` (only with `loot`) its coins and gems after it (the
purse table's `feature` row, `docs/dev/wealth.md`: the altar's two `any` loot boons have one). No outcome grants a wish. `Actor::boons` (saved) is read by
`stars::grant`, which passes its ids to `Talents::regrant` beside the race's and the sign's
(the flaws, being granted, are dropped and put back there) and `Talents::take`s the rest.
`World::lose_level` takes the experience to `threshold_for(level - 1)`, the level's
`level_hp` (up to `hp_level`), the talents' `hp_at`/`mana_at` growth, and
`level_mana` (up to `mana_level`) off the bases (hit points never below 1), drops `Due`s of
that level and above, and raises `Progress::peak` (saved): `level_up` gives a
level up to `peak` its hit points and mana again but no `Due`, no stat checks, and no class
news. Perception's `OwnTalent::boon`
marks them: `(altar)`/`(altar, flaw)` in the talents dump, "altar" on the Talents page, left
out of the character screen's sign gifts; JSON adds `boon: true` only then.

## Forges and tempering

#418, #1022, `docs/design/skill-uses.md` §6.7 M0. Data: the `forge` effect, the terrain `anvil` (`π`, no light, a `description`), the
`temper` action cost (1000 a turn), `data/rules/temper.toml` (`content::TemperRules`: `seconds = 600`,
`difficulty = 13`, `per_attempt = 2`, `most = 3`, `most` at most `worked::GRADES`' length,
`untrained = 4`), and
Metalcraft's `craft` benefit and `temper` mark (`data/skills/`; `skills::Effect::Craft`, `Use::Temper`,
whose end trains Strength through the work driver, `docs/dev/crafting.md` "The work driver"). No outcome table, and no `spent`: the anvil is never spent.

Temper is a recipe of Metalcraft's (#1334, `docs/dev/crafting.md`:
`data/recipes/metalcraft/temper.toml`, `station = "anvil"`; anyone's, the untrained at a check
`untrained` harder, #3663), no row
of the Here group (`Ability::offered(Offer::Temper)` is `None`): its row on Metalcraft's screen,
greyed "no anvil beside you" away from one, opens `ScreenName::Temper` (`ObjectList::Temper`, the
stacks `world::workable` accepts), and choosing one applies `Action::Temper { item }`. A walk
into the anvil (`ui/step_dialogs.rs::step_screen`, reading `Content::offer`) asks nothing and opens
Metalcraft's screen for the trained, `ScreenName::Temper` for the untrained.

`world/crafting/temper.rs`: `temperable` (an item kind of weapon, launcher, shield, or armour, main part of
`group = "metal"`, not a unique, and with an aspect to better), `workable` (and under
`most` improvements); `start_temper` (the refusals, no time; a unique first, "It is unique: no
craft of yours will change it.", `no_craft` of `assets/lang/en/messages/uniques.toml`, #1975, and Whittle's too),
`Spent::Temper(Tempering)`,
`World::temper` (`keep_at` for `seconds`, as a prayer), then `tempered`: the natural roll
(`combat::roll_natural`) plus `World::temper_check`'s modifier (`World::craft_check` of Metalcraft's
stat, Strength, and its `craft` points) against `TemperRules::against(attempts)` plus the
metal's `work` (#2593; `check::makes`: no sure ends); the attempt counted; `set_apart` (one of a stack of several moved to
the pack's end; being worked it joins nothing again); `work_out`, the table (one `index` draw among
`worked::aspects` for an improvement; `remove_stacks` and `keep_hp_within_max` for the end of it);
`identify`, and "This is ...!" with its new name if that did not already say it; last the
Metalcraft mark.

`magic/worked.rs` holds the state and its pure rules: `Stack::worked: Option<Box<Worked>>`,
`Worked { improved: Vec<Aspect>, attempts: u8, damaged: bool }`, `Aspect` (`Die`, `ToHit`, `Damage`,
`Defence`, `Protection`), `GRADES` (word and worth), `Worked::{word, value, sides, count}`. The
numbers have one reader each: `Mods::local` (`add_worked`: to hit, plus damage, Protection, and
Defence as `Armour`, `Shield`, or `Parry`, whichever the base item gives), so `melee`, `ranged`,
`thrown`, `off_hand_blow`, `Numbers::of`, and every shown attack follow; `Stack::attack` for the
dice, where those and `Actor::weapon`/`off_hand` take them from the object. `Stack::protection`
reads `Mods::local` for a worked item too. A damaged item adds nothing to either. The name goes
ahead of the rest in `magic/name.rs` (`ahead`). The showcase's `forge` scenario (a dwarf
craftsperson; arms and armour on the floor) is the place to try it.

**Ammunition's make** (the owner: "stacks of ammunition also spawn with quality, and they get a
quality depending on the crafting roll, but they can't be tempered"): `worked::ammunition(def)`
is `kind = "ammo"` (arrows, bolts, sling stones; the brittle and flaming ones have no kind and
stay plain). `Aspect::ToHit` and `Aspect::Damage` are of ammunition too (`Aspect::Die` is not:
it has no dice of its own), and a stack of it carries a `Worked` whatever its count
(`Stack::is_valid_for`). Its make is always `Quality::worked`, the aspects in turn with no draw
(`worked::ammunition_make`): Fine +1 to hit, Marvellous +1 to hit and +1 damage, Masterwork +2 to
hit and +1 damage, `attempts` equal to the improvements. So two stacks of one grade are equal and
join (`object.rs::join` lets worked ammunition join `same_goods`; every other worked item still
joins nothing), and stacks of two grades never do. It is found (loot's make, docs/dev/enchanting.md
"Finds of a higher item level are better made") or fletched (docs/dev/crafting.md "Counted recipes"), never
worked: `start_temper` and `start_whittle` refuse it first, taking no time, with
`temper::AMMUNITION` ("Ammunition cannot be worked finer: its make is set when it is
fletched."), and `arms` keeps it off both lists. The shot reads it through `Mods::local` of the
ammunition in `Actor::ranged`, added to the launcher's own (docs/dev/ranged-combat.md). Its worth
is a weapon's (`GRADES`: ×2, ×3, ×5 each), so a shop prices it so. Tests:
`magic/ammo_make_tests.rs`, `world/crafting/fletch_tests.rs` (the grade of the check, the shot),
`world/crafting/temper_tests.rs` (the refusal).

## Healing springs

#416, the design's §9.10. Data: the `spring` effect (`feature = "spring"`, `offers = { drink =
"spring" }`, `min_cells = 9`), the terrains `spring` and `dry_spring` (glyph `{`, a
`description`), the `drink` action cost (1000 a turn), and the outcome table
`data/outcomes/spring.toml` (`seconds = 10`, `exhaust = 35`, `spent = "dry_spring"`; its great
boon, Welling, a `gift` of one stat point). `offers` names one of `pray` or `drink`
(`Offer::Drink`). Two outcome hooks came with it: `Amount::Half` (`heal`/`mana = "half"`: half
the maximum, rounded down) and `catch` (`OutcomeEffect::catch`, a disease id: `World::infect`
with that one; Fouled's marsh ague).

Drinking (`world/fixtures/drink.rs`): `Ability::Drink` (`Source::Place`, listed by `Ability::here` beside
a feature that offers it), `Action::Drink` (`start_drink`: refused with no spring beside the
player; `Spent::Drink`), `World::drink`: `keep_at` until the table's `seconds` have passed (each
turn the `drink` price, the last cut to `price_until`), a broken drink says so ("You stop
drinking.") and nothing else; done, `draw_outcome` with the table's own kinds (no side, no lean)
and `befall`, then the exhaustion draw, as an altar's: the cell becomes `spent` ("The water
sinks into the stone, and the basin runs dry."). No deed; the terrain is the only state. The showcase's `spring` scenario
has one (`move:N*5 drink`). Tests: `world/fixtures/spring_tests.rs`.

## State and the one question

`LevelState::rooms` (`SpecialRoom`: effect, box, a blob's cells, `entered`, `glimpsed`, `sealed`,
`side`, `breach`) and `ChunkRecord::pervading: Option<RoomEffectId>` (a level file's top-level
`effect`, or Defile's cursed level), saved and hashed. A room is added and removed only through
`LevelState::add_room` and `remove_room` (`rooms_mut` changes what is kept of each, never where it
lies), which keep the **room index** (`world/turn/room_index.rs`): each cell's room, a grid of the
level's shape (on a world's, only the chunks a room lies in), made afresh as a level is made or
read back (`World::from_state`), never saved or hashed; debug builds check it against one made
afresh before each action. `LevelState::room_at` reads it. The rules ask one question,
`LevelState::effects_at` (public: `World::effects_at`), which returns a `Here { room, level }`;
every reader folds it the same way (`Here::glow`, `regen`, `mana_regen`, `shunned`, `swarm`,
`warmth`, `rise`): percents multiply, glows add, flags OR. Readers: the base light
(`LevelState::room_glow`, in `perception/lighting.rs` and `sight.rs` alike), healing and mana
(`world/health/status.rs`, `world/magic/mana.rs`), `World::shuns` (by the room only: no
pervading effect is shunned), the temperature (below), and the rising (`curse.rs`).

## Cursed rooms

`world/fixtures/curse.rs` (#408, design §5). `World::curse_corpse(dead)` is the one hook, one
line in `fight.rs::creature_dies` right after `leave_corpse` (so at the corpse's cell, after an
incorporeal creature's landing): with `Here::rise` at the cell (the room's, else the level's), a
dead type not of the rise's faction, with `corpse` and a corpse object,, `rises_as` draws the type from the dead's keyed stream (`curse/rises/<dead>`)
stream (`rise_candidates`: the faction's non-unique types, shared or the run's campaign's, of the
nearest level to the dead's, the lower on a tie, in id order; one `below(n)` draw, none for a
single candidate) and pushes a `Rising { at, pos, from, into }` on the dead's level
(`LevelState::risings`, saved and hashed; `Rising::is_valid_for` in the
save guard). The twitch line goes with the death's break lines when the player's last perception
sees the cell. `World::rise_tick` runs at the end of `run_turn`, after `spawn_tick`: the current
level's risings with `at` ≤ now, in order; each takes one corpse of `from` (by object, not by
death time) from the pile at `pos` if there is one, then `travel::make_creature` (no gear, no
route) on `free_cell_near(pos)`, bumps `spawned` (so a long action looks up at once), and says the
rising line if seen, else `make_noise_at(risen, Act::Mutter, 100)`. Levels the player is not on
are never ticked, so their due risings rise on the first turn back. `World::risings` (the current
level's) feeds the `actors` dev layer's `rising <from> at (x, y) as <into> at hh:mm:ss` rows.

Consecrate (`world/classes/consecrate.rs`): a spell (`data/spells/consecrate.toml`, `effect =
{ rite = "consecrate" }`; the priest's row at 9 and the paladin's at 12, a scroll, a grimoire),
cast by `World::cast_rite` (`docs/dev/faith.md` "The rite"): refused free for a caster who does
not lean good, then where `hallowable` finds nothing (the unholy room the player stands in, else
an unholy `pervading`, else an altar to take); then paid as any cast, its ten casts its time,
and at once `consecrated` removes the room from `LevelState::rooms` or clears `pervading`, keeps
only the risings still under a `rise`, says so, and `player_did(Deed::Consecrated)` (`[shift]
consecrate`, 50). Its second target, an altar (`rite.rs::rite_altar`, shared with Defile), is
`docs/dev/faith.md` "The rite". Defile, its wicked mirror, makes rooms in play: a cursed room
about the player (`world/classes/defile_ground.rs`, `SpecialRoom::blob`, entered at once), or
a cursed level (`pervading`); `docs/dev/faith.md` "The rite". An unholy room or level is lifted first; the altar on the next
use.

## Room warmth

A room's `temperature` (today only the hearth's) sets its cells' temperature and nothing else.
`Here::warmth` adds the effects' degrees; `WorldState::temperature_at` (`world/levels/ice.rs`) is
the one place a cell's temperature is decided: the level's, outside every room, plus
`LevelState::warmth_at`. The ice ticks each warmth the level has as a group
(`LevelState::warmths`), and a level with a warm room (`LevelState::has_warmth`) gets
`pre_roll_ice` when it is made. A square of the world reckons a room's warmth into its own curve
(`world/levels/ice_curve.rs`, `docs/dev/temperature.md`).

## What the player is told

`world/fixtures/rooms.rs`: `glimpse_rooms` (in `perceive`, before `enter_room`) marks each room of which
the player sees a cell `glimpsed` and says its `near` line, unless they are inside it;
`enter_room` (`world/levels/travel.rs`) says `enter` once per room and marks it entered and glimpsed;
A feature of the ground (terrain with `announce`, `data/terrain/`: `altar`, `uv_rune`, `web`,
`fungus`, `chest_open`, `chest_smashed`, `acid_pit`, `cracked_floor`, and the unwalkable `statue`;
plain ground, plants of the wild, doors, decoration such as candles, and a special room's
feature its `enter` line already tells, the `spring`, are left out, #1747) is named by `world/fixtures/feature.rs`: `World::announce_feature` says `There is an altar
here.` (by the terrain's `noun`: `There are bluebells here.` for `plural`, `There is glowing
fungus here.` for `mass`; and the terrain's `description`, if any, then the note of the place on the cell,
`LevelState::place`) when the player stands on another cell or level than at its last call
(`World::stood_on`, not saved; a loaded world starts where it stands). A walkable one is named
when the player stands on it; one that is not (the `statue`) when they stand beside it and the
cell they came from on the same level was not beside it (`feature_lines`: the one underfoot,
then those beside in `Dir::ALL` order), so walking round a statue says it once. A step tells
its arrival in one line (`World::tell_cell`, `world/levels/enter.rs`, taking the lines from
`World::arrival_features`): the staircase, then the features, then `You see here ...`, before a
room's `enter` line (said in `perceive`); `perceive` calls it after `enter_room` for every other
arrival (stairs, teleports), and `World::new` says it at the start of a run. Blood is
left out of it (look mode's blood word follows the blood effect switch, a presentation setting;
messages do not). Tests: `world/fixtures/feature_tests.rs`.
`pervade_line` is said on every arrival on a pervaded level (`World::travel`, and at the start of
a run). `PerceptionView::room` names a room once entered on cells seen or remembered; look mode
reads it.
`PerceptionView::pervading` is the whole level's effect (JSON dumps: `pervading`); look mode does
not name it. The `rooms` dev layer marks each room's plain ground, lists each room with
`entered`/`glimpsed`, and heads with `pervading <id>`.

## Talents

System `special_rooms` (`data/talents/systems/`) holds no talent of the rooms since #3663 cut Old
delver and Old hand with their hooks; Consecrate, Ordained, and Anointed carry the system. The
forge adds no talent: Metalcraft is its lean.

## Tests

`content/room_effect.rs` (fields, defaults, refusals, `Here` folding), `content/dungeon.rs`
(`favoured`/`banned` resolve and layer), `mapgen/special_tests.rs` (the draw, the budget, a kind
tried in every room), `mapgen/tests.rs` (the fixture branches, the snapshots),
`mapgen/fennmynster_tests.rs`, `world/fixtures/room_tests.rs` (each effect in play, messages,
pervading levels, saving), `world/creatures/den_tests.rs` (sleepers, waking, the cry cascade, a
generated den), `content/room_homes_tests.rs` and `mapgen/homes_tests.rs` (the armoury),
`world/fixtures/hoard_tests.rs` (the tempting hoard), `content/room_treasury_tests.rs`,
`mapgen/treasury_tests.rs`, and `world/fixtures/treasury_tests.rs` (treasure rooms and the hint),
`content/room_temperature_tests.rs` and `world/levels/room_temperature_tests.rs` (room warmth),
`content/outcome_tests.rs`, `mapgen/altar_tests.rs`, and `world/fixtures/outcome_tests.rs`
(altars and outcomes), `world/fixtures/spring_tests.rs` (the spring), `world/crafting/temper_tests.rs`
(tempering), `content/room_lore_tests.rs`, `mapgen/scriptorium_tests.rs`, and
`world/campaigns/scriptorium_tests.rs` (the scriptorium), `world/fixtures/curse_tests.rs` (the
cursed room, a cursed level, Consecrate).
