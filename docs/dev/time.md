# Time, action costs, and speed

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/08-architecture.md. Keep it current with the code, as CLAUDE.md says.

Time lives in `ascmearc-core`: `time.rs` (`GameTime` = seconds since the
calendar epoch with calendar fields, minute of day, and 16-bit day fraction; `Duration`; 12×30-day
calendar math; `DAWN`/`DUSK`), `content/calendar.rs` (month names from `data/calendar.toml`),
`content/action.rs` (action costs, below), and the turn pipeline in `world/mod.rs`.
**Action costs** (M13): every action that takes time has a cost in energy
(`ActionKind`, costs in `data/actions.toml`: 1000 = a normal action; a creature type may give its
attacks their own `attack_cost`; `Content::action_cost`) and a base time, `BASE_TURN` (6 s) for
everything but an overworld step, whose base is the terrain's `map_step` (below). Its energy price
is `content::price(cost, base)` = cost × base seconds; an actor gains its speed in energy per
second, so it takes `cost / 1000 × 1000 / speed × base` (1400 at speed 1000: 8.4 s; 1000 at 1111:
about 5.4 s). `TerrainDef::step_price` (asked through `LevelState::step_price`) is the one place
movement time is decided: `move_cost` percent on local levels, `map_step` on the overworld. A map
step takes walking its square on the walk (the design's O18, docs/design/continuous-world.md §9.7):
`CHUNK` steps of `BASE_TURN` times the terrain's `walk_percent`, times the map's percent (`[map]`
of `data/rules/tuning.toml`, at least 100: the map is never quicker than the walk), to the second
(`content::terrain::map_step`, filled into `TerrainDef::map_step` once the tuning loads,
`Content::time_map_steps`). `mapgen/local/walk_time_tests.rs` checks that the map is never
quicker than walking: every square of every land, crossed the cheapest way, takes no longer than
its map step (`walk_percent` × the map's percent). The clock, hunger, the weather, and the sky
run through a map step as through any action; the walk's chunks are frozen meanwhile and shift by
the time away when they thaw.
`player_acts` returns `Spent::Turn(price)` (`World::price_of(actor, kind)`, `World::step_price`),
`run_turn` (the energy scheduler, `world/turn/schedule.rs`) charges the player for it
and runs the other actors on the level in time order until the player may act again, advancing
the clock (whole seconds; leftover energy carries, so a run of actions takes its exact total time,
up to the second the actor is ready, with no drift) to each action, and `rest` loops waits until
the goal or an interruption, its last turn cut short with `price_until` so it ends exactly at the
goal at any player speed. Long actions (`rest`, `dig`, meals) go through `World::keep_at(events, more,
act)`: turn after turn of `act` while `more` holds, stopping on a creature hostile to the player
(`World::disturbs_rest`: neutral and peaceful ones and allies never) coming within
`World::stop_within` (`[long_action]` of `data/rules/tuning.toml`: 5 steps, Chebyshev; owner, #1216) in view (`watched_in_view`; one farther off,
`hostiles_in_view`, may be seen and the action goes on; `Ended::Came(Came { id, seen })`,
`World::came_msg` says "comes into view" or, seen farther off before, "comes close"), on a
perceived attack on the player or a shot or a spell within `stop_within` of them (`World::stirs`, so a
miss or a resisted spell stops it whatever is said; one that stopped it with nothing said says what
stirred, "Something flies past you." or "Magic flares close by.", as a flash seen there does: a stop
always says why, #3605), a message (`say`; `note` does not stop it;
hunger worsening, a hurt, an attack said, a sound heard but a calm one, `SoundKind::calm`, #1779; others' attacks and deaths stop it only within `stop_within`,
`perceive_events`, and a creature's spell only at the player or cast by or at one within
`stop_within`, its lines held and noted otherwise, `creature_cast.rs`), or death (`Ended`). The same rule holds for every long
action through `keep_at` (dig, meals, search, study, ...), and so for a wait, which is a turn of
searching (`Action::Wait` is `Spent::Search(1)`, #1326; docs/dev/searching.md); a rest's turns
are plain waits and do not search. It perceives only after turns in which
a creature that disturbs a rest could have come within `stop_within` (`out_of_view_for`, which
accounts for speed and the cheapest step and leaves out all but hostiles), in which the player
heard something, in which anything happened but creatures moving (a hostile in view but not yet
close may shoot or cast; `passes_unseen`), or in which the weather the player would see changed
(`weather_turned`); past that stretch a turn still passes unperceived when
`World::watched_in_sight` (the rules of sight, `sight::sees`, for the cells of the creatures
that disturb a rest within `stop_within`, with the player's line of sight kept while `World::reshaped`, bumped by
`set_terrain`, and their cell are unchanged) finds the same creatures in view; `None` on the
overworld, with Blood scent, and for light-blind eyes, where only a perception will do
(`stride_tests::a_rest_sees_whom_a_perception_sees`). While the player rests (`World::resting`),
creatures away from them take coarse turns (`world/turn/stride.rs`, `docs/dev/creatures.md`), and
`out_of_view_for` counts a stride's head start. On the overworld each turn of a rest or a forage rolls for an
encounter (`World::watch_roll`, `docs/dev/encounters.md` "Camping and foraging"); the line it says
stops the long action. A turn in which the player moved is
always perceived (a run's step, below; a push). An end that changes the world after the last
turn's perception (a prayer answered and its altar spent, a spring's outcome, a fungus picked
bare) runs through `World::end_seen` (`world/turn/perceive.rs`), which perceives it and its own
events once more, so the snapshot shows the change at once, not a turn later (#2213).

**Running** (`world/turn/run.rs`, #1325; `Action::Run(dir)`, `run:DIR`, `KeyCommand::Run`, Alt with a
movement key by default, or the run prefix `.` then a direction, `KeyCommand::RunPrefix`) is one more long action through `keep_at`: `act` is a plain step
(`player_moves`, with the per-step training `apply` gives a step), and `more` says whether there is
a next step and which, a pure function of the perception (what the player sees and remembers,
`PerceptionView::cell`, the creatures seen, the traps known; never ground truth), looked at after
each step's perception (a stale view, `viewer() != player_pos()`, is never judged). It is decided
in core turn by turn rather than by the client sending moves, so a run is one recorded action, its
stops are the rest's (`Ended`), and frame timing never touches it. `steppable` is a cell a run may
step onto (known walkable ground, not deep water, a closed door, or a shut chest, no creature
seen, no trap known); `ways_on(at, from)` groups the open cells (walkable or a closed door) around
`at` by neighbours round the ring and drops the group holding `from`; `way_on` is a corridor's one
way on (exactly one group, one or two cells wide; wider is a room). The first step lands in a
corridor when `way_on` has one there: the run follows it (the way's steppable cell nearest the
heading, orthogonal on a tie) and stops at an intersection, a dead end, or a room; else it holds
its direction until the next cell is not `steppable`. Every run (to the stairs too) stops on a step
back onto a cell it has run over (`Steps::visited`, `run.rs`; #2674): round a ring corridor with no
way off it known, it would go on for ever. A first step that is not `steppable` is a
plain `Move` (`start_running`); the client asks the step's dialogs first (`ui/step_dialogs.rs::step_dialog`).
A creature coming close says "{came}; you stop running."; a run's end trains no Willpower
(`World::running`). Tests: `world/turn/run_tests.rs`.
**A run shown step by step** (`world/turn/stepwise.rs`, #3603): `keep_at` is its stretches
(`keep_begin`, `keeps_on`, `keep_stretch`, `keep_end`, its watch kept in `Keep`), and a run's
stretch is one step (a door opened on the way and the step through it). `World::apply` is
`World::start` then `World::go_on` until `run_pending` is false: `start` takes the action and a
run's first step, and keeps the run (`Running`: its `Keep` and its steps) and what follows the
action (`After`, given to `after_action` at the end) in `World::pending`, never saved; each
`go_on` takes one step and gives that step's outcome, the last the whole action's. So a run
taken a step a call is the run `apply` takes, hash for hash. `World::halt` ends a run under way
after its last step, saying nothing, as a run ends where its way gives out;
`World::apply_halted(action, steps)` replays one (the replay step's `steps`, docs/dev/cli.md
"Replay files"). The client takes a step a frame and stops the run on a key (docs/dev/client.md
"`Client::frame(input, dt)`", step 4).
**Running to the stairs** (`world/turn/run_stairs.rs`, #1801; `Action::RunToStairs(StairsDir)`,
`run:<` and `run:>`, the run prefix then `KeyCommand::Ascend` or `Descend`) shares the run's loop
(`World::begin_run` with `Toward::Stairs`, its step chooser `run_stairs.rs::stairs_step`): each step is the first of a cheapest
walk to the nearest cell the player knows as terrain whose `stairs` is that way
(`toward_stairs`), found again after every perceived step, so a creature seen in the way is
walked round and nearer stairs come into view are made for. A dungeon's way out
(`PerceptionView::way_out`, `Content::is_way_out`: stairs up from a branch floor to a level of
no branch, but for a tower's stair up to its top) is the last choice: the search is made first for the other stairs that way, so on a
climbing castle's gate floor `run:<` makes for the way on, from the way out too, and for the way
out only when no walk to a way on is known (#2815). The search is Dijkstra over the
perception within focus (`PerceptionView::focus`: the whole of a dense level, the 3 × 3 chunks
around the anchor on a chunked one, docs/dev/overworld.md "Chunks"; `cost`: known walkable
ground 1, a known closed door 2, a known trap more than any trap-free walk within focus; unknown cells, deep water, shut chests, and creatures seen are
never crossed), ties in the order cells were reached, directions in `Dir::ALL` order, so it is
deterministic (with every cost 1 it is the old breadth-first search). A step onto a closed door
opens it (`Steps::act` hands it to `player_moves`, the bump; the open line is unsaid from
`World::said` so the run goes on, unless more was said, a door trap; a locked door without a key
refuses, which ends the run with "The door is locked."; locks are not in the perception). A run
never steps onto a known trap: when the next step is onto one it stops beside it with "A trap
lies in the way." (unless something else stopped it), and a press there says it and takes no
time; the player steps onto it by hand and the next press goes on from there. It stops on the
stairs without taking them. Standing on such stairs with no better ones to walk to, knowing of none, or knowing of no walk to
any is refused with a message and no time
(`start_running_to_stairs`). Tests: `world/turn/run_stairs_tests.rs`.

A new action that takes time
needs an `ActionKind` (with its id and a line in `data/actions.toml`) and must return its price
there,
asked through `price_of`/`step_price`/`price_for`: those apply the actor's burden (`docs/dev/burden.md`,
`World::burdened`), so a price taken anywhere else would escape it (`price_until`, the rest's
last turn, deliberately does). Price an action that changes the load before it does (pick up,
drop). **Every attack** (a blow, a bash, a kick at a creature, a shot, a throw, a creature's
attack or spell) is priced by `World::attack_price(id, kind, with, skills)`: `World::attack_cost`
(the creature type's cost if it gives one, else `World::own_attack_cost` of what the attack is
made with, else the action's), less the pool of "faster" (`World::attack_speed_pool`, #2834
§7: the weapon skill's and style's `speed` with the talents that add to it (Thrower), the attack
speed of what the actor wears plus the `with` object's own affixes (not a thrown thing's), and
Iron grip's `two_handed_price` on a blow with a two-handed weapon, added, at most `[attack_speed]
most` in `actions.toml`; rounded down, at least 100), made dearer by a shield beside a blow or a
throw (`World::beside_shield`, #2834 §8: `Stack::shield_slow`, the shield's `bulk` plus
`[shields] slow_per_kg` per kilogram it weighs as made, at most `[shields] most`, less Sword and
Board's `ease_shield` percent of it; never the shield's own bash, nor two shields), then outside
it the combat stance's
`attack_cost`, Blood frenzy, two shields, attack-only statuses, the burden. `with` is the inventory position of what the attack is made with: the
wielded weapon for a blow, the shield for a bash (never the weapon's cost or affixes), the missile
weapon for a shot, what is thrown for the player's throw, none for a kick or a creature's throw.
A melee attack priced `with` the main hand's weapon while the actor holds a weapon in each hand
(`Actor::off_hand`) is both blows (#2834 §9): `World::hands_cost` (`world/combat/two_weapons.rs`)
prices each hand's weapon less its own pool (the off hand's on its own weapon skill and its own
affixes), adds the two, and takes the two-weapon style's `pair` percent of the sum
(`Actor::pair_percent`: Twin Blades' curve in `weapon_skills.toml` at its value, Stylist's raise
counted; 100 without one). Every such attack pays it: a bump, a creature's blow, a smite, a weapon
active, a blow at glass.
What it is made with prices it (#2834, `docs/design/attack-speed.md` §4, §5): a weapon or missile
weapon its own `attack_cost`, which lies in its `tier`'s band (`[weapon_tiers]` in
`actions.toml`, checked as objects load) and moves with another material's weight
(`variant::swing`, `Stack::attack_cost`: `material_share` of the weight's change, within
`material_bound`); a blow with bare hands (an actor whose type has no natural attack), a throwing
weapon thrown (`ObjectDef::is_thrown`), and a shield bash the `attack_cost` of the `unarmed`,
`thrown`, and `shield_bash` weapon skills; a kick, a natural attack, and anything else thrown their
action. Reloading is `World::reload_price` (the readied missile weapon's `reload_cost`, else
`reload`; not an attack: no attack speed, no stance); `price_of` applies no stance (a door kick is
the plain `kick`). An attack is priced **as it begins**, before it is made: a
load it lightens (a throw) or a kill changes the next attack's price, never its own (since #3358
an attack's marks raise no value: nothing rolls by itself).
`creature_turn` is one creature's action and returns its price: the one place creature behavior
lives (AI decisions, the noise and events an action makes; the AI is `world/creatures/ai.rs`, `docs/dev/creatures.md`).
Speed (`speed` in `data/creatures.toml`, default 1000 = the player's; any player speed works;
`Actor::speed` scales it by the talents' `speed_percent` plus the skills' `speed`, Athletics, the
skills capped so the sum stays within `MAX_SPEED`, and nowhere else: `World::slowed` does not read it again, #581; the burden, Bloated, a cold-blooded actor's
temperature band (`World::warmed`, docs/dev/temperature.md "Cold blood"), and statuses are applied
to prices afterwards in `World::slowed`, independent of speed)
is rules-only: never put it in perception, the UI, or messages; energy is per actor in
`WorldState` (saved, hashed); creatures on other levels and the dev skip gain none.
Levels carry `kind` (no turn length of their own); terrain carries `move_cost` (percent); scenarios
carry `start_date`/`start_time`. Rest (`b`) is a message-line input mode (`InputMode::Rest`,
`settings/fixed.rs::REST`), not a menu screen.
