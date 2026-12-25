# Character

The player character: creation, stats, statuses, hunger, burden, talents, skills, experience,
alignment, faith and piety, profane gifts. The rules are `spec/12-character.md`; the exact
numbers are the wiki's and `assets/data/`. Each area lists its chokepoints first (what must go
through them), then the rules that span modules.

## Rules and chokepoints

### Stats and training

- **A new stat is one entry in the `stats!` list** (`stats.rs`); saves change.
- **Never show a modifier, a potential, or a creature's stats.** Presentation reads
  `PerceptionView::own_scores` (and `own_base_scores` to mark the lowered ones); only the dev
  `actors` layer and `--state` dumps show the rest.
- `Actor::effective_stats`: every rule reads scores through it (worn magic, then status
  penalties, Weak, stat damage), never `actor.stats` directly. The hit points a level adds read
  `Actor::raised_stats`, before the penalties, so a passing penalty never costs them for good.
- `Actor::check_modifier`: where a check of a stat starts; the one place a bonus to every check
  of a stat goes. Each check adds its own terms. `check::check` is the stat check for any new
  rule: no sure ends.
- `World::gain_stat_marks`: every mark a stat gains, counted by the race's `marks_percent`. Add a
  new gain there, never straight into the pile. Losses (deeds, a check's price) are never counted.
- `Stats::gift`: score and potential move together (a story's stat points, a talent's `stat`,
  a profane rise); a score never falls below 1.
- The daily check draws one draw per stat on the training stream whatever the piles, so the
  stream's position is a function of the days passed and no fight's roll moves it. It is a
  moment of `World::live`, so however time is cut the checks fall at their exact hours.
- Drain takes points for good and never kills: hit points are cut to the new maximum, never
  below 1. The potential stays, so training and corpses bring them back.
- Marks are never shown, so a talent's effect on marks is at least double or has a visible half
  beside it.

### Statuses, healing, and diseases

- `World::afflict`: **the one way to give an actor a status** (`afflict_one` is the door that
  skips Hunter's bond's sharing). Resistance to a status with a `damage_type`, a type's `immune`
  list, and a creature without blood refusing Bleeding all live there.
- `World::ended`: every status ending (worn off or cured) goes through it: end events, `follows`,
  hit points back within the maximum.
- `World::rider`: the one place an `on_hit` entry is drawn and applied, a blow's or a gaze's.
- `World::frighten`: the one way every source of fear but Hound's bay puts fear on anyone
  (`world/health/fear.rs`).
- `World::expose`: **the one way to expose** an actor to a disease (a check, then `infect`).
- `World::heal_by_magic`: every heal of hit points by magic; mundane healing (rest, Heal,
  Vigour, eating, a creature's `regen`) is not routed there.
- `World::healing_rate`: the one healing pace.
- `World::why_blocked`: a status's `blocks`. **A new `Action` variant gets an arm in
  `kind_of`** (`None` for what is no action in the world).
- Time passes in `World::live`, an event loop over the next moment, so splitting time never
  changes the result and deaths fall at their exact moment.
- A `cost` under 100 only a spell's buff on its caster may have (the loader refuses a hex's), so a
  creature that disturbs a rest is never hastened.
- A cooldown is a status with `eases` and no tick. A followed status must end (it eases, is
  cured, or a resource ends it).
- Presentation reads `PerceptionView::own_effects` and `effects_of`, never severities; a
  creature's status shows only with `seen`.
- A form's status changes the body (`World::reshape`): only effective scores move by the shift;
  the stored ones and the level's hit points stay. Gear melds into `Underneath` and returns as it
  was. Faction, nature, and a kill's credit read the true type: death in a form is death. The player
  is known by `ActorKind::Player`, never by a creature id, which a form or a new species changes.
- A hold eases within its turns and loosens when its holder is gone, apart, or slowed. A blocked
  action under a bond (Webbed, Pinned) is a struggle instead; a blocking status that is neither
  hold nor bond refuses at no time.
- Treating with Heal: no try is spent, a failure may be retried at once.

### Hunger and burden

- `World::burdened`: the one place every price passes (burden, Bloated, statuses' `cost`), so
  every action and overworld journey is slowed.
- `Load::penalty`: every burden penalty goes by it. Nothing is stored: the load follows from the
  pack, stats, content, and where the actor stands.
- Hunger burns inside `World::live`; each change of state is a moment of its own.
- Weak lowers scores through `Actor::effective_stats`; never `actor.stats` in a rule hunger
  should touch.
- Hunger's harm (Weak's stats, the faint chance, starving's damage) scales by `HungerMods::harm`;
  Bloated, the states, and exertion are not harm. A talent that slows or softens hunger
  (`HungerMods::softens`) is what the ratfolk craving strips.
- **Every long action is `World::keep_at`**, which stops on any `say`; a worsening of hunger is
  said, so rest, eat, dig, pray, and the rest stop on it. `World::starving_stops_rest` stops a
  rest at each hit point lost to starving; bounded actions go on.
- A run (`Action::Run`, `Action::RunToStairs`, `Action::Explore`) is a `keep_at` action too, so a new interruption
  stops it as it stops a rest. A held key's repeats are single steps.
- Presentation cannot read a food's age (`Stack::died` is crate-private); a trained eye is told
  freshness in words only.
- A body's mass reads stored Strength and Toughness, never the effective ones.
- Long tests that rest or travel for days remove `data/hunger.toml`, or the player starves.

### Talents, granted and picked

- `TalentMods`: the one aggregation every rule reads, one read per effect where the rules read
  what magic items do.
- **Granted talents** are never offered (`may_take` refuses them): `stars::grant` (through
  `Talents::regrant`) puts the race's talents and the birth sign's gifts into `Actor::talents`
  at the start, and a save holds them.
- **Boons** (`Actor::boons`) are talents given for life outside every pick: an old altar's
  bargains (the `bargain` tree), a wrath's flaw, a story's talent and flaw, oath and craving rows,
  profane gifts, templates. All are given by `World::bestow` (`World::bestow_gift` for a profane gift) and kept in grant order by
  `stars::grant` whenever the granted talents change. A stripped talent (`Progress::stripped`)
  is never granted again.
- Class tables: `class::grant` gives each talent the table names up to the level that the player
  lacks, whatever its `needs`, at creation and each level; nothing is taken away. A table naming
  a talent already held gives a pick in its place (`class::held_already`).
- **A talent is taken once** (#952); a talent with a `choice` once per choice.
- The stored sum (`Talents::summed`) is made again where an actor's edit ends (`Actor::edit`), when
  its talents, its body, or a status of a `while` effect changed; it is never saved or hashed (debug builds check it before
  each action). It reads only the talents, their choices, the content, the body, and the statuses
  of `while` effects: nothing else goes into it.
- A `while = "STATUS"` effect is read only by `Talents::mods`; a kind whose reader is not the sum
  is refused a condition (`TalentEffect::may_be_conditional`).
- Hand-outs (`stat`, hit points or mana by levels, weapon values, heritage gold, a trade) are
  given once, as the talent is taken or given (`class::hand_out`, `World::hand_down`), not read.
- A sided talent is held only while `Actor::leans` its side (`TalentDef::held_for`); taken, it
  stays taken, so leaning back hands it back.
- A class-tree talent no table names is parked: `granted` keeps it off every pick list. It is kept
  for a later source, such as a god's gift (the owner, #2803), so it is not dead data.
- Talents draw from keyed streams only where their condition arises, so a run without them
  draws as before.
- The loader trusts the data author (#1205): it checks only that the table is well formed.

### Character creation

- `CharacterSpec::start`: the rolls, each from its own stream keyed by the spec, so adding one
  moves no other. **Adding a die to data changes later rolls** of every character with that race
  or class (`character/rolls/<spec>`, a fixed order).
- `RaceDef::potential_of`: the one rule of a new character's potential (the wiki reads it too).
- `ClassDef::refuses`: the one rule of which race may take a class; `CharacterSpec::check_open`
  asks it for `--character`. A scenario's own character, a replay, and a save are never checked.
- What people anyone is of, player or creature: `Inputs::people`, read by `Actor::own_people` for
  a trait (`Actor::body_people` for the body's, a form's too), `Actor::lineage` for whatever names
  a race (a half-elf is a human holding the `half_elf` template; a dwarf holding it is a dwarf).
  `spec` is what the player chose, never changed: a replay starts from it, no rule asks its race.
- `Races::offered`: the races to play. Whatever lists them reads it; `Races::list` holds the peoples
  only met (`met`) too.
- `character::check_name`: the one check of a name. No rule reads the name.
- `kit::starting_pack`: the one place the starting pack is put together. Only a run whose
  character the player chose starts with the kit, creation picks, and a story (`WorldState::kit`);
  everything else starts with the scenario's pack, so those hashes hold.
- **Everything a run starts with is known by type** (`kit::known_types`), a game rule, not a
  kit's: kit, scenario pack, and story items alike. Magic items stay unidentified.
- `World::change_species`: the one change of species for good. It moves stored scores and
  potentials by the tables' difference, keeps the level across the races' paces, regrants the layers (the old race's talents go; gifts, boons, and templates
  stay), and sheds what no longer fits.
- Race and class skills are rolled after every other roll, so they never move a score.
- Creation picks are taken before the story, since it reads them. Heritage talents
  (`needs = { creation = true }`) are met only at level 1. Trades are a craftsperson's creation
  picks alone. The story's `only` lines force the heritage talents' chapters, so nothing is paid
  twice.
- The birth signs' seasons are combat-time reads only: the status bar's Dv and Pv leave them out,
  so the game shows no number for them.

### The background story

- `World::tell_background`, from `start_run` after the creation picks: the story's effects land
  once, on the finished character. Stat points are `Stats::gift`; alignment is the start's fourth
  term, never `World::shift_alignment`; a talent or flaw is `World::bestow`.
- A line never breaks a need of a talent held as the story began, and never gives a talent held
  or given earlier.
- Each chapter draws from its own stream; a chapter whose `when` does not fit is skipped before
  its stream is touched.
- `Character::story` keeps the ids only. The text is retold from content, so an edited sentence
  reaches a saved character; ids never change (saves name them). The story is shown, never told
  in messages.
- `when.tags` holds when every tag is set, and only earlier chapters set them: a line for "an
  orphan or a priest" is two lines.
- An epilogue line has no tier, no effects, and no `set`: the run is over.
- The checks are well-formedness only (#1205); weights, paragraphs, and worth bands are the
  author's.
- A flaw is a bane, so only a common or uncommon line may carry one.
- The writing (design §11.9): second person, past tense, the plain English of the march's day;
  dialect only in quoted speech by station; grim allowed, cruel never; no digit, sign, stat name,
  or word about how a story is drawn.
- A pool edit that moves a pinned sample fails it: pick new seeds with the ignored sample finder
  in `background_tests.rs` and read the new stories before pinning them.

### Skills

- `World::mark_skill`: the one place skill marks are added; everyone's count alike. What makes one
  character learn faster than another is their affinity (`world::affinity`), read in `skill_roll` alone.
- `Actor::skill_effect`: every rule that reads an actor's skill benefit (`CreatureDef::skill_effect` a type's).
  Each effect is read in one place.
- **Growth is skill rolls only** (#3358): a level's rolls, spent by the player; no skill rolls by
  itself. One scale: value and marks are a byte each, for every skill, weapon skills and spells.
- `world::skill_roll` and `world::roll_count`: the dice and the count, shared by the rule and the
  level-up screen.
- **Only the player trains**: creatures, allies, and companions keep their type's values.
- Optional skills draw from their own stream, class's then race's, so no other roll moves.
- The player sees values only, never marks or benefit numbers. Skills get no keys: an action
  skill is an ability in the one abilities menu (`Ability::use_of`).
- A school's skill counts its marks only for spells of its school (`World::train_school`).
- Deep water: its rule is in `world/levels/swim.rs`'s module docs.
- `world::forage_ground`: the one place that says where foraging finds anything; the rule and the
  menu both ask it.

### Alignment and the two laws

- `World::shift_alignment`: **the one place a score changes.** Nothing else moves a score.
- `World::player_did` and `judge_kill` are the hooks: one line each where the deed happens; they
  also hand the deed to piety.
- `Deed` (`piety.rs`) is the one vocabulary of deeds, for alignment and piety alike.
- Presentation reads `PerceptionView::own_alignment()`, a band. Never show the score or a
  creature's alignment in play.
- **Alignment bars nothing but a side** (#2924): no class, talent, or ability asks for a band, and
  no state remembers a drop. A power may be held for a side by the sign of the score; without
  alignment rules every sided power is held. Faith plays no part. Mana reads nothing of it.
- `World::ate_flesh` and `World::player_summoned` count the two laws. They are not deeds and
  move no score.

### Faiths, altars, and the rite

- `World::take_up` and `World::convert`: the one way a faith is taken up or changed (conversion
  only by heresy). `World::profess` sets a class's starting faith.
- `Content::faiths_open`: the race alone says which faiths are open; the class plays no part.
- `Content::altar_relation`: what a prayer at an altar is. Heresy is between the two sides only;
  a faith of no side is never left once taken.
- `World::cast_rite`: the rite (Consecrate, Defile) serves no god. It is cast by the sign of the
  alignment alone, refused free off its side, and makes a living altar old. Every use is a deed.
- No living altar is ever spent by a prayer. The old altar's gamble has no lean and no deed.
- A temple speaker's faith changes only the words: quests, services, and prices are everyone's.
- A turned town stays hostile through `Progress::stance_of`, which the AI and perception read in
  place of the content's stance; no creature is rewritten.

### Piety and the gods' gifts

- `World::please_god`: every move of a piety score goes through it (a gain grown by talents, a
  loss whole). Deeds come through `World::please` and `please_kill` only.
- Only the player's own faith notices a deed. Piety never writes the craving.
- `World::give_gifts`: a faith's gifts, on a rise into a band, taking up a faith, a starting
  faith, and the dev `piety:N`. **A fall takes no gift back**; a sided gift off its side is held
  but dormant.
- Never a number: the standing is shown in words.

### Profane gifts, templates, and the craving

- `World::bestow_gift`: every source of a profane gift. **Never twice** (`World::had_gift`): a
  gift ever taken is never given again, held or lost.
- `World::rescind`: the one way a gift or template is taken away; its `stat` given back exactly.
- The thirteenth gift ever received sets `Progress::doom`, once; `World::profane_takes` ends the
  run at that moment. It is not a harm: no rising, no reprieve, no cure.
- A gift is a `granted` talent of the `profane` tree, never offered. `profane::forbidden` bars the
  hand-outs that could not be taken back cleanly; `stat` is the one hand-out allowed. No gift
  makes the player immune.
- A template is a layer like a gift, given to any actor whose body fits (`World::bestow`). Its
  `needs` are asked only then. It survives a change of species. A body has one of each layer.
- A template that changes what kind of creature its bearer is (undeath) makes a creature type of
  its own of each base (`content/layered.rs`): a creature gains one by becoming that type
  (`Content::with_template`), whatever gives it, and holds the template's talent as any bearer
  does. Neither that nor a new template is a rule of its own for monsters.
- A calling (`data/callings/`, a `ClassDef`) is a creature's class. Its levels are risen by
  `Actor::grow_to` as the creature is made, never written into the type.
- A wrath's Forsaken never draws a profane bane.
- A gift's `needs = "slots"` effects lie dormant in a body without slots; the gift stays held.
- The craving: what a row does later is read off the rows' talents held (a row's talent is never
  taken). `Actor::fought_as` is the stance every fight rule reads; the status bar and creatures
  read the stance held. A stripped talent never comes back from any grant, pick, or gift.

### Experience, oaths, and guilds

- `Factor::of`: the one way to get the player's experience factor; every reader of the level
  goes through it.
- Kills pay only where the attacker is the player (or the player's ally, at the ally's share).
  Discovery pays by danger, never depth.
- `World::learn_spell`: the one place a spell joins `Actor::spells` by study or mishap.
- `World::oath_kill`: only the player's own kills, one however many oaths it answers.
- A guild rank is derived from the quest records, never saved, and no rule reads it.

## Adding one

- A stat: one entry in the `stats!` list.
- A talent effect: a variant in its area (`talent/<area>.rs`), a field and an arm in the area's
  `add`, a wiki arm, and its one read. What reads across areas stays on
  `TalentMods` and `TalentEffect`.
- A skill: one entry in `data/skills/`. A skill effect or use: a variant plus its one hook.
- A deed: a `Deed` variant, an optional `[shift]` field, the piety base table or
  `[faith.piety.deeds]` keys that count it, and one call where it happens.
- A player summoning path: call `World::player_summoned` for each creature it makes.
- A gain of stat marks: through `World::gain_stat_marks`.
- An `Action` variant: an arm in `kind_of`.
- A stat check: start from `Actor::check_modifier` and roll with `check::check`. A health test
  rigs the check at its edge (`test_support::rig_check`), so a modifier left out shows; a chance
  at its edge, the draw just under it or on it (#2931).
- A profane gift: one file in `data/profane/`. A relation is written once, on the gift that lands
  later (`excludes` is made symmetric). Every tier holds a drawn boon, mixed gift, and bane, so a
  fixture that replaces the table brings one of each.
- A race trait: read through `Actor::own_people` or `Actor::body_people`, in one place, so that it
  holds for every creature of that people too.
- A class: one file in `data/classes/`, in the order offered. It may not name hit points, mana,
  experience, rolls, or bonus talents (the loader refuses them).
- A talent cut, renamed, or merged: nothing for saves (they are pinned to their version);
  `World::from_state` refuses a talent the content lacks.

## Decisions

Creation and classes:
- Classes only raise starting scores, never lower one (#1800); they train skills
  and weapon skills, and give a kit.
- A class adds no hit points, mana, experience, rolls, or bonus talents (#2807): every character
  gets the same picks, every `talent_every` levels and at creation. Every table ends at the
  curve's top.
- Classes enhance shared systems: a class only enhances a song through its talents (#2792); no
  talent deepens Pray, whose mends are the standing's, the same for every class (#2204).
- No player text says the game is deterministic (#256): randomness is "chance", "fate", or
  "random". A release build's new run gets a seed no one chose.
- The status bar has no stats segment: it is full at common window sizes.
- Some things stay a class's own (the owner, #2804, #2805, #3101): the aristocrat's ring slots and
  Stipend ("basically we want nothing from aristocrats generalized"), the merchant's Invest, and
  the craftsperson's trades and Patron.
- A row cut from a class's table leaves its level empty: nothing takes its place (the owner,
  #2794). The berserker has no table (its Rage is the Howl's gift), and the wizard gains
  nothing after level 1 (#2801).
- No talent identifies items (the owner, #816): the look on demand is Appraise's use (#2806).

Faith and piety:
- Every new character starts with no faith (the owner, 2026-12-04, #2810: "the priest and the
  paladin start faithless too, for now"); no creation step chooses one (#2566). The one
  exception is a class's starting faith, professed from the start (the berserker's Howl, #3214).
- No class decides faith (#2927): no faith closes a class (a goblin or lizardfolk priest is
  possible). No class power waits for a faith (#2924).
- Piety moves only by deeds, prayer's price, worship, and offerings: no time passing, no drift
  back, no waning, mending, or scorn at dawn (the owner, 2026-11-29).
- No faith is promised an altar in a run (the owner, #2808: "do not worry about softlocks
  here").
- **The two powers show nowhere** (the owner): no player text, wiki page, dialogue, book, item or
  altar description, faith name, or line of data says or hints that the wicked gods are one, or
  that the two powers exist. The wiki states the rule and gives no reason. A reviewer refuses
  text that leaks it.
- No town ever forgives (the owner, 2026-11-30). The win needs no townsfolk (the owner,
  2026-11-29).
- Scorn withholds no quest (#692): only `requires_alignment` gates one.
- The alignment talents once proposed were never built; they stay on the deferred list (#196).

Statuses and skills:
- **A buff status carries `seen`, whatever its source** (the owner, 2026-11-01); harms,
  cooldowns, and disguises never show.
- Escape artist is an automatic check when an action is prevented or slowed by a status it can
  fix; a blocked action under a bond is an attempt to break free instead (the owner).
- Hound's bay takes no check (the owner's unfair, by the horoscope design).
- Foraging: Survival gathers food in the wilderness with some chance (the owner, 2026-10-27).
- Dodging's minor bonuses sit on thresholds of their own between Dodge's, so something improves
  often as the skill grows (the owner).
- Only real dodges: a blow is a dodge, said and trained, only when the miss is the Dexterity or
  Dodge category's (#2575).
- A tool is used with the tool command (the owner): the pipe has no ability row or key.

Talents and growth:
- The talents that ease burden are one line, each step needing the one before (the owner,
  #1198: "combine talents that ease effects of burden into one line. There are too many.").
- The dwarves' oath bands are rewards a player plans for, the top ones a career's (the owner,
  #1870).
- The curve's scale makes every level a third cheaper (the owner, 2026-11-13, #1468), and the
  early levels are discounted (the owner, 2026-10-27).
- A kill by the player's ally pays the player a share (the owner).
- The prestige classes went (#2174): the curve's top is every class's last level.
