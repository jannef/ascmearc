# Doors

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/10-combat.md. Keep it current with the code, as CLAUDE.md says.

Doors (M19, #130): the rules are `ascmearc-core/src/door.rs` (`Lock`, `Key`,
`kick_breaks`/`break_chance`: `1d(sturdiness) ≤ Strength`, one keyed draw), applied in
`world/fixtures/door.rs` (`open_door` unlocks with `Actor::key_for` and costs `unlock` + `open_door`,
`swing_open`, `close_door`, `kick`/`kick_door`, the kick's Strength `World::kick_force`
(effective Strength + athletics + talents' `door_kick` + worn `door_kick`, Hobnailed; a chest's
kick reads it too, and a statue's: `world/creatures/statue.rs::kick_statue`, against the terrain's `statue`
sturdiness, the petrified statue's 200; broken, `break_wall`
with `Breach::Kicked`; #1126); kicking a creature is `World::player_kicks`, an
unarmed blow whatever is wielded: `Actor::kick` (bare hands with unarmed fighting's benefits and
the stance), training unarmed fighting, priced `kick` by `attack_price` (so the stance and
attack speed change its time), said with `Words::kick`). A kick at a door is no attack
(`price_of`: the plain `kick`); the player's athletics (`skills::Effect::Kick`) adds to the
Strength it is rolled against, and the kick earns athletics marks (`Use::Kick`). A door is any terrain with `opens_to` (closed) or `closes_to` (open),
`TerrainDef::is_closed_door`/`is_open_door`: besides `door_closed`/`door_open`, Holtwīc's pen gate
(`gate_closed`/`gate_open`, #1248), transparent, breaking as a door does; the open and close
messages say "door" for it too. Locks are per-cell state, never terrain: `locks` on
`LevelTemplate` and `LevelState` (by position, saved, hashed; ground truth only, so perception,
memory, look mode, and dumps show a locked door as any closed door); `World::set_terrain` drops a
lock whenever the cell stops being a closed door. Secret doors (`docs/dev/searching.md`) are
per-cell state too (`secrets`, beside the wall they look like until found); a secret door is
never locked, nor trapped. Trapped doors (`docs/dev/traps.md`): `swing_open` and `kick_door` set
off a trap on the door at whoever opened or kicked it (`World::spring_trap`); `set_terrain` drops
the trap with a door kicked in. **Picking locks** (#233) is `world/skills/lockpick.rs`
(`World::pick_lock`, dispatched from `player_acts` for `Action::PickLock(dir)`, replay text
`pick:DIR`, cost `pick_lock`): only for an actor trained in a skill with the `pick` effect
(`Skills::trains_effect`: Open lock) or holding a talent with the `pick_lock` effect (none since
#684 took the thief's Pick lock: the thief trains Open lock; `Ability::had_by`), a `crate::check` of the Dexterity modifier plus
`skill_effect(Effect::Pick)` against `World::lock_difficulty` (the lock's own
`Lock::difficulty`, `door::LOCK_DIFFICULTY` 14 unless a legend's `lock_difficulty` gives one,
plus the floor's `DungeonDef::locks_at(depth, danger)`: its plan's `locks_danger_percent` in
`dungeons.toml` of the floor's danger, `Content::floor_danger` for the player's level, rounded
down; the danger, never the depth, #2094); both prices
are taken before the check, `Use::Pick` trains Open lock, and a picked lock is removed and the
door opened by `swing_open` (so a trapped door's trap goes off at the picker); a failure changes
nothing, so trying again is free but for time. The ability is `Ability::PickLock`
(`ascmearc_core::ability`, Open lock's use; `KeyCommand::PickLock`, unbound). `Lock::difficulty`
is saved only when a level gives one (`skip_serializing_if`), so locks without one hash as
before. Level legends lock with `lock = "id"` or
`locked = true` (and `lock_difficulty = N`); objects are keys with `key = "id"` (`"*"`: skeleton).
`level.rs::parse_lock` refuses a lock on anything but a closed door or a shut chest, an empty
lock id or `*`, a `lock` with `locked = false`, and a `lock_difficulty` without a lock, each a
content error. A lock lies only on a closed door: picking it or breaking the door takes it away,
and nothing locks a door again (no action, spell, or creature does). Closed doors break with
`sturdiness` (`TerrainDef::kicked_in`; digging and blasts break only terrain with a
`hardness`, `TerrainDef::breaks`, never a door, with one exception: a spell type with `doors`, force,
breaks the closed doors its `blast` reaches, `World::blast_doors`, no sturdiness check, lock and trap
gone with `set_terrain`, sprung at no one; `docs/dev/spells.md` "Spell types").
**A broken door is gone** (#2205): every break (the player's kick, a creature's at a wedge, a
force blast) is `World::break_door` (`world/fixtures/door.rs`): the cell becomes the ground the
door stood on (`LevelState::ground_at`, else `Content::default_ground`, the open door's
`ground`; `load_world.rs::check_door_ground` holds every breakable or burnable closed door to
one), and the door's `pieces = { material, count }` (`TerrainDef::pieces`, `content/terrain.rs::
Pieces`, resolved after the materials by `Content::resolve_pieces`: a material a piece is made of,
a count that can come to one) lie there as one stack of stock (`piece::make`; the wooden door
`1d3` wood billets, the gate `1d2`), the count one keyed draw `door/pieces/x,y` (the stream is
untouched). It pushes `Event::DoorBroken { pos, door }`, the closed door it was, whose `break`
particles (`ParticleTrigger::Break`, the splinters) the app throws over the ground left. There is
no broken-door terrain. A door that burns (docs/dev/fire.md) burns away to the same ground and
leaves nothing. Tests: `door_tests.rs`, `world/levels/ground_tests.rs`
(`a_broken_door_is_gone_to_its_ground`, `a_broken_door_leaves_the_billets_its_pieces_roll`: each
count rigged), `spell_type_force_tests.rs`. The AI (`world/creatures/ai.rs`) paths through a locked door, and opens it, only
with a key (`Stepped::Unlocked`); `go_look` stops next to a spot no one can stand on (a door kicked
at). Generated levels: `Needs::key` (the level plan's `key` in `dungeons.toml`) makes `rooms.rs`'s
`lock_rooms` lock up to two single-door rooms (a loop's door counted, `mapgen/loops.rs`) and drop the key in an unlocked room;
`connect::validate` checks locks sit on closed doors and that the stairs and a key to each lock
(`LevelTemplate::has_key_for`, lying or carried) are reachable without unlocking anything; vaults
must hold their own keys (`content/vault.rs`, `check_keys`). The app binds `k` (`KeyCommand::Kick`,
a direction prompt like open/close, bash, and dig) and bursts the door terrain's `toggle` particles on
`Event::DoorKicked`, its `break` particles on `DoorBroken`.
**Wedging** (#1027, design `docs/design/skill-uses.md` §6.5 W2) is `world/skills/wedge.rs`: `Action::Wedge(dir)`
(replay text `wedge:DIR`, priced as a wait, `ActionKind::Wait` as Listen is), `Ability::Wedge` (had by
whoever is trained in a skill with `Effect::Wedge`: Woodcraft's second benefit in `skills/`, curve
`[[0, 0], [100, 8], [200, 12]]`, mark `wedge` 100 %; tests `world/skills/wedge_tests.rs`). A wedged door is
`LevelState::wedged: BTreeMap<Pos, u8>` (the points; saved with `skip_serializing_if`, so levels
without one hash as before; hashed through the state; ground truth only, so perception shows nothing),
dropped by `World::set_terrain` whenever the cell stops being a closed door. The AI paths through a
wedged door at `ai::WEDGE` extra cost, and `creature_steps` makes a door-opening creature kick it
(`World::creature_kicks_wedge`: a `kick`'s price, `kick_breaks(Strength score, sturdiness + points)`,
the noise and trap of a kick, `Event::DoorKicked`/`DoorBroken`; a locked wedged door needs the key too).
The player's `kick_door` adds the points to the sturdiness; `open_door` pulls the wedge as the door
opens (set_terrain drops it).
Chests (`docs/dev/chests.md`) are opened, unlocked, picked, kicked, and knocked through the
same functions, one arm each for a shut chest's terrain.

## Seal gates

Seal gates and seal-stones (#2691; design `docs/design/level-generators.md` §5.1, §5.2; rules in
spec/07-generation.md "Seals") are `world/fixtures/seal.rs`, dispatched by one line at the top of
`travel.rs::player_moves` (`World::bump_seal`). The marks and the three terrains are
`data/seals.toml` (`content/seal.rs`, `SealRules`, `Content::seals`; the loader requires
`seal_gate`, `seal_gate_open`, and `seal_stone`, the gates solid and transparent, the open one
walkable, none a door or breaking). A level keeps them as `Seals` (`LevelTemplate::seals`,
`ChunkRecord::seals`, by cell: a gate's mark and `inner` side, a stone's mark and `struck`; saved,
left out when empty; hashed through the state). A gate is no door, so `open_door`, `kick`
(`doors.kick_hurts`), `pick_lock`, Knock, `blast_doors`, and digging refuse it as any wall;
walking into it from the front says its sign and costs nothing; from a cell across its line on
the `inner` side (`SealGate::from_inside`, a diagonal from that side counts) it becomes
`seal_gate_open` for good at `ActionKind::OpenDoor`'s price, pushing `Event::DoorOpened`. A stone
walked into is struck: every shut gate of its mark on the level opens there and then, the stone
keeps `struck`, and a second blow says so with no time. Creatures never open a gate. The map
draws a gate and a stone in its mark's `fg` (`PerceptionView::seal_mark`, `ui/mod.rs`), and look
mode adds its sign (`PerceptionView::seal_sign`, `fixtures.seal_sign`); the mark's name is the
lexicon word `seal_mark:<id>`. **`no_teleport`** (a level plan's field, copied to the template
and the state): `World::teleport` (`fixtures/trap.rs`) asks `World::teleport_barred` first and
returns `false`, said (`fixtures.teleport_fails`, or `teleport_fails_who` for a creature in
sight), for every random landing; the Blink spell (`spell_rule.rs::cast_blink`, refused before it
is paid) and a miscast's swap ask it too; a creature's blink (`creatures/blink.rs`) does not.
The arrival line is `seal.rs::arrive_line` (`fixtures.no_teleport_here`, `travel.rs`). The
planner that places marks of the level on a `rooms` floor and the validator are
`mapgen/seals.rs` (#2692, `docs/dev/mapgen.md` "The room graph and the seals"; Grundlēas 5);
**Marks of the run** (#2693, §5.5; `scope = "run"` in `data/seals.toml`) are placed by content,
never planned: a legend's `mark` on `seal_gate` or `seal_stone` in a vault file or a hand-made
level (`content/seal_run.rs`; a level's or vault's legend may place only marks of the run, and a
seal terrain placed by hand needs one). The loader finds each gate's `inner` side (of the two open
cells across it, the one whose 8-way flood through anything walkable, a door, anything that breaks,
burns, or swims, and other seal gates never leads out: in a vault to its edge, in a level to its
edge, a stair, a hidden way, or the start; the other side must lead out), so the walls round what
a gate keeps are terrain nothing breaks; then, once the branches are loaded (`seal_run::check`),
every mark with a gate needs a stone in its campaign where every run has and keeps it (a hand-made
level, or a vault a bounded branch's level names in `vaults`; a stone anywhere else, or a seal of
the run outside every campaign, is refused) and reaches it. A walk over the ways every run has
(`content/seal_reach.rs`: a hand-made level's stairs, a branch's floors, its `above`, `below`, and
`bottom`, the way up a `below` gives, a tower's clearing and top; never a hidden location, a
branch's hidden way, burial stairs, or a portal) must reach each stone's level from the campaign's
`start` scenario's level, and any scenario of the campaign that reaches a level a gate may be on
(a vault drawn at random: any floor it may be drawn on) must reach a stone of its mark too. A stone
behind a gate waits on that gate's mark:
a stone behind its own gate, or a ring, is refused. A vault turns its gates' `inner` with it
(`vault_turn.rs`) and the stamp copies them (`mapgen/vault.rs`); the validator's check 4 keeps
such a gate shut (`docs/dev/mapgen.md`). Striking a stone of the run also adds its mark to
`WorldState::seals_struck` (a sorted set, saved and hashed, left out while empty); with no gate of
it on the level the line is `fixtures.seal_stone_far` ("Far off, stone grinds on stone", the place
unnamed). `World::open_struck_gates` runs in `travel.rs::travel` as the player arrives on any level:
each shut gate whose mark is struck opens, with no word. Generation never reads the run's state,
so a level made before the strike and one made after are the same once entered. The showcase's
pair: the crown, its gate in `campaigns/showcase/vaults/crown_cell.toml` (stamped on the Depths'
sixth floor), its stone in the Frost Grotto (`frost_grotto`, down from the hub; scenario
`far_seal`), and a second stone on the Depths' seventh floor (`crown_stone.toml`) for the
scenario `depths`, which starts in them and never leaves. Tests:
`world/fixtures/seal_tests.rs`, `world/fixtures/seal_run_tests.rs`, `content/seal_tests.rs`,
`content/seal_run_tests.rs`, `mapgen/seals_tests.rs`.
