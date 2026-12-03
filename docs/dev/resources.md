# Resources

Developer notes for working on this part of Ascmearc; the rules it implements are in
spec/11-magic.md ("Resources"). Keep it current with the code, as CLAUDE.md says.

Alternative resources (#225) are integer pools beside hit points and mana that a character holds
once something grants them, several at once. Mana is separate: nothing converts between mana and
a resource, and nothing is paid in one else the other (a song costs one thing). This is the foundation; the class features of
`docs/design/progression.md` §4.18 move onto it in R1–R5 (#249–#253): Rage (R1), Focus (R2),
Openings (R3), Ki and Inspiration (R4), and the four resource talents (R5). Rage (R1), Focus
(R2), Openings (R3), Ki, and Inspiration (R4), and the resource talents (R5) have moved (below).

- **Granted by talents**: the talent effect `grants_resource { resource }` collects into
  `ResourceMods::grants`; `world/classes/focus.rs::hold` gives the actor each it lacks at its start (one
  held keeps its value). Called from `class::hand_out` (a talent taken or given) and
  `World::grant_class` (so a restored run gets one its talents grant), the only two places so
  far. `hold` takes the character level (the maximum a pool starts at may depend on it). The
  third grant place (#564): `World::ranks_news` (`fight.rs::grant_stamina`, where every rank the
  player gains is said) holds stamina for a player without it when a rank first teaches an
  active weapon ability, said "You learn to pace your breath." after the ability's line
  (`weapon_active_tests::the_first_active_rank_grants_the_pool`).
- **Focus** (R2, #250; `world/classes/focus.rs`): Rapid shot grants it. `MartialEffect::RapidShot {
  resource, cost, saving }` (`MartialMods::rapid_shot`) is read in one place,
  `World::rapid_shot`, which `shoot.rs::fire` calls on the shot's price: with `cost` held it
  spends it and takes `saving` percent off the whole price (`percent_of`, at least 1), else the
  price stands. Volley (`world/classes/volley.rs`) costs `resource = { id = "focus", cost = 6 }` on its
  talent, spent after its own checks (so a refused volley spends nothing), and has no cooldown
  (`MartialEffect::Volley { shots }` only); its price is `shot_price`, never Rapid shot's.
  Creatures never shoot through `fire`, so never use either. Tests: `world/classes/focus_tests.rs`.

- **Data**: `content/resource.rs` parses `data/resources.toml` into `ResourceDef`s (`id`,
  `name`, `short`, `max`, `start`, `starts_full` (no `start` in data: granted at its maximum by
  data, `max_from` included, talents not), `max_from: Option<MaxFrom>` (`{ stat, per_levels,
  least }`, checked: a known stat, `per_levels` at least 1 (a divisor);
  `MaxFrom::max` is the sum), `show_max`, `over_time: Option<OverTime>` (`Regenerates {
  every }` or `Decays { every }`, seconds a point, at least 1; never both), `resting`, `ends_at_zero`, `ended`,
  `builds: Vec<(Build, u16)>`, `status: Option<StatusId>`, the status it brings: parsed after the
statuses).
  The loader checks only well-formedness (#1205): unique ids, resolution, the divisors above,
  `ended` only with `ends_at_zero`; the grant and the pool keep a value within the maximum. `ResourceId` is an index, in `Content::fingerprint` (its own
  group, after the damage types). `Build` is the closed list of events (`kill`, `hit`,
  `melee_hit`, `melee_kill`, `critical`, `struck`, `sneak_attack`, `feint`, `mark_kill`; `Build::ALL` in wiki order). Loaded before the talents,
  whose class actives may cost one (`TalentDef::resource: Option<ResourceCost>`, data `resource =
  { id, cost }`, checked: a known id, a talent with a class active, a cost no more than
  `ResourceDef::most`, the data's `max` with what `max_from` adds at the highest level for
  average stats (ki: 20, so Quivering palm's 5 stands although `max` is 4); the effects'
  `flurry_cost`, `catch_missiles`, and `rapid_shot` costs are checked against it too).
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
    rhythm's stamina, the warrior's at 40, #1467; a bleed's later kill is no `MeleeKill`), `Struck` for
    the target on every strike that `is_hit()`, `Soaked` and `Resisted` too (#842: the rage
    builds on hits taken before mitigation; zeal builds on it too, #910), before the
    damage, so a killing blow counts), and `ambush.rs::ambushed`
    (`SneakAttack`, when the sneak attack's dice are added; a pool `marked` in data builds only
    on its holder's mark, `World::build_resources`), and `mark.rs::mark_dies` (`MarkKill`, beside
    `Kill`: the holder killed its mark; docs/dev/openings.md), and `pilfer.rs` (`Feint`, a take with `opening`: the feint rider builds nothing since #2648). A new event is a `Build` variant and
    one call where it happens.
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
  `resource_max`: Mighty rage's 30, Inner calm's +2, Deep lungs' +4; `World::holder_level` gives
  the level, the player's own or a creature's type's), `Actor::resource_start(content, resource,
  level)` (the data's start, or the maximum by data for one that `starts_full`, plus the talents'
  `resource_start`, at most the maximum: Battle trance's 18 rage; read by
  `World::grant_resource` and `focus::hold`), and `World::resource_rate(id,
  resource)` (the pace in percent: 0 while resting for `resting = false`, else 100 plus the
  talents' `resource_rate`, never below 0: Battle trance's −33, Inner calm's and Steady hand's
  +50, Patient blade's −50). A talent's `resource_build { resource, on, amount }` is a build only
  its holder has (Blood frenzy's 5 rage a kill; Zealot's second zeal on `struck`; Patient blade's second opening on
  `mark_kill`, docs/dev/openings.md).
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
  Breath, of Ease, of the Hunt, and the pools' of Fury, of Steadiness, of Stillness, of Guile,
  and of the Muse (P1, #635). The
  fourth, `resource_on_kill` (of the Hunt; E1, #632), is read in `World::siphon`
  (`world/items/siphon.rs`) at the kill point of an attack, beside of Siphoning's mana: each pool held
  that an affix names gains its sum, up to its maximum, when the holder's own blow, shot, or
  spell kills within the `[siphon]` range of `data/rules/tuning.toml` (3) cells. `gain_resource(by, Build::Kill)` stays in
  `dies` for the data's `builds` and the talents' (any kill). Tests: `world/items/siphon_tests.rs`.
- **Rage** (R1, #249; `world/classes/rage.rs`): the talent effect `rage { resource = "rage" }`
  (`MartialMods::rage: Option<ResourceId>`, `rage_status` its resource's status) makes the Rage
  ability grant the pool with Raging (`World::rage`); the cooldown is Raging and what it `follows`
  (`ability.rs::class_cooldown`). The pool's own `builds` (#842) are `struck` 1, `critical` 2,
  and `kill` 3, and its `lacking` is "you have not the rage for it"; Exhausted `eases = 150`,
  and Hardened is the level-50 row beside Mighty rage. Battle-scarred, Headlong, and Blood
  frenzy's attack price read the rage through the talents' `while = "raging"` (#843,
  `docs/dev/progression.md` "The hooks"). Blood frenzy is also a `resource_build`, Mighty rage a
  `resource_max` beside its `raise_percent` and `status_eases`, Unstoppable `unstoppable {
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
- **Ki** (R4, #252; the ki tricks design S2, #846): Martial arts (level 1) grants it
  (`grants_resource`), full; `max = 4`, `max_from = { stat = "willpower", per_levels = 6,
  least = 3 }` (no code: stamina's field), `lacking = "your ki is spent"`. Perfect self (60)
  carries `resource_rate` +100 (read in `World::resource_rate`). Flurry (level 1) carries
  `MartialEffect::FlurryCost { resource, cost }` (`MartialMods::flurry_cost`), read in one place,
  `World::flurry` (`free_blow.rs`, from `second_blow` on `Cue::First`, which now takes `events`
  for the spend): the second blow is decided only once its cost is spent; short, none.
  Roundhouse (level 18, #1733, in Patient defence's place) costs `resource = { id = "ki", cost =
  2 }` on its talent (`MartialEffect::Roundhouse`, `MartialMods::roundhouse`):
  `World::roundhouse` (`world/classes/ascetic.rs`) kicks every hostile beside the player for one
  kick's price; `World::may_roundhouse` refuses it before the spend with no hostile beside them.
  Tests: `world/classes/ascetic_tests.rs`.
  Quivering
  palm costs `resource = { id = "ki", cost = 5 }` on its talent and lost its cooldown
  (`MartialEffect::QuiveringPalm { status, severity }`); `use_class` refuses it with a weapon in
  hand before the spend (`ClassActive::bare_handed`). Stunning strike (12, #848) costs
  `resource = { id = "ki", cost = 1 }` on its talent (`MartialEffect::StunningStrike { status,
  severity }`), refused the same way; both blows are `World::palm_blow` (`world/classes/ascetic.rs`).
  Tests: `world/classes/ki_tests.rs`, `world/combat/stunning_strike_tests.rs`. Step of the wind (level 6, S3, #847) costs `resource = { id = "ki",
  cost = 1 }` on its talent (`MartialEffect::WindStep { status }`, `MartialMods::wind_step`):
  `World::wind_step` (`world/classes/ascetic.rs`) gives a degree of Light-footed and returns
  `Spent::NoTime`; `World::may_wind_step` refuses it before the spend while Light-footed already.
  The status is taken off `World::fresh` (a status given in a priced action is not eased by it):
  no time passed, so the next action eases it. Tests: `world/classes/ki_tests.rs`,
  `world/classes/ascetic_tests.rs`. Stillness (Still mind, level 25, S6, #850) costs `resource = { id =
  "ki", cost = 2 }` on Still mind (`MartialEffect::Stillness { name, statuses }`,
  `MartialMods::stillness`): `World::stillness` ends every listed status the ascetic suffers and
  returns `Spent::NoTime`; with none of them to end `Unavailable::Still` refuses it before the
  spend ("Your mind is already still."), and so does too little ki.
  Diamond soul (level 40, S7, #851) carries
  `MartialEffect::CatchMissiles { resource, cost }` (`MartialMods::catch_missiles`), a passive
  spend like Flurry's: `World::caught_missile` (`world/classes/ascetic.rs`) spends it by itself when a
  missile (`resolve` for a shot or throw, `trap_strikes` for a trap's) hits a holder with no
  weapon and no shield in hand, and the hit becomes `Blow::missed(None)`; the transient
  `World::caught` stops the flight there (`fly`, `trap_shot`) so the missile falls on that
  cell; the player is told through `news`, after the attack's own words. Tests:
  `world/classes/ki_tests.rs`, `world/classes/ascetic_tests.rs`.
- **Inspiration** (R4, #252): Inspire grants it, and its `song` effect (#870) costs `cost` of
  it and nothing else (`talent::SongCost::Resource`; Virtuoso's `TalentMods::song` clears the
  cost, so its songs are free). `World::sing` (`world/classes/song.rs`) spends it (`spend_resource`);
  `Ability::unavailable` greys it out `Unavailable::Short` while short. Tests:
  `world/classes/ki_tests.rs`, `world/classes/song_tests.rs`.
- **Openings** (R3, #251; `world/classes/openings.rs`; the mark and its builds in **docs/dev/openings.md**):
  the thief's Sneak attack (level 1, #682) grants the pool
  (`grants_resource`); `marked = true` (its points are in one creature's guard); its builds are
  the data's `sneak_attack`, `feint`, and `mark_kill`; Exploit (`use:exploit:E`) spends every
  opening held, and the class talents' ladder grows it (Master thief's finisher is folded into
  it since #1464: a sure critical from five spent, `Profile::sure_critical`, no confirmation
  draw; `combat::strike_with`). `use_class` refuses an aimed active with nobody hostile that way
  before it spends anything. Tests: `world/classes/openings_tests.rs`, and `combat.rs`'s sure-critical
  test.
- **Zeal** (P1, #910; `docs/design/paladin-smites.md` §4): the last entry of `resources.toml`.
  The paladin's Smite (level 1) grants it (`grants_resource`) at `start = 5`; `max = 10`,
  `max_from = { stat = "presence", per_levels = 10, least = 6 }`, `regenerates = 60` (resting
  too), `builds` `hit` 1 and `struck` 1 (no code: the events `resolve` already raises), `lacking
  = "your zeal is not enough"`. Smite costs `resource = { id = "zeal", cost = 3 }`, Branding
  smite 3, Wrathful smite 4 (#911), Banishing smite 6 (#913), and Lay on hands `cost = 6` on their talents; both lost their cooldowns (Spent is deleted; Drained stays,
  Fire breath's). The cost is read in one place, `ability.rs::class_cost` (the talent's
  `resource`, with Avatar's `hands_cost_percent` of it for Lay on hands, `percent_of`, at least
  1), by `Ability::unavailable` and by `use_class`, which, for a holy gift (`ClassActive::holy`),
  asks `World::answered` before it spends, so an unanswered smite or heal spends nothing.
  A unique sword's Oath power (#2117) lets its wielder use these with too little zeal, the rest
  paid in hit points, and its `resource_build` adds a second zeal a melee hit
  (docs/dev/magic-items.md "Unique items").
  Retribution (P3, #912, the paladin's at 25) spends 4 a blow it answers:
  `FaithEffect::Retribution { resource, cost }` (`FaithMods::retribution`), read in one place,
  `World::retribution` (`world/classes/smite.rs`), after its other checks (the attack hit, the attacker
  beside, the bands), so a blow it does not answer spends nothing; the blow taken has already
  built its point (`Struck` fires in `resolve`, before the attack's end), so 3 held answers. A deed
  toward evil empties it (`World::shift_alignment`, `docs/dev/alignment.md`). The priest no
  longer has Smite (#891), so the paladin alone holds it. Tests: `world/classes/smite_tests.rs`,
  `world/classes/smite_mode_tests.rs`, `world/classes/smite_wrath_tests.rs`, `world/classes/class_active_tests.rs`.
- **Stamina** (SP1, #560; the combat progression design §4.5): the entry of
  `resources.toml` (file order is save order), `short = "Sta"`, `max = 10`, `max_from = { stat =
  "toughness", per_levels = 10, least = 5 }`, `regenerates = 12`, resting too, starting full.
  The warrior's granted talent `charge` (`grants_resource`, beside its `charge` effect; #1466,
  which removed Trained wind) is in the level-1 row of the warrior's table (`data/classes/`), so
  `class::grant` holds it at creation and `World::grant_class` on load; every other character
  gets it from the first weapon active a rank teaches (`fight.rs::grant_stamina`). The weapon
  actives spend it (#564, `world/combat/weapon_active.rs::pay_active`, through `spend_resource`, after
  their refusals), and so does Charge (`world/classes/charge.rs`: its talent's `resource`, 1, plus
  `per_cell` times 1, 2, 3, ... for the cells moved (#2108, `charge_price`), checked and spent by
  the charge itself, since the price is the distance's; nothing with Onrǣs worn, #2123, so
  `ability::class_cost` has none for it then); its `lacking` words ("you are short of breath") are how `Unavailable::Short` reads
  for it. Its talents (`[[system]] id =
  "stamina"`): Charge, Deep lungs (`resource_max` +4), Steady breathing (`resource_rate`
  +50, a weapon skill at 5). Tests:
  `world/turn/stamina_tests.rs`; the parse and `MaxFrom::max` in `content/resource.rs`.
- **Abilities**: `Unavailable::Short(ResourceId)` ("not enough focus", `short:focus`; a
  resource's `lacking` words instead when it has them), checked last in the Class arm of
  `Ability::unavailable` (`ability.rs::short_of`), and in the weapon actives'
  (`ability.rs::weapon_unavailable`, with their discounted stamina).
- **Presentation**: `PerceptionView::own_resources() -> Vec<OwnResource>` (value clamped to the
  maximum) is all the UI gets: `ui::status_segments` (after MP, priority 1, so they give way
  before it; `show_max` picks `Focus 7/10` or `Rage 7`), the character screen's rows under the
  stance. Dumps: the header's `rage 11/20`, JSON `resources: [{id, current, max}]`, the dev
  `actors` layer's `resources rage 11/20 (progress)`. Never a creature's, never a pace.
- **Talents**: system `resources` in `data/talents/systems/`, named
  since R5 (#253) by Battle trance, Inner calm, Steady hand, Patient blade, and Zealot (#914; the
  only class-limited picks, Zealot by its prerequisite), and the class abilities Rage, Blood frenzy, Mighty rage, Unstoppable,
  Rapid shot, Volley, Improved sneak attack, Master thief, Smite, Lay on hands, and Avatar. Tests:
  `world/character/resource_talent_tests.rs`.
- **Wiki**: `xtask/src/wiki/resources.rs` (the table) for `wiki/src/resources.md`.
- **Tests**: `content/resource.rs` (parsing, refusals, a resource's status, a followed status
  that never ends), `world/classes/class_active_tests.rs` (Rage's course on the pool, Mighty rage's
  maximum, Blood frenzy's builds, Unstoppable's cost and the end it brings, Raging ended
  otherwise, no mana while raging), `world/health/buff_tests.rs` (Raging's scores and end), `world/character/resource_tests.rs` (granting,
  decay to the end and the bar going, time cut differently and resting, regeneration, spending,
  several at once, builds from events and from a real fight, a class active's cost, content
  checks of costs, dumps, saves, the hash, a replay), `world/classes/smite_tests.rs` (zeal: its grant,
  builds, pace, costs, the sin, a save without it, a replay), `ui/mod.rs` (the status bar), and the
  `resources` screen snapshot (the character screen and the status bar).
