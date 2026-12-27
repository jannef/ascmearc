# Creatures

The rules are `spec/09-creatures.md`. A type's numbers live in its file under
`assets/data/creatures/` (a campaign's own under `campaigns/<id>/data/creatures/`); the field
reference and each tribe's conventions are that directory's `README.toml`, and the wiki's
generated tables show them (`xtask/src/wiki/creatures.rs`).

## Chokepoints

- `world/creatures/ai.rs` is the AI: `creature_turn`, then `decide` (look, fight, search the last
  seen cell, look into the newest unseen noise, back to the post, patrol). A gimmick is one line
  or one branch there, never a second AI.
- What an actor does with an action is a `Plan`, carried out by `World::carry_out`
  (`world/turn/plan.rs`) for whoever it is given. A rule of the step goes in `levels/step.rs` or
  `levels/enter.rs`; what only the player is asked, told, or refused in words comes before it, in
  `travel.rs::player_moves`.
- No creature behaviour draws randomness: ties break by distance, direction order, and actor id.
  The rules' rolls come after the AI decided, on keyed streams.
- `travel::make_creature` is the one way a creature is made (a spawn, a population, a level file,
  a vault, a summon, an ally): the court, the grade, innate statuses, gear, an animated body, a
  mimic's disguise, and the uniques met all happen there.
- `fight.rs::dies` and `fight.rs::creature_dies` are where every death goes: credit, the quest
  tally, what it leaves, death throes, dying into.
- Creature sight (`sight.rs`) is the player's rules computed per creature and must stay equal to
  the player's perception (a light property test compares them).
- **Traits** (`content/traits.rs`, `assets/data/traits/`): what a creature is (a kind, a
  nature, a lack) is a declared trait and its implications, never a creature field, a
  rules-file list, or a clause naming one type. A rule about an actor in play asks its
  effective set (`World::has_trait`, `Actor::is`: the body's, with what statuses, worn uniques,
  and talents grant); a rule about a type (a kill counted, a corpse, a drop, a roster, a pool,
  and `sapient` of a body, which the talents' sum reads) asks `Content::kind_has`. The
  snapshot holds no trait: `SeenActor::is` asks the type an actor is shown as.
- **What stands on the ground is asked one way**, inside the rule, never at its callers: what
  weight does (a trap's plate, ice giving, slick footing, snow, the ground's sound) asks
  `weightless`; what being in something does (fire and rime on the ground, water, rough
  ground's price) asks `airborne`. The player-only water rules (`disease.rs::wade`, `swim.rs`)
  ask nothing: the PR that first grants the player `airborne` adds the question there.
- `World::rider` is the one place a rider falls (a blow's, a gaze's, a breath's);
  `World::cast_cone` the one place a cone strikes (a spell's or a breath's).
- `world/creatures/rooted.rs` puts one check in each place that moves an actor.
- An actor's level and cell change only through `Actors::set_level` and `Actors::set_pos`;
  `get_mut` must not touch `level`, `pos`, `ally`, or `npc` (a debug assertion checks the index).
- Coarse turns (`world/turn/stride.rs`) run only while the player rests: one call at the top of
  `creature_turn`.

### Derived numbers

An actor's speed, effective stats, maximum hit points and mana, and effective traits are stored, and change only
through `Actor::edit` (and `World::edit_player`, `World::edit_actor`), whose guard makes them
again as it drops; a reader holding the guard cannot read the actor, so no rule reads a stale
number. They are never saved, hashed, or compared: anything that reads actors back rebuilds them
(`Actor::rebuild`), and debug builds check every actor's numbers around each action. The rarely
used fields sit behind `Actor::rare`, `None` while every field is empty; no actor holds an empty
block.

## Factions and stance

- **A side is a stance in run state, never per-actor code.** A type names a `faction`
  (`data/factions/`); a creature set on another side carries it as its `faction_override` (a
  level legend, a court, an ally, a charm, an escort, a summoner's side). Every rule asks
  `World::stance` (actors), `Content::stance` (types), or for presentation
  `PerceptionView::stance`; no rule branches on who an actor is.
- Hostility is pairwise and symmetric; what is not listed is neutral. Monsters fight only the
  player, but for the two story feuds: the Seelie and the wrathful fey against the Unseelie, the
  demons against the devils (#612). A level that wants a brawl gives one side a faction of its own.
- The flags (`content/faction.rs`): `hostile_to_all` (the berserk risen), `hostile_to_others`
  (the loosed a gate lets through), `friendly_to_all` (the gates: only the player's side fights
  one, with no exemption in any target pick).
- **No creature takes a side by the player's race.** No stance reads the people an actor
  is of (`Inputs::people`).
- Beast-friend makes an `animal` faction neutral to the player until they strike one. Fiends in a
  beast's shape are not `animal`.
- An ally's target is whatever its **master** is hostile to: a druid's wolf leaves the rats alone
  as the druid does, and a shopkeeper is never an ally's idea.

### Courts

A type may give weighted `factions` (the fey's Seelie and Unseelie) instead of one; each creature
joins one as it is made (`world/creatures/court.rs`), on its own stream, and a level's faction for
it wins. A faction's `provoked` turns one the player strikes to that faction for good.

## Adding a creature type or a tribe

A new type is one file in `assets/data/creatures/` (or a campaign's), named by its id and written
to its tribe's conventions in `README.toml`. A new tribe writes its conventions there, not in a
docs file. Then:

- **Give it its traits** (`assets/data/traits/README.toml`): its kinds and its nature. A new
  kind is a new file there, never the faction. A kind Sworn foe and the banes offer is listed in
  `data/rules/foes.toml`; a quality, role, element, campaign group, or narrower kind stays out.
- **A new faction** goes into `data/factions/` by group, never at the end. Four test fixtures
  write their own factions file (the equip, magic, object, and read tests in `world/`): list every
  shipped faction id there too, or the types naming it fail to load.
- **Its hide**: `natural.protection` is the body rule's at its level, by its `body`; a type off
  its rule shows in the wiki's generated exceptions table.
- **Riders ride natural attacks only**, never a wielded weapon (only a unique's power rides on
  gear): a people that poisons fights with a natural attack named for its weapon. One that bites
  beside a weapon (a vampire) marks the attack `armed` (`world/combat/natural.rs`).
- **A dragon**: `combat = "dragon"`, a `[creature.breath]` with a burst effect of its element,
  `[[creature.attack]]`s, and the trait `dragon`. **A caster** and **a summoner**: below.
- **Where it is met**: a branch's or a vault's population names it; a hostile type in none still
  comes as a stray. People, keepers, guardians, and quest creatures never stray.
- A `name` that starts upper-case is a proper name (`content::is_proper`), said without an
  article.
- Adding a type, an animated body, or a mimic level reorders the creature ids: saves are pinned to
  the version (`saves.md`), with no aliases and no shims.
- A generated type (animated objects, mimics) is an ordinary type made at load and checked by
  the creature loader as a written file is. Generation draws nothing. First kills, kill quests, and
  the score take any family as one (`content/family.rs`).
- **A stronger one of the same kind** is never a file of its own. Ask what makes it stronger:
  - what it has learnt, one of a people with a trade, gear, and skills: a **calling** and its levels
    (`hobgoblin+captain`; `callings`, `data/templates/README.toml`);
  - what was done to it, whatever it was before (the dead, a bloodline): a **template**;
  - nothing but its own body, grown (an elder elemental): a **rank** (`[[creature.rank]]`,
    `data/creature_ranks.toml`).
- Run `cargo xtask wiki` after changing content.

### Variance by role

The roster's types were written to these rules; no test holds them (#1205: the data author
decides). The formulas and each tribe's speeds are in `README.toml`.

- A role (striker, brute, shambler, caster, standard, and the rest) spreads a level's natural
  to-hit, threat and crit, and hit points; the starters (levels 1 to 5) carry a share of their
  formula's hit points, and their riders are rare and mild (no poison at level 1).
- **Armed types aim by their weapon skill values, never a flat to-hit** (#1169): the wielded
  weapon's skill (and Duelist, for one weapon and no shield) is raised to the least value, in
  steps of 10, whose to-hit reaches the level's, never past what a trained warrior of the level
  holds; a heavy weapon may stay below. A new armed type takes its values by the same rule.
- Speed is by the tribe's temperament, no tribe with every type at one pace; the dread run at the
  edges, slow and awful or quick.

### Casters

`combat = "caster"` with the `spells` it starts with, its own from then on
(`Actor::spells`); `World::creature_spell` picks by their tags, then the one cast path. A spell no creature can cast is refused at load. Its `mana` is its pool, shared
with its summons; the AI paces its harmful area spells (`[creature_area_spell]`). Up to level 10 a caster gets only
spells of `difficulty` 11 or less, and `rarity = "very_rare"` (no test holds it; the unique
Ordgar has harder spells). Its gear obeys the spell components: a free hand (a staff, or one
weapon and nothing else), and armour worn with that armour's skill in `weapon_skills`, or every
gestured spell is skipped.

## Gimmicks

Each is data on the type and one hook, in a module of `world/creatures/` (or `world/combat/` for
the blow-side ones) whose docs are its rules:

- **Rooted**: never moves or is moved, but a teleport moves it; still strikes, shoots, breathes, gazes, casts, and
  summons. One with no natural attack and no weapon strikes no blow.
- **The Follower** (`pursuer.rs`, #3934): `unyielding`, `deathless`, and `pursuer` are three
  traits, so a type may have one alone. Whatever takes the player off a level goes through
  `World::travel`, which is what brings it along; nothing is simulated while it is away.
- **Flying**: the `airborne` skip ice, floor traps, and anything that needs contact with floor
  or water (the owner, #3450); the brink stays closed. The incorporeal are `weightless` only:
  on foot, so water and ground fire reach them (the owner, #3651).
- **Gazes**: the eyes must meet; averting is derived in the perception, never saved.
- Breath, bursts, theft and the blink, the disarming blow, splitting and dying into, auras and
  cries, leavings and first sight, incorporeal, lurking, grades. A thief that leaves nothing where
  it dies (risen or summoned) never steals. Dying into is no summoning; a breeder is a summoner
  whose pool names itself, at no cost.

## The unseen

`world/creatures/unseen.rs` and `world/creatures/swing.rs` (their module docs are the rules):

- The shadowy (unseen on a cell dim to the player's eyes, unless beside them), the invisible, and
  **the unnoticed** (a hostile the player has not noticed) are left out of the snapshot alike,
  once its light is final. What they make is still heard at their cell. Seeing, Blood scent, the
  companion's nose, the bond's beast, and a blow that found one show them.
- An unnoticed creature's light shows like any other; only the creature is left out. An
  invisible actor sheds no light of its own.
- **Creature sight**: `unseen::invisible_to` is the one test of whether a creature sees an
  invisible actor; `swing::unseen_by` the one test of whom a creature does not see, sight aside.
  The shadowy hide from the player only.
- **Fading**: a type's `[creature.fades]` and the duergar's racial Invisibility go through the
  same `World::fade`; `unseen::fade_refused` is the one test of whether either may.

## Spawning and populations

- `world/creatures/spawn.rs` is the spawner and `mapgen/population.rs` a generated floor's
  population; both draw with `danger::draw`. Every rule that reads a danger or an item level asks
  by the cell it acts at (`World::danger_at`), never by depth.
- A vault's monster pools draw first and stand outside the spawner's cap, so a full floor still
  refills and an avoided vault never stops its respawning; a den's sleepers count.
- Templated types ("wolf skeleton", `content/layered.rs`) come only where a place names them. A
  combination is written once, in a branch's population; the pools drawn by a trait (a vault's, a
  summoner's `tag`) take it from there, as they do strays (`Content::drawn_by`).
- **The generic list is derived** (the owner, 2026-10-27: anything the campaign knows may come,
  the exploding out-of-depth draw bringing even the deepest to a first floor at astronomical
  odds): every hostile type of the campaign or of none, no unique, no animated object, not
  `stray = false`. A lair with `stray_pool = "populations"` draws strays from its populations.
- **Neutral animals** are drawn less by the `neutral` odds (the owner, #1195: "it's a game about
  killing stuff, not Dwarf Fortress"); the count is unchanged. Vault pools, dens, hoards'
  guardians, outcomes' summons, and encounters draw as written.
- The dread draw rolls first, on the most specific `dread_one_in`; an endless branch reads its
  curve at the floor's danger.
- Gear is rolled where the creature is made, on its own stream, and its condition after it by the
  first matching tribe of `data/gear_condition.toml`; never a protected piece or anything a quest
  may ask for (gear is made before a quest is given).
- A creature's `Actor::home` (the level it first left) is where its kill is tallied; a stair
  follower crosses as an ally does and keeps its mind.

## Summoning

A creature's summoning is an ability of its type (`[creature.summon]`) with no menu row, key, or
talent; its cooldown is a status, the one shape of an ability limit. `World::summons_at` is the
one branch in `ai.rs::fight`. The player's summons are spells that share `summon_cells` and
`World::summon_draw`, and make allies.

- A summon takes its summoner's side: the summoner's override if it has one, else the summoning's
  `faction`, else the summoner's. A gate set on another side lets its fiends through on that side.
- Adding a summoner: `mana` (unless it costs none), a `[creature.summon]`, and the trait `summoner`
  beside its own tribe's. A pool by trait reaches every type that has it, so a type kept
  out of one has no such trait (the Pit's warden is no `devil`, out of the diabolist's pool).
- A fiend the player's own act makes counts against the First Law: a new player summoning path
  calls `World::player_summoned` for each creature.

## Allies

`world/allies/ally.rs` (its module docs are the rules): an ally is an ordinary creature with
`Actor::ally` set, made by `World::make_ally` with the player's faction as its override. That one
assignment is the side: enemy AI, the spawn cap, coarse turns, and displacement need no branch.
`World::ally_decides` is the one arm at the top of `ai.rs::decide`.

- Only three readers skip the retinue: `WorldState::actor_at`, the scheduler, and the snapshot's
  seen actors.
- `World::follow_along` takes the allies along; a kept beast comes wherever it stands, held fast
  or not. Hostile stair followers are placed after, so an ally is never dropped for one.
- **Summons** (`world/magic/summon_spell.rs`): a spell's own `most` makes the oldest give way;
  the global cap is `[allies] most`. A slain summon leaves no corpse and drops nothing.
- **The risen** (`world/magic/corpse_spell.rs`): a serving one is a summon. One that rises
  berserk is no ally: its own clock, the `hostile_to_all` faction, in no cap or population.
- **Charmed** (`world/allies/charm.rs`): set in place, the old override kept and put back at the
  end, with its summons'. A unique, a named character, a mindless type, or a risen berserk is
  refused.
- **Escorts** (`world/people/escort.rs`): set in place as a charm is, no cap; it fights only what
  stands beside it and refuses Set on.
- Orders take no time; their rows are the abilities menu's (no `KeyCommand`). An ally's kill
  credits its master at `World::ally_share`; its own death pays no one.

## Companion and familiar

`world/allies/` (`companion.rs`, `tame.rs`, `familiar.rs`, `bond.rs`, `pack.rs`, `sic.rs`,
`collar.rs`; each module's docs are its rules).

- **Kept beasts**: a companion and a familiar share the name, growth, always along, the words,
  the status bar, the Character screen's row, and the collar through `AllySource::kept`; what is
  the ranger's reads `World::companion`, what is the witch's `World::familiar`. Both are derived
  from the actors; the familiar's one outside fact, `Character::familiar`, outlives the beast so
  the remembered one answers its tier's call again.
- **Taming** is anyone's (Handle animal); `tameable` and `nose` are the data author's choice. A
  familiar's kinds are not tameable: it is called, not tamed.
- The companion's talents (Pack tactics, Hunter's bond, Sic 'em) read only the player's talents
  and `World::companion`, never the class.
- **Hunter's bond**: the beast's view is ordinary seen cells in the player's colours, never a
  hidden trap or secret door; a buff crosses only if a buff spell or a potion lends it.
- Sic 'em's hunt follows the quarry's cell only where the player sees it, so nothing leaks.
- **The rung**: a familiar spell's count ladder is only its rung, lifting its level; above the
  graded rungs the familiar takes the template of its caster's lean.

## NPCs and dialogue

`world/people/talk.rs` is the one place talk happens: `World::chat`, `World::ask`, and
`World::topics`, the one source of what an NPC can be asked about. A new kind of topic (a quest,
a service, an offer, a helper's words) is listed in `topics` and answered in `ask`, one line each.

- **A named character is one actor a run** (#3254): an npc id names one person, found through
  `Actors::named`, never by a search of the map; a second is refused at load and at placement.
  An encounter party's voice, spoken by every member of the lead's type, is the one exception.
- Making way swaps places unless `World::refusal` says why not, for the player's allies too
  (`World::makes_way_for` adds who keeps their place for them); Escape artist turns a `budge`
  refusal into a check, never against a shop's keeper. Names come from `World::called_phrase`.
- **Services** (`world/people/service.rs`): cure, mend, identify, decurse, and training (the
  reusable kind for every teacher); favour moves the price unless `temple`, Pious only for cure
  and mend, the town's goodwill last. **Goodwill** is derived from quest records, never saved.
- **A trader's offer** (`world/people/wares.rs`): one item at a fixed price, take it or leave it,
  made on the first chat on its own stream; a unique is offered at most once a run.
- **Rumoured ways** (the owner's request, 2026-10-27): a topic's `route` is waypoints drawn by
  hand along the roads, not a computed path, so it stays the speaker's words and no map edit
  drifts it. It marks only plain terrain, so nothing hidden leaks.
- Class helpers (the servant, the partner, the patron) are placed once a run, for a holder of the
  talent, and never replaced when dead.
- The deep gnomes are no playable race: the trait `deep-gnome` binds them to the speech rule. They
  are never called by a borrowed name from another game. Morwenna's lines tell the crystal
  colours' families by hand: change them with `data/crystals.toml`.

### Speech by race and station

**Who speaks which is data**: `assets/lang/en/lang.toml`'s `[race_registers]`, and a dialogue's
own `register` wins (`localization.md` "Registers"). The authored line carries the accent; a
register only swaps the words the renderer inserts. **Half-elves and half-orcs speak as humans
do**; the fey are not elves by this rule. Style only: languages have no rules. A new speaker is
written in its accent from the start, readability first:

- **Cockney** (commoners); **posh** (the rich by station: means, a patron, a wizard with a tower,
  a reeve or a factor).
- **Geordie** (dwarves, duergar; the owner, 2026-11-12): "howay", "hinny", "pet", "canny",
  "divvent", "aa", "wor", "ye knaa", "gan", "noo", "doon", "oot", "nee", "reet", "marra",
  "gadgie", "bairn", "wey aye", "us" for me.
- **Brummie** (elves): "bab", "ar", "tara-a-bit", "yow", "summat", "cob", "bostin", "babby", "ow
  am ya?", the vowels only lightly ("loike").
- **Scouse** (halflings, gnomes): "la", "lad", "der", "made up", "boss", "sound", "me" for my,
  "ye", "giz", "kecks", "scran", "arl feller".
- **Irish** (goblins, kobolds, ratfolk), the one accent laid on thick: "ye", "yer", "meself",
  "tis", "sure an'", "begorrah", "eejit", "feckin'", "grand", "craic", "wee", "th'", "t'", "tink".
- **Middle English** (drow), Chaucer made readable: "thou", "hast", "dost", "nat", "eek", "ywis",
  "certes", "sooth", "-eth" verbs, "y-" participles, "quod she".
- **Dutch** (lizardfolk): plain Dutch, alien to all; the inserted words stay the game language's.
- **Cornish** (the deep gnomes, apart from the surface gnomes' Scouse): "my 'ansum", "my lover",
  "dreckly", "proper job", "wasson?", "'ee", "emmet", "teasy", dropped h's, talk of the work.

Finnish names its own dialects in `assets/lang/fi/lang.toml` (the owner's table, #1896) by the
same rule; Finnish commoners speak the old Stadin slangi of 1920 to the 1950s (#2088).

## Quests

`world/people/quest.rs` (its module docs are the rules).

- **Asking gives the quest** (#422): no accepting, no declining. No abandoning a quest and no cap
  on active quests (the owner).
- A unique counts toward a kill goal by its death at any hand, whenever (no softlock). Progress is
  said through one place, `World::apply`'s before-and-after of the active quests.
- Every change to the records goes through `Quests::edit`, which keeps the protected quest
  objects. **Nothing takes a quest's object** from the player, and they cannot part with it:
  `World::untakeable` and `World::may_use_up` are the checks every taking and parting makes.
- **Rolled quests** draw once at the giving, saved in the record; Beast-friend's calmed kinds
  leave the pool then only.
- **Kill quests by trait**: `target = "trait:goblin"` counts every type with it, by type only,
  so an override or a granted trait changes nothing; one no type of the campaign has is refused.
- **Kinds of creature**: `data/rules/foes.toml`, the one list ("Adding a creature type").
- **The errand** and a patron's commission are log entries with no `QuestRecord`, so nothing that
  tallies quests sees them.
- **Escort quests**: the actor existing is the guard (dead, failed; home, done); a failed quest
  counts as done for `requires`, so a dead escort closes no chain.
- **Lure quests** (`world/people/lure.rs`): the creature travels only by the stairs' own rule and
  is made anew while the quest is active, so it is never lost. A forgotten floor hands on its
  quest objects, escort, and wanted unique first.

## Encounters

`world/levels/encounter.rs` (the rules), `encounter_party.rs` (who comes, a band's losses and
growth), `encounter_area.rs` (where everyone stands),
`encounter_walk.rs` (who sets out for the player on the walk), `talk_past.rs`.

- One roll, by time: `World::meet_tick`, as each turn ends, on the `encounters` stream. A campaign
  without tables draws nothing. On the walk nothing tells the player that a party has set out.
- While one is pending every action but the answer, a level's picks, the stance, and free dev
  switches is refused; the area opens after the answering turn.
- **Talking past** is offered only for a flagged entry, face to face, to a player trained in Bluff.
- The sleeper's lookout: a party always finds the camp, met or ambushed, never the drop.
- **The pedlar's offer** is a trader's offer, on a stream that leaves the encounter rolls alone.

## Decisions

- Tribe features (rosters, their details and balance): the owner answers no questions; agents
  decide, and the integrator approves on the owner's behalf. The animated objects are the
  exception: the owner is asked there (the owner, 2026-10-26).
- #1205: numbers and shapes of content are the data author's; loaders check only what resolves
  and what the code needs.
- Allies (the owner's answers on #828): send away is no order (Q2); a timed ally's
  minutes run on in the retinue, one past its time is removed silently (Q4, Q5); `most` is per
  spell and the global cap data alone (Q8); the druid's calls are one of each, hard to learn (Q7,
  Q8); a bias may someday guarantee a kind (Q9); Beast-bond asks Handle animal (Q10); a charmed
  ally never crosses a level or joins the retinue (Q12). Pack leader and Lord of the wild are cut
  (#3020).
- The companion (the ranger companion design's §20, the owner's): growth for every master; the nose
  through closed doors, never walls. With two kept beasts beside, Give asks which (#907 Q4). A
  familiar and a companion may be had at once (the witch design §16 Q8).
- Encounters (the owner's answers on #796): no minimum level (Q5); a rolled quest's
  variant as a condition (Q6); the pedlar's one item, fixed price, three uniques very rarely
  (Q7); the dialog cannot be closed (Q9); a known party is met again (Q10); resting and foraging
  roll too (Q3). Bluff never talks the player out of being caught (B2); flag few entries.
- Layer bosses past depth 70 may be "whatever level you deem suitable" (the owner), at most
  `content::MAX_LEVEL`. `bone_wyvern` walks (the owner, #3450).
