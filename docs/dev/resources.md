# Resources

Developer notes for working on this part of Ascmearc; the rules it implements are in
spec/11-magic.md ("Resources"). Keep it current with the code, as CLAUDE.md says.

Alternative resources (#225) are integer pools beside hit points and mana that a character holds
once something grants them, several at once. Mana is separate: nothing converts between mana and
a resource, and nothing is paid in one else the other (a song costs one thing). This is the foundation; the class features of
`docs/design/progression.md` §4.18 move onto it in R1–R5 (#249–#253): Rage (R1), Focus (R2; removed since, into stamina, #3131),
Ki and Inspiration (R4; Ki removed since, its tricks paid in stamina, #3010), and the resource
talents (R5) (below).

- **Granted by talents**: the talent effect `grants_resource { resource }` collects into
  `ResourceMods::grants`; `world/classes/class.rs::hold` gives the actor each it lacks at its start (one
  held keeps its value). Called from `class::hand_out` (a talent taken or given) and
  `World::grant_class` (so a restored run gets one its talents grant). `hold` takes the
  character level (the maximum a pool starts at may depend on it).
- **Held by everyone** (#3017): the one resource marked `everyone` (stamina;
  `Content::everyone_resource`) is held by every character from creation:
  `World::hold_everyones_pool` (`World::grant_resource`, at least its start) at the end of
  `World::begin`, and again in `World::start_run` once the creation picks are taken (before the
  perception is made again), so their Toughness and Deep lungs count. Creatures never get it.
  The status bar shows it only below full (`ui/mod.rs::status_segments`), so a full pool takes
  no room on a narrow line; the character screen always lists it.
- **No Focus** (#3131; `docs/design/class-ranger.md` §3): the ranger's pool is gone with Rapid
  shot, Steady hand, and of Steadiness. Volley is Marksman's weapon ability on stamina (#3130,
  `docs/dev/weapon-abilities.md`), and Marksman's speed already speeds anyone's shots.
  No shipped pool has `resting = false` now; `world/character/resource_tests.rs` keeps the rule
  tested with a pool of its own (Poise).

- **Data**: `content/resource.rs` parses `data/resources.toml` into `ResourceDef`s (`id`,
  `name`, `short`, `max`, `start`, `starts_full` (no `start` in data: granted at its maximum by
  data, `max_from` included, talents not), `max_from: Option<MaxFrom>` (`{ stat, per_levels,
  least }`, checked: a known stat, `per_levels` optional (none: the level adds nothing), at least 1 when given (a divisor);
  `MaxFrom::max` is the sum), `show_max`, `over_time: Option<OverTime>` (`Regenerates {
  every }` or `Decays { every }`, seconds a point, at least 1; never both), `resting`, `ends_at_zero`, `ended`,
  `builds: Vec<(Build, u16)>`, `status: Option<StatusId>`, the status it brings: parsed after the
statuses; `everyone`, held from creation).
  The loader checks only well-formedness (#1205): unique ids, resolution, the divisors above,
  `ended` only with `ends_at_zero`, `everyone` on one resource at most; the grant and the pool keep a value within the maximum. `ResourceId` is an index, in `Content::fingerprint` (its own
  group, after the damage types). `Build` is the closed list of events (`kill`, `hit`,
  `melee_hit`, `melee_kill`, `critical`, `struck`; `Build::ALL` in wiki order). Loaded before the talents,
  whose class actives may cost one (`TalentDef::resource: Option<ResourceCost>`, data `resource =
  { id, cost }`, checked: a known id; no cost is checked against a pool's maximum, the loader
  checks only well-formedness, #1205).
- **State**: `Actor::resources: Pools` (`resource.rs`): `Pool { resource, value, progress }` in
  resource order (`Pools::set` keeps it sorted), saved and hashed, skipped in the JSON while
  empty. Creatures never get any; nothing stops one but nothing grants one.
- **Changes** (`world/character/resource.rs`, each the one place):
  - `World::grant_resource(id, resource)`: held at `start` (or more, if it already holds more),
    capped at the maximum. `World::grant_resource_with_status(id, resource, by, events)` also
    begins its `status` (the Rage ability and the dev action call this one).
  - `World::gain_resource(id, on)`: every pool held that builds on `on` gains its amount (its
    `builds`, plus the talents' `resource_build`s, `ResourceMods::resource_builds`), up to the
    maximum. Called in `fight.rs::dies` (`Kill`, for `by`, creatures' deaths only),
    `fight.rs::resolve` (`Hit` and `Critical` for the attacker on a `Strike::Hit`, `MeleeHit`
    beside `Hit` for a melee blow and `MeleeKill` at the kill point of a melee blow (Battle
    rhythm's stamina, #1467, parked since #3009; a bleed's later kill is no `MeleeKill`), `Struck` for
    the target on every strike that `is_hit()`, `Soaked` and `Resisted` too (#842: the rage
    builds on hits taken before mitigation), before the
    damage, so a killing blow counts). A sneak attack builds nothing of its own. A new event is a
    `Build` variant and one call where it happens.
  - `World::spend_resource(id, resource, amount, events) -> bool`: refused when not held or
    short; spending to 0 ends one that `ends_at_zero`. `world/classes/class_ability.rs::use_class` spends
    a class active's cost after its checks.
  - `World::end_resource` / `resource::ended` (the free function `World::live` uses while it
    holds the actor): removes the pool, pushes `Event::ResourceEnded`, and takes its `status` off,
    returning that effect for `World::ended` (its end said, what it `follows` begun; `World::live`
    adds it to the step's spent statuses). The other way round, `World::ended` calls
    `end_resources_of`: a status ended otherwise (a cure) ends the resource that brought it.
    Perception says `ResourceEnded` in the resource's `ended` words, if any (Rage has none: its
    Raging's end says it) (logged, not stopping a rest: `perceive.rs`, `rest.rs` keeps
    the event across unperceived turns) and the effects layer ignores.
  - Time: `World::live` (`world/health/status.rs`) takes `World::resource_paces(id)` (each pool's
    `Pace { max, rate }`) every step, `resource::until_next` as a moment, and
    `resource::pass` for the step (in the fast path too, when no point is due within it); the
    resources `pass` returns as ended are ended at that moment. Progress is dropped when there
    is nowhere to go (full, or empty) and kept at a standstill (a rest that stops it).
- **Hooks for R1–R5**: `Actor::resource_max(content, resource, level)` (the data's maximum, with
  what `max_from` adds from the effective stats and the character level, plus the talents'
  `resource_max`: Inner calm's +2, Deep lungs' +4; `World::holder_level` gives
  the level, the player's own or a creature's type's), `Actor::resource_start(content, resource,
  level)` (the data's start, or the maximum by data for one that `starts_full`, plus the talents'
  `resource_start`, at most the maximum: Battle trance's 18 rage; read by
  `World::grant_resource` and `class::hold`), and `World::resource_rate(id,
  resource)` (the pace in percent: 0 while resting for `resting = false`, else 100 plus the
  talents' `resource_rate`, never below 0: Battle trance's −33, Inner calm's
  +50). A talent's `resource_build { resource, on, amount }` is a build only
  its holder has (Blood frenzy's 5 rage a kill).
- **Affixes** (B1, #630; docs/design/affixes-systems.md §5): the same two hooks read what the
  actor wears for the pool an affix names (`Mods::resource(effect, id)`, `Actor::mods`, so an
  unidentified piece counts): `resource_max` adds to `Actor::resource_max` (Tireless for stamina,
  of Fury for rage; never below 0), `resource_rate` to `World::resource_rate` beside the talents
  (of Breath; its early return is now "no talents and nothing worn for that pool"). An affix
  never grants a pool: one who does not hold it gets nothing (a wizard's Tireless ring, any
  creature's gear, since creatures hold none). `World::keep_resources_within_max` (beside
  `keep_mana_within_max`, one call in `World::apply`) clamps every held pool to its maximum
  after the player's action, so taking the piece off is exact at once (`resource::pass` also
  clamps as time moves); it leaves progress alone. Stamina's third, `active_stamina`, is read
  in `Actor::weapon_stamina` (docs/dev/weapon-abilities.md). Tests:
  `world/items/affix_stamina_tests.rs`, with fixture affix files; the shipped ones are Tireless, of
  Breath, of Ease, of the Hunt, and the pools' of Fury, of Stillness,
  and of the Muse (P1, #635). The
  fourth, `resource_on_kill` (of the Hunt; E1, #632), is read in `World::siphon`
  (`world/items/siphon.rs`) at the kill point of an attack, beside of Siphoning's mana: each pool held
  that an affix names gains its sum, up to its maximum, when the holder's own blow, shot, or
  spell kills within the `[siphon]` range of `data/rules/tuning.toml` (3) cells. `gain_resource(by, Build::Kill)` stays in
  `dies` for the data's `builds` and the talents' (any kill). Tests: `world/items/siphon_tests.rs`.
- **Rage** (R1, #249; `world/classes/rage.rs`): the talent effect `rage { resource = "rage",
  stages }` (`MartialMods::rage: Option<ResourceId>`, `rage_status` its resource's status) makes
  the Rage ability grant the pool with Raging (`World::rage`); the cooldown is Raging and what it
  `follows` (`ability.rs::class_cooldown`). **Stages** (#3213): each `rage` effect held adds its
  `stages` (`MartialMods::rage_stages`), and each worn Wakes power of the same pool its own
  (`Actor::wakes_stages`, `world/health/wakes.rs`); `Actor::rage_stages(content, resource)` sums
  them, and `World::grant_resource_with_status` afflicts the pool's status at that many degrees
  (at least 1; `afflict` clamps to Raging's `max`). Raging's penalty is `per_degree`, so each
  stage is the whole raise again; its `blocks` are the same at every degree. A stage gained
  mid-rage counts from the next. A raging striker's melee blow spills more blood a degree
  (`docs/dev/blood.md`). Tests: `world/classes/rage_tests.rs` (the stages). The pool's own `builds` (#842) are `struck` 1, `critical` 2,
  and `kill` 3, and its `lacking` is "you have not the rage for it"; Exhausted `eases = 150`.
  The talents that build on it are Might picks that need Rage (`needs.active`, #2999;
  `docs/dev/progression.md`, the rage talents). Rage itself is the Howl's `heard` gift, and its
  three other gifts (Howl-kindled, Howl-fed, Howl-ridden) are a stage each (#3214,
  `docs/dev/faith.md` "Gifts"); the berserker gets it by starting in the Howl, not by a row of
  its table. Wild guard's
  Protection, Headlong, and Blood
  frenzy's attack price read the rage through the talents' `while = "raging"` (#843,
  `docs/dev/progression.md` "The hooks"). Blood frenzy is also a `resource_build`, Unstoppable `unstoppable {
  statuses, cost }`: `World::unstoppable` spends `cost` rage for the last hit point
  (`spend_resource`, so the rage ends at 0), and `World::live` numbs the statuses while Raging
  lasts. Raging `blocks` `cast`, so `World::spend_mana` refuses while it lasts. While the
  player's own Raging lasts they are in the frenzy stance and cannot leave it, and its end
  leaves them aggressive (`world/combat/frenzy.rs`, #680): `frenzy::settle`
  runs where a status begins or ends; `world/combat/frenzy_tests.rs` covers it. War cry
  (#844, `world/classes/war_cry.rs`) is a class active paid in rage (`resource = { id = "rage", cost =
  4 }` on its talent): `short_of` greys it with the pool's `lacking`, and `World::may_use_class`
  says a pool's `lacking` words, capitalized, when it has them ("You have not the rage for
  it."), else "You have too little X.".
  **Involuntary rage** (#2998, the rage design §4): `World::hurt` calls `World::rage_provoked`
  after `rage_wakes`, while the hurt are alive, for a `Harm::Actor(by)` with `by` someone else.
  Whoever holds the `rage` effect and lost at least 1/`big_share` of `max_hp`
  (`RageRules::big`, the damage after Immune to pain) makes a Willpower check
  (`Actor::check_modifier`) against `difficulty` on the keyed draw `rage/provoked/<key>`
  (`data/rules/rage.toml`, `content/rage.rs`; optional: without it no hit provokes). Failed, the
  pool and Raging begin through `grant_resource_with_status`, free; made, the player is told
  `rage_mastered`. Either way its lines join `World::news`, said after the blow's own line. No check while `class_cooldown` says Rage is unavailable (Raging or
  Exhausted). **The fury unbidden** (the stages design §4.2, #3215): a `rage_unbidden` effect
  (`MartialEffect::RageUnbidden { big_share, difficulty }`, summed in
  `MartialMods::rage_unbidden`: the largest share, the difficulties added; Kinbane's, `big_share
  = 5`, `difficulty = 8`) makes the big hit 1/`big_share` when that share is the larger, and adds
  `difficulty` to the check's. Tests: `world/classes/rage_tests.rs`.
- **The ascetic's tricks, on stamina** (the ki tricks design, #846; Ki removed, #3010: the pool
  is gone and each trick keeps its price, paid in stamina, so `lacking` is stamina's "you are
  short of breath"). Perfect self (60) and Inner calm (Finesse, 18) carry `resource_rate` on
  stamina (read in `World::resource_rate`), Inner calm `resource_max` too. Flurry (level 1)
  carries `MartialEffect::FlurryCost { resource, cost }` (`MartialMods::flurry_cost`), read in
  one place, `World::flurry` (`free_blow.rs`, from `second_blow` on `Cue::First`, which takes
  `events` for the spend): the second blow is decided only once its cost is spent; short, none.
  Roundhouse (level 18, #1733) costs `resource = { id = "stamina", cost = 2 }` on its talent
  (`MartialEffect::Roundhouse`, `MartialMods::roundhouse`): `World::roundhouse`
  (`world/classes/ascetic.rs`) kicks every hostile beside the player for one kick's price;
  `World::may_roundhouse` refuses it before the spend with no hostile beside them. Quivering
  palm costs 5 on its talent and has no cooldown (`MartialEffect::QuiveringPalm { status,
  severity }`); `use_class` refuses it with a weapon in hand before the spend
  (`ClassActive::bare_handed`). Stunning strike (12, #848) costs 1 (`MartialEffect::StunningStrike
  { status, severity }`), refused the same way; both blows are `World::palm_blow`
  (`world/classes/ascetic.rs`). Step of the wind (level 6, #847) costs 1
  (`MartialEffect::WindStep { status }`, `MartialMods::wind_step`): `World::wind_step` gives a
  degree of Light-footed and returns `Spent::NoTime`; `World::may_wind_step` refuses it before the
  spend while Light-footed already. The status is taken off `World::fresh` (a status given in a
  priced action is not eased by it): no time passed, so the next action eases it. Stillness
  (Still mind, level 25, #850) costs 2 (`MartialEffect::Stillness { name, statuses }`,
  `MartialMods::stillness`): `World::stillness` ends every listed status the ascetic suffers and
  returns `Spent::NoTime`; with none of them to end `Unavailable::Still` refuses it before the
  spend ("Your mind is already still."), and so does too little stamina. Diamond soul (level 40,
  #851) carries `MartialEffect::CatchMissiles { resource, cost }` (`MartialMods::catch_missiles`,
  1), a passive spend like Flurry's: `World::caught_missile` (`world/classes/ascetic.rs`) spends
  it by itself when a missile (`resolve` for a shot or throw, `trap_strikes` for a trap's) hits a
  holder with no weapon and no shield in hand, and the hit becomes `Blow::missed(None)`; the
  transient `World::caught` stops the flight there (`fly`, `trap_shot`) so the missile falls on
  that cell; the player is told through `news`, after the attack's own words. Of Ease
  (`active_stamina`) lowers only the weapon actives' prices, never these. Tests:
  `world/classes/class_pool_tests.rs`, `world/classes/ascetic_tests.rs`,
  `world/combat/stunning_strike_tests.rs`.
- **Inspiration** (R4, #252; #2792): the song Inspire (Music's use, `data/rules/songs.toml`)
  costs `cost` of it and nothing else (`content::SongCost::Resource`; Rousing song makes it a
  point less, Virtuoso's `TalentMods::song` clears it). Whoever may sing Inspire holds the pool
  from then on (`World::hold_song_pools`, `world/skills/song.rs`: after every action and as a run
  begins, at its start), so no talent grants it. `World::sing` spends it (`spend_resource`);
  `Ability::unavailable` greys it out `Unavailable::Short` while short. Tests:
  `world/classes/class_pool_tests.rs`, `world/skills/song_tests.rs`, `world/skills/music_tests.rs`.
- **Stamina** (SP1, #560; the combat progression design §4.5): the entry of
  `resources.toml` (file order is save order), `short = "Sta"`, `max = 10`, `max_from = { stat =
  "toughness", least = 5 }` (no `per_levels`: the level never raises it, #3078), `regenerates = 12`, resting too, starting full,
  `everyone = true`: every character holds it from creation ("Held by everyone" above). The weapon
  actives spend it (#564, `world/combat/weapon_active.rs::pay_active`, through `spend_resource`, after
  their refusals), and so does Charge (`world/classes/charge.rs`: its talent's `resource`, 1, plus
  `per_cell` times 1, 2, 3, ... for the cells moved (#2108, `charge_price`), checked and spent by
  the charge itself, since the price is the distance's; nothing with Onrǣs worn, #2123, so
  `ability::class_cost` has none for it then). Smite costs it on its talent (`resource = {
  id = "stamina", cost = 3 }`, #3116), read in one place, `ability.rs::class_cost`, by
  `Ability::unavailable` and by `use_class`; a holy power not held (its `side`,
  `docs/dev/alignment.md`) is refused before anything is spent. A unique sword's Oath power (#2117) lets its
  wielder use a class ability paid in it with too little, the rest paid in hit points, and its
  `resource_build` adds a point a melee hit (docs/dev/magic-items.md "Unique items"). Zeal, the
  paladin's pool these were paid in, is gone (#3116, `docs/design/class-priest-paladin.md` §1);
  its `lacking` words ("you are short of breath") are how `Unavailable::Short` reads
  for it. Its talents (`[[system]] id =
  "stamina"`): Charge, Deep lungs (`resource_max` +4), Steady breathing (`resource_rate`
  +50, a weapon skill at 5). Tests:
  `world/turn/stamina_tests.rs` (`a_new_character_holds_it_full`, `a_creature_holds_none`); the
  parse, `MaxFrom::max`, and the `everyone` check in `content/resource.rs`.
- **Abilities**: `Unavailable::Short(ResourceId)` ("not enough focus", `short:focus`; a
  resource's `lacking` words instead when it has them), checked last in the Class arm of
  `Ability::unavailable` (`ability.rs::short_of`), and in the weapon actives'
  (`ability.rs::weapon_unavailable`, with their discounted stamina).
- **Presentation**: `PerceptionView::own_resources() -> Vec<OwnResource>` (value clamped to the
  maximum) is all the UI gets: `ui::status_segments` (after MP, priority 1, so they give way
  before it; `show_max` picks `Sta 7/10` or `Rage 7`), the character screen's rows under the
  stance. Dumps: the header's `rage 11/20`, JSON `resources: [{id, current, max}]`, the dev
  `actors` layer's `resources rage 11/20 (progress)`. Never a creature's, never a pace.
- **Talents**: system `resources` in `data/talents/systems/`, named
  since R5 (#253) by Battle trance and Inner calm (the only class-limited pick),
  and the class abilities Rage, Blood frenzy, Unstoppable,
  and Smite. Tests:
  `world/character/resource_talent_tests.rs`.
- **Wiki**: `xtask/src/wiki/resources.rs` (the table) for `wiki/src/resources.md`.
- **Tests**: `content/resource.rs` (parsing, refusals, a resource's status, a followed status
  that never ends), `world/classes/class_active_tests.rs` (Rage's course on the pool, Blood frenzy's builds, Unstoppable's cost and the end it brings, Raging ended
  otherwise, no mana while raging), `world/health/buff_tests.rs` (Raging's scores and end), `world/character/resource_tests.rs` (granting,
  decay to the end and the bar going, time cut differently and resting, regeneration, spending,
  several at once, builds from events and from a real fight, a class active's cost, content
  checks of costs, dumps, saves, the hash, a replay), `world/classes/smite_tests.rs` (Smite's
  stamina, a replay), `ui/mod.rs` (the status bar), and the
  `resources` screen snapshot (the character screen and the status bar).
