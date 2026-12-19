# Skills

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/12-character.md. Keep it current with the code, as CLAUDE.md says.

Skills (#132) live in `ascmearc-core`: `skills.rs` (`Skills` per actor: trained
skills only, a missing one is untrained and gives nothing; `Effect` and `Use`, the typed benefit
and training-mark hooks; `Benefit` growth by `steps` or a `curve`; `Ladder` and `RollRules`, the
skill rolls' data; `Skills::mark` adds a mark, `Skills::roll` applies a roll and spends the
marks), `content/skill.rs` (`data/skills.toml`: the skills, `[ladder]`, `[rolls]`; adding a skill
is one entry), `world/character/train.rs` (marks for the player only, each through `World::mark_skill` in `world/character/skill_roll.rs`, the one hook (a quest's `skills` reward marks there too, docs/dev/quests.md), drawn from the `training` stream in
`WorldState`, no keyed draw; nothing said), and `world/character/skill_roll.rs` (#230: the
level-up rolls, below).

**Growth is skill rolls only** (design `docs/design/progression.md` §5): a level's, spent by the
player; no skill rolls by itself (#3358, which removed #1328's automatic roll). **One scale**
(#3358): a skill's value and its marks are a byte each (`Trained { value: u8, marks: u8 }`, 2
bytes), the value 0 to `skills::MAX_VALUE` (255) and the marks 0 to `skills::MOST_MARKS` (255),
for every skill, weapon skills and styles too. Marks are a reservoir: `World::level_up` (`world/character/talent.rs`) puts `World::level_rolls()` rolls (everyone's
`[rolls] base`, 2, whatever the class, #2807 + race `rolls` + `RollRules::for_intelligence` of the raised Intelligence; 0 when the
player is trained in nothing) into each level's `Due::rolls`; `refuse_due` refuses everything
else ("You have skill rolls to spend."); `advance:SKILL` (`World::advance_skill`) throws
`Ladder::die(step(marks) + known_for)` from `levels_rng` (made on the first draw; a Crafts trade,
`CraftMods::trades`, is a step up too, never a second: docs/dev/progression.md "Crafts"), adds +1 for a
class's other or a race's skill or one a held talent teaches (`ClassDef::is_known_for`/`trains`, `RaceDef::skills`, a `trains` effect's `GrowthMods::trains`: the half-elf template's Spot), and `Skills::roll` adds it (`Trained::grow`: divided by `RollRules::gain`, a `skills::Gain`
of `[value, divisor]` points, `[[100, 2]]`: halved from 100) and spends
`RollRules::spent` of the marks. The dice and the count are each computed in one public
function the rule and the level-up screen share (#543): `world::skill_roll` (a `SkillRoll`: the
marks, the practice die, the known-for step, the die, the `RollBonus` and why, the `divisor` and
the value it starts from; a `SkillRef` names a skill, a weapon skill, or a spell known
(`SkillRef::Spell`, #3359: no step up, no +1, refused at `MAX_VALUE`; docs/dev/spells.md
"Values"), which grow by the same rolls, docs/dev/weapon-skills.md) and
`world::roll_count` (a `RollCount`: class, race, Intelligence, talents), read by the screen
through `PerceptionView::skill_roll`/`roll_count` and by the dev `progress` dump (`rolls a
level ...`, `roll dice athletics 1d3, ...`). `levelup:auto` spends rolls on the first trained skill
(`advance_auto`). **Marks** are added through
`World::mark_skill(id, by)` (`world/character/skill_roll.rs`; `World::train` calls it a mark at a time, and
`World::teach_skills` with a quest reward's `marks` at once, after its words). It counts `by` by
the race's `skill_marks_percent` first (`World::counted_marks`, `world/character/stat_training.rs`:
each whole hundred sure, the rest a chance per mark on the `training` stream, no draw at a whole
hundred; humans' and half-orcs' 125; tests `world/character/race_growth_tests.rs`), plus the
talents' `school_marks` percent (`GrowthMods::marks_percent`: Arcane training's on a school's
skill, and one naming a skill on that skill, Haggler's Appraise, #2806). They stop at 255
(`Trained::add_marks`, saturating) and stay there, nothing happening, until a spent roll drains
its share (`RollRules::spent`, half, rounded up). The ladder's marks (`[ladder] marks`, 0 to 255,
`Ladder::step`) are the same for every skill: `[0, 5, 12, 25, 50, 100, 150, 200, 255]`, the
first six as before #3358 and the top three (once at 200, 400, 800) folded under 255. A weapon
use's marks reach this scale through its skill's `worth` (docs/dev/weapon-skills.md). The
Skills screen's meter (`skills::progress`) is the ladder step in quarters. **Only the player
trains**: creatures, allies, and companions keep the values their type and grade give them; no
rule of theirs earns marks or spends a roll (`world/character/train.rs`, `World::practise_at`
write the player's alone). **Values past 255** (#3358): the benefit curves that had a point past
it were folded: the school skills' `[999, 20]` dropped (they read 11 from 200 on, as before up
to 255), Spellcraft's `cast` and Decipher script's `study` `[999, 40]` became `[255, 23]` (what
they read at 255 before, near enough), and Music's `song_degrees` `steps = [50, 100], every =
100` became `steps = [50, 100, 200]` (the same reading up to 255). Every other curve ends at
200 or below.
Tests: `skills.rs` (ladder, rolls, meter), `content/skill.rs`, `content/class.rs`
(`known_for`; `rolls` refused), `world/character/skill_roll_tests.rs` (counts, refusals, dice and affinities,
streams, saves and replays), `world/character/skills_tests.rs` (marks by use). Race and class grants are dice rolled in `character.rs` after every
other roll, so they never move a score. A class's **optional skills** (#662,
`ClassDef::optional_skills`, `content::OptionalSkill { skill, chance, dice }`; the loader checks
the ids)
are rolled by `character::optional_skills` from their own stream,
`character/optional-skills/<spec>` (chance, then dice, in skill order; a class without any draws
nothing), so no other roll moves; the result is just the actor's `Skills`, saved and hashed as
before, and a replay needs no new field (the roll is a function of the seed and spec). Classes
that have them start with other skills on old seeds, so old replays' hashes change.
`ClassDef::trains` (the level-up roll's +1) stays the guaranteed list. A background story's
skill starts go through `Skills::add` too, after every roll (docs/dev/background.md), and so
do a fresh caster corpse's (#1103, `on_eat.skills`, `World::corpse_skills` in `world/health/eat.rs`:
Decipher script learned at `gives` or raised by it up to `up_to`; docs/dev/hunger.md). A race's optional skills
(#682, `RaceDef::optional_skills`: the drow's Sneak attack) share the type and the parser
(`content/skill.rs::optional_skills`) and the stream: the
class's are rolled first, then the race's, so no class's draws move and a race without any
draws nothing more. Tests: `content/class.rs`, `content/race.rs` (parsing, refusals),
`character.rs` (`an_optional_skill_comes_on_a_roll_under_its_chance`,
`optional_skills_never_move_another_roll`, `a_races_optional_skills_move_only_its_own`); how
often some come is a balance probe (`cargo xtask balance --only character_`).
The use `sneak_attack` (in `ambushed`, `world/combat/ambush.rs`, a sneak attack that hit; only the
stats train on it, as `StatUse::SneakAttack`, a Dexterity mark; `docs/dev/surprise.md`; the
Initiative skill was retired in #2650). Intimidate's `intimidate` (#844) is read in `World::war_cry`
(`world/classes/war_cry.rs`), added to the difficulty of the Willpower check the cry asks of every hostile
that hears and sees the player, and its use `intimidate` is marked there, once a cry, whatever
came of it (`world/classes/war_cry_tests.rs`). The skill's own use, the **Intimidate** ability (#868),
is `Action::Intimidate(Pos)` (replay text `intimidate:X,Y`, cost `intimidate`,
`ActionKind::Intimidate`), dispatched by one arm in `World::player_acts` to `World::intimidate`
in `world/skills/intimidate.rs`: a single-target threat on War cry's check, sharing
`World::threat_difficulty` (the one read of `intimidate` for the difficulty), `World::heard_by`
(who would hear a noise, asked before it is made), and `World::cow` (the fear rule's
`World::frighten`, `docs/dev/status-effects.md`, and the message) with `World::war_cry`; a foe
fearless by type, talent, or ward pays no heed (`skills.no_heed`). Its numbers are data, `data/rules/intimidate.toml`
(`content/intimidate.rs`, `IntimidateRules`: `range`, `difficulty`, `status` (Frightened, one
that `flees`), and `degrees`, the ladder of `[points, degrees]` by what Intimidate adds, its
points rising (the one load check beside resolution), read by `IntimidateRules::degrees_at`); without the file the skill stays "not usable yet". It is
marked once a threat, refused or not reached (no hearing, no sight) aside. Tests:
`world/skills/intimidate_tests.rs` (the menu row, refusals with no time and no draw, the turn and the
voice and the mark, the check, the ladder), `content/intimidate.rs` (parsing, refusals). Bluff's
`feint` (the thief design §4.2, #2648) is the **feint rider**, `World::feint_rider`
(`world/skills/feint.rs`): no ability, no action, no verb. It runs once at the end of each weapon
attack action, after the blows and the free blows they bring: `World::player_attacks` (a bump or
a reach blow, bare hands too, Charge's), `player_kicks`, `bash`, and a creature's melee
`World::attack` (`world/combat/fight.rs`); never a shot, throw, spell, class or weapon active, or a
free blow on its own. An attacker trained in a skill with the `feint` benefit, at a hostile with a
mind (`World::has_mind`), rolls `check::check` (two keyed draws, `feint/<attacker>/<target>`; no
sure ends, #2578) with Bluff's `feint` points + `TalentMods::stealth.feint` (Practised feint,
talent kind `feint`) against `data/rules/feint.toml`'s `difficulty` (23) + the target's Willpower
`check_modifier`. Made: `afflict(target, status)` (Staggered) and "falls for it" if the player sees
the target; failed: nothing said. The player's roll marks `Use::Feint` (10 %, the training stream),
made or not. Bluff is an `action` skill: its use is **Throw your voice** (the bard design §2,
#3132), `Ability::ThrowVoice`, had by whoever is trained in a skill with the `throw_voice` benefit
(`Effect::ThrowVoice`, a gate of no points; `Ability::use_of` puts it in Bluff's place under
Skills); the action is `World::throw_voice` (`world/turn/voice.rs`, `docs/dev/hearing.md`), and
each voice thrown marks `Use::ThrowVoice` (10 %, as the feint). Its third benefit,
`talk_past` (`Effect::TalkPast`, the old curve), is read by talking past
(`world/levels/talk_past.rs`, with `FeintRules::talk_past_difficulty`, 10) and the Parley
(`world/creatures/parley.rs`). No caught-out check: `World::steal` and the shops read nothing of
Bluff. Tests: `world/skills/feint_tests.rs`, `content/feint.rs`. Music's
uses are the songs (#2792, as Tame is Handle animal's): `data/rules/songs.toml` (`content/song.rs`,
`Content::songs`; optional, none without it) lists them, each an `Ability::Song` listed in the
place of the skill with the `song_degrees` benefit, had by whoever is trained in it and holds the
song's `least` (the Lullaby's 50), sung as `Action::Sing` (`sing:inspire`) by `World::sing`
(`world/skills/song.rs`); a class only enhances a song through its talents (`talent/song.rs`:
`cheaper_song`, Rousing song; `virtuoso`). The pool a song is paid in is held from the moment the
player may sing it (`World::hold_song_pools`, after every action and as a run begins). `song_degrees`
(#870) is read in `World::sing`: the degrees a song adds to its status, capped by the status's
`max`; `song_craft`, the difficulty a song on its hearers adds to their check, is read there too
(the Lullaby's, #873). Its use `song` is marked once a song, whatever it does; Music is
`kind = "rules"`. Tests: `world/skills/song_tests.rs`, `world/skills/lullaby_tests.rs`,
`world/skills/music_tests.rs` (a warrior trained in Music sings each song, the untrained none, the
bard's enhancements on top, a replay), `content/song.rs`. Rules read a benefit through `Actor::skill_effect`
(the actor's skills plus what magic items' skill affixes and talents add, Skill focus's chosen
skill and Master of none's every one, `Skills::effect_above`), never
`Skills::effect` directly. Each effect is read in one place: Dodge in
`Actor::defence`, sidestep (Dodging, #2829: points on the check that avoids a known trap) in
`World::sidestep_modifier` (`world/skills/sidestep.rs`), fall (Dodging: points off a fall into a pit
or through a collapsing floor, never below 1) in `World::broken_fall` (`world/skills/fall.rs`; tests
`fall_tests.rs` and `world/fixtures/collapse_tests.rs`), quiet in the hearing check (`world/turn/hearing.rs`), listen in `Actor::listen`, burden in
`World::burdened` (`Burden::slow_eased`), travel in `World::step_price`, bargain (Negotiation,
#666) in `world/people/shop.rs`, identify (Appraise; trained at all, below) in
`world/skills/appraise.rs`, kick (athletics: Strength for kicking a door in) in `World::kick_door`, speed
(athletics, #548: percent quicker, added to the talents' `speed_percent`, the skills never
taking the sum past `MAX_SPEED`) in `Actor::speed`, pick
(Open lock: picking a lock, and trained at all, the Pick lock ability) in `World::pick_lock`,
search, search reach, spot, and detect traps in `world/skills/search.rs` (`search_modifier`,
`search_turn`; Spot trained at all lets the player notice in passing, Detect traps the same for
hidden traps, whose checks read it in place of Search and Spot, `Skills::trains_effect`), disarm in
`world/skills/disarm.rs` (`disarm_modifier`; trained at all, Disable device gives the Disarm ability,
`Ability::had_by`), hide (Stealth: points added to the hider's side of a watcher's noticing check) in
`world/combat/notice.rs` (docs/dev/surprise.md), steal in `world/skills/steal.rs` (trained at all lets the player steal,
`docs/dev/stealing.md`), heal in `world/health/heal.rs` (trained at all gives the Heal ability, on oneself or an ally beside one;
`docs/dev/status-effects.md` "Treating oneself"), forage (Survival: percent added to a forage's chance; trained at all,
the Forage ability) in `world/skills/forage.rs`, study (Decipher script, #1270: points on the study check; trained at all lets
the player learn from a grimoire) in `world/magic/learn.rs::study_odds` and `Actor::can_study` (docs/dev/spells.md "Learning"; its use `Use::Study`, reported
when a study ends, is also `StatUse::Study`), decipher (Decipher script: points on the check of
reading a scroll, read by anyone, but untrained it is 0: the skill does nothing without the skill,
whatever raises it) in `World::deciphers`, `world/magic/decipher.rs` (docs/dev/scrolls.md "Making out a
scroll"; its use `Use::Decipher`, reported per check, trains no stat, as a made read's Intelligence
mark comes of `use_up`). All reading trains Decipher script (#1270): `Use::Decipher` 100 %,
`Use::Read` 50 % (a scroll read and used up, reported in `read.rs::use_up` beside its Intelligence
mark; no stat of its own), and `Use::Study` 100 % (a grimoire read to its end). Spellcraft keeps
only its `cast` mark (25 %) and has no benefit: nothing reads it until a rule does; each use
is reported where it happens (`make_noise`, `hear`, `fight.rs::resolve`, `apply`, `player_moves`,
`kick_door`, `search_turn` for `search`, `notice_hidden` for `spot`, both for `find_trap` (a
trap found), `World::disarm` for
`disarm`, `pick_lock` for `pick`, `World::steal` for `steal`, `World::heal` for `heal`, `World::forage_done` for `forage` (a forage that ran its time), `World::order` and `fight.rs::dies` for `handle` (an order given to one's allies, an ally's kill: Handle animal's marks, docs/dev/allies.md), `world/allies/tame.rs::tame_check` for `handle` too (a try at taming), and the `tame` benefit read in `tame_odds` (trained at all, the Tame ability; docs/dev/companion.md "Taming"), `World::pay` and
`World::trade` (a sale) in `world/people/shop.rs` for `deal`, `World::appraise` for `appraise`, `world/crafting/temper.rs::tempered` for `temper`, `world/crafting/craft_make.rs::crafted` for `craft` (a recipe's work that ran its time), and `World::sidesteps` for a known trap avoided,
`dodge`, besides `fight.rs::resolve`). Listen at a door (#1026) is `Use::Listen`, 100 % per
`listen:DIR` (`world/skills/listen.rs`, `hearing.md`). Marks from plain play (#1014,
`docs/design/skill-uses.md` 6.8, 6.9, 6.11): `Use::Sight` (Spot) in `notice.rs::player_looks`, each
creature the player notices by the noticing check (#2657); `Use::Sprung` (Detect traps) in
`trap.rs::train_from_sprung`, a hidden trap going off under the player, or (half the time, a
training-stream draw) under a creature they see; `Use::Overhear` (Listen) in `perceive.rs::hear`, a
sound that is no news heard while resting or waiting (`World::waiting` is set around the player's
wait); Detect traps also marks on `disarm` and, with Spot, on `search`, as data. Concentration's
`mana_regen` and `max_mana` (trained only, `Actor::mind`) are read in
`World::mana_rate` and `Actor::max_mana` (`world/magic/concentration.rs`, docs/dev/mana.md), its `mana`
use (`Use::Mana`, 4 %) reported by `World::spend_mana` once for each point of the cost actually paid
(after `Actor::mana_cost`: Frugal caster, Thrift), the player's only and a spend over 0 only, each
point its own training-stream draw, so a big spend trains more than a small one. The same spend
reports `cast` once (Spellcraft's `cast` mark, its only one, 25 %, #989, #1270) and the stats'
`StatUse::Cast` (Willpower). Tests: `world/magic/concentration_tests.rs`. Spellcraft's `cast` (points on the Spellcraft check every cast with one's own mana makes) and `ward` (points off a miscast's total) are read in `world/magic/miscast.rs` (`Actor::cast_bonus`, `Actor::miscast_ward`; #1271, docs/dev/spells.md "Miscasts"), by anyone: an untrained caster has none of them and checks all the same. Knowledge (`kind = "passive"`, no menu row: it has no use of its own, #1698) has its `resist` (#667) read
in `world/skills/knowledge.rs` (`World::resisting`, `resist_bonus`) through `Actor::skill_effect_above`
(`Skills::effect_above`: each benefit read at the value less the creature's level, nothing at or
below it), called for the modifier of the player's check against a creature's drain
(`World::drain`, which takes the drainer), exposure to a disease its attack carries
(`World::expose` with a `by`), and a struggle against its hold (`World::struggle`, the effect's
`by`); the same call marks `Use::Resist` (training stream only), and `World::discovered` marks
`Use::Discover` beside the first-kill and arrival XP (`world/character/experience.rs`). The player only, and
only against a creature: no bonus, no draw otherwise. The same skills standing above a creature's
level at all (`Actor::skill_stands_above`, `Skills::stands_above`: one above is enough, though the
curve gives nothing below 3) tell look mode what its kind resists (#1030): `PerceptionView::known_resistances`
reads `Actor::known_resistances` (`world/skills/knowledge.rs`), the type's `resist` in `ResistanceWord`s,
never gear or statuses, no marks; JSON dumps carry it as a seen actor's `known`; `ui/look.rs::known`
writes the line. Tests `world/skills/knowledge_tests.rs`.
Metalcraft's `craft` benefit is read
through `World::craft_check` (`world/crafting/craft.rs`): by the Strength check of an attempt at an
anvil (`world/crafting/temper.rs::temper_check`, whose difficulty rises with every attempt on the
item, docs/dev/special-rooms.md) and of a forged recipe (`craft_make.rs::craft_modifier`), read
of Metalcraft alone through `Actor::skill_effect_of` (docs/dev/crafting.md "Making a recipe"); its
own `temper` benefit, the same curve, went in #2593. Metalcraft and
Woodcraft are
**professions** (#1334, `docs/dev/crafting.md`): each has a recipe directory
(`data/recipes/<skill>/`), so the abilities menu lists it as one `Ability::Profession` row in the
skill's place ("Metalcraft…", "Woodcraft…"), which opens its recipe screen; Temper, Whittle, and
the arrows and bolts are recipes there, for the trained alone (#1387). The professions' skills (#1331, epic #1337) **Alchemy, Enchanting, Herbalism, Jewelcraft,
and Mining**: kinds as `docs/design/professions.md` §9: Mining `rules`, Herbalism `passive`, the
others `action` (shown "not usable yet"). Skill ids are file order (alphabetical), and `Skills` is
saved and hashed by that index. Their first effects (#1343, one hook each):
- **Mining**'s `dig` (`Effect::Dig`, 25 % more work a turn at 100, 40 % at 200) is added to the
  talents' and items' `dig_percent` in `world/crafting/dig.rs::dig_turn`; a wall the player digs through
  marks `Use::Dug` (100 %) there too, after `break_wall` (not in it: a rod of digging and a blast
  break walls through it, and they are no dig).
- **Herbalism**'s `herbs` (`Effect::Herbs`, 25 / 60 / 80 % at 0 / 100 / 200) is read in
  `world/skills/forage.rs::forage_herbs`: on a forage that found something, trained in it, on ground with
  a `herbs` list (`forage.toml`, `ForageGround::herbs`: angelica root and the brewing herbs where
  they grow, #1340), one more keyed draw for the chance and one for which, one of it
  into the pack. Nobody else draws, so a forage without Herbalism draws as before. Marks on
  `forage`, 25 %.
- **Herbalism**'s use is **Gather** (#1340, `world/skills/gather.rs`, `content/herbs.rs`,
  `data/herbs.toml`): the glowing fungus offers it to anyone beside it (`Ability::Gather`, the
  abilities menu's *Here* group, offered by the fungus as a room's feature offers Pray, so the
  skill stays `passive`), but only one trained in the file's `skill` (Herbalism) may gather
  (#1400): `gather::unskilled` is the one check, read by `World::start_gather` (refused, no time,
  `skills.gather_untrained`, after the fungus is found) and by `Ability::unavailable`
  (`Unavailable::Untrained(skill)`, "you are untrained in Herbalism", id `untrained:herbalism`).
  A gather finds `count` + the skill's trained value / `value_per_count`, each drawn by weight
  at the level's item level (`HerbRules::at`). Marks on `gather`, 100 %. A gather that ran its
  time picks its cell over (`gather::Gathering` carries the cell from `start_gather`):
  `World::set_terrain` turns it the file's `picked` terrain (`picked_fungus`, no light: the light
  cache re-derives the cell as for a spent altar), "The fungus is picked bare.", for good; a
  gather cut short leaves it. The terrain is the whole record, saved with the level, so a level's
  fungus gives at most a find a cell. Gather toward picked fungus is refused, no time,
  `skills.picked_over`; the menu no longer offers it there (`fungus_ways` asks for `terrain`).
- **Alchemy**'s `identify_potion` and **Enchanting**'s `identify_magic` (5 / 25 / 40 %) look in
  `world/skills/appraise.rs::appraise_hours` after Appraise's `identify`, from the same hour's stream:
  Alchemy at the potions and flasks whose kind is unknown (`drink`), Enchanting at every other
  unknown thing that is no scroll (affixes, wands, rods). Each draws only when trained and with a
  candidate, so an appraiser alone draws as before. No marks until their crafts come.
- **Crafting** (#1333, `docs/dev/crafting.md`): Metalcraft, Woodcraft, and Jewelcraft have
  the `craft` benefit (`Effect::Craft`, Temper's curve), read per skill by
  `Actor::skill_effect_of`, never summed across skills, and a `salvage` mark (salvage).
- **Grants**: Jewelcraft gnome `1d6+4`, craftsperson optional 30 %, merchant and dwarf optional
  20 %; Mining dwarf and duergar `1d6+4`, kobold `1d4+2`, craftsperson optional 25 %, commoner
  10 %; Herbalism druid and witch `2d4+4`, ranger optional 30 %, halfling `1d4+2`; Alchemy witch
  `2d6+10`, wizard and druid optional 25 %; Enchanting wizard optional 30 % `2d4+4`, witch 20 %,
  aristocrat 15 %. Story lines (`01-parents.toml`): `miners_child`, `jewellers_child`,
  `apothecarys_child`, `scholars_child`, and `wise_woman` gains Herbalism. The optional skills
  draw in skill id order, so a class with a new optional skill before an old one draws differently
  from then on (state hashes of such characters change). Tests: `world/crafting/dig_tests.rs`,
  `world/skills/forage_tests.rs`, `world/skills/appraise_tests.rs`.
A new
effect or use is a variant there plus its one hook. The player sees values only
(`PerceptionView::own_skills`, the Skills screen `ui/skills_screen.rs`, `A`, whose Weapons and
Fighting styles sections list the weapon skills and styles, #2841); never marks or
benefit numbers. Skills get no keys of their own: active uses are chosen from the one abilities
menu (#156, `docs/dev/screens.md`): each trained skill of kind `action` is an `Ability::Skill`
there (`ascmearc_core::ability`), unavailable ("not usable yet") until its use exists, when it
becomes an ability of its own in the skill's place (`Ability::use_of`): Disable device is
`Ability::Disarm` (`docs/dev/traps.md`), Open lock `Ability::PickLock` (`docs/dev/doors.md`),
Steal `Ability::Steal` (`docs/dev/stealing.md`), Heal `Ability::Heal` (`docs/dev/status-effects.md`),
Intimidate `Ability::Intimidate` (above; aimed at a cell, `Ability::reach` from the data).
A passive skill with a use of its own is listed as that use too (`Ability::every` asks
`Ability::use_of` of every skill): Survival is `Ability::Forage` (below). A skill with a recipe
directory is `Ability::Profession` instead, before any use (Metalcraft, Woodcraft:
`docs/dev/crafting.md`); Woodcraft also gives `Ability::Wedge` to those trained
(`Ability::every` adds it right after the skills while some skill gives `Effect::Wedge`; see
`docs/dev/doors.md` "Wedging"), and Survival gives `Ability::Mark` (below) while
`data/rules/mark.toml` exists.

**Mark** (#3146, `world/skills/mark.rs`, `world/skills/mark_tests.rs`): Survival's second use,
`Action::Mark(Pos)` (replay text `mark:X,Y`), dispatched by one arm in `World::player_acts` to
`World::mark`. Its numbers are `data/rules/mark.toml` (`content/mark.rs`, `MarkingRules`: the
`skill` and its `from`, the `status` (`marked`, `seen`, no `eases`), and three ladders of `[value,
amount]` rungs from `from`, `bonus`, `cost` (energy), and `count`, read at the player's
`Actor::skill_value_of` of the skill; `allies`, the skill and value from which allies share). Had
(`Ability::had_by`) at `from` or more; listed after Wedge; aimed at a cell (no reach: any creature
seen). A mark refused (below `from`, nobody seen, not hostile, marked already) takes no time; one
made costs `World::burdened(price(cost))`, marks `mark` (Survival, 100 %), gives the status by
`World::afflict`, and joins `WorldState::marks` (oldest first; `World::hold_mark` drops the dead,
the departed, and the unmarked, then ends the oldest past `World::marks_held`: the `count` rung
plus a wielded launcher's `Power::Mark { extra }`). `World::marked_blow`, one line in
`fight.rs::resolve` after Sworn foe, adds the `bonus` rung (the first below `from`) to hit and
damage at a creature with the status, for the player, and for any ally of theirs
(`World::master_of`) while their `allies` skill stands at its value. Fēolaga's `Power::Mark`:
`World::mark_struck`, after `missile_hits`'s resolve, marks a hostile creature the player's shot
hits, for nothing. `World::marks_left`, from `World::travel`, ends every mark as the player
leaves a level. Nothing is drawn.

**Fletching** (#1021) is no action of its own (#1336): arrows and bolts
are Woodcraft's recipes (`recipes/woodcraft/arrows.toml`, `bolts.toml`, `count = "fletch"`), made
as any generic recipe is; `data/fletch.toml` keeps the count, the knives, and the launchers' words,
and the ranger's Fletcher is read there. All of it is in `docs/dev/crafting.md` "Arrows and bolts".

A damaged item (Temper's failure, or acid, rust, or heat: `world/combat/item_damage.rs`, #1131, #1168) is a point worse until
mended (`Mods::add_worked`: its Protection if it gives some, else its Defence, else its damage).
Mithril and adamantium are metals, so Temper works them as steel.

**Whittling** (#1028, design W3): `Action::Whittle { item }` (replay text `whittle:LETTER`, cost
`whittle` a turn, `ActionKind::Whittle`) is Temper's twin for wood: `world/crafting/temper.rs` keeps both, a
`Craft` (`Temper` or `Whittle`) in `Tempering` choosing the material group (`metal` or `wood`), the
recipe whose skill's `craft` points and stat it reads (Temper's Metalcraft and Strength, Whittle's
Woodcraft and Dexterity, `data/stock.toml`), the mark
(`Use::Temper`, `Use::Whittle`), the turn price, and the message lines. Both share
`data/rules/temper.toml` and `magic/worked.rs`, so one item has one state. The Whittle recipe
(`data/recipes/woodcraft/whittle.toml`: `knife`; Woodcraft's, refused untrained with no time, "You
are not trained in Woodcraft.", #1387) stands beside the arrows on Woodcraft's screen
(`docs/dev/crafting.md`), opens the Whittle list over it (`ObjectList::Whittle`,
`ScreenName::Whittle`, the list `world::workable_wood`), and is greyed "no knife" without one (the
rules' refusal is `world::whittle_lack`). Tests: `world/crafting/whittle_tests.rs`.

**Balance** (#1029, `docs/design/skill-uses.md` §6.13): besides `burden`,
`Effect::Footing` is read in `World::step_price` (`world/turn/schedule.rs`) in the `else` of the wading
branch, on a step `World::rough_step` (`world/levels/footing.rs`) calls rough: off the overworld,
`move_cost` above 100, not `wading_step`; the same `surcharge_spared`. `Use::RoughStep` is marked by
`World::train_rough_step` after `wade` in the step (`world/levels/travel.rs`). `Effect::SteadyEase` is read
in `World::status_cost` (`world/levels/footing.rs`) for the status `content/required.rs::STAGGERED` (`"staggered"`);
`Use::Staggered` is marked in `spend_actions`
(`world/combat/weapon_ability.rs`) for the player's action that eases Staggered (not the one that gave it).
Tests `world/levels/footing_tests.rs`.

**Swim** (#1018, `docs/design/skill-uses.md` §6.4; `kind = "rules"`, no menu
row): `Effect::Wade` is read in `World::step_price` (`world/turn/schedule.rs`), on a step
`World::wading_step` calls wading (off the overworld, `move_cost` above 100, `stars::wading`): a
percent of what the terrain adds over a plain step is spared (`surcharge_spared`, rounded up), 100
for `swimmer` and `Actor::wades_free`, so Swim never goes past them. Its use `wade` is reported at the
head of `World::wade` (`world/health/disease.rs`), before the talents' early return: a wader whom a
talent spares still trains. `Effect::Swim` is read in `World::keeps_afloat` (`world/levels/ice.rs`,
`docs/dev/temperature.md`), which marks `swim` once a check; it is `Skills::trains_effect`-gated, so
an item's Swim bonus alone asks no check. Tests `world/levels/swim_tests.rs`.

**Deep water** (#1019, #1752, #1753; design §6.4 S2) is `world/levels/swim.rs` (its module docs
hold the rule), one line each in `player_moves`, `run_turn` (`afloat`), the refused actions
(`pick_up_objects`, `drop_objects`, `start_rest`, the search dispatch, `start_dig`, lighting in
`use_tool`), and `equip`. The terrain's `swim = true` with `walkable = false`
(`content/load_world.rs` checks the pair) is why nothing else needs to know of it: paths, travel,
spawning, teleports, blinks, pushes, and landings treat it as impassable. Creature movement asks
`World::open_to` instead (`route`'s cost and goal, `go_look`, `creature_steps`, and fear's step in
`sign_picks.rs::frightened`): walkable, or deep water for a creature whose type `swims`
(`content/creature.rs`; the fen's and the water's: crocodile, giant frog and leech, toad, hydra,
the drowned and their king, the sea hag, the water elementals and mote). Such a creature rolls no
check and swims at a plain step's price (`step_price`); spawning and patrol routes stay on
walkable ground. `at_the_shore` stops a step from anything else: water not in the level's memory
is written there, with no time, so the step cannot go in unasked (presentation asks only of what
the player knows, `PerceptionView::dives_at`); then `shore_refusal` (Strained or worse), shared
with `dives_at`. The check, `swim_check`, comes once a turn: before a step that starts in deep
water (`stroke_fails`, which sets `World::stroked`, so `afloat` in `run_turn` does not check that
turn again), else as the turn is run, if the player stands in deep water then (the dive's turn
too). `apply` clears `stroked` first, so a step checked and then refused leaves no flag behind.
`difficulty` adds `untrained`, `per_burden` a level, and 1 per `worn` grams equipped
(`Equipment::items`, each stack's weight). Two keyed draws (`swim/player`, `check::roll`, whose
`by` sets the harm by `SwimHarm::percent`), `Use::Stroke` whatever came of it, then
`Harm::Drowning` (`fight.rs`: the player `die_of(Cause::Drowned)`, "You drown...", graveyard id
`drowning`). `soak_paper` draws once (`swim/paper/player`) only when a stack qualifies: main part
of material `paper`, not `item_protected`. A status with `ice_holds` (Water walking) skips it all.
`data/rules/swim.toml` has the numbers (`content/swim.rs`, optional: without it nobody swims), and
the wiki's tables (`xtask/src/wiki/swimming.rs`) show them and the odds; burden goes by
`Load::penalty`, as every burden hook does. `dive_in` and
`equip` put out the ready light (`douse_afloat`), so a second lantern, lit in the pack, cannot be
made ready to cheat it. Prices: `wading_step` is true of `swim` terrain, so Wade, Swimmer
(`terrain_as`), Strong swimmer, and Undertow apply; `World::wade` marks no `wade` for it.
`route_to_shore` (close-in in `ai.rs`, Follow in `ally.rs`) widens a ring at a time up to
`SHORE_REACH` when the target is afloat with no ground in reach, so creatures wait on the nearest
shore; only then does it search more than once. A swimmer swaps with none but a creature that
swims (`Refusal::Water`). An
Overloaded swimmer cannot step (`can_step_to`, as anywhere) and cannot drop: they can still throw
things away, eat, or teleport, so it is no trap. Tests `world/levels/swim_deep_tests.rs` and
`swim_drown_tests.rs` (paper, and a pond a kobold goes around and a crocodile swims); the showcase's
quarry pit holds a pool to try it in (the test world only; #1020 places it in the world).

**Foraging** (#547; the owner, 2026-10-27: "survival can be used on
wilderness map, some chance to gather food items"): `Action::Forage` (replay text `forage`, cost `forage`
a turn, `ActionKind::Forage`), dispatched by one arm in `World::player_acts` to
`World::start_forage` in `world/skills/forage.rs` (`Spent::Forage(seconds)`, then `World::forage`, a
`keep_at` loop like a prayer's; tests `world/skills/forage_tests.rs`). Data `data/forage.toml`
(`content/forage.rs`, `ForageRules`, `Content::forage`; optional: without it nobody forages):
`seconds`, and a `[[ground]]` per `Landscape` (land only) with `chance`, `count` dice, and
weighted food `finds`. `world::forage_ground(content, (campaign, seed), level, pos)` is the one place that says
where: the overworld by the terrain underfoot's `landscape`, a land square of the walk (its
chunk record `local:x,y`) and a `local:x,y` area by the cell's land as the square grows it
(`mapgen::local::land_at`, `docs/dev/overworld.md` `borders.rs`), never on water or ice (`LevelState::water_at`); the rule and the
abilities menu (`PerceptionView::abilities`: `Unavailable::NotHere`, "not usable here") both
ask it. Draws: the chance (one keyed draw), the find (`magic::loot::pick_weighted`, one), and
the count's dice; the food is made then (`rot::made_at`) and joins the pack; then
`train(Use::Forage)`. Nothing is stored, so saves change only by content (the new
`ActionKind`, the new food objects). Foraging never runs out. The wiki's table is `generated/foraging.md`
(`xtask/src/wiki/skills.rs::foraging`).
**Appraise** (#666; Negotiation took the shops' bargain): `world/skills/appraise.rs`,
`World::appraise_hours(start, seconds)`, called for the player from `World::live` (the status
loop, so rests roll each hour they pass) and from `World::skip_time_dev` (`skip:`). It walks the
whole game hours in `(start, start + seconds]`; it returns at once unless the player is trained
in a skill with `Effect::Identify` (`Skills::trains_effect`: an affix alone never gives it) and,
per hour, unless `World::unidentified` (the appraisal service's list) is non-empty. Each hour
draws from its own stateless stream `Rng::stream(seed, "appraise/<hour>")`: `chance` of
`skill_effect(Identify)` percent, then `index` for the stack. No state is saved, so how the time
is cut never changes the outcome. `World::learn_item` (`world/items/loot.rs`) is `World::identify`
without its "This is ...!" line; Appraise says "You realise your X is Y." and reports
`Use::Appraise`. Appraise also carries `Effect::Freshness` (with Survival's, #1031: the tell of how fresh
food is, `world/health/freshness.rs`, docs/dev/hunger.md) and the mark `judged`. Tests: `world/skills/appraise_tests.rs` (the split, prices, the line, untrained,
cutting time, rest and skip, replays), `world/people/shop_tests.rs::a_deal_whose_training_draw_comes_up_marks_negotiation` (and its
other side).

Overworld encounters (#804; `docs/dev/encounters.md`): Spot's and Survival's `lookout`,
Stealth's `stalk`, and Survival's `evade` are read in `world/levels/encounter.rs` only (the player's
through `Actor::skill_effect`, a party's lead type's through `Skills::effect`); `Use::Lookout`
(Spot and Survival) is reported on every lookout there. A resting player's lookout (#807) reads
the player's Listen (`Actor::listen`, capped at `MAX_ENCOUNTER_BONUS`) instead and reports
`Use::Hear`.

Escape artist (#1015) has no action and no ability row. `Effect::Escape` is read in
`World::slipping` (`world/health/hold.rs`, docs/dev/status-effects.md "Holds"), `Effect::Climb` (steps at
50 and 100: halved, then skipped) in `World::climb_price` (`world/fixtures/trap.rs`, the pit's one arm);
both only for those trained (`trains_effect`). `Use::Escape` is marked per check whatever came of
it, `Use::Climb` per climb out (Escape artist 100 %, Athletics 50 % and no effect). Tests:
`world/levels/escape_tests.rs`. `Effect::Escape` is also read by `World::wriggle` (`world/levels/wriggle.rs`,
#1032: a step into a neutral creature that keeps its post, an automatic Dexterity check against
11 plus its Willpower modifier, one more `Use::Wriggle` at 50 %; tests `wriggle_tests.rs`).

## School skills

One regular skill per school of magic (the spell difficulty design §7, #2905):
`data/skills/abjuration.toml` … `transmutation.toml`, each `kind = "rules"`, its id the school's
(`content::School::id`). Their one benefit, `school` (`Effect::School`, at most
`MAX_SCHOOL_BONUS` 20), is read in `world/magic/school.rs` (`Actor::school_bonus(content,
school)`: the skill of that id through `Actor::skill_effect_of`, so affixes and talents that raise
it count; 0 without it) on the learn check (`learn.rs::study_odds`) and the cast check
(`Actor::cast_bonus(content, spell)`, `miscast.rs`) of its own school's spells, nothing else. The
loader refuses the `school` benefit on a skill whose id is not a school's (`content/skill.rs`).
Trained only, as every regular skill: a class's or a race's `skills` dice give one
(`docs/dev/character-creation.md`). **Marks**: their `cast` and `study` rules count
only for spells of their school: `World::mark_uses` (`world/character/train.rs`) passes every
skill with the `school` benefit by unless asked for it alone, and `World::train_school(used,
school)` marks the school's skill for a cast paid in mana that did not fizzle (`cast.rs`, beside
`train_spell`) and for a grimoire read to its end (`learn.rs::finish_study`). Tests
`world/magic/school_tests.rs`; the loader's in `content/skill.rs` and `content/class.rs`.

## Dodging: three ladders, interleaved

Dodging (`data/skills/dodging.toml`; Tumble until #2829) gives Dodge (+1 at 20, 40, 60, 80, 100,
then every 25), sidestep (+1 at 10, 30, 50, 70, 90, then every 50), and fall (1 off at 15 and 65,
then every 50): the owner asked for the minor bonuses on thresholds of their own, between Dodge's,
so something improves often as the skill grows. The wiki's `skill-dodging.md` table lists every
step in order. Tests: `world/skills/sidestep_tests.rs` (`dodging_adds_to_the_check_on_steps_of_its_own`),
`world/skills/fall_tests.rs`, `world/fixtures/collapse_tests.rs`.

### Only real dodges

A blow at the player is a dodge, said "You dodge" and trained as `Use::Dodge`, only when
`combat::strike` attributes the miss to the Dexterity or Dodge category (`Defence::why_missed`).
A plain miss (`Strike::Missed { by: None }`) stays plain: it says "misses you" and trains
nothing (#2575, which removed `docs/design/skill-uses.md` Tu1's one plain miss in four made a
dodge).
