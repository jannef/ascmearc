# Surprise

Developer notes for working on this part of Ascmearc; the rules it implements are in
spec/10-combat.md ("Sneak attacks", "Surprise"), the designs in
`docs/design/surprise-and-sneak-attacks.md` (its slices: #681 S1, then #682–#688, all landed)
and `docs/design/thief.md` (the multiplier, #2653).
Keep it current with the code, as CLAUDE.md says.

## Modules and data

- `assets/data/surprise.toml`, `content/surprise.rs`: `SurpriseRules` (`[surprise]`'s `status`,
  `difficulty`, `memory_turns`, `no_vitals`; `[sneak]`'s `multiplier`, `no_vitals_less`,
  `missile_reach`; `notice`), `Content::surprise()`. `[notice]` is `NoticeRules` (`None` with
  `enabled = false`: nobody hides), with the two pure terms the wiki reads too:
  `distance(cells, beacon)` and `light(brightness, threshold, beacon)`. Optional: without it
  nobody is surprised, nothing is a sneak attack, no Defence is stripped, and the player is never
  unaware (fixtures). Load
  checks (well-formedness only, #1205): the status exists; each `no_vitals` tag has the tag
  form (`tag::check`). `Content::has_vitals(creature)` (#682) is the
  one reader of what has no vitals: incorporeal, `vitals = false` (`CreatureDef::vitals`,
  default true), an animated object, or a `no_vitals` tag (Anatomist, which found vitals in
  some, was cut in #787); everything has vitals without the file. `Content::vitals_less(creature)`
  is `no_vitals_less` for what has none, else 0: `combat::Target::vitals_less`.
  Vitals lower the critical and sneak multipliers only: a mind (fear, feints, charms) and eyes (gazes,
  flashes, invisibility) are their own facts (#2580; `docs/dev/creatures.md` "Minds and eyes").
- `assets/data/skills/`: `initiative` (after Heal; `initiative`, `surprise_ease`; marks on
  `surprise`), on the classes' lines. A sneak attack needs no skill; Dexterity's `sneak_attack`
  use (`stats.toml`) marks on one that hits.
- `assets/data/status/`: `surprised` (after Light-footed; `per_action`, `max = 1`, `refresh`,
  `cost = 150`, `seen = "surprised"`, its `start` and `end` lines).
- `world/combat/surprise.rs`, every rule of it:
  - `World::unaware(id, other)` (moved from `ambush.rs` with `sees_now`): the one definition,
    both ways round. A creature: asleep or disguised, else `sees_now` false, whatever it hunts
    (#2656; `creature_unaware`, a free function of the state, content, and light
    masks, so `Perception::compute` asks it too: Stalker's eye, #687, the ranger's class
    ability at level 2 since #788). `World::sees_now(id, other)` is the rules of sight
    (`sight_reaches`, `World::sight_reaches`) and `notice::knows` (noticed, or not hostile);
    every rule that asks whether a creature sees someone asks it. The player
    (`player_unaware`): the attacker is not among `perception().actors()` and its
    `Mind::noticed` is `None` or more than `memory_turns` turns before `WorldState::turn`;
    never without the rules.
  - `World::mark_noticed`: called from `perceive` right after `Perception::compute`, sets
    `noticed = Some(turn)` on each creature in view. Never from `from_state` (a loaded save's
    perception is recomputed without writing state). Before it sets `noticed`, a creature in view that the player had not noticed within `memory_turns` and that is `unaware` of the player marks Spot once (`Use::Sight`).
  - `World::startle(target, by, events)`: the one place anyone is surprised. A sleeper or a
    disguised mimic: `afflict(surprised)` with no check and no word. Else the initiative check
    (`check::check`: Dexterity modifier + `talents.check(Dexterity)` + `initiative_bonus` + the
    Initiative skill's `initiative` against `difficulty` + `World::craft(by)`, the attacker's
    talents' `surprise_difficulty`); failed, `afflict(surprised, 1,
    by)`. The player's check marks `Use::Surprise`. Made against an attacker, it ends with
    Hair trigger (`World::hair_trigger`, `free_blow.rs`, #687): `Cue::Startled`'s blow if the
    target holds `startled_blow` and the attacker is a hostile beside it; `startle` returns
    whether the attacker still stands, and `resolve` and `spell_attack` stop when it does not.
    `caught_by` startles only a target that had not noticed the attacker (`World::has_noticed`;
    a sleeper and a disguised mimic always): one that had and only lost sight of it is struck
    unaware with no check (the design's §7.2, until the thief design retires the check). When the player is the one
    caught, the attacker's `noticed` becomes the turn (the second place it is set; never on
    load). The messages (below).
  - `World::off_guard(id)`: whether the actor suffers a status with `flat_footed = true` in
    data (`StatusDef::flat_footed`, `Effects::flat_footed`; Surprised and Stunned, the ascetic's
    Stunning strike, #848). Every flat-footed hook reads this field, never the id `surprised`:
    the Defence strip, the free blows, and `sneaks`.
  - `World::flat_footed(target, unaware, struck)`: `Target::without([Dexterity, Dodge])` when
    unaware (with the rules) or `off_guard`.
  - `World::surprised(id)`, and `World::status_cost(id, status)`: a status's `cost` percent as
    its sufferer pays it; Surprised's extra eased by `StealthMods::surprise_ease` (Cool head) and
    the Initiative skill's `surprise_ease`, together capped at all of it, every other status's
    as its data says.
- `world/combat/notice.rs`, noticing (#2656; the design `docs/design/stealth.md` §4): the
  check every actor makes for every other, per pair. `Actor::noticed` (`BTreeMap<String, u64>`:
  the keys of the actors it noticed, the turn it last saw each; saved, left out while empty) and
  `Actor::waited` (its last action a wait: set by `World::apply` for the player, `Spent::Search`
  and `Spent::Rest` still, any other action that took time not; by `ai.rs::creature_turn` for a
  creature, `Plan::Wait`). `rules` (`[notice]`), `hostile` (faction stance, Beast friend, Parley:
  the look's test), `knows`, `looks_at` (the creature's look, from `ai.rs::nearest_in_sight`, a
  `Look`: unseen, seen, or missed; noticed already, the entry's turn is refreshed; not hostile,
  seen with no check; else `check::check` of Willpower + Spot's `spot` against `base` +
  `passive`, one keyed draw `notice/<watcher>/<hider>`), `passive` (Dexterity + Stealth's `hide`
  (`Effect::Hide`) + `NoticeRules::distance` (Chebyshev) + `NoticeRules::light` of
  `sight::light_but` (the cell's light without the hider's own sources,
  `light::carried_by`) − the strongest `beacon` of `LightCache::carried` (a preset's own, else
  `[notice] beacon`) + `busy` (another entry seen within `busy_turns`) + `still` (`waited`)),
  `forget` (at each look: lapsed entries, `memory_turns`, and keys not on the level go),
  `World::has_noticed`, `World::attack_noticed` (from `fight.rs::resolve` and
  `cast.rs::spell_attack`: the target notices the attacker, and every hostile creature whose
  sight reaches it), `World::set_waited`. The player's own look and set are the next slice's
  (#2657): here the player is a hider only.
- `world/combat/ambush.rs`, the sneak attack: `World::sneaks(attacker, target, unaware,
  missile)` (unaware or `off_guard`: Surprised, Stunned; a missile within `missile_reach` +
  `sneak_reach`, Chebyshev; never without the rules; no draw, vitals not asked),
  `sneak_multiplier(id, skill)` (`[sneak] multiplier` + the talents' `sneak_step` + the
  creature type's `sneak` + the attack's weapon skill's `Benefit::sneak` at its rank as
  `Actor::benefit` reads it (`weapon_skills.toml`'s `sneak`: daggers at 3 and 8, short blades at
  6; a thrown dagger's skill is Thrown), saturating, no cap; 1 without the rules), `sneak_profile` (sets `Profile::sneak` and Master thief's
  `sneak_threat`, never raising a threat an exploit lowered), `ambushed` (after the strike, no
  draw: a hit builds `Build::SneakAttack`, a marked pool only on the attacker's mark,
  `mark.rs::builds_on`; the player's `Use::SneakAttack`, Dexterity, training stream),
  `has_vitals`, `no_vital_spot_for` (a sure critical that `vitals_less` brings to ×1) and
  `no_vital_spot` (Vital strike's and an exploit's "It has no vital spot.", a `news` line after
  the blow's). The multi-attack sequence: `open_sequence` / `close_sequence` around
  `fight.rs::attack` (melee) and `player_attacks`, `sequence_unaware` / `hold_sequence` in
  `resolve` (`World::sequence`, not saved): the first blow asks `unaware` and holds it, the later
  blows (the off hand, a bash, a flurry, grown hands, more natural attacks) take it and do not
  `startle` again.
- `world/classes/thief.rs`, the thief's actives and passive on surprise (#684): Lurk (`lurking` in
  `status/`, after Surprised: `per_action`, `max = 1`, `refresh`, "You wait in ambush.",
  no `end`), Vanishing act (`sneak_kill_status`); Exploit (`Technique::sneak`) is
  `world/classes/openings.rs`'s (`docs/dev/openings.md`). The hooks are
  the rows marked #684 below.
- `world/combat/lurk.rs`, lurking (#686): `World::lurker_waits` turns the step of `ai.rs::fight`'s plan
  into a wait for a type with `lurks = true` (`CreatureDef::lurks`) while its hit points are at
  their maximum; an attack (a blow beside it, a shot or cast from where it stands) and a summons
  stand. No draws. The creatures that sneak-attack are data: `skills` (`sneak_attack`,
  `initiative`, `spot`) on eight types, read through the same `Actor::skill_effect` as the
  player's (the roster notes: `docs/dev/creatures/drow.md`, `fey.md`, `undead.md`,
  `campaign-waves.md`).
- `combat::strike_with`: a confirmed critical's multiplier and `Profile::sneak` each less
  `Target::vitals_less`, never below 1, multiplied: the damage is rolled that many times, the soak
  once. A threat is confirmed whatever the target; `Strike::Hit { critical }` only when the
  critical's multiplier stays above 1.
- `combat::Target::without(categories)`: the strip of positive Defence bonuses, shared with
  False lead (`weapon_active.rs::misled`).

- `xtask/src/wiki/surprise.rs`, the player wiki's tables (#688; `wiki/src/sneak-attacks.md`,
  under Combat): `surprise-rules.md` (`difficulty`, `multiplier`, `no_vitals_less`,
  `missile_reach` with Long reach, `memory_turns`, `[notice] memory_turns`, Surprised's `cost`,
  Lurking), `sneak-sources.md` (everyone's multiplier, each weapon skill's steps by rank, each
  talent's `sneak_step`, and each creature's `sneak`),
  `surprise-ladders.md` (Initiative's and Stealth's hide benefits by value through
  `Benefit::at`, and what the Surprised action costs after the ease, as `World::status_cost`
  prices it),
  `surprise-check.md` (`check::ways` by edge and craft), `surprise-vitals.md` (every type
  `Content::has_vitals` refuses, and why). The page
  also includes `creature-initiative.md` and `creature-surprise.md` (`creatures.rs`: Initiative,
  then Spot, Lurks, and the creatures' `sneak`); `skill-uses.md` "Being noticed" includes
  `noticing.md` (`skills.rs`: the terms, the distance and light by number, and the per-look odds
  by `check::ways`), and `light.md` `light-beacons.md` (`sight.rs`).

## The hooks (one line each)

| Where | What |
|---|---|
| `fight.rs::resolve` | `unaware` asked of every attack with a profile (no draw), once a multi-attack (`sequence_unaware`, `hold_sequence`; later blows `startle` no one); `sneaks` (`ambush.rs`) decides on unaware **or flat-footed** (`off_guard`: Surprised, Stunned) and a missile within reach; `startle` before the mimic is found out and before the strike's draws; `sneak_profile` (the multiplier with the attack's `skills.skill`, Master thief's threat) and `flat_footed` before the strike; `ambushed` after |
| `fight.rs::attack` (melee), `player_attacks` | `open_sequence` before the first blow, `close_sequence` after the last of the action's (before the free blows of its end) |
| `fight.rs::target_of`, `Actor::target` | `vitals_less` from `Content::vitals_less` |
| `cast.rs::spell_attack` | a spell that rolls to hit (an own cast, a scroll's, a wand's, a reflected one), exactly as a shot: `unaware`, `sneaks` (a missile unless a touch), `startle`, `flat_footed`, `sneak_profile` (no weapon skill: no step) before its roll; `ambushed` after |
| `fight.rs::resolve`, `cast.rs::spell_attack` | `sneak_trigger` (`ambush.rs`) after `resolve_triggers` (`spell_practised`): a sneak attack that hit, anyone's, fires the `sneak_attack` weapon abilities of the attack's skills (#685; docs/dev/weapon-abilities.md) |
| `weapon_active.rs::active_blow`, `openings.rs::exploit` | `no_vital_spot_for` before, `no_vital_spot` after a sure critical's blow (or an exploit's) |
| `trap.rs::step_onto_trap` | a hidden trap (any trap for a creature, an unknown one for the player) that sprang (`World::sprung` moved) `startle`s its victim, after the trap's own draws; nobody beside |
| `free_blow.rs::free_blows_of` | flat-footed (`off_guard`: Surprised, Stunned): no riposte, opportunist, gatekeeper (its own attack's cleave, flurry, and second blow stay) |
| `weapon_ability.rs::approached` | a flat-footed keeper fires no Point-blank shot |
| `schedule.rs::burdened` | `Effects::slow_with(price, status_cost)`: the dear action |
| `weapon_ability.rs::spend_actions` | a `per_action` status that ends pushes `Event::Status { began: false }` (its `end` line: "You recover your wits.", Staggered's and Pinned's too) |
| `fight.rs::resolve` (#684) | `lurked` (a lurk's blow on a creature not hunting the player is unaware: `startle`, flat-footed, dice) and `sneak_taken` (an exploit passes `sneaks` as unaware: dice only; its ladder's dice after them, `openings.rs::exploited`); `vanishing_act` on a sneak attack's blow that kills |
| the player's chosen attacks (#1461): `fight.rs::player_attacks`, `player_blow_with`, `player_kicks`, `bash`; `weapon_active.rs::rush`, `sweep` (the aimed one); `shoot.rs::fire`, `throw`, `weapon_active.rs::active_shot`, `volley.rs` (`choose_at_cell`); `cast.rs::cast_single` (the player's spell that rolls to hit) | `choose_mark` (`mark.rs`) before the attack: the mark rule, so its sneak attack builds in the new mark's pool (docs/dev/openings.md) |
| `free_blow.rs::strike_free`, `weapon_ability.rs` (a free shot) (#1461) | `free_blow_at` (`mark.rs`): sets a mark when none stands, never moves one |
| `free_blow.rs::free_blows_of`, `step_up` (#684) | Lurking switches the gatekeeper's blow on; `lie_in_wait` flags the player's blow from a lurk (`Technique::lurk`, cleared after) |
| `perceive.rs::perceive` | `mark_noticed` |
| `perception/actors.rs::seen` (#687) | `SeenActor::unaware` from `creature_unaware` for each creature in view, only with `sees_unaware` (Stalker's eye); false for all otherwise |
| `ui/look.rs`, `ui/glyphs.rs` (#687) | "unaware of you" after the seen statuses; the unaware mark (`unaware_tint`, `unaware_mix`; docs/dev/rendering.md) |
| `free_blow.rs::startled` (#687) | Hair trigger's blow (`Cue::Startled`, `Free::Startled`: noisy, out of turn, so held into the news) |
| `dump/actors.rs` | the `actors` layer: `unaware of player` / `aware`, `noticed turn N`; JSON seen actors' `unaware` (Stalker's eye only) |
| `ai.rs::decide` (#686) | `lurker_waits` (`lurk.rs`) on the plan `fight` returns for a hostile in sight |
| `dump/actors.rs` (#686) | the `actors` layer: `lurks` after the awareness of a lurking type |

Overworld encounters (#804; `docs/dev/encounters.md`) use both doors: a party the player lies in
wait for is placed with nothing noticed and one action behind; a party that fights or meets the
player has noticed them (`Actor::noticed`); an ambushed player is `startle`d once by the party's
lead, every member already `noticed`.

Noticing's hooks (#2656): `ai.rs::nearest_in_sight` calls `notice::forget` and then
`notice::looks_at` for every candidate (not only up to the first seen), and trains Stealth's
`sneak` use (`Use::Sneak`) when the player stayed unnoticed; `ai.rs::noise_to_look_into` looks
into a noise from where a hostile it has not noticed stands; `surprise.rs::sees_now` reads
`notice::knows`; `fight.rs::resolve` and `cast.rs::spell_attack` call `attack_noticed` after
`caught_by`; `World::apply` and `ai.rs::creature_turn` set `waited`; `dump/actors.rs` says
`noticed <key> turn N, ...` and `still`. Being hurt reveals no one.

## Messages

Told after the fact, never the roll. The player's attack that rolls to hit says how it found
its target in its own line (#1211): `World::caught_by` (`surprise.rs`, called by
`fight.rs::resolve` and `cast.rs::spell_attack` in place of a bare `startle`) decides an
`action::Caught` for the player's attacks only: `Asleep` (asleep before the check), `Unaware` (the
attack was unaware and left it newly Surprised: the check failed, or a mimic in disguise),
else `OffGuard(status)` (the first flat-footed status it suffers, Surprised or Stunned), else
none. It rides on `Event::Attacked::caught` (a spell's set by `surprise::mark_caught` after
`spell_strikes` pushed the event). The three places the player's attacks are said
(`fight.rs::player_strikes`, `shoot.rs::player_looses`, `read.rs::say_spell`) name the target
by `surprise::caught_word` before its name (`End::caught`), only when it is seen (`End::Seen`): "the sleeping kobold", "the
unsuspecting kobold", "the stunned kobold" (the status's `seen` word); the death line keeps the
plain name. A sleeper the attack wakes is told so after that line ("You hit the sleeping
goblin. The goblin wakes up."): `caught_by` keeps it in `World::sleeper_struck` (not saved),
and `den.rs::wake` puts its line in the news for it. A check made: "The kobold whirls to face you." (said at once, before the blow's
line) and the blow adds nothing (one telling). Creatures' attacks are never marked: the player
caught is told by the status's own line.
The player caught: "You are taken by surprise!" (the status's `start`, through `Event::Status`,
so after a trap's line and before a creature's attack line); made: "You keep your wits about
you." (`say` for an attack, before its line; `news` for a trap, after its line). Look mode shows
"surprised" (`seen`); the status bar shows Surprised.

An unseen creature (`world/creatures/unseen.rs`: invisible, or shadowy in the dim) is never in the
player's perception, so `Mind::noticed` is never set for it: its blow finds the player unaware
as any unnoticed creature's does. A blow the player lands on one shows it for the turn
(`Mind::glimpsed`), and it is noticed then. The other way round, a creature's eyes miss an
invisible player (`unseen::invisible_to`, in `sees_now`), so a creature that has not been
hunting them is unaware of them and their blow may surprise it.

## Invariants

- One definition of unaware, one place anyone is surprised, one place the dear action is priced.
- The check is two keyed draws, only when an attack finds its target unaware or a hidden trap
  springs on someone awake; `unaware`, `flat_footed`, and the free-blow and cost hooks draw
  nothing, so a fight in plain sight draws as before (`no_draws_while_nothing_is_unaware`).
- `Mind::noticed` is the player's half of awareness on the creature: saved and hashed (left out
  while `None`; `Mind::is_empty` decides the actor's `mind` is left out, `Mind::is_calm` ignores
  it). A replay whose player sees a creature hashes differently from main from that step; one
  whose first attack finds a creature unaware also draws two more.
- An unseen attacker surprises the player with its first blow only (integrator, #693): `startle`
  sets the attacker's `noticed` to the turn whatever the check gave, so its next blows find them
  aware until `memory_turns` pass. Only the player's side: a creature struck by someone it does
  not see notices them (`attack_noticed`) but stays unaware while it cannot see them, so each of
  an unseen thief's shots is a sneak attack on it, flat-footed, and only the first makes it check
  its initiative (`caught_by`).

- `SeenActor::unaware` is computed, never stored, and only for a player with Stalker's eye: the
  UI never asks the world (`stalkers_eye_tells_who_is_unaware_and_nothing_leaks_without_it`).
- Hair trigger draws only as the blow it is, after the check's two draws and before the
  attack's; one per surprise because the check notices the attacker.

- One place anyone notices by the check: `notice::looks_at`, one keyed draw for each hostile a
  creature's sight reaches and it has not noticed, at each of its looks. `Actor::noticed` and
  `Actor::waited` are saved and hashed (left out while empty and false).

## Tests

`world/combat/surprise_tests.rs` (both ways round, memory, the check's outcomes and draws, sleepers and
mimics, the messages, flat-footed, free blows, the dear action and Cool head, Wary, traps and
bystanders, the hash test, saves and replays, Hair trigger's blow, its one per surprise and the
attacker it fells, Stalker's eye's gate); `world/combat/ambush_tests.rs` (×2 for anyone with
Protection once, crit × sneak and no clamp, the steps, no vitals one less, flat-footed, Stunned
and not Staggered, a creature on the stunned player, the sequence and both hands, the reach and
Long reach, Surprised as the second door, the marks, the spell path, Initiative in the check);
`world/combat/vitals_tests.rs` (what has none, the critical one less, still sneak-attacked and
surprised); `world/classes/class_rogue_tests.rs`
(`a_ranger_gains_stalkers_eye_at_level_two`); `weapon_active_tests` (Vital strike's line);
`combat.rs` (each multiplier one less without vitals, crit × sneak rolls, the soak once); `content/surprise.rs` (parse and refusals, optional file,
`[notice]` off, the terms); `world/combat/notice_tests.rs` (the design's two examples exactly, no
automatic results, each term of the passive, per pair and creature against creature, the not
hostile, forgetting, being hurt and attacks, the unseen blow and its skipped check, Stalker's eye,
training, no draws without the rules, saves and replays); `ui/look.rs` (`stalkers_eye_tells_a_creature_unaware_of_you`),
`ui/glyphs.rs` (the tint at both ends of the breath and under reduced effects);
the screen snapshot `status-surprised`; `xtask/src/wiki/surprise.rs` (the tables read the data).

## Hashes that move (#2656)

Every run: a creature's first look at each hostile it could see draws the noticing check, and
`Actor::noticed` and `Actor::waited` are saved and hashed. A creature that fails the check does
not see the hider that look; one hunting a hider it has lost sight of strikes and is struck
unaware.

## Hashes that move (#2653)

Every sneak attack now rolls its damage the multiplier times (more draws on its stream), a threat
on a thing without vitals draws its confirmation, and a thief's or drow's creation rolls one
skill fewer (Sneak attack left the class and the race). Replays with a sneak attack, a blow at a
thing without vitals, a thief, or a drow hash differently from the step it shows.

## Hashes that move (#682)

A run with a thief, ranger, ascetic, bard, warrior, or berserker (their new class skills move the
later skill rolls of creation) or a drow (its optional roll) starts with other skills; a thief
holds Openings from level 1; a thief's surprises are 2 harder to shrug off and a trained
character's dear action is eased; a threat on a thing without vitals draws one fewer (no
confirmation), and a sure critical on one is a plain hit. Replays of such runs hash differently
from the step it shows.
