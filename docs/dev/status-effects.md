# Status effects, healing, and diseases

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/11-magic.md. Keep it current with the code, as CLAUDE.md says.

**Three fields of buffs** (#1002, `world/health/buff_field_tests.rs`; the spell types design §7 entries
24 to 26). `retaliates = { damage, damage_type }` (Fire cloak's `fire_cloaked`): `World::retaliate`
(`world/character/gifts.rs`), one clause at the head of `barbed`, so a melee blow that took hit points; it
goes through `spell_strikes` and `say_spell`, words by the damage type, or for a physical type
by the status's name (an innate `barbed_hide`: "The barbed hide stabs you."; #1128: a creature
type's `innate` statuses, `world/creatures/aura.rs`, put back each turn and left out of the look line) ("The fire burns the
kobold."), then `spell_type_lands` on a striker harmed; a kill pays the wearer, unlike the barbs.
A draw for the dice, and one for the rule's chance; none without such a status. `blows = { damage,
damage_type }` (Brand's `branded_blade`): `Effects::blows`, docs/dev/equipment.md. `wades_free`
(Water walking's `water_borne`): `Actor::wades_free` asks the statuses and the talents, read in
`World::step_price`. `ice_holds` (`water_borne` too): `Actor::ice_holds` asks the statuses; in
`World::tread` the ice holds its bearer at once, with no draw, and `World::shock` skips the cell
it stands on, so no plunge (`fall_in`) ever comes of it.

**Forms** (docs/design/polymorph.md §1, `world/health/form.rs`, `world/health/form_tests.rs`). A
status's `form` names a creature type (resolved after the creatures load, `content/form.rs`,
which refuses `stairs` in a form's `blocks`). As one begins (`World::afflict`) and ends
(`World::ended`), `World::reshape` sets `Actor::creature` to the body (the form begun last while it
is held, then another held form, the last in status order, else the true type) and
`Actor::underneath` to the true type, the form status, and `shift`: per stat, the form's
`Content::species` adjustment less the actor's own (`WorldState::species_of`: the player's race,
else its true type's), dice at their average rounded half up. `Actor::stats_with` adds the shift,
so only the effective scores move: the stored ones, `raised_stats`, and `World::level_hp` stay the
actor's own. Hit points keep their share of the maximum both ways. Readers of the body follow
`Actor::creature`; `Actor::faction` and `Actor::nature` read `Actor::true_type`, and so does
`ate_corpse`. `WorldState::race_of` answers with the form's table for the player in a form (size,
carry, resistances, hide, light-blindness), and `WorldState::base_vision` with its eyes, below a
talent's; hunger's rotten food, the pipe, and race recipes read `species_of`. A body whose type is
not `sapient` (`content::SAPIENT`; the player's own type is) cannot take `[beast] blocks` of
`data/rules/polymorph.toml`, and no form the `[temporary] blocks` (`pick_up`, `drop`, `drink`):
`World::refuse_in_body`, asked first in `refuse_blocked`. **Melding** (#3033,
`world/health/meld_tests.rs`): as a form begins from the own body, `reshape` moves
`Actor::inventory` and `Actor::equipment` whole into `Underneath` (a form after a form keeps the
stash), so no reader sees them and they give nothing; as the own body comes back they return as
they were, letters and slots unchanged, and a stack gained in the form is joined after them
(`object::add_to_inventory`); then, for the player, `World::shed_unfitting` once for the own body (a gift given in
the form settles: docs/dev/equipment.md "Barred and opened slots"; a change of species to a
beast's type in the form drops all that is worn). `reshape` drops the kept talent
sum, whose key holds whether the body has slots (`Talents::mods_cached`): in a body that is not
`sapient` a talent's `needs_slots` effects lie dormant (docs/dev/profane-gifts.md "The body").
A form's natural attacks carry the talents' `unarmed_on_hit` after their own `on_hit`
(`Actor::melee`: a Venom-toothed bear's bite). Mana is kept within the new maximum. Death in a
form is death: a creature's melded gear falls with it (`Actor::unmeld_at_death`), and its kill
is its true type's (`World::dies` credits, tallies, and checks `unique` and a Pit's warden by
`Actor::true_type`, and so do the kill's alignment and piety, `World::judge_kill`, Malison's
tithe, and its loot, `World::loot_of`; its death throes and corpse are its body's). A creature
in a form acts by its body's type: a sheeped caster has the sheep's empty `spells` and casts
nothing (`world/health/sheep_tests.rs`). `Underneath` is left out of saves while `None`, and
its stash while empty. **Bear shape** (#3034, `world/health/bear_shape_tests.rs`): the druid's
level-1 spell (`talents/bear_shape.toml`, `spells/bear_shape.toml`: Transmutation, buff, self,
degrees grown as Haste's) gives `bear_shaped` (`form = "bear"`, `eases` 60, `max` 6). A form the
actor took itself (`Actor::shaped_by_itself`: the form status's `by` is the actor, as a buff cast
on oneself gives) ends at will: `Ability::Resume` (the Racial group, `use:resume_shape`,
`Action::Resume`, priced as a `wait`) removes the status and runs `World::ended`, which reshapes;
a form another gave (a hex's `by` is its caster; `afflict:` gives none) is not had. **Sheep**
(#3037): `sheeped` (Sheep's hex, `form = "sheep"`; docs/dev/spells.md) is such a form, on the
player or a creature.

Status effects and healing (M24, #138; **diseases, #139,
build on this**): statuses are data, `data/status/` (`content/status.rs`: `StatusDef` with
`seen`, `max`, `stacking`, `tick`/`damage`, `eases`, `regen`, `penalty`, `wound`, `cured_by`,
and the words `start`/`end`/`dies`/`death`; `Healing { resting }`; `OnHit` on a creature's
natural attack, `NaturalAttack::on_hit`; `Content::status`/`status_id`/`status_ids`/`healing`;
optional file; `StatusId` is an index, in the fingerprint; `per_action` statuses, Staggered,
Pinned, and Light-footed, ease by their sufferer's actions instead of time,
`World::spend_actions`, docs/dev/weapon-abilities.md; Stunned too, the ascetic's Stunning
strike's (#848); a `cost` is read through `World::status_cost`, `world/levels/footing.rs`;
one that ends there pushes its `Event::Status` end). `flat_footed` (Stunned) leaves
its sufferer flat-footed, read by the field through `Effects::flat_footed` and
`World::off_guard` (docs/dev/surprise.md). `crate::status` holds one actor's
effects (`Actor::effects: Effects`, at most one `Effect { status, severity, tick, wear, by }` per
status in status order; `Effects::add` applies the stacking rule, `penalty`, `regen`,
`is_valid_for`; `Effect::until_tick`/`until_eases`/`advance` are the timer math: ticks bank
`seconds × severity` degree-seconds). `world/health/status.rs` applies them: `World::afflict(actor,
status, severity, by, events)` (**the one way to give an actor a status**; Hunter's bond shares a
buff from it, `afflict_one` being the unshared door, `docs/dev/companion.md`: food poisoning
from what the player eats (#137), traps, diseases call it; a status with a `damage_type`
(poisoned: poison) meets the actor's resistance there as a dose, docs/dev/combat.md "Damage
types": immune refuses it, else `damage::resist` on the severity; a creature type's `immune`
list refuses its statuses first, nothing drawn: the animated objects' poisoned and bleeding,
`docs/dev/animated.md`; and beside it a status with a `wound` table, Bleeding, takes only on a
creature type with blood: `CreatureDef::blood` `None` (`blood = "none"`) refuses it, the one
rule that reads blood, the spell types design Q7, `world/magic/spell_data_tests.rs`), `World::cure(actor, means, events)` (eating
a remedy, an object with `cures`, `world/health/eat.rs::remedy`, which says what ended at once; the Heal
skill's bandage, #132; magical healing, below), `World::after_blow` (wounds by `combat::big_hit` and criticals, of the
kinds the status's `wound.from` names, `Wound::caused_by(blow.kind)`: bleeding from slashing
and piercing; then `on_hit`
with one keyed draw per chance below 100), `World::healing_rate` (the slowest of the statuses'
and the showing diseases' `regen` while one is below 100, else the fastest, `Effects::regen`,
which counts the creature type's own `regen` (a troll's 400, #1131) among the statuses' paces, so
Burning's and Corroded's `regen = 0` stop it: Renewal's `renewing` 400, × resting for the player while `World::resting`, none for a Starving player, × a
special room's `regen`, × (100 + the regeneration affixes of what the actor wears and wields) %),
and `World::pass_time` → `live`, called by `run_turn` for every scheduled actor as the clock
moves (a creature with nothing to live through, `untouched_by`: whole, no statuses, diseases,
stat damage, resources, hunger, birthday, or perishable food, only has its healing banks emptied,
as the loop would, without its paces being worked out): an event loop over the next tick, easing, hit point or point of mana back (mana's pace and
drains: `docs/dev/mana.md`), or change in the player's hunger (`docs/dev/hunger.md`), so
splitting time never
changes the result, the ticks' damage and then starving's through `hurt` (`Harm::Status`,
`Harm::Starving`: whichever takes the last hit point kills), deaths at their exact moment
(`dies(.., Some(status), when)`); a status that `kills_at_max` (Stiffening, #1126) kills in
`afflict_one`'s degree step instead (`killed_at_max`: the status removed, then `hurt` for the
hit points left with `Harm::Status`, by the last degree's giver), and its `stages` (a line a
degree, the first its `start`, loaded so) are said by `afflict_one` on `Added::Worse`; a rider
with `check` (`Affliction::Status`'s, the basilisk's Toughness against 15) is resisted by
`World::resists` (`drain.rs`, the drain's check shared); the blood
drip hook `drip_blood` (#127's stains go there). The player's statuses beginning and ending are
`Event::Status` (said by `perceive_events`: begin = `say`, stops a rest; end = `note`, does not;
the rest loop keeps them from the turns it does not perceive). Presentation reads
`PerceptionView::own_effects` (status bar after HP, character screen `Status` row) and
`effects_of(actor)` (look mode; only statuses with `seen`), never severities. **A buff status
carries `seen`, whatever its source** (owner, 2026-11-01): a
status that lends something (a positive `penalty`, a `combat` bonus, a `cost` under 100, a
`vision`, a `resist`, or a `light`) shows on creatures: `hasted` "quickened", `barkskin`
"swaying", the potions' boosts, visions, and resistances by their names, `spell_ward`
"warded", `mage_armoured` "shimmering", `light_footed` "light-footed". Not buffs, never shown: `disguised` (a mimic's disguise),
the cooldowns, and harms. **Glowing statuses**: `data/spell_glow.toml` (`content/spell_glow.rs`, `SpellGlow`,
`Content::spell_glow()`; presentation only, not fingerprinted) gives each buff and hex spell's
status a school, whose colour its bearer's glyph glows in (docs/dev/rendering.md "Spell glow"):
`lit`, `fire_cloaked` (evocation), `hasted`, `barkskin`, `branded_blade`, `water_borne`
(transmutation), `blessed` (enchantment), `renewing`, `mage_armoured` (conjuration); `ill_wished`, `drowsy`
(enchantment), `weakened` (necromancy), `sluggish` (transmutation), `silenced` (illusion);
`webbed` has none (webs are strands, docs/dev/webs.md). A row's school is its spell's.
A glowing status must have `seen` (a load-time check: the glow shows only what look mode may
say) and be laid by a buff or hex spell (which makes it a buff's or a hex's), or name its own
`kind` (`"buff"` or `"hex"`) when no spell lays it: the lure quest's `bound` (enchantment, a buff;
#1446, `world/people/lure.rs`), permanent (no `eases`), on the crystal guardian once bound; a buff
or hex spell's status without a row does not glow. **The glow sheds no light** (#2173: the spell
circles and their `circle_<school>` lights are gone): only a status's own `light` does (`lit`'s
`spell_light`, `fire_cloaked`'s and `branded_blade`'s `ember`); `light/cache.rs` pushes one source
per actor for its status lights, the widest, the first in status order on a tie (key `CARRIED |
LIT | id`); an actor that hides (`disguised`) sheds none. Tests: `world/magic/buff_hall_tests.rs`
(the `--scenario glow` hall: its spells, its kobolds' statuses, what perception shows, the
alcove archer unseen in the dark) and `content/spell_glow.rs` (the rows, bad files, no light, not
in the fingerprint). Saved and hashed
(`Actor::regen` counts hundredths of a second at the normal pace). The dev
action `afflict:ID` (`Action::Afflict`) gives the player a degree, for tests and captures. Tests:
`status.rs`, `content/status.rs`, `world/health/status_tests.rs`.

Buffs, hexes, and cooldowns (#227, design
`docs/design/progression.md` §4.1 B1) are statuses too, with four more optional fields
(`StatusDef`): `combat` (`CombatBonus { to_hit, damage, dodge, parry, shield, deflection }`, the stances' numbers;
`deflection` is summed into the one Deflection bonus with worn magic's and talents', `Effects::deflection`: Mage armour's `mage_armoured`),
`cost` (percent of every price, above 0, a price of 0 being no time at all: below 100 only a spell's buff on
its caster may be (and the potion of quickness's Hasted on the player, and Sic 'em's Savage on a companion), `spell_def` refusing a hex's or a damage spell's, so creatures that disturb a rest are never
hastened and `World::out_of_view_for` stays exact), `auto_critical` (hits are criticals with no confirmation, a degree each: Savage, `world/allies/sic.rs`), `blocks` (`Vec<ActionKind>`, ids from `data/actions.toml`), `denies` (`Vec<Component>`, the spell components it refuses, `content/spell_component.rs`: Silenced and Engulfed `verbal`, Webbed `somatic`; `Effects::denying`, asked by `Ability::unavailable` for a spell and by `World::affords` for a creature's; the spell components design §4),
and `follows` (`Option<StatusId>`, resolved after the whole file, `resolve_follows`: no chain back
to itself; a status with it must end; nothing follows into or out of the disease status,
checked in `Content::load_diseases`), and `light` (`Option<LightId>`, a light of
`data/lights.toml` its bearer sheds while it lasts, the brightest of several: Lit, the Light
spell's, #589; read by `LightCache` sources in `light/cache.rs`), `vision` (`Option<usize>`, a
profile of `data/vision.toml` lent while it lasts, read in `Actor::eyes` beside `worn_vision`,
bettering part by part; a potion's Owl-eyed, #567), and `resist` (`Vec<(DamageTypeId, i32)>`,
−100 to 75 and not 0, counted as gear in `Actor::resistances`; a potion's Fire-proof, `warmed`, #567).
`penalty` takes positive numbers too (a raise), and `per_degree = true` counts it once a degree
(`StatusDef::penalty_times`, read in `Effects::penalty_for`; a potion's boost; its value times
`max` stays in −10 to 10). A talent's `status_lasts` lengthens a status's easing per degree
after `status_eases` shortens it (`VigourMods::eases_every`), so a saved `wear` may exceed the
status's own `eases`: `Effects::is_valid_for` takes the sufferer's talents and allows the
slower pace. Each field
has one reader: `Effects::sharpen` in `Actor::stanced` (every attack profile, after the stance),
`Effects::defence` in `Actor::defence`, `Effects::slow` in `World::burdened` (after the burden
and Bloated), and `Effects::blocking` in `World::refuse_blocked` (`world/health/buff.rs`, the first line
of `player_acts`: `kind_of` maps the player's action to its `ActionKind`, a step by what it would
do (`move_kind`); a new `Action` variant gets an arm there, `None` for what is no action in the
world) and in `Ability::unavailable` (`Unavailable::While(status)`, reason "you are <name>", id
`while:<status>`, after an ability's own reasons). Endings go through one place,
`World::ended(id, effects, events)` (`world/health/buff.rs`), from `live` (worn off: `drop_spent`
returns the effects) and `cure`: it pushes the player's end events, afflicts each `follows` at
one degree with the ended effect's `by`, and calls `keep_hp_within_max` (now the larger of
`lasting_max_hp` and `max_hp`, so the hit points a raised Toughness allowed fall back as the
raise ends, while a passing penalty still keeps them). A cooldown is a status with `eases` and no
tick; the class abilities (I1–I4) give theirs with `afflict(player, status, 1, player)` and add
`Unavailable::While(cooldown)` in `Ability::unavailable` while it lasts; a creature's gaze
(`world/creatures/gaze.rs`) takes the `gaze` status as a summoning takes `summoning`, and its riders fall
through `World::rider`, the one place an `on_hit` entry is drawn and applied (a blow's too).
**Rider checks** (#2581): a creature's rider's `chance` is whether the blow carries it; then the
target resists it with the shared check (`World::resists`, `drain.rs`: the stat's modifier, Iron
will's, Knowledge for the player, training; no sure ends). A rider that names no `check` and
`difficulty` takes its status's `rider_check` (`content::RiderCheck`: stat, difficulty, and a
point every `levels` creature levels) at the creature's level, filled in at load
(`content/status.rs::rider_checks`, from `load_creatures.rs`; unchecked when the status has none, which `world/health/rider_check_tests.rs` keeps from the built-in data),
so `Affliction::Status`'s and `Affliction::Hold`'s `check` is always set on a creature's rider
(a hold's is slipping the grab, before `afflict`). A unique's `inflict` and a gift's
`unarmed_on_hit` (the player's riders) take none. Fear riders go through `frighten` as below.
Averted (`world/creatures/avert.rs`) is no status: it is derived from the perception. Creature AI reads `blocks`
for steps only: a creature a status of its blocks `step` (Held, Drowning grip's, #269) never
steps or opens a door (`creature_steps`) and attacks its holder instead (`World::held_back`,
`world/character/lucky.rs`). **Engulfing** (docs/design/monster-dread.md §5.7, #1129) is data on holds,
no code: `engulfed` (a hold with `tick = 6`, `damage = 2`, blocking `step`, `shoot`, `throw`,
`read`; the charnel heap, the greater and elder water elementals, the brimwolf), `swallowed`
(the same at `damage = 4`; the nightworm), and `latched` (`tick = 12`, `damage = 1`, blocking
`step` only; the giant leech, the canoloth's tongue); the hold's grip is the rider's
`difficulty`, else 14, its turns `2d4`; its harm a tick the rider's `damage` while that holder
holds (`World::hold_harms`, read by the status pass; the rug of smothering's 1), else the
status's `damage`. A tick at n degrees comes n times as often, so the harm
is heaviest as the hold begins and eases with it. A blow and a spell still go from inside.
`world/creatures/split_tests.rs` checks the data, the tick, and the holder's death letting go. **Holds** (#431, `world/health/hold.rs`): a status with `hold` (`content::Hold`:
`check`, `difficulty`, `turns`; parse checks only that `turns` never rolls below 1; the data's
holds ease, keep the highest dose, and block `step`) is held by its effect's `by`. `World::afflict` draws a hold's degrees
from `turns` (`World::hold_turns`; the passed severity is ignored, so Drowning grip's
`afflict(.., 1, ..)` draws too), so it eases away within a few turns. `World::loosen_holds` ends
(through `ended`) every hold on the current level whose holder is gone, elsewhere, not adjacent,
blocked from stepping, or slowed by a status (`cost` > 100); `run_turn` calls it after the
player's action, after each creature's turn, and after the loop. `World::struggle`, called in
`player_acts` just before `refuse_blocked`, turns the held player's step (`kind_of` is `Step`)
into a check against the grip: the holder's natural attack's `Affliction::Hold { difficulty }`,
else `Hold::difficulty`; failed it returns `Spent::Turn(price_of(Step))`, made it removes the
status silently (its own message instead) and lets the step go on. **Escape artist** (#1015; the
owner: "an automatic skill check when player action is prevented/slowed because of status it can
fix"): `World::struggle` takes the action's `kind_of` and the first status `blocking` it. Trained
(`trains_effect(Effect::Escape)`), a hold's check reads `World::slipping` (the better of its stat
and Dexterity, each with `talents.check`, plus `Effect::Escape`) with Knowledge's `resisting` on
top. **Bonds**, a status with `StatusDef::escape` (Webbed, Pinned; parse checks no `hold`, and
`blocks` or `cost` above 100, without which it is never struggled against): whatever it blocks is
a struggle instead (the owner: "any action that gets blocked by the webs, should instead be
converted into attempt to break free"), trained or not, without Knowledge: `World::slip` of
`slipping(Strength)` trained, else plain `check_modifier(Strength)`, against `escape`. Made, it
is removed and `ended` says its `end`, and `None` lets the action go on; failed,
`Spent::Turn(price_of(kind))` and "You struggle, but you are still {seen}.". Waiting is no
struggle: bonds ease as their status does. A spell a bond's `denies` refuses (Webbed's gestured
spells, Blink among them) is no struggle either: it is refused at no time, as a blocked one. For a blocking status that is neither (Raging, Silenced),
`struggle` returns `None` with no draw and `refuse_blocked` refuses at no time. A creature
struggles by the same check (#2582): `World::held_back` (`ai.rs::creature_turn`), when its plan
would step and no hostile holder stands beside it to fight, asks `World::creature_struggles`
(the hold's `check` stat against the grip, or Strength against `escape`; Escape artist's
`slipping` when it is trained in it; no Knowledge, no marks; two draws, `hold/struggle/<key>`):
made, the status ends through `ended`, a seen creature "breaks free", and its plan goes on;
failed, it waits. A blocking status that is neither (Rooted) is no struggle: it waits, no draw. With nothing
blocking, a trained player's first marked status with `cost` above 100 (none in the data today)
is checked and `None` is returned either way. Each check marks `StatUse::Struggled` and
`Use::Escape` (`World::struggled`). A second blocking status is refused this attempt and asks on
the next. Tests: `world/levels/escape_tests.rs`. A creature's `on_hit` names a
hold as `{ status = "held", chance = 10, difficulty = 15 }` (no `severity`; `difficulty`
optional; `OnHitSpec::resolve` gives `Affliction::Hold`, and `difficulty` on a non-hold status is
refused). Draws: the turns' dice as a hold begins or is renewed, two for a struggle. Tests:
`world/health/hold_tests.rs`, the parse tests in `content/status.rs`, `world/character/lucky_tests.rs`. A status that `flees` (Frightened, Hound's bay's, #270; Frightened also costs `to_hit` 3, fear's teeth, #1124, the player too) makes a creature step
away from its `by` instead while a step takes it farther (`World::frightened`,
`world/character/sign_picks.rs`, before `held_back`). **The fear rule** (#2579,
`world/health/fear.rs`): `World::frighten(by, target, Fear { source, status, difficulty,
degrees, mindless })` is the one way every source but Hound's bay (below) puts fear on anyone: `World::fearless` (no mind, `Content::has_mind`;
the status in its type's or talents' `immune`; a Ward, told to the player) gives `Fright::NoHeed`
with no draw, but a `mindless` fear (Rebuke's, its spell's `takes_mindless`) takes a mindless
target that is not immune with no check (`afflict`, which keeps a ward out); else `World::resists_on` (`drain.rs`, the shape `World::resists` has: the
Willpower check modifier, Knowledge for the player, training) on the stream
`fear/<source>/<target key>` gives `Stands`, or `Quails` and the status at its degrees
(`Degrees::Fixed`, or `Rolled` from the same stream and clamped to 1 and the status's `max`).
Callers: `roar.rs` (`roar`), `war_cry.rs::cow` (`war_cry`, also Intimidate's), `smite.rs`
(`smite`), `status.rs::rider` (`rider`: a creature's blow, gaze, or breath whose status
flees, its difficulty the rider's `check`), and through `World::lay_status` (`World::fear_of`: a
status that flees with its source's data `difficulty`, else `afflict`) a spell's status
(`spell`: `World::spell_fear`, the effect's `difficulty` and `takes_mindless`; `cast.rs`'s hexes
and `spell_lands`, `creature_cast.rs::creature_hexes`, `flask.rs::splash_hex`), a rod's
(`rod`, `rod.rs`), a harmful drink's (`drink`, `potion.rs`), a miscast's (`miscast`) and a study
mishap's (`mishap`) `status` effect. A hex's fear that did not take is told as "The kobold's will
holds." (`World::hex_words`), or not at all when paid no heed. **Hound's bay is not the rule's**
(`sign_picks.rs`): the horoscope design gives it no check ("the owner's unfair"), so it
`afflict`s every lesser hostile hearer, the mindless too (immunity and wards still apply in
`afflict`). `aura.rs` asks `World::heedless` (no mind, immune; the ward left to `afflict`, which
tells the player of it when the aura's check fails) before an aura of fear's own Willpower
check. The loaders refuse fear without its Willpower check, and a `difficulty` on anything but
fear: an `on_hit` rider (`content/status.rs::fear_riders`, whose check must be Willpower; a
creature's rider that names none has Frightened's `rider_check` by then, Willpower; a unique's
`inflict` takes none, so its fear is refused), an aura (`content/aura.rs`), a spell's effect
(`content/spell_def.rs`), a rod effect (`content/rod.rs`), a drink (`content/potion.rs`), and a
miscast's or mishap's `status` (`content/learning.rs`). A unique's Spread (`spread.rs`,
`spread`) passes a hex of fear on by the rule too, at the difficulty of the hex spell that lays
it (Fear's). Tests: `world/health/fear_tests.rs`, `world/health/fear_sources_tests.rs`, and each source's. A status that blocks `cast` (Raging, Swallowed) refuses every spell, also refuses spending
mana (`World::spend_mana`), and greys out a class active that costs mana (`Ability::unavailable`).
Silenced blocks no `cast` (#2818): it denies `verbal`, so only spoken spells are refused, and
what else is paid in mana goes on while silenced (the dev drain, Knock, Sanctuary, Consecrate and
Defile, Scribe, Call familiar, the class actives priced as a cast (Lay on hands,
Cackle), the sign breaths and Blaze, Pray and an altar's prayer, a rod, Fade, and a creature's
summons and fading). Silenced blocks `song` (Music's songs, `world/skills/song.rs`, #870). Raging blocks `hold_back`
(#2997, `docs/design/rage.md` §3.2): the fighting abilities that strike no foe are priced as it,
not as a wait (Shield wall's `energy.action`, `ClassActive::cost` for Step of the wind and
Stillness, `Ability::cost` and `kind_of` for Vigour), so the rage refuses and greys
them out while every striking active, War cry, resting, and the Rage ability itself go on. A song's statuses
(`inspired`, `inspired_greatly`) are `max = 3`, `stacking = "refresh"`: Music adds degrees, and
degrees are time, the combat bonus stays. The Lullaby (#873) gives `drowsy` (`max = 3`,
`stacking = "refresh"`) to the hostile hearers who fail its check, caused by the singer.
**Under a hex**: an actor has an effect whose status a `kind = "hex"` spell lays;
A familiar's touch gives hexes too, with its master as the giver (`docs/dev/familiar.md`).
`Content::hex_statuses()` (computed at load from the spells, in status order; `ill_wished`,
`weakened`, `sluggish`, `drowsy`, `webbed`) is the one definition, "of hers" adds `Effect::by`
the player. Cackle (#904, a Spellcraft pick since #3103, `world/classes/witch.rs`) reads it: each such hex on a creature
the player sees is `afflict`ed again at its severity plus a degree (`refresh`: higher, clamped,
`wear` 0). Malison (#905) reads it twice: its bite is `status_damage` rows naming the five
(any giver's hex; `malison.toml` lists them, a test checks it against `hex_statuses()`), and its
tithe (`world/magic/malison.rs`, from `dies`) checks a dying creature for a hex of the player's.
Built-in example: `raging` (penalty St +2, To +2, In −2; `blocks = ["read", "study", "decipher", "eat", "drink",
"shoot", "cast", "hold_back"]`, `docs/design/rage.md` §3.1 and §3.2; `follows =
"exhausted"`; no `eases`: the Rage resource brings it and ends it, `docs/dev/resources.md`) and
`exhausted` (St −1). A followed status must end: it eases, is cured, or a resource brings it
(`Content::check_follows_end`, after the resources load). `afflict:raging` is refused, as
`afflict:diseased` is. Tests: `world/health/buff_tests.rs` (custom statuses on
built-in content: combat on the player and a creature, slows and time, refusals and the greyed
shield bash, the rage's whole course, cures followed, saves and replays), the parse tests in
`content/status.rs`, `Effects` in `status.rs`.

Diseases (M24, #139) build on status effects: every disease shows
as one umbrella status, Diseased (`data/diseases.toml`'s `status`, `Content::disease_status`; it
may have no `tick`/`eases`/`wound`/`cured_by`, no `on_hit` names it, and `afflict:diseased` is
refused), present exactly while a disease shows (`from_state` checks it). **Checks** are
`crate::check` (`check(rng, modifier, difficulty)`: `combat::roll_natural` + the effective
stat's modifier against the difficulty, no sure ends (#2578); `margin` the one reading of
the dice, `fumbled` a craft's worst failure; `ways` for the odds): use it for any future
stat check. A disease check's modifier is `World::disease_modifier` (the stat's, plus the
talents' `disease_checks`, the worn `disease_check` affix effect, and the player's race's
`disease_check`), for exposure and progression alike. Data: `content/disease.rs` (`DiseaseDef`: `difficulty`, `check` stat, `incubation`
dice in days, `interval`, `damage: PerStat<Dice>`, `hp`, `recovery` (0 = never), `kills`,
`regen`, `caught` (named `SOURCES`: `rotten_food`), `wading` (`Wading { terrain, per_hour }`),
`cured_by`, words `onset`/`symptoms`/`recovered`, `many` (a plural name, "the shakes":
the lexicon's `disease:<id>`, `docs/dev/localization.md` "Phrases"); `DiseaseId` an index, in the fingerprint);
`on_hit` entries are `OnHit { what: Affliction::Status { .. } | Affliction::Disease(id),
chance }`. `crate::disease` holds one actor's infections (`Actor::diseases: Diseases`, at most
one `Infection { disease, left, shown, progressions, streak, by }` per disease: `left` counts
down to its onset, then each progression; known by name once `progressions > 0`).
`crate::stats::StatDamage` (`Actor::damage`: points off scores, capped so a score stays ≥ 1,
`take` says when it would not have; `mend` seconds) is read by `Actor::effective_stats` with the
status penalties, so every rule (and max HP through Toughness) sees it. `world/health/disease.rs`:
`World::expose(actor, disease, by)` (**the one way to expose**: a check, then `infect`; never
for Purity of body nor for a type whose `immune` holds the diseases' status, nothing rolled),
`World::infect` (rolls the incubation; the dev `infect:ID`), `World::expose_to(actor, source)`
(eating a rotten corpse calls `expose_to(player, "rotten_food")`, `world/health/eat.rs`),
`World::wade` (called from `player_moves` with the step's seconds: one draw out of 360 000
unless sure), `World::disease_turn` (onset: `afflict` Diseased; progression: a check, damage in
stat order then `hp` through `hurt` (`Harm::Spared` unless it `kills`), hp cut to the new
max, death by Diseased for a disease that `kills`),
`World::end_disease` (recovery and cures; Diseased ends with the last showing one). `live` steps
to `disease::until_next` (disease turns and mending a point a day while none shows) and runs
`disease::pass` then the due turns after the effects at each moment. `World::healing_rate` takes
the min with `Diseases::regen`; `World::cure` also ends diseases by their `cured_by`. Messages
are `Event::Disease { actor, disease, news: DiseaseNews::{Onset, Worse(n), Recovered} }` (onset
and symptoms `say`, recovery `note`s; a batched rest turn with an onset or symptom stops the
batch). Presentation: Diseased via `own_effects`, `PerceptionView::own_diseases` (known ones:
the character screen's `Diseased` row, the `stats` dump layer). Saved and hashed.
Tests: `check.rs`, `disease.rs`, `content/disease.rs`,
`world/health/disease_tests.rs` (custom content with extreme stats). A health test rigs a check
at its edge, made by 0 or failed by 1 (`test_support::rig_check`), so a modifier left out of the
rule shows; a chance at its edge, the draw just under it or on it (#2931).

Treating oneself (#549): the Heal skill's use. `crate::heal` holds
what may be treated (`Ailment::{Status, Disease}`, `treatable` in status then disease order,
`may_treat`, `own` and `of_allies` for `PerceptionView::own_ailments`, `noun`: a disease's name
once known, else "sickness"); `world/health/heal.rs` the try (`World::heal`, dispatched from
`player_acts`; the patient the player or, with `heal:ID:DIR`, the ally beside them that way,
`allies_beside`, #915: the healer's check, the patient's effect; the snapshot's `ally_ailments`
are the allies' list, computed each turn; `kind_of`
maps it to `ActionKind::Heal`, so a status may block it). A status is treatable by its `treat`
table (`content::Treat`: `difficulty`, `per_degree`, `stops`, `made`, `failed`): `stops` (bleeding) ends it through `ended` on a made check and
lets a failure be retried (as does every ailment: no try is spent); without it (poison) a made check lowers the severity a degree (ending
it through `ended` at none); any failure may be retried at once (#1012: the one-try rule went). A shown
disease is treated against its own `difficulty`: made, `streak + 1` while that stays below
`world/health/disease.rs::recovery_of` (Fever-proof's adjusted recovery; the one helper
`disease_turn` uses too), else `left` raised to the disease's interval (within
`longest_wait`, so `is_valid_for` holds). The ability is
`Ability::Heal` (`Aim::Ailment`, `Unavailable::NothingToTreat`); the game's choice of what to
treat is the one dialog (`ui/step_dialogs.rs::treat_dialog`). Tests: `world/health/heal_tests.rs`, the parse
cases in `content/status.rs`.

Magical healing (#1741): every heal of hit points by magic goes through
`World::heal_by_magic(id, back, events)` (`world/health/magic_heal.rs`): the hit points, never past
the maximum, then `World::cure_by_magic`, which is `World::cure` with `status::MAGICAL_HEALING`
(Bleeding's `cured_by` lists `magical_healing`), so every degree ends even when the heal gives back
nothing; the player hears the status's `end` line through its event, a creature the player sees
is said by its `seen` word ("The kobold is no longer bleeding."). Its callers: `spell_heals`
(Cure wounds, Mend, Benison, a creature's heal on the player), `creature_heals`, `rebound_heal`
(a heal's backfire), `leech`, `cast_feast` (Grave feast), `lay_on_hands`, Horn of plenty's hit
points (`horns_grace`), the healing potions (`Draught::Heal`; `Draught::cure_means` adds the means
for the item text and the wiki), and an outcome's `heal` (springs, altars). A heal that would find
the target whole still goes on while `World::cured_by_magic` has something to end (Cure wounds,
Benison, Grave feast). The Phoenix's rising (`World::rise_from_ashes`, the sign's and Twice-born's)
calls `cure_by_magic` itself, and the priest's prayer for wounds ends Bleeding by its own rule.
Mundane healing is not routed there: resting and natural healing, a creature's `regen`, the Heal
skill, Vigour (`World::heal_player`), and what eating gives back. Tests:
`world/health/magic_heal_tests.rs`.
