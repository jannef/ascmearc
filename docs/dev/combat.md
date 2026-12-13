# Combat

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/10-combat.md. Keep it current with the code, as CLAUDE.md says.

Combat (M16, #116): the pure rules are `ascmearc-core/src/combat.rs` (2d12
`roll_natural`, `hits`, `hit_ways`, `ways`; `FUMBLE` (2) always misses and every natural from
`SURE_HIT` (22) to `HIGHEST` (24) always hits, #1096; checks have no sure ends at all
(`check::makes`, `check::margin`, #2578); `Category` (Dexterity, Armour, Shield, Parry,
Natural, Dodge, Deflection, Wall: one entry each in its `categories!` list; Wall is an
incorporeal creature's inside solid terrain, added by `World::defence_of`, `docs/dev/creatures.md`) and `Defence` (highest per
category, Dodge stacks; `why_missed` weighs a miss by the positive bonuses); `Attack` (what data
gives: dice, to-hit, threat, crit, a bow's Strength) and `Profile` (an attack with the attacker's
modifiers: `melee`, `ranged`, `thrown`); both hold their damage as a `dice::Roll`
(`dice/roll.rs`: `Dice` groups of more than one size plus one bonus, `3d6+1d10`; a weapon's,
natural attack's, or trap's `Dice` converts with `From<Dice>` where its `Attack` is built and
rolls the very draws it would, `roll(rng, 0)`); `strike` resolves one with a fixed order of draws from
the blow's keyed stream (`fight/strike/<attacker>/<target>`); `max_hp`, `regen_seconds`, `Health` words). `world/combat/fight.rs` applies them:
`World::attack` (picks the profile: melee weapon / natural attack / bare hands, the readied
launcher for a shot, none for a spell) → `attack_with(attacker, target, kind, Option<Profile>)`
(**the entry point for ranged combat, #117**) → `Event::Attacked { .., strike }`, noise, damage
(`hurt`), `Event::Died`, then for a target left alive `World::after_blow` (status effects:
wounds and `on_hit`, `world/health/status.rs`) and the gimmicks' riders, each its own line (`barbed`,
`split`, `snatch`, `knock_away`: a duellist's hit may knock the player's weapon onto a cell
beside them, `world/combat/knock_away.rs`, docs/dev/creatures.md). **`hurt(id, damage, Harm)` is the one way hit points go
down**: blows (`Harm::Actor`), traps (`Harm::Trap`), status ticks and diseases (`Harm::Status {
of, by, when }`), starving (`Harm::Starving(when)`, `die_of`), and what never kills
(`Harm::Spared`: the plunge through the ice, a disease that does not kill; it leaves the last hit
point); the `Harm` says what a death by it is put down to. A new source of damage is a `Harm`
variant, never a direct `hp -=`. **The shield** (`world/health/shield.rs`, #3121; the faith
design §5) is read in `hurt` after Immune to pain and before everything else (Unstoppable, the
tally, the hit points), for every `Harm`: `World::shield_takes` takes what it can, and a blow it
takes whole only wakes the actor. `Actor::shield` (`Shield { hp, until }`, saved and
hashed) is one per actor, read lazily through `Actor::shield_at(now)` (nothing ticks, its
end is not said); `World::grant_shield(id, hp, until)` replaces it only with a larger one (an
ended one counts as none), never adds to it, and each source names its own time in its data
(Lay on hands' `shield_seconds`: its overheal, `world/classes/class_ability.rs`). `dies` is the one way an actor dies (a blow or a status,
`Event::Died { of }`): `creature_dies` removes the actor and piles its inventory on its cell,
the player's death sets `WorldState::death` (`Death`: turn, time, place, `by` the creature type
if seen, `of` the status that killed) and `run_turn` stops; `World::apply` refuses everything
after it. Healing and status ticks run as the scheduler moves the clock (`World::pass_time`,
`docs/dev/status-effects.md`). Messages: the player's own attacks are said at once
(`player_attacks`, by what they see as they strike); a creature's in `World::perceive_events`
(`fight::attack_message`, `death_message`; actors that died this action are in the unsaved
`World::fallen`, so their names and words still resolve). Data: objects `damage`, `threat`,
`crit`, `to_hit`, `strength`, `finesse` (`Attack::finesse`: `Profile::melee` adds Dexterity to hit instead of Strength, the damage keeps Strength; thrown it changes nothing), `parry`, `armour`, `max_dex`, `shield` (`content/object.rs`);
creatures `base_hp`, `attack` (`NaturalAttack`; its `to_hit`, `threat`, and `crit` set by role,
`docs/dev/creatures.md` "Variance by role"; an armed type has no flat to-hit: its weapon skill's value aims its weapon, #1169), `natural` (`Hide`; a race's `natural` is the
player's instead, `Actor::hide(content, race)`, and a race's `resist` adds to the creature
type's, `docs/dev/character-creation.md`); races and classes `hp`; a
scenario without a character `hp`. Hit points live on `Actor` (`hp`, `hp_base`, `regen`;
`max_hp()`, stored, `docs/dev/creatures.md` "Derived numbers"; `health()`: the effective Toughness), saved and hashed. A creature's
grade (`grade.rs`) is read in the rules' own places only: `Actor::max_hp` and
`lasting_max_hp` (`grade::hp`, ±25 %), `Actor::melee_with` after a companion's growth
(`grade::sharpen`, ±1 to hit, ±2 damage, melee only), and `Actor::speed` (`grade::speed_percent`,
∓10 %), all through `Actor::graded` (0 for a kept beast). Presentation reads only
`PerceptionView::own_hp`, `own_defence` (the total: its Dexterity part would give a modifier
away), `SeenActor::health`, and `death`: **never a creature's hit points, a to-hit, a roll, or a
modifier**, with one exception the owner asked for: the player's own
ready attacks, `PerceptionView::own_attacks` → `Actor::known_attacks` (`world/combat/attacks.rs`,
`OwnAttack`: source, kind, name, to-hit, damage with the bonus folded in, extra dice, kinds,
riders, range; `summary`/`damage_text` are the one text form, for the character screen and the
`attacks` dump layer). It reads the profiles the strikes use (`Actor::melee`, `off_hand_blow`,
`ranged` with `launcher_range`, `thrown` with `throw_range`), built on a copy of the player
whose unidentified stacks have no magic (`Stack::as_known`), so they cannot drift from the
rules and unknown affixes stay hidden; situational changes made after the profile (ambush,
glare, averted eyes, class abilities' blows, free blows' flurry) are not part of it. Averted
eyes (`world/creatures/avert.rs`, a gaze marked `averted`, `docs/dev/creatures.md` "Gazes"): −4 on the
player's every attack in `resolve` beside the glare, their positive Dodge halved in
`defence_of`, and no free blows (`free_blows_of`); derived from the perception, never saved. Tests:
`world/combat/attacks_tests.rs`. A creature's spells are real casts (`world/creatures/creature_cast.rs`); an intent (`strike: None`) is left only for an attack with no profile. Tests: `combat.rs` (exhaustive 2d12
enumeration for hit chances, criticals, miss attribution), `world/combat/fight_tests.rs`.
Surprise (`docs/dev/surprise.md`): `resolve` asks `World::unaware` of every attack, makes an
unaware target aware of its attacker (`caught_by`, no draw), and rolls against
`World::flat_footed` (Dexterity and Dodge stripped by `Target::without`) for an unaware or
Stunned target.
A sneak attack (`ambush.rs`) sets `Profile::sneak`, the multiplier `combat::strike_with`
multiplies the critical's by: the damage rolled crit × sneak times, the soak once.
No vitals (#682): `combat::Target::vitals_less`, set by `World::target_of` (and
`Actor::target`) from `Content::vitals_less`; `combat::strike_with` takes it off the critical's
and the sneak multiplier, each never below 1, and confirms a threat all the same.

Creatures' natural Protection follows a rule by body and level (#563): data only (the body table by
the hide's `body`, the peoples and armed types at 0, the exceptions list); `docs/dev/creatures.md`.
A confirmed critical adds `Profile::critical_penetration` (Armour-breaker's
`critical_penetration`, set in `Actor::stanced`) to the penetration in `combat::strike`.

Protection (#192; ADOM's PV): `combat::strike(profile, &Target, rng)` takes
the target's Defence, Protection, and resistances (`combat::Target`, `World::target_of(id)`)
and soaks a hit with `combat::soak` (one draw from
`soaks(pv)` = ⌈Pv/2⌉..=Pv, **only when the Pv against the blow's kind, less the profile's
`penetration`, is above 0**, so fights against unprotected targets, and every element, keep
their draws and hashes), after the damage dice (the
critical multiplied first) and the at-least-1; a hit soaked to 0 is `Strike::Soaked` (damage
0; `is_hit()` stays true). The rules ask `World::protection_of(id)` (`Actor::protection` →
`damage::Protection`: the `base` is every
equipped stack's `Stack::protection`, its object's `protection` plus the `Effect::Protection`
affix, the one reader of that effect, plus the creature type's `Hide::protection`; `against(kind)`
is the base for a physical kind adjusted by the pieces' `protects`, 0 for an element, the base
for untyped harm). `resolve`
and `trap_strikes` pass it; `trap_hurts` (blasts, bolts, falls), status ticks, and diseases do
not. Everything a blow does to its target is gated on `blow.damage > 0` in `resolve` (bleed,
`hurt`, `after_blow`) and `trap_deals`, so a soaked hit has no side effects; marks
(`practise`, by `is_hit`), `World::provoke`, noise, the second blow, and a missile's
breaking still happen. Messages go through `fight::Guard` (`Guard::of(target, content)`: the
hide's name for a Natural miss, `Actor::soaked_by` for a soak: the worn piece with the most
Protection, else the hide) into `attack_message`: "Your sword glances off the cave beetle's
shell.", "Something hits you but does no harm." when an end is unseen. Penetration is
`ObjectDef::penetration` (weapons and ammunition), set on the profile by `Actor::melee`,
`off_hand_blow`, `ranged` (launcher plus ammunition), and `thrown`; natural attacks, bashes,
kicks, and traps have none. Data: objects `protection` (armour worn, never a hand slot or a
shield; `check_protection`) and `penetration`; creatures `natural = { defence, protection,
name }`. Presentation: `PerceptionView::own_protection` (the character screen's `Pv` beside `Dv`, the
equipment screen's totals line, the JSON dump's `protection`), the item description
("Protection 3", "Pierces armour": never a penetration number) and every item's numbers (`Dv +2,
Pv 3`, `magic::numbers`, #552); the dev `actors` layer shows every actor's `pv`.
Tests: `combat.rs` (soak distribution, draw order, criticals before the soak, penetration),
`world/combat/protection_tests.rs` (sums, soaked hits, messages, penetration, replay).

Damage types (#151): the data is `data/damage_types.toml`
(`content/damage_type.rs`: `DamageTypeDef { id, name, physical, verb, you, unarmed }`,
`DamageTypeId` an index in file order, in the content fingerprint; `Content::damage_types`,
`damage_type`, `damage_type_id`, `unarmed_damage`; the shared resolvers
`Content::resolve_kinds` (`damage_type`, one or two names → `Kinds`) and `resolve_per_kind`
(`resist`/`protects` maps) are what objects, creatures, affixes, traps, scrolls, statuses, and
terrain parse with). The model is `ascmearc-core/src/damage.rs`: `Damage { amount, kind:
Option<DamageTypeId> }` (`None` untyped), `Kinds` (at most `MAX_KINDS` 2; `best(resistance,
protection)` picks the kind a blow does, no draw), `Rider { kind, dice }` (added damage),
`Resistances` (a total per type and the immune types; `sum(count, immune, sources)` adds every
source up **uncapped**, and `get` is the one reader: `IMMUNE` 100 for an immune type, else
`damage::effective(total)`, the total clamped to `MAX_RESISTANCE` 75 / `MIN_RESISTANCE` −100 at
the point of use, #1620; `total` is the uncapped sum, the `actors` dump's `fire 75 (of 200)`;
immunity is `CreatureDef::immune_kinds`, a creature type's `immune` ids that name a damage type
(`content/creature.rs::immunities` splits them from the statuses), and a spell type's
`immune_tags` adds to it at load, `content/spell_type.rs::lay_immunities`: `docs/dev/spells.md`
"Spell types"; nothing else makes immune, a resistance of 100 from any source counts as 75), `resist(amount, percent)` (nearest,
half up), `Protection { base, against }`, and `ResistanceWord` (the player's words). **Every
damage path goes through one of two doors**: a blow rolled against Defence through
`combat::strike` (its `Profile` carries `kinds` and `riders`, set by `Actor::melee`,
`off_hand_blow`, `ranged`, `thrown`, `bash`, `kick` from `Attack::kinds` (a weapon's
`damage_type`, a natural attack's, `Attack::unarmed(content.unarmed_damage())`) and
`ObjectDef::added` plus `Mods::elemental` (the `elemental` affix, `sharpen` adds one rider per
kind); the blow's `kind` is in `Blow` and `Event::Attacked { damage }`, and the soak and
resistances happen inside `strike`), and everything else through `World::resisted(id, Damage)`
(`trap_hurts` for bursts, bolts, and pits, `spell_hurts` for a scroll's, `ice.rs::fall_in` for
the plunge, `Freeze::kind`), which pushes `Strike::Resisted` when nothing is left of damage
there was. Untyped on purpose: starving and choking (`die_of`), a disease's hit points, and
every status tick (`live`); the poisoned status is typed through `StatusDef::damage_type`,
which `World::afflict` reads as a dose (immune: refused; else `resist` on the severity).
`World::wounded` asks `Wound::caused_by(blow.kind)` (`wound.from`, the kinds that bleed).
A weapon's or a trap's damage type has no rule of its own beyond resistance and protection: a
burst melts ice or freezes water because its data says `heat` or `frost`, not by its kind;
bludgeoning does nothing special to ice or walls (no bludgeoning source reaches either: bursts are
elemental and digging is by tool); and a weapon's electricity does not arc through water. The
arcing and melting that a spell's type does are the spell types' alone (docs/dev/spells.md "Spell
types").
Messages: `fight::Words::of(actor, kind, with, damage, content)` takes the kind the blow did
(`Words::blow`: the weapon's `verb`, else the kind's `verb`/`you`, else "hits";
`second_person` derives "cleave" from "cleaves" for a weapon's own verb); traps and scrolls
default their `verb` to the kind's (`content::spell::default_verb`); `attack_message` says a
`Resisted` hit "does {target} no harm". A new damage type is a `[[type]]` at the end of the
file (saves change); a new source of typed harm calls `World::resisted` (or builds a `Profile`
with `kinds`) and names its `damage_type` in data. Presentation reads
`PerceptionView::own_resistances` (words; the character screen's `resistance_rows`, the `stats`
dump layer, JSON `resistances`), `Protection::base` for the Pv total, and the item description
(`magic::describe`: "Slashing or piercing damage", "Adds 1d4 fire damage", "Protection 3 (+1
against slashing, −1 against piercing)", "Resists cold 20%", affix phrases); never a creature's
resistances (the dev `actors` layer's `resists` only). Wiki: `xtask/src/wiki/damage.rs`
(`damage-types.md`, `damage-weapons.md`, `damage-armour.md`; the traps' and scrolls' damage
cells carry the kind). Tests: `damage.rs`, `content/damage_type.rs`, `combat.rs` (the better
kind, elements unsoaked, riders' draw order, resisted hits), `world/combat/damage_tests.rs` (the
built-in data names a kind everywhere, verbs, per-kind Protection, resistance sums and words,
riders, wounds by kind, poison doses, spells, the plunge, descriptions, data checks, replay).

Free blows (#228; design `docs/design/progression.md` §4.1 B3) live in
`world/combat/free_blow.rs`. **`World::second_blow(striker, target, Cue)` (`fight.rs`) is the one place
every blow beyond an attack's first is decided**; a new kind of extra blow is a `Cue` (or a case
of one) there and a `Free` kind, never a second mechanism. Cues: `First(blow)` (the off hand's or
Sword and Board's bash, `off_hand_or_bash`, unchanged), `Attacked { parried }` (the end of a
melee attack: `World::cleave` if the target is gone, else `World::riposte`: one free blow an
attack), `Cleaved` (great
cleave's next), `Leaves` (`World::opportunist`), `Approaches` (`World::gatekeeper`, #267: a
hostile that steps up beside a gatekeeper, from `World::step_up(id, from)` at the end of
`ai.rs::creature_steps`, after the trap; each gatekeeper it was not beside before strikes;
`World::gatekeeper_odds` decides who is one and how often: `FreeBlows::gatekeeper` (a class
switch, Brace) every time, the Gatekeeper gift's `OffenceMods::gatekeeper_one_in` scaled by
`StanceDef::gatekeeper` percent, capped at always, #1094; `gatekeeper_draw` draws once the blow
would be struck, from the stream `gatekeeper/<keeper>/<mover>/<second>` derived on demand, so no
other stream moves). The player lying in wait with Lurk (`thief.rs::lies_in_wait`: waiting, the
mover has not noticed them, one a turn) strikes the mover as a gatekeeper does, with no draw.
Callers: `World::attack` (creatures) and
`player_attacks` run the first and second blows, then `World::after_attack(attacker, target,
parried)`, which strikes the cleave or riposte and follows cleaves while `Cleaved` gives more;
`player_kicks` and `bash` call `after_attack` after their one blow (Breaker's kick then drives
the foe back, `World::knock_back`); each kill in it may first carry the player on (trample,
below); `World::step_away(id, to)`
runs before a step in `travel.rs::player_moves` and `ai.rs::creature_steps` (after the step is
decided, before `tread`: the mover may die, and then never steps), using `World::leaves` (the
flee geometry `World::flees` also uses). `World::strike_free` strikes one: `resolve` for a
creature, `player_blow` for the player (said at once); the player's out-of-turn ones (`Free::
Riposte`, `Opportunist`, `Gatekeeper`) run with `World::held` set, so `World::say` holds their messages, which
join `World::news` after what was pending and are said at the end of `perceive`, after that
turn's reports. The switches are `FreeBlows` (`cleave`, `great_cleave`, `riposte`, `opportunist`)
on `Actor::free_blows` (saved and hashed, skipped while none is on, so hashes stand), read only
through `World::free_blows_of(actor)`: **talents, class abilities, and weapon abilities switch
them on there** (the talents' aggregation and `World::ability_switches` folded in, the class
abilities by setting the field; weapon abilities, Brace, Riposte, Cleaving sweep, Great cleave:
`docs/dev/weapon-abilities.md`). `World::step_up` runs after the player's step too
(`travel.rs`, #561), and then fires the `approaches` weapon abilities (Point-blank). A free blow is an ordinary blow: its kinds, riders, resistances, and
verbs come with its `Profile` and `Words::of` like any other's. Rules: deciding never draws (cleave's target is the next hostile clockwise from where
the target fell); a free blow draws only as the blow it is; free blows give none of their own
but cleave after cleave; noise only for the opportunist's and the gatekeeper's. Tests: `world/combat/free_blow_tests.rs`
(cleave order and count, great cleave, kicks, ripostes and their message order, no answer to a
riposte, opportunists both ways, in the dark, no draws while triggers do not fire, saves).


**Whom an action may strike** (`world/combat/blind_fury.rs`, #3216; the stages design
`docs/design/rage-degrees.md` §4.1): every guard on whom an actor's own action may strike asks
`World::may_strike(by, target)`, "hostile, or `by` is in blind fury" (`MartialMods::blind_fury`,
Kinbane's `blind_fury` effect, held `while = "raging"`), and what the player knows asks
`PerceptionView::may_strike(seen)`, the same rule on the snapshot (`beside.rs`'s foes, the
client's auto-targeting, `ui/target.rs::targets`). **A new guard on an action uses the
predicate**, never `stance(..) == Stance::Hostile` itself. The guards: moving into someone
(`travel.rs::player_moves`, the incorporeal struck in its wall, `seal.rs`'s gate) and its price
(`buff.rs::move_kind`), the shield bash, `weapon_active.rs::hostile_at`,
`class_ability.rs::hostiles_beside` and `hostile_toward` (the sweeps and the aimed class blows),
`World::cleave`, Charge and Whirling charge, Feint, Mark and a bow's mark, Intimidate, War cry,
a worn roar (`roar.rs`), Hound's bay, the stare (`gifts.rs`), a song on its hearers, a hex
(`cast.rs`), Fork, a backfire's foes, and the free blows struck in another's move by whoever
holds them (the opportunist's, gatekeeper's, and lurker's, `free_blow.rs::step_away` and
`step_up`; Point-blank's shot, `weapon_ability.rs::approached`). `World::stance` itself is
unchanged, so the stairs' followers, talk, parley, taming, theft, whether a step flees
(`World::leaves`), and what others do (a creature's target; Sic 'em's quarry, which its beast
hunts by its own stance) keep reading it. A blow at a non-hostile costs what any
attack by the player does ("Who minds a blow" below). Tests: `world/combat/blind_fury_tests.rs`,
`world/levels/beside_tests.rs` (`blind_fury_offers_an_ally_beside`).

### Who minds a blow

`World::provoke` (`world/people/provoke.rs`, #3249) is the one entry point for every attack of
the player's on a creature, hit or miss, and a kill too (the fallen are read through
`actor_or_fallen`; `resolve` and `zone_fouls` call it before the harm lands, the others once it is dealt): `resolve` calls it for every blow, shot, throw, kick, bash, and blind fury's
(never a target dummy: it is struck in peace), `spell_strikes` for every spell's strike (and so a fire zone's and a
retaliating gift's), `spell_rule.rs::cast_gale` for its shove, `rod.rs::rod_teleport`, and
`zone.rs::zone_fouls`. In order: a Parley's truce is broken (`break_truce`), a quarrel's wizard
turns (`wizard_attacked`), an open shop's keeper is outraged (`shop.rs::shop_provoked`), a court
with `provoked` takes its creature (`provoke_court`), a Beast-friend's befriended kind is broken
(`break_empathy`); then:

- one of a town's folk (its faction, read before the keeper's or the court's change, is a town's
  data `faction`) turns the town: `World::outrage_town` (`town_outrage.rs`), its message in
  `news`, said after the attack's own;
- the player's ally (`Actor::master`) leaves their side (`Actors::set_ally(id, None)`),
  `allies.turns_on_you` when seen; a summoned one keeps its `until` as `Actor::risen`, so it
  still departs at its time and leaves nothing when it falls (`allies_lapse`, `leaves_nothing`);
- any creature still not hostile to the player (`World::stance`) takes the `struck` faction
  (`data/factions/`, the outraged; `Factions::struck`) as its `faction_override`: the per-creature
  hostility a robbed keeper and a thief-catcher already have, so the AI, the perception
  (`SeenActor::faction`), and the save need nothing new. A group never turns this way: only a
  town, by its faction's stance (`Progress::turned_factions`).

A creature already hostile changes nothing. Nothing here draws.

**A kill is judged by the victim's own stance** (`World::judge_kill`, `world/character/alignment.rs`):
a creature hostile only for the player's own deed counts as not hostile, so the order of
`provoke` and the harm never matters. `World::foe_of_itself` judges one with the `struck` faction
as its override (struck, a robbed or attacked keeper, a thief-catcher) by its own kind's faction,
and one of a town in `turned_factions` (every turned town was turned by the player: the rite,
Defile, a blow) by the data's stance (`Content::stance_of`). Killing a provoked villager stays
`KilledPeaceful`, a struck deer `Hunted`, and neither is a foe's kill to the Howl. Tests:
`world/people/provoke_tests.rs`, `world/combat/blind_fury_tests.rs`
(`a_neutral_struck_in_blind_fury_turns_hostile`).

**Trample and the chain** (`world/combat/trample.rs`, #3217; the stages design
`docs/design/rage-degrees.md` §4.3–§4.6): Kinbane's `trample { chance, steps }` effect, held
`while = "raging"` (`MartialMods::trample`), carries the player into the cell a creature left.
**A link** is the end of an attack whose target fell beside the player and the end of each cleave
that killed (`World::trample_on`, called by `World::after_attack` before the next free blow is
chosen), and a drive that moved its creature (`World::trample_after_drive`, from `tilt_knock` and
`knock_back`, which kill nothing and so end the chain). The step is taken only into a cell that
would not stop a drive (`World::stops_at`, which `drive_step` reads too: nobody there,
walkable, no brink, no ice), where a trap stops it only when the player knows of it; not when
they stand fast, could not move under their load there, or owe a shop they would leave
(`World::owing_exit`). Then one draw against `chance`, `fury/trample/<player>`; made, the step
goes through `enter.rs`'s `Entry`, unwilling (a hidden trap goes off) and at no price (a pit's
climb out still costs its energy), with `step_away` before and `step_up` after, as any step.
`Chain` (on `World`, not saved) counts the steps of one attack against `steps` (begun anew by
`after_attack`, so a drive after it counts toward it) and keeps the last step's way:
**`World::cleave` from the fallen's own cell (the player trampled into it) turns from that way**,
onward first, else from where the fallen stood, as ever. So with Cleave the chain is at most two
kills, with Great cleave it runs while the cleaves kill, and without either a kill is one step.
A sweep (`strike_around`) skips a foe a trample step left out of reach, and a step that carries
the player off (a hidden teleport trap, a floor giving way) brings no cleave from where they land. Tests:
`world/combat/trample_tests.rs`.

Combat stances (`content/stance.rs`, data `data/stances.toml`; rules in spec/10-combat.md
"Stances"): `CombatStance` is the five fixed stances and `Martial(n)`, the `n`th row of any other
id in file order (#3012). `Stances` holds the fixed rows in `CombatStance::ALL` order, then the
martial ones; `Stances::find(id)` and `Stances::id(stance)` resolve a stance by its content id
(`stance:<id>`, the lexicon's `stance:<id>`, the JSON dump; a save keeps the index, and the
content fingerprint holds every stance id). `Action::SetStance` carries the id as typed;
`World::set_stance` resolves it (`world/combat/martial_stance.rs::stance_named`: no such id, or a
martial stance not known, is refused with its line), then `frenzy.rs::stance_refused`. A martial
stance is known through a talent's `stance` effect (`Actor::knows_stance`); its line is the one
template `world.take_stance_martial` (`CombatStance::taken`); `+`/`-` step from it as from Neutral
(`CombatStance::more_aggressive`), and rage's end leaves Aggressive as from any stance
(`frenzy.rs::settle`). Tests: `world/combat/martial_stance_tests.rs`, on a fixture stance.

Whether a stance may be taken now is one pure check, `Actor::stance_refusal`
(`world/combat/stance_menu.rs`, #3013), in this order: the player's own rage holds them
(`Raging`), the frenzy is only rage's (`NeedsRage`), the craving's floor (`OneWay` at an
Aggressive floor, `Craving` below one; a martial stance ranks as Neutral,
`world/character/craving.rs::calmer`), and a martial stance whose weapons do not hold the blows
in hand (`NotSoHeld`; `Actor::fights_in`). A martial stance's weapons have one home, its stance
style's `weapons` (`docs/dev/weapon-skills.md`); a martial stance no style names is fought with
anything. `frenzy.rs::stance_refused` says its `StanceRefusal::said` line;
`PerceptionView::stances` gives the stance menu its rows, each with the refusal, whose
`StanceRefusal::reason` the menu shows (`docs/dev/screens.md`). A held martial stance is not
dropped when the weapons change. Tests: `world/combat/stance_menu_tests.rs`, the craving's in
`craving_rows_tests.rs`.

A stance's `plant` (#3015) plants the one fighting in it as a Plant power does: Protection for
each turn ending in place, and standing fast once planted (`world/combat/plant.rs`,
`docs/dev/magic-items.md`). Tests: `world/combat/plant_tests.rs`, on a fixture stance.
