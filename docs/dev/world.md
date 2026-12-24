# The world's rules

The rules are in `spec/` (04, 07, 08, 10, 11); the numbers in `assets/data/`; the wiki explains
them to players.

## Time and the scheduler

Chokepoints:
- `World::price_of`, `World::step_price`, `World::price_for`: every action that takes time is
  priced through them, so the burden applies (`World::burdened`, the one place a price is
  finished). `World::price_until`, a long action's last turn cut to its goal, deliberately
  escapes it. Price an action that changes the load (pick up, drop) before it does.
- `TerrainDef::step_price`: the one place movement time is decided. A map step is never quicker
  than walking its square on the walk (the map's percent is at least 100).
- `World::attack_price`: every attack (a blow, a bash, a kick at a creature, a shot, a throw, a
  creature's attack or spell). An attack is priced **as it begins**, before it is made: what it
  changes (a load lightened, a kill) moves the next attack's price, never its own. A kick at a
  door is no attack.
- `Actor::speed` is the one place speed is scaled; `World::slowed` applies the burden, statuses,
  and the cold-blooded's band afterwards. Speed is rules-only: never in perception, the UI, or
  messages.
- `World::creature_turn`: the one place creature behaviour lives; it returns the action's price.
- `World::run_turn` (`world/turn/schedule.rs`) is the energy scheduler: the player's price, then
  every other actor in time order. The clock moves in whole seconds and leftover energy carries,
  so a run of actions takes its exact total time with no drift. Creatures on other levels gain
  no energy: other levels do not tick, and what came due happens on the return (on the world's
  levels nothing did: a place left stands still, `world/turn/freeze.rs`).
- `World::keep_at`: every long action (rest, dig, meals, search, study, prayer, tempering,
  rigging, a run). It stops on a hostile coming within `World::stop_within` in view (neutral,
  peaceful, and allied creatures never stop it), on a perceived attack, shot, or spell near the
  player, on a message (`say`; a `note` never stops it), or on death. **A stop always says why**
  (#3605): a stop with nothing said says what stirred. Its turns go unperceived until one in
  which `World::stamp` moved: a new thing the player could perceive raises `perceivable` where
  it happens (a creature made counts by its id).
- `World::end_seen`: an end that changes the world after the last turn's perception (an altar
  spent, a spring's outcome) is perceived once more, so the snapshot shows it at once.

### Running

- A run is one long action through `keep_at`, decided in core turn by turn from the perception
  alone (what the player sees and remembers, never ground truth), so it is one recorded action,
  its stops are the rest's, and frame timing never touches it.
- A run never steps onto a known trap or into known harm (`Ground::danger`), and stops on a step
  back onto a cell it has run over (#2674: a ring corridor would go on for ever).
- `PerceptionView::way_to` is the one way to a cell the player knows, over the perception within
  focus: what draws a way and what walks it both ask it. Running to the stairs picks a cell and
  runs there; a dungeon's way out is the last choice (#2815).
- `PerceptionView::places` is the one list of places to go to.
- A run shown step by step: `World::start` then `World::go_on` until done is the run `apply`
  takes, hash for hash; `World::halt` ends one after its last step, and `World::apply_halted`
  replays it.

Adding one: a new action that takes time is an `ActionKind` with a line in
`data/actions.toml`, priced through `price_of`, `step_price`, or `price_for`.

Decisions: a long action stops for a hostile come close in view (the owner, #1216).

## Hearing

Chokepoints:
- `noise::noise` is the one place an action's loudness is decided. A new noisy action is an
  `Act` variant there and one `self.make_noise(actor, Act::…)` where the action happens.
- `World::spread_noise` is where every noise is heard (`make_noise_at` and `sound_at` call it).
  `noise::hearers` decides who a noise reaches; other rules that ask who hears (War cry,
  Intimidate, Hound's bay, a heard aura) use it as it is, with no check.
- `World::hear` logs news as messages, which stop a rest, and a calm kind's (`SoundKind::calm`:
  footsteps, a door, a heartbeat) as notes, which do not: by the kind alone, never by who made it
  (#1779).

Rules:
- The mover's Stealth is no part of the loudness: it is Quiet, a term of the hearing check.
- A listener that sees the maker hears it loud at the source with no check and no draw. A calm
  noise of a creature's own side is skipped with no draw (`World::pays_no_heed`, #3272); the
  player, sleepers, and the player's noises are never skipped.
- The check is one keyed draw pair `hear/<listener>/<maker key, or the cell>`; the guessed cell is
  one keyed draw `guess/<listener>/<turn>`. `Heard::at` is the picked cell, so a snapshot is a
  function of the state and a snapshot recomputed from a save draws nothing.
- The perceived sounds never carry the actor: kind, stage, and the picked cell only.
- Sounds carry at most `noise::MAX_REACH` cells, under `VIEW_RADIUS`, which keeps a rest's
  batching exact (a const assert guards it).
- New `SoundKind` variants for creature sounds go after `Roar`.
- The sound marker is always drawn (it is information); its ripple only with glyph animation.
- Without `[notice]` and `[heard]` (test fixtures) whoever a noise reaches hears it loud, with no
  draw.

## Temperature and ice

Chokepoints:
- `WorldState::temperature_at` is the one place a cell's temperature is decided (its place's,
  `WorldState::temperature_of` a record's, plus a room's warmth, today only the hearth's); `weather::blend` is
  the one place the hour-long weather transition is decided.
- `World::tread`: every step onto ice (player and creatures alike). `World::fall_in` is the one
  place of a plunge, walked or by a burst; the plunge never takes the last hit point.
- `World::frost` and `World::shock` are the hooks traps and spell types call on ice.
- `World::water_reach` is the water electricity crosses; ice has no `conducts`, so it parts a
  pond; nothing is stored.

### Cold blood

`World::warmed` scales every price inside `World::burdened`, so steps, attacks, spells, waits,
and journeys alike; it reads the clock and the cell, never frames. Only the cold-blooded feel the
temperature. A room's `temperature` sets its cells' temperature and nothing else: no status,
damage, or effect on items.

### Ice

- **Never tick ice per cell per second**: `LevelState::advance_ice` brings a level (each chunk
  under its own record) up to a time in fixed ticks, grouping cells by (water, thickness,
  warmth), so it is exact however time passed and a year away is cheap.
- **A square of the world keeps no ice while it is stored** (#3269): its ice is dropped as it is
  stored (`World::let_ice_go`) and the weather's ice given as it is made or loaded
  (`World::ice_as_weather_left_it`), a pure function of the seed and the time, so a square's ice
  never depends on its history.
- **One curve per temperature source**, not per cell (`IceCurves`, the `World`'s, not state).
- Ice and freezing water are transparent and lightless (validated), so light masks never need
  invalidating. Freezing moves nothing: what stood in the water stands on the ice.
- A creature that cannot swim, left in deep water when the ice goes, swims out (#3406): nothing
  is stranded on a lake. Ice growth reads no snow.
- **New ice holds only the snow fallen since it formed**: each path that makes ice from none
  writes a snow mark at that tick (`LevelState::ice_formed`).

## Searching

- One check finds every hidden feature (secret doors, hidden traps, a sealed room's breach, a
  disguised mimic). Checks draw from keyed streams of their own (`search/active/<cell>`,
  `search/passive/<cell>`) only for hidden features in reach, so runs without any keep their
  hashes. No memory of failed checks, no cooldown; presentation never sees a difficulty, a
  modifier, or a roll.
- Waiting is searching (#1326): `Action::Wait` is `Action::Search` of one turn, one code path. A
  rest does not search, nor do creatures' waits.
- **Secret doors** are per-cell ground truth; the terrain grid holds the wall they look like
  (`content::secret_look`, one rule for legends and the generator), so everything that reads
  terrain treats one as that wall with no code of its own. Perception never carries secrets.
- Hidden-feature and lock difficulty ramps read the floor's danger, never the depth (#2094).

## Doors and seals

- `LevelState::set_terrain` is the one way terrain changes on a level made, any level: it
  keeps the ground, the walkable count, the locks, secrets, traps, wedges, hollows, a statue's
  hold, and the light cache. Rules call it through `World::set_terrain_on`. Keep it the one way.
  `World::set_light` is the same for a light placed on a cell.
- A door is any terrain with `opens_to` (closed) or `closes_to` (open). Locks are per-cell state,
  never terrain, ground truth only: perception shows a locked door as any closed door. A lock
  lies only on a closed door; nothing locks a door again. A secret door is never locked nor
  trapped.
- **A broken door is gone** (#2205): every break (a kick, a creature at a wedge, a force blast)
  is `World::break_door`: the cell becomes the ground the door stood on and its pieces lie
  there. There is no broken-door terrain. A burnt door leaves no pieces.
- Digging and blasts break only terrain with a `hardness`, never a door; a force spell's blast
  breaks closed doors.
- The AI paths through a locked door only with its key. `connect::validate` keeps the stairs and
  a key to each lock reachable without unlocking anything; vaults hold their own keys.
- Picking a lock prices the action before the check; a failure changes nothing.
- Chests are opened, unlocked, picked, kicked, and knocked through the door functions, one arm
  each.

### Wedging

A wedge is ground truth only (perception shows nothing). The AI paths through a wedged door at
extra cost and kicks it; opening it pulls the wedge.

### Seal gates

- `World::bump_seal` is one line at the top of the player's move. A gate is no door: every door
  action and digging refuses it as a wall. Creatures never open a gate.
- `no_teleport`: everyone there holds the anchor status (`World::level_anchor`), so
  `World::teleport` moves no one there.
- Marks of the run are placed by content, never planned. The loader requires every mark with a
  gate to have a stone its campaign's runs always reach, never behind its own gate.
  Generation never reads the run's state, so a level made before a strike and one made after are
  the same once entered.

## Digging

- Cells on a level's edge never break (`LevelState::on_edge`): on a world-sized level only the
  world's outer edge, never a line between chunks.
- `dig::dig_refusal` is one function the rules and the perception both read, so the client asks
  for no direction where the rules would refuse.
- Creatures never dig, and no one digs up or down: the only way between levels is the stairs.
- A mountain on the surface is a rock chunk: a cell dug from the field opens straight into the
  tunnel, with no stair, under the rock chunk's record.

### Mining

`World::mine` is one line in `dig.rs`, after the wall falls. Its draws are on the keyed stream
`mine/player`, in a fixed order. Vein terrains are made at load and appended after `terrain/`'s,
so no hand-made level names one.

Decision: digging in anywhere, a hidden cave included, is fine: sequence breaks are allowed (the
owner).

## Traps

Chokepoints:
- `World::spring_trap` is the one way a trap goes off. Every step calls it through
  `World::step_onto_trap` (the player, a creature, one making way); door and chest cells are
  skipped there and set off by opening or kicking instead.
- `World::know_trap` is the one way the player learns a trap.
- Bursts and bolts go through the spell code scrolls share (`World::cast_burst`,
  `World::cast_bolt`), so what is drawn is what is hit.
- `World::trap_deals`: a trap's blow is dealt like any other; its kills earn nothing, unless
  rigged.

Rules:
- A hidden trap surprises nobody (#2650). Traps never lie on water that freezes.
- A trap's `to_hit` is never shown. Keep a burst's radius within 1 to 5 and a bolt within 1 to 40
  (unchecked).
- Disarming refuses a cell without a known trap with the same words as an empty one, so a try
  leaks nothing.

### Rigging

A trade's actions belong to its skill (#3125): anyone trained in Disable device rigs. The rigged
traps are the last rows of `data/traps.toml`, so no older trap's id moves. A rigged trap's kill
is credited to the player as their own blow, unless the victim is the player.

Adding one: a new trap is a row in `data/traps.toml`, after the rest.

## Fire

Chokepoints:
- `World::ignite` (from `sear`, which every fire area passes through) and `World::catch_fire` (a
  spell type's fire) light a cell at once, whatever the weather.
- `World::fires_burn` (end of every turn): each burning or catching cell has exactly one event in
  `LevelState::burn_due`. **A turn costs the events due in it and nothing more**: no scan of the
  level or of the burning cells. A chain keeps its own game time however long a turn or rest was.
- `World::douse_fires`: a doused cell is the terrain it was before it caught.

Rules:
- A neighbour catches only after standing beside fire without a break for its catch time under
  the weather (#2603). Rain puts nothing out. A cell that becomes burnable beside a fire already
  burning waits for the next neighbour to catch: nothing scans for it.
- `check_burning` holds the data: a burning terrain sheds a light and is walkable just when its
  terrain is, so no one is stranded or let through as a cell catches. The overworld never burns.
- A fire's kill is no one's.
- A frozen chunk: nothing catches there; its fires keep their moments and resume as it thaws.
- One keyed roll per burn; nothing else draws.

### What the player sees

`PerceptionView::blaze` and `PerceptionView::catches`, derived each turn and never saved: only
cells in sight. Presentation plays the fire's front from them (`rendering.md`).

Decision: wet ground does not stay wet once the rain stops (not decided by the owner; the issue's
default).

How-to: `cargo xtask bench-turns fire` prints a burning field's cost a turn.

## Webs

- `World::web_catch` is every catch: a step into a web (`World::web_tread`) or a web laid on
  someone (`World::lay_web`). `World::holds_web` takes only plain open ground.
- A web burns by the fire's rule as one burnable terrain among others. `LevelState::webs` holds
  only laid webs.
- A spider's spinning draws nothing before its chance, so a crowded spider draws nothing; a
  creature's coarse strides never spin.

## Room effects

### Rules

- Each kind of special room is one `[[effect]]` of `data/room_effects.toml`. Ids are indices (in
  the save fingerprint): **new effects go at the end**. The loader checks only what resolves and
  what the code needs, no ranges on the numbers (#1205).
- An effect that may cover a whole level is held to `RoomEffectDef::can_pervade`; a level file's
  `effect` is held to the same.
- Generation (`mapgen/special.rs`) runs last, from the level's map stream, so levels without a
  special room keep their terrain. Adding a feature changes what existing seeds draw.
- A floor makes a special room by its odds' `chance` (one in three by default), at most
  `per_level`: the kind is drawn first, then tried in every room in a drawn order until one fits.
  A castle's role rooms count toward the same budget.
- A room is added and removed only through `LevelState::add_room` and `remove_room`, which keep
  the room index (never saved or hashed; debug builds check it before each action).
- **The one question**: `LevelState::effects_at` returns a `Here { room, level }`, and every reader
  folds it the same way: percents multiply, glows add, flags OR. Perception light and creature
  sight read it together: change both together.
- Sleepers wake only by a hearing at their den's `wake` stage or louder, a hurt, or a
  neighbour's waking cry (`World::wake`), never by time; the cascade is deterministic.
- A den, a hoard, or a treasure room is never made where a generator patrol walks, and what it
  holds is its own: the floor's population, finds, chests, and leavings keep out of it
  (`RoomEffectDef::keeps_its_own`). The dens' hoards, the tempting hoards, the rooms' own loot, and a
  hidden cave's finds share the level's one loot stream, never restarted (the owner,
  2026-11-26, #2161).
- A walk into a feature that offers something asks first (`ui::step_dialogs::offer_dialog`): a
  new feature with an existing offer asks with no code; a new `Offer` adds its question there.

### Hooks

Each effect does its work at one hook, one line where the rule happens:

| Effect | Hook |
|---|---|
| temperature (the hearth) | `WorldState::temperature_at` |
| tempting hoard | `World::lift_in_hoard`, one line in the pick-up |
| cursed room | `World::curse_corpse` at a death, `World::rise_tick` at the end of the turn |
| altar, spring | `World::befall` of the outcome table |
| what is told | `World::glimpse_rooms`, `World::announce_feature` |

### Treasure rooms

Sealing a treasure room never breaks `connect::validate` (its eligibility asks it). A sealed
greater treasure room is exempt from "every walkable cell reached" only with a sound breach; stairs,
keys, and creatures are never inside it. A teleport may land inside.

### Ammunition's make

The owner: "stacks of ammunition also spawn with quality, and they get a quality depending on the
crafting roll, but they can't be tempered". A stack of ammunition carries its make whatever its
count, two stacks of one grade join, and tempering and whittling refuse it first, taking no time.
The anvil is never spent.

Decision: no outcome grants a wish.

## Graves

- A burial level is an ordinary hand-made level with a `[burial]` table and legend marks; the
  chain is found from the files, **so a new crypt is one new file**. The levels are the owner's
  to review.
- A burial terrain pair is the same in every rule (walkable, transparent, height, roofed, ...);
  a place filled changes only what is drawn and read. A new pair needs the same (checked at load).
- Epitaphs are lines of data, kept by key, so a save's graves read in any language.
- Places fill in row order, **the oldest death first**; the departed likewise; the victors **by
  score**, the first winner on the head's `first` pedestal for good. The dead open the way down
  when they fill every place; the departed never do; on a victors' level the winners open it
  when they **outnumber** the pedestals down to it.
- No draw: the same graveyard lays the same dead in the same places, whenever it is given.
- Graves are out of the state hash (hashed as `LevelState::unburied` gives the level), so a
  replay verifies under any graveyard.

## Towers

- A tower's floors are **levels of the same size as the clearing they stand in**, the footprint
  on the same cells on every floor and everything outside it open air.
- `perception/below.rs` is the one read across levels: a seen air cell shows the level below at
  the same cell. `Perception::remember_in` is the one place memory is written, the level below's
  included. Nothing else crosses levels: below creatures cannot be targeted, nothing falls but a
  lost missile, no sound comes up, and the only way between floors is the stairs.
- `shoot.rs::missile_ends` is the one place a missile that did not break ends: over the air it
  is lost far below.
- The player text never says "storey" or "below level": the words are "far below".
- Terrain file numbers stay below 1000 (the table's order is path order).
- A castle that climbs (`mapgen.md` "The castle") stands over its gate floor the same way.
- In a campaign's world a storey lies on `world:-2` and up, over `world:0`; in one with no
  `data/world.toml` a floor's `below` names a hand-made outdoor level of the same campaign and size
  (checked at load). Every tower level is outdoor, so its air has a sky.
- The wizards' tops are warmed by the `hearth` room effect, weight 0: placed only by a level
  file's `[[room]]`, never drawn.

### A tower's household

**A wizard's tower is big, and its folk are a wizard's** (#1823): a footprint of about 41×19,
many rooms and halls; the trap floors' population is the wizard's own, in the wizard's bent;
where no creature fits, the tower brings its own as campaign creatures with `stray = false`,
named in no population but a tower's, so nothing of it leaves the tower; a sapient caster's
corpse teaches Decipher script; the wizard's corpse teaches Spellcraft and Decipher script, more
the higher the tower.

### The quarrel

- `World::sync_wizards` sets each wizard's faction from the quest's standing, on every travel
  and after every change.
- Every attack of the player's on a creature lands in `World::provoke`, which makes a wizard of
  a known quarrel hostile. A peaceful wizard is never struck by walking into them.
- The hoard comes from the one-shot stream `hoard/<quest id>` (a quarrel is done once).

## Terrain memory

A level's terrain and its memory are one type, `Terrain`: every change goes through
`LevelState::set_terrain`, and a seen cell keeps what it was remembered as until seen again.

## The sky

- The sun, the moons, their events, and the weather are pure functions of the time, the seed,
  and the data, in `libm` maths rounded before any rule reads it: nothing is stored but the
  weather override and the snow's marks. The light indoors is found each turn, never kept.
- `Sky::at` is the one place sky light is assembled; the clouds dim it there and nowhere else.
- A new sky-exposed level kind is added in `LevelKind::is_sky_exposed` alone.
- Draw the weather from the run's climate (`WorldState::climate`), never `Content::climate`.
- The sky's events are text only, and the light ignores eclipses (a play effect is the owner's
  later call). The owner left the moons' orbits and sizes to us, "within reason".
