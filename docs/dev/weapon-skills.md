# Weapon skills and fighting styles

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/12-character.md. Keep it current with the code, as CLAUDE.md says.

Weapon skills (M22, #134): data is `data/weapon_skills.toml`
(`content/weapon_skill.rs`: `WeaponSkillTable` with `MarkRules` (the scale clamped at
`MOST_PERCENT`, 100: a strong opponent never speeds training, #1095; the opponent's level
against `value / level_value`, `[marks] level_value` 10), the named `[worth]` curves and
`[rolls] gain` (`skills::Gain`), skills
(`WeaponSkillDef`: `id`, `name`, `phrase`, `Role`, curve, a curve over value per `Benefit` field); `SkillId` is an index in file order, in the content fingerprint).
**The scale** (#2828): a weapon skill or style holds a
value 0 to `skills::MAX_VALUE` (255, #3358), the regular skills' scale, 100 a master; a benefit list's points sit every `content::STEP` (10). **Benefits are curves**:
`WeaponSkillTable::benefit(id, value)` reads each field's curve, the regular skills'
`skills::Growth::Curve` (`Growth::curve` checks the points, `Growth::at` reads them: straight
between points, rounded down, level after the last). A list in data is the 11-number shorthand
(the points at value 0, 10, ..., 100) or `[value, amount]` pairs, the first at 0, for a step off
the tens; at every ten the shorthand reads its number, so a list that rises by 1 keeps its step
there and one that jumps by 2 or more spreads finer (great blades' damage 9 at 90, 12 at 100: 10
at 94). Every `speed` (and Two Shields' `ease_slow`) is two points, `[[0, 0], [100, N]]`: a
straight line, every point of value worth the same (#2834 §6, `docs/design/attack-speed.md`; the
speed at 100 per skill and style is in `assets/data/weapon_skills.toml`; checked by
`content::weapon_skill_speed_tests`). **Growth is the regular skills' rolls** (worked example: `wiki/src/weapon-skills.md` "Raising a weapon skill", tested in `xtask/src/wiki/examples.rs`): `worth(id, value)` reads the
skill's `[worth]` curve (by its `curve` name, the same shorthand or pairs, each point 0 to 255):
the percent of a use's earned marks (`MarkRules::earned`, the stance's and the talents' after)
that become marks on the skills' one scale (#3358), each whole hundred a mark and the rest a
chance of one more (`World::chance_marks`, `world/character/train.rs`, the `training` stream, as a
regular skill's marks); `gain()` the divisor curve; no code divides by 10. Weapons
name theirs (`category` → `ObjectDef::skill`, its role checked against what the weapon is),
shields bash (`bash` → `ObjectDef::bash`), races and classes give starting values
(`weapon_skills`, dice; classes `weapon_skill_choice`), creatures fixed values (an armed type's chosen so its weapon aims near `L/4`, #1169,
`docs/dev/creatures.md` "Variance by role"). The runtime side
is `weapon_skills.rs`: `WeaponSkills` (the regular skills' `skills::Trained { value, marks }`
per skill on `Actor::weapon_skills`, saved and hashed; `holds` is value 1 or more, and a skill not
held is not listed anywhere, the dumps, the screens, `PerceptionView::talents` for a `hidden` one),
`add_marks` (a skill not held appears at 1 with them), `roll` (`Trained::grow` by the table's
`gain`, the regular skills' spend; that skill only, #1188), `raise`, `raise_to` (a floor: `raise` only
from below, for a talent's `weapon_values` hand-out, Jack of all trades), `from_values` (starting values,
order-free). The player sees each held one's value
and meter through `PerceptionView::own_weapon_skills_held` (`OwnWeaponSkill`: the ladder step in
quarters, as a regular skill's) on the Skills screen's Weapons and
Fighting styles sections, and a level's roll on it through `weapon_skill_roll` on the level-up
screen (#2841). `World::mark_weapon`
(`world/character/skill_roll.rs`) is the one hook of weapon marks (`practise_at`, a background
story's `weapon_marks`, on the one scale as they are): it adds them, up to 255, and rolls
nothing (#3358). A level's roll spent on one goes through
`World::roll_skill(SkillRef::Weapon, ..)`, the regular skills' one path (`skill_roll`: the ladder's
`step` of the marks, a step up for a weapon the class names in
`known_for` (`ClassDef::known_for_weapons`), +1 for one it or the race starts in,
`ClassDef::starts_in`/`RaceDef::starts_in`; `levels_rng`). `advance:` takes a weapon id
(`World::advance_skill`; the loader refuses a weapon skill id that is a skill's). The words and
the weapon abilities a roll teaches go into the news (`World::ranks_news`), said after the attack
or at once by `advance:`. `cargo dev-cli dump --layers actors` shows `long_blades 37 (marks
41)`. The rules hook in at one place each: `Actor::attack_skill(kind, with)`
picks the skill of an attack (a blow: the wielded weapon's, else unarmed; `Melee` `with` a
shield: shield bashing; a shot: the launcher's; a throw: thrown; a kick: unarmed
whatever is wielded, `World::player_kicks`), and `fight.rs::resolve` takes the skills its caller
picked (`AttackSkills`: the weapon skill and the fighting style); `Profile::with(&Benefit)` and
`Actor::melee`/`ranged`/`thrown`/`bash`/`kick` apply to-hit, damage, and threat; `Actor::defence` adds
parry, and the style's `shield` (Sword and Board, Two Shields) to a held shield's (there is no
shield blocking skill, #1093); `World::attack_price` takes `speed` off the cost (in the one capped pool with Celerity and
Iron grip, `World::attack_speed_pool`), Sword and Board's `ease_shield` its percent off the
slowness of a shield beside a blow or a throw (`World::beside_shield`, `docs/dev/time.md`), and
`World::reload_price` `reload`; `World::sneak_multiplier` (`ambush.rs`) adds the attack's weapon skill's `sneak` (never a
style's: the loader refuses it on one; `docs/dev/surprise.md`) (`World::attack_cost`: the weapon's `attack_cost`; a shield bash costs the `shield_bash` skill's `attack_cost`, never the wielded
weapon's; bare hands and a throwing weapon thrown the `unarmed` and `thrown` skills' own,
`docs/dev/time.md`); the `unarmed` skill's `die` curve (`Benefit::die`, the loader refuses it on
any other skill) is the one die bare hands and kicks roll, `Actor::fist_sides` (1d3 without it; a
talent's `unarmed_die`, Clawed's, a floor under it; `Actor::kick` rolls the bigger of it and a
`kick_die`, the kick die's bonus on top when the bare hands' die is at least as big; #3011);
`World::resolve` (`fight.rs`) earns the player's marks (`practise`, through `practise_at`: the
earned marks, a dummy's share, the stance's `weapon_mark` (`StanceDef::marks`, rounded to the
nearest: a hit's 3 marks are 4 aggressive or in a frenzy), then the talents' `weapon_marks` (`OffenceMods::marks`), then
`World::mark_weapon`; a blow the player's shield
blocks trains no weapon skill; `World::level_of` weighs the opponent by its creature type's
`level`); a roll they make pushes "You feel more skilled ..." into the unsaved
`World::news`, said after the attack's own messages (`say_news`, also at the end of
`perceive` for a block in a creature's turn). Starting values roll from
their own stream (`character/weapon-skills/...`), so stat rolls never move. Presentation reads
`PerceptionView::own_weapon_skills` only: values and a bar, **never a benefit**. The benefit tables (#554, docs/design/combat-progression.md §3, §5; written per step, values 10 to 100): steps 1 to 5 keep the first
tables' numbers, steps 6 to 10 grow by family (light blades, precise, heavy, middling, launchers
and thrown; a pattern for writing the arrays, not a data concept);
`rank_ten_holds_the_family_tables` holds every skill's and style's value 100 to the design's table. `MAX_SAVING` is 60 (crossbows' `reload` at
100); a saving past 100 % in all (crossbows 100 with Marksman 100) prices the reload at the floor,
`Benefit::saving`'s 1. Tests:
`content/weapon_skill.rs`, `weapon_skills.rs`, `world/combat/weapon_skill_tests.rs`; the wiki's tables
are `xtask/src/wiki/weapon_skills.rs`. What values teach (weapon abilities, #561) is
`docs/dev/weapon-abilities.md`: a roll says it (`World::ranks_news`, called by `World::roll_skill`).

Target dummies (#1199; `world/combat/dummy.rs`, its module
docs the summary): a creature type's `training` table (`content/dummy.rs`, `DummyTraining`:
`percent`, `melee`, `ranged`, `breaks`; checked in `Content::load`) makes it a dummy, read by
`World::dummy(id)`. It is a creature so every attack reaches it through `World::resolve` as it
reaches anyone; one hook each: `World::creature_turn` (waits), `World::hurt` and `World::dies`
(nothing happens, so no XP, kill, loot, or quest credit), `travel.rs` (the player's bump strikes
it though it is peaceful), `World::resolve` (no surprise, approach, or sneak; no
`attacked_near`, noise, provoking, or `train_fight`; the marks go through `World::practise_on`,
which calls `World::practise_at` with the dummy's percent below its cap (a value: `melee` 20,
`ranged` 40; the marks stop there, a roll may pass it a little), `melee` for every kind but
`AttackKind::Ranged`, and pushes `dummy::LEARNED_ALL` when a value reaches the cap), and
`World::fly` (`World::dummy_catches`, docs/dev/ranged-combat.md). The one placed: Cēaptūn's
Gilde yard (`campaigns/ascmearc/data/creatures/training_dummy.toml`). Tests:
`world/combat/dummy_tests.rs`, `content/dummy.rs`.

Fighting styles (M22, #135) are weapon skills of `Role::Style`: rows
after the weapon skills in `data/weapon_skills.toml` with a `grip` (`content/weapon_skill.rs`:
`Grip`, `Style { grip, weapons }`; a style naming no `weapons` takes the rest of its grip,
`WeaponSkillTable::style_for`, one configuration one style: within a grip at most one style
leaves `weapons` out and no weapon skill is named twice, else a content error), the same values, marks, curves, and
`Benefit`s (plus `crit`, `ease_main`/`ease_off`, `bash`; which a grip may use is checked).
**Every rule asks the attack, not a skill**:
`Actor::attack_skills(kind, with)` is the `AttackSkills` of an attack (its weapon skill and its
style, `Actor::style(kind, with)`: blows by `Actor::grip`, the hands' hold; shots `launcher`;
throws `thrown`), and `Actor::attack_benefit(kind, with)` / `benefit_of(skills)` the weapon
skill's benefit `plus` the style's (and `attack_benefit` a talent's narrow `way`,
`Actor::on_its_way`: the elves' Way of the longbow and the rest), read by `Actor::melee`/`off_hand_blow`/`ranged`/
`thrown(item)`/`bash`, `Actor::defence` (the hands' style's parry and shield), and
`World::attack_price(id, action, with, skills)` (`World::attack_cost` of what the attack is made
`with`, less the pool: the speed of the weapon skill and the style together with Celerity and
Iron grip, capped; then the stance and the burden; priced as the attack begins, `docs/dev/time.md`); `World::resolve` practises the style
after the weapon skill. A profile adds the style's benefit right after the weapon skill's, before
the affixes and the stance. A kick (`World::player_kicks`, `door.rs`) is made whatever the hands
hold: unarmed fighting alone (`AttackSkills::only`), in no style, so no style speeds it either. Two weapons: a
`light_weapon` object fits every hand slot (`Content::fits`); `Actor::off_hand` is the second of
two weapons in hand; an attack in that grip costs both hands' prices times the style's `pair`
(`World::hands_cost`, `docs/dev/time.md`); `World::second_blow` (`fight.rs`) is the one place a melee attack's second
blow is decided, on `Cue::First` (its other cues are the free blows, `docs/dev/combat.md`): the
off hand's, `[two_weapons]` penalties eased by `TwoWeapons::eased`; else
Sword and Board's chance of a shield bash after a hit, one keyed draw only when the chance is
above 0; for the player (`player_attacks`) and creatures (`World::attack`) alike; it is an
attack `with` the off-hand weapon or the shield (`Actor::attack_skill` tells them apart by
`ObjectDef::bash`), silent, and resolved like any blow: its own weapon's skill and affixes
(`Actor::off_hand` gives its inventory position), its own blood, bleeding, and big hits; hunger's
`exert` stays once per action. Classes give `styles`/`style_choice`, rolled from
`character/styles/...` after everything else. Presentation: `PerceptionView::own_styles_in_use`
(the screen's `•`, the dump's `, in use`), never a benefit or penalty. Tests:
`content/weapon_skill.rs` (`styles_are_checked`), `world/combat/style_tests.rs`; wiki tables
`styles.md`, `style-benefits.md` and the classes' column.

**Stance styles** (#3014, `docs/design/martial-arts.md` N3): a style with `stance = "<id>"` in
place of a `grip` (`Style { grip: None, stance }`) is fought in that martial stance with the
weapon skills its `weapons` lists (blows' only, `Role::Unarmed` and `Role::Melee`, at least one;
the loader refuses both or neither of `grip` and `stance`, a stance no martial row has
(`content/stance.rs::check_styles`), and two styles of one stance). Its `weapons` are the one
home of the stance's weapons. `WeaponSkillTable::stance_style(id)` finds it; in
`world/combat/stance_style.rs`, `Actor::stance_style(with)` gives it for a blow of a listed skill
made in the held stance, and `Actor::style` asks it first, ahead of the grip's style (a staff in
the stance is not Staff Fighter's), so the blow trains it and its abilities hold
(`holds_for`, `ability_switches`); `Actor::fights_in(stance)` (the blows in hand of a listed
skill, or no style for the stance) gates taking the stance (`Actor::stance_refusal`,
`StanceRefusal::NotSoHeld`) and makes `Actor::fought_as` read the stance as Neutral with other
weapons. Parry is a benefit a stance style may give. Tests:
`world/combat/stance_style_tests.rs`, on a fixture stance, style, and ability.
The shipped ones (#3016) are `wind_style`, `stone_style`, `river_style`, and `serpent_style`,
hidden, each given at value 1 by its stance's talent (`talents/<id>_stance.toml`: `stance` and
`weapon_values`); Brawler is gone, so `Grip::Unarmed` has no style and bare hands outside a
martial stance train only Unarmed.

Two shields (#611; `world/combat/two_shields.rs`, its module docs the summary): `Grip::TwoShields`
(`Actor::grip`: two held objects with `bash`), the `two_shields` style (`hidden = true`, no class
gives it), and `[two_shields]` (`TwoShields`: `to_hit`, `slow`) eased by `Benefit::ease_bash`/`ease_slow`
(checked per grip like
the others; `shield` and `bash` are allowed for the grip too), mirroring `[two_weapons]`. Shields
fit every hand slot (`Content::fits_properly`, as light weapons; `equipment::free_slot` tries an
object's own `slot` first, so spawn data and kits still put a shield in the off hand). One hook
each: `Actor::melee_skill` (shield bashing in the grip, so `attack_skills(Melee, None)` and
`held_skills` read it), `Actor::blow_item` (what a plain blow is priced with: `travel.rs`,
`ai.rs`), `Actor::opening_bash` (the first blow: `fight.rs::player_blow` and `World::attack`),
`World::other_shield` (the follow-up, from `off_hand_or_bash`), `Actor::bash_with` (the to-hit
bane on every bash in the grip, `Actor::bash` too), `World::shields_slowed`
(`World::attack_price`, after the stance). Two shields leave no free hand, so a spell with a
gesture is refused (`world/magic/free_hand.rs`; the old spell-failure bane retired with the spell
components design §8). Hidden: no choice until held, `WeaponSkillDef::hidden`
read by `PerceptionView::talents` (a talent needing a hidden skill the player does not hold) and
`talent::may_take` (a hidden choice is a bad choice); like every skill not held it is not listed
(`WeaponSkills::holds`). No talent of its own: Anvil and hammer went in #965, and Loose straps
and Craven's wall in #774. Tests: `world/combat/two_shield_tests.rs`, `content/weapon_skill.rs`
(the benefit tables, the refusals), the screen's and the equipment screen's unit tests; wiki:
the banes in `style-benefits.md` (`rank_table`'s bane columns).

Extra limbs (#1808; `world/combat/extra_limbs.rs`, its module docs the summary): what a grown
hand holds (`Actor::extra_held`: Three-armed's third hand, Prehensile-tailed's tail) is extra
to the pair's grip, which `Actor::grip` reads from the main and off hand alone. One hook each:
`Actor::extra_style` (from `Actor::style`: an attack made `with` a grown hand's weapon is fought
in Twin Blades unless the pair holds two weapons, with its shield in Sword and Board unless the
pair holds a shield beside a weapon or two shields; nothing changes for anyone with nothing in a
grown hand), `Actor::block` (Defence: the pair's style's `shield`, or the grown hand's shield's
style's, the larger), `Actor::styles_in_use` (both styles listed), `World::extra_limbs` (after the
second blow, in `World::attack` and `player_attacks`: each weapon's blow, `Actor::held_blow` at the
off hand's penalty; each shield's bash after a first blow that hit by its style's `bash`, one draw
`fight/extra_bash/<key>/<slot>` only when the chance is above 0; struck as `Free::Second`), and
`known_attacks` (the `Third hand` and `Tail` rows). Shield bonuses never add up: the best counts.
Tests: `world/combat/extra_limbs_tests.rs` (each combination, the tail's refusals, the gifts' stat
costs, what falls when a gift goes).

Caster styles (#571, combat progression family): spells that roll to hit
(`SpellData::rolls_to_hit`: a damage spell, a ray, a bolt, or a touch, resolved by the attack
roll) draw on no weapon skill (the schools' skills went with #1263, docs/dev/caster-styles.md)
and a style of a caster grip (`Grip::RangedSpell`,
`TouchSpell`, `ArmouredSpell`; `Grip::casts`; their styles name no weapons).
`Actor::spell_skills(content, spell)` picks the style the spell
is cast in (`world/magic/cast_style.rs`'s `Actor::spell_grip`, docs/dev/caster-styles.md "How one
casts"): armoured first (`Actor::in_armoured_grip`: the armour hindrance before any ease at
`[somatic] grip_at` or more, #2820), else for a spell that rolls
to hit a touch's Toucher or any other shape's Sniper, none for a spell that rolls no attack
(#1251);
`Actor::attack_skill(Spell, _)` is `None`, `Actor::style(Spell, _)` stays `None`
(`styles_in_use` marks Battle caster in such armour, never Sniper or Toucher). The one reader
of the roll's benefit is
`world/magic/cast.rs::cast_single` (own casts paid in mana only; a scroll or a wand keeps the bare
roll): `benefit_of(skills).at_distance(distance, table.spell_attacks())` (`[spell_attacks] far`,
default 5: Sniper's `far_to_hit` and `far_threat` from there) goes into `Profile::with` after the
spell's to-hit scales; `World::spell_practised` calls `resolve_triggers` with `AttackKind::Spell`
(Spell guard; `struck` fires for the one struck
as for a blow; `kill` and `big_hit` are not raised for spells, decided). The marks are the whole
cast's, once, at its end (`World::practise_cast`): the style it was cast
in, on every spell paid in mana, by its outcome, lands or not, at the `caster` `worth` (#1251,
#2840, #3358). Battle caster eases no hindrance: its `armour` ease moved to the armour
skills' `hinder` (#2822, the spell components design §7.5). No `speed` for the
caster grips (the loader refuses it: where one casts from never quickens a cast). `Benefit` fields of theirs: `far_to_hit`, `far_threat`, `cells` (Sniper's
reach), `bonus` (Toucher's roll) (checked per grip like the others; `cells` and
`bonus` join the cast's hooks after the talents' and items', `Actor::spell_mods_in_style`). Creatures' spells (`world/creatures/creature_cast.rs`) practise nothing and read no caster style, so no
creature data gives values in them. Classes: wizard and druid Sniper 10, witch and priest
Toucher 10, paladin Battle caster 10. Talents: none new;
Stylist (a chosen style) may choose a caster style, reading it 10 higher. Tests:
`content/weapon_skill.rs` (`the_caster_ladder_loads_and_is_checked`),
`world/magic/caster_style_tests.rs`.

Armour skills (#2821, the spell components design §7; `world/combat/armour_skill.rs`, its
module docs the summary): rows of `Role::Armour` (`light_armour`, `heavy_armour`, `curve =
"armour"`, its own `[worth] armour`), listed in the Skills screen's Armour section
(`Section::Armour`, between Weapons and the styles; the level-up screen's group likewise). Their
only `Benefit` fields are `max_dex`, `protection`, and `hinder` (the loader refuses any other on
them, and those three on any other role). `Role::attacks` is false for them as for a style: no weapon names
one (`Choice::WeaponSkill` options, the background's best weapon, Tempered, a `weapon_values`
hand-out that names no `skills`, and the wiki's weapon tables leave them out). Pieces name theirs
(`armour_skill`, `docs/dev/equipment.md`). One hook each: `World::armour_struck` (from
`World::resolve`, after `train_fight`, and from `cast.rs::spell_attack`: an attack aimed at the
player marks each skill of the pieces worn once, `World::practise` weighed by the attacker's
level), `World::armour_gestured` (`cast.rs::cast_spell`, a spell paid in mana that went off,
fizzled or not: a somatic spell marks the skills of the worn pieces that hinder casting, an
attempt weighed by `MarkRules::spell_level`, the difficulty less `[marks] spell_from` 8),
`Actor::armour_max_dex` (`Actor::defence`, each worn piece's cap), `Actor::armour_protection`
(`Actor::protection_plus`, the body armour's skill's), and `hinder` in
`Actor::armour_spell_cost` (`world/magic/hindrance.rs`, #2822: percent off each worn piece's
share of the casting hindrance, after its Mage-wrought ease, by the skill the piece names). Classes give starting values
(`weapon_skills`); Stalwart's need is
`any_weapon_skill` of both at 20. Creatures hold none unless their data gives values. Tests: `world/combat/armour_skill_tests.rs`,
`content/load_items.rs` (the pieces' check), `content/weapon_skill.rs` (the refusals); wiki:
`armour-skills.md` (`xtask/src/wiki/weapon_skills.rs::armour`).

The schools of magic are no rows here, with no benefits, talents, or abilities of their own
(#1263): a spell's school is only its category (docs/dev/caster-styles.md).
