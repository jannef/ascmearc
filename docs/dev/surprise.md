# Surprise

Developer notes for working on this part of Ascmearc; the rules it implements are in
spec/10-combat.md ("Sneak attacks", "Surprise"), the designs in
`docs/design/surprise-and-sneak-attacks.md` (its slices: #681 S1, then #682–#688, all landed)
and `docs/design/thief.md` (the multiplier, #2653; the initiative check and Surprised retired,
#2650).
Keep it current with the code, as CLAUDE.md says.

## Modules and data

- `assets/data/surprise.toml`, `content/surprise.rs`: `SurpriseRules` (`[surprise]`'s
  `no_vitals`; `[sneak]`'s `multiplier`, `no_vitals_less`, `missile_reach`;
  `notice`), `Content::surprise()`. `[notice]` is `NoticeRules` (`None` with `enabled = false`:
  nobody hides), with the two pure terms the wiki reads too: `distance(cells, beacon)` and
  `light(brightness, threshold, beacon)`. Optional: without it nothing is a sneak attack, no
  Defence is stripped for being unaware, and the player is never unaware (fixtures). Load checks
  (well-formedness only, #1205): each `no_vitals` tag has the tag form (`tag::check`).
  `Content::has_vitals(creature)` (#682) is the
  one reader of what has no vitals: incorporeal, `vitals = false` (`CreatureDef::vitals`,
  default true), an animated object, or a `no_vitals` tag (Anatomist, which found vitals in
  some, was cut in #787); everything has vitals without the file. `Content::vitals_less(creature)`
  is `no_vitals_less` for what has none, else 0: `combat::Target::vitals_less`.
  Vitals lower the critical and sneak multipliers only: a mind (fear, feints, charms) and eyes (gazes,
  flashes, invisibility) are their own facts (#2580; `docs/dev/creatures.md` "Minds and eyes").
- No skill and no status of its own (#2650 retired the Initiative skill, Surprised, Wary, Cool
  head, and Hair trigger). A sneak attack needs no skill; Dexterity's `sneak_attack` use
  (`stats.toml`) marks on one that hits.
- `world/combat/surprise.rs`, every rule of it:
  - `World::unaware(id, other)` (moved from `ambush.rs` with `sees_now`): the one definition,
    both ways round. A creature: asleep or disguised, else `sees_now` false, whatever it hunts
    (#2656; `creature_unaware`, a free function of the state, content, and light
    masks, so `Perception::compute` asks it too: Stalker's eye, #687, the ranger's class
    ability at level 2 since #788). `World::sees_now(id, other)` is the rules of sight
    (`sight_reaches`, `World::sight_reaches`) and `notice::knows` (noticed, or not hostile);
    every rule that asks whether a creature sees someone asks it. The player
    (`player_unaware`, #2657): exactly when the player's own `Actor::noticed` lacks the
    creature (`notice::knows`); never without the rules.
  - `World::caught_by(attacker, target, unaware)`: the one place an attack that found its
    target unaware makes it aware (`aware_of`, "then aware", the thief design §2): no check, no
    draw, no status. The player struck: nothing here; `notice.rs::attack_noticed`, called right
    after, puts the attacker in their set (and tells its blow as unseen that turn). A creature
    struck: `Mind::last_seen` becomes the
    attacker's cell (and `Mind::post` its own, if unset), so it hunts the attacker; it notices
    the attacker by `notice.rs::attack_noticed`, called right after. One that had noticed the
    attacker and only lost sight of it is struck unaware all the same (the stealth design's
    §7.2), with no check either. It also decides the words (below).
  - `World::off_guard(id)`: whether the actor suffers a status with `flat_footed = true` in
    data (`StatusDef::flat_footed`, `Effects::flat_footed`; Stunned, the ascetic's
    Stunning strike, #848). Every flat-footed hook reads this field, never an id:
    the Defence strip, the free blows, and `sneaks`.
  - `World::flat_footed(target, unaware, struck)`: `Target::without([Dexterity, Dodge])` when
    unaware (with the rules) or `off_guard`.
- `World::status_cost(id, status)` (`world/levels/footing.rs`): a status's `cost` percent as its
  sufferer pays it; Staggered's extra eased by Balance's `steady_ease`, every other status's as
  its data says.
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
  `World::attack_noticed` (from `fight.rs::resolve` and
  `cast.rs::spell_attack`: the target notices the attacker, and every hostile creature whose
  sight reaches it; the player's half, `player_notices_attack`: the player notices whom they
  attack, who attacks them, and an attacker in `Perception::reached`; one they noticed only by
  its blow on them goes in `World::struck_unnoticed`, not saved, and `perceive_events` tells its
  blow and its spell as unseen, "Something hits you.", cleared after), `World::set_waited`.
  **The player's look** (#2657), `World::player_looks`, from `perceive.rs::look_round`: after
  `Perception::compute`, `forget`, then each actor in `Perception::reached` (on a cell the
  player's own eyes see, `Seeing::by_eye`, not Blood scent's or the bond's, and not missed by
  their eyes, `unseen::eyes_miss`) is refreshed if noticed, put in the set with no check if not
  hostile (so a shopkeeper who turns on the player stays in view; `passive`'s busy term counts
  hostile entries only), else checked for with the player's `state.eyes` (once a turn for each:
  `World::player_missed`, not saved, holds the turn and those missed, so a no-time action's
  perception makes no second check; `from_state` rebuilds it, `player_missed_as_saved`: the
  reached hostiles the set lacks, so a reload is no second check); each noticed by the check marks Spot (`Use::Sight`).
  When the set's keys changed, the snapshot is computed again (it leaves out the unnoticed,
  `unseen.rs::unseen_by_player`). `World::begin` makes the first look; `from_state` makes none
  (a loaded save's snapshot reads the saved set and draws nothing). An encounter's party is put
  in the player's set (`encounter_area.rs`: the player knows they are there).
- `world/combat/ambush.rs`, the sneak attack: `World::sneaks(attacker, target, unaware,
  missile)` (unaware or `off_guard`: Stunned; a missile within `missile_reach` +
  `sneak_reach`, Chebyshev; never without the rules; no draw, vitals not asked),
  `sneak_multiplier(id, skill)` (`[sneak] multiplier` + the talents' `sneak_step` + the
  creature type's `sneak` + the attack's weapon skill's `Benefit::sneak` at its rank as
  `Actor::benefit` reads it (`weapon_skills.toml`'s `sneak`: daggers at 3 and 8, short blades at
  6; a thrown dagger's skill is Thrown), saturating, no cap; 1 without the rules), `sneak_profile` (sets `Profile::sneak` and Master thief's
  `sneak_threat`, never raising a threat an exploit lowered), `ambushed` (after the strike, no
  draw: a hit builds `Build::SneakAttack`, a marked pool only on the attacker's mark,
  `mark.rs::builds_on`; it loses what the target's boots gathered, `gather.rs::lose_gathering`,
  Fǣgerfōt; the player's `Use::SneakAttack`, Dexterity, training stream),
  `has_vitals`, `no_vital_spot_for` (a sure critical that `vitals_less` brings to ×1) and
  `no_vital_spot` (Vital strike's and an exploit's "It has no vital spot.", a `news` line after
  the blow's). The multi-attack sequence: `open_sequence` / `close_sequence` around
  `fight.rs::attack` (melee) and `player_attacks`, `sequence_unaware` / `hold_sequence` in
  `resolve` (`World::sequence`, not saved): the first blow asks `unaware` and holds it, the later
  blows (the off hand, a bash, a flurry, grown hands, more natural attacks) take it: the target is
  made aware by the first blow's `caught_by` and every later blow still finds it as the first
  did, so it is aware after the whole sequence.
- `world/classes/thief.rs`, the thief's actives and passive on surprise (#684): Lurk (`lurking` in
  `status/`: `per_action`, `max = 1`, `refresh`, "You wait in ambush.",
  no `end`), Vanishing act (`sneak_kill_status`); Exploit (`Technique::sneak`) is
  `world/classes/openings.rs`'s (`docs/dev/openings.md`). The hooks are
  the rows marked #684 below.
- `world/combat/lurk.rs`, lurking (#686): `World::lurker_waits` turns the step of `ai.rs::fight`'s plan
  into a wait for a type with `lurks = true` (`CreatureDef::lurks`) while its hit points are at
  their maximum; an attack (a blow beside it, a shot or cast from where it stands) and a summons
  stand. No draws. A creature's `spot` skill is data, read through the same
  `Actor::skill_effect` as the player's (the roster notes: `docs/dev/creatures/drow.md`, `fey.md`, `undead.md`,
  `campaign-waves.md`).
- `combat::strike_with`: a confirmed critical's multiplier and `Profile::sneak` each less
  `Target::vitals_less`, never below 1, multiplied: the damage is rolled that many times, the soak
  once. A threat is confirmed whatever the target; `Strike::Hit { critical }` only when the
  critical's multiplier stays above 1.
- `combat::Target::without(categories)`: the strip of positive Defence bonuses, shared with
  False lead (`weapon_active.rs::misled`).

- `xtask/src/wiki/surprise.rs`, the player wiki's tables (#688; `wiki/src/sneak-attacks.md`,
  under Combat): `surprise-rules.md` (`multiplier`, `no_vitals_less`, `missile_reach` with Long
  reach, `[notice] memory_turns`, Lurking), `sneak-sources.md` (everyone's
  multiplier, each weapon skill's steps by rank, each talent's `sneak_step`, and each creature's
  `sneak`), `surprise-ladders.md` (Stealth's hide benefit by value through `Benefit::at`),
  `surprise-vitals.md` (every type `Content::has_vitals` refuses, and why). The page also
  includes `creature-surprise.md` (`creatures.rs`: Stealth with its Hide, Spot with its Notice,
  Lurks, and the creatures' `sneak`); `skill-uses.md` "Being noticed" includes `noticing.md`
  (`skills.rs`: the terms, the distance and light by number, the per-look odds by `check::ways`,
  and each type with Hide hostile to the player walking at them, its passive from its data;
  wildlife is left out, noticed with no check), and `light.md`
  `light-beacons.md` (`sight.rs`).

## The hooks (one line each)

| Where | What |
|---|---|
| `fight.rs::resolve` | `unaware` asked of every attack with a profile (no draw), once a multi-attack (`sequence_unaware`, `hold_sequence`; later blows call no `caught_by` of their own); `sneaks` (`ambush.rs`) decides on unaware **or flat-footed** (`off_guard`: Stunned) and a missile within reach; `caught_by` (the target aware after it) before the mimic is found out; `sneak_profile` (the multiplier with the attack's `skills.skill`, Master thief's threat) and `flat_footed` before the strike; `ambushed` after |
| `fight.rs::attack` (melee), `player_attacks` | `open_sequence` before the first blow, `close_sequence` after the last of the action's (before the free blows of its end) |
| `fight.rs::target_of`, `Actor::target` | `vitals_less` from `Content::vitals_less` |
| `cast.rs::spell_attack` | a spell that rolls to hit (an own cast, a scroll's, a wand's, a reflected one), exactly as a shot: `unaware`, `sneaks` (a missile unless a touch), `caught_by`, `flat_footed`, `sneak_profile` (no weapon skill: no step) before its roll; `ambushed` after |
| `fight.rs::resolve`, `cast.rs::spell_attack` | `sneak_trigger` (`ambush.rs`) after `resolve_triggers` (`spell_practised`): a sneak attack that hit, anyone's, fires the `sneak_attack` weapon abilities of the attack's skills (#685; docs/dev/weapon-abilities.md) |
| `weapon_active.rs::active_blow`, `openings.rs::exploit` | `no_vital_spot_for` before, `no_vital_spot` after a sure critical's blow (or an exploit's) |
| `free_blow.rs::free_blows_of` | flat-footed (`off_guard`: Stunned): no riposte, opportunist, gatekeeper (its own attack's cleave, flurry, and second blow stay) |
| `weapon_ability.rs::approached` | a flat-footed keeper fires no Point-blank shot |
| `schedule.rs::burdened` | `Effects::slow_with(price, status_cost)`: the dear action |
| `weapon_ability.rs::spend_actions` | a `per_action` status that ends pushes `Event::Status { began: false }` (its `end` line: Staggered's "You find your feet again.", Pinned's) |
| `fight.rs::resolve` (#684) | `lurked` (a lurk's blow on a creature not hunting the player is unaware: a sneak attack, flat-footed, aware after it) and `sneak_taken` (an exploit passes `sneaks` as unaware: dice only; its ladder's dice after them, `openings.rs::exploited`); `vanishing_act` on a sneak attack's blow that kills |
| the player's chosen attacks (#1461): `fight.rs::player_attacks`, `player_blow_with`, `player_kicks`, `bash`; `weapon_active.rs::rush`, `sweep` (the aimed one); `shoot.rs::fire`, `throw`, `weapon_active.rs::active_shot`, `volley.rs` (`choose_at_cell`); `cast.rs::cast_single` (the player's spell that rolls to hit) | `choose_mark` (`mark.rs`) before the attack: the mark rule, so its sneak attack builds in the new mark's pool (docs/dev/openings.md) |
| `free_blow.rs::strike_free`, `weapon_ability.rs` (a free shot) (#1461) | `free_blow_at` (`mark.rs`): sets a mark when none stands, never moves one |
| `free_blow.rs::free_blows_of`, `step_up` (#684) | Lurking switches the gatekeeper's blow on; `lie_in_wait` flags the player's blow from a lurk (`Technique::lurk`, cleared after) |
| `perceive.rs::perceive` | `look_round`: `Perception::compute`, `player_looks`, and again when the player's set changed (#2657) |
| `perception/actors.rs::seen` (#687) | `SeenActor::unaware` from `creature_unaware` for each creature in view, only with `sees_unaware` (Stalker's eye); false for all otherwise |
| `ui/look.rs`, `ui/glyphs.rs` (#687) | "unaware of you" after the seen statuses; the unaware mark (`unaware_tint`, `unaware_mix`; docs/dev/rendering.md) |
| `dump/actors.rs` | the `actors` layer: `unaware of player` / `aware`; the player's own set on the player's line (`noticed <key> turn N`); JSON seen actors' `unaware` (Stalker's eye only) |
| `ai.rs::decide` (#686) | `lurker_waits` (`lurk.rs`) on the plan `fight` returns for a hostile in sight |
| `dump/actors.rs` (#686) | the `actors` layer: `lurks` after the awareness of a lurking type |

Overworld encounters (#804; `docs/dev/encounters.md`) use both doors: a party the player lies in
wait for is placed with nothing noticed and one action behind; a party that fights or meets the
player has noticed them (`Actor::noticed`); the player has noticed every member (their own set),
except when ambushed: an ambushed player owes `[ambush] owed_turns` turns
(`data/encounters.toml`), which the party takes before the area is first perceived and before any
member is in the player's set (#2650): each member's first attack finds the player unaware, a
sneak attack with no check, after which the player has noticed that member (`attack_noticed`), and
every member is in the set once the turns are done.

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
`fight.rs::resolve` and `cast.rs::spell_attack`) decides an `action::Caught` for the player's
attacks only: `Asleep` (asleep before the blow), `Unaware` (the attack found it unaware, a mimic
in disguise too), else `OffGuard(status)` (the first flat-footed status it suffers: Stunned),
else none. It rides on `Event::Attacked::caught` (a spell's set by `surprise::mark_caught` after
`spell_strikes` pushed the event). The three places the player's attacks are said
(`fight.rs::player_strikes`, `shoot.rs::player_looses`, `read.rs::say_spell`) name the target
by `surprise::caught_word` before its name (`End::caught`), only when it is seen (`End::Seen`): "the sleeping kobold", "the
unsuspecting kobold", "the stunned kobold" (the status's `seen` word); the death line keeps the
plain name. A sleeper the attack wakes is told so after that line ("You hit the sleeping
goblin. The goblin wakes up."): `caught_by` keeps it in `World::sleeper_struck` (not saved),
and `den.rs::wake` puts its line in the news for it. Creatures' attacks are never marked, and
the player caught unawares is told nothing more than the attack's line (no "You are taken by
surprise!", no "You keep your wits about you.", no "The kobold whirls to face you.": #2650).

An unseen creature (`world/creatures/unseen.rs`: invisible, or shadowy in the dim) is never
reached by the player's look, so the player notices it only by a blow, theirs or its: its first
blow finds the player unaware as any unnoticed creature's does. A blow the player lands on one
shows it for the turn (`Mind::glimpsed`). An unnoticed creature (#2657) is unseen to the player
in every way (`docs/dev/creatures.md` "The unseen"); its blow that made the player notice it is
told as unseen that turn ("Something hits you.", `World::struck_unnoticed`). The other way round, a creature's eyes miss an
invisible player (`unseen::invisible_to`, in `sees_now`), so a creature that has not been
hunting them is unaware of them and their blow is a sneak attack.

## Invariants

- One definition of unaware, one place a target is made aware (`caught_by`), one place the dear
  action is priced.
- Nothing of surprise draws: `unaware`, `caught_by`, `flat_footed`, and the free-blow and cost
  hooks draw nothing, so a fight in plain sight draws as before
  (`no_draws_while_nothing_is_unaware`), and a sneak attack draws only as the blow it is
  (`a_sneak_attack_leaves_its_target_aware_with_no_draw_of_its_own`).
- The player's half of awareness is their own `Actor::noticed` (#2657), saved and hashed as
  every actor's.
- An unseen attacker sneak-attacks the player with its first blow only (integrator, #693): its
  blow puts it in the player's set (`attack_noticed`), so its next blows find them aware until
  `[notice] memory_turns` pass without a look reaching it. A creature struck by someone it does
  not see notices them (`attack_noticed`) and hunts them (`last_seen`), but stays unaware while
  it cannot see them, so each of an unseen thief's shots from the dark is a sneak attack on it,
  flat-footed.

- `SeenActor::unaware` is computed, never stored, and only for a player with Stalker's eye: the
  UI never asks the world (`stalkers_eye_tells_who_is_unaware_and_nothing_leaks_without_it`).

- One place anyone notices by the check: `notice::notices`, one keyed draw for each hostile a
  watcher's sight reaches and it has not noticed, at each of its looks (`looks_at` for a
  creature, `World::player_looks` for the player, once a turn). `Actor::noticed` and
  `Actor::waited` are saved and hashed (left out while empty and false).

## Tests

`world/combat/surprise_tests.rs` (both ways round, memory, a sneak attack leaving its target aware
with no draw and the next blow plain, the creature out of the dark that says no surprise,
flat-footed and free blows under Stunned, a hidden trap that surprises nobody, the unseen archer,
the hash test, saves and replays, Stalker's eye's gate); `world/combat/surprise_words_tests.rs`
(the words, and the blow after a sneak attack plain); `world/combat/ambush_tests.rs` (×2 for anyone with
Protection once, crit × sneak and no clamp, the steps, no vitals one less, flat-footed, Stunned
and not Staggered, a creature on the stunned player, the sequence and both hands, the reach and
Long reach, Stunned as the second door, the marks, the spell path);
`world/combat/vitals_tests.rs` (what has none, the critical one less, still sneak-attacked);
`world/combat/gather_tests.rs` (a sneak attack that lands loses Fǣgerfōt's gathering); `world/classes/class_rogue_tests.rs`
(`a_ranger_gains_stalkers_eye_at_level_two`); `weapon_active_tests` (Vital strike's line);
`combat.rs` (each multiplier one less without vitals, crit × sneak rolls, the soak once); `content/surprise.rs` (parse and refusals, optional file,
`[notice]` off, the terms); `world/combat/notice_tests.rs` (the design's two examples exactly, no
automatic results, each term of the passive, per pair and creature against creature, the not
hostile, forgetting, being hurt and attacks, the unseen blow with no check, Stalker's eye,
training, no draws without the rules, saves and replays); `world/combat/player_look_tests.rs`
(#2657: the unnoticed left out of the snapshot and a friend never, the player's needed numbers,
"Something hits you." and the blow at the unseen noticing, the senses beyond sight, the
familiar's eyes, Spot's training, one check a turn, a saved snapshot drawing nothing, a replay);
`ui/look.rs` (`stalkers_eye_tells_a_creature_unaware_of_you`),
`ui/glyphs.rs` (the tint at both ends of the breath and under reduced effects);
`xtask/src/wiki/surprise.rs` (the tables read the data).

## Hashes that move (#2650)

No initiative check: a sneak attack, a sneak spell, or a hidden trap no longer draws the check's
two, and nobody is Surprised (its slower next action gone). Statuses are numbered by file order
(Surprised left), and a ranger, ascetic, warrior, berserker, bard, thief, or a fateful fighter's
youth rolls one skill fewer at creation (Initiative left them). A creature struck unaware hunts its
attacker from then on. An ambushed player owes two turns, not one, and each member's first attack in them is a sneak attack. Replays with any
of these hash differently from the step it shows; saves change.

## Hashes that move (#2657)

Every run: the player's look draws the noticing check for each hostile their eyes reach that they
have not noticed (none when the outcome is sure either way, for any watcher), from the first
look as the run begins; the player's own `Actor::noticed` is saved and hashed; `Mind::noticed`
is gone. Tests that place a foe the player should know use `test_support::known` (the player's
half) or `test_support::noticed` (both halves).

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
