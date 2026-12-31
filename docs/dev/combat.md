# Combat

The rules are `spec/10-combat.md` (blows, missiles, surprise, stances) and
`spec/12-character.md` (weapon skills, styles, weapon abilities); the exact numbers are the
wiki's. Magic's side of a fight (the cast path, mana, resources) is `magic.md`.

## Chokepoints

- `World::resolve`: one blow, every attack with a profile, the player's and a creature's
  (a missile's through `World::missile_hits`). Surprise, the sneak attack, the marks, the
  triggers, the resources' builds, the blood, and `World::provoke` all hook in here, each once.
  Its `Made` names the hand that struck: a power or a harm asks that, never the item's kind.
  A creature's spells are real casts; an intent with no profile is left only for an attack
  with none.
- `World::hurt`: **the one way hit points go down**. Every source passes a `Harm`, which says
  what a death by it is put down to. The shield is read in it after Immune to pain and
  before everything else, for every `Harm`.
- `World::dies`: the one way an actor dies. After the player's death nothing more is applied.
- **Every damage path goes through one of two doors**: a blow rolled against Defence goes
  through `combat::strike` (the soak and the resistances happen inside it), and everything
  else through `World::taken_or_absorbed`.
- `World::strike`: whoever strikes in melee as their action (`Plan::Strike`), the player or a
  creature: its price, and which of its own ways it strikes (a burst, a sweep, a plain attack).
- `World::shoot`: whoever shoots as their action (`Plan::Shoot`, at a cell); `World::throw_at`:
  whoever throws (`Plan::Throw`), something of their pack or what their type throws;
  `World::loose`: every missile that leaves a pack, a free shot's and a technique's too, the
  player told of theirs.
- `World::melee_attack`: every melee attack from its first blow to its feint; what one leaves
  out stands in its `MeleeAttack`. `World::hand_blow`: what each hand strikes after the first
  blow (the off hand, a bash, a flurry, a grown hand).
- `World::free_blow`: the one place a blow outside an attack's own is decided (cleave, riposte,
  opportunist, gatekeeper).
- `World::free_blows_of`: the one reader of the free-blow switches. Talents, class
  abilities, and weapon abilities switch them on there.
- `World::may_strike`: every guard on whom an actor's own action may strike.
  `PerceptionView::may_strike` is the same rule on the snapshot.
- `World::provoke`: the one entry point for every attack of the player's on a creature: hit,
  miss, or kill, blow, shot, spell, shove, or zone.
- `World::judge_kill`: how a kill weighs, by the victim's own stance.
- `Actor::attack_skills`: the weapon skill and the style of an attack. **Every rule asks the
  attack, not a skill**: profiles, Defence, prices, and marks all read through it.
- `World::mark_weapon`: the one hook of weapon marks. A level's roll on a weapon skill goes
  through `World::roll_skill`, the regular skills' one path.
- `World::attack_price`: an attack's price, fixed as the attack begins.
- `World::trigger`: the one place a fighter is asked for its powers and they act, those the
  data writes (`content/power.rs`) among them; their order is stated in `combat/powers.rs`.
  `World::ability_switches` is the one reader of the switch abilities.
- `World::spend_actions`: where `per_action` statuses ease, called where each action's price
  is paid.
- `World::unaware`: the one definition of unaware, both ways round. `World::caught_by` is the
  one place an attack makes its target aware. `World::off_guard` is flat-footedness.
- `World::spill`: the one blood hook for melee, missiles, spells, and traps.

## Rules

### Blows and damage

- **Presentation never sees a creature's hit points, a to-hit, a roll, or a modifier.** It
  reads the player's own hit points, the Defence total (its Dexterity part would give a
  modifier away), `SeenActor::health`, and the death. The one exception, the owner's: the
  player's own ready attacks, `PerceptionView::own_attacks`. They are built from the very
  profiles the strikes use, on a copy of the player whose unidentified stacks have no magic
  (`Stack::as_known`), so they cannot drift from the rules and unknown affixes stay hidden.
- **Armed types aim by weapon skill, never a flat to-hit** (#1169): an armed creature's
  weapon skill value aims its weapon. Only natural attacks carry a to-hit, set by role.
- Protection soaks a hit **only when the Pv against the blow's kind, less the penetration, is
  above 0**, so fights against unprotected targets, and every element, keep their draws.
- Everything a blow does to its target is gated on damage above 0. A soaked hit has no side
  effects, but its marks, provoking, noise, the second blow, and a missile's breaking still
  happen.
- A creature's grade is read in the rules' own places only, never by presentation.

### Damage types

- Resistances add up from every source, uncapped either way; the one reader (`Resistances::get`)
  says immune at a total of 100 or more. A creature type's `immune` stands apart: nothing
  lowers it. So does what a trait `absorbs` (the undead, necrotic): every way of harm meets a
  target through `Resistances::meets`, which says what it takes and what heals it.
- Untyped on purpose: starving and choking, a disease's hit points, and every status tick.
  A status with a `damage_type` is resisted by its sufferer (`damage::dose`, `damage::Pace`).
- Harm of a damage type is done through `World::hurt_by`, which gives the statuses that kind of
  harm causes (`harm_gives`: poison poisons, whatever deals it).
- A weapon's or a trap's damage type has no other rule beyond resistance and protection. A burst
  melts ice because its data says `heat`, not because of its kind. Bludgeoning does nothing to
  ice or walls, and a weapon's electricity does not arc through water. Arcing, melting, and
  shoving are the spell types' alone (`magic.md` "Spell types").
- Presentation reads the player's resistances in words, never a creature's.

### Free blows

- Deciding never draws. Cleave's next target is the next hostile clockwise from where the
  target fell. A free blow draws only as the blow it is.
- Free blows give no free blows, except cleave after cleave. Only the opportunist's and the
  gatekeeper's blows make noise.
- A free blow is an ordinary blow: its kinds, riders, resistances, and verbs come with its
  profile. The player's out-of-turn blows are held and said after that turn's reports.

### Whom an action may strike

**A new guard on an action uses the predicate** (`World::may_strike`, "hostile, or in blind
fury"), never a stance comparison of its own. `World::stance` itself is unchanged: following
down stairs, talk, parley, taming, theft, whether a step flees, and what others do keep reading
it. A blow at a non-hostile costs what any attack by the player does.

### Who minds a blow

`World::provoke` runs, in order: a Parley's truce breaks, a quarrel's wizard turns, an open
shop's keeper is outraged, a court with `provoked` takes its creature, a Beast-friend's bond
breaks. Then a town's folk turn their town, the player's ally leaves their side (a charmed one is
itself again), and any other creature not yet hostile takes the `struck` faction as its override.
A creature already hostile changes nothing. A group never turns this way, only a town. Nothing
here draws.

**A kill is judged by the victim's own stance**: a creature hostile only because of the
player's own deed counts as not hostile, so the order of the provoking and the harm never
matters. A provoked villager is still a peaceful kill, a struck deer still hunted.

### Trample and the chain

Kinbane's trample carries the raging player into the cell a fallen creature left. **A link**
is the end of an attack whose target fell beside the player, each cleave that killed, and a
drive that moved its creature (a drive kills nothing, so it ends the chain). The step is
taken only into a cell that would not stop a drive, and goes through `Entry` as any step,
unwilling and at no price. **`World::cleave` from the fallen's own cell turns from the way
the player came**, onward first. So with Cleave the chain is at most two kills, with Great
cleave it runs while the cleaves kill, and without either a kill is one step.

### Weapon skills and styles

- Weapon skills and styles hold values on the regular skills' scale, and **growth is the
  regular skills' rolls**. **Benefits are curves** read by value. A strong opponent never
  speeds training (#1095).
- Presentation shows values and a bar, **never a benefit**. A style in use is marked, never
  its benefit or penalty.
- A profile adds the style's benefit right after the weapon skill's, before the affixes and
  the stance. A style's ability works only in its grip, a weapon skill's only with a weapon of
  that skill.
- A kick is unarmed fighting alone, in no style, whatever the hands hold. A shield bash costs
  the shield bashing skill's price, never the wielded weapon's. A blow the player's shield
  blocks trains no weapon skill.
- There is no shield blocking skill (#1093). Shield bonuses never add up: the best counts.
- **Stance styles**: a style with a `stance` in place of a `grip` is fought in that martial
  stance. Its `weapons` are the one home of the stance's weapons; it is asked before the
  grip's style. A held martial stance is not dropped when the weapons change.
- Whether a stance may be taken is one pure check, `Actor::stance_refusal`.
- Armour skills have only the armour fields as benefits, and no weapon names one.
- The schools of magic are no rows here (#1263): a spell's school is only its category.
- A target dummy is a creature, so every attack reaches it through `World::resolve`. Its
  hooks make it wait, take no harm, give no credit, and train to a cap.
- Grown hands (Three-armed, Prehensile-tailed) are extra to the pair's grip, which reads the
  main and off hand alone.

### Weapon abilities

- An ability names its skills; a skill does not list its abilities. The id is **never
  saved**: free blows are bits and statuses are statuses.
- **Parry counts against blows only**, unless the actor has Measure, or a shot comes from
  beside its target. A parried shot brings no riposte.
- **Determinism**: deciding never draws. An effect draws only as it lands. Fights with no
  qualifying value keep their draws and hashes.
- An active is refused, with no time, before anything is spent (`Ability::fit`, then the
  place's `World::may_aim_so`). Each effect prices the action, then pays stamina and the cooldown,
  then strikes.
- A creature uses actives by their tags (`creatures/technique.rs`), so an active's `tags` decide
  when it does, and a high value brings it both kinds.

### Surprise

- Nothing of surprise draws: deciding unaware, making aware, flat-footedness, and the
  free-blow and cost hooks draw nothing. A sneak attack draws only as the blow it is.
- Every flat-footed hook reads the status's `flat_footed` field, never a status id. A
  status's extra cost is priced in one place, `World::status_cost`.
- Vitals lower the critical and sneak multipliers only. A mind and eyes are their own facts
  (#2580).
- A multi-blow attack asks unaware once, at its first blow, and every later blow finds the
  target as the first did.
- Told after the fact, never the roll. Only the player's attacks say how they found their
  target ("the sleeping kobold"). Creatures' attacks are never marked, and the player caught
  unawares is told only the attack's line (#2650).
- An unseen attacker sneak-attacks the player with its first blow only (integrator, #693).
  A creature struck by someone it cannot see notices and hunts them, but stays unaware while
  it cannot see them.
- `SeenActor::unaware` is computed, never stored, and only for a player with Stalker's eye.

### Noticing

- One place anyone notices by the check: `notice::notices`, one keyed draw for each hostile a
  watcher's sight reaches and it has not noticed, at each of its looks. The player looks once
  a turn, so a no-time action's perception makes no second check, nor does a reload.
- The not hostile are noticed with no check. Being hurt reveals no one.
- What the player has not noticed is left out of the snapshot entirely.

### Blood and char

- No rule reads blood or char, and neither draws from a keyed stream (a seeded hash), so a
  fight is identical with or without them. Neither is laid on the overworld.
- A damage type's `blood` flag decides whether it spills, checked at the one hook.
- A raging striker's melee blow spills more a degree of rage. A missile's, a trap's, or a
  spell's blow is never scaled, and char reads the calm volume.

### Missiles

- A missile flies `Pos::ray`, the line the AI's clear-shot check uses, and attacks whoever
  stands in its way until one is hit or catches it.
- Shots by distance have one measure, `RangedRules::to_hit_at`. No state, no new draws, no AI
  change. The bands are shares of the launcher's range alone.
- Creatures' shots never refill a quiver.

## Adding one

- **A damage source**: a `Harm` variant through `World::hurt`, never a direct `hp -=`. Typed
  harm calls `World::taken_or_absorbed` (or builds a profile with kinds) and names its `damage_type` in
  data.
- **A damage type**: a `[[type]]` at the end of `assets/data/damage_types.toml`.
- **An extra blow**: of an attack's own, a `Hand` in `World::hand_blow`; any other, a `Cue` (or
  a case of one) in `World::free_blow` and a `Free` kind; never a second mechanism.
- **A guard on an action**: ask `World::may_strike`.
- **A weapon ability**: one file in `assets/data/weapon_abilities/`. A new trigger is a
  `Trigger` variant raised at one line that already marks the event. Effects are a closed list.
- **A weapon skill, style, or armour skill**: a row in `assets/data/weapon_skills.toml`.
- **A stance**: a row in `assets/data/stances.toml`; its weapons go on its stance style.
- **A flat-footed status**: `flat_footed = true` on the status in data.
- **A target dummy**: a creature type with a `training` table.
- **A creature's throw**: `[creature.throw]` on its type.

## Decisions

- The player's own ready attacks are the one place numbers of a to-hit are shown (the owner).
- Spells raise `hit`, `critical`, and `struck` triggers, but never `kill` or `big_hit`.
- `blocked` and `dodged` fire on melee misses only, with the striker beside.
- Staggered eases by actions, not by time (#561): given in the sufferer's own turn, a timed
  stagger would ease away before its next action.
- A talent that cheapens actives names them: none cheapens every active (#3009).
- Two shields has no talent of its own. Bare hands outside a martial stance train only
  Unarmed.
- No caster grip has `speed`: where one casts from never quickens a cast.
- A sneak attack needs no skill and builds no resource.

## How to tune blood and char

Capture the arena at `wait*8` (first kills) and `wait*40`. For walls: `move:N*3 open:N
move:N*2 move:E*36 open:S move:S*3 move:SW move:W*9 move:NW use_tool kick:N*18` at `--scale 2`.
For char: the sunlit courtyard (`zone:fire@2,13,2 wait*11`, repeated) and the trap hall's
fireball scrolls (`move:E pickup` four times, `identify`, `read:c:45,17`).
