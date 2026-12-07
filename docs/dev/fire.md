# Fire on the ground

Burnable terrain catches fire, burns a while, spreads to its neighbours, and burns out (#1756);
a neighbour catches only after standing beside fire for its catch time, by the weather (#2603).
The rule is `world/levels/fire.rs`; the numbers each terrain burns by are its own `burn` table
(`assets/data/terrain/*.toml`, `content/terrain.rs::Burn`, documented in
`assets/data/terrain/README.toml`), and what every burning cell shares is
`assets/data/rules/fire.toml` (`content/fire.rs`, `FireRules`, `Content::fire()`; optional:
without the file nothing catches fire). Webs burn by the same rule, as one burnable terrain among
others (docs/dev/webs.md). The spec's bullet: `spec/11-magic.md` "Spells". Wiki: `fire.md`
(tables `fire-burnable.md` and `fire-harm.md`, made by `xtask/src/wiki/fire.rs`, which also makes
`hit-points.md`'s `fire-soot.md` from the file's `soot` and `burnt` and `data/rules/char.toml`'s
`wall`).

## The data

A terrain that burns has `burn = { burns, catch, leaves, burning }`: it burns `burns` seconds
of game time; it catches from fire beside it once it has stood there without a break for its
`catch` time under the weather over its cell (`catch = { clear, overcast, rain, heavy_rain }`,
`content/terrain.rs::Catch`; the kinds of `data/weather.toml`, `crate::weather::Weather`); and
burnt out it is `leaves`; a feature without `leaves` (webs and
furniture, #2196; doors and gates, #2205) burns away to the ground its cell keeps (`LevelState::ground_at`,
docs/dev/rendering.md "Features and their ground"), else to its own default
(`Content::default_ground`: its `ground`, a closed door its open door's), so a bed on planks
leaves planks; a burnt door leaves no pieces (a broken one does, docs/dev/doors.md). While it burns it is `burning`, a terrain of its own that sheds a light (the light cache re-derives it as `set_terrain` changes the cell) and
shows Blaze's flames (`flames = "blaze"`, `crates/ascmearc/src/ui/flames.rs`). The shared
burning terrains are `burning_grass`, `burning_bush`, `burning_tree`, `burning_wood` (closed doors
and gates, fences, furniture), `burning_doorway` (open doors and gates), and `burning_web`; the
remains are `scorched_earth`, `burnt_tree`, and the ground.
`content/load_world.rs::check_burning` holds the data to: `burns` and every `catch` above 0, and
no `catch` shorter in wetter weather (clear, overcast, rain, heavy rain in that order); the
burning terrain sheds a light, has no `burn` of its own, and is walkable just when the terrain is
(no one is stranded or let through as a cell catches); what it leaves is walkable if the terrain
was, and one without `leaves` has a `ground` or is a door (`check_door_ground` holds a closed
door's open door to a `ground`). Overworld terrain has no `burn`, and `set_alight`
refuses the overworld besides.

## Lighting, spreading, burning out

- **Lit**: `World::ignite(kind, cells)`, from `sear.rs::sear`, the hook every fire area passes
  through (a burst, a cone, a breath, a fire zone as it is laid), for the rules' `damage_type`;
  and `World::catch_fire(cells)` from `spell_type.rs::lay_fire` (a fire burst's fire on its
  centre, a burning missile's, Blaze's): at once, whatever the weather. `set_alight` turns the
  cell its `burning` terrain and keeps a `Blaze` (the terrain it was, `lit`) in
  `LevelState::burning`.
- **Exposure** (#2603): as a cell catches, `World::wait_to_catch` gives each burnable neighbour that
  neither burns nor waits already its catch moment, `lit` plus its terrain's `catch` under the
  weather at `lit` (`weather::weather_at`, the dev override included), kept in
  `LevelState::catching` (`BTreeMap<Pos, GameTime>`). A cell under a roof (its terrain's
  `roofed`, or the ground a feature on it stands on) or on a level not under the sky
  (`World::sheltered`) takes `clear`. As a fire goes out (`fire_out`) or is doused,
  `World::spare_around` drops the catch of each neighbour due later that has no burning
  neighbour left, so a catch needs fire beside it without a break; a catch due at the very
  moment its last neighbour burns out still comes, and a neighbour that catches at the very
  moment another goes out counts as fire beside it (`fire_beside_at`), whichever of the events
  of that moment is taken first; a laid web's ground that catches as the web burns out is no
  break either.
  A doused cell beside a fire still burning starts its wait again. Rain puts nothing out. The
  wait runs from when the fire beside it started, so the weather of that moment rules it; wet
  ground does not stay wet once the rain stops (not decided by the owner; the issue's default).
  A cell that becomes burnable beside a fire already burning (a web spun there) waits for the
  next neighbour to catch: nothing scans for it.
- **The schedule**: each burning cell has exactly one event due in `LevelState::burn_due`, a
  `BTreeSet<(GameTime, Pos)>`: its burn-out at `lit + burns` (`Blaze::due`); each catching cell
  has its catch there. `World::fires_burn`, at the end of every turn (`schedule.rs`, after
  `zones_fade`), on the current level, pops the events due by now earliest first: a catch sets
  the cell alight at its own moment (and so exposes its neighbours); a burn-out (`fire_out`)
  removes the cell, spares its neighbours as above, turns it `leaves` or its ground (or, for a
  laid web, the ground it covered, `World::web_burnt`, which may then catch in turn) and frees
  whoever a web held.
- **Soot**: a burn-out chars what it stood beside (`World::sear_burn_out` in
  `world/combat/sear.rs`, the pattern `scorch::burn_out`; docs/dev/blood.md "Char"): the open
  cells beside it that neither burn nor carry char yet, and the faces of the walls toward it
  (`data/rules/char.toml`'s `wall` percent; no soot without that file); its
  own cell only when it burnt away to its ground (a web, furniture, a door), since what a fire
  leaves (`TerrainDef::remains`, derived from the `leaves` of every `burn`) shows the burn itself.
  A stain no rule reads, keyed by the burn-out's turn, moment, and cell. A chain keeps its own game time however long a turn or a
  rest was; a level the player left catches up on return. A turn costs the events due in it and
  nothing more: no scan of the level, no scan of the burning cells.
- **Harm**: a creature that starts its turn in a burning cell (`World::fire_turn_start`, from
  `schedule.rs` for the player and `ai.rs::creature_turn`) or steps into one (`World::fire_tread`,
  from `ice.rs::after_tread`) takes the rules' `harm` (`fire/burn/<actor key>`) of its damage
  type, less resistance, as `Harm::Fire`: a kill is no one's, and the player's death is
  `Cause::Fire` ("Burned to death"; the graveyard's cause id `burned`). Only walkable burning
  terrain can hold anyone.
- **Douse**: a spell that douses fire (`spell_type.rs::douse`, Gale's line in `spell_rule.rs`)
  calls `World::douse_fires`: the cell is the terrain it was before it caught, and its event is
  dropped.
- **A frozen chunk** of a world (#3303; `docs/dev/overworld.md` "Freezing"): nothing catches
  there, and a cell there is given no catch moment by a fire in focus beside it. Its own fires
  and waiting cells keep their moments while their events leave the queue
  (`LevelState::pause_fires`); as it thaws their moments are shifted, their events go back
  (`LevelState::resume_fires`), and each burnable cell beside fire across its lines starts its
  wait then (`World::fire_across`).

## What the player sees

A burning cell in sight is its burning terrain (`PerceptionView::cell`), and
`PerceptionView::blaze(p)` adds its `SeenBlaze` (`perception/seen.rs`): the terrain that caught
(`from`, whose `burn` gives its burn-out time) and when it caught (`lit`, exact);
`PerceptionView::blazes()` lists every one in sight in position order, and
`PerceptionView::catches()` every cell in sight waiting to catch, with its moment (the front's
next cells). Nothing for a cell out of
sight, and a remembered burning cell is only its burning terrain in memory. Derived each turn,
never saved. Presentation plays the fire's front by it, finer than a cell and a little behind
the game (docs/dev/rendering.md "Fire transitions"); the
`fire` dump layer prints it (docs/dev/cli.md). Tests: `fire_tests.rs`
(`the_player_sees_a_blaze_in_sight_and_nothing_of_one_out_of_it`).

## Creatures

`ai.rs::route` adds the rules' `avoid` steps to a path's cost through a burning cell, so a
creature goes round fire when the way round is shorter; `World::flee_fire`, after `held_back` in
`creature_turn`, turns any plan of a creature standing in fire into a step onto the first free,
walkable, unburning, unshunned neighbour (`Dir::ALL` order). Neither applies to a creature fire
cannot hurt (`World::fireproof`: immune to the rules' damage type), and one held fast (a status
that blocks steps, Webbed) does not flee.

## State, determinism, tests

`LevelState::burning` (`BTreeMap<Pos, Blaze>`), `LevelState::catching`, and
`LevelState::burn_due` are saved and hashed, left out while empty. The burning is game time only; one roll per burn, keyed as above; nothing
else draws. Tests: `world/levels/fire_tests.rs` (what burns, the catch per terrain, the remains,
a chain across mixed terrain, wet ground, the harm, a douse, creatures, the overworld, saves, the soot, a
rest), `world/levels/web_tests.rs` (a web's fire).

**Cost**: `cargo test --release -p ascmearc-core wildfire_cost -- --ignored --nocapture` burns a
200×120 outdoor field of dry grass at night from its middle, turn by turn, and prints the time a
turn takes and the most cells burning at once.
