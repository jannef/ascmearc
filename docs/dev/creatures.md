# Creature subsystem

**Rule: a roster PR adds or edits ONLY its own `docs/dev/creatures/<tribe>.md`; it never edits
this file.** This file is the stable overview of the creature subsystem (factions, the AI,
sight, spawning, gear, incorporeal creatures, coarse turns); every tribe's or wave's roster
notes, per-creature facts, and test-row lists live in the per-tribe files below. The design
document lists no creatures or factions, so a roster never edits it (the data is
`assets/data/creatures/` and `assets/data/factions/`). A new tribe adds a new file and one
line here only if it truly is a new family, in the same PR as nothing else shares.

Per-tribe notes:
- `docs/dev/creatures/beasts.md`: the beasts (#839; the druid design's roster, the ranger's)
- `docs/dev/creatures/devils.md`: the devils (#448; ten shared types, faction `devil`)
- `docs/dev/creatures/drow.md`: the drow (#519; levels 14 to 50, twelve shared types)
- `docs/dev/creatures/elementals.md`: the elementals (#453; six elements, each a ladder)
- `docs/dev/creatures/fiends.md`: the fiends of no family (#450; hell hound, nightmare, succubus, incubus)
- `docs/dev/creatures/giants.md`: the giant tribe (#457; levels 12 to 50, faction `giant`)
- `docs/dev/creatures/undead.md`: the undead roster (#383; batches, population lines, holds, drains)
- `docs/dev/creatures/campaign-waves.md`: the barrow, fen, and delf waves (the non-undead notes)
- `docs/dev/creatures/deep-gnomes.md`: the deep gnomes (#1434; Gimmwīc's people, not playable, the `deep-gnome` tag, the types)
- `docs/dev/creatures/duergar.md`: the duergar (#518; the delf wave's three and the roster to level 40, formulas, Fyrdelf)
- `docs/dev/creatures/yugoloth.md`: the yugoloths (#446; faction, tags, riders)
- `docs/dev/creatures/hags.md`: the hags (#451; faction, tag, riders)
- `docs/dev/creatures/mimics.md`: the mimics (#616; the generated family, the disguise in perception, revealing, Chest-wise)
- `docs/dev/creatures/hobgoblins.md`: the hobgoblins (#454; the goblin tribe's second tier)
- `docs/dev/creatures/fey.md`: the fey (#452; the courts, `provoked`, the roster)
- `docs/dev/creatures/orcs.md`: the orc tribe and its wargs (#455; faction, tags, formulas, populations)
- `docs/dev/creatures/outlaws.md`: the outlaws (#424; faction, tag, the four criminals and their uniques, proper names)
- `docs/dev/creatures/demons.md`: the demons (#449; faction, tags, riders, attack costs)
- `docs/dev/creatures/trolls.md`: the troll tribe (#456; faction, tag, formulas, attack cost, population)
- `docs/dev/creatures/layer-bosses.md`: the layer bosses of Grundlēas (#1118; faction, the five bosses and their lairs)
- `docs/dev/creatures/second-wave.md`: the dread design's second wave (#1138; the black pudding, cockatrice, hydra and its heads, rust monster, gorgon)
- `docs/dev/creatures/summoners.md`: the summoners (#520; the `summoner` tag, the three types; the mechanism is `docs/dev/summoning.md`)
- `docs/dev/creatures/gates.md`: the miscast's gates (#1295; the nine rooted `loosed` summoners, their pools, their rows)

## Overview

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/09-creatures.md. Keep it current with the code, as CLAUDE.md says.

Stair followers (#985) live in `world/levels/stair_followers.rs`, whose
module docs are the rules: `take_stairs` asks `stair_followers` before `travel` (awareness reads
the level being left) and `followers_arrive` after. A follower crosses through
`travel.rs::cross_to`, the allies' way, and keeps its `Mind` with `last_seen` set to the player's
arrival and `post`, `noise`, and `patrol` cleared, since those name the old level's cells. What
reads a creature's old place: `Actor::home` (the level it first left) is what `fight.rs::dies`
tallies a kill under, so `level`-scoped kill quests stay fair; `summon.rs::live_summons` counts a
summoner's summons on its own level only; a hold (`hold.rs`) ends by itself if the holder stayed
behind and goes on if it came. A den's sleepers don't follow until woken, a shop's keeper never;
`hostiles_here` reads the level, so the spawn cap moves with the follower. Hoards, curses, and
hauntings keep no ids, so losing a guardian to the stairs changes nothing there.

Auras, innate statuses, and cries (#1128, design `docs/design/monster-dread.md` §5.4, §9) live in
`world/creatures/aura.rs`, whose module docs are the rules, with the data in `content/aura.rs`
(`[creature.aura]`, `innate`, `cry`; `CreatureDef::{aura, innate, cry}`). Two lines in
`ai.rs::creature_turn`: `aura_turn` as the turn starts (after the slumber and coarse-turn
returns, before `decide`; it puts the innate statuses back first) and `cry` beside `mutter` once
the plan is done; `travel.rs::make_creature` calls `aura::wear_innate`, and `perception/actors.rs`
leaves a type's innate statuses out of the seen effects. The aura's cooldown is the `aura`
status; its draws (a check's two per target, `aura/resist/<target>/<creature>`) and the cry's one (`aura/cry/<creature>`) are keyed streams of their own, on
the bearer's turn. `content::aura_roster_tests` checks the rules every bearer's row keeps; the tribe files say
whose is whose.

Grades (#1135; `docs/design/monster-dread.md` §7.4) live in `grade.rs`, whose
module docs are the rules: `grade::draw` is one line in `travel::make_creature`, after the court,
on its own stream `grade/<actor id>` (`Rng::grade`), so adding or removing it moves no other
draw. Per type: `grades` (default true; `CreatureSpec::resolve` forces it false for a unique, a
mimic, and a generated type; the people's files, the peaceful and merchants factions, say
`grades = false`) and `grade_words` (resolved at load: the file's, else `grade::UNDEAD_WORDS` for the undead,
else `grade::DEFAULT_WORDS`). A spawn with an `npc` is never graded; `Actor::graded` is 0 for a
kept beast. Perception copies it to `SeenActor::grade`; look mode puts the word before the name,
the `actors` dump says `; grade WORD`, the JSON `grade`. The tests are `grade_tests.rs` (the
draw's odds and determinism, the reads, the roster of the ungraded, saves and hash, the dumps).

The unseen (#1132; `docs/design/monster-dread.md` §5.10, §5.11) live in `world/creatures/unseen.rs`, whose
module docs are the rules, and `content/unseen.rs` (the data). The traits ("Traits" below):
`shadowy` (unseen on a
cell dim to the player's eyes, `VisionProfile::dim`: under twice its threshold, darkvision or
not, unless beside them), `invisible` (a type's own, the invisible stalker; the Invisible
status's `grants`; a worn unique's), `sees-invisible` (Seeing's `grants`: See invisible's and the
potion of seeing's), and `scent-hunter` (with no hostile in
sight it goes to the player's cell as to a noise: `World::hunted`, one line in `ai.rs::decide`).
A type that fades has `[creature.fades] cooldown = 300` (`Fading`: the `invisible` status
and the `invisibility` cooldown, a degree per 6 s as a breath's).
`light/cache.rs` skips every light of an invisible actor's: its type's, the player's
lantern, glowing gear, Inner light, and a status's (`unseen_light_tests.rs`). **The unnoticed** (#2657): a hostile the player has not
noticed (`world/combat/notice.rs`, the player's own `Actor::noticed`) is unseen exactly as these
are: `unseen_by_player` gives it the reason (`notice::knows`), and everything below holds for it
(left out, "something", the blow at `[unseen] to_hit`); the blow at it, hit or miss, and its blow
on the player notice it (`World::attack_noticed`). What the bond's beast shows of the unnoticed
(`Seeing::bond_known`: what its eyes see that it has noticed, what its nose finds) shows them
too; the player's eyes alone miss the invisible and the shadowy (`unseen::eyes_miss`). Its light
(#3485; `unseen::unnoticed_by_player`) lights nothing in the snapshot and is no seen source
(`perception/lighting.rs`, `Lighting::unnoticed`), but the rules keep it: others see by it, and
the player's look reaches it by it (`Seeing::by_eye`); a look that notices it makes the snapshot
again whole (`World::look_round`). Tests: `world/combat/player_look_tests.rs`.
**Perception**: `Perception::compute` asks
`world::unseen_by_player` once its light is final, with the dim test, Blood scent's finds, and
the bond's; the
answer (`Concealed`, by id and cell) is left out of the actors, `sees_actors_at` is false on
their cells, and `hides` (and the sound pass) counts their cells as hidden, so what they make is
heard there (the `x` of an unseen blow at its cell, footsteps, a heartbeat to Quick-sensed). What
shows them: Seeing, Blood scent, the player's companion's `nose` (`smelt_within`), and
`Mind::glimpsed`, the turn a blow of the player's found one (shown that turn and the one its
perception computes after). `perceive.rs` says "You feel a cold draught." as an unseen shadowy
creature first comes within 2 (`Perception::draught`), and names no unseen attacker
(`conceals`). **The self-buff step**: `World::fades` is one line in `ai.rs::creature_turn`,
before `decide`: a fading type that holds neither status and is not blocked from casting gives
itself both, free of time and mana, heard as chanting and said where seen ("The duergar warrior
fades from sight."), and then takes its turn as ever; `World::unveiled` (from `buff.rs::ended`)
says "You can see the duergar warrior again." where the player sees the cell. **Striking**:
`World::at_the_unseen` (one line in `fight.rs::resolve`) puts the `[unseen]` `to_hit` of `data/rules/tuning.toml` (−4) on the
player's blow at a concealed creature, `World::glimpse` marks a hit, and `travel.rs::strike_at`
says "You strike at something." first. **Creature sight** (#1699): `unseen::invisible_to` is
the one test: a creature does not see an invisible actor (the player under the potion of the
unseen, an invisible duergar to the player's allies) unless it is `sees-invisible` or
`eyeless`; the shadowy hide from the player only. It is read by
`ai.rs::nearest_in_sight` (no one to look at), `surprise.rs::sees_now` (so unaware: a sneak attack
for the blow, not frightened by a war cry or intimidation), and the hearing check (`world/turn/hearing.rs`:
a noise of such an actor's is not seen, so it is checked and placed, and `ai.rs::noise_to_look_into`
looks into the cell it was placed on, in sight or not). **The heard square** (#2659,
`world/creatures/swing.rs`, whose module docs are the rules; `docs/design/stealth.md` §6):
`swing::unseen_by` (a hostile invisible to it or not noticed by it) is the one test of who a
creature does not see, sight aside. `ai.rs::go_look` asks `World::swing_at` first: beside the
heard cell (`Mind::noise`, walked to with reach 1) it attacks one it does not see there in
melee (`at_the_unseen` puts the `[unseen]` `to_hit` on a blow at the invisible), or, no one
there, swings at empty air (`Plan::Swing`, `World::swings_at_air`: a blow's price, a blow's noise,
"The kobold swings at empty air." where shown; `search_or_return` clears the square); beside
where it last saw them it strikes only at one there. `ai.rs::route` leaves the unseen out of its
obstacles, and `creature_steps` asks `World::bumps` before a step into an occupied cell: one
unseen there is bumped (`Stepped::Bumped`, the step's price, no move; both notice each other; its
`Mind::noise` is that cell and `last_seen` goes; "Something bumps into you." / "The kobold bumps
into something."). `ai.rs::decide` clears `last_seen` whenever it hears a noise to look into
(newest knowledge wins). Tests: `swing_tests.rs`, one rule each (§2's invisible chase was a measured comparison over 40
seeds and is gone, #2931). **The player's fading**: a duergar character's racial
Invisibility (`data/talents/duergar_invisibility.toml`, the `fade` effect with the monsters'
`cooldown`) resolves through the same `content::fading` (`Fading`, as `Invisible::Fades` holds)
and fades through the same `World::fade`; `unseen::fade_refused` is the one test of whether
either may (Invisible, the cooldown, a status that blocks casting; a creature also not while a
status `hides` it). The tests are `unseen_tests.rs`, `swing_tests.rs`, and `world/character/racial_magic_tests.rs`.

Factions and creature behavior:
`data/factions/` (`content/faction.rs`: `Factions`, symmetric hostility, `Stance`; optional,
without it everyone is neutral, but then no creature may name a faction; monsters fight only the
player but for the two story feuds, Seelie and wrathful fey against the Unseelie and demons
against devils, #612, the tribes' old feuds kept as comments; a level that wants a brawl gives
one side a faction of its own by a legend override, as the arena's rats are `arena_rats`) and per creature type
`faction`, `vision`, `sight`, `combat` (`melee`/`ranged`/`caster`/`dragon`), `range`, and the traits `opens-doors`,
`aquatic` (deep water is open to its steps and paths; `docs/dev/skills.md` "Deep water"), `lurker`
(unharmed, it waits where it stands for a hostile it sees to come beside it; `world/combat/lurk.rs`, one
branch on `ai.rs::fight`'s plan; the meenlock and the barrow spider),
`alignment` and `race` (`docs/dev/alignment.md`; read a creature's with `Actor::nature`, never the
type's) (`content/creature.rs`, checked in `content/load_creatures.rs`). No creature takes a side
by the player's race: hostile kobolds attack a kobold player as they would anyone, and good
creatures greet a drow coldly only when the player's alignment is Evil or worse, never for their
race (`WorldState::race_of` is the one lookup of the player's race, and no stance reads it). Its `traits` (`content/traits.rs`, "Traits" below) are plain singular
words for quests and rules (`trait:goblin`, `docs/dev/quests.md` "Creature traits"; the ones that
name a kind of creature, offered by Sworn foe and the banes, are `data/rules/foes.toml`'s,
`docs/dev/quests.md` "Kinds of creature"), never the
faction: **give every new creature** the kinds and roles listed in the README (an undead of the
`undead` faction must have `undead`: `content/traits_tests.rs`). Creature types live in `data/creatures/`,
one file per creature named by its id (`kobold.toml`; the field documentation is in its
`README.toml`), a table directory read in path order: see "Content directories" in
`docs/dev/content.md`. Stance comes from types:
`Content::stance(creature, creature)`, `World::stance(actor, actor)`, and for presentation only
`PerceptionView::stance(seen actor)` (look mode's "(hostile)"). Between the player and a creature,
the Beast-friend talent makes `animal` factions neutral until the player attacks one of the type
(`world/allies/beast_friend.rs::befriended`, read by `World::stance`, the AI's `nearest_hostile_in_sight`,
and `PerceptionView::stance`; `docs/dev/progression.md`). The AI is `world/creatures/ai.rs`
(look → fight → search the last seen spot → look into the newest unseen noise → back to the post →
patrol), paths `world/creatures/path.rs` (A*, fixed tie-breaks), and per-creature memory `Mind` on `Actor`
(saved, hashed; its `noticed` is the player's half of awareness, set by perception, not the AI:
docs/dev/surprise.md). Beside it, `Actor::noticed`, the actors it has noticed, filled at the look by
`notice::looks_at`'s check, the AI's one random draw (docs/dev/surprise.md "Noticing"). Creature sight is `sight.rs`: the player's rules computed per creature, only for
cells where hostiles stand (nearest first, line of sight only out to that distance, darkvision
before light); it must stay equal to the player's perception —
`light_tests::check_creature_sight` compares `sight::light` with the perceived light on every
visible cell in the light property tests (and under each weather in `weather_tests`). Both take
the sky from `WorldState::sky` (the weather's clouds included) and overworld sight from
`daylight::sight_under` (rain included). A creature's attack is `World::attack` (`docs/dev/combat.md`):
`Event::Attacked` (kept only when the player sees both ends), a noise (`noise::Act::Attack`), and
messages built in `World::perceive_events` (unseen ends are "something"). The app shows a lunge
(`ui/motion.rs`, `motion` switch), a shot glyph, and a creature's `on = "attack"` particle burst
(`ui/effects.rs`, `particles` switch); `Event::Died` has no effect of its own. What a dead
creature leaves is `fight.rs::creature_dies`: its gear, then its body's stock and its corpse, or a
statue (`statue.rs`), or, struck dead by a `crystal` spell (Soulglass), its colour's crystals in
place of both (`World::crystallise`, `docs/dev/enchanting.md` "Soulglass"). No creature
behavior may use randomness (combat rolls are the rules', from their keyed streams); tie-breaks
are by distance, direction order, and actor id.

Dragons and several natural attacks (#1099). **Data**: `Combat::Dragon` (`combat = "dragon"`) and `[creature.breath]`
(`content/breath.rs`: `BreathSpec` resolved in the creature loop by `BreathSpec::resolve` into
`CreatureDef::breath: Option<Breath>`, the damage type and the `breath` status's degrees,
`ceil(cooldown / eases)`; refused with an unknown type, without the status, or with a cooldown
the status cannot hold; `check_combat` refuses a breath on any type but a dragon (it would never
be read); a dragon without one has no breath to use;
`breath::check_effects` runs once effects are loaded: a burst effect; its optional `riders`,
`on_hit` entries resolved as a gaze's, #1138). Natural attacks are one
table or a list (`creature::NaturalAttacks`, its own `Deserialize`: a table or an array of
tables, so parse errors stay the field's): `CreatureDef::attack` is the first,
`CreatureDef::more_attacks` the rest, `CreatureDef::natural_attacks()` all in order. **Rules**:
`world/creatures/breath.rs` (`World::breathes_at`, one branch in `ai.rs::fight` after the summoning and
the throw, `Plan::Breathe(at)`; `World::creature_breathes`: the status, `noise::Act::Roar`, the
words, `World::cast_cone` in `spell.rs` (the one place a cone strikes, shared with Burning
hands; reuse it for any creature's cone), `say_spell`, `spell_type_lands`, then each rider by
`World::rider` on each target harmed and alive: the gorgon's stiffening); the cooldown is a
status in the actor's `effects`, saved as every status is. `world/combat/natural.rs`
(`World::more_natural_blows`, one line in `fight.rs::attack` after the second blow:
`Actor::more_natural_blows` gives each later attack's profile, built by `Actor::melee_with`;
each is `World::attack_with`, and its `Event::Attacked` gets `natural: Some(index)`, which
`perceive.rs` says with that attack's words). A natural attack's `on_hit` now rides on its
blow's profile (`Actor::melee_with` sets `Profile::on_hit` first, before the affixes'), so
`status.rs::on_hit_of` reads only throws. **Wiki**: `creature_attacks` lists a row per natural
attack, `creature_breaths` (`creature-breaths.md`, "Breath" in `creature-numbers.md`); the
roar in the hearing table. **Tests**: `world/creatures/breath_tests.rs`.
Adding a dragon: `combat = "dragon"`, a `[creature.breath]` of its element with a burst effect
of that element in `data/effects.toml`, `[[creature.attack]]`s, and the tag `dragon`.

Warning signs (#1133, design `docs/design/monster-dread.md` §9 channels 3 and 4). **Data**:
`leavings = ["statue", "web", "acid_pit", "torn_cloth"]` (`content/leaving.rs`: `Leaving`, each
laid as a fixed terrain or object, `Content::leaving`; the loader refuses a kind the content
lacks) and `first_sight = "A basilisk. Do not meet its eyes."` on a type. **Rules**: the
generator lays leavings (`mapgen/leavings.rs`, docs/dev/mapgen.md); `world/creatures/first_sight.rs`
(`World::first_sight`, the last line of `perceive.rs::perceive`) says a type's line (a line of
data, `creature:<id>.first_sight`, naming no role; docs/dev/localization.md) once a run
when one is first among the perception's actors, remembering the type's id in
`Progress::sighted` (saved). **Content**: every dread type has a `first_sight` and nothing else
does (`dread_roster_tests.rs`); statues on the basilisk, webs (which catch, docs/dev/webs.md) on the barrow and large spiders,
acid pits on the hezrou and ember beetle, torn cloth on the imp and nymph. **Dumps**: `truth`
`leavings web: (12, 5), ...` a line per kind; JSON `leavings` (`pos`, `kind`) the ones the player
sees or remembers (`PerceptionView::known_leavings`). **Wiki**: `creature_signs`
(`creature-signs.md`, "Warning signs" in `creature-numbers.md`). **Tests**:
`mapgen/leavings_tests.rs`, `world/creatures/first_sight_tests.rs`, `ui/look.rs`.

Rooted (#1294, design `docs/design/miscasts-review.md` §6.2: a miscast's gates). **Data**:
the trait `rooted` (a status's `form` may not name such a type: a load error). **Rules**: `world/creatures/rooted.rs`, one check
in each place that moves an actor: `World::rooted_plan` in `ai.rs::creature_turn` after the
fear and the hold (a `Step`, `Patrol`, or `Blink` is a `Wait`; it still strikes, shoots,
breathes, gazes, casts, and summons where it stands), `World::rooted_stride` in `stride.rs`
(a coarse turn is a stride's waits), `talk.rs::refusal` (it never gives way, as `budge =
"never"`: no swap), `weapon_active.rs::drive_back` (no knockback, shove, or spell's push;
`spell_type.rs::held_fast` is the trait or the Rooted status), `trap.rs::teleport_to` (no teleport of any kind:
a rod's says "The X holds fast."; a miscast's swap passes it by, and a rooted caster swaps with
no one), `stair_followers.rs::may_follow` (never a follower), and `ally.rs::follow_along` (a
rooted ally stays behind). **Dump**: the dev `actors` layer adds `; rooted`. **Tests**:
`world/creatures/rooted_tests.rs` (a fixture: a rooted thorn that never steps and strikes beside it, a
rooted gate that summons to its cap, a rooted shrub that never gives way, never driven or
teleported, never a stair follower beside a wolf that is).

Gazes and averted eyes (#1125, design
`docs/design/monster-dread.md` §5.1). **Data**: `[creature.gaze]` (`content/gaze.rs`:
`GazeSpec` resolved in the creature loop into `CreatureDef::gaze: Option<Gaze>`; `range` 1 to 8,
`chance` (default 100), `cooldown` 6 to 600 s (default 12, the `gaze` status's
`ceil(cooldown / eases)` degrees), `averted`, `glance` (only with `averted`, default 25), and
`riders`, `on_hit` entries resolved by `OnHitSpec::resolve`, a status or a drain only).
**Rules**: `world/creatures/gaze.rs` (`World::gazes_at`, one branch in `ai.rs::fight` after the summoning
and before the throw, `Plan::Gaze(target)`: in range, the cooldown off, the target with eyes
(not `eyeless`); `World::creature_gazes`: the cooldown status,
a `cast`'s price, then the eyes must meet: the player's by `Perception::sees_actors_at` on the
gazer's cell (the snapshot's sight, no disguise), a creature's by `World::sees_now`; unmet, the
player is told "You feel a cold stare on you."; met, one draw at `Gaze::chance_against` (below
100 only) and each rider by `World::rider` in `status.rs`, the one place a blow's riders fall
too). No noise. `world/creatures/avert.rs`: Averted is `Perception::averted` (a seen hostile whose gaze is
`averted`), derived in `Perception::compute`, never saved and out of the hash; read by
`World::averted_blow` in `fight.rs::resolve` (`[averted] to_hit` of `data/rules/tuning.toml`, −4), `World::averted_defence`
in `fight.rs::defence_of` (a positive Dodge halved), and `free_blow.rs::free_blows_of` (none at
all); `World::avert_news` notes it beginning and ending. Status bar "Averted"; dump header
`averted`, JSON `averted`; the cooldown shows among `actors`' effects. Nothing is `averted` until
D2's basilisk. **Tests**: `world/creatures/gaze_tests.rs`, and `content/gaze.rs`'s roster of the moved
riders (`MOVED`). Keep the rider generic: D2's stiffening is a status rider like any.
Bursts: vortices and death throes (the dread design `docs/design/monster-dread.md` §5.3, #1127).
**Data**: `[creature.burst]` (`content/burst.rs`: `BurstSpec` resolved in the creature loop into
`CreatureDef::burst: Option<CreatureBurst>`: `damage`, `damage_type`, `radius`, `when`
(`BurstWhen::Touches`, a vortex; `Dies`, death throes), `effect` (a burst effect, checked by
`burst::check_effects` once effects load), optional `noun`/`verb`, `rider` (the spell types'
rider form, `spell_type::rider`), `douses`, `gust`); `check_combat` refuses a `touches` burst on
a type with an `attack` or a `combat` other than melee (the burst is struck instead of every
melee blow, so the attack would never be). **Rules**: `world/creatures/creature_burst.rs`:
`ai.rs::creature_turn` sends every melee plan of a vortex (`World::bursts_on_touch`) to
`World::creature_bursts` (a melee attack's price; the burst, then `dies` with no killer);
`fight.rs::dies` calls `World::death_throes` after `creature_dies` (current level only; the
words held and joined to the news, so they follow the death line). `World::go_off` is the
burst: the words, the traps' `explosion` sound (`sound_at`), and
`spell.rs::cast_burst_reaching` with `Reach { spare: its type, full: true }` (no halving at the
edge; `cast_burst_at` is the same with the usual `Reach`), so the ruin, the spell type's cells,
and `spell_strikes` are the spells'; then the wave (`quench` on everyone on its cells,
`spell_type.rs::douse`), the gust (piles moved a cell outward), `say_spell`, and the riders by
their chance on those harmed (no `spell_type_lands`). A dead burster's blows are its own: it is
in `fallen`. **Wiki**: `creature_bursts` (`creature-bursts.md`, "Bursts" in
`creature-numbers.md`), the creatures table's "bursts beside you" / "bursts when it dies", the
attacks table's vortex row. **Tests**: `world/creatures/creature_burst_tests.rs`; the elementals' roster
test pins every line's burst and the earth line's throw.
Theft and the blink (docs/design/monster-dread.md §5.6, #1130). **Data**: `steals = { what,
hand, cooldown }` and `blinks = { range, cooldown }` on a type (`content/theft.rs`:
`StealsSpec` and `BlinksSpec`, resolved in the creature loop into `CreatureDef::steals:
Option<Steals>` and `CreatureDef::blinks: Option<Blinks>` with their cooldown statuses' degrees,
`theft` and `blink` in `data/status/`, a degree per 6 s; `what` is `small`, the classes of
`theft::SMALL`, or `any`). **Rules**: `world/creatures/snatch.rs` (`World::snatches_at`, a guard in `ai.rs::fight` before a cast: a thief
beside the player, its cooldown off, strikes in melee; `World::snatch`, one line in `fight.rs`
after `barbed`, so a thief cut down by barbs takes nothing): a melee hit on the
player that leaves them alive, the cooldown off, the player's own Steal contest
(`steal.rs::World::steal_contest_of`, #2582: the thief's Dexterity modifier, its `skills`'
Steal benefit, and its `steals.hand` against the player's Willpower modifier, four draws), then one stack of the loose
ones its `what` allows but a quest's object (`World::untakeable`, #2672), `index(n)` with two or more (the Steal ability's pick); the stack into
the thief's pack, the cooldown on it; it fights on, and its pack falls where it dies
(`fight.rs::dies`). With nothing to take, no cooldown. A thief that leaves nothing where it dies
(`fight::leaves_nothing`: risen or summoned) never steals, nor strikes to (#2672). `world/creatures/blink.rs` (`World::blinks_at`, a
guard in `ai.rs::fight`'s `close_in` on `Route::Wait | Route::Unreachable`, `Plan::Blink(at)`;
`World::creature_blinks`): a cell beside the target within `range` of the blinker and in its
line of sight that the teleport trap would land on (`trap.rs::may_land`), not shunned, drawn
with `index(n)` in row order; `teleport_to`, the cooldown, a step's price. The two draws come
after the AI decided, on its keyed stream. **Words**: "The pixie snatches 40 gold coins
from you!" ("Something" unseen); "The blink dog is suddenly beside you." where the player sees
it land, nothing unseen. **Wiki**: `creature_thieves` and `creature_blinks`
(`creature-thieves.md`, `creature-blinks.md`, "Thieves" and "Blinkers" in
`creature-numbers.md`). **Tests**: `world/skills/theft_tests.rs`. No talent (design §11).
Spinning (#1746): `spins = { chance, cooldown, most }`, `Plan::Spin(at)`; docs/dev/webs.md
"Spinning".
The disarming blow (#1166). **Data**: `disarms = { chance, difficulty }` on a type
(`CreatureSpec::disarms`, `CreatureDef::disarms: Option<Disarms>`, `content/creature.rs`).
**Rules**:
`world/combat/knock_away.rs` (`World::knock_away`, one line in `fight.rs` after `snatch`): a melee hit
on the player that leaves them alive, a weapon in the first hand slot; one `chance` draw, then
the open cells beside the player in row order (`is_walkable`, not `swim`, not a closed door, no
actor; none: nothing more drawn), then the Dexterity check (`check::check`, two draws) with
`knock_away::hold` (Dexterity modifier and talent checks, a tenth of the weapon's skill value (`[knock_away] skill_per`), the grip:
`[knock_away]`'s `two_handed` or `shield` (`data/rules/tuning.toml`), or the `OneWeapon` style's value over `skill_per`), then `index(n)` for the cell
with two or more. A cursed weapon (`bound`) stays. The stack leaves the pack (`after_removal`)
onto the cell's pile. No noise of its own (the fight's is heard).
**Words**: "The ultroloth knocks your long sword from your hand!", "It lands beside you.".
**Wiki**: `creature_disarmers` (`creature-disarmers.md`, "Disarmers" in `creature-tricks.md`).
**Tests**: `world/combat/knock_away_tests.rs` (the roster pinned there). No talent (a gimmick).

Casters (#1102). **Data**: `spells = [...]` on a
`combat = "caster"` type (`CreatureSpec::spells`, resolved in the creature loop by
`content/creature_spells.rs::resolve` into `CreatureDef::spells: Vec<SpellId>`, in preference
order; spells load before creatures). Refused: a caster without a list, a list on any other
type (never read), an unknown id, and a spell no creature casts (`creature_spells::castable`:
zones, corpses, the open sky, pushes, charms, ground- or tag-bound hexes, heals not by touch,
summons, cleansings, utilities). A caster's `mana` is its pool (summoners' summons share it).
Its harmful area spells (`creature_spells::harms_an_area`: a damage spell of `area` resolution,
or with `arcs`) share a cooldown (#1795): `area_cooldown` seconds (default
`DEFAULT_AREA_COOLDOWN`, 18), resolved for every type with spells into `CreatureDef::area_cooldown`
(the `area_spell` status's degrees through `theft::cooldown`; refused on a type without spells).
**Rules**: `world/creatures/creature_cast.rs`: `World::creature_spell` (one branch in `ai.rs::fight`
after the breath, `Plan::Cast { spell, on }`; a ray or bolt needs `clear_shot`, a `seeking` one only
no wall: `reaches`), `World::spell_reach_at` (how far the AI closes
in; `None` sends it to a launcher or to melee: never idle; both pass over an area spell while
its cooldown status is on, `affords`), `World::creature_casts` (mana
through `World::spend_mana`, an area spell's cooldown status, a spell's noise, the words, then by kind: a buff or a hex through
`World::afflict`, a heal, or harm through the shared `cast_burst_at`, `cast_bolt`, `cast_cone`,
and `cast.rs::cast_single`, which now takes its caster's id, then `spell_type_spreads` and
`spell_lands`, the by-kind part split out as `World::creature_spell_does`), then its Spellcraft check and perhaps a miscast (`World::after_cast`, #1271, docs/dev/spells.md "Miscasts": its own Spellcraft and Intelligence; the player told by the entry's `seen` line when they see it). `Cast::by_creature` settles reach, roll, and degrees at the creature's stats
(`Pay::Creature`: nothing paid there, nothing practised);
`World::creature_aim` adds the level's quarter to an `attack` spell's to-hit. Spell reflection
(`reflect.rs`) turns a caster's rays and bolts back at it. **Wiki**: `creature_spells`
(`creature-spells.md`, "Spells" in `creature-numbers.md`). **Tests**:
`world/creatures/creature_cast_tests.rs`, the silent vault's in `silent_tests.rs`. Adding a caster:
`combat = "caster"`, a `range`, `spells` (up to level 10 only level-1 harm and level ≤ 3 hexes,
heals, and buffs, and `rarity = "very_rare"`), and `mana` for a
handful of its main spell. Its gear obeys the spell components (#2827, the review of
`docs/design/spell-components.md` §11): it leaves a free hand (a staff, or one weapon and
nothing else; `World::affords` would otherwise skip every gestured spell), and armour in it is
worn with that armour's skill in `weapon_skills` at the duergar rule, 10 × (1 + level / 7,
rounded down): the drow priestesses' and the duergar priest's `heavy_armour` (chain mail), the
hobgoblin warcaster's `light_armour` (studded leather). The deathless king's iron helm (3 %) is
left without one.

Natural Protection by body and level (#563, `docs/design/combat-progression.md` §8, #2584): data
only. Every type's `natural.protection` is the body's at its level, the hide's `body` (`none`,
`hide`, the default, `bony`, `armoured`; `content::BodyKind`) picking the rule, whose numbers are
`data/rules/tuning.toml` `[body]` (`content::BodyRules`): none 0, hide (L − 10) ÷ 8, bony L ÷ 6,
armoured L ÷ 4 + 1. A companion's grade reads the same rule (`docs/dev/companion.md`); the hide's
`name` is words only. The shipped types were written to the rule, but for the hand-tuned, the
peoples (who wear their Protection: 0), armed types (gear that may roll a piece with Protection
or armour: 0), the hags who cast (half a hide's), and the living trolls (a floor of 2); no test
holds them to it (#1205: the data author decides). The hand-tuned are not listed here: the wiki's
`creature-body-exceptions.md` is generated from the data (`xtask/src/wiki/bodies.rs`, #2635),
every type off its rule but the animated objects and, at 0, the armed types and the people
(`grades = false`: the keepers wear `data/shops.toml`'s kit), so it cannot drift. Animated objects (tag `animated`) keep their own table, which their generator
computes. A new creature type: give it the hide its body asks at its level, and its `body`.

Incorporeal creatures (#381): the data is the trait `incorporeal` and a creature type's
`wall_defence` (a load error without the trait). The rules are `world/creatures/incorporeal.rs`:
`LevelState::phaseable` (solid terrain, neither walkable nor transparent, off the level's edge:
walls, rock, closed doors), `World::in_wall`, `World::wall_defence` (read by
`World::defence_of`: the Wall category, `combat::Category::Wall`), and `World::landing` (where
a dying creature's things fall: `creature_dies` moves the dead actor's cell there before its
pile and corpse). The hooks, one each: `ai.rs::route` (a solid cell costs `1 + WALL` and may be
a goal), `ai.rs::creature_steps` (through a solid cell, a closed door left shut; `tread` and
`step_onto_trap` spare it as `weightless`, and an unstable room warps it as it does a flyer), `travel.rs::player_moves` (a seen hostile inside a solid cell is struck at,
`World::strike_at`), and `shoot.rs` (a missile reaching an opaque cell attacks whoever stands
inside it). Sight is unchanged: the player's perception already sees a wall cell (and so an
actor in it) by its lit face or darkvision; `sight::sees` sees opaque cells only within
darkvision. The message for a miss the wall turned is `fight::attack_message`'s `Category::Wall`
arm. The example type is `stone_haunt` (placed by no level). Tests:
`world/creatures/incorporeal_tests.rs`, `shoot_tests::a_shade_in_a_wall_is_shot_there_...`,
`spawn_tests::an_incorporeal_creature_is_never_placed_inside_a_wall`.

Flying (#3450, the owner: flyers "skip ice and traps, and any other features that kinda rely on
being in contact with floor/water"): the trait `airborne`, which implies `weightless` and
`web-proof`; each rule asks inside itself, never at its callers, so the player's moves, a
creature's steps, and a swap all go through it ("Traits" below lists every site). Left alone:
door and chest traps (sprung by hand), clouds (foul air, smoke, darkness), a spell's or a
breath's fire, and the brink terrains (lava, open air, a river or lake on the map), which stay
closed. `bone_wyvern` walks (the owner). Tests: `world/creatures/weightless_tests.rs`, one rule
each, on a fixture flyer, a ghost, and their walking twin.

Danger levels and spawning (#326): the data is `content/danger.rs`
(`DangerRule`, `Spawning`, `level_weight`, `weight` and `draw`, the field parsing shared by
`data/dungeons.toml` and level files), reached through `Content::spawning(level id)` (a hand-made level's own, else
its branch's at the depth; `None`: danger 0). The rules are `world/creatures/spawn.rs`: `World::danger`
(computed, never stored; `World::danger_at` a cell's, by the id of the place it is in,
`World::place_at`: every rule that reads a danger or an item level asks by the cell it acts at,
`docs/dev/overworld.md` "Chunks"), `ChunkRecord::spawner` (boxed, #3299; the next attempt's time, the stream
`spawn/<level id>`, `Rng::spawn`, and `walkable`, the place's walkable cells the cap is counted
by: counted once when the level is made, `Spawner::count`, and kept as terrain changes by
`LevelState::put_terrain`, never scanned at an attempt; a burial's cells leave it as it was, as
the state hash sees the level unburied; made with a level that has a danger rule, else absent), `spawn_tick` (one call at the end of `run_turn`: every attempt due on the
current level), `arrive_spawner` (one line in `travel`: frozen floors), `attempt` (the cap by `World::stance` against the record's count, the chance, the draw, the
cell out of a freshly computed `Perception`'s sight and `[spawn] away` cells off (`data/rules/tuning.toml`), the route by
`mapgen::out_and_back`, then `travel::make_creature`, the one way a creature is made from a
`CreatureSpawn`), and the dev `spawn` action. A spawn bumps `World::spawned`, so a rest perceives
after that turn. Uniques are remembered in `Progress::uniques` by type id, in `make_creature`
(however one came: a spawn, a population, a level file). A spawn sets `rolls_gear`, so
`make_creature` rolls its gear from `gear/<actor id>`. The initial population of a generated
floor is `mapgen/population.rs` (`populate`, one call in `mapgen::generate_for` after
`place_loot` and before `gear::arm`; stream `population/<level id>`, `Rng::population`): the
count by walkable cells, the draw by `danger::draw`, a cell from the free plain-floor cells in
row order (`swap_remove` of a drawn index), a route by `out_and_back`. Whom a level is made for
is `mapgen::Visit` (the finder, its items' and its purses' fields, the player's level for a scaled danger, the uniques met;
`travel::level_template` builds it; `generate_with` is `generate_for` with only those two).
A vault's monster pools (#958, `content/monster_pool.rs`): `populate` draws them first, group by
group, from `Rng::vault_monsters` with the same `content.candidates` and `danger::draw`
(`MonsterPool::Level`: the floor's population and generic list; `MonsterPool::Tags`: the tag's
types of the floor's campaign as both lists, so a stray stays in the tribe and an out-of-depth
draw reaches deeper in it). Each draw is placed with the pool's `status`, walks its `route` if it
has one (a walk is drawn either way, so the stream is the same), and the first placed takes its
`carry` (`gear::arm` puts rolled gear first and keeps what a spawn was given after it). A
generated level holds its vaults' pools in `LevelTemplate::monsters` until they are drawn, so
`connect::validate` sees a pool's key; `population::leave_unborne` then lays a `carry` no draw
took on the pool's first cell. Their cells stand in `LevelTemplate::outside_cap`, which
`travel::instantiate_level` turns into `Spawner::outside` (actor ids): `World::hostiles_here`
leaves those out, so the spawner's cap and the dumps' `population 2/6` do not count them. Without
this a floor laid down full would see nothing come until as many had died as the vault holds, and
an avoided vault would stop the floor's respawning for good; a teeming den's sleepers, by contrast,
do count. Tests: `mapgen/vault_monsters_tests.rs`,
`world::creatures::spawn_tests::a_vault_s_monster_pool_is_not_counted_against_the_cap`,
`beside_a_vault_s_crowd_the_floor_fills_to_its_cap`.
Rarity (#373): `content/creature_rarity.rs` parses `data/creature_rarities.toml` (tiers in file
order, each a `factor` in percent of a common type's weight, 1 to 1000; `common` required, the
only tier without the file); `CreatureDef::rarity` is an index into `Content::creature_rarities`
(a type's `rarity`, default `common`; an unknown tier is a load error). A draw's candidates are
`danger::Candidate`s `(type, levels, factor, dread)`, built by `Content::candidates` (the run's met
uniques left out) for `World::draw_spawn` and `mapgen::population::populate`, and
`danger::weight(level, factor, danger)` is `level_weight × factor`.
Strays and exploding out-of-depth draws (#375): `danger::draw(rng, own, generic, danger, odds)`
rolls, in order, the stray chance (`odds.stray`: the pick goes to `generic`), the out-of-depth
chance, and each further step (`danger::deeper`: `D + 1`, then `odds.deeper` % again and again
one more, with no cap since #1711, the loop ending at danger `u8::MAX` so it stays bounded), then one `below(total)` per pick that finds something
(`danger::pick`): at the deeper danger the chosen pool, else the generic list (the own folk all
too weak), then at `D` the chosen pool, else the own folk. `danger::Odds` is
`Spawning::odds`: each of `stray`, `above_danger`, `deeper` as a branch or level
gives it, else `data/dungeons.toml`'s `[defaults]` (`danger::DefaultsFile`, read into
`Content::draw_odds` before the levels; a `danger` without it is a load error, and `[defaults]`
in any other dungeons file is refused). The generic creature list is derived
(the owner, 2026-10-27: anything the campaign knows may come, the exploding out-of-depth draw
bringing even the deepest to a first floor at astronomical odds): `Content::fill_generic`
(after `load_dungeons`) gives every `Spawning::generic` the union of the populations of the
areas with a danger of its campaign and of no campaign, uniques left out (and a portal branch's
or a tower's population: the Pit's folk and a tower's household stay at home), and, unless the area's
`Spawning::pool` is `danger::StrayPool::Populations` (`stray_pool = "populations"`: the guild's
four lairs, whose folk are the design's table), every type of its campaign or of none that
`Content::may_stray`: hostile to the player (`Content::stance` with `player`), no unique, no
animated object (`CreatureDef::animated`: those come by family through the populations that
name them), and not marked `stray = false` (`CreatureDef::stray`, default true, for a type only
placed by hand or by its own rules; no shipped type uses it yet). So a roster type in no
population is met as a stray, and people, keepers, hand-placed guardians, and quest creatures
(neutral or unique) never stray. Tests: `content::tests::the_generic_list_is_every_hostile_type_without_uniques_or_people`,
`a_lair_draws_its_strays_from_the_populations_only`,
`a_first_floor_draw_gone_far_above_danger_brings_a_type_of_no_population`, and
`world::creatures::spawn_tests::strays_come_from_every_hostile_type_but_those_kept_out`; `populate` builds the generic candidates once a floor, the own ones per creature (a
unique leaves them). Hand-placed creatures (level legends, vaults,
scenario people, shopkeepers) are never drawn, whatever their tier.
Neutral animals (#1195; the owner: "it's a game about killing stuff, not Dwarf Fortress"):
`Odds::neutral` (`neutral`, percent 0 to 100, `[defaults]`'s, overridable by a branch or a
hand-made level; 100 without the field) scales the rarity factor of every candidate not hostile
to the player by its data stance (`Content::stance` with `player`; the `wildlife` faction and
anything else neutral by default; never Beast-friend's empathy, which is the player's, not the
type's) in `Content::draw_candidates`, at least 1 unless 0 %. The floor's population
(`mapgen/population.rs`, the count's draws) and the spawner (`world/creatures/spawn.rs::draw_spawn`) draw
by it; the count is unchanged, so the freed weight goes to the hostile types. Untouched, as
places that mean what they draw: a vault's monster pools, teeming dens (a beast den's
`swarm.factions` is animals by design), hoards' guardians (hostile anyway), outcomes' summons,
and overworld encounters (wildlife belongs outdoors). Tests:
`mapgen::neutral_share_tests` (the share over every branch floor and many seeds; the ignored
`print_neutral_shares` prints the per-branch table), `content::danger::tests` (the bounds).
Dread (docs/design/monster-dread.md §8, #1124): `CreatureDef::dread` (`dread = true`, default
false) marks the types to dread, flagged for every type §6 sorts as dread (the gimmicks come in
later slices); a rarity tier is still the type's own. `danger::draw` rolls first, when
`Odds::dread_one_in` is above 0, one `below(dread_one_in)`: 0 makes the draw among the dread
candidates alone (`danger::Among::Dread(true)`, a filter inside `pick`, no allocation), anything
else among the rest; the same stray and out-of-depth draw is then made, and if it finds nothing,
again among the other side. `Odds::without_dread` (`dread_one_in` 0, never in data) rolls nothing
and reads no flag: a vault's monster pool (`mapgen/population.rs`). A den's warren or tribe starts
from a non-dread type drawn without the roll (`mapgen/den.rs::Theme::roll`). The odds of a draw on
a level are `Content::draw_odds_at(id)`: its spawning rules' odds with a branch depth's own
`dread_one_in` (`DungeonDef::dread_one_in`: an endless branch's `content/dread.rs::DreadCurve` at
the floor's rising danger, never its depth, else its plan's, `LevelPlan::spawning`'s odds: its row's over the template's
over `[defaults]`); the
spawner, the population (`mapgen::generate_for` patches the `Spawning` it hands `populate` and
`den::fill`), hoards' guardians, and outcomes' summons read it; an encounter's draw takes its
branch's odds. Tests: `content::danger::tests` (the roll, the fallbacks, determinism),
`content::dungeon::tests::a_depths_dread_one_in_wins_over_the_branchs_over_the_defaults`,
`an_endless_branch_reads_its_dread_curve_at_the_true_depth`, `content::dread::tests`,
`content::dread_roster_tests` (no unique dread, a first-sight line exactly when dread), and
`world::creatures::spawn_tests::a_dread_draw_brings_the_dread_kind` (and the other side, the
spawn stream rigged for its first draw),
`draw_odds_take_the_most_specific_dread_one_in`.
Splitting and dying into (docs/design/monster-dread.md §5.5, #1129): `CreatureDef::splits` (`content::Splits`: damage types, `least`) and `dies_into`
(`content::DiesInto`: pool, count, spread), resolved in `Content::load_splits`
(`content/split.rs`, after `load_summons`). The rules are `world/creatures/split.rs`: `World::split`, one
line in `fight.rs::resolve` after a blow that left the target alive; `World::dies_into`, one
line in `fight.rs::dies` before `creature_dies` (its line is said after the death's break
lines); `World::offspring_share` in `dies` for the credit; `Actor::split_from` (`Split::Half`,
`Split::Corpse`; saved). Look mode's ", writhing" is the UI's
(`ui/look.rs`). Tests: `world/creatures/split_tests.rs`, `ui::look::tests::what_lives_in_a_wormhost_shows_writhing`.
Where the rosters are met (#531): the showcase's Depths has a danger (its depth) but draws nobody (its patrol of rats, bats,
and kobolds only; there is no general candidate pool). In the Ascmearc a type of level 17 or less
(level 11 or less in Fennmynster, whose danger runs 3 to 10) is placed in a population where it
fits (Fennmynster 3–10, Fyrdelf 5–16, #534); every other hostile type comes only as a stray
(Strays, above). Each tribe's placements are in its file below.
`cargo xtask bench-turns` has a `delf` row: a fixture 120×60 cave branch of danger 8 at full
population (`xtask/src/bench.rs`); its night's rest is held to the 500 ms budget thanks to coarse
turns.

Who is on a level (#1507): `WorldState::actors` is `Actors` (`world/turn/actors.rs`), the run's
actors by id (every level the run visited keeps its own; only Grundlēas forgets them) with an
index of the ids on each level, and on a chunked level on each chunk (#3072; `docs/dev/overworld.md`
"Chunks"). The actors themselves are a sparse set (`actors/store.rs`, #3262): ids are dense
and never reused, so `index` maps an id to its actor's place in the packed `living` by one
index, `ids` maps a place back to its id, and a removal swaps the last actor into the gap and
leaves only the id's 4-byte `index` entry behind. `get`, `get_mut`, and `contains_key` are two
indexes; every walk (`values`, `keys`, `iter`, `values_mut`, `retain`, the save, the hash) goes
through `index`, in id order, and the save is a map by id, the bytes a `BTreeMap` of them wrote.
`index` is derived, built on load. An actor keeps no text of its own (#3271): its `level`, `npc`, and
`home` are interned ids (`ident.rs`'s `Ident`: one pointer to the text's one copy, ordered,
printed, and saved as the text), and its `key` is `ActorKey` (`world/turn/actor_key.rs`): the
player's, or the parts of a made key (level, cell, second, counter), printed and saved as the
key's text, so draw labels, saves, and hashes hold the bytes a `String` gave. The 28 fields almost
every actor leaves empty (a form, allies, factions and alignments set by a level, diseases and stat
damage, resources, talents and boons, talk, the uniques' counters, ...) sit in one `Rare` block
behind `Actor::rare` (`world/turn/actor_rare.rs`, #3271): `None` while all are empty, so a creature
is 416 bytes, not 992 (computed: 360 for the rest, and the 56-byte `Mind`), and 376 with the bulk fields below packed (424 with its derived numbers stored, #3400: "Derived numbers"). The mind (where it last
saw a foe, a noise, its post) stays inline: a fight reads and writes it for every creature in it
each turn, and behind the pointer it cost the delf benchmark about 1.5 % a turn (measured on Linux, #3341).
`frozen_at` stays inline too: nearly every creature of a stored square holds one. The bulk fields
are packed (#3354), each saving as before: a `GameTime` keeps one second unused, so an
`Option<GameTime>` is 8 bytes; a patrol route (`world/turn/patrol.rs`) of up to 21 steps is three
bits a step in one word beside its length and next step (16 bytes, no allocation; longer routes
from level data are boxed); `Equipment` is one boxed list of slots and positions (empty, no
allocation, for a creature that wears nothing); and an `ActorKey` keeps the second and the
counter in one word (24 bytes). `rare()` reads
them (the empty block when there is none); `rare_mut()` writes them, making the block on the first
write and dropping it when a write leaves every field empty, so no actor holds an empty block (a
debug assertion after every action checks it); `rare_held_mut()` changes a field already set in
place. A hot write that may write an empty value checks first, so it makes no block (a step's
gathering, Plant's count, a spent shield). Saves are unchanged: `world/turn/actor_save.rs` writes
every field in the order the fields had inline, so a save and a state hash hold the same bytes.
Reading is `get` and the walks; `insert`, `remove`, `retain`, `set_level` (the one way
an actor's level changes: `travel`, `cross_to`), `set_pos` (the one way an actor moves: every
step, swap, teleport, and arrival), `set_ally`, and `set_npc` keep the index; `get_mut` and
`values_mut` must not change `level`, `pos`, `ally`, or `npc` (a debug assertion after every
action checks the index). `Actors::named(npc)` finds a named character by its npc id
(`docs/dev/npcs.md`, #3254). `Actors::on_level(level)` gives a level's actors in id order, the order of the whole
map filtered, so a scan moved to it decides the same. The scans a creature makes every turn
use it (`actor_at`, sight's hostiles, routes and clear shots, strides, the scheduler, free
blows on stepping, holds, hearers, the light cache, the rest's disturbers); the rarer ones read
it through focus too (#3097; `docs/dev/overworld.md` "Actors by chunk, and focus"), and only an
id or identity link reads the whole map (`Actors::values`); what is seen or lights reads the
loaded chunks' (`WorldState::loaded`, #3096). The index is derived: the saved map is unchanged, and the index is built
on load. `bench-turns` measures it with `l-1` (the deepest floor of a 40-floor cave branch,
fresh) and `long` (the same floor after visiting the other 39, about 3,000 actors in the run).

Coarse turns while the player rests (#349): `world/turn/stride.rs`,
one call at the top of `World::creature_turn` (`coarse_turn` → `Coarse::Strode(price)` returns at
once, `Slow` multiplies the usual action's price by `STRIDE`, `Usual` is the usual turn). `away`
(the player rests, a local level, no dialogue, and not hostile to the player within its sight
radius, nor its mind's `last_seen`/`noise`), `idle` (calm, nothing heard worth a look, no
statuses, able to move, no hostile within its sight radius; returns the hostiles within its
sight plus a stride), `stride_path` (up to `STRIDE` = 20 route steps onto plain cells: walkable,
no door, ice, trap, actor, or shunned cell, not a cell the player's last perception saw creatures
on, not within its step noise's reach of the player, none within its sight of a hostile; prices
and step noise cached per terrain), and a stride's one `make_step_noise` at its end. An idle
creature whose next route cell is taken waits `STRIDE` waits; one whose first step is not plain
takes its turn as usual. Outside a rest nothing here runs. Tests: `world/turn/stride_tests.rs` (pace
kept, busy ones slowed, turn by turn near the player, replays, the rest's sight equals a
perception's); the rest-versus-waiting tests in `time_tests`, `cost_tests`, `hearing_tests`, and
`talk_tests` still hold (their creatures cross into view or earshot turn by turn), and
`speed_tests::resting_accounts_for_fast_creatures` compares a rest with resting turn by turn. Tests: `world/creatures/spawn_tests.rs` (the property test of the
design's §9.6, the population of a generated floor and that nothing else moves, uniques in a
population, a spawn's gear stream, frozen floors, the talents, determinism),
`content/danger.rs` (rules, counts, weights, draws, a rare type drawn less often, out-of-depth
draws by rarity), `content/creature_rarity.rs` (the tier file and its refusals), and
`content::tests::every_drawn_creature_has_a_rarity` (shipped content).

Creature gear (#328): the data is `content/gear.rs` (`GearLineSpec`
as written, kept on `CreatureDef::gear_spec` until objects load, then `Content::load_gear`
resolves `CreatureDef::gear`: the racial weapon's line first, `Keep` defaults by the slot an
object fits; what fits no slot as kept is carried, `Pack::equip`).
The rolls are `gear.rs`: `gear::roll(content, rng, creature, item_level) -> kit::Pack` (the
kit's `Pack::put`/`equip`, `loot::make_unfinished` of the gear row for a magic piece, `variant::draw` with
`Source::Gear { level, faction }` (the type's level and faction: a faction's `gear`
favourites, `data/factions/`, #1191, `docs/dev/objects.md` "Materials and variants") for a
plain one, the burden guard against `burden::limit` of the
type's stats and size). Who rolls is `CreatureSpawn::rolls_gear` (true for a legend or vault
entry without `carry`/`wield`/`wear`, `Canvas::add_patrol`, the local areas' deer; false for a
keeper): a generated level clears it in `gear::arm` (stream `gear/<level id>`, after
`place_loot`, in both `mapgen::generate_with` and `mapgen::local::generate`), and
`world/levels/travel.rs::placed_gear` rolls the rest as `instantiate_level` places them (stream
`gear/<actor id>`). The danger levels' paths set `rolls_gear`: the initial population of a
generated floor (rolled by `gear::arm` after it) and a spawn in play (rolled by
`make_creature`). What falls is unidentified (Scavenger, which told it, was cut by #816). Tests: `world/items/gear_tests.rs`; the mapgen
snapshots print each spawn's gear.

Gear condition (#1193): right after `gear::roll` in `gear::equip` (gear's last steps, written
once for `gear::arm` and `placed_gear`, #1494), `gear/condition.rs::apply` draws each piece's state ([`Worked`], the
smith's: damaged with `by` for its word, or one to three improvements, each an attempt) from its
own stream, `condition/<key>` with the gear stream's key, so the gear's draws and the rest of the
level do not move. One draw below 1000 per piece against the creature's tribe's odds
(`data/gear_condition.toml`, `content/gear_condition.rs`: `[default]`, `[[tribe]]` by creature
tag, first match in file order), then one per improvement for its aspect. Only single pieces of
arms or armour an anvil or knife could work (`magic::worked::arms`, aspects), never protected ones
(`magic::worked::protected`, with every object any quest may ask for, fixed or rolled: gear is made
before a quest is given; `Content::quest_objects`, gathered once at load, #3367). The kind is by the main part's material group (`[kinds]`, metal: rust
and acid): the one the material withstands least, never one at 100; else `ItemHarm::Work`
("damaged"). `World::loot_of` (a death's extra drop) is treasure, not gear, and takes no
condition. What a body leaves of crafting stock is the drops by tag (`data/drops/`; docs/dev/objects.md "Material drops"). Tribes chosen: undead (95 % damaged), duergar, hobgoblin, drow, devil (disciplined:
8–10 % damaged, Fine 10–15 %), kobold, goblin, orc, troll (scavengers: 45–55 % damaged); the
rest the default (30 %, Fine 4 %, Marvellous 0.8 %, Masterwork 0.2 %). Tests:
`gear/condition_tests.rs`.

## Traits

A trait (#3651, design `docs/design/creature-traits.md`) is one declared yes-or-no fact about what
a creature is: a file of `data/traits/` (`id`, the wiki's `means`, `implies`; its `README.toml`).
`content/traits.rs` loads the registry (`Traits`), closes the implications once, and refuses a
duplicate id, an unknown or circular `implies`, more than 256, and a rule's trait with no file.
A `TraitId` is a place in a `TraitSet` (four words): the traits the rules name (`Trait`, an enum
whose discriminant is the place) first, the rest in path order; places are never saved or
hashed. **Every word data names is checked against the registry** (`Content::declared`): a
creature's `traits` and `lacks` (a `lacks` must refuse an implied trait), a `grants`, a quest's
`trait:` target, and the lists keyed by trait (`crystals.toml` `tags`, hunger's `by_tag`, piety's
`kills.tags`, `immune_tags`, `only_tags`, drops' files, banes, `foes.toml`, `laws.toml`, gear
condition's tribes, parley, template `needs`, sound and particle selectors).

**Two questions.** A rule about an actor in play asks its effective set: `World::has_trait(id,
t)` or `Actor::is(t)` (`Actor::is_named` for a data word): the body type's set
(`CreatureDef::traits`), the `grants` of its statuses and worn uniques, and its talents' `trait`
effects (`MovementMods::traits`), stored in `Derived` and made again by the same guard as the
numbers below. A rule about a type (a kill counted, a corpse, a drop, an offering, a roster, a
pool) asks `Content::kind_has(type, t)` (`kind_is` for a data word); `Content::kinds_with` and
`kinds_in` (a campaign's) list a trait's types. `slotted`, `body_refuses`, and `shed_unfitting`
ask the body's type for `sapient`. The snapshot holds no trait: `SeenActor::is` asks the type an
actor is shown as (a breathless reflection never `breathing`), for the sound map and the breath
particles.

**What stands on the ground is asked one way.** What weight does asks `weightless` (the
airborne and the incorporeal); what being in something does asks `airborne`:

| Rule | Site | Asks |
|---|---|---|
| a floor trap springs (an unstable room's warp still takes everyone) | `trap.rs::step_onto_trap` | `weightless` |
| ice gives, slick footing | `ice.rs::tread`, `zone.rs::zone_trips` | `weightless` |
| a drive stops at a trap or ice | `weapon_active.rs::stops_at` | `weightless` |
| snow: the print and the surcharge | `snow.rs::tread_snow`, `schedule.rs::priced_step` | `weightless` |
| the terrain's share of a step's sound | `noise.rs::plain_noise` | `weightless` |
| a drive stops at deep water; water quenches; a shock drops into the water | `stops_at`, `ice.rs::after_tread`, `ice.rs::shock` | `airborne` |
| the terrain's step price, wading | `schedule.rs::priced_step` | `airborne`; free for `wades-free`, in deep water for `aquatic` |
| fire and rime on the ground | `zone.rs` (`zone_burns`, `zone_fouls`), `fire.rs` (`fire_burns`, `fireproof`) | `airborne` |
| deep water opens | `swim.rs::opens_to`, `travel.rs::player_moves` | `aquatic` or `airborne` |
| water conducts | `spell_arc.rs` | `airborne` |
| ice never gives or shatters under it | `ice.rs` (`tread`, `shock`), `swim.rs` | `water-walker` |
| a web catches | `web.rs::catchable` | `web-proof` |

Three rules reach only the player and ask nothing yet, since no source grants the player
`weightless` or `airborne`; the PR that first does adds the question: `collapse.rs::collapse_step`
(`weightless`), `disease.rs::wade` (`airborne`), and `swim.rs` `swimming`, `swim_check`,
`dive_in` (`airborne`).

The other traits' readers: `rooted` ("Rooted" above), `incorporeal` (`incorporeal.rs`),
`opens-doors` (`ai.rs`), `shadowy`, `invisible`, `sees-invisible`, `scent-hunter` (`unseen.rs`),
`eyeless` and `mindless` ("Minds and eyes"), `no-vitals` (`ambush.rs`, `fight.rs`), `lifeless`
(`spell_rule.rs`: Sense the quick, a leech), `undead` (`heal_harm.rs`, `grade.rs`), `fiend`
(`shrive.rs`), `unholy` (`classes/smite.rs`), `mimic` (`mimic.rs`), `lurker` (`lurk.rs`),
`tameable` (`tame.rs`), `no-corpse` and `everlasting` (`fight.rs`, `drops.rs`). Tests:
`content/traits_tests.rs` (the load checks, the closure and `lacks`, every built-in trait borne,
granted, or implied), `world/creatures/weightless_tests.rs`. Wiki: `creature-traits.md`
(`creatures::creature_traits`, `granted_traits`) and the kinds on `quests.md`
(`creature_kinds`).

## Derived numbers

An actor's speed, effective stats, maximum hit points and mana, and effective traits (#3400,
`world/turn/actor_derived.rs`) are plain fields (`Actor::derived`), read by `speed()`,
`effective_stats()`, `max_hp()`, and `max_mana()`: the scheduler, every check, and every second
of a rest read them, and each was worked out afresh on every read. What they are made from is
locked: inline, `Inputs` (creature, inventory, stats, `hp_base`, `mana_base`, skills, effects,
grade), and in the rare block `RareInputs` (form, stat damage, ally, satiation, talents). An
actor derefs to its `Inputs` and its `Rare` to its `RareInputs`, so reads are plain field reads;
writes go only through `Actor::edit(content)` (and `World::edit_player`, `World::edit_actor`),
whose guard (`Edit`) gives `&mut` access to them (`rare()`, `rare_held()`, `ally()`, `kept()`,
`companion()`, `satiation()`) and makes the numbers again as it drops. The talent methods
(`take_talent`, `forget_talent`, `resum_talents`) and `Actors::set_ally` go through it too. A
statement-long `actor.edit(&content).effects.add(...)` makes them once; several changes share one
guard. A reader holding the guard cannot read the actor, so no rule reads a stale number.
Hunger's hot path (`World::digest` at every time step, `World::burn_exertion`) changes satiation through
`Actor::change_satiation` instead, which makes the numbers again only when the change moves the
actor across Weak, all they read of hunger (#3445).

The numbers are never saved, hashed, or compared (`Derived`'s equality is always true); an actor
made or read back is rebuilt (`Actor::rebuild`: its inventory summed and weighed, its talents
summed, its numbers made), in `World::from_state` and `World::assemble`, and by anything that
deserializes actors outside a world (`xtask`'s wiki and balance rigs). In debug builds
`World::check_derived` (before each action) and `World::apply` (after it) check that every
actor's numbers, worn sum, weight, and talent sum equal fresh ones (`Actor::derived_afresh`).
Only `world/turn` may change a locked value without making the numbers again (`Locked::unlock`:
a thaw's shift, which moves only moments). `is_whole` reads the stored maxima (#3444).

## Minds and eyes

The traits `mindless` and `eyeless` (#2580; "Traits" above). `undead`, `construct`, `animated`,
and `vermin` imply `mindless`; the undead that think (casters, vampires, the spirits that are
persons, the dead lords and knights) say `lacks = ["mindless"]`. Readers of
the mind: the fear rule (`World::fearless`, `world/health/fear.rs`: every source of fear), `intimidate.rs`'s refusal, `feint.rs::feint_rider`, `charm.rs::uncharmable` (beside a risen
berserk). Readers of the eyes: `gaze.rs`, `spell_rule.rs::sees_flash` (Flare's
`only_sighted`), `unseen.rs::invisible_to`. Vitals (`no-vitals`, `docs/dev/surprise.md`)
are criticals and sneak attacks only. A creature's `sneak` (`CreatureDef::sneak`, default 0) adds to its sneak
multiplier (`ambush.rs::sneak_multiplier`); the wiki's `creature_surprise` (Stealth, Spot, Lurks, the sneak step) and `surprise::sneak_sources` list it. Wiki: `creature_minds` (`creature-minds.md`, "Minds and
eyes" in `creature-bodies.md`). Tests: `intimidate_tests.rs`,
`gaze_tests.rs`.

## Variance by role

The variance pass (#1134, `docs/design/monster-dread.md` §7.2) spread a level's monsters by
role on #1097's `to_hit = L/4`. The shipped types were written to these rules; since #1205 no
test holds the data to them (the data author decides):
- **to-hit** of the natural attack: a striker (quick, assassin) `L/4 + L/8` (at most the data's
  20), a brute, shambler, or caster `L/4 − L/8`, everyone else `L/4`, each part rounded down. An
  armed type (a wielded weapon in its gear, the racial weapon too) keeps `L/4`: its spread is
  the gear's and the weapon skill's. **Armed types aim by their weapon skill values, never a flat to-hit**
  (#1169): the weapon's
  skill (and Duelist, for a one-handed weapon fought with no shield in the gear) is raised to
  the least value (a step of 10) whose to-hit reaches `L/4` (a caster, a type with spells,
  `L/4 − L/8`), no value past what a trained warrior of the level holds (20 at level
  1, 70 at 15–22, 100 from 42); a heavy weapon (great blades, axes, polearms: their values give
  damage first) may stay below and holds the most the cap gives. A new armed type takes its
  values by the same rule.
- **threat and crit** of the natural attack: a striker `threat = 19` (crit ×2), a brute
  `threat = 24`, `crit = 3`, everyone else the defaults (22, ×2). The mean of the dice is the
  rosters' as before.
- **hit points**: the role factor on `base_hp = 2.5 × L × factor` runs **0.5** (quick, small,
  caster) to **2.0** (brute; the giants and ogres too), the shambler 1.5, the spirit 0.6, the
  standard 1.0 (archer 0.9, officer 1.1), ±35 % kept; the brutes stand in its top part (every one at 1.25 to 1.35 of its formula, the
  dread brutes at the top, so the probe's slowest tenth reaches twice the median). The
  mimics' `hp_factor` is the brute's.
- **the starters** (#1200, `content/starter.rs`): a type of level 1 to 5 has
  `starter::hp_percent` of its formula's hit points (40 % at level 1, 55, 70, 80, 90 % at 5),
  Toughness and `base_hp` alike: the generated families' `Numbers::of` cut both, and each
  hand-written file states its cut numbers (Toughness at most 20 × the share). Their riders were
  written rare and mild: at most 1 % at level 1, 3 % at 2 and 3, 4 % at 4, 5 % at 5, one degree,
  no drain; a rider that defines its creature (the spiders' and the centipede's venom, the
  leech's latch and bleeding) up to 12 % from level 2. No poison at level 1.
- **speed** (every faction but the beasts, the people, the player, and the layer keepers;
  uniques and the generated families left out): the bulk between
  800 and 1250 by the tribe's temperament (each tribe file names it), the dread at 600 or 700
  (the slow and awful) or 1400 and up (the quick dread), no tribe with every type at 1000, and a
  people's rank-and-file (the orcs', hobgoblins', drow's, and duergar's standards and archers)
  at 950 to 1050.

## Creature waves

The campaign's creature waves (docs/design/campaign.md §10.1; #333 the barrow wave, #334 the fen
wave, #335 the delf wave): content only, on the fields above. A wave adds
- one file per type: the common ones in `data/creatures/` (shared), the campaign's own people and
  bosses in `campaigns/<id>/data/creatures/` (numbered after the shared block, only that
  campaign's files may name them; `docs/dev/campaign.md`), the Ascmearc's in
  `campaigns/ascmearc/data/creatures/`. Each file starts with a comment naming its wave; `xp` follows
  `5 × level + 10`; a humanoid has `racial_weapon` with a value in its skill and `[[creature.gear]]`
  lines (a second weapon of another skill wants a value there too, so it benefits);
- its factions in `data/factions/`, inserted by group (after the kobolds), never at the end.
  Four test fixtures write their own neutral factions file over the shipped one
  (`world/{equip,magic,object,read}_tests.rs`): every shipped faction id must be listed there
  too, or the shipped types naming it fail to load;
- its rows in `world/creatures/bestiary_tests.rs`'s `WAVES` (the type and its owning campaign), and its
  stances in that file's faction test.

**`hostile_to_all`** (`content/faction.rs`): a faction with it (`berserk`, Rouse the dead's,
`docs/dev/allies.md` "The risen") fills its row, column, and own diagonal of the hostility matrix
(a `hostile` list beside it adds nothing). So `World::stance` of an actor and itself is `Neutral` by id
(`stance_between`), and `Factions::has_enemies` counts a faction's own quarrels only: being on the
berserk's list makes no one a fighter (`disturbs_rest`, hearing, `stride.rs`, the wiki's `fights`).
`fixture_factions.rs` strips the line with the other grudges, so a fixture's berserk are at peace;
the fixtures that write their own `data/factions/` have no such faction, which is why the
spell's `berserk_faction` is read at the cast (none: it rises serving) and checked on the shipped
data by a test rather than at load.

**`hostile_to_others`** (`content/faction.rs`, beside `hostile_to_all`): a faction with it
(`loosed`, what a miscast lets through: the fiends the gates call, #1293,
`docs/design/miscasts-review.md` §6.1) fills its row and column of the hostility matrix **but not
its own diagonal**: the loosed are neutral to each other and hostile to every other faction, the
player's, the demons', and the berserk included, but a `friendly_to_all` one (the gates). `FactionDef::hates_everyone` is either flag:
`has_enemies` and the wiki's table treat the two alike (being on the loosed's list is no quarrel
of one's own), and the wiki's row says "everyone but its own". `fixture_factions.rs` strips the
line as it strips the berserk's (every `hostile…` line), so a fixture's loosed are at peace. No
creature type names the faction: the gates' summonings name it (`[creature.summon] faction`); a
test checks the shipped matrix (`faction.rs`,
`the_shipped_loosed_are_hostile_to_every_other_faction_but_the_gates`).

**`friendly_to_all`** (`content/faction.rs`, #1316): a faction with it (`gates`, the miscast's
gates, `docs/dev/creatures/gates.md`) is neutral to every faction but those its own `hostile`
lists (the player's) and those that list it: the `hostile_to_all` and `hostile_to_others` rows
pass it by (`Factions::resolve`), so the berserk and the loosed are at peace with it too. It goes
with neither of those flags (a load error). So no monster takes a gate for a target, while the
player's side (allies take the player's faction, and an ally's target is its master's stance,
`docs/dev/allies.md`) fights it, the companion's own pick, its nose, and Sic 'em alike; a blast
hurts it as any creature in it. Tests: `faction.rs` (`friendly_to_all_keeps_its_own_quarrels_alone`),
`content/gate_roster_tests.rs` (the shipped gates at peace with every faction but the player's),
`world/levels/gate_tests.rs`, `world/allies/sic_tests.rs` (the companion goes for a rift on its own and set on it).
