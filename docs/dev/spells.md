# Spells

Developer notes for working on this part of Ascmearc; the rules it implements are in
spec/11-magic.md ("Spells"), the approved magic design `docs/design/magic.md`, and
the spell scaling design `docs/design/spell-scaling.md` (its slices S0 to S6, tracker #759).
Keep it current with the code, as CLAUDE.md says.

The spell system is built in waves (design §13). This file covers what is built: the **data
foundation** (#394: the cost table, the spell files, the tags; spell levels,
#748, since #2903 the spell difficulty), the **one cast path** (#395: cost, reach, dice,
resolution, the shapes, the casters' spells), **learning**
(#396: the learned set, study, the check, mishaps; "Learning" below), the **first spell list**
(#397: the spells, their scrolls, the classes' guaranteed spells; "The first list" below),
**wands** (#398; "Wands" below), **rods** (#399; "Rods" below), the **Spellcraft talents**
(#400; "Talents" below), and the cross-checking pass (#401; "Balance" below). Not to be
confused with `content/spell.rs`, the bursts and bolts scrolls and traps cast, whose code the
cast path shares.

- **Spell difficulty** (#2903, the spell difficulty design `docs/design/spell-difficulty.md` §4
  and §10, slice 1; it replaced the spell level of S1, #748): every spell has `difficulty = N`,
  required, 1 to `MAX_SPELL_DIFFICULTY` (78; the loader refuses any other and refuses `level`),
  written day one as 8 + the level it replaced (the calls as §4 sets them: Call of the wild 17,
  Call of the forest 30, Call the elements 40, their `mana` given outright so their cost stayed).
  It is the **target number of the cast check** (`MiscastRules::difficulty`), and every other
  reader reads it through its own data (`content/difficulty_curve.rs`, `DifficultyCurve`: points
  `[[difficulty, value], ...]`, straight between them, level outside): the **base mana**
  (`[mana] curve` of `data/spells.toml`, `[[8, 4], [12, 4], [78, 70]]`, `SpellRules::mana_curve`:
  every spell to difficulty 12 is priced as one of 12, so a starting caster's pool buys four to
  eight casts of a cantrip, #1264; default one a point above 8, at least 1, without the table),
  the **study time** (`data/study.toml` `turns`), the **learning experience**
  (`data/experience.toml` `[spell] xp`), the **backfire's dice** (`data/miscast.toml`
  `backfire`, `backfire_full`), the **scroll check** (`data/rules/decipher.toml`), the kits'
  `below_difficulty`, and the menus' order (`Content::spells_by_difficulty`); the study check
  reads it plainly ("Learning" below). The difficulty is never shown in the game (the
  grimoire and wand lines lost their "(level N)"); the wiki states it. A spell of difficulty 8
  or 9 is a cantrip (a spell's own `mana` replaces the base, Identify's; Burning hands and Grave
  breath pay the cone price at the floor, 6, #1264). Nothing checks how much a spell does
  (decision 16): authors write the strength they intend.
- **Ladders and hooks** (S2, #749; the spell scaling design §4, §6, §7, decisions 2 to 8, 12, 14
  to 16): a spell's growth is written in its own file as **ladders** (`[spell.grows]`,
  `content/spell_ladder.rs`), and talents and items act on it through **six named hooks**
  (`content/spell_mod.rs`'s `SpellMods`, summed by `Actor::spell_mods`, `world/magic/spell_mods.rs`;
  read by `world/magic/spell_rung.rs` and the cast path). Nothing of the caster's level grows a
  spell: there are no dice by the caster's level, no lift, and no `[spell.scales]` or
  `max_range`/`max_length`/`max_radius` keys.
- **Data**:
  - `assets/data/spells.toml` (`SpellRules`, `content/spell_def.rs`): the cost table:
    `[shapes]` (cost percents: `ray`, `bolt`, `touch`, `self`, `cone`, `line`, and `burst` a
    list by radius whose length is the largest radius, at least one: `shape_cost` indexes it);
    `[resolution]` (`attack`, `auto`, `area`, `touch`, each `{ cost }` in percent). Unknown
    keys are refused by the parser; nothing bounds the percents (#1205). Every check refuses
    with a `ContentError`.
  - `assets/data/spells/` (`SpellData`), one `[[spell]]` file each, the format, the ladder
    grammar, and the authoring conventions (templates, not checks: §6.4) in its `README.toml` (a
    comment-only file, like the classes'). Read by `ContentFiles::table("spells")`
    minus `data/spells.toml` itself, so campaigns may add spells; a spell without the cost table
    is an error. Ids are `SpellId` indices in path order and enter the content fingerprint (saves
    name them: `Actor::spells`); a spell file added, removed, or renamed changes saves.
  - **Components** (#2818; the spell components design §3, §4, §11, §12;
    `content/spell_component.rs`, tests `world/magic/component_tests.rs`): every spell file has
    a required `components` list of `"verbal"` and `"somatic"` (at least one, each once; sorted
    into `SpellData::components`, `Component::ALL`'s order). A status's `denies` lists the
    components it refuses (Silenced and Engulfed `verbal`, Webbed `somatic`;
    docs/dev/status-effects.md); `Effects::denying(content, &def.components)` is the one
    reading: `Ability::unavailable` gives `Unavailable::While(status)` for a spell (so
    `World::cast_spell` refuses it at no time, "You cannot cast Spark while silenced.", and the
    menu greys it), and `World::affords` skips it for a creature (its AI never picks it, nor
    closes to its reach). `blocks = ["cast"]` still refuses every spell (Raging, Swallowed).
    **The free hand** (#2823, §8; `world/magic/free_hand.rs`, tests `free_hand_tests.rs`): a
    `somatic` spell needs a free hand (`Actor::hands_full_for`, docs/dev/equipment.md "The free
    hand"); after a denying status `Ability::unavailable` gives `Unavailable::NoFreeHand` ("your
    hands are full"; `World::cast_spell` says "Your hands are full: Spark needs a free hand.",
    no time, no mana), and `World::affords` skips it for a creature. Spell in hand and
    Shield-hand signs (#2826, §10) free a hand that holds a weapon or a shield
    (docs/dev/equipment.md "The free hand"). Two shields' old
    spell-failure chance retired with it (docs/dev/weapon-skills.md).
    Scrolls, wands, and rods have none. A spell with `corpse` shows M (its corpse the material).
  - **Materials** (#2825; the design's §9, §12; `SpellMaterial` in `content/spell_component.rs`,
    the rule `world/magic/material.rs`, tests `world/magic/material_tests.rs`): an optional
    `material = { gem = N }` or `{ herbs = N }` (exactly one, above 0, never beside `corpse`;
    `SpellData::material`). `Actor::material_picks` is the one reading of the pack: the least
    valuable loose gem (`Stack::gem`) whose `Stack::value` is at least N (ties: the first), or N
    herbs (`herbs.toml`'s objects) from the biggest stack down (ties: the first). None:
    `Ability::unavailable` gives `Unavailable::NoMaterial(material)` after a denied component (so
    `cast_spell` refuses it at no time, and the menu greys it). Spent in `World::pay_cast` for
    `Pay::Mana` only, after the check (`World::spend_material`; a fizzle returns before it), one
    `crumbles_to_dust` line per stack taken, named as the player knows it. Creatures, scrolls,
    wands, flasks, and powers never ask for it. `PerceptionView::own_spell_material` gives the
    menu's description the material and the casts the pack holds it for
    (`Actor::material_casts`), a gem's count only with Gem lore (`appraisal().gems`); the tag
    shows M.
  - Arcane training, the wizard's, is `skill { decipher_script, 10 }` (#988, #1270).
  - `mana_level = 60` in `data/experience.toml` (the last level), and the
    damage types `force` and `necrotic` at the end of `data/damage_types.toml` (non-physical:
    `Choice::Element` offers them, so Elemental ward may be taken for them).
- **Base rolls** (`spell_def::base_roll`, for `damage` and a heal's `[spell.effect] heal`): a
  `Roll` (`dice/roll.rs`, S0) that never rolls below 0 (a negative roll would turn harm into
  healing). Nothing else bounds what they roll (decision 16).
  **Every damage spell's dice are doubled** (#1101, the owner, 2026-11-06: casters were far too
  weak): `1d4` is `2d4`, `4d6` is `8d6`, in the base and in every `[spell.grows]` rung, flat
  bonuses unchanged; heals and summons were left alone. Numbers quoted below and in older
  sections are from before it. Scrolls and wands read the same rows and doubled with them;
  traps carry their own `damage` (the `spell` there is only the effect shown) and did not;
  their damage grows by the level's danger instead (`[trap.grows]`, #1165, docs/dev/traps.md),
  in rungs read by the same `spell_ladder::parse_rungs` as a ladder's, `AT` a danger there.
- **Ladders** (`content/spell_ladder.rs`: `Ladder { stat, rungs: Vec<(u8, RungValue)> }`,
  `RungValue::{Roll, Cells, Degrees}`, `Ladder::parse(text, Unit)`, `rung_at(score)` (how many
  rungs are at or below the score), `value(rung)` (`None` at 0, the base), `words()` (the wiki's
  `Intelligence 13: 3d6, 16: 4d6`), `Display` as data writes it, `MAX_SCORE` 40):
  one string, the stat's id then `AT VALUE` rungs separated by commas, `AT` strictly
  ascending (`rung_at` counts them). `SpellData::grows: Grows { damage, heal, count, jumps, range, length, radius, degrees }`, each
  optional (`Grows::roll`, `reach`, `named`). `spell_def::grows` checks them against the
  spell's `Bases` (§6.3): a ladder only for a dimension the spell has (`damage` a damage roll,
  `heal` a heal, `range` a ray, bolt, or burst, `length` a cone or line, `radius` a burst,
  `degrees` a buff or a hex; another would never be read), and an `arcs` spell's `count` in
  whole numbers. **No check reads how much a rung does** (decision 16; #1205 took out the
  rest: rungs that never weaken, the engine's limits, at most 8 rungs). Casting clamps reach
  to the engine's limits (`MAX_REACH` 20, a cone `MAX_CONE` 5, a radius the burst table's
  length; `world/magic/spell_rung.rs`). The wand's and the
  scroll's `rungs` are checked against the roll ladder's length where they load
  (`content/wand.rs`, `content/scroll.rs`).
- **Other checks** (`spell_def::resolve`; #1205: only what the code needs, ids that resolve,
  and fields that would otherwise go unread): `difficulty` 1 to 78; `Resolution::fits(shape)`
  (`area` exactly for the area shapes, `touch` only for touch, `attack` for ray and bolt,
  `auto` for any single target); the base reach each shape has exactly (`range` for ray, bolt,
  burst; `radius` for a burst; `length` for a cone or a line), required, any size (casting
  clamps it); `range = 0` (about the caster) only on a damage or heal burst, a heal over an
  area only about its caster, and then no `range` ladder; `casts` at least 1 (a cast's time
  is its price times it); a `damage` spell has `damage`, and only it; `aim` (a stat id,
  default Dexterity) only on an `attack` or `touch` damage spell; `[spell.effect]` holds only
  its kind's and shape's fields (heal: `heal`; buff, hex, and damage: `status`; cleanse:
  `cures`, `diseases`; ...), the statuses known, a hastening status only a buff's (creatures
  never step quicker than their type: a rest's batching counts on it); a summon on `self`
  with `auto`, its `creatures` not empty, known, and never the player; `identify`, `blink`,
  `weather`, and `rite` on `self`; `unlock` on a `utility` `touch`; a `zone` on a burst or a line; `arcs` on a ray, bolt, touch, or
  line of a type that arcs; `seeking` on a ray or a bolt; `shove` only `false`, and only on a
  spell whose type shoves; `corpse` and `rise` where they are read
  (`corpse_fits`); `familiar = { tier }` on a summon only, never beside `summon` or `rise`
  (`world/magic/familiar_spell.rs`, `docs/dev/familiar.md`); `[spell.cast]` (`SpellLook`): `effect` only for a shape cast at a
  distance (none: nothing drawn), a `noise` loudness at most `MAX_LOUDNESS`,
  `blast`/`heat`/`frost` only for a burst and checked by `Burst::new` (not both, `frost` at
  most `ice::MAX_MM`); its effect against `data/effects.toml` once effects load
  (`spell_def::check_effects`: burst and cone a burst's, ray, bolt, line a bolt's). A spell
  of a kind with nothing in `[spell.effect]` simply does nothing; nothing bounds `casts`,
  `mana`, `leech`, `push`, `arcs`, minutes, hours, cells, or a severity.
- **Pure helpers**: `SpellRules::shape_cost(shape, radius)`, `ratio`, `mana(spell, armour)` (the
  cost, below); `SpellData::roll` (the base roll, harm or healing), `roll_at(rung)` (the
  ladder's roll at a rung, before any hook; the wiki's scroll and wand columns), `tags`,
  `aimed`, `base_range`, `trained_stats` (its ladders' stats, Intelligence when its roll has
  none: what a cast trains).
- **The hooks** (`content/spell_mod.rs`, `world/magic/spell_mods.rs`; the spell scaling design §7.1):
  `SpellMods { rungs, scroll_rungs, wand_rungs, reach_rungs, degree_rungs, sides, dice, bonus,
  reroll, riders, cells, radius_cells, degrees, cost, time, to_hit, threat }` (the last three
  the spell value's alone, #3359, and `rungs` the worn items' alone, #3112: no talent writes them), `SpellMods::add` (riders of a status
  merged, `merge_rider`). `SpellMod { mods, when }` is one source with its tag filter
  (`fits(tags)`: any tag, or every spell without one). Talents: `MagicEffect::SpellMod(SpellModSpec)`
  (`{ kind = "spell_mod", sides = 1 }`; a `rungs` field is refused at load), checked by `SpellModSpec::check` (something to do, the
  rider's status known and its severity 1 to `MAX_SEVERITY`, `when` tags known schools, kinds,
  shapes, damage types, or spell ids (`tags` ends with the spell's own id: Old craft's), `cost` a percent, and on a talent chosen for a school or an element
  no `when`: the choice is its filter), resolved into `MagicMods::spell`
  (`MagicMods::spell_mods(tags)` sums them). Items: `Effect::{SpellRungs, SpellBonus,
  SpellSides, SpellDice, SpellReroll, WandRungs}` and `SpellReach` (cells), `SpellDuration`
  (degrees), worn, unidentified too, with no tag filter (no shipped affix needs one; one is a
  field on the affix when it does). `Actor::spell_mods(content, spell)` is the one sum of
  the two and the caster's **value** in the spell (`Actor::value_mods`, "Values" below; the
  caster style's `Benefit::spell_mods` joins in `Actor::spell_mods_in_style`,
  docs/dev/caster-styles.md; the schools have no tables, #1263). `spell_mods_by(content,
  spell, by)` and `spell_mods_in_style_by` take the `CastBy`: the value joins an own cast only,
  never a scroll's or a wand's (`Cast::settle` passes its `by`; `spell_roll(by)` too). `cost` is the one field beside the six: School
  focus's percent, summed into `spell_mana_percent` in `Actor::spell_base` (the decision of this
  slice: the design's §7.2 writes School focus as a `spell_mod` with a cost, so the struct
  carries it rather than a seventh effect kind).
- **The rung** (`world/magic/spell_rung.rs`): `CastBy::{Own, Scroll(rungs), Wand(rungs)}` (`pub`, for
  the menu's S4); `Actor::spell_rung(content, spell, by, mods)`: an own cast `climb`s (the
  rungs the effective score reaches, `Actor::effective_stats`, plus `mods.rungs`); a scroll's
  or a wand's is its own rungs plus `scroll_rungs` or `wand_rungs`, no stats; never below 0 nor
  past the ladder's length. `Actor::spell_roll(content, spell, by)` is `roll_at(rung)` with
  `grow(sides).more(dice).plus(bonus)` (`PerceptionView::own_spell_roll`, the dumps; the menu in
  S4); `spell_reach` (the base range or length climbed by stats plus `reach_rungs`, then
  `cells`; the radius on its own ladder plus `radius_cells`; clamped only to `MAX_REACH`, a
  cone `MAX_CONE`, the burst table's length; a touch 1); `spell_degrees` (the base severity
  climbed, plus `degrees`, at least 1; the status's `max` holds it in `Effects::add`);
  `spell_to_hit` (the `aim` stat's modifier plus the worn `spell_to_hit`, of the Magus, plus
  the value's `to_hit`), `item_spell_to_hit` (a scroll's or a wand's: Dexterity's alone),
  `spell_threat(content, spell)` (22 less Baleful's and the value's `threat`, never below
  `combat::THREATS`' floor). The dev `progress` layer's `fireball rung
  2/4 (In 16; +1 worn)` (the worn items' `spell_rungs`).
- **The one cast path** (`world/magic/cast.rs`, `World::cast_spell` from `Action::Cast`; decisions the
  design left open are under "Choices" below):
  - **Cost**, the one hook `Actor::spell_cost(content, spell)` (decisions 1 and 10): `SpellRules::mana` (`[mana] curve` at the difficulty, or the spell's own `mana`, ×
    `shape_cost(shape, its own radius)` × the resolution's `cost` ×
    (100 + `Actor::spell_hindrance`: for a spell with a somatic component the armour hindrance,
    `Actor::armour_spell_cost`, else 0; `world/magic/hindrance.rs`, #2820: each worn or held
    piece of a `[somatic] classes` item class hinders `per_kg` tenths of a percent a kilogram
    of its real weight, less its own Mage-wrought `spell_ease` in whole points, never below 0,
    less its armour skill's `hinder` percent, #2822, summed and rounded down once) / 100³,
    rounded to the nearest once, at least 1), then `MagicMods::spell_mana_with`:
    `spell_mana_percent` (Brimming +10) plus School focus's cost for a spell of
    its tag (`MagicMods::spell_mods(tags)`) and the value's `mana_off` (the `cost` field of
    `value_mods`, negative), rounded down, at least 1: what is asked (`Actor::spell_base`, a
    `talent::ManaPrice` whose `full` is the table's price with the value's percent alone, what
    `World::spend_mana` is given), then `Actor::mana_cost` (Frugal caster and the worn
    `mana_cost`, of Thrift, summed) inside `spend_mana`, where the one cap of every cut holds
    the result to at least `full` less `talent::MAX_MANA_CUT` (50 %, #3038). `ability::spell_unavailable(actor, content, spell)` is
    `Unavailable::NoMana` against it; `PerceptionView::abilities` and the cast ask it. Mana is
    spent only once the cast is sure to go off.
  - **Settled once** (`Cast::settle`): the hooks summed once (`Actor::spell_mods`), then the
    roll at the rung of who casts it (`Pay::Mana` an own cast, `Pay::Scroll(item, rungs)`,
    `Pay::Wand(item, rungs)`), its `reroll`, its `riders`, the caster's `Reach` and `degrees`.
    Nothing holds any of them (decisions 4 and 16).
  - **Reach**: `Actor::spell_reach` → `Reach { range, radius }` (above). A burst still costs by
    its own base `radius`.
  - **Dice**: `Cast::roll`, drawn with `Cast::reroll` (`Roll::roll(rng, reroll)`: a die at or
    below it drawn once more, that draw standing): a burst's and a line's through
    `Burst::reroll` and `Bolt::reroll` (0 for a trap's), a cone's directly, a single target's
    through `reflect::Shot { dice, reroll }` into `Profile::reroll` (0 for every blow) so a
    critical repeats the whole roll stage. A heal rolls the same way. The mishap backfire casts
    the spell's base, no hooks (`learn.rs::backfire_spell`).
  - **Kinds**: buff (its status on the caster), heal (self: the caster, refused when whole;
    touch: the creature at the adjacent cell, or the caster; an undead there is struck instead,
    "Healing harms the undead" below), cleanse (as the placeholder's),
    hex (the hostile the player sees at the cell, `hex_target`), utility (Identify, below;
    any other: nothing yet), damage
    (by shape: `Shape::Burst` → `burst_center` + `cast_burst`; `Line` → `bolt_line` +
    `cast_bolt`; `Cone` → `cast_cone`; `Ray`/`Bolt`/`Touch` → `cast_single`). A damage spell's
    `effect.status` and the cast's riders (merged, a status of both its severities added) fall
    on everyone it hit who lives (`spell_lands`); nothing on a miss. `Cause::Spell(SpellId)` for
    a death by one's own spell.
  - **Resolution**: area through `World::spell_hurts` (Evasion via `World::evaded`, then
    `World::spell_strikes`); auto through `spell_strikes` with a plain hit; attack and touch roll
    `combat::strike` with `Profile::bare(Attack { damage: roll, to_hit: the `aim` stat's modifier
    for an own cast (`Actor::spell_to_hit`), the Dexterity modifier for a scroll or a wand,
    threat `Actor::spell_threat` for an own cast (22 less Baleful's, carried by
    `reflect::Shot::threat`, a reflection keeping it) and 22 for a scroll or a wand, crit ×2
    }).with(benefit)` against
    `combat::Target::bare(target_against(target, missile).defence)` (no Protection; the strike's
    damage, crit included, is then resisted in `spell_strikes`, nothing holding it). The
    `benefit` (#571) is the caster style's (`Actor::spell_skills`: no weapon skill, #1263,
    docs/dev/caster-styles.md; the style the spell is cast in, decided
    once a cast, `world/magic/cast_style.rs`: Battle caster in armour that hinders casting, else
    Toucher for a touch, Sniper for a ray or a bolt (#1251); `Benefit::at_distance` adds Sniper's
    far benefits from `[spell_attacks] far`), for a cast paid in mana of a spell that
    `rolls_to_hit` only; then `World::spell_practised` fires their triggered abilities
    (`resolve_triggers`); the marks are the cast's, once, at its end (`World::practise_cast`). A scroll or a wand
    keeps the bare roll (docs/dev/weapon-skills.md "Caster styles"). `spell_strikes` is the one
    place a spell's blow lands: the event (a miss too), provoking, the resistance, blood, the
    hurt, the wound. `cast_single` settles the caster's side once (`reflect::Shot`: dice,
    to-hit, effect, spell skills) and strikes through `spell_attack(by, target, source, shot)`, the one place a
    single target's roll is made.
  - **Spell reflection** (#566, `world/combat/reflect.rs`): an attack or touch roll whose miss
    `Defence::why_missed` put down to the target's **Shield** raises the `spell_blocked`
    trigger for the target (`World::spell_blocked`, through `weapon_trigger`). A
    `reflect_spell` effect (Spell reflection, Sword and Board 10) marks the reflector while its
    `per_turn` count allows (`Reflections`, transient, cleared in `spend_actions`), and
    `cast_damage` then casts the same `Shot` back (`World::turn_back`): said first, from the
    reflector's cell back along the cells the spell flew through (they were empty), its own
    attack roll against the caster's Defence, the caster's roll, reroll, and to-hit, the
    spell's status and the caster's riders on a hit (`spell_lands`, by the reflector); no mana again, nothing for
    the reflector, and no one practises it (the `Shot` goes back without spell skills: no
    benefit, marks, or triggers). The reflected flight never raises the trigger (the mark): no ping-pong. A
    death by it is put down to the spell, as a death by one's own spell is. A caster's rays and
    bolts (`world/creatures/creature_cast.rs`, through `cast_single`) are reflected the same way.
  - **Geometry**: `spell::cone_cells(from, toward, length, opaque)` (exported as
    `ascmearc_core::world::cone_cells` for the aiming mode): cells within the rounded radius, in
    line of sight from `from`, not opaque, `dot > 0` and `2·dot² ≥ |v|²·|d|²` (45° either side),
    never `from`; drawn as `SpellShape::Burst { center: caster, radius: length }` over those
    cells (the renderer draws only an event's cells). A ray or a bolt is `bolt_line` cut at the
    first actor, drawn as `SpellShape::Bolt`; a `seeking` one (Magic missile) skips the actors
    short of the cell aimed at and is cut at the first at or past it, so it strikes the one aimed
    at and its effect is drawn through the others to it; a wall or its reach that stops it short
    of that cell leaves it striking no one (`cast_single`). The aiming line
    (`crates/ascmearc/src/ui/target.rs`) lets creatures stand in a seeking one's way, and a
    creature casts one past its friends (`creature_cast.rs::reaches`). A spell without an `effect` pushes no
    `Event::Spell` (`cast_burst` and `cast_bolt` skip an empty one).
  - **Determinism**: draws, only when they arise: the attack roll (two dice, a why-missed draw,
    a confirmation) and the damage dice for a single target, one draw a die in group order and
    one more for each die the reroll hook sends back; one roll for an area, its targets in
    ascending actor id. A buff, hex, cleanse, or rider draws nothing.
  - **Saves**: costs and reaches are derived, never saved; a spell is a `SpellId` (an index,
    in the content fingerprint, #397).
- **Creatures' casts** (#1102, `world/creatures/creature_cast.rs`, docs/dev/creatures.md "Casters"): a
  `combat = "caster"` creature casts its type's `spells` through the same pieces: `Cast::by_creature`
  (reach, roll, degrees at its stats, `Pay::Creature`, `CastBy::Own`), its mana spent first with
  `Actor::spell_base` through `World::spend_mana`, then the shared strikes (`cast_burst_at`,
  `cast_bolt`, `cast_cone`, `cast_single` with the caster's id) and `spell_lands`. Its casts
  train nothing (`practise_cast` returns for any pay but mana). Not
  for creatures (refused at load, `content/creature_spells.rs`): zones, corpses, the open sky,
  pushes, charms, ground- or tag-bound hexes, heals not by touch, summons, cleansings, and
  utilities.
- **Miscasts** (#1271, #1288; fizzles #2819; `world/magic/miscast.rs`, `content/miscast.rs`,
  tests `world/magic/miscast_tests.rs`, `world/magic/fizzle_tests.rs`; the design
  `docs/design/miscasts-review.md`, of which #1288 is §10 PR 1; fizzles: the spell components
  design `docs/design/spell-components.md` §6):
  - **Data**: `data/miscast.toml` (`MiscastRules`: `stat`, `armour_percent`,
    `rank_ease`, `die` (a `Dice`, `"2d12"`), `per_margin`, `safe_below`, `backfire` and
    `backfire_full` (`BackfireDice`: `from`, `every`); optional: without it
    no cast checks and nothing draws) and
    `data/miscasts/` (`Miscast`, one `[[miscast]]` a file, `README.toml` the format: `from`, `to`
    (left out on the last only), `message` (the player's), `seen` (a creature's, `who` the
    caster, `{who:The}`: a line of data keyed `miscast:<id>.seen`, `docs/dev/localization.md`
    "Lines of data"), `fizzle` (default false), `effect`). The lines (#1292, the design §8) vary by row, never a number, and are
    said before the effect, so each stays true whether or not it lands (a drain resisted, a
    swap with no one near, a value already 10): what was lost follows
    from the engine (a stat's `drop_news` or `drained_message`, a status's `start`, the
    backfire's whom, the value and the forgotten spells). The loader orders the table by `from` and refuses a gap, an overlap, a
    closed last entry, an open one before it, and a `seen` naming any role but `who`, or none. The effects are the
    mishaps' (`MishapEffect`, `content/learning.rs::resolve_effect` shared, with `miscast`
    true): the miscast's own kinds `harm` (`dice`, `damage`), `stat_damage` (`stat`, a stat id
    or `random`, and `points`, at least 1; #1290), `refund`, `twice`, `swap`, `boon`
    (`status`, `severity`), `noise` (`loudness`, 1 to `noise::MAX_LOUDNESS`), `zone` (`zone`, a
    `ZoneKind` id, `radius` 0 to 20, `turns` at least 1), `value_loss` (`points`, at least 1),
    `forget` (`spells`, at least 1, or `all = true`), `portal` (`gate`, a creature id), and
    `backfire`'s `full`, which the
    study's table refuses; `drain`'s `times` (at least 1, default 1: the draw and the check made
    that many times, the study's too); `learn`, which the miscast's refuses. **The whitelist**
    (`content/miscast.rs::check_protected`): an entry `MiscastRules::protects` (its `to` below
    `safe_below`) is refused with `backfire`, `drain`, `forget`, `summon`, `portal`, a `fire` zone (a
    `value_loss` is allowed: it never forgets), or a `status` or
    `boon` whose `StatusDef` has `damage` or `mana_damage`; an entry it does not protect is
    refused with `fizzle`. Spellcraft's `cast` and `ward` benefits
    (`skills::Effect::{Cast, Ward}`, `data/skills/`) and `StanceDef::miscast`
    (`data/stances.toml`).
  - **The hooks**: the check is made as the cast is paid, before the spell's own draws:
    `World::check_cast(caster, &cast)` rolls it and keeps the entry a failure lands on in
    `Cast::checked`, returning whether it is a `fizzle`. The player's: `World::pay_cast`'s
    `Pay::Mana` arm, after `spend_mana`; a fizzle returns false there, so the kind's code ends
    the cast as a scroll that is not made out (time spent, `done`), and `World::cast_spell`
    skips `train_spell` and `practise_cast` (`Cast::fizzled`). The creature's:
    `World::creature_casts`, after `spend_mana`; a fizzle skips `creature_spell_does` (its kind's
    match, split out so the echo reuses it). Then `World::after_cast(caster, &cast, aim)` takes
    the entry and applies it (`Aim::Player(target)` after the spell went off and trained;
    `Aim::Creature(on)` inside the held lines of a far cast), nothing for a dead caster. A
    scroll's (`read_cast`), a wand's (`wand_cast`), a flask's, and an echo's casts (`Pay::Creature`
    through `perform`) never check. Moving the check before the effect moved no stream: the
    draws are keyed by name (`miscast/check/{key}`, `miscast/total/{key}`).
  - **The check** (`Actor::cast_bonus`, `Actor::cast_difficulty`, `check::roll`): the stat's
    modifier + `VigourMods::check(stat)` + `skill_effect(Effect::Cast)`, against
    `MiscastRules::difficulty(difficulty, spell_hindrance, value)` (the spell's difficulty) (a spoken-only spell's hindrance is 0), `value` the caster's
    `Actor::spell_value` (10 for a spell it does not hold: a creature's), less `rank_ease` for
    each whole 10 points of the value above 10, level from 100. No sure ends (`check::makes`, #2578): a bonus that reaches the difficulty on a natural 2
    never miscasts.
  - **The total** (`World::miscast_total`): `die.roll`, + `per_margin × by` −
    `Actor::miscast_ward` (`ward` + the stance's `miscast`), at least 1; `miscast_entry`
    (`world::magic::miscast::entry_for`) finds the entry covering it.
  - **The entry** (`World::miscast`, any caster): the message (the player's, or `seen` with
    `who` when the player sees the creature, said by its key), then the effect: `afflict`, the mana cut,
    `teleport_away` ("Teleports"), a stat mark off or on, `drain` (`times` over), `stat_damage`
    (`miscast_stat_damage`: a `random` stat draws `below(6)`, then `StatDamage::take` against the
    score, never below 1, hit points and mana cut to the new maxima, never below 1, and the player
    told `stat_deeds::drop_news` when a point was taken; it mends a point a day through
    `disease.rs`'s `mending`, which needs no disease), a summon at the first free cell around the
    caster (its type's faction), `harm` (`dice` through `World::resisted` of `damage` or the
    spell's type, then `hurt` with `Harm::Place`; for a protected entry at most `hp − 1`),
    `refund` (`Actor::spell_cost` back, to the
    maximum), `twice` (`Cast::by_creature` of the same spell, `Pay::Creature`, through `perform`
    for the player or `creature_spell_does` for a creature: no mana, no training, no check),
    `swap` (one `World::teleport` of both; a creature caster's list leaves the player out), `boon`
    (the caster or someone near), `noise` (`World::sound_at` of a `SoundKind::Thunder` at the
    loudness, on the caster's cell), `zone` (`World::lay_zone_around`, `zone.rs`: the dev
    zone's cells, `burst` in line of sight, by the caster, no harm, none on the overworld),
    `value_loss` and `forget` (`world/magic/forget.rs`, below), and
    `backfire` (`backfire.rs`, #1291: at the spell's base roll, or with `full` the cast's own;
    a damage spell as a burst around the caster; a hex on the caster at the cast's degrees; a
    heal mends the nearest actor hostile to the caster that it sees (`nearest_hostile`:
    Chebyshev distance, then actor id; the player's sight is the perception snapshot, a
    creature's `sees_now`), said by name; a buff on that hostile at the cast's degrees; a summon
    call brings its count (at most its `most` and the free cells of its `spread`) of its pool
    beside the caster in `data/miscast.toml`'s `backfire_faction` (the berserk, `hostile_to_all`:
    hostile to the caster, the caster's foes, and one another; #1311; left out, their type's own
    faction; `MiscastRules::backfire_faction`, resolved at load), no ally, no summoner, no gear,
    on the level in play off the overworld; anything else, or any of these with nothing to
    land on, the fallback harm, `MiscastRules::backfire_dice`: `1 + (difficulty − from) ÷ every` d6 force
    by `backfire`, by `backfire_full` with `full`; Fireball's 4d6 and 6d6). "Near"
    (`near_caster`): actors on the caster's level within `near` (`data/miscast.toml`, 6) cells with a
    `clear_shot`, in actor-id order. `noise` and `zone` act only when the caster stands on the
    current level. A player who dies of it: `Cause::Miscast(spell)`.
  - **Value loss and forgetting** (#1289, #3359; `world/magic/forget.rs`, tests `world/magic/forget_tests.rs`; the
    design §5.1): `World::miscast_value_loss` sets the spell cast `points` lower, never below 10,
    its marks kept (`set_spell`; a spell at 10 is untouched). `World::miscast_forget` forgets the spell cast
    (`Actor::forget_spell`, the second writer of `Actor::spells`: a learned spell's entry
    removed, a class's spell (`MagicMods::has_spell`) written at **value 0**, which
    `knows_spell` and `spell_value` read as not known, so it leaves `known_spells`, the Magic
    page, the abilities menu, and casting); `spells = N` forgets `N − 1` more, each one
    `rng.below` over the rest of `known_spells` (menu order); `all` every spell known. A
    forgotten spell is learned again only from its grimoire (`learn_spell`, whose `new` is
    `!knows_spell`: value 10, no marks, and the spell's experience again; no guard against it, the owner).
    A creature's caster holds nothing in `Actor::spells`, so both do nothing to it (no draw).
    Rows: `stumble` (10 points), `falter` (20), `forgetting` (1 spell), `amnesia` (2), `blank`
    (all). The player is told after the entry's line what was lost by name ("You know Fireball
    less well than you did.", "You have forgotten Fireball and Haste."; #1292), nothing more
    when nothing was (a spell at value 10), so the entries' lines say only how it felt.
  - **The portal** (#1297; `world/levels/pit.rs`, tests `world/levels/pit_tests.rs`; the design §7.2–§7.3;
    `docs/dev/mapgen.md` "The Pits" for the floors): on the caster's level, in play,
    `World::open_pit` draws the Pit's integer `S` (`rng.below(u32::MAX) + 1`, again while taken),
    records `WorldState::pits[S] = Pit { from: the level, sealed: false }`, turns the first plain
    free cell within `[pit] mouth_reach` (`data/rules/tuning.toml`, 3) of the caster (walkable; no one on it; no stairs,
    door, chest, statue, grave, light, trap, hidden location, place, or flow) into `stairs_down`
    (`set_terrain`) and pushes a `StairsLink` down to `hellegeat@S:1` named "the Pit" (`levels.the_pit`), as
    `open_lair` opens a lair; then the gate comes to the first free cell around the caster but
    the mouth (`miscast_summon`'s `besides`). **Refused** (`World::pit_refused`) on the
    overworld, on a Pit's own floor (`is_portal_floor`), and with no plain cell: no draw, no
    record, the gate alone, and the entry's lines replaced by the refusal's ("The ground heaves
    but will not open, and a gate tears through beside you instead!", "The floor here is the
    Pit's already: …"; a seen creature's "The ground heaves beside {who}, and a gate tears
    through!"). Towns, hand-made levels, branch floors, and endless floors take it. A creature's
    portal off the level in play does nothing. **The way out**: `World::visit` makes a Pit's
    first floor with `entered_from` = its record's `from` (`WorldState::pit_way_out`), so a climb
    from the second floor makes the first with its `<` to the mouth, and climbing that arrives
    on the mouth (the `>` back to the floor left). **The orphan rule**
    (`World::drop_orphan_pits`, one line in `World::apply` after `forget_floors`): after an
    action that changed level, on a level that is no Pit's floor, a record whose `from` is no
    longer in `levels` or holds no `>` to its Pit's first floor is dropped (a Pit opened on
    Grundlēas, whose mouth was forgotten with the floor). No cap on Pits.
  - **The table** (#1288): 65 rows of two totals; the 35 below 71 protected. The four pit rows
    (`pit` 105–106, `pit_yawning` 113–114, `pit_roaring` 121–122, `pit_and_lords` 127–128) are
    `portal`s with a `rift`, an `abyssal_gate`, a `dire_gate`, and a `lords_gate` at the mouth
    (#1297, below). The nine gate rows (`rift` … `lords_gate`) `summon` their gates (#1295,
    `docs/dev/creatures/gates.md`): rooted creatures of the `gates` faction (`friendly_to_all`,
    #1316) whose summons come `loosed`; a gate the Pit's warden opens carries the warden's
    `faction_override` instead (`docs/dev/summoning.md`). Every row's words are the design's §8
    (#1292).
  - **Determinism**: two draws for the check, one a face of the die, then the effect's own
    (dice, a pick among those near). A portal draws its Pit's integer after the message;
    the Pits' records (`WorldState::pits`) are the one thing saved.
  - **Choices** (the issue's open points): creatures check too, with their own Spellcraft
    (every shipped caster has one) and Intelligence; the casting stat is Intelligence for
    every spell (data's `stat`); the mitigations are Spellcraft's `ward` (so skill affixes and
    talents' skill bonuses count) and the stance (Defensive softens, Aggressive and Frenzy
    worsen); the echo makes no check of its own (no chains); a summon is of its type's own
    faction (a gate's `gates`: hostile to the player's side alone, so at peace with a creature
    caster, whose own gate's `loosed` fiends still fall on it).
  - **Tests and fixtures**: the cast tests' fixtures load content without `data/miscast.toml`
    (`caster_tests::files`, `quiet`), so their draws and effects stay the cast's alone.
  - **Wiki**: `xtask/src/wiki/miscast.rs` (`miscast-chances.md`, `miscast-table.md`) on
    `wiki/src/miscasts.md`.
- **Choices** (design §14 and the issue's open points, decided here):
  - The attack roll's skill: rays, bolts, and touches aim with their `aim` stat (Dexterity unless
    the spell names another; none does), threat and critical at the blows' defaults, plus a
    caster style (#571; a school skill adds only to the learn and cast checks);
    Spellcraft does not aim spells (it has no benefit: learning is Decipher script's, #1270).
  - A critical rolls the damage again, and nothing holds it (decision 4).
  - S2's decisions (the issue's open points): **School focus's cost** is a `cost` field on the
    one `SpellMods` (the design §7.2 writes it so), not a separate effect; the hooks are six
    (rung, dice, roll, rider, reach, degrees), `cost` the seventh field beside them and not a
    hook of growth. **Affix names** as the issue lists them (`spell_rungs`, `spell_bonus`,
    `spell_sides`, `spell_dice`, `spell_reroll`, `wand_rungs`). **No tag filter on affixes** yet: no shipped affix needs one,
    and items sum into one table (`Mods`), so one is added with its first user. **The hex
    wands** (Sleep, Web) have no roll ladder, so their `rungs` range is 0 to 0 (the design's
    "the seven ship with `rungs = { min = 0, max = 2 }`" holds for the five that roll). **The
    reach a talent adds** is held only by the engine's limits (a cone at `MAX_CONE`): School
    focus on Burning hands is a cone of 4. **Trained stats**
    are the ladders' stats (Intelligence when the roll has none): a spell with no reach ladder
    (Burning hands) trains no stat for its reach.
  - A ray/bolt flies to the first creature on its line (a `seeking` one past those short of the
    cell aimed at, above); a hex (`ray`, `auto`) keeps the
    placeholder's rule, the creature seen at the cell aimed at.
- **Spells aimed at a corpse** (#999; the spell types design §7 entries 2, 29, 30;
  `world/magic/corpse_spell.rs`, tests `world/magic/corpse_spell_tests.rs`): `[spell.effect] corpse =
  "consumed" | "kept"` (`CorpseUse`) on a burst of harm, a touch that heals, or a `self` summon with
  `rise` (`spell_def::corpse_fits`, refused otherwise). `SpellData::aims_corpse`, so `aimed()` holds
  whatever the shape; `Aim::Corpse` ("a corpse you see"; `Ability::action_at` as a cell's);
  `Reading::aimed` for the read list, since a `self` spell's scroll has no range. The rules:
  `World::corpse_in_sight` (the player sees the cell, by the perception; the pile's top-most corpse
  stack; **no stage read**, decision Q10), `use_corpse` (one of the stack gone when `consumed`).
  Presentation: `PerceptionView::{corpse_at, corpses_in_sight}`, read by the aiming mode (the cursor
  starts on the nearest corpse, Tab cycles them, no last target, `Line::no_corpse` says "There is no
  corpse there."). Refused, with no time and no mana, with no corpse.
  - **Charnel burst** (`cast_damage`'s corpse arm): `within_reach` as its reach check (the caster's
    own cell allowed: no one is spared), then the burst at the cell with `origin = center` (no flight,
    no `burst_center`), `World::spill_corpse` (a kill's spatter by the corpse's creature).
  - **Grave feast** (`cast_feast`, ahead of `cast_heal`): `effect.mana`, a roll to 500, on a heal.
    The caster's own: nobody on the cell is touched. Refused beyond a touch and when neither pool has
    room. The heal's roll, then the mana's, on its keyed stream.
  - **Rouse the dead** (`cast_rise`, ahead of `cast_summon`; `docs/dev/allies.md` "The risen"):
    `effect.rise = { most, minutes, hit_points, berserk, berserk_faction, berserk_message }`,
    refusals in this order: no allies data, the overworld, no corpse, a `unique`'s, no free cell, the
    cap. Then one `below(100)` against `berserk`, whatever it is. `Grows::degrees` and
    `base_degrees` read `rise.minutes`. `count` and `roll()` are none: one corpse, one creature. No
    alignment deed, no caster level.
- **The first list** (#397; design §7, §8; tests `world/magic/spell_list_tests.rs`):
  - **Spells are data**: `SpellId` (an index in path order) is the one spell type.
    `Action::Cast(String, _)` names the spell by its
    data id (`use:ID[:X,Y]`: any `use:ID` that is no birth sign or class active, parsed without
    content; an unknown one is refused by the rules, "You have no such ability."). The
    `Ability` methods that need a spell's shape or id take the content (`aim`, `action`,
    `action_at`), as does the aiming mode's `Aim::action`. `MagicEffect::Spell { spell }` holds
    the id string (checked against `data/spells/` at load, resolved in `MagicMods::spells`).
    `Content::spells_by_difficulty` is the menu's order (difficulty, then path), `Ability::every`'s
    too.
  - **The list** (33 spells, by spell level as they were written, 8 less than their difficulty; the spell scaling design §5.8; Water walking 5, Brand
    7, and Fire cloak 12, #1002, are buffs of status fields, docs/dev/status-effects.md): 0 Evil eye, Light
    (self buff: Lit, whose `light` the light cache sheds about the caster; #589, the scroll of
    light's); 1 Burning hands (cone 3, #979), Grave breath (the same, necrotic, #979), Mend
    (touch heal), Ray of frost (ray, attack), Spark (bolt, auto); 3 Willow's sway
    (`barkskin`, buff), Blessing, Cure wounds (touch heal 2d6), Curse of sloth, Hex of weakness, Magic
    missile (bolt, auto, force, 1d4 to 2d4); 4 Cause wounds (touch,
    necrotic); 6 Arcane bolt, Frost, Identify (#592, below), Drowse (`sleep`, area hex, burst radius 1);
    7 Blight, Scorching ray (ray, attack, 1d6 to 3d6, the design's "one to three rays" as
    dice), Web (burst hex that lays webs, docs/dev/webs.md); 11 Call lightning, Fireball (2d6 to 3d6), Haste (buff), Lightning
    bolt (line), Remove disease; 12 Flame. The druid's calls (#839; summons, `docs/dev/allies.md`
    "The druid's calls"): 5 Call of the wild, 20 Call of the forest, 35 Call the elements, each
    with a scroll at the README's convention carried past level 12 (item level about half the
    spell's: 3, 10, 18; frequency 35, 10, 5; value 100, 320, 500); the spell difficulty design §4
    set their difficulties to 17, 30, 40 (their `study_difficulty`, 8, 10, 12, retired) and their
    `mana` to 5, 20, 35, their costs as before. Their statuses: `drowsy` (cost 300), `webbed`
    (blocks `step`), `hasted` (cost 75: `COST_PERCENT` is 50 to 1000, and `spell_def`
    refuses a status below 100 on anything but a buff, so only the caster is hastened and the
    rest batching stays exact), `barkskin` (Dodge +2). Their effects: `frost_ray` (a ray, #1249) and `spark` (a bolt);
    Flay and Leech use `pale_ray`.
  - **Bear shape** (`bear_shape`, #3034; docs/design/polymorph.md §4): Transmutation, buff, self,
    auto, verbal and somatic, difficulty 11, degrees grown as Haste's; its status `bear_shaped` is
    a form (`form = "bear"`, docs/dev/status-effects.md "Forms"), ended early by *Resume your
    shape*. The druid's at level 1 (`talents/bear_shape.toml`); its scroll `scroll_of_bear_shape` (and so its grimoire) as Willow's sway's.
  - **Mage armour** (`mage_armour`, #3111; docs/design/class-wizard.md §3): Conjuration, buff,
    self, auto, verbal and somatic, difficulty 10, degrees grown and ranks as Willow's sway's; its
    status `mage_armoured` gives Deflection (`combat.deflection`, docs/dev/status-effects.md), a
    minute a degree, with no clause against body armour (armour already taxes a gestured spell).
    No class grants it: anyone learns it from `scroll_of_mage_armour` or its grimoire.
  - **The data-only fourteen** (#998; the spell types design §7 entries 5, 7 to 10, 12, 13, 17,
    19, 20, 22, 23, 27, 28; tests `world/magic/spell_data_tests.rs` and the content tables in
    `content/spell_def.rs`): 4 Nightsight (buff, `cat_eyed`, one degree so no ladder; its ranks add three, the status's `max` 4, #1268); 5 Acid
    arrow (bolt, attack, acid; its own bolt look `acid_arrow` in `data/effects.toml`), Mesmerise
    (ray hex, `transfixed`); 8 Flay (ray, auto, necrotic 1d4, Bleeding 2 to 4 by Presence),
    Glamour (buff, new `glamoured`: Dodge +3), Unbinding (cleanse of the eight hex statuses); 9
    Bind (ray hex, `pinned`), Rime (cone 4, cold); 10 Fear (area hex, `frightened`), Renewal
    (buff, new `renewing`: `regen = 400`); 11 Silence (area hex, `silenced`, radius by
    Willpower); 14 Grave spear (line 6, necrotic); 15 Slumber (ray hex, `asleep`); 30 Sunfire
    (burst radius 3, fire, no blast). Each has its `scroll_of_<id>` at the README's numbers;
    Acid arrow, Grave spear, Slumber, and Glamour come only from scrolls. Class rows (§8; a row
    is a way to meet a spell, not part of it, Q13): witch 8 Flay, 36 Fear; druid 15 Rime; wizard
    36 Sunfire; priest 9 Renewal, 12 Silence; bard 16 Mesmerise, 32 Bind (both gone since #3135: the bard
    starts with its race's spell alone); ranger 9 Nightsight;
    paladin 20 Unbinding, each a granted `talents/<id>.toml` of `kind = "spell"`. Rules they
    needed: `spell_def` allows a `degrees` ladder on a damage spell with an `effect.status`
    (Flay), and `World::spell_lands` lays the spell's own status at the cast's degrees
    (`Cast::degrees`, the base without a cast); Bleeding refuses the bloodless (Q7, below and
    `docs/dev/status-effects.md`); and a status `regen` above 100 quickens healing when no status
    or disease slows it (`Effects::regen`, `World::healing_rate_at`: the slowest counts while any
    is below 100, else the fastest). Each new buff's and hex's status has a glow row
    (`data/spell_glow.toml`: `cat_eyed`, `glamoured`, `renewing`, `pinned`, `frightened`,
    `silenced`, `transfixed`), so its bearer's glyph glows whatever laid it (a Trip's Pinned,
    Intimidate's Frightened too). `spell_list_tests`' class check: a full caster three to twelve spells
    (Q13), a hybrid (bard, paladin, ranger) up to five (the bard's: one, its race's, #3135), of any
    level or kind: spells are not class-specific (the spell types design's Decisions).
  - **Sheep** (#3037; the polymorph design §6; tests `world/health/sheep_tests.rs`): 8
    (difficulty 16), transmutation, ray hex, `auto`, verbal and somatic, range 6, Curse of
    sloth's ladders and ranks. Its status `sheeped` is a form (`form = "sheep"`,
    docs/dev/status-effects.md "Forms"): the target takes the new `sheep` type's body (a beast,
    wildlife, a 1d2 butt, in no population) for 60 seconds a degree, its gear melded, on the
    player or a creature alike; faction and side stay its own. The green hag casts it (her list's
    third, before Blight); the player learns it from its scroll's grimoire (`scroll_of_sheep`, at
    the README's numbers). No class row. Balance is left for later (the owner).
  - **Phantasm** (#3134; the bard design §4.2; test
    `world/magic/spell_rule_tests.rs` `phantasm_sends_a_minded_foe_running`): 10, illusion, ray
    hex, `auto`, somatic only (cast while Silenced), range 6, Fear's `frightened` at one degree
    with a fear `difficulty` of 13. The first hex ray with a fright: `World::cast_hex`'s
    single-target arm already lays it by the fear rule (`World::spell_fear`), so it needed no
    code. Its scroll `scroll_of_phantasm` (and so its grimoire) at Flare's numbers; its talent
    `talents/phantasm.toml` for the storyteller bards' raced row (the bard design's slice 4).
  - **Identify** (#592; tests `world/magic/identify_spell_tests.rs`): divination, `utility`, `self`,
    `[spell.effect] identify = true` (`SpellEffect::identify`, `SpellData::aims_item`; only a
    `utility` spell on `self` may have it, and a `utility` spell needs it). It asks for a stack,
    not a cell: `Action::CastOn(id, item)` (`use:identify:c`; a spell's aim without a comma is a
    stack position), `Ability::aim` → `Aim::Item` ("an item you carry" in dumps, "on something you
    carry" in the menu), `Ability::action_on`; the cast path's target is a `ReadTarget` (cell or
    stack), `cast_aim` asking for the one the spell needs. `World::cast_identify` refuses (no
    time, no mana) without the stack or for one `Lore::knows`, then pays and calls
    `World::identify` (training Intelligence by `StatUse::Identified`, as the scroll did). The
    scroll of identify is its scroll (`read:b:c`, docs/dev/scrolls.md), keeping its own loot
    (frequency 300, no level; `spell_list_tests` leaves it out of the by-difficulty loot order, with
    the calls whose `mana` is given outright). In the
    game the abilities menu opens the identify list (`IdentifyBy::Spell`) on choosing it.
    - **Its cost is explicit**: `mana` on a spell (`SpellData::mana`) replaces its difficulty's price in `SpellRules::mana` (no shape or resolution; the
      armour's percent still added), and the talents' percents and
      Frugal caster still apply (`Actor::spell_base`, `Actor::mana_cost`). Identify's is **60**
      (the owner, 2026-10-28: a large cost, not coupled with its difficulty). Measured with
      `cargo dev-cli dump --character human,CLASS --actions "xp:N levelup:auto"`: a wizard
      has 47 mana at level 5, 55 at 6, 63 at 7, 71 at 8; a priest 42 at 5, 49 at 6–7, 63 at 8;
      a druid 47 at 6. So no caster of level 1 to 6 can cast it, a wizard can from level 7
      and a priest or druid from about 8. Its difficulty, 14, is how hard it is to learn (the study
      check).
  - **Area hexes** (`World::cast_area_hex`): a hex of shape burst flies as a burst
    (`burst_center`), and its status, at the caster's degrees, falls on every actor in
    `burst_cells` but the caster, friend or foe; each seen is said ("The rat is drowsy."). It
    goes off whether or not anyone is there. No draws.
  - **Scrolls of spells**: one object per spell (`scroll_of_ID`, `read` kind `spell`;
    docs/dev/scrolls.md), the fireball, lightning, and frost scrolls too (`rungs` 1, 2, and 0,
    S2); every scroll teaches a spell (#592). Read: `World::read_cast`, the cast path with `Pay::Scroll(item, rungs)` (the
    `Cast` struct's `pay`; `World::pay_cast` is the one place a cast pays, mana or scroll, once
    it is sure to go off) at the scroll's `rungs` plus the reader's `scroll_rungs`.
    Level, frequency, and value are each scroll's own; the objects' README states the
    convention (S1, §5.7): difficulties 8–9 (1, 60, 40 gold), 11–12 (2, 45, 80), 14–15 (4, 30,
    130), 19–20 (6, 20, 200). Shops draw their goods by loot frequency (`mapgen/shop.rs`, `pick_weighted`).
  - **Guaranteed spells**: class abilities in the class tables, one talent file per spell
    (`assets/data/talents/`, `tree = "class"`, `granted`, systems `spells` first), shared by
    the classes that give it. A spell a class gives is its holder's at that level, whatever
    their Decipher script: the class level is the author's call (`docs/design/no-caster-level.md` §4). The
    content test (`every_class_has_mana_and_its_guaranteed_spells`) holds a full caster (its
    `FULL` list: druid, priest, witch, wizard) to a cantrip (difficulty 9 or less) at 1 and three to twelve spells (the priest's three:
    their rite is the prayer, `docs/dev/prayer.md`), and the others to at
    most two boons of level 5 or less. Every class has `mana`
    at least 1 (the berserker and the warrior too); races keep their own.
  - **Choices** (design §14, the defaults): q1, q2, q3, q5, q7 as above (interrupted study
    keeps the grimoire, #1260 (used up since #1742 by a read that teaches, or by chance on a failure); Dexterity aims; no talent lifts a cap (there is none); `force` and `necrotic` stay; Scroll savant
    never keeps a studied scroll); q4: the guaranteed lists as §8, the paladin's and ranger's boons Blessing and Willow's sway at 6, the bard's Mend and
    Blessing (since #3135 the bard has one spell by race instead, below); q6: the mishap table unchanged. Sleep has no level limit (the design's "creatures
    of low level"): it slows rather than stops, so any creature may be caught.
- **Presentation**: `own_spell_cost(spell)` and
  `own_spell_reach(spell)` (the menu's mana and the description's reach, the aiming mode's
  reach), `own_spell_roll(spell)` (a `SpellRoll`, `world/magic/spell_words.rs`: `Actor::spell_roll`
  for an own cast, its damage type or "healed", and the text, `4d6 fire`; the menu's row and the
  dump `spells` layer's `Fireball (difficulty 19, value 10, marks 0, 26 mana): 4d6 fire, range 11, radius 2`; a test
  holds it to `Actor::spell_roll`), and `own_spell_reroll(spell)` (Sure hand's faces, the
  description's "Your 1s are rolled again."). `spell_words.rs` also says a reach
  (`reach_words`, a message: `range 11`, `length 3`, `radius 2`, listed with commas) and a reroll (`reroll_words`, a message too, as the roll's `text`) for the
  menu, the wand's description, and the dump. The character screen does not show spells (its
  attacks column holds three).
- **UI**: the abilities menu's **Spells** group (`Source::Spell`) with the roll now, its type,
  and the mana (`4d6 fire, 26 mana, aimed`; the spell scaling design decision 11, the owner's
  exception to hidden numbers; `ui/abilities_screen.rs`, snapshots `abilities-menu-spells` and
  `abilities-menu-spells-grown`); after a spell's name its components dim (`VS`, the letters
  `component_*` in `abilities_screen.toml`; M for a corpse spell; snapshot
  `abilities-menu-silenced`); a wand's description, once its type is known, its dice at the
  wand's rung and the user's wand rungs and its radius (`Holds Fireball: 4d6 fire, radius 2`,
  `describe::appraised_for` through `PerceptionView::describe`; snapshot `wand-description`);
  no "your spell grows" line anywhere: the menu shows the new dice when it next opens; the
  aiming mode by shape
  (`ui/target.rs`: `cast_spell`, `Aim::spell_line`; a cone's dots are its cells).
- **Values** (#3359; `content/spell_rank.rs`, `world/magic/spell_value.rs`, tests
  `world/magic/spell_value_tests.rs` and `content/spell_rank.rs`): every known spell has a value
  and marks, the skills' `Trained` (`docs/dev/skills.md`), kept in `Actor::spells:
  BTreeMap<SpellId, Trained>` beside the spell and saved (JSON `"spells":{"12":{"value":30,
  "marks":4}}`, by index). A spell a class or race grants is not there until it is trained:
  `Actor::spell_value` reads `Trained::at(10)` for any known spell not in the map, `None` for
  one not known (and for value 0, a class's spell forgotten, "Miscasts"). `spell_value::LEARNED`
  (10) is the learned value and the floor of a loss. `Actor::set_spell` is the writer (value
  kept within 10 and `MAX_VALUE`): `learn_spell` at 10 with no marks; `World::mark_spell`
  (`world/character/skill_roll.rs`: the race's `skill_marks_percent`, no talent's percent) for
  each own cast that goes off (`data/spells.toml` `cast_marks`, in `World::cast_spell` beside
  the school's `train_school`) and for a deepening made (`data/study.toml` `marks`);
  `World::roll_skill` on `SkillRef::Spell` (a level-up's `advance:<spell id>`, refused at
  `MAX_VALUE`, or the deepening's free roll); a miscast's `value_loss` below.
  `Actor::forget_spell` writes value 0 for a class's spell.
  - **The data**: `[spell.ranks]` (`SpellSpec::ranks`, a `BTreeMap<String, RankSpec>`, keys
    `"2"` to `"10"`), resolved into `SpellData::ranks: Ranks` (`Vec<(u8, SpellMods)>` in key
    order) by `Ranks::parse` against `RankBases` (roll, reach, radius, degrees, to-hit: a field
    the spell could never read is refused, an entry outside 2–10 or empty too). Entry `"N"` is
    the point at value 10·N and is **what reaching it adds**; `Ranks::at_value(value)` sums
    the entries at or below the value and adds the share of the next one the value has come
    toward it, each field truncated toward zero (`share`), level from value 100 (so 10·r reads
    exactly what rank r read before #3359; `spell_value_tests.rs` checks it for every spell).
    Fields, as the README documents them: `reroll`, `sides`, `dice`, `bonus`
    (the dice hook), `cells`, `radius` (→ `radius_cells`), `degrees`, `mana_off` (→ `cost`,
    negated), `time_off` (→ `time`, negated), `to_hit`, `threat`. Two worked examples ship:
    Magic missile (an auto bolt) and Ray of frost (an attack ray, with `to_hit` and `threat`);
    the per-school tables are #1265 to #1269.
  - **Where they apply**: `Actor::value_mods(content, spell)` (the table at the caster's value;
    nothing at value 10, for a spell with no table, or for one not known) joins
    `Actor::spell_mods_by` for `CastBy::Own` only, so every hook reads it: the roll, reach,
    degrees, riders, the cost (`spell_base`), the aim (`spell_to_hit`), the threat
    (`spell_threat`), and the cast's time (`World::cast_price`: `full × (100 + time) / 100`,
    `time` never below −90, at least 1). Scrolls and wands keep their rung rules and get no
    value; a creature's spells are its type's list, never `Actor::spells`, so creatures cast at
    value 10.
  - **Shown**: the Magic page's spell rows (the value and the meter, `skills::progress`, in a
    column of its own, `VALUE_W`; `PerceptionView::own_spell`, `own_spell_progress`), the
    level-up screen's "Spells" rows (`PerceptionView::spell_roll`), the dump `spells` layer
    (`Fireball (difficulty 19, value 10, marks 0, 26 mana): ...`) and JSON `spells[].value`,
    `spells[].marks`, the read list (`(deepening: a struggle)`) and its dialog ("Deepening
    Frost will be a struggle."), and a grimoire's description (`describe::grimoire_lines`:
    `Teaches Frost: ...`, then `You know it: reading it would deepen it.`, `You know it fully:
    it has nothing more to teach.` at 255, or `You do not know it: reading it is a study.`).
  - **Wiki**: `spell-ranks.md` (`xtask/src/wiki/spells.rs::ranks`: every spell with a table,
    value by value, and the value-100 sum in words, `entry_words`) and `deepening.md`
    (`learning.rs::deepening`: the time and the difficulty by the value held) on
    `wiki/src/learning-spells.md` "How well you know a spell".
- **Learning** (#396, grimoires #1260; `world/magic/learn.rs`, `content/learning.rs`,
  `content/grimoire.rs`, tests `world/magic/learn_tests.rs` and `content/learning.rs`):
  - **Grimoires** (`content/grimoire.rs`, `data/grimoires.toml`): spells are learned from
    grimoires, never from scrolls. `grimoire::specs` generates, as objects load, a
    `grimoire_of_X` for every object whose `read` is of kind `spell` (`ObjectSpec::casts_spell`):
    the rules file's `[object]` table with the scroll's names ("scroll of" made "grimoire of"),
    level, and `value` times its value, built as a TOML table and deserialized, so it is checked
    as a written object; appended after every object file, in path order (ids and the
    fingerprint the same on every load). `ObjectDef::grimoire` is the scroll's spell; a grimoire
    has no `read`, so it is never labelled (`Labels::draw` reads `read`), never loot by itself (no
    `frequency`), and the scroll reading code never sees it. `Content::grimoires()`
    (`Grimoires { chance, of }`, scroll → grimoire) and `Content::grimoire_or(rng, object)`: one
    draw, only for a spell scroll, by `chance` (10) percent, its grimoire. Called where a spell
    scroll is made at random: `magic/loot.rs::find` (loot, chests, hoards, dens, vault pools,
    drops, room loot), `mapgen/shop.rs` (a drawn good; `Shops::stocks` leaves
    grimoires out, so one is stocked only so), `gear.rs::make` (a creature's gear line), and
    `kit.rs` (`with_grimoires`, one draw a scroll of a line's stack, and the random scrolls'). A
    scroll a level, a shop's `always`, a scenario, or a background story names stays a scroll.
    Without the file there are none.
  - **Known spells**: `Actor::spells` (`BTreeSet<SpellId>`, saved by index; saves change) holds the learned ones;
    `Actor::knows_spell` is that or a class ability's `spell` effect (`MagicMods::has_spell`);
    `Actor::known_spells` lists both in menu order; `Ability::Spell(s).had_by` asks
    `knows_spell`. `Content::spell_of(SpellId)` is a spell's data whoever has it.
  - **Data**: `data/study.toml` (`StudyRules`: `per_rank` 2 and `marks` 128 (a deepening's,
    `StudyRules::deepening(value)`: `T = min(value ÷ 10, 9)`, `T + 1` readings and
    `per_rank × T` harder), `turns` `[[8, 100], [78, 1500]]` (by
    difficulty, a `DifficultyCurve`), `bad_from` 6, `terrible_from` 12, in points of the
    check's miss (`StudyRules::band(margin)`, through `check::band`), and the words' thresholds `easy`,
    `struggle` in ways of 144); `data/mishaps/` (`Mishap`, one `[[mishap]]` a file, its
    `README.toml` the format: `band` slight/bad/terrible/lucky, `weight`, `message`, `effect`
    by `kind`: nothing, status, backfire, mana, teleport, lose_mark, drain, summon, learn, mark;
    only its kind's fields; `learn` and `mark` lucky by custom); `ObjectDef::grimoire` (above);
    the school skills' `school` benefit (`skills::Effect::School`, `world/magic/school.rs`,
    `docs/dev/skills.md` "School skills"); the skills'
    `study` benefit (`skills::Effect::Study`, Decipher script's, #1270, Spellcraft's `cast`
    curve: +3 at 27, +14 at 100, +22 at 200, `MAX_STUDY_BONUS` 40; trained at all, it lets one
    study) and `study` mark (`Use::Study`, Decipher script's 100 %, and
    also `StatUse::Study`: Intelligence 100 %; Spellcraft marks only on `cast`);
    `ActionKind::Study` (`study` in `data/actions.toml`, a turn); Raging blocks `study`.
  - **The action** (`Action::Read { item, target: None }` of a grimoire, `read:b`;
    `World::read` → `World::start_study(item, spell)` → `Spent::Study(Lesson)` →
    `World::study`, through `keep_at` like a meal; a grimoire read with a target is refused;
    `World::read_kind` makes a grimoire's read the `study` kind for a status's `blocks`):
    refusals (no time) as the spec lists them: a spell known at `MAX_VALUE` ("You know all
    there is of Frost."), no mana, untrained; `study_turns(rules, difficulty, percent)` turns (`turns` at the
    difficulty, Quick study's
    `MagicMods::study_percent`), times `deepening(value).0` for a deepening; interrupted (`Ended::Came`/`Said`): "…you stop reading.",
    time lost (design §14 q1, the default). Done: the grimoire is found again by object
    (positions may shift; gone, nothing), the `study` use is trained (and the spell's school skill's
    `study` mark, `World::train_school`), the odds are taken now,
    then the check. Then `World::crumble` (#1742): a read that taught (a spell learned, the
    `learn` mishap's too, a deepening made) takes one of the grimoire's stack ("The grimoire
    crumbles to dust."); a failure does by `StudyRules::crumble` percent (`data/study.toml`),
    one draw (`learn/crumble/player`) after the mishap, none for a dead reader.
  - **Deepening** (#3359, "Values" above): the grimoire of a spell known below `MAX_VALUE`
    is read again (`Lesson::deepens`, `Actor::deepenable`): the same reading,
    `StudyRules::deepening(value).0` times as long, and the same check (`Odds::deepens`,
    `deepening(value).1` added). Made: `deepen_spell` ("The words settle deeper."), the study
    rules' `marks` through `World::mark_spell`, then one free roll at once (`World::roll_skill`
    on `SkillRef::Spell`: the level-up roll's die, `levels` stream, words, and spend; no `Due`
    touched), no experience. Failed: "The words add nothing new.", no mishap, the grimoire
    crumbling by chance as above (read again at once if it did not). A class's spell is
    deepened like any other (it enters the map). `PerceptionView::studies` lists such a
    grimoire with `OwnStudy::deepens` (a spell to learn: `false`).
  - **Experience** (#1212): `learn_spell` pays `Experience::spell_xp(difficulty)` (`[spell] xp`
    `[[8, 5], [9, 5], [78, 350]]`: 5 a point above 8, at least 5) through `grant_xp` when the spell was not known; class grants and dev
    actions insert into `spells` directly or via `TalentMods` and pay nothing.
  - **Who may study** (`Actor::can_study(content)`, #987, #1270): trained in the skill with the
    `study` benefit (`Skills::trains_effect(Effect::Study)`, Decipher script), whatever its value
    and whatever bonuses are worn. Untrained: `study_odds` gives none, `PerceptionView::studies`
    lists nothing (the read list marks no grimoire, which is then read at once and refused),
    `start_study` refuses with `UNTRAINED` after the other refusals and before any time. The dev
    `progress` layer prints `study +14 (Decipher script 108)` (the `study` points, then the
    trained value before what items and talents add) or `cannot learn: not trained in Decipher
    script`. Study is no ability, so the `abilities` layer and `Unavailable` have no row for it.
    A class's granted spells (`MagicMods::has_spell`) never read this. The learning (the
    `learn` benefit and its certain cut-off), the overreach, the known levels, and the Overreach
    talent retired with the spell difficulty design's slice 2 (#2904).
    Starting Decipher script is the class files' (`docs/dev/character-creation.md`): every class
    that casts starts trained in it (#1270: the druid and the witch 2d6+10, raised from 2d4+4 for
    the wizard and the priest; the paladin and the ranger 2d4+4; the ascetic and the aristocrat
    by chance, as their Spellcraft; the merchant by chance already). Spellcraft keeps its dice
    everywhere, its `cast` mark (25 %), and no benefit: nothing reads it until the owner gives it
    a rule (#1270).
  - **Odds** (`study_odds(actor, content, spell) -> Option<Odds>`, pure;
    `World::player_study_odds`; the spell difficulty design §5): always one check,
    `Odds::check` = `(bonus, difficulty)`: Intelligence modifier + `skill_effect(Effect::Study)`
    + `Actor::school_bonus` of the spell's school + `MagicMods::study_bonus`, against the spell's
    difficulty + `StudyRules::deepening(value).1` for a deepening. No sure ends: a difficulty within
    2 of the bonus cannot fail ("certain"). `Odds::ways()` of 144 (`check::ways`);
    `StudyRules::words` turns ways into "certain", "easy", "a struggle", "far beyond you".
    `finish_study` rolls it with `check::roll` (`learn/study/player`, two draws) and a failed
    first learning's band is `StudyRules::band` of the miss.
  - **Mishaps** (`World::draw_mishap`, `World::mishap`): one `rng.below(total weight)` among
    `drawn_among(mishaps, band)` (the band's and the lucky ones, in path order); the message,
    then the effect through existing code: `afflict`; backfire (`backfire_spell(spell, object)`:
    the grimoire's spell as a burst centred on the reader, nothing holding the roll; `say_spell`;
    a death is `Cause::Scroll` of the grimoire); mana cut directly (no Frugal caster, no training);
    `World::teleport_away` ("Teleports"); a stat mark off one drawn among the marked stats; a
    `Drain` (Willpower check); `travel::make_creature` at the first free cell around the reader
    (faction its type's, `spawned` bumped); `learn_spell`; a stat mark. Choices: the design's
    "learned anyway, one tier lower in power" is learned as is (no per-spell power yet);
    "a wild surge casts another spell" is not a mishap yet.
  - **Presentation**: `PerceptionView::own_spells`, `studies()` (`OwnStudy { item, spell,
    deepens, chance }`: grimoires teaching an unknown spell or deepening a known one below
    `MAX_VALUE`, pack order; none untrained); the dump
    `spells` layer and JSON `spells` (the spells known with their values and marks; no study lines since
    #1260); the dev
    `progress` layer's `study` line. The read list (`ui/object_screen.rs`, `ObjectList::Read`)
    lists grimoires with the scrolls, marks each in `studies()` `(learning: a struggle)` or
    `(deepening: a struggle)`, and asks
    in the one dialog (Read it / Don't read it) before reading one; a grimoire it does not mark
    is read at once and its refusal said. Snapshots `grimoire-read-list`, `grimoire-read-dialog`,
    `grimoire-read-list-untrained`, `grimoire-read-list-known`, `grimoire-read-dialog-deepen`
    (`ui/grimoire_tests.rs`), `grimoire-read-list-after`
    (`ui/stale_list_tests.rs`).
  - **Wiki**: `xtask/src/wiki/learning.rs` (`study-chances.md`: learned and each mishap band by
    how far the difficulty stands above the bonus, `study-times.md`,
    `mishaps.md`) on `wiki/src/magic.md`'s "Learning spells from
    grimoires"; the grimoires' weight and value in the objects table.
  - **Talents**: Quick study (`quick_study`, the new Spellcraft tree's first talent:
    `MagicEffect::Study { bonus, percent }`, +2 and −50 %), systems
    `spells` and `scrolls`.
- **Wands** (#398; design §9; `content/wand.rs`, `world/magic/zap.rs`, tests `world/magic/zap_tests.rs`):
  - **Data**: `[object.wand]` (`WandSpec` → `Wand { spell, charges, min_rung, max_rung }` on
    `ObjectDef::wand`): an aimed spell (`SpellData::aimed`), `charges` (required: the
    wand's own),
    `rungs = { min, max }` (S2: default `min` 0, `max` the spell's roll ladder's length; a rung
    past the ladder casts at its last, `world/magic/spell_rung.rs::rung_of`). The
    five wands that roll ship with `rungs = { min = 0, max = 2 }`, Sleep and Web with none (no
    roll ladder). A wand has a `slot`, is not `stackable`, and has no attack, `launches`, range,
    food, `read`, or `kind`; it may have `level` and `frequency` (loot). Class `wands`
    (`item_classes.toml`). Seven wands in `data/objects/wand_of_*.toml`; general stores stock
    and buy them. Wands are never recharged (the owner); there is no Use magic device skill, so
    no skill or stat enters a zap, and there are no magic staffs (effects no spell has belong to
    rods).
  - **Instances**: `Stack::charges` (private `Charges { used, known, carried }`; `None` = as
    made: full, unknown; saved and hashed; saves change). `charges_left` (rules, dev), `known_charges` / `charges_known`
    (presentation), `use_charge`, `identify_charges`; `carry_for` (Lore) counts a
    wand's unknown charges too; `is_valid_for` holds `used` within the wand's charges.
    `Stack::wand_rung` (S5, #752; private `Option<u8>`, `None` for everything but a wand;
    saved and hashed; saves change): drawn by
    `Stack::draw_wand_rung(content, rng)` evenly in `min_rung..=max_rung` (one `Rng::range`,
    no draw for a one-rung range or a non-wand, nothing drawn twice) wherever a wand is made,
    from the maker's own stream: `magic::loot::make_unfinished` (last, after the ornament and
    material: loot, drops, chests, hoards, room loot, kits' and gear's magic lines), `kit::roll`'s
    plain lines, `gear::make`, `mapgen/shop.rs`'s stock, `World::leave_objects` (outcomes,
    `outcome/objects/<cell>`), and as a fallback for wands that come from content without one: a level's piles
    and chests in `instantiate_level` (`Rng::objects(seed, level id)`, piles in cell order,
    then chests), a creature's inventory in `make_creature` (`objects/actor/<id>`), and the
    scenario's pack in `World::begin` (`objects/pack`). `wand_rung(content)` (rules, dev; a
    wand without one reads 0, as a save from before S5 does), `known_wand_rung(lore)`
    (presentation: with the type, `Lore::is_identified`); `is_valid_for` refuses a rung on
    anything but a wand. `describe_truth` adds `(rung N)` (the `actors` layer), the
    `inventory` layer and JSON (`wand_rung`) only once the type is known.
  - **Use**: `World::fire` hands a wand in a `ready` slot (`Actor::wand_item`) to
    `World::zap`: empty → "Nothing happens.", no time, charges then known; else
    `World::wand_cast` (the cast path, `Pay::Wand(item)`: `pay_cast` → `World::use_charge`,
    "You zap the oak wand.", and the type learned through `learn_scroll`, "It is a wand of
    fireball.") at `CastBy::Wand(stack.wand_rung)` (plus the user's `wand_rungs`, Wand mastery
    and of Wands, in `Actor::spell_rung`), the user's reach, degrees, and
    other hooks; priced as `cast` × `casts`. A death by it is `Cause::Spell`, as a mana
    cast's.
  - **Labels**: `scroll_label::Labels::draw` draws wand labels (`data/wand_labels.toml`,
    `Content::wand_labels`, the `ScrollLabelDef` format) after the scrolls', from the same
    `identification` stream, so scrolls keep their labels; `Lore` names and colours a wand by
    its type's def (`label_def`), `Lore::knows` asks `charges_known` too, and `Lore::describe`
    adds "(7 charges)" / "(empty)" once known. `WorldState::known_scrolls` holds known wand
    types as well.
  - **Presentation**: `PerceptionView::ready_wand`; the aiming mode's `AimKind::Zap(item)`
    (`t` with a wand ready; the spell's line and reach once the type is known, a plain line
    before; sends `Action::Fire`; the prompt names what the wand does once its type is known,
    "Zap a wand of fireball (4d6 fire, radius 2)", `PerceptionView::wand_does`);
    `describe::appraised_for`'s wand lines through `PerceptionView::describe_item` (once the
    type is known, `describe::wand_does`: the player's `spell_roll` at `CastBy::Wand(rung)`,
    the damage type's name or "healed", their burst radius, "Holds Fireball: 4d6 fire, radius
    2"; the spell in words for a wand that rolls nothing, or with no user, as plain
    `describe::appraised` gives it; the charges once identified). Snapshots
    `wand-description`, `wand-aim`.
  - **Choices** (design §14 and the issue): the attack roll aims with Dexterity, as every
    spell's (there is no Missile skill); only aimed spells may be wands; a wand type is
    identified by use (as a scroll by reading), its charges only by identification; an empty
    wand's emptiness is learned by trying it; the zap takes the `cast` action's time; reach is
    the user's (Willpower), as a scroll's; Wand mastery is in Weaponcraft (system `spells`).
  - **Talents**: Wand mastery (`wand_mastery`, `spell_mod { wand_rungs = 1 }`).
  - **Wiki**: `xtask/src/wiki/spells.rs` `wands.md` (wand, spell, its difficulty, charges, its
    strength, the rolls at the range's ends, `roll_at(min_rung)` to `roll_at(max_rung)`, item
    level, frequency, value) on `wiki/src/wands-and-rods.md`'s "Wands".
- **Rods** (#399; design §9; `content/rod.rs`, `world/magic/rod.rs`, tests `world/magic/rod_tests.rs` and
  `content/rod.rs`):
  - **Effects** (the registry, distinct from spells): `data/rod_effects/` (`RodEffect`, one
    `[[rod_effect]]` a file, its `README.toml` the format; `Content::rod_effects`, an index is
    the id, `rod_effect_index`), loaded after spells (they name statuses) and before objects.
    `shape` (`RodShape`: line, bolt, burst; each kind fixes its shape), `range`, `grows.range`
    (`RodEffect::grows: Option<Ladder>`, S2's `content/spell_ladder.rs` in `Unit::Cells`; the
    spell scaling design §7.5), `radius` (default 0) for a burst only, optional `noise`, and
    `kind` with only its fields (`RodDoes`): `dig` (`power`), `teleport`, `status` (`status`,
    `severity`, clamped to its max as it is lent, `up_to_level`, a creature level). `RodEffect::reach(stats)` = the
    ladder's value at the rung the score in its stat reaches, `range` below the first;
    `Actor::rod_reach` reads it at `effective_stats`. Nothing of the user's level is read
    anywhere in rods (decision 10). No visual effect yet (no `Event::Spell`).
  - **Rods**: `[object.rod]` (`RodSpec` → `Rod { effect, mana }` on `ObjectDef::rod`): `mana`; a rod has a `slot`, is not `stackable`, and has no attack,
    `launches`, range, food, `read`, `wand`, or `kind`; it may have `level` and `frequency`
    (loot). Class `rods`. Four in `data/objects/rod_of_*.toml`; general stores stock and buy
    them; the trap hall has a pile of two (digging, sleep) at (40, 19).
  - **Use**: `World::fire` hands a rod in a `ready` slot (`Actor::rod_item`, after a wand) to
    `World::use_rod`: refused (no time, no mana) on the overworld, at oneself, a burst out of
    reach (`within_reach`), while a status blocks `cast`, and without the mana; then
    `World::spend_mana(player, Actor::rod_base)` (`rod_base` = `MagicMods::rod_cost`, Channeler's
    percent, rounded, at least 1; `spend_mana` applies Frugal caster and trains Willpower;
    `Actor::rod_cost` is both, what is shown), "You zap the pewter rod." and the type learned
    through `learn_scroll` ("It is a rod of digging."), then the effect at the user's
    `Actor::rod_reach`: `rod_dig` (`from.ray(at)` for the reach: `break_wall(p, Breach::Dug)`
    where the terrain breaks below `power` and `breaks_at`; stops at anything else opaque or off
    the map), `rod_teleport` (`bolt_line`, the first actor; `World::teleport_away`,
    "Teleports"; then `provoke`, as a blow; "The bolt strikes nothing."
    when empty, still paid), `rod_status` (`burst_center` and `burst_cells` as an area hex;
    `afflict` with the user as the giver; a creature above the effect's `up_to_level` "shrugs
    it off"). Priced as one `cast`. No draws.
  - **Labels**: `data/rod_labels.toml` (`Content::rod_labels`), drawn in `Labels::draw` after the
    wands' from the same stream; `Lore::label_def` picks a rod's. Nothing is saved on a rod's
    stack (no charges); a known rod type is in `WorldState::known_scrolls`, as a wand's.
  - **Presentation**: `PerceptionView::ready_rod`, `own_rod(item)` (cost and reach, once the
    type is known); the aiming mode's `AimKind::Zap` covers rods (`input/play.rs` starts it on a
    ready wand, else a ready rod; `Aim::range` is the rod's reach); `describe::appraised`'s rod
    lines ("Holds Digging: ...", "Costs 6 mana a use, before your talents; it never runs out").
    Snapshots `rod-description`, `rod-aim`.
  - **Choices** (design §14 has none for rods; the issue's open points): four effects (dig,
    teleport other, sleep, terror) on the dig, teleport, and status hooks; summoning is left out
    (there are no allies to summon, and a hostile summon is a curse, not a rod); the user's
    Willpower sets reach (a ladder, S3), and sleep and terror take creatures to their own
    `up_to_level` (20), never by the user's level; the cost is fixed per rod; a rod type is identified by use or identification, as a wand's;
    an unknown rod still costs its mana when used; teleport other provokes as a blow does, the
    status bursts do not (as an area hex); a use takes the `cast` action's time.
- **Talents** (#400; design §10; the spell scaling design §7.2; tests
  `world/character/spell_talent_tests.rs`): the `spells` system in `data/talents/systems/`, held to the bar.
  The Spellcraft tree: Quick study (#396), School focus (`choice = "school"`, `Choice::School`: the eight schools then the
  non-physical damage types; `spell_mod { cost = -10, cells = 1 }`, one pick per choice, foci on
  the same spell add up), Keen mind (the same choice, `spell_mod { sides = 1 }`), and S2's three
  (each hook ships with a user, but the rider: "Spell types" below took Numbing cold's): Sure
  hand (level 12, `spell_mod { reroll = 1 }`), Brimming (level 25, `spell_mod { dice = 1 }` and `spell_mana_percent` +10; systems `spells`
  and `mana`). The wizard's class talents: Scroll adept (at 1, reading −50 % and `spell_mod {
  scroll_rungs = 1 }`: scrolls only, decision 12), Arcane training (at 1: Decipher script +10), one spell by race (at 1, the raced rows of
  `classes/09-wizard.toml`, #3113; `ClassDef::raced`, and `ClassDef::school` with its
  `school_dice` for the spell's school, beside Evocation), and nothing after level 1 (the wizard design §4,
  #3112: Empower, Arcane mastery, and Archmage are gone, and Blink, Shatter, Arcane bolt, Chain
  lightning, and Sunfire are spells it learns as anyone does); its bonus talents from Scholar and
  Spellcraft. The bard's one spell is by race too (at 1, the raced rows of
  `classes/02-bard.toml`, #3135; the bard design §4: Phantasm, Mesmerise, Evil eye, or Blessing),
  with `school_dice` at its Spellcraft dice (`2d4+4`) for that spell's school alone: no other
  school and no Evocation, no Mend, and no later spell rows (Thunderclap, Bind, and Sense the
  quick lost their talents; the spells stay in grimoires, scrolls, and creatures). Frugal caster names `spells` beside `mana`; Scroll savant (#775) is `scrolls` only. Wand mastery is in #398's wands; Channeler
  (`rod_cost_percent`, level 5) is in #399's rods.
- **Balance** (#401; design §12, run against the data on 2026-10-27; `cargo dev-cli dump
  --character human,CLASS --actions "xp:N levelup:auto" --format json`, N the human
  threshold times the class's experience factor, as it was then; since #2807 a class has none):
  1. **Pools** (the stats the seed rolls, so a +1 or +2 mental modifier; `levelup:auto` may
     take Deep well): wizard 33 / 106 / 254 / 502 at levels 3 / 12 / 30 / 60, priest, druid,
     and witch about 27 / 90 / 216 / 426,
     bard and aristocrat 17 / 45–53 / 103–125 / 201–246, ascetic, paladin, and ranger 9–14 /
     27–50 / 63–122 / 123–242, the 25 % classes 4 / 13 / 31 / 61. A full caster's pool is about
     ten casts of a spell of the caster's own level at every level (the design's aim; the spell
     scaling design §12.4): 106 at level 12 against a level-11 spell's 11 mana, 254 at 30
     against 29, 502 at 60 against 56.
  2. **Regeneration** (a point per `max(60, 360 − 12 × Willpower)` seconds, resting at 200 %):
     a rest to full is under an hour at level 3, about 3 hours at level 12, 7 at 30, and 10 to
     14 at 60 (Willpower 13 to 16). Passes to level 30; at 60 it is a night's sleep, not the
     design's "a few hours": left for the owner (raising `[healing] mana_resting` would shorten
     it at every level).
  3. **Ceilings against hit points** (history: S1 deleted the ceilings, decision 16; common
     and uncommon creatures, levels within each tier's): the median creature takes 1.3 to 3.1 casts at a tier's ceiling and
     2.4 to 5.7 at an average roll; none of a tier's median dies to one cast. Passes.
  4. **Weapon parity**: a level-12 warrior's great axe does 1d12 + Strength + the Axes rank
     (about 12 on average, 18 at most) a blow; a level-12 wizard's best single target is
     Scorching ray (2d6 then, at most 12) for 6 mana, about 17 casts from the
     pool, and an area (Fireball, 26 mana) four. Passes: spells cost real mana. No spell
     above tier 3 exists yet, so a caster past level 18 reached no higher ceiling.
  5. **Tests**: `the_shipped_table_makes_areas_dearer_and_touches_cheaper`; there is no cap check at load
     (decision 16).
- **Wiki**: `xtask/src/wiki/spells.rs` (`spell-shapes.md`, `spell-resolutions.md` (resolution,
  roll, cost), `spell-list.md` (spell, difficulty, school, shape and resolution,
  the base reach, what the base does, **Grows with**: each ladder in words, `grows_with`, the
  roll's first and unnamed: `Intelligence 13: 3d6, 16: 4d6; range Willpower 14: 11, 18: 12`,
  mana, casts), `spell-components.md` (spell, difficulty, what it needs, material; `needs` is shared
  with the status list's and the rooms' denies words), `spell-armour.md`; `does` is shared with the talents' table) for
  `wiki/src/magic.md`: the list by difficulty, then name; `class-spells.md` "(difficulty 19, from
  12)"; `scrolls.rs`'s "Casts at" (the roll at the scroll's rung); `talents.rs`'s
  `spell_mod_text` (each hook a talent uses, in the cast's order); `magic.rs`'s affix words and
  the talents beside each affix; `learning.rs`'s `chances` one row per sampled gap between
  the difficulty and the bonus (2 or less, then 4 to 24 by twos) and `times` one per sampled difficulty (8,
  11, 14, 19, 24, 30, 37, 45, 54, 64).
- **Tests**: `content/spell_def.rs` (the shipped cost table, the refused tables (an empty
  `burst`, unknown keys), the design's first spell list, no check on how
  much a spell does (any roll, bonus, heal, or rung loads), malformed spells (no difficulty, one out of 1 to 78, `level`, an
  unknown key, a roll below 0, `casts = 0`), the ladders' checks (a descending ladder, a ladder
  for a dimension the spell lacks, an unknown stat, `aim` on an
  area), the cost by level, shape, resolution, and armour, the 26 shipped spells at §5.8's
  levels, costs, and base rolls, and every shipped ladder as §12 writes it),
  `content/spell_ladder.rs` (the grammar, `rung_at`, the refusals), `content/learning.rs` (the
  study rules, the bands by the miss, the retired keys refused), `world/magic/zap_tests.rs` (a wand without `charges`,
  with `caster_level`, or with `rungs` past its ladder refused; a zap at the stack's own rung,
  Wand mastery a rung more; the draw even over the range, once, the same for the same seed; a
  non-wand drawing nothing and saving as before; a wand saved without a rung read as 0; the
  rung shown with the type and not before), `content/fingerprint.rs` (spells in the
  fingerprint), `content/experience.rs` (`mana_level` 60), `world/magic/mana_tests.rs` (mana to
  level 60),
  `world/magic/cast_tests.rs` (an attack can miss and critical with nothing holding it, auto and area
  never critical, Evasion halving an area only, line against bolt, the cone,
  touch, armour, Willpower's reach ladder at 13, 14, 17, 18, no draws without a roll; S2: the
  rung by score and by stat damage, a cast at every rung drawing that rung's dice and nothing
  more, a rung's boundary changing the roll and nothing else, Sure hand's reroll drawing once
  more per die and never twice, `aim` by Intelligence), `world/items/affix_spell_tests.rs` (the Magus, Potent's
  bonus, Lingering, Farcasting past the ladder, Baleful, the old Potent read),
  `world/items/affix_draught_tests.rs` (of Wands' rungs beside Wand mastery, never past the ladder),
  `world/combat/weapon_ability_tests.rs` (reflection carries the caster's climbed roll),
  `world/magic/caster_tests.rs` (the casters' tables and spells), `world/character/spell_talent_tests.rs`
  (#400: School focus by tag, Arcane training's ten points on the study curve, every combination of the spell talents casting; S2: Keen mind on its school only, Brimming's die
  and cost, Sure hand's hook, Scroll adept's scroll rung past the scroll's
  own roll), `world/magic/learn_tests.rs` (study turns and Quick study, the one check against the spell's
  difficulty, the spells known adding nothing, the mishap bands by the miss, the dumps), `world/magic/spell_list_tests.rs` (#397:
  scrolls of spells read, the area hexes, Haste, one scroll a spell, the scrolls' loot by spell
  level, the classes' guaranteed spells, mana for every class),
  `magic/tests.rs` (`a_spell_scroll_is_found_from_its_own_item_level_and_not_below`),
  `world/magic/spell.rs` (cone geometry),
  `ui/target.rs` (aiming by shape).

## Ruin

What an area spell does to the items lying in it (#1100).

- **Data**: `assets/data/ruin.toml` (optional; without it nothing is ruined), parsed by
  `content/ruin.rs` (`RuinRules`, `Content::ruin`): rows of a damage type and one of an item
  `class`, a `material` (of the stack's main part, `Stack::parts().first()`), or a material
  `group`, a `percent` (0 spares what it matches), and `says` (one item, several). Within a type the
  first row that matches decides (`RuinRules::row`). The wiki's table is
  `xtask/src/wiki/spells.rs::ruin` (`generated/spell-ruin.md`, on the magic page).
- **Hook**: `World::ruin_items` (`world/magic/ruin.rs`), one line after the damage in each of the shared
  area functions of `world/magic/spell.rs`: `cast_burst_at` (bursts: spells, scrolls, wands, a study
  mishap; through `cast_burst_reaching`, which a creature's burst calls directly with its own
  `Reach`: its kind spared, no halving at the edge, `creature_burst.rs`), `cast_bolt` (lines; a
  birth sign's Fire breath too), `cast_cone` (cones and a dragon's breath, `breath.rs`). `Caster::Actor` only: a trap's or a place's burst ruins nothing; a spell
  with no damage type returns at once.
- **Spared**: what item damage's one protection spares (`magic::worked::protected`,
  `docs/dev/objects.md` "Protection"; #1170): a unique, an item of Proof, and
  `World::quest_objects` (every fixed quest's `hand_in` object, bring or deliver, until the quest
  is completed and not repeatable, and an active rolled quest's drawn one). A reward is spared
  only when another quest asks for it. Only `LevelState::objects` is read: inventories and
  chests are never touched.
- **Draws**: one `chance(percent)` per item, cells in position order, each pile top first, from
  `WorldState::ruin_rng` (`Rng::ruin`, the `ruin` stream), made on the first draw like
  `levels_rng`: a run whose spells never reached a pile the table touches hashes as before, and
  its keyed stream never moves for it.
- **Told**: for the cells `Perception::sees_actors_at` (the snapshot before the cast), one `say`
  per kind of goods lost (`Stack::same_goods` and the row's words), in the order first lost:
  "The scroll labelled ZUNBAR burns up." (`Lore::title`), "3 potions of healing freeze and
  shatter." (`Lore::describe`). Said directly, so the lines come before the cast's blows, which
  `say_spell` reports after. The pile is set with `LevelState::set_pile` (an emptied one goes), and
  the remembered pile follows when the cell is next seen.
- **Tests**: `world/magic/ruin_tests.rs` (the table at a fixed seed, the words, quest objects and
  uniques, carried things, traps, the stream), `content/ruin.rs` (the file's checks).

## Zones

An area that lies on the floor for a time (`world/magic/zone.rs`; the design's §7 "Zones", #1000).
Balefire, Reek, Mirk, Slick, and Fume (scroll only) lay one, and so do the flasks of Reek, Mirk, and Slick
(stinking, darkness, oil: `docs/dev/potions.md`), with `[spell.effect] zone = { kind, turns }`
(Hagolscūr's hail lays `rime` through `lay_zone_around`: `docs/dev/magic-items.md` "Unique items")
(`SpellZone`, `ZoneKind` in `content/spell_def.rs`, checked at load: a zone lies on a burst's
or a line's cells).

- **State**: `LevelState::zones: Vec<Zone>` (`kind`, `cells`, `until`, `by`, `harm`, `light`,
  `spell`), saved, hashed, and `LevelState::zone_memory`, what the player saw.
- **Rules**: fixed cells, never spreading (owner, Q3); a new zone takes its cells from the old
  (`lay_zone`); `by` is whose kill it is, never who it spares (Q14); past `until` it does nothing,
  and `zones_fade` drops it at the end of the turn, on the current level, quietly. No zone on the
  overworld (`can_loose_here`).
- **Hooks**, one line each: `zone_turn_start` first in `ai.rs::creature_turn` (before a sleeper's
  rest and a stride) and in `schedule.rs::run_turn` as the player's next turn begins (`fire`,
  `fouled`, `rime`: the cold type's rule through `zone_fouls`, as a cloud's poison); `zone_tread` in `ice.rs::after_tread`, every step's one hook (`fire` onto, `slick` onto
  or off); `LevelState::darkened` in `LightCache::sources` and `LevelState::shade` in the light pass,
  the player's (`perception/lighting.rs`) and a creature's (`sight.rs::light`) alike (`dark`); the fire's cells
  are sources in `LightCache::sources`, each keyed by `zone_key`, a light of the fire type's
  `fire.light`. A stride stops short of a zone's cell (`stride.rs`), so a coarse turn never crosses one
  unburnt.
  `smoke` (the potions wave 2 design §9.2, #1225): `LevelState::sight_stops(content, viewer, now)`
  is the closure every viewer's line of sight is computed with (the player's `perception/seeing.rs`, the
  bonded beast's, a creature's in `ai.rs` and `surprise.rs`, the missiles' in `perceive.rs`): opaque
  terrain or smoke, and every cell for a viewer standing in smoke. `LevelState::smoke_hides` (a
  smoke cell not beside the viewer) keeps it from being seen in `perception/seeing.rs`'s transparent pass
  and in `sight.rs::sees_by`. `is_opaque` itself is unchanged: light, missiles, bursts, and
  zones pass. Rest's kept line of sight (`rest.rs::watched_in_sight`) steps aside while smoke lies.
  Creatures tagged `eyeless` are no different here: they see by the same rules.
- **The cast**: `cast_damage` takes the cells before the cast (`zone_cells`: a burst's centre moves
  when who stood in its way falls) and lays after `spell_lands`; `cast_hex` hands a hex with a zone
  to `cast_zone`. A fire's `harm` is rolled once as it is laid (the spell's `Cast::roll`), so nothing
  draws at a burn; ice under a fire melts as it is laid; `fire`, `rime`, and `slick` lie only on walkable
  ground out of open water, `fouled`, `dark`, and `smoke` on anything sight passes through.
- **Clearing**: `LevelState::clear_zone_cells(cells, kinds)`. Cold's `douses` reads it in
  `spell_type.rs::douse` (`[Fire]`). Gale's `clears` reads it in `spell_rule.rs::cast_gale`
  (`[Fire, Fouled, Dark, Smoke]` from its data) on the cells of its line. Rain clears nothing.
- **What the player knows**: `Perception::zones`, the zones on visible cells; `remember` keeps
  them in `zone_memory` as terrain is; `PerceptionView::zone_at` is visible, remembered, or nothing
  on a hidden cell. A dark cell is not visible without darkvision, so it shows by the dark itself.
  Smoke on a cell in the line of sight but not seen is in `Perception::zones` too, and
  remembered, so smoke shows from outside it where the cell is known.
  The words are `ui/look.rs::zone_words`, the tint `ui/zone_tint.rs`.
- **Determinism**: a fire's roll at the cast; Slick's check (two draws) at the step; the type's
  rider's chance per creature harmed; nothing else, and a level with no zone only reads an empty list.
- **Dev**: `zone:KIND@X,Y,R` (`zone_dev`: by the player, ten turns, a fire's harm 4, no time); the
  `truth` layer has a line a zone, JSON `--state` a `zones` list.
- **Tests**: `world/magic/zone_tests.rs`, `world/health/smoke_tests.rs` (smoke, Fume, Gale, Flare),
  `ui/look.rs` (the words' snapshot), `ui/zone_tint.rs`.

## Spell types

What every spell of a damage type does beyond its damage (the design:
`docs/design/spell-types-and-new-spells.md` §3 to §5, §10).

- **Data**: `[types]` in `assets/data/spells.toml`, one entry a damage type, documented there;
  `content/spell_type.rs` parses and checks it (`SpellRules::types`; `Content::spell_type(kind)`, none
  for a type without an entry). `spell_type::parse` runs apart from `SpellRules::parse`, which
  skips the table, because it needs the statuses and lights loaded. A new rule is a field on
  `TypeSpec` and `SpellType`, a hook, and a row in the table of `xtask/src/wiki/spells.rs::types`.
- **Hooks** (`world/magic/spell_type.rs`, one line at each place on the cast path):
  - `spell_type_lands` in `cast.rs::spell_lands`, after the cast's own status and riders: the
    `rider`, then `ends`. It walks the `harmed` list: `Strike::Hit`, not the `reached` list its
    own status falls on, which counts `Strike::Resisted` (one that resisted it all takes no burn
    and makes no draw). A scroll's, a wand's, a reflected, and a mishap's cast all pass here
    (`learn.rs::backfire_spell` goes through `spell_lands` for it, so the scroll's own status
    falls on the reader too).
  - `cast_burst` (`world/magic/spell.rs`) for `Caster::Actor` only: the ice (`burst.ice`, a spell's own
    `heat` or `frost`, or else the type's), then `spell_type_burst` (`shatter`, `douses`, `fire`).
    With a `blast`, `doors_blasted` lists the shut doors before `World::blast`, so a blast never
    reaches a door through a wall it breaks, and `blast_doors` breaks them after it. `shatter` reads
    the burst's `blast` × `SHATTERS_UM` (100 µm a point: Shatter's 1000 is ice under 10 cm, what
    bears a person; `blast` as µm would be a 1 mm skin that bears no one).
  - `spell_type_bite` in `spell_strikes` (`world/magic/spell.rs`), after Poison lore's bite and before
    `resisted`: `bite` reads the target's hit points now.
  - `spell_type_shove` in `spell_strikes`, after `wounded`, on one who lives, unless the spell has
    `shove = false` (`spell_strikes`'s `shoves`, `def.shove` from `spell_attack`, `true` from
    every other caller; Magic missile; its roll's words then leave the type's words out,
    `spell_words.rs`): `combat::big_hit` on
    the hit points taken, or a confirmed critical. Away from `source.0` (a burst's centre, a ray's
    caster), else from the caster for the one at the centre; the caster there has no way and
    stays. A status blocking `Step` holds it (`Effects::blocking`). `weapon_active.rs::drive_back`
    moves it and pushes `Event::ActorMoved` to `made`; `read.rs::say_spell` reports it after the blow
    (`knock_back`'s direct `say` would come before it) and a blast's `Event::DoorBroken`, seen, too.
  - `corrodes` (acid's; the potions wave 2 design §9.3) in `spell_type_lands`, after the rider,
    for the player among `harmed`: `corrode.rs::spell_eats_gear`, the first piece they wear (the
    body armour first) takes acid's item damage, no chance roll, the material's one draw, said
    as a corroding creature's touch. Item damage is the player's pack's alone, so a creature's
    gear is never eaten.
  - `immune_tags` has no hook on the cast path: `spell_type::lay_immunities` at load (after
    `load_creatures`) adds the type to the `immune_kinds` of every creature type of the tag (#1620),
    so `Actor::resistances`, Knowledge's `known_resistances`, and the wiki all read it, and no creature file names it. It stands against any harm of the type, as a
    `resist` line does: a Withering blade too, though no blow reads the rest of the table.
    `Caster::Trap` and `Caster::Place` keep their own data and read no type. Blaze is not on this
    path.
  - `spell_type_cell` in `cast.rs`: at radius 0, on the cell of the creature a single-target spell
    struck, hit or missed; with no creature on the cell aimed at, if the ray got there (the
    design's "last cell of the line" would freeze the far end of a ray, past the aim, and it
    flies its whole range: no bridge could be built), else the last it reached. A line's arm in
    `cast_damage` calls it on the line's last cell: not `cast_bolt`, which Fire breath shares. A
    cone has no world rule.
  - `spell_type_spreads` (`world/magic/spell_arc.rs`) in `cast_damage`, once, after the shape's arm and
    before `spell_lands`, so `say_spell`, the riders, and the marks read every strike alike. Each
    arm hands back what it rolled (`cast_burst`, `cast_bolt`, `cast_cone`, `cast_single`,
    `spell_attack`), and each spread strike is `spell_strikes` at that number: no dice, no roll to
    hit, no Evasion (`spell_hurts` is an area's). It walks `made` by index as it grows, so a creature
    harmed, however it was struck, conducts and arcs once (one the water struck only arcs:
    a relay through a line of waders would carry it past the reach, and relayed falloff
    compounds to more than the direct one); `Strike::Hit` only, on the cell in its event (a dead
    one's too). `conducts` for every shape, `arc` for a ray, bolt, touch, or line. Conducting
    (#3387): `World::water_reach(cells, reach)` is a cheapest-path walk over 8 neighbours from
    every cell at once (a `BinaryHeap` and a `BTreeMap<Pos, (cost, source index)>`; ties to the
    lowest index), each cell entered adding its terrain's `conducts`
    (`TerrainDef::conducts`, above 0; ice and dry ground have none), keeping only costs below the
    type's `conducts = { reach }`: bounded by the reach, so a lake costs what the reach covers.
    Each wader not yet struck takes `harm × (reach − cost) / reach` rounded down (`carried`; no
    strike at 0), deep water included (it conducts since #3387, at its dearer cost), no swimmer
    bonus (the owner). The cast's own blows, all at the roll, conduct first and together, one walk
    from all their cells (#3448's review: a wader beside a line's second victim takes it from that
    one, not by its dearer way to the first); one an arc struck conducts alone, at what it took. `Spread::carried` keeps each spread strike's harm, so an arc jumps at what
    the one it leaves took. A flyer (`World::flies`, docs/dev/creatures.md "Flying") is never a
    wader and, struck, starts no walk. A `retinue` never stands anywhere. Fire breath shares
    `cast_bolt` and a mishap `cast_burst`, but only `cast_damage` calls this, and the turned-back
    flight runs after it, so a reflected spell spreads nothing. The event drawn is the first
    flight only: an arc is told by `Event::Attacked`, as the owner's Q4 and the design's
    "Perception" have it, with no preview on aiming.
  - `SpellData::effect.arcs` and the `count` key of `[spell.grows]` on such a spell
    (`Grows::jumps`, whole rungs; `Grows::count` stays a summon's): `Actor::spell_reach`
    gives them as `Reach::jumps`, climbed as a reach ladder, and `reach_words` says `jumps 3`.
    With `arcs` the reach is `ARC_REACH` (2) for every jump, certain or by the draw, and a jump
    needs a line clear of what is opaque (the design says only "within 2 cells"; a chain through
    a wall would strike what no one could see). `arcs` is refused at load off those four shapes
    and on a type with no `arc`.
  - `MagicEffect::SpellType { arc_chance, when }` (`MagicMods::arc_chance`, the highest): read
    in `spell_type_spreads`, by the caster's talents. Conductor's.
- **Flash** (`flash`, a light preset; #2281): `world/magic/flash.rs`. `World::flash(kind, origin,
  cells)` is one line in each shape's casting code: `cast_bolt` (the path, a trap's own cell
  included), `cast_burst_reaching` (the burst's cells), `cast_cone`, and `cast_single` (the
  flight; a touch's one cell), each with its origin, so every caller (spells, scrolls, wands,
  traps, creature casts, breath, a mishap's burst) flashes and no type check is on the callers.
  What makes its own spell event outside those four calls `flash` itself, keyed by its own damage
  type: a reflected flight (`reflect.rs::turn_back`, the way back), a fork
  (`fork.rs`, from the first to the second), an arc or conducting (`spell_arc.rs::spread_strike`,
  from where it came to whom it strikes), Blaze (`element_gifts.rs`), the rise by fire's burst
  (`stars.rs`), and the hexes, zones, webs, Gale, and a thrown hex flask (no damage type today,
  so no flash; a hex given one would). The dev `effect:` action does not. The cells go into `LevelState::flashes` (`BTreeMap<Pos, LightId>`,
  saved, serde default; a cell flashed twice keeps its first light), and
  `light/cache.rs::LevelLights::sources` lists them after the fire zones, keyed by `flash_key`
  (`CARRIED | FLASH | y << 16 | x`: no actor id reaches bit 57, so `is_flash` tells one;
  `SeenLight::is_flash` for the client). Everything that reads light reads them: the perception,
  creature sight (`sees_now`, surprise), `glare.rs`'s dazzle, Nightside; a darkness and a douser
  remove them as any source. **Cleared** when the player's next action begins:
  `World::take_flashes` (every level's) in `World::apply` before `player_acts`, given back by
  `give_back_flashes` when the action spent `Nothing` or `NoTime` (no turn passed); and before each
  turn's `act` in `rest.rs::keep_at` (rests, runs, digging); `apply` gives them back too when a
  long action ran no turn (the turn and time unchanged). A turn of a long action that leaves
  flashes on the level is perceived at once (it would be gone by the next), and one the player
  sees within `stop_within` stops the action (`Ended::Said`; one farther off goes on, as a fight
  seen far off does). No draw. On screen it fades out after the spell strikes (the light
  preset's `fade`, visual only;
  docs/dev/rendering.md "Flash fade"). Tests: `world/magic/flash_tests.rs` (the path
  lit that turn and not the next, walls, a deer beside it seen and seeing the caster, a type
  without one, a drow dazzled, a save and a no-time action, a long action stopped by a flash
  seen and not by one unseen, one of no turn), `fork_tests.rs` (a fork's way), and
  `world/combat/reflect_tests.rs` (the way back).
- **`World::lay_fire`** (`spell_type.rs`): the one laying of a fire on a walkable cell, longest
  wins; Blaze's `kindle` calls it, and a burning missile's `come_down` keeps its own (it adds to a
  pile). `douses` goes through `shoot.rs::put_out`, burning objects there with it.
- **Burning**: `assets/data/status/`; the light is the status light (`StatusDef::light`,
  `ember`, radius 1: `LightCache` sheds it for every actor). `quenched = true` is the status field
  for "water ends it": `World::quench` from `ice.rs::after_tread` (every step's one hook, the
  player's, a creature's, a displaced one's) on open water, and from `fall_in`. A knock-back or a
  teleport into water does not (no step).
- **Words**: `SpellType::words`, appended in `spell_words.rs::roll_words`, the one place the menu,
  the `spells` dump, and a wand's description read.
- There is no Numbing cold talent (its rider is cold's). The `rider` hook on `spell_mod` has no
  shipped user, for a talent that wants one (`when = ["fire"]` works beside the type's own).
- **Determinism**: one `below(100)` per living creature harmed, only for a `chance` below 100,
  in `spell_lands`' order; before those, one per creature harmed with someone to arc to, past the
  certain jumps and below a chance of 100, in the order struck; the rest draw nothing. **Saves**: a status is data, a fire
  is `LevelState::fires`, a flash `LevelState::flashes`, a broken door its ground and its pieces.
- **Tests**: `world/magic/spell_type_tests.rs` (the draw by seed, the fire-immune, the light, water, the
  numbing on hit and miss, cold ending Burning, a ray's one cell, a burst by its type, a spell's
  own field, the fire left and doused, a place's burst reading nothing, the rider hook, the words,
  a mishap), `world/magic/spell_arc_tests.rs` (the arc's draw by seed, the jump back at the caster and an
  ally, a chain's jumps and end, the wall, the pond in id order, the falloff, the reach, a line's
  cheapest source, no relay,
  deep water, the bounded walk on a lake, Conductor, ice, a burst, the
  `arcs` load checks), `world/magic/spell_type_force_tests.rs` (a big hit and a small, a critical, the held, a
  burst outward and its centre, the report's order, doors locked and trapped, chests, Fireball's
  doors, thin ice and a plunge, poison and Blight's two, the bite's edge, the undead in the dump,
  Corroded's ticks), `content/spell_type.rs` (the load checks).

## Teleports

`world/magic/teleport.rs` (#3662; tests `world/magic/teleport_tests.rs`): every magical move goes
through `World::teleport(moves, events)`, the one entry point, each `(actor, cell)` of `moves`
moved at once (no step, no tread; `World::move_actor`, `Event::ActorMoved`).
`World::teleport_away` is the random one, to a cell of the level's margin (`world/turn/focus.rs`)
other than the victim's: the potion of blinking (`health/potion.rs`), a spell's and a lesson's
`teleport` mishap (`miscast.rs`, `learn.rs`), a feature's outcome (`fixtures/outcome.rs`), an
unstable room's warp (`fixtures/warp.rs`), the rod of teleport other (`rod.rs::rod_teleport`).
The Blink spell (`spell_rule.rs::cast_blink`), a creature's blink (`creatures/blink.rs`), and a
miscast's `swap` (both actors in one call) choose their own cells. A random landing is drawn one
way only, `World::draw_landing` (`teleport/landing/<actor key>`, even over the cells in order).

- **The anchor**: `[teleport] anchor` in `data/rules/tuning.toml` names a status
  (`data/status/830-anchored.toml`); one holding it is never moved, and `World::held_by_anchor`
  says the first anchored one's failure (`fixtures.teleport_fails`, `teleport_fails_who` for a
  creature the player sees) and moves none. A level plan's `no_teleport` (`content/dungeon.rs`,
  copied to the level's record) lays the anchor on everyone there through
  `fixtures/rooms.rs::dwell`, as a room's `status` is held: at once on arrival (`settle_in`, its
  `start` line is the arrival's word), refreshed each stretch of time, easing by its `eases` once
  they leave. A creature's AI asks `World::anchored` before choosing a blink (`blinks_at`).
- **Nothing else holds**: a rooted type (`rooted.rs`) is moved, and every status whose `blocks`
  holds `step` (held, webbed, pinned, engulfed, swallowed, latched) ends (`World::ended`).
- **The landing**: `World::lands_on`, walkable and in focus, traps and ice included; no flood from
  the level's way in. One landing on another actor not moved in the same call is set down on
  `travel.rs::free_cell_within` from that cell (ring order, a cell one could walk to from it, so
  deterministic and cascading past a crowd; its own cell when none), and each of the two loses
  `[teleport] collision_percent` of its own maximum hit points, rounded up (`Harm::Place`), said
  (`magic.teleport_collides`) where the player sees the cell.

## Small rules

Ten spells with one rule each (#1001; the design `docs/design/spell-types-and-new-spells.md` §7
entries 4, 6, 11, 18, 21, 31, 32, 33, 35, 36; §8 for their class rows and scrolls). Every one has
its scroll (`objects/scroll_of_<id>.toml`) and a class row (`talents/<id>.toml`, granted: wizard 6
Blink, 9 Shatter; priest 18 Rebuke, 24 Benison; druid 9 Bramble, 20 Gale, 30 Cloudburst; witch 24
Leech; bard 25 Thunderclap, 40 Sense the quick, gone since #3135). The rules live in `world/magic/spell_rule.rs`, each
behind one line of `cast.rs`; the fields in `[spell.effect]` (`spell_def::effect`, which now takes
the shape too and refuses each field off its kind and shape).

- **`range = 0` on a burst** (Thunderclap, Benison): `SpellData::about_caster`. Allowed on a
  `damage` or a `heal` burst only, with no `range` ladder; `aimed()` is false (the menu's
  `Aim::Nothing`, a scroll read at once), `base_range()` and `Actor::spell_reach`'s range `None`
  (so no "range" in the words); out of hindering armour it is cast in no caster style (it rolls no attack). `cast_damage` takes the
  caster's cell for the missing aim and skips `within_reach`. No cell is left out: the caster is
  in it and takes the centre's full roll (the edge's half is everyone else's at radius 1) and its
  status (Thunderclap's Stunned 1; the owner's Q14). Force's shove has no away for the one at the
  centre. Scroll savant's `spares_self` still spares a reader, as it does any own burst.
- **A heal over an area** (Benison) is only a burst about its caster (`spell_def` refuses any other
  area heal): `cast_heal_about`, one roll for the caster and every ally of theirs
  (`Ally::master`, not in the retinue) in the burst who is hurt, in actor id order, each through
  `World::spell_heals` (the touch heal's tail, said); every undead in it, friend or foe, is seared
  (below). Refused, no mana, no time, when none is hurt and no undead is there.
- **Healing harms the undead** (#1278, `world/health/heal_harm.rs`): a healing spell is one of kind
  `heal` that is not `aims_corpse` (Mend, Cure wounds, Benison; Grave feast drains, it does not
  heal; `World::perform` sends it to `cast_heal`), decided from its effect, no data field. On an actor whose creature carries the
  `undead` tag (`heal_harm::UNDEAD`, `World::is_undead`) the heal is `heal_harm::harm_of(def)`:
  the same spell as a `damage` spell of the `fire` type (no holy type, the owner's Q2, as Rebuke),
  noun "light of mending", verb "sears". A touch (`cast_heal` → `World::heal_sears`) goes through
  `cast_single` with that def: the touch's attack roll, `Cast::roll` (rung, value, hooks) as the
  dice, `Cast::own_skills` for the aim, reflection as `cast_damage`'s; never refused as "not
  hurt". Benison (`cast_heal_about` → `World::heal_sears_about`) strikes each undead in its cells
  (the caster aside) through `spell_hurts` at the one roll, Evasion halving it, then `spell_lands`
  says it and lays fire's rider. Scrolls and wands reach the same code through `perform`; a cast
  paid in mana makes its miscast check as any other. Creatures: `creature_cast::wounded_friend`
  returns none for an undead caster and skips undead friends, so no creature heals an undead. No
  race is undead (the player's creature carries no such tag). Tests: `heal_harm_tests.rs`.
- **`leech`** (Leech; a percent, a single-target damage spell's): `spell_strikes` now returns the hit
  points it took (after resistance and the bite; a kill's too), and `spell_attack`, the one place
  a single target's roll is made, gives that share, rounded down, back to the striker through
  `World::leech`, never past their maximum. Read there and not in `spell_strikes` (the design's
  words) because `spell_strikes` does not know the spell. A reflected Leech mends the reflector, who
  is its striker then. The menu's roll says `half of it yours` (`all`, `part`).
- **`crystal = true`** (Soulglass, #1429; a single-target damage spell's, refused off that kind
  and those shapes as `leech` is): `spell_attack` marks its target (`World::glassing`, not
  saved) around `spell_strikes`, and a kill of that blow leaves crystals in place of the corpse
  (`World::crystallise`; `docs/dev/enchanting.md` "Soulglass"). The witch's at 16; its scroll
  `scroll_of_soulglass` (level 6) and that scroll's grimoire.
- **`only_tags`** (Rebuke; a damage or hex burst's, each tag one some creature carries,
  `spell_def::check_only_tags` once creatures load): `World::is_of_tags`. `cast_burst_at` is
  `cast_burst` with the filter (the traps', the scrolls', and Blaze's calls are unchanged); the
  untagged are not struck, so no event, no provoking. The burst's walls, ice, and type rule are its
  own all the same (Rebuke's fire on its centre). An undead ally is struck.
- **`only_sighted = true`** (Flare; an area hex's, the potions wave 2 design §9.2): `World::sees_flash`
  in `cast_area_hex`, `flask.rs::splash_hex`, and `creature_cast.rs::creature_hexes`: a creature
  with no eyes (`Content::has_eyes`: the `eyeless` tag of `data/rules/mind_and_eyes.toml`, the
  grave worm, the nightworm, the black pudding, the canoloth) is passed by. Nothing is drawn for it.
- **`only_terrain = "plants"`** (Bramble; an area hex's): `World::stands_on`, the `plants` flag in
  `data/terrain/` (grass, tall and dry grass, marsh, reeds, flowers, buttercups, bluebells,
  bush, forest floor, fungus).
- **`push`, `douses`, and `clears`** (Gale; a line hex's, `push` 1 to 3): `cast_gale`, from `cast_hex` when the
  spell has a `push` (a hex needs `status`, `push`, or `zone`). The creatures on `bolt_line` are listed in
  path order first, then each driven once, nearest first, `push` times `drive_back` straight away
  from the caster (`Dir::toward`): one with another behind it stays, one a status roots
  (`World::rooted`, shared with force's shove) stays. Each is provoked (`provoke`,
  as a blow), said "driven back" where seen. Then its fires go out (`put_out`), and the zones of
  the kinds in `clears` (a line hex's only) lose the line's cells (`clear_zone_cells`). The line
  stops at an opaque cell, so a shut door stands.
- **`blink = { cells }`** (Blink; a utility on `self`, `cells` 1 to 10): `cast_blink`, refused
  (said, nothing spent) while anchored (`held_by_anchor`). The cells a teleport may land on
  (`World::lands_on`), not the caster's, within `cells` (a round reach, `radius2`) in cell order,
  through walls or not (`blink_cells`); refused, no mana, with none. One drawn
  (`World::draw_landing`), then `World::teleport` ("Teleports"), which ends held, webbed, and
  pinned (they block `step`, not `cast`).
- **`unlock = true`** (Knock, #3110; a `utility` `touch`; tests `world/fixtures/knock_tests.rs`):
  `World::cast_knock` (`world/fixtures/knock.rs`, the wizard's class active until #3110, now a
  Transmutation spell anyone learns from its grimoire or reads from `scroll_of_knock`). Cast at a
  cell beside the caster (`use:knock:X,Y`); `SpellData::aims_lock` makes the aiming mode start on
  the first lock beside the player (`PerceptionView::locks_beside`, the cells `beside::Target::Lock`
  fits) and say "There is no lock there." off one, and the abilities menu greys it with "no lock
  beside you" (`Beside::Use(Ability::Spell)` → `Target::Lock`). A cell not beside the caster is
  refused (`TOUCH_NEXT_TO_YOU`); a mimic the player takes for a chest is found out (`Reveal::Knocked`,
  no blow) once the cast is paid; a locked closed door or shut chest has its lock removed, nothing
  opened, no trap sprung; anything else is refused with "There is no lock there to spring.", no
  time and no mana. Price, check, and miscast are the cast path's.
- **`weather = { kind, hours }`** (Cloudburst; a utility on `self`, 1 to 24 hours): `cast_weather`
  sets `WorldState::weather_override` to `weather::Override::lasting(kind, now, hours)`, refused
  without the open sky when `open_sky`. A wet kind (rain, heavy rain) then puts out every fire on
  an unroofed cell of a sky-exposed level and quenches (`World::quench`) everyone on one.
- **`rite = "consecrate" | "defile"`** (Consecrate, Defile; a utility on `self`,
  `content::SpellRite`, #3120): `World::cast_rite` (`world/classes/rite.rs`) refuses, said and
  free, a caster who does not lean to the rite's side (`classes.rite_off_its_side`), then one
  with nothing for it to do; else it pays and does the rite at once (`docs/dev/faith.md` "The
  rite"). Its `mana` is given outright and its 10 `casts` are the rite's minute.
- **`senses = { reach, kind }`** on a status (Quick-sensed, Sense the quick's buff; `reach` 1 to 20):
  `World::heartbeats` at the end of `run_turn` pushes a `Heard` of `kind`, faint, with no
  hearing check, on a cell `World::guess` picks among the creature's and the 8 around it, for
  every creature on the level within `reach`
  that is not undead, a construct, an elemental (by tag), or an animated thing. Perception's `noise::perceive`
  leaves out the ones the player sees. The deaf feel nothing. `SoundKind::Heartbeat`, "a heartbeat", `q` in
  the sound layer. Its status glows (`data/spell_glow.toml`, divination).
- **See invisible** (divination, level 7, a buff on `self`): Seeing (`seeing`, five minutes),
  a status that `sees_unseen`: while it lasts `world::unseen_by_player` hides no one, the
  invisible and the shadowy in the dim alike (docs/dev/creatures.md "The unseen"). The potion of
  seeing gives the same status (a `vision` drink whose status `sees_unseen`). It glows
  (divination).
- **Shatter**: data only on force's rules, with the `shatter` burst effect (`data/effects.toml`:
  white and brief); Thunderclap's look too.
- **The class test** (`spell_list_tests.rs`): a full caster's book is three to twelve spells (Q13),
  and a hybrid has at most five (the bard's one spell by race, #3135); it has no
  "low boons" clause, as a class row is not what a spell is.
- **Determinism**: Blink's one draw, Benison's one roll, Leech's none (its strike's); the rest draw
  nothing. **Saves**: `weather::Override` gains `since` (when it was given), read by `Override::at`
  in place of `until` less three hours.
- **Tests**: `world/magic/spell_rule_tests.rs` (the leech's half and its cap, the undead's nothing, the
  words; the blink's draw by seed, never onto a creature, out of held, webbed, and pinned, nowhere
  to go; the clap on all in it, the caster too, no aim; the heal on allies only, refused; the
  rebuke on an undead ally and foe and not the living; the bramble sparing stone; the gale's order,
  the held, the door; the rain for an hour and what it puts out; the heartbeat rough and not for
  the undead, past its reach, or in sight; Shatter on a door), `content/spell_def.rs` (the fields
  refused off their kinds and shapes), `weather.rs` (an override's window), `noise/tests.rs`.
